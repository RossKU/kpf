//! Review T42 at the engine: the position with a switch a side (249 bytes) as built at e9dcf5f, what it gained since
//! review T41 (docs/DESIGN-RESERVE-EITHER-SIDE.md, "The loop's duties on a call, run from the chain", "Legs of several
//! markets (as built)", "Corrections of review T41"). The scripts run in the rusty-kaspa engine by the builders of
//! `either_build` and `thin_build`, as `either_engine.rs` runs them; the harness below is that file's (by way of
//! `auditT41_either.rs`). The last tests are the model's alone.
//!
//! A test that shows a fault asserts the faulty behaviour as found and says "to turn when corrected".

use std::cell::RefCell;

use kaspa_consensus_core::tx::{TransactionId, TransactionOutpoint};
use kaspa_consensus_core::Hash;
use kpf_protocol::bilateral::*;
use kpf_protocol::bilateral_build::{self as tb};
use kpf_protocol::cmarket::CMarket;
use kpf_protocol::committee::{CommitteeParams, EpochTable, Member, EMPTY_TABLE};
use kpf_protocol::cross::{XLeg, XTerms, SIDE_A, SIDE_B};
use kpf_protocol::either::*;
use kpf_protocol::either_build::{self as eb, Behind};
use kpf_protocol::oracle_build::{OBuilt, OLive, OSigned};
use kpf_protocol::reserve::{trace_price_point, Called, Draw, Priced, Reserve, ReserveRow, Traced};
use kpf_protocol::state::{LONG, SHORT};
use kpf_protocol::thin_build::{self as thb, hash_spk, Anchor, LibScript, Payer};
use kpf_protocol::tx::{KeySet, KeyUtxo, MIN_FEE_RATE};
use secp256k1::{Keypair, Secp256k1, SecretKey};

const KAS: i64 = 100_000_000;
const SC: i64 = 100_000_000;
/// 10 KAS a unit.
const P10: i64 = 1_000_000_000;
/// 13 KAS a unit.
const P13: i64 = 1_300_000_000;
const T0: i64 = 6_500;
const LANDED: u64 = 6_510;
const DISPUTED: u64 = 6_520;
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
    b[31] = 0x42;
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
    /// The terms of a second market of the same committee.
    fn tpl_of(&self, m: &CMarket) -> BilateralTerms {
        BilateralTerms { market: m.id(), price_max: m.p.price_max, ..self.tpl() }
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
    let cid = Hash::from_bytes(CID);
    let market = CMarket::testnet(cid.as_bytes(), [0xc0; 32]);
    let rp = CommitteeParams::testnet();
    let mut table = EMPTY_TABLE;
    for (i, wt) in [30i64, 22, 15].iter().enumerate() {
        table[i] = Member { key: xk(&members[i]), weight: wt * KAS };
    }
    let _table = OLive { s: EpochTable { members: table, total: 67 * KAS, from: 6_000, until: 9_000, quorum_bps: rp.quorum_bps, spread_bps: rp.spread_bps }, value: KAS as u64, id: Some(cid), op: op(20), daa: 6_000 };
    let funds = vec![KeyUtxo { amount: 2_000 * KAS as u64, ..fund_at(xk(&f), 1, 6_000) }];
    let (g, lib) = eb::either_lib_genesis(1, 11 * KAS as u64, None, Payer { funds: &funds, change_to: xk(&f), rate: MIN_FEE_RATE }).expect("genesis");
    let gs = g.sign(&keys).expect("genesis signed");
    let scripts = eb::either_lib_scripts(&gs.tx, 6_000);
    W { a, b, c, f, w, keys, lib, scripts, oid: Hash::from_bytes([0x52; 32]), market, chain: RefCell::new(vec![]) }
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

/// An order of side `way` (1 long, 2 short) of the terms `t`, marked or not, that takes a side behind: behind `r` where
/// given, else in the position with `margin`.
#[allow(clippy::too_many_arguments)]
fn order_in(t: &BilateralTerms, owner: &Keypair, r: Option<&Opened>, way: i64, units: i64, limit: i64, margin: i64, marked: bool) -> EitherOrder {
    EitherOrder {
        tpl: t.hash(),
        owner: xk(owner),
        sid: r.map(|o| o.r.s.sid).unwrap_or(NONE),
        direction: way + TAKES_BEHIND + if marked { ORDER_MARK } else { 0 },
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
fn order(w: &W, owner: &Keypair, r: Option<&Opened>, way: i64, units: i64, limit: i64, margin: i64) -> EitherOrder {
    order_in(&w.tpl(), owner, r, way, units, limit, margin, false)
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
fn enter_in(w: &W, t: &BilateralTerms, long: &OLive<EitherOrder>, short: &OLive<EitherOrder>, a: Option<&Opened>, b: Option<&Opened>, row: usize, n: i64, x: i64, k: u32) -> Entered {
    let (t1, t2) = w.takes();
    let ba = a.map(|o| Behind { reserve: &o.r, seed: o.seed, row, take: &t1 });
    let bb = b.map(|o| Behind { reserve: &o.r, seed: o.seed, row, take: if a.is_some() { &t2 } else { &t1 } });
    let f = coin(&w.f, k);
    let (bt, mb) = eb::match_behind(&w.lib, t, long, short, ba.as_ref(), bb.as_ref(), &w.script("KpfOrderMatchBehind"), n, x, w.payer(&w.f, &f)).expect("a match");
    let sg = ok("a match", &bt, &w.keys);
    let pos = find(w, &sg, &mb.m.position.hash(), mb.m.position.clone(), 6_000);
    let ra = mb.a.map(|r| find(w, &sg, &r.hash(), r, 6_000));
    let rb = mb.b.map(|r| find(w, &sg, &r.hash(), r, 6_000));
    Entered { pos, ra, rb }
}
#[allow(clippy::too_many_arguments)]
fn enter(w: &W, long: &OLive<EitherOrder>, short: &OLive<EitherOrder>, a: Option<&Opened>, b: Option<&Opened>, n: i64, x: i64, k: u32) -> Entered {
    enter_in(w, &w.tpl(), long, short, a, b, 0, n, x, k)
}

/// A note applied to its reserve by the payer of its legs' number: the transaction, what the model says, the reserve.
fn apply_e(w: &W, r: &OLive<Reserve>, note: &OLive<EitherNote>, legs: &[XLeg], n: u32) -> (OSigned, Applied, OLive<Reserve>) {
    let f = coin(&w.f, n);
    let (b, a) = eb::apply_behind(&w.lib, r, note, legs, &w.script(eb::payer_of(legs.len())), w.payer(&w.f, &f)).expect("a note applied");
    let sg = ok("a note applied", &b, &w.keys);
    let after = find(w, &sg, &a.reserve.hash(), a.reserve, 6_000);
    (sg, a, after)
}

/// A position of the called reserve closed at the call's price: the note, the call again, the transaction.
fn call_close(w: &W, pos: &OLive<Either>, cl: &OLive<Called>, side: i64, n: u32) -> (OLive<EitherNote>, OSigned) {
    let f = coin(&w.f, n);
    let (b, e) = eb::call_close_behind(&w.lib, pos, cl, &w.script("KpfResCallCloseBehind"), side, None, w.payer(&w.f, &f)).expect("a call close");
    let sg = ok("a position closed at the call's price", &b, &w.keys);
    (find(w, &sg, &e.note.hash(), e.note, 6_800), sg)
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

/// The market that stands first in a list's order of two (its 32 bytes as four numbers).
fn first_of(a: &BilateralTerms, b: &BilateralTerms) -> bool {
    let n = |m: &[u8; 32]| Priced { market: *m, limit: 0, day: 0, price: 0 }.numbers();
    n(&a.market) < n(&b.market)
}

// ---------------------------------------------------------------- A: a call read, and not judged

/// T42-1 (critical). A's reserve R holds 300 KAS and backs A short 10 at 10 against B long in the position with 20 KAS;
/// the market is at 10. B states a call on R at 100 KAS a unit whose list carries, first, an entry of a market no row
/// of R has (its id 32 bytes of 0xff: every number the least, so it stands first in the list's order), and R's market
/// second. Every byte the script holds to one form is in that form: the script takes it; the reader (`short_read`)
/// rebuilds it, so the watch and the Indexer read it (the corrections of T41-2 hold); its end and its four rows are the
/// rule's at the prices said. Its one wrong point is the price of R's market (point 6). But the loop judges the prices
/// of a call entry by entry in the list's order and gives up at the first entry whose market has no feed log
/// (`bwatch_either.rs` 763-765: "the call's price is not judged (no blind dispute)"), so no loop disputes it: it only
/// alarms (`auditT42_cli::t42_1_...`). Applied after its 600 DAA, B closes its own position at 100 and is paid all R
/// held. The same as T41-2, through the judge in place of the reader. As found; to turn when corrected.
#[test]
fn t42_1_a_first_entry_of_a_market_no_row_has_hides_a_false_price() {
    let w = world();
    let n = 10 * SC;
    let p100 = 10 * P10;
    let oa = open(&w, &w.a, 300 * KAS, 4_600);
    let long = place(&w, &order(&w, &w.b, None, 1, n, P10, 20 * KAS), 4_601);
    let short = place(&w, &order(&w, &w.a, Some(&oa), 2, n, P10, 0), 4_602);
    let e = enter(&w, &long, &short, None, Some(&oa), n, P10, 4_603);
    let rb = e.rb.clone().unwrap();
    assert!(!rb.s.call_due([P10, 0, 0, 0]), "R is healthy at the market's price");
    let (_, _, t) = short_said(&rb.s, [p100, 0, 0, 0], T0, rb.value as i64, xk(&w.b)).unwrap();
    // The forgery: an entry of a market no row has, first in the list's order; R's row names the second entry.
    let fm = [0xffu8; 32];
    let mut lie = t.clone();
    lie.list.insert(0, Priced { market: fm, limit: 1_000 * P10, day: 0, price: P10 });
    lie.e = 2;
    assert_eq!(lie.rows[0].at, 0);
    lie.rows[0].at = 1;
    let said = lie.said();
    assert_eq!(Traced::read(&said).as_ref(), Some(&lie), "a trace as it is written");
    let (st, call) = short_read(&rb.s, &said, T0, rb.value as i64, xk(&w.b)).expect("the reader rebuilds it (T41-2's correction holds)");
    let call = call.expect("its call object is one the reader rebuilds");
    assert!(rb.s.rows.iter().all(|r| r.key.market != fm), "no row of R is of the first entry's market");
    // What the loop judges exactly (`judged_call`: the end and the rows as said) is the rule's.
    let d = Draw::read(&said).unwrap();
    assert_eq!(rb.s.trace_wrong_point(&lie, true, &xk(&w.b), &st.outs, st.held, T0, d.prices).filter(|p| *p < trace_price_point(0)), None, "the end and the rows are the rule's as said");
    // At the market's prices its one wrong point is R's price, the second entry's (point 6), behind the first's.
    assert_eq!(rb.s.trace_wrong_point(&lie, true, &xk(&w.b), &st.outs, st.held, T0, [P10, 0, 0, 0]), Some(trace_price_point(1)));
    // The script takes it.
    let fb = coin(&w.b, 4_604);
    let b = eb::state_short_as(&w.lib, &rb, &w.script("KpfResStateShortBilateral"), &st, &said, w.payer(&w.b, &fb)).unwrap();
    let sg = ok("B's call at 100, a first entry of a market no row has", &b, &w.keys);
    assert!(writes(&w, &sg, &st.hash()), "the output is the reader's");
    // Undisputed (no loop judges past the first entry), it is applied after its 600 DAA.
    let live = nth(&sg, 0, st, LANDED);
    let ff = coin(&w.f, 4_605);
    let sa = ok("the call applied", &tb::bilateral_apply(&w.lib, &live, &w.script("KpfStmtApply"), w.payer(&w.f, &ff)).unwrap(), &w.keys);
    let (cr, c2) = call_applied(&rb.s, &st, &said);
    assert_eq!(c2, Some(call));
    let cr = find(&w, &sa, &cr.hash(), cr, 6_700);
    let cl = find(&w, &sa, &call.hash(), call, 6_700);
    // B closes its own position at the call's price of R's market: a gain of 900 KAS, a claim; its margin back.
    let (note, sc) = call_close(&w, &e.pos, &cl, SIDE_B, 4_606);
    assert_eq!(note.s.asked, 900 * KAS, "B's gain at 100 KAS a unit");
    assert_eq!(paid_to(&sc, &xk(&w.b)) as i64, 20 * KAS, "B's margin back");
    let (s1, a1, cr) = apply_e(&w, &cr, &note, &e.pos.s.x.legs, 4_607);
    let (claim, _) = a1.claim.expect("B's claim of 900 KAS");
    let claim = find(&w, &s1, &claim.hash(), claim, 6_900);
    let fs = coin(&w.f, 4_608);
    let (bs, sp) = eb::call_pay_behind(&w.lib, &cr, &claim, &w.script("KpfResCallPayBilateral"), w.payer(&w.f, &fs)).unwrap();
    let ss = ok("B's claim paid its share", &bs, &w.keys);
    println!("T42-1: R held {} sompi at the market; B, whose position was worth nothing there, is paid {} as its share", rb.s.held, sp.paid);
    assert!(paid_to(&ss, &xk(&w.b)) as i64 >= sp.paid);
    assert!(sp.paid >= rb.s.held - KAS, "B is paid all R held but the keeper's fee and the call's hold");
}

// ---------------------------------------------------------------- A: a reserve no call can stand on

/// T42-2 (medium). The script's form for a row that adds nothing to the worth of the gross units (`KpfResStateShortBilateral`
/// 171-177: it names the first entry) is read by the worth, not by the row: a row of a market WITH units whose gross is
/// worth nothing at the call's price (one sub-unit of a market priced below one KAS a whole unit, at a scale of 10^8)
/// must name the first entry, while `KpfResAnswerRow` 241-254 asks a row with units to name its own market's entry. Where
/// that market is not first in the list's order no call of the reserve can stand: the rule's trace (`short_said`) is
/// refused by the script and by the reader; the trace with that row naming the first entry is taken and answered WRONG
/// at the row. R (A's reserve, 12 KAS) is short 10 at 10 in the market first in the order, against B in the position;
/// anyone matches A's resting order in the other market for one sub-unit at 0.5 KAS (a min fill of nothing, the tool's
/// default). At 13 KAS a call is due, and none stands: R's creditors are paid first come, and its losing legs stay open
/// until its owner closes them. As found; to turn when corrected.
#[test]
fn t42_2_a_dust_leg_in_a_later_market_keeps_a_reserve_from_any_call() {
    let w = world();
    let n = 10 * SC;
    let m2 = CMarket::testnet(CID, [0xc1; 32]);
    let (t1, t2) = (w.tpl(), w.tpl_of(&m2));
    let (tx, ty) = if first_of(&t1, &t2) { (t1, t2) } else { (t2, t1) };
    let half = P10 / 20;
    let mut r = open(&w, &w.a, 12 * KAS, 4_700);
    // R short 10 at 10 in X (row 0), against B long in the position.
    let long = place(&w, &order_in(&tx, &w.b, None, 1, n, P10, 20 * KAS, true), 4_701);
    let short = place(&w, &order_in(&tx, &w.a, Some(&r), 2, n, P10, 0, true), 4_702);
    let e1 = enter_in(&w, &tx, &long, &short, None, Some(&r), 0, n, P10, 4_703);
    r = Opened { r: e1.rb.clone().unwrap(), seed: r.seed };
    // A's resting order in Y, long 10 at 0.5 KAS, its min fill nothing; C matches one sub-unit of it (row 1).
    let long = place(&w, &order_in(&ty, &w.a, Some(&r), 1, n, half, 2 * BEHIND_LEAST, true), 4_704);
    let short = place(&w, &order_in(&ty, &w.c, None, 2, 1, half, KAS, true), 4_705);
    let e2 = enter_in(&w, &ty, &long, &short, Some(&r), None, 1, 1, half, 4_706);
    let rs = e2.ra.clone().unwrap();
    assert_eq!((rs.s.rows[0].gross, rs.s.rows[1].gross), (n, 1), "R: 10 units in X, one sub-unit in Y");
    let prices = [P13, half, 0, 0];
    assert!(rs.s.call_due(prices), "at 13 KAS in X a call of R is due");
    // The rule's trace names Y's own entry for Y's row; the row adds nothing to the worth of the gross.
    let (st, _, t) = short_said(&rs.s, prices, T0, rs.value as i64, xk(&w.c)).expect("the rule's call");
    assert_eq!((t.rows[1].at, t.rows[1].wg), (1, t.rows[0].wg), "Y's row names Y's entry and adds nothing");
    assert!(short_read(&rs.s, &t.said(), T0, rs.value as i64, xk(&w.c)).is_err(), "the reader refuses the rule's trace");
    let fc = coin(&w.c, 4_707);
    refused("the rule's call, its dust row naming its own entry", &eb::state_short_as(&w.lib, &rs, &w.script("KpfResStateShortBilateral"), &st, &t.said(), w.payer(&w.c, &fc)).unwrap(), &w.keys, 1);
    // The only form the script takes: Y's row naming the first entry, X's. It is answered WRONG at that row.
    let mut lie = t.clone();
    lie.rows[1].at = 0;
    let (st2, _) = short_read(&rs.s, &lie.said(), T0, rs.value as i64, xk(&w.c)).expect("the form the script holds");
    assert_eq!(rs.s.trace_row_judged(&lie, 2, true), Some(false), "a row of units naming another market's entry is wrong");
    let b = eb::state_short_as(&w.lib, &rs, &w.script("KpfResStateShortBilateral"), &st2, &lie.said(), w.payer(&w.c, &fc)).unwrap();
    let sg = ok("the call in the form the script holds", &b, &w.keys);
    let live = nth(&sg, 0, st2, LANDED);
    let fa = coin(&w.a, 4_708);
    let (bp, q) = thb::point_dispute(&w.lib, &live, &w.script("KpfStmtDisputePoint"), xk(&w.a), 2, w.payer(&w.a, &fa)).unwrap();
    let sq = ok("the owner disputes Y's row", &bp, &w.keys);
    let q = nth(&sq, 0, q, DISPUTED);
    let ff = coin(&w.f, 4_709);
    let (ba, right) = thb::reserve_answer_row_t(&w.lib, &q, &rs.s, &lie, 2, &w.script("KpfResAnswerRow"), xk(&w.f), w.payer(&w.f, &ff), None).unwrap();
    assert!(!right, "KpfResAnswerRow: the row names another market's entry");
    let sa = ok("the row answered WRONG", &ba, &w.keys);
    assert!(writes(&w, &sa, &rs.s.hash()), "R again, not called, the caller's bond lost");
}

// ---------------------------------------------------------------- C: a lapse, who gains

/// T42-3 (high; the tool). A right call disputed at its price by the reserve's owner lapses in the owner's favour: no
/// loop answers a price of a call (it says so, `bwatch_either.rs` 878-881), and the answer needs the committee's price
/// note of that market at the call's time with a node's witness (`statement answer --price-note --node`), within 600 DAA
/// (about a minute). R (A's, 12 KAS) is short 10 at 10 against B in the position; at 13 KAS a call is due. Twice: C
/// calls it (the rule's call), A disputes its price (point 5), nobody answers, and the point lapses: R again, not called;
/// A paid its bond and half of C's (the other half burned). Each round A gains half a bond and C loses a bond; R, short,
/// is never called, its notes paid first come between rounds. As found; to turn when corrected.
#[test]
fn t42_3_a_right_call_disputed_at_its_price_lapses_for_the_owner() {
    let w = world();
    let (_, rb) = short_book(&w, 4_800);
    assert!(rb.s.call_due([P13, 0, 0, 0]), "R is short at 13 KAS");
    let (mut a_gain, mut c_loss) = (0i64, 0i64);
    let mut rb = rb;
    for round in 0..2u32 {
        let k = 4_810 + 10 * round;
        let fc = coin(&w.c, k);
        let (b, st, t) = eb::state_short(&w.lib, &rb, &w.script("KpfResStateShortBilateral"), [P13, 0, 0, 0], T0, xk(&w.c), w.payer(&w.c, &fc)).expect("a call is due");
        assert_eq!(rb.s.trace_wrong_point(&t, true, &xk(&w.c), &st.outs, st.held, T0, [P13, 0, 0, 0]), None, "the rule's call at the market's price");
        let sg = ok("C calls R at 13", &b, &w.keys);
        let live = nth(&sg, 0, st, LANDED);
        let fa = coin(&w.a, k + 1);
        let (bp, q) = thb::point_dispute(&w.lib, &live, &w.script("KpfStmtDisputePoint"), xk(&w.a), trace_price_point(0), w.payer(&w.a, &fa)).unwrap();
        let sq = ok("the owner disputes the call's price", &bp, &w.keys);
        let q = nth(&sq, 0, q, DISPUTED);
        let ff = coin(&w.f, k + 2);
        let sl = ok("unanswered, the point lapses", &thb::point_lapse(&w.lib, &q, &w.script("KpfStmtDisputePoint"), w.payer(&w.f, &ff)).unwrap(), &w.keys);
        assert!(writes(&w, &sl, &rb.s.hash()), "R again, not called");
        let to_a = paid_to(&sl, &xk(&w.a)) as i64;
        assert_eq!(to_a, st.bond + st.bond / 2, "the owner: its bond back and half of the caller's");
        a_gain += to_a - st.bond;
        c_loss += st.bond;
        rb = find(&w, &sl, &rb.s.hash(), rb.s, 6_900);
    }
    println!("T42-3: two rounds; the owner gained {a_gain} sompi, the caller lost {c_loss}; R is short and never called");
    assert!(a_gain > 0 && c_loss > a_gain);
}

// ---------------------------------------------------------------- B: the payers' row map

/// B, checked (no finding): the payers' map of rows, two bits a leg. A's reserve backs A long 5 at 10 in X (row 0) and
/// short 5 at 10 in Y (row 1), against B in the position, merged across markets (both orders marked); B closes at 10 in
/// both. The note applied with the map swapped (each leg out of the other market's row: the books it would write
/// computed as the script writes them, so that only the market's check can refuse it), with both legs in row 0, and
/// with a bit beyond the legs: each refused at the script. The true map is taken.
#[test]
fn t42_b_the_payers_row_map_forged() {
    let w = world();
    let n = 5 * SC;
    let m2 = CMarket::testnet(CID, [0xc1; 32]);
    let (tx, ty) = (w.tpl(), w.tpl_of(&m2));
    let mut r = open(&w, &w.a, 300 * KAS, 4_900);
    let long = place(&w, &order_in(&tx, &w.a, Some(&r), 1, n, P10, 0, true), 4_901);
    let short = place(&w, &order_in(&tx, &w.b, None, 2, n, P10, 30 * KAS, true), 4_902);
    let e1 = enter_in(&w, &tx, &long, &short, Some(&r), None, 0, n, P10, 4_903);
    r = Opened { r: e1.ra.clone().unwrap(), seed: r.seed };
    let long = place(&w, &order_in(&ty, &w.b, None, 1, n, P10, 30 * KAS, true), 4_904);
    let short = place(&w, &order_in(&ty, &w.a, Some(&r), 2, n, P10, 0, true), 4_905);
    // (B long in Y is side A there; turned in the merge.)
    let e2 = enter_in(&w, &ty, &long, &short, None, Some(&r), 1, n, P10, 4_906);
    r = Opened { r: e2.rb.clone().unwrap(), seed: r.seed };
    let f = coin(&w.f, 4_907);
    let (b, m) = eb::merge_behind(&w.lib, &e1.pos, &e2.pos, &w.script("KpfBiMergeBehind"), By::Nobody, w.payer(&w.f, &f)).expect("a merge across markets");
    let sg = ok("two markets merged", &b, &w.keys);
    let pos = find(&w, &sg, &m.hash(), m, 6_000);
    // T42-5: the model nets A's long leg in X against its short leg in Y (`Either::netted` has no check of one market);
    // the script refuses it (`KpfBiNetBehind` 141: the two legs' 84 bytes of head equal). (A position as merged, its
    // second leg of 3 units, so that the two do not cancel whole.)
    assert_ne!(pos.s.x.legs[0].market, pos.s.x.legs[1].market);
    let mut fx = pos.s.clone();
    fx.x.legs[1].size = 3 * SC;
    let fpos = OLive { s: fx, op: op(4_913), ..pos.clone() };
    let f = vec![fund_at(xk(&w.f), 4_912, 20_000)];
    let (bn, _, _, _) = eb::net_behind(&w.lib, &fpos, &w.script("KpfBiNetBehind"), 0, 1, By::Both, w.payer(&w.f, &f)).expect("the model nets two markets");
    let sn = bn.sign(&w.keys).unwrap();
    assert!(!kpf_protocol::verify::verify(&sn.tx, &sn.entries).is_ok(), "the script refuses a net of two markets");
    let fb = coin(&w.b, 4_908);
    let (b, st, _, en) = eb::end_behind_at(&w.lib, &pos, &w.script(pos.s.named("KpfBiStateBehind")), KIND_POSITION_CLOSE, SIDE_B, &[P10, P10], T0, w.payer(&w.b, &fb)).expect("a close at a price a market");
    let sg = ok("B's close", &b, &w.keys);
    let live = nth(&sg, 0, st, LANDED);
    let f = coin(&w.f, 4_909);
    let sa = ok("the close applied", &tb::bilateral_apply(&w.lib, &live, &w.script("KpfStmtApply"), w.payer(&w.f, &f)).unwrap(), &w.keys);
    let note = find(&w, &sa, &en.note.hash(), en.note, 6_600);
    let legs = pos.s.x.legs.clone();
    let rs = r.r.s;
    let honest = apply(&rs, &note.s, &legs, note.value as i64).expect("the note applies");
    let script = w.script(eb::payer_of(legs.len()));
    // Each leg's row, as the script would write it under a map `map` (no market's check).
    let written = |map: &[usize]| -> Reserve {
        let mut s = honest.reserve;
        s.rows = rs.rows;
        for (i, l) in legs.iter().enumerate() {
            let q = map[i];
            let row = s.rows[q];
            let (rn, rg) = (row.net - units_as(note.s.side, l), row.gross - l.size);
            s.rows[q] = if rn == 0 && rg == 0 && row.entered == 0 { ReserveRow::EMPTY } else { ReserveRow { net: rn, gross: rg, ..row } };
        }
        s
    };
    let ix = |m: &[u8; 32]| rs.rows.iter().position(|x| x.key.market == *m).unwrap();
    let true_map: Vec<usize> = legs.iter().map(|l| ix(&l.market)).collect();
    assert_eq!(written(&true_map), honest.reserve, "the script's books under the true map are the model's");
    let packed = |map: &[usize]| map.iter().enumerate().map(|(i, q)| q << (2 * i)).sum::<usize>();
    let swapped: Vec<usize> = true_map.iter().map(|q| 1 - q).collect();
    for (what, map, extra) in [("swapped", swapped.clone(), 0usize), ("both in row 0", vec![0, 0], 0), ("a bit beyond the legs", true_map.clone(), 1 << 4)] {
        let forged = Applied { reserve: written(&map), row: Some(packed(&map) + extra), ..honest.clone() };
        if what == "swapped" {
            assert_ne!(forged.reserve, honest.reserve, "the swapped map would write other books");
        }
        let f = coin(&w.f, 4_910);
        refused(&format!("the note applied with the rows {what}"), &eb::apply_behind_as(&w.lib, &r.r, &note, &legs, &forged, &script, w.payer(&w.f, &f)).unwrap(), &w.keys, 1);
    }
    let f = coin(&w.f, 4_911);
    ok("the true map", &eb::apply_behind_as(&w.lib, &r.r, &note, &legs, &honest, &script, w.payer(&w.f, &f)).unwrap(), &w.keys);
}

// ---------------------------------------------------------------- B: the model over three markets

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn range(&mut self, lo: i64, hi: i64) -> i64 {
        lo + (self.next() % ((hi - lo + 1) as u64)) as i64
    }
    fn coin(&mut self) -> bool {
        self.next() % 2 == 0
    }
}

const MARKETS: [[u8; 32]; 3] = [[0x31; 32], [0x41; 32], [0x51; 32]];
fn mtpl(k: usize) -> BilateralTerms {
    BilateralTerms { t: terms(), market: MARKETS[k], committee: [0x32; 32], scale: SC, price_max: 100_000_000_000_000, dispute_period: 600, bond_bps: 1_000 }
}
fn mkey(n: u8) -> [u8; 32] {
    [n; 32]
}
fn mreserve(owner: u8, held: i64) -> Reserve {
    reserve_opened(terms(), mkey(owner), held, 1_000).seeded(&[owner ^ 0x55; 32], &mtpl(0).committee)
}
fn morder(k: usize, owner: u8, r: Option<&Reserve>, way: i64, units: i64, limit: i64, margin: i64, marked: bool) -> EitherOrder {
    EitherOrder {
        tpl: mtpl(k).hash(),
        owner: mkey(owner),
        sid: r.map(|r| r.sid).unwrap_or(NONE),
        direction: way + TAKES_BEHIND + if marked { ORDER_MARK } else { 0 },
        left: units,
        price: limit,
        margin: if r.is_some() { BEHIND_LEAST } else { margin },
        tip: 0,
        counter_margin: 0,
        margin_cap: 0,
        min_fill: 0,
        expiry: 0,
    }
}
/// The row a reserve takes a leg of `m` in: the market's own, else the first of no market.
fn row_for(rs: &Reserve, m: &[u8; 32]) -> Option<usize> {
    rs.rows.iter().position(|x| x.key.market == *m).or_else(|| rs.rows.iter().position(|x| *x == ReserveRow::EMPTY))
}

struct M {
    rs: Vec<Reserve>,
    pos: Vec<(Either, i64)>,
    notes: Vec<(EitherNote, Vec<XLeg>, i64)>,
    came: i64,
    left: i64,
    first: i64,
    /// Entries a reserve took while, at the entry's price in every row, a call of it was due (the gate reads one row).
    short_after: i64,
    entries: i64,
    done: std::collections::BTreeMap<&'static str, i64>,
}

impl M {
    fn at(&self, sid: &[u8; 32]) -> usize {
        self.rs.iter().position(|r| r.sid == *sid).expect("a reserve of the world")
    }
    fn coins(&self) -> i64 {
        self.rs.iter().map(|r| r.held).sum::<i64>() + self.pos.iter().map(|p| p.1).sum::<i64>() + self.notes.iter().map(|n| n.2).sum::<i64>()
    }
    /// Every coin accounted for; each reserve's row of each market what the positions and notes back in that market,
    /// and no market in two rows.
    fn check(&self, what: &str) {
        assert_eq!(self.coins(), self.first + self.came - self.left, "{what}: every coin is accounted for");
        for (i, r) in self.rs.iter().enumerate() {
            for m in &MARKETS {
                let (mut net, mut gross) = (0i64, 0i64);
                for (p, _) in &self.pos {
                    for s in [SIDE_A, SIDE_B] {
                        if p.sid_of(s) == r.sid {
                            for l in p.x.legs.iter().filter(|l| l.market == *m) {
                                net += units_as(s, l);
                                gross += l.size;
                            }
                        }
                    }
                }
                for (n, legs, _) in &self.notes {
                    for (who, s) in [(n.sid, n.side), (n.payee, 3 - n.side)] {
                        if who == r.sid && !legs.is_empty() {
                            for l in legs.iter().filter(|l| l.market == *m) {
                                net += units_as(s, l);
                                gross += l.size;
                            }
                        }
                    }
                }
                let rows: Vec<&ReserveRow> = r.rows.iter().filter(|x| x.key.market == *m).collect();
                assert!(rows.len() <= 1, "{what}: reserve {i} has one row a market at the most");
                let (rn, rg) = rows.first().map(|x| (x.net, x.gross)).unwrap_or((0, 0));
                assert_eq!((rn, rg), (net, gross), "{what}: reserve {i}'s row of market {:x} is what it backs there", m[0]);
            }
        }
    }
    fn enter(&mut self, g: &mut Rng) {
        let keys = [1u8, 1, 2, 2, 4, 3, 5];
        let la = keys[g.range(0, 6) as usize];
        let lb = loop {
            let k = keys[g.range(0, 6) as usize];
            if k != la {
                break k;
            }
        };
        let (mut ba, mut bb) = (la <= 3 && g.coin(), lb <= 3 && g.coin());
        if !ba && !bb {
            if la <= 3 {
                ba = true;
            } else if lb <= 3 {
                bb = true;
            } else {
                return;
            }
        }
        let k = g.range(0, 2) as usize;
        let n = g.range(1, 40) * SC / 4 + g.range(0, 3);
        let x = P10 * (k as i64 + 1) + g.range(-300, 300) * 1_000_000 + g.range(0, 7);
        let margin = worth(n, x, SC) * 3 / 10 + KAS;
        let marked = g.range(0, 9) > 0;
        let (ia, ib) = (la as usize - 1, lb as usize - 1);
        let long = morder(k, la, ba.then(|| &self.rs[ia]), 1, n, x, margin, marked);
        let short = morder(k, lb, bb.then(|| &self.rs[ib]), 2, n, x, margin, marked || g.range(0, 4) == 0);
        let Ok(m) = either_match(&mtpl(k), &long, long.value(), &short, short.value(), n, x) else { return };
        let leg = m.position.x.legs[0];
        let take_at = |rs: &Reserve, side: i64| row_for(rs, &leg.market).and_then(|r| take(rs, side, &leg, r).ok());
        let ta = if ba { take_at(&self.rs[ia], SIDE_A) } else { None };
        let tb_ = if bb { take_at(&self.rs[ib], SIDE_B) } else { None };
        if (ba && ta.is_none()) || (bb && tb_.is_none()) {
            return;
        }
        for (i, t) in [(ia, ta), (ib, tb_)] {
            if let Some(r) = t {
                self.rs[i] = r;
                self.entries += 1;
                let p: Vec<i64> = r.rows.iter().map(|row| if row.key.market == [0; 32] { 0 } else { P10 * (MARKETS.iter().position(|m| *m == row.key.market).unwrap() as i64 + 1) }).collect();
                if r.call_due([p[0], p[1], p[2], p[3]]) {
                    self.short_after += 1;
                }
            }
        }
        self.came += m.value;
        *self.done.entry("enter").or_insert(0) += 1;
        self.pos.push((m.position, m.value));
    }
    fn merge(&mut self, g: &mut Rng) {
        if self.pos.len() < 2 {
            return;
        }
        let s = g.range(0, self.pos.len() as i64 - 1) as usize;
        let l = self.pos.len();
        let Some((i, j, one, back)) = (0..l).flat_map(|a| (0..l).map(move |b| ((a + s) % l, b))).filter(|(a, b)| a != b).find_map(|(i, j)| {
            Either::merged(&self.pos[i].0, self.pos[i].1, 0, &self.pos[j].0, self.pos[j].1, 0, 6_000, By::Both).ok().map(|(one, back)| (i, j, one, back))
        }) else { return };
        let mk: std::collections::BTreeSet<[u8; 32]> = one.x.legs.iter().map(|l| l.market).collect();
        assert!(mk.len() == 1 || (self.pos[i].0.marked() && self.pos[j].0.marked()), "a merge across markets only of two marked positions");
        *self.done.entry(if mk.len() > 1 { "merge across markets" } else { "merge" }).or_insert(0) += 1;
        let (v1, v2) = (self.pos[i].1, self.pos[j].1);
        let back: i64 = back.iter().map(|b| b.1).sum();
        let v = v1 + v2 - back;
        assert_eq!(v, one.pot());
        self.left += back;
        let (a, b) = (i.max(j), i.min(j));
        self.pos.remove(a);
        self.pos.remove(b);
        self.pos.push((one, v));
    }
    fn net(&mut self, g: &mut Rng) {
        let Some(i) = (0..self.pos.len()).find(|i| self.pos[*i].0.x.legs.len() >= 2 && g.coin()) else { return };
        let (e, v) = self.pos[i].clone();
        let k = e.x.legs.len();
        let Some((ia, ib)) = (0..k).flat_map(|a| (a + 1..k).map(move |b| (a, b))).find(|(a, b)| e.x.legs[*a].dir != e.x.legs[*b].dir) else { return };
        let Ok((after, note, least, moved)) = e.netted(v, ia, ib, 0, 6_000, By::Both) else { return };
        if e.x.legs[ia].market != e.x.legs[ib].market {
            // T42-5, as found: the model nets two markets, which the script refuses (`t42_b_...`); not made here.
            *self.done.entry("net of two markets the model takes").or_insert(0) += 1;
            return;
        }
        self.came += least - moved;
        *self.done.entry("net").or_insert(0) += 1;
        let pieces = e.net_pieces(ia, ib).unwrap().to_vec();
        self.pos[i] = (after, v - moved);
        self.notes.push((note, pieces, least));
    }
    fn end(&mut self, g: &mut Rng, at: Option<i64>) -> bool {
        if self.pos.is_empty() {
            return false;
        }
        let i = g.range(0, self.pos.len() as i64 - 1) as usize;
        let (e, v) = self.pos[i].clone();
        let mp: Vec<i64> = (0..3).map(|k| at.map(|p| p * (k + 1)).unwrap_or_else(|| P10 * (k + 1) * g.range(50, 200) / 100 + g.range(0, 99))).collect();
        let prices: Vec<i64> = e.x.legs.iter().map(|l| mp[MARKETS.iter().position(|m| *m == l.market).unwrap()]).collect();
        let side = if g.coin() { SIDE_A } else { SIDE_B };
        let kind = if g.range(0, 3) == 0 { KIND_POSITION_LIQUIDATE } else { KIND_POSITION_CLOSE };
        let Ok((_, _, end_)) = e.ends_by(kind, side, &prices, T0, v) else { return false };
        let due = end_.due.map(|d| d.1).unwrap_or(0);
        assert_eq!(end_.note_value + due, v);
        self.left += due;
        self.notes.push((end_.note, e.x.legs.clone(), end_.note_value));
        self.pos.remove(i);
        *self.done.entry("end").or_insert(0) += 1;
        true
    }
    fn apply(&mut self, i: usize) -> bool {
        let (n, legs, v) = self.notes[i].clone();
        let r = self.at(&n.sid);
        let Ok(a) = apply(&self.rs[r], &n, &legs, v) else { return false };
        if let Some(packed) = a.row.filter(|_| !legs.is_empty()) {
            for (k, l) in legs.iter().enumerate() {
                let q = (packed >> (2 * k)) & 3;
                assert_eq!(self.rs[r].rows[q].key.market, l.market, "the map names each leg's own market's row");
            }
        }
        self.rs[r] = a.reserve;
        self.left += a.to_key + a.to_applier;
        self.notes.remove(i);
        if let Some((pn, pv)) = a.payee_note {
            self.notes.push((pn, legs, pv));
        }
        if let Some((cn, cv)) = a.claim {
            self.notes.push((cn, vec![], cv));
        }
        true
    }
}

/// B (model): random sequences over three markets of one committee, orders marked nine times in ten: entries in every
/// cell, merges (across markets only of marked positions), nets (of one market only), ends at a price a market, notes
/// applied in any order. After each step every coin is accounted for and each reserve's row of each market equals what
/// the positions and notes back in that market; each payer's map names each leg's own row. Counts the entries a
/// reserve took while a call of it was due at the entries' prices (the gate reads one row: SC-2, listed as unsafe).
#[test]
fn t42_e_rows_by_market_over_three_markets_in_the_model() {
    let (mut steps, mut short_after, mut entries) = (0usize, 0i64, 0i64);
    let mut done: std::collections::BTreeMap<&'static str, i64> = Default::default();
    for seed in 1..=16u64 {
        let mut g = Rng(0x2545_f491_4f6c_dd1d ^ (seed * 0x1000_0003));
        let rs: Vec<Reserve> = (1..=3u8).map(|k| mreserve(k, 150 * KAS + k as i64 * 37)).collect();
        let first = rs.iter().map(|r| r.held).sum();
        let mut m = M { rs, pos: vec![], notes: vec![], came: 0, left: 0, first, short_after: 0, entries: 0, done: Default::default() };
        for step in 0..240 {
            let act = g.range(0, 9);
            match act {
                0..=2 => m.enter(&mut g),
                3 | 4 => m.merge(&mut g),
                5 => m.net(&mut g),
                6 => {
                    m.end(&mut g, None);
                }
                _ => {
                    if !m.notes.is_empty() {
                        let i = g.range(0, m.notes.len() as i64 - 1) as usize;
                        m.apply(i);
                    }
                }
            }
            m.check(&format!("seed {seed} step {step} (act {act})"));
            steps += 1;
        }
        let mut rounds = 0;
        while !m.pos.is_empty() || m.notes.iter().any(|n| !n.1.is_empty()) {
            rounds += 1;
            assert!(rounds < 10_000, "seed {seed}: the sequence ends");
            if !m.pos.is_empty() {
                m.end(&mut g, Some(P10));
            }
            let mut i = 0;
            while i < m.notes.len() {
                if !m.apply(i) {
                    i += 1;
                }
            }
            m.check(&format!("seed {seed} closing"));
        }
        for (i, r) in m.rs.iter().enumerate() {
            assert!(r.rows.iter().all(|x| x.net == 0 && x.gross == 0), "seed {seed}: reserve {i}'s rows are empty");
        }
        short_after += m.short_after;
        entries += m.entries;
        for (k, v) in &m.done {
            *done.entry(k).or_insert(0) += v;
        }
    }
    println!("T42-E: {steps} steps over three markets; {short_after} of {entries} takes left the reserve with a call due at the entries' prices; done: {done:?}");
    assert!(done.get("merge across markets").copied().unwrap_or(0) > 20, "merges across markets were made");
}

/// B (model), the gate reads one row, with numbers: a reserve of 100 KAS takes one-sided legs in three markets, each
/// passing its row's gate (the row's upper requirement, 8.63 % of the leg's notional, within 100 KAS); after the third
/// its lower level is about 2.2 times what it holds, and a call of it is due at the very entry prices. Every side in the
/// position that entered against it was told its counter margin was met by the gate. Listed in the paper (SC-2); with
/// marks the three may stand in one position.
#[test]
fn t42_4_the_gate_reads_one_row_across_markets() {
    let mut rs = mreserve(1, 100 * KAS);
    let mut takes = vec![];
    for (k, m) in MARKETS.iter().enumerate() {
        // The largest leg whose row's upper requirement is within what the reserve holds: notional 1,150 KAS.
        let leg = XLeg { dir: SHORT, ..mtpl(k).leg(115 * SC, P10) };
        let _ = LONG;
        let r = row_for(&rs, m).unwrap();
        rs = take(&rs, SIDE_A, &leg, r).expect("each row's gate passes");
        takes.push(rs.requirement([P10, P10, P10, 0]));
    }
    let need = rs.requirement([P10, P10, P10, 0]);
    println!("T42-4: held {} sompi; the upper requirement after each take {:?}; a call due at the entry prices: {}", rs.held, takes, rs.call_due([P10, P10, P10, 0]));
    assert!(rs.call_due([P10, P10, P10, 0]), "short at the very prices it entered at");
    assert!(need.unwrap_or(0) > 2 * rs.held);
}
