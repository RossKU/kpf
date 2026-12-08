//! Review IR19 (docs/audit/REVIEW-IR19-parts-249.md): parts on the 249 form (P2), as built, at the engine and in the
//! model. The world and the steps are `auditP2_part_behind.rs`'s, copied; IR19's own helpers and tests follow them.
//!
//! - `ir19_1_*` (AS BUILT): `KpfBiStateBehind` no longer asks a close or a liquidation for the form of 122 bytes: shown
//!   the terms and the leg, it writes the note with the leg's first 32 bytes for a root, which no payer takes.
//! - `ir19_2_*` (AS BUILT): the loop's withdrawal of what a part freed is a statement of the side's own and writes its
//!   own time: the side's close and exit ticket wait 2,601 DAA after it, and the counterparty, parting in steps, states
//!   again first each time.
//! - `ir19_3_*` (AS BUILT): a side behind may now state a part of one base unit at the entry with no gain, at will (its
//!   plain mark there is refused), holding the position for the statement's life and ending the other side's ticket.
//! - `ir19_4_*` (AS BUILT): the telescoping's "every reserve ends with no row, basis or floor" holds of round numbers;
//!   with numbers that round, a short's reserve ends with two sompi of basis kept for good.
//! - `ir19_checked_*`: what holds: the companion and the apply never disagree with a cut, either way round; the four
//!   scripts' deepest stacks over every path of a part; a lied part's take at the engine (decision 4) in cells (b) and
//!   (c); a part paid only where a close of the leg is paid whole (decision 2), in the model.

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
/// The four scripts' bytes after parts on this form (P2), and the deepest stack each asked over this file's runs.
const STATE_LEN: usize = 3_994;
const ANSWER_LEN: usize = 3_139;
const APPLY_LEN: usize = 6_115;
const SETTLE_LEN: usize = 2_672;
const STATE_STACK: usize = 118;
const ANSWER_STACK: usize = 113;
const APPLY_STACK: usize = 185;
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
        let name = if fee { "KpfResTakeLegFee" } else { "KpfResTakeLeg" };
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
    }
}

fn place(w: &W, o: &EitherOrder, daa: u64) -> OLive<EitherOrder> {
    let n = w.k();
    let anchor: Anchor = OLive { s: (), value: KAS as u64, id: Some(w.oid), op: op(n), daa: 6_000 };
    let who = w.who_of(&o.owner);
    let f = coin(who, n);
    let b = eb::place_behind(&w.lib, &anchor, &w.script("KpfOrderPlaceBehind"), o, &shown(&o.tpl), w.payer(who, &f)).expect("a placement");
    let sg = ok("an order placed", &b, &w.keys);
    find(w, &sg, &o.hash(), *o, daa)
}

/// The terms of the plain book, or of the fee book `k` (hundredths of a basis point of the price a unit a day, above
/// nothing the long pays), and the landing of its orders (the fee's clock).
fn book(w: &W, k: Option<i64>) -> ([u8; 32], u64) {
    match k {
        Some(k) => (known(FeeTerms { terms: w.tpl(), k }.bytes()), CLOCK as u64),
        None => (known(w.tpl().bytes()), 6_000),
    }
}

/// `who` in the position on side `way` (1 long) with `margin`, against `owner` behind R (its row `row`), of `n` units at
/// `x`, of the book `k`: the position, and R after its take.
#[allow(clippy::too_many_arguments)]
fn facing(w: &W, k: Option<i64>, r: &Opened, owner: &Keypair, row: usize, who: &Keypair, way: i64, margin: i64, n: i64, x: i64) -> (OLive<Either>, Opened) {
    let (tb_, daa) = book(w, k);
    let mine = place(w, &order(tb_, who, None, way, n, x, margin), daa);
    let theirs = place(w, &order(tb_, owner, Some(r), 3 - way, n, x, 0), daa);
    let (long, short) = if way == 1 { (&mine, &theirs) } else { (&theirs, &mine) };
    let t1 = w.take(k.is_some(), 0);
    let behind = Behind { reserve: &r.r, seed: r.seed, row, take: &t1 };
    let (ba, bb) = if way == 1 { (None, Some(&behind)) } else { (Some(&behind), None) };
    let f = coin(&w.f, w.k());
    let (bt, mb) = match k {
        Some(k) => eb::match_behind_fee(&w.lib, &FeeTerms { terms: w.tpl(), k }, long, short, ba, bb, &w.script("KpfOrderMatchBehindFee"), n, x, w.payer(&w.f, &f)),
        None => eb::match_behind(&w.lib, &w.tpl(), long, short, ba, bb, &w.script("KpfOrderMatchBehind"), n, x, w.payer(&w.f, &f)),
    }
    .expect("a match");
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
    let long = place(w, &order(tb_, &w.a, Some(&ra), 1, n, x, 0), daa);
    let short = place(w, &order(tb_, &w.b, Some(&rb), 2, n, x, 0), daa);
    let (t1, t2) = (w.take(k.is_some(), 0), w.take(k.is_some(), 1));
    let ba = Behind { reserve: &ra.r, seed: ra.seed, row: 0, take: &t1 };
    let bb = Behind { reserve: &rb.r, seed: rb.seed, row: 0, take: &t2 };
    let f = coin(&w.f, w.k());
    let (bt, mb) = match k {
        Some(k) => eb::match_behind_fee(&w.lib, &FeeTerms { terms: w.tpl(), k }, &long, &short, Some(&ba), Some(&bb), &w.script("KpfOrderMatchBehindFee"), n, x, w.payer(&w.f, &f)),
        None => eb::match_behind(&w.lib, &w.tpl(), &long, &short, Some(&ba), Some(&bb), &w.script("KpfOrderMatchBehind"), n, x, w.payer(&w.f, &f)),
    }
    .expect("a match of two sides behind");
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
    let tk = PosWithdraw::of_cut(side, amount, rows, u);
    let on = p.bound(KIND_POSITION_WITHDRAW, side, t0);
    let (_, q) = p.mark_parties(side).expect("a mark's parties");
    let m = on.mark_next_cut(side, amount, u, &tk.rows, held).unwrap_or(Marked { next: on.clone(), value: held, behind: q, gain: 0, amount, cut: u });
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
/// argument 18; the companion's `who` its argument 0 and `j` its argument 13.
const APPLY: usize = 1;
const SETTLE: usize = 3;
const T_AT: usize = 18;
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

/// IR19-1 (AS BUILT). P2 replaced `KpfBiStateBehind`'s `require(form.length == 122)` by "122 bytes, or the terms and
/// the one leg" for every kind, and the note of a close or a liquidation is still written with `form.slice(90, 122)`
/// for its root. Shown the leg (201 bytes), that slice is the leg's first 32 bytes (its market's push), not the root.
///
/// The book: A long 10 at 10 in the position with 10 KAS, B short behind R (100 KAS); at the true 12 B lost 20. B's own
/// close (kind 4) asks R, its own reserve, A's 20 for A's key. Its note written with the leg's bytes for a root: refused
/// with the form of 122 bytes, TAKEN with the terms and the leg. Its end is wrong (the model's judge says point 0, as the
/// loop's would; `KpfBiAnswerCloseBehind` answers it WRONG, RIGHT refused). Undisputed, `KpfStmtApply` applies it: the
/// position ends, A is paid its margin at once, and the note asking R the 20 is written with a root no leg chains to:
/// the model's payer refuses it and `KpfResApplyLeftBilateral` refuses it at the engine (its leg is shown and chained,
/// or, shown as 32 bytes, it must be a claim of side 0). A is never paid its 20, and R keeps the leg's row, its floor
/// and its keep for good.
#[test]
fn ir19_1_a_close_with_its_leg_for_a_form_writes_a_note_no_payer_takes() {
    let w = world();
    let n = 10 * SC;
    let x = 12 * P10 / 10;
    let r0 = open(&w, &w.b, 100 * KAS);
    let (pos, r) = facing(&w, None, &r0, &w.b, 0, &w.a, 1, 10 * KAS, n, P10);
    let script = w.script("KpfBiStateBehind");
    let held = pos.value as i64;
    assert_eq!(pos.s.end_shows(KIND_POSITION_CLOSE, SIDE_B, &[x], T0, held), None, "B's note asks its own reserve: nothing shown");
    let f = coin(&w.b, w.k());
    let (b0, st, tk, e) = eb::end_behind_at(&w.lib, &pos, &script, KIND_POSITION_CLOSE, SIDE_B, &[x], T0, w.payer(&w.b, &f)).expect("B's close");
    ok("B's close as the builder writes it", &b0, &w.keys);
    assert_eq!((e.note.side, e.note.asked, e.note.root), (SIDE_B, 20 * KAS, pos.s.x.legs_root()), "B's note asks R 20 for A");
    // The note with the leg's first 32 bytes for its root, as KpfBiStateBehind writes it of a form that shows the leg.
    let leg = pos.s.x.leg_bytes_at(0);
    let mut bad = [0u8; 32];
    bad.copy_from_slice(&leg[..32]);
    let dead = EitherNote { root: bad, ..e.note };
    let mut ob = st.outs.bytes();
    ob[1..33].copy_from_slice(&dead.hash());
    let st2 = Statement { outs: Outs::read_249(&ob).expect("the outputs"), ..st };
    let f = coin(&w.b, w.k());
    let b1 = eb::state_behind_note(&w.lib, &pos, &script, &st2, &tk.said(), e.note.side, e.note.asked, None, None, w.payer(&w.b, &f)).expect("built");
    refused("that note with the form of 122 bytes (the terms and the root)", &b1, &w.keys);
    let form = [pos.s.x.terms(), leg.clone()].concat();
    assert_eq!(form.len(), 201);
    let b2 = with_arg(&b1, 1, 10, bv(&form));
    let sg = ok("AS BUILT: that note with the form of 201 bytes (the terms and the leg)", &b2, &w.keys);
    w.stack_of("KpfBiStateBehind", &sg);
    assert_eq!(sg.tx.outputs[0].script_public_key, hash_spk(&w.lib, &st2.hash()), "the close stated, its note the dead one");
    // The judge: point 0 (the loop's `wrong_point_at`), and the end answered WRONG at the engine.
    let on = pos.s.bound(KIND_POSITION_CLOSE, SIDE_B, T0);
    assert!(on.end_right(KIND_POSITION_CLOSE, &tk, &st.stater_key, &st.outs, held), "the honest close is RIGHT");
    assert!(!on.end_right(KIND_POSITION_CLOSE, &tk, &st2.stater_key, &st2.outs, held), "the dead note's close is WRONG");
    assert_eq!(on.wrong_point_at(KIND_POSITION_CLOSE, &tk, &st2.stater_key, &st2.outs, held, &[x], T0), Some(0), "the loop's judge disputes its end");
    let live = nth(&sg, 0, st2, T0 as u64 + 10);
    let f = coin(&w.a, w.k());
    let (bd, q) = tb::bilateral_point(&w.lib, &live, &w.script("KpfStmtDisputePoint"), xk(&w.a), 0, w.payer(&w.a, &f)).expect("a dispute");
    let sd = ok("A disputes its end", &bd, &w.keys);
    let ql = nth(&sd, 0, q, T0 as u64 + 20);
    let f = coin(&w.d, w.k());
    let (ba, right) = eb::answer_close_behind(&w.lib, &ql, &on, &tk, &w.script("KpfBiAnswerCloseBehind"), xk(&w.d), w.payer(&w.d, &f), None).expect("an answer");
    assert!(!right);
    ok("its end answered WRONG", &ba, &w.keys);
    let f = coin(&w.d, w.k());
    let (ba, _) = eb::answer_close_behind(&w.lib, &ql, &on, &tk, &w.script("KpfBiAnswerCloseBehind"), xk(&w.d), w.payer(&w.d, &f), Some(true)).expect("an answer");
    refused("its end answered RIGHT", &ba, &w.keys);
    // Undisputed: applied, the note written with the dead root.
    let f = coin(&w.f, w.k());
    let sa = ok("AS BUILT: the close applied undisputed", &tb::bilateral_apply(&w.lib, &live, &w.script("KpfStmtApply"), w.payer(&w.f, &f)).expect("applied"), &w.keys);
    let note = find(&w, &sa, &dead.hash(), dead, T0 as u64 + 700);
    assert!(!sa.tx.outputs.iter().any(|o| o.script_public_key == hash_spk(&w.lib, &e.note.hash())), "no note R can apply");
    let to_a = paid_to(&sa, &xk(&w.a));
    println!("B's close at 12 with its leg for a form, applied undisputed: A paid {to_a} sompi at once (its margin); the note asking R {} sompi for A holds {} sompi, its root the leg's first 32 bytes", dead.asked, note.value);
    assert_eq!(to_a, 10 * KAS, "A is paid its margin at once; its gain was the note's");
    // No payer takes the note.
    let fees = pos.s.x.fees.clone();
    let legs = pos.s.x.legs.clone();
    let name = eb::payer_of_fees(1, &fees);
    let f = coin(&w.f, w.k());
    assert!(eb::apply_behind_fees(&w.lib, &r.r, &note, &legs, &fees, &w.script(name), w.payer(&w.f, &f)).is_err(), "the model's payer refuses it");
    let honest = apply_fees(&r.r.s, &e.note, &legs, &fees, note.value as i64).expect("the honest note's apply, in the model");
    assert!(honest.claim.is_none(), "R would pay the honest note whole");
    let f = coin(&w.f, w.k());
    let bp = eb::apply_behind_fees_as(&w.lib, &r.r, &note, &legs, &fees, &honest, &w.script(name), w.payer(&w.f, &f)).expect("built");
    refused("AS BUILT: the dead note applied to R with the leg (KpfResApplyLeftBilateral)", &bp, &w.keys);
    let keep = kept(&r.r.s).expect("R's keep");
    println!("R keeps for good its row of the leg ({} units), its floor {} sompi and its keep {} sompi (a short at the market's limit)", r.r.s.rows[0].gross, r.r.s.floors(), keep);
    assert_eq!((r.r.s.rows[0].gross, r.r.s.floors()), (n, 5 * KAS), "R's row and floor of a leg that no position holds");
}

// ---------------------------------------------------------------- IR19-3

/// IR19-3 (AS BUILT). A part asks no least gain, so a side behind may state one of a base unit at the entry's price,
/// with nothing moved, whenever its time has come; its plain mark there is refused (a side behind marks only a gain of
/// at least the least). The book: A long 10 at 10 in the position with 30 KAS against B short behind W (100 KAS), the
/// market at 10. B's part of one base unit at 10: RIGHT at its end, applied; the position goes on with the leg
/// less a base unit, A's time raised and the fixed part changed, so A's exit note (which binds both) fits no more. B
/// may do it again from its own time, `t0 + 2,601`; each one holds the position from its landing until it is applied
/// (a dispute period and the grid step), during which A's ticket cannot fire nor A close.
#[test]
fn ir19_3_a_side_behind_parts_a_base_unit_with_no_gain_at_will() {
    let w = world();
    let n = 10 * SC;
    let r0 = open(&w, &w.b, 100 * KAS);
    let (pos, r) = facing(&w, None, &r0, &w.b, 0, &w.a, 1, 30 * KAS, n, P10);
    let held = pos.value as i64;
    assert!(pos.s.marked_by(SIDE_B, 0, P10, T0, held, None).is_err(), "B's plain mark with no gain is refused");
    assert!(pos.s.parted_by(SIDE_B, 0, 1, P10, T0, held, None).is_ok(), "AS BUILT: B's part of a base unit with no gain is stated");
    let s = part(&w, &pos, &[&r.r], SIDE_B, 0, 1, P10, T0);
    assert_eq!(s.m.gain, 0, "nothing moves");
    assert!(s.on.mark_end_right(&s.tk, &s.st.s.stater_key, &s.st.s.outs, s.st.s.held), "its end is RIGHT");
    let q = disputed(&w, &s, &w.a, 0);
    let (b, right) = answer_end(&w, &q, &s, None);
    assert!(right);
    ok("its end answered RIGHT", &b, &w.keys);
    let st_fee = fee_of(&ok("stated again, for its fee", &eb::part_behind(&w.lib, &pos, &w.script("KpfBiStateBehind"), SIDE_B, 0, 1, P10, T0, None, w.payer(&w.b, &coin(&w.b, w.k()))).expect("a part").0, &w.keys));
    let af = applied(&w, &s);
    assert!(af.ma.whole);
    let ap_fee = fee_of(&af.sg);
    assert_eq!((af.pos.s.x.legs[0].size, af.r(SIDE_B).s.held), (n - 1, s.r(SIDE_B).s.held), "the leg less a base unit; no coin moved");
    assert_ne!(af.pos.s.fixed(), pos.s.fixed(), "the fixed part changed");
    assert!(af.pos.s.x.time_of(SIDE_A).unwrap() > pos.s.x.time_of(SIDE_A).unwrap(), "A's time raised: its exit note fits no more");
    let again = af.pos.s.x.time_of(SIDE_B).unwrap();
    let first = mark_first(&s.st.s, s.st.daa as i64);
    assert_eq!(again, T0 + 2_601, "B may state again from t0 + 2,601");
    println!("B's part of a base unit at the entry: stated at {T0}, applied from {first} ({} DAA held), B again from {again}; network fees {} + {} sompi, and each statement's copy and the apply's copies {} sompi more; its bond {} sompi back", first - T0, st_fee, ap_fee, 3 * 200_000, s.st.s.bond);
}

// ---------------------------------------------------------------- IR19-4

/// IR19-4 (AS BUILT). The telescoping tests (`auditP2_part_behind.rs`) cut and price in round numbers, so that every
/// piece's notional is whole sompi and "every reserve ends with no row, basis or floor" holds there. Here the same in
/// numbers that round (10 units and 7 base units at 10.00000003, 4 units and 3 base units cut at 12.00000007, closed
/// at 13.00000011; and the other way round, and both behind with a fee the short pays (49.97 basis points a day), ten days and five ticks on): the
/// engine takes each reserve as the model writes it (the short's piece rounded up into its basis), and after the close
/// every row is empty and every floor nothing, but a reserve may keep a sompi or two of basis, which its owner then never
/// withdraws: high, never low.
#[test]
fn ir19_4_numbers_that_round_leave_a_sompi_of_basis() {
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
    left.push(("cell a, R short", rs[1].as_ref().unwrap().s));
    // Cell a the other way round: B short in the position, RA long behind A.
    let r0 = open(&w, &w.a, 100 * KAS);
    let (pos, r) = facing(&w, None, &r0, &w.a, 0, &w.b, 2, 20 * KAS, n, e);
    let s = part(&w, &pos, &[&r.r], SIDE_B, 0, u, 8 * P10 / 10 + 7, T0);
    let af = applied(&w, &s);
    assert!(af.ma.whole, "{:?}", af.ma.why);
    let (rs, _) = closed(&w, &af.pos, &[af.r(SIDE_A)], SIDE_B, 7 * P10 / 10 + 11, T0 + 2_700);
    left.push(("cell a, RA long", rs[0].as_ref().unwrap().s));
    // Cell c, a fee the short pays, ten days and five ticks on.
    let (pos, ra, rb) = both(&w, Some(-4_997), 300 * KAS, 300 * KAS, n, e);
    let t = CLOCK + 10 * DAY + 4_400;
    let s = part(&w, &pos, &[&ra.r, &rb.r], SIDE_A, 0, u, x, t);
    let af = applied(&w, &s);
    assert!(af.ma.whole, "{:?}", af.ma.why);
    let (rs, _) = closed(&w, &af.pos, &[af.r(SIDE_A), af.r(SIDE_B)], SIDE_B, xc, t + 2_700);
    left.push(("cell c, RA long", rs[0].as_ref().unwrap().s));
    left.push(("cell c, RB short paying the fee", rs[1].as_ref().unwrap().s));
    let mut kept_any = 0;
    for (what, r) in &left {
        println!("{what}: after the part and the close, rows {:?}, basis {} sompi, floors {} sompi, held {} sompi", r.rows.iter().take(4).map(|x| (x.net, x.gross, x.entered)).collect::<Vec<_>>(), r.basis, r.floors(), r.held);
        assert!(r.rows.iter().all(|x| x.gross == 0 && x.net == 0), "{what}: every row empty");
        assert_eq!(r.floors(), 0, "{what}: no floor");
        assert!((0..=40).contains(&r.basis), "{what}: the basis high by a few sompi at the most, never low: {}", r.basis);
        kept_any += (r.basis > 0) as i32;
    }
    assert!(kept_any > 0, "AS BUILT: some reserve keeps a sompi or more of basis with no leg");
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
    let arith = |cut: i64| {
        let (after, gq) = mark_test_cut(&rich, qr, &l, f.as_ref(), t0, mb.ma.row, row.a, row.gain, &row.h, cut).expect("the paying reserve's arithmetic");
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
/// (with a fee, the other way round, below the line). Within the pins of `auditP2_part_behind.rs` (118, 113, 185 and
/// 153 of 244) and the budget of 230.
#[test]
fn ir19_checked_stacks_on_every_path_of_a_part() {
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
        tally(&applied(&w, &s));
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
    assert!(most["KpfBiStateBehind"] <= STATE_STACK, "the statement: {}", most["KpfBiStateBehind"]);
    assert!(most["KpfBiAnswerWithdrawBehind"] <= ANSWER_STACK, "the end: {}", most["KpfBiAnswerWithdrawBehind"]);
    assert!(most["KpfBiApplyWithdrawBehind"] <= APPLY_STACK, "the apply: {}", most["KpfBiApplyWithdrawBehind"]);
    assert!(most["KpfResSettleBilateral"] <= SETTLE_STACK, "the companion: {}", most["KpfResSettleBilateral"]);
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
        let fees: Vec<Option<HoldingFee>> = if fee.is_some() { vec![fee] } else { vec![] };
        let note = EitherNote { sid: r.sid, root: chain_fee(&[l], &fees), side: q, payee: NONE, key: xk(&w.a), asked: -gq };
        let whole_close = apply_fees(&r, &note, &[l], &fees, kpf_protocol::reserve::NOTE_MIN).is_ok_and(|a| a.claim.is_none() && a.reserve.called == 0);
        closes += whole_close as i32;
        let mark_ok = mark_test_cut(&r, q, &l, fee.as_ref(), t0, 0, e2, ga, &h, 0).is_ok();
        let part_ok = mark_test_cut(&r, q, &l, fee.as_ref(), t0, 0, e2, ga, &h, u).is_ok();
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

/// IR19-2 (AS BUILT). The loop's withdrawal of what a part freed (review IR16-2, on this form by P2) is a mark of the
/// side's own, and a side's own statement writes its own time `t0 + 2,601`: until then neither its own close nor its
/// exit ticket (an exit is stated for the side, and the side's time must have come) is taken. The book: A long 10 at 10
/// in the position with 30 KAS, B short behind W (100 KAS), the market at 10. B parts one unit at 6,500 (B's time
/// 9,101; A's raised to 6,502), applied from 7,110. A's own loop withdraws what it freed, 3 KAS, by a mark at the next
/// grid time, 7,200: A's time 9,801, B's raised to 9,103. B parts again at 9,200, ahead of A; A's close at 9,200 is
/// refused, and at 9,800; at 9,900 it is taken. After B's second part A's time is 9,803 and its loop withdraws again at
/// the first reading at or after it, 9,900 (A's time 12,501), while B may state again from 11,801: so long as B parts in
/// steps that free at least 0.1 KAS of A's margin (here up to 300 steps of 1/300 of the leg), A's own loop takes the grid
/// time at which A's close or ticket could first be stated again.
#[test]
fn ir19_2_the_loops_withdrawal_after_a_part_spends_the_sides_own_time() {
    let w = world();
    let n = 10 * SC;
    let r0 = open(&w, &w.b, 100 * KAS);
    let (pos, r) = facing(&w, None, &r0, &w.b, 0, &w.a, 1, 30 * KAS, n, P10);
    let s1 = part(&w, &pos, &[&r.r], SIDE_B, 0, SC, P10, T0);
    let af1 = applied(&w, &s1);
    assert!(af1.ma.whole);
    let x1 = &af1.pos.s.x;
    assert_eq!((x1.time_of(SIDE_B), x1.time_of(SIDE_A)), (Some(T0 + 2_601), Some(T0 + 2)), "B's own time written, A's raised");
    let freed = x1.part_freed(SIDE_A, SC);
    assert_eq!(freed, 3 * KAS, "what B's part freed of A's margin: 30 less 27 kept");
    let first = mark_first(&s1.st.s, s1.st.daa as i64);
    let tw = (first / 100 + 1) * 100;
    assert_eq!(tw, 7_200, "A's loop withdraws at the next grid time after the apply");
    let s2 = part(&w, &af1.pos, &[af1.r(SIDE_B)], SIDE_A, freed, 0, P10, tw);
    let af2 = applied(&w, &s2);
    assert!(af2.ma.whole);
    let x2 = &af2.pos.s.x;
    assert_eq!((x2.time_of(SIDE_A), x2.time_of(SIDE_B)), (Some(tw + 2_601), Some(T0 + 2_603)), "A's own time written by its withdrawal, B's raised by 2");
    // B states again first; A's close waits for A's time.
    let tb2 = 9_200;
    assert!(af2.pos.s.parted_by(SIDE_B, 0, SC, P10, tb2, af2.pos.value as i64, None).is_ok(), "B's next part at {tb2}");
    let s3 = part(&w, &af2.pos, &[af2.r(SIDE_B)], SIDE_B, 0, SC, P10, tb2);
    let script = w.script("KpfBiStateBehind");
    for (t, taken) in [(tb2, false), (9_800, false), (9_900, true)] {
        let f = coin(&w.a, w.k());
        let got = eb::end_behind_at(&w.lib, &af2.pos, &script, KIND_POSITION_CLOSE, SIDE_A, &[P10], t, w.payer(&w.a, &f));
        let ok_now = got.as_ref().is_ok_and(|(b, ..)| passes(b, &w.keys));
        println!("A's own close at {t}: {}", if ok_now { "taken" } else { "refused" });
        assert_eq!(ok_now, taken, "A's close at {t}");
    }
    let af3 = applied(&w, &s3);
    let x3 = &af3.pos.s.x;
    let ta = x3.time_of(SIDE_A).unwrap();
    assert_eq!((ta, x3.time_of(SIDE_B)), (tw + 2_601 + 2, Some(tb2 + 2_601)), "A's time raised past its own; B's written");
    let tw2 = (ta + 99) / 100 * 100;
    println!("B parts at {T0} and {tb2}; A's loop withdraws at {tw} and again at {tw2} (A's time {ta}); A's time after it {}, B's {}", tw2 + 2_601, tb2 + 2_601);
    assert!(tw2 + 2_601 > tb2 + 2_601, "B states again before A each time");
}
