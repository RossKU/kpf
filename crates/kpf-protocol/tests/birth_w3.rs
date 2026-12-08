//! Build BIRTH (docs/DESIGN-LAYOUT-W3.md, item 4: sections 5 and 9.2, and "As built, build BIRTH"): a position's birth,
//! 16 bytes at 138..156 of both moving parts, in place of the prices promised that no script read. A match writes the first
//! 16 bytes of `blake2b` of its two orders' outpoints, a merge of the two births, and every other script copies the
//! bytes. At the engine (`kpf_protocol::verify`), each transaction from the tool's builders, or from the model's
//! arithmetic where a test forges what no builder writes.
//!
//! - `birth_of_a_match`: `KpfOrderMatch` and `KpfOrderMatchBehind` write the birth of their two orders' outpoints, the
//!   long's first, as two pushed numbers; the model, shown the outpoints, writes the same.
//! - `birth_twins_of_one_stamp_and_one_counterparty`: review IR14-2's book with one counterparty: A's two orders landed at
//!   7,001 and 7,002, both matched with B's, give two positions alike in every byte but the birth. An offered side's note
//!   binds the birth with the moving part: A's note of the one is refused on the other at the engine and taken on its own.
//!   A ticket's `h` binds it too, as build L writes it (4.2): the engine takes a ticket on the twin exactly where the
//!   tool's `exit::hu_183` says it fits, which is never once `hu` binds the bytes.
//! - `birth_merged_and_netted_back`: the last path IR12-9 left open: a position merged with two others and netted back to
//!   its own one leg has its fixed part and its side's time again, but a fresh birth (the hash of the hash): its dead
//!   ticket does not fit it wherever `hu` binds the birth. Each merge's birth is the hash of the two, each net carries it.
//! - `birth_of_the_other_writers`: `KpfBiMergeBehind`, `KpfBiMergeHoldingFeeBehind` and `KpfBiMergeHoldingFee` write the
//!   births hashed, `KpfBiNetHoldingFee` carries the birth, each at the engine.
//! - `birth_kept_by_every_carrier`: on 183 bytes an addition, a hand-over, an offered side taken, a statement voided and a
//!   part applied carry the birth; on 249 bytes an addition, a hand-over and a close voided. A birth a byte off in the
//!   output of the addition and of the hand-over is refused at the engine.
//! - `birth_two_fills_of_one_order`: the one book's first landing (docs/DESIGN-ONE-BOOK.md, "As built, the corrections of
//!   review IR20") is untouched: two fills of one order carry one `first`, the resting order is chosen by it, and the two
//!   positions have two births, of two different outpoints of the order.
//! - `birth_sizes_and_stacks`: the eight scripts this build changed, their bytes and the deepest stack each asked over
//!   every path of this file on one world pinned (of 244; the project's budget 230).

use std::cell::RefCell;
use std::collections::HashMap;

use kaspa_consensus_core::tx::{TransactionId, TransactionOutpoint};
use kaspa_consensus_core::Hash;
use kpf_protocol::bilateral::*;
use kpf_protocol::bilateral_build as tb;
use kpf_protocol::cmarket::CMarket;
use kpf_protocol::committee::blake2b;
use kpf_protocol::cross::{XTerms, SIDE_A, SIDE_B};
use kpf_protocol::either::*;
use kpf_protocol::either_build::{self as eb, Behind};
use kpf_protocol::exit::{self, ExitNote};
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
/// A stop at 9.60 and its line at half the tolerance (g = 50 bp, q = 25 bp): 9.576.
const STOP: i64 = 960_000_000;
const STOP_LINE: i64 = 957_600_000;
const CID: [u8; 32] = [0x53; 32];
/// The fee the tool writes where the bond allows it: 0.2 KAS.
const FEE: i64 = 20_000_000;
/// What a ticket holds: 1 KAS.
const TICKET: i64 = exit::TICKET_VALUE_DEFAULT;

fn kp(seed: u8) -> Keypair {
    Keypair::from_secret_key(&Secp256k1::new(), &SecretKey::from_slice(&[seed; 32]).expect("a secret key"))
}
fn xk(k: &Keypair) -> [u8; 32] {
    k.x_only_public_key().0.serialize()
}
fn op(n: u32) -> TransactionOutpoint {
    let mut b = [0u8; 32];
    b[..4].copy_from_slice(&n.to_le_bytes());
    b[31] = 0x6f;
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
/// The next time of the members' grid at or after `t`.
fn grid(t: i64) -> i64 {
    (t + 99).div_euclid(100) * 100
}
/// A birth a byte off: its byte `k` turned.
fn off(b: Birth, k: usize) -> Birth {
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
    /// The deepest stack each script input asked, over every transaction a test ran.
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
}

fn world() -> W {
    let (a, b, c, f) = (kp(1), kp(2), kp(3), kp(9));
    let mut keys = KeySet::new();
    for k in [&a, &b, &c, &f] {
        keys.add_keypair(*k);
    }
    let cid = Hash::from_bytes(CID);
    let market = CMarket::testnet(cid.as_bytes(), [0xc0; 32]);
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

/// `b` with its output `i` paying to the object of the state `h` (a forgery of what it writes).
fn set_out(w: &W, b: &OBuilt, i: usize, h: &[u8; 32]) -> OBuilt {
    let mut b = b.clone();
    b.tx.outputs[i].script_public_key = hash_spk(&w.lib, h);
    b
}

/// Whether a ticket's `h` (`exit::hu_183`) binds the birth: build L's binding of bytes 138..156 (docs/DESIGN-LAYOUT-W3.md,
/// 4.2), which `KpfBiState` checks with it. Before L lands, `hu` and the state script bind the fixed part and the side's
/// time alone, and a twin's ticket is executed on it; after, it is refused.
fn h_binds_birth(x: &Bilateral) -> bool {
    exit::hu_183(&Bilateral { birth: [0xb1; 16], ..x.clone() }, SIDE_A).unwrap() != exit::hu_183(&Bilateral { birth: [0xb2; 16], ..x.clone() }, SIDE_A).unwrap()
}

// ---------------------------------------------------------------- the form of both margins (183 bytes)

/// An order of a side in the position: `units` (scaled) at 10 KAS, `margin` in all.
fn order183(w: &W, owner: &Keypair, way: i64, units: i64, margin: i64) -> BilateralOrder {
    BilateralOrder { tpl: w.tpl().hash(), owner: xk(owner), direction: way, left: units, price: P10, margin, tip: 0, counter_margin: 0, margin_cap: 0, min_fill: 0, expiry: 0, fee: 0, first: 0 }
}

/// A position of `long` against `short` whose leg carries a holding fee: the long rests paying `k` (hundredths of a basis
/// point a day), the short crossing at `-k` (one book a market).
fn pos183_fee(w: &W, units: i64, margin: i64, k: i64, n: u32) -> OLive<Bilateral> {
    let l = place183(w, &BilateralOrder { fee: fee_k_of(true, k), ..order183(w, &w.a, 1, units, margin) }, n, 6_000);
    let s = place183(w, &BilateralOrder { fee: fee_k_of(false, k), ..order183(w, &w.b, 2, units, margin) }, n + 1, 6_000);
    match183(w, &l, &s, units, n + 2, 6_000).0
}

/// `o` placed through an anchor (`KpfOrderPlace`), landed at `daa`.
fn place183(w: &W, o: &BilateralOrder, n: u32, daa: u64) -> OLive<BilateralOrder> {
    let anchor: Anchor = OLive { s: (), value: KAS as u64, id: Some(w.oid), op: op(n), daa: 6_000 };
    let who = w.who_of(&o.owner);
    let f = coin(who, n);
    let b = tb::bilateral_place(&w.lib, &anchor, &w.script("KpfOrderPlace"), o, w.payer(who, &f)).expect("a placement");
    find(w, &ok(w, "an order placed", &b), &o.hash(), *o, daa)
}

/// The match of `l` and `s` for `n` units at 10 KAS (`KpfOrderMatch`): the position, landed at `daa`, and the match.
fn match183(w: &W, l: &OLive<BilateralOrder>, s: &OLive<BilateralOrder>, n_units: i64, k: u32, daa: u64) -> (OLive<Bilateral>, BilateralMatched) {
    let f = coin(&w.f, k);
    let (b, m) = tb::bilateral_match(&w.lib, &w.tpl(), l, s, &w.script("KpfOrderMatch"), n_units, P10, w.payer(&w.f, &f)).expect("a match");
    let sg = ok(w, "a match", &b);
    (find(w, &sg, &m.position.hash(), m.position.clone(), daa), m)
}

/// A position of `long` against `short`, `units` (scaled) at 10 KAS and `margin` a side, its orders landed at 6,000.
fn pos183(w: &W, long: &Keypair, short: &Keypair, units: i64, margin: i64, n: u32) -> OLive<Bilateral> {
    let l = place183(w, &order183(w, long, 1, units, margin), n, 6_000);
    let s = place183(w, &order183(w, short, 2, units, margin), n + 1, 6_000);
    match183(w, &l, &s, units, n + 2, 6_000).0
}

/// The side's exit note of `x`, placed by its key through an anchor and holding `TICKET`.
fn ticket(w: &W, x: &Bilateral, side: i64, n: u32) -> OLive<ExitNote> {
    let note = ExitNote { hu: exit::hu_183(x, side).unwrap(), key: x.key_of(side).unwrap(), side, lo: STOP, hi: 0, after: 0, expiry: 0, fee: FEE };
    note.check(TICKET).expect("a ticket");
    let anchor: Anchor = OLive { s: (), value: KAS as u64, id: Some(w.oid), op: op(n), daa: 6_000 };
    let who = w.who_of(&note.key);
    let f = coin(who, n);
    let b = tb::bilateral_offer_place_as(&w.lib, &anchor, &w.script("KpfOfferPlaceBilateral"), &note.offer(), TICKET as u64, w.payer(who, &f)).expect("a placement");
    find(w, &ok(w, "a ticket placed", &b), &note.hash(), note, 6_000)
}

/// A stranger's (F's) execution of `note` on `pos` at the stop's line, dated `t0`, at the engine: the statement is the
/// one a note of `pos` would make, and `note` itself is shown. Taken where the note fits `pos` at the engine.
fn executed_on(w: &W, pos: &OLive<Bilateral>, note: &OLive<ExitNote>, t0: i64, n: u32) -> bool {
    let fitted = ExitNote { hu: exit::hu_183(&pos.s, note.s.side).unwrap(), ..note.s };
    let (st, tk, _) = pos.s.exit_by(note.s.side, &[STOP_LINE], t0, pos.value as i64, xk(&w.f), &fitted).expect("an exit of a note that fits");
    let f = coin(&w.f, n);
    let b = tb::bilateral_state_exit(&w.lib, pos, note, &w.script("KpfBiState"), &st, &tk.said(), w.payer(&w.f, &f)).expect("built");
    refused(w, &b).is_empty()
}

// ---------------------------------------------------------------- the form of 249 bytes

struct Opened {
    r: OLive<Reserve>,
    seed: [u8; 32],
}

fn open(w: &W, owner: &Keypair, held: i64, n: u32) -> Opened {
    let anchor: Anchor = OLive { s: (), value: KAS as u64, id: Some(w.oid), op: op(n), daa: 6_000 };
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

fn order249(w: &W, owner: &Keypair, r: Option<&Opened>, way: i64, units: i64, margin: i64) -> EitherOrder {
    EitherOrder { tpl: known(w.tpl().bytes()), owner: xk(owner), sid: r.map(|o| o.r.s.sid).unwrap_or(NONE), direction: way + TAKES_BEHIND, left: units, price: P10, margin: if r.is_some() { margin.max(BEHIND_LEAST) } else { margin }, tip: 0, counter_margin: 0, margin_cap: 0, min_fill: 0, expiry: 0, fee: 0, first: 0 }
}

fn place249(w: &W, o: &EitherOrder, n: u32) -> OLive<EitherOrder> {
    let anchor: Anchor = OLive { s: (), value: KAS as u64, id: Some(w.oid), op: op(n), daa: 6_000 };
    let who = w.who_of(&o.owner);
    let f = coin(who, n);
    let b = eb::place_behind(&w.lib, &anchor, &w.script("KpfOrderPlace"), o, &shown(&o.tpl), w.payer(who, &f)).expect("a placement");
    find(w, &ok(w, "an order placed", &b), &o.hash(), *o, 6_000)
}

/// A long 10 at 10 in the position with 10 KAS against B short behind a reserve of 300 KAS (`KpfOrderMatchBehind` and a
/// take): the position, the reserve after the take, and the two orders' outpoints (the long's, the short's).
fn pos249(w: &W, n: u32) -> (OLive<Either>, OLive<Reserve>, [TransactionOutpoint; 2]) {
    let units = 10 * SC;
    let r = open(w, &w.b, 300 * KAS, n);
    let long = place249(w, &order249(w, &w.a, None, 1, units, 10 * KAS), n + 1);
    let short = place249(w, &order249(w, &w.b, Some(&r), 2, units, 0), n + 2);
    let takes: Vec<LibScript> = w.scripts.iter().filter(|s| s.s == "KpfResTakeLeg").cloned().collect();
    let bb = Behind { reserve: &r.r, seed: r.seed, row: 0, take: &takes[0] };
    let f = coin(&w.f, n + 3);
    let (bt, mb) = eb::match_behind(&w.lib, &w.tpl(), &long, &short, None, Some(&bb), &w.script("KpfOrderMatchBehind"), units, P10, w.payer(&w.f, &f)).expect("a match");
    let sg = ok(w, "a match of one side behind", &bt);
    let pos = find(w, &sg, &mb.m.position.hash(), mb.m.position.clone(), 6_000);
    let rb = find(w, &sg, &mb.b.as_ref().unwrap().hash(), mb.b.clone().unwrap(), 6_000);
    (pos, rb, [long.op, short.op])
}

/// A long 10 at 10 in the position with 10 KAS against B short behind its reserve `r` (the reserve as it stands), the
/// long resting with the fee `k` (0: none): the position and the reserve after the take.
fn pos249_on(w: &W, r: &Opened, k: i64, n: u32) -> (OLive<Either>, OLive<Reserve>) {
    let units = 10 * SC;
    let long = place249(w, &EitherOrder { fee: fee_k_of(true, k), ..order249(w, &w.a, None, 1, units, 10 * KAS) }, n);
    let short = place249(w, &EitherOrder { fee: fee_k_of(false, k), ..order249(w, &w.b, Some(r), 2, units, 0) }, n + 1);
    let takes: Vec<LibScript> = w.scripts.iter().filter(|s| s.s == "KpfResTakeLeg").cloned().collect();
    let bb = Behind { reserve: &r.r, seed: r.seed, row: 0, take: &takes[0] };
    let f = coin(&w.f, n + 2);
    let (bt, mb) = eb::match_behind(&w.lib, &w.tpl(), &long, &short, None, Some(&bb), &w.script("KpfOrderMatchBehind"), units, P10, w.payer(&w.f, &f)).expect("a match");
    let sg = ok(w, "a match on the reserve", &bt);
    (find(w, &sg, &mb.m.position.hash(), mb.m.position.clone(), 6_000), find(w, &sg, &mb.b.as_ref().unwrap().hash(), mb.b.clone().unwrap(), 6_000))
}

// ---------------------------------------------------------------- the match

/// `KpfOrderMatch` and `KpfOrderMatchBehind` write the birth of their two orders' outpoints, the long's first, each its
/// transaction id and its index in 8 bytes; the model writes it once shown the outpoints (`born`), nothing before.
#[test]
fn birth_of_a_match() {
    birth_of_a_match_in(&world());
}

fn birth_of_a_match_in(w: &W) {
    let l = place183(w, &order183(w, &w.a, 1, 10 * SC, 10 * KAS), 100, 6_000);
    let s = place183(w, &order183(w, &w.b, 2, 10 * SC, 10 * KAS), 101, 6_000);
    let (pos, m) = match183(w, &l, &s, 10 * SC, 102, 6_000);
    let want: Birth = blake2b(&[&l.op.transaction_id.as_bytes()[..], &(l.op.index as u64).to_le_bytes(), &s.op.transaction_id.as_bytes()[..], &(s.op.index as u64).to_le_bytes()].concat())[..16].try_into().unwrap();
    assert_eq!(pos.s.birth, want, "the first 16 bytes of the hash of the two outpoints, the long's first");
    assert_eq!(match_birth(&l.op, &s.op), want);
    assert_ne!(match_birth(&s.op, &l.op), want, "the order of the two counts");
    let mv = pos.s.moving();
    assert_eq!((mv[138], mv[147]), (0x08, 0x08), "two numbers, each after its push");
    assert_eq!((&mv[139..147], &mv[148..156]), (&want[..8], &want[8..]));
    let model = bilateral_match_at(&w.tpl(), &l.s, l.value as i64, &s.s, s.value as i64, 10 * SC, P10, [l.daa as i64, s.daa as i64]).expect("the model's match");
    assert_eq!(model.position.birth, [0; 16], "the model is not shown the outpoints: no birth");
    assert_eq!(model.born(&l.op, &s.op).position.birth, m.position.birth, "born of them, the match's");
    println!("a match's birth: {}", birth_hex(&pos.s.birth));
    // The form of 249 bytes.
    let (e, _, [lo, so]) = pos249(w, 110);
    assert_eq!(e.s.x.birth, match_birth(&lo, &so), "KpfOrderMatchBehind: of its two orders' outpoints");
    assert_eq!(&e.s.moving()[138..156], &birth_bytes(&e.s.x.birth)[..], "at 138..156 of the 249 bytes");
    assert_ne!(e.s.x.birth, pos.s.birth);
}

// ---------------------------------------------------------------- twins

/// Review IR14-2's book with one counterparty. A's two orders landed at 7,001 and 7,002, each matched with B's (landed at
/// 6,900 and 6,950): two positions stamped 7,002, alike in every byte but the birth. An offered side's note binds the
/// moving part (both margins, the position cooldown and the other side's time zeroed): A's note of the one is refused on
/// the other at the engine, and taken on its own. A ticket's `h` binds the birth as build L writes it: the engine takes
/// A's ticket of the one on the other exactly where `exit::hu_183` says it fits, and that is never once `hu` binds 138..156.
#[test]
fn birth_twins_of_one_stamp_and_one_counterparty() {
    let w = world();
    let pair = |la: u64, lb: u64, n: u32| {
        let l = place183(&w, &order183(&w, &w.a, 1, 10 * SC, 10 * KAS), n, la);
        let s = place183(&w, &order183(&w, &w.b, 2, 10 * SC, 10 * KAS), n + 1, lb);
        let (p, _) = match183(&w, &l, &s, 10 * SC, n + 2, 7_010);
        (p, [l.op, s.op])
    };
    let (p1, o1) = pair(7_001, 6_900, 200);
    let (p2, o2) = pair(7_002, 6_950, 210);
    assert_eq!((p1.s.a_cooldown, p2.s.a_cooldown), (7_002, 7_002), "two landings, one stamp");
    assert_eq!((p1.s.birth, p2.s.birth), (match_birth(&o1[0], &o1[1]), match_birth(&o2[0], &o2[1])));
    assert_ne!(p1.s.birth, p2.s.birth, "two births");
    assert_eq!(Bilateral { birth: p1.s.birth, ..p2.s.clone() }, p1.s, "alike in every byte but the birth: the twins IR14-2 found");
    assert_ne!(p1.s.hash(), p2.s.hash());
    // An offered side's note: A's side of P1 offered to anyone for 1 KAS; C takes it.
    let o = p1.s.offered(SIDE_A, KAS, 0, [0; 32], 0).expect("an offer");
    assert!(!o.of_position(&p2.s), "the model: of P1 alone");
    assert_ne!(p1.s.offer_hash(SIDE_A).unwrap(), p2.s.offer_hash(SIDE_A).unwrap(), "the births in the note's hash");
    let anchor: Anchor = OLive { s: (), value: KAS as u64, id: Some(w.oid), op: op(220), daa: 6_000 };
    let fa = coin(&w.a, 220);
    let bo = tb::bilateral_offer_place(&w.lib, &anchor, &w.script("KpfOfferPlaceBilateral"), &o, KAS as u64, w.payer(&w.a, &fa)).expect("a placement");
    let note = find(&w, &ok(&w, "A's side of P1 offered", &bo), &o.hash(), o, 7_000);
    let take_script = w.script("KpfOfferTakeBilateral");
    let fc = vec![fund_at(xk(&w.c), 221, 6_000)];
    assert!(p2.s.taken(&note.s, xk(&w.c), 0, p2.daa as i64, p2.daa as i64, p2.value as i64, note.value as i64).is_err(), "the model refuses it on P2");
    let (next1, paid) = p1.s.taken(&note.s, xk(&w.c), 0, p1.daa as i64, p1.daa as i64, p1.value as i64, note.value as i64).expect("the model takes it on P1");
    let next2 = Bilateral { birth: p2.s.birth, ..next1.clone() };
    let bt = tb::bilateral_offer_take_as(&w.lib, &p2, &note, &take_script, xk(&w.c), 0, &next2, p2.value, paid, 0, w.payer(&w.c, &fc)).expect("built");
    assert!(refused(&w, &bt).contains(&1), "KpfOfferTakeBilateral refuses A's note of P1 on P2: the birth in the note's hash");
    let (bt, next) = tb::bilateral_offer_take(&w.lib, &p1, &note, &take_script, xk(&w.c), 0, w.payer(&w.c, &fc)).expect("the take on P1");
    let sg = ok(&w, "A's note taken on P1", &bt);
    let taken = find(&w, &sg, &next.hash(), next.clone(), 7_100);
    assert_eq!((taken.s.a_key, taken.s.birth), (xk(&w.c), p1.s.birth), "C in A's place, the birth carried");
    // A's ticket of P2 on the other position of one stamp: P2's twin is gone (taken), so a third, P3, of one more pair.
    let (p3, _) = pair(7_002, 6_960, 230);
    assert_eq!(Bilateral { birth: p2.s.birth, ..p3.s.clone() }, p2.s, "P2 and P3: twins");
    let n2 = ticket(&w, &p2.s, SIDE_A, 240);
    let binds = h_binds_birth(&p2.s);
    assert_eq!(n2.s.of_183(&p3.s), !binds, "the tool: P2's ticket fits P3 exactly where `hu` leaves the birth out");
    assert_eq!(executed_on(&w, &p3, &n2, 7_100, 241), n2.s.of_183(&p3.s), "the engine as the tool says");
    assert!(executed_on(&w, &p2, &n2, 7_100, 242), "on its own position, the ticket executes");
    println!("IR14-2 with one counterparty: two births {} and {}; the ticket's `h` binds them: {binds}", birth_hex(&p2.s.birth), birth_hex(&p3.s.birth));
}

// ---------------------------------------------------------------- merges and nets

/// The last path review IR12-9 left open ("merged and netted away", docs/DESIGN-EXIT-ONE.md 2.2): A's position P1 (long
/// 10 against B) merged with P2 (long 4) and P3 (B long 4, read turned), and the two pieces of 4 netted away: one leg of
/// P1's again, its fixed part P1's and A's time P1's. Its birth is the hash of the merges' hashes, never P1's, so A's
/// dead ticket of P1 does not fit it wherever `hu` binds the birth; the engine as the tool says. Each merge writes the
/// hash of its two births, the net carries it, and a merge's birth a byte off is refused.
#[test]
fn birth_merged_and_netted_back() {
    birth_merged_and_netted_back_in(&world());
}

fn birth_merged_and_netted_back_in(w: &W) {
    let p1 = pos183(w, &w.a, &w.b, 10 * SC, 10 * KAS, 300);
    let p2 = pos183(w, &w.a, &w.b, 4 * SC, 4 * KAS, 310);
    let p3 = pos183(w, &w.b, &w.a, 4 * SC, 4 * KAS, 320);
    let dead = ticket(w, &p1.s, SIDE_A, 330);
    let script = w.script("KpfBiMerge");
    let f = vec![fund_at(xk(&w.f), 331, 6_000)];
    let (b, m12) = tb::bilateral_merge(&w.lib, &p1, &p2, &script, false, w.payer(&w.f, &f)).expect("P1 and P2 merged");
    assert_eq!(m12.birth, merge_birth(&p1.s.birth, &p2.s.birth), "the births hashed, the first's first");
    assert_eq!(m12.birth, blake2b(&[&p1.s.moving()[138..156], &p2.s.moving()[138..156]].concat())[..16], "of the two positions' 18 bytes at 138..156");
    for k in [0usize, 15] {
        let forged = Bilateral { birth: off(m12.birth, k), ..m12.clone() };
        assert!(refused(w, &set_out(w, &b, 0, &forged.hash())).contains(&2), "KpfBiMerge: the birth's byte {k} off");
    }
    let forged = Bilateral { birth: merge_birth(&p2.s.birth, &p1.s.birth), ..m12.clone() };
    assert!(refused(w, &set_out(w, &b, 0, &forged.hash())).contains(&2), "KpfBiMerge: the two births the other way round");
    let sg = ok(w, "P1 and P2 merged", &b);
    let m12 = find(w, &sg, &m12.hash(), m12.clone(), 6_100);
    let f = vec![fund_at(xk(&w.f), 332, 6_300)];
    let (b, m3) = tb::bilateral_merge(&w.lib, &m12, &p3, &script, false, w.payer(&w.f, &f)).expect("P3 merged, turned");
    assert_eq!(m3.birth, merge_birth(&m12.s.birth, &p3.s.birth), "the second as it stands, not turned");
    let sg = ok(w, "P3 merged, turned", &b);
    let m3 = find(w, &sg, &m3.hash(), m3.clone(), 6_400);
    assert_eq!(m3.s.legs.len(), 3);
    let f = vec![fund_at(xk(&w.f), 333, 6_700)];
    let (b, net) = tb::bilateral_net(&w.lib, &m3, &w.script("KpfBiNet"), 1, 2, 0, false, w.payer(&w.f, &f)).expect("the pieces of 4 netted away");
    let BilateralNet::Goes(back) = net else { panic!("goes on") };
    assert_eq!(back.birth, m3.s.birth, "KpfBiNet carries the birth");
    assert!(refused(w, &set_out(w, &b, 0, &Bilateral { birth: off(back.birth, 8), ..back.clone() }.hash())).contains(&1), "KpfBiNet: the birth a byte off");
    let sg = ok(w, "netted back to one leg", &b);
    let back = find(w, &sg, &back.hash(), back.clone(), 6_800);
    // IR12-9's conditions: P1's fixed part, A's time P1's.
    assert_eq!((back.s.fixed_hash(), back.s.a_cooldown), (p1.s.fixed_hash(), p1.s.a_cooldown), "P1's one leg and A's time again");
    assert_ne!(back.s.birth, p1.s.birth, "a fresh birth: not P1");
    let binds = h_binds_birth(&back.s);
    assert_eq!(dead.s.of_183(&back.s), !binds, "the tool: P1's dead ticket fits it exactly where `hu` leaves the birth out");
    assert_eq!(executed_on(w, &back, &dead, 7_000, 334), dead.s.of_183(&back.s), "the engine as the tool says");
    println!("merged and netted back: P1's birth {}, the position's {}; the ticket's `h` binds the birth: {binds}", birth_hex(&p1.s.birth), birth_hex(&back.s.birth));
}

/// The other writers on paths of this file: two positions of 249 bytes behind one reserve merged by nobody
/// (`KpfBiMergeBehind`), and with a holding fee by both keys (`KpfBiMergeHoldingFeeBehind`); two positions of 183 bytes
/// with a holding fee merged by both keys (`KpfBiMergeHoldingFee`) and their two legs made one (`KpfBiNetHoldingFee`).
/// Each merge writes the births hashed, the net carries it, and each is taken at the engine.
#[test]
fn birth_of_the_other_writers() {
    birth_of_the_other_writers_in(&world());
}

fn birth_of_the_other_writers_in(w: &W) {
    let r = open(w, &w.b, 900 * KAS, 600);
    let (p1, r1) = pos249_on(w, &r, 0, 601);
    let (p2, r2) = pos249_on(w, &Opened { r: r1, seed: r.seed }, 0, 604);
    let f = coin(&w.f, 607);
    let (b, one) = eb::merge_behind(&w.lib, &p1, &p2, &w.script("KpfBiMergeBehind"), By::Nobody, w.payer(&w.f, &f)).expect("a merge behind");
    assert_eq!(one.x.birth, merge_birth(&p1.s.x.birth, &p2.s.x.birth), "KpfBiMergeBehind: the births hashed");
    ok(w, "two positions behind one reserve merged", &b);
    let (q1, r3) = pos249_on(w, &Opened { r: r2, seed: r.seed }, 5_000, 610);
    let (q2, _) = pos249_on(w, &Opened { r: r3, seed: r.seed }, 5_000, 613);
    assert!(q1.s.x.has_fee() && q2.s.x.has_fee());
    let f = coin(&w.f, 616);
    let (b, one) = eb::merge_behind_fee(&w.lib, &q1, &q2, &w.script("KpfBiMergeHoldingFeeBehind"), w.payer(&w.f, &f)).expect("a fee merge behind");
    assert_eq!(one.x.birth, merge_birth(&q1.s.x.birth, &q2.s.x.birth), "KpfBiMergeHoldingFeeBehind: the births hashed");
    ok(w, "two fee positions behind one reserve merged by both", &b);
    // The form of 183 bytes with a holding fee.
    let x1 = pos183_fee(w, 10 * SC, 10 * KAS, 5_000, 620);
    let x2 = pos183_fee(w, 4 * SC, 4 * KAS, 5_000, 623);
    assert!(x1.s.has_fee() && x2.s.has_fee());
    let f = vec![fund_at(xk(&w.f), 626, 6_000)];
    let (b, one) = tb::bilateral_merge_fee(&w.lib, &x1, &x2, &w.script("KpfBiMergeHoldingFee"), w.payer(&w.f, &f)).expect("a fee merge");
    assert_eq!(one.birth, merge_birth(&x1.s.birth, &x2.s.birth), "KpfBiMergeHoldingFee: the births hashed");
    let sg = ok(w, "two fee positions merged by both", &b);
    let one = find(w, &sg, &one.hash(), one.clone(), 6_100);
    let ep = one.s.net_entry(0, 1).expect("an entry");
    let f = vec![fund_at(xk(&w.f), 627, 6_400)];
    let (b, net) = tb::bilateral_net_fee(&w.lib, &one, &w.script("KpfBiNetHoldingFee"), 0, 1, ep, 0, By::Both, w.payer(&w.f, &f)).expect("the two legs made one");
    let BilateralNet::Goes(y) = net else { panic!("goes on") };
    assert_eq!((y.legs.len(), y.birth), (1, one.s.birth), "KpfBiNetHoldingFee carries the birth");
    ok(w, "the fee legs made one", &b);
}

// ---------------------------------------------------------------- carriers

/// Every other script carries the birth. On 183 bytes: an addition (`KpfBiDeposit`), a hand-over (`KpfBiHandOver`), an
/// offered side taken (`KpfOfferTakeBilateral`), a statement voided (`KpfBiState`, `KpfStmtVoid`) and a part applied
/// (`KpfBiState`, `KpfStmtApply`). On 249 bytes: an addition (`KpfBiDepositBehind`), a hand-over (`KpfBiHandOverBehind`)
/// and a close voided (`KpfBiStateBehind`, `KpfStmtVoid`). A birth a byte off in an addition's or a hand-over's output is
/// refused at the engine.
#[test]
fn birth_kept_by_every_carrier() {
    birth_kept_by_every_carrier_in(&world());
}

fn birth_kept_by_every_carrier_in(w: &W) {
    let pos = pos183(w, &w.a, &w.b, 10 * SC, 10 * KAS, 400);
    let birth = pos.s.birth;
    // An addition by C to A's margin.
    let f = coin(&w.c, 410);
    let (b, added) = tb::bilateral_deposit(&w.lib, &pos, &w.script("KpfBiDeposit"), SIDE_A, KAS, w.payer(&w.c, &f)).expect("an addition");
    assert!(refused(w, &set_out(w, &b, 0, &Bilateral { birth: off(birth, 0), ..added.clone() }.hash())).contains(&1), "KpfBiDeposit: the birth a byte off");
    let added = find(w, &ok(w, "an addition", &b), &added.hash(), added.clone(), 6_100);
    assert_eq!(added.s.birth, birth, "an addition carries it");
    // B's side handed to C.
    let f = vec![fund_at(xk(&w.b), 411, 6_100)];
    let (b, handed) = tb::bilateral_hand_over(&w.lib, &added, &w.script("KpfBiHandOver"), SIDE_B, xk(&w.c), 0, w.payer(&w.b, &f)).expect("a hand-over");
    assert!(refused(w, &set_out(w, &b, 0, &Bilateral { birth: off(birth, 15), ..handed.clone() }.hash())).contains(&1), "KpfBiHandOver: the birth a byte off");
    let handed = find(w, &ok(w, "B's side handed to C", &b), &handed.hash(), handed.clone(), 6_200);
    assert_eq!((handed.s.b_key, handed.s.birth), (xk(&w.c), birth), "a hand-over carries it");
    // A's side offered and taken by F.
    let o = handed.s.offered(SIDE_A, KAS, 0, [0; 32], 0).expect("an offer");
    let anchor: Anchor = OLive { s: (), value: KAS as u64, id: Some(w.oid), op: op(412), daa: 6_000 };
    let fa = coin(&w.a, 412);
    let bo = tb::bilateral_offer_place(&w.lib, &anchor, &w.script("KpfOfferPlaceBilateral"), &o, KAS as u64, w.payer(&w.a, &fa)).expect("a placement");
    let note = find(w, &ok(w, "A's side offered", &bo), &o.hash(), o, 6_200);
    let ff = vec![fund_at(xk(&w.f), 413, 6_200)];
    let (bt, next) = tb::bilateral_offer_take(&w.lib, &handed, &note, &w.script("KpfOfferTakeBilateral"), xk(&w.f), 0, w.payer(&w.f, &ff)).expect("a take");
    let taken = find(w, &ok(w, "A's side taken by F", &bt), &next.hash(), next.clone(), 6_300);
    assert_eq!((taken.s.a_key, taken.s.birth), (xk(&w.f), birth), "an offered side taken carries it");
    // C's close, stated late and voided: the position again as the statement bound it.
    let t0 = grid(taken.s.b_cooldown.max(taken.s.a_cooldown) + 1);
    let fc = coin(&w.c, 414);
    let (bc, st, _, _) = tb::bilateral_close(&w.lib, &taken, &w.script("KpfBiState"), SIDE_B, &[P10], t0, w.payer(&w.c, &fc)).expect("C's close");
    let live = nth(&ok(w, "C's close, late", &bc), 0, st.clone(), (t0 + 300) as u64);
    let on = taken.s.bound(KIND_POSITION_CLOSE, SIDE_B, t0);
    assert_eq!(on.birth, birth, "the statement binds it");
    let fv = coin(&w.a, 415);
    let bv = tb::bilateral_void(&w.lib, &live, &on, &w.script("KpfStmtVoid"), xk(&w.a), w.payer(&w.a, &fv)).expect("a void");
    let again = on.voided(&st, (t0 + 300) as u64);
    let again = find(w, &ok(w, "C's late close voided", &bv), &again.hash(), again.clone(), (t0 + 400) as u64);
    assert_eq!(again.s.birth, birth, "a void gives it back");
    // F parts 4 of its 10 units at 10.2, applied.
    let t1 = grid(again.s.a_cooldown.max(again.s.b_cooldown) + 1);
    let p = P10 * 102 / 100;
    let fp = coin(&w.f, 416);
    let (bp, sp, tk) = tb::bilateral_part(&w.lib, &again, &w.script("KpfBiState"), SIDE_A, 0, 4 * SC, &[p], t1, w.payer(&w.f, &fp)).expect("a part");
    let live = nth(&ok(w, "F's part", &bp), 0, sp.clone(), (t1 + 10) as u64);
    let fa = coin(&w.c, 417);
    let ba = tb::bilateral_apply(&w.lib, &live, &w.script("KpfStmtApply"), w.payer(&w.c, &fa)).expect("an apply");
    let after = again.s.bound(KIND_POSITION_WITHDRAW, SIDE_A, t1).after_of(&tk, t1).expect("the position after the part");
    let after = find(w, &ok(w, "the part applied", &ba), &after.hash(), after.clone(), (t1 + 700) as u64);
    assert_eq!((after.s.legs[0].size, after.s.birth), (6 * SC, birth), "a part carries it");
    // The form of 249 bytes: A in the position, B behind its reserve.
    let (e, _, _) = pos249(w, 420);
    let birth = e.s.x.birth;
    let f = coin(&w.c, 430);
    let (b, added) = eb::deposit_behind(&w.lib, &e, &w.script("KpfBiDepositBehind"), SIDE_A, KAS, w.payer(&w.c, &f)).expect("an addition");
    let forged = Either { x: Bilateral { birth: off(birth, 3), ..added.x.clone() }, ..added.clone() };
    assert!(refused(w, &set_out(w, &b, 0, &forged.hash())).contains(&1), "KpfBiDepositBehind: the birth a byte off");
    let added = find(w, &ok(w, "an addition on 249", &b), &added.hash(), added.clone(), 6_100);
    assert_eq!(added.s.x.birth, birth, "an addition carries it");
    let f = vec![fund_at(xk(&w.c), 431, 6_100)];
    let (b, h) = eb::hand_over_behind(&w.lib, &added, &w.script("KpfBiHandOverBehind"), SIDE_A, xk(&w.c), None, 0, 0, 0, w.payer(&w.c, &f)).expect("a hand-over on 249");
    let forged = Either { x: Bilateral { birth: off(birth, 12), ..h.position.x.clone() }, ..h.position.clone() };
    assert!(refused(w, &set_out(w, &b, 0, &forged.hash())).contains(&1), "KpfBiHandOverBehind: the birth a byte off");
    let handed = find(w, &ok(w, "A's side handed to C on 249", &b), &h.position.hash(), h.position.clone(), 6_200);
    assert_eq!((handed.s.x.a_key, handed.s.x.birth), (xk(&w.c), birth), "a hand-over carries it");
    let t2 = grid(handed.s.x.a_cooldown.max(handed.s.x.b_cooldown) + 1);
    let fc = coin(&w.c, 432);
    let (bc, st, ..) = eb::end_behind_at(&w.lib, &handed, &w.script("KpfBiStateBehind"), KIND_POSITION_CLOSE, SIDE_A, &[P10], t2, w.payer(&w.c, &fc)).expect("C's close on 249");
    let live = nth(&ok(w, "C's close on 249, late", &bc), 0, st.clone(), (t2 + 300) as u64);
    let on = handed.s.bound(KIND_POSITION_CLOSE, SIDE_A, t2);
    assert_eq!((on.hash(), on.x.birth), (st.position, birth), "the statement binds it");
    let fv = coin(&w.f, 433);
    let bv = thb::stated_void_shown(&w.lib, &live, &on.shown(), &w.script("KpfStmtVoid"), xk(&w.f), w.payer(&w.f, &fv)).expect("a void");
    let again = on.voided(&st, (t2 + 300) as u64);
    let again = find(w, &ok(w, "C's late close on 249 voided", &bv), &again.hash(), again.clone(), (t2 + 400) as u64);
    assert_eq!(again.s.x.birth, birth, "a void gives it back");
}

// ---------------------------------------------------------------- the one book's first landing

/// The one book's first landing and the birth meet nowhere else (docs/DESIGN-LAYOUT-W3.md, 5.3): A's long of 10 rests (it
/// landed first) and is filled 4 by B's short, and what rests of it, carrying its first landing, 6 by C's short that
/// landed between. The long rests in both (by its `first`), at its limit; the two positions have two births, of two
/// outpoints of the order; each side's time is the later landing of the two orders' own outputs.
#[test]
fn birth_two_fills_of_one_order() {
    let w = world();
    let l = place183(&w, &order183(&w, &w.a, 1, 10 * SC, 20 * KAS), 500, 6_000);
    let s1 = place183(&w, &order183(&w, &w.b, 2, 4 * SC, 8 * KAS), 501, 6_050);
    let f = coin(&w.f, 502);
    let (b, m1) = tb::bilateral_match(&w.lib, &w.tpl(), &l, &s1, &w.script("KpfOrderMatch"), 4 * SC, P10, w.payer(&w.f, &f)).expect("the first fill");
    let sg = ok(&w, "the first fill", &b);
    let BilateralRest::Order(rest, _) = m1.long.clone() else { panic!("the long rests") };
    assert_eq!(rest.first, 6_000, "what rests carries the order's first landing");
    let rest = find(&w, &sg, &rest.hash(), rest, 6_200);
    let s2 = place183(&w, &order183(&w, &w.c, 2, 6 * SC, 12 * KAS), 503, 6_100);
    let f = coin(&w.f, 504);
    let (b, m2) = tb::bilateral_match(&w.lib, &w.tpl(), &rest, &s2, &w.script("KpfOrderMatch"), 6 * SC, P10, w.payer(&w.f, &f)).expect("the second fill");
    ok(&w, "the second fill", &b);
    assert!(long_rests([first_landing(rest.s.first, rest.daa as i64), s2.daa as i64]), "the rest of the long rests by its first landing, though its output landed after C's short");
    assert_eq!((m1.position.birth, m2.position.birth), (match_birth(&l.op, &s1.op), match_birth(&rest.op, &s2.op)), "each of its two outpoints");
    assert_ne!(m1.position.birth, m2.position.birth, "two fills of one order: one first landing, two births");
    assert_eq!((m1.position.a_cooldown, m2.position.a_cooldown), (6_050, 6_200), "each stamp the later landing of the two orders' own outputs, made even");
}

// ---------------------------------------------------------------- sizes and stacks

/// The eight scripts this build changed, their bytes (docs/DESIGN-LAYOUT-W3.md, "As built, build BIRTH"), and the deepest
/// stack each asked over the paths of this file on one world, under the project's budget of 230 (the engine holds 244).
#[test]
fn birth_sizes_and_stacks() {
    let w = world();
    birth_of_a_match_in(&w);
    birth_merged_and_netted_back_in(&w);
    birth_kept_by_every_carrier_in(&w);
    birth_of_the_other_writers_in(&w);
    let sizes = [("KpfOrderMatch", 3_029, 2_973), ("KpfOrderMatchBehind", 4_530, 4_541), ("KpfBiMerge", 2_445, 2_454), ("KpfBiMergeBehind", 2_970, 2_979), ("KpfBiMergeHoldingFee", 2_599, 2_608), ("KpfBiMergeHoldingFeeBehind", 3_111, 3_119), ("KpfBiNet", 3_843, 3_418), ("KpfBiNetHoldingFee", 6_902, 6_285)];
    for (name, was, now) in sizes {
        let len = tb::code_of(name).map(|c| c.len()).unwrap_or(0);
        println!("{name}: {was} -> {len} bytes ({:+}); deepest stack here {:?} of 244", len as i64 - was as i64, w.most.borrow().get(name));
        assert_eq!(len, now, "{name}: the pinned size");
    }
    // (The deepest each asked on this file's paths, pinned as measured; before the build, as last measured on their own
    // files' paths: KpfOrderMatch 93, KpfOrderMatchBehind 117, KpfBiMerge 172, KpfBiMergeBehind 188, KpfBiMergeHoldingFee
    // 181, KpfBiMergeHoldingFeeBehind 197, KpfBiNet 148, KpfBiNetHoldingFee 184.)
    let stacks = [("KpfOrderMatch", 88usize), ("KpfOrderMatchBehind", 114), ("KpfBiMerge", 169), ("KpfBiMergeBehind", 185), ("KpfBiMergeHoldingFee", 178), ("KpfBiMergeHoldingFeeBehind", 194), ("KpfBiNet", 136), ("KpfBiNetHoldingFee", 171)];
    let most = w.most.borrow().clone();
    println!("the deepest stacks here: {:?}", stacks.iter().map(|(n, _)| (*n, most.get(*n).copied())).collect::<Vec<_>>());
    for (name, d) in stacks {
        assert_eq!(most.get(name).copied(), Some(d), "{name}'s deepest stack on this file's paths");
    }
    for (name, d) in w.most.borrow().iter() {
        assert!(*d < 230, "{name}: the stack held {d} items (the project's budget is 230 of the engine's 244)");
    }
}
