//! Build LEGS (docs/DESIGN-LAYOUT-W3.md, 3.3, 3.4, 9.2 and "As built, build LEGS"), at the engine: a mark (kind 2) and a
//! part of leg k on a position of 249 bytes of two to four legs of as many markets, one side in the position and one
//! behind its own reserve (cells a and b), a fee leg among them. `KpfBiStateLegsBehind` states it, `KpfBiAnswerWithdrawBehind`
//! answers its end, `KpfBiAnswerPriceLegsBehind` a price, `KpfBiApplyWithdrawLegsBehind` applies it with the reserve
//! behind (each leg in its own row, its market's) or gives it back, and `back` gives it back one grid step after it
//! could first be applied.
//!
//! - `legs_marks_and_parts_applied`: 2, 3 and 4 legs, cell a (the side in the position states) and cell b (the side
//!   behind), a fee leg among them; each row's units, gross and entries, `F`, the basis and what the reserve holds,
//!   computed here apart from the model (each leg moved to its price, the piece out as a payer takes a leg out), and the
//!   engine's outputs the model's.
//! - `legs_given_back_and_back`: a reserve that does not pay gives the position back (the stater's time t0 + 701); one
//!   grid step after a mark could first be applied anyone gives it back (`back`), not before; a whole liquidation (flag
//!   0) is neither applied nor given back by the apply.
//! - `legs_one_leg_a_row`: two legs of one market refused (the model's statement; the apply's rows forged onto one row,
//!   or onto another market's, refused at the engine); a mark with both sides behind refused by the statement.
//! - `legs_a_tickets_part_of_leg_k`: a ticket on leg 2 keeping units, executed by an Executor: in cell a (the fee out of
//!   the side's margin) and cell b (out of its reserve), the ticket standing after the part, the side's time as it was.
//! - `legs_disputes`: the end RIGHT and a forged one WRONG (`KpfBiAnswerWithdrawBehind` of several rows); a lied price of
//!   leg 2 answered WRONG with its market's citation.
//! - `legs_random_books_keep_their_floors`: 4,000 random books of the model: `held - owed >= F` after every apply.
//! - `legs_sizes_stacks_and_masses`: the two scripts' bytes and deepest stacks pinned, and the four-leg apply's size and
//!   masses against the node's limits (rusty-kaspa v2.1.0).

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
use kpf_protocol::either_legs as el;
use kpf_protocol::oracle_build::{OBuilt, OLive, OPlan, OSigned};
use kpf_protocol::reserve::{Reserve, RowHead};
use kpf_protocol::thin_build::{self as thb, hash_spk, Anchor, Cited, LibScript, Payer};
use kpf_protocol::tx::{iv, p2pk_spk, Arg, KeySet, KeyUtxo, MIN_FEE_RATE};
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
/// The two scripts' bytes, and the deepest stack each asked over this file's paths (build LEGS; the statement 4,577
/// bytes and 126 deep since build STEP-LEGS, the step of several legs; build OUT, docs/DESIGN-LEG-OUT.md, a leg out: the
/// statement 4,767 bytes and 129 deep, the apply 14,048 and 195; the corrections of review IR23: the statement 4,773, the
/// apply 14,088; the corrections of review IR24: the statement 4,789, the scale said and the cut held).
const STATE_LEN: usize = 2_825;
const APPLY_LEN: usize = 7_573;
const STATE_STACK: usize = 50;
const APPLY_STACK: usize = 65;
/// The fee of every ticket here: 0.2 KAS.
const L_FEE: i64 = 20_000_000;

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

// ---------------------------------------------------------------- the tests

/// Marks and parts of 2, 3 and 4 legs of as many markets, applied, in cell a (A in the position states) and cell b (B
/// behind states), a fee leg among them: each reserve's rows, `F`, basis and held as computed apart, the engine's outputs
/// the model's, the side in the position paid its margin on the cut units where the side behind parts (review IR19-2).
#[test]
fn legs_marks_and_parts_applied() {
    let w = world();
    let books: Vec<Vec<Spec>> = vec![
        vec![spec(0, 1, 10, P10), spec(1, 2, 5, 2 * P10)],
        vec![spec(0, 1, 10, P10), Spec { fee: Some(-5_000), ..spec(1, 2, 5, 2 * P10) }, spec(2, 1, 4, 3 * P10)],
        vec![spec(0, 1, 10, P10), spec(1, 2, 5, 2 * P10), spec(2, 1, 4, 3 * P10), spec(3, 2, 8, P10 / 2)],
    ];
    for (bi, specs) in books.iter().enumerate() {
        let n = specs.len();
        // Prices: A's long legs up 6 %, its short legs down 3 %: A gains on every leg.
        let a: Vec<i64> = specs.iter().map(|s| if s.way == 1 { s.x * 106 / 100 } else { s.x * 97 / 100 }).collect();
        // Cell a: A (in the position, 30 KAS a leg) marks with nothing out, then parts leg 2 taking out 0.1 KAS.
        let (pos, r) = legs_pos(&w, &w.b, 400 * KAS, &w.a, 30 * KAS, specs);
        assert_eq!(pos.s.x.legs.len(), n, "book {bi}: {n} legs");
        assert!(pos.s.legs_markable(), "book {bi}: a mark of several legs takes it");
        for (k, u, amount) in [(0, 0, 0), (2, specs[1].n / 5, PAY_MIN)] {
            let s = mark(&w, &pos, &r.r, SIDE_A, amount, k, u, &a, T0);
            let af = applied(&w, &s);
            assert!(af.ma.whole, "book {bi} cell a k {k}: {:?}", af.ma.why);
            let want = expected(&r.r.s, SIDE_B, &pos.s.x.legs, &pos.s.x.fees, &a, T0, k, u, 0);
            assert_eq!(af.ma.reserve, want, "book {bi} cell a k {k}: R's rows, F, basis and held as computed apart");
            floors_kept(&af.r.s);
            for (i, l) in af.pos.s.x.legs.iter().enumerate() {
                assert_eq!(l.entry, a[i], "book {bi}: leg {} entered again at its price", i + 1);
                assert_eq!(l.size, pos.s.x.legs[i].size - if i as i64 + 1 == k { u } else { 0 }, "book {bi}: leg {} cut where it is leg k", i + 1);
            }
            assert_eq!(af.pos.s.x.time_of(SIDE_B), pos.s.x.time_of(SIDE_B), "the other side's time as it was (4.1)");
        }
        // Cell b: B (behind) parts leg 1 at prices down 4 %: A's long legs lose into R, A paid its margin on the cut units.
        let a2: Vec<i64> = specs.iter().map(|s| s.x * 96 / 100).collect();
        let (pos, r) = legs_pos(&w, &w.b, 400 * KAS, &w.a, 30 * KAS, specs);
        let s = mark(&w, &pos, &r.r, SIDE_B, 0, 1, specs[0].n / 2, &a2, T0);
        assert!(s.m.paid > 0, "book {bi}: A is paid its margin on the cut units");
        let af = applied(&w, &s);
        assert!(af.ma.whole, "book {bi} cell b: {:?}", af.ma.why);
        assert_eq!(af.ma.reserve, expected(&r.r.s, SIDE_B, &pos.s.x.legs, &pos.s.x.fees, &a2, T0, 1, specs[0].n / 2, 0), "book {bi} cell b: R as computed apart");
        floors_kept(&af.r.s);
        assert_eq!(af.pos.s.x.margin_of(SIDE_A), s.m.next.x.margin_of(SIDE_A), "A's margin less what it was paid");
    }
    // The other way round: A behind its reserve, B in the position; A (behind) marks a gain of three legs.
    let specs = [spec(0, 2, 10, P10), spec(1, 1, 5, 2 * P10), spec(2, 2, 4, 3 * P10)];
    let (pos, r) = legs_pos(&w, &w.a, 400 * KAS, &w.b, 30 * KAS, &specs);
    assert!(pos.s.behind(SIDE_A) && !pos.s.behind(SIDE_B));
    let a: Vec<i64> = [P10 * 110 / 100, 2 * P10 * 96 / 100, 3 * P10 * 97 / 100].to_vec();
    let s = mark(&w, &pos, &r.r, SIDE_A, 0, 0, 0, &a, T0);
    let af = applied(&w, &s);
    assert!(af.ma.whole, "{:?}", af.ma.why);
    assert!(af.ma.moved > 0, "A's reserve is paid its gain");
    assert_eq!(af.ma.reserve, expected(&r.r.s, SIDE_A, &pos.s.x.legs, &pos.s.x.fees, &a, T0, 0, 0, 0));
}

/// Given back where the reserve does not pay: R holds little and B, behind, loses on every leg; the position comes back
/// with A's time t0 + 701 (A's own mark), R as it was, A's bond back. One grid step after a mark could first be
/// applied anyone gives it back (`back`), and not before. A whole liquidation (kind 3, flag 0) of several legs that stood
/// is neither applied nor given back by the apply or by `back` (docs/DESIGN-LAYOUT-W3.md, 2.3).
#[test]
fn legs_given_back_and_back() {
    let w = world();
    let specs = [spec(0, 1, 10, P10), spec(1, 1, 5, 2 * P10)];
    let (pos, r) = legs_pos(&w, &w.b, 25 * KAS, &w.a, 30 * KAS, &specs);
    let a = [P10 * 125 / 100, 2 * P10 * 125 / 100];
    let s = mark(&w, &pos, &r.r, SIDE_A, 0, 0, 0, &a, T0);
    let af = applied(&w, &s);
    assert!(!af.ma.whole, "R does not pay 50 KAS");
    assert_eq!(af.pos.s.x.time_of(SIDE_A), Some(T0 + 701), "A's own mark given back writes its time");
    assert_eq!(af.r.s, r.r.s, "R as it was");
    assert_eq!(paid_to(&af.sg, &xk(&w.a)), s.st.s.bond, "A: its bond back");
    // `back`: one grid step after it could first be applied, not before.
    let (pos, r) = legs_pos(&w, &w.b, 400 * KAS, &w.a, 30 * KAS, &specs);
    let a = [P10 * 106 / 100, 2 * P10 * 106 / 100];
    let s = mark(&w, &pos, &r.r, SIDE_A, 0, 0, 0, &a, T0);
    let first = mark_first(&s.st.s, s.st.daa as i64);
    let f = coin(&w.f, w.k());
    let early = eb::give_back_mark_at(&w.lib, &s.st, &s.on, &s.tk, &w.script("KpfBiGiveBackBehind"), xk(&w.c), first + MARK_STANDS_DAA - 1, w.payer(&w.f, &f)).expect("built");
    refused_at("back before its grid step", &early, &w.keys, 1);
    let f = coin(&w.f, w.k());
    let b = eb::give_back_mark(&w.lib, &s.st, &s.on, &s.tk, &w.script("KpfBiGiveBackBehind"), xk(&w.c), w.payer(&w.f, &f)).expect("built");
    let sg = ok("back", &b, &w.keys);
    w.stack_of("KpfBiApplyWithdrawLegsBehind", &sg);
    assert_eq!(sg.tx.outputs[0].script_public_key, hash_spk(&w.lib, &mark_given_back_by(&s.on, &s.st.s.stater_key, s.st.s.t0).hash()), "the position given back, A's time t0 + 701");
    assert_eq!(paid_to(&sg, &xk(&w.c)), MARK_ENDER_PAY, "the ender: 0.1 KAS of the bond");
    // A whole liquidation of several legs: B liquidates A far below its line.
    let (pos, r) = legs_pos(&w, &w.b, 400 * KAS, &w.a, 10 * KAS, &specs);
    let low = [P10 * 85 / 100, 2 * P10 * 85 / 100];
    let f = coin(&w.b, w.k());
    let (b, st, tk, _) = eb::end_behind_at(&w.lib, &pos, &w.script("KpfBiStateLegsBehind"), KIND_POSITION_LIQUIDATE, SIDE_A, &low, T0, w.payer(&w.b, &f)).expect("B liquidates A");
    let sg = ok("the liquidation stated", &b, &w.keys);
    let live = nth(&sg, 0, st, T0 as u64 + 10);
    let on = pos.s.bound(KIND_POSITION_LIQUIDATE, SIDE_A, T0);
    let ma = MarkApplied { whole: false, why: None, position: on.clone(), value: st.held, reserve: r.r.s, row: el::rows_packed(&[0, 1]) as usize, moved: 0, to_stater: st.bond };
    let f = coin(&w.f, w.k());
    let ba = eb::apply_mark_legs_behind_as(&w.lib, &live, &on, &tk, &r.r, &w.script("KpfBiApplyWithdrawLegsBehind"), &ma, w.payer(&w.f, &f)).expect("built");
    refused_at("the apply's give-back of a whole liquidation", &ba, &w.keys, 1);
    let f = coin(&w.f, w.k());
    let bb = eb::give_back_mark_at(&w.lib, &live, &on, &tk, &w.script("KpfBiGiveBackBehind"), xk(&w.c), mark_first(&st, live.daa as i64) + 100, w.payer(&w.f, &f)).expect("built");
    refused_at("back of a whole liquidation", &bb, &w.keys, 1);
}

/// One leg a row (docs/DESIGN-LAYOUT-W3.md, 3.2): two legs of one market are refused by the model's statement (the tool
/// nets first); the apply's rows forged onto one row, or a leg onto another market's row, are refused at the engine. A
/// mark of several legs with both sides behind (cell c) is refused by `KpfBiStateLegsBehind`.
#[test]
fn legs_one_leg_a_row() {
    let w = world();
    // Two positions of market 0 merged: two legs of one market (of opposite directions: two of one direction are not
    // merged behind a reserve, docs/DESIGN-LAYOUT-W3.md "STEP-LEGS", SL.4).
    let (pos, r) = legs_pos(&w, &w.b, 400 * KAS, &w.a, 30 * KAS, &[spec(0, 1, 10, P10), spec(0, 2, 5, P10 * 11 / 10)]);
    assert!(pos.s.legs_mark_why().is_some_and(|y| y.contains("one futures leg a market")), "{:?}", pos.s.legs_mark_why());
    assert!(pos.s.legs_parted_by(SIDE_A, 0, 0, 0, &[P10, P10], T0, pos.value as i64, None).is_err(), "refused by the model");
    let _ = r;
    // A valid mark of two markets, its rows forged.
    let specs = [spec(0, 1, 10, P10), spec(1, 2, 5, 2 * P10)];
    let (pos, r) = legs_pos(&w, &w.b, 400 * KAS, &w.a, 30 * KAS, &specs);
    let a = [P10 * 106 / 100, 2 * P10 * 97 / 100];
    let s = mark(&w, &pos, &r.r, SIDE_A, 0, 0, 0, &a, T0);
    let f = coin(&w.f, w.k());
    let (b, ma) = eb::apply_mark_legs_behind(&w.lib, &s.st, &s.on, &s.tk, &s.r, &w.script("KpfBiApplyWithdrawLegsBehind"), w.payer(&w.f, &f)).expect("an apply");
    assert!(ma.whole);
    for (what, rr) in [("both legs on row 0", el::rows_packed(&[0, 0])), ("both legs on row 1", el::rows_packed(&[1, 1])), ("the legs on each other's rows", el::rows_packed(&[1, 0])), ("leg 2 on an empty row", el::rows_packed(&[0, 2]))] {
        refused_at(what, &with_arg(&b, 1, 19, iv(rr)), &w.keys, 1);
    }
    ok("the rows as they are", &b, &w.keys);
    // Cell c: both behind, two markets merged; the model refuses, and a statement forged is refused by the script.
    let ra = open(&w, &w.a, 400 * KAS);
    let rb = open(&w, &w.b, 400 * KAS);
    let mut cpos: Option<OLive<Either>> = None;
    let (mut ra, mut rb) = (ra, rb);
    for (i, x) in [(0usize, P10), (1usize, 2 * P10)] {
        let tpl = known(w.tpl(i).bytes());
        let long = place(&w, &order(tpl, &w.a, Some(&ra), 1, 10 * SC, x, 0, 0), 6_000);
        let short = place(&w, &order(tpl, &w.b, Some(&rb), 2, 10 * SC, x, 0, 0), 6_000);
        let (t1, t2) = (w.take(), w.scripts.iter().filter(|s| s.s == "KpfResTakeLeg").nth(1).cloned().unwrap());
        let ba = Behind { reserve: &ra.r, seed: ra.seed, row: i, take: &t1 };
        let bb = Behind { reserve: &rb.r, seed: rb.seed, row: i, take: &t2 };
        let f = coin(&w.f, w.k());
        let (bt, mb) = eb::match_behind(&w.lib, &w.tpl(i), &long, &short, Some(&ba), Some(&bb), &w.script("KpfOrderMatchBehind"), 10 * SC, x, w.payer(&w.f, &f)).expect("a match of two sides behind");
        let sg = ok("a match of two sides behind", &bt, &w.keys);
        let p = find(&w, &sg, &mb.m.position.hash(), mb.m.position.clone(), 6_000);
        let (na, nb) = (mb.a.unwrap(), mb.b.unwrap());
        ra = Opened { r: find(&w, &sg, &na.hash(), na, 6_000), seed: ra.seed };
        rb = Opened { r: find(&w, &sg, &nb.hash(), nb, 6_000), seed: rb.seed };
        cpos = Some(match cpos {
            None => p,
            Some(q) => {
                let f = coin(&w.f, w.k());
                // (Two markets with both sides behind: signed by both, docs/DESIGN-LAYOUT-W3.md "STEP-LEGS", SL.3.)
                let (b, m) = eb::merge_behind(&w.lib, &q, &p, &w.script("KpfBiMergeBehind"), By::Both, w.payer(&w.f, &f)).expect("a merge");
                find(&w, &ok("cell c merged", &b, &w.keys), &m.hash(), m, 6_000)
            }
        });
    }
    let cpos = cpos.unwrap();
    assert!(cpos.s.mark_both() && cpos.s.legs_mark_why().is_some_and(|y| y.contains("not built")));
    let prices = [P10 * 106 / 100, 2 * P10 * 106 / 100];
    assert!(cpos.s.legs_parted_by(SIDE_A, 0, 0, 0, &prices, T0, cpos.value as i64, None).is_err());
    // Forged: the statement as a mark of cell a would write it, with B's reserve as the side asked.
    let rows = cpos.s.x.trace_cut_at(&prices, T0, 0, 0);
    let tk = PosWithdraw::of_cut(SIDE_A, 0, rows, 0, 0, 0);
    let on = cpos.s.bound(KIND_POSITION_WITHDRAW, SIDE_A, T0);
    let last = *tk.rows.last().unwrap();
    let mut next = on.clone();
    next.x.legs = on.x.legs.iter().zip(&tk.rows).map(|(l, r)| XLeg { entry: r.a, ..*l }).collect();
    // (As a mark of cell a would write it, A taken to be in the position: its margin its gain, the position holding it more.)
    next.x.a_margin = last.gain;
    let m = Marked { next, value: cpos.value as i64 + last.gain, behind: SIDE_B, gain: last.gain, amount: 0, cut: 0, paid: 0 };
    let outs = on.legs_mark_outs(&m, &last.h);
    let bond = cpos.s.bond_of_end_shown(KIND_POSITION_WITHDRAW, SIDE_A, SIDE_B, last.gain.max(0), &xk(&w.a), None);
    let st = Statement { position: on.hash(), dispute_period: 600, max_delay: 100, kind: KIND_POSITION_WITHDRAW, t0: T0, arg: tk.arg(), outs, bond, stater_key: xk(&w.a), held: cpos.value as i64 };
    let f = coin(&w.a, w.k());
    let b = eb::state_behind(&w.lib, &cpos, &w.script("KpfBiStateLegsBehind"), &st, &tk.said(), SIDE_B, last.gain.max(0), w.payer(&w.a, &f)).expect("built");
    refused_at("a mark of several legs with both sides behind", &b, &w.keys, 1);
}

/// A ticket's part of leg k by an Executor (docs/DESIGN-LAYOUT-W3.md, 4.1, build LEGS): A in the position long in market
/// 0 and short in market 1, B behind R. A's ticket on leg 2 (its short of 5 at 20) keeps 2 units at 18 (its
/// take-profit, the low level); a stranger (C) parts at 17.9: leg 2 cut to 2, the fee out of A's margin, C paid the fee
/// and its bond, A's time as it was, the ticket standing. Cell b: B's ticket on leg 2 (B long 5 at 20 behind R) keeps 3
/// at 18 (its stop); C parts at 17.9: the fee out of R, A paid its margin on the cut units.
#[test]
fn legs_a_tickets_part_of_leg_k() {
    use kpf_protocol::exit;
    let w = world();
    let specs = [spec(0, 1, 10, P10), spec(1, 2, 5, 2 * P10)];
    let place_ticket = |e: &Either, side: i64, lo: i64, hi: i64, keep_lo: i64, keep_hi: i64| {
        let hu = exit::ticket_h_249(e, side, 2, keep_lo, keep_hi).expect("the ticket's h");
        let note = exit::ExitNote { hu, key: e.x.key_of(side).unwrap(), side, lo, hi, after: 0, expiry: 0, fee: L_FEE, k: 2, keep_lo, keep_hi };
        let n = w.k();
        let anchor: Anchor = OLive { s: (), value: KAS as u64, id: Some(w.oid), op: op(n), daa: 6_000 };
        let who = w.who_of(&note.key);
        let f = coin(who, n);
        let b = tb::bilateral_offer_place_as(&w.lib, &anchor, &w.script("KpfOfferPlaceBilateral"), &note.offer(), exit::TICKET_VALUE_DEFAULT as u64, w.payer(who, &f)).expect("a placement");
        let sg = ok("a ticket placed", &b, &w.keys);
        find(&w, &sg, &note.hash(), note, 6_000)
    };
    let part_by = |pos: &OLive<Either>, r: &OLive<Reserve>, nt: &OLive<exit::ExitNote>, a: &[i64]| {
        let f = coin(&w.c, w.k());
        let shown = pos.s.legs_mark_shows(nt.s.side, a, T0, pos.value as i64).map(|_| r);
        let (b, st, tk, m) = eb::ticket_part_legs_behind(&w.lib, pos, nt, &w.script("KpfBiStateLegsBehind"), nt.s.side, a, T0, xk(&w.c), shown, w.payer(&w.c, &f)).expect("a ticket's part");
        let sg = ok("a ticket's part stated", &b, &w.keys);
        w.stack_of("KpfBiStateLegsBehind", &sg);
        let on = pos.s.bound_by(KIND_POSITION_WITHDRAW, nt.s.side, T0, &xk(&w.c));
        let nt2 = find(&w, &sg, &nt.s.hash(), nt.s, T0 as u64 + 10);
        (Stated { st: nth(&sg, 0, st, T0 as u64 + 10), tk, m, on, r: r.clone() }, nt2)
    };
    // Cell a: A's ticket (A is short leg 2: its take-profit is the low level).
    let (pos, r) = legs_pos(&w, &w.b, 400 * KAS, &w.a, 30 * KAS, &specs);
    let nt = place_ticket(&pos.s, SIDE_A, 18 * P10 / 10, 0, 2 * SC, 0);
    let a = [P10, 179 * P10 / 100];
    let (s, nt2) = part_by(&pos, &r.r, &nt, &a);
    assert_eq!((s.tk.amount, s.tk.cut_k(), s.tk.cut()), (L_FEE, 2, 3 * SC), "the fee the amount; leg 2 cut to its keep");
    assert_eq!(s.on, pos.s, "a stranger binds the position as it was");
    let af = applied(&w, &s);
    assert!(af.ma.whole, "{:?}", af.ma.why);
    assert_eq!(paid_to(&af.sg, &xk(&w.c)), L_FEE + s.st.s.bond, "C: the fee and its bond");
    assert_eq!(af.pos.s.x.legs[1].size, 2 * SC, "leg 2 keeps 2");
    assert_eq!(af.pos.s.x.time_of(SIDE_A), pos.s.x.time_of(SIDE_A), "a stranger writes no time");
    assert!(nt2.s.of_249(&af.pos.s), "the ticket stands after the part");
    floors_kept(&af.r.s);
    // The level fired once: at the same price it cuts nothing now (leg 2 holds its keep).
    assert!(af.pos.s.legs_part_by(SIDE_A, &a, T0 + 800, af.pos.value as i64, xk(&w.c), &nt2.s, None).is_err(), "a level fires once");
    // Cell b: B's ticket on leg 2 (B is long leg 2 behind R: its stop is the low level), keeping 3.
    let (pos, r) = legs_pos(&w, &w.b, 400 * KAS, &w.a, 30 * KAS, &specs);
    let nt = place_ticket(&pos.s, SIDE_B, 18 * P10 / 10, 0, 3 * SC, 0);
    let (s, nt2) = part_by(&pos, &r.r, &nt, &a);
    assert_eq!((s.tk.amount, s.tk.cut_k(), s.tk.cut()), (L_FEE, 2, 2 * SC));
    assert!(s.m.paid > 0, "A is paid its margin on the cut units");
    let af = applied(&w, &s);
    assert!(af.ma.whole, "{:?}", af.ma.why);
    assert_eq!(af.ma.reserve, expected(&r.r.s, SIDE_B, &pos.s.x.legs, &pos.s.x.fees, &a, T0, 2, 2 * SC, L_FEE), "R pays the fee: as computed apart");
    assert_eq!(paid_to(&af.sg, &xk(&w.c)), L_FEE + s.st.s.bond, "C: the fee and its bond");
    assert_eq!(af.pos.s.x.time_of(SIDE_B), pos.s.x.time_of(SIDE_B), "a stranger writes no time");
    assert!(nt2.s.of_249(&af.pos.s), "the ticket stands after the part");
    floors_kept(&af.r.s);
}

/// Disputes of a mark of several legs: its end answered RIGHT (`KpfBiAnswerWithdrawBehind` of several rows); a mark
/// whose outputs are forged (A's margin a sompi more) answered WRONG; a lied price of leg 2 answered WRONG with the
/// committee's citation of its own market (`KpfBiAnswerPriceLegsBehind`), and the truth RIGHT.
#[test]
fn legs_disputes() {
    let w = world();
    let specs = [spec(0, 1, 10, P10), spec(1, 2, 5, 2 * P10), spec(2, 1, 4, 3 * P10)];
    let (pos, r) = legs_pos(&w, &w.b, 400 * KAS, &w.a, 30 * KAS, &specs);
    let a = [P10 * 106 / 100, 2 * P10 * 106 / 100, 3 * P10 * 106 / 100];
    let s = mark(&w, &pos, &r.r, SIDE_A, PAY_MIN, 2, 2 * SC, &a, T0);
    let disputed = |s: &Stated, point: i64| {
        let f = coin(&w.b, w.k());
        let (b, q) = tb::bilateral_point(&w.lib, &s.st, &w.script("KpfStmtDisputePoint"), xk(&w.b), point, w.payer(&w.b, &f)).expect("a dispute");
        nth(&ok("a dispute", &b, &w.keys), 0, q, s.st.daa + 10)
    };
    let q = disputed(&s, 0);
    let f = coin(&w.d, w.k());
    let (b, right) = eb::answer_withdraw_behind(&w.lib, &q, &s.on, &s.tk, &w.script("KpfBiAnswerWithdrawBehind"), xk(&w.d), w.payer(&w.d, &f), None).expect("an answer");
    assert!(right, "the end is right");
    w.stack_of("KpfBiAnswerWithdrawBehind", &ok("the end answered RIGHT", &b, &w.keys));
    let f = coin(&w.d, w.k());
    let (b, _) = eb::answer_withdraw_behind(&w.lib, &q, &s.on, &s.tk, &w.script("KpfBiAnswerWithdrawBehind"), xk(&w.d), w.payer(&w.d, &f), Some(false)).expect("an answer");
    refused_at("a right end answered WRONG", &b, &w.keys, 1);
    // Leg 2's price lied: 21.5 against the committee's 21.2, beyond the tolerance (A is short leg 2: against itself).
    let mut lie = a;
    lie[1] = 2 * P10 * 1075 / 1000;
    let s2 = mark(&w, &pos, &r.r, SIDE_A, 0, 0, 0, &lie, T0);
    let q = disputed(&s2, 4);
    let cite = w.cited(1, a[1]);
    let f = coin(&w.d, w.k());
    let (b, right) = eb::answer_price_behind(&w.lib, &q, &s2.on, &s2.tk, &w.script("KpfBiAnswerPriceLegsBehind"), (&w.script("KpfPriceCite"), &cite), xk(&w.d), w.payer(&w.d, &f), None).expect("a price answer");
    assert!(!right, "leg 2's lied price is wrong at its market's note");
    ok("the lie answered WRONG", &b, &w.keys);
    // The truth of leg 2 answered RIGHT on the first mark.
    let q = disputed(&s, 4);
    let f = coin(&w.d, w.k());
    let (b, right) = eb::answer_price_behind(&w.lib, &q, &s.on, &s.tk, &w.script("KpfBiAnswerPriceLegsBehind"), (&w.script("KpfPriceCite"), &cite), xk(&w.d), w.payer(&w.d, &f), None).expect("a price answer");
    assert!(right);
    ok("the truth answered RIGHT", &b, &w.keys);
}

/// 4,000 random books of the model (`either_legs::mark_test_legs` through `Either::legs_parted_by` and
/// `mark_applied_legs`): two to four legs of distinct markets, either side behind, random sizes, entries, prices and
/// cuts, reserves of random means; after every apply that pays, `held - owed >= F`, and the reserve's numbers as
/// computed apart (`expected`).
#[test]
fn legs_random_books_keep_their_floors() {
    let mut seed: u64 = 0x1e65_0004;
    let mut rnd = |m: u64| {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        seed % m
    };
    let (ka, kb) = ([0x11u8; 32], [0x22u8; 32]);
    let (mut applied_n, mut back_n, mut refused_n) = (0, 0, 0);
    let mut why: BTreeMap<String, usize> = BTreeMap::new();
    'books: for book in 0..4_000 {
        let n = 2 + rnd(3) as usize;
        let behind = if rnd(2) == 0 { SIDE_A } else { SIDE_B };
        let sid = [0x5a; 32];
        let t = terms();
        let mut rs = reserve_opened(t, if behind == SIDE_A { ka } else { kb }, (20 + rnd(300) as i64) * KAS, 1_000);
        rs.sid = sid;
        let mut legs = vec![];
        let mut fees = vec![];
        for i in 0..n {
            let l = XLeg { market: [i as u8 + 1; 32], committee: [0x53; 32], scale: SC, price_max: 1_000 * P10, size: (1 + rnd(20) as i64) * SC / 2, dir: if rnd(2) == 0 { kpf_protocol::state::LONG } else { kpf_protocol::state::SHORT }, entry: (5 + rnd(30) as i64) * P10 / 10 };
            let f = (rnd(4) == 0).then(|| HoldingFee { fee: if rnd(2) == 0 { 5_000 } else { -5_000 }, from: CLOCK });
            // (A take the reserve's gate refuses is no book.)
            let Ok(next) = take_fee(&rs, behind, &l, f.as_ref(), i) else { continue 'books };
            rs = next;
            legs.push(l);
            fees.push(f);
        }
        let x = Bilateral { t, legs: legs.clone(), a_key: ka, b_key: kb, a_margin: if behind == SIDE_A { 0 } else { (5 + rnd(60) as i64) * KAS }, b_margin: if behind == SIDE_B { 0 } else { (5 + rnd(60) as i64) * KAS }, cooldown: 0, dispute_period: 600, bond_bps: 1_000, a_counter_margin: 0, b_counter_margin: 0, birth: [[1; 8], [2; 8]], count: n as i64 + MARK + if fees.iter().any(|f| f.is_some()) { 2 * MARK } else { 0 }, a_cooldown: 6_000, b_cooldown: 6_000, fees: if fees.iter().any(|f| f.is_some()) { fees.clone() } else { vec![] } };
        let e = Either { x, sid_a: if behind == SIDE_A { sid } else { NONE }, sid_b: if behind == SIDE_B { sid } else { NONE } };
        if e.check().is_err() {
            continue;
        }
        let prices: Vec<i64> = legs.iter().map(|l| (l.entry * (70 + rnd(61) as i64) / 100).max(1)).collect();
        let side = if rnd(2) == 0 { SIDE_A } else { SIDE_B };
        let (k, u) = if rnd(2) == 0 {
            let k = 1 + rnd(n as u64) as i64;
            (k, 1 + rnd((legs[k as usize - 1].size - 1) as u64) as i64)
        } else {
            (0, 0)
        };
        let held = e.pot();
        let (st, tk, _) = match e.legs_parted_by(side, 0, k, u, &prices, T0, held, Some(&rs)) {
            Ok(x) => x,
            Err(y) => {
                *why.entry(y.to_string().chars().take(60).collect::<String>()).or_insert(0) += 1;
                refused_n += 1;
                continue;
            }
        };
        let on = e.bound(KIND_POSITION_WITHDRAW, side, T0);
        let ma = el::mark_applied_legs(&on, &tk, &st, &rs).unwrap_or_else(|y| panic!("book {book}: {y}"));
        if ma.whole {
            applied_n += 1;
            floors_kept(&ma.reserve);
            assert_eq!(ma.reserve, expected(&rs, behind, &legs, &e.x.fees, &prices, T0, k, u, 0), "book {book}: the reserve as computed apart");
        } else {
            back_n += 1;
            assert_eq!(ma.reserve, rs);
        }
    }
    println!("4,000 random books: {applied_n} applied, {back_n} given back, {refused_n} refused when stated: {why:?}");
    assert!(applied_n > 1_000 && back_n > 30, "the books reach both ends");
}

/// The two scripts' bytes, as the manifest pins them; the deepest stack each asked over this test's paths, pinned, each
/// within the budget of 230; the four-leg apply's transaction against the node's limits (rusty-kaspa v2.1.0,
/// `mining/src/mempool/check_transaction_limits.rs`: compute 500,000, transient 1,000,000, storage 500,000 a
/// transaction; `crypto/txscript/src/lib.rs`: a script of 1,000,000 bytes and a stack of 244).
#[test]
fn legs_sizes_stacks_and_masses() {
    for (name, len) in [("KpfBiStateLegsBehind", STATE_LEN), ("KpfBiApplyWithdrawLegsBehind", APPLY_LEN)] {
        let got = kpf_protocol::split::most_len(name);
        println!("{name}: {got} bytes");
        assert_eq!(got, len, "{name}'s size as pinned");
    }
    let w = world();
    // The heaviest: four legs, two with a holding fee, a part of leg 4 by the side behind paying A its margin on the cut.
    let specs = [Spec { fee: Some(5_000), ..spec(0, 1, 10, P10) }, spec(1, 2, 5, 2 * P10), spec(2, 1, 4, 3 * P10), Spec { fee: Some(-5_000), ..spec(3, 2, 8, P10 / 2) }];
    let (pos, r) = legs_pos(&w, &w.b, 400 * KAS, &w.a, 30 * KAS, &specs);
    let a: Vec<i64> = specs.iter().map(|s| s.x * 96 / 100).collect();
    let t10 = CLOCK + 10 * 1_000 * FEE_TICK;
    let s = mark(&w, &pos, &r.r, SIDE_B, 0, 4, 3 * SC, &a, t10.max(T0));
    let af = applied(&w, &s);
    assert!(af.ma.whole, "{:?}", af.ma.why);
    let m = af.sg.mass;
    println!("the apply of four legs, two with a fee, a part with a payment: {} bytes, compute mass {}, transient mass {} (normalized {}), storage mass {}, fee mass {}", m.size, m.compute, m.transient, m.transient_normalized, m.storage, m.fee_mass);
    assert!(m.within_block_limits(), "within the node's limits a transaction");
    assert!(m.compute <= 500_000 && m.transient <= 1_000_000 && m.storage <= 500_000);
    // The heaviest with the reserve paying the mark's test over four rows, and a given-back.
    let (pos, r) = legs_pos(&w, &w.b, 400 * KAS, &w.a, 30 * KAS, &specs);
    let up: Vec<i64> = specs.iter().map(|s| s.x * 104 / 100).collect();
    let s = mark(&w, &pos, &r.r, SIDE_A, PAY_MIN, 2, SC, &up, t10.max(T0));
    let af = applied(&w, &s);
    let m = af.sg.mass;
    println!("the apply of four legs, the reserve paying: {} bytes, compute mass {}, transient mass {}, storage mass {}", m.size, m.compute, m.transient, m.storage);
    let (pos, r) = legs_pos(&w, &w.b, 30 * KAS, &w.a, 30 * KAS, &specs[..2]);
    let up: Vec<i64> = specs[..2].iter().map(|s| if s.way == 1 { s.x * 130 / 100 } else { s.x * 70 / 100 }).collect();
    assert!(!applied(&w, &mark(&w, &pos, &r.r, SIDE_A, 0, 0, 0, &up, T0)).ma.whole);
    // The statement of four legs, a part of leg 2 by the side in the position: its size and masses.
    let (pos, r) = legs_pos(&w, &w.b, 400 * KAS, &w.a, 30 * KAS, &specs);
    let f = coin(&w.a, w.k());
    let (b, st, _, _) = eb::part_legs_behind(&w.lib, &pos, &w.script("KpfBiStateLegsBehind"), SIDE_A, PAY_MIN, 2, SC, &up4(&specs), t10.max(T0), None, w.payer(&w.a, &f)).expect("a statement of four legs");
    let sg = ok("the statement of four legs", &b, &w.keys);
    w.stack_of("KpfBiStateLegsBehind", &sg);
    let m = sg.mass;
    println!("the statement of four legs: {} bytes, compute mass {}, transient mass {}, storage mass {}; its bond {} sompi", m.size, m.compute, m.transient, m.storage, st.bond);
    let _ = r;
    let most = w.most.borrow().clone();
    println!("deepest stacks, of 244 (budget {BUDGET}): {most:?}");
    {
        assert_eq!(most["KpfBiStateLegsBehind"], STATE_STACK, "the statement's deepest stack, as pinned");
        assert_eq!(most["KpfBiApplyWithdrawLegsBehind"], APPLY_STACK, "the apply's deepest stack, as pinned");
    }
}

/// Each leg's price 4 % up (the prices of the sizes' marks).
fn up4(specs: &[Spec]) -> Vec<i64> {
    specs.iter().map(|s| s.x * 104 / 100).collect()
}
