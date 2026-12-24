//! Review IR15 (docs/audit/REVIEW-IR15-fee-mark.md): marks of fee legs on the live forms, step 2, at the engine, as
//! corrected (docs/DESIGN-MARK-LIVE.md, "As built, the corrections of review IR15"). The helpers are those of
//! `auditM2_fee_mark.rs`, copied as they are.
//!
//! - `ir15_1_beyond_the_floor_a_fee_mark_pays_no_more_than_a_close` (IR15-1): the review's book, 100 days of 50 bp a
//!   day owed (50 KAS, the leg's floor 20): the mark is given back where the close of the same leg is paid 20 and a
//!   claim; it is applied from the least R the move asked of the other row needs, where the close pays the 50 whole.
//! - `ir15_1_at_random_a_mark_pays_no_more_than_a_close` (IR15-1, IR15-5): random books, the fee run past its bound:
//!   wherever a mark pays, a close of the same leg at the same time and price is paid the same loss whole, at once.
//! - `ir15_checked_within_the_bound_the_mark_and_the_close_agree`, `ir15_checked_a_reserve_paid_more_fee_than_its_price_loss`
//!   (the review's Checked 5 and 6, unchanged).
//! - `ir15_2_the_settle_is_due_where_something_is_at_risk` (IR15-2, IR15-5): the loop's rule (`Either::settle_at`), each
//!   branch.
//! - `ir15_2_the_loop_rule_run_over_600_days` (IR15-2, IR15-5): the loop's own rule run at the engine.
//! - `ir15_5_the_apply_stack_is_pinned` (IR15-5): the apply's deepest stack, pinned.
//!
//! Run with `CARGO_BUILD_JOBS=2 cargo test --jobs 2 -p kpf-protocol --test auditIR15_fee_mark`.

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
use kpf_protocol::reserve::{Reserve, NOTE_MIN};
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
/// The fee's clock of the positions built here: their orders' landing.
const CLOCK: i64 = 500;
/// A day of DAA: a thousand ticks of 864.
const DAY: i64 = 1_000 * FEE_TICK;
/// The project's budget of the engine's 244 stack items.
const BUDGET: usize = 230;

fn kp(seed: u8) -> Keypair {
    Keypair::from_secret_key(&Secp256k1::new(), &SecretKey::from_slice(&[seed; 32]).expect("a secret key"))
}
fn xk(k: &Keypair) -> [u8; 32] {
    k.x_only_public_key().0.serialize()
}
fn op(n: u32) -> TransactionOutpoint {
    let mut b = [0u8; 32];
    b[..4].copy_from_slice(&n.to_le_bytes());
    b[31] = 0x6e;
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
fn _plan_args(b: &OBuilt, input: usize) -> usize {
    match &b.plans[input] {
        OPlan::Contract { args, .. } => args.len(),
        _ => 0,
    }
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

/// `who` in the position on side `way` (1 long) of the fee `k` (hundredths of a basis point of the match's price a
/// unit a day, above nothing the long pays), with `margin`, against R's owner behind R in its row `row`, of `n` units at
/// `x`, both orders landed at `CLOCK` (the fee's clock): the position, and R after its take.
#[allow(clippy::too_many_arguments)]
fn facing_fee(w: &W, k: i64, r: &Opened, owner: &Keypair, row: usize, who: &Keypair, way: i64, margin: i64, n: i64, x: i64) -> (OLive<Either>, Opened) {
    let fb = known(w.tpl().bytes());
    let mine = place(w, &EitherOrder { fee: fee_k_of(way == 1, k), ..order(fb, who, None, way, n, x, margin) }, CLOCK as u64);
    let theirs = place(w, &EitherOrder { fee: fee_k_of(way != 1, k), ..order(fb, owner, Some(r), 3 - way, n, x, 0) }, CLOCK as u64);
    let (long, short) = if way == 1 { (&mine, &theirs) } else { (&theirs, &mine) };
    let t1 = w.scripts.iter().find(|s| s.s == "KpfResTakeLeg").cloned().expect("the fee's take");
    let behind = Behind { reserve: &r.r, seed: r.seed, row, take: &t1 };
    let (ba, bb) = if way == 1 { (None, Some(&behind)) } else { (Some(&behind), None) };
    let f = coin(&w.f, w.k());
    let (bt, mb) = eb::match_behind(&w.lib, &w.tpl(), long, short, ba, bb, &w.script("KpfOrderMatchBehind"), n, x, w.payer(&w.f, &f)).expect("a fee match");
    let sg = ok("a fee match", &bt, &w.keys);
    let pos = find(w, &sg, &mb.m.position.hash(), mb.m.position.clone(), 6_000);
    let after = mb.a.or(mb.b).expect("R took the leg");
    (pos, Opened { r: find(w, &sg, &after.hash(), after, 6_000), seed: r.seed })
}

/// The same with no fee (step 1's form).
#[allow(clippy::too_many_arguments)]
fn facing(w: &W, r: &Opened, owner: &Keypair, row: usize, who: &Keypair, way: i64, margin: i64, n: i64, x: i64) -> (OLive<Either>, Opened) {
    let tpl = w.tpl();
    let fb = known(tpl.bytes());
    let mine = place(w, &order(fb, who, None, way, n, x, margin), 6_000);
    let theirs = place(w, &order(fb, owner, Some(r), 3 - way, n, x, 0), 6_000);
    let (long, short) = if way == 1 { (&mine, &theirs) } else { (&theirs, &mine) };
    let t1 = w.scripts.iter().find(|s| s.s == "KpfResTakeLeg").cloned().expect("the take");
    let behind = Behind { reserve: &r.r, seed: r.seed, row, take: &t1 };
    let (ba, bb) = if way == 1 { (None, Some(&behind)) } else { (Some(&behind), None) };
    let f = coin(&w.f, w.k());
    let (bt, mb) = eb::match_behind(&w.lib, &tpl, long, short, ba, bb, &w.script("KpfOrderMatchBehind"), n, x, w.payer(&w.f, &f)).expect("a match");
    let sg = ok("a match", &bt, &w.keys);
    let pos = find(w, &sg, &mb.m.position.hash(), mb.m.position.clone(), 6_000);
    let after = mb.a.or(mb.b).expect("R took the leg");
    (pos, Opened { r: find(w, &sg, &after.hash(), after, 6_000), seed: r.seed })
}

/// A mark stated, landed 10 DAA after its time.
struct Stated {
    st: OLive<Statement>,
    tk: PosWithdraw,
    m: Marked,
    on: Either,
    r: Option<OLive<Reserve>>,
}

/// `side` marks `pos` at `x` taking out `amount`, at `t0`, showing R where the model says it must (review IR5-3).
fn mark(w: &W, pos: &OLive<Either>, r: &OLive<Reserve>, side: i64, amount: i64, x: i64, t0: i64) -> Stated {
    let who = w.who_of(&pos.s.x.key_of(side).unwrap());
    let f = coin(who, w.k());
    let show = pos.s.mark_shows(side, x, t0, pos.value as i64).is_some();
    let (b, st, tk, m) = eb::mark_behind(&w.lib, pos, &w.script("KpfBiStateBehind"), side, amount, x, t0, show.then_some(r), w.payer(who, &f)).expect("a mark");
    let sg = ok("a mark stated", &b, &w.keys);
    w.stack_of("KpfBiStateBehind", &sg);
    let on = pos.s.bound(KIND_POSITION_WITHDRAW, side, t0);
    let r = show.then(|| find(w, &sg, &r.s.hash(), r.s, t0 as u64));
    Stated { st: nth(&sg, 0, st, t0 as u64 + 10), tk, m, on, r }
}

/// The first time a mark stated at `t0` and landed 10 DAA after could be applied.
fn first_of(s: &Stated) -> i64 {
    mark_first(&s.st.s, s.st.daa as i64)
}

/// The mark applied with R (or given back): what it wrote, the position and R after.
fn applied(w: &W, s: &Stated, r: &OLive<Reserve>) -> (OSigned, MarkApplied, OLive<Either>, OLive<Reserve>) {
    let f = coin(&w.f, w.k());
    let (b, ma) = eb::apply_mark_behind(&w.lib, &s.st, &s.on, &s.tk, r, &w.script("KpfBiApplyWithdrawBehind"), w.payer(&w.f, &f)).expect("an apply");
    let sg = ok(if ma.whole { "a mark applied" } else { "a mark given back" }, &b, &w.keys);
    w.stack_of("KpfBiApplyWithdrawBehind", &sg);
    let at = first_of(s) as u64 + 10;
    let pos = nth(&sg, 0, ma.position.clone(), at);
    let ra = nth(&sg, 2, ma.reserve, at);
    assert_eq!(sg.tx.outputs[2].script_public_key, hash_spk(&w.lib, &ma.reserve.hash()), "the reserve's output is the model's");
    assert_eq!(sg.tx.outputs[0].value as i64, ma.value, "the position holds what the model says");
    assert_eq!(sg.tx.outputs[2].value as i64, r.value as i64 + ma.moved, "the reserve's output moves by its side's gain");
    assert_eq!(paid_to(&sg, &s.st.s.stater_key), ma.to_stater, "the stater is paid its amount and its bond");
    if ma.whole {
        assert_eq!(sg.tx.outputs[0].script_public_key, hash_spk(&w.lib, &ma.position.hash()), "the position written is the model's");
        assert_eq!(ma.position.hash(), s.st.s.outs.list()[0].to, "the position written is the one the mark names");
    }
    (sg, ma, pos, ra)
}

/// The side in the position closes `pos` at `x` (`t0`) by its own statement, applied, and its note applied to R (by
/// the fee's payer where the leg carries a fee): what R paid it, and R after.
fn closed(w: &W, pos: &OLive<Either>, r: &OLive<Reserve>, x: i64, t0: i64) -> (Applied, OLive<Reserve>) {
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
    let fees = pos.s.x.fees.clone();
    let name = eb::payer_of_fees(pos.s.x.legs.len(), &fees);
    let (b, a) = eb::apply_behind_fees(&w.lib, &r, &note, &pos.s.x.legs, &fees, &w.script(name), w.payer(&w.f, &f)).expect("a note applied");
    let sg = ok("a note applied", &b, &w.keys);
    let after = find(w, &sg, &a.reserve.hash(), a.reserve, t0 as u64 + 710);
    (a, after)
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

/// A statement of kind 2 built from the trace `rows` (a liar's, where they are not the rule's) by `side` taking out
/// `amount`, at `t0`, landed 10 DAA after.
#[allow(clippy::too_many_arguments)]
fn forged_rows(w: &W, pos: &OLive<Either>, r: &OLive<Reserve>, side: i64, amount: i64, rows: Vec<Row>, t0: i64, show: bool) -> (OBuilt, Stated) {
    let p = &pos.s;
    let held = pos.value as i64;
    let tk = PosWithdraw { side, amount, rows, skip: 0, leave: None };
    let on = p.bound(KIND_POSITION_WITHDRAW, side, t0);
    let m = on.mark_next(side, amount, &tk.rows, held).expect("the rule's margins");
    let outs = on.mark_outs(&m, &tk.rows[0].h);
    let asked = m.gain.max(0);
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

/// The leg's fee owed at `t0` and the clock after (`HoldingFee::paid_to`).
fn owed_at(p: &Either, t0: i64) -> (i64, HoldingFee) {
    p.x.fee_of(0).expect("a fee leg").paid_to(&p.x.legs[0], t0)
}


// ---------------------------------------------------------------- the review's books

/// 50 KAS a unit: the second market's price in the review's books.
const X50: i64 = 5 * P10;

/// The second market (0xc1) of the world's committee, its terms the world's.
fn m2_tpl(w: &W) -> BilateralTerms {
    let m2 = CMarket::testnet(w.cid.as_bytes(), [0xc1; 32]);
    BilateralTerms { market: m2.id(), price_max: m2.p.price_max, ..w.tpl() }
}

/// R (`owner`'s, `held` KAS) short 10 at 10 behind against `fee_side`, long in the position with 50 KAS, on the fee
/// book `k` (50 bp a day: -5,000 R pays it, its bound of thirty days 15 KAS and the leg's floor 20; 5,000 the long
/// pays it), the fee's clock at `CLOCK`; and short `u2` units at 50 in the second market against `other`, long in the
/// position with 60 KAS, no fee. The fee position, the second position and R after both takes.
fn book(w: &W, k: i64, owner: &Keypair, fee_side: &Keypair, other: &Keypair, held: i64, u2: i64) -> (OLive<Either>, OLive<Either>, Opened) {
    let n = 10 * SC;
    let r0 = open(w, owner, held);
    let (p1, r) = facing_fee(w, k, &r0, owner, 0, fee_side, 1, 50 * KAS, n, P10);
    let tpl = m2_tpl(w);
    let fb = known(tpl.bytes());
    let mine = place(w, &order(fb, other, None, 1, u2, X50, 60 * KAS), 6_000);
    let theirs = place(w, &order(fb, owner, Some(&r), 2, u2, X50, 0), 6_000);
    let t1 = w.scripts.iter().find(|s| s.s == "KpfResTakeLeg").cloned().expect("the take");
    let behind = Behind { reserve: &r.r, seed: r.seed, row: 1, take: &t1 };
    let f = coin(&w.f, w.k());
    let (bt, mb) = eb::match_behind(&w.lib, &tpl, &mine, &theirs, None, Some(&behind), &w.script("KpfOrderMatchBehind"), u2, X50, w.payer(&w.f, &f)).expect("a match in the second market");
    let sg = ok("a match in the second market", &bt, &w.keys);
    let after = mb.a.or(mb.b).expect("R took the leg");
    let p2 = find(w, &sg, &mb.m.position.hash(), mb.m.position.clone(), 6_000);
    (p1, p2, Opened { r: find(w, &sg, &after.hash(), after, 6_000), seed: r.seed })
}

// ---------------------------------------------------------------- IR15-1

/// The least R of the review's book of 100 days (`ir15_1_*`) with which the mark of the fee alone is applied: its floors
/// 45 and the fee 50, and free after it the move of 45 asked of the other row of 500 at the script's rounding (`x` and
/// the notional counted in units of 17 sompi: 45 x 2,941,176,470 / 588,235,295, 224.99999961 KAS).
const LEAST_100_DAYS: i64 = 31_999_999_961;
/// The least R of the same book with which a close of the same leg at the same time is paid its 50 whole: the payer's
/// own move asks 249.99999957 of the other row, its floor's part (25) a credit, beyond the 25 of floors left after the leg.
const LEAST_CLOSE_100_DAYS: i64 = 29_999_999_957;

/// IR15-1 (medium), corrected. Book of the review: R of 95 KAS, short 10 at 10 against A with 50 bp a day R pays (the
/// bound 15, the leg's floor 20), short 10 at 50 in a second market against D (500 KAS, floor 25); F = 45, free 50. At
/// 100 days 50 KAS of fee is owed: R's whole loss passes the leg's floor, so the move asked of R's other row is that
/// loss less the lesser of the bound and the floor's 5 % of the entry, 45 (`mark_move`), 225 KAS of the row of 500. R
/// holds nothing free after the fee: the mark is given back, R as it was. The twin's close of the same leg at the same
/// time is paid its floor (20) at once and the rest (30) is a claim, the reserve called: the mark pays no more.
///
/// From 319.99999961 KAS (`LEAST_100_DAYS`, a sompi less given back) the mark is applied, R paying the 50 whole; the
/// close of the same leg at that R, and at a sompi less, is paid the 50 whole too (it is from 299.99999957,
/// `LEAST_CLOSE_100_DAYS`): wherever the mark pays the fee beyond the floor, a close would pay it whole at once.
#[test]
fn ir15_1_beyond_the_floor_a_fee_mark_pays_no_more_than_a_close() {
    let w = world();
    let t = CLOCK + 100 * DAY;
    let (p1, _q1, r1) = book(&w, -5_000, &w.b, &w.a, &w.d, 95 * KAS, 10 * SC);
    let f = p1.s.x.fee_of(0).expect("a fee leg");
    let bound = f.day(&p1.s.x.legs[0]) * FEE_HELD_DAYS;
    assert_eq!((owed_at(&p1.s, t).0, bound), (50 * KAS, 15 * KAS), "100 days owed: 50 KAS, the bound 15");
    assert_eq!((r1.r.s.held, r1.r.s.floors()), (95 * KAS, 45 * KAS), "R: 95 held, floors 20 and 25");
    assert_eq!(mark_move(0, -50 * KAS, 5 * KAS, bound), 45 * KAS, "the move: 50 less the lesser of the bound (15) and the floor's 5 (5)");
    assert_eq!(mark_move(0, -20 * KAS, 5 * KAS, bound), 0, "within the floor (20) the fee asks nothing of the other rows");
    let s = mark(&w, &p1, &r1.r, SIDE_A, 0, P10, t);
    let rr = s.r.clone().unwrap_or(r1.r.clone());
    let (_, ma, p1b, r1a) = applied(&w, &s, &rr);
    assert!(!ma.whole && ma.why.is_some_and(|y| y.contains("every other row")), "beyond the floor the other row's move is asked: {:?}", ma.why);
    assert_eq!((r1a.s, ma.to_stater), (rr.s, s.st.s.bond), "R written again as it was, A's bond back");
    assert_eq!(p1b.s.x.fee_of(0).expect("the fee").from, f.from, "the clock unmoved: the fee still owed");
    // The twin: the close of the same fee leg at the same time, its floor at once and the rest a claim.
    let (p2, _q2, r2) = book(&w, -5_000, &w.c, &w.d, &w.a, 95 * KAS, 10 * SC);
    let (a2, r2c) = closed(&w, &p2, &r2.r, P10, t);
    assert_eq!((a2.paid, a2.claim.map(|(n, _)| n.asked)), (20 * KAS, Some(30 * KAS)), "the close: 20 at once, a claim of 30");
    assert!(r2c.s.called != 0, "the twin called by the close");
    // The least R with which the mark is applied, and a sompi less; the close of the same leg at each.
    for (held, whole) in [(LEAST_100_DAYS, true), (LEAST_100_DAYS - 1, false)] {
        let (p, _q, r) = book(&w, -5_000, &w.b, &w.a, &w.d, held, 10 * SC);
        let s = mark(&w, &p, &r.r, SIDE_A, 0, P10, t);
        let rr = s.r.clone().unwrap_or(r.r.clone());
        let (_, ma, _, ra) = applied(&w, &s, &rr);
        assert_eq!(ma.whole, whole, "R of {held}: {:?}", ma.why);
        if whole {
            assert_eq!(ma.moved, -50 * KAS, "R pays the 50 whole");
            assert_eq!(ra.s.held - ra.s.owed - ra.s.floors(), LEAST_100_DAYS - 95 * KAS, "free after it: the move asked of the other row, exactly");
            floors_kept(&ra.s);
        }
        let (pc, _qc, rc) = book(&w, -5_000, &w.c, &w.d, &w.a, held, 10 * SC);
        let (ac, rcc) = closed(&w, &pc, &rc.r, P10, t);
        assert_eq!((ac.paid, ac.claim.is_none(), rcc.s.called), (50 * KAS, true, 0), "R of {held}: the close of the same leg paid its 50 whole");
    }
    assert!(LEAST_CLOSE_100_DAYS < LEAST_100_DAYS);
    println!("IR15-1: at 100 days the mark is given back on R of 95 (the close: 20 at once and a claim of 30); applied from R of {} KAS, where the close is whole from {} KAS", LEAST_100_DAYS as f64 / KAS as f64, LEAST_CLOSE_100_DAYS as f64 / KAS as f64);
    println!("the deepest stack each script asked here, of 244: {:?}", w.most.borrow());
}

/// IR15-1 and IR15-5 at random: the model's test on random books of a fee leg the reserve pays or is paid, its fee run up
/// to 200 days past its clock (the bound is thirty), the reserve's other rows of either side, with a fee or without.
/// Wherever a mark is applied and the reserve pays, a close of the same leg at the same time and price (its note holding
/// its least, so that no coin comes in) is paid the same loss whole and at once: within the leg's floor, as every close
/// is; beyond it, because the reserve passes the payer's own-move test. On the books whose other rows carry no fee, the
/// loss beyond the floor is also no more than the floor-level share of an immediate call (IR11's measure, each leg paid
/// `el x H / F`).
#[test]
fn ir15_1_at_random_a_mark_pays_no_more_than_a_close() {
    let w = world();
    let tpl = w.tpl();
    let mut seed: u64 = 0x1f15_0001_beef;
    let mut next = |m: u64| {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        seed % m
    };
    let (mut applied_n, mut back_n, mut within_n, mut beyond_n, mut level_n, mut past_bound) = (0, 0, 0, 0, 0, 0);
    for _ in 0..6_000 {
        let size = (1 + next(20) as i64) * SC + next(SC as u64) as i64;
        let e = (5 + next(20) as i64) * P10 / 10 + next(1_000_000) as i64;
        let dir = if next(2) == 0 { kpf_protocol::state::LONG } else { kpf_protocol::state::SHORT };
        let l = XLeg { dir, entry: e, ..tpl.leg(size, e) };
        let k = (1 + next(5_000) as i64) * if next(2) == 0 { 1 } else { -1 };
        let f = HoldingFee { fee: unit_fee(e, k).unwrap(), from: next(1_000_000) as i64 };
        let q = if next(2) == 0 { SIDE_A } else { SIDE_B };
        let mut r = reserve_opened(terms(), xk(&w.b), (next(400) as i64 + 5) * KAS, 1_000);
        r = take_fee(&r, q, &l, Some(&f), 0).unwrap_or(r);
        if r.rows[0].gross == 0 {
            continue;
        }
        let plain = next(2) == 0;
        for i in 1..=next(4) as usize {
            let mk = CMarket::testnet(w.cid.as_bytes(), [0xc0 + i as u8; 32]);
            let t = BilateralTerms { market: mk.id(), price_max: mk.p.price_max, ..tpl };
            let p2 = (5 + next(20) as i64) * P10 / 10;
            let l2 = XLeg { dir: if next(2) == 0 { kpf_protocol::state::LONG } else { kpf_protocol::state::SHORT }, ..t.leg((1 + next(10) as i64) * SC, p2) };
            let f2 = (!plain && next(2) == 0).then(|| HoldingFee { fee: unit_fee(p2, (1 + next(5_000) as i64) * if next(2) == 0 { 1 } else { -1 }).unwrap(), from: 0 });
            r = take_adding(&r, if next(2) == 0 { SIDE_A } else { SIDE_B }, &l2, f2.as_ref(), i, 0).unwrap_or(r);
        }
        let e2 = (e as i128 * (50 + next(100) as i128) / 100) as i64;
        let t0 = f.from + next(400) as i64 * DAY / 2 + next(864) as i64;
        let ga = { if dir == kpf_protocol::state::LONG { worth(size, e2, SC) - worth(size, e, SC) } else { worth(size, e, SC) - worth(size, e2, SC) } } + f.a_gain(&l, t0);
        let h = blake2b(&[&[0u8; 32][..], &fee_leg_bytes(&XLeg { entry: e2, ..l }, Some(&f.paid_to(&l, t0).1))].concat());
        let Ok((_, gq)) = mark_test_fee(&r, q, &l, Some(&f), t0, 0, e2, ga, &h) else {
            back_n += 1;
            continue;
        };
        applied_n += 1;
        let loss = -gq;
        if loss <= 0 {
            continue;
        }
        let bound = bound_of(q, &l, Some(&f)).unwrap();
        if bound > 0 && f.paid_to(&l, t0).0 > bound {
            past_bound += 1;
        }
        let el = floor_out(&terms(), q, &l, Some(&f)).unwrap();
        let n = EitherNote { sid: r.sid, root: chain_fee(&[l], &[Some(f)]), side: q, payee: NONE, key: [7; 32], asked: loss };
        let c = apply_fees(&r, &n, &[l], &[Some(f)], NOTE_MIN).expect("the close's note applied");
        assert_eq!(c.paid, loss, "a mark paid {loss} where a close of the same leg is paid {} at once and a claim (the leg's floor {el})", c.paid);
        if loss <= el {
            within_n += 1;
            continue;
        }
        beyond_n += 1;
        assert!(c.claim.is_none() && c.reserve.called == 0);
        let others_plain = r.rows.iter().skip(1).all(|x| x.gross == 0) || plain;
        if others_plain && r.owed == 0 {
            level_n += 1;
            assert!(loss as i128 * r.floors() as i128 <= el as i128 * r.held as i128, "the mark paid {loss}, beyond the floor-level share of an immediate call ({el} x {} / {})", r.held, r.floors());
        }
    }
    println!("random books of fee legs to 200 days: {applied_n} applied ({within_n} within the leg's floor, {beyond_n} beyond it, {level_n} of them against the floor-level share; {past_bound} with the fee past its bound), {back_n} given back");
    assert!(applied_n > 1_000 && back_n > 100 && beyond_n > 100 && level_n > 50 && past_bound > 100);
}

// ---------------------------------------------------------------- Checked

/// Checked: decision 2 within the bound. The same book with R of 60 KAS at 25 days (12.5 KAS owed, below the bound of
/// 15): the mark of the fee alone is paid whole (2.5 free after it); on a twin, the close of the same leg fails the
/// payer's own-move test (12.5 x 500 / 100 = 62.5 against 22.5 + 25) and is paid its 12.5 at once all the same, from
/// the leg's floor, with no claim and no call. As corrected, R's loss (12.5) is within the leg's floor (20), and the
/// move asked of the other row is the price's alone (none).
#[test]
fn ir15_checked_within_the_bound_the_mark_and_the_close_agree() {
    let w = world();
    let t = CLOCK + 25 * DAY;
    let (p1, _q1, r1) = book(&w, -5_000, &w.b, &w.a, &w.d, 60 * KAS, 10 * SC);
    assert_eq!(owed_at(&p1.s, t).0, 25 * KAS / 2, "25 days owed: 12.5 KAS");
    let s = mark(&w, &p1, &r1.r, SIDE_A, 0, P10, t);
    let rr = s.r.clone().unwrap_or(r1.r.clone());
    let (_, ma, _, r1a) = applied(&w, &s, &rr);
    assert!(ma.whole, "{:?}", ma.why);
    assert_eq!((ma.moved, r1a.s.held - r1a.s.owed - r1a.s.floors()), (-25 * KAS / 2, 5 * KAS / 2));
    let (p2, _q2, r2) = book(&w, -5_000, &w.c, &w.d, &w.a, 60 * KAS, 10 * SC);
    let (a2, r2c) = closed(&w, &p2, &r2.r, P10, t);
    assert_eq!((a2.paid, a2.claim.is_none(), r2c.s.called), (25 * KAS / 2, true, 0), "the close: 12.5 at once from the leg's floor, no claim, no call");
}

/// Checked: a reserve paid the fee (50 bp a day, the long in the position pays) loses by the price less than the fee.
/// R of 100 KAS short 10 at 10 against A and 20 at 50 in a second market against D (1,000 KAS; floors 5 and 50, no
/// bound: R is paid), 45 free. At 20 days (10 KAS owed) and 10.9: A's gain 9 by the price less 10 of fee, so A takes
/// 0.1 KAS out; R's whole gain is 1, its gain by the price -9. The other rows' test is not asked (R's coins rise):
/// applied, R's held up 1, its basis by -9, its floors up 5 % of 9, its free coins 45.55, where the same price move
/// asked of the other row (9 x 1,000 / 100 = 90) would have given it back.
#[test]
fn ir15_checked_a_reserve_paid_more_fee_than_its_price_loss() {
    let w = world();
    let t = CLOCK + 20 * DAY;
    let x = 109 * P10 / 100;
    let (p1, _q1, r1) = book(&w, 5_000, &w.b, &w.a, &w.d, 100 * KAS, 20 * SC);
    assert_eq!((r1.r.s.floors(), r1.r.s.held), (55 * KAS, 100 * KAS), "no bound: R is paid the fee");
    assert_eq!(owed_at(&p1.s, t).0, 10 * KAS);
    let s = mark(&w, &p1, &r1.r, SIDE_A, PAY_MIN, x, t);
    assert_eq!(s.m.gain, -KAS, "A's gain: 9 by the price, less 10 of fee");
    let rr = s.r.clone().unwrap_or(r1.r.clone());
    let (_, ma, _, r1a) = applied(&w, &s, &rr);
    assert!(ma.whole, "{:?}", ma.why);
    assert_eq!((r1a.s.held - rr.s.held, r1a.s.basis - rr.s.basis), (KAS, -9 * KAS), "held by the whole gain, basis by the price's");
    assert_eq!(r1a.s.held - r1a.s.owed - r1a.s.floors(), 4_555 * KAS / 100, "free 45 + 1 - 0.45");
    // The same price move asked of the other row would not pass: the test is rightly not asked where R's coins rise.
    let row = p1.s.x.trace_without_at(&[x], 0, t)[0];
    let plain = mark_test(&rr.s, SIDE_B, &p1.s.x.legs[0], 0, x, row.gain + 10 * KAS, &blake2b(&[&[0u8; 32][..], &kpf_protocol::thin::leg_bytes(&XLeg { entry: x, ..p1.s.x.legs[0] })].concat()));
    assert!(plain.is_err_and(|y| y.contains("every other row")), "the same move without the fee: given back");
}

// ---------------------------------------------------------------- IR15-2: the loop's rule

/// A price moved against a long stater by the spread a stater is held to (E5), as the loop states its own (12 bp at the
/// world's tolerance of 50).
fn shaded_long(x: i64) -> i64 {
    (x as i128 * (10_000 - kpf_protocol::thin::spread_most(50) as i128) / 10_000) as i64
}

/// A in the position long `n` units at 10 against B behind R (300 KAS) with the fee `k` (below nothing R, short,
/// pays it), A's margin 20 KAS: the position.
fn fee_leg(w: &W, k: i64, n: i64) -> OLive<Either> {
    let r0 = open(w, &w.b, 300 * KAS);
    facing_fee(w, k, &r0, &w.b, 0, &w.a, 1, 20 * KAS, n, P10).0
}

/// IR15-2 and IR15-5: the loop's rule (`Either::settle_at`, which the job settle runs at its reading moved against
/// itself), each branch. 1 bp a day on 100 KAS, R paying (0.01 KAS a day; the leg's floor in R 5 and the bound 0.3,
/// 5.3):
///
/// - at 25 days and a reading of 10 (stated at 9.988): A's gain 0.13, nothing at risk (the old rule marked here,
///   taking 0.1 KAS out of A's margin); at this price the gain passes the floor at the tick of 542.001 days;
/// - the first tick of 537 days: the gain 5.25, five days of fee (0.05) from the floor: due, settle only (the least
///   0.5); a tick before, not due;
/// - a reading of 10.6 at 25 days: the gain 6.1228, past the floor: due at once;
/// - a reading of 9.5 at 300 days: A's gain -2.114, the fee netted in the loss: nothing at risk;
/// - 0.3 units (3 KAS; floor 0.159): at 10.6, the gain 0.183684 nears the floor and is below the least of 0.2: due, but
///   below the least (the loop takes no margin out; it says by when to close);
/// - 0.1 bp a day (the floor 5.03 reached at 5,150 days): due at 995 days, five before the 1,000 a statement counts
///   (a close after them is not paid the rest of the fee), a settle only of 0.875; 0.01 bp: the same day, its gain
///   below nothing, below the least;
/// - a fee A pays (R is paid it): not the job's.
#[test]
fn ir15_2_the_settle_is_due_where_something_is_at_risk() {
    let w = world();
    let p = fee_leg(&w, -100, 10 * SC);
    let l = p.s.x.legs[0];
    let f = p.s.x.fee_of(0).unwrap();
    assert_eq!((f.day(&l), floor_out(&terms(), SIDE_B, &l, Some(&f)).unwrap()), (KAS / 100, 53 * KAS / 10), "0.01 KAS a day; the floor 5.3");
    let x10 = shaded_long(P10);
    assert_eq!(x10, 9_988 * P10 / 10_000);
    let s = p.s.settle_at(x10, CLOCK + 25 * DAY).expect("the job's");
    assert_eq!((s.due, s.gain, s.floor, s.least), (SettleDue::No, 13 * KAS / 100, 53 * KAS / 10, 49_940_000), "25 days at a flat price: nothing at risk (the least: the tolerance of 99.88 KAS)");
    assert_eq!(s.passes_at, CLOCK + 542_001 * FEE_TICK, "the gain passes the floor at the tick of 542.001 days");
    assert_eq!(p.s.settle_at(x10, s.passes_at).unwrap().gain, 530_001_000, "there: 5.30001, past 5.3");
    assert_eq!(p.s.settle_at(x10, s.passes_at - FEE_TICK).unwrap().gain, 53 * KAS / 10, "a tick before: the floor, not past it");
    let due = p.s.settle_at(x10, CLOCK + 537 * DAY).unwrap();
    assert_eq!((due.due, due.gain), (SettleDue::Mark, 525 * KAS / 100), "537 days: five days of fee from the floor, a settle only");
    assert_eq!(p.s.settle_at(x10, CLOCK + 537 * DAY - FEE_TICK).unwrap().due, SettleDue::No, "a tick before: not due");
    let up = p.s.settle_at(shaded_long(106 * P10 / 100), CLOCK + 25 * DAY).unwrap();
    assert_eq!((up.due, up.gain, up.passes_at), (SettleDue::Mark, 612_280_000, CLOCK + 25 * DAY), "a price risen 6 %: past the floor at once");
    let down = p.s.settle_at(shaded_long(95 * P10 / 100), CLOCK + 300 * DAY).unwrap();
    assert_eq!((down.due, down.gain), (SettleDue::No, -211_400_000), "a price fallen 5 %: the fee netted in the loss, nothing owed to A");
    // A small leg: due, but below the least.
    let small = fee_leg(&w, -100, 3 * SC / 10);
    let sm = small.s.settle_at(shaded_long(106 * P10 / 100), CLOCK + 25 * DAY).unwrap();
    assert_eq!((sm.due, sm.gain, sm.floor, sm.least), (SettleDue::BelowLeast, 18_368_400, 15_900_000, SETTLE_LEAST), "3 KAS: the gain past the floor and below the least");
    // The 1,000 days a statement counts.
    let slow = fee_leg(&w, -10, 10 * SC);
    let sl = slow.s.settle_at(x10, CLOCK + 995 * DAY).unwrap();
    assert_eq!((sl.due, sl.gain, sl.capped_at, sl.passes_at), (SettleDue::Mark, 875 * KAS / 1_000, CLOCK + 1_000 * DAY, CLOCK + 1_000 * DAY), "0.1 bp a day: due five days before the 1,000");
    assert_eq!(slow.s.settle_at(x10, CLOCK + 995 * DAY - FEE_TICK).unwrap().due, SettleDue::No);
    let slower = fee_leg(&w, -1, 10 * SC);
    assert_eq!(slower.s.settle_at(x10, CLOCK + 995 * DAY).unwrap().due, SettleDue::BelowLeast, "0.01 bp: its gain below nothing at the reading moved against it");
    // A fee A pays: not the job's.
    assert!(fee_leg(&w, 100, 10 * SC).s.settle_at(x10, CLOCK + 600 * DAY).is_none());
}

/// IR15-2 and IR15-5: the loop's own rule run at the engine. 1 bp a day on 100 KAS, R paying (300 KAS, a second row of
/// 500 KAS against D); the price rising 0.02 % a day from 10 for 600 days, read each day and stated moved against A as
/// the loop states it. Each day the rule is read; where it is due A marks, settling only, and the mark is applied with
/// R. The gain is never past the leg's floor (a close would be paid it all at once every day), and the marks are three
/// where the rule of 25 days made 24.
#[test]
fn ir15_2_the_loop_rule_run_over_600_days() {
    let w = world();
    let (mut pos, _q, r) = book(&w, -100, &w.b, &w.a, &w.d, 300 * KAS, 10 * SC);
    let mut r = r.r;
    let mut marks = vec![];
    let mut nearest = i64::MAX;
    for d in 1..=600 {
        let t0 = CLOCK + d * DAY;
        let x = shaded_long((P10 as i128 * (10_000 + 2 * d as i128) / 10_000) as i64);
        let s = pos.s.settle_at(x, t0).expect("the job's");
        assert!(s.gain <= s.floor, "day {d}: the gain {} past the floor {}", s.gain, s.floor);
        nearest = nearest.min(s.floor - s.gain);
        match s.due {
            SettleDue::No => continue,
            SettleDue::BelowLeast => panic!("day {d}: below the least on 100 KAS"),
            SettleDue::Mark => {}
        }
        let m = mark(&w, &pos, &r, SIDE_A, 0, x, t0);
        assert_eq!(m.m.gain, s.gain, "day {d}: the mark settles the gain the rule read");
        let rr = m.r.clone().unwrap_or(r.clone());
        let (_, ma, p, ra) = applied(&w, &m, &rr);
        assert!(ma.whole, "day {d}: {:?}", ma.why);
        assert_eq!(ma.moved, -s.gain, "day {d}: R pays the gain, the fee among it");
        assert_eq!(p.s.x.fee_of(0).unwrap().from, CLOCK + d * DAY, "day {d}: the clock moved to the mark");
        floors_kept(&ra.s);
        marks.push((d, s.gain));
        pos = p;
        r = ra;
    }
    println!("the loop's rule over 600 days at 1 bp and +0.02 % a day: marks {marks:?} (24 at the rule of 25 days); the gain at the least {} KAS below the floor", nearest as f64 / KAS as f64);
    assert_eq!(marks.len(), 3);
}

// ---------------------------------------------------------------- IR15-5: the stack, pinned

/// The deepest stack `KpfBiApplyWithdrawBehind` asks (of the engine's 244; the project's budget 230), pinned: 182 at step
/// 2 (review IR15, Checked 8), 183 after the corrections of review IR15, and 185 since step 3 (both sides behind: the
/// cell read, the companion held at its input; docs/DESIGN-MARK-LIVE.md, "As built, step 3: both sides behind"), 193
/// since the statement layout, build L (the kind, the give-back's time, the cut in the row and a side behind's fee:
/// docs/DESIGN-LAYOUT-W3.md), on these paths of one side behind as on the paths of both (`auditM3_both_behind.rs`); 61
/// since the library compiled for size (docs/SIZE-V23.md: no copy of an argument kept for the end).
const APPLY_STACK: usize = 59;

/// IR15-5: the apply's deepest stack, on its deepest paths: a fee mark beyond the leg's floor applied (the other row's
/// loop and the move of IR15-1), the same given back by the test, a fee mark within the floor applied, a mark of a leg
/// with no fee applied, and a give-back after the grid step (`back`).
#[test]
fn ir15_5_the_apply_stack_is_pinned() {
    let w = world();
    let t = CLOCK + 100 * DAY;
    for held in [LEAST_100_DAYS, LEAST_100_DAYS - 1] {
        let (p, _q, r) = book(&w, -5_000, &w.b, &w.a, &w.d, held, 10 * SC);
        let s = mark(&w, &p, &r.r, SIDE_A, 0, P10, t);
        let rr = s.r.clone().unwrap_or(r.r.clone());
        applied(&w, &s, &rr);
    }
    let (p, _q, r) = book(&w, -5_000, &w.c, &w.a, &w.d, 60 * KAS, 10 * SC);
    let s = mark(&w, &p, &r.r, SIDE_A, 0, P10, CLOCK + 25 * DAY);
    applied(&w, &s, &s.r.clone().unwrap_or(r.r.clone()));
    let r0 = open(&w, &w.b, 100 * KAS);
    let (p, r) = facing(&w, &r0, &w.b, 0, &w.a, 1, 20 * KAS, 10 * SC, P10);
    let s = mark(&w, &p, &r.r, SIDE_A, 0, 12 * P10 / 10, T0);
    applied(&w, &s, &s.r.clone().unwrap_or(r.r.clone()));
    let s = mark(&w, &p, &r.r, SIDE_A, 0, 12 * P10 / 10, T0);
    let f = coin(&w.d, w.k());
    let sg = ok("a give-back after the grid step", &eb::give_back_mark(&w.lib, &s.st, &s.on, &s.tk, &w.script("KpfBiGiveBackBehind"), xk(&w.d), w.payer(&w.d, &f)).expect("a give-back"), &w.keys);
    w.stack_of("KpfBiApplyWithdrawBehind", &sg);
    let most = w.most.borrow()["KpfBiApplyWithdrawBehind"];
    println!("KpfBiApplyWithdrawBehind: the deepest stack {most} of 244 (the budget {BUDGET})");
    assert_eq!(most, APPLY_STACK, "the apply's deepest stack as pinned");
}
