//! Review T41 at the engine: the position with a switch a side (249 bytes) as built at 787620e, what it gained since
//! review T40 (docs/DESIGN-RESERVE-EITHER-SIDE.md, "A reserve that cannot pay in full", "The call at the command line,
//! in the watch and in the Indexer", "Corrections of review T40"). The scripts run in the rusty-kaspa engine by the
//! builders of `either_build` and `thin_build`, as `either_engine.rs` runs them; the harness below is that file's (by
//! way of `auditT40_either.rs`). The last test is the model's alone.
//!
//! A test that shows a fault asserts the faulty behaviour as found and says "to turn when corrected". The tests of a
//! call are TURNED by the call written again (docs/DESIGN-RESERVE-EITHER-SIDE.md, "The call, written again"): a reserve
//! is called by the note it cannot pay, its positions ended one by one, so no call is stated for a watch to read.

use std::cell::RefCell;

use kaspa_consensus_core::tx::{TransactionId, TransactionOutpoint};
use kaspa_consensus_core::Hash;
use kpf_protocol::bilateral::*;
use kpf_protocol::bilateral_build::{self as tb};
use kpf_protocol::cmarket::CMarket;
use kpf_protocol::committee::{CommitteeParams, EpochTable, Member, EMPTY_TABLE};
use kpf_protocol::cross::{XLeg, XTerms, SIDE_A, SIDE_B};
use kpf_protocol::state::{LONG, SHORT};
use kpf_protocol::either::*;
use kpf_protocol::either_build::{self as eb, Behind};
use kpf_protocol::oracle_build::{OBuilt, OLive, OSigned};
use kpf_protocol::reserve::{Reserve, NOTE_MIN};
use kpf_protocol::thin_build::{self as thb, hash_spk, Anchor, LibScript, Payer};
use kpf_protocol::tx::{KeySet, KeyUtxo, MIN_FEE_RATE};
use secp256k1::{Keypair, Secp256k1, SecretKey};

const KAS: i64 = 100_000_000;
const SC: i64 = 100_000_000;
/// 10 KAS a unit.
const P10: i64 = 1_000_000_000;
/// 13 KAS a unit.
const P13: i64 = 1_300_000_000;
/// 15 KAS a unit.
const P15: i64 = 1_500_000_000;
const T0: i64 = 6_500;
const LANDED: u64 = 6_510;
const DISPUTED: u64 = 6_520;

fn kp(seed: u8) -> Keypair {
    Keypair::from_secret_key(&Secp256k1::new(), &SecretKey::from_slice(&[seed; 32]).expect("a secret key"))
}
fn xk(k: &Keypair) -> [u8; 32] {
    k.x_only_public_key().0.serialize()
}
fn op(n: u32) -> TransactionOutpoint {
    let mut b = [0u8; 32];
    b[..4].copy_from_slice(&n.to_le_bytes());
    b[31] = 0x41;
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
    f: Keypair,
    w: Keypair,
    keys: KeySet,
    lib: [u8; 32],
    scripts: Vec<LibScript>,
    oid: Hash,
    market: CMarket,
    #[allow(dead_code)]
    chain: RefCell<Vec<(Hash, Hash)>>,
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
        [&self.a, &self.b, &self.c, &self.f, &self.w].into_iter().find(|k| xk(k) == *key).expect("a key of the world")
    }
}

fn world() -> W {
    let (a, b, c, f, w) = (kp(1), kp(2), kp(3), kp(9), kp(5));
    let members = [kp(101), kp(102), kp(103)];
    let mut keys = KeySet::new();
    for k in [&a, &b, &c, &f, &w] {
        keys.add_keypair(*k);
    }
    let cid = Hash::from_bytes([0x53; 32]);
    let market = CMarket::testnet(cid.as_bytes(), [0xc0; 32]);
    let rp = CommitteeParams::testnet();
    let mut table = EMPTY_TABLE;
    for (i, wt) in [30i64, 22, 15].iter().enumerate() {
        table[i] = Member { key: xk(&members[i]), weight: wt * KAS };
    }
    let _table = OLive { s: EpochTable { members: table, total: 67 * KAS, from: 6_000, until: 9_000, quorum_bps: rp.quorum_bps, spread_bps: rp.spread_bps, pay: [0; 32] }, value: KAS as u64, id: Some(cid), op: op(20), daa: 6_000 };
    let funds = vec![KeyUtxo { amount: 2_000 * KAS as u64, ..fund_at(xk(&f), 1, 6_000) }];
    let (g, lib) = eb::either_lib_genesis(1, 13 * KAS as u64, None, Payer { funds: &funds, change_to: xk(&f), rate: MIN_FEE_RATE }).expect("genesis");
    let gs = g.sign(&keys).expect("genesis signed");
    let scripts = eb::either_lib_scripts(&gs.tx, 6_000);
    W { a, b, c, f, w, keys, lib, scripts, oid: Hash::from_bytes([0x52; 32]), market, chain: RefCell::new(vec![]) }
}

fn nth<T>(sg: &OSigned, i: usize, s: T, daa: u64) -> OLive<T> {
    let o = &sg.tx.outputs[i];
    OLive { s, value: o.value, id: o.covenant.map(|c| c.covenant_id), op: TransactionOutpoint { transaction_id: sg.tx.id(), index: i as u32 }, daa }
}
fn find<T: 'static>(w: &W, sg: &OSigned, h: &[u8; 32], s: T, daa: u64) -> OLive<T> {
    let spk = hash_spk(&w.lib, h);
    let i = sg.tx.outputs.iter().position(|o| o.script_public_key == spk).expect("the object is written");
    let o = nth(sg, i, s, daa);
    saw(&o);
    o
}

// (Review IR5-3: a side's own close whose note asks the other side's reserve more than the position holds shows that
// reserve. The helpers show it as they last wrote it: the engine reads the state shown, and its bond counts what that
// state holds.)
thread_local! {
    static SEEN: RefCell<std::collections::HashMap<[u8; 32], OLive<Reserve>>> = RefCell::new(std::collections::HashMap::new());
}
/// A reserve a helper wrote, kept as the last of its id.
fn saw<T: 'static>(o: &OLive<T>) {
    if let Some(r) = (o as &dyn std::any::Any).downcast_ref::<OLive<Reserve>>() {
        SEEN.with(|m| m.borrow_mut().insert(r.s.sid, r.clone()));
    }
}
/// The reserve of id `sid` as a helper last wrote it.
fn seen(sid: &[u8; 32]) -> Option<OLive<Reserve>> {
    SEEN.with(|m| m.borrow().get(sid).cloned())
}
/// `Either::ends_by`, showing the note's reserve as last written where the end must (review IR5-3).
fn ends_seen(pos: &Either, kind: i64, side: i64, a: &[i64], t0: i64, held: i64) -> kpf_protocol::error::Result<(Statement, PosWithdraw, EitherEnd)> {
    match pos.end_shows(kind, side, a, t0, held).and_then(|ns| seen(&pos.sid_of(ns))) {
        Some(r) => pos.ends_by_shown(kind, side, a, t0, held, &r.s),
        None => pos.ends_by(kind, side, a, t0, held),
    }
}
/// `either_build::end_behind_at`, showing the note's reserve as last written where the end must (review IR5-3).
#[allow(clippy::too_many_arguments)]
fn end_built(lib: &[u8; 32], pos: &OLive<Either>, script: &LibScript, kind: i64, side: i64, a: &[i64], t0: i64, p: Payer) -> kpf_protocol::error::Result<(OBuilt, Statement, PosWithdraw, EitherEnd)> {
    match pos.s.end_shows(kind, side, a, t0, pos.value as i64).and_then(|ns| seen(&pos.s.sid_of(ns))) {
        Some(r) => eb::end_behind_shown(lib, pos, &r, script, kind, side, a, t0, p),
        None => eb::end_behind_at(lib, pos, script, kind, side, a, t0, p),
    }
}
/// `either_build::end_behind` (every leg at `a`), as `end_built`.
#[allow(clippy::too_many_arguments)]
fn end_built1(lib: &[u8; 32], pos: &OLive<Either>, script: &LibScript, kind: i64, side: i64, a: i64, t0: i64, p: Payer) -> kpf_protocol::error::Result<(OBuilt, Statement, PosWithdraw, EitherEnd)> {
    end_built(lib, pos, script, kind, side, &vec![a; pos.s.x.legs.len()], t0, p)
}
fn writes(w: &W, sg: &OSigned, h: &[u8; 32]) -> bool {
    let spk = hash_spk(&w.lib, h);
    sg.tx.outputs.iter().any(|o| o.script_public_key == spk)
}

fn ok(what: &str, b: &OBuilt, keys: &KeySet) -> OSigned {
    let sg = b.sign(keys).unwrap_or_else(|e| panic!("{what}: the builder: {e}"));
    let v = kpf_protocol::verify::verify(&sg.tx, &sg.entries);
    assert!(v.is_ok(), "{what}: refused at {:?}", (0..sg.tx.inputs.len()).filter(|i| !v.input_ok(*i)).collect::<Vec<_>>());
    sg
}
/// The engine refuses it, at input `i` among others.
fn refused(what: &str, b: &OBuilt, keys: &KeySet, i: usize) {
    let sg = b.sign(keys).unwrap_or_else(|e| panic!("{what}: the builder: {e}"));
    let v = kpf_protocol::verify::verify(&sg.tx, &sg.entries);
    assert!(!v.input_ok(i), "{what}: ACCEPTED");
}
fn paid_to(sg: &OSigned, key: &[u8; 32]) -> u64 {
    sg.tx.outputs.iter().filter(|o| o.script_public_key == kpf_protocol::tx::p2pk_spk(key)).map(|o| o.value).sum()
}

// ---------------------------------------------------------------- the steps

struct Opened {
    r: OLive<Reserve>,
    seed: [u8; 32],
}

fn open(w: &W, owner: &Keypair, held: i64, n: u32) -> Opened {
    let anchor: Anchor = OLive { s: (), value: KAS as u64, id: Some(w.oid), op: op(n), daa: 6_000 };
    let f = coin(owner, n);
    let (b, r) = eb::reserve_open_bilateral(&w.lib, &anchor, &w.script("KpfResOpenBilateral"), terms(), w.tpl().committee, xk(owner), held, 1_000, w.payer(owner, &f)).expect("an opening");
    let sg = ok("a reserve opened", &b, &w.keys);
    Opened { r: find(w, &sg, &r.hash(), r, 6_000), seed: thb::reserve_seed(&anchor) }
}

/// An order of side `way` (1 long, 2 short) that takes a side behind: behind `r` where given, else in the position
/// with `margin`.
fn order(w: &W, owner: &Keypair, r: Option<&Opened>, way: i64, units: i64, limit: i64, margin: i64) -> EitherOrder {
    EitherOrder {
        tpl: known(w.tpl().bytes()),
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


// (The exposure rule, docs/RESEARCH-RESERVE-EXPOSURE.md: an order behind a reserve shows its terms whole at its
// placement. The terms of each order this file makes, kept by their hash.)
thread_local! {
    static TERMS: std::cell::RefCell<std::collections::HashMap<[u8; 32], Vec<u8>>> = std::cell::RefCell::new(Default::default());
}
/// The hash of the terms `b`, kept so that a placement shows them.
fn known(b: Vec<u8>) -> [u8; 32] {
    let h = kpf_protocol::committee::blake2b(&b);
    TERMS.with(|m| m.borrow_mut().insert(h, b));
    h
}
/// The terms of the hash `h`, whole where this file made them.
fn shown(h: &[u8; 32]) -> Vec<u8> {
    TERMS.with(|m| m.borrow().get(h).cloned()).unwrap_or_else(|| h.to_vec())
}

fn place(w: &W, o: &EitherOrder, n: u32) -> OLive<EitherOrder> {
    let anchor: Anchor = OLive { s: (), value: KAS as u64, id: Some(w.oid), op: op(n), daa: 6_000 };
    let who = w.who_of(&o.owner);
    let f = coin(who, n);
    let b = eb::place_behind(&w.lib, &anchor, &w.script("KpfOrderPlace"), o, &shown(&o.tpl), w.payer(who, &f)).expect("a placement");
    let sg = ok("an order placed", &b, &w.keys);
    find(w, &sg, &o.hash(), *o, 6_000)
}

struct Entered {
    pos: OLive<Either>,
    ra: Option<OLive<Reserve>>,
    rb: Option<OLive<Reserve>>,
}

#[allow(clippy::too_many_arguments)]
fn enter(w: &W, long: &OLive<EitherOrder>, short: &OLive<EitherOrder>, a: Option<&Opened>, b: Option<&Opened>, n: i64, x: i64, k: u32) -> Entered {
    let (t1, t2) = w.takes();
    let ba = a.map(|o| Behind { reserve: &o.r, seed: o.seed, row: 0, take: &t1 });
    let bb = b.map(|o| Behind { reserve: &o.r, seed: o.seed, row: 0, take: if a.is_some() { &t2 } else { &t1 } });
    let f = coin(&w.f, k);
    let (bt, mb) = eb::match_behind(&w.lib, &w.tpl(), long, short, ba.as_ref(), bb.as_ref(), &w.script("KpfOrderMatchBehind"), n, x, w.payer(&w.f, &f)).expect("a match");
    let sg = ok("a match", &bt, &w.keys);
    let pos = find(w, &sg, &mb.m.position.hash(), mb.m.position.clone(), 6_000);
    let ra = mb.a.map(|r| find(w, &sg, &r.hash(), r, 6_000));
    let rb = mb.b.map(|r| find(w, &sg, &r.hash(), r, 6_000));
    Entered { pos, ra, rb }
}

/// The end `kind` on `side` at the price `p` (every leg's): stated, applied. The note written and the end.
fn end(w: &W, pos: &OLive<Either>, kind: i64, side: i64, p: i64, n: u32) -> (OLive<EitherNote>, EitherEnd) {
    let st_key = pos.s.x.key_of(stater_of(kind, side)).unwrap();
    let who = w.who_of(&st_key);
    let f = coin(who, n);
    let (b, st, _, e) = end_built1(&w.lib, pos, &w.script(pos.s.named("KpfBiStateBehind")), kind, side, p, T0, w.payer(who, &f)).expect("a statement");
    let sg = ok("a statement", &b, &w.keys);
    let live = nth(&sg, 0, st, LANDED);
    let f = coin(&w.f, n + 1);
    let sa = ok("a statement applied", &tb::bilateral_apply(&w.lib, &live, &w.script("KpfStmtApply"), w.payer(&w.f, &f)).expect("applied"), &w.keys);
    (find(w, &sa, &e.note.hash(), e.note, 6_600), e)
}

/// A note applied to its reserve by the payer of its legs' number: the transaction, what the model says, the reserve.
fn apply_e(w: &W, r: &OLive<Reserve>, note: &OLive<EitherNote>, legs: &[XLeg], n: u32) -> (OSigned, Applied, OLive<Reserve>) {
    let f = coin(&w.f, n);
    let (b, a) = eb::apply_behind(&w.lib, r, note, legs, &w.script(eb::payer_of(legs.len())), w.payer(&w.f, &f)).expect("a note applied");
    let sg = ok("a note applied", &b, &w.keys);
    let after = find(w, &sg, &a.reserve.hash(), a.reserve, 6_000);
    (sg, a, after)
}

/// A stranger's close (F's key) of `side`, behind the called reserve `r`, at `p`: stated (the reserve shown and written
/// again), applied. The note, the end, the reserve again.
fn close_any(w: &W, pos: &OLive<Either>, r: &OLive<Reserve>, side: i64, p: i64, n: u32) -> (OLive<EitherNote>, EitherEnd, OLive<Reserve>) {
    let f = coin(&w.f, n);
    let (b, st, _, e) = eb::close_by_anyone(&w.lib, pos, r, &w.script(pos.s.named("KpfBiStateBehind")), side, &vec![p; pos.s.x.legs.len()], T0, xk(&w.f), w.payer(&w.f, &f)).expect("a stranger's close");
    let sg = ok("a stranger's close", &b, &w.keys);
    let again = find(w, &sg, &r.s.hash(), r.s, r.daa);
    let live = nth(&sg, 0, st, LANDED);
    let f = coin(&w.f, n + 1);
    let sa = ok("a stranger's close applied", &tb::bilateral_apply(&w.lib, &live, &w.script("KpfStmtApply"), w.payer(&w.f, &f)).expect("applied"), &w.keys);
    (find(w, &sa, &e.note.hash(), e.note, 6_600), e, again)
}

/// A claim of a called reserve paid its share: the transaction, what is written, the reserve after.
fn share(w: &W, r: &OLive<Reserve>, claim: &OLive<EitherNote>, n: u32) -> (OSigned, SharePaid, OLive<Reserve>) {
    let f = coin(&w.f, n);
    let (b, sp) = eb::call_pay_behind(&w.lib, r, claim, &w.script("KpfResCallPayBilateral"), w.payer(&w.f, &f)).expect("a share");
    let sg = ok("a claim paid its share", &b, &w.keys);
    let after = find(w, &sg, &sp.reserve.hash(), sp.reserve, 7_000);
    (sg, sp, after)
}

/// R (A's reserve, 12 KAS) short 10 at 10 behind, against B long in the position with 20 KAS: as `either_cli`'s call.
fn short_book(w: &W, k: u32) -> (Entered, OLive<Reserve>) {
    let n = 10 * SC;
    let oa = open(w, &w.a, 12 * KAS, k);
    let long = place(w, &order(w, &w.b, None, 1, n, P10, 20 * KAS), k + 1);
    let short = place(w, &order(w, &w.a, Some(&oa), 2, n, P10, 0), k + 2);
    let e = enter(w, &long, &short, None, Some(&oa), n, P10, k + 3);
    let rb = e.rb.clone().unwrap();
    (e, rb)
}

// ---------------------------------------------------------------- A1 and C: no call is said

/// T41-2 (critical), TURNED by the call written again (docs/DESIGN-RESERVE-EITHER-SIDE.md, "The call, written again"):
/// nobody says a price for a whole reserve, so there is no trace for a reader to miss. A's reserve R holds 300 KAS and
/// backs A short 10 at 10 against B long in the position with 20 KAS; the market is at 10. B's way to take R was a call
/// at 100 a unit. Now: no script of the library states a call; a stranger's close of R's position is refused while R
/// is not called; and B's own close at 100 (a gain of 900 KAS that would call R) is one position's end, disputed at its
/// price by R's owner and, unanswered, lapsed: the position again, never applied, R never called.
#[test]
fn t41_2_a_call_the_reader_cannot_rebuild_takes_a_healthy_reserve() {
    let w = world();
    let n = 10 * SC;
    let oa = open(&w, &w.a, 300 * KAS, 5_600);
    let long = place(&w, &order(&w, &w.b, None, 1, n, P10, 20 * KAS), 5_601);
    let short = place(&w, &order(&w, &w.a, Some(&oa), 2, n, P10, 0), 5_602);
    let e = enter(&w, &long, &short, None, Some(&oa), n, P10, 5_603);
    let rb = e.rb.clone().unwrap();
    assert!(!w.scripts.iter().any(|s| s.s == "KpfResStateShortBilateral" || s.s == "KpfResCallCloseBehind"), "no script of the library states a call or closes at one");
    assert!(e.pos.s.closed_by_anyone(SIDE_B, &[10 * P10], T0, e.pos.value as i64, xk(&w.b), &rb.s).is_err(), "a stranger's close of a reserve not called");
    let fb = coin(&w.b, 5_604);
    let (b, st, _, en) = end_built1(&w.lib, &e.pos, &w.script("KpfBiStateBehind"), KIND_POSITION_CLOSE, SIDE_A, 10 * P10, T0, w.payer(&w.b, &fb)).unwrap();
    assert_eq!(en.note.asked, 900 * KAS, "applied, it would call R");
    let live = nth(&ok("B's close at 100", &b, &w.keys), 0, st, LANDED);
    let fa = coin(&w.a, 5_605);
    let (bp, q) = tb::bilateral_point(&w.lib, &live, &w.script("KpfStmtDisputePoint"), xk(&w.a), 2, w.payer(&w.a, &fa)).unwrap();
    let q = nth(&ok("R's owner disputes its price", &bp, &w.keys), 0, q, DISPUTED);
    let ff = coin(&w.f, 5_606);
    let sl = ok("unanswered, the point lapses", &thb::point_lapse(&w.lib, &q, &w.script("KpfStmtDisputePoint"), w.payer(&w.f, &ff)).unwrap(), &w.keys);
    let bound = e.pos.s.bound(KIND_POSITION_CLOSE, SIDE_A, T0);
    assert!(writes(&w, &sl, &e.pos.s.hash()) || writes(&w, &sl, &bound.hash()), "the position again: the lie never applied, R never called");
    let _ = st;
}

/// T41-2 (c), TURNED: the statement of a call and its close are out of the library and of this form's list (their
/// sources in `contracts/legacy/`), so no byte of a call is left for a reader to rebuild.
#[test]
fn t41_2c_every_byte_of_a_call_is_refused_or_read_and_convicted() {
    for name in ["KpfResStateShortBilateral", "KpfResCallCloseBehind"] {
        assert!(!kpf_protocol::either_artifacts::EITHER.contains(&name), "{name} is not of this form's list");
        assert!(!kpf_protocol::bilateral_build::bilateral_lib_names().contains(&name), "{name} is not of the library");
        let src = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../contracts/legacy").join(format!("{name}.sil"));
        assert!(src.exists(), "{name}'s source kept in contracts/legacy/");
    }
}

// ---------------------------------------------------------------- C: nothing for a watch to answer by hand

/// T41-1 (high), TURNED: a short reserve has no call to dispute. R (A's, 12 KAS) is short 10 at 10 against B in the
/// position; at 13 B closes by its own key. Its owner disputes the close's row: the built `KpfStmtAnswerRow` answers it
/// RIGHT (anyone sends it), the close stands again and is applied, and its note, applied by anyone, calls R. Nothing of
/// R waits on a disputed point; its owner's dispute bought it nothing. Rebuild D: the note pays the leg's floor (5 KAS)
/// at once and the rest is a claim, 25 KAS (was nothing paid and a claim of 30 KAS).
#[test]
fn t41_1_a_right_call_disputed_at_its_row_lapses_unanswered() {
    let w = world();
    let (e, rb) = short_book(&w, 5_000);
    let fb = coin(&w.b, 5_010);
    let (b, st, tk, en) = end_built1(&w.lib, &e.pos, &w.script("KpfBiStateBehind"), KIND_POSITION_CLOSE, SIDE_A, P13, T0, w.payer(&w.b, &fb)).unwrap();
    let live = nth(&ok("B closes at 13", &b, &w.keys), 0, st, LANDED);
    let fa = coin(&w.a, 5_011);
    let (bp, q) = tb::bilateral_point(&w.lib, &live, &w.script("KpfStmtDisputePoint"), xk(&w.a), 1, w.payer(&w.a, &fa)).unwrap();
    let q = nth(&ok("the owner disputes its row", &bp, &w.keys), 0, q, DISPUTED);
    let ff = coin(&w.f, 5_012);
    let (ba, right) = tb::bilateral_answer_row(&w.lib, &q, &tk, 1, &[0; 32], &e.pos.s.x.legs[0], &w.script("KpfStmtAnswerRow"), xk(&w.f), w.payer(&w.f, &ff), None).unwrap();
    assert!(right, "the row is the rule's");
    let sa = ok("the row answered RIGHT", &ba, &w.keys);
    let again = find(&w, &sa, &st.again().hash(), st.again(), LANDED);
    let ff = coin(&w.f, 5_013);
    let sp = ok("the close applied", &tb::bilateral_apply(&w.lib, &again, &w.script("KpfStmtApply"), w.payer(&w.f, &ff)).unwrap(), &w.keys);
    let note = find(&w, &sp, &en.note.hash(), en.note, 6_700);
    let (_, a, _) = apply_e(&w, &rb, &note, &e.pos.s.x.legs, 5_014);
    assert_eq!((a.paid, a.reserve.called, a.claim.map(|c| c.0.asked)), (5 * KAS, CALLED, Some(25 * KAS)), "the note calls R: the leg's floor paid at once, the rest a claim");
}

/// T41-1 (b), TURNED: a called reserve waits on nothing. Once its note called R, a stranger's close of R's next position
/// is stated, applied and its note applied at once; with no row left, the claims are paid their share. No disputed point
/// holds R, its notes or its claims.
#[test]
fn t41_1b_a_wrong_row_is_disputed_and_waits() {
    let w = world();
    let n = 10 * SC;
    let oa = open(&w, &w.a, 25 * KAS, 5_100);
    let mut r = oa;
    let mut ps = vec![];
    for i in 0..2u32 {
        let long = place(&w, &order(&w, if i == 0 { &w.b } else { &w.c }, None, 1, n, P10, 20 * KAS), 5_101 + 2 * i);
        let short = place(&w, &order(&w, &w.a, Some(&r), 2, n, P10, 0), 5_102 + 2 * i);
        let e = enter(&w, &long, &short, None, Some(&r), n, P10, 5_105 + i);
        r = Opened { r: e.rb.clone().unwrap(), seed: r.seed };
        ps.push(e.pos);
    }
    let (note, _) = end(&w, &ps[0], KIND_POSITION_CLOSE, SIDE_A, P13, 5_110);
    let (s1, a1, rl) = apply_e(&w, &r.r, &note, &ps[0].s.x.legs, 5_112);
    assert_eq!(rl.s.called, CALLED);
    let (c1, _) = a1.claim.unwrap();
    let c1 = find(&w, &s1, &c1.hash(), c1, 6_900);
    let (note2, _, rl) = close_any(&w, &ps[1], &rl, SIDE_B, P13, 5_113);
    let (s2, a2, rl) = apply_e(&w, &rl, &note2, &ps[1].s.x.legs, 5_115);
    let (c2, _) = a2.claim.unwrap();
    let c2 = find(&w, &s2, &c2.hash(), c2, 6_900);
    assert!(rl.s.rows.iter().all(|x| x.gross == 0));
    let (_, sp1, rl) = share(&w, &rl, &c1, 5_116);
    let (_, sp2, rl) = share(&w, &rl, &c2, 5_117);
    assert_eq!(sp1.paid, sp2.paid, "two claims of 30 KAS, one share each");
    assert!(rl.s.held < 3, "R emptied to its claims but rounding");
}

// ---------------------------------------------------------------- A: a chain of defaults, counted

/// T41-3 (medium; the paper's 5.1, counted), with the call written again: X (A's reserve, 10 KAS) is short 10 at 10
/// against Y (W's reserve, 15 KAS), both behind; Y is short 10 at 10 against Z (C) in the position with 30 KAS: Y is
/// hedged and passed every gate. The price goes to 15. Y's owner closes its position with X: X's note asks 50 KAS for Y,
/// more than X holds, and calls X; Y's long leg leaves with the rest owed to it. Z closes its position with Y: Y's note
/// asks 50 KAS, more than Y holds free, and calls Y. X's share (all it held) goes into Y, then Z is paid Y's share.
/// Counted, unchanged in kind: Z, who faced only a hedged reserve, is paid what Y held; Y is called at Z's note, not at
/// once. Rebuild D: each note pays its leg's floor (5 KAS) at once and the rest, 45 KAS, is a claim (was nothing paid and
/// 50 KAS); X pays Y 10.8 KAS in all (5 at once, 5.8 by share) and Z has 27.4 KAS of its 50 (5 at once, 22.4 by share).
#[test]
fn t41_3_one_default_calls_the_next() {
    let w = world();
    let n = 10 * SC;
    let ox = open(&w, &w.a, 10 * KAS, 5_200);
    let oy = open(&w, &w.w, 15 * KAS, 5_201);
    let long = place(&w, &order(&w, &w.w, Some(&oy), 1, n, P10, 0), 5_202);
    let short = place(&w, &order(&w, &w.a, Some(&ox), 2, n, P10, 0), 5_203);
    let e1 = enter(&w, &long, &short, Some(&oy), Some(&ox), n, P10, 5_204);
    let oy = Opened { r: e1.ra.clone().unwrap(), seed: oy.seed };
    let x = e1.rb.clone().unwrap();
    let long = place(&w, &order(&w, &w.c, None, 1, n, P10, 30 * KAS), 5_205);
    let short = place(&w, &order(&w, &w.w, Some(&oy), 2, n, P10, 0), 5_206);
    let e2 = enter(&w, &long, &short, None, Some(&oy), n, P10, 5_207);
    let y = e2.rb.clone().unwrap();
    assert_eq!((y.s.rows[0].net, y.s.rows[0].gross), (0, 20 * SC), "Y is hedged: net nothing, gross 20 units");
    // Y's owner closes with X at 15: X's note asks 50 KAS for Y, and calls X.
    let (note, _) = end(&w, &e1.pos, KIND_POSITION_CLOSE, SIDE_A, P15, 5_210);
    assert_eq!((note.s.sid, note.s.payee, note.s.asked), (x.s.sid, y.s.sid, 50 * KAS));
    let legs1 = e1.pos.s.x.legs.clone();
    let (s1, a1, xc) = apply_e(&w, &x, &note, &legs1, 5_213);
    assert_eq!((a1.paid, xc.s.called), (5 * KAS, CALLED), "X cannot pay: called by its note, its leg's floor paid first");
    let (claim_x, _) = a1.claim.expect("a claim of 45 KAS for Y's reserve");
    assert_eq!(claim_x.asked, 45 * KAS);
    let claim_x = find(&w, &s1, &claim_x.hash(), claim_x, 6_900);
    let (pn, _) = a1.payee_note.expect("Y's note: its long leg leaves, 45 KAS owed to it");
    let pn = find(&w, &s1, &pn.hash(), pn, 6_900);
    let (_, _, y) = apply_e(&w, &y, &pn, &legs1, 5_214);
    assert_eq!((owed_to(&y.s), y.s.called), (45 * KAS, 0), "Y is owed 45 KAS, not called: no note has found it short");
    // Z closes with Y at 15: Y's note asks 50 KAS of what Y holds free, and calls Y.
    let (note2, _) = end(&w, &e2.pos, KIND_POSITION_CLOSE, SIDE_A, P15, 5_230);
    assert_eq!((note2.s.sid, note2.s.key, note2.s.asked), (y.s.sid, xk(&w.c), 50 * KAS));
    let legs2 = e2.pos.s.x.legs.clone();
    let (s3, a3, yc) = apply_e(&w, &y, &note2, &legs2, 5_233);
    assert_eq!((a3.paid, yc.s.called), (5 * KAS, CALLED), "Y, hedged until X was called, is called by Z's note, its leg's floor paid first");
    let (claim_z, _) = a3.claim.expect("Z's claim on Y");
    let claim_z = find(&w, &s3, &claim_z.hash(), claim_z, 6_900);
    // X's share (all it holds) into Y; then Z's share of Y.
    let (s2, sp, _) = share(&w, &xc, &claim_x, 5_220);
    let (coins, _) = sp.coins.expect("a share to a reserve is paid into it");
    let coins = find(&w, &s2, &coins.hash(), coins, 7_000);
    let (_, _, yc) = apply_e(&w, &yc, &coins, &[], 5_221);
    let x_paid = sp.paid;
    let (s4, sp4, _) = share(&w, &yc, &claim_z, 5_240);
    let z_paid = sp4.paid;
    assert!(paid_to(&s4, &xk(&w.c)) as i64 >= z_paid);
    let (x_paid, z_paid) = (a1.paid + x_paid, a3.paid + z_paid);
    println!("T41-3 (sompi): X held {} and paid Y {}; Y held {} and paid Z {} of {} owed; Z lost {}", 10 * KAS, x_paid, 15 * KAS, z_paid, 50 * KAS, 50 * KAS - z_paid);
    assert_eq!((x_paid, z_paid), (1_080_000_000, 2_740_000_000), "X pays Y 10.8 KAS, Z is paid 27.4 KAS, each its floor at once and a share");
    assert!(z_paid < 30 * KAS, "Z, who faced only a hedged reserve that met every gate, is paid less than 30 of 50 KAS");
    assert!(x_paid < 12 * KAS);
}

// ---------------------------------------------------------------- A: both reserves called

/// T41-4 (medium), TURNED: no call carries a price, so nobody chooses between two. X long 10 at 10 (A's reserve) against
/// Y short (W's reserve), both behind and both called. A stranger's close of X's side and one of Y's side at 15 write the
/// same end: the position ends at the price said of it, disputable there by the side it would hurt, whichever side is
/// named.
#[test]
fn t41_4_two_calls_the_first_closer_chooses_the_price() {
    let w = world();
    let n = 10 * SC;
    let ox = open(&w, &w.a, 300 * KAS, 5_300);
    let oy = open(&w, &w.w, 300 * KAS, 5_301);
    let long = place(&w, &order(&w, &w.a, Some(&ox), 1, n, P10, 0), 5_302);
    let short = place(&w, &order(&w, &w.w, Some(&oy), 2, n, P10, 0), 5_303);
    let e = enter(&w, &long, &short, Some(&ox), Some(&oy), n, P10, 5_304);
    let x = OLive { s: Reserve { called: CALLED, ..e.ra.clone().unwrap().s }, op: op(5_310), ..e.ra.clone().unwrap() };
    let y = OLive { s: Reserve { called: CALLED, ..e.rb.clone().unwrap().s }, op: op(5_311), ..e.rb.clone().unwrap() };
    let (na, ea, _) = close_any(&w, &e.pos, &x, SIDE_A, P15, 5_312);
    let (nb, eb2, _) = close_any(&w, &e.pos, &y, SIDE_B, P15, 5_314);
    assert_eq!(ea, eb2, "the same end whichever called side a stranger names");
    assert_eq!((na.s.sid, na.s.payee, na.s.asked), (y.s.sid, x.s.sid, 50 * KAS), "Y owes X 50 KAS at 15");
    let _ = nb;
}

// ---------------------------------------------------------------- A: what claims owe a reserve

/// T41-5 (low). What claims owe a reserve (84..93) stays above nothing when the note of coins that pays it is applied
/// before the note of legs that counted it. R (A's, 20 KAS) short 10 at 10 against W's reserve long, both behind; W
/// closes at 15: R cannot pay the 50 KAS, so its note calls it, W's note of legs asks what is still owed, and W has a
/// claim of as much. A adds 40 KAS and R is brought back; the claim is applied, paying it into a note of coins of W.
/// Applied in either order (coins first, legs second, or the reverse) W ends owed nothing (corrected: the count may go
/// below nothing). Rebuild D: R's note pays the leg's floor (5 KAS) at once, so W's note of legs, its claim and the note
/// of coins are of 45 KAS (were 50 KAS, nothing paid first).
#[test]
fn t41_5_what_is_owed_to_a_reserve_stays_counted_once_paid() {
    let w = world();
    let n = 10 * SC;
    let ox = open(&w, &w.a, 20 * KAS, 5_400);
    let ow = open(&w, &w.w, 300 * KAS, 5_401);
    let long = place(&w, &order(&w, &w.w, Some(&ow), 1, n, P10, 0), 5_402);
    let short = place(&w, &order(&w, &w.a, Some(&ox), 2, n, P10, 0), 5_403);
    let e = enter(&w, &long, &short, Some(&ow), Some(&ox), n, P10, 5_404);
    let (rw, rx) = (e.ra.clone().unwrap(), e.rb.clone().unwrap());
    let legs = e.pos.s.x.legs.clone();
    let (note, _) = end(&w, &e.pos, KIND_POSITION_CLOSE, SIDE_A, P15, 5_405);
    assert_eq!((note.s.sid, note.s.asked), (rx.s.sid, 50 * KAS));
    let (s1, a1, rx) = apply_e(&w, &rx, &note, &legs, 5_407);
    let (pn, _) = a1.payee_note.unwrap();
    let pn = find(&w, &s1, &pn.hash(), pn, 6_900);
    let (cl, _) = a1.claim.unwrap();
    let cl = find(&w, &s1, &cl.hash(), cl, 6_900);
    assert_eq!(pn.s.asked + a1.paid, 50 * KAS);
    assert_eq!((a1.paid, pn.s.asked, cl.s.asked), (5 * KAS, 45 * KAS, 45 * KAS), "the leg's floor paid at once, the rest owed to W and W's claim");
    // A adds 40 KAS; its reserve, holding what it owes, is brought back by anyone, and the claim is paid whole into W's note
    // of coins. (With the call written again R pays only its leg's floor of the 50 KAS first: the note it cannot pay
    // calls it.)
    let fa = coin(&w.a, 5_408);
    let (bd, next) = thb::reserve_deposit(&w.lib, &rx, &w.script("KpfBackedDeposit"), 40 * KAS, w.payer(&w.a, &fa)).unwrap();
    let sd = ok("A adds 40 KAS", &bd, &w.keys);
    let rx = find(&w, &sd, &next.hash(), next, 6_950);
    assert_eq!((a1.paid, rx.s.called), (5 * KAS, CALLED));
    let fb = coin(&w.f, 5_413);
    let (bb, back) = eb::back_behind(&w.lib, &OLive { s: Reserve { called: 5_000, ..rx.s }, ..rx.clone() }, &w.script("KpfResWithdrawBilateral"), w.payer(&w.f, &fb)).expect("brought back");
    let sb = ok("R brought back", &bb, &w.keys);
    let rx = find(&w, &sb, &back.hash(), back, 6_960);
    let (s2, a2, _) = apply_e(&w, &rx, &cl, &[], 5_409);
    assert_eq!(a2.paid, pn.s.asked, "the claim paid in full");
    let (coins, _) = a2.payee_note.unwrap();
    let coins = find(&w, &s2, &coins.hash(), coins, 7_000);
    // The order that leaves the count right, in the model: legs first, then coins.
    let right = apply(&rw.s, &pn.s, &legs, pn.value as i64).unwrap().reserve;
    let right = apply(&right, &coins.s, &[], coins.value as i64).unwrap().reserve;
    assert_eq!(owed_to(&right), 0);
    // The other order, at the engine: coins first, then legs.
    let (_, _, rw2) = apply_e(&w, &rw, &coins, &[], 5_410);
    assert_eq!(owed_to(&rw2.s), -pn.s.asked, "CORRECTED: the coins first take the count below nothing");
    let (_, _, rw3) = apply_e(&w, &rw2, &pn, &legs, 5_411);
    assert_eq!(a1.paid + a2.paid, 50 * KAS);
    assert_eq!(rw3.s.held - rw.s.held, 50 * KAS + BEHIND_LEAST - NOTE_MIN, "W has had all of its 50 KAS (and its least, less an applier's)");
    assert_eq!(owed_to(&rw3.s), 0, "CORRECTED: the notes in either order leave W owed nothing");
    // A count below nothing holds no withdrawal; since review IR1-1 a count above nothing holds none either.
    let fw = coin(&w.w, 5_412);
    let (bw, _) = eb::withdraw_behind(&w.lib, &rw2, &w.script("KpfResWithdrawBilateral"), KAS, w.payer(&w.w, &fw)).unwrap();
    ok("W withdraws while its count is below nothing", &bw, &w.keys);
    let (bw, _) = eb::withdraw_behind(&w.lib, &rw3, &w.script("KpfResWithdrawBilateral"), rw3.s.held, w.payer(&w.w, &fw)).unwrap();
    ok("W withdraws all once both notes are applied", &bw, &w.keys);
    let held_up = OLive { s: Reserve { cooldown: 1, ..rw3.s }, ..rw3.clone() };
    assert!(withdrawn(&held_up.s, KAS).is_ok(), "IR1-1: a count above nothing no longer holds the withdrawal");
}

// ---------------------------------------------------------------- A: a share below a note's least

/// T41-6 (low), TURNED twice: a called reserve whose rows are empty owing ten claims of 5 KAS and holding 1.5 KAS
/// (3 %): each share is 0.15 KAS, below a ledger note's least. The claim's key may end it (its part with the claim's own
/// 0.2 KAS, the rest written off); and anyone sweeps the last one not counted whole, signing nothing, where nothing is
/// owed to the reserve, its share being final. What is written off is counted apart, so no claim's share depends on
/// another's end. The last claim ends the call: the reserve not called, owing nothing, emptied but for rounding. Where
/// the reserve is still owed, the sweep is refused at the script. Rebuild D: a share is by floor weight, not by ask:
/// each claim is written with the floor of its note's leg (5 KAS, a leg of 10 units at 10) and the reserve's `Eu` holds
/// the ten floors, so each share is still a tenth of what it holds, 0.15 KAS (claims written with no floor would share
/// nothing). An unsigned sweep now waits while another claim not counted whole may still raise its level: so nine
/// claims are ended by their keys and the tenth is swept (was one ended by its key and nine swept).
#[test]
fn t41_6_a_share_below_a_least_waits_for_good() {
    let w = world();
    let oa = open(&w, &w.a, 10 * KAS, 5_500);
    let e = 5 * KAS;
    let rs = Reserve { called: CALLED, owed: 50 * KAS, basis: 50 * KAS, held: 150_000_000, ..oa.r.s }.with_level(10 * e, 0, 0);
    let mut rl = OLive { s: rs, value: (150_000_000 + KAS) as u64, op: op(5_501), ..oa.r.clone() };
    let root = claim_root(e, false, 0);
    let claim = claim_with(rs.sid, 0, NONE, xk(&w.b), 5 * KAS, root);
    let p = 15_000_000;
    let cl = OLive { s: claim, value: NOTE_MIN as u64, id: oa.r.id, op: op(5_502), daa: 6_900 };
    assert!(share_paid(&rs, &claim, NOTE_MIN).is_err(), "the model: nine other claims not counted whole, an unsigned sweep waits");
    // The first claim ended by its key, then eight more by theirs: each the same share, whatever the order.
    let fb = coin(&w.b, 5_504);
    let (b, sp) = eb::call_end_claim_behind(&w.lib, &rl, &cl, &w.script("KpfResCallPayBilateral"), w.payer(&w.b, &fb)).unwrap();
    let sg = ok("B ends its claim", &b, &w.keys);
    assert_eq!((sp.paid, sp.to_key, sp.by_key), (p, p + NOTE_MIN, true));
    assert!(paid_to(&sg, &xk(&w.b)) as i64 >= p + NOTE_MIN);
    assert_eq!((sp.reserve.owed, sp.reserve.claims.paid2), (50 * KAS, 5 * KAS - p), "what B wrote off is counted apart, what the reserve owes unchanged");
    rl = find(&w, &sg, &sp.reserve.hash(), sp.reserve, 6_900);
    for i in 1..9u32 {
        let c = OLive { s: claim_with(rs.sid, 0, NONE, xk(&w.c), 5 * KAS, root), op: op(5_510 + i), ..cl.clone() };
        assert!(share_paid(&rl.s, &c.s, NOTE_MIN).is_err(), "unsigned, it waits while another claim not counted whole is open");
        let fc = coin(&w.c, 5_520 + i);
        let (b, sp) = eb::call_end_claim_behind(&w.lib, &rl, &c, &w.script("KpfResCallPayBilateral"), w.payer(&w.c, &fc)).unwrap();
        assert_eq!((sp.paid, sp.to_key, sp.by_key, sp.again), (p, p + NOTE_MIN, true, None), "each the same share, whatever the order");
        let sg = ok("a claim ended by its key", &b, &w.keys);
        rl = find(&w, &sg, &sp.reserve.hash(), sp.reserve, 6_900);
    }
    // The tenth, the last claim not counted whole: swept by anyone. Still owed by another reserve, the sweep waits, at the
    // script too (the forgery: what the sweep writes where nothing is owed, the reserve still owed).
    let last = OLive { s: claim_with(rs.sid, 0, NONE, xk(&w.c), 5 * KAS, root), op: op(5_519), ..cl.clone() };
    assert_eq!(rl.s.eu(), e, "its floor alone is left in the level");
    let owed = Reserve { cooldown: KAS, ..rl.s };
    assert!(share_paid(&owed, &last.s, NOTE_MIN).is_err(), "the model: still owed, a part below a least waits");
    let mut forged = share_paid(&rl.s, &last.s, NOTE_MIN).expect("swept where nothing is owed");
    forged.reserve.cooldown = owed.cooldown;
    let ol = OLive { s: owed, op: op(5_509), ..rl.clone() };
    let f = coin(&w.f, 5_503);
    refused("a sweep of a reserve that is still owed", &eb::call_pay_behind_as(&w.lib, &ol, &last, &w.script("KpfResCallPayBilateral"), &forged, w.payer(&w.f, &f)).unwrap(), &w.keys, 1);
    let f = coin(&w.f, 5_530);
    let (b, sp) = eb::call_pay_behind(&w.lib, &rl, &last, &w.script("KpfResCallPayBilateral"), w.payer(&w.f, &f)).expect("swept");
    assert_eq!((sp.paid, sp.to_key, sp.by_key, sp.again), (p, p + NOTE_MIN, false, None), "the same share, swept");
    let sg = ok("the last claim swept", &b, &w.keys);
    rl = find(&w, &sg, &sp.reserve.hash(), sp.reserve, 6_900);
    assert_eq!((rl.s.called, rl.s.owed, rl.s.claims.paid1, rl.s.claims.paid2, rl.s.held, rl.s.eu(), rl.s.cr()), (0, 0, 0, 0, 0, 0, 0), "the call ended with the last claim, the reserve emptied");
}

// ---------------------------------------------------------------- B: the basis never low, with fees (model)

/// T40-2 corrected, over random legs with holding fees in the model: each leg taken whole and left in two to five pieces
/// (a net's way), long and short, a fee the side pays or is paid or none; after every leg has left, the basis reads
/// high by at most a sompi a piece and thirty sompi a piece of a fee's bound, never low.
#[test]
fn t41_e_the_basis_never_low_with_fees_in_the_model() {
    let w = world();
    let mut g: u64 = 0x7411_ba5e;
    let mut rnd = |lo: i64, hi: i64| {
        g ^= g << 13;
        g ^= g >> 7;
        g ^= g << 17;
        lo + (g % ((hi - lo + 1) as u64)) as i64
    };
    let (mut legs_n, mut pieces_n, mut highest) = (0, 0, 0i64);
    for _ in 0..400 {
        let mut rs = reserve_opened(terms(), xk(&w.a), 1_000_000 * KAS, 1_000);
        let mut taken: Vec<(i64, XLeg, Option<HoldingFee>)> = vec![];
        for _ in 0..rnd(1, 4) {
            let side = if rnd(0, 1) == 0 { SIDE_A } else { SIDE_B };
            let l = XLeg { dir: if rnd(0, 1) == 0 { LONG } else { SHORT }, ..w.tpl().leg(rnd(1, 3_000_000_000), rnd(100_000_001, 3_000_000_000)) };
            let f = match rnd(0, 2) {
                0 => None,
                k => Some(HoldingFee { fee: if k == 1 { rnd(1, 9_999_999) } else { -rnd(1, 9_999_999) }, from: 6_000 }),
            };
            let Ok(next) = take_fee(&rs, side, &l, f.as_ref(), 0) else { continue };
            rs = next;
            taken.push((side, l, f));
        }
        let mut pc = 0i64;
        for (side, l, f) in &taken {
            legs_n += 1;
            let k = rnd(2, 5);
            let mut left = l.size;
            for i in 0..k {
                let u = if i == k - 1 { left } else { rnd(1, (left - (k - 1 - i)).max(1)) };
                if u <= 0 {
                    continue;
                }
                left -= u;
                pieces_n += 1;
                pc += 1;
                rs = leave_fee(&rs, *side, &XLeg { size: u, ..*l }, f.as_ref()).expect("a piece leaves").0;
                if left == 0 {
                    break;
                }
            }
        }
        assert!(rs.basis >= 0, "the basis never reads low: {}", rs.basis);
        assert!(rs.basis <= 31 * pc, "high by a sompi and thirty of a fee's bound a piece at the most: {} of {pc} pieces", rs.basis);
        highest = highest.max(rs.basis);
    }
    println!("T41-E: {legs_n} legs left in {pieces_n} pieces; the basis read at most {highest} sompi high");
    assert!(legs_n > 300);
}
