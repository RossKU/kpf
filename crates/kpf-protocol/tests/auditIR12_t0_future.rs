//! Review IR12-1 at the engine (docs/DESIGN-RESERVE-SOUND.md, "As built, the live t0 fix"): the three state scripts
//! `KpfBiState`, `KpfBiStateBehind` and `KpfBiStateLegsBehind`, and `KpfStmtState`, hold a statement's time t0 to the
//! present, `require(tx.daa >= t0)`: the lock time of the transaction is t0 or later, and the copy's input is not of the
//! maximum sequence. A node takes a transaction only in a block of a greater DAA score than its lock time, so a
//! statement that passes lands after its time. Before, a statement dated ahead passed, was voided by anyone, and the
//! void wrote the side's time at t0 + 2,601 into the position (past `LOCK_TIME_THRESHOLD` for t0 near it: the side
//! could never state, hand over or liquidate again; docs/audit/REVIEW-IR12-exit-design.md on branch `par/exit`).
//!
//! What runs, at the engine (`kpf_protocol::verify`), each on the builders of the tool:
//!
//! - `a_strangers_close_*`: anyone's close of a side behind a called reserve (the one statement a stranger may state on
//!   the 249 form), dated ahead and sent with the lock time of the present: refused at the copy alone; at the present
//!   grid time: taken.
//! - `a_sides_own_close_*`: a side's own close, a liquidation and a mark (kind 2) dated ahead, on the 249 form of one
//!   leg: refused; at the present grid time: taken.
//! - `the_183_form_*`: a close, a liquidation and a withdrawal on `KpfBiState`, the same.
//! - `the_legs_form_*`: a close and a liquidation on `KpfBiStateLegsBehind` (two legs merged), the same.
//! - `kpf_stmt_state_*`: a withdrawal on `KpfStmtState`, the same.
//! - `t0_equal_to_the_lock_time_*`: every one of them taken at a lock time of t0 and later, refused at t0 less one DAA and
//!   at the copy's maximum sequence.
//! - `every_builder_locks_a_statement_to_t0`: the lock time of each builder's statement is its t0 and every input has
//!   sequence 0; merged with the corrections of review IR13, each statement's own transaction carries the legs of the
//!   position it states on in its payload (a mark, kind 2, and a stranger's close among them; the legs form's in
//!   `the_legs_form_*`).
//!
//! "Dated ahead" is a statement of a time t0 above the DAA at which it is sent. The engine here has no finality rule: the
//! present is the lock time the sender gives (a node takes no lock time above the present), so the attack is a statement
//! the builder wrote with a lock time of t0, re-locked to the present and signed again.

use kaspa_consensus_core::tx::{TransactionId, TransactionOutpoint};
use kaspa_consensus_core::Hash;
use kpf_protocol::bilateral::*;
use kpf_protocol::bilateral_build::{self as tb};
use kpf_protocol::cmarket::CMarket;
use kpf_protocol::cross::{Cross, XLeg, XTerms, SIDE_A, SIDE_B};
use kpf_protocol::either::*;
use kpf_protocol::either_build::{self as eb, Behind};
use kpf_protocol::oracle_build::{OBuilt, OLive, OSigned};
use kpf_protocol::reserve::Reserve;
use kpf_protocol::state::LONG;
use kpf_protocol::thin::{Take, ThinPosition};
use kpf_protocol::thin_build::{self as thb, hash_spk, Anchor, LibScript, Payer};
use kpf_protocol::tx::{KeySet, KeyUtxo, MIN_FEE_RATE};
use secp256k1::{Keypair, Secp256k1, SecretKey};

const KAS: i64 = 100_000_000;
const SC: i64 = 100_000_000;
/// 10 KAS a unit.
const P10: i64 = 1_000_000_000;
/// 13 KAS a unit.
const P13: i64 = 1_300_000_000;
/// 8.3 KAS a unit: a long of 20 KAS on 10 units at 10 is below its maintenance.
const P8_3: i64 = 830_000_000;
/// The time the statements price at: a time of the grid (100 DAA).
const T0: i64 = 6_500;
/// The DAA at which a transaction is sent: the present, past `T0`.
const NOW: u64 = 6_520;
/// Times ahead of the present: the next grid time, a long way ahead, and the one of the review (t0 + 2,601 of it is
/// past `LOCK_TIME_THRESHOLD`).
const AHEAD: [i64; 3] = [6_600, 1_000_000, 499_999_999_900];

fn kp(seed: u8) -> Keypair {
    Keypair::from_secret_key(&Secp256k1::new(), &SecretKey::from_slice(&[seed; 32]).expect("a secret key"))
}
fn xk(k: &Keypair) -> [u8; 32] {
    k.x_only_public_key().0.serialize()
}
fn op(n: u32) -> TransactionOutpoint {
    let mut b = [0u8; 32];
    b[..4].copy_from_slice(&n.to_le_bytes());
    b[31] = 0x12;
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
    world_of(&tb::bilateral_lib_names())
}

/// The world on a test's library that holds the 171 family's scripts beside the live ones (`fixtures::names_with_left`).
fn world_before() -> W {
    world_of(&kpf_protocol::fixtures::names_with_left())
}

fn world_of(names: &[&'static str]) -> W {
    let (a, b, c, f, w) = (kp(1), kp(2), kp(3), kp(9), kp(5));
    let mut keys = KeySet::new();
    for k in [&a, &b, &c, &f, &w] {
        keys.add_keypair(*k);
    }
    let cid = Hash::from_bytes([0x53; 32]);
    let market = CMarket::testnet(cid.as_bytes(), [0xc0; 32]);
    let funds = vec![KeyUtxo { amount: 2_500 * KAS as u64, ..fund_at(xk(&f), 1, 6_000) }];
    let (g, lib) = tb::bilateral_lib_genesis_of(names, 1, 13 * KAS as u64, None, Payer { funds: &funds, change_to: xk(&f), rate: MIN_FEE_RATE }).expect("genesis");
    let gs = g.sign(&keys).expect("genesis signed");
    let scripts = kpf_protocol::fixtures::scripts_with_left(&gs.tx, 6_000);
    W { a, b, c, f, w, keys, lib, scripts, oid: Hash::from_bytes([0x52; 32]), market }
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

/// Built, signed and run: taken by every input, or the test fails.
fn ok(what: &str, b: &OBuilt, keys: &KeySet) -> OSigned {
    let sg = b.sign(keys).unwrap_or_else(|e| panic!("{what}: the builder: {e}"));
    let v = kpf_protocol::verify::verify(&sg.tx, &sg.entries);
    assert!(v.is_ok(), "{what}: refused at {:?}: {:?}", (0..sg.tx.inputs.len()).filter(|i| !v.input_ok(*i)).collect::<Vec<_>>(), v.errors());
    sg
}

/// The inputs that refuse `b` once its lock time is `lock` and its inputs signed again (a lock time is under every
/// signature).
fn refusals(b: &OBuilt, keys: &KeySet, lock: u64) -> Vec<usize> {
    let mut c = b.clone();
    c.tx.lock_time = lock;
    let sg = c.sign(keys).unwrap_or_else(|e| panic!("the builder: {e}"));
    let v = kpf_protocol::verify::verify(&sg.tx, &sg.entries);
    (0..sg.tx.inputs.len()).filter(|i| !v.input_ok(*i)).collect()
}

/// The inputs that refuse `b` once input `i` has the maximum sequence, signed again.
fn refusals_at_max_sequence(b: &OBuilt, keys: &KeySet, i: usize) -> Vec<usize> {
    let mut c = b.clone();
    c.tx.inputs[i].sequence = u64::MAX;
    let sg = c.sign(keys).unwrap_or_else(|e| panic!("the builder: {e}"));
    let v = kpf_protocol::verify::verify(&sg.tx, &sg.entries);
    (0..sg.tx.inputs.len()).filter(|k| !v.input_ok(*k)).collect()
}

/// The input of `b` that runs the state script `name`.
fn copy_of(b: &OBuilt, name: &str) -> usize {
    b.input_labels.iter().position(|l| l == name || kpf_protocol::split::part(l).is_some_and(|p| p.source == name)).unwrap_or_else(|| panic!("no input runs {name}: {:?}", b.input_labels))
}

/// One statement's lock time, as the tool builds it: its time t0, and every input of sequence 0 (the script's own input
/// is not of the maximum sequence, and the node holds the transaction until a greater DAA score).
fn locked_to_t0(what: &str, b: &OBuilt, t0: i64) {
    assert_eq!(b.tx.lock_time, t0 as u64, "{what}: the lock time is t0");
    assert!(b.tx.inputs.iter().all(|i| i.sequence == 0), "{what}: every input of sequence 0");
}

/// One statement's own transaction, as the tool builds it, carries the legs of the position it states on in its
/// payload (review IR13, IR13-3: the members read the market of a disputed price there), and those are the legs of the
/// position its `state` entry shows (`post::Shown::holds`).
fn carries_its_legs(what: &str, b: &OBuilt, keys: &KeySet) {
    let sg = b.sign(keys).unwrap_or_else(|e| panic!("{what}: the builder: {e}"));
    let shown = kpf_protocol::post::states_shown(&sg.tx).pop().unwrap_or_else(|| panic!("{what}: a statement's own transaction shows its position"));
    let legs = kpf_protocol::post::legs_in(&sg.tx.payload).unwrap_or_else(|| panic!("{what}: its payload carries the position's legs"));
    assert!(shown.holds(&legs), "{what}: the legs its payload carries are the position's it states on");
}

/// `now` is a statement of the present grid time `t0` (lock time t0). `ahead` are the same statement of times ahead of
/// the present, each with its time. `copy` is the state script that runs it.
///
/// - at the present grid time: taken, with the lock time t0, and with any lock time later;
/// - a time ahead, sent with the lock time of the present (`NOW`, below it): refused at the copy and nowhere else;
/// - the same, with the lock time its time (what the tool writes; a node holds it until the DAA passes it): taken;
/// - one DAA less than its time: refused at the copy; the copy's input of the maximum sequence: refused.
fn holds(what: &str, copy: &str, t0: i64, now: &OBuilt, ahead: &[(i64, OBuilt)], keys: &KeySet) {
    let c = copy_of(now, copy);
    locked_to_t0(what, now, t0);
    ok(&format!("{what}, at the present grid time"), now, keys);
    assert!(refusals(now, keys, NOW).is_empty(), "{what}: a lock time of the present, past t0, is taken");
    assert!(refusals(now, keys, t0 as u64).is_empty(), "{what}: a lock time equal to t0 is taken");
    assert!(refusals(now, keys, t0 as u64 + 1).is_empty(), "{what}: a lock time past t0 is taken");
    assert_eq!(refusals(now, keys, t0 as u64 - 1), vec![c], "{what}: one DAA short of t0, refused at the copy alone");
    assert_eq!(refusals(now, keys, 0), vec![c], "{what}: a lock time of nothing, refused at the copy alone");
    assert_eq!(refusals_at_max_sequence(now, keys, c), vec![c], "{what}: the copy's input finalized, refused at the copy alone");
    assert!(!ahead.is_empty());
    for (t, b) in ahead {
        assert!(*t > NOW as i64, "{what}: {t} is ahead of the present");
        locked_to_t0(&format!("{what}, dated {t}"), b, *t);
        assert_eq!(copy_of(b, copy), c, "the same input runs the script");
        assert_eq!(refusals(b, keys, NOW), vec![c], "{what}: dated {t}, sent at the present, refused at the copy alone");
        assert_eq!(refusals(b, keys, t0 as u64), vec![c], "{what}: dated {t}, sent at the lock time of the present grid time");
        assert_eq!(refusals(b, keys, *t as u64 - 1), vec![c], "{what}: dated {t}, sent one DAA short of it");
        assert!(refusals(b, keys, *t as u64).is_empty(), "{what}: dated {t}, locked to it as the tool builds it, the script takes it (a node holds it until then)");
    }
}

// ---------------------------------------------------------------- the steps (auditIR1_call.rs's)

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

/// The end `kind` on `side` at the price `p` (every leg's) of `t0`, by that end's own key, showing `shown` where one is
/// given: stated, landed ten DAA after its time, applied. The note written and the end.
#[allow(clippy::too_many_arguments)]
fn end_shown_at(w: &W, pos: &OLive<Either>, shown: Option<&OLive<Reserve>>, kind: i64, side: i64, p: i64, t0: i64, n: u32) -> (OLive<EitherNote>, EitherEnd) {
    let st_key = pos.s.x.key_of(stater_of(kind, side)).unwrap();
    let who = w.who_of(&st_key);
    let f = coin(who, n);
    let script = w.script(pos.s.named("KpfBiStateBehind"));
    let (b, st, _, e) = match shown {
        Some(r) => eb::end_behind_shown(&w.lib, pos, r, &script, kind, side, &vec![p; pos.s.x.legs.len()], t0, w.payer(who, &f)),
        None => eb::end_behind(&w.lib, pos, &script, kind, side, p, t0, w.payer(who, &f)),
    }
    .expect("a statement");
    let sg = ok("a statement", &b, &w.keys);
    let live = nth(&sg, 0, st, (t0 + 10) as u64);
    let f = coin(&w.f, n + 1);
    let sa = ok("a statement applied", &tb::bilateral_apply(&w.lib, &live, &w.script("KpfStmtApply"), w.payer(&w.f, &f)).expect("applied"), &w.keys);
    (find(w, &sa, &e.note.hash(), e.note, (t0 + 700) as u64), e)
}

/// A note applied to its reserve by the payer of its legs' number: the transaction, what the model says, the reserve.
fn apply_e(w: &W, r: &OLive<Reserve>, note: &OLive<EitherNote>, legs: &[XLeg], n: u32) -> (OSigned, Applied, OLive<Reserve>) {
    let f = coin(&w.f, n);
    let (b, a) = eb::apply_behind(&w.lib, r, note, legs, &w.script(eb::payer_of(legs.len())), w.payer(&w.f, &f)).expect("a note applied");
    let sg = ok("a note applied", &b, &w.keys);
    let after = find(w, &sg, &a.reserve.hash(), a.reserve, 6_000);
    (sg, a, after)
}

/// R (A's reserve, 25 KAS) short 10 at 10 behind against B, and short 10 at 10 against C, both long in the position
/// with 20 KAS. At 13 B closes by its own key; its note asks 30 KAS of R's 25.8 and calls R. The positions (B's, C's),
/// R called (`auditIR1_call.rs`'s book). C's position is the one a stranger closes: C long in the position (side A),
/// R's short behind the called reserve (side B).
fn called_book(w: &W, k: u32) -> (Vec<OLive<Either>>, OLive<Reserve>) {
    let n = 10 * SC;
    let mut r = open(w, &w.a, 25 * KAS, k);
    let mut ps = vec![];
    for i in 0..2u32 {
        let long = place(w, &order(w, if i == 0 { &w.b } else { &w.c }, None, 1, n, P10, 20 * KAS), k + 1 + 2 * i);
        let short = place(w, &order(w, &w.a, Some(&r), 2, n, P10, 0), k + 2 + 2 * i);
        let e = enter(w, &long, &short, None, Some(&r), n, P10, k + 5 + i);
        r = Opened { r: e.rb.clone().unwrap(), seed: r.seed };
        ps.push(e.pos);
    }
    let (note, _) = end_shown_at(w, &ps[0], Some(&r.r), KIND_POSITION_CLOSE, SIDE_A, P13, T0, k + 10);
    let (_, a1, rl) = apply_e(w, &r.r, &note, &ps[0].s.x.legs, k + 12);
    assert_eq!((rl.s.called, a1.paid), (CALLED, 5 * KAS), "B's note calls R");
    (ps, rl)
}

/// A position of one leg: A (key `a`) long 10 at 10 in the position with 20 KAS against B (key `w.a`) short behind a
/// reserve of 300 KAS.
fn book(w: &W, k: u32) -> Entered {
    let n = 10 * SC;
    let r = open(w, &w.a, 300 * KAS, k);
    let long = place(w, &order(w, &w.b, None, 1, n, P10, 20 * KAS), k + 1);
    let short = place(w, &order(w, &w.a, Some(&r), 2, n, P10, 0), k + 2);
    enter(w, &long, &short, None, Some(&r), n, P10, k + 3)
}

// ---------------------------------------------------------------- the 249 form: anyone's close of a called reserve's side

/// The case that exists today on the 249 form: a stranger (the funder `f`) states anyone's close of the side behind a
/// called reserve. Dated at t0 = 499,999,999,900 (or the next grid time, or 1,000,000) and sent at the present, it is
/// refused at `KpfBiStateBehind`; at the present grid time, taken. (The statement was voided, and the position came back
/// with the side's time at t0 + 2,601: past `LOCK_TIME_THRESHOLD`, for good.)
#[test]
fn a_strangers_close_of_a_called_reserves_side_dated_ahead_is_refused() {
    let w = world();
    let (ps, rl) = called_book(&w, 8_200);
    let pos = &ps[1];
    let script = w.script("KpfBiStateBehind");
    let stranger = |t0: i64, n: u32| {
        let f = coin(&w.f, n);
        let (b, st, ..) = eb::close_by_anyone(&w.lib, pos, &rl, &script, SIDE_B, &[P13], t0, xk(&w.f), w.payer(&w.f, &f)).unwrap_or_else(|e| panic!("anyone's close at {t0}: {e}"));
        // The stater is a stranger: neither side's key.
        assert!(pos.s.x.key_of(SIDE_A) != Some(st.stater_key) && pos.s.x.key_of(SIDE_B) != Some(st.stater_key));
        b
    };
    let now = stranger(T0, 8_230);
    let ahead: Vec<(i64, OBuilt)> = AHEAD.iter().enumerate().map(|(k, t)| (*t, stranger(*t, 8_231 + k as u32))).collect();
    holds("anyone's close of a called reserve's side", "KpfBiStateBehind", T0, &now, &ahead, &w.keys);
}

// ---------------------------------------------------------------- the 249 form: a side's own statements

/// A side's own close, a liquidation and a mark on the 249 form of one leg, `KpfBiStateBehind`: A long in the position
/// (20 KAS) against B behind a reserve of 300 KAS. B's close at 10, B's liquidation of A at 8.3 (stated by B's key), A's
/// mark at 12 (gain 20 KAS, asked of the reserve), and A's own close at 10.
#[test]
fn a_sides_own_close_a_liquidation_and_a_mark_dated_ahead_are_refused_on_the_249_form() {
    let w = world();
    let e = book(&w, 8_300);
    let pos = &e.pos;
    let r = e.rb.as_ref().expect("B's reserve");
    let script = w.script("KpfBiStateBehind");
    let a_key = pos.s.x.key_of(SIDE_A).unwrap();
    let b_key = pos.s.x.key_of(SIDE_B).unwrap();
    let mut n = 8_320;
    let mut next = || {
        n += 3;
        n
    };
    // end(kind, side, price): `end_behind_at` shows nothing, `end_behind_shown` the reserve where the note asks it.
    let mut ends = |kind: i64, side: i64, p: i64, t0: i64| -> OBuilt {
        let who = w.who_of(&pos.s.x.key_of(stater_of(kind, side)).unwrap());
        let f = coin(who, next());
        let shows = pos.s.end_shows(kind, side, &[p], t0, pos.value as i64).is_some();
        let built = if shows { eb::end_behind_shown(&w.lib, pos, r, &script, kind, side, &[p], t0, w.payer(who, &f)) } else { eb::end_behind(&w.lib, pos, &script, kind, side, p, t0, w.payer(who, &f)) };
        built.unwrap_or_else(|e| panic!("kind {kind} on side {side} at {p}, t0 {t0}: {e}")).0
    };
    // A's own close at 10, and B's.
    for (what, side, key) in [("A's own close", SIDE_A, a_key), ("B's own close", SIDE_B, b_key)] {
        let now = ends(KIND_POSITION_CLOSE, side, P10, T0);
        assert_eq!(pos.s.x.key_of(stater_of(KIND_POSITION_CLOSE, side)), Some(key), "{what}: the side's own key states it");
        let ahead: Vec<(i64, OBuilt)> = AHEAD.iter().map(|t| (*t, ends(KIND_POSITION_CLOSE, side, P10, *t))).collect();
        holds(what, "KpfBiStateBehind", T0, &now, &ahead, &w.keys);
    }
    // B liquidates A at 8.3: since build STEP a step, the least cut that restores A (docs/DESIGN-LAYOUT-W3.md, 2).
    let mut steps = |t0: i64| -> OBuilt {
        let f = coin(&w.b, next());
        eb::step_behind(&w.lib, pos, &script, SIDE_A, P8_3, t0, None, w.payer(&w.b, &f)).unwrap_or_else(|e| panic!("a step at {t0}: {e}")).0
    };
    let now = steps(T0);
    let ahead: Vec<(i64, OBuilt)> = AHEAD.iter().map(|t| (*t, steps(*t))).collect();
    holds("B's liquidation of A", "KpfBiStateBehind", T0, &now, &ahead, &w.keys);
    // A marks at 12 (kind 2).
    let x = 12 * P10 / 10;
    assert!(pos.s.markable());
    let mut marks = |t0: i64| -> OBuilt {
        let f = coin(&w.b, next());
        let show = pos.s.mark_shows(SIDE_A, x, t0, pos.value as i64).is_some();
        eb::mark_behind(&w.lib, pos, &script, SIDE_A, 0, x, t0, show.then_some(r), w.payer(&w.b, &f)).unwrap_or_else(|e| panic!("a mark at {t0}: {e}")).0
    };
    let now = marks(T0);
    let ahead: Vec<(i64, OBuilt)> = AHEAD.iter().map(|t| (*t, marks(*t))).collect();
    holds("A's mark (kind 2)", "KpfBiStateBehind", T0, &now, &ahead, &w.keys);
}

// ---------------------------------------------------------------- the 183 form

/// `KpfBiState` (the 183 form): A long 10 at 10 against B short, 20 KAS each, both in the position. A's close at 10, B's
/// liquidation of A at 8.3, A's withdrawal of 1 KAS (kind 2) at 10.
#[test]
fn the_183_form_refuses_a_close_a_liquidation_and_a_withdrawal_dated_ahead() {
    let w = world();
    let n = 10 * SC;
    let t = w.tpl();
    let long = BilateralOrder { tpl: t.hash(), owner: xk(&w.a), direction: 1, left: n, price: P10, margin: 20 * KAS, tip: 0, counter_margin: 0, margin_cap: 0, min_fill: 0, expiry: 0, fee: 0, first: 0, seed: [0; 8] };
    let short = BilateralOrder { owner: xk(&w.b), direction: 2, ..long };
    let m = bilateral_match(&t, &long, long.value(), &short, short.value(), n, P10).expect("the model's match");
    let pos = OLive { s: m.position.clone(), value: m.position.pot() as u64, id: Some(w.oid), op: op(8_400), daa: 6_000 };
    let script = w.script("KpfBiState");
    let mut k = 8_410;
    let mut fresh = || {
        k += 1;
        k
    };
    let mut close = |side: i64, t0: i64| {
        let who = w.who_of(&pos.s.key_of(side).unwrap());
        let f = coin(who, fresh());
        tb::bilateral_close(&w.lib, &pos, &script, side, &[P10], t0, w.payer(who, &f)).unwrap_or_else(|e| panic!("a close at {t0}: {e}")).0
    };
    let now = close(SIDE_A, T0);
    let ahead: Vec<(i64, OBuilt)> = AHEAD.iter().map(|t| (*t, close(SIDE_A, *t))).collect();
    holds("A's own close", "KpfBiState", T0, &now, &ahead, &w.keys);
    let now = close(SIDE_B, T0);
    let ahead: Vec<(i64, OBuilt)> = AHEAD.iter().map(|t| (*t, close(SIDE_B, *t))).collect();
    holds("B's own close", "KpfBiState", T0, &now, &ahead, &w.keys);
    let mut liq = |t0: i64| {
        let f = coin(&w.b, fresh());
        // (A step since build STEP, docs/DESIGN-LAYOUT-W3.md 2.)
        tb::bilateral_step(&w.lib, &pos, &script, SIDE_A, 1, &[P8_3], t0, w.payer(&w.b, &f)).unwrap_or_else(|e| panic!("a liquidation at {t0}: {e}")).0
    };
    let now = liq(T0);
    let ahead: Vec<(i64, OBuilt)> = AHEAD.iter().map(|t| (*t, liq(*t))).collect();
    holds("B's liquidation of A", "KpfBiState", T0, &now, &ahead, &w.keys);
    let mut withdraw = |t0: i64| {
        let f = coin(&w.a, fresh());
        tb::bilateral_withdraw(&w.lib, &pos, &script, SIDE_A, KAS, &[P10], t0, w.payer(&w.a, &f)).unwrap_or_else(|e| panic!("a withdrawal at {t0}: {e}")).0
    };
    let now = withdraw(T0);
    let ahead: Vec<(i64, OBuilt)> = AHEAD.iter().map(|t| (*t, withdraw(*t))).collect();
    holds("A's withdrawal (kind 2)", "KpfBiState", T0, &now, &ahead, &w.keys);
}

// ---------------------------------------------------------------- the legs form

/// `KpfBiStateLegsBehind` (a position of several legs on the 249 form): A behind its reserve long 10 at 10 and short 5
/// at 11, B in the position short and long (30 and 20 KAS), the two merged into one (two legs of one market and one
/// direction are not merged behind a reserve: docs/DESIGN-LAYOUT-W3.md, "STEP-LEGS", SL.4). B's own close at 10, A's
/// own close, A's liquidation of B at 17 (B's loss of 10 x 7 - 5 x 6 = 40 KAS of its 50 KAS; its two legs share a
/// market, so no step of it is applied and the whole stands).
#[test]
fn the_legs_form_refuses_a_close_and_a_liquidation_dated_ahead() {
    let w = world();
    let u = |k: i64| k * SC;
    let (p10, p11) = (P10, P10 * 11 / 10);
    let oa = open(&w, &w.a, 300 * KAS, 8_500);
    let l1 = place(&w, &order(&w, &w.a, Some(&oa), 1, u(10), p10, 0), 8_501);
    let s1 = place(&w, &order(&w, &w.b, None, 2, u(10), p10, 30 * KAS), 8_502);
    let e1 = enter(&w, &l1, &s1, Some(&oa), None, u(10), p10, 8_503);
    let o2 = Opened { r: e1.ra.clone().unwrap(), seed: oa.seed };
    let s2 = place(&w, &order(&w, &w.a, Some(&o2), 2, u(5), p11, 0), 8_504);
    let l2 = place(&w, &order(&w, &w.b, None, 1, u(5), p11, 20 * KAS), 8_505);
    let e2 = enter(&w, &l2, &s2, None, Some(&o2), u(5), p11, 8_506);
    let f = coin(&w.f, 8_507);
    let (b, m12) = eb::merge_behind(&w.lib, &e1.pos, &e2.pos, &w.script("KpfBiMergeBehind"), By::Nobody, w.payer(&w.f, &f)).expect("a merge");
    let sg = ok("two positions merged", &b, &w.keys);
    assert_eq!(m12.x.legs.len(), 2);
    let pos = find(&w, &sg, &m12.hash(), m12.clone(), 6_100);
    let r = e2.rb.clone().expect("A's reserve");
    let name = pos.s.named("KpfBiStateBehind");
    assert_eq!(name, "KpfBiStateLegsBehind", "several legs have their own state script");
    let script = w.script(name);
    let mut k = 8_510;
    let mut ends = |kind: i64, side: i64, p: i64, t0: i64| -> OBuilt {
        k += 3;
        let who = w.who_of(&pos.s.x.key_of(stater_of(kind, side)).unwrap());
        let f = coin(who, k);
        let a = [p, p];
        let shows = pos.s.end_shows(kind, side, &a, t0, pos.value as i64).is_some();
        let built = if shows { eb::end_behind_shown(&w.lib, &pos, &r, &script, kind, side, &a, t0, w.payer(who, &f)) } else { eb::end_behind_at(&w.lib, &pos, &script, kind, side, &a, t0, w.payer(who, &f)) };
        built.unwrap_or_else(|e| panic!("kind {kind} on side {side} at {p}, t0 {t0}: {e}")).0
    };
    for (what, side) in [("B's own close", SIDE_B), ("A's own close", SIDE_A)] {
        let now = ends(KIND_POSITION_CLOSE, side, p10, T0);
        let ahead: Vec<(i64, OBuilt)> = AHEAD.iter().map(|t| (*t, ends(KIND_POSITION_CLOSE, side, p10, *t))).collect();
        carries_its_legs(what, &now, &w.keys);
        holds(what, name, T0, &now, &ahead, &w.keys);
    }
    let now = ends(KIND_POSITION_LIQUIDATE, SIDE_B, P10 * 170 / 100, T0);
    let ahead: Vec<(i64, OBuilt)> = AHEAD.iter().map(|t| (*t, ends(KIND_POSITION_LIQUIDATE, SIDE_B, P10 * 170 / 100, *t))).collect();
    carries_its_legs("A's liquidation of B", &now, &w.keys);
    holds("A's liquidation of B", name, T0, &now, &ahead, &w.keys);
}

// ---------------------------------------------------------------- KpfStmtState

/// `KpfStmtState`, the statement machinery of the default library (no live command calls it): a withdrawal (kind 1) on a
/// position of the thin family, A long 10 and B short, 40 and 60 KAS, stated by A's key at the prices 12 and nothing.
/// Its t0 has the same rule: dated ahead and sent at the present, refused at the copy alone.
#[test]
fn kpf_stmt_state_refuses_a_withdrawal_dated_ahead() {
    // (A library written before 8 December 2026: a new one holds no copy of the scripts of the 171 family or of the eight.)
    let w = world_before();
    let m = &w.market;
    let leg = |size: i64, dir: i64| XLeg { market: m.id(), committee: m.committee_id, scale: m.p.scale, price_max: m.p.price_max, size: size * m.p.scale, dir, entry: P10 };
    let x = Cross { t: terms(), legs: [leg(10, LONG), XLeg::none()], a_key: xk(&w.a), b_key: xk(&w.b), a_margin: 40 * KAS, b_margin: 60 * KAS, expiry: 6_000 + m.p.term };
    let position = ThinPosition { x, dispute_daa: 600, bond_bps: 1_000, a_min_counter: 0, b_min_counter: 0 };
    position.check().expect("a position");
    let pos = OLive { s: position, value: x.floor() as u64, id: Some(w.oid), op: op(8_600), daa: 6_100 };
    let p12 = P10 * 12 / 10;
    let tk = Take { side: SIDE_A, a: [p12, 0], amount: position.take_max(SIDE_A, [p12, 0]) };
    assert!(tk.amount > 0);
    let script = w.script("KpfStmtState");
    let mut k = 8_610;
    let mut stated = |t0: i64| {
        k += 1;
        let f = coin(&w.a, k);
        thb::withdraw_two_legs(&w.lib, &pos, &script, tk, t0, w.payer(&w.a, &f)).unwrap_or_else(|e| panic!("a withdrawal at {t0}: {e}")).0
    };
    let now = stated(T0);
    let ahead: Vec<(i64, OBuilt)> = AHEAD.iter().map(|t| (*t, stated(*t))).collect();
    holds("a withdrawal on KpfStmtState", "KpfStmtState", T0, &now, &ahead, &w.keys);
}

// ---------------------------------------------------------------- the builders

/// No builder sends a statement with a lock time below its t0: `bilateral_state` (the 183 form), `state_behind` and
/// `state_behind_shown` (the 249 form and the legs form, a stranger's close and a mark among them), and `stmt_state`
/// and `state_raw` (`KpfStmtState`) lock it to t0 and give every input the sequence 0, whatever t0 is (the later
/// time of a lock already there wins, never the earlier). The honest statements of the other tests are built the same
/// way and taken.
#[test]
fn every_builder_locks_a_statement_to_t0() {
    let w = world();
    let n = 10 * SC;
    // The 183 form.
    let t = w.tpl();
    let long = BilateralOrder { tpl: t.hash(), owner: xk(&w.a), direction: 1, left: n, price: P10, margin: 20 * KAS, tip: 0, counter_margin: 0, margin_cap: 0, min_fill: 0, expiry: 0, fee: 0, first: 0, seed: [0; 8] };
    let short = BilateralOrder { owner: xk(&w.b), direction: 2, ..long };
    let m = bilateral_match(&t, &long, long.value(), &short, short.value(), n, P10).expect("the model's match");
    let p183 = OLive { s: m.position.clone(), value: m.position.pot() as u64, id: Some(w.oid), op: op(8_700), daa: 6_000 };
    // The 249 form: one leg, and a called reserve's side for a stranger.
    let e = book(&w, 8_710);
    let (ps, rl) = called_book(&w, 8_740);
    let script_b = w.script("KpfBiStateBehind");
    for (k, t0) in [T0, 6_600, 1_000_000, 499_999_999_900].into_iter().enumerate() {
        let k = k as u32;
        let (b, ..) = tb::bilateral_close(&w.lib, &p183, &w.script("KpfBiState"), SIDE_A, &[P10], t0, w.payer(&w.a, &coin(&w.a, 8_800 + k))).expect("the 183 form's close");
        locked_to_t0("bilateral_state, a close", &b, t0);
        carries_its_legs("bilateral_state, a close", &b, &w.keys);
        let (b, ..) = tb::bilateral_step(&w.lib, &p183, &w.script("KpfBiState"), SIDE_A, 1, &[P8_3], t0, w.payer(&w.b, &coin(&w.b, 8_810 + k))).expect("the 183 form's liquidation, a step");
        locked_to_t0("bilateral_state, a liquidation", &b, t0);
        carries_its_legs("bilateral_state, a liquidation", &b, &w.keys);
        let (b, ..) = tb::bilateral_withdraw(&w.lib, &p183, &w.script("KpfBiState"), SIDE_A, KAS, &[P10], t0, w.payer(&w.a, &coin(&w.a, 8_820 + k))).expect("the 183 form's withdrawal");
        locked_to_t0("bilateral_state, a withdrawal", &b, t0);
        carries_its_legs("bilateral_state, a withdrawal", &b, &w.keys);
        let (b, ..) = eb::end_behind(&w.lib, &e.pos, &script_b, KIND_POSITION_CLOSE, SIDE_A, P10, t0, w.payer(&w.b, &coin(&w.b, 8_830 + k))).expect("the 249 form's close");
        locked_to_t0("state_behind, a close", &b, t0);
        carries_its_legs("state_behind, a close", &b, &w.keys);
        let (b, ..) = eb::step_behind(&w.lib, &e.pos, &script_b, SIDE_A, P8_3, t0, None, w.payer(&w.a, &coin(&w.a, 8_840 + k))).expect("the 249 form's liquidation, a step");
        locked_to_t0("state_behind, a liquidation", &b, t0);
        carries_its_legs("state_behind, a liquidation", &b, &w.keys);
        let (b, ..) = eb::close_by_anyone(&w.lib, &ps[1], &rl, &script_b, SIDE_B, &[P13], t0, xk(&w.f), w.payer(&w.f, &coin(&w.f, 8_850 + k))).expect("a stranger's close");
        locked_to_t0("state_behind_shown, a stranger's close", &b, t0);
        carries_its_legs("state_behind_shown, a stranger's close", &b, &w.keys);
        let r = e.rb.as_ref().expect("B's reserve");
        let x = 12 * P10 / 10;
        let show = e.pos.s.mark_shows(SIDE_A, x, t0, e.pos.value as i64).is_some();
        let (b, ..) = eb::mark_behind(&w.lib, &e.pos, &script_b, SIDE_A, 0, x, t0, show.then_some(r), w.payer(&w.b, &coin(&w.b, 8_860 + k))).expect("a mark");
        locked_to_t0("state_behind_shown, a mark", &b, t0);
        carries_its_legs("state_behind_shown, a mark (kind 2)", &b, &w.keys);
    }
}
