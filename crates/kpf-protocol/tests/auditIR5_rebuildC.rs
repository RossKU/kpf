//! Review IR5 of rebuild C (docs/audit/REVIEW-IR5-rebuild-C-and-tool.md) at the engine. The scripts run in the
//! rusty-kaspa engine by the builders of `either_build`, `bilateral_build` and `thin_build`, as `auditIR4_rebuildB.rs`
//! runs them (its harness, copied).
//!
//! Each finding is shown closed where it was corrected (docs/DESIGN-IR-CORRECTIONS.md, "As built, the corrections of
//! review IR5"): a test named `ir5_<n>_..._refused` builds the review's attack and the engine (or the model) refuses it;
//! one named `..._told` shows a limit left and told; a test named `checked_...` shows an honest path.
//!
//! - IR5-2: every claim takes one share, whatever the note's legs and market: a note of several legs (two positions
//!   merged by anyone) and a note whose move, taken by another market's row on its side, asks more than the reserve
//!   holds free, call it.
//! - IR5-3: a side's own statement whose note asks the other side's reserve more than the position's bond counts shows
//!   that reserve: no stater chooses its bond. What comes into the reserve before the note is applied is told.
//! - Checked: a row's entries leave with its legs over a merge, a net and a close (no drift); a reserve that can pay
//!   pays a note of two legs whole; a reserve hedged across markets pays whole.
#![allow(dead_code)]

use kaspa_consensus_core::tx::{TransactionId, TransactionOutpoint};
use kaspa_consensus_core::Hash;
use kpf_protocol::bilateral::*;
use kpf_protocol::bilateral_build::{self as tb};
use kpf_protocol::cmarket::CMarket;
use kpf_protocol::committee::{EpochTable, Member, EMPTY_TABLE};
use kpf_protocol::committee::CommitteeParams;
use kpf_protocol::cross::{XLeg, XTerms, SIDE_A, SIDE_B};
use kpf_protocol::either::*;
use kpf_protocol::either_build::{self as eb, Behind};
use kpf_protocol::oracle_build::{OBuilt, OLive, OSigned};
use kpf_protocol::reserve::Reserve;
use kpf_protocol::thin_build::{self as thb, hash_spk, Anchor, LibScript, Payer};
use kpf_protocol::tx::{p2pk_spk, KeySet, KeyUtxo, MIN_FEE_RATE};
use secp256k1::{Keypair, Secp256k1, SecretKey};

mod stack;

const KAS: i64 = 100_000_000;
/// The least a ledger note holds (the applier's).
const NOTE_LEAST: i64 = 20_000_000;
const SC: i64 = 100_000_000;
/// 10 KAS a unit: every entry.
const P10: i64 = 1_000_000_000;
/// 11.5 KAS a unit (15 % above 10).
const P11_5: i64 = 1_150_000_000;
/// 13 KAS a unit.
const P13: i64 = 1_300_000_000;
/// 20 KAS a unit.
const P20: i64 = 2_000_000_000;
const T0: i64 = 6_500;
const CID: [u8; 32] = [0x53; 32];

fn kp(seed: u8) -> Keypair {
    Keypair::from_secret_key(&Secp256k1::new(), &SecretKey::from_slice(&[seed; 32]).expect("a secret key"))
}
fn xk(k: &Keypair) -> [u8; 32] {
    k.x_only_public_key().0.serialize()
}
fn op(n: u32) -> TransactionOutpoint {
    let mut b = [0u8; 32];
    b[..4].copy_from_slice(&n.to_le_bytes());
    b[31] = 0x5d;
    TransactionOutpoint { transaction_id: TransactionId::from_bytes(b), index: 0 }
}
fn fund_at(key: [u8; 32], n: u32, daa: u64) -> KeyUtxo {
    KeyUtxo { outpoint: op(10_000 + n), amount: 1_000 * KAS as u64, daa, key }
}
fn coin(who: &Keypair, n: u32) -> Vec<KeyUtxo> {
    vec![fund_at(xk(who), n, 6_000)]
}
fn coin_of(who: &Keypair, n: u32, amount: i64) -> Vec<KeyUtxo> {
    vec![KeyUtxo { amount: amount as u64, ..fund_at(xk(who), n, 6_000) }]
}
fn terms() -> XTerms {
    XTerms { term: 6_048_000, mmr_bps: 500, g_bps: 50, liq_fee_bps: 50, keeper_fee_min: 10_000_000, carrier: 20_000_000, idle_daa: 864_000, grace_daa: 100, late_daa: 100, quiet_daa: 20 }
}

struct W {
    a: Keypair,
    b: Keypair,
    c: Keypair,
    f: Keypair,
    /// Ten more participants, the counterparties of a reserve.
    cp: Vec<Keypair>,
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
        [&self.a, &self.b, &self.c, &self.f].into_iter().chain(self.cp.iter()).find(|k| xk(k) == *key).expect("a key of the world")
    }
}

fn world() -> W {
    let (a, b, c, f) = (kp(1), kp(2), kp(3), kp(9));
    let cp: Vec<Keypair> = (41..51u8).map(kp).collect();
    let mut keys = KeySet::new();
    for k in [&a, &b, &c, &f].into_iter().chain(cp.iter()) {
        keys.add_keypair(*k);
    }
    let cid = Hash::from_bytes(CID);
    let market = CMarket::testnet(cid.as_bytes(), [0xc0; 32]);
    let rp = CommitteeParams::testnet();
    let mut table = EMPTY_TABLE;
    for (i, wt) in [30i64, 22, 15].iter().enumerate() {
        table[i] = Member { key: xk(&kp(101 + i as u8)), weight: wt * KAS };
    }
    let _table = EpochTable { members: table, total: 67 * KAS, from: 6_000, until: 9_000, quorum_bps: rp.quorum_bps, spread_bps: rp.spread_bps, pay: [0; 32] };
    let funds = vec![KeyUtxo { amount: 2_000 * KAS as u64, ..fund_at(xk(&f), 1, 6_000) }];
    let (g, lib) = eb::either_lib_genesis(1, 13 * KAS as u64, None, Payer { funds: &funds, change_to: xk(&f), rate: MIN_FEE_RATE }).expect("genesis");
    let gs = g.sign(&keys).expect("genesis signed");
    let scripts = eb::either_lib_scripts(&gs.tx, 6_000);
    W { a, b, c, f, cp, keys, lib, scripts, oid: Hash::from_bytes([0x5e; 32]), market }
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
    println!("{what}: refused at input {i}");
}
/// What the transaction pays to `key`.
fn paid_to(sg: &OSigned, key: &[u8; 32]) -> i64 {
    sg.tx.outputs.iter().filter(|o| o.script_public_key == p2pk_spk(key)).map(|o| o.value as i64).sum()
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

/// An order of side `way` (1 long, 2 short) of the book `tpl` that takes a side behind: behind `r` where given, else in
/// the position with `margin`.
#[allow(clippy::too_many_arguments)]
fn order(tpl: &BilateralTerms, owner: &Keypair, r: Option<&Opened>, way: i64, units: i64, limit: i64, margin: i64) -> EitherOrder {
    EitherOrder {
        tpl: known(tpl.bytes()),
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

/// A match of the book `tpl`, each side behind taken into the row given of its reserve.
#[allow(clippy::too_many_arguments)]
fn enter_at(w: &W, tpl: &BilateralTerms, long: &OLive<EitherOrder>, short: &OLive<EitherOrder>, a: Option<(&Opened, usize)>, b: Option<(&Opened, usize)>, n: i64, x: i64, k: u32) -> Entered {
    let (t1, t2) = w.takes();
    let ba = a.map(|(o, row)| Behind { reserve: &o.r, seed: o.seed, row, take: &t1 });
    let bb = b.map(|(o, row)| Behind { reserve: &o.r, seed: o.seed, row, take: if a.is_some() { &t2 } else { &t1 } });
    let f = coin(&w.f, k);
    let (bt, mb) = eb::match_behind(&w.lib, tpl, long, short, ba.as_ref(), bb.as_ref(), &w.script("KpfOrderMatchBehind"), n, x, w.payer(&w.f, &f)).expect("a match");
    let sg = ok("a match", &bt, &w.keys);
    let pos = find(w, &sg, &mb.m.position.hash(), mb.m.position.clone(), 6_000);
    let ra = mb.a.map(|r| find(w, &sg, &r.hash(), r, 6_000));
    let rb = mb.b.map(|r| find(w, &sg, &r.hash(), r, 6_000));
    Entered { pos, ra, rb }
}

/// The end `kind` on `side` at the prices `a` of `t0`, by that end's own key: the transaction, the statement as it landed
/// (ten DAA after its time), its trace, its end. No reserve is shown.
#[allow(clippy::too_many_arguments)]
fn stated_at(w: &W, pos: &OLive<Either>, kind: i64, side: i64, a: &[i64], t0: i64, n: u32) -> (OSigned, OLive<Statement>, PosWithdraw, EitherEnd) {
    let key = pos.s.x.key_of(stater_of(kind, side)).unwrap();
    let who = w.who_of(&key);
    let f = coin(who, n);
    let (b, st, tk, e) = eb::end_behind_at(&w.lib, pos, &w.script(pos.s.named("KpfBiStateBehind")), kind, side, a, t0, w.payer(who, &f)).expect("a statement");
    let sg = ok("a statement", &b, &w.keys);
    let live = nth(&sg, 0, st, (t0 + 10) as u64);
    (sg, live, tk, e)
}

/// A side's own end showing `r`, the reserve its note asks (review IR5-3): the transaction, the statement as it landed
/// (ten DAA after its time), its end, and `r` written again as it was.
#[allow(clippy::too_many_arguments)]
fn stated_shown(w: &W, pos: &OLive<Either>, r: &OLive<Reserve>, kind: i64, side: i64, a: &[i64], t0: i64, n: u32) -> (OSigned, OLive<Statement>, EitherEnd, OLive<Reserve>) {
    let key = pos.s.x.key_of(stater_of(kind, side)).unwrap();
    let who = w.who_of(&key);
    let f = coin(who, n);
    let (b, st, _, e) = eb::end_behind_shown(&w.lib, pos, r, &w.script(pos.s.named("KpfBiStateBehind")), kind, side, a, t0, w.payer(who, &f)).expect("a statement showing its note's reserve");
    let sg = ok("a statement showing its note's reserve", &b, &w.keys);
    let live = nth(&sg, 0, st, (t0 + 10) as u64);
    let again = find(w, &sg, &r.s.hash(), r.s, r.daa);
    (sg, live, e, again)
}

/// A statement that stood, applied (`KpfStmtApply`, sent by F): the transaction and its note.
fn applied(w: &W, live: &OLive<Statement>, e: &EitherEnd, n: u32) -> (OSigned, OLive<EitherNote>) {
    let f = coin(&w.f, n);
    let sa = ok("a statement applied", &tb::bilateral_apply(&w.lib, live, &w.script("KpfStmtApply"), w.payer(&w.f, &f)).expect("applied"), &w.keys);
    let note = find(w, &sa, &e.note.hash(), e.note, (live.s.t0 + 700) as u64);
    (sa, note)
}

/// A note applied to its reserve by the payer of its legs' number (sent by F): the transaction, what the model says,
/// the reserve after.
fn apply_e(w: &W, r: &OLive<Reserve>, note: &OLive<EitherNote>, legs: &[XLeg], n: u32) -> (OSigned, Applied, OLive<Reserve>) {
    let f = coin(&w.f, n);
    let (b, a) = eb::apply_behind(&w.lib, r, note, legs, &w.script(eb::payer_of(legs.len())), w.payer(&w.f, &f)).expect("a note applied");
    let sg = ok("a note applied", &b, &w.keys);
    let after = find(w, &sg, &a.reserve.hash(), a.reserve, 6_000);
    (sg, a, after)
}

/// A claim of a called reserve paid its share (sent by F): the transaction, what is written, the reserve after.
fn share(w: &W, r: &OLive<Reserve>, claim: &OLive<EitherNote>, n: u32) -> (OSigned, SharePaid, OLive<Reserve>) {
    let f = coin(&w.f, n);
    let (b, sp) = eb::call_pay_behind(&w.lib, r, claim, &w.script("KpfResCallPayBilateral"), w.payer(&w.f, &f)).expect("a share");
    let sg = ok("a claim paid its share", &b, &w.keys);
    let after = find(w, &sg, &sp.reserve.hash(), sp.reserve, 7_000);
    (sg, sp, after)
}

/// The book of a second market of the same committee: a reserve takes legs of any market of its committee.
fn tpl2(w: &W) -> BilateralTerms {
    BilateralTerms { market: CMarket::testnet(CID, [0xc1; 32]).id(), ..w.tpl() }
}

/// What the row's legs were entered at, as the payers take it off: `floor(size x entry / scale)` a leg.
fn entries_of(legs: &[XLeg]) -> i64 {
    legs.iter().map(|l| ((l.size as i128 * l.entry as i128) / l.scale as i128) as i64).sum()
}

/// Notes applied in order to `r`: what each paid at once, the claims, and the reserve after.
fn apply_all(w: &W, mut r: OLive<Reserve>, notes: &[(OLive<EitherNote>, Vec<XLeg>)], k: u32) -> (Vec<i64>, Vec<OLive<EitherNote>>, OLive<Reserve>) {
    let mut paid = vec![];
    let mut claims = vec![];
    for (i, (note, legs)) in notes.iter().enumerate() {
        let (sg, a, after) = apply_e(w, &r, note, legs, k + i as u32);
        paid.push(a.paid);
        if let Some((c, _)) = a.claim {
            claims.push(find(w, &sg, &c.hash(), c, 7_300));
        }
        r = after;
    }
    (paid, claims, r)
}

/// Every claim paid its share, in order: what each was paid, and the reserve after.
fn share_all(w: &W, mut r: OLive<Reserve>, claims: &[OLive<EitherNote>], k: u32) -> (Vec<i64>, OLive<Reserve>) {
    let mut v = vec![];
    for (i, c) in claims.iter().enumerate() {
        let (_, sp, after) = share(w, &r, c, k + i as u32);
        v.push(sp.paid);
        r = after;
    }
    (v, r)
}

// ---------------------------------------------------------------- IR5-2: one share, whatever the legs and the market

/// The review's book: R (B's) at its gate for four legs of 100 KAS (34.52 KAS) and `more` beside, short against cp0
/// twice, cp1 and cp2, each long 10 at 10 in the position; cp0's two positions made one of two legs as a merge by
/// nobody's signature wrote them before build STEP-LEGS (`Either::merged_any`: `KpfBiMergeBehind` now refuses two legs
/// of one market and one direction behind a reserve, docs/DESIGN-LAYOUT-W3.md "STEP-LEGS", SL.4, but testnet may hold
/// such a position, and its note's share is what this book tests). Each position closed at 11.5 by side A (15 % the
/// wrong way for R), each close showing R (review IR5-3), and applied: R as the last statement wrote it again, the notes
/// (cp0's of two legs first) and their legs.
fn merged_book(w: &W, more: i64, k: u32) -> (OLive<Reserve>, Vec<(OLive<EitherNote>, Vec<XLeg>)>) {
    let n = 10 * SC;
    let gate = 4 * 863_000_000;
    let tpl = w.tpl();
    let mut r = open(w, &w.b, gate + more, k);
    let who = [&w.cp[0], &w.cp[0], &w.cp[1], &w.cp[2]];
    let mut ps = vec![];
    for (i, c) in who.iter().enumerate() {
        let i = i as u32;
        let long = place(w, &order(&tpl, c, None, 1, n, P10, 10 * KAS), k + 1 + 3 * i);
        let short = place(w, &order(&tpl, &w.b, Some(&r), 2, n, P10, 0), k + 2 + 3 * i);
        let e = enter_at(w, &tpl, &long, &short, None, Some((&r, 0)), n, P10, k + 3 + 3 * i);
        r = Opened { r: e.rb.clone().unwrap(), seed: r.seed };
        ps.push(e.pos);
    }
    assert_eq!((r.r.s.rows[0].net, r.r.s.held), (-4 * n, gate + more), "R short 40 units");
    let (one, back) = Either::merged_any(&ps[0].s, ps[0].value as i64, ps[0].daa as i64, &ps[1].s, ps[1].value as i64, ps[1].daa as i64, 6_300, By::Nobody).expect("the merge's arithmetic");
    let paid: i64 = back.iter().map(|(_, v)| *v).sum();
    let merged = OLive { value: ps[0].value + ps[1].value - paid as u64, op: op(k + 20), daa: 6_300, s: one, ..ps[0].clone() };
    assert_eq!(merged.s.x.legs.len(), 2, "one position of two legs");
    let mut rl = r.r.clone();
    let mut notes = vec![];
    for (i, pos) in [&merged, &ps[2], &ps[3]].into_iter().enumerate() {
        let i = i as u32;
        let prices = vec![P11_5; pos.s.x.legs.len()];
        let (_, live, en, again) = stated_shown(w, pos, &rl, KIND_POSITION_CLOSE, SIDE_A, &prices, T0, k + 30 + 4 * i);
        rl = again;
        let (_, note) = applied(w, &live, &en, k + 31 + 4 * i);
        notes.push((note, pos.s.x.legs.clone()));
    }
    assert_eq!((notes[0].0.s.asked, notes[1].0.s.asked, notes[2].0.s.asked), (30 * KAS, 15 * KAS, 15 * KAS));
    (rl, notes)
}

/// IR5-2 (medium), the first door, refused. In the review's book (`merged_book`) cp0's note of two legs asks 30 KAS and
/// is applied first. `KpfResApplyLeftManyBilateral` now reads the note's own move as the payer of one leg does: the rows
/// R keeps on the legs' side, 20 units entered at 200 KAS, would ask 30 KAS at the note's move of 15 %, 20 beyond their
/// floors, and R holds 0.32 KAS free after the note beyond its floors (10 KAS). It pays its legs' floors and calls R;
/// cp1's and cp2's notes pay theirs and are claims too, and every claim is paid one share of what R holds by its floor,
/// cp0's (two legs) twice cp1's. As built cp0 was paid 30 KAS whole, cp1 and cp2 3.46 each. Rebuild D: R holds 5 KAS
/// beyond its gate (39.52 KAS), so that the note asks no more than R holds free beyond its floors and its own move
/// alone calls R; each note pays its floors at once (10, 5, 5 KAS; nothing before) and the claims (20, 10, 10) are paid
/// 10.96, 5.48 and 5.48 KAS: cp0 20.96 in all, cp1 and cp2 10.48 each.
#[test]
fn ir5_2_a_merged_note_of_two_legs_takes_one_share_refused() {
    let w = world();
    let (rl, notes) = merged_book(&w, 5 * KAS, 12_000);
    let (note, legs) = &notes[0];
    // The model: after both legs leave, their floors with them, and the note's coins come in, its own move calls R,
    // though it asks no more than R holds free beyond its floors.
    let mut left = rl.s;
    for l in legs {
        left = leave(&left, SIDE_B, l).unwrap().0;
    }
    let came = note.value as i64 - NOTE_LEAST;
    let left = Reserve { held: left.held + came, ..left }.with_floors(rl.s.floors() - floors_out(&rl.s.t, SIDE_B, legs, &[]).unwrap());
    assert_eq!((left.held, left.floors()), (4_032_000_000, 10 * KAS), "R holds 40.32 KAS after the note's coins, 10 of floors");
    assert!(note.s.asked <= left.held - left.owed - left.floors(), "the note asks no more than R holds free beyond its floors");
    assert!(own_move_calls_legs(&left, SIDE_B, legs, note.s.asked), "the note of two legs is called by its own move");
    let (sg, a, rc) = apply_e(&w, &rl, note, legs, 12_050);
    let most = stack::deepest("KpfResApplyLeftManyBilateral (a note of two legs whose own move calls its reserve)", &sg);
    assert_eq!((a.paid, rc.s.called), (10 * KAS, CALLED), "the note of two legs pays its legs' floors at once and calls R");
    let (c0, _) = a.claim.expect("its claim");
    assert_eq!(c0.asked, 20 * KAS, "the rest a claim");
    let mut claims = vec![find(&w, &sg, &c0.hash(), c0, 7_300)];
    let (paid, more, rc) = apply_all(&w, rc, &notes[1..], 12_051);
    assert_eq!(paid, vec![5 * KAS, 5 * KAS], "cp1's and cp2's notes pay their floors and are claims of the called reserve");
    claims.extend(more);
    assert_eq!((rc.s.owed, rc.s.called, rc.s.floors()), (40 * KAS, CALLED, 0));
    let pool = rc.s.held;
    assert_eq!(pool, 2_192_000_000, "R holds 21.92 KAS for 40 of claims");
    let (shares, _) = share_all(&w, rc, &claims, 12_060);
    assert_eq!(shares[1], shares[2], "cp1 and cp2 alike");
    assert!((shares[0] - 2 * shares[1]).abs() <= 2, "cp0's two legs twice one leg's share: {shares:?}");
    assert!(shares.iter().sum::<i64>() <= pool && pool - shares.iter().sum::<i64>() <= 3, "every claim one share of all R holds");
    assert_eq!(shares, vec![1_096_000_000, 548_000_000, 548_000_000], "one share of {} KAS by floor, 10 of 20 and 5 each", kas(pool));
    println!("IR5-2 (merge) refused: cp0's note of two legs calls R (stack {most}); cp0 paid 10 + {} KAS, cp1 and cp2 5 + {} each (as built 30 whole, 3.46, 3.46)", kas(shares[0]), kas(shares[1]));
}

/// IR5-2 (medium), the second door, refused. R (B's) at its gate for four legs of 100 KAS (34.52 KAS), short against cp0
/// and cp1 in a first market and cp2 and cp3 in a second, each long 10 at 10. Both markets move 15 % the wrong way for
/// R. cp0's note is applied first: the rows R keeps on its side, 10 units of the first market and 20 of the second,
/// entered at 300 KAS, would ask 45 KAS at its move, 30 beyond their floors; R holds 5.32 free after it beyond its
/// floors (15 KAS). It pays its floor and calls R: every note is a claim, and each of the four is paid 9.43 KAS (62.87 %)
/// in all. As built the first market's two notes were paid 15 KAS whole and the second's 3.86 each. Rebuild D: each
/// note pays its leg's floor (5 KAS) at once and its claim (10 KAS) is paid one share by floor, 4.43 KAS (before: nothing
/// at once and a share of 9.43); R holds 17.72 KAS for the claims (37.72 before).
#[test]
fn ir5_2_notes_of_another_markets_row_take_one_share_refused() {
    let w = world();
    let n = 10 * SC;
    let gate = 4 * 863_000_000;
    let (t1, t2) = (w.tpl(), tpl2(&w));
    let mut r = open(&w, &w.b, gate, 12_100);
    let mut ps = vec![];
    for i in 0..4usize {
        let (t, row) = if i < 2 { (&t1, 0) } else { (&t2, 1) };
        let k = i as u32;
        let long = place(&w, &order(t, &w.cp[i], None, 1, n, P10, 10 * KAS), 12_101 + 3 * k);
        let short = place(&w, &order(t, &w.b, Some(&r), 2, n, P10, 0), 12_102 + 3 * k);
        let e = enter_at(&w, t, &long, &short, None, Some((&r, row)), n, P10, 12_103 + 3 * k);
        r = Opened { r: e.rb.clone().unwrap(), seed: r.seed };
        ps.push(e.pos);
    }
    assert_eq!((r.r.s.rows[0].net, r.r.s.rows[1].net), (-2 * n, -2 * n), "two rows of two legs");
    assert_eq!(rows_need(&r.r.s), Some(gate), "the gate over every row: 34.52 KAS");
    let mut rl = r.r.clone();
    let mut notes = vec![];
    for (i, pos) in ps.iter().enumerate() {
        let i = i as u32;
        let (_, live, en, again) = stated_shown(&w, pos, &rl, KIND_POSITION_CLOSE, SIDE_A, &[P11_5], T0, 12_130 + 4 * i);
        rl = again;
        let (_, note) = applied(&w, &live, &en, 12_131 + 4 * i);
        notes.push((note, pos.s.x.legs.clone()));
    }
    let (sg, a, rc) = apply_e(&w, &rl, &notes[0].0, &notes[0].1, 12_150);
    let most = stack::deepest("KpfResApplyLeftBilateral (a note whose move, taken by its reserve's other market, calls it)", &sg);
    assert_eq!((a.paid, rc.s.called), (5 * KAS, CALLED), "the first market's first note pays its floor and calls R");
    let (c0, _) = a.claim.expect("its claim");
    let mut claims = vec![find(&w, &sg, &c0.hash(), c0, 7_300)];
    let (paid, more, rc) = apply_all(&w, rc, &notes[1..], 12_151);
    assert_eq!(paid, vec![5 * KAS; 3], "every note pays its floor and is a claim");
    claims.extend(more);
    assert_eq!((rc.s.held, rc.s.owed), (gate + 4 * 80_000_000 - 20 * KAS, 40 * KAS), "R holds 17.72 KAS for 40 of claims");
    let (shares, _) = share_all(&w, rc, &claims, 12_160);
    assert_eq!(shares, vec![443_000_000; 4], "one share each: 4.43 KAS, whatever the market");
    println!("IR5-2 (rows) refused: the first note calls R (stack {most}); each of the four sides, of two markets, paid 5 + {} KAS (as built 15, 15, 3.86, 3.86)", kas(shares[0]));
}

/// IR5-2, the honest path: a reserve that can pay. The review's merged book with R holding 60 KAS more than its gate
/// (94.52 KAS): cp0's note of two legs asks 30 KAS, and R would still hold 55.32 KAS free beyond its floors (rebuild D:
/// 10 KAS), more than the 20 its other legs would ask at that move beyond theirs: paid whole, then cp1's and cp2's, and
/// R is never called.
#[test]
fn checked_a_note_of_two_legs_of_a_reserve_that_can_pay_is_paid_whole() {
    let w = world();
    let (rl, notes) = merged_book(&w, 60 * KAS, 12_500);
    let (sg, a, rc) = apply_e(&w, &rl, &notes[0].0, &notes[0].1, 12_550);
    let most = stack::deepest("KpfResApplyLeftManyBilateral (a note of two legs paid whole)", &sg);
    assert_eq!((a.paid, rc.s.called), (30 * KAS, 0), "paid whole");
    assert_eq!(paid_to(&sg, &xk(&w.cp[0])), 30 * KAS);
    let (paid, claims, rc) = apply_all(&w, rc, &notes[1..], 12_551);
    assert_eq!((paid, claims.len(), rc.s.called), (vec![15 * KAS, 15 * KAS], 0, 0), "every note paid whole, R never called");
    println!("checked: a reserve that can pay pays a note of two legs whole (stack {most}), then the rest; R holds {} KAS after", kas(rc.s.held));
}

/// IR5-2, a reserve hedged across markets, and what the rule costs one that is not. R (B's) holds 20 KAS, beyond its
/// gate for two legs of 100 KAS (17.26 KAS): short 10 at 10 against cp0 in a first market, and in a second market long 10
/// at 10 against cp1 (hedged) or short 10 at 10 against cp1 (not). The first market moves 15 % the wrong way for R: cp0's
/// note asks 15 KAS and R would hold 0.8 KAS free after it beyond the floor of its other leg (5 KAS). Hedged, the second
/// market's row is on the other side and is not counted: paid whole. Not hedged, the second market's row would ask 15
/// KAS more at that move, 10 beyond its floor: the note calls R, which could pay it (the second market has not moved).
/// Anyone then brings R back before any share, and the claim is paid whole: the limit told before signing. Rebuild D: R
/// holds 20 KAS (its gate, 17.26, before), so that hedged it pays the note beyond its other leg's floor; not hedged, the
/// note pays its floor (5 KAS) at once and the claim, 10 KAS (15 before), is paid whole once R is back.
#[test]
fn checked_a_reserve_hedged_across_markets_pays_whole() {
    let w = world();
    let n = 10 * SC;
    let gate = 2 * 863_000_000;
    let (t1, t2) = (w.tpl(), tpl2(&w));
    for (k, hedged) in [(12_600u32, true), (12_700u32, false)] {
        let r0 = open(&w, &w.b, 20 * KAS, k);
        let long = place(&w, &order(&t1, &w.cp[0], None, 1, n, P10, 10 * KAS), k + 1);
        let short = place(&w, &order(&t1, &w.b, Some(&r0), 2, n, P10, 0), k + 2);
        let e1 = enter_at(&w, &t1, &long, &short, None, Some((&r0, 0)), n, P10, k + 3);
        let r1 = Opened { r: e1.rb.clone().unwrap(), seed: r0.seed };
        let r2 = if hedged {
            let long = place(&w, &order(&t2, &w.b, Some(&r1), 1, n, P10, 0), k + 4);
            let short = place(&w, &order(&t2, &w.cp[1], None, 2, n, P10, 10 * KAS), k + 5);
            enter_at(&w, &t2, &long, &short, Some((&r1, 1)), None, n, P10, k + 6).ra.unwrap()
        } else {
            let long = place(&w, &order(&t2, &w.cp[1], None, 1, n, P10, 10 * KAS), k + 4);
            let short = place(&w, &order(&t2, &w.b, Some(&r1), 2, n, P10, 0), k + 5);
            enter_at(&w, &t2, &long, &short, None, Some((&r1, 1)), n, P10, k + 6).rb.unwrap()
        };
        assert!(rows_need(&r2.s).is_some_and(|g| g <= 20 * KAS) && gate <= 20 * KAS, "R holds its gate for two legs");
        assert_eq!((r2.s.rows[1].net, r2.s.held, r2.s.floors()), (if hedged { n } else { -n }, 20 * KAS, 10 * KAS));
        let (_, live, en, r3) = stated_shown(&w, &e1.pos, &r2, KIND_POSITION_CLOSE, SIDE_A, &[P11_5], T0, k + 7);
        let (_, note) = applied(&w, &live, &en, k + 8);
        assert_eq!(note.s.asked, 15 * KAS);
        let (sg, a, r4) = apply_e(&w, &r3, &note, &e1.pos.s.x.legs, k + 9);
        if hedged {
            assert_eq!((a.paid, r4.s.called), (15 * KAS, 0), "hedged: paid whole");
            assert_eq!(paid_to(&sg, &xk(&w.cp[0])), 15 * KAS);
        } else {
            assert_eq!((a.paid, r4.s.called), (5 * KAS, CALLED), "not hedged: the second market's row counted at the first's move; the note pays its floor");
            assert!(brought_back(&Reserve { called: 5_000, ..r4.s }).is_ok(), "R holds what its claim asks and no share was paid");
            let fb = coin(&w.f, k + 10);
            let (bb, back) = eb::back_behind(&w.lib, &OLive { s: Reserve { called: 5_000, ..r4.s }, ..r4.clone() }, &w.script("KpfResWithdrawBilateral"), w.payer(&w.f, &fb)).expect("brought back");
            let bsg = ok("R brought back by anyone", &bb, &w.keys);
            let r5 = find(&w, &bsg, &back.hash(), back, 7_000);
            assert_eq!(r5.s.called, 0);
            let (c, _) = a.claim.expect("the claim");
            let cl = find(&w, &sg, &c.hash(), c, 7_300);
            let (csg, ca, _) = apply_e(&w, &r5, &cl, &[], k + 11);
            assert_eq!((ca.paid, paid_to(&csg, &xk(&w.cp[0]))), (10 * KAS, 10 * KAS), "the claim paid whole once R is back: cp0 has its 15 KAS");
        }
    }
    println!("checked: a reserve hedged across markets pays the note whole; one short in both is called by one market's move, brought back by anyone, and the claim paid whole");
}

// ---------------------------------------------------------------- IR5-3: the bond's cap is no stater's option

/// IR5-3 (medium), refused. A market listed at ten times its index (decision 8): a limit of 100 KAS a unit for an index
/// of 10. R (B's) holds 20 KAS and backs B short 10 at 10; A is long in the position with 10 KAS. A lies: its own close
/// at the limit, 100, asks R 900 KAS. As built A left R unshown and posted 180 KAS (1,800 at a bond rate of 10,000), and a
/// disputer holding 100 KAS could not dispute it. Now a side's own statement whose note asks the other side's reserve
/// more than the position's bond counts shows that reserve: the model refuses the close unshown, and the engine refuses
/// the statement unshown whatever its bond, the nominal ask's 180 KAS or the capped 4. Shown, its bond is 4 KAS, and the
/// disputer of 100 KAS disputes it.
#[test]
fn ir5_3_a_liar_leaves_the_reserve_unshown_refused() {
    let w = world();
    let n = 10 * SC;
    let tpl = BilateralTerms { price_max: 10 * P10, ..w.tpl() };
    let pm = tpl.price_max;
    let r0 = open(&w, &w.b, 20 * KAS, 12_200);
    let long = place(&w, &order(&tpl, &w.a, None, 1, n, P10, 10 * KAS), 12_201);
    let short = place(&w, &order(&tpl, &w.b, Some(&r0), 2, n, P10, 0), 12_202);
    let e = enter_at(&w, &tpl, &long, &short, None, Some((&r0, 0)), n, P10, 12_203);
    let (pos, r) = (e.pos, e.rb.unwrap());
    let held = pos.value as i64;
    let why = pos.s.ends_by(KIND_POSITION_CLOSE, SIDE_A, &[pm], T0, held).expect_err("the model refuses the close unshown").to_string();
    assert!(why.contains("IR5-3"), "{why}");
    assert_eq!(pos.s.end_shows(KIND_POSITION_CLOSE, SIDE_A, &[pm], T0, held), Some(SIDE_B), "it shows B's reserve");
    let (st_shown, tk, en) = pos.s.ends_by_shown(KIND_POSITION_CLOSE, SIDE_A, &[pm], T0, held, &r.s).unwrap();
    assert_eq!((en.note.asked, st_shown.bond), (900 * KAS, 4 * KAS), "the cap: twice the rate of R's 20 KAS");
    // The attack as built: R unshown, the bond of the nominal ask.
    let lie = Statement { bond: pos.s.bond_of_end(KIND_POSITION_CLOSE, SIDE_A, en.note.side, en.note.asked, &xk(&w.a)), ..st_shown };
    assert_eq!(lie.bond, 180 * KAS);
    let script = w.script("KpfBiStateBehind");
    let f = coin(&w.a, 12_204);
    refused("IR5-3: A's lie with R unshown and the nominal ask's bond of 180 KAS", &eb::state_behind(&w.lib, &pos, &script, &lie, &tk.said(), en.note.side, en.note.asked, w.payer(&w.a, &f)).unwrap(), &w.keys, 1);
    refused("IR5-3: A's lie with R unshown and the capped bond of 4 KAS", &eb::state_behind(&w.lib, &pos, &script, &st_shown, &tk.said(), en.note.side, en.note.asked, w.payer(&w.a, &f)).unwrap(), &w.keys, 1);
    // Shown: 4 KAS, and a disputer of 100 KAS posts it.
    let (sg, live, _, _) = stated_shown(&w, &pos, &r, KIND_POSITION_CLOSE, SIDE_A, &[pm], T0, 12_205);
    let most = stack::deepest("KpfBiStateBehind (a side's own close showing its note's reserve, as it must)", &sg);
    assert_eq!(live.s.bond, 4 * KAS);
    let poor = coin_of(&w.c, 12_206, 100 * KAS);
    let (b, q) = tb::bilateral_point(&w.lib, &live, &w.script("KpfStmtDisputePoint"), xk(&w.c), 2, w.payer(&w.c, &poor)).expect("a dispute of 100 KAS");
    let dsg = ok("a disputer of 100 KAS disputes the lie", &b, &w.keys);
    assert_eq!(nth(&dsg, 0, q, 0).value as i64 - live.value as i64, 4 * KAS, "the dispute posts 4 KAS");
    println!("IR5-3 refused: a lie asking R 900 KAS stakes {} KAS showing R, as it must (stack {most}); unshown, 180 KAS and 4 KAS both refused; a disputer of 100 KAS disputes it", kas(live.s.bond));
}

/// IR5-3 (medium), its second part: told, not built. The cap reads what the note's reserve holds when the statement
/// lands, not when its note is paid. R (B's) holds 10 KAS and backs B short 10 at 10 against A, and long 10 at 10 against
/// C (its row set off). At 20 A's true close asks R 100 KAS; showing R it stakes 2 KAS. C's loss of 100 KAS then comes
/// into R by C's own close; A's note is paid 100 KAS whole, ten times what its bond counted. A payer that held the payment
/// to what the bond counted would need that number in the note, which no layout of a note carries (every script that
/// writes or reads a note would change): the script's comment, the design page and the limits told before signing say
/// it instead (docs/DESIGN-IR-CORRECTIONS.md, "As built, the corrections of review IR5").
#[test]
fn ir5_3_coins_that_come_in_before_the_apply_pay_the_note_more_told() {
    let w = world();
    let n = 10 * SC;
    let tpl = w.tpl();
    let r0 = open(&w, &w.b, 10 * KAS, 12_400);
    let long = place(&w, &order(&tpl, &w.a, None, 1, n, P10, 10 * KAS), 12_401);
    let short = place(&w, &order(&tpl, &w.b, Some(&r0), 2, n, P10, 0), 12_402);
    let e1 = enter_at(&w, &tpl, &long, &short, None, Some((&r0, 0)), n, P10, 12_403);
    let r1 = Opened { r: e1.rb.clone().unwrap(), seed: r0.seed };
    let long2 = place(&w, &order(&tpl, &w.b, Some(&r1), 1, n, P10, 0), 12_404);
    let short2 = place(&w, &order(&tpl, &w.c, None, 2, n, P10, 110 * KAS), 12_405);
    let e2 = enter_at(&w, &tpl, &long2, &short2, Some((&r1, 0)), None, n, P10, 12_406);
    let r2 = e2.ra.clone().unwrap();
    assert_eq!((r2.s.held, r2.s.rows[0].net), (10 * KAS, 0), "R holds 10 KAS, its row set off");
    // A's true close at 20 showing R: the bond counts 10 KAS of the 100 asked.
    let (_, live, en, r3) = stated_shown(&w, &e1.pos, &r2, KIND_POSITION_CLOSE, SIDE_A, &[P20], T0, 12_407);
    assert_eq!((en.note.asked, live.s.bond), (100 * KAS, 2 * KAS), "the cap: twice the rate of R's 10 KAS");
    // C's own close at 20 brings its loss of 100 KAS into R (its note asks R nothing: nothing shown).
    let (_, live_c, _, en_c) = stated_at(&w, &e2.pos, KIND_POSITION_CLOSE, SIDE_B, &[P20], T0, 12_408);
    let (_, note_c) = applied(&w, &live_c, &en_c, 12_409);
    let (_, _, r4) = apply_e(&w, &r3, &note_c, &e2.pos.s.x.legs, 12_410);
    assert!(r4.s.held >= 110 * KAS, "C's loss came in: R holds {}", kas(r4.s.held));
    let (_, note) = applied(&w, &live, &en, 12_411);
    let (asg, a, r5) = apply_e(&w, &r4, &note, &e1.pos.s.x.legs, 12_412);
    assert_eq!((a.paid, r5.s.called), (100 * KAS, 0), "paid whole: ten times what the bond counted (told)");
    assert_eq!(paid_to(&asg, &xk(&w.a)), 100 * KAS);
    println!("IR5-3 (timing), told: A's close staked {} KAS counting R's 10 KAS; R then held {} KAS and paid A {} KAS whole", kas(live.s.bond), kas(r4.s.held), kas(a.paid));
}

// ---------------------------------------------------------------- checked: no drift

/// Checked, no finding (E4 (4a)). A row's entries leave with its legs whatever path the legs take. R (B's) short 10 at 10
/// against cp0, then long 6 at 13 against cp0 (a position the other way round). The two positions are merged by nobody
/// (no row moves), netted by nobody (the pieces of 6 leave R's row at their own entries by the net's note of two legs,
/// R paying cp0 18 KAS), and the rest closed: after each step the row's number is the sum of its legs' entries, and the
/// row ends empty.
#[test]
fn checked_entries_follow_merge_net_and_close() {
    let w = world();
    let tpl = w.tpl();
    let r0 = open(&w, &w.b, 30 * KAS, 12_300);
    let long = place(&w, &order(&tpl, &w.cp[0], None, 1, 10 * SC, P10, 10 * KAS), 12_301);
    let short = place(&w, &order(&tpl, &w.b, Some(&r0), 2, 10 * SC, P10, 0), 12_302);
    let e1 = enter_at(&w, &tpl, &long, &short, None, Some((&r0, 0)), 10 * SC, P10, 12_303);
    let r1 = Opened { r: e1.rb.clone().unwrap(), seed: r0.seed };
    let long2 = place(&w, &order(&tpl, &w.b, Some(&r1), 1, 6 * SC, P13, 0), 12_304);
    let short2 = place(&w, &order(&tpl, &w.cp[0], None, 2, 6 * SC, P13, 10 * KAS), 12_305);
    let e2 = enter_at(&w, &tpl, &long2, &short2, Some((&r1, 0)), None, 6 * SC, P13, 12_306);
    let r2 = e2.ra.clone().unwrap();
    assert_eq!((r2.s.rows[0].net, r2.s.rows[0].gross, r2.s.rows[0].entered), (-4 * SC, 16 * SC, 178 * KAS), "the row with both legs");
    let f = vec![fund_at(xk(&w.cp[0]), 12_307, 6_300)];
    let (b, one) = eb::merge_behind(&w.lib, &e1.pos, &e2.pos, &w.script("KpfBiMergeBehind"), By::Nobody, w.payer(&w.cp[0], &f)).expect("a merge");
    let sg = ok("merged by nobody", &b, &w.keys);
    let merged = nth(&sg, 0, one, 6_300);
    assert_eq!(entries_of(&merged.s.x.legs), 178 * KAS, "the merge keeps each leg's entry");
    let f = vec![fund_at(xk(&w.cp[0]), 12_308, 6_600)];
    let (b, after, note, _) = eb::net_behind(&w.lib, &merged, &w.script("KpfBiNetBehind"), 0, 1, By::Nobody, w.payer(&w.cp[0], &f)).expect("a net");
    let sg = ok("netted by nobody", &b, &w.keys);
    let note = find(&w, &sg, &note.hash(), note, 6_600);
    let (la, lb) = (merged.s.x.legs[0], merged.s.x.legs[1]);
    let pieces = vec![XLeg { size: 6 * SC, ..la }, XLeg { size: 6 * SC, ..lb }];
    let (asg, a, r3) = apply_e(&w, &r2, &note, &pieces, 12_309);
    assert_eq!(a.paid, 18 * KAS, "R pays cp0 the 18 KAS its pieces lost between their entries");
    assert_eq!(paid_to(&asg, &xk(&w.cp[0])), 18 * KAS);
    assert_eq!((r3.s.rows[0].net, r3.s.rows[0].gross, r3.s.rows[0].entered), (-4 * SC, 4 * SC, entries_of(&after.x.legs)), "the pieces left at their entries: 40 KAS for the 4 units left");
    let pos = nth(&sg, 0, after.clone(), 6_600);
    let (_, live, _, en) = stated_at(&w, &pos, KIND_POSITION_CLOSE, SIDE_A, &[P10], 7_000, 12_310);
    let (_, note) = applied(&w, &live, &en, 12_311);
    let (_, _, r4) = apply_e(&w, &r3, &note, &pos.s.x.legs, 12_312);
    assert_eq!(r4.s.rows[0], kpf_protocol::reserve::ReserveRow::EMPTY, "the row empties, entries and all");
    println!("checked: the row's entries 178 KAS, 178 after the merge, 40 after the net, nothing after the close");
}
