//! A position's birth (docs/DESIGN-LAYOUT-W3.md, 5; build BIRTH) at the engine (`kpf_protocol::verify`), each
//! transaction from the tool's builders, or from the model's arithmetic where a test forges what no builder writes.
//!
//! Bytes 138..156 of both moving parts, where the prices promised stood, are the birth: two numbers of 8 bytes with their
//! pushes. A match writes the first 16 bytes of `blake2b` of its two orders' outpoints (`match_birth`), a merge the
//! first 16 of `blake2b` of the two births (`merge_birth`), and every other script carries it.
//!
//! - `br_1_ir14_2_two_matches_of_one_stamp_have_two_births`: IR14-2's book (A's orders at 7,001 and 7,002, matched with
//!   B's at 6,900 and C's at 6,950): both positions stamped 7,002, the fixed part alike, two births of two outpoints.
//!   A's ticket of the first is refused on the second wherever the ticket's `h` binds 138..156 (build L); until then it
//!   fits, as said.
//! - `br_2_an_offer_of_one_twin_is_refused_on_the_other`: twins of the same two keys born at one stamp are one state
//!   but for their births. A's side of the first offered is taken on the first and refused on the second, at the engine.
//! - `br_3_a_merge_writes_a_birth_of_the_two`: each of the four merges writes `merge_birth` of the first and the
//!   second; the reverse order another; the first's birth, the second's, nothing, or the birth a byte off refused.
//! - `br_4_a_merge_and_a_net_back_bring_no_birth_back`: three matches merged and netted back to the first's one leg,
//!   by nobody's signature: the fixed part and A's time are the first's again, the birth is not; the first's dead
//!   ticket is refused there wherever `h` binds the birth (build L).
//! - `br_5_every_carrier_keeps_it`: on 183 bytes the addition, the hand-over, the offer taken, a withdrawal stated and
//!   applied, a late one voided, a part applied and a net; on 249 bytes the addition, the hand-over, the offer taken, a
//!   mark applied and a net. Each writes the birth it was shown, and the same output with the birth a byte off is
//!   refused.
//! - `br_6_every_writer_a_byte_off_is_refused`: the two matches (the 249 one shown to its take as forged), and the two
//!   nets of 183 bytes, with the birth's first, eighth, ninth and last byte turned.
//! - `br_7_sizes_and_stacks`: the eight writers' bytes, and the deepest stack each asked over every path of this file
//!   on one world (of 244; the project's budget 230).

use std::cell::RefCell;
use std::collections::HashMap;

use kaspa_consensus_core::tx::{TransactionId, TransactionOutpoint};
use kaspa_consensus_core::Hash;
use kpf_protocol::bilateral::*;
use kpf_protocol::bilateral_build::{self as tb, code_of};
use kpf_protocol::cmarket::CMarket;
use kpf_protocol::committee::blake2b;
use kpf_protocol::cross::{XTerms, SIDE_A, SIDE_B};
use kpf_protocol::either::*;
use kpf_protocol::either_build::{self as eb, Behind};
use kpf_protocol::exit::{self, Closes, ExitNote};
use kpf_protocol::oracle_build::{OBuilt, OLive, OSigned};
use kpf_protocol::reserve::Reserve;
use kpf_protocol::thin_build::{self as thb, hash_spk, Anchor, LibScript, Payer};
use kpf_protocol::tx::{KeySet, KeyUtxo, MIN_FEE_RATE};
use secp256k1::{Keypair, Secp256k1, SecretKey};

mod stack;

const KAS: i64 = 100_000_000;
const SC: i64 = 100_000_000;
/// 10 KAS a unit: the entry of every position here.
const P10: i64 = 1_000_000_000;
/// A stop at 9.60, and its line at half the tolerance (g = 50 bp): 9.576.
const STOP: i64 = 960_000_000;
const STOP_LINE: i64 = 957_600_000;
const T0: i64 = 6_500;
/// Where a statement of `T0` lands.
const LANDED: u64 = 6_510;
/// The fee of every ticket here: 0.2 KAS.
const FEE: i64 = 20_000_000;
/// What every ticket here holds: 1 KAS.
const TICKET: i64 = exit::TICKET_VALUE_DEFAULT;
/// The bytes of the birth's numbers turned in the forgeries: the first and the last of each.
const TURNED: [usize; 4] = [0, 7, 8, 15];

fn kp(seed: u8) -> Keypair {
    Keypair::from_secret_key(&Secp256k1::new(), &SecretKey::from_slice(&[seed; 32]).expect("a secret key"))
}
fn xk(k: &Keypair) -> [u8; 32] {
    k.x_only_public_key().0.serialize()
}
fn op(n: u32) -> TransactionOutpoint {
    let mut b = [0u8; 32];
    b[..4].copy_from_slice(&n.to_le_bytes());
    b[31] = 0x6b;
    TransactionOutpoint { transaction_id: TransactionId::from_bytes(b), index: 0 }
}
fn fund_at(key: [u8; 32], n: u32, daa: u64) -> KeyUtxo {
    KeyUtxo { outpoint: op(10_000 + n), amount: 1_000 * KAS as u64, daa, key }
}
fn coin(who: &Keypair, n: u32) -> Vec<KeyUtxo> {
    vec![fund_at(xk(who), n, 6_000)]
}
fn late(who: &Keypair, n: u32, daa: u64) -> Vec<KeyUtxo> {
    vec![fund_at(xk(who), n, daa)]
}
fn terms() -> XTerms {
    XTerms { term: 6_048_000, mmr_bps: 500, g_bps: 50, liq_fee_bps: 50, keeper_fee_min: 10_000_000, carrier: 20_000_000, idle_daa: 864_000, grace_daa: 100, late_daa: 100, quiet_daa: 20 }
}
/// A birth with byte `k` turned.
fn turned(b: Birth, k: usize) -> Birth {
    let mut b = b;
    b[k] ^= 1;
    b
}

struct W {
    a: Keypair,
    b: Keypair,
    c: Keypair,
    f: Keypair,
    keys: KeySet,
    lib: [u8; 32],
    scripts: Vec<LibScript>,
    oid: Hash,
    market: CMarket,
    most: RefCell<HashMap<String, usize>>,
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
        [&self.a, &self.b, &self.c, &self.f].into_iter().find(|k| xk(k) == *key).expect("a key of the world")
    }
    fn anchor(&self, n: u32) -> Anchor {
        OLive { s: (), value: KAS as u64, id: Some(self.oid), op: op(n), daa: 6_000 }
    }
}

fn world() -> W {
    let (a, b, c, f) = (kp(1), kp(2), kp(3), kp(9));
    let mut keys = KeySet::new();
    for k in [&a, &b, &c, &f] {
        keys.add_keypair(*k);
    }
    let market = CMarket::testnet([0x53; 32], [0xc0; 32]);
    let funds = vec![KeyUtxo { amount: 2_000 * KAS as u64, ..fund_at(xk(&f), 1, 6_000) }];
    let (g, lib) = eb::either_lib_genesis(1, 11 * KAS as u64, None, Payer { funds: &funds, change_to: xk(&f), rate: MIN_FEE_RATE }).expect("genesis");
    let gs = g.sign(&keys).expect("genesis signed");
    let scripts = eb::either_lib_scripts(&gs.tx, 6_000);
    W { a, b, c, f, keys, lib, scripts, oid: Hash::from_bytes([0x52; 32]), market, most: RefCell::new(HashMap::new()) }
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

/// Built, signed and run: taken by every input, or the test fails. The deepest stack of each script input is kept.
fn ok(w: &W, what: &str, b: &OBuilt) -> OSigned {
    let sg = b.sign(&w.keys).unwrap_or_else(|e| panic!("{what}: the builder: {e}"));
    let v = kpf_protocol::verify::verify(&sg.tx, &sg.entries);
    assert!(v.is_ok(), "{what}: refused at {:?}: {:?}", (0..sg.tx.inputs.len()).filter(|i| !v.input_ok(*i)).collect::<Vec<_>>(), v.errors());
    for (i, l) in b.input_labels.iter().enumerate() {
        if l.starts_with("Kpf") && l != "KpfObject" {
            let (_, d) = stack::deepest_at(&sg, i);
            let mut m = w.most.borrow_mut();
            let e = m.entry(l.clone()).or_insert(0);
            *e = (*e).max(d);
        }
    }
    sg
}

/// The inputs that refuse `b`, signed.
fn refused(w: &W, b: &OBuilt) -> Vec<usize> {
    let sg = b.sign(&w.keys).unwrap_or_else(|e| panic!("the builder: {e}"));
    let v = kpf_protocol::verify::verify(&sg.tx, &sg.entries);
    (0..sg.tx.inputs.len()).filter(|i| !v.input_ok(*i)).collect()
}

fn copy_at(b: &OBuilt, name: &str) -> usize {
    b.input_labels.iter().position(|l| l == name).unwrap_or_else(|| panic!("no input runs {name}: {:?}", b.input_labels))
}

/// `b` with the object of state `was` written as `now` instead.
fn rewritten(w: &W, b: &OBuilt, was: &[u8; 32], now: &[u8; 32]) -> OBuilt {
    let mut f = b.clone();
    let k = f.tx.outputs.iter().position(|x| x.script_public_key == hash_spk(&w.lib, was)).expect("the object's output");
    f.tx.outputs[k].script_public_key = hash_spk(&w.lib, now);
    f
}

/// `b` written with the state `was` as `now` is refused by the script `name` alone.
fn refused_by(w: &W, what: &str, b: &OBuilt, was: &[u8; 32], now: &[u8; 32], name: &str) {
    assert_ne!(was, now, "{what}: a forgery writes another state");
    assert_eq!(refused(w, &rewritten(w, b, was, now)), vec![copy_at(b, name)], "{what}: refused by {name} alone");
}

// ---------------------------------------------------------------- the form of both margins (183 bytes)

fn order(w: &W, owner: &Keypair, way: i64, units: i64, fee: i64) -> BilateralOrder {
    BilateralOrder { tpl: w.tpl().hash(), owner: xk(owner), direction: way, left: units * SC, price: P10, margin: 10 * KAS, tip: 0, counter_margin: 0, margin_cap: 0, min_fill: 0, expiry: 0, fee, first: 0 }
}

/// `o` placed through an anchor, landed at `daa`.
fn place(w: &W, o: &BilateralOrder, n: u32, daa: u64) -> OLive<BilateralOrder> {
    let who = w.who_of(&o.owner);
    let f = coin(who, n);
    let b = tb::bilateral_place(&w.lib, &w.anchor(n), &w.script("KpfOrderPlace"), o, w.payer(who, &f)).expect("a placement");
    find(w, &ok(w, "an order placed", &b), &o.hash(), *o, daa)
}

/// The long `l` and the short `s` matched whole by `KpfOrderMatch`: the transaction, and the position live.
fn matched(w: &W, l: &OLive<BilateralOrder>, s: &OLive<BilateralOrder>, n: u32) -> (OBuilt, OLive<Bilateral>) {
    let f = coin(&w.f, n);
    let (b, m) = tb::bilateral_match(&w.lib, &w.tpl(), l, s, &w.script("KpfOrderMatch"), l.s.left, P10, w.payer(&w.f, &f)).expect("a match");
    assert_eq!(m.position.birth, match_birth(&l.op, &s.op), "the builder writes the birth of the two orders' outpoints");
    let sg = ok(w, "a match", &b);
    let pos = find(w, &sg, &m.position.hash(), m.position.clone(), 6_000);
    (b, pos)
}

/// A position of 183 bytes from a match at the engine: `owner_long` long `units` at 10 against `owner_short`, 10 KAS
/// each, both orders landed at 6,000, with a fee number `fee` on the long (and its turn on the short).
fn pos183(w: &W, owner_long: &Keypair, owner_short: &Keypair, units: i64, fee: i64, n: u32) -> OLive<Bilateral> {
    let l = place(w, &order(w, owner_long, 1, units, fee), n, 6_000);
    let s = place(w, &order(w, owner_short, 2, units, -fee), n + 1, 6_000);
    matched(w, &l, &s, n + 2).1
}

/// The side's exit note of `x`, placed by its key through an anchor and holding `TICKET`.
fn ticket(w: &W, x: &Bilateral, side: i64, lo: i64, n: u32) -> OLive<ExitNote> {
    let note = ExitNote { hu: exit::hu_183(x, side, &Closes::WHOLE).unwrap(), key: x.key_of(side).unwrap(), side, lo, hi: 0, after: 0, expiry: 0, fee: FEE, k: 1, u_lo: 0, u_hi: 0 };
    note.check(TICKET).expect("an exit note place takes");
    let who = w.who_of(&note.key);
    let f = coin(who, n);
    let b = tb::bilateral_offer_place_as(&w.lib, &w.anchor(n), &w.script("KpfOfferPlaceBilateral"), &note.offer(), TICKET as u64, w.payer(who, &f)).expect("a placement");
    let sg = ok(w, "a ticket placed", &b);
    find(w, &sg, &note.hash(), note, 6_000)
}

/// Whether a ticket's `h` binds the birth: two positions alike but for it have two `h` (build L, docs/DESIGN-LAYOUT-W3.md,
/// 4.2: `h` binds 138..156).
fn h_binds_the_birth(x: &Bilateral) -> bool {
    exit::hu_183(x, SIDE_A, &Closes::WHOLE).unwrap() != exit::hu_183(&x.born(turned(x.birth, 0)), SIDE_A, &Closes::WHOLE).unwrap()
}

/// The stop of A of `pos` executed through `note` by a stranger, at the stop's line: built by the tool, or forged as the
/// model's arithmetic writes it where the tool refuses; the inputs that refuse it.
fn stop_refused(w: &W, pos: &OLive<Bilateral>, note: &OLive<ExitNote>, n: u32) -> Vec<usize> {
    // (At `T0`, or at the first grid time at or after both sides' times where the match stamped them later: `KpfBiState`
    // takes a close at no time before the side's own, on its grid of 100.)
    let t0 = (T0.max(pos.s.a_cooldown).max(pos.s.b_cooldown) + 99) / 100 * 100;
    let f = coin(&w.f, n);
    if let Ok((b, ..)) = tb::bilateral_exit(&w.lib, pos, note, &w.script("KpfBiState"), SIDE_A, &[STOP_LINE], t0, xk(&w.f), w.payer(&w.f, &f)) {
        return refused(w, &b);
    }
    let x = &pos.s;
    let named = x.end_named();
    let rows = x.trace_without_at(&[STOP_LINE], named, t0);
    let stater = xk(&w.f);
    let on = x.bound_by(KIND_POSITION_CLOSE, SIDE_A, t0, &stater);
    let e = on.ended(KIND_POSITION_CLOSE, SIDE_A, named, &rows, &stater).unwrap_or(BilateralEnd { pay_a: x.a_margin, pay_b: x.b_margin, fee: 0, to_applier: 0 });
    let e = on.exit_end(&e, SIDE_A, &stater, FEE).unwrap_or(e);
    let mut list = on.end_outs(&e, &stater).expect("an end's entries").list().to_vec();
    list.push(Out { key: true, to: stater, value: FEE });
    let l = &x.legs[0];
    let leave = (named == 1).then(|| (kpf_protocol::reserve::Head::of(l), kpf_protocol::reserve::units_of(l)));
    let tk = PosWithdraw { side: SIDE_A, amount: e.fee, rows, skip: named, leave };
    let st = Statement { position: on.hash(), dispute_period: x.dispute_period, max_delay: x.t.late_daa, kind: KIND_POSITION_CLOSE, t0: t0, arg: tk.arg(), outs: Outs::of(&list).expect("entries"), bond: x.bond_of(SIDE_A), stater_key: stater, held: pos.value as i64 };
    let mut b = tb::bilateral_state_exit(&w.lib, pos, note, &w.script("KpfBiState"), &st, &tk.said(), w.payer(&w.f, &f)).expect("built");
    b.tx.lock_time = t0 as u64;
    refused(w, &b)
}

// ---------------------------------------------------------------- the form of 249 bytes

struct Opened {
    r: OLive<Reserve>,
    seed: [u8; 32],
}

fn open(w: &W, owner: &Keypair, held: i64, n: u32) -> Opened {
    let anchor = w.anchor(n);
    let f = coin(owner, n);
    let (b, r) = eb::reserve_open_bilateral(&w.lib, &anchor, &w.script("KpfResOpenBilateral"), terms(), w.tpl().committee, xk(owner), held, 1_000, w.payer(owner, &f)).expect("an opening");
    let sg = ok(w, "a reserve opened", &b);
    Opened { r: find(w, &sg, &r.hash(), r, 6_000), seed: thb::reserve_seed(&anchor) }
}

thread_local! {
    static TERMS: RefCell<HashMap<[u8; 32], Vec<u8>>> = RefCell::new(Default::default());
}
fn known(b: Vec<u8>) -> [u8; 32] {
    let h = blake2b(&b);
    TERMS.with(|m| m.borrow_mut().insert(h, b));
    h
}
fn shown(h: &[u8; 32]) -> Vec<u8> {
    TERMS.with(|m| m.borrow().get(h).cloned()).unwrap_or_else(|| h.to_vec())
}

fn order_e(w: &W, owner: &Keypair, r: Option<&Opened>, way: i64, units: i64, fee: i64) -> EitherOrder {
    EitherOrder { tpl: known(w.tpl().bytes()), owner: xk(owner), sid: r.map(|o| o.r.s.sid).unwrap_or(NONE), direction: way + TAKES_BEHIND, left: units * SC, price: P10, margin: if r.is_some() { BEHIND_LEAST } else { 10 * KAS }, tip: 0, counter_margin: 0, margin_cap: 0, min_fill: 0, expiry: 0, fee, first: 0 }
}

fn place_e(w: &W, o: &EitherOrder, n: u32) -> OLive<EitherOrder> {
    let who = w.who_of(&o.owner);
    let f = coin(who, n);
    let b = eb::place_behind(&w.lib, &w.anchor(n), &w.script("KpfOrderPlace"), o, &shown(&o.tpl), w.payer(who, &f)).expect("a placement");
    find(w, &ok(w, "an order placed", &b), &o.hash(), *o, 6_000)
}

/// `long` and `short` matched whole by `KpfOrderMatchBehind`, the reserve `r` behind the side whose order names it: the
/// transaction, what it made, the position live and the reserve after its take.
fn match249(w: &W, long: &OLive<EitherOrder>, short: &OLive<EitherOrder>, r: &Opened, n: u32) -> (OBuilt, eb::MatchedBehind, OLive<Either>, Opened) {
    let takes: Vec<LibScript> = w.scripts.iter().filter(|s| s.s == "KpfResTakeLeg").cloned().collect();
    let bh = Behind { reserve: &r.r, seed: r.seed, row: 0, take: &takes[0] };
    let (a, b) = if long.s.sid == r.r.s.sid { (Some(&bh), None) } else { (None, Some(&bh)) };
    let f = coin(&w.f, n);
    let (bt, mb) = eb::match_behind(&w.lib, &w.tpl(), long, short, a, b, &w.script("KpfOrderMatchBehind"), long.s.left, P10, w.payer(&w.f, &f)).expect("a match of one side behind");
    assert_eq!(mb.m.position.x.birth, match_birth(&long.op, &short.op), "the builder writes the birth of the two orders' outpoints");
    let sg = ok(w, "a match of one side behind", &bt);
    let pos = find(w, &sg, &mb.m.position.hash(), mb.m.position.clone(), 6_000);
    let after = mb.a.or(mb.b).expect("the reserve after its take");
    let r2 = Opened { r: find(w, &sg, &after.hash(), after, 6_000), seed: r.seed };
    (bt, mb.clone(), pos, r2)
}

/// A position of 249 bytes: `a` long `units` at 10 in the position against `b` short behind `r`, with a fee number `fee`
/// on the long (its turn on the short); the position and the reserve after.
fn pos249(w: &W, a: &Keypair, b: &Keypair, r: &Opened, units: i64, fee: i64, n: u32) -> (OLive<Either>, Opened) {
    let long = place_e(w, &order_e(w, a, None, 1, units, fee), n);
    let short = place_e(w, &order_e(w, b, Some(r), 2, units, -fee), n + 1);
    let (_, _, pos, r2) = match249(w, &long, &short, r, n + 2);
    (pos, r2)
}

// ---------------------------------------------------------------- 1. IR14-2's book

#[test]
fn br_1_ir14_2_two_matches_of_one_stamp_have_two_births() {
    br_1_in(&world());
}

fn br_1_in(w: &W) {
    let long = order(w, &w.a, 1, 10, 0);
    let (l1, s1) = (place(w, &long, 400, 7_001), place(w, &order(w, &w.b, 2, 10, 0), 401, 6_900));
    let (l2, s2) = (place(w, &long, 403, 7_002), place(w, &order(w, &w.c, 2, 10, 0), 404, 6_950));
    let (_, p1) = matched(w, &l1, &s1, 402);
    let (_, p2) = matched(w, &l2, &s2, 405);
    assert_eq!((p1.s.a_cooldown, p2.s.a_cooldown), (7_002, 7_002), "two landings, one stamp");
    assert_eq!(p1.s.fixed_hash(), p2.s.fixed_hash(), "the fixed part binds no key");
    assert_eq!((p1.s.birth, p2.s.birth), (match_birth(&l1.op, &s1.op), match_birth(&l2.op, &s2.op)));
    assert_ne!(p1.s.birth, p2.s.birth, "two matches spend four outpoints: two births");
    // (The moving parts differ in B's key and in the birth alone.)
    let (m1, m2) = (p1.s.moving(), p2.s.moving());
    let apart: Vec<usize> = (0..183).filter(|i| m1[*i] != m2[*i]).collect();
    assert!(apart.iter().all(|i| (34..66).contains(i) || (139..147).contains(i) || (148..156).contains(i)), "{apart:?}");
    let n1 = ticket(w, &p1.s, SIDE_A, STOP, 410);
    if h_binds_the_birth(&p1.s) {
        assert!(!n1.s.of_183(&p2.s), "the ticket of the position against B no longer fits the position against C");
        assert!(!stop_refused(w, &p2, &n1, 411).is_empty(), "at the engine: P1's ticket refused on P2");
        assert!(stop_refused(w, &p1, &n1, 412).is_empty(), "and taken on P1");
        println!("IR14-2 closed: two births, the ticket's h binds them, P1's ticket refused on P2");
    } else {
        assert!(n1.s.of_183(&p2.s), "the ticket's h binds no birth yet (build L binds 138..156): it fits the twin");
        println!("IR14-2: two births written; the ticket refuses the twin once its h binds them (build L)");
    }
}

// ---------------------------------------------------------------- 2. an offered side binds it

#[test]
fn br_2_an_offer_of_one_twin_is_refused_on_the_other() {
    br_2_in(&world());
}

fn br_2_in(w: &W) {
    // A's two orders and B's two, alike, all landed at 6,000: two positions of one stamp, the same keys, terms, legs and
    // margins.
    let (l1, s1) = (place(w, &order(w, &w.a, 1, 10, 0), 500, 6_000), place(w, &order(w, &w.b, 2, 10, 0), 501, 6_000));
    let (l2, s2) = (place(w, &order(w, &w.a, 1, 10, 0), 502, 6_000), place(w, &order(w, &w.b, 2, 10, 0), 503, 6_000));
    let (_, p1) = matched(w, &l1, &s1, 504);
    let (_, p2) = matched(w, &l2, &s2, 505);
    assert_eq!(p1.s.born(BIRTH_NONE).hash(), p2.s.born(BIRTH_NONE).hash(), "but for their births, the twins are one state");
    assert_ne!(p1.s.hash(), p2.s.hash(), "their births tell them apart");
    let o = p1.s.offered(SIDE_A, 3 * KAS, 0, [0; 32], 9_000).expect("offered");
    assert!(o.of_position(&p1.s) && !o.of_position(&p2.s), "the note binds the moving part, the birth in it");
    let f = coin(&w.a, 506);
    let sg = ok(w, "A's side of P1 offered", &tb::bilateral_offer_place(&w.lib, &w.anchor(506), &w.script("KpfOfferPlaceBilateral"), &o, o.least() as u64, w.payer(&w.a, &f)).expect("placed"));
    let note = find(w, &sg, &o.hash(), o, 6_000);
    // Taken on P1.
    let f = coin(&w.c, 507);
    let (b1, next1) = tb::bilateral_offer_take(&w.lib, &p1, &note, &w.script("KpfOfferTakeBilateral"), xk(&w.c), 0, w.payer(&w.c, &f)).expect("taken on P1");
    ok(w, "the offer taken on P1", &b1);
    assert_eq!(next1.birth, p1.s.birth, "the taking carries the birth");
    // On P2, as the model would write it there: refused by the take.
    let (_, paid) = p1.s.taken(&note.s, xk(&w.c), 0, 6_000, 6_000, p1.value as i64, note.value as i64).expect("the model's taking of P1");
    let next2 = next1.born(p2.s.birth);
    let f = coin(&w.c, 508);
    let b2 = tb::bilateral_offer_take_as(&w.lib, &p2, &note, &w.script("KpfOfferTakeBilateral"), xk(&w.c), 0, &next2, p2.value, paid, 0, w.payer(&w.c, &f)).expect("built");
    assert_eq!(refused(w, &b2), vec![copy_at(&b2, "KpfOfferTakeBilateral")], "P1's offer on its twin P2: refused by the take");
}

// ---------------------------------------------------------------- 3. the four merges

#[test]
fn br_3_a_merge_writes_a_birth_of_the_two() {
    br_3_in(&world());
}

fn br_3_in(w: &W) {
    // KpfBiMerge: two positions of A and B.
    let (x1, x2) = (pos183(w, &w.a, &w.b, 10, 0, 600), pos183(w, &w.a, &w.b, 4, 0, 610));
    let f = coin(&w.f, 620);
    let (b, one) = tb::bilateral_merge(&w.lib, &x1, &x2, &w.script("KpfBiMerge"), By::Nobody, w.payer(&w.f, &f)).expect("a merge");
    ok(w, "KpfBiMerge", &b);
    assert_eq!(one.birth, merge_birth(&x1.s.birth, &x2.s.birth), "a birth of the two births");
    assert_ne!(merge_birth(&x1.s.birth, &x2.s.birth), merge_birth(&x2.s.birth, &x1.s.birth), "the order counts");
    merge_forged(w, &b, &one, &x1.s.birth, &x2.s.birth, "KpfBiMerge");
    // KpfBiMergeHoldingFee: two positions with a fee, both keys signing.
    let (y1, y2) = (pos183(w, &w.a, &w.b, 10, 100, 630), pos183(w, &w.a, &w.b, 4, 100, 640));
    assert!(y1.s.has_fee() && y2.s.has_fee());
    let f = coin(&w.f, 650);
    let (b, one) = tb::bilateral_merge_fee(&w.lib, &y1, &y2, &w.script("KpfBiMergeHoldingFee"), w.payer(&w.f, &f)).expect("a merge of fee positions");
    ok(w, "KpfBiMergeHoldingFee", &b);
    assert_eq!(one.birth, merge_birth(&y1.s.birth, &y2.s.birth));
    merge_forged(w, &b, &one, &y1.s.birth, &y2.s.birth, "KpfBiMergeHoldingFee");
    // KpfBiMergeBehind: two positions of A in the position and B behind one reserve.
    let r = open(w, &w.b, 300 * KAS, 660);
    let (e1, r) = pos249(w, &w.a, &w.b, &r, 10, 0, 661);
    let (e2, _) = pos249(w, &w.a, &w.b, &r, 4, 0, 665);
    let f = coin(&w.f, 670);
    let (b, one) = eb::merge_behind(&w.lib, &e1, &e2, &w.script("KpfBiMergeBehind"), By::Nobody, w.payer(&w.f, &f)).expect("a merge behind");
    ok(w, "KpfBiMergeBehind", &b);
    assert_eq!(one.x.birth, merge_birth(&e1.s.x.birth, &e2.s.x.birth));
    merge_forged_249(w, &b, &one, &e1.s.x.birth, &e2.s.x.birth, "KpfBiMergeBehind");
    // KpfBiMergeHoldingFeeBehind: the same with a fee, both keys signing.
    let r = open(w, &w.b, 300 * KAS, 680);
    let (g1, r) = pos249(w, &w.a, &w.b, &r, 10, 100, 681);
    let (g2, _) = pos249(w, &w.a, &w.b, &r, 4, 100, 685);
    assert!(g1.s.flagged() && g2.s.flagged());
    let f = coin(&w.f, 690);
    let (b, one) = eb::merge_behind_fee(&w.lib, &g1, &g2, &w.script("KpfBiMergeHoldingFeeBehind"), w.payer(&w.f, &f)).expect("a merge of fee positions behind");
    ok(w, "KpfBiMergeHoldingFeeBehind", &b);
    assert_eq!(one.x.birth, merge_birth(&g1.s.x.birth, &g2.s.x.birth));
    merge_forged_249(w, &b, &one, &g1.s.x.birth, &g2.s.x.birth, "KpfBiMergeHoldingFeeBehind");
}

/// The merge `b`, which wrote `one`, writing another birth instead: the first's, the second's, the reverse order's, none,
/// or its own a byte off; each refused by `name` alone.
fn merge_forged(w: &W, b: &OBuilt, one: &Bilateral, first: &Birth, second: &Birth, name: &str) {
    let mut others = vec![("the first's birth", *first), ("the second's", *second), ("of the two the other way round", merge_birth(second, first)), ("none", BIRTH_NONE)];
    others.extend(TURNED.iter().map(|k| ("a byte off", turned(one.birth, *k))));
    for (what, bb) in others {
        refused_by(w, &format!("{name}: {what}"), b, &one.hash(), &one.born(bb).hash(), name);
    }
}

fn merge_forged_249(w: &W, b: &OBuilt, one: &Either, first: &Birth, second: &Birth, name: &str) {
    let mut others = vec![("the first's birth", *first), ("the second's", *second), ("of the two the other way round", merge_birth(second, first))];
    others.extend(TURNED.iter().map(|k| ("a byte off", turned(one.x.birth, *k))));
    for (what, bb) in others {
        let forged = Either { x: one.x.born(bb), ..one.clone() };
        refused_by(w, &format!("{name}: {what}"), b, &one.hash(), &forged.hash(), name);
    }
}

// ---------------------------------------------------------------- 4. a merge and a net back

#[test]
fn br_4_a_merge_and_a_net_back_bring_no_birth_back() {
    br_4_in(&world());
}

fn br_4_in(w: &W) {
    // P1: A long 10 at 10 against B; P2: A long 4; P3: B long 4 against A (A short 4). Every order landed at 6,000: every
    // side's time 6,000.
    let p1 = pos183(w, &w.a, &w.b, 10, 0, 700);
    let dead = ticket(w, &p1.s, SIDE_A, STOP, 703);
    let p2 = pos183(w, &w.a, &w.b, 4, 0, 710);
    let p3 = pos183(w, &w.b, &w.a, 4, 0, 720);
    let f = coin(&w.f, 730);
    let (b, m1) = tb::bilateral_merge(&w.lib, &p1, &p2, &w.script("KpfBiMerge"), By::Nobody, w.payer(&w.f, &f)).expect("P1 and P2 merged");
    let lm1 = find(w, &ok(w, "P1 and P2 merged", &b), &m1.hash(), m1.clone(), 6_300);
    assert!(!dead.s.of_183(&m1), "the merge moved the fixed part: P1's ticket is dead");
    let f = late(&w.f, 731, 6_700);
    let (b, m2) = tb::bilateral_merge(&w.lib, &lm1, &p3, &w.script("KpfBiMerge"), By::Nobody, w.payer(&w.f, &f)).expect("and P3, turned");
    let lm2 = find(w, &ok(w, "and P3, turned", &b), &m2.hash(), m2.clone(), 6_800);
    assert_eq!(m2.legs.len(), 3);
    // The long 4 and the short 4 set off whole: one leg left, P1's.
    let f = late(&w.f, 732, 7_200);
    let (b, net) = tb::bilateral_net(&w.lib, &lm2, &w.script("KpfBiNet"), 1, 2, 0, By::Nobody, w.payer(&w.f, &f)).expect("netted back");
    ok(w, "netted back to P1's leg", &b);
    let BilateralNet::Goes(back) = net else { panic!("one leg goes on") };
    assert_eq!(back.fixed_hash(), p1.s.fixed_hash(), "the fixed part is P1's again");
    assert_eq!(back.a_cooldown, p1.s.a_cooldown, "and A's time");
    assert_eq!(back.birth, merge_birth(&merge_birth(&p1.s.birth, &p2.s.birth), &p3.s.birth), "the birth is the merges', carried by the net");
    assert_ne!(back.birth, p1.s.birth, "no act brings P1's birth back");
    if h_binds_the_birth(&p1.s) {
        assert!(!dead.s.of_183(&back), "P1's dead ticket does not fit the position netted back");
        let lb = OLive { s: back.clone(), value: back.pot() as u64, ..lm2.clone() };
        assert!(!stop_refused(w, &lb, &dead, 740).is_empty(), "at the engine: refused");
        println!("a merge and a net back to P1's leg: P1's dead ticket refused by the birth");
    } else {
        assert!(dead.s.of_183(&back), "until the ticket's h binds the birth (build L), the way back of IR12-9 stays");
        println!("a merge and a net back to P1's leg: a fresh birth, which the ticket's h binds with build L");
    }
}

// ---------------------------------------------------------------- 5. every carrier keeps it

#[test]
fn br_5_every_carrier_keeps_it() {
    br_5_in(&world());
}

fn br_5_in(w: &W) {
    let pos = pos183(w, &w.a, &w.b, 10, 0, 800);
    let birth = pos.s.birth;
    let carried = |what: &str, b: &OBuilt, after: &Bilateral, name: &str| {
        assert_eq!(after.birth, birth, "{what}: the birth carried");
        ok(w, what, b);
        for k in TURNED {
            refused_by(w, &format!("{what}: the birth a byte off"), b, &after.hash(), &after.born(turned(birth, k)).hash(), name);
        }
    };
    // The addition.
    let f = late(&w.f, 801, 6_100);
    let (b, next) = tb::bilateral_deposit(&w.lib, &pos, &w.script("KpfBiDeposit"), SIDE_B, KAS, w.payer(&w.f, &f)).expect("an addition");
    carried("an addition", &b, &next, "KpfBiDeposit");
    // The hand-over of B's side to C.
    let f = late(&w.b, 802, 6_100);
    let (b, next) = tb::bilateral_hand_over(&w.lib, &pos, &w.script("KpfBiHandOver"), SIDE_B, xk(&w.c), 0, w.payer(&w.b, &f)).expect("a hand-over");
    carried("a hand-over", &b, &next, "KpfBiHandOver");
    // An offer of A's side taken by C.
    let o = pos.s.offered(SIDE_A, 3 * KAS, 0, [0; 32], 9_000).expect("offered");
    let f = coin(&w.a, 803);
    let sg = ok(w, "A's side offered", &tb::bilateral_offer_place(&w.lib, &w.anchor(803), &w.script("KpfOfferPlaceBilateral"), &o, o.least() as u64, w.payer(&w.a, &f)).expect("placed"));
    let note = find(w, &sg, &o.hash(), o, 6_000);
    let f = coin(&w.c, 804);
    let (b, next) = tb::bilateral_offer_take(&w.lib, &pos, &note, &w.script("KpfOfferTakeBilateral"), xk(&w.c), 0, w.payer(&w.c, &f)).expect("an offer taken");
    carried("an offer taken", &b, &next, "KpfOfferTakeBilateral");
    // A withdrawal of A stated: the statement binds the position with its birth and writes the position after with it;
    // applied, that position.
    let f = coin(&w.a, 805);
    let (b, st, tk) = tb::bilateral_withdraw(&w.lib, &pos, &w.script("KpfBiState"), SIDE_A, KAS, &[P10], T0, w.payer(&w.a, &f)).expect("a withdrawal");
    let on = pos.s.bound(KIND_POSITION_WITHDRAW, SIDE_A, T0);
    assert_eq!((on.birth, st.position), (birth, on.hash()), "the statement binds the position, its birth in it");
    let after = on.took_at(SIDE_A, KAS, &tk.rows, T0).expect("the position after");
    assert_eq!((after.birth, st.outs.list()[0].to), (birth, after.hash()), "the statement's position after carries the birth");
    let sg = ok(w, "a withdrawal stated", &b);
    let live = nth(&sg, 0, st, LANDED);
    let f = coin(&w.f, 806);
    let ba = tb::bilateral_apply(&w.lib, &live, &w.script("KpfStmtApply"), w.payer(&w.f, &f)).expect("an apply");
    let sa = ok(w, "the withdrawal applied", &ba);
    assert_eq!(sa.tx.outputs[0].script_public_key, hash_spk(&w.lib, &after.hash()), "applied: the position after, its birth in it");
    // The same withdrawal landed late (beyond the max delay): voided, the position back as the statement bound it.
    let f = coin(&w.a, 807);
    let (b, st, _) = tb::bilateral_withdraw(&w.lib, &pos, &w.script("KpfBiState"), SIDE_A, KAS, &[P10], T0, w.payer(&w.a, &f)).expect("a withdrawal");
    let sg = ok(w, "a withdrawal stated, landing late", &b);
    let landed = (T0 + 300) as u64;
    let live = nth(&sg, 0, st.clone(), landed);
    let f = coin(&w.c, 808);
    let bv = tb::bilateral_void(&w.lib, &live, &on, &w.script("KpfStmtVoid"), xk(&w.c), w.payer(&w.c, &f)).expect("a void");
    let back = on.voided(&st, landed);
    assert_eq!(back.birth, birth, "the void gives the position back with its birth");
    let sv = ok(w, "the late withdrawal voided", &bv);
    find(w, &sv, &back.hash(), back.clone(), landed + 10);
    // A part of A: 2 of its 10 units cut, applied.
    let f = coin(&w.a, 809);
    let (b, st, tk) = tb::bilateral_part(&w.lib, &pos, &w.script("KpfBiState"), SIDE_A, 0, 2 * SC, &[P10], T0, w.payer(&w.a, &f)).expect("a part");
    let after = on.took_cut_at(SIDE_A, 0, 2 * SC, &tk.rows, T0).expect("the position after the part");
    assert_eq!((after.birth, after.legs[0].size, st.outs.list()[0].to), (birth, 8 * SC, after.hash()), "a part carries the birth");
    let sg = ok(w, "a part stated", &b);
    let live = nth(&sg, 0, st, LANDED);
    let f = coin(&w.f, 810);
    let sa = ok(w, "the part applied", &tb::bilateral_apply(&w.lib, &live, &w.script("KpfStmtApply"), w.payer(&w.f, &f)).expect("an apply"));
    assert_eq!(sa.tx.outputs[0].script_public_key, hash_spk(&w.lib, &after.hash()));
    // A net: of a position of two legs (P and a second merged), carrying the merge's birth.
    let q = pos183(w, &w.b, &w.a, 4, 0, 820);
    let f = coin(&w.f, 823);
    let (b, m) = tb::bilateral_merge(&w.lib, &pos, &q, &w.script("KpfBiMerge"), By::Nobody, w.payer(&w.f, &f)).expect("a merge");
    let lm = find(w, &ok(w, "a merge", &b), &m.hash(), m.clone(), 6_300);
    let f = late(&w.f, 824, 7_000);
    let (b, net) = tb::bilateral_net(&w.lib, &lm, &w.script("KpfBiNet"), 0, 1, 0, By::Nobody, w.payer(&w.f, &f)).expect("a net");
    let BilateralNet::Goes(y) = net else { panic!("goes on") };
    assert_eq!(y.birth, m.birth, "the net carries the merge's birth");
    for k in TURNED {
        refused_by(w, "a net: the birth a byte off", &b, &y.hash(), &y.born(turned(y.birth, k)).hash(), "KpfBiNet");
    }
    ok(w, "a net", &b);
    // The 249 form: A in the position, B behind R.
    let r = open(w, &w.b, 300 * KAS, 830);
    let (e, r) = pos249(w, &w.a, &w.b, &r, 10, 0, 831);
    let birth = e.s.x.birth;
    let carried_249 = |what: &str, b: &OBuilt, after: &Either, name: &str| {
        assert_eq!(after.x.birth, birth, "{what}: the birth carried");
        ok(w, what, b);
        for k in TURNED {
            let forged = Either { x: after.x.born(turned(birth, k)), ..after.clone() };
            refused_by(w, &format!("{what}: the birth a byte off"), b, &after.hash(), &forged.hash(), name);
        }
    };
    let f = late(&w.f, 840, 6_100);
    let (b, next) = eb::deposit_behind(&w.lib, &e, &w.script("KpfBiDepositBehind"), SIDE_A, KAS, w.payer(&w.f, &f)).expect("an addition");
    carried_249("an addition behind", &b, &next, "KpfBiDepositBehind");
    let f = late(&w.c, 841, 6_100);
    let (b, h) = eb::hand_over_behind(&w.lib, &e, &w.script("KpfBiHandOverBehind"), SIDE_A, xk(&w.c), None, 10 * KAS, 0, 0, w.payer(&w.c, &f)).expect("a hand-over of A's side");
    carried_249("a hand-over behind", &b, &h.position, "KpfBiHandOverBehind");
    let o = e.s.offered(SIDE_A, 3 * KAS, 0, NONE, 9_000).expect("offered");
    let f = coin(&w.a, 842);
    let sg = ok(w, "A's side offered", &tb::bilateral_offer_place(&w.lib, &w.anchor(842), &w.script("KpfOfferPlaceBilateral"), &o, o.least() as u64, w.payer(&w.a, &f)).expect("placed"));
    let note = find(w, &sg, &o.hash(), o, 6_000);
    let f = late(&w.c, 843, 6_100);
    let (b, h) = eb::offer_take_behind(&w.lib, &e, &note, &w.script("KpfOfferTakeBehind"), xk(&w.c), None, 0, w.payer(&w.c, &f)).expect("an offer taken behind");
    carried_249("an offer taken behind", &b, &h.position, "KpfOfferTakeBehind");
    // B's mark (behind R) at 9.70, applied with R: the position as it goes on.
    let down = 970_000_000;
    let f = coin(&w.b, 844);
    let show = e.s.mark_shows(SIDE_B, down, T0, e.value as i64).is_some();
    let (b, st, tk, m) = eb::mark_behind(&w.lib, &e, &w.script("KpfBiStateBehind"), SIDE_B, 0, down, T0, show.then_some(&r.r), w.payer(&w.b, &f)).expect("B's mark");
    assert_eq!(m.next.x.birth, birth, "the mark's position after carries the birth");
    let sg = ok(w, "B's mark stated", &b);
    let rr = if show { find(w, &sg, &r.r.s.hash(), r.r.s, 6_000) } else { r.r.clone() };
    let live = nth(&sg, 0, st, LANDED);
    let on = e.s.bound(KIND_POSITION_WITHDRAW, SIDE_B, T0);
    let f = coin(&w.f, 845);
    let (b, ma) = eb::apply_mark_behind(&w.lib, &live, &on, &tk, &rr, &w.script("KpfBiApplyWithdrawBehind"), w.payer(&w.f, &f)).expect("an apply");
    assert!(ma.whole, "R pays B's mark: {:?}", ma.why);
    carried_249("B's mark applied", &b, &ma.position, "KpfBiApplyWithdrawBehind");
    // A net behind: A long 10 and A short 4 (B long 4 behind R, turned) merged and set off.
    let r = open(w, &w.b, 300 * KAS, 850);
    let (e1, r) = pos249(w, &w.a, &w.b, &r, 10, 0, 851);
    let long = place_e(w, &order_e(w, &w.b, Some(&r), 1, 4, 0), 855);
    let short = place_e(w, &order_e(w, &w.a, None, 2, 4, 0), 856);
    let (_, _, e2, _) = match249(w, &long, &short, &r, 857);
    let f = coin(&w.f, 860);
    let (b, one) = eb::merge_behind(&w.lib, &e1, &e2, &w.script("KpfBiMergeBehind"), By::Nobody, w.payer(&w.f, &f)).expect("a merge behind");
    let lo = find(w, &ok(w, "a merge behind", &b), &one.hash(), one.clone(), 6_300);
    let f = late(&w.f, 861, 7_000);
    let (b, after, _, _) = eb::net_behind(&w.lib, &lo, &w.script("KpfBiNetBehind"), 0, 1, By::Nobody, w.payer(&w.f, &f)).expect("a net behind");
    assert_eq!((after.x.birth, after.x.legs.len()), (one.x.birth, 1), "the net behind carries the merge's birth");
    let birth = one.x.birth;
    ok(w, "a net behind", &b);
    for k in TURNED {
        let forged = Either { x: after.x.born(turned(birth, k)), ..after.clone() };
        refused_by(w, "a net behind: the birth a byte off", &b, &after.hash(), &forged.hash(), "KpfBiNetBehind");
    }
}

// ---------------------------------------------------------------- 6. every writer a byte off

#[test]
fn br_6_every_writer_a_byte_off_is_refused() {
    br_6_in(&world());
}

fn br_6_in(w: &W) {
    // KpfOrderMatch.
    let l = place(w, &order(w, &w.a, 1, 10, 0), 900, 6_000);
    let s = place(w, &order(w, &w.b, 2, 10, 0), 901, 6_000);
    let (b, pos) = matched(w, &l, &s, 902);
    for k in TURNED {
        refused_by(w, "KpfOrderMatch: the birth a byte off", &b, &pos.s.hash(), &pos.s.born(turned(pos.s.birth, k)).hash(), "KpfOrderMatch");
    }
    refused_by(w, "KpfOrderMatch: no birth", &b, &pos.s.hash(), &pos.s.born(BIRTH_NONE).hash(), "KpfOrderMatch");
    refused_by(w, "KpfOrderMatch: the orders' outpoints the other way round", &b, &pos.s.hash(), &pos.s.born(match_birth(&s.op, &l.op)).hash(), "KpfOrderMatch");
    // KpfOrderMatchBehind: the position forged and shown so to the take, which reads no birth.
    let r = open(w, &w.b, 300 * KAS, 910);
    let long = place_e(w, &order_e(w, &w.a, None, 1, 10, 0), 911);
    let short = place_e(w, &order_e(w, &w.b, Some(&r), 2, 10, 0), 912);
    let (b, mb, e, _) = match249(w, &long, &short, &r, 913);
    let takes: Vec<LibScript> = w.scripts.iter().filter(|s| s.s == "KpfResTakeLeg").cloned().collect();
    let bh = Behind { reserve: &r.r, seed: r.seed, row: 0, take: &takes[0] };
    let mut forgeries: Vec<(String, Birth)> = TURNED.iter().map(|k| (format!("byte {k} off"), turned(e.s.x.birth, *k))).collect();
    forgeries.push(("no birth".into(), BIRTH_NONE));
    forgeries.push(("the outpoints the other way round".into(), match_birth(&short.op, &long.op)));
    for (what, bb) in forgeries {
        let mut m = mb.m.clone();
        m.position.x = m.position.x.born(bb);
        let f = coin(&w.f, 914);
        let fb = eb::match_behind_as(&w.lib, &w.tpl().bytes(), &long, &short, None, Some(&bh), &w.script("KpfOrderMatchBehind"), long.s.left, P10, &m, None, mb.b.as_ref(), w.payer(&w.f, &f)).expect("built");
        assert_eq!(refused(w, &fb), vec![copy_at(&fb, "KpfOrderMatchBehind")], "KpfOrderMatchBehind: the birth {what}: refused by the match alone");
    }
    let _ = b;
    // KpfBiNetHoldingFee: two fee positions merged by both, their legs of one direction made one.
    let (y1, y2) = (pos183(w, &w.a, &w.b, 10, 100, 920), pos183(w, &w.a, &w.b, 4, 100, 930));
    let f = coin(&w.f, 940);
    let (b, one) = tb::bilateral_merge_fee(&w.lib, &y1, &y2, &w.script("KpfBiMergeHoldingFee"), w.payer(&w.f, &f)).expect("a merge of fee positions");
    let lo = find(w, &ok(w, "a merge of fee positions", &b), &one.hash(), one.clone(), 6_300);
    let ep = one.net_entry(0, 1).expect("an entry");
    let f = late(&w.f, 941, 7_000);
    let (b, net) = tb::bilateral_net_fee(&w.lib, &lo, &w.script("KpfBiNetHoldingFee"), 0, 1, ep, one.net_fee_time(0, 1, 7_000), By::Both, w.payer(&w.f, &f)).expect("a net of fee legs");
    let BilateralNet::Goes(y) = net else { panic!("goes on") };
    assert_eq!((y.birth, y.legs.len()), (one.birth, 1), "KpfBiNetHoldingFee carries the merge's birth");
    ok(w, "KpfBiNetHoldingFee", &b);
    for k in TURNED {
        refused_by(w, "KpfBiNetHoldingFee: the birth a byte off", &b, &y.hash(), &y.born(turned(y.birth, k)).hash(), "KpfBiNetHoldingFee");
    }
    // (KpfBiNet a byte off: `br_5_every_carrier_keeps_it`.)
}

// ---------------------------------------------------------------- 7. sizes and stacks

#[test]
fn br_7_sizes_and_stacks() {
    let w = world();
    br_1_in(&w);
    br_2_in(&w);
    br_3_in(&w);
    br_4_in(&w);
    br_5_in(&w);
    br_6_in(&w);
    let len = |n: &str| code_of(n).map(|c| c.len()).unwrap_or(0);
    // (Before the birth: 3,029, 4,530, 2,445, 2,599, 2,970, 3,111, 3,843 and 6,902.)
    let sizes = [("KpfOrderMatch", 2_973), ("KpfOrderMatchBehind", 4_541), ("KpfBiMerge", 2_454), ("KpfBiMergeHoldingFee", 2_608), ("KpfBiMergeBehind", 2_979), ("KpfBiMergeHoldingFeeBehind", 3_119), ("KpfBiNet", 3_418), ("KpfBiNetHoldingFee", 6_285)];
    for (n, b) in sizes {
        assert_eq!(len(n), b, "{n}'s bytes");
    }
    let most = w.most.borrow().clone();
    println!("the deepest stack each script asked here, of 244: {most:?}");
    for (n, d) in &most {
        assert!(*d < 230, "{n}'s deepest stack {d} within the budget of 230");
    }
    // (The paths run here reach what the compiler's own analysis gives over every path, the entry padded until refused
    // (docs/DESIGN-LAYOUT-W3.md, 8). Before the birth: KpfOrderMatch 93, KpfOrderMatchBehind 117, KpfBiMerge 172,
    // KpfBiMergeHoldingFee 181, KpfBiMergeBehind 188, KpfBiMergeHoldingFeeBehind 197, KpfBiNet 148, KpfBiNetHoldingFee
    // 184.)
    let pinned = [("KpfOrderMatch", 88), ("KpfOrderMatchBehind", 114), ("KpfBiMerge", 169), ("KpfBiMergeHoldingFee", 178), ("KpfBiMergeBehind", 185), ("KpfBiMergeHoldingFeeBehind", 194), ("KpfBiNet", 136), ("KpfBiNetHoldingFee", 171)];
    for (n, d) in pinned {
        assert_eq!(most.get(n).copied(), Some(d), "{n}'s deepest stack");
    }
}
