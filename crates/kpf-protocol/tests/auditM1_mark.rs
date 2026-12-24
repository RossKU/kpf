//! Marks on the live forms, step 1 (docs/DESIGN-MARK-LIVE.md, "As built, step 1"), at the engine: a withdrawal of the
//! whole (kind 2) on the 249-byte form with one side in the position and the other behind its reserve, one leg, no
//! holding fee. `KpfBiStateBehind` states it (its one output flag 3, computed from the last row), `KpfBiAnswerWithdrawBehind`
//! answers its end, `KpfBiApplyWithdrawBehind` applies it with the reserve in one transaction or gives the position back.
//!
//! - `cell_a_*`, `cell_b_*`: each cell applied, the reserve's held, basis, row and floors moved, and a later close
//!   telescoping with the mark to the sompi; the floors never touched.
//! - `every_line_a_sompi_off_*`: the apply's outputs and the states it writes, each a sompi off, refused.
//! - `the_end_at_its_edges`: the floor kept and a sompi less, the least gain and a sompi less, a side behind with an
//!   amount, an amount below 0.1 KAS, a stated `asked` below the row's gain.
//! - `a_lied_mark_*`: a mark at a lied price disputed and answered WRONG with the committee's citation.
//! - `ir11_1_*`: the free option of review IR11-1 closed: a stood mark the reserve does not pay is not applied whole,
//!   and one grid step after it could first be applied anyone gives it back, paid from the stater's bond.
//! - `ir11_2_*`: a hedge across markets is no hedge: the long/short book's mark of 25 is given back, 15 applied.
//! - `ir11_3_*`: a give-back writes the stater's time so that it closes at the next grid time.
//! - `a_mark_is_given_back_while_the_reserve_is_called`.
//! - `the_floor_is_never_touched_at_random`: the model's test on random books.
//! - `sizes_and_stacks`: the three scripts' bytes and the deepest stack each asked (of 244).
//! - `p_price_*`: merged with P_PRICE (docs/DESIGN-MARK-LIVE.md, "As built, merged with P_PRICE"): a mark's price point
//!   lapses at P_PRICE, its stater states again no sooner than its time, and the next mark is given back by anyone
//!   after its grid step; a price answered after the period, which P_PRICE lets come, leaves a mark that stands again
//!   late, applied or given back from its landing and given back by anyone a grid step after it.
//! - `ir10_*`: merged with the corrections of review IR10 (the copies' quiet, the firm end in a copy of the match):
//!   an order behind R matched while a mark on a position behind R waits, and the apply after it on R as the take wrote
//!   it; a take while a mark stands, racing its apply for R either way; the firm cancel and the refund at the expiry
//!   while the mark's price waits `P_PRICE`, after its late apply (R's quiet twice) and after a stranger's give-back.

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
use kpf_protocol::cross::{XTerms, SIDE_A, SIDE_B};
use kpf_protocol::either::*;
use kpf_protocol::either_build::{self as eb, Behind};
use kpf_protocol::oracle_build::{OBuilt, OLive, OPlan, OSigned};
use kpf_protocol::reserve::Reserve;
use kpf_protocol::state::sm8;
use kpf_protocol::thin::{is_price_point, P_PRICE};
use kpf_protocol::thin_build::{self as thb, hash_spk, Anchor, Cited, LibScript, Payer};
use kpf_protocol::tx::{bv, p2pk_spk, Arg, KeySet, KeyUtxo, MIN_FEE_RATE};
use secp256k1::{Keypair, Secp256k1, SecretKey};

mod stack;

const KAS: i64 = 100_000_000;
const SC: i64 = 100_000_000;
/// 10 KAS a unit.
const P10: i64 = 1_000_000_000;
/// The time the statements price at (the price notes' time).
const T0: i64 = 6_500;
/// Where a statement lands.
const LANDED: u64 = 6_510;
/// The first time a mark that landed at `LANDED` could be applied: its landing and a dispute period.
const FIRST: i64 = 7_110;

fn kp(seed: u8) -> Keypair {
    Keypair::from_secret_key(&Secp256k1::new(), &SecretKey::from_slice(&[seed; 32]).expect("a secret key"))
}
fn xk(k: &Keypair) -> [u8; 32] {
    k.x_only_public_key().0.serialize()
}
fn op(n: u32) -> TransactionOutpoint {
    let mut b = [0u8; 32];
    b[..4].copy_from_slice(&n.to_le_bytes());
    b[31] = 0x6d;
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
    /// A stranger: whoever gives a stale mark back.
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
    fn takes(&self) -> (LibScript, LibScript) {
        let v: Vec<&LibScript> = self.scripts.iter().filter(|s| s.s == "KpfResTakeLeg").collect();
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
    /// A fresh number for outpoints and coins.
    fn k(&self) -> u32 {
        let mut n = self.n.borrow_mut();
        *n += 7;
        *n
    }
    /// The deepest stack the inputs running `name` asked, kept over the test.
    fn stack_of(&self, name: &str, sg: &OSigned) -> usize {
        let d = (0..sg.tx.inputs.len()).filter(|i| sg.input_labels.get(*i).is_some_and(|l| kpf_protocol::split::whole_label(l) == kpf_protocol::split::whole_label(name))).map(|i| stack::deepest_at(sg, i).1).max().unwrap_or(0);
        assert!(d < 244, "{name}: the stack held {d} items (the engine holds 244)");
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
/// The output of `sg` that is the object of the state `h`.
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
/// The engine refuses it (the builder built it).
fn refused(what: &str, b: &OBuilt, keys: &KeySet) {
    let sg = b.sign(keys).unwrap_or_else(|e| panic!("{what}: the builder: {e}"));
    assert!(!kpf_protocol::verify::verify(&sg.tx, &sg.entries).is_ok(), "{what}: ACCEPTED");
}
fn paid_to(sg: &OSigned, key: &[u8; 32]) -> i64 {
    sg.tx.outputs.iter().filter(|o| o.script_public_key == p2pk_spk(key)).map(|o| o.value as i64).sum()
}
/// `b` with output `i` holding `d` sompi more (below nothing: less).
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
/// `b` with the lock time `t` (the DAA `tx.daa` reads).
fn locked_at(b: &OBuilt, t: u64) -> OBuilt {
    let mut c = b.clone();
    c.tx.lock_time = t;
    c
}
/// The output of `b` paying `key` the most.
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

fn order(tpl: &BilateralTerms, owner: &Keypair, r: Option<&Opened>, way: i64, units: i64, limit: i64, margin: i64) -> EitherOrder {
    EitherOrder {
        tpl: known(tpl.bytes()),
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

fn place(w: &W, o: &EitherOrder) -> OLive<EitherOrder> {
    let n = w.k();
    let anchor: Anchor = OLive { s: (), value: KAS as u64, id: Some(w.oid), op: op(n), daa: 6_000 };
    let who = w.who_of(&o.owner);
    let f = coin(who, n);
    let b = eb::place_behind(&w.lib, &anchor, &w.script("KpfOrderPlace"), o, &shown(&o.tpl), w.payer(who, &f)).expect("a placement");
    let sg = ok("an order placed", &b, &w.keys);
    find(w, &sg, &o.hash(), *o, 6_000)
}

/// `who` in the position on side `way` (1 long) of `tpl` with `margin`, against R's owner behind R, of `n` units at
/// `x`, R taking the leg in its row `row`: the position, and R after its take.
#[allow(clippy::too_many_arguments)]
fn facing(w: &W, tpl: &BilateralTerms, r: &Opened, owner: &Keypair, row: usize, who: &Keypair, way: i64, margin: i64, n: i64, x: i64) -> (OLive<Either>, Opened) {
    let mine = place(w, &order(tpl, who, None, way, n, x, margin));
    let theirs = place(w, &order(tpl, owner, Some(r), 3 - way, n, x, 0));
    let (long, short) = if way == 1 { (&mine, &theirs) } else { (&theirs, &mine) };
    let (t1, _) = w.takes();
    let behind = Behind { reserve: &r.r, seed: r.seed, row, take: &t1 };
    let (ba, bb) = if way == 1 { (None, Some(&behind)) } else { (Some(&behind), None) };
    let k = w.k();
    let f = coin(&w.f, k);
    let (bt, mb) = eb::match_behind(&w.lib, tpl, long, short, ba, bb, &w.script("KpfOrderMatchBehind"), n, x, w.payer(&w.f, &f)).expect("a match");
    let sg = ok("a match", &bt, &w.keys);
    let pos = find(w, &sg, &mb.m.position.hash(), mb.m.position.clone(), 6_000);
    let after = mb.a.or(mb.b).expect("R took the leg");
    (pos, Opened { r: find(w, &sg, &after.hash(), after, 6_000), seed: r.seed })
}

/// A mark stated, landed at `LANDED`: the statement, its trace, what it writes, the position as it binds it, and the
/// reserve as the statement wrote it again where it showed it.
struct Stated {
    st: OLive<Statement>,
    tk: PosWithdraw,
    m: Marked,
    on: Either,
    r: Option<OLive<Reserve>>,
}

/// `side` marks `pos` at `x` taking out `amount`, at `t0`, showing R where the model says it must (review IR5-3).
fn mark(w: &W, pos: &OLive<Either>, r: &OLive<Reserve>, side: i64, amount: i64, x: i64, t0: i64) -> Stated {
    mark_tx(w, pos, r, side, amount, x, t0).1
}

/// `mark`, and the statement's transaction (to land it in a ledger).
fn mark_tx(w: &W, pos: &OLive<Either>, r: &OLive<Reserve>, side: i64, amount: i64, x: i64, t0: i64) -> (OBuilt, Stated) {
    let who = w.who_of(&pos.s.x.key_of(side).unwrap());
    let k = w.k();
    let f = coin(who, k);
    let show = pos.s.mark_shows(side, x, t0, pos.value as i64).is_some();
    let (b, st, tk, m) = eb::mark_behind(&w.lib, pos, &w.script("KpfBiStateBehind"), side, amount, x, t0, show.then_some(r), w.payer(who, &f)).expect("a mark");
    let sg = ok("a mark stated", &b, &w.keys);
    w.stack_of("KpfBiStateBehind", &sg);
    let on = pos.s.bound(KIND_POSITION_WITHDRAW, side, t0);
    let r = show.then(|| find(w, &sg, &r.s.hash(), r.s, 6_000));
    (b, Stated { st: nth(&sg, 0, st, t0 as u64 + 10), tk, m, on, r })
}

/// The mark applied with R (or given back): what it wrote, the position and R after.
fn applied(w: &W, s: &Stated, r: &OLive<Reserve>) -> (OSigned, MarkApplied, OLive<Either>, OLive<Reserve>) {
    let k = w.k();
    let f = coin(&w.f, k);
    let (b, ma) = eb::apply_mark_behind(&w.lib, &s.st, &s.on, &s.tk, r, &w.script("KpfBiApplyWithdrawBehind"), w.payer(&w.f, &f)).expect("an apply");
    let sg = ok(if ma.whole { "a mark applied" } else { "a mark given back" }, &b, &w.keys);
    w.stack_of("KpfBiApplyWithdrawBehind", &sg);
    let pos = nth(&sg, 0, ma.position.clone(), FIRST as u64 + 10);
    let ra = nth(&sg, 2, ma.reserve, FIRST as u64 + 10);
    assert_eq!(sg.tx.outputs[2].script_public_key, hash_spk(&w.lib, &ma.reserve.hash()), "the reserve's output is the model's");
    assert_eq!(sg.tx.outputs[0].value as i64, ma.value, "the position holds what the model says");
    assert_eq!(sg.tx.outputs[2].value as i64, r.value as i64 + ma.moved, "the reserve's output moves by its side's gain");
    assert_eq!(paid_to(&sg, &s.st.s.stater_key), ma.to_stater, "the stater is paid its amount and its bond");
    if ma.whole {
        assert_eq!(sg.tx.outputs[0].script_public_key, hash_spk(&w.lib, &ma.position.hash()), "the position written is the model's");
    }
    (sg, ma, pos, ra)
}

/// The side in the position closes `pos` at `x` (`t0`) by its own statement, applied, and its note applied to R: what
/// R paid it, and R after.
fn closed(w: &W, pos: &OLive<Either>, r: &OLive<Reserve>, x: i64, t0: i64) -> (Applied, OLive<Reserve>, i64) {
    let side = if pos.s.behind(SIDE_A) { SIDE_B } else { SIDE_A };
    let who = w.who_of(&pos.s.x.key_of(side).unwrap());
    let k = w.k();
    let f = coin(who, k);
    let script = w.script("KpfBiStateBehind");
    let (b, st, _, e) = match pos.s.end_shows(KIND_POSITION_CLOSE, side, &[x], t0, pos.value as i64) {
        Some(_) => eb::end_behind_shown(&w.lib, pos, r, &script, KIND_POSITION_CLOSE, side, &[x], t0, w.payer(who, &f)),
        None => eb::end_behind_at(&w.lib, pos, &script, KIND_POSITION_CLOSE, side, &[x], t0, w.payer(who, &f)),
    }
    .expect("a close");
    let sg = ok("a close stated", &b, &w.keys);
    let r = if pos.s.end_shows(KIND_POSITION_CLOSE, side, &[x], t0, pos.value as i64).is_some() { find(w, &sg, &r.s.hash(), r.s, 6_000) } else { r.clone() };
    let live = nth(&sg, 0, st, t0 as u64 + 10);
    let k = w.k();
    let f = coin(&w.f, k);
    let sa = ok("a close applied", &tb::bilateral_apply(&w.lib, &live, &w.script("KpfStmtApply"), w.payer(&w.f, &f)).expect("applied"), &w.keys);
    let due = e.due.map(|d| d.1).unwrap_or(0);
    let note = find(w, &sa, &e.note.hash(), e.note, t0 as u64 + 700);
    let k = w.k();
    let f = coin(&w.f, k);
    let (b, a) = eb::apply_behind(&w.lib, &r, &note, &pos.s.x.legs, &w.script("KpfResApplyLeftBilateral"), w.payer(&w.f, &f)).expect("a note applied");
    let sg = ok("a note applied", &b, &w.keys);
    let after = find(w, &sg, &a.reserve.hash(), a.reserve, t0 as u64 + 710);
    (a, after, due)
}

/// R's free coins and what it holds against its floors: `held - owed >= F` (rebuild D, 4.1).
fn floors_kept(r: &Reserve) {
    assert!(r.held - r.owed >= r.floors(), "the reserve holds what it owes and its floors: held {} owed {} F {}", r.held, r.owed, r.floors());
}

/// A dispute of `point` of the mark, landed: the object disputed.
fn disputed(w: &W, s: &Stated, by: &Keypair, point: i64) -> OLive<Pointed> {
    let k = w.k();
    let f = coin(by, k);
    let (b, q) = tb::bilateral_point(&w.lib, &s.st, &w.script("KpfStmtDisputePoint"), xk(by), point, w.payer(by, &f)).expect("a dispute");
    let sg = ok("a dispute", &b, &w.keys);
    nth(&sg, 0, q, LANDED + 10)
}

/// A statement of kind 2 built as the model's rule writes it whatever its end says (a liar's): `side` taking out
/// `amount` at `x`, stating `asked` of the reserve.
#[allow(clippy::too_many_arguments)]
fn forged(w: &W, pos: &OLive<Either>, r: &OLive<Reserve>, side: i64, amount: i64, x: i64, asked: Option<i64>, show: bool) -> (OBuilt, Stated) {
    forged_at(w, pos, r, side, amount, x, T0, asked, show)
}

/// The same at the time `t0`, whatever the stater's time on `pos` (landed 10 DAA after it).
#[allow(clippy::too_many_arguments)]
fn forged_at(w: &W, pos: &OLive<Either>, r: &OLive<Reserve>, side: i64, amount: i64, x: i64, t0: i64, asked: Option<i64>, show: bool) -> (OBuilt, Stated) {
    let p = &pos.s;
    let held = pos.value as i64;
    let rows = p.x.trace_without_at(&[x], 0, t0);
    let tk = PosWithdraw { side, amount, rows, skip: 0, leave: None };
    let on = p.bound(KIND_POSITION_WITHDRAW, side, t0);
    let m = on.mark_next(side, amount, &tk.rows, held).expect("the rule's margins");
    let outs = on.mark_outs(&m, &tk.rows[0].h);
    let asked = asked.unwrap_or(m.gain.max(0));
    let stater_key = p.x.key_of(side).unwrap();
    let rh = show.then_some(r.s.held);
    let bond = p.bond_of_end_shown(KIND_POSITION_WITHDRAW, side, m.behind, asked, &stater_key, rh);
    let st = Statement { position: on.hash(), dispute_period: p.x.dispute_period, max_delay: p.x.t.late_daa, kind: KIND_POSITION_WITHDRAW, t0, arg: tk.arg(), outs, bond, stater_key, held };
    let who = w.who_of(&stater_key);
    let k = w.k();
    let f = coin(who, k);
    let b = eb::state_behind_shown(&w.lib, pos, &w.script("KpfBiStateBehind"), &st, &tk.said(), m.behind, asked, show.then_some(r), w.payer(who, &f)).expect("built");
    let live = OLive { s: st, value: pos.value + st.bond as u64, id: pos.id, op: op(k + 1), daa: (t0 + 10) as u64 };
    (b, Stated { st: live, tk, m, on, r: None })
}

// ---------------------------------------------------------------- the cells

/// Cell (a): A long 10 at 10 in the position with 10 KAS, B short behind R (100 KAS). At 12, A marks to settle (it
/// takes nothing out): R pays 20 from free coins into A's margin, in one transaction with the position, its held and
/// basis by -20, its row's entries to 120, its floors to 6. `KpfStmtApply` refuses the mark (its one output flag 3).
/// Then A closes at 13: R pays 10, 30 in all, what a close at 13 alone pays, to the sompi; R's rows empty, its basis
/// nothing, its floors kept at every step.
#[test]
fn cell_a_the_side_in_the_position_marks_and_the_close_telescopes() {
    let w = world();
    let n = 10 * SC;
    let r0 = open(&w, &w.b, 100 * KAS);
    let (pos, r) = facing(&w, &w.tpl(), &r0, &w.b, 0, &w.a, 1, 10 * KAS, n, P10);
    assert!(pos.s.markable());
    let s = mark(&w, &pos, &r.r, SIDE_A, 0, 12 * P10 / 10, T0);
    assert_eq!(s.m.gain, 20 * KAS, "A's gain at 12");
    assert_eq!(s.st.s.bond, 4 * KAS, "the bond: twice the gain asked of R at the bond rate (asked held to the row, IR11-5)");
    let r = s.r.clone().unwrap_or(r.r);
    // KpfStmtApply refuses it: the flag 3 is the new apply's alone.
    let f = coin(&w.f, w.k());
    refused("KpfStmtApply of a mark", &tb::bilateral_apply(&w.lib, &s.st, &w.script("KpfStmtApply"), w.payer(&w.f, &f)).expect("built"), &w.keys);
    let before = r.s;
    let (_, ma, pos2, r2) = applied(&w, &s, &r);
    assert!(ma.whole, "applied: {:?}", ma.why);
    assert_eq!((pos2.s.x.a_margin, pos2.s.x.legs[0].entry), (30 * KAS, 12 * P10 / 10), "A's margin has its gain; its leg starts again at 12");
    assert_eq!((r2.s.held, r2.s.basis, r2.s.rows[0].entered, r2.s.floors()), (before.held - 20 * KAS, before.basis - 20 * KAS, 120 * KAS, 6 * KAS), "R: held and basis by the gain, its row's entries at 120, its floors at 6");
    floors_kept(&r2.s);
    // The close at 13 by A: R pays 10 more.
    let (a, r3, _) = closed(&w, &pos2, &r2, 13 * P10 / 10, T0 + 2_700);
    assert_eq!(a.paid, 10 * KAS, "the close pays the move since the mark");
    assert_eq!(before.held - r3.s.held + a.came, 30 * KAS, "R paid 30 in all: a close at 13 alone (its note's coins aside)");
    assert!(r3.s.rows.iter().all(|x| x.gross == 0), "R's rows empty");
    assert_eq!((r3.s.basis, r3.s.floors()), (0, 0), "R's basis and floors as a close alone leaves them");
    floors_kept(&r3.s);
}

/// Cell (b): A long 10 at 10 in the position with 30 KAS, B short behind W (100 KAS). At 8, B marks: the position pays
/// 20 out of A's margin into W, W's held and basis by +20, its floors to 4. B takes nothing out. Then A closes at 7: A's
/// margin pays W 10 more, 30 in all, what a close at 7 alone pays.
#[test]
fn cell_b_a_side_behind_marks_its_gain_into_its_reserve() {
    let w = world();
    let n = 10 * SC;
    let r0 = open(&w, &w.b, 100 * KAS);
    let (pos, r) = facing(&w, &w.tpl(), &r0, &w.b, 0, &w.a, 1, 30 * KAS, n, P10);
    // A side behind takes nothing out.
    assert!(pos.s.marked_by(SIDE_B, PAY_MIN, 8 * P10 / 10, T0, pos.value as i64, None).is_err(), "a side behind takes nothing out");
    let s = mark(&w, &pos, &r.r, SIDE_B, 0, 8 * P10 / 10, T0);
    assert_eq!(s.m.gain, -20 * KAS, "A lost 20 at 8");
    let before = r.r.s;
    let (_, ma, pos2, r2) = applied(&w, &s, &r.r);
    assert!(ma.whole, "applied: {:?}", ma.why);
    assert_eq!((pos2.s.x.a_margin, pos2.value as i64), (10 * KAS, pos.value as i64 - 20 * KAS), "A's margin paid 20 into W");
    assert_eq!((r2.s.held, r2.s.basis, r2.s.floors()), (before.held + 20 * KAS, before.basis + 20 * KAS, 4 * KAS), "W: held and basis by B's gain, floors at 4");
    floors_kept(&r2.s);
    // The other side's line: B's mark at 7.3 would leave A at 3 KAS of margin, below 4.5 % of 73 (3.285): refused.
    assert!(pos.s.marked_by(SIDE_B, 0, 73 * P10 / 100, T0, pos.value as i64, None).is_err(), "a side behind does not leave the side in the position below its line");
    // A closes at 7: W is paid 10 more.
    let (_, r3, _) = closed(&w, &pos2, &r2, 7 * P10 / 10, T0 + 2_700);
    assert_eq!(r3.s.held - before.held, 30 * KAS + BEHIND_LEAST - kpf_protocol::reserve::NOTE_MIN, "W was paid 30 in all, a close at 7 alone, and the note's least less its applier's");
    assert_eq!((r3.s.basis, r3.s.floors()), (0, 0));
}

/// Every line of the apply a sompi off is refused: the position's output, the reserve's output and the stater's
/// payment a sompi less; the reserve written with its held, its basis, its floors or its row's entries a sompi off;
/// the position written given back where it is applied, and applied where it is given back.
#[test]
fn every_line_a_sompi_off_is_refused() {
    let w = world();
    let n = 10 * SC;
    let r0 = open(&w, &w.b, 100 * KAS);
    let (pos, r) = facing(&w, &w.tpl(), &r0, &w.b, 0, &w.a, 1, 10 * KAS, n, P10);
    let s = mark(&w, &pos, &r.r, SIDE_A, 0, 12 * P10 / 10, T0);
    let r = s.r.clone().unwrap_or(r.r);
    let f = coin(&w.f, w.k());
    let script = w.script("KpfBiApplyWithdrawBehind");
    let (b, ma) = eb::apply_mark_behind(&w.lib, &s.st, &s.on, &s.tk, &r, &script, w.payer(&w.f, &f)).expect("an apply");
    assert!(ma.whole);
    ok("the apply as built", &b, &w.keys);
    refused("the position a sompi less", &output_moved(&b, 0, -1), &w.keys);
    refused("the reserve a sompi less", &output_moved(&b, 2, -1), &w.keys);
    let pay = pay_of(&b, &s.st.s.stater_key);
    refused("the stater a sompi less", &output_moved(&b, pay, -1), &w.keys);
    let forge = |m: MarkApplied, what: &str| {
        let f = coin(&w.f, w.k());
        refused(what, &eb::apply_mark_behind_as(&w.lib, &s.st, &s.on, &s.tk, &r, &script, &m, w.payer(&w.f, &f)).expect("built"), &w.keys);
    };
    for (d, what) in [(1i64, "a sompi more"), (-1, "a sompi less")] {
        forge(MarkApplied { reserve: Reserve { held: ma.reserve.held + d, ..ma.reserve }, ..ma.clone() }, &format!("R's held {what}"));
        forge(MarkApplied { reserve: Reserve { basis: ma.reserve.basis + d, ..ma.reserve }, ..ma.clone() }, &format!("R's basis {what}"));
        forge(MarkApplied { reserve: ma.reserve.with_floors(ma.reserve.floors() + d), ..ma.clone() }, &format!("R's floors {what}"));
        let mut e = ma.reserve;
        e.rows[0].entered += d;
        forge(MarkApplied { reserve: e, ..ma.clone() }, &format!("R's row's entries {what}"));
        let mut p = ma.position.clone();
        p.x.a_margin += d;
        forge(MarkApplied { whole: false, position: p, reserve: r.s, moved: 0, to_stater: s.st.s.bond, value: s.st.s.held, ..ma.clone() }, &format!("a position of A's margin {what}, given back"));
    }
    // Given back where it is whole: the reserve as it was, the position the bound one with the shorter time.
    forge(MarkApplied { whole: false, why: Some("forged"), position: mark_given_back(&s.on, SIDE_A, T0), value: s.st.s.held, reserve: r.s, moved: 0, to_stater: s.st.s.bond, ..ma.clone() }, "a whole mark given back");
}

// ---------------------------------------------------------------- the end

/// The end at its edges (point 0 disputed and answered by `KpfBiAnswerWithdrawBehind`): A takes out all above its floor,
/// RIGHT, and a sompi more, WRONG; a settle-only mark of the least gain, RIGHT, and a sompi less, WRONG. The statement
/// refuses an amount of 0.1 KAS less a sompi, a side behind's amount, and an `asked` below the row's gain (review
/// IR11-5: a liar would stake the base bond).
#[test]
fn the_end_at_its_edges() {
    let w = world();
    let n = 10 * SC;
    let r0 = open(&w, &w.b, 200 * KAS);
    let (pos, r) = facing(&w, &w.tpl(), &r0, &w.b, 0, &w.a, 1, 10 * KAS, n, P10);
    let x = 12 * P10 / 10;
    let most = pos.s.mark_max(SIDE_A, x, T0);
    assert_eq!(most, 30 * KAS - 66 * KAS / 10, "A is due 30 at 12; its floor 5.5 % of 120, 6.6 KAS");
    let answer = |stated: &Stated, by: &Keypair| -> bool {
        let q = disputed(&w, stated, &w.c, 0);
        let k = w.k();
        let f = coin(by, k);
        let (b, right) = eb::answer_withdraw_behind(&w.lib, &q, &stated.on, &stated.tk, &w.script("KpfBiAnswerWithdrawBehind"), xk(by), w.payer(by, &f), None).expect("an answer");
        let sg = ok("an answer", &b, &w.keys);
        w.stack_of("KpfBiAnswerWithdrawBehind", &sg);
        // The verdict forced the other way is refused.
        let f = coin(by, w.k());
        refused("the other verdict", &eb::answer_withdraw_behind(&w.lib, &q, &stated.on, &stated.tk, &w.script("KpfBiAnswerWithdrawBehind"), xk(by), w.payer(by, &f), Some(!right)).expect("built").0, &w.keys);
        right
    };
    let show = pos.s.mark_shows(SIDE_A, x, T0, pos.value as i64).is_some();
    let (b, s) = forged(&w, &pos, &r.r, SIDE_A, most, x, None, show);
    ok("the floor kept", &b, &w.keys);
    assert!(answer(&s, &w.d), "all above the floor: RIGHT");
    let (b, s) = forged(&w, &pos, &r.r, SIDE_A, most + 1, x, None, show);
    ok("a sompi beyond the floor, stated", &b, &w.keys);
    assert!(!answer(&s, &w.d), "a sompi beyond the floor: WRONG");
    // The least gain of a mark that takes nothing out: the tolerance of the notional at the price stated, or 0.2 KAS.
    // At 10.1 a gain of 1 KAS against a least of 0.505 KAS; at 10.05 a gain of 0.5 KAS against 0.5025 KAS.
    let (b, s) = forged(&w, &pos, &r.r, SIDE_A, 0, P10 + P10 / 100, None, false);
    ok("a settle of a gain of 1 KAS", &b, &w.keys);
    assert!(answer(&s, &w.d), "a gain of 1 KAS, at least the least (0.505 KAS): RIGHT");
    let (b, s) = forged(&w, &pos, &r.r, SIDE_A, 0, P10 + P10 / 200, None, false);
    ok("a settle of 0.5 KAS", &b, &w.keys);
    assert!(!answer(&s, &w.d), "a gain of 0.5 KAS below the least of 0.5025 KAS: WRONG");
    // The statement refuses an amount below 0.1 KAS, and an `asked` other than the row's gain.
    let (b, _) = forged(&w, &pos, &r.r, SIDE_A, PAY_MIN - 1, x, None, show);
    refused("an amount of 0.1 KAS less a sompi", &b, &w.keys);
    let (b, _) = forged(&w, &pos, &r.r, SIDE_A, 0, x, Some(0), show);
    refused("asked nothing of R where A won 20", &b, &w.keys);
    let (b, _) = forged(&w, &pos, &r.r, SIDE_A, 0, x, Some(20 * KAS - 1), show);
    refused("asked a sompi below the gain", &b, &w.keys);
}

/// A mark at a lied price (A long 10 at 10, margin 10; it states 13 where the committee's price is 10, taking out all
/// above its floor at 13): its bond twice the 30 it asks of R at the bond rate, 6 KAS (review IR11-5); its price
/// disputed (point 2) and answered WRONG with the committee's citation: the position again, the disputer's bond back,
/// half of the stater's to the answerer.
#[test]
fn a_lied_mark_is_disputed_and_answered_wrong() {
    let w = world();
    let n = 10 * SC;
    let r0 = open(&w, &w.b, 200 * KAS);
    let (pos, r) = facing(&w, &w.tpl(), &r0, &w.b, 0, &w.a, 1, 10 * KAS, n, P10);
    let lie = 13 * P10 / 10;
    let most = pos.s.mark_max(SIDE_A, lie, T0);
    assert_eq!(most, 40 * KAS - 715 * KAS / 100, "all above A's floor at 13 (5.5 % of 130, 7.15 KAS)");
    let s = mark(&w, &pos, &r.r, SIDE_A, most, lie, T0);
    assert_eq!(s.st.s.bond, 6 * KAS, "twice 30 at 1,000 basis points");
    let q = disputed(&w, &s, &w.b, 2);
    let cited = w.cited(P10);
    let k = w.k();
    let f = coin(&w.c, k);
    let (b, right) = eb::answer_price_behind(&w.lib, &q, &s.on, &s.tk, &w.script(eb::price_twin_of(&s.on, 0)), (&w.script("KpfPriceCite"), &cited), xk(&w.c), w.payer(&w.c, &f), None).expect("an answer");
    assert!(!right, "a price 30 % in the stater's favour is WRONG");
    let sg = ok("the lie answered", &b, &w.keys);
    assert_eq!(sg.tx.outputs[0].script_public_key, hash_spk(&w.lib, &s.on.hash()), "the position again, as the statement bound it");
    assert!(paid_to(&sg, &xk(&w.b)) >= s.st.s.bond, "the disputer's bond back");
    assert!(paid_to(&sg, &xk(&w.c)) >= s.st.s.bond / 2, "half of the stater's to whoever answered");
}

// ---------------------------------------------------------------- the review's attacks

/// IR11-1, the free option: R (B's, 25 KAS) cannot pay A's gain of 20 at 12 from free coins, so the mark stands
/// unapplied. Its whole path is refused while R fails the test (a forgery of it at the engine); the apply gives the
/// position back, the stater its bond. Stated again, a mark that nobody applies is given back by a stranger one grid
/// step after it could first be applied, paid 0.1 KAS of the stater's bond, the rest to the stater; a sompi of a DAA
/// before the step, refused. So no stater holds a mark open at its `t0` price.
#[test]
fn ir11_1_a_stood_mark_is_no_option() {
    let w = world();
    let n = 10 * SC;
    let r0 = open(&w, &w.b, 25 * KAS);
    let (pos, r) = facing(&w, &w.tpl(), &r0, &w.b, 0, &w.a, 1, 10 * KAS, n, P10);
    let x = 12 * P10 / 10;
    let s = mark(&w, &pos, &r.r, SIDE_A, 0, x, T0);
    let r = s.r.clone().unwrap_or(r.r);
    let script = w.script("KpfBiApplyWithdrawBehind");
    // The model gives it back: R would not hold its floors.
    let ma = mark_applied(&s.on, &s.tk, &s.st.s, &r.s).expect("the model");
    assert!(!ma.whole, "R fails the test");
    // The whole path forged: refused at the engine.
    let (after, gq) = {
        let mut big = r.s;
        big.held += 100 * KAS;
        let (a, g) = mark_test(&big, SIDE_B, &s.on.x.legs[0], 0, x, s.tk.rows[0].gain, &s.tk.rows[0].h).expect("a richer R passes");
        (Reserve { held: a.held - 100 * KAS, ..a }, g)
    };
    let whole = MarkApplied { whole: true, why: None, position: s.m.next.clone(), value: s.st.s.outs.list()[0].value, reserve: after, row: 0, moved: gq, to_stater: s.st.s.bond };
    let f = coin(&w.f, w.k());
    refused("the whole path where R fails the test", &eb::apply_mark_behind_as(&w.lib, &s.st, &s.on, &s.tk, &r, &script, &whole, w.payer(&w.f, &f)).expect("built"), &w.keys);
    // The give-back by the apply: the position as it was, its stater's time t0 + 701.
    let (_, ma, back, r2) = applied(&w, &s, &r);
    assert!(!ma.whole);
    assert_eq!(back.s.x.a_cooldown, T0 + 701, "the stater's time written again as t0 + max delay + dispute period + 1 (IR11-3)");
    assert_eq!(r2.s, r.s, "R written again as it was");
    // Stated again at the next grid time (IR11-3): nobody applies it; a stranger gives it back after the step.
    let back = OLive { value: back.value, ..back };
    let t1 = T0 + 800;
    let k = w.k();
    let fa = coin(&w.a, k);
    let (b, st, tk, _) = eb::mark_behind(&w.lib, &back, &w.script("KpfBiStateBehind"), SIDE_A, 0, x, t1, Some(&r2), w.payer(&w.a, &fa)).expect("a mark again");
    let sg = ok("a mark again", &b, &w.keys);
    let landed = (t1 + 10) as u64;
    let live = nth(&sg, 0, st, landed);
    let on = back.s.bound(KIND_POSITION_WITHDRAW, SIDE_A, t1);
    let first = mark_first(&st, landed as i64);
    assert_eq!(first, t1 + 10 + 600);
    let f = coin(&w.d, w.k());
    refused("a give-back a DAA before the grid step", &eb::give_back_mark_at(&w.lib, &live, &on, &tk, &w.script("KpfBiGiveBackBehind"), xk(&w.d), first + MARK_STANDS_DAA - 1, w.payer(&w.d, &f)).expect("built"), &w.keys);
    let f = coin(&w.d, w.k());
    let b = eb::give_back_mark(&w.lib, &live, &on, &tk, &w.script("KpfBiGiveBackBehind"), xk(&w.d), w.payer(&w.d, &f)).expect("a give-back");
    let sg = ok("a stale mark given back by a stranger", &b, &w.keys);
    w.stack_of("KpfBiApplyWithdrawBehind", &sg);
    assert_eq!(sg.tx.outputs[0].script_public_key, hash_spk(&w.lib, &mark_given_back(&on, SIDE_A, t1).hash()), "the position given back");
    assert!(paid_to(&sg, &xk(&w.d)) >= MARK_ENDER_PAY, "the stranger is paid 0.1 KAS of the bond");
    assert!(paid_to(&sg, &xk(&w.a)) >= st.bond - MARK_ENDER_PAY, "the stater has the rest of its bond");
    // The stranger paid itself more: refused.
    let i = pay_of(&b, &xk(&w.a));
    refused("the stater a sompi short", &output_moved(&b, i, -1), &w.keys);
}

/// IR11-2: a reserve long one market and short another is no hedge when both move against it. R (C's) holds 40 KAS:
/// long 10 at 10 in market 1 against A1 short in the position, short 10 at 10 in market 2 against A2 long; floors 10.
/// Both move 25 % against R. A1's mark of 25 is given back (its test counts market 2's row: 25 x 100 / 100 > 6.25), where
/// the payer's rule of the leg's side alone would have let it through; a mark of 15 at 8.5 (below the largest the test
/// lets through on this book, 15.38) is applied.
#[test]
fn ir11_2_a_hedge_across_markets_is_no_hedge() {
    let w = world();
    let n = 10 * SC;
    let m2 = CMarket::testnet(w.cid.as_bytes(), [0xc1; 32]);
    let t2 = BilateralTerms { market: m2.id(), price_max: m2.p.price_max, ..w.tpl() };
    let r0 = open(&w, &w.c, 40 * KAS);
    let (p1, r) = facing(&w, &w.tpl(), &r0, &w.c, 0, &w.a, 2, 30 * KAS, n, P10);
    let (_p2, r) = facing(&w, &t2, &r, &w.c, 1, &w.b, 1, 30 * KAS, n, P10);
    assert_eq!((r.r.s.rows[0].net, r.r.s.rows[1].net), (n, -n), "R long market 1, short market 2");
    assert_eq!(r.r.s.floors(), 10 * KAS);
    // (A short in market 1 is that position's side B, R's owner its side A.) The model: the mark of 25 at 7.5 is given
    // back; the payer's rows of the leg's side alone count nothing of it.
    assert!(p1.s.behind(SIDE_A) && !p1.s.behind(SIDE_B));
    let l = p1.s.x.legs[0];
    let x25 = 75 * P10 / 100;
    let row = p1.s.x.trace_without_at(&[x25], 0, T0)[0];
    let why = mark_test(&r.r.s, SIDE_A, &l, 0, x25, row.gain, &row.h).expect_err("given back");
    assert!(why.contains("every other row"), "{why}");
    let (out, _) = leave(&r.r.s, SIDE_A, &l).expect("the leg out");
    assert_eq!(rows_on_sides(&out, true, false), Some(0), "the rows on the leg's side alone: nothing, so the payer's rule would pay it");
    // The largest the test lets through: 15.38 (1.95 G <= 30).
    let passes = |g: i64| {
        let y = P10 - g * SC / n;
        let row = p1.s.x.trace_without_at(&[y], 0, T0)[0];
        mark_test(&r.r.s, SIDE_A, &l, 0, y, row.gain, &row.h).is_ok()
    };
    assert!(passes(1_538 * KAS / 100) && !passes(1_539 * KAS / 100), "the largest mark on this book is 15.38 KAS");
    // At the engine: 25 given back, 15 applied.
    let s = mark(&w, &p1, &r.r, SIDE_B, 0, x25, T0);
    let rr = s.r.clone().unwrap_or(r.r.clone());
    let (_, ma, back, rb) = applied(&w, &s, &rr);
    assert!(!ma.whole, "the mark of 25 is given back");
    let s = mark(&w, &back, &rb, SIDE_B, 0, 85 * P10 / 100, T0 + 800);
    let rr = s.r.clone().unwrap_or(rb);
    let (_, ma, _, after) = applied(&w, &s, &rr);
    assert!(ma.whole, "the mark of 15: {:?}", ma.why);
    floors_kept(&after.s);
}

/// IR11-3: a give-back lets the side close at the next grid time. R cannot pay A's gain; the apply gives the position
/// back with A's time `t0 + 701` (not `t0 + 2,601`, the bound one): A's close is stated at `t0 + 800`, and at `t0 + 700`
/// it is refused.
#[test]
fn ir11_3_a_give_back_lets_the_side_close_at_the_next_grid_time() {
    let w = world();
    let n = 10 * SC;
    let r0 = open(&w, &w.b, 25 * KAS);
    let (pos, r) = facing(&w, &w.tpl(), &r0, &w.b, 0, &w.a, 1, 10 * KAS, n, P10);
    let s = mark(&w, &pos, &r.r, SIDE_A, 0, 12 * P10 / 10, T0);
    assert_eq!(s.on.x.a_cooldown, T0 + 2_601, "the statement binds the stater's time t0 + 2,601");
    let r = s.r.clone().unwrap_or(r.r);
    let (_, ma, back, r2) = applied(&w, &s, &r);
    assert!(!ma.whole);
    assert_eq!(back.s.x.a_cooldown, T0 + 701);
    assert!(back.s.ends_by(KIND_POSITION_CLOSE, SIDE_A, &[12 * P10 / 10], T0 + 700, back.value as i64).is_err(), "before its time");
    let (a, _, _) = closed(&w, &back, &r2, 12 * P10 / 10, T0 + 800);
    assert_eq!(a.paid.min(5 * KAS), 5 * KAS.min(a.paid), "the close is applied: R pays its floor at once at least");
}

/// A mark is given back while the reserve is called: R (B's, 20 KAS) backs two positions, A's and C's, long 10 at 10
/// each; C's close at 13 asks 30, more than R holds free, and calls it. A's mark at 13 is given back ("the reserve is
/// called"), and its whole path, forged, refused.
#[test]
fn a_mark_is_given_back_while_the_reserve_is_called() {
    let w = world();
    let n = 10 * SC;
    let r0 = open(&w, &w.b, 20 * KAS);
    let (pa, r) = facing(&w, &w.tpl(), &r0, &w.b, 0, &w.a, 1, 10 * KAS, n, P10);
    let (pc, r) = facing(&w, &w.tpl(), &r, &w.b, 0, &w.c, 1, 10 * KAS, n, P10);
    let x = 13 * P10 / 10;
    let (a, rc, _) = closed(&w, &pc, &r.r, x, T0);
    assert!(a.claim.is_some() && rc.s.called != 0, "C's close calls R");
    let s = mark(&w, &pa, &rc, SIDE_A, 0, x, T0);
    let rr = s.r.clone().unwrap_or(rc);
    let ma = mark_applied(&s.on, &s.tk, &s.st.s, &rr.s).expect("the model");
    assert!(!ma.whole && ma.why.is_some_and(|y| y.contains("called")), "{:?}", ma.why);
    let (_, _, _, r2) = applied(&w, &s, &rr);
    assert_eq!(r2.s, rr.s, "R written again as it was");
}

/// The model's test on random books: wherever a mark is applied, the reserve holds what it owes and its floors after
/// it, its equity (held less basis) moved by nothing, and its row's units and gross as they were.
#[test]
fn the_floor_is_never_touched_at_random() {
    let w = world();
    let tpl = w.tpl();
    let mut seed: u64 = 0x5eed_1234_abcd;
    let mut next = |m: u64| {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        seed % m
    };
    let (mut applied_n, mut back_n) = (0, 0);
    for _ in 0..4_000 {
        let size = (1 + next(20) as i64) * SC;
        let e = (5 + next(20) as i64) * P10 / 10;
        let dir = if next(2) == 0 { kpf_protocol::state::LONG } else { kpf_protocol::state::SHORT };
        let l = kpf_protocol::cross::XLeg { dir, entry: e, ..tpl.leg(size, e) };
        let q = if next(2) == 0 { SIDE_A } else { SIDE_B };
        let mut r = reserve_opened(terms(), xk(&w.b), (next(200) as i64 + 5) * KAS, 1_000);
        r = take(&r, q, &l, 0).unwrap_or(r);
        if r.rows[0].gross == 0 {
            continue;
        }
        // Other rows: up to three more markets, either side.
        for i in 1..=next(4) as usize {
            let mk = CMarket::testnet(w.cid.as_bytes(), [0xc0 + i as u8; 32]);
            let t = BilateralTerms { market: mk.id(), price_max: mk.p.price_max, ..tpl };
            let s2 = (1 + next(10) as i64) * SC;
            let l2 = kpf_protocol::cross::XLeg { dir: if next(2) == 0 { kpf_protocol::state::LONG } else { kpf_protocol::state::SHORT }, ..t.leg(s2, (5 + next(20) as i64) * P10 / 10) };
            r = take_adding(&r, if next(2) == 0 { SIDE_A } else { SIDE_B }, &l2, None, i, 0).unwrap_or(r);
        }
        let e2 = (e as i128 * (50 + next(100) as i128) / 100) as i64;
        let we = worth(l.size, l.entry, l.scale);
        let wp = worth(l.size, e2, l.scale);
        let d = if dir == kpf_protocol::state::LONG { wp - we } else { we - wp };
        let h = root_of(&kpf_protocol::cross::XLeg { entry: e2, ..l });
        match mark_test(&r, q, &l, 0, e2, d, &h) {
            Ok((after, gq)) => {
                applied_n += 1;
                assert!(after.held - after.owed >= after.floors(), "a floor touched");
                assert_eq!(after.held - after.basis, r.held - r.basis, "equity moved");
                assert_eq!((after.rows[0].net, after.rows[0].gross), (r.rows[0].net, r.rows[0].gross));
                assert_eq!(after.held - r.held, gq);
            }
            Err(_) => back_n += 1,
        }
    }
    println!("random books: {applied_n} applied, {back_n} given back");
    assert!(applied_n > 100 && back_n > 100);
}

/// The three scripts' bytes, as the manifest pins them (the deepest stack each asks is printed by each test's world).
/// The exit's rebuild (docs/DESIGN-EXIT-ONE.md, "As built") moved two: KpfBiStateBehind 2,486 to 3,491 (the exit's note and
/// the mark's raise of the other side's time, D), KpfBiAnswerWithdrawBehind 2,504 to 2,589 (the raise).
#[test]
fn sizes_and_stacks() {
    // (The corrections of review IR24: KpfBiStateBehind 4,531 to 4,546, the scale said and the cut held. Those of review
    // IR25: KpfBiAnswerWithdrawBehind 4,512 to 4,535, a trace not the position's read no further.)
    for (name, len) in [("KpfBiStateMarkBehind", 1_838), ("KpfBiStateCloseBehind", 1_511), ("KpfBiStateTicketMarkBehind", 2_364), ("KpfBiStateTicketCloseBehind", 2_080), ("KpfBiAnswerWithdrawBehind", 2_670), ("KpfBiApplyWithdrawBehind", 3_361)] {
        let got = kpf_protocol::split::most_len(name);
        println!("{name}: {got} bytes");
        assert_eq!(got, len, "{name}'s size as pinned");
    }
}

/// A side in the position takes out all above its floor: A long 10 at 10 with 10 KAS, at 12 its due 30 and its floor
/// 6.6 (5.5 % of 120): it takes out 23.4 KAS. Applied: R pays 20 into the position, A is paid 23.4 and its bond, its
/// margin 6.6; the position holds 20 more and 23.4 less.
#[test]
fn a_side_in_the_position_takes_out_what_is_above_its_floor() {
    let w = world();
    let n = 10 * SC;
    let r0 = open(&w, &w.b, 100 * KAS);
    let (pos, r) = facing(&w, &w.tpl(), &r0, &w.b, 0, &w.a, 1, 10 * KAS, n, P10);
    let x = 12 * P10 / 10;
    let most = pos.s.mark_max(SIDE_A, x, T0);
    assert_eq!(most, 234 * KAS / 10);
    assert!(pos.s.marked_by(SIDE_A, most + 1, x, T0, pos.value as i64, Some(&r.r.s)).is_err(), "a sompi beyond the floor is refused by the model");
    let s = mark(&w, &pos, &r.r, SIDE_A, most, x, T0);
    let r = s.r.clone().unwrap_or(r.r);
    let (_, ma, pos2, r2) = applied(&w, &s, &r);
    assert!(ma.whole);
    assert_eq!((pos2.s.x.a_margin, ma.to_stater), (66 * KAS / 10, most + s.st.s.bond));
    assert_eq!(pos2.value as i64, pos.value as i64 + 20 * KAS - most);
    assert_eq!(r2.s.held, r.s.held - 20 * KAS);
    floors_kept(&r2.s);
}

// ---------------------------------------------------------------- merged with P_PRICE

/// Merged with P_PRICE (docs/DESIGN-MARK-LIVE.md, "As built, merged with P_PRICE"), the lapse. A long 10 at 10 in the
/// position, B behind R (100 KAS); A marks at 12 to settle (R pays 20). Its price (point 2 of kind 2, a price point) is
/// disputed by B's key at the last time to dispute, `t0 + 700`. The lapse waits `P_PRICE`: refused at the period and a
/// DAA before 1,800, and told 1,800 but spent a DAA younger; taken at 1,800, `t0 + 2,500`, the latest a disputed mark
/// lives unanswered. The position comes back as the mark bound it, A's time `t0 + 2,601` written, both bonds back, R
/// untouched. A states again no sooner than its time: the rule's mark of `t0 + 2,600` refused by the model and by
/// `KpfBiStateBehind`, the same mark of `t0 + 2,700` taken. That mark stands and nobody applies it: a stranger gives it
/// back one grid step after it could first be applied (a DAA sooner refused), paid 0.1 KAS of A's bond, A's time
/// `t0 + 2,700 + 701`.
#[test]
fn p_price_a_mark_lapsed_and_the_next_given_back_by_anyone() {
    let w = world();
    let n = 10 * SC;
    let r0 = open(&w, &w.b, 100 * KAS);
    let (pos, r) = facing(&w, &w.tpl(), &r0, &w.b, 0, &w.a, 1, 10 * KAS, n, P10);
    let x = 12 * P10 / 10;
    let s = mark(&w, &pos, &r.r, SIDE_A, 0, x, T0);
    let r = s.r.clone().unwrap_or(r.r);
    let st = s.st.s;
    assert!(is_price_point(st.kind, 2) && !is_price_point(st.kind, 1) && !is_price_point(st.kind, 0), "point 2 of a mark is its price");
    let q = OLive { daa: st.last_dispute() as u64, ..disputed(&w, &s, &w.b, 2) };
    assert_eq!(q.s.lapse_age(), P_PRICE);
    let latest = st.last_dispute() + q.s.lapse_age();
    assert_eq!((st.last_dispute(), latest, s.on.x.a_cooldown), (T0 + 700, T0 + 2_500, T0 + 2_601), "the latest lapse 101 DAA before A's time");
    let f = coin(&w.f, w.k());
    let l = thb::point_lapse(&w.lib, &q, &w.script("KpfStmtDisputePoint"), w.payer(&w.f, &f)).expect("a lapse");
    refused("the mark's price point lapsed at the period", &told_age(&l, 600), &w.keys);
    refused("the mark's price point lapsed a DAA before P_PRICE", &told_age(&l, P_PRICE - 1), &w.keys);
    refused("told P_PRICE, spent a DAA younger", &with_sequence(&l, 0, (P_PRICE - 1) as u64), &w.keys);
    let sl = ok("the mark's price point lapsed at P_PRICE", &l, &w.keys);
    assert_eq!((sl.tx.outputs[0].value, &sl.tx.outputs[0].script_public_key), (pos.value, &hash_spk(&w.lib, &s.on.hash())), "the position as the mark bound it, A's time written");
    assert!(paid_to(&sl, &xk(&w.a)) >= st.bond && paid_to(&sl, &xk(&w.b)) >= st.bond, "both bonds back");
    let back = nth(&sl, 0, s.on.clone(), latest as u64);
    // A states again no sooner than its time.
    let show = back.s.mark_shows(SIDE_A, x, T0 + 2_700, back.value as i64).is_some();
    assert!(back.s.marked_by(SIDE_A, 0, x, T0 + 2_600, back.value as i64, Some(&r.s)).is_err(), "the model: A's mark before its time");
    assert!(back.s.ends_by(KIND_POSITION_CLOSE, SIDE_A, &[x], T0 + 2_600, back.value as i64).is_err(), "the model: A's close before its time");
    let (early, _) = forged_at(&w, &back, &r, SIDE_A, 0, x, T0 + 2_600, None, show);
    refused("A's mark of t0 + 2,600, before its time", &early, &w.keys);
    let (on_time, _) = forged_at(&w, &back, &r, SIDE_A, 0, x, T0 + 2_700, None, show);
    ok("the same mark of t0 + 2,700, at its time", &on_time, &w.keys);
    // That mark, stated by the rule, stood; nobody applies it: given back by anyone after its grid step.
    let s2 = mark(&w, &back, &r, SIDE_A, 0, x, T0 + 2_700);
    let first = mark_first(&s2.st.s, s2.st.daa as i64);
    assert_eq!(first, T0 + 2_710 + 600);
    let script = w.script("KpfBiApplyWithdrawBehind");
    let f = coin(&w.d, w.k());
    refused("the next mark given back a DAA before its grid step", &eb::give_back_mark_at(&w.lib, &s2.st, &s2.on, &s2.tk, &w.script("KpfBiGiveBackBehind"), xk(&w.d), first + MARK_STANDS_DAA - 1, w.payer(&w.d, &f)).expect("built"), &w.keys);
    let f = coin(&w.d, w.k());
    let sg = ok("the next mark given back by a stranger after its grid step", &eb::give_back_mark(&w.lib, &s2.st, &s2.on, &s2.tk, &w.script("KpfBiGiveBackBehind"), xk(&w.d), w.payer(&w.d, &f)).expect("a give-back"), &w.keys);
    w.stack_of("KpfBiApplyWithdrawBehind", &sg);
    let given = mark_given_back(&s2.on, SIDE_A, T0 + 2_700);
    assert_eq!(given.x.a_cooldown, T0 + 2_700 + 701);
    assert_eq!(sg.tx.outputs[0].script_public_key, hash_spk(&w.lib, &given.hash()), "the position given back");
    assert!(paid_to(&sg, &xk(&w.d)) >= MARK_ENDER_PAY, "the stranger is paid 0.1 KAS of the bond");
    assert!(paid_to(&sg, &xk(&w.a)) >= s2.st.s.bond - MARK_ENDER_PAY, "A has the rest of its bond");
}

/// Merged with P_PRICE, an answer after the period. A long 10 at 10 in the position, B behind R; A marks at 12 to settle.
/// Its price, disputed by B's key 10 DAA after the mark landed, is not lapsed at the period (refused), and the
/// committee's price note answers it RIGHT 1,700 DAA after the dispute: past the period, which `P_PRICE` lets come. The
/// mark stands again late, so it may be applied from its landing (`mark_first`; a DAA sooner refused). With R of 100
/// KAS it is applied whole, the position written with A's time `t0 + 2,601` as the mark stated it, and A states again
/// no sooner than that (its mark at 13 of `t0 + 2,600` refused, of `t0 + 2,700` taken); with R of 25 KAS the apply gives
/// the position back at that landing, A's time `t0 + 701`. Not applied, the mark is given back by a stranger one grid
/// step after its landing (a DAA sooner refused), paid 0.1 KAS of A's bond, A's time `t0 + 701`.
#[test]
fn p_price_a_mark_answered_after_the_period_applies_or_is_given_back() {
    let w = world();
    let n = 10 * SC;
    let x = 12 * P10 / 10;
    let script = w.script("KpfBiApplyWithdrawBehind");
    for held in [100 * KAS, 25 * KAS] {
        let r0 = open(&w, &w.b, held);
        let (pos, r) = facing(&w, &w.tpl(), &r0, &w.b, 0, &w.a, 1, 10 * KAS, n, P10);
        let s = mark(&w, &pos, &r.r, SIDE_A, 0, x, T0);
        let r = s.r.clone().unwrap_or(r.r);
        let q = disputed(&w, &s, &w.b, 2);
        let f = coin(&w.f, w.k());
        let l = thb::point_lapse(&w.lib, &q, &w.script("KpfStmtDisputePoint"), w.payer(&w.f, &f)).expect("a lapse");
        refused("the mark's price point lapsed at the period", &told_age(&l, 600), &w.keys);
        // The committee's note answers it RIGHT past the period.
        let cited = w.cited(x);
        let f = coin(&w.c, w.k());
        let (b, right) = eb::answer_price_behind(&w.lib, &q, &s.on, &s.tk, &w.script(eb::price_twin_of(&s.on, 0)), (&w.script("KpfPriceCite"), &cited), xk(&w.c), w.payer(&w.c, &f), None).expect("an answer");
        assert!(right, "the mark's price is the committee's");
        let sa = ok("the mark's price answered RIGHT after the period", &b, &w.keys);
        let st = s.st.s.marked(2);
        assert_eq!(sa.tx.outputs[0].script_public_key, hash_spk(&w.lib, &st.hash()), "the mark stands again");
        let late = q.daa as i64 + 1_700;
        assert!(late > q.daa as i64 + 600 && late < q.daa as i64 + P_PRICE && late > s.st.s.last_dispute(), "after the period, before P_PRICE, past the last time to dispute");
        let again = nth(&sa, 0, st, late as u64);
        assert_eq!(mark_first(&st, late), late + 600, "standing again, it is applied a dispute period after it stood again (decision 201 of docs/DESIGN-STAKE-CAP.md)");
        // The apply, from its landing.
        let f = coin(&w.f, w.k());
        let (ab, ma) = eb::apply_mark_behind(&w.lib, &again, &s.on, &s.tk, &r, &script, w.payer(&w.f, &f)).expect("an apply");
        assert_eq!(ab.tx.lock_time, (late + 600) as u64);
        refused("the mark standing again applied a DAA before a dispute period after its landing", &locked_at(&ab, (late + 600) as u64 - 1), &w.keys);
        let sg = ok(if ma.whole { "the mark standing again applied at its landing" } else { "the mark standing again given back by the apply at its landing" }, &ab, &w.keys);
        w.stack_of("KpfBiApplyWithdrawBehind", &sg);
        assert_eq!(sg.tx.outputs[2].script_public_key, hash_spk(&w.lib, &ma.reserve.hash()), "R as the model writes it");
        assert_eq!(paid_to(&sg, &xk(&w.a)), ma.to_stater + again.s.kept_split(again.value as i64).0, "A is paid its bond and a quarter of the kept bond (decision 206 of docs/DESIGN-STAKE-CAP.md)");
        if held == 100 * KAS {
            assert!(ma.whole, "{:?}", ma.why);
            assert_eq!(sg.tx.outputs[0].script_public_key, hash_spk(&w.lib, &ma.position.hash()), "the position marked");
            assert_eq!((ma.position.x.a_cooldown, ma.position.x.legs[0].entry), (T0 + 2_601, x), "A's time as the mark stated it; the leg from 12");
            assert_eq!(ma.reserve.held, r.s.held - 20 * KAS, "R paid 20");
            floors_kept(&ma.reserve);
            let marked = nth(&sg, 0, ma.position.clone(), late as u64);
            let ra = nth(&sg, 2, ma.reserve, late as u64);
            let y = 13 * P10 / 10;
            let show = marked.s.mark_shows(SIDE_A, y, T0 + 2_700, marked.value as i64).is_some();
            assert!(marked.s.marked_by(SIDE_A, 0, y, T0 + 2_600, marked.value as i64, Some(&ra.s)).is_err(), "the model: A's next mark before its time");
            let (early, _) = forged_at(&w, &marked, &ra, SIDE_A, 0, y, T0 + 2_600, None, show);
            refused("A's next mark of t0 + 2,600, before its time", &early, &w.keys);
            let (on_time, _) = forged_at(&w, &marked, &ra, SIDE_A, 0, y, T0 + 2_700, None, show);
            ok("A's next mark of t0 + 2,700, at its time", &on_time, &w.keys);
        } else {
            assert!(!ma.whole, "R of 25 KAS does not pay it");
            assert_eq!(sg.tx.outputs[0].script_public_key, hash_spk(&w.lib, &mark_given_back(&s.on, SIDE_A, T0).hash()), "the position given back");
            assert_eq!(ma.position.x.a_cooldown, T0 + 701);
            assert_eq!(ma.reserve, r.s, "R written again as it was");
        }
        // Not applied: given back by anyone one grid step after its landing.
        let f = coin(&w.d, w.k());
        refused("the mark standing again given back by a stranger a DAA before its grid step", &eb::give_back_mark_at(&w.lib, &again, &s.on, &s.tk, &w.script("KpfBiGiveBackBehind"), xk(&w.d), late + 600 + MARK_STANDS_DAA - 1, w.payer(&w.d, &f)).expect("built"), &w.keys);
        let f = coin(&w.d, w.k());
        let gb = eb::give_back_mark(&w.lib, &again, &s.on, &s.tk, &w.script("KpfBiGiveBackBehind"), xk(&w.d), w.payer(&w.d, &f)).expect("a give-back");
        assert_eq!(gb.tx.lock_time, (late + 600 + MARK_STANDS_DAA) as u64);
        let sg = ok("the mark standing again given back by a stranger after its grid step", &gb, &w.keys);
        assert_eq!(sg.tx.outputs[0].script_public_key, hash_spk(&w.lib, &mark_given_back(&s.on, SIDE_A, T0).hash()), "the position given back, A's time t0 + 701");
        assert!(paid_to(&sg, &xk(&w.d)) >= MARK_ENDER_PAY, "the stranger is paid 0.1 KAS of the bond");
        assert!(paid_to(&sg, &xk(&w.a)) >= st.bond - MARK_ENDER_PAY, "A has the rest of its bond");
    }
}

// ---------------------------------------------------------------- merged with the corrections of review IR10

// (Review IR10, docs/RESEARCH-RESERVE-EXPOSURE.md, "As built, the corrections of review IR10": a match of a side behind
// spends its own copy and each take's only where that copy stood `QUIET_DAA` unspent, and the firm end of an order behind
// a reserve, its owner's cancel or anyone's refund at its expiry, runs in a copy of its book's match (`end`) beside a copy
// of its take and its reserve, each `2 x QUIET_DAA` unspent. A mark spends the reserve it shows and the reserve its
// apply moves, so these tests hold the two together.)

/// `o` placed, landed at `daa`.
fn place_at(w: &W, o: &EitherOrder, daa: u64) -> OLive<EitherOrder> {
    OLive { daa, ..place(w, o) }
}

/// `o` as an object that landed at `daa`.
fn landed<T: Clone>(o: &OLive<T>, daa: u64) -> OLive<T> {
    OLive { daa, ..o.clone() }
}

/// The match of `long` and `short` of the market's book, R (B's, at `r`) behind the short side: the build and what it
/// writes. Its lock time is the first DAA the take may land at.
fn take_of(w: &W, long: &OLive<EitherOrder>, short: &OLive<EitherOrder>, r: &OLive<Reserve>, seed: [u8; 32], n: i64, x: i64) -> (OBuilt, eb::MatchedBehind) {
    let (t1, _) = w.takes();
    let behind = Behind { reserve: r, seed, row: 0, take: &t1 };
    let f = coin(&w.f, w.k());
    eb::match_behind(&w.lib, &w.tpl(), long, short, None, Some(&behind), &w.script("KpfOrderMatchBehind"), n, x, w.payer(&w.f, &f)).expect("a match")
}

/// The firm end of `o`, behind R at `r`, in a copy of its book's match beside a copy of its take: its owner's cancel, or
/// with `refund` anyone's refund at its expiry (sent by D). Its lock time is the first DAA it may land at.
fn firm_end_of(w: &W, o: &OLive<EitherOrder>, r: &OLive<Reserve>, refund: bool) -> OBuilt {
    let terms = shown(&o.s.tpl);
    let (m, t) = eb::MATCH_BEHIND;
    let take = w.script(t);
    let firm = eb::Firm { reserve: r, take: &take, end: &w.script("KpfOrderEndFirmBehind"), terms: &terms };
    if refund {
        let f = coin(&w.d, w.k());
        eb::refund_behind(&w.lib, o, Some(&firm), &w.script(m), w.payer(&w.d, &f)).expect("a refund at the expiry").0
    } else {
        let who = w.who_of(&o.s.owner);
        let f = coin(who, w.k());
        eb::cancel_behind(&w.lib, o, Some(&firm), &w.script(m), w.payer(who, &f)).expect("a firm cancel")
    }
}

/// The registry's objects that landed (as `auditIR10_ir9`'s): a transaction lands where the engine takes it and none of
/// the objects it spends (orders, reserves, positions, statements) was spent by one that landed before it.
struct Ledger {
    oid: Hash,
    spent: std::collections::HashSet<TransactionOutpoint>,
}

impl Ledger {
    fn new(w: &W) -> Ledger {
        Ledger { oid: w.oid, spent: Default::default() }
    }
    fn land(&mut self, what: &str, b: &OBuilt, keys: &KeySet) -> Result<OSigned, String> {
        let sg = run(b, keys).map_err(|e| format!("{what}: {e}"))?;
        let objects: Vec<TransactionOutpoint> = sg.tx.inputs.iter().zip(&sg.entries).filter(|(_, e)| e.covenant_id == Some(self.oid)).map(|(i, _)| i.previous_outpoint).collect();
        if let Some(o) = objects.iter().find(|o| self.spent.contains(o)) {
            return Err(format!("{what}: it spends {}:{}, which a transaction that landed before it spent", o.transaction_id, o.index));
        }
        self.spent.extend(objects);
        Ok(sg)
    }
}

/// Merged with IR10: a match of an order behind R while a mark on a position behind R waits its dispute period, and the
/// apply after it. A long 10 at 10 in the position, B short behind R (100 KAS); A marks at 12 to settle (R pays 20), the
/// statement showing R (so it writes R again, landed at 6,510). B's second order behind R, short 5 at 12, landed at
/// 6,000, is matched with C's at 6,600, its rest's end, on copies quiet since the genesis and on R as the statement
/// wrote it; built on R as it was before the statement it is a double spend. The apply at the mark's first time reads R
/// as the take wrote it: applied whole (R's held by -20, its row holding the new leg beside the marked one, its floors
/// kept), what the model says. The apply spends R: B's third order behind R (landed at 5,900, firm from 7,100) is taken
/// no sooner than 20 DAA after the apply landed and cancelled by B no sooner than 40 (a DAA sooner refused each).
#[test]
fn ir10_a_match_of_the_reserve_while_a_mark_waits_and_the_apply_after_it() {
    let w = world();
    let n = 10 * SC;
    let x = 12 * P10 / 10;
    let r0 = open(&w, &w.b, 100 * KAS);
    let (pos, r) = facing(&w, &w.tpl(), &r0, &w.b, 0, &w.a, 1, 10 * KAS, n, P10);
    let seed = r.seed;
    let r = landed(&r.r, 6_000);
    let bo = place_at(&w, &order(&w.tpl(), &w.b, Some(&Opened { r: r.clone(), seed }), 2, 5 * SC, x, 0), 6_000);
    let bo3 = place_at(&w, &order(&w.tpl(), &w.b, Some(&Opened { r: r.clone(), seed }), 2, SC, x, 0), 5_900);
    let co = place_at(&w, &order(&w.tpl(), &w.c, None, 1, 5 * SC, x, 10 * KAS), 6_000);
    let co3 = place_at(&w, &order(&w.tpl(), &w.c, None, 1, SC, x, 10 * KAS), 6_000);
    let (mb_, s) = mark_tx(&w, &pos, &r, SIDE_A, 0, x, T0);
    let rs = landed(&s.r.clone().expect("the mark shows R: A's gain is above what the position holds"), LANDED);
    let mut ledger = Ledger::new(&w);
    ledger.land("the mark", &mb_, &w.keys).expect("the mark lands");
    // Built on R before the statement: a double spend once the mark landed.
    let (stale, _) = take_of(&w, &co, &bo, &r, seed, 5 * SC, x);
    let lost = ledger.land("a match on R before the statement", &stale, &w.keys).expect_err("R was written again by the statement");
    assert!(lost.contains("which a transaction that landed before it spent"), "{lost}");
    // On R as the statement wrote it: at the rest's end.
    let (bt, mb) = take_of(&w, &co, &bo, &rs, seed, 5 * SC, x);
    assert_eq!(bt.tx.lock_time, 6_600, "the rest's end (R's quiet from 6,530, the copies' from 6,020)");
    let sg = ledger.land("the match while the mark waits", &bt, &w.keys).expect("the match lands");
    let pos2 = find(&w, &sg, &mb.m.position.hash(), mb.m.position.clone(), 6_600);
    let rt = find(&w, &sg, &mb.b.expect("R took the leg").hash(), mb.b.unwrap(), 6_600);
    assert_eq!(rt.s.rows[0].gross, rs.s.rows[0].gross + 5 * SC, "R's row holds the new leg beside the marked one");
    // The apply at the mark's first time, on R as the take wrote it.
    let model = mark_applied(&s.on, &s.tk, &s.st.s, &rt.s).expect("the model");
    assert!(model.whole, "R of 100 pays the mark beside the new leg: {:?}", model.why);
    let k = w.k();
    let f = coin(&w.f, k);
    let (ab, ma) = eb::apply_mark_behind(&w.lib, &s.st, &s.on, &s.tk, &rt, &w.script("KpfBiApplyWithdrawBehind"), w.payer(&w.f, &f)).expect("an apply");
    assert_eq!(ab.tx.lock_time, FIRST as u64);
    let sa = ledger.land("the apply after the match", &ab, &w.keys).expect("the apply lands");
    assert_eq!(sa.tx.outputs[2].script_public_key, hash_spk(&w.lib, &ma.reserve.hash()), "R as the model writes it");
    assert_eq!((ma.reserve.held, ma.reserve.rows[0].gross), (rt.s.held - 20 * KAS, rt.s.rows[0].gross), "R pays 20; its row's units as the take left them");
    floors_kept(&ma.reserve);
    let ra = nth(&sa, 2, ma.reserve, FIRST as u64);
    // The match's position is not the mark's: untouched.
    assert_eq!(pos2.s.x.legs[0].entry, x);
    // The apply spent R: a take of B's third order 20 DAA after it, B's firm cancel 40.
    let (t3, _) = take_of(&w, &co3, &bo3, &ra, seed, SC, x);
    assert_eq!(t3.tx.lock_time, FIRST as u64 + 20, "R's quiet after the apply");
    refused("a take a DAA before R's quiet after the apply", &locked_at(&t3, FIRST as u64 + 19), &w.keys);
    ok("a take at R's quiet after the apply", &t3, &w.keys);
    let c3 = firm_end_of(&w, &bo3, &ra, false);
    assert_eq!(c3.tx.lock_time, FIRST as u64 + 40, "R's quiet twice after the apply (the order firm from 7,100)");
    refused("B's cancel a DAA before R's quiet twice", &locked_at(&c3, FIRST as u64 + 39), &w.keys);
    ok("B's cancel at R's quiet twice after the apply", &c3, &w.keys);
    // Built on R before the apply: a double spend once it landed.
    let lost = ledger.land("B's cancel on R as the take wrote it", &firm_end_of(&w, &bo3, &rt, false), &w.keys).expect_err("the apply spent R");
    assert!(lost.contains("which a transaction that landed before it spent"), "{lost}");
}

/// Merged with IR10: a take while a mark stands. A long 10 at 10 in the position, B short behind R (39 KAS); A marks at
/// 12 (R pays 20), which R alone pays (the model applies it whole on R as the statement wrote it). It stood at its first
/// time, 7,110; before anyone applies it, B's order behind R (short 5 at 12, landed at 6,000) is taken at 7,130 (R's
/// gate passes: a mark binds no coins of R until applied). The apply and the take race for R: the apply built on R before
/// the take is a double spend after it. Built again on R as the take wrote it, the apply reads the new leg: its 60 KAS of
/// entries at the mark's move are more than R's free coins after the mark (the same move for every other row, IR11-2),
/// so it gives the position back, A's time `t0 + 701`, R written again as the take left it, A's bond back: the race of
/// the test that DESIGN-MARK-LIVE.md 4.5 says (IR11-3). And the other way: where the apply lands first, the take built
/// on R before it is a double spend, and built again on R as the apply wrote it waits 20 DAA.
#[test]
fn ir10_a_take_while_a_mark_stands() {
    let w = world();
    let n = 10 * SC;
    let x = 12 * P10 / 10;
    let script = w.script("KpfBiApplyWithdrawBehind");
    for take_first in [true, false] {
        let r0 = open(&w, &w.b, 39 * KAS);
        let (pos, r) = facing(&w, &w.tpl(), &r0, &w.b, 0, &w.a, 1, 10 * KAS, n, P10);
        let seed = r.seed;
        let r = landed(&r.r, 6_000);
        let bo = place_at(&w, &order(&w.tpl(), &w.b, Some(&Opened { r: r.clone(), seed }), 2, 5 * SC, x, 0), 6_000);
        let co = place_at(&w, &order(&w.tpl(), &w.c, None, 1, 5 * SC, x, 10 * KAS), 6_000);
        let s = mark(&w, &pos, &r, SIDE_A, 0, x, T0);
        let rs = landed(&s.r.clone().unwrap_or(r), LANDED);
        assert!(mark_applied(&s.on, &s.tk, &s.st.s, &rs.s).expect("the model").whole, "R of 39 pays the mark alone");
        let mut ledger = Ledger::new(&w);
        // The mark stood at 7,110; the take is built for then and sent at 7,130.
        let (bt, mb) = take_of(&w, &co, &bo, &rs, seed, 5 * SC, x);
        let bt = locked_at(&bt, FIRST as u64 + 20);
        let f = coin(&w.f, w.k());
        let (ab, ma) = eb::apply_mark_behind(&w.lib, &s.st, &s.on, &s.tk, &rs, &script, w.payer(&w.f, &f)).expect("an apply");
        assert!(ma.whole);
        if take_first {
            let sg = ledger.land("the take while the mark stands", &bt, &w.keys).expect("the take lands");
            let rt = find(&w, &sg, &mb.b.expect("R took the leg").hash(), mb.b.unwrap(), FIRST as u64 + 20);
            let lost = ledger.land("the apply on R before the take", &locked_at(&ab, FIRST as u64 + 25), &w.keys).expect_err("the take spent R");
            assert!(lost.contains("which a transaction that landed before it spent"), "{lost}");
            let model = mark_applied(&s.on, &s.tk, &s.st.s, &rt.s).expect("the model");
            assert!(!model.whole, "the new leg's same move is more than R's free coins after the mark");
            let f = coin(&w.f, w.k());
            let (ab2, ma2) = eb::apply_mark_behind(&w.lib, &s.st, &s.on, &s.tk, &rt, &script, w.payer(&w.f, &f)).expect("an apply on R as the take wrote it");
            let sa = ledger.land("the apply on R as the take wrote it", &locked_at(&ab2, FIRST as u64 + 25), &w.keys).expect("the apply lands: a give-back");
            assert!(!ma2.whole);
            assert_eq!(sa.tx.outputs[0].script_public_key, hash_spk(&w.lib, &mark_given_back(&s.on, SIDE_A, T0).hash()), "the position given back");
            assert_eq!(ma2.position.x.a_cooldown, T0 + 701, "A's time t0 + 701 (IR11-3)");
            assert_eq!((ma2.reserve, sa.tx.outputs[2].script_public_key.clone()), (rt.s, hash_spk(&w.lib, &rt.s.hash())), "R written again as the take left it");
            assert!(paid_to(&sa, &xk(&w.a)) >= s.st.s.bond, "A's bond back");
            floors_kept(&rt.s);
        } else {
            let sa = ledger.land("the apply at the mark's first time", &ab, &w.keys).expect("the apply lands");
            let ra = nth(&sa, 2, ma.reserve, FIRST as u64);
            let lost = ledger.land("the take on R before the apply", &bt, &w.keys).expect_err("the apply spent R");
            assert!(lost.contains("which a transaction that landed before it spent"), "{lost}");
            let (bt2, mb2) = take_of(&w, &co, &bo, &ra, seed, 5 * SC, x);
            assert_eq!(bt2.tx.lock_time, FIRST as u64 + 20, "R's quiet after the apply");
            refused("the take a DAA before R's quiet after the apply", &locked_at(&bt2, FIRST as u64 + 19), &w.keys);
            match take(&ra.s, SIDE_B, &w.tpl().leg(5 * SC, x), 0) {
                Ok(_) => {
                    let sg = ledger.land("the take on R as the apply wrote it", &bt2, &w.keys).expect("the take lands");
                    floors_kept(&find(&w, &sg, &mb2.b.unwrap().hash(), mb2.b.unwrap(), FIRST as u64 + 20).s);
                }
                Err(e) => panic!("R after the mark takes the leg: {e}"),
            }
        }
    }
}

/// Merged with IR10 and P_PRICE: the firm end while a mark's price waits `P_PRICE`. A long 10 at 10 in the position, B
/// short behind R (100 KAS); A marks at 12, the statement showing R (R landed again at 6,510). B's order behind R (short
/// 5 at 12, landed at 6,000, no expiry) is firm from 7,200; a second (short 1 at 12) expires at 8,230. A's price is
/// disputed at 6,520 and waits: B cancels at 7,200 on R as the statement wrote it (the dispute and the price's wait touch
/// no reserve). The committee's note answers it RIGHT 1,700 DAA after the dispute, past the period (8,220), and:
/// - applied at 8,220 (R pays 20): the apply spends R; B's cancel built on R before it is a double spend, built again on R
///   as the apply wrote it is taken from 8,260 (8,259 refused), the second order's refund from 8,260, though it expired
///   at 8,230 (8,259 refused), and a take of B's order from 8,240 (8,239 refused): in a ledger the take lands and the
///   cancel after it is a double spend, as IR10 means: every take lands 20 DAA before the end may;
/// - not applied, given back by a stranger at 8,320, one grid step after it stood again: the give-back spends no
///   reserve, so B's cancel on R as the statement wrote it lands after it, and the refund is taken at its expiry.
#[test]
fn ir10_the_firm_end_while_a_marks_price_waits_p_price() {
    let w = world();
    let n = 10 * SC;
    let x = 12 * P10 / 10;
    let script = w.script("KpfBiApplyWithdrawBehind");
    for apply in [true, false] {
        let r0 = open(&w, &w.b, 100 * KAS);
        let (pos, r) = facing(&w, &w.tpl(), &r0, &w.b, 0, &w.a, 1, 10 * KAS, n, P10);
        let seed = r.seed;
        let r = landed(&r.r, 6_000);
        let bo = place_at(&w, &order(&w.tpl(), &w.b, Some(&Opened { r: r.clone(), seed }), 2, 5 * SC, x, 0), 6_000);
        let late = LANDED as i64 + 10 + 1_700;
        let bx = place_at(&w, &EitherOrder { expiry: late + 10, ..order(&w.tpl(), &w.b, Some(&Opened { r: r.clone(), seed }), 2, SC, x, 0) }, 6_000);
        let co = place_at(&w, &order(&w.tpl(), &w.c, None, 1, 5 * SC, x, 10 * KAS), 6_000);
        let s = mark(&w, &pos, &r, SIDE_A, 0, x, T0);
        let rs = landed(&s.r.clone().expect("the mark shows R"), LANDED);
        let q = disputed(&w, &s, &w.b, 2);
        assert_eq!(q.s.lapse_age(), P_PRICE, "the mark's price waits P_PRICE");
        // While it waits: B's cancel at its firm time, on R as the statement wrote it.
        let c = firm_end_of(&w, &bo, &rs, false);
        assert_eq!(c.tx.lock_time, 7_200, "the firm time (R's quiet twice from 6,550)");
        refused("B's cancel a DAA before its firm time", &locked_at(&c, 7_199), &w.keys);
        ok("B's cancel while the mark's price waits", &c, &w.keys);
        // Answered RIGHT past the period: the mark stands again at 8,220.
        let cited = w.cited(x);
        let f = coin(&w.c, w.k());
        let (b, right) = eb::answer_price_behind(&w.lib, &q, &s.on, &s.tk, &w.script(eb::price_twin_of(&s.on, 0)), (&w.script("KpfPriceCite"), &cited), xk(&w.c), w.payer(&w.c, &f), None).expect("an answer");
        assert!(right);
        let sa = ok("the mark's price answered RIGHT after the period", &b, &w.keys);
        let st = s.st.s.marked(2);
        let again = nth(&sa, 0, st, late as u64);
        let mut ledger = Ledger::new(&w);
        if apply {
            let f = coin(&w.f, w.k());
            let (ab, ma) = eb::apply_mark_behind(&w.lib, &again, &s.on, &s.tk, &rs, &script, w.payer(&w.f, &f)).expect("an apply");
            assert!(ma.whole, "{:?}", ma.why);
            assert_eq!(ab.tx.lock_time, (late + 600) as u64);
            let sg = ledger.land("the apply at the mark's landing again", &ab, &w.keys).expect("the apply lands");
            let ra = nth(&sg, 2, ma.reserve, late as u64);
            let lost = ledger.land("B's cancel on R before the apply", &locked_at(&c, late as u64 + 40), &w.keys).expect_err("the apply spent R");
            assert!(lost.contains("which a transaction that landed before it spent"), "{lost}");
            let c2 = firm_end_of(&w, &bo, &ra, false);
            assert_eq!(c2.tx.lock_time, late as u64 + 40, "R's quiet twice after the apply");
            refused("B's cancel a DAA before R's quiet twice after the apply", &locked_at(&c2, late as u64 + 39), &w.keys);
            let rf = firm_end_of(&w, &bx, &ra, true);
            assert_eq!(rf.tx.lock_time, late as u64 + 40, "expired at 8,230, refunded no sooner than R's quiet twice");
            refused("the refund a DAA before R's quiet twice after the apply", &locked_at(&rf, late as u64 + 39), &w.keys);
            let (t, _) = take_of(&w, &co, &bo, &ra, seed, 5 * SC, x);
            assert_eq!(t.tx.lock_time, late as u64 + 20, "a take 20 DAA before the end may");
            refused("a take a DAA before R's quiet after the apply", &locked_at(&t, late as u64 + 19), &w.keys);
            ok("B's cancel at R's quiet twice after the apply", &c2, &w.keys);
            ok("the refund at R's quiet twice after the apply", &rf, &w.keys);
            ledger.land("a take at R's quiet after the apply", &t, &w.keys).expect("the take lands");
            let lost = ledger.land("B's cancel at R's quiet twice after the apply", &c2, &w.keys).expect_err("the take landed first");
            assert!(lost.contains("which a transaction that landed before it spent"), "{lost}");
        } else {
            let f = coin(&w.d, w.k());
            let gb = eb::give_back_mark(&w.lib, &again, &s.on, &s.tk, &w.script("KpfBiGiveBackBehind"), xk(&w.d), w.payer(&w.d, &f)).expect("a give-back");
            assert_eq!(gb.tx.lock_time, (late + 600 + MARK_STANDS_DAA) as u64);
            let sg = ledger.land("the mark given back by a stranger", &gb, &w.keys).expect("the give-back lands");
            assert!(!sg.tx.inputs.iter().any(|i| i.previous_outpoint == rs.op), "the give-back shows no reserve");
            ledger.land("B's cancel on R as the statement wrote it, after the give-back", &locked_at(&c, (late + MARK_STANDS_DAA) as u64), &w.keys).expect("the cancel lands");
            let rf = firm_end_of(&w, &bx, &rs, true);
            assert_eq!(rf.tx.lock_time, late as u64 + 10, "refunded at its expiry");
            refused("the refund a DAA before its expiry", &locked_at(&rf, late as u64 + 9), &w.keys);
            ok("the refund at its expiry", &rf, &w.keys);
        }
    }
}
