//! The script's open items of `docs/ECONOMICS-AS-BUILT.md` ("After the corrections", "What is still open"), built on
//! branch `par/script` (7 December 2026; `docs/DESIGN-IR-CORRECTIONS.md`, "As built, the script's open items"). Every
//! engine verdict here is the rusty-kaspa engine's (`kpf_protocol::verify`).
//!
//! - Item 13 (N10), late statements. `KpfStmtVoid` gives a statement that landed late on a position of 249 bytes (282
//!   shown) the refund it gave the 183-byte form alone: whoever ends it 0.1 KAS; a quarter of the rest of the stake
//!   that prices lateness to the other side's margin where that side is in the position, else burned (0.1 KAS at the
//!   least); the stater the rest. Of 249 bytes that stake is the bond the position asks of the stating side, not what
//!   a close staked on what its note asks of another's reserve (E2): a late statement is applied and answered by
//!   nobody, so that part was never at stake. The 183-byte form is as built.
//! - Item 10 (N8 b), a hand-over paid beside the transaction. A leaver behind hands its side over, or has it taken,
//!   only where its reserve, shown and written again as it was, holds what its owner's withdrawal keeps.
//! - Item 15 (IR4-1's rest), rings of three or more called reserves: bounded and told, not closed. A ring stays called
//!   only with every part below a note's least; what it keeps is that dust and each claim's own least.

use kaspa_consensus_core::tx::{TransactionId, TransactionOutpoint};
use kaspa_consensus_core::Hash;
use kpf_protocol::bilateral::*;
use kpf_protocol::bilateral_build::{self as tb};
use kpf_protocol::cmarket::CMarket;
use kpf_protocol::cross::{XLeg, XTerms, SIDE_A, SIDE_B};
use kpf_protocol::either::*;
use kpf_protocol::either_build::{self as eb, Behind};
use kpf_protocol::oracle_build::{OBuilt, OLive, OSigned};
use kpf_protocol::reserve::{Reserve, NOTE_MIN};
use kpf_protocol::thin::{VoidRule, EITHER_SHOWN, VOID_ENDER_PAY};
use kpf_protocol::thin_build::{self as thb, hash_spk, Anchor, LibScript, Payer};
use kpf_protocol::tx::{p2pk_spk, KeySet, KeyUtxo, MIN_FEE_RATE};
use secp256k1::{Keypair, Secp256k1, SecretKey};

mod stack;

const KAS: i64 = 100_000_000;
const SC: i64 = 100_000_000;
const P7: i64 = 700_000_000;
const P10: i64 = 1_000_000_000;
const P13: i64 = 1_300_000_000;
const T0: i64 = 6_500;
const CID: [u8; 32] = [0x53; 32];
/// A landing 300 DAA after its time: beyond the max delay of 100, within the window of 2 (100 + 2 x 600).
const LATE: u64 = (T0 + 300) as u64;

fn kp(seed: u8) -> Keypair {
    Keypair::from_secret_key(&Secp256k1::new(), &SecretKey::from_slice(&[seed; 32]).expect("a secret key"))
}
fn xk(k: &Keypair) -> [u8; 32] {
    k.x_only_public_key().0.serialize()
}
fn op(n: u32) -> TransactionOutpoint {
    let mut b = [0u8; 32];
    b[..4].copy_from_slice(&n.to_le_bytes());
    b[31] = 0x5a;
    TransactionOutpoint { transaction_id: TransactionId::from_bytes(b), index: 0 }
}
fn fund_at(key: [u8; 32], n: u32, daa: u64) -> KeyUtxo {
    KeyUtxo { outpoint: op(10_000 + n), amount: 1_000 * KAS as u64, daa, key }
}
fn coin(who: &Keypair, n: u32) -> Vec<KeyUtxo> {
    vec![fund_at(xk(who), n, 6_000)]
}
/// A coin of `who` that landed at DAA 6,200: after every side's time a hand-over writes here.
fn late_coin(who: &Keypair, n: u32) -> Vec<KeyUtxo> {
    vec![fund_at(xk(who), n, 6_200)]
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
    n: Keypair,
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
        [&self.a, &self.b, &self.c, &self.f, &self.w, &self.n].into_iter().find(|k| xk(k) == *key).expect("a key of the world")
    }
}

fn world() -> W {
    let (a, b, c, f, w, n) = (kp(1), kp(2), kp(3), kp(9), kp(5), kp(6));
    let mut keys = KeySet::new();
    for k in [&a, &b, &c, &f, &w, &n] {
        keys.add_keypair(*k);
    }
    let market = CMarket::testnet(Hash::from_bytes(CID).as_bytes(), [0xc0; 32]);
    let funds = vec![KeyUtxo { amount: 2_000 * KAS as u64, ..fund_at(xk(&f), 1, 6_000) }];
    let (g, lib) = eb::either_lib_genesis(1, 13 * KAS as u64, None, Payer { funds: &funds, change_to: xk(&f), rate: MIN_FEE_RATE }).expect("genesis");
    let gs = g.sign(&keys).expect("genesis signed");
    let scripts = eb::either_lib_scripts(&gs.tx, 6_000);
    W { a, b, c, f, w, n, keys, lib, scripts, oid: Hash::from_bytes([0x52; 32]), market }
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
/// Whether input `i`'s script takes the signed `sg` changed by `f` (the void's own inputs are signed by nobody).
fn takes(sg: &OSigned, i: usize, f: impl Fn(&mut kaspa_consensus_core::tx::Transaction)) -> bool {
    let mut t = sg.tx.clone();
    f(&mut t);
    kpf_protocol::verify::run_inputs(&t, &sg.entries, kpf_protocol::verify::Meter::Unlimited)[i].is_ok()
}
fn paid_to(sg: &OSigned, key: &[u8; 32]) -> i64 {
    sg.tx.outputs.iter().filter(|o| o.script_public_key == p2pk_spk(key)).map(|o| o.value as i64).sum()
}
fn burned(sg: &OSigned) -> i64 {
    sg.tx.outputs.iter().filter(|o| o.script_public_key == kpf_protocol::lock::burn_spk()).map(|o| o.value as i64).sum()
}
fn kas(s: i64) -> String {
    format!("{:.8}", s as f64 / KAS as f64)
}

// ---------------------------------------------------------------- the steps

#[derive(Clone)]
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

/// An order of side `way` (1 long, 2 short) that takes a side behind: behind `r` where given, else in the position with
/// `margin`.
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

/// P249-1: R (B's reserve, 100 KAS) backs B short 10 at 10; A is long in the position with 10 KAS.
fn p249_1(w: &W, k: u32) -> (OLive<Either>, Opened) {
    let n = 10 * SC;
    let ob = open(w, &w.b, 100 * KAS, k);
    let long = place(w, &order(w, &w.a, None, 1, n, P10, 10 * KAS), k + 1);
    let short = place(w, &order(w, &w.b, Some(&ob), 2, n, P10, 0), k + 2);
    let e = enter(w, &long, &short, None, Some(&ob), n, P10, k + 3);
    (e.pos, Opened { r: e.rb.expect("R took the leg"), seed: ob.seed })
}

/// The end `kind` on `side` at `a` of `T0`, by that end's own key: the transaction, the statement as it landed (ten DAA
/// after its time), its end.
fn stated(w: &W, pos: &OLive<Either>, kind: i64, side: i64, a: i64, n: u32) -> (OSigned, OLive<Statement>, EitherEnd) {
    let key = pos.s.x.key_of(stater_of(kind, side)).unwrap();
    let who = w.who_of(&key);
    let f = coin(who, n);
    let (b, st, _, e) = eb::end_behind_at(&w.lib, pos, &w.script(pos.s.named("KpfBiStateBehind")), kind, side, &vec![a; pos.s.x.legs.len()], T0, w.payer(who, &f)).expect("a statement");
    let sg = ok("a statement", &b, &w.keys);
    let live = nth(&sg, 0, st, (T0 + 10) as u64);
    (sg, live, e)
}

/// As `stated`, showing `r`, the other side's reserve its note asks more of than the position holds (review IR5-3: a
/// side's own end then shows that reserve, written again as it was).
fn stated_shown(w: &W, pos: &OLive<Either>, r: &OLive<Reserve>, kind: i64, side: i64, a: i64, n: u32) -> (OSigned, OLive<Statement>, EitherEnd) {
    let key = pos.s.x.key_of(stater_of(kind, side)).unwrap();
    let who = w.who_of(&key);
    let f = coin(who, n);
    let (b, st, _, e) = eb::end_behind_shown(&w.lib, pos, r, &w.script(pos.s.named("KpfBiStateBehind")), kind, side, &vec![a; pos.s.x.legs.len()], T0, w.payer(who, &f)).expect("a statement showing its note's reserve");
    let sg = ok("a statement showing its note's reserve", &b, &w.keys);
    assert!(writes(w, &sg, &r.s.hash()), "the reserve shown, written again as it was");
    let live = nth(&sg, 0, st, (T0 + 10) as u64);
    (sg, live, e)
}

/// A statement that stood, applied (`KpfStmtApply`, sent by F): its note.
fn applied(w: &W, live: &OLive<Statement>, e: &EitherEnd, n: u32) -> OLive<EitherNote> {
    let f = coin(&w.f, n);
    let sa = ok("a statement applied", &tb::bilateral_apply(&w.lib, live, &w.script("KpfStmtApply"), w.payer(&w.f, &f)).expect("applied"), &w.keys);
    find(w, &sa, &e.note.hash(), e.note, (live.s.t0 + 700) as u64)
}

/// A note applied to its reserve by the payer of its legs' number (sent by F): what the model says, the reserve after.
fn apply_e(w: &W, r: &OLive<Reserve>, note: &OLive<EitherNote>, legs: &[XLeg], n: u32) -> (OSigned, Applied, OLive<Reserve>) {
    let f = coin(&w.f, n);
    let (b, a) = eb::apply_behind(&w.lib, r, note, legs, &w.script(eb::payer_of(legs.len())), w.payer(&w.f, &f)).expect("a note applied");
    let sg = ok("a note applied", &b, &w.keys);
    let after = find(w, &sg, &a.reserve.hash(), a.reserve, 6_000);
    (sg, a, after)
}

/// The late void of `live` (landed at `LATE`), ended and funded by F with the position the statement binds shown.
fn void_late(w: &W, live: &OLive<Statement>, on: &Either, n: u32) -> (OBuilt, Vec<u8>, OLive<Statement>) {
    let late = OLive { daa: LATE, ..live.clone() };
    assert!(!late.s.in_time(LATE));
    let shown = on.shown();
    assert_eq!(shown.len(), EITHER_SHOWN);
    let f = coin(&w.f, n);
    let b = thb::stated_void_shown(&w.lib, &late, &shown, &w.script("KpfStmtVoid"), xk(&w.f), w.payer(&w.f, &f)).expect("a void");
    (b, shown, late)
}

/// The output of `sg` that pays `key` exactly `value` (none of another value), and its index.
fn output_to(sg: &OSigned, spk: &kaspa_consensus_core::tx::ScriptPublicKey, value: i64) -> usize {
    sg.tx.outputs.iter().position(|o| o.script_public_key == *spk && o.value as i64 == value).expect("the output")
}

// ================================================================================== item 13: late statements

/// Item 13 (N10), F249, the honest side. P249-1: A's true close at 13 asks R (B's reserve) 30 KAS, more than the
/// position holds, so it shows R (review IR5-3) and stakes twice that at the bond rate, 6 KAS (E2). It lands 300 DAA
/// after its time. As built the void read 216 bytes shown alone: A
/// lost the whole 6 KAS, 3 to whoever ended it and 3 burned, a fifth of its gain. Now the stake that prices lateness is
/// the position's bond of A's side, 1 KAS (twice the 5 KAS B asked of A, at 10 %): F has 0.1 KAS; a quarter of the
/// rest, 0.225 KAS, is burned (B is behind a reserve and keeps no margin in the position); A has 5.675 KAS back. The
/// engine takes it, the position again as the close bound it. The void that pays A the cut (nothing burned), the one
/// that burns a sompi less and the one that pays A a sompi less are refused at the void's script.
#[test]
fn n10_a_late_close_of_249_bytes_keeps_what_it_staked_on_its_ask() {
    let w = world();
    let (pos, r) = p249_1(&w, 100);
    assert_eq!(pos.s.end_shows(KIND_POSITION_CLOSE, SIDE_A, &[P13], T0, pos.value as i64), Some(SIDE_B), "A's close shows R");
    let (_, live, _) = stated_shown(&w, &pos, &r.r, KIND_POSITION_CLOSE, SIDE_A, P13, 110);
    assert_eq!(live.s.bond, 6 * KAS, "E2: twice the 30 KAS asked of R, at 10 %");
    let on = pos.s.bound(KIND_POSITION_CLOSE, SIDE_A, T0);
    let (b, shown, late) = void_late(&w, &live, &on, 111);
    assert_eq!(late.s.void_rule(LATE, true), VoidRule::LateBilateral);
    assert!(late.s.void_burns(LATE, &shown), "B is behind its reserve: nothing is credited to it in the position");
    assert_eq!(late.s.void_split_shown(LATE, &shown), Some((6 * KAS - VOID_ENDER_PAY - 22_500_000, VOID_ENDER_PAY, 22_500_000)));
    let sg = ok("the late close voided", &b, &w.keys);
    stack::deepest("KpfStmtVoid (late, 282 bytes shown, the cut burned)", &sg);
    assert!(writes(&w, &sg, &on.hash()), "the position again, as the close bound it");
    let back = paid_to(&sg, &xk(&w.a));
    assert_eq!((back, burned(&sg)), (567_500_000, 22_500_000), "A has 5.675 KAS of its 6 back; 0.225 KAS burned");
    println!("item 13, F249: an honest close that landed late loses {} KAS of its 6 KAS bond (as built: all of it, 3 to the ender and 3 burned)", kas(6 * KAS - back));
    // (The void's own script, input 1, refuses a burn a sompi short, the stater a sompi short, and the cut paid to the
    // stater instead of burned.)
    let burn = output_to(&sg, &kpf_protocol::lock::burn_spk(), 22_500_000);
    let to_a = output_to(&sg, &p2pk_spk(&xk(&w.a)), 567_500_000);
    assert!(takes(&sg, 1, |_| {}));
    assert!(!takes(&sg, 1, |t| t.outputs[burn].value -= 1), "a burn a sompi short");
    assert!(!takes(&sg, 1, |t| t.outputs[to_a].value -= 1), "the stater a sompi short");
    assert!(
        !takes(&sg, 1, |t| {
            t.outputs[burn].script_public_key = p2pk_spk(&xk(&w.a));
        }),
        "the cut paid to the stater, not burned"
    );
}

/// Item 13 (N10), F249: a side's own late statement where the other side is in the position. B (behind R) closes its
/// own side at 13 (its note is its own reserve's: no ask counted, the bond its side's base, 1 KAS) and lands late. F has
/// 0.1 KAS, A (in the position) a quarter of the rest, 0.225 KAS, in its margin, and B 0.675 KAS back. The engine takes
/// the position written again with A's margin raised (`Either::voided`); the void that writes it as the close bound it,
/// not crediting A, is refused.
#[test]
fn n10_a_late_statement_credits_the_side_in_the_position() {
    let w = world();
    let (pos, _) = p249_1(&w, 200);
    let (_, live, _) = stated(&w, &pos, KIND_POSITION_CLOSE, SIDE_B, P13, 210);
    assert_eq!(live.s.bond, KAS);
    let on = pos.s.bound(KIND_POSITION_CLOSE, SIDE_B, T0);
    let (b, shown, late) = void_late(&w, &live, &on, 211);
    assert!(!late.s.void_burns(LATE, &shown));
    let after = on.voided(&late.s, LATE);
    assert_eq!((after.x.a_margin, after.x.b_margin), (on.x.a_margin + 22_500_000, 0), "A's margin raised by its quarter");
    let sg = ok("B's late close voided", &b, &w.keys);
    assert!(writes(&w, &sg, &after.hash()), "the position again, A's margin raised");
    assert_eq!((paid_to(&sg, &xk(&w.b)), burned(&sg)), (67_500_000, 0), "B has 0.675 KAS back; nothing is burned");
    let at = sg.tx.outputs.iter().position(|o| o.script_public_key == hash_spk(&w.lib, &after.hash())).unwrap();
    let bound_spk = hash_spk(&w.lib, &on.hash());
    assert!(!takes(&sg, 1, |t| t.outputs[at].script_public_key = bound_spk.clone()), "the position written without A's quarter");
}

/// Item 13 (N10), F249: anyone's late close. A on its reserve RA, long 10 at 10, RA called by hand; B short in the
/// position. A stranger (W) closes A's side at 7, a lie that asks RA 30 KAS (E2: a bond of 6 KAS), and lands late. Its
/// whole stake counts (anyone's close holds the side for everybody until its time, the claimants' closes too): 0.1 KAS
/// to F, a quarter of the rest, 1.475 KAS, burned (a stranger's statement credits no side); W has 4.425 back, where it
/// lost all 6 as built.
#[test]
fn n10_anyones_late_close_burns_its_cut() {
    let w = world();
    let n = 10 * SC;
    let ra = open(&w, &w.a, 100 * KAS, 300);
    let long = place(&w, &order(&w, &w.a, Some(&ra), 1, n, P10, 0), 301);
    let short = place(&w, &order(&w, &w.b, None, 2, n, P10, 10 * KAS), 302);
    let e = enter(&w, &long, &short, Some(&ra), None, n, P10, 303);
    let r = e.ra.unwrap();
    let rl = OLive { s: Reserve { called: CALLED, ..r.s }, ..r };
    let f = coin(&w.w, 304);
    let (bs, st, _, _) = eb::close_by_anyone(&w.lib, &e.pos, &rl, &w.script("KpfBiStateBehind"), SIDE_A, &[P7], T0, xk(&w.w), w.payer(&w.w, &f)).expect("anyone's close");
    let sg = ok("W's close of A's side", &bs, &w.keys);
    assert_eq!(st.bond, 6 * KAS, "E2: twice the 30 KAS asked of RA, at 10 %");
    let live = nth(&sg, 0, st, (T0 + 10) as u64);
    // (A key that is neither side's writes no time: the close binds the position as it was, docs/DESIGN-EXIT-ONE.md 2.3.)
    let on = e.pos.s.clone();
    let (b, shown, late) = void_late(&w, &live, &on, 305);
    assert_eq!(kpf_protocol::thin::void_stater_side(&shown, &xk(&w.w)), Some(0), "a stater of neither side");
    assert!(late.s.void_burns(LATE, &shown));
    let sv = ok("W's late close voided", &b, &w.keys);
    assert!(writes(&w, &sv, &on.hash()));
    assert_eq!((paid_to(&sv, &xk(&w.w)), burned(&sv)), (442_500_000, 147_500_000));
}

/// Item 13 (N10), the liar. A side late on purpose against its own liquidation holds its position until anyone ends
/// the statement, and gains where the price comes back: at most 25.8 % (10 s) to 31.9 % (20 s) of the liquidation fee
/// (`docs/DESIGN-STEP3-OFFERED.md`, T35-10), 0.129 to 0.160 KAS on 100 KAS of notional at the testnet's 0.5 %. On the
/// 249-byte form its stake is the base, twice the counter margin asked of it (at least the maintenance, 5 KAS) at the
/// bond rate: ended by its own key it keeps the ender's 0.1 KAS and loses the cut, 0.225 KAS, 1.41 to 1.74 times what
/// the hold is worth; ended by another, 0.325. As built on this form it lost the whole bond. The 183-byte form is as
/// built: the quarter of the bond, 0.225 at 1 KAS (the same rule; `auditT35_void.rs`). Left, and said: on a market of 1 %
/// maintenance (100x) the 183-byte form's quarter of a 4 KAS bond, 0.975 KAS, stays below a 10 s hold's worth, 2.58 KAS;
/// the void is shown no notional and no liquidation fee.
#[test]
fn n10_a_late_statement_against_ones_own_liquidation_costs_more_than_it_holds_off() {
    let w = world();
    let (pos, _) = p249_1(&w, 400);
    // A (in the position, 10 KAS, near its line at a price below 10) states its own close late; ends it by its own key.
    let (_, live, _) = stated(&w, &pos, KIND_POSITION_CLOSE, SIDE_A, P10, 410);
    assert_eq!(live.s.bond, KAS, "no ask of R at 10: the base, 1 KAS");
    let on = pos.s.bound(KIND_POSITION_CLOSE, SIDE_A, T0);
    let late = OLive { daa: LATE, ..live.clone() };
    let f = coin(&w.a, 411);
    let b = thb::stated_void_shown(&w.lib, &late, &on.shown(), &w.script("KpfStmtVoid"), xk(&w.a), w.payer(&w.a, &f)).expect("its own void");
    let sg = ok("A ends its own late statement", &b, &w.keys);
    let (back, to_ender, cut) = late.s.void_split_shown(LATE, &on.shown()).unwrap();
    assert_eq!((back, to_ender, cut), (67_500_000, VOID_ENDER_PAY, 22_500_000));
    assert_eq!(burned(&sg), cut);
    let notional = 100 * KAS;
    let fee = notional * terms().liq_fee_bps / 10_000;
    let (worth10, worth20) = (fee * 258 / 1_000, fee * 319 / 1_000);
    assert!(cut > worth20 && cut > worth10, "the cut passes what 10 and 20 s of hold are worth");
    println!("item 13, the liar on 249 bytes: cut {} KAS against a hold worth {} (10 s) to {} (20 s) KAS: {:.2} to {:.2} times", kas(cut), kas(worth10), kas(worth20), cut as f64 / worth10 as f64, cut as f64 / worth20 as f64);
    // The 183-byte form at a market of 1 % maintenance (100x), shown by hand: margins and counter margins 20 KAS of a
    // notional of 2,000, the bond 4 KAS. Its cut is a quarter of the stake less the ender's pay, as built.
    let shown = [vec![0x20], vec![0x11; 32], vec![0x20], xk(&w.a).to_vec(), vec![0x20], xk(&w.b).to_vec()]
        .into_iter()
        .chain([20 * KAS, 20 * KAS, 0, 100, 600, 1_000, 20 * KAS, 20 * KAS, P10, P10, 1, 0, 0].into_iter().map(sm))
        .collect::<Vec<Vec<u8>>>()
        .concat();
    assert_eq!(shown.len(), 216);
    let st183 = Statement { position: kpf_protocol::committee::blake2b(&shown), kind: KIND_POSITION_CLOSE, bond: 4 * KAS, stater_key: xk(&w.a), held: 40 * KAS, ..live.s };
    let (_, _, cut100) = st183.void_split_shown(LATE, &shown).unwrap();
    assert_eq!(cut100, 97_500_000, "the 183-byte form as built: 0.975 KAS");
    assert!(cut100 < 2_000 * KAS * 50 / 10_000 * 258 / 1_000, "left: below a 10 s hold's worth at 100x, 2.58 KAS");
}

/// A number of 8 bytes after its push byte, as a script reads one.
fn sm(v: i64) -> Vec<u8> {
    [vec![0x08], kpf_protocol::state::sm8(v).to_vec()].concat()
}

// ================================================================================== item 10: a hand-over paid beside

/// L (C's key) behind its reserve RL of 10 KAS: long 10 at 10 against S1 (A, short behind its own reserve RS of 100 KAS),
/// and short 10 at 10 against S2 (B, long in the position with 60 KAS), a book set off in one market. The two positions,
/// RL after both takes and RS after its own.
fn set_off_book(w: &W, k: u32) -> (OLive<Either>, OLive<Either>, Opened, OLive<Reserve>) {
    let n = 10 * SC;
    let rl = open(w, &w.c, 10 * KAS, k);
    let rs = open(w, &w.a, 100 * KAS, k + 7);
    let l1 = place(w, &order(w, &w.c, Some(&rl), 1, n, P10, 0), k + 1);
    let s1 = place(w, &order(w, &w.a, Some(&rs), 2, n, P10, 0), k + 2);
    let e1 = enter(w, &l1, &s1, Some(&rl), Some(&rs), n, P10, k + 3);
    let rl1 = Opened { r: e1.ra.clone().expect("RL took the long leg"), seed: rl.seed };
    let s2 = place(w, &order(w, &w.b, None, 1, n, P10, 60 * KAS), k + 4);
    let l2 = place(w, &order(w, &w.c, Some(&rl1), 2, n, P10, 0), k + 5);
    let e2 = enter(w, &s2, &l2, None, Some(&rl1), n, P10, k + 6);
    let rl2 = Opened { r: e2.rb.clone().expect("RL took the short leg"), seed: rl.seed };
    assert_eq!((rl2.r.s.rows[0].net, rl2.r.s.rows[0].gross), (0, 2 * n), "RL's row set off");
    (e1.pos, e2.pos, rl2, e1.rb.expect("RS took the short leg"))
}

/// Item 10 (N8 b), the attack refused. The price is 13: L's long gains 30 KAS (S1 owes it), its short loses 30 (it owes
/// S2). L hands its winning long to N, paying RL nothing; N pays L's key beside the transaction. As built the hand-over
/// was taken (to N behind N's own reserve): RL kept 10 KAS for S2's 30, the winning leg's worth gone to L's key. Now RL
/// is shown and must hold what its owner's withdrawal keeps (the long's entry and the short at the market's limit):
/// refused by the model, and at the engine both with RL shown and without it, for N in the position. So is the offered
/// side taken by N. N behind its own reserve takes no side at all since rebuild D (docs/DESIGN-RESERVE-SOUND.md, 4.6).
/// The plain form pays S2: L closes its long at 13, RS's note pays 30 KAS into RL, and S2's close at 13 is paid whole.
/// Rebuild D: S1 is behind its own reserve RS (in the position with 60 KAS before): a newcomer in the position faces a
/// side behind, so only there is the hand-over of L's side a cell that is built, and refused for RL's keep alone.
#[test]
fn n8b_a_hand_over_paid_beside_the_transaction_refused() {
    let w = world();
    let (p1, p2, rl, rs) = set_off_book(&w, 500);
    assert!(rl.r.s.held < kept(&rl.r.s).unwrap(), "RL holds less than its owner's withdrawal keeps");
    let rn = open(&w, &w.n, 300 * KAS, 509);
    let f = late_coin(&w.n, 510);
    // The model refuses it, and a newcomer behind its own reserve whatever RL holds (rebuild D).
    let err = eb::hand_over_behind(&w.lib, &p1, &w.script(p1.s.hand_over_by(SIDE_A)), SIDE_A, xk(&w.n), Some(&rl.r), 60 * KAS, 0, 0, w.payer(&w.n, &f)).expect_err("refused");
    assert!(err.to_string().contains("what its owner's withdrawal keeps"), "{err}");
    assert!(eb::hand_over_behind(&w.lib, &p1, &w.script(p1.s.hand_over_by(SIDE_A)), SIDE_A, xk(&w.n), None, 60 * KAS, 0, 0, w.payer(&w.n, &f)).is_err(), "nor without RL shown");
    assert!(p1.s.handed(SIDE_A, xk(&w.n), rn.r.s.sid, 0, 0, p1.daa as i64, 6_200, p1.value as i64).is_err(), "nor to N behind its reserve");
    // The engine refuses it: the transaction as the model would write it, RL shown, and without RL.
    let h = p1.s.handed(SIDE_A, xk(&w.n), NONE, 60 * KAS, 0, p1.daa as i64, 6_200, p1.value as i64).expect("the model's hand-over, unchecked");
    let b = eb::hand_over_behind_as(&w.lib, &p1, &w.script(p1.s.hand_over_by(SIDE_A)), SIDE_A, xk(&w.n), Some(&rl.r), 60 * KAS, 0, 0, &h, 3, w.payer(&w.n, &f)).expect("built");
    refused("the hand-over of L's winning side, RL shown and short of its keep", &b, &w.keys, 1);
    let b = eb::hand_over_behind_as(&w.lib, &p1, &w.script(p1.s.hand_over_by(SIDE_A)), SIDE_A, xk(&w.n), None, 60 * KAS, 0, 0, &h, 2, w.payer(&w.n, &f)).expect("built");
    refused("the hand-over of L's winning side, RL not shown", &b, &w.keys, 1);
    // The offered side, taken by N in the position.
    let anchor: Anchor = OLive { s: (), value: KAS as u64, id: Some(w.oid), op: op(511), daa: 6_000 };
    let o = p1.s.offered(SIDE_A, 0, 0, NONE, 0).expect("an offer");
    let fo = coin(&w.c, 512);
    let so = ok("L's side offered", &tb::bilateral_offer_place(&w.lib, &anchor, &w.script("KpfOfferPlaceBilateral"), &o, o.least() as u64, w.payer(&w.c, &fo)).expect("placed"), &w.keys);
    let note = find(&w, &so, &o.hash(), o, 6_000);
    let ft = late_coin(&w.n, 513);
    assert!(eb::offer_take_behind(&w.lib, &p1, &note, &w.script(p1.s.offer_take_by(note.s.side)), xk(&w.n), Some(&rl.r), 60 * KAS, w.payer(&w.n, &ft)).is_err(), "the offered side is not taken");

    // As built, what S2 would have had: RL's 10 KAS and S2's note's 0.8 against its 30 KAS, a claim and a call.
    let (_, live2, e2) = stated(&w, &p2, KIND_POSITION_CLOSE, SIDE_A, P13, 520);
    let note2 = applied(&w, &live2, &e2, 521);
    assert_eq!(note2.s.asked, 30 * KAS);
    let short_alone = apply(&rl.r.s, &note2.s, &p2.s.x.legs, note2.value as i64).expect("the model");
    assert!(short_alone.claim.is_some(), "without the long's gain RL cannot pay S2: a claim");
    // The plain form: L closes its long at 13 (showing RS, which its note asks); RS pays S1's 30 KAS into RL by its
    // note; S2's note is then paid whole.
    let (_, live1, e1) = stated_shown(&w, &p1, &rs, KIND_POSITION_CLOSE, SIDE_A, P13, 522);
    assert_eq!((e1.note.sid, e1.note.payee, e1.note.asked), (rs.s.sid, rl.r.s.sid, 30 * KAS), "RS's note, paying into RL");
    let note1 = applied(&w, &live1, &e1, 523);
    let (sg1, a0, _) = apply_e(&w, &rs, &note1, &p1.s.x.legs, 526);
    assert_eq!((a0.paid, a0.claim.is_none()), (30 * KAS, true), "RS pays 30 KAS at once");
    let (pn, pv) = a0.payee_note.expect("the note of coins into RL");
    let pn = find(&w, &sg1, &pn.hash(), pn, 6_000);
    assert_eq!(pv, 31 * KAS);
    let (_, a1, rl_b) = apply_e(&w, &rl.r, &pn, &p1.s.x.legs, 524);
    assert!(a1.claim.is_none());
    assert_eq!((rl_b.s.held, rl_b.s.floors()), (rl.r.s.held + 3_080_000_000, 5 * KAS), "30.8 KAS come into RL; the short's floor stays");
    let (_, a2, _) = apply_e(&w, &rl_b, &note2, &p2.s.x.legs, 525);
    assert_eq!((a2.paid, a2.claim.is_none(), a2.reserve.called), (30 * KAS, true, 0), "S2 paid its 30 KAS whole");
    println!("item 10: as built RL kept {} KAS for S2's 30 (the long's worth gone beside); the plain form pays S2 {} KAS", kas(rl.r.s.held), kas(a2.paid));
}

/// Item 10 (N8 b), the honest path. L behind RL of 300 KAS, long 10 at 10 against S1 behind its own reserve RS: RL keeps
/// the long's entry, 100 KAS. L hands its side to N in the position, who brings 60 KAS (2 KAS paid into RL by L's note);
/// RL is shown and written again as it was; the note empties RL. And the same side offered and taken by N in the
/// position. S1, behind, signs: the side's backing changes. (Before rebuild D, N was behind its own reserve: that cell
/// is refused now, docs/DESIGN-RESERVE-SOUND.md 4.6.)
#[test]
fn n8b_a_reserve_that_keeps_what_a_withdrawal_keeps_hands_over() {
    let w = world();
    let n = 10 * SC;
    for (k, offered) in [(600u32, false), (700, true)] {
        let rl = open(&w, &w.c, 300 * KAS, k);
        let rs = open(&w, &w.a, 300 * KAS, k + 9);
        let l1 = place(&w, &order(&w, &w.c, Some(&rl), 1, n, P10, 0), k + 1);
        let s1 = place(&w, &order(&w, &w.a, Some(&rs), 2, n, P10, 0), k + 2);
        let e = enter(&w, &l1, &s1, Some(&rl), Some(&rs), n, P10, k + 3);
        let r = e.ra.clone().unwrap();
        assert_eq!(kept(&r.s), Some(100 * KAS));
        leaver_lets_go(&r.s, r.s.sid).expect("RL keeps what a withdrawal keeps");
        let (sg, h) = if offered {
            let anchor: Anchor = OLive { s: (), value: KAS as u64, id: Some(w.oid), op: op(k + 5), daa: 6_000 };
            let o = e.pos.s.offered(SIDE_A, 3 * KAS, 0, NONE, 0).expect("an offer");
            let fo = coin(&w.c, k + 6);
            let so = ok("L's side offered", &tb::bilateral_offer_place(&w.lib, &anchor, &w.script("KpfOfferPlaceBilateral"), &o, o.least() as u64, w.payer(&w.c, &fo)).expect("placed"), &w.keys);
            let note = find(&w, &so, &o.hash(), o, 6_000);
            let f = late_coin(&w.n, k + 7);
            let (b, h) = eb::offer_take_behind(&w.lib, &e.pos, &note, &w.script(e.pos.s.offer_take_by(note.s.side)), xk(&w.n), Some(&r), 60 * KAS, w.payer(&w.n, &f)).expect("a taking");
            let sg = ok("L's side taken by N in the position, RL shown", &b, &w.keys);
            stack::deepest("KpfOfferTakeBehind (a leaver behind, its reserve shown; a newcomer in the position)", &sg);
            (sg, h)
        } else {
            let f = late_coin(&w.n, k + 7);
            let (b, h) = eb::hand_over_behind(&w.lib, &e.pos, &w.script(e.pos.s.hand_over_by(SIDE_A)), SIDE_A, xk(&w.n), Some(&r), 60 * KAS, 2 * KAS, 0, w.payer(&w.n, &f)).expect("a hand-over");
            let sg = ok("L's side handed to N in the position, RL shown", &b, &w.keys);
            stack::deepest("KpfBiHandOverBehind (a leaver behind, its reserve shown; a newcomer in the position)", &sg);
            (sg, h)
        };
        println!("a hand-over or a taking of a side behind, its reserve shown: {} bytes, compute mass {}, storage mass {}; the stack of its own script {} items", sg.mass.size, sg.mass.compute, sg.mass.storage, stack::deepest_at(&sg, 1).1);
        assert!(writes(&w, &sg, &r.s.hash()), "RL written again as it was");
        let again = find(&w, &sg, &r.s.hash(), r.s, 6_000);
        let (ln, _) = h.note.expect("L's note");
        let ln = find(&w, &sg, &ln.hash(), ln, 6_000);
        let (_, ap, _) = apply_e(&w, &again, &ln, &e.pos.s.x.legs, k + 8);
        assert!(ap.reserve.rows.iter().all(|x| x.gross == 0), "RL lets the leg go");
        assert_eq!(ap.reserve.floors(), 0, "and its floor");
    }
}

// ================================================================================== item 15: rings of called reserves

/// A claim of `sid` paid `paid` of `amount`, to the reserve `payee`, made by hand.
fn ring_claim(sid: [u8; 32], payee: [u8; 32], key: [u8; 32], like: &OLive<Reserve>, n: u32) -> OLive<EitherNote> {
    OLive { s: claim_of(sid, 10 * KAS, payee, key, 50 * KAS), value: NOTE_MIN as u64, id: like.id, op: op(n), daa: 6_900 }
}

/// Item 15 (IR4-1's rest), bounded and told. Three called reserves in a ring, rows empty: R1 owes R2 a claim of 50 KAS
/// paid 10, R2 owes R3 the same, R3 owes R1 the same; each holds 0.1 KAS and is owed 40 KAS by the one before it. Each
/// claim's part (0.1 KAS) is below a note's least, so it is not paid; it is not swept while its reserve is owed, and
/// the sweep by age is refused with nothing shown and with the claim of the reserve that does owe the payer (not the
/// payee's): a ring of three is not the pair IR4-1's rule takes. What the ring keeps is bounded: under a note's least
/// (0.2 KAS) of part in each claim and each claim's own 0.2 KAS; a claim to a key is ended by its key with its part. The
/// pair the rule was made for still ends.
#[test]
fn ir4_1_a_ring_of_three_stays_called_with_dust_alone() {
    let w = world();
    let (o1, o2, o3) = (open(&w, &w.a, 10 * KAS, 800), open(&w, &w.b, 10 * KAS, 801), open(&w, &w.c, 10 * KAS, 802));
    let called = |o: &Opened, n: u32| {
        let s = Reserve { called: CALLED, owed: 50 * KAS, basis: 40 * KAS, held: 10_000_000, cooldown: 40 * KAS, claims: kpf_protocol::reserve::Claims { paid1: 10 * KAS, ..o.r.s.claims }, ..o.r.s };
        OLive { s, value: (s.held + KAS) as u64, op: op(n), ..o.r.clone() }
    };
    let (r1, r2, r3) = (called(&o1, 803), called(&o2, 804), called(&o3, 805));
    let c12 = ring_claim(r1.s.sid, r2.s.sid, xk(&w.b), &r1, 806);
    let c23 = ring_claim(r2.s.sid, r3.s.sid, xk(&w.c), &r1, 807);
    let c31 = ring_claim(r3.s.sid, r1.s.sid, xk(&w.a), &r1, 808);
    for (r, c, d, what) in [(&r1, &c12, &c31, "R1's claim to R2, R3's claim to R1 shown"), (&r2, &c23, &c12, "R2's claim to R3, R1's claim to R2 shown"), (&r3, &c31, &c23, "R3's claim to R1, R2's claim to R3 shown")] {
        assert!(share_paid(&r.s, &c.s, NOTE_MIN as i64).is_err(), "{what}: the part of 0.1 KAS waits");
        assert!(share_paid_at(&r.s, &c.s, NOTE_MIN as i64, STALE_DAA, None).is_err(), "{what}: not swept by age with nothing shown");
        assert!(share_paid_at(&r.s, &c.s, NOTE_MIN as i64, STALE_DAA, Some(&d.s)).is_err(), "{what}: refused, not the payee's claim");
        // At the engine: the sweep by age as the script before IR4-1 took it, the debtor's claim at place 2.
        let mut forged = share_paid(&Reserve { cooldown: 0, ..r.s }, &c.s, NOTE_MIN as i64).expect("the sweep where nothing is owed");
        forged.reserve.cooldown = r.s.cooldown;
        forged.age = STALE_DAA;
        let f = coin(&w.f, 810);
        let b = eb::call_pay_behind_shown(&w.lib, r, c, &w.script("KpfResCallPayBilateral"), &forged, Some(d), w.payer(&w.f, &f)).expect("built");
        refused(&format!("the sweep by age of a ring's claim, {what}"), &b, &w.keys, 1);
    }
    // The bound: what the three reserves hold and what their claims hold, all of it dust and leasts.
    let held: i64 = [&r1, &r2, &r3].iter().map(|r| r.s.held).sum();
    let claims: i64 = [&c12, &c23, &c31].iter().map(|c| c.value as i64).sum();
    assert!(held < 3 * NOTE_MIN && claims == 3 * NOTE_MIN);
    println!("item 15: a ring of three keeps {} KAS of parts (under 0.2 KAS a claim) and {} KAS of the claims' own leasts", kas(held), kas(claims));
    // The pair still ends: R2's claim to R1 of 40 KAS rest shown, R1's claim to R2 is swept at thirty days.
    let c21 = ring_claim(r2.s.sid, r1.s.sid, xk(&w.a), &r1, 811);
    let f = coin(&w.f, 812);
    let (b, sp) = eb::call_pay_behind_at(&w.lib, &r1, &c12, &w.script("KpfResCallPayBilateral"), STALE_DAA, Some(&c21), w.payer(&w.f, &f)).expect("the pair's sweep");
    assert_eq!((sp.age, sp.reserve.called), (STALE_DAA, 0));
    ok("the pair's sweep by age", &b, &w.keys);
}
