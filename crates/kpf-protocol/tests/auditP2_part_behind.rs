//! Parts on the 249 form (P2; docs/DESIGN-PORTS-LIVE.md, "As built, parts on the 249 form (P2)"), at the engine: a mark
//! (kind 2) that also cuts its one leg by u of its n units, 1 to n - 1, on a position with one side in it and one
//! behind its own reserve (cells a and b, either way round) or both behind (cell c), with a holding fee or without.
//! `KpfBiStateBehind` states it (the leg shown whole in its form), `KpfBiAnswerWithdrawBehind` answers its end (the leg
//! shown at `root`), `KpfBiApplyWithdrawBehind` applies it with the paying reserve (and `KpfResSettleBilateral` the
//! receiving one where both are behind): every reserve behind takes the piece out at the new entry, as a payer takes a
//! leg out, and the mark's test counts the leg's floor at n - u units.
//!
//! Where the stater is behind and the other side in the position (cell b), the part pays that side its margin on the
//! cut units at the apply (review IR19-2): of its margin after the part's gain, m, it keeps `cut_scaled(m, n, u)` and
//! the rest, where 0.1 KAS or more, is the mark's second entry (flag 1, to its key; the position, flag 3, holding that
//! much less), paid at the output before the stater's; the reserves are not touched by it. Cells (a) and (c) pay nobody
//! else. A part's piece has a least (review IR19-3): `u * 10,000 >= n g` and worth 0.2 KAS at the price stated;
//! `KpfBiStateBehind` refuses a part below it.
//!
//! - `cell_a_*`, `cell_b_*`, `cell_c_*`: each cell, either way round, applied, the reserves' numbers to the sompi, and a
//!   part then a close telescoping against a close alone (at the part's price the same; at another price by exactly
//!   what the cut units would have moved between the two prices; every row, basis and floor empty after), the side in
//!   the position counted with what the part paid it.
//! - `fee_legs_*`: the piece's fee's bound out of the floors and the basis of the reserve that pays the fee.
//! - `every_line_a_sompi_off_is_refused`: the apply's and the companion's outputs and every number of the reserves they
//!   write (held, basis, floors, the row's units, gross and entries) a sompi or a unit off.
//! - `the_cuts_edges`: 0 (a mark), the least cut (5,000,000 base units of a 10-unit leg) and n - 1 taken; a base unit
//!   below the least, one base unit, n, more and below nothing refused by `KpfBiStateBehind`; a cut with the root shown in
//!   place of the leg refused; the counter margins scaled up.
//! - `a_lied_part_*`: a lied price answered WRONG with the committee's citation; the lied-part table of 3.4 run at the
//!   engine (the part applied undisputed, what stays liquidated at the truth), never past a lied close.
//! - `a_stater_below_its_line_*`: review IR16-1 on this form: a side in the position below its own line parts (or, the
//!   one corner where it can, marks a gain with nothing out) and is answered WRONG; at its line exactly RIGHT.
//! - `the_paying_reserve_failing_gives_the_part_back`: given back as a mark is, the side closing whole after.
//! - `random_books_keep_their_floors`: the model on random books of every cell: `held - owed >= F` in every reserve.
//! - `sizes_and_stacks`: the four scripts' bytes and the deepest stack each asked (of 244; the budget 230), pinned.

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
/// The four scripts' bytes after parts on this form (P2) and the part's payment and least (review IR19-2, IR19-3: the
/// first three 3,994, 3,139 and 6,115 before them), and the deepest stack each asked over this file's runs (the
/// statement's 118 and the end's 113 before them; the apply's and the companion's unchanged). Build STEP: the statement
/// 116 to 123, the end 118 to 120 (docs/DESIGN-LAYOUT-W3.md, 2). Build OUT (docs/DESIGN-LEG-OUT.md): the end 4,322 to 4,512
/// bytes, 120 to 121 items. The corrections of review IR24: the statement 4,531 to 4,546 bytes (the scale said and the
/// cut held). The corrections of review IR25: the end 4,512 to 4,535 bytes (a trace not the position's read no further).
const STATE_LEN: usize = 2_362;
const ANSWER_LEN: usize = 2_702;
const APPLY_LEN: usize = 3_361;
const SETTLE_LEN: usize = 1_708;
const STATE_STACK: usize = 47;
const ANSWER_STACK: usize = 54;
const APPLY_STACK: usize = 59;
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
        kpf_protocol::split::any(&self.scripts, name).unwrap_or_else(|| panic!("{name}"))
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
fn fee_of(k: Option<i64>, way: i64) -> i64 {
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
    let mine = place(w, &EitherOrder { fee: fee_of(k, way), ..order(tb_, who, None, way, n, x, margin) }, daa);
    let theirs = place(w, &EitherOrder { fee: fee_of(k, 3 - way), ..order(tb_, owner, Some(r), 3 - way, n, x, 0) }, daa);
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
    let long = place(w, &EitherOrder { fee: fee_of(k, 1), ..order(tb_, &w.a, Some(&ra), 1, n, x, 0) }, daa);
    let short = place(w, &EitherOrder { fee: fee_of(k, 2), ..order(tb_, &w.b, Some(&rb), 2, n, x, 0) }, daa);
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
    let kp = s.on.x.key_of(3 - q).unwrap();
    if kp != s.st.s.stater_key {
        assert_eq!(paid_to(&sg, &kp), if ma.whole { s.m.paid } else { 0 }, "the side in the position paid its margin on the cut units where the part applies (review IR19-2)");
    }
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
/// position was paid where one is (its due at the apply and what the note pays it; its bond back, where it closed, not
/// counted).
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
    let kp = pos.s.mark_sides().map(|(p, _)| (p, pos.s.x.key_of(p).unwrap()));
    let mut got = 0;
    if let Some((p, k)) = kp {
        got = paid_to(&sa, &k) - if p == side { live.s.bond } else { 0 };
        assert_eq!(got, due, "the side in the position paid its due at the apply");
    }
    let note = find(w, &sa, &e.note.hash(), e.note, t0 as u64 + 700);
    let fees = pos.s.x.fees.clone();
    let name = eb::payer_of_fees(1, &fees);
    let i = (e.note.side - 1) as usize;
    let f = coin(&w.f, w.k());
    let (b, a) = eb::apply_behind_fees(&w.lib, rs[i].as_ref().unwrap(), &note, &pos.s.x.legs, &fees, &w.script(name), w.payer(&w.f, &f)).expect("a note applied");
    let sg = ok("the note applied", &b, &w.keys);
    if let Some((_, k)) = kp {
        got += paid_to(&sg, &k);
    }
    rs[i] = Some(find(w, &sg, &a.reserve.hash(), a.reserve, t0 as u64 + 710));
    if let Some((pn, _)) = a.payee_note {
        let live = find(w, &sg, &pn.hash(), pn, t0 as u64 + 710);
        let o = 1 - i;
        let f = coin(&w.f, w.k());
        let (b, a2) = eb::apply_behind_fees(&w.lib, rs[o].as_ref().unwrap(), &live, &pos.s.x.legs, &fees, &w.script(name), w.payer(&w.f, &f)).expect("the payee's note applied");
        let sg = ok("the payee's note applied", &b, &w.keys);
        rs[o] = Some(find(w, &sg, &a2.reserve.hash(), a2.reserve, t0 as u64 + 720));
    }
    (rs, got)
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
    // (The cut is written in the row's second chain: docs/DESIGN-LAYOUT-W3.md, 3.1.)
    let rows = if u != 0 { p.x.trace_cut_at(&[rows[0].a], t0, 1, u) } else { rows };
    let tk = PosWithdraw::of_cut(side, amount, rows, 1, p.x.legs[0].scale, u);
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

// ---------------------------------------------------------------- the cells

/// A fresh position and the reserves behind it (A's, B's, each where that side is behind).
type Made = (OLive<Either>, [Option<OLive<Reserve>>; 2]);

/// A part of `u` at `x` at `t0` by `stater` (taking out `amount`) applied, then `closer`'s close at `xc`, on one position
/// that `make` builds; `closer`'s close alone at `xc` on another alike. Each reserve behind ends with no row, basis or
/// floor in both, and holds in the first what the close alone leaves it, less what its side would have gained on the
/// `u` cut units from `x` to `xc` (the leg's arithmetic, rounded down each): at the part's price the same, to the
/// sompi. The side in the position, where one is, is paid over the part (its amount where it stated, its margin on the
/// cut units where the side behind stated: review IR19-2) and the close what the close alone pays it, less what its side
/// would have gained on the cut units from `x` to `xc` (the mirror of the reserve's). The part's apply, for the caller's
/// checks.
#[allow(clippy::too_many_arguments)]
fn telescope(w: &W, make: &dyn Fn() -> Made, stater: i64, amount: i64, u: i64, x: i64, t0: i64, closer: i64, xc: i64) -> (Stated, After) {
    let (p1, r1) = make();
    let (p2, r2) = make();
    let refs = |r: &[Option<OLive<Reserve>>; 2]| r.iter().flatten().cloned().collect::<Vec<_>>();
    let v1 = refs(&r1);
    let s = part(w, &p1, &v1.iter().collect::<Vec<_>>(), stater, amount, u, x, t0);
    let af = applied(w, &s);
    assert!(af.ma.whole, "the part applied: {:?}", af.ma.why);
    for x in af.r.iter().flatten() {
        floors_kept(&x.s);
    }
    let after = refs(&af.r);
    let (end1, got1) = closed(w, &af.pos, &after.iter().collect::<Vec<_>>(), closer, xc, t0 + 2_700);
    let v2 = refs(&r2);
    let (end2, got2) = closed(w, &p2, &v2.iter().collect::<Vec<_>>(), closer, xc, t0 + 2_700);
    // (A's whole gain over the two statements against the close alone's: by the price, the cut units' move from x to xc
    // as the leg's arithmetic rounds it; by the fee, the cut units' fee from t0 to the close, each statement rounding
    // up. The leg's own arithmetic, `mark_gain`, as the rows count it.)
    let l = p1.s.x.legs[0];
    let f0 = p1.s.x.fee_of(0);
    let tc = t0 + 2_700;
    let l2 = XLeg { size: l.size - u, entry: x, ..l };
    let f2 = f0.map(|f| f.paid_to(&l, t0).1);
    let d = mark_gain(&l, f0.as_ref(), t0, x).1 + mark_gain(&l2, f2.as_ref(), tc, xc).1 - mark_gain(&l, f0.as_ref(), tc, xc).1;
    if f0.is_none() {
        let cut_move = (worth(l.size, xc, l.scale) - worth(l.size - u, xc, l.scale)) - (worth(l.size, x, l.scale) - worth(l.size - u, x, l.scale));
        assert_eq!(d, if l.dir == kpf_protocol::state::LONG { -cut_move } else { cut_move }, "futures: exactly the cut units' move between the two prices");
    }
    for side in [SIDE_A, SIDE_B] {
        let (Some(a), Some(b)) = (end1[(side - 1) as usize].as_ref(), end2[(side - 1) as usize].as_ref()) else { continue };
        emptied(&a.s);
        emptied(&b.s);
        floors_kept(&a.s);
        assert_eq!(a.s.held - b.s.held, if side == SIDE_A { d } else { -d }, "side {side}'s reserve: a part then a close against a close alone ({u} units cut at {x}, closed at {xc})");
    }
    // The side in the position, where one is: what the part paid it (its amount where it stated; its margin on the cut
    // units where the side behind stated, review IR19-2) and what the close paid it, against what the close alone paid.
    if let Some((p, _)) = p1.s.mark_sides() {
        let kp = p1.s.x.key_of(p).unwrap();
        let at_part = paid_to(&af.sg, &kp) - if p == stater { s.st.s.bond } else { 0 };
        assert_eq!(at_part, if p == stater { s.m.amount } else { s.m.paid }, "what the part paid the side in the position");
        assert_eq!(at_part + got1 - got2, if p == SIDE_A { d } else { -d }, "side {p} in the position: the part and the close against a close alone");
        println!("the side in the position: {at_part} at the part and {got1} at the close, against {got2} by a close alone");
    }
    println!("a part of {u} at {x} then a close at {xc} against a close alone: A's gain {d} sompi apart");
    (s, af)
}

/// Cell (a), A in the position: A long 10 at 10 with 10 KAS against B short behind R (100 KAS). At 12 A parts 4 units,
/// taking out all above its floor on the 6 that stay: R pays the whole leg's move, 20, into A's margin; A's leg goes on
/// with 6 units at 12; both counter margins scale to 6/10 (B's 5 to 3); R takes the piece out at 12 (its row's units and
/// gross 10 to 6, entries 120 to 72, basis -120 + 48 more, floors 6 to 3.6). Then A closes what stays at 13: R ends 4 KAS
/// richer than after a close alone at 13 (the 4 cut units' move from 12 to 13), and at 12 the same.
#[test]
fn cell_a_a_part_by_the_side_in_the_position_telescopes() {
    let w = world();
    let n = 10 * SC;
    let x = 12 * P10 / 10;
    let make = || {
        let r0 = open(&w, &w.b, 100 * KAS);
        let (pos, r) = facing(&w, None, &r0, &w.b, 0, &w.a, 1, 10 * KAS, n, P10);
        (pos, [None, Some(r.r)])
    };
    let (pos, _) = make();
    let most = pos.s.mark_max_cut(SIDE_A, x, T0, 4 * SC);
    assert_eq!(most, 30 * KAS - 396 * KAS / 100, "A's due 30 less its floor on 6 units at 12 (5.5 % of 72: 3.96, above B's counter margin scaled, 3)");
    for xc in [13 * P10 / 10, x] {
        let (s, af) = telescope(&w, &make, SIDE_A, most, 4 * SC, x, T0, SIDE_A, xc);
        assert_eq!((s.m.gain, s.m.cut, s.st.s.bond), (20 * KAS, 4 * SC, 4 * KAS), "the whole leg's gain, the cut, the bond of a mark that asks 20 of R");
        let before = s.r(SIDE_B).s;
        let p2 = &af.pos.s.x;
        assert_eq!((p2.legs[0].size, p2.legs[0].entry, p2.a_margin), (6 * SC, x, 30 * KAS - most), "the leg goes on with 6 units at 12; A's margin its floor on them");
        assert_eq!((p2.a_counter_margin, p2.b_counter_margin), (cut_scaled(pos.s.x.a_counter_margin, n, 4 * SC), cut_scaled(pos.s.x.b_counter_margin, n, 4 * SC)), "both counter margins scaled to 6/10");
        assert_eq!(p2.b_counter_margin, 3 * KAS);
        let r2 = &af.r(SIDE_B).s;
        assert_eq!((r2.held, r2.rows[0].net, r2.rows[0].gross, r2.rows[0].entered), (before.held - 20 * KAS, -6 * SC, 6 * SC, 72 * KAS), "R paid 20; the piece out of its row at 12");
        assert_eq!((r2.basis, r2.floors()), (before.basis - 20 * KAS + 48 * KAS, 36 * KAS / 10), "R's basis by the gain and the piece's 48; its floors 5 % of 72");
        assert_eq!(af.sg.tx.outputs[0].value as i64, pos.value as i64 + 20 * KAS - most, "the position holds A's margin after it and a least");
    }
}

/// Cell (a), the other way round: B short in the position (20 KAS) against A long behind RA (100 KAS), 10 at 10. At 8 B
/// parts 5 units taking nothing out (its end RIGHT): RA pays 20 into B's margin (40); the leg goes on with 5 at 8; RA long
/// takes the piece out at 8 (40 out of its basis and entries, floors 4 to 2). Then B closes at 7: RA ends 5 richer than
/// after a close alone at 7.
#[test]
fn cell_a_the_other_way_round_a_short_in_the_position_parts() {
    let w = world();
    let n = 10 * SC;
    let x = 8 * P10 / 10;
    let make = || {
        let r0 = open(&w, &w.a, 100 * KAS);
        let (pos, r) = facing(&w, None, &r0, &w.a, 0, &w.b, 2, 20 * KAS, n, P10);
        (pos, [Some(r.r), None])
    };
    let (pos, rs) = make();
    let s = part(&w, &pos, &[rs[0].as_ref().unwrap()], SIDE_B, 0, 5 * SC, x, T0);
    assert!(s.on.mark_end_right(&s.tk, &s.st.s.stater_key, &s.st.s.outs, s.st.s.held), "a part with nothing out, whatever the gain");
    let q = disputed(&w, &s, &w.a, 0);
    let (b, right) = answer_end(&w, &q, &s, None);
    assert!(right);
    w.stack_of("KpfBiAnswerWithdrawBehind", &ok("the end answered RIGHT", &b, &w.keys));
    let (s, af) = telescope(&w, &make, SIDE_B, 0, 5 * SC, x, T0, SIDE_B, 7 * P10 / 10);
    let before = s.r(SIDE_A).s;
    assert_eq!((af.pos.s.x.b_margin, af.pos.s.x.legs[0].size), (40 * KAS, 5 * SC));
    let r2 = &af.r(SIDE_A).s;
    assert_eq!((r2.held, r2.basis, r2.rows[0].net, r2.rows[0].entered, r2.floors()), (before.held - 20 * KAS, before.basis - 20 * KAS - 40 * KAS, 5 * SC, 40 * KAS, 2 * KAS), "RA long: the piece's 40 out of its basis and entries, its floors 5 % of 40");
}

/// Cell (b): A long 10 at 10 in the position with 30 KAS, B short behind W (100 KAS). At 8 B parts 4 units: the position
/// pays 20 out of A's margin into W; W takes the piece out at 8 (its row 10 to 6 units short, entries 80 to 48, basis -80
/// + 20 + 32, floors 4 to 2.4); and the part pays A its margin on the cut units (review IR19-2): of A's 10 KAS after the
/// 20 it lost, A keeps cut_scaled(10, 10, 4) = 6 and is paid 4 KAS at the apply (the mark's second entry, a flag-1
/// payment to A's key; W not touched by it), the position holding 24 KAS less. Then A closes at 7: W ends 4 poorer than
/// after a close alone at 7 (the cut units' move from 8 to 7, which W, short, would have gained), and A, over the part's
/// 4 and its close, 4 richer. And a side behind that lost parts too (B at 12: W pays A 20, then the cut: of A's 50, 30
/// kept and 20 paid to A), its own reserve's ask not staked (review IR17-1's class).
#[test]
fn cell_b_a_part_by_the_side_behind() {
    let w = world();
    let n = 10 * SC;
    let x = 8 * P10 / 10;
    let make = || {
        let r0 = open(&w, &w.b, 100 * KAS);
        let (pos, r) = facing(&w, None, &r0, &w.b, 0, &w.a, 1, 30 * KAS, n, P10);
        (pos, [None, Some(r.r)])
    };
    let (pos, _) = make();
    assert!(pos.s.parted_by(SIDE_B, PAY_MIN, 4 * SC, x, T0, pos.value as i64, None).is_err(), "a side behind takes nothing out");
    let (s, af) = telescope(&w, &make, SIDE_B, 0, 4 * SC, x, T0, SIDE_A, 7 * P10 / 10);
    let before = s.r(SIDE_B).s;
    assert_eq!((s.m.paid, part_paid(10 * KAS, n, 4 * SC)), (4 * KAS, 4 * KAS), "A's margin on the cut units");
    assert_eq!(s.st.s.outs.list().len(), 2, "the position (flag 3) and A's payment");
    assert_eq!(s.st.s.outs.list()[1], Out { key: true, to: xk(&w.a), value: 4 * KAS }, "a flag-1 payment to A's key");
    assert_eq!(paid_to(&af.sg, &xk(&w.a)), 4 * KAS, "A paid at the part's apply");
    assert_eq!((af.pos.s.x.a_margin, af.pos.s.x.legs[0].size, af.pos.value as i64), (6 * KAS, 6 * SC, pos.value as i64 - 24 * KAS), "A's margin paid 20 into W and 4 to A");
    let r2 = &af.r(SIDE_B).s;
    assert_eq!((r2.held, r2.basis, r2.rows[0].net, r2.rows[0].gross, r2.rows[0].entered, r2.floors()), (before.held + 20 * KAS, before.basis + 20 * KAS + 32 * KAS, -6 * SC, 6 * SC, 48 * KAS, 24 * KAS / 10), "W: not touched by A's payment");
    // A side behind that lost: B at 12 cuts 4; its own reserve pays A 20; of A's 50, 30 kept and 20 paid to A.
    let (pos, rs) = make();
    let s = part(&w, &pos, &[rs[1].as_ref().unwrap()], SIDE_B, 0, 4 * SC, 12 * P10 / 10, T0);
    assert_eq!(s.st.s.bond, pos.s.bond_of_end(KIND_POSITION_WITHDRAW, SIDE_B, SIDE_B, 20 * KAS, &xk(&w.b)), "its own reserve's ask is not staked (review IR17-1's class)");
    assert_eq!(s.m.paid, 20 * KAS, "50 less cut_scaled(50, 10, 4) = 30");
    let af = applied(&w, &s);
    assert!(af.ma.whole, "{:?}", af.ma.why);
    assert_eq!((af.pos.s.x.a_margin, af.pos.s.x.legs[0].size, af.pos.value as i64), (30 * KAS, 6 * SC, pos.value as i64), "W's 20 in, A's 20 out");
    assert_eq!(paid_to(&af.sg, &xk(&w.a)), 20 * KAS);
    floors_kept(&af.r(SIDE_B).s);
}

/// Cell (c): A long 10 at 10 behind RA, B short behind RB (200 KAS each). At 12 A parts 4: RB pays RA 20, and both take
/// the piece out at 12 (each row 6 units, entries 72, floors 3.6; RA's basis less 48, RB's more). Then B closes at 13:
/// each reserve ends 4 off a close alone at 13 (RA poorer, RB richer). Again with B the stater at 7 (it won 30; RA
/// pays), A closing at 6. With a fee the long pays (50 bp a day), ten days on: A's gain 20 less 5; RA, which pays the
/// fee, has the piece's bound (30 days of the fee on 4 units: 6 KAS) out of its floors and its basis.
#[test]
fn cell_c_both_behind_parts() {
    let w = world();
    let n = 10 * SC;
    let x = 12 * P10 / 10;
    let make = |k: Option<i64>, h: i64| {
        let (pos, ra, rb) = both(&w, k, h, h, n, P10);
        (pos, [Some(ra.r), Some(rb.r)])
    };
    let (s, af) = telescope(&w, &|| make(None, 200 * KAS), SIDE_A, 0, 4 * SC, x, T0, SIDE_B, 13 * P10 / 10);
    let (a0, b0) = (s.r(SIDE_A).s, s.r(SIDE_B).s);
    assert_eq!(af.ma.moved + af.settled_moved, 0, "what the one pays the other is paid");
    let (a1, b1) = (&af.r(SIDE_A).s, &af.r(SIDE_B).s);
    assert_eq!((a1.held, b1.held), (a0.held + 20 * KAS, b0.held - 20 * KAS));
    assert_eq!((a1.rows[0].net, a1.rows[0].gross, b1.rows[0].net, b1.rows[0].gross), (6 * SC, 6 * SC, -6 * SC, 6 * SC), "both rows lose the piece");
    assert_eq!((a1.rows[0].entered, b1.rows[0].entered), (72 * KAS, 72 * KAS));
    assert_eq!((a1.basis, b1.basis), (a0.basis + 20 * KAS - 48 * KAS, b0.basis - 20 * KAS + 48 * KAS), "each basis by its gain and the piece's 48");
    assert_eq!((a1.floors(), b1.floors()), (36 * KAS / 10, 36 * KAS / 10));
    assert_eq!((af.pos.s.x.legs[0].size, af.pos.value, af.pos.s.x.a_margin, af.pos.s.x.b_margin), (6 * SC, s.st.s.held as u64, 0, 0), "nothing moves in the position but the leg");
    // B the stater, at 7 (it won 30): RA pays, both take the piece out at 7.
    let (s, af) = telescope(&w, &|| make(None, 200 * KAS), SIDE_B, 0, 3 * SC, 7 * P10 / 10, T0, SIDE_A, 6 * P10 / 10);
    let (a0, b0) = (s.r(SIDE_A).s, s.r(SIDE_B).s);
    assert_eq!((af.r(SIDE_A).s.held, af.r(SIDE_B).s.held), (a0.held - 30 * KAS, b0.held + 30 * KAS));
    assert_eq!((af.r(SIDE_A).s.rows[0].gross, af.r(SIDE_B).s.rows[0].gross), (7 * SC, 7 * SC));
    // A fee leg the long pays.
    let t10 = CLOCK + 10 * DAY;
    let (s, af) = telescope(&w, &|| make(Some(5_000), 300 * KAS), SIDE_A, 0, 4 * SC, x, t10, SIDE_B, x);
    assert_eq!(s.tk.rows[0].gain, 15 * KAS, "A's gain: 20 by the price, less 5 of fee");
    let (a0, b0) = (s.r(SIDE_A).s, s.r(SIDE_B).s);
    assert_eq!(a0.floors(), 5 * KAS + 15 * KAS, "RA's floor: 5 % and the bound of 30 days of 0.5 KAS");
    let (a1, b1) = (&af.r(SIDE_A).s, &af.r(SIDE_B).s);
    assert_eq!((a1.floors(), b1.floors()), (36 * KAS / 10 + 15 * KAS - 6 * KAS, 36 * KAS / 10), "RA's floors: 5 % of 72 and the bound less the piece's; RB's 5 % of 72");
    assert_eq!(a1.basis, a0.basis + 20 * KAS - 48 * KAS - 6 * KAS, "RA's basis: the price's gain, the piece's 48 and its bound out");
    assert_eq!((a1.held, b1.held), (a0.held + 15 * KAS, b0.held - 15 * KAS));
    assert_eq!(af.pos.s.x.fee_of(0).unwrap().from, CLOCK + 10 * DAY, "the clock moved by the ten days' ticks");
}

/// Fee legs with one side behind (cells a and b): R behind B pays the fee the short pays (k -5,000), A long in the
/// position parts 4 at 12 ten days on (A's gain 20 and 5 of fee: R pays 25); R's floors lose the piece's 5 % and its
/// bound (6 KAS), its basis the piece's notional and its bound. B behind W paid the fee the long pays (k 5,000): B parts
/// at 8 (its gain 20 and 5 of fee from A's margin); W pays no fee, no bound moves; A, in the position, is paid its margin
/// on the cut units at the apply (review IR19-2): of its 40 less 25, 15, it keeps cut_scaled(15, 10, 4) = 9 and is paid 6.
#[test]
fn fee_legs_with_one_side_behind() {
    let w = world();
    let n = 10 * SC;
    let t10 = CLOCK + 10 * DAY;
    let r0 = open(&w, &w.b, 300 * KAS);
    let (pos, r) = facing(&w, Some(-5_000), &r0, &w.b, 0, &w.a, 1, 10 * KAS, n, P10);
    let s = part(&w, &pos, &[&r.r], SIDE_A, 0, 4 * SC, 12 * P10 / 10, t10);
    assert_eq!(s.tk.rows[0].gain, 25 * KAS);
    let before = s.r(SIDE_B).s;
    assert_eq!(before.floors(), 5 * KAS + 15 * KAS);
    let af = applied(&w, &s);
    assert!(af.ma.whole, "{:?}", af.ma.why);
    let r2 = &af.r(SIDE_B).s;
    assert_eq!((r2.held, r2.floors()), (before.held - 25 * KAS, 36 * KAS / 10 + 15 * KAS - 6 * KAS));
    assert_eq!(r2.basis, before.basis - 20 * KAS + 48 * KAS - 6 * KAS, "R short: the price's gain, the piece's 48 back, its bound out");
    floors_kept(r2);
    let (rs, _) = closed(&w, &af.pos, &[af.r(SIDE_B)], SIDE_A, 12 * P10 / 10, t10 + 2_700);
    emptied(&rs[1].as_ref().unwrap().s);
    // B behind W is paid the fee.
    let r0 = open(&w, &w.b, 300 * KAS);
    let (pos, r) = facing(&w, Some(5_000), &r0, &w.b, 0, &w.a, 1, 40 * KAS, n, P10);
    let s = part(&w, &pos, &[&r.r], SIDE_B, 0, 4 * SC, 8 * P10 / 10, t10);
    let before = s.r(SIDE_B).s;
    assert_eq!(s.m.paid, 6 * KAS, "A's margin on the cut units");
    let af = applied(&w, &s);
    assert!(af.ma.whole, "{:?}", af.ma.why);
    assert_eq!((af.pos.s.x.a_margin, paid_to(&af.sg, &xk(&w.a)), af.pos.value as i64), (9 * KAS, 6 * KAS, pos.value as i64 - 25 * KAS - 6 * KAS), "A keeps 9, paid 6");
    let r2 = &af.r(SIDE_B).s;
    assert_eq!((r2.held, r2.floors()), (before.held + 25 * KAS, 24 * KAS / 10), "W paid the fee: no bound");
    floors_kept(r2);
}

// ---------------------------------------------------------------- a sompi off

/// Every line of the apply a sompi or a unit off is refused (cell a: the reserve's held, basis, floors, row's units,
/// gross and entries; the position's and the reserve's outputs), and of the companion's (cell c: the receiving reserve's
/// numbers and output).
#[test]
fn every_line_a_sompi_off_is_refused() {
    let w = world();
    let n = 10 * SC;
    let r0 = open(&w, &w.b, 100 * KAS);
    let (pos, r) = facing(&w, None, &r0, &w.b, 0, &w.a, 1, 10 * KAS, n, P10);
    let s = part(&w, &pos, &[&r.r], SIDE_A, 0, 4 * SC, 12 * P10 / 10, T0);
    let rq = s.r(SIDE_B).clone();
    let f = coin(&w.f, w.k());
    let (b, ma) = eb::apply_mark_behind(&w.lib, &s.st, &s.on, &s.tk, &rq, &w.script("KpfBiApplyWithdrawBehind"), w.payer(&w.f, &f)).expect("an apply");
    assert!(ma.whole);
    ok("the apply as the model writes it", &b, &w.keys);
    refused("the position's output a sompi less", &output_moved(&b, 0, -1), &w.keys);
    refused("the reserve's output a sompi less", &output_moved(&b, 2, -1), &w.keys);
    let off = |what: &str, g: &dyn Fn(&mut Reserve)| {
        let mut m2 = ma.clone();
        g(&mut m2.reserve);
        let f = coin(&w.f, w.k());
        let b2 = eb::apply_mark_behind_as(&w.lib, &s.st, &s.on, &s.tk, &rq, &w.script("KpfBiApplyWithdrawBehind"), &m2, w.payer(&w.f, &f)).expect("built");
        refused(what, &b2, &w.keys);
    };
    for d in [-1i64, 1] {
        off("the reserve's held a sompi off", &|r| r.held += d);
        off("the reserve's basis a sompi off", &|r| r.basis += d);
        off("the reserve's floors a sompi off", &|r| *r = r.with_floors(r.floors() + d));
        off("the row's units a unit off", &|r| r.rows[0].net += d);
        off("the row's gross a unit off", &|r| r.rows[0].gross += d);
        off("the row's entries a sompi off", &|r| r.rows[0].entered += d);
    }
    off("the piece left in the row", &|r| {
        r.rows[0].net -= 4 * SC;
        r.rows[0].gross += 4 * SC;
    });
    // The companion (cell c): the receiving reserve.
    let (pos, ra, rb) = both(&w, None, 200 * KAS, 200 * KAS, n, P10);
    let s = part(&w, &pos, &[&ra.r, &rb.r], SIDE_A, 0, 4 * SC, 12 * P10 / 10, T0);
    let f = coin(&w.f, w.k());
    let (b, mb) = eb::apply_mark_both(&w.lib, &s.st, &s.on, &s.tk, s.r(SIDE_A), s.r(SIDE_B), &w.script("KpfBiApplyWithdrawBehind"), &w.script("KpfResSettleBilateral"), w.payer(&w.f, &f)).expect("an apply");
    assert!(mb.ma.whole);
    ok("the apply of both as the model writes it", &b, &w.keys);
    refused("the receiving reserve's output a sompi less", &output_moved(&b, 4, -1), &w.keys);
    let (rp, rw) = (s.r(SIDE_B).clone(), s.r(SIDE_A).clone());
    let off = |what: &str, g: &dyn Fn(&mut Reserve)| {
        let mut m2 = mb.clone();
        g(&mut m2.settled);
        let f = coin(&w.f, w.k());
        let b2 = eb::apply_mark_both_as(&w.lib, &s.st, &s.on, &s.tk, &rp, &rw, &w.script("KpfBiApplyWithdrawBehind"), &w.script("KpfResSettleBilateral"), &m2, w.payer(&w.f, &f)).expect("built");
        refused(what, &b2, &w.keys);
    };
    for d in [-1i64, 1] {
        off("the receiving reserve's held a sompi off", &|r| r.held += d);
        off("the receiving reserve's basis a sompi off", &|r| r.basis += d);
        off("the receiving reserve's floors a sompi off", &|r| *r = r.with_floors(r.floors() + d));
        off("the receiving row's units a unit off", &|r| r.rows[0].net += d);
        off("the receiving row's gross a unit off", &|r| r.rows[0].gross += d);
        off("the receiving row's entries a sompi off", &|r| r.rows[0].entered += d);
    }
    off("the piece left in the receiving reserve", &|r| {
        r.rows[0].net += 4 * SC;
        r.rows[0].gross += 4 * SC;
    });
}

// ---------------------------------------------------------------- the cut's edges

/// The cut's edges: the least cut and n - 1 stated and applied; a base unit below the least, one base unit, n (a close),
/// n + 1 and -1 refused by `KpfBiStateBehind`; a cut whose form shows the root in place of the leg refused; the counter
/// margins scaled up (A's 7 KAS of 10 units cut by 3 of them: 4.9 exactly; cut by 1 base unit: a sompi less only where
/// the product rounds).
///
/// The least (review IR19-3), as a mark has a least gain: `u * 10,000 >= n g`, of a 10-unit leg at the tolerance of
/// 50 bp 5,000,000 base units (0.05 of a unit), worth 0.6 KAS at 12, above the least worth of a piece, 0.2 KAS.
/// A parts here, in the position (cell a): nothing is paid to B, behind.
#[test]
fn the_cuts_edges() {
    let w = world();
    let n = 10 * SC;
    let x = 12 * P10 / 10;
    let least = n * terms().g_bps / 10_000;
    assert_eq!((least, worth(least, x, SC)), (5_000_000, 60_000_000), "the least cut, and its piece's worth at 12");
    for u in [least, n - 1] {
        let r0 = open(&w, &w.b, 100 * KAS);
        let (pos, r) = facing(&w, None, &r0, &w.b, 0, &w.a, 1, 10 * KAS, n, P10);
        let s = part(&w, &pos, &[&r.r], SIDE_A, 0, u, x, T0);
        assert_eq!((s.m.paid, s.st.s.outs.list().len()), (0, 1), "{u}: a part by the side in the position pays nobody else: the one output");
        let af = applied(&w, &s);
        assert!(af.ma.whole, "{u}: {:?}", af.ma.why);
        assert_eq!(af.pos.s.x.legs[0].size, n - u);
        assert_eq!(af.r(SIDE_B).s.rows[0].gross, n - u);
        floors_kept(&af.r(SIDE_B).s);
        assert_eq!(af.pos.s.x.b_counter_margin, cut_scaled(pos.s.x.b_counter_margin, worth(n, x, SC), worth(u, x, SC)), "scaled up, by the notional that stays (docs/DESIGN-LAYOUT-W3.md, 3.1)");
    }
    let r0 = open(&w, &w.b, 100 * KAS);
    let (pos, r) = facing(&w, None, &r0, &w.b, 0, &w.a, 1, 10 * KAS, n, P10);
    // Below the least: refused by the model; stated as the builder writes a part (R shown: it asks R 20, beyond what the
    // position holds), refused by `KpfBiStateBehind` for the least alone, the least itself taken.
    for u in [least - 1, 1] {
        let e = pos.s.parted_by(SIDE_A, 0, u, x, T0, pos.value as i64, Some(&r.r.s)).expect_err("below the least");
        assert!(e.to_string().contains("IR19-3"), "{u}: {e}");
        let rows = pos.s.x.trace_without_at(&[x], 0, T0);
        let (b, _) = forged(&w, &pos, &[&r.r], SIDE_A, 0, u, rows, T0, true);
        refused(&format!("KpfBiStateBehind of a cut of {u} of {n}, below the least"), &b, &w.keys);
    }
    let rows = pos.s.x.trace_without_at(&[x], 0, T0);
    ok("the least, forged alike", &forged(&w, &pos, &[&r.r], SIDE_A, 0, least, rows, T0, true).0, &w.keys);
    for u in [n, n + 1, -1] {
        assert!(pos.s.parted_by(SIDE_A, 0, u, x, T0, pos.value as i64, None).is_err(), "the model states no part of {u}");
        let rows = pos.s.x.trace_without_at(&[x], 0, T0);
        let (b, _) = forged(&w, &pos, &[&r.r], SIDE_A, 0, u, rows, T0, false);
        refused(&format!("KpfBiStateBehind of a cut of {u} of {n}"), &b, &w.keys);
    }
    // A cut with the leg shown in place of the root: no statement shows a leg since the statement layout
    // (docs/DESIGN-LAYOUT-W3.md, 3.1; review IR19-1 by construction).
    let rows = pos.s.x.trace_without_at(&[x], 0, T0);
    let (b, s) = forged(&w, &pos, &[&r.r], SIDE_A, 0, 4 * SC, rows, T0, true);
    ok("a part as the builder writes it (R shown: it asks R 20, beyond what the position holds)", &b, &w.keys);
    // (The form is the statement's eleventh argument: the terms and the root, here the terms and the leg, 201 bytes.)
    let leg_form = [s.on.x.terms(), s.on.x.leg_bytes_at(0)].concat();
    refused("a part whose form shows the leg, not the root", &with_arg(&b, 1, 10, bv(&leg_form)), &w.keys);
    // A part's statement read as a mark (no cut said): its outputs are a part's, not a mark's.
    let b2 = eb::state_behind_shown(&w.lib, &pos, &w.script("KpfBiStateBehind"), &s.st.s, &PosWithdraw::of_cut(SIDE_A, 0, s.tk.rows.clone(), 0, 0, 0).said(), s.m.behind, 20 * KAS, Some(&r.r), w.payer(&w.a, &coin(&w.a, w.k()))).expect("built");
    refused("a mark whose said cuts nothing, its outputs a part's", &b2, &w.keys);
    // Ask scaling: 7 KAS of 10 units, 3 cut: 4.9 exactly; above 2^31 units the split's rounding (P1's rule).
    assert_eq!(cut_scaled(7 * KAS, n, 3 * SC), 49 * KAS / 10);
    assert_eq!(cut_scaled(7 * KAS, n, 1), 7 * KAS - 0, "a base unit cut of 10 units: 0.7 sompi, rounded up to the asker");
}

// ---------------------------------------------------------------- lies

/// A lied part (3.4's book: A long 10 at 10 with 10 KAS against B behind R of 100 KAS; the truth 10, the lie 13): its
/// price disputed and answered WRONG with the committee's citation (the bond 6 KAS back to nobody's but the disputer).
/// The table run at the engine: each part applied undisputed, A taking out all above its floor on what stays, then B
/// liquidating what stays at 10: what A nets, against the lied close's 30, never past it.
#[test]
fn a_lied_part_is_answered_wrong_and_nets_no_more_than_a_lied_close() {
    let w = world();
    let n = 10 * SC;
    let lie = 13 * P10 / 10;
    let r0 = open(&w, &w.b, 100 * KAS);
    let (pos, r) = facing(&w, None, &r0, &w.b, 0, &w.a, 1, 10 * KAS, n, P10);
    let s = part(&w, &pos, &[&r.r], SIDE_A, pos.s.mark_max_cut(SIDE_A, lie, T0, 5 * SC), 5 * SC, lie, T0);
    assert_eq!(s.st.s.bond, 6 * KAS, "twice the 30 it asks of R at the bond rate, R shown");
    let q = disputed(&w, &s, &w.b, 2);
    let cited = w.cited(P10);
    let f = coin(&w.c, w.k());
    let (b, right) = eb::answer_price_behind(&w.lib, &q, &s.on, &s.tk, &w.script(eb::price_twin_of(&s.on, 0)), (&w.script("KpfPriceCite"), &cited), xk(&w.c), w.payer(&w.c, &f), None).expect("an answer");
    assert!(!right, "a price 30 % in the stater's favour is WRONG");
    let sg = ok("the lie answered", &b, &w.keys);
    assert_eq!(sg.tx.outputs[0].script_public_key, hash_spk(&w.lib, &s.on.hash()), "the position again, as the statement bound it");
    assert!(paid_to(&sg, &xk(&w.b)) >= s.st.s.bond, "the disputer's bond back");
    // The table: units left, A's floor at 13 on them, what A nets.
    let mut lines = vec![];
    for left in [n, 5 * SC, 2 * SC, SC, 1] {
        let u = n - left;
        let r0 = open(&w, &w.b, 100 * KAS);
        let (pos, r) = facing(&w, None, &r0, &w.b, 0, &w.a, 1, 10 * KAS, n, P10);
        let out = pos.s.mark_max_cut(SIDE_A, lie, T0, u);
        let s = part(&w, &pos, &[&r.r], SIDE_A, out, u, lie, T0);
        let af = applied(&w, &s);
        assert!(af.ma.whole, "{:?}", af.ma.why);
        // B liquidates what stays at the truth: A below its line.
        let t1 = T0 + 2_700;
        let f = coin(&w.b, w.k());
        let (b, st, _, e) = eb::end_behind_at(&w.lib, &af.pos, &w.script("KpfBiStateBehind"), KIND_POSITION_LIQUIDATE, SIDE_A, &[P10], t1, w.payer(&w.b, &f)).expect("a liquidation of what stays");
        let sg = ok("the liquidation stated", &b, &w.keys);
        let live = nth(&sg, 0, st, t1 as u64 + 10);
        let f = coin(&w.f, w.k());
        let sa = ok("the liquidation applied", &tb::bilateral_apply(&w.lib, &live, &w.script("KpfStmtApply"), w.payer(&w.f, &f)).expect("applied"), &w.keys);
        let back = e.due.filter(|(k, _)| *k == xk(&w.a)).map(|d| d.1).unwrap_or(0);
        assert_eq!(paid_to(&sa, &xk(&w.a)), back);
        let net = out + back - 10 * KAS;
        let be = net as f64 / (net + s.st.s.bond) as f64;
        lines.push((left, out, back, net, s.st.s.bond, be));
        assert!(net < 30 * KAS, "a lied part nets less than a lied close's 30 ({left} left: {net})");
        assert!(be < 30.0 / 36.0, "its break-even below a lied close's 0.833");
    }
    for (left, out, back, net, bond, be) in &lines {
        println!("units left {left}: out {out}, back {back}, net {net}, bond {bond}, break-even {be:.4}");
    }
    assert_eq!(lines[0].3, 2_285 * KAS / 100, "no cut: 22.85 (3.4)");
    assert_eq!(lines[1].3, 30 * KAS - 3_575 * KAS / 1_000, "5 left: 26.425");
    assert_eq!(lines[3].3, 30 * KAS - 715 * KAS / 1_000, "1 left: 29.285");
    assert_eq!(lines[4].3, 30 * KAS - 1, "one base unit left: a sompi short of a lied close's 30");
}

// ---------------------------------------------------------------- the stater's line (review IR16-1)

/// Review IR16-1 on this form. A long 10 at 10 in the position with 5 KAS (the counter margin B asked) against B behind
/// R. At 9.5 A's due is 0 (5 less 5), its line 4.275: below it. Its part of 5 units with nothing out is refused by the
/// model, stated by hand, taken by `KpfBiStateBehind`, disputed at its end and answered WRONG (RIGHT refused). At A's
/// line exactly the part is RIGHT, a sompi of price past it WRONG. A plain mark that takes nothing out could be stated
/// below the line only where a fee the side pays nets a large gain by the price: A long pays 50 bp a day, the price
/// doubled after 195 days: its gain 2.5 KAS, its due 7.5 below its line of 9: WRONG now.
#[test]
fn a_stater_below_its_line_is_answered_wrong() {
    let w = world();
    let n = 10 * SC;
    let r0 = open(&w, &w.b, 100 * KAS);
    let (pos, r) = facing(&w, None, &r0, &w.b, 0, &w.a, 1, 5 * KAS, n, P10);
    let x = 95 * P10 / 100;
    assert!(pos.s.parted_by(SIDE_A, 0, 5 * SC, x, T0, pos.value as i64, None).is_err(), "the model refuses a part of a side below its line");
    let rows = pos.s.x.trace_without_at(&[x], 0, T0);
    let (b, s) = forged(&w, &pos, &[&r.r], SIDE_A, 0, 5 * SC, rows, T0, false);
    ok("the part stated (KpfBiStateBehind does not read the line)", &b, &w.keys);
    assert!(!s.on.mark_end_right(&s.tk, &s.st.s.stater_key, &s.st.s.outs, s.st.s.held));
    let q = disputed(&w, &s, &w.b, 0);
    let (b, right) = answer_end(&w, &q, &s, None);
    assert!(!right);
    let sg = ok("the part of a side below its line answered WRONG", &b, &w.keys);
    w.stack_of("KpfBiAnswerWithdrawBehind", &sg);
    assert_eq!(sg.tx.outputs[0].script_public_key, hash_spk(&w.lib, &s.on.hash()), "the position again: B liquidates it");
    let (b, _) = answer_end(&w, &q, &s, Some(true));
    refused("answered RIGHT", &b, &w.keys);
    // A's line to the sompi: the due 5 + 10 (p - 10) against 4.5 % of 10 p, rounded up.
    // (A's due 5 + 10 (p - 10) KAS against 4.5 % of 10 p: at p = 95 / 9.55, about 9.947644 KAS; searched to the sompi.)
    let line = 994_764_398;
    let mut p = 0;
    for c in (line - 3)..(line + 4) {
        let row = pos.s.x.trace_without_at(&[c], 0, T0)[0];
        let due = 5 * KAS + row.gain;
        if due >= pos.s.mark_line(SIDE_A, &row) && p == 0 {
            p = c;
        }
    }
    assert!(p > 0, "A's line found near {line}");
    for (c, want) in [(p, true), (p - 1, false)] {
        let rows = pos.s.x.trace_without_at(&[c], 0, T0);
        let (b, s) = forged(&w, &pos, &[&r.r], SIDE_A, 0, 5 * SC, rows, T0, false);
        ok("stated", &b, &w.keys);
        assert_eq!(s.on.mark_end_right(&s.tk, &s.st.s.stater_key, &s.st.s.outs, s.st.s.held), want, "at {c}");
        let q = disputed(&w, &s, &w.b, 0);
        let (b, right) = answer_end(&w, &q, &s, None);
        assert_eq!(right, want);
        ok(if want { "at the line: RIGHT" } else { "a sompi of price past it: WRONG" }, &b, &w.keys);
        println!("A's part with nothing out at {c}: {}", if want { "RIGHT" } else { "WRONG" });
    }
    // The plain mark's corner: a fee the long pays (50 bp a day), the price doubled, 195 days on.
    let r0 = open(&w, &w.b, 400 * KAS);
    let (pos, r) = facing(&w, Some(5_000), &r0, &w.b, 0, &w.a, 1, 5 * KAS, n, P10);
    let t = CLOCK + 195 * DAY;
    let x = 2 * P10;
    let rows = pos.s.x.trace_without_at(&[x], 0, t);
    assert_eq!(rows[0].gain, 100 * KAS - 975 * KAS / 10, "A's gain: 100 by the price less 97.5 of fee");
    assert!(pos.s.marked_by(SIDE_A, 0, x, t, pos.value as i64, None).is_err(), "the model refuses the plain mark of a side below its line");
    let (b, s) = forged(&w, &pos, &[&r.r], SIDE_A, 0, 0, rows, t, false);
    ok("the plain mark stated", &b, &w.keys);
    let q = disputed(&w, &s, &w.b, 0);
    let (b, right) = answer_end(&w, &q, &s, None);
    assert!(!right, "a settle of 2.5 KAS by a side whose due 7.5 is below its line of 9: WRONG");
    ok("the plain mark below the line answered WRONG", &b, &w.keys);
}

// ---------------------------------------------------------------- given back

/// The paying reserve failing the test gives the part back as a mark is (the stater's time `t0 + 701`, the reserve as it
/// was, the bond back), and the side closes whole at the next grid time. R of 22 KAS behind B against A long 10 at 10:
/// at 12 R would pay 20 and keep 6 of floors (a mark: given back) or 3.6 with 4 units cut (a part: 22 - 20 - 3.6 below
/// nothing: given back); R of 24: the mark is given back, the part of 4 applied (24 - 20 - 3.6 = 0.4).
#[test]
fn the_paying_reserve_failing_gives_the_part_back() {
    let w = world();
    let n = 10 * SC;
    let x = 12 * P10 / 10;
    let r0 = open(&w, &w.b, 22 * KAS);
    let (pos, r) = facing(&w, None, &r0, &w.b, 0, &w.a, 1, 10 * KAS, n, P10);
    let s = part(&w, &pos, &[&r.r], SIDE_A, 0, 4 * SC, x, T0);
    let rq = s.r(SIDE_B).s;
    let af = applied(&w, &s);
    assert!(!af.ma.whole, "given back");
    assert_eq!(af.pos.s, mark_given_back(&s.on, SIDE_A, T0), "the position as bound, the stater's time t0 + 701");
    assert_eq!(af.pos.s.x.time_of(SIDE_A), Some(T0 + 701));
    assert_eq!(af.r(SIDE_B).s, rq, "the reserve as it was");
    // A closes whole at the next grid time.
    let (rs, _) = closed(&w, &af.pos, &[af.r(SIDE_B)], SIDE_A, x, T0 + 800);
    floors_kept(&rs[1].as_ref().unwrap().s);
    // R of 24: the mark given back, the part applied.
    let r0 = open(&w, &w.b, 24 * KAS);
    let (pos, r) = facing(&w, None, &r0, &w.b, 0, &w.a, 1, 10 * KAS, n, P10);
    let s = part(&w, &pos, &[&r.r], SIDE_A, 0, 0, x, T0);
    assert!(!applied(&w, &s).ma.whole, "the mark given back: 24 - 20 - 6 below nothing");
    let s = part(&w, &pos, &[&r.r], SIDE_A, 0, 4 * SC, x, T0 + 800);
    let af = applied(&w, &s);
    assert!(af.ma.whole, "the part applied: the piece's floor out first ({:?})", af.ma.why);
    assert_eq!(af.r(SIDE_B).s.held - af.r(SIDE_B).s.floors(), 4 * KAS / 10);
    floors_kept(&af.r(SIDE_B).s);
}

// ---------------------------------------------------------------- at random

/// The model on random books of every cell (6,000): a leg of random size and entry, with a fee or without (either side
/// paying it, up to 200 days owed), each reserve with up to three other rows of other markets on either side, parted at a
/// random price by a random cut (sometimes none). Wherever a part applies, every reserve behind holds what it owes and
/// its floors after it (`held - owed >= F`), its row of the leg has lost exactly the cut units, and what the one pays
/// the other is paid (cell c); a reserve's floors are never below the floor of what stays at its new entry.
#[test]
fn random_books_keep_their_floors() {
    let w = world();
    let tpl = w.tpl();
    let mut seed: u64 = 0x9a27_5eed_11c3;
    let mut next = |m: u64| {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        seed % m
    };
    let (mut applied_n, mut back_n, mut refused_n) = (0, 0, 0);
    let side_of = |n: u64| if n == 0 { SIDE_A } else { SIDE_B };
    for _ in 0..6_000 {
        let size = (2 + next(20) as i64) * SC + next(SC as u64) as i64;
        let e = (5 + next(20) as i64) * P10 / 10 + next(1_000) as i64;
        let l = XLeg { entry: e, ..tpl.leg(size, e) };
        let fee = match next(3) {
            0 => None,
            _ => Some(HoldingFee { fee: (next(2_000) as i64 - 1_000) * 1_000 + 1, from: CLOCK }),
        };
        let t0 = CLOCK + next(200) as i64 * DAY;
        let u = if next(5) == 0 { 0 } else { 1 + next((size - 1) as u64) as i64 };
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
        // (The row's second chain has the leg cut: docs/DESIGN-LAYOUT-W3.md, 3.1.)
        let next_leg = match &fee {
            Some(f) => fee_leg_bytes(&XLeg { entry: e2, size: size - u, ..l }, Some(&f.paid_to(&l, t0).1)),
            None => kpf_protocol::thin::leg_bytes(&XLeg { entry: e2, size: size - u, ..l }),
        };
        let h = blake2b(&[&[0u8; 32][..], &next_leg].concat());
        let (r, wr) = (rs[(qr - 1) as usize], rs[(qw - 1) as usize]);
        let stays = |x: &Reserve, s: i64| floor_in(&x.t, s, &XLeg { size: size - u, entry: e2, ..l }, fee.map(|f| f.paid_to(&l, t0).1).as_ref()).unwrap();
        // One side behind (cell a or b: the paying reserve alone), and both (cell c).
        match mark_test_cut(&r, qr, &l, fee.as_ref(), t0, 0, e2, ga, &h, u) {
            Ok((ra, gq)) => {
                floors_kept(&ra);
                assert_eq!((r.rows[0].gross - ra.rows[0].gross, (r.rows[0].net - ra.rows[0].net).abs()), (u, u), "the paying reserve's row lost the cut");
                assert!(ra.floors() >= stays(&ra, qr), "its floors hold what stays");
                match mark_settle_cut(&wr, qw, &l, fee.as_ref(), t0, 0, e2, u) {
                    Ok((wa, gw)) => {
                        applied_n += 1;
                        floors_kept(&wa);
                        assert_eq!(gq + gw, 0, "what the one pays the other is paid");
                        assert_eq!(wr.rows[0].gross - wa.rows[0].gross, u, "the receiving reserve's row lost the cut");
                        assert!(wa.floors() >= stays(&wa, qw), "its floors hold what stays");
                    }
                    Err(_) => refused_n += 1,
                }
            }
            Err(_) => back_n += 1,
        }
        // The receiving reserve alone, as a one-side-behind cell's reserve that is paid.
        if let Ok((wa, _)) = mark_test_cut(&wr, qw, &l, fee.as_ref(), t0, 0, e2, ga, &h, u) {
            floors_kept(&wa);
        }
    }
    println!("random books of parts: {applied_n} applied, {back_n} given back, {refused_n} refused by the receiving reserve");
    assert!(applied_n > 1_000 && back_n > 100, "{applied_n} {back_n}");
}

// ---------------------------------------------------------------- sizes and stacks

/// The four scripts' bytes, as the manifest pins them; the deepest stack each asked over this test's paths (a part of
/// each cell, with a fee and without, applied and given back, its end answered), pinned, each within the budget of 230;
/// the mass of a part's statement and of its apply of one reserve and of two.
#[test]
fn sizes_and_stacks() {
    for (name, len) in [("KpfBiStateBehind", STATE_LEN), ("KpfBiAnswerWithdrawBehind", ANSWER_LEN), ("KpfBiApplyWithdrawBehind", APPLY_LEN), ("KpfResSettleBilateral", SETTLE_LEN)] {
        let got = kpf_protocol::split::most_len(name);
        println!("{name}: {got} bytes");
        assert_eq!(got, len, "{name}'s size as pinned");
    }
    let w = world();
    let n = 10 * SC;
    let t10 = CLOCK + 10 * DAY;
    // Cell a with a fee beyond the floor, cell b, cell c with a fee, given back; each end answered.
    let r0 = open(&w, &w.b, 300 * KAS);
    let (pos, r) = facing(&w, Some(-5_000), &r0, &w.b, 0, &w.a, 1, 10 * KAS, n, P10);
    let s = part(&w, &pos, &[&r.r], SIDE_A, 0, 4 * SC, 12 * P10 / 10, t10);
    let q = disputed(&w, &s, &w.b, 0);
    let (b, _) = answer_end(&w, &q, &s, None);
    w.stack_of("KpfBiAnswerWithdrawBehind", &ok("an end answered", &b, &w.keys));
    let s = part(&w, &pos, &[&r.r], SIDE_A, PAY_MIN, 4 * SC, 12 * P10 / 10, t10);
    let af = applied(&w, &s);
    let m = &af.sg.mass;
    println!("a part's apply with one reserve: {} bytes, compute mass {}, transient mass {}, storage mass {}", m.size, m.compute, m.transient, m.storage);
    let r0 = open(&w, &w.b, 100 * KAS);
    let (pos, r) = facing(&w, None, &r0, &w.b, 0, &w.a, 1, 30 * KAS, n, P10);
    applied(&w, &part(&w, &pos, &[&r.r], SIDE_B, 0, 4 * SC, 8 * P10 / 10, T0));
    let (pos, ra, rb) = both(&w, Some(5_000), 300 * KAS, 300 * KAS, n, P10);
    let s = part(&w, &pos, &[&ra.r, &rb.r], SIDE_A, 0, 4 * SC, 12 * P10 / 10, t10);
    let q = disputed(&w, &s, &w.b, 0);
    let (b, _) = answer_end(&w, &q, &s, None);
    w.stack_of("KpfBiAnswerWithdrawBehind", &ok("an end answered", &b, &w.keys));
    let af = applied(&w, &s);
    let m = &af.sg.mass;
    println!("a part's apply with both reserves: {} bytes, compute mass {}, transient mass {}, storage mass {}", m.size, m.compute, m.transient, m.storage);
    let (pos, ra, rb) = both(&w, None, 300 * KAS, 22 * KAS, n, P10);
    assert!(!applied(&w, &part(&w, &pos, &[&ra.r, &rb.r], SIDE_A, 0, 4 * SC, 12 * P10 / 10, T0)).ma.whole);
    let most = w.most.borrow().clone();
    println!("deepest stacks, of 244 (budget {BUDGET}): {most:?}");
    assert_eq!(most["KpfBiStateBehind"], STATE_STACK, "the statement's deepest stack, as pinned");
    assert_eq!(most["KpfBiAnswerWithdrawBehind"], ANSWER_STACK, "the end's deepest stack, as pinned");
    assert_eq!(most["KpfBiApplyWithdrawBehind"], APPLY_STACK, "the apply's deepest stack, as pinned");
    assert_eq!(most["KpfResSettleBilateral"], SETTLE_STACK, "the companion's deepest stack, as pinned");
}

// ---------------------------------------------------------------- build L (docs/DESIGN-LAYOUT-W3.md, 9.2)

/// The fee of every ticket of build L's tests here: 0.2 KAS.
const L_FEE: i64 = 20_000_000;

/// A ticket of `side` of `e` on leg 1, its low and high levels keeping `keep_lo` and `keep_hi` units, placed by the
/// side's key, holding 1 KAS.
fn ticket249(w: &W, e: &Either, side: i64, lo: i64, hi: i64, keep_lo: i64, keep_hi: i64) -> OLive<kpf_protocol::exit::ExitNote> {
    use kpf_protocol::exit;
    let hu = exit::ticket_h_249(e, side, 1, keep_lo, keep_hi).expect("the ticket's h");
    let note = exit::ExitNote { hu, key: e.x.key_of(side).unwrap(), side, lo, hi, after: 0, expiry: 0, fee: L_FEE, k: 1, keep_lo, keep_hi };
    note.check(exit::TICKET_VALUE_DEFAULT).expect("an exit note place takes");
    let n = w.k();
    let anchor: Anchor = OLive { s: (), value: KAS as u64, id: Some(w.oid), op: op(n), daa: 6_000 };
    let who = w.who_of(&note.key);
    let f = coin(who, n);
    let b = tb::bilateral_offer_place_as(&w.lib, &anchor, &w.script("KpfOfferPlaceBilateral"), &note.offer(), exit::TICKET_VALUE_DEFAULT as u64, w.payer(who, &f)).expect("a placement");
    let sg = ok("a ticket placed", &b, &w.keys);
    find(w, &sg, &note.hash(), note, 6_000)
}

/// A ticket's part stated by `by` (any key) at `x` of `t0`, the reserve the model shows shown: the statement and the
/// ticket written again.
fn ticket_part(w: &W, pos: &OLive<Either>, r: &[&OLive<Reserve>], nt: &OLive<kpf_protocol::exit::ExitNote>, x: i64, t0: i64, by: &Keypair) -> (Stated, OLive<kpf_protocol::exit::ExitNote>) {
    let rs = sides(&pos.s, r);
    let shown = pos.s.mark_shows(nt.s.side, x, t0, pos.value as i64).and_then(|s| rs[(s - 1) as usize].as_ref());
    let f = coin(by, w.k());
    let (b, st, tk, m) = eb::ticket_part_behind(&w.lib, pos, nt, &w.script("KpfBiStateBehind"), nt.s.side, x, t0, xk(by), shown, w.payer(by, &f)).expect("a ticket's part");
    let sg = ok("a ticket's part stated", &b, &w.keys);
    w.stack_of("KpfBiStateBehind", &sg);
    let on = pos.s.bound_by(KIND_POSITION_WITHDRAW, nt.s.side, t0, &xk(by));
    let shown_sid = shown.map(|s| s.s.sid);
    let again = |o: Option<OLive<Reserve>>| o.map(|o| if shown_sid == Some(o.s.sid) { find(w, &sg, &o.s.hash(), o.s, t0 as u64) } else { o });
    let [ra, rb] = rs.clone();
    let nt2 = find(w, &sg, &nt.s.hash(), nt.s, t0 as u64 + 10);
    (Stated { st: nth(&sg, 0, st, t0 as u64 + 10), tk, m, on, r: [again(ra), again(rb)] }, nt2)
}

/// The give-back fix (docs/DESIGN-LAYOUT-W3.md, 2.3 and 4.3): a stranger's part through A's ticket (A in the position,
/// long 10 at 10 with 10 KAS, R of 22 KAS behind B; the ticket keeps 5 at 10.50), stated at 12, is given back where R
/// fails the test, and writes no time: the position comes back as it was bound, A's time as it was, the ticket standing,
/// and A's own close passes at once (here at t0 + 700, where the part of A's own key, given back, writes t0 + 701).
#[test]
fn l_a_strangers_part_given_back_writes_no_time() {
    let w = world();
    let n = 10 * SC;
    let x = 12 * P10 / 10;
    let r0 = open(&w, &w.b, 22 * KAS);
    let (pos, r) = facing(&w, None, &r0, &w.b, 0, &w.a, 1, 10 * KAS, n, P10);
    let nt = ticket249(&w, &pos.s, SIDE_A, 0, 105 * P10 / 100, 0, 5 * SC);
    let (s, nt2) = ticket_part(&w, &pos, &[&r.r], &nt, x, T0, &w.c);
    assert_eq!(s.on, pos.s, "a stranger binds the position as it was");
    let af = applied(&w, &s);
    assert!(!af.ma.whole, "given back: R would not pay");
    assert_eq!(af.pos.s, pos.s, "given back as bound: no time written for a stranger");
    assert_eq!(paid_to(&af.sg, &xk(&w.c)), s.st.s.bond, "the stranger (C): its bond back, no fee (review IR14-1)");
    assert!(nt2.s.of_249(&af.pos.s), "the ticket stands");
    let (rs, _) = closed(&w, &af.pos, &[af.r(SIDE_B)], SIDE_A, x, T0 + 700);
    floors_kept(&rs[1].as_ref().unwrap().s);
    // A's own part, given back alike, writes A's time t0 + 701.
    let r0 = open(&w, &w.b, 22 * KAS);
    let (pos, r) = facing(&w, None, &r0, &w.b, 0, &w.a, 1, 10 * KAS, n, P10);
    let s = part(&w, &pos, &[&r.r], SIDE_A, 0, 5 * SC, x, T0);
    let af = applied(&w, &s);
    assert_eq!(af.pos.s.x.time_of(SIDE_A), Some(T0 + 701), "the side's own part given back writes its time");
}

/// A side parts through its ticket in every cell (docs/DESIGN-LAYOUT-W3.md, 4.1), the fee out of its margin where it is
/// in the position, out of its ticket's coins where it is behind (review A24C-4). Cell a: A in the position, long 10 at 10 with 10
/// KAS, B behind R of 100 KAS; A's ticket keeps 5 at 10.50; a stranger parts at 10.53: applied, the stranger paid the fee
/// and its bond, A's time as it was, the ticket standing. Cell b: B short behind R of 100 KAS, A long 10 at 10 with 10 KAS in the position; B's ticket keeps 5 at 9.50
/// (its take-profit, the low level); a stranger parts at 9.47: R is paid A's 5.3 KAS loss, A its margin
/// on the cut units (2.35 KAS), the stranger the fee and its bond; the ticket stands. Cell c: both behind 100 KAS; A's
/// ticket keeps 5 at 10.50; a stranger parts at 10.53: A's reserve, the receiving one, written by the companion, has the
/// 5.3 gain.
#[test]
fn l_a_side_behind_parts_through_its_ticket() {
    let w = world();
    let n = 10 * SC;
    // Cell a.
    let r0 = open(&w, &w.b, 100 * KAS);
    let (pos, r) = facing(&w, None, &r0, &w.b, 0, &w.a, 1, 10 * KAS, n, P10);
    let nt = ticket249(&w, &pos.s, SIDE_A, 0, 105 * P10 / 100, 0, 5 * SC);
    let (s, nt2) = ticket_part(&w, &pos, &[&r.r], &nt, 1_053 * P10 / 1_000, T0, &w.c);
    assert_eq!((s.tk.amount, s.tk.cut()), (L_FEE, 5 * SC));
    let af = applied(&w, &s);
    assert!(af.ma.whole, "{:?}", af.ma.why);
    assert_eq!(paid_to(&af.sg, &xk(&w.c)), L_FEE + s.st.s.bond, "the stranger: the fee and its bond");
    assert_eq!(af.pos.s.x.time_of(SIDE_A), pos.s.x.time_of(SIDE_A), "a stranger writes no time");
    floors_kept(&af.r(SIDE_B).s);
    assert!(nt2.s.of_249(&af.pos.s), "the ticket stands after the part");
    // Cell b.
    let r0 = open(&w, &w.b, 100 * KAS);
    let (pos, r) = facing(&w, None, &r0, &w.b, 0, &w.a, 1, 10 * KAS, n, P10);
    let nt = ticket249(&w, &pos.s, SIDE_B, 95 * P10 / 100, 0, 5 * SC, 0);
    let x = 947 * P10 / 1_000;
    let (s, nt2) = ticket_part(&w, &pos, &[&r.r], &nt, x, T0, &w.c);
    assert_eq!((s.tk.amount, s.tk.cut(), s.m.paid), (L_FEE, 5 * SC, 235_000_000), "the fee the amount; A paid its margin on the cut units");
    let af = applied(&w, &s);
    assert!(af.ma.whole, "{:?}", af.ma.why);
    assert_eq!(af.ma.moved, 530_000_000, "R: A's loss whole, the fee the ticket's (review A24C-4)");
    assert_eq!(nt2.value, nt.value - L_FEE as u64, "the ticket holds its fee less");
    assert_eq!(paid_to(&af.sg, &xk(&w.c)), L_FEE + s.st.s.bond, "the stranger: the fee and its bond");
    assert_eq!(paid_to(&af.sg, &xk(&w.a)), 235_000_000, "A: its margin on the cut units");
    floors_kept(&af.r(SIDE_B).s);
    assert!(nt2.s.of_249(&af.pos.s), "the ticket stands after the part");
    // Cell c.
    let (pos, ra, rb) = both(&w, None, 100 * KAS, 100 * KAS, n, P10);
    let nt = ticket249(&w, &pos.s, SIDE_A, 0, 105 * P10 / 100, 0, 5 * SC);
    let x = 1_053 * P10 / 1_000;
    let (s, nt2) = ticket_part(&w, &pos, &[&ra.r, &rb.r], &nt, x, T0, &w.c);
    let af = applied(&w, &s);
    assert!(af.ma.whole, "{:?}", af.ma.why);
    assert_eq!(af.settled_moved, 530_000_000, "A's reserve, the receiving one: its gain whole, by the companion");
    assert_eq!(nt2.value, nt.value - L_FEE as u64, "the ticket holds its fee less");
    assert_eq!(paid_to(&af.sg, &xk(&w.c)), L_FEE + s.st.s.bond, "the stranger: the fee and its bond");
    assert!(nt2.s.of_249(&af.pos.s), "the ticket stands after the part");
}

/// The hole the paper's first writing left (docs/DESIGN-LAYOUT-W3.md, 2.3): `KpfBiApplyWithdrawBehind` takes kind 3 only
/// where the statement's first entry is flag 3. A whole liquidation of A (kind 3, its note flag 0) that stood is refused
/// by the apply's give-back and by `back`: nobody gives a liquidation back.
#[test]
fn l_the_apply_refuses_a_whole_liquidation() {
    let w = world();
    let n = 10 * SC;
    let r0 = open(&w, &w.b, 100 * KAS);
    let (pos, r) = facing(&w, None, &r0, &w.b, 0, &w.a, 1, 10 * KAS, n, P10);
    // (At 9.04, where no step restores A: since build STEP the whole is refused where one does, docs/DESIGN-LAYOUT-W3.md
    // 2.1.)
    let low = 904 * P10 / 1_000;
    let f = coin(&w.b, w.k());
    let (b, st, tk, _) = eb::end_behind_at(&w.lib, &pos, &w.script("KpfBiStateBehind"), KIND_POSITION_LIQUIDATE, SIDE_A, &[low], T0, w.payer(&w.b, &f)).expect("B liquidates A");
    let sg = ok("the liquidation stated", &b, &w.keys);
    let live = nth(&sg, 0, st, T0 as u64 + 10);
    let on = pos.s.bound(KIND_POSITION_LIQUIDATE, SIDE_A, T0);
    let ma = MarkApplied { whole: false, why: None, position: on.clone(), value: st.held, reserve: r.r.s, row: 0, moved: 0, to_stater: st.bond };
    let f = coin(&w.f, w.k());
    let ba = eb::apply_mark_behind_as(&w.lib, &live, &on, &tk, &r.r, &w.script("KpfBiApplyWithdrawBehind"), &ma, w.payer(&w.f, &f)).expect("built");
    refused("the apply's give-back of a whole liquidation", &ba, &w.keys);
    let f = coin(&w.f, w.k());
    let bb = eb::give_back_mark_at(&w.lib, &live, &on, &tk, &w.script("KpfBiGiveBackBehind"), xk(&w.c), mark_first(&st, live.daa as i64) + 100, w.payer(&w.f, &f)).expect("built");
    refused("back of a whole liquidation", &bb, &w.keys);
}
