//! Build STEP-LEGS (docs/DESIGN-LAYOUT-W3.md, "STEP-LEGS" and "As built, build STEP-LEGS"), at the engine: a step of
//! leg k of a position of 249 bytes of two to four legs of as many markets, one side in the position and one behind its
//! own reserve (cells a and b), stated by `KpfBiStateLegsBehind` (kind 3 with a cut), answered by
//! `KpfBiAnswerWithdrawBehind`, applied by `KpfBiApplyWithdrawLegsBehind`; the whole's refusal of every leg (gap A) by
//! `KpfBiAnswerClose` and `KpfBiAnswerCloseLegsBehind`; a merge with both sides behind across markets signed by both
//! (gap B); no two legs of one market and one direction merged behind a reserve (gap C).
//!
//! - `steps_of_several_legs_applied`: 2, 3 and 4 legs (a fee leg among them), cells a and b either way round: the tool's
//!   step (the largest leg that restores), every other leg's least step, each RIGHT and applied (the piece out of the
//!   stater's row, `F` down, the fee and the bond to the stater, the stater's time t0 + 701, the stepped side's as it was,
//!   at its floor on what stays); u + 1 and u - 1 WRONG; a step by the side itself or a stranger refused.
//! - `the_stater_steps_again_and_given_back`: a second step at t0 + 700 refused, at t0 + 800 taken; given back where
//!   the stater's reserve is called, its time t0 + 701.
//! - `the_whole_of_several_legs`: WRONG where a step of any leg restores, RIGHT where none does, RIGHT where two legs
//!   share a market (the apply takes no step) and where the least fee reaches the whole's; the close answer refuses a
//!   step either way and answers a close that cuts WRONG.
//! - `gap_a_books`: books A1 and A2 (a coarse largest leg of one and of two units) on the 183 form and behind a
//!   reserve: the whole WRONG where the rule of the largest leg had it RIGHT; the step of leg 2 RIGHT.
//! - `gap_b_cell_c_merge`: a merge with both sides behind, of two markets or of one, refused by nobody, A alone and B
//!   alone (the model, and forged at the engine), taken by both.
//! - `gap_c_one_market_one_direction`: two legs of one market and one direction refused by both merges (the model, and
//!   forged at the engine), wherever they stand in the first position; opposite directions taken.
//! - `random_books_the_refusal_is_sound`: on random books of both forms, every whole refused has a step that restores
//!   and is answered RIGHT, and every leg whose step restores by two sompi or more refuses the whole.
//! - `sizes_stacks_and_masses`: the five scripts' bytes and deepest stacks, and the heaviest transactions' masses.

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
use kpf_protocol::reserve::{units_of, Head, Reserve, RowHead};
use kpf_protocol::state::{BPS, LONG, SHORT};
use kpf_protocol::thin_build::{self as thb, hash_spk, Anchor, Cited, LibScript, Payer};
use kpf_protocol::tx::{p2pk_spk, Arg, KeySet, KeyUtxo, MIN_FEE_RATE};
use secp256k1::{Keypair, Secp256k1, SecretKey};

mod stack;

const KAS: i64 = 100_000_000;
const SC: i64 = 100_000_000;
/// 10 KAS a unit.
const P10: i64 = 1_000_000_000;
/// The time the committee's prices are of, and the marks'.
const T0: i64 = 6_500;
/// The fee's clock of the fee legs built here: their orders' landing.
const CLOCK: i64 = 500;
/// The project's budget of the engine's 244 stack items.
const BUDGET: usize = 230;
/// The landing of every statement here: 10 DAA after its time.
const LANDED: u64 = T0 as u64 + 10;

fn kp(seed: u8) -> Keypair {
    Keypair::from_secret_key(&Secp256k1::new(), &SecretKey::from_slice(&[seed; 32]).expect("a secret key"))
}
fn xk(k: &Keypair) -> [u8; 32] {
    k.x_only_public_key().0.serialize()
}
fn op(n: u32) -> TransactionOutpoint {
    let mut b = [0u8; 32];
    b[..4].copy_from_slice(&n.to_le_bytes());
    b[31] = 0x34;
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
    markets: Vec<CMarket>,
    table: OLive<EpochTable>,
    chain: RefCell<Vec<(Hash, Hash)>>,
    most: RefCell<BTreeMap<String, usize>>,
    n: RefCell<u32>,
}

impl W {
    fn script(&self, name: &str) -> LibScript {
        kpf_protocol::split::any(&self.scripts, name).unwrap_or_else(|| panic!("{name}"))
    }
    fn take(&self) -> LibScript {
        self.scripts.iter().find(|s| s.s == "KpfResTakeLeg").cloned().expect("a copy of the take")
    }
    fn payer<'a>(&self, who: &Keypair, funds: &'a [KeyUtxo]) -> Payer<'a> {
        Payer { funds, change_to: xk(who), rate: MIN_FEE_RATE }
    }
    /// The terms of market `i`'s one book.
    fn tpl(&self, i: usize) -> BilateralTerms {
        let m = &self.markets[i];
        BilateralTerms { t: terms(), market: m.id(), committee: m.committee_id, scale: SC, price_max: m.p.price_max, dispute_period: 600, bond_bps: 1_000 }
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
    /// The committee's price of market `i` for `T0`, written as a note and accepted by a chain block: its citation.
    fn cited(&self, i: usize, price: i64) -> Cited {
        let market = self.markets[i].id();
        let signed: Vec<SignedPrice> = self.members.iter().map(|k| sign_price(k, &self.cid.as_bytes(), &market, T0, price)).collect();
        let att = Attestation::collect(&self.table.s, &self.cid.as_bytes(), &market, T0, &signed).expect("a quorum");
        let funds = vec![fund_at(xk(&self.f), 90 + i as u32, 6_000)];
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
    let markets: Vec<CMarket> = (0..4u8).map(|i| CMarket::testnet(cid.as_bytes(), [0xc0 + i; 32])).collect();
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
    W { a, b, c, d, f, members, keys, lib, scripts, oid: Hash::from_bytes([0x52; 32]), cid, markets, table, chain: RefCell::new(vec![]), most: RefCell::new(BTreeMap::new()), n: RefCell::new(100) }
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
    // (Every other part of its source refuses what this one takes: docs/DESIGN-SPLIT.md, decision 267.)
    b.refused_by_other_parts(keys).unwrap_or_else(|e| panic!("{what}: {e}"));
    run(b, keys).unwrap_or_else(|e| panic!("{what}: {e}"))
}
/// The engine refuses it at input `i` (among others).
fn refused_at(what: &str, b: &OBuilt, keys: &KeySet, i: usize) {
    let sg = b.sign(keys).unwrap_or_else(|e| panic!("{what}: the builder: {e}"));
    let v = kpf_protocol::verify::verify(&sg.tx, &sg.entries);
    assert!(!v.is_ok(), "{what}: ACCEPTED");
    assert!(!v.input_ok(i), "{what}: refused, but not at input {i}");
}
fn paid_to(sg: &OSigned, key: &[u8; 32]) -> i64 {
    sg.tx.outputs.iter().filter(|o| o.script_public_key == p2pk_spk(key)).map(|o| o.value as i64).sum()
}
fn with_arg(b: &OBuilt, input: usize, i: usize, a: Arg) -> OBuilt {
    let mut c = b.clone();
    match &mut c.plans[input] {
        OPlan::Contract { args, .. } => args[i] = a,
        _ => panic!("input {input} is not a script"),
    }
    c
}

// ---------------------------------------------------------------- the positions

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
    let (b, r) = eb::reserve_open_bilateral(&w.lib, &anchor, &w.script("KpfResOpenBilateral"), terms(), w.tpl(0).committee, xk(owner), held, 1_000, w.payer(owner, &f)).expect("an opening");
    let sg = ok("a reserve opened", &b, &w.keys);
    Opened { r: find(w, &sg, &r.hash(), r, 6_000), seed: thb::reserve_seed(&anchor) }
}

/// An order of the mark (it lets its position be merged across markets: docs/DESIGN-STEP2-LEGS.md 3.1).
#[allow(clippy::too_many_arguments)]
fn order(tpl: [u8; 32], owner: &Keypair, r: Option<&Opened>, way: i64, units: i64, limit: i64, margin: i64, fee: i64) -> EitherOrder {
    EitherOrder {
        tpl,
        owner: xk(owner),
        sid: r.map(|o| o.r.s.sid).unwrap_or(NONE),
        direction: way + TAKES_BEHIND + 10,
        left: units,
        price: limit,
        margin: if r.is_some() { margin.max(BEHIND_LEAST) } else { margin },
        tip: 0,
        counter_margin: 0,
        margin_cap: 0,
        min_fill: 0,
        expiry: 0,
        fee,
        first: 0,
        seed: [0; 8],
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

/// A leg of a position built here: its market (and the reserve's row), the direction of the side in the position (1
/// long), its units, its price and its holding fee (hundredths of a basis point of the price a unit a day, above nothing
/// the long pays).
#[derive(Clone, Copy)]
struct Spec {
    market: usize,
    way: i64,
    n: i64,
    x: i64,
    fee: Option<i64>,
}

/// `who` in the position on side `way` of market `s.market` with `margin`, against `owner` behind R in the row of the
/// market's number: the position, and R after its take.
fn facing(w: &W, r: &Opened, owner: &Keypair, who: &Keypair, margin: i64, s: Spec) -> (OLive<Either>, Opened) {
    let tpl = known(w.tpl(s.market).bytes());
    let daa = if s.fee.is_some() { CLOCK as u64 } else { 6_000 };
    let k = s.fee.unwrap_or(0);
    let fee_of = |way: i64| if way == 1 { k } else { -k };
    let mine = place(w, &order(tpl, who, None, s.way, s.n, s.x, margin, fee_of(s.way)), daa);
    let theirs = place(w, &order(tpl, owner, Some(r), 3 - s.way, s.n, s.x, 0, fee_of(3 - s.way)), daa);
    let (long, short) = if s.way == 1 { (&mine, &theirs) } else { (&theirs, &mine) };
    let t1 = w.take();
    let behind = Behind { reserve: &r.r, seed: r.seed, row: s.market, take: &t1 };
    let (ba, bb) = if s.way == 1 { (None, Some(&behind)) } else { (Some(&behind), None) };
    let f = coin(&w.f, w.k());
    let (bt, mb) = eb::match_behind(&w.lib, &w.tpl(s.market), long, short, ba, bb, &w.script("KpfOrderMatchBehind"), s.n, s.x, w.payer(&w.f, &f)).expect("a match");
    let sg = ok("a match", &bt, &w.keys);
    let pos = find(w, &sg, &mb.m.position.hash(), mb.m.position.clone(), 6_000);
    let after = mb.a.or(mb.b).expect("R took the leg");
    (pos, Opened { r: find(w, &sg, &after.hash(), after, 6_000), seed: r.seed })
}

/// `who` in the position with `margin` a leg against `owner` behind its reserve of `held`, a position of `specs`, merged
/// (by nobody; by both where a fee leg is among them), each merge with a coin landed after the last merge's time (a
/// merged position is respent after two max delays): the position and R.
fn legs_pos(w: &W, owner: &Keypair, held: i64, who: &Keypair, margin: i64, specs: &[Spec]) -> (OLive<Either>, Opened) {
    let mut r = open(w, owner, held);
    let mut pos: Option<OLive<Either>> = None;
    for (i, s) in specs.iter().enumerate() {
        let (p, r2) = facing(w, &r, owner, who, margin, *s);
        r = r2;
        let landed = 6_000 + 300 * i as u64;
        pos = Some(match pos {
            None => p,
            Some(q) => {
                let f = vec![fund_at(xk(&w.f), w.k(), landed)];
                let fee = q.s.flagged() || p.s.flagged();
                let (b, m) = if fee {
                    eb::merge_behind_fee(&w.lib, &q, &p, &w.script("KpfBiMergeHoldingFeeBehind"), w.payer(&w.f, &f)).expect("a merge with a fee leg")
                } else {
                    eb::merge_behind(&w.lib, &q, &p, &w.script("KpfBiMergeBehind"), By::Nobody, w.payer(&w.f, &f)).expect("a merge across markets")
                };
                let sg = ok("legs merged", &b, &w.keys);
                find(w, &sg, &m.hash(), m, landed)
            }
        });
    }
    (pos.expect("a leg"), r)
}

/// A mark stated, landed 10 DAA after its time: the statement, its trace, what it writes, the position as it binds it.
struct Stated {
    st: OLive<Statement>,
    tk: PosWithdraw,
    m: Marked,
    on: Either,
    r: OLive<Reserve>,
}

/// `side` marks `pos` (R behind) at the prices `a` at `t0`, taking out `amount`, cutting leg `k` by `u`; the reserve shown
/// where the model says it must (review IR5-3).
#[allow(clippy::too_many_arguments)]
fn mark(w: &W, pos: &OLive<Either>, r: &OLive<Reserve>, side: i64, amount: i64, k: i64, u: i64, a: &[i64], t0: i64) -> Stated {
    let who = w.who_of(&pos.s.x.key_of(side).unwrap());
    let f = coin(who, w.k());
    let shows = pos.s.legs_mark_shows(side, a, t0, pos.value as i64).is_some();
    let (b, st, tk, m) = eb::part_legs_behind(&w.lib, pos, &w.script("KpfBiStateLegsBehind"), side, amount, k, u, a, t0, shows.then_some(r), w.payer(who, &f)).expect("a mark of several legs");
    let sg = ok("a mark of several legs stated", &b, &w.keys);
    w.stack_of("KpfBiStateLegsBehind", &sg);
    let on = pos.s.bound(KIND_POSITION_WITHDRAW, side, t0);
    let r = if shows { find(w, &sg, &r.s.hash(), r.s, t0 as u64) } else { r.clone() };
    Stated { st: nth(&sg, 0, st, t0 as u64 + 10), tk, m, on, r }
}

/// What an apply left.
struct After {
    sg: OSigned,
    ma: MarkApplied,
    pos: OLive<Either>,
    r: OLive<Reserve>,
}

/// The mark applied with the reserve behind (or given back), checked against the model.
fn applied(w: &W, s: &Stated) -> After {
    let f = coin(&w.f, w.k());
    let first = mark_first(&s.st.s, s.st.daa as i64) as u64 + 10;
    let (b, ma) = eb::apply_mark_legs_behind(&w.lib, &s.st, &s.on, &s.tk, &s.r, &w.script("KpfBiApplyWithdrawLegsBehind"), w.payer(&w.f, &f)).expect("an apply");
    let sg = ok(if ma.whole { "a mark of several legs applied" } else { "a mark of several legs given back" }, &b, &w.keys);
    w.stack_of("KpfBiApplyWithdrawLegsBehind", &sg);
    assert_eq!(sg.tx.outputs[2].script_public_key, hash_spk(&w.lib, &ma.reserve.hash()), "the reserve's output is the model's");
    assert_eq!(sg.tx.outputs[0].value as i64, ma.value, "the position holds what the model says");
    assert_eq!(sg.tx.outputs[2].value as i64, s.r.value as i64 + ma.moved, "the reserve's output moves by its side's gain");
    assert_eq!(paid_to(&sg, &s.st.s.stater_key), ma.to_stater, "the stater is paid its amount and its bond");
    let (p, _) = s.on.mark_sides().unwrap();
    let kp = s.on.x.key_of(p).unwrap();
    if kp != s.st.s.stater_key {
        assert_eq!(paid_to(&sg, &kp), if ma.whole { s.m.paid } else { 0 }, "the side in the position paid its margin on the cut units where the part applies (review IR19-2)");
    }
    assert_eq!(sg.tx.outputs[0].script_public_key, hash_spk(&w.lib, &ma.position.hash()), "the position written is the model's");
    if ma.whole {
        assert_eq!(ma.position.hash(), s.st.s.outs.list()[0].to, "the position the mark names");
    }
    let pos = nth(&sg, 0, ma.position.clone(), first);
    let r = nth(&sg, 2, ma.reserve, first);
    After { sg, ma, pos, r }
}

/// `held - owed >= F` (rebuild D, 4.1).
fn floors_kept(r: &Reserve) {
    assert!(r.held - r.owed >= r.floors(), "the reserve holds what it owes and its floors: held {} owed {} F {}", r.held, r.owed, r.floors());
}

/// The reserve a mark writes, computed apart from `either_legs::mark_test_legs`: each leg's row entered again at its
/// price (`F` its floor out at its entry, rounded down, and in at its price, rounded up), the held and basis by the
/// side's gains, a fee leg's fee to `t0` in the held alone; the piece of leg `k` out as a payer takes a leg out at the
/// new entry (`leave_fee`), its floor (`floor_out`) off `F`; the ticket's fee `fa` out of the held.
#[allow(clippy::too_many_arguments)]
fn expected(r0: &Reserve, q: i64, legs: &[XLeg], fees: &[Option<HoldingFee>], a: &[i64], t0: i64, k: i64, u: i64, fa: i64) -> Reserve {
    let mut r = *r0;
    let mut f = r0.floors();
    for (i, l) in legs.iter().enumerate() {
        let row = r.rows.iter().position(|x| x.head() == RowHead::of(l)).expect("the leg's row");
        let (we, wp) = (worth(l.size, l.entry, l.scale), worth(l.size, a[i], l.scale));
        let fee = fees.get(i).copied().flatten();
        let moved = XLeg { entry: a[i], ..*l };
        f = f - floor_out(&r.t, q, l, None).unwrap() + floor_in(&r.t, q, &moved, None).unwrap();
        let (ga, gw) = mark_gain(l, fee.as_ref(), t0, a[i]);
        let (gp, gq) = if q == SIDE_A { (ga, gw) } else { (-ga, -gw) };
        r.held += gq;
        r.basis += gp;
        r.rows[row].entered = (r.rows[row].entered + wp - we).max(0);
        if i as i64 + 1 == k && u != 0 {
            let piece = XLeg { size: u, entry: a[i], ..*l };
            f -= floor_out(&r.t, q, &piece, fee.as_ref()).unwrap();
            r = leave_fee(&r, q, &piece, fee.as_ref()).unwrap().0;
        }
    }
    r.held -= fa;
    r.with_floors(f.max(0))
}

fn spec(market: usize, way: i64, units: i64, x: i64) -> Spec {
    Spec { market, way, n: units * SC, x, fee: None }
}

// ---------------------------------------------------------------- steps

/// A step of `side` (in the position) of `pos` by the side behind's key, cutting leg `k` by its least, at the prices `a`
/// of `t0` (`either_build::step_legs_behind`): stated and landed 10 DAA after its time.
fn stepped(w: &W, pos: &OLive<Either>, r: &OLive<Reserve>, side: i64, k: i64, a: &[i64], t0: i64) -> Stated {
    let (_, q) = pos.s.mark_sides().expect("one side behind");
    let stater = w.who_of(&pos.s.x.key_of(q).unwrap());
    let f = coin(stater, w.k());
    let (b, st, tk, m) = eb::step_legs_behind(&w.lib, pos, &w.script("KpfBiStateLegsBehind"), side, k, a, t0, None, w.payer(stater, &f)).unwrap_or_else(|e| panic!("a step of leg {k}: {e}"));
    let sg = ok("a step of several legs stated", &b, &w.keys);
    w.stack_of("KpfBiStateLegsBehind", &sg);
    let on = pos.s.bound(KIND_POSITION_LIQUIDATE, side, t0);
    Stated { st: nth(&sg, 0, st, t0 as u64 + 10), tk, m, on, r: r.clone() }
}

/// The step of `side` cutting leg `k` by `u` (any `u`, not held to the least) at `a` of `t0`, by the key `stater_key`,
/// computed as `KpfBiStateLegsBehind` writes it whatever its refusals (a test's forgeries): the statement, its trace and
/// what it writes.
fn forged_step(e: &Either, side: i64, k: i64, u: i64, a: &[i64], t0: i64, stater_key: [u8; 32], held: i64) -> (Statement, PosWithdraw, Marked) {
    let l = e.x.legs[k as usize - 1];
    let rows = e.x.trace_cut_at(a, t0, k, u);
    let last = rows[rows.len() - 1];
    let fee = step_fee(worth(u, rows[k as usize - 1].a, l.scale), last.wa.max(last.wb), e.x.t.liq_fee_bps, STEP_FEE_MIN_BEHIND);
    let tk = PosWithdraw::of_cut(side, fee, rows, k, l.scale, u);
    let b = e.bound_by(KIND_POSITION_LIQUIDATE, side, t0, &stater_key);
    let m = b.legs_step_next(&tk, held, t0).expect("the step's margins");
    let outs = b.legs_mark_outs(&m, &last.h);
    let q = m.behind;
    let bond = e.bond_of_end_shown(KIND_POSITION_LIQUIDATE, side, q, m.gain.max(0), &stater_key, None);
    (Statement { position: b.hash(), dispute_period: e.x.dispute_period, max_delay: e.x.t.late_daa, kind: KIND_POSITION_LIQUIDATE, t0, arg: tk.arg(), outs, bond, stater_key, held }, tk, m)
}

/// `st` (saying `tk`, writing `m`) stated on `pos` through `KpfBiStateLegsBehind` by its stater: built.
fn state_step(w: &W, pos: &OLive<Either>, st: &Statement, tk: &PosWithdraw, m: &Marked) -> OBuilt {
    let who = w.who_of(&st.stater_key);
    let f = coin(who, w.k());
    eb::state_behind(&w.lib, pos, &w.script("KpfBiStateLegsBehind"), st, &tk.said(), m.behind, m.gain.max(0), w.payer(who, &f)).expect("built")
}

/// Point 0 of the statement `st` (landed at `daa`) disputed by `by`: the disputed object.
fn disputed(w: &W, st: &OLive<Statement>, by: &Keypair) -> OLive<Pointed> {
    let f = coin(by, w.k());
    let (b, q) = tb::bilateral_point(&w.lib, st, &w.script("KpfStmtDisputePoint"), xk(by), 0, w.payer(by, &f)).expect("a dispute");
    nth(&ok("point 0 disputed", &b, &w.keys), 0, q, st.daa + 10)
}

/// Point 0 of a step disputed by the stepped side and answered by `KpfBiAnswerWithdrawBehind`: the verdict (the model's),
/// the answer taken and the other verdict refused.
fn step_answered(w: &W, s: &Stated, by: &Keypair) -> bool {
    let q = disputed(w, &s.st, by);
    let ans = |force: Option<bool>| {
        let f = coin(&w.d, w.k());
        eb::answer_withdraw_behind(&w.lib, &q, &s.on, &s.tk, &w.script("KpfBiAnswerWithdrawBehind"), xk(&w.d), w.payer(&w.d, &f), force).expect("an answer")
    };
    let (b, right) = ans(None);
    w.stack_of("KpfBiAnswerWithdrawBehind", &ok(if right { "a step answered RIGHT" } else { "a step answered WRONG" }, &b, &w.keys));
    refused_at("the other verdict", &ans(Some(!right)).0, &w.keys, 1);
    right
}

/// A whole liquidation of `side` (in the position) of several legs at `a` of `t0`, by the side behind's key, as
/// `Either::ended` writes it without the refusal of build STEP-LEGS (a test's forgeries): the statement, its trace, its end.
fn whole_legs(e: &Either, side: i64, a: &[i64], t0: i64, held: i64) -> (Statement, PosWithdraw, EitherEnd) {
    let rows = e.x.trace_without_at(a, 0, t0);
    let last = *rows.last().unwrap();
    let (p, q) = e.mark_sides().unwrap();
    assert_eq!(p, side);
    let gp = if p == SIDE_A { last.gain } else { -last.gain };
    let mp = e.margin_of(p);
    let avail = (mp + gp.min(0)).max(0);
    let fee = rate_down(last.wa.max(last.wb), e.x.t.liq_fee_bps).min(avail);
    let mut c = (-gp).max(0).min(mp) + fee;
    let mut due = mp - c;
    if due < PAY_MIN {
        c += due;
        due = 0;
    }
    let kp = e.x.key_of(p).unwrap();
    let note = EitherNote { sid: e.sid_of(q), root: e.x.legs_root(), side: q, payee: NONE, key: kp, asked: gp.max(0) };
    let end = EitherEnd { note, note_value: BEHIND_LEAST + c, due: (due >= PAY_MIN).then_some((kp, due)), fee };
    let outs = e.end_outs(&end);
    let tk = PosWithdraw { side, amount: fee, rows, skip: 0, leave: None };
    let stater = e.x.key_of(q).unwrap();
    let b = e.bound(KIND_POSITION_LIQUIDATE, side, t0);
    let bond = e.bond_of_end(KIND_POSITION_LIQUIDATE, side, q, note.asked, &stater);
    (Statement { position: b.hash(), dispute_period: e.x.dispute_period, max_delay: e.x.t.late_daa, kind: KIND_POSITION_LIQUIDATE, t0, arg: tk.arg(), outs, bond, stater_key: stater, held }, tk, end)
}

/// An end `st` (saying `tk`, its note side `ns` asking `asked`) of a position of several legs, stated through
/// `KpfBiStateLegsBehind`, point 0 disputed by side `by` and answered by `KpfBiAnswerCloseLegsBehind`: the verdict (the
/// model's), the answer taken and the other verdict refused.
fn end_answered(w: &W, pos: &OLive<Either>, st: &Statement, tk: &PosWithdraw, ns: i64, asked: i64, by: &Keypair) -> bool {
    let who = w.who_of(&st.stater_key);
    let f = coin(who, w.k());
    let b = eb::state_behind(&w.lib, pos, &w.script("KpfBiStateLegsBehind"), st, &tk.said(), ns, asked, w.payer(who, &f)).expect("built");
    let sg = ok("an end of several legs stated", &b, &w.keys);
    let q = disputed(w, &nth(&sg, 0, *st, LANDED), by);
    let on = pos.s.bound_by(st.kind, tk.side, st.t0, &st.stater_key);
    let ans = |force: Option<bool>| {
        let f = coin(&w.d, w.k());
        eb::answer_close_behind(&w.lib, &q, &on, tk, &w.script("KpfBiAnswerCloseLegsBehind"), xk(&w.d), w.payer(&w.d, &f), force).expect("an answer")
    };
    let (b, right) = ans(None);
    w.stack_of("KpfBiAnswerCloseLegsBehind", &ok(if right { "an end answered RIGHT" } else { "an end answered WRONG" }, &b, &w.keys));
    refused_at("the other verdict", &ans(Some(!right)).0, &w.keys, 1);
    right
}

/// The prices of `specs` moved `bp` basis points against the side whose directions they are (its long legs down, its
/// short legs up).
fn against(specs: &[Spec], bp: i64) -> Vec<i64> {
    specs.iter().map(|s| if s.way == 1 { s.x * (BPS - bp) / BPS } else { s.x * (BPS + bp) / BPS }).collect()
}

/// The prices of `specs` moved against side `l` of `pos` (in the position) by the least move, in steps of 10 basis points,
/// that puts it below its line (just below it a step of the largest leg restores: about a fifth of the notional).
fn just_below(pos: &Either, l: i64, specs: &[Spec]) -> Vec<i64> {
    (10..2_000).step_by(10).map(|bp| against(specs, bp)).find(|a| {
        let rows = pos.x.trace_without_at(a, 0, T0);
        let last = *rows.last().unwrap();
        pos.margin_of(l) + if l == SIDE_A { last.gain } else { -last.gain } < pos.mark_line(l, &last)
    }).expect("a move puts the side below its line")
}

/// The specs with each direction turned (the other side in the position).
fn turned(specs: &[Spec]) -> Vec<Spec> {
    specs.iter().map(|s| Spec { way: 3 - s.way, ..*s }).collect()
}

/// The books of this file: two, three and four legs of as many markets, a fee leg among them.
fn books() -> Vec<Vec<Spec>> {
    vec![
        vec![spec(0, 1, 10, P10), spec(1, 2, 5, 2 * P10)],
        vec![spec(0, 1, 10, P10), Spec { fee: Some(-5_000), ..spec(1, 2, 5, 2 * P10) }, spec(2, 1, 4, 3 * P10)],
        vec![spec(0, 1, 10, P10), spec(1, 2, 5, 2 * P10), spec(2, 1, 4, 3 * P10), spec(3, 2, 8, P10 / 2)],
    ]
}

/// A step of each leg whose step restores, of two, three and four legs, in cells a and b (the side in the position A,
/// then B; its 10 KAS a leg; the prices 6 % against it): each stated by the tool's builder, answered RIGHT and applied.
/// The piece leaves the stater's row of leg k, `F` falls, the side's loss goes in, the fee and the bond go to the stater;
/// the stater's time is t0 + 701 and the stepped side's as it was, at its floor on what stays. The tool's step (the
/// largest leg that restores) is one of them; u + 1 and u - 1 are WRONG; a step by the stepped side's key or a stranger's
/// is refused by `KpfBiStateLegsBehind`.
#[test]
fn steps_of_several_legs_applied() {
    let w = world();
    for (bi, book) in books().iter().enumerate() {
        for cell in ["a", "b"] {
            let (specs, owner, who, l) = if cell == "a" { (book.clone(), &w.b, &w.a, SIDE_A) } else { (turned(book), &w.a, &w.b, SIDE_B) };
            let (pos, r) = legs_pos(&w, owner, 400 * KAS, who, 10 * KAS, &specs);
            let n = specs.len();
            assert_eq!(pos.s.mark_sides().map(|(p, _)| p), Some(l), "book {bi} cell {cell}: the side in the position");
            let a = just_below(&pos.s, l, &specs);
            let held = pos.value as i64;
            let rows = pos.s.x.trace_without_at(&a, 0, T0);
            let last = *rows.last().unwrap();
            assert!(pos.s.margin_of(l) + if l == SIDE_A { last.gain } else { -last.gain } < pos.s.mark_line(l, &last), "book {bi} cell {cell}: below its line");
            assert!(pos.s.whole_refused(l, &rows), "book {bi} cell {cell}: the whole is refused");
            let (st0, tk0, e0) = pos.s.legs_liq_or_step(l, &a, T0, held, None).unwrap().expect("below its line");
            assert!(e0.is_none() && is_step(st0.kind, &tk0), "book {bi} cell {cell}: the tool steps");
            let kt = tk0.cut_k();
            assert_eq!(Some(kt), Either::legs_step_order(&rows).into_iter().find(|k| pos.s.legs_least_step(l, *k, &rows).is_some()), "the largest leg that restores");
            let mut stepped_n = 0;
            for k in 1..=n as i64 {
                let Some(u) = pos.s.legs_least_step(l, k, &rows) else { continue };
                stepped_n += 1;
                let s = stepped(&w, &pos, &r.r, l, k, &a, T0);
                assert_eq!((s.tk.cut_k(), s.tk.cut()), (k, u), "leg {k} cut by its least");
                assert!(step_answered(&w, &s, w.who_of(&pos.s.x.key_of(l).unwrap())), "book {bi} cell {cell} leg {k}: RIGHT");
                let af = applied(&w, &s);
                assert!(af.ma.whole, "book {bi} cell {cell} leg {k}: applied ({:?})", af.ma.why);
                let q = 3 - l;
                assert_eq!(af.ma.reserve, expected(&r.r.s, q, &pos.s.x.legs, &pos.s.x.fees, &a, T0, k, u, 0), "book {bi} cell {cell} leg {k}: the stater's reserve as computed apart");
                floors_kept(&af.r.s);
                assert_eq!(af.ma.to_stater, s.tk.amount + s.st.s.bond, "the fee and the bond to the stater");
                assert_eq!(af.pos.s.x.time_of(q), Some(T0 + 701), "the stater's time t0 + 701");
                assert_eq!(af.pos.s.x.time_of(l), pos.s.x.time_of(l), "the stepped side's time as it was");
                assert_eq!(af.pos.s.x.legs[k as usize - 1].size, pos.s.x.legs[k as usize - 1].size - u, "leg {k} cut");
                assert_eq!(af.pos.s.margin_of(l), s.m.next.margin_of(l), "its margin less the fee");
                println!("book {bi} cell {cell} leg {k}: cut {u} of {}, fee {}, the stater's reserve {} to {}", pos.s.x.legs[k as usize - 1].size, s.tk.amount, r.r.s.held, af.r.s.held);
            }
            assert!(stepped_n >= 1, "book {bi} cell {cell}: a leg steps");
            // u + 1 (not the least) and u - 1 (not restoring) of the tool's leg: WRONG.
            let u = tk0.cut();
            let stater = pos.s.x.key_of(3 - l).unwrap();
            for v in [u + 1, u - 1] {
                let (st, tk, m) = forged_step(&pos.s, l, kt, v, &a, T0, stater, held);
                let sg = ok("a step of another cut stated", &state_step(&w, &pos, &st, &tk, &m), &w.keys);
                let s = Stated { st: nth(&sg, 0, st, LANDED), tk, m, on: pos.s.bound(KIND_POSITION_LIQUIDATE, l, T0), r: r.r.clone() };
                assert!(!step_answered(&w, &s, w.who_of(&pos.s.x.key_of(l).unwrap())), "book {bi} cell {cell}: a cut of {v} where the least is {u} is WRONG");
            }
            // By the stepped side's own key, and by a stranger: refused by the statement.
            for by in [pos.s.x.key_of(l).unwrap(), xk(&w.c)] {
                let (st, tk, m) = forged_step(&pos.s, l, kt, u, &a, T0, by, held);
                refused_at("a step not by the side behind's key", &state_step(&w, &pos, &st, &tk, &m), &w.keys, 1);
            }
        }
    }
}

/// After a step that stands the stater steps again from t0 + 701: at t0 + 700 its step is refused by
/// `KpfBiStateLegsBehind`, at t0 + 800 taken. Where the stater's reserve is called, the step is given back, its time
/// t0 + 701, the reserve as it was.
#[test]
fn the_stater_steps_again_and_given_back() {
    let w = world();
    let specs = books()[0].clone();
    let (pos, r) = legs_pos(&w, &w.b, 400 * KAS, &w.a, 10 * KAS, &specs);
    let a = just_below(&pos.s, SIDE_A, &specs);
    let s = stepped(&w, &pos, &r.r, SIDE_A, 1, &a, T0);
    let af = applied(&w, &s);
    assert!(af.ma.whole);
    let a2 = just_below(&af.pos.s, SIDE_A, &specs);
    let rows = af.pos.s.x.trace_without_at(&a2, 0, T0 + 800);
    let k = Either::legs_step_order(&rows).into_iter().find(|k| af.pos.s.legs_least_step(SIDE_A, *k, &rows).is_some()).expect("a step restores just below the line again");
    let u = af.pos.s.legs_least_step(SIDE_A, k, &rows).unwrap();
    assert!(af.pos.s.legs_step_stated(SIDE_A, k, u, &a2, T0 + 700, af.pos.value as i64, None).is_err_and(|e| e.to_string().contains("before the stater's time")), "the model refuses t0 + 700");
    let (st, tk, m) = forged_step(&af.pos.s, SIDE_A, k, u, &a2, T0 + 700, xk(&w.b), af.pos.value as i64);
    refused_at("a second step at t0 + 700", &state_step(&w, &af.pos, &st, &tk, &m), &w.keys, 1);
    let s2 = stepped(&w, &af.pos, &af.r, SIDE_A, k, &a2, T0 + 800);
    assert!(step_answered(&w, &s2, &w.a), "the second step RIGHT");
    // Given back where the stater's reserve is called.
    let (pos, r) = legs_pos(&w, &w.b, 400 * KAS, &w.a, 10 * KAS, &specs);
    let s = stepped(&w, &pos, &r.r, SIDE_A, 2, &a, T0);
    let called = OLive { s: Reserve { called: 1, ..r.r.s }, op: op(w.k()), ..r.r.clone() };
    let s = Stated { r: called.clone(), ..s };
    let af = applied(&w, &s);
    assert!(!af.ma.whole, "given back where the stater's reserve is called");
    assert_eq!(af.pos.s.x.time_of(SIDE_B), Some(T0 + 701), "the stater's time t0 + 701");
    assert_eq!(af.pos.s.x.time_of(SIDE_A), pos.s.x.time_of(SIDE_A), "the stepped side's as it was");
    assert_eq!(af.r.s, called.s, "the reserve as it was");
}

// ---------------------------------------------------------------- the whole's refusal (item 2, gap A)

/// The whole of several legs behind a reserve (`KpfBiAnswerCloseLegsBehind`): WRONG where a step of any leg restores,
/// RIGHT where none does; RIGHT where two legs share a market (the apply takes no step of the position); RIGHT where the
/// least fee of a step reaches the whole's. The close answer refuses a step either way, and answers a close that cuts
/// WRONG.
#[test]
fn the_whole_of_several_legs() {
    let w = world();
    let specs = books()[1].clone();
    let (pos, _) = legs_pos(&w, &w.b, 400 * KAS, &w.a, 10 * KAS, &specs);
    let held = pos.value as i64;
    // Just below A's line: a step restores, the whole WRONG.
    let a = just_below(&pos.s, SIDE_A, &specs);
    assert!(pos.s.ends_by(KIND_POSITION_LIQUIDATE, SIDE_A, &a, T0, held).is_err(), "the model refuses the whole");
    let (st, tk, e) = whole_legs(&pos.s, SIDE_A, &a, T0, held);
    assert!(!end_answered(&w, &pos, &st, &tk, e.note.side, e.note.asked, &w.a), "the whole WRONG where a step restores");
    // 14 % against A: no step restores, the tool states the whole, RIGHT.
    let deep = against(&specs, 1_400);
    let rows = pos.s.x.trace_without_at(&deep, 0, T0);
    assert!((1..=3).all(|k| pos.s.legs_least_step(SIDE_A, k, &rows).is_none()) && !pos.s.whole_refused(SIDE_A, &rows), "no step restores at 14 %");
    let (st, tk, e) = pos.s.legs_liq_or_step(SIDE_A, &deep, T0, held, None).unwrap().expect("below its line");
    let e = e.expect("the whole");
    assert!(end_answered(&w, &pos, &st, &tk, e.note.side, e.note.asked, &w.a), "the whole RIGHT where no step restores");
    // Two legs of one market, opposite directions (merged; not yet netted): the apply takes no step, the whole RIGHT.
    let one = [spec(0, 1, 10, P10), spec(0, 2, 2, P10)];
    let (pos2, _) = legs_pos(&w, &w.b, 400 * KAS, &w.a, 6 * KAS, &one);
    let low = [P10 * 90 / 100, P10 * 90 / 100];
    let rows = pos2.s.x.trace_without_at(&low, 0, T0);
    let last = *rows.last().unwrap();
    assert!(pos2.s.legs_mark_why().is_some() && pos2.s.margin_of(SIDE_A) + last.gain < pos2.s.mark_line(SIDE_A, &last), "A below its line, two legs of one market");
    let (wd, _) = deepest_step_at(&pos2.s.x.legs, &rows);
    let (ws, es) = last.asked(SIDE_A);
    assert!(h_of(pos2.s.margin_of(SIDE_A) + last.gain, ws, es, wd, last.wa.max(last.wb), &terms(), STEP_FEE_MIN_BEHIND) >= 0, "a step of leg 1 would restore, if the apply took it");
    assert!(!pos2.s.whole_refused(SIDE_A, &rows), "the whole is allowed: the apply takes no step");
    let (st, tk, e) = pos2.s.legs_liq_or_step(SIDE_A, &low, T0, pos2.value as i64, None).unwrap().expect("below its line");
    let e = e.expect("the whole");
    assert!(end_answered(&w, &pos2, &st, &tk, e.note.side, e.note.asked, &w.a), "the whole RIGHT on two legs of one market");
    // A small book: the whole's fee at or below FEE_MIN, the whole RIGHT though a step restores.
    let small = [Spec { n: SC * 4 / 10, ..spec(0, 1, 1, P10) }, Spec { n: SC * 15 / 100, ..spec(1, 2, 1, 2 * P10) }];
    let (pos3, _) = legs_pos(&w, &w.b, 400 * KAS, &w.a, KAS / 2, &small);
    let a3 = just_below(&pos3.s, SIDE_A, &small);
    let rows = pos3.s.x.trace_without_at(&a3, 0, T0);
    let last = *rows.last().unwrap();
    println!("the small book: N {} {}, A's due {}, its line {}", last.wa, last.wb, pos3.s.margin_of(SIDE_A) + last.gain, pos3.s.mark_line(SIDE_A, &last));
    assert!(rate_down(last.wa.max(last.wb), 50) <= STEP_FEE_MIN_BEHIND, "the whole's fee at or below FEE_MIN");
    assert!((1..=2).any(|k| pos3.s.legs_least_step(SIDE_A, k, &rows).is_some()), "a step restores");
    assert!(!pos3.s.whole_refused(SIDE_A, &rows));
    let (st, tk, e) = whole_legs(&pos3.s, SIDE_A, &a3, T0, pos3.value as i64);
    assert!(end_answered(&w, &pos3, &st, &tk, e.note.side, e.note.asked, &w.a), "the whole RIGHT on a small book");
    // The close answer refuses a step either way.
    let (pos, r) = legs_pos(&w, &w.b, 400 * KAS, &w.a, 10 * KAS, &specs);
    let s = stepped(&w, &pos, &r.r, SIDE_A, 1, &a, T0);
    let q = disputed(&w, &s.st, &w.a);
    for force in [true, false] {
        let f = coin(&w.d, w.k());
        let (b, _) = eb::answer_close_behind(&w.lib, &q, &s.on, &s.tk, &w.script("KpfBiAnswerCloseLegsBehind"), xk(&w.d), w.payer(&w.d, &f), Some(force)).expect("built");
        refused_at(if force { "a step answered RIGHT by the close answer" } else { "a step answered WRONG by the close answer" }, &b, &w.keys, 1);
    }
    // A close that says a cut is not stated (review A24A-3: row k's answer would read the cut of its leg).
    let up = against(&turned(&specs), 300);
    let (st, tk, e) = pos.s.ends_by(KIND_POSITION_CLOSE, SIDE_A, &up, T0, held).expect("A closes");
    for (u, k) in [(0, 1), (1, 1), (-1, 1), (SC, 2), (i64::MAX, 1), (-i64::MAX, 1), (-i64::MAX, 2)] {
        let mut cut = PosWithdraw::of_cut(SIDE_A, 0, tk.rows.clone(), k, SC, u);
        cut.amount = tk.amount;
        let st = Statement { arg: cut.arg(), ..st };
        let f = coin(&w.a, w.k());
        let b = eb::state_behind(&w.lib, &pos, &w.script("KpfBiStateLegsBehind"), &st, &cut.said(), e.note.side, e.note.asked, w.payer(&w.a, &f)).expect("built");
        if u == 0 {
            ok("a close that names no leg and no cut", &b, &w.keys);
        } else {
            refused_at("a close that says a cut", &b, &w.keys, 1);
        }
    }
}

/// A position of 183 bytes from the model's match: A long 10 at 10 against B, its legs replaced by `legs` (units, scale,
/// direction, entry) and the margins `am` and `bm` (as build STEP's tests make them).
fn pos183(w: &W, legs: &[(i64, i64, i64, i64)], am: i64, bm: i64) -> OLive<Bilateral> {
    let t = w.tpl(0);
    let long = BilateralOrder { tpl: t.hash(), owner: xk(&w.a), direction: 1, left: 10 * SC, price: P10, margin: 10 * KAS, tip: 0, counter_margin: 0, margin_cap: 0, min_fill: 0, expiry: 0, fee: 0, first: 0, seed: [0; 8] };
    let short = BilateralOrder { owner: xk(&w.b), direction: 2, ..long };
    let m = bilateral_match(&t, &long, long.value(), &short, short.value(), 10 * SC, P10).expect("the model's match");
    let mut x = m.position.stamped(match_stamp(6_000, 6_000));
    let l0 = x.legs[0];
    x.legs = legs.iter().map(|&(u, sc, d, e)| XLeg { size: u, scale: sc, dir: d, entry: e, ..l0 }).collect();
    x.count = legs.len() as i64;
    (x.a_margin, x.b_margin) = (am, bm);
    x.check().expect("a position of these legs");
    OLive { s: x.clone(), value: x.pot() as u64, id: Some(w.oid), op: op(w.k()), daa: 6_000 }
}

/// A whole liquidation of `side` on the 183 form as the rule writes it without the refusal (build STEP's `whole`).
fn whole183(x: &Bilateral, side: i64, a: &[i64], t0: i64, held: i64) -> (Statement, PosWithdraw) {
    let named = x.end_named();
    let rows = x.trace_without_at(a, named, t0);
    let last = *rows.last().unwrap();
    let pot = x.pot();
    let mut am = (x.a_margin + last.gain).clamp(0, pot);
    let mut bm = pot - am;
    let mine = if side == SIDE_A { am } else { bm };
    let fee = rate_down(last.wa.max(last.wb), x.t.liq_fee_bps).min(mine);
    if side == SIDE_A {
        am -= fee;
    } else {
        bm -= fee;
    }
    if am < PAY_MIN {
        bm += am;
        am = 0;
    }
    if bm < PAY_MIN {
        am += bm;
        bm = 0;
    }
    let stater = x.key_of(3 - side).unwrap();
    let e = BilateralEnd { pay_a: am, pay_b: bm, fee, to_applier: 0 };
    let outs = x.end_outs(&e, &stater).expect("entries");
    let leave = (named == 1).then(|| (Head::of(&x.legs[0]), units_of(&x.legs[0])));
    let tk = PosWithdraw { side, amount: fee, rows, skip: named, leave };
    let b = x.bound(KIND_POSITION_LIQUIDATE, side, t0);
    (Statement { position: b.hash(), dispute_period: x.dispute_period, max_delay: x.t.late_daa, kind: KIND_POSITION_LIQUIDATE, t0, arg: tk.arg(), outs, bond: x.bond_of(3 - side), stater_key: stater, held }, tk)
}

/// `st` (saying `tk`) on the 183 position `pos` through `KpfBiState`, point 0 disputed by `by` and answered by the script
/// its kind and cut take: the verdict, the answer taken, the other refused.
fn answered183(w: &W, pos: &OLive<Bilateral>, st: &Statement, tk: &PosWithdraw, by: &Keypair) -> bool {
    let who = w.who_of(&st.stater_key);
    let f = coin(who, w.k());
    let b = tb::bilateral_state(&w.lib, pos, &w.script("KpfBiState"), st, &tk.said(), w.payer(who, &f)).expect("built");
    let sg = ok("a statement on the 183 form", &b, &w.keys);
    w.stack_of("KpfBiState", &sg);
    let q = disputed(w, &nth(&sg, 0, *st, LANDED), by);
    let on = pos.s.bound_by(st.kind, tk.side, st.t0, &st.stater_key);
    let name = if st.kind == KIND_POSITION_WITHDRAW || is_step(st.kind, tk) { "KpfBiAnswerWithdraw" } else { "KpfBiAnswerClose" };
    let ans = |force: Option<bool>| {
        let f = coin(&w.c, w.k());
        tb::bilateral_answer_withdraw(&w.lib, &q, &on, tk, &w.script(name), xk(&w.c), w.payer(&w.c, &f), force).expect("an answer")
    };
    let (b, right) = ans(None);
    w.stack_of(name, &ok(if right { "answered RIGHT" } else { "answered WRONG" }, &b, &w.keys));
    refused_at("the other verdict", &ans(Some(!right)).0, &w.keys, 1);
    right
}

/// The refusal of build STEP, of the largest leg alone (the first row that adds the most to either side's notional,
/// n - 1 of its n units): what gap A was.
fn largest_alone_refuses(x: &Bilateral, side: i64, rows: &[Row]) -> bool {
    let last = rows.last().unwrap();
    let (_, kl) = Bilateral::largest_leg_at(rows);
    let (l, row) = (x.legs[kl - 1], rows[kl - 1]);
    let wk = last.wa.max(last.wb);
    if l.size < 2 || rate_down(wk, x.t.liq_fee_bps) <= STEP_FEE_MIN {
        return false;
    }
    let (due, ws, e) = x.line_parts(side, last);
    let w = worth(l.size - 1, row.a, l.scale);
    due - step_fee(w, wk, x.t.liq_fee_bps, STEP_FEE_MIN) >= rate_up((ws - w).max(0), x.t.mmr_bps + x.t.g_bps) + e
}

/// Gap A (docs/DESIGN-LAYOUT-W3.md, "STEP-LEGS", SL.2), books A1 and A2: A in the position with 12 KAS, long a coarse leg
/// (one indivisible unit at 110, then two at 55) and short 45 units at 2; the coarse leg falls 4 %. The largest leg's
/// n - 1 units do not restore (A1: it has no step), so the rule of the largest leg allowed the whole; a step of leg 2
/// restores, so the whole is WRONG, and that step RIGHT. On the 183 form (`KpfBiAnswerClose`) and behind a reserve
/// (`KpfBiAnswerCloseLegsBehind`, the position of LEGS's book with its legs so).
#[test]
fn gap_a_books() {
    let w = world();
    for (book, (n1, x1)) in [("A1", (1i64, 110 * KAS)), ("A2", (2, 55 * KAS))] {
        let legs = [(n1, 1, LONG, x1), (45 * SC, SC, SHORT, 2 * KAS)];
        let pos = pos183(&w, &legs, 12 * KAS, 12 * KAS);
        let held = pos.value as i64;
        let a = [x1 * 96 / 100, 2 * KAS];
        let rows = pos.s.trace_at(&a, T0);
        assert!(pos.s.below_line(SIDE_A, rows.last().unwrap()), "{book}: A below its line");
        assert_eq!(Bilateral::largest_leg_at(&rows).1, 1, "{book}: the coarse leg is the largest");
        assert!(!largest_alone_refuses(&pos.s, SIDE_A, &rows), "{book}: the rule of the largest leg allowed the whole");
        assert!(pos.s.least_step(SIDE_A, 1, &rows).is_none() && pos.s.least_step(SIDE_A, 2, &rows).is_some(), "{book}: leg 2's step restores, leg 1's does not");
        assert!(pos.s.whole_refused(SIDE_A, &rows), "{book}: the whole refused");
        let (st, tk) = whole183(&pos.s, SIDE_A, &a, T0, held);
        assert!(!answered183(&w, &pos, &st, &tk, &w.a), "{book}, 183: the whole WRONG");
        let (st, tk, e) = pos.s.liq_or_step(SIDE_A, &a, T0, held).unwrap().unwrap();
        assert!(e.is_none() && tk.cut_k() == 2, "{book}: the tool steps leg 2");
        println!("{book}, 183: leg 2 cut by {} of {}, the fee {}", tk.cut(), 45 * SC, tk.amount);
        assert!(answered183(&w, &pos, &st, &tk, &w.a), "{book}, 183: the step of leg 2 RIGHT");
        // Behind a reserve: B behind, A in the position with 12 KAS, its legs so.
        let (real, _) = legs_pos(&w, &w.b, 400 * KAS, &w.a, 10 * KAS, &books()[0]);
        let mut e = real.s.clone();
        e.x.legs[0] = XLeg { size: n1, scale: 1, dir: LONG, entry: x1, ..e.x.legs[0] };
        e.x.legs[1] = XLeg { size: 45 * SC, scale: SC, dir: SHORT, entry: 2 * KAS, ..e.x.legs[1] };
        e.x.a_margin = 12 * KAS;
        e.check().expect("a position of these legs");
        let pos = OLive { s: e.clone(), value: e.pot() as u64, op: op(w.k()), ..real.clone() };
        let held = pos.value as i64;
        let rows = e.x.trace_without_at(&a, 0, T0);
        assert!(e.legs_least_step(SIDE_A, 2, &rows).is_some() && e.whole_refused(SIDE_A, &rows), "{book}, behind: leg 2 restores, the whole refused");
        let (st, tk, en) = whole_legs(&e, SIDE_A, &a, T0, held);
        assert!(!end_answered(&w, &pos, &st, &tk, en.note.side, en.note.asked, &w.a), "{book}, behind: the whole WRONG");
        let (st, tk, m) = e.legs_stepped_by(SIDE_A, 2, &a, T0, held, None).expect("a step of leg 2");
        let sg = ok("a step of leg 2 stated", &state_step(&w, &pos, &st, &tk, &m), &w.keys);
        let s = Stated { st: nth(&sg, 0, st, LANDED), tk, m, on: e.bound(KIND_POSITION_LIQUIDATE, SIDE_A, T0), r: real_reserve(&w) };
        assert!(step_answered(&w, &s, &w.a), "{book}, behind: the step of leg 2 RIGHT");
    }
}

/// A reserve to stand in a `Stated` that is never applied.
fn real_reserve(w: &W) -> OLive<Reserve> {
    open(w, &w.b, 10 * KAS).r
}

// ---------------------------------------------------------------- the merges (gaps B and C)

/// A position of one leg of market `market` with both sides behind (cell c): A long `units` at `x` behind `ra`, B short
/// behind `rb`; the position and the two reserves after their takes.
fn cell_c(w: &W, ra: &Opened, rb: &Opened, market: usize, way: i64, units: i64, x: i64) -> (OLive<Either>, Opened, Opened) {
    let tpl = known(w.tpl(market).bytes());
    let (oa, ob) = if way == 1 { (&w.a, &w.b) } else { (&w.b, &w.a) };
    let (r_long, r_short) = if way == 1 { (ra, rb) } else { (rb, ra) };
    let long = place(w, &order(tpl, oa, Some(r_long), 1, units * SC, x, 0, 0), 6_000);
    let short = place(w, &order(tpl, ob, Some(r_short), 2, units * SC, x, 0, 0), 6_000);
    let (t1, t2) = (w.take(), w.scripts.iter().filter(|s| s.s == "KpfResTakeLeg").nth(1).cloned().unwrap());
    let bl = Behind { reserve: &r_long.r, seed: r_long.seed, row: market, take: &t1 };
    let bs = Behind { reserve: &r_short.r, seed: r_short.seed, row: market, take: &t2 };
    let f = coin(&w.f, w.k());
    let (bt, mb) = eb::match_behind(&w.lib, &w.tpl(market), &long, &short, Some(&bl), Some(&bs), &w.script("KpfOrderMatchBehind"), units * SC, x, w.payer(&w.f, &f)).expect("a match of two sides behind");
    let sg = ok("a match of two sides behind", &bt, &w.keys);
    let p = find(w, &sg, &mb.m.position.hash(), mb.m.position.clone(), 6_000);
    let (na, nb) = (mb.a.unwrap(), mb.b.unwrap());
    let (na, nb) = if way == 1 { (na, nb) } else { (nb, na) };
    let ra2 = Opened { r: find(w, &sg, &na.hash(), na, 6_000), seed: ra.seed };
    let rb2 = Opened { r: find(w, &sg, &nb.hash(), nb, 6_000), seed: rb.seed };
    (p, ra2, rb2)
}

/// The merge of `p1` and `p2` as `KpfBiMergeBehind` would write it signed `by`, whatever its refusals, built: the one
/// position computed by the model's arithmetic (`Either::merged_any`).
fn forged_merge(w: &W, p1: &OLive<Either>, p2: &OLive<Either>, by: By) -> OBuilt {
    let f = vec![fund_at(xk(&w.f), w.k(), 6_600)];
    let (one, back) = Either::merged_any(&p1.s, p1.value as i64, p1.daa as i64, &p2.s, p2.value as i64, p2.daa as i64, 6_600, by).expect("the merge's arithmetic");
    eb::merge_behind_as(&w.lib, p1, p2, &w.script("KpfBiMergeBehind"), by, &one, &back, w.payer(&w.f, &f)).expect("built")
}

/// Gap B (docs/DESIGN-LAYOUT-W3.md, "STEP-LEGS", SL.3): with both sides behind, a merge is signed by both. Of two
/// markets, by nobody, by A alone and by B alone it is refused, by the model and (forged) by `KpfBiMergeBehind`; by both
/// it is taken, each side's time 2 more. Of one market (opposite directions, to be netted) the same: by nobody refused,
/// by both taken.
#[test]
fn gap_b_cell_c_merge() {
    let w = world();
    let ra = open(&w, &w.a, 400 * KAS);
    let rb = open(&w, &w.b, 400 * KAS);
    let (p1, ra, rb) = cell_c(&w, &ra, &rb, 0, 1, 10, P10);
    let (p2, ra, rb) = cell_c(&w, &ra, &rb, 1, 1, 10, 2 * P10);
    assert!(p1.s.mark_both() && p1.s.marked(), "cell c, marked orders");
    for by in [By::Nobody, By::A, By::B] {
        let why = Either::merged(&p1.s, p1.value as i64, p1.daa as i64, &p2.s, p2.value as i64, p2.daa as i64, 6_000, by).expect_err("refused");
        assert!(why.to_string().contains("signed by both"), "{by:?}: {why}");
        refused_at(&format!("a merge of two markets with both sides behind by {by:?}"), &forged_merge(&w, &p1, &p2, by), &w.keys, 1);
    }
    let f = coin(&w.f, w.k());
    let (b, one) = eb::merge_behind(&w.lib, &p1, &p2, &w.script("KpfBiMergeBehind"), By::Both, w.payer(&w.f, &f)).expect("by both");
    w.stack_of("KpfBiMergeBehind", &ok("a merge of two markets by both", &b, &w.keys));
    assert_eq!((one.x.time_of(SIDE_A), one.x.time_of(SIDE_B)), (p1.s.x.time_of(SIDE_A).map(|t| t + 2), p1.s.x.time_of(SIDE_B).map(|t| t + 2)), "each side's time 2 more: its own act");
    // One market, opposite directions: by nobody refused, by both taken.
    let (p3, ra, rb) = cell_c(&w, &ra, &rb, 2, 1, 10, 3 * P10);
    let (p4, _, _) = cell_c(&w, &ra, &rb, 2, 2, 4, 3 * P10);
    assert!(Either::merged(&p3.s, p3.value as i64, p3.daa as i64, &p4.s, p4.value as i64, p4.daa as i64, 6_000, By::Nobody).is_err_and(|y| y.to_string().contains("signed by both")));
    refused_at("a merge of one market with both sides behind by nobody", &forged_merge(&w, &p3, &p4, By::Nobody), &w.keys, 1);
    let f = coin(&w.f, w.k());
    let (b, one) = eb::merge_behind(&w.lib, &p3, &p4, &w.script("KpfBiMergeBehind"), By::Both, w.payer(&w.f, &f)).expect("one market, by both");
    ok("a merge of one market with both sides behind by both", &b, &w.keys);
    assert_eq!(one.x.legs.len(), 2);
}

/// Gap C (docs/DESIGN-LAYOUT-W3.md, "STEP-LEGS", SL.4): no merge puts two legs of one market and one direction on a
/// position behind a reserve. Two fills of one market and one direction, refused by the model and (forged) by
/// `KpfBiMergeBehind`; the same where the pair is with the first position's first leg (the first shown whole); the fee
/// twin the same. Opposite directions are taken, and set off by the net.
#[test]
fn gap_c_one_market_one_direction() {
    let w = world();
    let refused_both = |p1: &OLive<Either>, p2: &OLive<Either>, what: &str| {
        let why = Either::merged(&p1.s, p1.value as i64, p1.daa as i64, &p2.s, p2.value as i64, p2.daa as i64, 6_600, By::Nobody).expect_err("refused");
        assert!(why.to_string().contains("one market and one direction"), "{what}: {why}");
        refused_at(what, &forged_merge(&w, p1, p2, By::Nobody), &w.keys, 1);
    };
    // Two fills of market 0, A long in both, B behind.
    let r = open(&w, &w.b, 400 * KAS);
    let (p1, r) = facing(&w, &r, &w.b, &w.a, 10 * KAS, spec(0, 1, 10, P10));
    let (p2, r) = facing(&w, &r, &w.b, &w.a, 10 * KAS, spec(0, 1, 5, P10 * 11 / 10));
    refused_both(&p1, &p2, "two fills of one market and one direction");
    // The first of two legs (market 0 long, market 1 short), the second market 0 long: the pair is the first's first leg.
    let (p3, r) = facing(&w, &r, &w.b, &w.a, 10 * KAS, spec(1, 2, 5, 2 * P10));
    let f = vec![fund_at(xk(&w.f), w.k(), 6_300)];
    let (b, m13) = eb::merge_behind(&w.lib, &p1, &p3, &w.script("KpfBiMergeBehind"), By::Nobody, w.payer(&w.f, &f)).expect("two markets");
    let p13 = find(&w, &ok("two markets merged", &b, &w.keys), &m13.hash(), m13, 6_300);
    refused_both(&p13, &p2, "a leg of the second of one market and one direction with the first's first leg");
    // Opposite directions: taken, and netted.
    let (p4, _) = facing(&w, &r, &w.b, &w.a, 10 * KAS, spec(0, 2, 4, P10));
    let f = vec![fund_at(xk(&w.f), w.k(), 6_300)];
    let (b, one) = eb::merge_behind(&w.lib, &p1, &p4, &w.script("KpfBiMergeBehind"), By::Nobody, w.payer(&w.f, &f)).expect("opposite directions");
    let sg = ok("one market, opposite directions", &b, &w.keys);
    w.stack_of("KpfBiMergeBehind", &sg);
    let one = find(&w, &sg, &one.hash(), one, 6_300);
    let f = vec![fund_at(xk(&w.f), w.k(), 6_600)];
    let (b, after, _, _) = eb::net_behind(&w.lib, &one, &w.script("KpfBiNetBehind"), 0, 1, By::Nobody, w.payer(&w.f, &f)).expect("set off");
    ok("the two legs set off", &b, &w.keys);
    assert_eq!(after.x.legs.len(), 1, "one leg left");
    // The fee twin: two fills of market 0 with a fee, one direction, refused; opposite taken.
    let fee = |s: Spec| Spec { fee: Some(5_000), ..s };
    let r = open(&w, &w.b, 400 * KAS);
    let (q1, r) = facing(&w, &r, &w.b, &w.a, 10 * KAS, fee(spec(0, 1, 10, P10)));
    let (q2, r) = facing(&w, &r, &w.b, &w.a, 10 * KAS, fee(spec(0, 1, 5, P10)));
    let why = Either::merged_fee(&q1.s, q1.value as i64, q1.daa as i64, &q2.s, q2.value as i64, q2.daa as i64, 6_000).expect_err("refused");
    assert!(why.to_string().contains("one market and one direction"), "{why}");
    let (one, back) = Either::merged_fee_any(&q1.s, q1.value as i64, q1.daa as i64, &q2.s, q2.value as i64, q2.daa as i64, 6_000).expect("the arithmetic");
    let f = coin(&w.f, w.k());
    let b = eb::merge_behind_fee_as(&w.lib, &q1, &q2, &w.script("KpfBiMergeHoldingFeeBehind"), &one, &back, w.payer(&w.f, &f)).expect("built");
    refused_at("two fee fills of one market and one direction", &b, &w.keys, 1);
    let (q3, _) = facing(&w, &r, &w.b, &w.a, 10 * KAS, Spec { way: 2, ..fee(spec(0, 2, 4, P10)) });
    let f = coin(&w.f, w.k());
    let (b, _) = eb::merge_behind_fee(&w.lib, &q1, &q3, &w.script("KpfBiMergeHoldingFeeBehind"), w.payer(&w.f, &f)).expect("opposite directions with a fee");
    w.stack_of("KpfBiMergeHoldingFeeBehind", &ok("fee legs of one market, opposite directions", &b, &w.keys));
}

// ---------------------------------------------------------------- the model, at random

/// What a step of `w` leaves above the side's floor (sompi; below nothing: it does not restore), the side due `due`, its
/// notional `ws` and what it keeps whole `es`, the whole's notional `wk`, at the terms `t` and the least fee `fee_min`.
fn h_of(due: i64, ws: i64, es: i64, w: i64, wk: i64, t: &XTerms, fee_min: i64) -> i64 {
    due - step_fee(w, wk, t.liq_fee_bps, fee_min) - rate_up((ws - w).max(0), t.mmr_bps + t.g_bps) - es
}

/// The refusal is sound and complete but for rounding (docs/DESIGN-LAYOUT-W3.md, "STEP-LEGS", SL.2), on random books of
/// both forms: wherever the whole is refused, the leg whose deepest step is worth the most has a least step, and that
/// step is stated and answered RIGHT by the model; wherever a step of any leg restores by two sompi or more (and the
/// whole's fee is above FEE_MIN, and behind a reserve the apply takes a step), the whole is refused.
#[test]
fn random_books_the_refusal_is_sound() {
    let mut seed: u64 = 0x57e9_1e65;
    let mut rnd = |m: u64| {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        seed % m
    };
    let t = terms();
    let (ka, kb) = ([0x11u8; 32], [0x22u8; 32]);
    let (mut refused_n, mut complete_n, mut below_n, mut owed_n) = (0, 0, 0, 0);
    // The 183 form: one to six legs of mixed scales.
    for book in 0..1_500 {
        let n = 1 + rnd(6) as usize;
        let legs: Vec<XLeg> = (0..n)
            .map(|_| {
                let sc = [1, 100, SC][rnd(3) as usize];
                let size = if sc == 1 { 1 + rnd(4) as i64 } else { (1 + rnd(40) as i64) * sc / 2 };
                let entry = if sc == 1 { (20 + rnd(100) as i64) * KAS } else { (5 + rnd(30) as i64) * P10 / 10 };
                XLeg { market: [0x41; 32], committee: [0x53; 32], scale: sc, price_max: 1_000 * P10, size, dir: if rnd(2) == 0 { LONG } else { SHORT }, entry }
            })
            .collect();
        let x = Bilateral { t, legs: legs.clone(), a_key: ka, b_key: kb, a_margin: (1 + rnd(40) as i64) * KAS / 2, b_margin: (1 + rnd(40) as i64) * KAS / 2, cooldown: 0, dispute_period: 600, bond_bps: 1_000, a_counter_margin: 0, b_counter_margin: 0, birth: [[1; 8], [2; 8]], count: n as i64, a_cooldown: 6_000, b_cooldown: 6_000, fees: vec![] };
        if x.check().is_err() {
            continue;
        }
        let a: Vec<i64> = legs.iter().map(|l| (l.entry * (80 + rnd(41) as i64) / 100).max(1)).collect();
        let rows = x.trace_at(&a, T0);
        let side = if rnd(2) == 0 { SIDE_A } else { SIDE_B };
        if !x.below_line(side, rows.last().unwrap()) {
            continue;
        }
        below_n += 1;
        let held = x.pot();
        let last = *rows.last().unwrap();
        let wk = last.wa.max(last.wb);
        if x.whole_refused(side, &rows) {
            refused_n += 1;
            let (_, kd) = deepest_step_at(&x.legs, &rows);
            assert!(x.least_step(side, kd as i64, &rows).is_some(), "183 book {book}: refused, and leg {kd} has a least step");
            match x.step(side, kd as i64, &a, T0, held) {
                Ok((st, tk)) => assert!(x.bound(KIND_POSITION_LIQUIDATE, side, T0).end_right(KIND_POSITION_LIQUIDATE, &tk, &st.stater_key, &st.outs, held), "183 book {book}: RIGHT"),
                // (The stater's margin does not cover the side's gain: the stater is below its own line and its whole is
                // allowed (its due is nothing), so the position is not held: the side liquidates the stater.)
                Err(_) => {
                    owed_n += 1;
                    let other = 3 - side;
                    assert!(x.below_line(other, &last) && !x.whole_refused(other, &rows), "183 book {book}: the step cannot be stated, and the stater is the side's to liquidate whole");
                }
            }
        }
        let (due, ws, es) = x.line_parts(side, &last);
        for (i, l) in legs.iter().enumerate() {
            let wd = worth(l.size - 1, rows[i].a, l.scale);
            if l.size >= 2 && rate_down(wk, t.liq_fee_bps) > STEP_FEE_MIN && h_of(due, ws, es, wd, wk, &t, STEP_FEE_MIN) >= 2 {
                complete_n += 1;
                assert!(x.whole_refused(side, &rows), "183 book {book}: leg {} restores by two sompi or more, so the whole is refused", i + 1);
            }
        }
    }
    println!("183: {below_n} books below the line, {refused_n} wholes refused ({owed_n} where the stater's margin does not cover the side's gain), {complete_n} legs that restore");
    assert!(refused_n > 50 && complete_n > 50, "the books reach both ends");
    // Behind a reserve: two to four legs of distinct markets, either side behind.
    let (mut refused_n, mut complete_n, mut below_n) = (0, 0, 0);
    for book in 0..1_500 {
        let n = 2 + rnd(3) as usize;
        let behind = if rnd(2) == 0 { SIDE_A } else { SIDE_B };
        let p = 3 - behind;
        let legs: Vec<XLeg> = (0..n)
            .map(|i| {
                let sc = [1, SC][rnd(2) as usize];
                let size = if sc == 1 { 1 + rnd(4) as i64 } else { (1 + rnd(20) as i64) * SC / 2 };
                let entry = if sc == 1 { (20 + rnd(100) as i64) * KAS } else { (5 + rnd(30) as i64) * P10 / 10 };
                XLeg { market: [i as u8 + 1; 32], committee: [0x53; 32], scale: sc, price_max: 1_000 * P10, size, dir: if rnd(2) == 0 { LONG } else { SHORT }, entry }
            })
            .collect();
        let m = (1 + rnd(60) as i64) * KAS / 2;
        let x = Bilateral { t, legs: legs.clone(), a_key: ka, b_key: kb, a_margin: if p == SIDE_A { m } else { 0 }, b_margin: if p == SIDE_B { m } else { 0 }, cooldown: 0, dispute_period: 600, bond_bps: 1_000, a_counter_margin: 0, b_counter_margin: 0, birth: [[1; 8], [2; 8]], count: n as i64 + MARK, a_cooldown: 6_000, b_cooldown: 6_000, fees: vec![] };
        let sid = [0x5a; 32];
        let e = Either { x, sid_a: if behind == SIDE_A { sid } else { NONE }, sid_b: if behind == SIDE_B { sid } else { NONE } };
        if e.check().is_err() {
            continue;
        }
        let a: Vec<i64> = legs.iter().map(|l| (l.entry * (80 + rnd(41) as i64) / 100).max(1)).collect();
        let rows = e.x.trace_without_at(&a, 0, T0);
        let last = *rows.last().unwrap();
        let gp = if p == SIDE_A { last.gain } else { -last.gain };
        let due = e.margin_of(p) + gp;
        if due >= e.mark_line(p, &last) {
            continue;
        }
        below_n += 1;
        let held = e.pot();
        let wk = last.wa.max(last.wb);
        if e.whole_refused(p, &rows) {
            refused_n += 1;
            let (_, kd) = deepest_step_at(&e.x.legs, &rows);
            let (st, tk, _) = e.legs_stepped_by(p, kd as i64, &a, T0, held, None).unwrap_or_else(|y| panic!("behind, book {book}: refused, and leg {kd}'s step: {y}"));
            assert!(e.bound(KIND_POSITION_LIQUIDATE, p, T0).end_right(KIND_POSITION_LIQUIDATE, &tk, &st.stater_key, &st.outs, held), "behind, book {book}: RIGHT");
        }
        let (ws, es) = last.asked(p);
        for (i, l) in legs.iter().enumerate() {
            let wd = worth(l.size - 1, rows[i].a, l.scale);
            if l.size >= 2 && rate_down(wk, t.liq_fee_bps) > STEP_FEE_MIN_BEHIND && h_of(due, ws, es, wd, wk, &t, STEP_FEE_MIN_BEHIND) >= 2 {
                complete_n += 1;
                assert!(e.whole_refused(p, &rows), "behind, book {book}: leg {} restores by two sompi or more, so the whole is refused", i + 1);
            }
        }
    }
    println!("behind a reserve: {below_n} books below the line, {refused_n} wholes refused, {complete_n} legs that restore");
    assert!(refused_n > 50 && complete_n > 50, "the books reach both ends");
}

// ---------------------------------------------------------------- bytes, stacks, masses

/// The five scripts' bytes as built, and the deepest stack each asked over this test's paths (build STEP-LEGS; the
/// statement 4,789 bytes since the corrections of review IR24, the scale said and the cut held; the two closes 5,204 and
/// 4,077 bytes before those of review IR25, a trace not the position's read no further).
const STATE_LEGS_LEN: usize = 2_963;
const CLOSE_LEGS_LEN: usize = 3_043;
const CLOSE_LEN: usize = 2_747;
const MERGE_LEN: usize = 2_789;
const MERGE_FEE_LEN: usize = 2_911;

/// The bytes of the five scripts, pinned; the deepest stack of each script over the heaviest paths (a step of four
/// legs, two with a fee, stated, answered and applied; the whole of four legs answered; the whole of six legs on the
/// 183 form answered; the merges), each within the budget of 230; and the masses of the heaviest transactions, each
/// under 100,000 in every dimension (nodes of v2.0.1 refuse more before Toccata).
#[test]
fn sizes_stacks_and_masses() {
    for (name, len) in [("KpfBiStateLegsBehind", STATE_LEGS_LEN), ("KpfBiAnswerCloseLegsBehind", CLOSE_LEGS_LEN), ("KpfBiAnswerClose", CLOSE_LEN), ("KpfBiMergeBehind", MERGE_LEN), ("KpfBiMergeHoldingFeeBehind", MERGE_FEE_LEN)] {
        let got = kpf_protocol::split::most_len(name);
        println!("{name}: {got} bytes");
        assert_eq!(got, len, "{name}'s size as pinned");
    }
    let w = world();
    let under = |what: &str, m: &kpf_protocol::tx::MassReport| {
        println!("{what}: {} bytes, compute mass {}, transient mass {} (normalized {}), storage mass {}", m.size, m.compute, m.transient, m.transient_normalized, m.storage);
        assert!(m.compute < 100_000 && m.transient < 100_000 && m.storage < 100_000, "{what}: under 100,000 in every dimension");
    };
    // A step of four legs, two with a fee: stated, answered, applied.
    let specs = [Spec { fee: Some(5_000), ..spec(0, 1, 10, P10) }, spec(1, 2, 5, 2 * P10), spec(2, 1, 4, 3 * P10), Spec { fee: Some(-5_000), ..spec(3, 2, 8, P10 / 2) }];
    let (pos, r) = legs_pos(&w, &w.b, 400 * KAS, &w.a, 10 * KAS, &specs);
    let a = just_below(&pos.s, SIDE_A, &specs);
    let rows = pos.s.x.trace_without_at(&a, 0, T0);
    let k = Either::legs_step_order(&rows).into_iter().find(|k| pos.s.legs_least_step(SIDE_A, *k, &rows).is_some()).expect("a step of four legs");
    let s = stepped(&w, &pos, &r.r, SIDE_A, k, &a, T0);
    assert!(step_answered(&w, &s, &w.a));
    let af = applied(&w, &s);
    assert!(af.ma.whole, "{:?}", af.ma.why);
    under("the apply of a step of four legs, two with a fee", &af.sg.mass);
    // The whole of four legs answered WRONG (the answer shows the four legs).
    let (st, tk, e) = whole_legs(&pos.s, SIDE_A, &a, T0, pos.value as i64);
    let who = w.who_of(&st.stater_key);
    let f = coin(who, w.k());
    let sg = ok("the whole of four legs", &eb::state_behind(&w.lib, &pos, &w.script("KpfBiStateLegsBehind"), &st, &tk.said(), e.note.side, e.note.asked, w.payer(who, &f)).expect("built"), &w.keys);
    w.stack_of("KpfBiStateLegsBehind", &sg);
    let q = disputed(&w, &nth(&sg, 0, st, LANDED), &w.a);
    let f = coin(&w.d, w.k());
    let (b, right) = eb::answer_close_behind(&w.lib, &q, &pos.s.bound(KIND_POSITION_LIQUIDATE, SIDE_A, T0), &tk, &w.script("KpfBiAnswerCloseLegsBehind"), xk(&w.d), w.payer(&w.d, &f), None).expect("an answer");
    assert!(!right);
    let sg = ok("the whole of four legs answered", &b, &w.keys);
    w.stack_of("KpfBiAnswerCloseLegsBehind", &sg);
    under("the answer of the whole of four legs", &sg.mass);
    // The whole of six legs on the 183 form answered WRONG (the answer shows the six legs).
    let legs6: Vec<(i64, i64, i64, i64)> = (0..6).map(|i| ((2 + i) * SC, SC, if i % 2 == 0 { LONG } else { SHORT }, P10)).collect();
    let pos6 = pos183(&w, &legs6, 20 * KAS, 30 * KAS);
    let a6: Vec<i64> = (10..2_000)
        .step_by(10)
        .map(|bp| legs6.iter().map(|l| if l.2 == LONG { P10 * (BPS - bp) / BPS } else { P10 * (BPS + bp) / BPS }).collect::<Vec<i64>>())
        .find(|a| pos6.s.below_line(SIDE_A, pos6.s.trace_at(a, T0).last().unwrap()))
        .expect("a move puts A below its line");
    let rows6 = pos6.s.trace_at(&a6, T0);
    assert!(pos6.s.below_line(SIDE_A, rows6.last().unwrap()) && pos6.s.whole_refused(SIDE_A, &rows6), "six legs: A below its line, a step restores");
    let (st, tk) = whole183(&pos6.s, SIDE_A, &a6, T0, pos6.value as i64);
    let fb = coin(&w.b, w.k());
    let sg = ok("the whole of six legs", &tb::bilateral_state(&w.lib, &pos6, &w.script("KpfBiState"), &st, &tk.said(), w.payer(&w.b, &fb)).expect("built"), &w.keys);
    let q = disputed(&w, &nth(&sg, 0, st, LANDED), &w.a);
    let f = coin(&w.c, w.k());
    let (b, right) = tb::bilateral_answer_withdraw(&w.lib, &q, &pos6.s.bound(KIND_POSITION_LIQUIDATE, SIDE_A, T0), &tk, &w.script("KpfBiAnswerClose"), xk(&w.c), w.payer(&w.c, &f), None).expect("an answer");
    assert!(!right);
    let sg = ok("the whole of six legs answered", &b, &w.keys);
    w.stack_of("KpfBiAnswerClose", &sg);
    under("the answer of the whole of six legs (183)", &sg.mass);
    // The merges: three legs and one; two fee legs and one.
    let (p3, r3) = legs_pos(&w, &w.b, 400 * KAS, &w.a, 10 * KAS, &[spec(0, 1, 10, P10), spec(1, 2, 5, 2 * P10), spec(2, 1, 4, 3 * P10)]);
    let (p1, _) = facing(&w, &r3, &w.b, &w.a, 10 * KAS, spec(3, 2, 8, P10 / 2));
    let f = vec![fund_at(xk(&w.f), w.k(), 6_900)];
    let (b, _) = eb::merge_behind(&w.lib, &p3, &p1, &w.script("KpfBiMergeBehind"), By::Nobody, w.payer(&w.f, &f)).expect("three legs and one");
    let sg = ok("a merge of three legs and one", &b, &w.keys);
    w.stack_of("KpfBiMergeBehind", &sg);
    under("a merge of three legs and one", &sg.mass);
    let fee = |s: Spec| Spec { fee: Some(5_000), ..s };
    let (q2, rq) = legs_pos(&w, &w.b, 400 * KAS, &w.a, 10 * KAS, &[fee(spec(0, 1, 10, P10)), fee(spec(1, 2, 5, 2 * P10))]);
    let (q1, _) = facing(&w, &rq, &w.b, &w.a, 10 * KAS, fee(spec(2, 1, 4, 3 * P10)));
    let f = vec![fund_at(xk(&w.f), w.k(), 6_900)];
    let (b, _) = eb::merge_behind_fee(&w.lib, &q2, &q1, &w.script("KpfBiMergeHoldingFeeBehind"), w.payer(&w.f, &f)).expect("two fee legs and one");
    let sg = ok("a merge of two fee legs and one", &b, &w.keys);
    w.stack_of("KpfBiMergeHoldingFeeBehind", &sg);
    under("a merge of two fee legs and one", &sg.mass);
    let most = w.most.borrow().clone();
    println!("deepest stacks, of 244 (budget {BUDGET}): {most:?}");
    for (name, d) in STACKS {
        assert_eq!(most[name], d, "{name}'s deepest stack, as pinned");
    }
}

/// The deepest stack each script asked over `sizes_stacks_and_masses`'s paths (build STEP-LEGS; build OUT, docs/DESIGN-LEG-OUT.md:
/// the statement 126 to 129, the end 120 to 121, the apply 193 to 195; the library compiled for size, docs/SIZE-V23.md:
/// 129, 121, 195, 121, 122, 192 and 202 to these).
const STACKS: [(&str, usize); 7] = [("KpfBiStateLegsBehind", 49), ("KpfBiAnswerWithdrawBehind", 55), ("KpfBiApplyWithdrawLegsBehind", 64), ("KpfBiAnswerCloseLegsBehind", 50), ("KpfBiAnswerClose", 45), ("KpfBiMergeBehind", 50), ("KpfBiMergeHoldingFeeBehind", 45)];
