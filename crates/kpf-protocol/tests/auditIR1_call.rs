//! Review IR1 at the engine: the call of a reserve of the position with a switch a side, written again and built at
//! b47a42d (docs/DESIGN-RESERVE-EITHER-SIDE.md, "The call, written again", on paper and as built). The scripts run in the
//! rusty-kaspa engine by the builders of `either_build`, `bilateral_build` and `thin_build`, as `either_engine.rs` runs
//! them; the harness below is `auditT41_either.rs`'s.
//!
//! A test named `ir1_<n>_...` shows a fault: it PASSES WHEN THE ATTACK SUCCEEDS, asserting the faulty behaviour as found
//! ("to turn when corrected"). A test named `ir1_c_...` shows doors that held.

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
/// 20 KAS a unit.
const P20: i64 = 2_000_000_000;
/// 8.3 KAS a unit.
const P8_3: i64 = 830_000_000;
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
    b[31] = 0x49;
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
        self.scripts.iter().find(|s| s.s == name).cloned().unwrap_or_else(|| panic!("{name}"))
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
    let mut keys = KeySet::new();
    for k in [&a, &b, &c, &f, &w] {
        keys.add_keypair(*k);
    }
    let cid = Hash::from_bytes([0x53; 32]);
    let market = CMarket::testnet(cid.as_bytes(), [0xc0; 32]);
    let funds = vec![KeyUtxo { amount: 2_000 * KAS as u64, ..fund_at(xk(&f), 1, 6_000) }];
    let (g, lib) = eb::either_lib_genesis(1, 11 * KAS as u64, None, Payer { funds: &funds, change_to: xk(&f), rate: MIN_FEE_RATE }).expect("genesis");
    let gs = g.sign(&keys).expect("genesis signed");
    let scripts = eb::either_lib_scripts(&gs.tx, 6_000);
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
/// The engine refuses it at the copy (input 1) alone, the object at input 0 landed at `landed`: every other input
/// passes, so the refusal is the script's reading of that landing.
fn refused_landed(what: &str, b: &OBuilt, keys: &KeySet, landed: u64) {
    let mut sg = b.sign(keys).unwrap_or_else(|e| panic!("{what}: the builder: {e}"));
    let v = kpf_protocol::verify::verify(&sg.tx, &sg.entries);
    assert!(v.input_ok(1), "{what}: the control (landed in time) is taken");
    sg.entries[0].block_daa_score = landed;
    let v = kpf_protocol::verify::verify(&sg.tx, &sg.entries);
    assert!(!v.input_ok(1), "{what}: ACCEPTED");
    assert!((0..sg.tx.inputs.len()).filter(|i| *i != 1).all(|i| v.input_ok(i)), "{what}: refused by the script alone");
}
fn paid_to(sg: &OSigned, key: &[u8; 32]) -> u64 {
    sg.tx.outputs.iter().filter(|o| o.script_public_key == kpf_protocol::tx::p2pk_spk(key)).map(|o| o.value).sum()
}

// ---------------------------------------------------------------- the steps (auditT41_either.rs's)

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
        tpl: w.tpl().hash(),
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

fn place(w: &W, o: &EitherOrder, n: u32) -> OLive<EitherOrder> {
    let anchor: Anchor = OLive { s: (), value: KAS as u64, id: Some(w.oid), op: op(n), daa: 6_000 };
    let who = w.who_of(&o.owner);
    let f = coin(who, n);
    let b = eb::place_behind(&w.lib, &anchor, &w.script("KpfOrderPlaceBehind"), o, w.payer(who, &f)).expect("a placement");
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

/// The end `kind` on `side` at the price `p` (every leg's) of `t0`, by that end's own key: stated, landed ten DAA after
/// its time, applied. The note written and the end.
#[allow(clippy::too_many_arguments)]
fn end_at(w: &W, pos: &OLive<Either>, kind: i64, side: i64, p: i64, t0: i64, n: u32) -> (OLive<EitherNote>, EitherEnd) {
    let st_key = pos.s.x.key_of(stater_of(kind, side)).unwrap();
    let who = w.who_of(&st_key);
    let f = coin(who, n);
    let (b, st, _, e) = eb::end_behind(&w.lib, pos, &w.script(pos.s.named("KpfBiStateBehind")), kind, side, p, t0, w.payer(who, &f)).expect("a statement");
    let sg = ok("a statement", &b, &w.keys);
    let live = nth(&sg, 0, st, (t0 + 10) as u64);
    let f = coin(&w.f, n + 1);
    let sa = ok("a statement applied", &tb::bilateral_apply(&w.lib, &live, &w.script("KpfStmtApply"), w.payer(&w.f, &f)).expect("applied"), &w.keys);
    (find(w, &sa, &e.note.hash(), e.note, (t0 + 700) as u64), e)
}
fn end(w: &W, pos: &OLive<Either>, kind: i64, side: i64, p: i64, n: u32) -> (OLive<EitherNote>, EitherEnd) {
    end_at(w, pos, kind, side, p, T0, n)
}

/// A note applied to its reserve by the payer of its legs' number: the transaction, what the model says, the reserve.
fn apply_e(w: &W, r: &OLive<Reserve>, note: &OLive<EitherNote>, legs: &[XLeg], n: u32) -> (OSigned, Applied, OLive<Reserve>) {
    let f = coin(&w.f, n);
    let (b, a) = eb::apply_behind(&w.lib, r, note, legs, &w.script(eb::payer_of(legs.len())), w.payer(&w.f, &f)).expect("a note applied");
    let sg = ok("a note applied", &b, &w.keys);
    let after = find(w, &sg, &a.reserve.hash(), a.reserve, 6_000);
    (sg, a, after)
}

/// A claim of a called reserve paid its share (or swept): the transaction, what is written, the reserve after.
fn share(w: &W, r: &OLive<Reserve>, claim: &OLive<EitherNote>, n: u32) -> (OSigned, SharePaid, OLive<Reserve>) {
    let f = coin(&w.f, n);
    let (b, sp) = eb::call_pay_behind(&w.lib, r, claim, &w.script("KpfResCallPayBilateral"), w.payer(&w.f, &f)).expect("a share");
    let sg = ok("a claim paid its share", &b, &w.keys);
    let after = find(w, &sg, &sp.reserve.hash(), sp.reserve, 7_000);
    (sg, sp, after)
}

/// R (A's reserve, 25 KAS) short 10 at 10 behind against B, and short 10 at 10 against C, both long in the position
/// with 20 KAS (`either_watch_cli`'s call). At 13 B closes by its own key; its note asks 30 KAS of R's 25.8 and calls
/// R. The positions (B's, C's), B's claim, R called.
fn called_book(w: &W, k: u32) -> (Vec<OLive<Either>>, OLive<EitherNote>, OLive<Reserve>) {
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
    let (note, _) = end(w, &ps[0], KIND_POSITION_CLOSE, SIDE_A, P13, k + 10);
    let (s1, a1, rl) = apply_e(w, &r.r, &note, &ps[0].s.x.legs, k + 12);
    assert_eq!((a1.paid, rl.s.called, rl.s.owed), (0, CALLED, 30 * KAS), "B's note calls R: nothing paid, the whole 30 KAS a claim");
    let (cb, _) = a1.claim.unwrap();
    let cb = find(w, &s1, &cb.hash(), cb, 6_900);
    (ps, cb, rl)
}

// ---------------------------------------------------------------- IR1-1: the owner's write-off opens the sweep

/// IR1-1 (high). PASSES WHEN THE ATTACK SUCCEEDS (to turn when corrected).
///
/// The sweep of a part below a note's least is held to "nothing is owed to the reserve" (84..93 at nothing or below), so
/// that the share is final when it writes the rest off. But that count is the owner's to write off (`forgo`, its
/// signature alone), and `forgo` reads no call. So the owner of a called reserve that is still owed by another called
/// reserve writes the count off, the claims of its own reserve are swept at what they were paid, the call ends with the
/// last of them, and what the other reserve pays in afterwards is the owner's to withdraw.
///
/// T41-3's chain: X (A's reserve, 10 KAS) short 10 at 10 against Y (W's reserve, 15 KAS), both behind; Y short 10 at 10
/// against C in the position with 30 KAS. At 15: Y's owner closes with X; X's note asks 50 KAS and calls X; Y is owed 50
/// KAS by X's claim. C closes with Y; Y's note asks 50 KAS and calls Y; C has a claim of 50 KAS on Y. Both rows empty.
/// Honest order (the model): X's share comes into Y first, and C is paid 27.4 KAS. The attack (the engine): C is paid its
/// share of what Y holds now (16.6 KAS); the sweep is refused while Y is owed; W writes the count off under the call; the
/// sweep then ends C's claim at 16.6 KAS and the call with it; X's share (10.8 KAS) comes into Y, not called, and W
/// withdraws it.
#[test]
fn ir1_1_the_owners_write_off_opens_the_sweep_and_takes_what_comes_later() {
    let w = world();
    let n = 10 * SC;
    let ox = open(&w, &w.a, 10 * KAS, 7_100);
    let oy = open(&w, &w.w, 15 * KAS, 7_101);
    let long = place(&w, &order(&w, &w.w, Some(&oy), 1, n, P10, 0), 7_102);
    let short = place(&w, &order(&w, &w.a, Some(&ox), 2, n, P10, 0), 7_103);
    let e1 = enter(&w, &long, &short, Some(&oy), Some(&ox), n, P10, 7_104);
    let oy = Opened { r: e1.ra.clone().unwrap(), seed: oy.seed };
    let x = e1.rb.clone().unwrap();
    let long = place(&w, &order(&w, &w.c, None, 1, n, P10, 30 * KAS), 7_105);
    let short = place(&w, &order(&w, &w.w, Some(&oy), 2, n, P10, 0), 7_106);
    let e2 = enter(&w, &long, &short, None, Some(&oy), n, P10, 7_107);
    let y = e2.rb.clone().unwrap();
    // At 15: Y's owner closes with X; X's note calls X; Y's long leg leaves with 50 KAS owed to it.
    let (note, _) = end(&w, &e1.pos, KIND_POSITION_CLOSE, SIDE_A, P15, 7_110);
    let legs1 = e1.pos.s.x.legs.clone();
    let (s1, a1, xc) = apply_e(&w, &x, &note, &legs1, 7_112);
    assert_eq!((a1.paid, xc.s.called), (0, CALLED));
    let (claim_x, _) = a1.claim.unwrap();
    let claim_x = find(&w, &s1, &claim_x.hash(), claim_x, 6_900);
    assert_eq!((claim_x.s.payee, claim_x.s.asked), (y.s.sid, 50 * KAS), "X owes Y's reserve 50 KAS");
    let (pn, _) = a1.payee_note.unwrap();
    let pn = find(&w, &s1, &pn.hash(), pn, 6_900);
    let (_, _, y) = apply_e(&w, &y, &pn, &legs1, 7_113);
    assert_eq!(owed_to(&y.s), 50 * KAS);
    // C closes with Y at 15: Y's note asks 50 KAS of what Y holds free, and calls Y.
    let (note2, _) = end(&w, &e2.pos, KIND_POSITION_CLOSE, SIDE_A, P15, 7_114);
    let legs2 = e2.pos.s.x.legs.clone();
    let (s3, a3, yc) = apply_e(&w, &y, &note2, &legs2, 7_116);
    assert_eq!((a3.paid, yc.s.called), (0, CALLED));
    let (claim_z, _) = a3.claim.unwrap();
    let claim_z = find(&w, &s3, &claim_z.hash(), claim_z, 6_900);
    assert!(xc.s.rows.iter().all(|r| r.gross == 0) && yc.s.rows.iter().all(|r| r.gross == 0), "both rows empty: shares are paid");

    // The honest order, in the model: X's share into Y, C's share, then X's sweep and C's: the call ends, Y emptied.
    let spx = share_paid(&xc.s, &claim_x.s, claim_x.value as i64).unwrap();
    let (coins, cv) = spx.coins.unwrap();
    let y1 = apply(&yc.s, &coins, &[], cv).unwrap().reserve;
    let spz = share_paid(&y1, &claim_z.s, claim_z.value as i64).unwrap();
    let x_sweep = share_paid(&spx.reserve, &spx.again.unwrap(), NOTE_MIN).unwrap();
    let (coins2, cv2) = x_sweep.coins.unwrap();
    let y2 = apply(&spz.reserve, &coins2, &[], cv2).unwrap().reserve;
    let z_sweep = share_paid(&y2, &spz.again.unwrap(), NOTE_MIN).unwrap();
    let c_honest = spz.paid + z_sweep.paid;
    assert_eq!(z_sweep.reserve.called, 0, "the honest order: the call ends with C's sweep");
    assert!(z_sweep.reserve.held < 1_000, "the honest order: Y emptied to its claim but rounding");

    // The attack, at the engine. 1. C's own loop pays C its share of what Y holds now.
    let (sg1, sp1, y1) = share(&w, &yc, &claim_z, 7_120);
    let again = sp1.again.expect("C's claim, part paid");
    let s_again = find(&w, &sg1, &again.hash(), again, 7_000);
    // 2. The sweep is refused while Y is owed by X (the model and the script).
    assert!(share_paid(&y1.s, &again, NOTE_MIN).is_err(), "the model: Y is still owed, a part below a least waits");
    let mut forged = share_paid(&Reserve { cooldown: 0, ..y1.s }, &again, NOTE_MIN).unwrap();
    forged.reserve.cooldown = y1.s.cooldown;
    let f = coin(&w.f, 7_122);
    refused("the sweep of C's claim while Y is still owed", &eb::call_pay_behind_as(&w.lib, &y1, &s_again, &w.script("KpfResCallPayBilateral"), &forged, w.payer(&w.f, &f)).unwrap(), &w.keys, 1);
    // 3. Y's owner writes off what X owes Y, under the call: `forgo` reads no call.
    let fw = coin(&w.w, 7_123);
    let (bf, yf) = eb::forgo_behind(&w.lib, &y1, &w.script("KpfResWithdrawBilateral"), w.payer(&w.w, &fw)).unwrap();
    let sf = ok("W writes off what X owes its called reserve", &bf, &w.keys);
    let y2 = find(&w, &sf, &yf.hash(), yf, 7_000);
    assert_eq!((y2.s.called, owed_to(&y2.s)), (CALLED, 0), "still called; nothing owed to it, by the count");
    // 4. The sweep is now taken (anyone's; C's own loop sends it): C's claim ends at what it was paid, the call with it.
    let (_, sp2, y3) = share(&w, &y2, &s_again, 7_124);
    assert!(sp2.again.is_none() && sp2.paid == 0, "swept at nothing more");
    assert_eq!((y3.s.called, y3.s.owed, y3.s.claims.paid1, y3.s.claims.paid2), (0, 0, 0, 0), "the call ended with C's sweep");
    // 5. X's share comes into Y, not called any more.
    let (s4, spx_e, _) = share(&w, &xc, &claim_x, 7_125);
    let (coins, _) = spx_e.coins.unwrap();
    let coins = find(&w, &s4, &coins.hash(), coins, 7_000);
    let (_, _, y4) = apply_e(&w, &y3, &coins, &[], 7_126);
    assert_eq!(y4.s.held, spx_e.paid, "what X paid towards Y's claims is in Y, which owes nothing");
    // 6. W withdraws it.
    let fw = coin(&w.w, 7_127);
    let (bw, _) = eb::withdraw_behind(&w.lib, &y4, &w.script("KpfResWithdrawBilateral"), y4.s.held, w.payer(&w.w, &fw)).unwrap();
    let sw = ok("W withdraws what X paid in", &bw, &w.keys);
    assert!(paid_to(&sw, &xk(&w.w)) as i64 >= spx_e.paid);
    let c_attacked = sp1.paid + sp2.paid;
    println!("IR1-1 (sompi): C paid {c_honest} in the honest order, {c_attacked} after W's write-off; W withdrew {} that X paid in", spx_e.paid);
    assert_eq!(c_honest, 2_740_000_000, "the honest order: C has 27.4 KAS of its 50");
    assert_eq!(c_attacked, 1_660_000_000, "after the write-off: C has 16.6 KAS");
    assert_eq!(c_honest - c_attacked, spx_e.paid, "W took exactly what C lost: X's 10.8 KAS");
}

// ---------------------------------------------------------------- IR1-2: a close held off for free

/// IR1-2 (medium). PASSES WHEN THE ATTACK SUCCEEDS (to turn when corrected).
///
/// R is called (`called_book`); C's position is open. F (a claimant's loop's funder) states anyone's close of C's
/// position at the market, 13, as built. C disputes its end. The built answer would convict C (RIGHT, C's bond lost),
/// but nobody sends it: a loop answers point 0 only of a statement its watched keys stated, and the stater of anyone's
/// close is the loop's funder, never a watched key of a delegate (`--watch-for`). Unanswered, the point lapses: a close
/// (kind 4) gives BOTH bonds back, so the dispute cost C nothing; and the position written again holds the side
/// behind's time 2 x (max delay + 2 dispute periods) + 1 = 2,601 DAA past the close's time, so nobody (anyone, or R's
/// owner) closes that side again before it. C keeps the position open at no cost and closes its own side when it likes:
/// at 20, its claim is 100 KAS and B is paid 6.14 KAS of its 30 in place of 13.3.
#[test]
fn ir1_2_a_close_of_a_called_reserves_position_is_held_off_for_free() {
    let w = world();
    let (ps, cb, rl) = called_book(&w, 7_200);
    let pos = &ps[1];
    let ff = coin(&w.f, 7_220);
    let (b, st, tk, en) = eb::close_by_anyone(&w.lib, pos, &rl, &w.script("KpfBiStateBehind"), SIDE_B, &[P13], T0, xk(&w.f), w.payer(&w.f, &ff)).expect("anyone's close");
    let sg = ok("anyone's close of C's position at the market", &b, &w.keys);
    let rl = find(&w, &sg, &rl.s.hash(), rl.s, rl.daa);
    let live = nth(&sg, 0, st, LANDED);
    let on = pos.s.bound(KIND_POSITION_CLOSE, SIDE_B, T0);
    assert!(on.end_right(KIND_POSITION_CLOSE, &tk, &st.stater_key, &st.outs, st.held), "the close is the rule's at its price");
    // C disputes its end.
    let fc = coin(&w.c, 7_221);
    let (bp, q) = tb::bilateral_point(&w.lib, &live, &w.script("KpfStmtDisputePoint"), xk(&w.c), 0, w.payer(&w.c, &fc)).unwrap();
    let q = nth(&ok("C disputes the end of anyone's close", &bp, &w.keys), 0, q, DISPUTED);
    // The answer that would convict C is there to send ...
    let fx = coin(&w.f, 7_222);
    let (ba, right) = eb::answer_close_behind(&w.lib, &q, &on, &tk, &w.script("KpfBiAnswerCloseBehind"), xk(&w.f), w.payer(&w.f, &fx), None).unwrap();
    assert!(right);
    ok("the answer RIGHT (not sent)", &ba, &w.keys);
    // ... nobody sends it; past the period the point lapses: both bonds back.
    let fl = coin(&w.f, 7_223);
    let sl = ok("unanswered, the point lapses", &thb::point_lapse(&w.lib, &q, &w.script("KpfStmtDisputePoint"), w.payer(&w.f, &fl)).unwrap(), &w.keys);
    assert!(paid_to(&sl, &xk(&w.c)) as i64 >= st.bond, "C, the disputer, has its whole bond back: its dispute cost it nothing");
    assert!(paid_to(&sl, &xk(&w.f)) as i64 >= st.bond, "the stater has its bond back");
    assert!(writes(&w, &sl, &on.hash()), "the position again, as the close bound it");
    let back = find(&w, &sl, &on.hash(), on.clone(), 7_300);
    // The side behind's time written 2,601 DAA past the close's: no close of it before then, by anyone.
    let next = T0 + 2 * (pos.s.x.t.late_daa + 2 * pos.s.x.dispute_period) + 1;
    assert_eq!((next, back.s.x.time_of(SIDE_B)), (9_101, Some(9_101)));
    assert_eq!(back.s.x.time_of(SIDE_A), pos.s.x.time_of(SIDE_A), "C's own side's time untouched: C closes when it likes");
    assert!(back.s.closed_by_anyone(SIDE_B, &[P13], 9_100, back.value as i64, xk(&w.f), &rl.s).is_err(), "the model: before the side's time");
    let (st0, tk0, e0) = pos.s.closed_by_anyone(SIDE_B, &[P13], 9_100, pos.value as i64, xk(&w.f), &rl.s).unwrap();
    let st9 = Statement { position: back.s.bound(KIND_POSITION_CLOSE, SIDE_B, 9_100).hash(), ..st0 };
    let f9 = coin(&w.f, 7_224);
    refused("anyone's close of the side behind before its time", &eb::state_behind_shown(&w.lib, &back, &w.script("KpfBiStateBehind"), &st9, &tk0.said(), e0.note.side, e0.note.asked, Some(&rl), w.payer(&w.f, &f9)).unwrap(), &w.keys, 1);
    let f9 = coin(&w.f, 7_225);
    let (b9, _, _, _) = eb::close_by_anyone(&w.lib, &back, &rl, &w.script("KpfBiStateBehind"), SIDE_B, &[P13], 9_200, xk(&w.f), w.payer(&w.f, &f9)).expect("at the next grid time after it");
    ok("anyone's close at 9,200 (C may dispute it again, for free)", &b9, &w.keys);
    // What C's free option is worth to C, and costs B. Had the close stood at 13: C's claim 30 KAS, B paid 13.3 KAS.
    let legs = pos.s.x.legs.clone();
    let at13 = apply(&rl.s, &en.note, &legs, en.note_value).unwrap();
    let c13 = at13.claim.unwrap().0;
    let b13 = share_paid(&at13.reserve, &cb.s, cb.value as i64).unwrap().paid;
    assert_eq!((c13.asked, b13), (30 * KAS, 1_330_000_000));
    // (IR1-4's numbers, the model: C's own close at 100 a unit that nobody disputes asks 900 KAS, and B is paid 0.86 KAS.)
    let (_, _, e100) = pos.s.ends_by(KIND_POSITION_CLOSE, SIDE_A, &[10 * P10], T0, pos.value as i64).unwrap();
    let at100 = apply(&rl.s, &e100.note, &legs, e100.note_value).unwrap();
    assert_eq!(at100.claim.unwrap().0.asked, 900 * KAS);
    let b100 = share_paid(&at100.reserve, &cb.s, cb.value as i64).unwrap().paid;
    assert_eq!(b100, 85_806_451, "B's share where C's lie stands");
    // C closes its own side at 20, later: its claim is 100 KAS, B's share 6.14 KAS.
    let (note20, _) = end_at(&w, &back, KIND_POSITION_CLOSE, SIDE_A, P20, 9_200, 7_226);
    let (s20, a20, r20) = apply_e(&w, &rl, &note20, &legs, 7_228);
    assert!(r20.s.rows.iter().all(|r| r.gross == 0));
    let (cc, _) = a20.claim.unwrap();
    let cc = find(&w, &s20, &cc.hash(), cc, 9_900);
    assert_eq!(cc.s.asked, 100 * KAS);
    let (_, spb, r20) = share(&w, &r20, &cb, 7_229);
    let (_, spc, _) = share(&w, &r20, &cc, 7_230);
    println!("IR1-2 (sompi): B paid {} with C's close at 13, {} with C's own at 20; C paid {}; a lapse writes the side behind's time {} DAA ahead", b13, spb.paid, spc.paid, next - T0);
    assert_eq!(spb.paid, 613_846_153, "B's share once C chose its own time");
    assert!(spc.paid > 2_000_000_000, "C's share, from 13.3 KAS to 20.46");
}

// ---------------------------------------------------------------- IR1-3: a late close by anyone

/// IR1-3 (medium). PASSES WHEN THE ATTACK SUCCEEDS (to turn when corrected).
///
/// `KpfBiStateBehind` reads no landing, and anyone may now state a close of a side behind a called reserve. G (a
/// stranger: W's key) states anyone's close of C's position at a time three max delays before it lands. It is taken.
/// Landed late, it is disputed by nobody (`KpfStmtDisputePoint` asks the landing within the max delay) and applied by
/// nobody (`KpfStmtApply` the same): only `KpfStmtVoid` ends it, and neither the loop nor the command line of this form
/// sends one (`statement void` of this form is "not built"). R's rows cannot empty while it stands, so no claim of R
/// is paid. G's cost is its bond, 1 KAS here (twice the counter margin asked of the side at the bond rate), lost
/// only if someone ends it by hand.
#[test]
fn ir1_3_a_late_close_by_anyone_freezes_a_called_reserves_position() {
    let w = world();
    let (ps, cb, rl) = called_book(&w, 7_300);
    let pos = &ps[1];
    let fg = coin(&w.w, 7_320);
    let (b, st, _, _) = eb::close_by_anyone(&w.lib, pos, &rl, &w.script("KpfBiStateBehind"), SIDE_B, &[P13], T0, xk(&w.w), w.payer(&w.w, &fg)).expect("anyone's close");
    let sg = ok("G's close, of a time three max delays before it lands: the script reads no landing", &b, &w.keys);
    let rl = find(&w, &sg, &rl.s.hash(), rl.s, rl.daa);
    assert_eq!((st.bond, st.bond), (pos.s.x.bond_of(SIDE_B), KAS), "the bond of anyone's close of this position: the side behind's, 1 KAS");
    let landed = (T0 + 3 * pos.s.x.t.late_daa) as u64;
    assert!(!st.in_time(landed));
    // Disputed by nobody, applied by nobody: each refused by its script for the landing alone (the control in time is
    // taken).
    let in_time = nth(&sg, 0, st, LANDED);
    let fd = coin(&w.c, 7_321);
    let (bd, _) = tb::bilateral_point(&w.lib, &in_time, &w.script("KpfStmtDisputePoint"), xk(&w.c), 0, w.payer(&w.c, &fd)).unwrap();
    refused_landed("a dispute of the late close", &bd, &w.keys, landed);
    let fa = coin(&w.f, 7_322);
    let ba = tb::bilateral_apply(&w.lib, &in_time, &w.script("KpfStmtApply"), w.payer(&w.f, &fa)).unwrap();
    refused_landed("the late close applied", &ba, &w.keys, landed);
    let late = nth(&sg, 0, st, landed);
    assert!(tb::bilateral_point(&w.lib, &late, &w.script("KpfStmtDisputePoint"), xk(&w.c), 0, w.payer(&w.c, &fd)).is_err(), "the builders refuse both too");
    assert!(tb::bilateral_apply(&w.lib, &late, &w.script("KpfStmtApply"), w.payer(&w.f, &fa)).is_err());
    // R's rows stand while it does: B's claim is not paid.
    assert!(rl.s.rows.iter().any(|r| r.gross != 0), "C's leg is still in R's row");
    assert!(share_paid(&rl.s, &cb.s, cb.value as i64).is_err(), "no share while a row has a unit");
    // Only KpfStmtVoid ends it, sent by hand (the scripts serve it; no tool of this form does): G's bond lost, the
    // position again with the side behind's time written.
    let on = pos.s.bound(KIND_POSITION_CLOSE, SIDE_B, T0);
    let shown = [&[0x20u8][..], &on.fixed()[..], &on.moving()[..]].concat();
    let fv = coin(&w.f, 7_323);
    let sv = ok("the void, by hand", &thb::stated_void_shown(&w.lib, &late, &shown, &w.script("KpfStmtVoid"), xk(&w.f), w.payer(&w.f, &fv)).unwrap(), &w.keys);
    assert!(writes(&w, &sv, &on.hash()), "the position again");
    assert_eq!(paid_to(&sv, &xk(&w.w)), 0, "G's bond of 1 KAS lost, half to whoever ended it");
}

// ---------------------------------------------------------------- IR1-5: two called reserves that owe each other

/// IR1-5 (low). PASSES WHEN THE FAULT IS THERE (to turn when corrected).
///
/// Two called reserves that owe each other (two positions of both sides behind between them, each lost by one), each
/// with other claimants: what moves between them is shared out, so each claim to the other reaches a part below a note's
/// least while each is still owed by the other. Such a claim is then paid by no path: unsigned, a part below a least that
/// does not make it whole is the sweep, which asks that nothing be owed to the paying reserve; signed, a claim to a
/// reserve is not ended by a key. Neither call can end. The state at the engine: R1 (A's) owes R2 a claim of 50 KAS, paid
/// 10 KAS, holds 0.1 KAS and is owed 40 KAS by R2; the claim's part is 0.1 KAS. Only R1's owner's write-off (IR1-1's
/// door) lets it end.
#[test]
fn ir1_5_two_called_reserves_that_owe_each_other_stay_called() {
    let w = world();
    let o1 = open(&w, &w.a, 10 * KAS, 7_400);
    let o2 = open(&w, &w.w, 10 * KAS, 7_401);
    let r1 = Reserve { called: CALLED, owed: 50 * KAS, basis: 40 * KAS, held: 10_000_000, cooldown: 40 * KAS, claims: kpf_protocol::reserve::Claims { paid1: 10 * KAS, ..o1.r.s.claims }, ..o1.r.s };
    let rl = OLive { s: r1, value: (10_000_000 + KAS) as u64, op: op(7_402), ..o1.r.clone() };
    let c1 = claim_of(r1.sid, 10 * KAS, o2.r.s.sid, xk(&w.w), 50 * KAS);
    let cl = OLive { s: c1, value: NOTE_MIN as u64, id: o1.r.id, op: op(7_403), daa: 6_900 };
    assert!(share_paid(&r1, &c1, NOTE_MIN).is_err(), "unsigned: its part below a least waits while R1 is owed");
    assert!(share_ended(&r1, &c1, NOTE_MIN).is_err(), "signed: a claim to a reserve is not ended by a key");
    // At the script: the sweep and the key's end, each refused.
    let mut sweep = share_paid(&Reserve { cooldown: 0, ..r1 }, &c1, NOTE_MIN).unwrap();
    sweep.reserve.cooldown = r1.cooldown;
    assert_eq!(sweep.paid, 10_000_000, "a part of 0.1 KAS");
    let f = coin(&w.f, 7_404);
    refused("the sweep of a claim to R2 while R1 is owed", &eb::call_pay_behind_as(&w.lib, &rl, &cl, &w.script("KpfResCallPayBilateral"), &sweep, w.payer(&w.f, &f)).unwrap(), &w.keys, 1);
    let by_key = SharePaid { by_key: true, ..sweep.clone() };
    let f = coin(&w.w, 7_405);
    refused("the claim to R2 ended by its key", &eb::call_pay_behind_as(&w.lib, &rl, &cl, &w.script("KpfResCallPayBilateral"), &by_key, w.payer(&w.w, &f)).unwrap(), &w.keys, 1);
    // The way out is the owner's write-off, the door of IR1-1.
    let fa = coin(&w.a, 7_406);
    let (bf, rf) = eb::forgo_behind(&w.lib, &rl, &w.script("KpfResWithdrawBilateral"), w.payer(&w.a, &fa)).unwrap();
    let sf = ok("R1's owner writes off what R2 owes it", &bf, &w.keys);
    let rl = find(&w, &sf, &rf.hash(), rf, 7_000);
    let (_, sp, after) = share(&w, &rl, &cl, 7_407);
    assert_eq!((sp.paid, after.s.called), (10_000_000, 0), "swept at 0.1 KAS, and R1's call ends (its one claim)");
}

// ---------------------------------------------------------------- checked: doors that held

/// Checked, no finding. On a called reserve's position, a stranger states no liquidation of the side in the position
/// and no close of it (the stranger's branch asks kind 4 of a side behind); and a called reserve of which a share was
/// paid is not brought back (both counts must be nothing), whatever is added to it.
#[test]
fn ir1_c_doors_that_held() {
    let w = world();
    let (ps, cb, rl) = called_book(&w, 7_500);
    let pos = &ps[1];
    // A liquidation of C (side A, in the position) at 8.3, the rule's for R's owner, stated by F with R shown.
    let (st3, tk3, e3) = pos.s.ends_by(KIND_POSITION_LIQUIDATE, SIDE_A, &[P8_3], T0, pos.value as i64).expect("the rule's liquidation, by R's owner");
    let st3f = Statement { stater_key: xk(&w.f), ..st3 };
    for (what, shown) in [("a stranger's liquidation, R shown", Some(&rl)), ("a stranger's liquidation, nothing shown", None)] {
        let f = coin(&w.f, 7_520);
        refused(what, &eb::state_behind_shown(&w.lib, pos, &w.script("KpfBiStateBehind"), &st3f, &tk3.said(), e3.note.side, e3.note.asked, shown, w.payer(&w.f, &f)).unwrap(), &w.keys, 1);
    }
    // A close of C's own side (in the position) stated by F with R shown.
    let (st4, tk4, e4) = pos.s.ends_by(KIND_POSITION_CLOSE, SIDE_A, &[P13], T0, pos.value as i64).unwrap();
    let st4f = Statement { stater_key: xk(&w.f), ..st4 };
    assert!(pos.s.closed_by_anyone(SIDE_A, &[P13], T0, pos.value as i64, xk(&w.f), &rl.s).is_err(), "the model refuses a stranger's close of a side in the position");
    let f = coin(&w.f, 7_521);
    refused("a stranger's close of the side in the position", &eb::state_behind_shown(&w.lib, pos, &w.script("KpfBiStateBehind"), &st4f, &tk4.said(), e4.note.side, e4.note.asked, Some(&rl), w.payer(&w.f, &f)).unwrap(), &w.keys, 1);
    // R's rows emptied by anyone's close; B's claim paid its share; R not brought back after it, even made whole.
    let ff = coin(&w.f, 7_522);
    let (b, st, _, en) = eb::close_by_anyone(&w.lib, pos, &rl, &w.script("KpfBiStateBehind"), SIDE_B, &[P13], T0, xk(&w.f), w.payer(&w.f, &ff)).unwrap();
    let sg = ok("anyone's close", &b, &w.keys);
    let rl = find(&w, &sg, &rl.s.hash(), rl.s, rl.daa);
    let fa = coin(&w.f, 7_523);
    let sa = ok("applied", &tb::bilateral_apply(&w.lib, &nth(&sg, 0, st, LANDED), &w.script("KpfStmtApply"), w.payer(&w.f, &fa)).unwrap(), &w.keys);
    let note = find(&w, &sa, &en.note.hash(), en.note, 6_700);
    let (_, _, rl) = apply_e(&w, &rl, &note, &pos.s.x.legs, 7_524);
    let (_, _, rl) = share(&w, &rl, &cb, 7_525);
    let fd = coin(&w.a, 7_526);
    let (bd, added) = thb::reserve_deposit(&w.lib, &rl, &w.script("KpfBackedDeposit"), 100 * KAS, w.payer(&w.a, &fd)).unwrap();
    let sd = ok("R's owner adds 100 KAS", &bd, &w.keys);
    let rl = find(&w, &sd, &added.hash(), added, 7_100);
    assert!(rl.s.held >= rl.s.owed && rl.s.claims.paid1 > 0);
    assert!(brought_back(&rl.s).is_err(), "the model: a share was paid");
    let f = coin(&w.f, 7_527);
    refused("a called reserve brought back after a share", &eb::back_behind_as(&w.lib, &rl, &w.script("KpfResWithdrawBilateral"), &Reserve { called: 0, ..rl.s }, w.payer(&w.f, &f)).unwrap(), &w.keys, 1);
}
