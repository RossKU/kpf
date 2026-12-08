//! Review IR15 (docs/audit/REVIEW-IR15-fee-mark.md): marks of fee legs on the live forms, step 2, at the engine. The
//! helpers are those of `auditM2_fee_mark.rs`, copied as they are.
//!
//! - `ir15_1_a_fee_beyond_its_bound_is_paid_whole_where_a_close_calls` (IR15-1, AS BUILT): a fee leg the reserve pays,
//!   100 days of 50 bp a day owed (50 KAS, its bound 15); the mark of the fee alone is paid whole from the reserve's
//!   free coins, leaving it at its floors, so that the next counterparty's close calls it; on a twin reserve the close
//!   of the same leg at the same time is paid its floor (20) at once, the rest (30) a claim, and calls the reserve.
//! - `ir15_checked_within_the_bound_the_mark_and_the_close_agree` (Checked): the same book at 25 days (12.5 KAS owed,
//!   within the bound): the mark is paid whole; the close, its own-move test failing, is paid the 12.5 at once from the
//!   leg's floor and calls nothing.
//! - `ir15_checked_a_reserve_paid_more_fee_than_its_price_loss` (Checked): a reserve paid the fee loses by the price
//!   less than the fee; the mark is applied with no test of its other rows, its free coins rising.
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
        self.scripts.iter().find(|s| s.s == name).cloned().unwrap_or_else(|| panic!("{name}"))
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
    }
}

/// An order placed, landed at `daa`.
fn place(w: &W, o: &EitherOrder, daa: u64) -> OLive<EitherOrder> {
    let n = w.k();
    let anchor: Anchor = OLive { s: (), value: KAS as u64, id: Some(w.oid), op: op(n), daa: 6_000 };
    let who = w.who_of(&o.owner);
    let f = coin(who, n);
    let b = eb::place_behind(&w.lib, &anchor, &w.script("KpfOrderPlaceBehind"), o, &shown(&o.tpl), w.payer(who, &f)).expect("a placement");
    let sg = ok("an order placed", &b, &w.keys);
    find(w, &sg, &o.hash(), *o, daa)
}

/// `who` in the position on side `way` (1 long) of the fee book `k` (hundredths of a basis point of the match's price a
/// unit a day, above nothing the long pays), with `margin`, against R's owner behind R in its row `row`, of `n` units at
/// `x`, both orders landed at `CLOCK` (the fee's clock): the position, and R after its take.
#[allow(clippy::too_many_arguments)]
fn facing_fee(w: &W, k: i64, r: &Opened, owner: &Keypair, row: usize, who: &Keypair, way: i64, margin: i64, n: i64, x: i64) -> (OLive<Either>, Opened) {
    let ft = FeeTerms { terms: w.tpl(), k };
    let fb = known(ft.bytes());
    let mine = place(w, &order(fb, who, None, way, n, x, margin), CLOCK as u64);
    let theirs = place(w, &order(fb, owner, Some(r), 3 - way, n, x, 0), CLOCK as u64);
    let (long, short) = if way == 1 { (&mine, &theirs) } else { (&theirs, &mine) };
    let t1 = w.scripts.iter().find(|s| s.s == "KpfResTakeLegFee").cloned().expect("the fee's take");
    let behind = Behind { reserve: &r.r, seed: r.seed, row, take: &t1 };
    let (ba, bb) = if way == 1 { (None, Some(&behind)) } else { (Some(&behind), None) };
    let f = coin(&w.f, w.k());
    let (bt, mb) = eb::match_behind_fee(&w.lib, &ft, long, short, ba, bb, &w.script("KpfOrderMatchBehindFee"), n, x, w.payer(&w.f, &f)).expect("a fee match");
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

/// IR15-1 (medium), AS BUILT. Decision 2 ("a fee is paid from free coins and asks no same move of the other rows")
/// rests on "a fee to date under thirty days is what an immediate call would pay that leg from its floor at once". The
/// apply does not hold the fee to thirty days. Book: R of 95 KAS, short 10 at 10 against A with 50 bp a day R pays
/// (the bound 15, the leg's floor 20), short 10 at 50 in a second market against D (500 KAS, floor 25); F = 45, free 50.
///
/// At 100 days 50 KAS of fee is owed, 35 beyond the bound. A's mark of the fee alone is applied whole: R pays 50 and is
/// left at its floors. D's market then at 55 (D's gain 50): D's close is paid 25 at once and the rest is a claim, R
/// called, with 20 left in R (A's floor, freed when A's leg ends) for D's claim of 25.
///
/// On a twin R2 (C's), the close of the same fee leg at the same time is not whole: the payer's own-move test counts the
/// whole ask against R2's other short row (50 x 500 / 100 = 250 against 25 + 25), so A's side is paid its floor, 20, at
/// once, the rest, 30, a claim not counted whole, and R2 is called. In the call that follows (D's close: 25 at once and a
/// claim of 25 counted whole), R2's 50 left pay D's claim and 25 of A's: A 45, D 50 (c). With the mark: A 50, D 45.
#[test]
fn ir15_1_a_fee_beyond_its_bound_is_paid_whole_where_a_close_calls() {
    let w = world();
    let t = CLOCK + 100 * DAY;
    let x55 = 55 * P10 / 10;
    let (p1, q1, r1) = book(&w, -5_000, &w.b, &w.a, &w.d, 95 * KAS, 10 * SC);
    let f = p1.s.x.fee_of(0).expect("a fee leg");
    let bound = f.day(&p1.s.x.legs[0]) * FEE_HELD_DAYS;
    assert_eq!((owed_at(&p1.s, t).0, bound), (50 * KAS, 15 * KAS), "100 days owed: 50 KAS, the bound 15");
    assert_eq!((r1.r.s.held, r1.r.s.floors()), (95 * KAS, 45 * KAS), "R: 95 held, floors 20 and 25");
    // The mark of the fee alone, the price as entered: the other rows' test is not asked (no price's move).
    let s = mark(&w, &p1, &r1.r, SIDE_A, 0, P10, t);
    let rr = s.r.clone().unwrap_or(r1.r.clone());
    let (_, ma, _, r1a) = applied(&w, &s, &rr);
    assert!(ma.whole, "AS BUILT: 35 KAS of fee beyond the bound paid whole from free coins: {:?}", ma.why);
    assert_eq!(ma.moved, -50 * KAS, "R pays the 50 KAS whole");
    assert_eq!(r1a.s.held - r1a.s.owed, r1a.s.floors(), "R left with its floors alone");
    // D's market at 55: D's close is paid its floor at once, the rest a claim, and R is called.
    let (d1, r1c) = closed(&w, &q1, &r1a, x55, t);
    assert_eq!(d1.paid, 25 * KAS, "D's floor at once");
    assert_eq!(d1.claim.map(|(n, _)| n.asked), Some(25 * KAS), "the rest of D's 50 a claim");
    assert!(r1c.s.called != 0, "R called after the mark");
    assert_eq!(r1c.s.held - d1.came, 20 * KAS, "20 KAS left in R beside what the note brought: A's leg's floor");
    // The twin: the close of the same fee leg at the same time, before any mark.
    let (p2, _q2, r2) = book(&w, -5_000, &w.c, &w.d, &w.a, 95 * KAS, 10 * SC);
    let (a2, r2c) = closed(&w, &p2, &r2.r, P10, t);
    assert_eq!(a2.paid, 20 * KAS, "the close of the fee leg: its floor at once, 5 and the bound of 15");
    assert_eq!(a2.claim.map(|(n, _)| n.asked), Some(30 * KAS), "the 30 beyond it a claim");
    assert!(r2c.s.called != 0, "the twin called by the close the mark avoided");
    println!("IR15-1: at 100 days the mark pays the fee leg 50 KAS whole; the close of the same leg is paid 20 at once and a claim of 30, the reserve called");
}

// ---------------------------------------------------------------- Checked

/// Checked: decision 2 within the bound. The same book with R of 60 KAS at 25 days (12.5 KAS owed, below the bound of
/// 15): the mark of the fee alone is paid whole (2.5 free after it); on a twin, the close of the same leg fails the
/// payer's own-move test (12.5 x 500 / 100 = 62.5 against 22.5 + 25) and is paid its 12.5 at once all the same, from
/// the leg's floor, with no claim and no call.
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
