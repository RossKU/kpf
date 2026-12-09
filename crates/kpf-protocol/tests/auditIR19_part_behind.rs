//! Review IR19 (docs/audit/REVIEW-IR19-parts-249.md): parts on the 249 form (P2), as built, at the engine and in the
//! model. The world and the steps are `auditP2_part_behind.rs`'s, copied; IR19's own helpers and tests follow them.
//!
//! The four AS BUILT tests of the review are tests of the corrected behaviour (docs/DESIGN-PORTS-LIVE.md, "As built,
//! the corrections of review IR19"):
//!
//! - `ir19_1_*`: `KpfBiStateBehind` takes the form of the terms and the leg of a part alone; a close, A's own close and a
//!   plain mark shown the leg are refused, so no note is written with a leg's bytes for its root.
//! - `ir19_2_*`: a part of the side behind pays the side in the position its margin on the cut units at the apply; that
//!   side states nothing, so its own close is taken at once after the apply, each time.
//! - `ir19_3_*`: a part below the least (the tolerance's share of the leg, and 0.2 KAS of notional) is refused by the
//!   model and at the engine; the least part is stated, RIGHT and applied.
//! - `ir19_4_*`: with numbers that round, a short's reserve keeps a sompi or two of basis after the close; its owner's
//!   withdrawal, no row keeping a unit, takes all of it at the engine.
//! - `ir19_5_*`: random books at the engine, each cell, fees, rounding pieces, a second position in the leg's row.
//! - `ir19_checked_*`: what holds: the companion and the apply never disagree with a cut, either way round; the four
//!   scripts' deepest stacks over every path of a part, pinned; a lied part's take at the engine (decision 4) in cells (b)
//!   and (c); a part paid only where a close of the leg is paid whole (decision 2), in the model.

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
use kpf_protocol::oracle_build::{OBuilt, OLive, OPlan, OSigned};
use kpf_protocol::reserve::Reserve;
use kpf_protocol::thin::Row;
use kpf_protocol::thin_build::{self as thb, hash_spk, Anchor, Cited, LibScript, Payer};
use kpf_protocol::tx::{bv, p2pk_spk, Arg, KeySet, KeyUtxo, MIN_FEE_RATE};
use secp256k1::{Keypair, Secp256k1, SecretKey};

mod stack;

const KAS: i64 = 100_000_000;
const SC: i64 = 100_000_000;
/// 10 KAS a unit.
const P10: i64 = 1_000_000_000;
/// The time the committee's prices are of.
const T0: i64 = 6_500;
/// The fee's clock of the fee positions built here: their orders' landing.
const CLOCK: i64 = 500;
/// A day of DAA.
const DAY: i64 = 1_000 * FEE_TICK;
/// The project's budget of the engine's 244 stack items.
const BUDGET: usize = 230;
/// The four scripts' bytes after the corrections of review IR19, and the deepest stack each asked over this file's runs
/// (P2's: 3,994, 3,139, 6,115 and 2,672 bytes; 118, 113, 185 and 153 items).
// (Since build L, docs/DESIGN-LAYOUT-W3.md: 4,420, 3,159 and 6,517; they were 4,276, 3,281 and 6,163; since build STEP, the step of a side in the position, 4,603 and 4,101, from 4,420 and 3,159.)
const STATE_LEN: usize = 4_603;
const ANSWER_LEN: usize = 4_101;
const APPLY_LEN: usize = 6_517;
const SETTLE_LEN: usize = 2_672;
// (123 since build STEP, docs/DESIGN-LAYOUT-W3.md: the step's times at once; it was 120.)
const STATE_STACK: usize = 123;
// (116 since build L, docs/DESIGN-LAYOUT-W3.md: the end takes the root and the fixed part of several legs; it was 114.)
// (117 since build STEP: the step's least and fee.)
const ANSWER_STACK: usize = 117;
// (193 since build L (docs/DESIGN-LAYOUT-W3.md: the kind as an argument, the cut read in the row's second chain, the give-back's time at either side; 185 before).)
const APPLY_STACK: usize = 193;
const SETTLE_STACK: usize = 153;
/// `KpfResWithdrawBilateral`'s deepest stack where no row keeps a unit (review IR19-4).
const RW_STACK: usize = 50;

fn kp(seed: u8) -> Keypair {
    Keypair::from_secret_key(&Secp256k1::new(), &SecretKey::from_slice(&[seed; 32]).expect("a secret key"))
}
fn xk(k: &Keypair) -> [u8; 32] {
    k.x_only_public_key().0.serialize()
}
fn op(n: u32) -> TransactionOutpoint {
    let mut b = [0u8; 32];
    b[..4].copy_from_slice(&n.to_le_bytes());
    b[31] = 0x72;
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
    fn take(&self, fee: bool, i: usize) -> LibScript {
        // (One take of every order, one book a market: docs/DESIGN-ONE-BOOK.md; the fee is the take's argument.)
        let _ = fee;
        let name = "KpfResTakeLeg";
        self.scripts.iter().filter(|s| s.s == name).nth(i).cloned().expect("a copy of the take")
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
fn paid_to(sg: &OSigned, key: &[u8; 32]) -> i64 {
    sg.tx.outputs.iter().filter(|o| o.script_public_key == p2pk_spk(key)).map(|o| o.value as i64).sum()
}
fn output_moved(b: &OBuilt, i: usize, d: i64) -> OBuilt {
    let mut c = b.clone();
    c.tx.outputs[i].value = (c.tx.outputs[i].value as i64 + d) as u64;
    c
}
/// `b` with the argument `i` of input `input` changed to `a`.
fn with_arg(b: &OBuilt, input: usize, i: usize, a: Arg) -> OBuilt {
    let mut c = b.clone();
    match &mut c.plans[input] {
        OPlan::Contract { args, .. } => args[i] = a,
        _ => panic!("input {input} is not a script"),
    }
    c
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

fn order(tpl: [u8; 32], owner: &Keypair, r: Option<&Opened>, way: i64, units: i64, limit: i64, margin: i64) -> EitherOrder {
    EitherOrder {
        tpl,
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

fn place(w: &W, o: &EitherOrder, daa: u64) -> OLive<EitherOrder> {
    let n = w.k();
    let anchor: Anchor = OLive { s: (), value: KAS as u64, id: Some(w.oid), op: op(n), daa: 6_000 };
    let who = w.who_of(&o.owner);
    let f = coin(who, n);
    let b = eb::place_behind(&w.lib, &anchor, &w.script("KpfOrderPlace"), o, &shown(&o.tpl), w.payer(who, &f)).expect("a placement");
    let sg = ok("an order placed", &b, &w.keys);
    find(w, &sg, &o.hash(), *o, daa)
}

/// The terms of the market's one book, and the landing of its orders: at `CLOCK` (the fee's clock) where the fee `k`
/// is given (hundredths of a basis point of the price a unit a day, above nothing the long pays).
fn book(w: &W, k: Option<i64>) -> ([u8; 32], u64) {
    match k {
        Some(_) => (known(w.tpl().bytes()), CLOCK as u64),
        None => (known(w.tpl().bytes()), 6_000),
    }
}

/// The fee an order of the side `way` (1 long) says for the leg's fee `k` (one book a market, docs/DESIGN-ONE-BOOK.md):
/// the long `k`, the short `-k`, so that whichever rests (the long, landed with it) `k` is written.
fn order_fee(k: Option<i64>, way: i64) -> i64 {
    let k = k.unwrap_or(0);
    if way == 1 {
        k
    } else {
        -k
    }
}

/// `who` in the position on side `way` (1 long) with `margin`, against `owner` behind R (its row `row`), of `n` units at
/// `x`, of the book `k`: the position, and R after its take.
#[allow(clippy::too_many_arguments)]
fn facing(w: &W, k: Option<i64>, r: &Opened, owner: &Keypair, row: usize, who: &Keypair, way: i64, margin: i64, n: i64, x: i64) -> (OLive<Either>, Opened) {
    let (tb_, daa) = book(w, k);
    let mine = place(w, &EitherOrder { fee: order_fee(k, way), ..order(tb_, who, None, way, n, x, margin) }, daa);
    let theirs = place(w, &EitherOrder { fee: order_fee(k, 3 - way), ..order(tb_, owner, Some(r), 3 - way, n, x, 0) }, daa);
    let (long, short) = if way == 1 { (&mine, &theirs) } else { (&theirs, &mine) };
    let t1 = w.take(k.is_some(), 0);
    let behind = Behind { reserve: &r.r, seed: r.seed, row, take: &t1 };
    let (ba, bb) = if way == 1 { (None, Some(&behind)) } else { (Some(&behind), None) };
    let f = coin(&w.f, w.k());
    let (bt, mb) = eb::match_behind(&w.lib, &w.tpl(), long, short, ba, bb, &w.script("KpfOrderMatchBehind"), n, x, w.payer(&w.f, &f)).expect("a match");
    let sg = ok("a match", &bt, &w.keys);
    let pos = find(w, &sg, &mb.m.position.hash(), mb.m.position.clone(), 6_000);
    let after = mb.a.or(mb.b).expect("R took the leg");
    (pos, Opened { r: find(w, &sg, &after.hash(), after, 6_000), seed: r.seed })
}

/// Both sides behind: A long behind `ra`, B short behind `rb`, each its row 0, of `n` units at `x`, of the book `k`.
fn both(w: &W, k: Option<i64>, ha: i64, hb: i64, n: i64, x: i64) -> (OLive<Either>, Opened, Opened) {
    let ra = open(w, &w.a, ha);
    let rb = open(w, &w.b, hb);
    let (tb_, daa) = book(w, k);
    let long = place(w, &EitherOrder { fee: order_fee(k, 1), ..order(tb_, &w.a, Some(&ra), 1, n, x, 0) }, daa);
    let short = place(w, &EitherOrder { fee: order_fee(k, 2), ..order(tb_, &w.b, Some(&rb), 2, n, x, 0) }, daa);
    let (t1, t2) = (w.take(k.is_some(), 0), w.take(k.is_some(), 1));
    let ba = Behind { reserve: &ra.r, seed: ra.seed, row: 0, take: &t1 };
    let bb = Behind { reserve: &rb.r, seed: rb.seed, row: 0, take: &t2 };
    let f = coin(&w.f, w.k());
    let (bt, mb) = eb::match_behind(&w.lib, &w.tpl(), &long, &short, Some(&ba), Some(&bb), &w.script("KpfOrderMatchBehind"), n, x, w.payer(&w.f, &f)).expect("a match of two sides behind");
    let sg = ok("a match of two sides behind", &bt, &w.keys);
    let pos = find(w, &sg, &mb.m.position.hash(), mb.m.position.clone(), 6_000);
    let a = mb.a.expect("A's reserve took the leg");
    let b = mb.b.expect("B's reserve took the leg");
    (pos, Opened { r: find(w, &sg, &a.hash(), a, 6_000), seed: ra.seed }, Opened { r: find(w, &sg, &b.hash(), b, 6_000), seed: rb.seed })
}

/// A part stated, landed 10 DAA after its time: the statement, its trace, what it writes, the position as it binds it,
/// and the reserves behind as they stand after it (one shown written again).
struct Stated {
    st: OLive<Statement>,
    tk: PosWithdraw,
    m: Marked,
    on: Either,
    r: [Option<OLive<Reserve>>; 2],
}

impl Stated {
    fn r(&self, side: i64) -> &OLive<Reserve> {
        self.r[(side - 1) as usize].as_ref().expect("the reserve behind that side")
    }
}

/// The reserves behind `pos`'s sides (A's, B's), each given where that side is behind.
fn sides(pos: &Either, r: &[&OLive<Reserve>]) -> [Option<OLive<Reserve>>; 2] {
    let of = |s: i64| r.iter().find(|x| pos.behind(s) && x.s.sid == pos.sid_of(s)).map(|x| (*x).clone());
    [of(SIDE_A), of(SIDE_B)]
}

/// `side` parts `pos` by `u` units at `x` at `t0` taking out `amount`, showing the asked reserve where the model says
/// it must (review IR5-3).
#[allow(clippy::too_many_arguments)]
fn part(w: &W, pos: &OLive<Either>, r: &[&OLive<Reserve>], side: i64, amount: i64, u: i64, x: i64, t0: i64) -> Stated {
    let who = w.who_of(&pos.s.x.key_of(side).unwrap());
    let f = coin(who, w.k());
    let rs = sides(&pos.s, r);
    let shows = pos.s.mark_shows(side, x, t0, pos.value as i64);
    let shown = shows.and_then(|s| rs[(s - 1) as usize].as_ref());
    let (b, st, tk, m) = eb::part_behind(&w.lib, pos, &w.script("KpfBiStateBehind"), side, amount, u, x, t0, shown, w.payer(who, &f)).expect("a part");
    let sg = ok("a part stated", &b, &w.keys);
    w.stack_of("KpfBiStateBehind", &sg);
    let on = pos.s.bound(KIND_POSITION_WITHDRAW, side, t0);
    let shown_sid = shown.map(|s| s.s.sid);
    let again = |o: Option<OLive<Reserve>>| o.map(|o| if shown_sid == Some(o.s.sid) { find(w, &sg, &o.s.hash(), o.s, t0 as u64) } else { o });
    let [ra, rb] = rs.clone();
    Stated { st: nth(&sg, 0, st, t0 as u64 + 10), tk, m, on, r: [again(ra), again(rb)] }
}

/// What an apply left: the transaction, the model's apply, the position and the reserves behind after.
struct After {
    sg: OSigned,
    ma: MarkApplied,
    pos: OLive<Either>,
    r: [Option<OLive<Reserve>>; 2],
    /// Where both are behind: the receiving reserve's moved.
    settled_moved: i64,
}

impl After {
    fn r(&self, side: i64) -> &OLive<Reserve> {
        self.r[(side - 1) as usize].as_ref().expect("the reserve behind that side")
    }
}

/// The part applied with the reserves behind (or given back), checked against the model: one reserve where one side is
/// behind, both (the apply beside the companion) where both are.
fn applied(w: &W, s: &Stated) -> After {
    let f = coin(&w.f, w.k());
    let first = mark_first(&s.st.s, s.st.daa as i64) as u64 + 10;
    if s.on.mark_both() {
        let (ra, rb) = (s.r(SIDE_A), s.r(SIDE_B));
        let (b, mb) = eb::apply_mark_both(&w.lib, &s.st, &s.on, &s.tk, ra, rb, &w.script("KpfBiApplyWithdrawBehind"), &w.script("KpfResSettleBilateral"), w.payer(&w.f, &f)).expect("an apply");
        let sg = ok(if mb.ma.whole { "a part of both behind applied" } else { "a part of both behind given back" }, &b, &w.keys);
        w.stack_of("KpfBiApplyWithdrawBehind", &sg);
        w.stack_of("KpfResSettleBilateral", &sg);
        assert_eq!(sg.tx.outputs[0].script_public_key, hash_spk(&w.lib, &if mb.ma.whole { s.st.s.outs.list()[0].to } else { mb.ma.position.hash() }), "the position the part names, or given back");
        assert_eq!(sg.tx.outputs[2].script_public_key, hash_spk(&w.lib, &mb.ma.reserve.hash()), "the paying reserve is the model's");
        assert_eq!(sg.tx.outputs[4].script_public_key, hash_spk(&w.lib, &mb.settled.hash()), "the receiving reserve is the model's");
        assert_eq!(paid_to(&sg, &s.st.s.stater_key), mb.ma.to_stater, "the stater is paid its bond");
        let pos = nth(&sg, 0, mb.ma.position.clone(), first);
        let r = nth(&sg, 2, mb.ma.reserve, first);
        let wv = nth(&sg, 4, mb.settled, first);
        let (a, b2) = if r.s.sid == ra.s.sid { (r, wv) } else { (wv, r) };
        return After { sg, ma: mb.ma, pos, r: [Some(a), Some(b2)], settled_moved: mb.settled_moved };
    }
    let (_, q) = s.on.mark_sides().expect("one side behind");
    let r = s.r(q);
    let (b, ma) = eb::apply_mark_behind(&w.lib, &s.st, &s.on, &s.tk, r, &w.script("KpfBiApplyWithdrawBehind"), w.payer(&w.f, &f)).expect("an apply");
    let sg = ok(if ma.whole { "a part applied" } else { "a part given back" }, &b, &w.keys);
    w.stack_of("KpfBiApplyWithdrawBehind", &sg);
    assert_eq!(sg.tx.outputs[2].script_public_key, hash_spk(&w.lib, &ma.reserve.hash()), "the reserve's output is the model's");
    assert_eq!(sg.tx.outputs[0].value as i64, ma.value, "the position holds what the model says");
    assert_eq!(sg.tx.outputs[2].value as i64, r.value as i64 + ma.moved, "the reserve's output moves by its side's gain");
    assert_eq!(paid_to(&sg, &s.st.s.stater_key), ma.to_stater, "the stater is paid its amount and its bond");
    if ma.whole {
        assert_eq!(sg.tx.outputs[0].script_public_key, hash_spk(&w.lib, &ma.position.hash()), "the position written is the model's");
        assert_eq!(ma.position.hash(), s.st.s.outs.list()[0].to, "the position the part names");
    }
    let pos = nth(&sg, 0, ma.position.clone(), first);
    let rr = nth(&sg, 2, ma.reserve, first);
    let mut out = [None, None];
    out[(q - 1) as usize] = Some(rr);
    After { sg, ma, pos, r: out, settled_moved: 0 }
}

/// `side` closes `pos` at `x` at `t0` by its own statement, applied; its note applied to the reserve it asks, and,
/// where both are behind, the note of what that paid applied to the other: the reserves after, and what the side in the
/// position was paid where one is.
fn closed(w: &W, pos: &OLive<Either>, r: &[&OLive<Reserve>], side: i64, x: i64, t0: i64) -> ([Option<OLive<Reserve>>; 2], i64) {
    let rs = sides(&pos.s, r);
    let who = w.who_of(&pos.s.x.key_of(side).unwrap());
    let f = coin(who, w.k());
    let script = w.script("KpfBiStateBehind");
    let shows = pos.s.end_shows(KIND_POSITION_CLOSE, side, &[x], t0, pos.value as i64);
    let (b, st, _, e) = match shows {
        Some(s) => eb::end_behind_shown(&w.lib, pos, rs[(s - 1) as usize].as_ref().unwrap(), &script, KIND_POSITION_CLOSE, side, &[x], t0, w.payer(who, &f)),
        None => eb::end_behind_at(&w.lib, pos, &script, KIND_POSITION_CLOSE, side, &[x], t0, w.payer(who, &f)),
    }
    .expect("a close");
    let sg = ok("a close stated", &b, &w.keys);
    let again = |o: Option<OLive<Reserve>>| o.map(|o| if shows.is_some_and(|s| pos.s.sid_of(s) == o.s.sid) { find(w, &sg, &o.s.hash(), o.s, t0 as u64) } else { o });
    let [ra, rb] = rs;
    let mut rs = [again(ra), again(rb)];
    let live = nth(&sg, 0, st, t0 as u64 + 10);
    let f = coin(&w.f, w.k());
    let sa = ok("a close applied", &tb::bilateral_apply(&w.lib, &live, &w.script("KpfStmtApply"), w.payer(&w.f, &f)).expect("applied"), &w.keys);
    let due = e.due.map(|d| d.1).unwrap_or(0);
    let note = find(w, &sa, &e.note.hash(), e.note, t0 as u64 + 700);
    let fees = pos.s.x.fees.clone();
    let name = eb::payer_of_fees(1, &fees);
    let i = (e.note.side - 1) as usize;
    let f = coin(&w.f, w.k());
    let (b, a) = eb::apply_behind_fees(&w.lib, rs[i].as_ref().unwrap(), &note, &pos.s.x.legs, &fees, &w.script(name), w.payer(&w.f, &f)).expect("a note applied");
    let sg = ok("the note applied", &b, &w.keys);
    rs[i] = Some(find(w, &sg, &a.reserve.hash(), a.reserve, t0 as u64 + 710));
    if let Some((pn, _)) = a.payee_note {
        let live = find(w, &sg, &pn.hash(), pn, t0 as u64 + 710);
        let o = 1 - i;
        let f = coin(&w.f, w.k());
        let (b, a2) = eb::apply_behind_fees(&w.lib, rs[o].as_ref().unwrap(), &live, &pos.s.x.legs, &fees, &w.script(name), w.payer(&w.f, &f)).expect("the payee's note applied");
        let sg = ok("the payee's note applied", &b, &w.keys);
        rs[o] = Some(find(w, &sg, &a2.reserve.hash(), a2.reserve, t0 as u64 + 720));
    }
    (rs, due)
}

/// `held - owed >= F` (rebuild D, 4.1).
fn floors_kept(r: &Reserve) {
    assert!(r.held - r.owed >= r.floors(), "the reserve holds what it owes and its floors: held {} owed {} F {}", r.held, r.owed, r.floors());
}

/// A reserve as a close alone or a part then a close leaves it with no leg: its rows empty, its basis and floors nothing.
fn emptied(r: &Reserve) {
    assert!(r.rows.iter().all(|x| x.gross == 0 && x.net == 0), "every row empty");
    assert_eq!((r.basis, r.floors()), (0, 0), "no basis and no floor left");
}

/// A dispute of `point` of the statement, landed.
fn disputed(w: &W, s: &Stated, by: &Keypair, point: i64) -> OLive<Pointed> {
    let f = coin(by, w.k());
    let (b, q) = tb::bilateral_point(&w.lib, &s.st, &w.script("KpfStmtDisputePoint"), xk(by), point, w.payer(by, &f)).expect("a dispute");
    let sg = ok("a dispute", &b, &w.keys);
    nth(&sg, 0, q, s.st.daa + 10)
}

/// A statement of kind 2 by `side` cutting `u` (whatever the model's end says: a liar's, or one its end answers WRONG),
/// from the trace `rows`, taking out `amount`, at `t0`, landed 10 DAA after; the reserve the mark asks shown where `show`.
/// Where the model writes no position after (a cut that is no part), the outputs are any.
#[allow(clippy::too_many_arguments)]
fn forged(w: &W, pos: &OLive<Either>, r: &[&OLive<Reserve>], side: i64, amount: i64, u: i64, rows: Vec<Row>, t0: i64, show: bool) -> (OBuilt, Stated) {
    let p = &pos.s;
    let held = pos.value as i64;
    // (The cut written in the row's second chain, docs/DESIGN-LAYOUT-W3.md 3.1: of the one leg, k 1.)
    let c = (u != 0).then(|| p.x.cut_k(1, u));
    let mut rows = rows;
    if let (Some(c), Some(r0)) = (c, rows.first().copied()) {
        rows[0].h = p.x.trace_cut_at(&[r0.a], t0, Some(c))[0].h;
    }
    let tk = PosWithdraw::of_cut(side, amount, rows, c);
    let on = p.bound(KIND_POSITION_WITHDRAW, side, t0);
    let (_, q) = p.mark_parties(side).expect("a mark's parties");
    let m = on.mark_next_cut(side, amount, u, &tk.rows, held).unwrap_or(Marked { next: on.clone(), value: held, behind: q, gain: 0, amount, cut: u, paid: 0 });
    let outs = on.mark_outs(&m, &tk.rows[0].h);
    let asked = m.gain.max(0);
    let stater_key = p.x.key_of(side).unwrap();
    let rs = sides(p, r);
    let rq = rs[(m.behind - 1) as usize].clone();
    let rh = if show { rq.as_ref().map(|x| x.s.held) } else { None };
    let bond = p.bond_of_end_shown(KIND_POSITION_WITHDRAW, side, m.behind, asked, &stater_key, rh);
    let st = Statement { position: on.hash(), dispute_period: p.x.dispute_period, max_delay: p.x.t.late_daa, kind: KIND_POSITION_WITHDRAW, t0, arg: tk.arg(), outs, bond, stater_key, held };
    let who = w.who_of(&stater_key);
    let k = w.k();
    let f = coin(who, k);
    let b = eb::state_behind_shown(&w.lib, pos, &w.script("KpfBiStateBehind"), &st, &tk.said(), m.behind, asked, if show { rq.as_ref() } else { None }, w.payer(who, &f)).expect("built");
    let live = OLive { s: st, value: pos.value + st.bond as u64, id: pos.id, op: op(k + 1), daa: (t0 + 10) as u64 };
    (b, Stated { st: live, tk, m, on, r: rs })
}

/// The answer of a disputed end, the model's verdict or `force`: built, and its verdict.
fn answer_end(w: &W, q: &OLive<Pointed>, s: &Stated, force: Option<bool>) -> (OBuilt, bool) {
    let f = coin(&w.d, w.k());
    eb::answer_withdraw_behind(&w.lib, q, &s.on, &s.tk, &w.script("KpfBiAnswerWithdrawBehind"), xk(&w.d), w.payer(&w.d, &f), force).expect("an answer")
}

// ---------------------------------------------------------------- IR19's own helpers

use kpf_protocol::thin::Outs;

/// The inputs of the apply of both reserves (`either_build::apply_mark_both_as`): 0 the statement, 1 the apply's copy, 2
/// the paying reserve, 3 the companion's copy, 4 the receiving reserve. The apply's `who` is its argument 0 and `t` its
/// argument 19 (18 before build L, docs/DESIGN-LAYOUT-W3.md: the kind is the apply's seventh argument); the companion's
/// `who` its argument 0 and `j` its argument 13.
const APPLY: usize = 1;
const SETTLE: usize = 3;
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
fn passes(b: &OBuilt, keys: &KeySet) -> bool {
    refused_at(b, keys).is_empty()
}
/// The three places of a `who`.
fn who(p: [i64; 3]) -> Arg {
    bv(&p.iter().flat_map(|x| kpf_protocol::state::sm8(*x)).collect::<Vec<u8>>())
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
/// What a transaction pays the network: its inputs less its outputs.
fn fee_of(sg: &OSigned) -> i64 {
    sg.entries.iter().map(|e| e.amount as i64).sum::<i64>() - sg.tx.outputs.iter().map(|o| o.value as i64).sum::<i64>()
}
/// A, long behind `ra` (its row `rowa`), against `lb` short behind `rb` (its row `rowb`), `n` units at `x`, the plain
/// book: the position and both reserves after their takes (`auditIR17_both_behind.rs`'s `both_at`).
#[allow(clippy::too_many_arguments)]
fn both_at(w: &W, ra: &Opened, rowa: usize, rb: &Opened, lb: &Keypair, rowb: usize, n: i64, x: i64) -> (OLive<Either>, Opened, Opened) {
    let (tb_, daa) = book(w, None);
    let long = place(w, &order(tb_, &w.a, Some(ra), 1, n, x, 0), daa);
    let short = place(w, &order(tb_, lb, Some(rb), 2, n, x, 0), daa);
    let (t1, t2) = (w.take(false, 0), w.take(false, 1));
    let ba = Behind { reserve: &ra.r, seed: ra.seed, row: rowa, take: &t1 };
    let bb = Behind { reserve: &rb.r, seed: rb.seed, row: rowb, take: &t2 };
    let f = coin(&w.f, w.k());
    let (bt, mb) = eb::match_behind(&w.lib, &w.tpl(), &long, &short, Some(&ba), Some(&bb), &w.script("KpfOrderMatchBehind"), n, x, w.payer(&w.f, &f)).expect("a match of two sides behind");
    let sg = ok("a match of two sides behind", &bt, &w.keys);
    let pos = find(w, &sg, &mb.m.position.hash(), mb.m.position.clone(), 6_000);
    let a = mb.a.expect("A's reserve took the leg");
    let b = mb.b.expect("the short's reserve took the leg");
    (pos, Opened { r: find(w, &sg, &a.hash(), a, 6_000), seed: ra.seed }, Opened { r: find(w, &sg, &b.hash(), b, 6_000), seed: rb.seed })
}

// ---------------------------------------------------------------- IR19-1

/// IR19-1 (corrected). `KpfBiStateBehind` takes the form of the terms and the leg (201 bytes, 219 with a fee) of a part
/// alone: every other statement shows the terms and the root (122 bytes), so no end writes a note whose root is a leg's
/// bytes. The book: A long 10 at 10 in the position with 10 KAS, B short behind R (100 KAS); at the true 12 B lost 20.
/// B's own close (kind 4) as the builder writes it is taken; the same close shown the leg, with its honest note or with
/// the note the review found (the leg's first 32 bytes for its root), is refused; so are A's own close and A's plain mark
/// shown the leg; A's part shown the leg is taken, and shown the root refused (`auditP2_part_behind.rs`).
#[test]
fn ir19_1_a_close_with_its_leg_for_a_form_is_refused() {
    let w = world();
    let n = 10 * SC;
    let x = 12 * P10 / 10;
    let r0 = open(&w, &w.b, 100 * KAS);
    let (pos, r) = facing(&w, None, &r0, &w.b, 0, &w.a, 1, 10 * KAS, n, P10);
    let script = w.script("KpfBiStateBehind");
    let held = pos.value as i64;
    assert_eq!(pos.s.end_shows(KIND_POSITION_CLOSE, SIDE_B, &[x], T0, held), None, "B's note asks its own reserve: nothing shown");
    let leg = pos.s.x.leg_bytes_at(0);
    let form = [pos.s.x.terms(), leg.clone()].concat();
    assert_eq!(form.len(), 201);
    let f = coin(&w.b, w.k());
    let (b0, st, tk, e) = eb::end_behind_at(&w.lib, &pos, &script, KIND_POSITION_CLOSE, SIDE_B, &[x], T0, w.payer(&w.b, &f)).expect("B's close");
    ok("B's close as the builder writes it (the terms and the root)", &b0, &w.keys);
    assert_eq!((e.note.side, e.note.asked, e.note.root), (SIDE_B, 20 * KAS, pos.s.x.legs_root()), "B's note asks R 20 for A");
    // (Since build L the form is typed 122 bytes: a form of 201 is refused as the transaction is signed.)
    assert!(with_arg(&b0, 1, 10, bv(&form)).sign(&w.keys).is_err(), "B's close, its honest note, shown the leg");
    // The note with the leg's first 32 bytes for its root, as the form of 201 bytes wrote it before: refused either way.
    let mut bad = [0u8; 32];
    bad.copy_from_slice(&leg[..32]);
    let dead = EitherNote { root: bad, ..e.note };
    let mut ob = st.outs.bytes();
    ob[1..33].copy_from_slice(&dead.hash());
    let st2 = Statement { outs: Outs::read_249(&ob).expect("the outputs"), ..st };
    let f = coin(&w.b, w.k());
    let b1 = eb::state_behind_note(&w.lib, &pos, &script, &st2, &tk.said(), e.note.side, e.note.asked, None, None, w.payer(&w.b, &f)).expect("built");
    refused("that note with the form of 122 bytes (the terms and the root)", &b1, &w.keys);
    assert!(with_arg(&b1, 1, 10, bv(&form)).sign(&w.keys).is_err(), "that note with the form of 201 bytes (the terms and the leg): review IR19-1");
    // A's own close at 12 (A won; its note asks R): shown the leg, refused.
    let shows = pos.s.end_shows(KIND_POSITION_CLOSE, SIDE_A, &[x], T0, held);
    let f = coin(&w.a, w.k());
    let (ba, ..) = match shows {
        Some(_) => eb::end_behind_shown(&w.lib, &pos, &r.r, &script, KIND_POSITION_CLOSE, SIDE_A, &[x], T0, w.payer(&w.a, &f)),
        None => eb::end_behind_at(&w.lib, &pos, &script, KIND_POSITION_CLOSE, SIDE_A, &[x], T0, w.payer(&w.a, &f)),
    }
    .expect("A's close");
    ok("A's close as the builder writes it", &ba, &w.keys);
    assert!(with_arg(&ba, 1, 10, bv(&form)).sign(&w.keys).is_err(), "A's close shown the leg");
    // A's plain mark at 12 (no cut): shown the leg, refused; A's part: shown the leg, taken.
    let shown = pos.s.mark_shows(SIDE_A, x, T0, held).map(|_| &r.r);
    let f = coin(&w.a, w.k());
    let (bm, ..) = eb::part_behind(&w.lib, &pos, &script, SIDE_A, 0, 0, x, T0, shown, w.payer(&w.a, &f)).expect("A's plain mark");
    ok("A's plain mark as the builder writes it (the root)", &bm, &w.keys);
    assert!(with_arg(&bm, 1, 10, bv(&form)).sign(&w.keys).is_err(), "A's plain mark shown the leg");
    let f = coin(&w.a, w.k());
    let (bp, ..) = eb::part_behind(&w.lib, &pos, &script, SIDE_A, 0, 4 * SC, x, T0, shown, w.payer(&w.a, &f)).expect("A's part");
    ok("A's part as the builder writes it (the root: the cut is in the row, docs/DESIGN-LAYOUT-W3.md 3.1)", &bp, &w.keys);
    assert!(with_arg(&bp, 1, 10, bv(&form)).sign(&w.keys).is_err(), "A's part shown the leg");
}

// ---------------------------------------------------------------- IR19-3

/// IR19-3 (corrected). A part cuts at least the least, as a mark settles at least the least gain: the tolerance's share
/// of the leg (u at least n g / 10,000) and a piece worth 0.2 KAS at the price stated (`bilateral::part_least_refusal`),
/// refused by `KpfBiStateBehind` (and `KpfBiState`). The book: A long 10 at 10 in the position with 30 KAS against B short
/// behind W (100 KAS), the market at 10, the tolerance 50 basis points: the least is 0.05 of a unit (5,000,000 base
/// units, worth 0.5 KAS). B's part of one base unit, and of the least less one, are refused by the model and at the
/// engine; of the least, at the entry with no gain, stated, RIGHT and applied (A paid its margin on it, 0.15 KAS). So a
/// side behind that ends the other side's ticket by parts cuts its own leg by at least 0.5 % each time: after 332 rounds
/// (a day of its own times at 10 DAA a second) at most 19 % of it is left. At a price of 1 KAS the 0.2 KAS is the larger:
/// 0.2 of a unit.
#[test]
fn ir19_3_a_part_below_the_least_is_refused() {
    let w = world();
    let n = 10 * SC;
    let r0 = open(&w, &w.b, 100 * KAS);
    let (pos, r) = facing(&w, None, &r0, &w.b, 0, &w.a, 1, 30 * KAS, n, P10);
    let held = pos.value as i64;
    let g = pos.s.x.t.g_bps;
    assert_eq!(g, 50, "the tolerance of the book");
    let least = (n * g + 9_999) / 10_000;
    assert_eq!(least, 5_000_000, "0.05 of a unit");
    assert!(pos.s.marked_by(SIDE_B, 0, P10, T0, held, None).is_err(), "B's plain mark with no gain is refused (the least gain)");
    for u in [1, least - 1] {
        assert!(pos.s.parted_by(SIDE_B, 0, u, P10, T0, held, None).is_err(), "B's part of {u} base units is refused by the model");
        let rows = pos.s.x.trace_without_at(&[P10], 0, T0);
        let (b, _) = forged(&w, &pos, &[&r.r], SIDE_B, 0, u, rows, T0, false);
        refused(&format!("KpfBiStateBehind of B's part of {u} base units"), &b, &w.keys);
    }
    let s = part(&w, &pos, &[&r.r], SIDE_B, 0, least, P10, T0);
    assert_eq!((s.m.gain, s.m.paid), (0, 15_000_000), "nothing moves; A's margin on the cut, 30 x 0.005");
    assert!(s.on.mark_end_right(&s.tk, &s.st.s.stater_key, &s.st.s.outs, s.st.s.held), "its end is RIGHT");
    let q = disputed(&w, &s, &w.a, 0);
    let (b, right) = answer_end(&w, &q, &s, None);
    assert!(right);
    ok("its end answered RIGHT", &b, &w.keys);
    let af = applied(&w, &s);
    assert!(af.ma.whole);
    assert_eq!((af.pos.s.x.legs[0].size, af.pos.s.x.a_margin), (n - least, 30 * KAS - 15_000_000));
    assert_eq!(paid_to(&af.sg, &xk(&w.a)), 15_000_000, "the apply pays A its margin on the cut");
    let st_fee = fee_of(&ok("the least part stated again, for its fee", &eb::part_behind(&w.lib, &pos, &w.script("KpfBiStateBehind"), SIDE_B, 0, least, P10, T0, None, w.payer(&w.b, &coin(&w.b, w.k()))).expect("a part").0, &w.keys));
    println!("a part of a side behind: its statement {st_fee} sompi, its apply with one reserve, paying the side in the position, {} sompi, at the relay floor", fee_of(&af.sg));
    // The rounds: at most (1 - g) of the leg left after each.
    let left = (0..332).fold(1.0f64, |l, _| l * (1.0 - g as f64 / 10_000.0));
    assert!(left < 0.19, "{left}");
    // The 0.2 KAS: at 1 KAS a unit, the tolerance's share (0.05 of a unit) is worth 0.05 KAS: the least is 0.2 of a unit.
    let l = pos.s.x.legs[0];
    let x1 = P10 / 10;
    let refused_at = |u: i64, x: i64| part_least_refusal(worth(u, x, l.scale), worth(l.size, x, l.scale), g).is_some();
    assert!(refused_at(20_000_000 - 1, x1) && !refused_at(20_000_000, x1));
    assert!(refused_at(least - 1, P10) && !refused_at(least, P10));
    println!("the least part of 10 units at 10: {least} base units; a day of least parts leaves at most {:.1} % of the leg", left * 100.0);
}

// ---------------------------------------------------------------- IR19-4

/// IR19-4 (corrected), and IR19-5's piece whose notional rounds, at the engine. 10 units and 7 base units entered at
/// 10.00000003, 4 units and 3 base units cut at 12.00000007, closed at 13.00000011; in cell (a) either way round and in
/// cell (c) with a fee the short pays (49.97 basis points a day), ten days and five ticks on. The engine takes each
/// reserve as the model writes it (the short's piece rounded up into its basis); after the close every row is empty and
/// every floor nothing, and a short's reserve keeps a sompi or two of basis (high, never low). Its owner's withdrawal
/// (`KpfResWithdrawBilateral`), where no row keeps a unit and it owes nothing, keeps nothing of that basis: the owner
/// takes all the reserve holds, at the engine. As built it kept the basis: all of it was refused, every sompi of it
/// stranded.
#[test]
fn ir19_4_the_owner_takes_the_sompi_of_basis_no_row_keeps() {
    let w = world();
    let n = 10 * SC + 7;
    let e = P10 + 3;
    let u = 4 * SC + 3;
    let x = 12 * P10 / 10 + 7;
    let xc = 13 * P10 / 10 + 11;
    let mut left = vec![];
    // Cell a: A long in the position, R short behind B.
    let r0 = open(&w, &w.b, 100 * KAS);
    let (pos, r) = facing(&w, None, &r0, &w.b, 0, &w.a, 1, 10 * KAS, n, e);
    let s = part(&w, &pos, &[&r.r], SIDE_A, 0, u, x, T0);
    let af = applied(&w, &s);
    assert!(af.ma.whole, "{:?}", af.ma.why);
    let wu = worth(u, x, SC);
    let up = if (u % SC) * (x % SC) % SC != 0 { 1 } else { 0 };
    assert_eq!(up, 1, "the piece's notional rounds");
    assert_eq!(af.r(SIDE_B).s.basis, s.r(SIDE_B).s.basis - af.ma.moved.abs() + wu + up, "R short: the piece's notional out of its basis rounded up");
    let (rs, _) = closed(&w, &af.pos, &[af.r(SIDE_B)], SIDE_A, xc, T0 + 2_700);
    left.push(("cell a, R short", rs[1].clone().unwrap()));
    // Cell a the other way round: B short in the position, RA long behind A.
    let r0 = open(&w, &w.a, 100 * KAS);
    let (pos, r) = facing(&w, None, &r0, &w.a, 0, &w.b, 2, 20 * KAS, n, e);
    let s = part(&w, &pos, &[&r.r], SIDE_B, 0, u, 8 * P10 / 10 + 7, T0);
    let af = applied(&w, &s);
    assert!(af.ma.whole, "{:?}", af.ma.why);
    let (rs, _) = closed(&w, &af.pos, &[af.r(SIDE_A)], SIDE_B, 7 * P10 / 10 + 11, T0 + 2_700);
    left.push(("cell a, RA long", rs[0].clone().unwrap()));
    // Cell c, a fee the short pays, ten days and five ticks on.
    let (pos, ra, rb) = both(&w, Some(-4_997), 300 * KAS, 300 * KAS, n, e);
    let t = CLOCK + 10 * DAY + 4_400;
    let s = part(&w, &pos, &[&ra.r, &rb.r], SIDE_A, 0, u, x, t);
    let af = applied(&w, &s);
    assert!(af.ma.whole, "{:?}", af.ma.why);
    let (rs, _) = closed(&w, &af.pos, &[af.r(SIDE_A), af.r(SIDE_B)], SIDE_B, xc, t + 2_700);
    left.push(("cell c, RA long", rs[0].clone().unwrap()));
    left.push(("cell c, RB short paying the fee", rs[1].clone().unwrap()));
    let mut kept_any = 0;
    for (what, r) in &left {
        let s = &r.s;
        println!("{what}: after the part and the close, basis {} sompi, floors {} sompi, held {} sompi", s.basis, s.floors(), s.held);
        assert!(s.rows.iter().all(|x| x.gross == 0 && x.net == 0), "{what}: every row empty");
        assert_eq!(s.floors(), 0, "{what}: no floor");
        assert!((0..=40).contains(&s.basis), "{what}: the basis high by a few sompi at the most, never low: {}", s.basis);
        kept_any += (s.basis > 0) as i32;
        // As built the owner's withdrawal kept the basis; now, no row keeping a unit, it keeps nothing.
        assert_eq!(kept(s), Some(s.basis.max(0)), "{what}: what a reserve with legs keeps counts the basis");
        let f = coin(&w.f, w.k());
        let (b, next) = eb::withdraw_behind(&w.lib, r, &w.script("KpfResWithdrawBilateral"), s.held, w.payer(&w.f, &f)).expect("all it holds withdrawn");
        let sg = ok(&format!("{what}: the owner withdraws all the reserve holds, its basis {} sompi", s.basis), &b, &w.keys);
        assert_eq!(w.stack_of("KpfResWithdrawBilateral", &sg), RW_STACK, "the withdrawal's deepest stack");
        assert_eq!(next.held, 0);
    }
    assert!(kept_any > 0, "some reserve kept a sompi or more of basis with no leg: its owner now takes it");
}

// ---------------------------------------------------------------- the companion with a cut

/// Of the 64 outputs an applier could write for the part `s` of both behind (the position the part names, the one a
/// plain mark of the same row names, the position given back, as the statement bound it; each reserve with the piece
/// out, applied as a plain mark (the piece left in), as it was, a sompi more), the ones the engine takes, named.
/// `swapped` shows the receiving reserve to the apply as the payer and the paying one to the companion.
fn taken_of_64(w: &W, s: &Stated, swapped: bool) -> (bool, Vec<String>) {
    let (script, settle) = (w.script("KpfBiApplyWithdrawBehind"), w.script("KpfResSettleBilateral"));
    let t0 = s.st.s.t0;
    let u = s.tk.cut();
    let (ra, rb) = (s.r(SIDE_A), s.r(SIDE_B));
    let qr = mark_payer(&s.on, &s.tk, t0);
    let (r, wr) = if qr == SIDE_A { (ra, rb) } else { (rb, ra) };
    let mb = mark_applied_both(&s.on, &s.tk, &s.st.s, &ra.s, &rb.s).expect("the model");
    assert_eq!(mb.ma.reserve.sid, r.s.sid, "the paying reserve is the side whose whole gain is below nothing");
    let (l, f, row) = (s.on.x.legs[0], s.on.x.fee_of(0), s.tk.rows[0]);
    // (The paying reserve's arithmetic where it holds more, so that it is the applied state even where it would give back.)
    let rich = Reserve { held: r.s.held + 1_000 * KAS, ..r.s };
    // (Since build L the row's second chain carries the cut: a plain mark's arithmetic reads the uncut chain.)
    let h0 = s.on.x.trace_cut_at(&[row.a], t0, None)[0].h;
    let arith = |cut: i64| {
        let h = if cut == 0 { h0 } else { row.h };
        let (after, gq) = mark_test_cut(&rich, qr, &l, f.as_ref(), t0, mb.ma.row, row.a, row.gain, &h, cut).expect("the paying reserve's arithmetic");
        (Reserve { held: after.held - 1_000 * KAS, ..after }, gq)
    };
    let ((r_part, gq), (r_mark, _)) = (arith(u), arith(0));
    let (w_part, gw) = mark_settle_cut(&wr.s, 3 - qr, &l, f.as_ref(), t0, mb.settled_row, row.a, u).expect("the receiving reserve's arithmetic");
    let (w_mark, _) = mark_settle_cut(&wr.s, 3 - qr, &l, f.as_ref(), t0, mb.settled_row, row.a, 0).expect("the receiving reserve's arithmetic, no cut");
    assert_eq!(gq + gw, 0, "what the one pays the other is paid");
    let plain = s.on.mark_next(s.tk.side, s.tk.amount, &s.tk.rows, s.st.s.held).expect("a plain mark's position").next;
    // (`whole` only says which position the builder writes: the part's own outputs, else the position given.)
    let positions: [(bool, Either, &str); 4] = [(true, s.m.next.clone(), "the position the part names"), (false, plain, "the position a plain mark names"), (false, mark_given_back(&s.on, s.tk.side, t0), "the position given back"), (false, s.on.clone(), "the position as the statement bound it")];
    let states = |x: &Reserve, part: Reserve, mark: Reserve, moved: i64| [(part, moved, "the piece out"), (mark, moved, "applied as a plain mark"), (*x, 0, "as it was"), (Reserve { held: x.held + 1, ..*x }, 1, "a sompi more")];
    let (paying, receiving) = (states(&r.s, r_part, r_mark, gq), states(&wr.s, w_part, w_mark, gw));
    let (shown, shown_row, shown_set, other, other_row, other_set) = if swapped { (wr, mb.settled_row, &receiving, r, mb.ma.row, &paying) } else { (r, mb.ma.row, &paying, wr, mb.settled_row, &receiving) };
    let mut taken = vec![];
    for (pw, p, pn) in &positions {
        for (rr, rm, rn) in shown_set.iter() {
            for (ww, wm, wn) in other_set.iter() {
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

/// Checked: review IR17's disagreement attacks on the companion, run again with a cut. A long 10 at 10 behind RA, B
/// short behind RB. In four books (A parts 4 at 12 and RB pays 20; B parts 3 at 7 and RA pays 30; a fee the long pays,
/// B parts 4 at 8 ten days on and RA pays 25; A, which lost, parts 4 at 8 and its own RA pays 20), each where the paying
/// reserve pays and where it does not (given back), each shown as the builder shows them and the other way round: of
/// the 64 outputs an applier could write, exactly the one the paying reserve's test says is taken the builder's way (the
/// part's position with the piece out of both reserves, or the position given back with both as they were), and none
/// the other way round. A plain mark's arithmetic (the piece left in a reserve) and a plain mark's position are taken
/// in no combination. Then, on a fee leg: the reserves' inputs swapped (taken, the same outputs), the outputs under the
/// id reordered (refused), the apply's `t` elsewhere (refused at the apply), the companion's `j` at the paying reserve
/// (refused at the companion alone). And a part with a whole gain of nothing (A parts 4 at the entry, no fee, which the
/// model states: a part asks no least gain): either reserve may be shown as the payer, each reserve is written the same
/// state either way, no coin moves.
#[test]
fn ir19_checked_the_companion_and_the_apply_never_disagree_with_a_cut() {
    let w = world();
    let n = 10 * SC;
    let t10 = CLOCK + 10 * DAY;
    // (the book, the fee book, the stater, its cut, its price, its time, the paying side, what it holds where it does not pay)
    let books: [(&str, Option<i64>, i64, i64, i64, i64, i64, i64); 4] = [
        ("A parts 4 at 12", None, SIDE_A, 4 * SC, 12 * P10 / 10, T0, SIDE_B, 22),
        ("B parts 3 at 7", None, SIDE_B, 3 * SC, 7 * P10 / 10, T0, SIDE_A, 31),
        ("the long pays 50 bp a day, B parts 4 at 8", Some(5_000), SIDE_B, 4 * SC, 8 * P10 / 10, t10, SIDE_A, 30),
        ("A, which lost, parts 4 at 8 (its own reserve pays)", None, SIDE_A, 4 * SC, 8 * P10 / 10, T0, SIDE_A, 21),
    ];
    let mut counted = 0;
    for (what, k, stater, u, x, t, payer, low) in books {
        for pays in [true, false] {
            let held = if pays { 200 } else { low };
            let (ha, hb) = if payer == SIDE_A { (held, 200) } else { (200, held) };
            let (pos, ra, rb) = both(&w, k, ha * KAS, hb * KAS, n, P10);
            let s = part(&w, &pos, &[&ra.r, &rb.r], stater, 0, u, x, t);
            for swapped in [false, true] {
                let (whole, taken) = taken_of_64(&w, &s, swapped);
                println!("{what}, {held} KAS in the paying reserve ({}), {}: {} of 64 taken {taken:?}", if whole { "pays" } else { "given back" }, if swapped { "the receiving reserve shown as the payer" } else { "as the builder shows them" }, taken.len());
                assert_eq!(whole, pays, "{what}, {held} KAS: the model's verdict");
                if swapped {
                    assert!(taken.is_empty(), "{what}, {held} KAS: shown the other way round, none is taken: {taken:?}");
                } else {
                    let want = if whole { "the position the part names, the apply's reserve the piece out, the companion's the piece out" } else { "the position given back, the apply's reserve as it was, the companion's as it was" };
                    assert_eq!(taken, vec![want.to_string()], "{what}, {held} KAS: exactly the one the paying reserve's test says");
                }
                counted += 1;
            }
        }
    }
    assert_eq!(counted, 16);
    // Orders and places, on a fee leg the short pays: A parts 4 at 12 ten days on (RB pays 25).
    let (script, settle) = (w.script("KpfBiApplyWithdrawBehind"), w.script("KpfResSettleBilateral"));
    let (pos, ra, rb) = both(&w, Some(-5_000), 200 * KAS, 200 * KAS, n, P10);
    let s = part(&w, &pos, &[&ra.r, &rb.r], SIDE_A, 0, 4 * SC, 12 * P10 / 10, t10);
    let f = coin(&w.f, w.k());
    let (b, mb) = eb::apply_mark_both(&w.lib, &s.st, &s.on, &s.tk, s.r(SIDE_A), s.r(SIDE_B), &script, &settle, w.payer(&w.f, &f)).expect("an apply");
    assert!(mb.ma.whole && mb.ma.moved == -25 * KAS, "RB pays A's 20 and the 5 of fee");
    let sg = ok("as the model writes it", &b, &w.keys);
    let mut b2 = b.clone();
    swap_inputs(&mut b2, 2, 4);
    b2 = with_arg(&b2, APPLY, 0, who([0, 4, 4]));
    b2 = with_arg(&b2, SETTLE, 0, who([2, 2, 2]));
    let sg2 = ok("the reserves' inputs swapped", &b2, &w.keys);
    for i in 0..5 {
        assert_eq!((&sg2.tx.outputs[i].script_public_key, sg2.tx.outputs[i].value), (&sg.tx.outputs[i].script_public_key, sg.tx.outputs[i].value), "output {i}: the same");
    }
    for (i, j, what) in [(2usize, 4usize, "the two reserves"), (0, 2, "the position and the paying reserve"), (0, 4, "the position and the receiving reserve")] {
        let mut c = b.clone();
        swap_outputs(&mut c, i, j);
        assert!(!refused_at(&c, &w.keys).is_empty(), "{what} in each other's place: refused");
    }
    for t in [0i64, 1, 2, 4, 5] {
        let c = with_arg(&b, APPLY, T_AT, kpf_protocol::tx::iv(t));
        assert!(refused_at(&c, &w.keys).contains(&APPLY), "t at input {t}: refused at the apply");
    }
    let c = with_arg(&b, SETTLE, J_AT, kpf_protocol::tx::iv(2));
    assert_eq!(refused_at(&c, &w.keys), vec![SETTLE], "the companion's j at the paying reserve: refused at the companion alone");
    // A whole gain of nothing: A parts 4 at the entry.
    let (pos, ra, rb) = both(&w, None, 200 * KAS, 200 * KAS, n, P10);
    let s = part(&w, &pos, &[&ra.r, &rb.r], SIDE_A, 0, 4 * SC, P10, T0);
    assert_eq!(s.tk.rows[0].gain, 0);
    let mb = mark_applied_both(&s.on, &s.tk, &s.st.s, &s.r(SIDE_A).s, &s.r(SIDE_B).s).expect("the model");
    assert!(mb.ma.whole && mb.ma.moved == 0 && mb.settled_moved == 0);
    let (rp, rw) = if mb.ma.reserve.sid == s.r(SIDE_A).s.sid { (s.r(SIDE_A), s.r(SIDE_B)) } else { (s.r(SIDE_B), s.r(SIDE_A)) };
    let f = coin(&w.f, w.k());
    let s1 = ok("the model's payer shown", &eb::apply_mark_both_as(&w.lib, &s.st, &s.on, &s.tk, rp, rw, &script, &settle, &mb, w.payer(&w.f, &f)).expect("built"), &w.keys);
    let swapped = MarkBoth { ma: MarkApplied { reserve: mb.settled, row: mb.settled_row, moved: 0, ..mb.ma.clone() }, settled: mb.ma.reserve, settled_row: mb.ma.row, settled_moved: 0 };
    let f = coin(&w.f, w.k());
    let s2 = ok("the other reserve shown as the payer", &eb::apply_mark_both_as(&w.lib, &s.st, &s.on, &s.tk, rw, rp, &script, &settle, &swapped, w.payer(&w.f, &f)).expect("built"), &w.keys);
    assert_eq!(s1.tx.outputs[0].script_public_key, s2.tx.outputs[0].script_public_key, "the position the same");
    assert_eq!((&s1.tx.outputs[2].script_public_key, &s1.tx.outputs[4].script_public_key), (&s2.tx.outputs[4].script_public_key, &s2.tx.outputs[2].script_public_key), "each reserve the same state either way");
    assert_eq!((mb.ma.reserve.rows[0].gross, mb.settled.rows[0].gross), (6 * SC, 6 * SC), "the piece out of both");
}

// ---------------------------------------------------------------- stacks

/// Checked: the deepest stack of each of the four scripts over every path of a part: cell (a) either way round (A
/// parts, applied and given back, no fee, a fee each side pays with a payment out, a part at a loss), cell (b) (B parts
/// a gain and a loss, a fee each side pays, given back), cell (c) (each stater, no fee and each side paying the fee,
/// applied and given back, a side that lost, IR15's fee beyond the leg's floor with another row of the paying reserve
/// counted, so the companion of side 2 with a fee), the grid step's give-back, and the ends answered RIGHT and WRONG
/// (with a fee, the other way round, below the line, and of the side behind, whose part pays the side in the position:
/// review IR19-2). The deepest stacks are pinned, within the budget of 230.
#[test]
fn ir19_checked_stacks_on_every_path_of_a_part() {
    for (name, len) in [("KpfBiStateBehind", STATE_LEN), ("KpfBiAnswerWithdrawBehind", ANSWER_LEN), ("KpfBiApplyWithdrawBehind", APPLY_LEN), ("KpfResSettleBilateral", SETTLE_LEN), ("KpfResWithdrawBilateral", 2_024)] {
        assert_eq!(tb::code_of(name).expect("pinned").len(), len, "{name}'s size as pinned");
    }
    let w = world();
    let n = 10 * SC;
    let t10 = CLOCK + 10 * DAY;
    let (up, down) = (12 * P10 / 10, 8 * P10 / 10);
    let (mut applied_n, mut back_n) = (0, 0);
    let mut tally = |af: &After| {
        if af.ma.whole {
            applied_n += 1;
        } else {
            back_n += 1;
        }
    };
    // Cell a: A long in the position (its margin m), R short behind B (held h): (fee book, price, time, h, m, amount).
    for (k, x, t, h, m, amount) in [(None, up, T0, 100, 10, 0), (None, up, T0, 22, 10, 0), (Some(-5_000), up, t10, 300, 10, PAY_MIN), (Some(5_000), up, t10, 300, 10, 0), (None, down, T0, 100, 30, 0), (Some(-5_000), down, t10, 300, 40, 0)] {
        let r0 = open(&w, &w.b, h * KAS);
        let (pos, r) = facing(&w, k, &r0, &w.b, 0, &w.a, 1, m * KAS, n, P10);
        let s = part(&w, &pos, &[&r.r], SIDE_A, amount, 4 * SC, x, t);
        tally(&applied(&w, &s));
        if k.is_some() && amount == 0 {
            let q = disputed(&w, &s, &w.b, 0);
            let (b, _) = answer_end(&w, &q, &s, None);
            w.stack_of("KpfBiAnswerWithdrawBehind", &ok("an end of a fee leg answered", &b, &w.keys));
        }
    }
    // Cell a the other way round: B short in the position, RA long behind A.
    for (k, x, t, h) in [(None, down, T0, 100), (Some(5_000), down, t10, 300), (Some(-5_000), down, t10, 300), (None, down, T0, 21)] {
        let r0 = open(&w, &w.a, h * KAS);
        let (pos, r) = facing(&w, k, &r0, &w.a, 0, &w.b, 2, 20 * KAS, n, P10);
        let s = part(&w, &pos, &[&r.r], SIDE_B, 0, 5 * SC, x, t);
        tally(&applied(&w, &s));
        let q = disputed(&w, &s, &w.a, 0);
        let (b, _) = answer_end(&w, &q, &s, None);
        w.stack_of("KpfBiAnswerWithdrawBehind", &ok("an end of side B in the position answered", &b, &w.keys));
    }
    // Cell b: A long in the position with 40 KAS, B short behind W: B parts a gain (down) and a loss (up).
    for (k, x, t, h) in [(None, down, T0, 100), (None, up, T0, 100), (None, up, T0, 22), (Some(-5_000), down, t10, 300), (Some(5_000), down, t10, 300), (Some(-5_000), up, t10, 300), (Some(5_000), up, t10, 300)] {
        let r0 = open(&w, &w.b, h * KAS);
        let (pos, r) = facing(&w, k, &r0, &w.b, 0, &w.a, 1, 40 * KAS, n, P10);
        let s = part(&w, &pos, &[&r.r], SIDE_B, 0, 4 * SC, x, t);
        // (Review IR19-2: the end of a part that pays the side in the position its margin on the cut units.)
        let q = disputed(&w, &s, &w.a, 0);
        let (b, _) = answer_end(&w, &q, &s, None);
        w.stack_of("KpfBiAnswerWithdrawBehind", &ok("an end of the side behind answered", &b, &w.keys));
        let af = applied(&w, &s);
        assert!(!af.ma.whole || af.sg.tx.outputs.len() > 4, "applied, the side in the position is paid");
        tally(&af);
    }
    // Cell c: (fee book, stater, price, time, RA, RB).
    for (k, stater, x, t, ha, hb) in [
        (None, SIDE_A, up, T0, 300, 300),
        (None, SIDE_B, down, T0, 300, 300),
        (Some(-5_000), SIDE_A, up, t10, 300, 300),
        (Some(5_000), SIDE_A, up, t10, 300, 300),
        (Some(-5_000), SIDE_B, down, t10, 300, 300),
        (Some(5_000), SIDE_B, down, t10, 300, 300),
        (None, SIDE_A, up, T0, 300, 22),
        (Some(5_000), SIDE_B, down, t10, 30, 300),
        (Some(-5_000), SIDE_A, up, t10, 300, 30),
        (None, SIDE_B, down, T0, 21, 300),
        (None, SIDE_A, down, T0, 300, 300),
        (Some(-5_000), SIDE_B, up, t10, 300, 300),
    ] {
        let (pos, ra, rb) = both(&w, k, ha * KAS, hb * KAS, n, P10);
        let s = part(&w, &pos, &[&ra.r, &rb.r], stater, 0, 4 * SC, x, t);
        tally(&applied(&w, &s));
    }
    // IR15's fee beyond the leg's floor, B the stater: A pays 50 bp a day for 100 days (50 KAS); RA backs another long
    // leg of the market in the same row, so its test counts it.
    let (pos, ra, rb) = both(&w, Some(5_000), 600 * KAS, 300 * KAS, n, P10);
    let rc = open(&w, &w.c, 300 * KAS);
    let (_, ra2, _) = both_at(&w, &ra, 0, &rc, &w.c, 0, n, P10);
    let s = part(&w, &pos, &[&ra2.r, &rb.r], SIDE_B, 0, 4 * SC, P10, CLOCK + 100 * DAY);
    let af = applied(&w, &s);
    assert!(af.ma.whole && af.ma.moved == -50 * KAS, "RA pays B's 50 of fee: {:?}", af.ma.why);
    tally(&af);
    // The grid step's give-back of a part, no reserve shown.
    let (pos, ra, rb) = both(&w, None, 300 * KAS, 300 * KAS, n, P10);
    let s = part(&w, &pos, &[&ra.r, &rb.r], SIDE_B, 0, 4 * SC, down, T0);
    let f = coin(&w.d, w.k());
    let sg = ok("the grid step's give-back of a part", &eb::give_back_mark(&w.lib, &s.st, &s.on, &s.tk, &w.script("KpfBiApplyWithdrawBehind"), xk(&w.d), w.payer(&w.d, &f)).expect("built"), &w.keys);
    w.stack_of("KpfBiApplyWithdrawBehind", &sg);
    // A part of both behind with a fee, its end answered.
    let (pos, ra, rb) = both(&w, Some(5_000), 300 * KAS, 300 * KAS, n, P10);
    let s = part(&w, &pos, &[&ra.r, &rb.r], SIDE_B, 0, 4 * SC, down, t10);
    let q = disputed(&w, &s, &w.a, 0);
    let (b, _) = answer_end(&w, &q, &s, None);
    w.stack_of("KpfBiAnswerWithdrawBehind", &ok("an end of both behind answered", &b, &w.keys));
    let most = w.most.borrow().clone();
    println!("{applied_n} applied, {back_n} given back; the deepest stacks, of 244 (budget {BUDGET}): {most:?}");
    assert!(applied_n >= 20 && back_n >= 5, "{applied_n} {back_n}");
    assert_eq!(most["KpfBiStateBehind"], STATE_STACK, "the statement");
    assert_eq!(most["KpfBiAnswerWithdrawBehind"], ANSWER_STACK, "the end");
    assert_eq!(most["KpfBiApplyWithdrawBehind"], APPLY_STACK, "the apply");
    assert_eq!(most["KpfResSettleBilateral"], SETTLE_STACK, "the companion");
}

// ---------------------------------------------------------------- decision 4: a lied part at the engine

/// Cell (c), A long behind RA (200 KAS) and B short behind RB (200 KAS), 10 at 10, the truth 10: A's part of `u` at `x`
/// applied undisputed; RA's owner withdraws at once all its reserve lets go; B closes what stays at the truth. What RA's
/// owner withdrew at once, what it ends with over its 200, and the part's bond.
fn part_then_truth_c(w: &W, u: i64, x: i64) -> (i64, i64, i64) {
    let n = 10 * SC;
    let (pos, ra, rb) = both(w, None, 200 * KAS, 200 * KAS, n, P10);
    let s = part(w, &pos, &[&ra.r, &rb.r], SIDE_A, 0, u, x, T0);
    let af = applied(w, &s);
    assert!(af.ma.whole, "{:?}", af.ma.why);
    let r1 = af.r(SIDE_A).clone();
    let most = r1.s.held - kept(&r1.s).expect("RA's keep").max(r1.s.floors());
    let f = coin(&w.a, w.k());
    let (b, next) = eb::withdraw_behind(&w.lib, &r1, &w.script("KpfResWithdrawBilateral"), most, w.payer(&w.a, &f)).expect("RA's owner withdraws");
    let sg = ok("RA's owner withdraws all its reserve lets go", &b, &w.keys);
    assert_eq!(sg.tx.outputs.last().expect("an output").value as i64, most, "the owner paid at the last output");
    let r2 = find(w, &sg, &next.hash(), next, (T0 + 1_000) as u64);
    let (rs, _) = closed(w, &af.pos, &[&r2, af.r(SIDE_B)], SIDE_B, P10, T0 + 2_700);
    let fin = rs[0].as_ref().unwrap().s;
    assert!(fin.rows.iter().all(|x| x.gross == 0), "RA backs nothing after");
    (most, most + fin.held - 200 * KAS, s.st.s.bond)
}

/// Checked (decision 4, at the engine; the page's cell (c) and (b) numbers were computed). Cell (c): A lies at 13 where
/// the truth is 10 and parts u of its 10 units, undisputed (its bond twice the 30 it asks of RB at 10 %: 6 KAS); RA's
/// owner withdraws at once all its reserve lets go, and B closes what stays at the truth. Against the same part at the
/// truth, RA's owner withdraws at once exactly the lie's move on the cut units more (3 KAS a unit), and ends that much
/// richer: 15 KAS with 5 cut, 27 with 9, 29.99999997 with a base unit left; A's lied close at 13 takes 30 at the same
/// bond. Cell (b): A long in the position with 10 KAS, B short behind W (100 KAS); B's part of 9 at the lowest price its
/// end allows (A at its line on the whole leg, 9.42408377): W ends the lie's move on the 9 cut units richer (5.18 KAS)
/// at a bond of 1 KAS, where B's lied close of the same position at 9 takes A's whole 10 at the same bond.
#[test]
fn ir19_checked_a_lied_part_takes_the_lie_on_the_cut_units_and_no_more() {
    let w = world();
    let n = 10 * SC;
    let lie = 13 * P10 / 10;
    // (Every flow ends with the side's least of the position, 1 KAS, back in its reserve less a note's least: 0.8 KAS.)
    let back = BEHIND_LEAST - kpf_protocol::reserve::NOTE_MIN;
    for (u, want) in [(5 * SC, 15 * KAS), (9 * SC, 27 * KAS), (n - 1, 30 * KAS - 3)] {
        let (most_lie, net_lie, bond) = part_then_truth_c(&w, u, lie);
        let (most_true, net_true, _) = part_then_truth_c(&w, u, P10);
        let gain = net_lie - net_true;
        println!("cell c, {u} of {n} cut at 13: RA's owner withdraws at once {most_lie} (at the truth {most_true}); it ends {gain} richer than at the truth; the bond {bond}; break-even {:.4}", gain as f64 / (gain + bond) as f64);
        assert_eq!(net_true, back, "a true part and a true close: nothing gained but the side's least back");
        assert_eq!(bond, 6 * KAS, "the bond: twice the 30 it asks of RB at 10 %");
        assert_eq!(most_lie - most_true, want, "withdrawn at once: the lie's move on the cut units more");
        assert_eq!(gain, want, "the lie's move on the cut units, kept");
    }
    // A's lied close at 13, for the comparison: 30 more than its close at the truth, at the same bond.
    let lied_close = |x: i64| {
        let (pos, ra, rb) = both(&w, None, 200 * KAS, 200 * KAS, n, P10);
        let (rs, _) = closed(&w, &pos, &[&ra.r, &rb.r], SIDE_A, x, T0);
        rs[0].as_ref().unwrap().s.held
    };
    assert_eq!(lied_close(lie) - lied_close(P10), 30 * KAS, "a lied close at 13 takes 30");
    // Cell b: B's part of 9 at `p` applied, A's close of what stays at the truth: what W ends with over its 100.
    let cell_b = |p: i64| {
        let r0 = open(&w, &w.b, 100 * KAS);
        let (pos, r) = facing(&w, None, &r0, &w.b, 0, &w.a, 1, 10 * KAS, n, P10);
        let s = part(&w, &pos, &[&r.r], SIDE_B, 0, 9 * SC, p, T0);
        let af = applied(&w, &s);
        assert!(af.ma.whole);
        let (rs, _) = closed(&w, &af.pos, &[af.r(SIDE_B)], SIDE_A, P10, T0 + 2_700);
        (rs[1].as_ref().unwrap().s.held - 100 * KAS, s.st.s.bond)
    };
    let r0 = open(&w, &w.b, 100 * KAS);
    let (pos, _) = facing(&w, None, &r0, &w.b, 0, &w.a, 1, 10 * KAS, n, P10);
    let held = pos.value as i64;
    let p = (942_408_300..942_408_500).find(|c| pos.s.parted_by(SIDE_B, 0, 9 * SC, *c, T0, held, None).is_ok()).expect("B's lowest price");
    assert_eq!(p, 942_408_377, "A's line on the whole leg");
    let ((net_lie, bond), (net_true, _)) = (cell_b(p), cell_b(P10));
    let gain = net_lie - net_true;
    let cut_lie = worth(9 * SC, P10, SC) - worth(9 * SC, p, SC);
    println!("cell b, B's part of 9 at {p}: W ends {gain} richer than at the truth (the lie on the 9 cut units {cut_lie}); the bond {bond}; break-even {:.4}", gain as f64 / (gain + bond) as f64);
    assert_eq!(bond, KAS, "the bond of a side behind's part that asks nothing of another's reserve");
    assert_eq!(gain, cut_lie, "the lie's move on the cut units");
    let close_b = |x: i64| {
        let r0 = open(&w, &w.b, 100 * KAS);
        let (pos, r) = facing(&w, None, &r0, &w.b, 0, &w.a, 1, 10 * KAS, n, P10);
        let (rs, _) = closed(&w, &pos, &[&r.r], SIDE_B, x, T0);
        rs[1].as_ref().unwrap().s.held
    };
    assert_eq!(close_b(9 * P10 / 10) - close_b(P10), 10 * KAS, "B's lied close at 9 takes A's whole 10");
}

// ---------------------------------------------------------------- decision 2: a part against a close of the leg

/// Checked (decision 2, in the model): the paying reserve's test with the leg's floor at n - u units lets a part apply
/// where a mark of the same move is given back; it never lets one apply where a close of the leg at the same price
/// would not be paid whole. On 6,000 random books (a leg of random size and entry, with a fee or without, either side
/// paying it, up to 200 days owed; up to three other rows of other markets on either side; the reserve paying a random
/// move), wherever `mark_test_cut` applies a part (or a plain mark), the close's note of the same leg asking the same
/// whole gain, applied to the same reserve (`apply_fees`, the payers' arithmetic), is paid whole: no claim, not called.
#[test]
fn ir19_checked_a_part_is_paid_only_where_a_close_of_the_leg_is_paid_whole() {
    let w = world();
    let tpl = w.tpl();
    let mut seed: u64 = 0x1219_5eed_77a1;
    let mut next = |m: u64| {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        seed % m
    };
    let side_of = |n: u64| if n == 0 { SIDE_A } else { SIDE_B };
    let (mut parts, mut marks, mut part_only, mut part_not_close, mut mark_not_close, mut closes) = (0, 0, 0, 0, 0, 0);
    for _ in 0..6_000 {
        let size = (2 + next(20) as i64) * SC + next(SC as u64) as i64;
        let e = (5 + next(20) as i64) * P10 / 10 + next(1_000) as i64;
        let l = XLeg { entry: e, ..tpl.leg(size, e) };
        let fee = match next(3) {
            0 => None,
            _ => Some(HoldingFee { fee: (next(2_000) as i64 - 1_000) * 1_000 + 1, from: CLOCK }),
        };
        let t0 = CLOCK + next(200) as i64 * DAY;
        let u = 1 + next((size - 1) as u64) as i64;
        let q = side_of(next(2));
        let r = reserve_opened(terms(), xk(&w.b), (next(300) as i64 + 5) * KAS, 1_000);
        let Ok(mut r) = take_fee(&r, q, &l, fee.as_ref(), 0) else { continue };
        if r.rows[0].gross == 0 {
            continue;
        }
        for j in 1..=next(4) as usize {
            let mk = CMarket::testnet(w.cid.as_bytes(), [0xc0 + j as u8; 32]);
            let t = BilateralTerms { market: mk.id(), price_max: mk.p.price_max, ..tpl };
            let l2 = XLeg { dir: if next(2) == 0 { kpf_protocol::state::LONG } else { kpf_protocol::state::SHORT }, ..t.leg((1 + next(10) as i64) * SC, (5 + next(20) as i64) * P10 / 10) };
            r = take_adding(&r, side_of(next(2)), &l2, None, j, 0).unwrap_or(r);
        }
        let e2 = (e as i128 * (50 + next(100) as i128) / 100) as i64;
        let (_, ga) = mark_gain(&l, fee.as_ref(), t0, e2);
        let gq = if q == SIDE_A { ga } else { -ga };
        if gq >= 0 {
            continue;
        }
        let next_leg = match &fee {
            Some(f) => fee_leg_bytes(&XLeg { entry: e2, ..l }, Some(&f.paid_to(&l, t0).1)),
            None => kpf_protocol::thin::leg_bytes(&XLeg { entry: e2, ..l }),
        };
        let h = blake2b(&[&[0u8; 32][..], &next_leg].concat());
        // (The part's row carries the cut in its second chain since build L.)
        let cut_leg = match &fee {
            Some(f) => fee_leg_bytes(&XLeg { entry: e2, size: l.size - u, ..l }, Some(&f.paid_to(&l, t0).1)),
            None => kpf_protocol::thin::leg_bytes(&XLeg { entry: e2, size: l.size - u, ..l }),
        };
        let h_cut = blake2b(&[&[0u8; 32][..], &cut_leg].concat());
        let fees: Vec<Option<HoldingFee>> = if fee.is_some() { vec![fee] } else { vec![] };
        let note = EitherNote { sid: r.sid, root: chain_fee(&[l], &fees), side: q, payee: NONE, key: xk(&w.a), asked: -gq };
        let whole_close = apply_fees(&r, &note, &[l], &fees, kpf_protocol::reserve::NOTE_MIN).is_ok_and(|a| a.claim.is_none() && a.reserve.called == 0);
        closes += whole_close as i32;
        let mark_ok = mark_test_cut(&r, q, &l, fee.as_ref(), t0, 0, e2, ga, &h, 0).is_ok();
        let part_ok = mark_test_cut(&r, q, &l, fee.as_ref(), t0, 0, e2, ga, &h_cut, u).is_ok();
        marks += mark_ok as i32;
        parts += part_ok as i32;
        part_only += (part_ok && !mark_ok) as i32;
        if part_ok && !whole_close {
            part_not_close += 1;
            println!("a part paid where the close is not: size {size} entry {e} at {e2} cut {u} fee {fee:?} t0 {t0} side {q}, the reserve {:?}", (r.held, r.floors(), r.basis));
        }
        mark_not_close += (mark_ok && !whole_close) as i32;
    }
    println!("random books where the reserve pays: {parts} parts and {marks} marks applied ({part_only} parts where the mark is given back), {closes} closes paid whole; a part where the close is not: {part_not_close}; a mark where the close is not: {mark_not_close}");
    assert!(parts > 1_000 && part_only > 20, "{parts} {part_only}");
    assert_eq!(part_not_close, 0, "a part is paid only where a close of the leg is paid whole");
    assert_eq!(mark_not_close, 0, "so is a mark (review IR15-1)");
}

// ---------------------------------------------------------------- IR19-2

/// Whether `side`'s own close of `pos` at `x` and `t` is taken at the engine (the builder's, as the side's loop or an
/// exit would state it).
fn closes(w: &W, pos: &OLive<Either>, side: i64, x: i64, t: i64) -> bool {
    let who = w.who_of(&pos.s.x.key_of(side).unwrap());
    let f = coin(who, w.k());
    let got = eb::end_behind_at(&w.lib, pos, &w.script("KpfBiStateBehind"), KIND_POSITION_CLOSE, side, &[x], t, w.payer(who, &f));
    got.as_ref().is_ok_and(|(b, ..)| passes(b, &w.keys))
}

/// IR19-2 (corrected: the part pays). A part by a side behind pays the side in the position its margin on the cut units
/// at the apply (`bilateral::part_paid`: its margin a unit kept, rounded up toward it; below 0.1 KAS it stays), so the
/// stater's next false close stakes against that side's margin as it did before the part (IR16-2's protection) and that
/// side states nothing: its own time is only raised (D), never written for 2,601 DAA. The book (the review's): A long 10
/// at 10 in the position with 30 KAS, B short behind W (100 KAS), the market at 10, A's ask of B the maintenance (5 KAS).
///
/// | | A's margin | B's false close stakes | Break-even |
/// |---|---|---|---|
/// | before any part | 30 | 1 KAS (twice 5 at 10 %) | 30/31 = 0.968 |
/// | after B's part of 1 unit, as built (nothing paid) | 30 | 0.9 | 30/30.9 = 0.971 |
/// | after B's part of 1 unit, the part paying A 3 KAS | 27 | 0.9 | 27/27.9 = 0.968 |
///
/// B parts one unit at 6,500 (B's time 9,101; A's raised to 6,502); applied from 7,110, paying A's key 3 KAS. A's own
/// close at the first grid time after the apply, 7,200, is taken (as built A's loop withdrew there and A's close was
/// refused until 9,900). B parts again at 9,200, its time come; applied, A's close at the next grid time after it is
/// taken again: B's parts hold the position for each statement's life (as any statement of a side's, at the cost of its
/// statement and its bond once per 2,601 DAA of its time), and no longer lock A out for its own 2,601.
#[test]
fn ir19_2_a_part_pays_the_other_side_and_spends_none_of_its_time() {
    let w = world();
    let n = 10 * SC;
    let r0 = open(&w, &w.b, 100 * KAS);
    let (pos, r) = facing(&w, None, &r0, &w.b, 0, &w.a, 1, 30 * KAS, n, P10);
    let held = pos.value as i64;
    let kb = xk(&w.b);
    let bond0 = pos.s.bond_of_end(KIND_POSITION_CLOSE, SIDE_B, SIDE_B, 0, &kb);
    assert_eq!((pos.s.x.a_margin, bond0), (30 * KAS, KAS), "before: B's false close stakes 1 KAS against A's 30");
    let s1 = part(&w, &pos, &[&r.r], SIDE_B, 0, SC, P10, T0);
    assert_eq!(s1.m.paid, 3 * KAS, "A's margin on the cut unit: 30 less ceil(30 x 9/10)");
    let l = s1.st.s.outs.list();
    assert_eq!((l.len(), l[1].to, l[1].value, l[0].value), (2, xk(&w.a), 3 * KAS, held - 3 * KAS), "the position, then A's 3 KAS");
    let af1 = applied(&w, &s1);
    assert!(af1.ma.whole);
    assert_eq!(paid_to(&af1.sg, &xk(&w.a)), 3 * KAS, "the apply pays A's key 3 KAS");
    let x1 = &af1.pos.s.x;
    assert_eq!((x1.a_margin, af1.pos.value as i64), (27 * KAS, held - 3 * KAS), "A goes on with 27 on 9 units");
    assert_eq!((x1.time_of(SIDE_B), x1.time_of(SIDE_A)), (Some(T0 + 2_601), Some(T0 + 2)), "B's own time written, A's only raised");
    let bond1 = af1.pos.s.bond_of_end(KIND_POSITION_CLOSE, SIDE_B, SIDE_B, 0, &kb);
    assert_eq!(bond1, 9 * KAS / 10, "B's next false close stakes 0.9 KAS");
    assert_eq!(bond1 * 30 * KAS, bond0 * x1.a_margin, "against A's margin as before the part: 0.9 of 27 as 1 of 30");
    let first = mark_first(&s1.st.s, s1.st.daa as i64);
    let tc = (first / 100 + 1) * 100;
    assert_eq!(tc, 7_200);
    assert!(closes(&w, &af1.pos, SIDE_A, P10, tc), "A's own close at the first grid time after the apply is taken");
    // B parts again at 9,200, its own time come; applied; A's close at the next grid time after it, taken.
    let tb2 = 9_200;
    assert!(!closes(&w, &af1.pos, SIDE_B, P10, 9_100), "B states nothing before its own time");
    let s2 = part(&w, &af1.pos, &[af1.r(SIDE_B)], SIDE_B, 0, SC, P10, tb2);
    let af2 = applied(&w, &s2);
    assert!(af2.ma.whole);
    assert_eq!(paid_to(&af2.sg, &xk(&w.a)), 3 * KAS, "27 less ceil(27 x 8/9)");
    let x2 = &af2.pos.s.x;
    assert_eq!((x2.a_margin, x2.time_of(SIDE_A), x2.time_of(SIDE_B)), (24 * KAS, Some(tb2 + 2), Some(tb2 + 2_601)));
    let tc2 = (mark_first(&s2.st.s, s2.st.daa as i64) / 100 + 1) * 100;
    assert!(closes(&w, &af2.pos, SIDE_A, P10, tc2), "A's own close right after B's second part, at {tc2}");
    println!("B parts at {T0} and {tb2}, each paying A 3 KAS; A may close from {tc} and again from {tc2} (as built: from 9,900, and its loop then locked it again until 12,501); B's false close stakes {bond0} then {bond1} sompi against A's 30 then 27 KAS");
}

// ---------------------------------------------------------------- IR19-5: random books at the engine

/// IR19-5. The random books of `auditP2_part_behind.rs` ran the model against itself; here 48 run at the engine, each
/// cell alike, with a holding fee either side pays or none, the leg of random units and base units, entry and price
/// (the piece's notional rounding where it does), a random cut from the least to n - 1, and in half of them a second
/// position of the same market against the same reserve, so that the test counts the rest of the leg's own row. Each
/// part the model states is stated and applied at the engine with the reserves behind (`applied` checks the outputs
/// against the model's: the position, each reserve, the stater's and, where the stater is behind and the other side in
/// the position, that side's margin on the cut units paid to its key). After each: every reserve `held - owed >= F`, its
/// row less exactly the cut, the side in the position paid exactly `part_paid` of its margin.
#[test]
fn ir19_5_random_books_at_the_engine() {
    let w = world();
    let mut seed: u64 = 0x1915_2026_1208;
    let mut rnd = |m: i64| -> i64 {
        seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        ((seed >> 33) as i64).rem_euclid(m.max(1))
    };
    let (mut whole, mut back, mut paid_n, mut skipped, mut rounded) = (0, 0, 0, 0, 0);
    for i in 0..48 {
        let cell = i % 3;
        let k = match rnd(3) {
            0 => None,
            1 => Some(1 + rnd(3_000)),
            _ => Some(-1 - rnd(3_000)),
        };
        let t = if k.is_some() { CLOCK + (1 + rnd(20)) * DAY + 100 * rnd(800) } else { T0 };
        let n = (1 + rnd(12)) * SC + rnd(SC);
        let e = P10 - P10 / 10 + rnd(P10 / 5);
        let x = e * (75 + rnd(50)) / 100;
        let wn = worth(n, e, SC);
        let least = (n * 50 + 9_999) / 10_000;
        let u = least + rnd(n - least);
        let second = rnd(2) == 1;
        let big = wn + 100 * KAS;
        let (pos, rs) = match cell {
            0 | 1 => {
                // A long in the position (a margin of 10 % to 40 % of the notional), B short behind W.
                let r0 = open(&w, &w.b, big + if second { big } else { 0 });
                let (pos, mut rr) = facing(&w, k, &r0, &w.b, 0, &w.a, 1, wn * (10 + rnd(30)) / 100, n, e);
                if second {
                    let (_, r2) = facing(&w, k, &rr, &w.b, 0, &w.c, 1, wn / 5, n, e);
                    rr = r2;
                }
                (pos, [None, Some(rr.r)])
            }
            _ => {
                let (pos, ra, rb) = both(&w, k, big, big, n, e);
                (pos, [Some(ra.r), Some(rb.r)])
            }
        };
        let stater = match cell {
            0 => SIDE_A,
            1 => SIDE_B,
            _ => 1 + rnd(2),
        };
        let held = pos.value as i64;
        let refs: Vec<&OLive<Reserve>> = rs.iter().flatten().collect();
        let sh = sides(&pos.s, &refs);
        let shown = pos.s.mark_shows(stater, x, t, held).and_then(|s| sh[(s - 1) as usize].clone());
        let b = pos.s.bound(KIND_POSITION_WITHDRAW, stater, t);
        let Ok((_, tk, m)) = pos.s.parted_by(stater, 0, u, x, t, held, shown.as_ref().map(|r| &r.s)) else {
            skipped += 1;
            continue;
        };
        assert_eq!(b.mark_next_cut(stater, 0, u, &tk.rows, held).map(|m| m.paid), Some(m.paid));
        rounded += ((u % SC) * (x % SC) % SC != 0) as i32;
        let s = part(&w, &pos, &refs, stater, 0, u, x, t);
        let af = applied(&w, &s);
        if !af.ma.whole {
            back += 1;
            continue;
        }
        whole += 1;
        for (side, r) in [SIDE_A, SIDE_B].into_iter().zip(af.r.iter()) {
            let Some(r) = r else { continue };
            floors_kept(&r.s);
            let before = s.r(side).s;
            let row = before.rows.iter().position(|z| z.gross > 0).unwrap();
            assert_eq!(r.s.rows[row].gross, before.rows[row].gross - u, "book {i}: the row less exactly the cut");
        }
        let other = 3 - stater;
        if !pos.s.behind(other) && pos.s.behind(stater) {
            let mp = pos.s.x.margin_of(other) + if other == SIDE_A { tk.rows[0].gain } else { -tk.rows[0].gain };
            let (wu, nt) = part_notional(&tk.rows, &pos.s.x.cut_k(1, u)).expect("the notionals");
            assert_eq!(m.paid, part_paid(mp, nt, wu), "book {i}: the side in the position paid its margin on the cut notional");
            assert_eq!(paid_to(&af.sg, &pos.s.x.key_of(other).unwrap()), m.paid, "book {i}: paid at the apply");
            assert_eq!(af.pos.s.x.margin_of(other), mp - m.paid, "book {i}: its margin on what stays");
            paid_n += (m.paid > 0) as i32;
        } else {
            assert_eq!(m.paid, 0, "book {i}: only a side in the position facing a stater behind is paid");
        }
    }
    println!("48 random books at the engine: {whole} applied, {back} given back, {skipped} refused by the model before they were stated; {paid_n} paid the side in the position; {rounded} cut a piece whose notional rounds");
    assert!(whole >= 24 && paid_n >= 6 && rounded >= 12, "{whole} {paid_n} {rounded}");
}
