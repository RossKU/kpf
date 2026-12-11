//! Review IR5 of rebuild C (docs/audit/REVIEW-IR5-rebuild-C-and-tool.md) at the engine. The scripts run in the
//! rusty-kaspa engine by the builders of `either_build`, `bilateral_build` and `thin_build`, as `auditIR4_rebuildB.rs`
//! runs them (its harness, copied).
//!
//! A test named `ir5_<n>_...` builds the attack of finding IR5-n and passes where the attack succeeds; a test named
//! `checked_...` shows a path the review checked and found sound.
//!
//! - IR5-2: one share for the notes of one leg is avoided by a note of several legs (two positions merged by anyone) and
//!   by notes of another market's row: the first notes are paid whole, the rest share what is left.
//! - IR5-3: the cap of a statement's bond by what the note's reserve holds is the stater's option: a liar leaves the
//!   reserve unshown, and the dispute it asks of a defender follows the nominal ask, not what the lie can take.
//! - Checked: a row's entries leave with its legs over a merge, a net and a close (no drift).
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

const KAS: i64 = 100_000_000;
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
    let _table = EpochTable { members: table, total: 67 * KAS, from: 6_000, until: 9_000, quorum_bps: rp.quorum_bps, spread_bps: rp.spread_bps };
    let funds = vec![KeyUtxo { amount: 2_000 * KAS as u64, ..fund_at(xk(&f), 1, 6_000) }];
    let (g, lib) = eb::either_lib_genesis(1, 11 * KAS as u64, None, Payer { funds: &funds, change_to: xk(&f), rate: MIN_FEE_RATE }).expect("genesis");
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
        tpl: tpl.hash(),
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

// ---------------------------------------------------------------- IR5-2: one share avoided

/// IR5-2 (medium), the first door: a note of several legs is paid first come, and anyone makes one. R (B's) is at its
/// gate for four legs of 100 KAS (34.52 KAS), short against cp0 twice, cp1 and cp2, each long 10 at 10 in the position.
/// cp0's two positions (the same two keys, the same reserves) are merged by nobody's signature once two max delays have
/// passed (`KpfBiMergeBehind`, sent by cp0). At 11.5 (15 % the wrong way for R) cp0's note of two legs asks 30 KAS and is
/// applied first: `KpfResApplyLeftManyBilateral` has no own-move rule, R holds 35.32 with the note's 0.8 KAS, so it pays
/// 30 KAS whole. cp1's note of one leg then finds R short and calls it; cp1 and cp2 share 6.92 KAS: 3.46 KAS each (23 %).
/// Rebuild C's rule for notes of one leg (every claim one share) would have paid every leg 9.43 KAS (62.87 %): cp0 takes
/// 30 KAS where its two legs' share is 18.86, and cp1 and cp2 lose 5.97 KAS each. The attack succeeds.
#[test]
fn ir5_2_a_merge_makes_a_note_of_two_legs_paid_first_come() {
    let w = world();
    let n = 10 * SC;
    let gate = 4 * 863_000_000;
    let tpl = w.tpl();
    let mut r = open(&w, &w.b, gate, 12_000);
    let who = [&w.cp[0], &w.cp[0], &w.cp[1], &w.cp[2]];
    let mut ps = vec![];
    for (i, k) in who.iter().enumerate() {
        let i = i as u32;
        let long = place(&w, &order(&tpl, k, None, 1, n, P10, 10 * KAS), 12_001 + 3 * i);
        let short = place(&w, &order(&tpl, &w.b, Some(&r), 2, n, P10, 0), 12_002 + 3 * i);
        let e = enter_at(&w, &tpl, &long, &short, None, Some((&r, 0)), n, P10, 12_003 + 3 * i);
        r = Opened { r: e.rb.clone().unwrap(), seed: r.seed };
        ps.push(e.pos);
    }
    assert_eq!((r.r.s.rows[0].net, r.r.s.held), (-4 * n, gate), "R short 40 units at its gate");
    // cp0's two positions made one by nobody's signature, two max delays after they landed: a note of two legs.
    let f = vec![fund_at(xk(&w.cp[0]), 12_020, 6_300)];
    let (b, one) = eb::merge_behind(&w.lib, &ps[0], &ps[1], &w.script("KpfBiMergeBehind"), By::Nobody, w.payer(&w.cp[0], &f)).expect("a merge by nobody");
    let sg = ok("cp0's two positions merged, nobody signing", &b, &w.keys);
    let merged = nth(&sg, 0, one, 6_300);
    assert_eq!(merged.s.x.legs.len(), 2, "one position of two legs");
    // At 11.5 every leg asks 15 KAS. cp0's note of two legs first, then cp1's and cp2's of one leg.
    let mut notes = vec![];
    for (i, pos) in [&merged, &ps[2], &ps[3]].into_iter().enumerate() {
        let i = i as u32;
        let prices = vec![P11_5; pos.s.x.legs.len()];
        let (_, live, _, en) = stated_at(&w, pos, KIND_POSITION_CLOSE, SIDE_A, &prices, T0, 12_030 + 4 * i);
        let (_, note) = applied(&w, &live, &en, 12_031 + 4 * i);
        notes.push((note, pos.s.x.legs.clone()));
    }
    assert_eq!((notes[0].0.s.asked, notes[1].0.s.asked, notes[2].0.s.asked), (30 * KAS, 15 * KAS, 15 * KAS));
    let (paid, claims, rc) = apply_all(&w, r.r.clone(), &notes, 12_050);
    assert_eq!(paid, vec![30 * KAS, 0, 0], "the note of two legs paid whole, first come; the next note calls R");
    assert_eq!(rc.s.called, CALLED);
    let (shares, _) = share_all(&w, rc.clone(), &claims, 12_060);
    assert_eq!(shares, vec![346_000_000, 346_000_000], "cp1 and cp2 share what is left: 3.46 KAS each");
    // The rule of rebuild C, had cp0's legs stayed in two positions: every leg one share of 37.72 KAS over 60.
    let one_share = (15 * KAS as i128 * (gate + 4 * 80_000_000) as i128 / (60 * KAS) as i128) as i64;
    assert_eq!(one_share, 943_000_000, "one share: 9.43 KAS a leg");
    println!("IR5-2 (merge): cp0's note of two legs paid {} KAS whole (its one share {}); cp1 and cp2 paid {} KAS each (one share {})", kas(paid[0]), kas(2 * one_share), kas(shares[0]), kas(one_share));
}

/// IR5-2 (medium), the second door: the own move is read on the leg's row alone. R (B's) is at its gate for four legs of
/// 100 KAS (34.52 KAS; the gate reads both rows), short against cp0 and cp1 in a first market and cp2 and cp3 in a second,
/// each long 10 at 10. Both markets move 15 % the wrong way for R. cp0's note leaves 10 units in its row: 15 KAS would be
/// asked of them, 20.32 are free, paid whole; cp1's leaves none: paid whole while R holds it. cp2's then finds R short
/// and calls it: cp2 and cp3 share 7.72 KAS, 3.86 each (25.7 %), where one share pays every leg 9.43 (62.87 %). The
/// first market's winners took 30 KAS first come. The attack (apply the notes of one row first) succeeds.
#[test]
fn ir5_2_notes_of_another_markets_row_are_paid_first_come() {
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
    let mut notes = vec![];
    for (i, pos) in ps.iter().enumerate() {
        let i = i as u32;
        let (_, live, _, en) = stated_at(&w, pos, KIND_POSITION_CLOSE, SIDE_A, &[P11_5], T0, 12_130 + 4 * i);
        let (_, note) = applied(&w, &live, &en, 12_131 + 4 * i);
        notes.push((note, pos.s.x.legs.clone()));
    }
    let (paid, claims, rc) = apply_all(&w, r.r.clone(), &notes, 12_150);
    assert_eq!(paid, vec![15 * KAS, 15 * KAS, 0, 0], "the first row's two notes paid whole, first come");
    assert_eq!(rc.s.called, CALLED);
    let (shares, _) = share_all(&w, rc.clone(), &claims, 12_160);
    assert_eq!(shares, vec![386_000_000, 386_000_000], "the second row's winners share 7.72 KAS");
    // The same book in one row: the first note calls R, every leg one share (rebuild C's own test, ir2_4: 9.43 KAS).
    println!("IR5-2 (rows): the first market's two notes paid {} KAS each whole; the second market's {} KAS each (one share would be 9.43)", kas(paid[0]), kas(shares[0]));
}

// ---------------------------------------------------------------- IR5-3: the bond's cap is the stater's option

/// IR5-3 (medium). A market listed at ten times its index (decision 8): a limit of 100 KAS a unit for an index of 10. R
/// (B's) holds 20 KAS and backs B short 10 at 10; A is long in the position with 10 KAS. A lies: its own close at the
/// limit, 100, asks R 900 KAS. Showing R (rebuild C's cap) its bond would be 4 KAS; A leaves R unshown and posts 180 KAS
/// (1,800 at a bond rate of 10,000), which the script takes. A dispute must post as much: a disputer holding 100 KAS
/// cannot dispute it. Undisputed, the lie's note calls R and its claim takes all R holds, 20.8 KAS: a defender must find
/// 180 KAS (8.7 times what the lie can take) where the cap meant 4. The attack succeeds.
#[test]
fn ir5_3_a_liar_leaves_the_reserve_unshown_and_raises_the_disputes_bond() {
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
    // With R shown, the bond is capped by what R holds: 4 KAS.
    let (st_shown, _, en_shown) = pos.s.ends_by_shown(KIND_POSITION_CLOSE, SIDE_A, &[pm], T0, held, &r.s).unwrap();
    assert_eq!((en_shown.note.asked, st_shown.bond), (900 * KAS, 4 * KAS), "the cap: twice the rate of R's 20 KAS");
    // A leaves R unshown: 180 KAS, taken by the engine.
    let (sg, live, _tk, en) = stated_at(&w, &pos, KIND_POSITION_CLOSE, SIDE_A, &[pm], T0, 12_204);
    assert_eq!((en.note.asked, live.s.bond), (900 * KAS, 180 * KAS), "unshown: twice the rate of the nominal ask");
    assert!(!sg.tx.inputs.iter().any(|i| i.previous_outpoint == r.op), "R is not an input: the cap is not applied");
    let thick = Either { x: Bilateral { bond_bps: 10_000, ..pos.s.x.clone() }, ..pos.s.clone() };
    let at_most = thick.bond_of_end(KIND_POSITION_CLOSE, SIDE_A, en.note.side, en.note.asked, &xk(&w.a));
    assert_eq!(at_most, 1_800 * KAS, "1,800 KAS at a bond rate of 10,000");
    // A dispute posts the statement's bond: a disputer of 100 KAS cannot; one of 1,000 KAS can.
    let poor = coin_of(&w.c, 12_205, 100 * KAS);
    let cannot = match tb::bilateral_point(&w.lib, &live, &w.script("KpfStmtDisputePoint"), xk(&w.c), 2, w.payer(&w.c, &poor)) {
        Err(_) => true,
        Ok((b, _)) => b.sign(&w.keys).map(|sg| !kpf_protocol::verify::verify(&sg.tx, &sg.entries).is_ok()).unwrap_or(true),
    };
    assert!(cannot, "a disputer of 100 KAS cannot post a bond of 180");
    let rich = coin(&w.c, 12_206);
    let (b, q) = tb::bilateral_point(&w.lib, &live, &w.script("KpfStmtDisputePoint"), xk(&w.c), 2, w.payer(&w.c, &rich)).expect("a dispute of 1,000 KAS");
    let dsg = ok("a dispute posting 180 KAS", &b, &w.keys);
    assert_eq!(nth(&dsg, 0, q, 0).value as i64 - live.value as i64, 180 * KAS, "the dispute posts what the liar chose");
    // Undisputed, the lie stands: its note calls R, and its one claim takes all R holds.
    let (_, note) = applied(&w, &live, &en, 12_207);
    let (sa, a, rc) = apply_e(&w, &r, &note, &pos.s.x.legs, 12_208);
    assert_eq!((a.paid, rc.s.called), (0, CALLED));
    let (c, _) = a.claim.unwrap();
    let cl = find(&w, &sa, &c.hash(), c, 7_300);
    let (_, sp, _) = share(&w, &rc, &cl, 12_209);
    assert_eq!(sp.paid, rc.s.held, "the lie takes all R holds");
    assert_eq!(sp.paid, 20 * KAS + 80_000_000);
    println!("IR5-3: a lie that can take {} KAS stakes {} KAS unshown ({} shown); a disputer must post {} KAS", kas(sp.paid), kas(live.s.bond), kas(st_shown.bond), kas(live.s.bond));
}

/// IR5-3 (medium), its second part. The cap reads what the note's reserve holds when the statement lands, not when its
/// note is paid. R (B's) holds 10 KAS and backs B short 10 at 10 against A, and long 10 at 10 against C (its row set
/// off). At 20 A's true close asks R 100 KAS; showing R it stakes 2 KAS (`ends_by_shown`; the script's words: "no more
/// than it holds, which is the most its note can be paid"). C's loss of 100 KAS then comes into R by C's own close; A's note is paid
/// 100 KAS whole, ten times what its bond counted. A stater picks the moment: before coins it knows are coming.
#[test]
fn ir5_3_the_cap_reads_what_the_reserve_holds_before_coins_come_in() {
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
    let f = coin(&w.a, 12_407);
    let (b, st, _, en) = eb::end_behind_shown(&w.lib, &e1.pos, &r2, &w.script("KpfBiStateBehind"), KIND_POSITION_CLOSE, SIDE_A, &[P20], T0, w.payer(&w.a, &f)).unwrap();
    let sg = ok("A's close showing R", &b, &w.keys);
    assert_eq!((en.note.asked, st.bond), (100 * KAS, 2 * KAS), "the cap: twice the rate of R's 10 KAS");
    let live = nth(&sg, 0, st, (T0 + 10) as u64);
    let r3 = find(&w, &sg, &r2.s.hash(), r2.s, r2.daa);
    // C's own close at 20 brings its loss of 100 KAS into R.
    let (_, live_c, _, en_c) = stated_at(&w, &e2.pos, KIND_POSITION_CLOSE, SIDE_B, &[P20], T0, 12_408);
    let (_, note_c) = applied(&w, &live_c, &en_c, 12_409);
    let (_, _, r4) = apply_e(&w, &r3, &note_c, &e2.pos.s.x.legs, 12_410);
    assert!(r4.s.held >= 110 * KAS, "C's loss came in: R holds {}", kas(r4.s.held));
    // A's note is paid whole.
    let (_, note) = applied(&w, &live, &en, 12_411);
    let (asg, a, r5) = apply_e(&w, &r4, &note, &e1.pos.s.x.legs, 12_412);
    assert_eq!((a.paid, r5.s.called), (100 * KAS, 0), "paid whole: ten times what the bond counted");
    assert_eq!(paid_to(&asg, &xk(&w.a)), 100 * KAS);
    println!("IR5-3 (timing): A's close staked {} KAS counting R's 10 KAS; R then held {} KAS and paid A {} KAS whole", kas(st.bond), kas(r4.s.held), kas(a.paid));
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
