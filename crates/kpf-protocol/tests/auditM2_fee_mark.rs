//! Marks on the live forms, step 2, fee legs (docs/DESIGN-MARK-LIVE.md 3.8, "As built, step 2: fee legs"), at the
//! engine: a mark (kind 2) of a leg with a holding fee on the 249-byte form, one side in the position and the other
//! behind its reserve, one leg. The row's gain holds the fee to the mark's time and its second chain moves the leg's
//! clock; `KpfBiApplyWithdrawBehind` splits the move into the price's part (the reserve's basis, its row's entries, its
//! floors) and the fee's part (coins alone), the fee's bound of thirty days kept.
//!
//! - `each_fee_direction_applied`: the reserve paying the fee or paid it, the side in the position or the side behind
//!   stating, each applied: the reserve's held by the whole gain, its basis by the price's part, its floors by the
//!   leg's new entry with the bound kept, its equity moved by the fee alone; the position's leg at its new entry and
//!   clock.
//! - `fee_marks_telescope_within_a_sompi_a_mark`, `futures_marks_telescope_to_the_sompi`: several marks then a close
//!   against a close alone of the same position.
//! - `every_line_a_sompi_off_is_refused`: the apply's outputs and the states it writes, each a sompi off; the fee in
//!   the basis; the clock not moved; a row that leaves the fee out given back.
//! - `a_lied_fee_mark_is_answered_wrong`: a lied price answered WRONG with the committee's citation, a row that leaves
//!   the fee out answered WRONG by `KpfBiAnswerRowHoldingFee`, a right end RIGHT.
//! - `the_free_coin_test_counts_the_fee`: the reserve's free coins after the mark with the fee counted, exactly and a
//!   sompi short; the test of the other rows asks the price's move, not the fee.
//! - `marks_every_25_days_never_pass_the_thirty_days_held`: marks by hand every 25 days on a fee of 1 bp a day (the
//!   loop's own rule, as corrected after review IR15, is run in `auditIR15_fee_mark.rs`).
//! - `the_floor_is_never_touched_at_random_with_fees`: the model's test on random books of fee legs.
//! - `sizes_and_stacks`: the three scripts' bytes and the deepest stack each asked (of 244; the budget is 230).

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

// ---------------------------------------------------------------- each direction

/// A long 10 at 10 in the position, B short behind R; the fee 50 bp a day (k 5,000), its clock at 500; marked at
/// `CLOCK` and ten days, so 5 KAS of fee is owed (half a KAS a day; R's bound when it pays, thirty days, 15 KAS).
///
/// 1. R pays the fee (k -5,000: the short pays), A marks at 12: A's gain 20 by the price and 5 by the fee; R pays 25,
///    its basis by 20 alone, its floors to 5 % of 120 and the bound, 21; its equity less 5.
/// 2. R pays the fee, B marks at 7: B's gain 30 by the price less 5 of fee; A's margin pays 25 into R, R's basis by 30.
/// 3. R is paid the fee (k 5,000: the long pays), B marks at 9: B's gain 10 and 5; 15 into R, its basis by 10.
/// 4. R is paid the fee, A marks at 12 taking out 3 KAS: A's gain 20 less 5; R pays 15, its basis by 20.
///
/// In each the position's leg starts again at the price with its clock ten days on, the bound stays in R's basis and
/// floors, and R's equity (held less basis) moves by the fee alone.
#[test]
fn each_fee_direction_applied() {
    let w = world();
    let n = 10 * SC;
    let t = CLOCK + 10 * DAY;
    assert_eq!(t % 100, 0, "a time of the grid");
    let day = HoldingFee { fee: 5_000_000, from: CLOCK }.day(&w.tpl().leg(n, P10));
    assert_eq!(day, KAS / 2, "half a KAS a day: 50 bp of 100 KAS");
    // (k, the stater, the price, the amount, A's gain by the price, by the fee, R's floors' bound)
    let cases: [(i64, i64, i64, i64, i64, i64, i64); 4] = [
        (-5_000, SIDE_A, 12 * P10 / 10, 0, 20 * KAS, 5 * KAS, 15 * KAS),
        (-5_000, SIDE_B, 7 * P10 / 10, 0, -30 * KAS, 5 * KAS, 15 * KAS),
        (5_000, SIDE_B, 9 * P10 / 10, 0, -10 * KAS, -5 * KAS, 0),
        (5_000, SIDE_A, 12 * P10 / 10, 3 * KAS, 20 * KAS, -5 * KAS, 0),
    ];
    for (k, stater, x, amount, ga_price, ga_fee, bound) in cases {
        let r0 = open(&w, &w.b, 200 * KAS);
        let (pos, r) = facing_fee(&w, k, &r0, &w.b, 0, &w.a, 1, 50 * KAS, n, P10);
        assert!(pos.s.markable(), "a fee leg is marked in step 2");
        let f = pos.s.x.fee_of(0).expect("a fee leg");
        assert_eq!(f.from, CLOCK);
        assert_eq!((r.r.s.basis, r.r.s.floors()), (-100 * KAS + bound, 5 * KAS + bound), "R short at 10: its basis the entry less, with the bound where it pays; its floors 5 % and the bound");
        let s = mark(&w, &pos, &r.r, stater, amount, x, t);
        assert_eq!(s.m.gain, ga_price + ga_fee, "A's gain: the price's and the fee's (k {k})");
        assert_eq!(s.tk.rows[0].gain, ga_price + ga_fee);
        let rr = s.r.clone().unwrap_or(r.r.clone());
        let before = rr.s;
        let (_, ma, pos2, r2) = applied(&w, &s, &rr);
        assert!(ma.whole, "applied (k {k}, side {stater}): {:?}", ma.why);
        // The position: the leg at its new entry, its clock ten days on, A's margin by its gain less the amount.
        let f2 = pos2.s.x.fee_of(0).expect("still a fee leg");
        assert_eq!((pos2.s.x.legs[0].entry, f2.fee, f2.from), (x, f.fee, CLOCK + 10 * DAY), "the leg from the price, its clock moved by the ten days counted");
        assert_eq!(pos2.s.x.a_margin, 50 * KAS + ga_price + ga_fee - amount);
        // R: held by its whole gain, basis by the price's part alone, floors to the new entry with the bound kept.
        let (gq, gp) = (-(ga_price + ga_fee), -ga_price);
        assert_eq!(ma.moved, gq);
        assert_eq!((r2.s.held, r2.s.basis), (before.held + gq, before.basis + gp), "R's held by the whole gain, its basis by the price's (k {k})");
        assert_eq!(r2.s.floors(), rate_up(worth(n, x, SC), 500) + bound, "R's floors: 5 % of the new entry and the bound, kept");
        assert_eq!(r2.s.rows[0].entered, worth(n, x, SC), "R's row's entries at the new entry");
        assert_eq!((r2.s.held - r2.s.basis) - (before.held - before.basis), -ga_fee, "R's equity moves by the fee alone");
        floors_kept(&r2.s);
    }
}

// ---------------------------------------------------------------- telescoping

/// Several marks then a close against a close alone, a fee leg R pays at an awkward fee (k -137 at 10.0123 KAS a unit:
/// 1.37168 KAS a day, so each statement rounds its fee up): A long 10 at 10.0123 against B short behind R, two
/// positions alike (R1, R2 of 300 KAS each, clocks at 500). On R1, A marks at 10.5123 and 11.2123 (settling), at 10.9123
/// (taking out 0.1 KAS: it lost), and closes at 12.0123; on R2, A closes alone at 12.0123 at the same time. The price's
/// part telescopes to the sompi; the fee within a sompi a mark, never less (each statement rounds it up), and the
/// clocks' whole ticks sum to the close alone's.
#[test]
fn fee_marks_telescope_within_a_sompi_a_mark() {
    let w = world();
    let n = 10 * SC;
    let e = 1_001_230_000;
    let r1 = open(&w, &w.b, 300 * KAS);
    let r2 = open(&w, &w.c, 300 * KAS);
    let (p1, r1) = facing_fee(&w, -137, &r1, &w.b, 0, &w.a, 1, 40 * KAS, n, e);
    let (p2, r2) = facing_fee(&w, -137, &r2, &w.c, 0, &w.d, 1, 40 * KAS, n, e);
    let f = p1.s.x.fee_of(0).unwrap();
    assert_eq!(f.day(&p1.s.x.legs[0]) % 1_000, 680, "a day's fee rounds at each statement");
    let times = [CLOCK + 3 * DAY + 400 * 864 + 100, CLOCK + 9 * DAY + 77 * 864 + 300, CLOCK + 17 * DAY + 600, CLOCK + 26 * DAY + 900];
    let times: Vec<i64> = times.iter().map(|t| (t + 99) / 100 * 100).collect();
    let marks = [(10_512_300_000i64 / 10, 0i64), (11_212_300_000 / 10, 0), (10_912_300_000 / 10, PAY_MIN)];
    let start = r1.r.s;
    let (mut pos, mut r) = (p1.clone(), r1.r.clone());
    let mut fees_paid = 0i64;
    for (i, (x, amount)) in marks.iter().enumerate() {
        let owed = owed_at(&pos.s, times[i]).0;
        fees_paid += owed;
        let s = mark(&w, &pos, &r, SIDE_A, *amount, *x, times[i]);
        let rr = s.r.clone().unwrap_or(r.clone());
        let (_, ma, p, ra) = applied(&w, &s, &rr);
        assert!(ma.whole, "mark {i}: {:?}", ma.why);
        floors_kept(&ra.s);
        pos = p;
        r = ra;
    }
    let tc = times[3];
    let xc = 12_012_300_000 / 10;
    let owed_last = owed_at(&pos.s, tc).0;
    fees_paid += owed_last;
    let (a1, end1) = closed(&w, &pos, &r, xc, tc);
    let (a2, end2) = closed(&w, &p2, &r2.r, xc, tc);
    // R1's coins out, all told, against R2's: what the notes brought in aside.
    let out1 = start.held - end1.s.held + a1.came;
    let out2 = r2.r.s.held - end2.s.held + a2.came;
    let alone = owed_at(&p2.s, tc).0;
    let price = worth(n, xc, SC) - worth(n, e, SC);
    assert_eq!(out2, price + alone, "the close alone pays the price's move and the fee to its time");
    assert_eq!(out1 - out2, fees_paid - alone, "the difference is the fee's rounding alone: the price telescopes to the sompi");
    assert!((0..=3).contains(&(fees_paid - alone)), "three marks cost the fee's payer at most three sompi, never less: {} sompi", fees_paid - alone);
    println!("fee legs: three marks and a close paid {} sompi of fee more than a close alone ({} against {})", fees_paid - alone, fees_paid, alone);
    // The clocks: the last moved by every whole tick, so the close alone and the last close count the same ticks.
    let total_ticks = (tc - CLOCK) / FEE_TICK;
    assert_eq!(pos.s.x.fee_of(0).unwrap().from + FEE_TICK * pos.s.x.fee_of(0).unwrap().ticks(tc), CLOCK + FEE_TICK * total_ticks, "the ticks telescope");
    // Both reserves empty, their floors and basis as a close alone leaves them, high by a sompi a mark at the most.
    for (rs, k) in [(&end1.s, 3), (&end2.s, 0)] {
        assert!(rs.rows.iter().all(|x| x.gross == 0), "R's rows empty");
        assert!((0..=2 * k + 2).contains(&rs.floors()), "R's floors high by a sompi a mark at the most: {}", rs.floors());
        assert!((-(k + 1)..=k + 1).contains(&rs.basis), "R's basis within a sompi a mark: {}", rs.basis);
    }
}

/// Futures legs telescope to the sompi: three marks then a close against a close alone, of a leg with no fee at an
/// entry and prices of awkward sompi (10.0123, then 10.7777, 11.3331 and 10.9999, closed at 12.3457).
#[test]
fn futures_marks_telescope_to_the_sompi() {
    let w = world();
    let n = 7 * SC + 33_333_333;
    let e = 1_001_230_000;
    let r1 = open(&w, &w.b, 300 * KAS);
    let r2 = open(&w, &w.c, 300 * KAS);
    let (p1, r1) = facing(&w, &r1, &w.b, 0, &w.a, 1, 40 * KAS, n, e);
    let (p2, r2) = facing(&w, &r2, &w.c, 0, &w.d, 1, 40 * KAS, n, e);
    let start = r1.r.s;
    let (mut pos, mut r) = (p1, r1.r);
    for (i, (x, amount)) in [(1_077_770_000i64, 0i64), (1_133_310_000, 0), (1_099_990_000, PAY_MIN)].iter().enumerate() {
        let t = T0 + 2_700 * i as i64;
        let s = mark(&w, &pos, &r, SIDE_A, *amount, *x, t);
        let rr = s.r.clone().unwrap_or(r.clone());
        let (_, ma, p, ra) = applied(&w, &s, &rr);
        assert!(ma.whole, "mark {i}: {:?}", ma.why);
        pos = p;
        r = ra;
    }
    let tc = T0 + 2_700 * 3;
    let xc = 1_234_570_000;
    let (a1, end1) = closed(&w, &pos, &r, xc, tc);
    let (a2, end2) = closed(&w, &p2, &r2.r, xc, tc);
    assert_eq!(start.held - end1.s.held + a1.came, r2.r.s.held - end2.s.held + a2.came, "three marks and a close pay what the close alone pays, to the sompi");
}

// ---------------------------------------------------------------- the apply's lines

/// Every line of the apply of a fee mark a sompi off is refused: the position's, the reserve's and the stater's
/// outputs a sompi less; R's held, basis, floors and row's entries a sompi off; R's basis moved by the whole gain (the
/// fee in the basis); its floors without the fee's bound. A row whose chain leaves the clock where it was, and a row
/// whose gain leaves the fee out, are each given back by the apply, and the whole path of each, forged, refused.
#[test]
fn every_line_a_sompi_off_is_refused() {
    let w = world();
    let n = 10 * SC;
    let t = CLOCK + 10 * DAY;
    let r0 = open(&w, &w.b, 200 * KAS);
    let (pos, r) = facing_fee(&w, -5_000, &r0, &w.b, 0, &w.a, 1, 50 * KAS, n, P10);
    let s = mark(&w, &pos, &r.r, SIDE_A, 0, 12 * P10 / 10, t);
    let r = s.r.clone().unwrap_or(r.r);
    let script = w.script("KpfBiApplyWithdrawBehind");
    let f = coin(&w.f, w.k());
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
    }
    // The fee in the basis (the basis moved by the whole gain, the fee's 5 KAS with it): refused.
    let fee = owed_at(&pos.s, t).0;
    assert_eq!(fee, 5 * KAS);
    forge(MarkApplied { reserve: Reserve { basis: ma.reserve.basis - fee, ..ma.reserve }, ..ma.clone() }, "R's basis moved by the fee too");
    // The bound taken off the floors: refused.
    forge(MarkApplied { reserve: ma.reserve.with_floors(ma.reserve.floors() - 15 * KAS), ..ma.clone() }, "R's floors without the fee's bound");
    // Two rows out of step with the leg, each stated (undisputed, such a row would stand): its chain with the clock as
    // it was, and its gain without the fee. The apply gives each back; the whole path of each, forged, is refused.
    let right = pos.s.x.trace_without_at(&[12 * P10 / 10], 0, t)[0];
    let mut stale = right;
    stale.h = root_of_fee(&XLeg { entry: 12 * P10 / 10, ..pos.s.x.legs[0] }, &pos.s.x.fee_of(0).unwrap());
    let mut feeless = right;
    feeless.gain -= fee;
    for (row, what) in [(stale, "the clock not moved"), (feeless, "the fee left out")] {
        let show = pos.s.mark_shows(SIDE_A, 12 * P10 / 10, t, pos.value as i64).is_some();
        let (_, s2) = forged_rows(&w, &pos, &r, SIDE_A, 0, vec![row], t, show);
        let ma2 = mark_applied(&s2.on, &s2.tk, &s2.st.s, &r.s).expect("the model");
        assert!(!ma2.whole && ma2.why.is_some_and(|y| y.contains("its fee")), "{what}: given back: {:?}", ma2.why);
        let f = coin(&w.f, w.k());
        let (b, back) = eb::apply_mark_behind(&w.lib, &s2.st, &s2.on, &s2.tk, &r, &script, w.payer(&w.f, &f)).expect("an apply");
        assert!(!back.whole);
        ok(&format!("{what}: given back"), &b, &w.keys);
        let whole = MarkApplied { whole: true, why: None, position: s2.m.next.clone(), value: s2.st.s.outs.list()[0].value, reserve: ma.reserve, row: 0, moved: ma.moved, to_stater: s2.st.s.bond };
        let f = coin(&w.f, w.k());
        refused(&format!("{what}: the whole path"), &eb::apply_mark_behind_as(&w.lib, &s2.st, &s2.on, &s2.tk, &r, &script, &whole, w.payer(&w.f, &f)).expect("built"), &w.keys);
    }
}

/// The chain of one leg `l` with the fee `f` as it stands.
fn root_of_fee(l: &XLeg, f: &HoldingFee) -> [u8; 32] {
    blake2b(&[&[0u8; 32][..], &fee_leg_bytes(l, Some(f))].concat())
}

// ---------------------------------------------------------------- disputes

/// At `T0` (the committee's time), a fee leg R pays (k -5,000) with six ticks of fee owed from its clock at 500. A
/// right mark's end (point 0) is answered RIGHT by `KpfBiAnswerWithdrawBehind`; a mark at a lied price (13 where the
/// committee's is 10) answered WRONG with the citation by `KpfBiAnswerPriceHoldingFeeBehind`; a mark whose row leaves
/// the fee out answered WRONG at its row (point 1) by `KpfBiAnswerRowHoldingFee`: each the position again, the
/// disputer's bond back.
#[test]
fn a_lied_fee_mark_is_answered_wrong() {
    let w = world();
    let n = 10 * SC;
    let r0 = open(&w, &w.b, 300 * KAS);
    let (pos, r) = facing_fee(&w, -5_000, &r0, &w.b, 0, &w.a, 1, 10 * KAS, n, P10);
    let (owed, next) = owed_at(&pos.s, T0);
    assert_eq!((owed, next.from), (KAS / 2 * 6 / 1_000, CLOCK + 6 * FEE_TICK), "six ticks of half a KAS a day");
    // A right mark at 12, its end disputed and answered RIGHT.
    let s = mark(&w, &pos, &r.r, SIDE_A, 0, 12 * P10 / 10, T0);
    let q = disputed(&w, &s, &w.c, 0);
    let f = coin(&w.d, w.k());
    let (b, right) = eb::answer_withdraw_behind(&w.lib, &q, &s.on, &s.tk, &w.script("KpfBiAnswerWithdrawBehind"), xk(&w.d), w.payer(&w.d, &f), None).expect("an answer");
    assert!(right, "the end of a right fee mark is RIGHT");
    let sg = ok("the end answered", &b, &w.keys);
    w.stack_of("KpfBiAnswerWithdrawBehind", &sg);
    // A lie at 13: its price answered WRONG with the citation of 10.
    let lie = 13 * P10 / 10;
    let s = mark(&w, &pos, &r.r, SIDE_A, pos.s.mark_max(SIDE_A, lie, T0), lie, T0);
    let q = disputed(&w, &s, &w.b, 2);
    let cited = w.cited(P10);
    let f = coin(&w.c, w.k());
    assert_eq!(eb::price_twin_of(&s.on, 0), "KpfBiAnswerPriceHoldingFeeBehind");
    let (b, right) = eb::answer_price_behind(&w.lib, &q, &s.on, &s.tk, &w.script(eb::price_twin_of(&s.on, 0)), (&w.script("KpfPriceCite"), &cited), xk(&w.c), w.payer(&w.c, &f), None).expect("an answer");
    assert!(!right, "a price 30 % in the stater's favour is WRONG");
    let sg = ok("the lie answered", &b, &w.keys);
    assert_eq!(sg.tx.outputs[0].script_public_key, hash_spk(&w.lib, &s.on.hash()), "the position again, as the statement bound it");
    assert!(paid_to(&sg, &xk(&w.b)) >= s.st.s.bond, "the disputer's bond back");
    // A row that leaves the fee out: its row answered WRONG.
    let mut row = pos.s.x.trace_without_at(&[12 * P10 / 10], 0, T0)[0];
    row.gain -= owed;
    let show = pos.s.mark_shows(SIDE_A, 12 * P10 / 10, T0, pos.value as i64).is_some();
    let (b, s) = forged_rows(&w, &pos, &r.r, SIDE_A, 0, vec![row], T0, show);
    ok("a mark whose row leaves the fee out, stated", &b, &w.keys);
    let q = disputed(&w, &s, &w.b, 1);
    let f = coin(&w.c, w.k());
    let (b, right) = eb::answer_row_fee_behind(&w.lib, &q, &s.on, &s.tk, 1, &w.script("KpfBiAnswerRowHoldingFee"), xk(&w.c), w.payer(&w.c, &f), None).expect("an answer");
    assert!(!right, "a row without its fee is WRONG");
    let sg = ok("the row answered", &b, &w.keys);
    assert_eq!(sg.tx.outputs[0].script_public_key, hash_spk(&w.lib, &s.on.hash()), "the position again");
}

// ---------------------------------------------------------------- the reserve's free coins

/// The reserve's free coins after the mark count the fee. A long 10 at 10 in the position, R short behind, R pays the
/// fee (k -5,000), ten days owed (5 KAS); A marks at 12: R pays 25 and its floors rise to 21. R holding exactly what
/// it owes, its floors after and the 25 is applied; a sompi less is given back ("a mark never takes a floor"), and its
/// whole path forged is refused.
///
/// The test of the other rows asks the price's move alone: R (C's, 32 KAS) short 10 at 10 against A with the fee, long
/// 10 at 10 in another market against D, its floors 25 (5 and the bound of 15, and 5), 7 free. A's mark of the fee alone
/// (the price as it entered: R pays 5 KAS, all fee) is applied, leaving 2 free; the same 5 KAS as a price's move (at
/// 10.5, a leg with no fee) is given back: the other row's same move asks 4.95 of the 1.75 it would leave free.
#[test]
fn the_free_coin_test_counts_the_fee() {
    let w = world();
    let n = 10 * SC;
    let t = CLOCK + 10 * DAY;
    let x = 12 * P10 / 10;
    // The least R holds: floors after 21 (5 % of 120 and the bound of 15), and the 25 it pays.
    let probe = open(&w, &w.b, 300 * KAS);
    let (pp, pr) = facing_fee(&w, -5_000, &probe, &w.b, 0, &w.a, 1, 50 * KAS, n, P10);
    let need = rate_up(worth(n, x, SC), 500) + 15 * KAS + 25 * KAS;
    assert_eq!(need, 46 * KAS);
    let row = pp.s.x.trace_without_at(&[x], 0, t)[0];
    let tight = Reserve { held: need, ..pr.r.s };
    assert!(mark_test_fee(&tight, SIDE_B, &pp.s.x.legs[0], pp.s.x.fee_of(0).as_ref(), t, 0, x, row.gain, &row.h).is_ok(), "exactly enough: paid");
    let short = Reserve { held: need - 1, ..pr.r.s };
    let why = mark_test_fee(&short, SIDE_B, &pp.s.x.legs[0], pp.s.x.fee_of(0).as_ref(), t, 0, x, row.gain, &row.h).expect_err("a sompi short");
    assert!(why.contains("never takes a floor"), "{why}");
    // At the engine: R of 46 KAS applied; R of 46 KAS less a sompi given back.
    for (held, whole) in [(need, true), (need - 1, false)] {
        let r0 = open(&w, &w.b, held);
        let (pos, r) = facing_fee(&w, -5_000, &r0, &w.b, 0, &w.a, 1, 50 * KAS, n, P10);
        let s = mark(&w, &pos, &r.r, SIDE_A, 0, x, t);
        let rr = s.r.clone().unwrap_or(r.r.clone());
        let (_, ma, _, r2) = applied(&w, &s, &rr);
        assert_eq!(ma.whole, whole, "R of {held}: {:?}", ma.why);
        if whole {
            assert_eq!(r2.s.held - r2.s.owed, r2.s.floors(), "R left holding exactly its floors");
        } else {
            assert_eq!(r2.s, rr.s, "R written again as it was");
            // Its whole path, forged with a richer R's arithmetic: refused.
            let (after, gq) = mark_test_fee(&Reserve { held: rr.s.held + KAS, ..rr.s }, SIDE_B, &s.on.x.legs[0], s.on.x.fee_of(0).as_ref(), t, 0, x, s.tk.rows[0].gain, &s.tk.rows[0].h).expect("a richer R pays");
            let forged = MarkApplied { whole: true, why: None, position: s.m.next.clone(), value: s.st.s.outs.list()[0].value, reserve: Reserve { held: after.held - KAS, ..after }, row: 0, moved: gq, to_stater: s.st.s.bond };
            let f = coin(&w.f, w.k());
            refused("the whole path a sompi short", &eb::apply_mark_behind_as(&w.lib, &s.st, &s.on, &s.tk, &rr, &w.script("KpfBiApplyWithdrawBehind"), &forged, w.payer(&w.f, &f)).expect("built"), &w.keys);
        }
    }
    // The other rows: R (C's) short market 1 against A with the fee, long market 2 against D, no fee.
    let m2 = CMarket::testnet(w.cid.as_bytes(), [0xc1; 32]);
    let r0 = open(&w, &w.c, 32 * KAS);
    let (p1, r) = facing_fee(&w, -5_000, &r0, &w.c, 0, &w.a, 1, 50 * KAS, n, P10);
    let (_p2, r) = {
        let tpl = BilateralTerms { market: m2.id(), price_max: m2.p.price_max, ..w.tpl() };
        let fb = known(tpl.bytes());
        let mine = place(&w, &order(fb, &w.d, None, 2, n, P10, 30 * KAS), 6_000);
        let theirs = place(&w, &order(fb, &w.c, Some(&r), 1, n, P10, 0), 6_000);
        let t1 = w.scripts.iter().find(|s| s.s == "KpfResTakeLeg").cloned().unwrap();
        let behind = Behind { reserve: &r.r, seed: r.seed, row: 1, take: &t1 };
        let f = coin(&w.f, w.k());
        let (bt, mb) = eb::match_behind(&w.lib, &tpl, &theirs, &mine, Some(&behind), None, &w.script("KpfOrderMatchBehind"), n, P10, w.payer(&w.f, &f)).expect("a match");
        let sg = ok("a match", &bt, &w.keys);
        let after = mb.a.expect("R took the leg");
        (find(&w, &sg, &mb.m.position.hash(), mb.m.position.clone(), 6_000), Opened { r: find(&w, &sg, &after.hash(), after, 6_000), seed: r.seed })
    };
    assert_eq!((r.r.s.rows[0].net, r.r.s.rows[1].net), (-n, n), "R short market 1, long market 2");
    // Its floors: 5 + 15 (the bound) + 5; it holds 32: 7 free.
    assert_eq!((r.r.s.floors(), r.r.s.held), (25 * KAS, 32 * KAS));
    let l = p1.s.x.legs[0];
    let fee_only = p1.s.x.trace_without_at(&[P10], 0, t)[0];
    assert_eq!(fee_only.gain, 5 * KAS, "A's gain at its entry: the fee alone");
    let (after, gq) = mark_test_fee(&r.r.s, SIDE_B, &l, p1.s.x.fee_of(0).as_ref(), t, 0, P10, fee_only.gain, &fee_only.h).expect("the fee alone is paid from free coins: no move of the other row");
    assert_eq!(gq, -5 * KAS);
    floors_kept(&after);
    assert_eq!(after.held - after.owed - after.floors(), 2 * KAS, "2 KAS free after the fee");
    // The same 5 KAS as the price's move (10.5, of the leg with no fee): given back, for the other row's same move.
    let plain = l;
    let price_row_gain = worth(n, 105 * P10 / 100, SC) - worth(n, P10, SC);
    let h = blake2b(&[&[0u8; 32][..], &kpf_protocol::thin::leg_bytes(&XLeg { entry: 105 * P10 / 100, ..plain })].concat());
    let why = mark_test(&r.r.s, SIDE_B, &plain, 0, 105 * P10 / 100, price_row_gain, &h).expect_err("the price's move of 5 asks the other row's");
    assert!(why.contains("every other row"), "{why}");
    // At the engine: A's mark of the fee alone, applied with R.
    let s = mark(&w, &p1, &r.r, SIDE_A, 0, P10, t);
    let rr = s.r.clone().unwrap_or(r.r.clone());
    let (_, ma, _, r2) = applied(&w, &s, &rr);
    assert!(ma.whole, "the fee alone: {:?}", ma.why);
    assert_eq!((r2.s.held, r2.s.basis), (rr.s.held - 5 * KAS, rr.s.basis), "the fee from R's coins; its basis as it was");
}

// ---------------------------------------------------------------- the loop's settle

/// Marks every 25 days (3.8), by hand: 1 bp a day on 100 KAS (k -100, R pays: 0.01 KAS a day, its bound of thirty days
/// 0.3 KAS). A marks every 25 days at the price as it entered: each mark owes 0.25 KAS of fee, below the 0.3 the reserve
/// holds for it, and below the least a settle-only mark takes (0.5 KAS), so A takes it out (a mark that takes something
/// out has no least). The loop no longer settles so (review IR15-2: it marks where something is at risk, settling only;
/// `auditIR15_fee_mark.rs`); the engine's arithmetic of marks every 25 days is as it was. After three marks and a close at 90 days R has paid 0.9
/// KAS of fee, what a close alone at 90 days owes; the bound stays 0.3 in R's floors and basis throughout, and the fee
/// owed never passes it. Without the settles the close at 90 days would owe three times the bound.
#[test]
fn marks_every_25_days_never_pass_the_thirty_days_held() {
    let w = world();
    let n = 10 * SC;
    let r0 = open(&w, &w.b, 100 * KAS);
    let (pos0, r) = facing_fee(&w, -100, &r0, &w.b, 0, &w.a, 1, 20 * KAS, n, P10);
    let f = pos0.s.x.fee_of(0).unwrap();
    let day = f.day(&pos0.s.x.legs[0]);
    assert_eq!(day, KAS / 100, "1 bp a day of 100 KAS");
    let bound = day * FEE_HELD_DAYS;
    assert_eq!((r.r.s.floors(), r.r.s.basis), (5 * KAS + bound, -100 * KAS + bound), "the bound, 0.3 KAS, in R's floors and basis");
    let (mut pos, mut r) = (pos0.clone(), r.r);
    let mut paid = 0;
    for m in 1..=3 {
        let t = CLOCK + 25 * DAY * m;
        let (owed, _) = owed_at(&pos.s, t);
        assert_eq!(owed, 25 * day, "mark {m}: 25 days owed");
        assert!(owed < bound, "mark {m}: within the thirty days R holds");
        // The settle-only least would refuse it: A takes the gain out.
        let row = pos.s.x.trace_without_at(&[P10], 0, t)[0];
        assert!(row.gain < rate_up(row.wa, 50).max(SETTLE_LEAST), "below the least a settle-only mark takes");
        assert!(pos.s.marked_by(SIDE_A, 0, P10, t, pos.value as i64, Some(&r.s)).is_err(), "a settle only of 0.25 KAS is refused");
        let s = mark(&w, &pos, &r, SIDE_A, owed, P10, t);
        let rr = s.r.clone().unwrap_or(r.clone());
        let (sg, ma, p, ra) = applied(&w, &s, &rr);
        assert!(ma.whole, "mark {m}: {:?}", ma.why);
        assert_eq!(paid_to(&sg, &xk(&w.a)), owed + s.st.s.bond, "A takes its fee out with its bond");
        assert_eq!((ra.s.floors(), ra.s.basis), (5 * KAS + bound, -100 * KAS + bound), "the bound stays");
        assert_eq!(p.s.x.a_margin, 20 * KAS, "A's margin as it was");
        assert_eq!(p.s.x.fee_of(0).unwrap().from, t, "the clock moved to the mark's time");
        paid += -ma.moved;
        pos = p;
        r = ra;
    }
    let tc = CLOCK + 90 * DAY;
    let (owed, _) = owed_at(&pos.s, tc);
    assert_eq!(owed, 15 * day, "the close at 90 days owes 15 days");
    let (a, end) = closed(&w, &pos, &r, P10, tc);
    paid += a.paid;
    assert_eq!(paid, 90 * day, "R paid 90 days of fee, what a close alone at 90 days owes (whole days: no rounding)");
    assert!(end.s.rows.iter().all(|x| x.gross == 0) && end.s.basis == 0 && end.s.floors() == 0);
    let alone = owed_at(&pos0.s, tc).0;
    assert_eq!(alone, 3 * bound, "without the settles the close at 90 days owes three times what R holds for it");
}

// ---------------------------------------------------------------- the model at random

/// The model's test on random books of fee legs: wherever a mark is applied, R holds what it owes and its floors after
/// it, its equity (held less basis) moves by the fee's part alone, its basis by the price's, its floors by the leg's
/// entry with the bound kept, and its row's units and gross as they were.
#[test]
fn the_floor_is_never_touched_at_random_with_fees() {
    let w = world();
    let tpl = w.tpl();
    let mut seed: u64 = 0xfee5_1234_abcd;
    let mut next = |m: u64| {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        seed % m
    };
    let (mut applied_n, mut back_n) = (0, 0);
    for _ in 0..4_000 {
        let size = (1 + next(20) as i64) * SC + next(SC as u64) as i64;
        let e = (5 + next(20) as i64) * P10 / 10 + next(1_000_000) as i64;
        let dir = if next(2) == 0 { kpf_protocol::state::LONG } else { kpf_protocol::state::SHORT };
        let l = XLeg { dir, entry: e, ..tpl.leg(size, e) };
        let k = (1 + next(5_000) as i64) * if next(2) == 0 { 1 } else { -1 };
        let f = HoldingFee { fee: unit_fee(e, k).unwrap(), from: next(1_000_000) as i64 };
        let q = if next(2) == 0 { SIDE_A } else { SIDE_B };
        let mut r = reserve_opened(terms(), xk(&w.b), (next(200) as i64 + 5) * KAS, 1_000);
        r = take_fee(&r, q, &l, Some(&f), 0).unwrap_or(r);
        if r.rows[0].gross == 0 {
            continue;
        }
        for i in 1..=next(4) as usize {
            let mk = CMarket::testnet(w.cid.as_bytes(), [0xc0 + i as u8; 32]);
            let t = BilateralTerms { market: mk.id(), price_max: mk.p.price_max, ..tpl };
            let s2 = (1 + next(10) as i64) * SC;
            let l2 = XLeg { dir: if next(2) == 0 { kpf_protocol::state::LONG } else { kpf_protocol::state::SHORT }, ..t.leg(s2, (5 + next(20) as i64) * P10 / 10) };
            r = take_adding(&r, if next(2) == 0 { SIDE_A } else { SIDE_B }, &l2, None, i, 0).unwrap_or(r);
        }
        let e2 = (e as i128 * (50 + next(100) as i128) / 100) as i64;
        let t0 = f.from + next(40) as i64 * DAY / 2 + next(864) as i64;
        let ga = { if dir == kpf_protocol::state::LONG { worth(size, e2, SC) - worth(size, e, SC) } else { worth(size, e, SC) - worth(size, e2, SC) } } + f.a_gain(&l, t0);
        let h = root_of_fee(&XLeg { entry: e2, ..l }, &f.paid_to(&l, t0).1);
        let fee_part = if q == SIDE_A { f.a_gain(&l, t0) } else { -f.a_gain(&l, t0) };
        match mark_test_fee(&r, q, &l, Some(&f), t0, 0, e2, ga, &h) {
            Ok((after, gq)) => {
                applied_n += 1;
                assert!(after.held - after.owed >= after.floors(), "a floor touched");
                assert_eq!((after.held - after.basis) - (r.held - r.basis), fee_part, "equity moved by the fee alone");
                assert_eq!(after.held - r.held, gq);
                assert_eq!(after.basis - r.basis, gq - fee_part, "the basis by the price's part");
                assert_eq!((after.rows[0].net, after.rows[0].gross), (r.rows[0].net, r.rows[0].gross));
                let b = bound_of(q, &l, Some(&f)).unwrap();
                assert_eq!(after.floors() - r.floors(), rate_up(worth(size, e2, SC), 500) - floor_out(&terms(), q, &l, None).unwrap(), "the floors by the entry, the bound {b} kept");
            }
            Err(_) => back_n += 1,
        }
    }
    println!("random books of fee legs: {applied_n} applied, {back_n} given back");
    assert!(applied_n > 100 && back_n > 100);
}

// ---------------------------------------------------------------- sizes

/// The three scripts' bytes, as the manifest pins them: step 2 moved `KpfBiStateBehind` 3,531 to 3,523 and
/// `KpfBiAnswerWithdrawBehind` 2,589 to 2,538 (the count's test of one leg, fee or not), `KpfBiApplyWithdrawBehind`
/// 4,937 to 5,221 (the fee's part), and the corrections of review IR15 5,221 to 5,354 (IR15-1's move). The deepest
/// stacks are asked of each test's world (`stack_of`, never beyond 230; the apply's pinned in `auditIR15_fee_mark.rs`).
#[test]
fn sizes_and_stacks() {
    // (The corrections of review IR24: KpfBiStateBehind 4,531 to 4,546, the scale said and the cut held. Those of review
    // IR25: KpfBiAnswerWithdrawBehind 4,512 to 4,535, a trace not the position's read no further.)
    for (name, len) in [("KpfBiStateMarkBehind", 1_845), ("KpfBiStateCloseBehind", 1_517), ("KpfBiStateTicketMarkBehind", 2_257), ("KpfBiStateTicketCloseBehind", 1_950), ("KpfBiAnswerWithdrawBehind", 2_572), ("KpfBiApplyWithdrawBehind", 3_322)] {
        let got = kpf_protocol::split::most_len(name);
        println!("{name}: {got} bytes");
        assert_eq!(got, len, "{name}'s size as pinned");
    }
}
