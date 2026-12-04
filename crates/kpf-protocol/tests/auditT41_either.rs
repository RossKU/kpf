//! Review T41 at the engine: the position with a switch a side (249 bytes) as built at 787620e, what it gained since
//! review T40 (docs/DESIGN-RESERVE-EITHER-SIDE.md, "A reserve that cannot pay in full", "The call at the command line,
//! in the watch and in the Indexer", "Corrections of review T40"). The scripts run in the rusty-kaspa engine by the
//! builders of `either_build` and `thin_build`, as `either_engine.rs` runs them; the harness below is that file's (by
//! way of `auditT40_either.rs`). The last test is the model's alone.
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
use kpf_protocol::state::{LONG, SHORT};
use kpf_protocol::either::*;
use kpf_protocol::either_build::{self as eb, Behind};
use kpf_protocol::oracle_build::{OBuilt, OLive, OSigned};
use kpf_protocol::reserve::{Called, Reserve, NOTE_MIN};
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

/// The end `kind` on `side` at the price `p` (every leg's): stated, applied. The note written and the end.
fn end(w: &W, pos: &OLive<Either>, kind: i64, side: i64, p: i64, n: u32) -> (OLive<EitherNote>, EitherEnd) {
    let st_key = pos.s.x.key_of(stater_of(kind, side)).unwrap();
    let who = w.who_of(&st_key);
    let f = coin(who, n);
    let (b, st, _, e) = eb::end_behind(&w.lib, pos, &w.script(pos.s.named("KpfBiStateBehind")), kind, side, p, T0, w.payer(who, &f)).expect("a statement");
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

/// The call of `r` at the price `p` stated by C and applied after its dispute period: the reserve called and the call.
fn call(w: &W, r: &OLive<Reserve>, p: i64, n: u32) -> (OLive<Reserve>, OLive<Called>) {
    let f = coin(&w.c, n);
    let (b, st, _) = eb::state_short(&w.lib, r, &w.script("KpfResStateShortBilateral"), [p, 0, 0, 0], T0, xk(&w.c), w.payer(&w.c, &f)).expect("a call is due");
    let sg = ok("a call stated", &b, &w.keys);
    let live = nth(&sg, 0, st, LANDED);
    let f = coin(&w.f, n + 1);
    let sa = ok("the call applied", &tb::bilateral_apply(&w.lib, &live, &w.script("KpfStmtApply"), w.payer(&w.f, &f)).unwrap(), &w.keys);
    let pay = if r.s.held >= terms().keeper_fee_min { terms().keeper_fee_min } else { 0 };
    let (cr, cl) = r.s.called_at([p, 0, 0, 0], T0, pay);
    (find(w, &sa, &cr.hash(), cr, 6_700), find(w, &sa, &cl.hash(), cl, 6_700))
}

/// A position of the called reserve closed at the call's price (the other side's reserve shown where both sides are
/// behind): the note, the call again, the transaction.
fn call_close(w: &W, pos: &OLive<Either>, cl: &OLive<Called>, side: i64, other: Option<&OLive<Reserve>>, n: u32) -> (OLive<EitherNote>, OLive<Called>, OSigned) {
    let f = coin(&w.f, n);
    let (b, e) = eb::call_close_behind(&w.lib, pos, cl, &w.script("KpfResCallCloseBehind"), side, other, w.payer(&w.f, &f)).expect("a call close");
    let sg = ok("a position closed at the call's price", &b, &w.keys);
    (find(w, &sg, &e.note.hash(), e.note, 6_800), find(w, &sg, &cl.s.hash(), cl.s, 6_800), sg)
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

// ---------------------------------------------------------------- A1 and C: a call the reader cannot rebuild

/// T41-2 (critical). A's reserve R holds 300 KAS and backs A short 10 at 10 against B long in the position with 20 KAS;
/// the market is at 10, R far above its lower level. B calls R at 100 KAS a unit with a trace that is the model's at
/// that price but for one byte no script reads: the price place of the fourth row, a row of no market (3 for 0).
/// `KpfResStateShortBilateral` takes it (it judges no row) and writes its own outputs. The watch and the Indexer
/// rebuild a call from the prices it says (`bwatch_either.rs` 386-389: `short_said` of `Draw::read`), which gives the
/// honest trace and another statement: its hash is not the output's, and `bsync.rs` 443 leaves the output unread. So
/// nobody disputes it. Applied after its 600 DAA, R is called at 100; B closes its own position at the call's price
/// (a gain of 900 KAS, a claim) and is paid R's whole 300.7 KAS as its share, its margin back besides, its bond back
/// and the keeper's fee. At the market B's position was worth nothing. As found; to turn when corrected.
#[test]
fn t41_2_a_call_the_reader_cannot_rebuild_takes_a_healthy_reserve() {
    let w = world();
    let n = 10 * SC;
    let p100 = 10 * P10;
    let oa = open(&w, &w.a, 300 * KAS, 5_600);
    let long = place(&w, &order(&w, &w.b, None, 1, n, P10, 20 * KAS), 5_601);
    let short = place(&w, &order(&w, &w.a, Some(&oa), 2, n, P10, 0), 5_602);
    let e = enter(&w, &long, &short, None, Some(&oa), n, P10, 5_603);
    let rb = e.rb.clone().unwrap();
    assert!(!rb.s.call_due([P10, 0, 0, 0]), "R is healthy at the market's price");
    let (st, _, t) = short_said(&rb.s, [p100, 0, 0, 0], T0, rb.value as i64, xk(&w.b)).unwrap();
    let mut lie = t.clone();
    assert_eq!(lie.rows[3].at, 0);
    lie.rows[3].at = 3;
    let st2 = Statement { arg: lie.arg(), ..st };
    // CORRECTED (b): the byte no answer reads is held to one form by the script, and by the reader's model.
    assert!(short_read(&rb.s, &lie.said(), T0, rb.value as i64, xk(&w.b)).is_err(), "the model refuses the free byte");
    let f = coin(&w.b, 5_604);
    let b = eb::state_short_as(&w.lib, &rb, &w.script("KpfResStateShortBilateral"), &st2, &lie.said(), w.payer(&w.b, &f)).unwrap();
    refused("B's call at 100, one byte nothing reads changed", &b, &w.keys, 1);
    // CORRECTED (a): the call at 100 with the trace the rule writes is read from its bytes as the script took it, judged
    // at the market's price (point 5, its price), disputed there, and unanswerable: past the period it lapses, the
    // reserve again, B's bond lost.
    let (read, _) = short_read(&rb.s, &t.said(), T0, rb.value as i64, xk(&w.b)).expect("the reader rebuilds it");
    assert_eq!(read.hash(), st.hash(), "the reader's statement is the one written");
    let f = coin(&w.b, 5_605);
    let b = eb::state_short_as(&w.lib, &rb, &w.script("KpfResStateShortBilateral"), &st, &t.said(), w.payer(&w.b, &f)).unwrap();
    let sg = ok("B's call at 100, as the rule writes it at that price", &b, &w.keys);
    assert!(writes(&w, &sg, &read.hash()), "the output is the reader's");
    assert_eq!(rb.s.trace_wrong_point(&t, true, &xk(&w.b), &st.outs, st.held, T0, [P10, 0, 0, 0]), Some(5), "judged at the market: its price");
    let live = nth(&sg, 0, st, LANDED);
    let f = coin(&w.a, 5_606);
    let (bp, q) = thb::point_dispute(&w.lib, &live, &w.script("KpfStmtDisputePoint"), xk(&w.a), 5, w.payer(&w.a, &f)).unwrap();
    let sq = ok("the price disputed", &bp, &w.keys);
    let q = nth(&sq, 0, q, DISPUTED);
    let f = coin(&w.f, 5_607);
    let sl = ok("unanswered, the point lapses", &thb::point_lapse(&w.lib, &q, &w.script("KpfStmtDisputePoint"), w.payer(&w.f, &f)).unwrap(), &w.keys);
    assert!(writes(&w, &sl, &rb.s.hash()), "the reserve again, not called");
    assert!(paid_to(&sl, &xk(&w.a)) as i64 >= st.bond + st.bond / 2, "the disputer: its bond and half of the caller's");
    let _ = (p100, e, terms());
}

/// T41-2 (c): every byte of a right call's trace changed, one at a time. Each mutant is refused by the script, or read
/// by the reader (the statement it rebuilds from the bytes said is the output the script wrote), judged at the market's
/// prices and disputed at its first wrong point, where the built answer is WRONG (an end, a row) or nobody can answer it
/// (a price no committee note says: it lapses); or it is the rule's own call at prices within the tolerance. No mutant
/// stands that no reader can read.
#[test]
fn t41_2c_every_byte_of_a_call_is_refused_or_read_and_convicted() {
    let w = world();
    let (_, rb) = short_book(&w, 5_700);
    let market = [P13, 0, 0, 0];
    let (st, _, t) = short_said(&rb.s, market, T0, rb.value as i64, xk(&w.c)).unwrap();
    let honest = t.said();
    let (mut refused_n, mut convicted, mut right_calls) = (0, 0, 0);
    for i in 0..honest.len() {
        let mut said = honest.clone();
        said[i] ^= 0x01;
        let f = coin(&w.c, 5_710);
        let read = short_read(&rb.s, &said, T0, rb.value as i64, xk(&w.c));
        // (Where the reader refuses it, the statement the script would write of it by its shape, if it took it.)
        let st2 = match (read.as_ref().ok().map(|(s, _)| *s), short_written(&rb.s, &said, T0, rb.value as i64, xk(&w.c))) {
            (Some(s), _) | (None, Ok((s, _))) => s,
            (None, Err(_)) => Statement { arg: kpf_protocol::committee::blake2b(&said), ..st },
        };
        let b = eb::state_short_as(&w.lib, &rb, &w.script("KpfResStateShortBilateral"), &st2, &said, w.payer(&w.c, &f)).unwrap();
        let sg = b.sign(&w.keys).unwrap();
        let v = kpf_protocol::verify::verify(&sg.tx, &sg.entries);
        if !v.input_ok(1) {
            refused_n += 1;
            continue;
        }
        assert!(read.is_ok(), "byte {i}: the script took a call the reader cannot read");
        let tm = kpf_protocol::reserve::Traced::read(&said).unwrap_or_else(|| panic!("byte {i}: a trace the script takes is one"));
        match rb.s.trace_wrong_point(&tm, true, &xk(&w.c), &st2.outs, st2.held, T0, market) {
            None => {
                assert!((0..tm.list.len()).all(|e| rb.s.trace_price_right(&tm, e + 1, P13)), "byte {i}: judged right, so the rule's call at a price within the tolerance");
                right_calls += 1;
            }
            Some(pt) => {
                let live = nth(&sg, 0, st2, LANDED);
                let f = coin(&w.a, 5_711);
                let (bp, q) = thb::point_dispute(&w.lib, &live, &w.script("KpfStmtDisputePoint"), xk(&w.a), pt, w.payer(&w.a, &f)).unwrap();
                let sq = ok("a mutant disputed", &bp, &w.keys);
                let q = nth(&sq, 0, q, DISPUTED);
                let f = coin(&w.f, 5_712);
                let (b, right) = if pt == 0 {
                    thb::answer_call_t(&w.lib, &q, &rb.s, &tm, &w.script("KpfResAnswerCall"), xk(&w.f), w.payer(&w.f, &f), None).unwrap()
                } else if pt < kpf_protocol::reserve::trace_price_point(0) {
                    thb::reserve_answer_row_t(&w.lib, &q, &rb.s, &tm, pt, &w.script("KpfResAnswerRow"), xk(&w.f), w.payer(&w.f, &f), None).unwrap()
                } else {
                    (thb::point_lapse(&w.lib, &q, &w.script("KpfStmtDisputePoint"), w.payer(&w.f, &f)).unwrap(), false)
                };
                assert!(!right, "byte {i}: the point {pt} the reader disputes is answered RIGHT");
                let sa = ok("a mutant answered wrong, or lapsed", &b, &w.keys);
                assert!(writes(&w, &sa, &rb.s.hash()), "byte {i}: the reserve again");
                convicted += 1;
            }
        }
    }
    println!("T41-2 (c): {} bytes; refused {refused_n}, read and convicted {convicted}, the rule's call within the tolerance {right_calls}", honest.len());
    assert_eq!(refused_n + convicted + right_calls, honest.len());
}

// ---------------------------------------------------------------- C: a call's rows and prices, unanswered

/// T41-1 (high; the tool, not the scripts). A call that is the rule's, disputed by the called reserve's owner at a row
/// (point 1): the built `KpfResAnswerRow` answers it RIGHT (anyone may send it), but no tool sends it (the loop answers
/// point 0 alone, `bwatch_either.rs` 815; the command line refuses the answer of a row, `either_cmds.rs` 1349, and
/// every lapse of this form, 126). Unanswered, the point lapses after the dispute period: the reserve again, not
/// called, and the owner paid its bond and half of the caller's (the other half burned). CORRECTED in the tool: the
/// loop of the caller and of every creditor of the reserve answers a disputed row by this answer within the period, and
/// `statement answer --point N` sends it (`auditT41_cli`, turned); what follows is a point nobody answered.
#[test]
fn t41_1_a_right_call_disputed_at_its_row_lapses_unanswered() {
    let w = world();
    let (_, rb) = short_book(&w, 5_000);
    assert!(rb.s.call_due([P13, 0, 0, 0]), "R is short at 13 KAS: a call is due");
    let f = coin(&w.c, 5_010);
    let (b, st, t) = eb::state_short(&w.lib, &rb, &w.script("KpfResStateShortBilateral"), [P13, 0, 0, 0], T0, xk(&w.c), w.payer(&w.c, &f)).expect("a call is due");
    let sg = ok("C calls R at 13", &b, &w.keys);
    let live = nth(&sg, 0, st, LANDED);
    assert_eq!(st.bond, rb.s.call_bond());
    println!("the call's bond: {} sompi (R holds {})", st.bond, rb.s.held);
    // The owner disputes the call's first row, which is the rule's.
    let f = coin(&w.a, 5_011);
    let (bp, q) = thb::point_dispute(&w.lib, &live, &w.script("KpfStmtDisputePoint"), xk(&w.a), 1, w.payer(&w.a, &f)).unwrap();
    let sq = ok("the owner disputes the row (point 1)", &bp, &w.keys);
    let q = nth(&sq, 0, q, DISPUTED);
    // The built answer of a row would keep the call: RIGHT, the call standing again.
    let f = coin(&w.f, 5_012);
    let (ba, right) = thb::reserve_answer_row_t(&w.lib, &q, &rb.s, &t, 1, &w.script("KpfResAnswerRow"), xk(&w.f), w.payer(&w.f, &f), None).unwrap();
    assert!(right, "the row is the rule's");
    let sa = ok("the row answered RIGHT by KpfResAnswerRow", &ba, &w.keys);
    assert!(writes(&w, &sa, &st.again().hash()), "the call stands again");
    // Nobody sends it: the point lapses. The reserve is written again uncalled, and the owner is paid its bond and
    // half of the caller's.
    let f = coin(&w.f, 5_013);
    let bl = thb::point_lapse(&w.lib, &q, &w.script("KpfStmtDisputePoint"), w.payer(&w.f, &f)).unwrap();
    let sl = ok("the point lapses", &bl, &w.keys);
    assert!(writes(&w, &sl, &rb.s.hash()), "the reserve again, not called");
    assert_eq!(paid_to(&sl, &xk(&w.a)) as i64, st.bond + st.bond / 2, "the owner: its bond and half of the caller's");
}

/// T41-1, the other side of it: a call whose end is the rule's as said but whose first row is not (the reserve is not
/// short). The watch judges it as said (review T39-2's lesson holds: point 0 would be answered RIGHT, and the watch
/// disputes point 1, `trace_wrong_point`); the built `KpfResAnswerRow` answers point 1 WRONG (the reserve again, the
/// caller's bond lost). No tool sends that answer or a lapse, so the reserve waits as a disputed point, every note on
/// it, every entry and every withdrawal with it, until somebody builds one by hand. As found; to turn when corrected.
#[test]
fn t41_1b_a_wrong_row_is_disputed_and_waits() {
    let w = world();
    let n = 10 * SC;
    let oa = open(&w, &w.a, 300 * KAS, 5_100);
    let long = place(&w, &order(&w, &w.b, None, 1, n, P10, 20 * KAS), 5_101);
    let short = place(&w, &order(&w, &w.a, Some(&oa), 2, n, P10, 0), 5_102);
    let e = enter(&w, &long, &short, None, Some(&oa), n, P10, 5_103);
    let rb = e.rb.unwrap();
    assert!(!rb.s.call_due([P10, 0, 0, 0]));
    let (st, _, t) = short_said(&rb.s, [P10, 0, 0, 0], T0, rb.value as i64, xk(&w.c)).unwrap();
    // The forgery: every row's signed sum 400 KAS lower (rows 2 to 4 carry row 1's sums), so the end follows from what
    // is said; the outputs are the script's and stay as they are.
    let mut lie = t.clone();
    for r in lie.rows.iter_mut() {
        r.sn -= 400 * KAS;
    }
    let st2 = Statement { arg: lie.arg(), ..st };
    assert!(rb.s.call_trace_end_right(&lie, &xk(&w.c), &st2.outs, st2.held, T0), "point 0 is the rule's as said");
    assert_eq!(rb.s.trace_wrong_point(&lie, true, &xk(&w.c), &st2.outs, st2.held, T0, [P10, 0, 0, 0]), Some(1), "the watch disputes the row");
    let f = coin(&w.c, 5_104);
    let b = eb::state_short_as(&w.lib, &rb, &w.script("KpfResStateShortBilateral"), &st2, &lie.said(), w.payer(&w.c, &f)).unwrap();
    let sg = ok("the lie stated (the script judges no row)", &b, &w.keys);
    let live = nth(&sg, 0, st2, LANDED);
    let f = coin(&w.a, 5_105);
    let (bp, q) = thb::point_dispute(&w.lib, &live, &w.script("KpfStmtDisputePoint"), xk(&w.a), 1, w.payer(&w.a, &f)).unwrap();
    let sq = ok("the row disputed", &bp, &w.keys);
    let q = nth(&sq, 0, q, DISPUTED);
    let f = coin(&w.f, 5_106);
    let (ba, right) = thb::reserve_answer_row_t(&w.lib, &q, &rb.s, &lie, 1, &w.script("KpfResAnswerRow"), xk(&w.f), w.payer(&w.f, &f), None).unwrap();
    assert!(!right);
    let sa = ok("the row answered WRONG (built, sent by no tool)", &ba, &w.keys);
    assert!(writes(&w, &sa, &rb.s.hash()), "the reserve again");
}

// ---------------------------------------------------------------- A: a chain of defaults, counted

/// T41-3 (medium; the paper's 5.1, counted). X (A's reserve, 10 KAS) is short 10 at 10 against Y (W's reserve, 15
/// KAS), both behind; Y is short 10 at 10 against Z (C) in the position with 30 KAS: Y is hedged, net nothing, and
/// passed every gate. The price goes to 15. X is called; its position closed at the call's price writes Y a claim of
/// 50 KAS and takes Y's long leg out, nothing paid. Y, hedged until then, is now short 10 with its gain a claim: it is
/// called too, its position with Z closed at 15, and Z's 50 KAS gain is a claim on Y. X's share (all it held) goes into
/// Y first, raising Z's share. Counted: Z, who faced only a hedged reserve, is paid what Y held; Y's owner loses all of
/// its reserve; what X could not pay falls on both.
#[test]
fn t41_3_one_default_calls_the_next() {
    let w = world();
    let n = 10 * SC;
    let ox = open(&w, &w.a, 10 * KAS, 5_200);
    let oy = open(&w, &w.w, 15 * KAS, 5_201);
    // P1: Y long (side A), X short (side B), both behind.
    let long = place(&w, &order(&w, &w.w, Some(&oy), 1, n, P10, 0), 5_202);
    let short = place(&w, &order(&w, &w.a, Some(&ox), 2, n, P10, 0), 5_203);
    let e1 = enter(&w, &long, &short, Some(&oy), Some(&ox), n, P10, 5_204);
    let oy = Opened { r: e1.ra.clone().unwrap(), seed: oy.seed };
    let x = e1.rb.clone().unwrap();
    // P2: Z (C) long in the position with 30 KAS, Y short behind.
    let long = place(&w, &order(&w, &w.c, None, 1, n, P10, 30 * KAS), 5_205);
    let short = place(&w, &order(&w, &w.w, Some(&oy), 2, n, P10, 0), 5_206);
    let e2 = enter(&w, &long, &short, None, Some(&oy), n, P10, 5_207);
    let y = e2.rb.clone().unwrap();
    assert_eq!((y.s.rows[0].net, y.s.rows[0].gross), (0, 20 * SC), "Y is hedged: net nothing, gross 20 units");
    assert!(!y.s.call_due([P15, 0, 0, 0]), "Y is not short at 15 while X pays");
    assert!(x.s.call_due([P15, 0, 0, 0]), "X is short at 15");
    // X called at 15; P1 closed at the call's price: X's note asks 50 KAS for Y's reserve.
    let (xc, xcall) = call(&w, &x, P15, 5_210);
    let (note, _, _) = call_close(&w, &e1.pos, &xcall, SIDE_B, Some(&y), 5_212);
    assert_eq!((note.s.sid, note.s.payee, note.s.asked), (x.s.sid, y.s.sid, 50 * KAS));
    let legs1 = e1.pos.s.x.legs.clone();
    let (s1, a1, xc) = apply_e(&w, &xc, &note, &legs1, 5_213);
    assert_eq!(a1.paid, 0, "a called reserve pays nothing first");
    let (claim_x, _) = a1.claim.expect("a claim of 50 KAS for Y's reserve");
    let claim_x = find(&w, &s1, &claim_x.hash(), claim_x, 6_900);
    let (pn, _) = a1.payee_note.expect("Y's note: its long leg leaves, 50 KAS owed to it");
    let pn = find(&w, &s1, &pn.hash(), pn, 6_900);
    let (_, _, y) = apply_e(&w, &y, &pn, &legs1, 5_214);
    assert_eq!(owed_to(&y.s), 50 * KAS);
    // Y, hedged a moment ago, is now short 10 with its gain a claim on X.
    assert!(y.s.call_due([P15, 0, 0, 0]), "Y is short at 15 once X's call has taken its gain");
    // X's share goes into Y first (all X holds), then Y is called at 15 and P2 closed: Z's gain is a claim on Y.
    let (s2, sp, _) = share(&w, &xc, &claim_x, 5_220);
    let (coins, _) = sp.coins.expect("a share to a reserve is paid into it");
    let coins = find(&w, &s2, &coins.hash(), coins, 7_000);
    let (_, _, y) = apply_e(&w, &y, &coins, &[], 5_221);
    let x_paid = sp.paid;
    assert!(y.s.call_due([P15, 0, 0, 0]), "Y is still short with X's share in");
    let (yc, ycall) = call(&w, &y, P15, 5_230);
    let (note2, _, sc2) = call_close(&w, &e2.pos, &ycall, SIDE_B, None, 5_232);
    assert_eq!((note2.s.sid, note2.s.key, note2.s.asked), (y.s.sid, xk(&w.c), 50 * KAS));
    assert_eq!(paid_to(&sc2, &xk(&w.c)) as i64, 30 * KAS, "Z's margin back");
    let legs2 = e2.pos.s.x.legs.clone();
    let (s3, a3, yc) = apply_e(&w, &yc, &note2, &legs2, 5_233);
    let (claim_z, _) = a3.claim.expect("Z's claim on Y");
    let claim_z = find(&w, &s3, &claim_z.hash(), claim_z, 6_900);
    let (s4, sp4, _) = share(&w, &yc, &claim_z, 5_240);
    let z_paid = sp4.paid;
    assert!(paid_to(&s4, &xk(&w.c)) as i64 >= z_paid);
    println!("T41-3 (sompi): X held {} and paid Y {}; Y held {} and paid Z {} of {} owed; Z lost {}; Y is still owed {} by X", 10 * KAS, x_paid, 15 * KAS, z_paid, 50 * KAS, 50 * KAS - z_paid, owed_to(&y.s));
    assert!(z_paid < 30 * KAS, "Z, who faced only a hedged reserve that met every gate, is paid less than 30 of 50 KAS");
    assert!(x_paid < 12 * KAS);
}

// ---------------------------------------------------------------- A: both reserves called

/// T41-4 (medium; the paper says it). A position of two reserves both called: whoever closes it first chooses which
/// call's price it closes at. X long 10 at 10 (A's reserve) against Y short (W's reserve); X called at 15, Y at 10. The
/// close by X's call writes Y's note asking 50 KAS for X; the close by Y's call writes B's note asking nothing. Both are
/// taken by the engine: the choice is worth 50 KAS (|15 - 10| x 10 units) between the two reserves' creditors, and the
/// first sender has it. CORRECTED: where both sides are behind the close shows the other side's reserve and takes the
/// earlier call; the close by the later call is refused by the model and at the script.
#[test]
fn t41_4_two_calls_the_first_closer_chooses_the_price() {
    let w = world();
    let n = 10 * SC;
    let ox = open(&w, &w.a, 300 * KAS, 5_300);
    let oy = open(&w, &w.w, 300 * KAS, 5_301);
    let long = place(&w, &order(&w, &w.a, Some(&ox), 1, n, P10, 0), 5_302);
    let short = place(&w, &order(&w, &w.w, Some(&oy), 2, n, P10, 0), 5_303);
    let e = enter(&w, &long, &short, Some(&ox), Some(&oy), n, P10, 5_304);
    let (x, y) = (e.ra.clone().unwrap(), e.rb.clone().unwrap());
    // The two calls, written by hand (as `a_call_closes_every_form` does): X's at 15 and Y's, later, at 10.
    let (xr, cx) = x.s.called_at([P15, 0, 0, 0], T0, 0);
    let (yr, cy) = y.s.called_at([P10, 0, 0, 0], T0 + 1_000, 0);
    let cxl = OLive { s: cx, value: kpf_protocol::reserve::CALL_HOLD as u64, id: x.id, op: op(5_310), daa: 6_700 };
    let cyl = OLive { s: cy, value: kpf_protocol::reserve::CALL_HOLD as u64, id: y.id, op: op(5_311), daa: 7_700 };
    let xrl = OLive { s: xr, op: op(5_314), ..x.clone() };
    let yrl = OLive { s: yr, op: op(5_315), ..y.clone() };
    // By the earlier call (X's), Y's reserve shown: taken, Y owes X 50 KAS.
    let (nx, _, sx) = call_close(&w, &e.pos, &cxl, SIDE_A, Some(&yrl), 5_312);
    assert_eq!((nx.s.sid, nx.s.payee, nx.s.asked), (y.s.sid, x.s.sid, 50 * KAS), "by X's call: Y owes X 50 KAS");
    assert!(writes(&w, &sx, &yr.hash()), "Y's reserve written again as it is");
    // By the later call (Y's), X's reserve shown called earlier: refused, by the model and at the script.
    let f = coin(&w.f, 5_313);
    assert!(eb::call_close_behind(&w.lib, &e.pos, &cyl, &w.script("KpfResCallCloseBehind"), SIDE_B, Some(&xrl), w.payer(&w.f, &f)).is_err(), "CORRECTED: the later call does not close it");
    let (ey, _, _) = e.pos.s.call_closed(&cy, SIDE_B).unwrap();
    refused("the close by the later call", &eb::call_close_behind_as(&w.lib, &e.pos, &cyl, &w.script("KpfResCallCloseBehind"), SIDE_B, 0, &ey, Some(&xrl), w.payer(&w.f, &f)).unwrap(), &w.keys, 1);
    refused("the close showing no other reserve", &eb::call_close_behind_as(&w.lib, &e.pos, &cyl, &w.script("KpfResCallCloseBehind"), SIDE_B, 0, &ey, None, w.payer(&w.f, &f)).unwrap(), &w.keys, 1);
    // X's reserve shown before X was called: Y's call is the earlier then, and closes.
    let (ny, _, _) = call_close(&w, &e.pos, &cyl, SIDE_B, Some(&x), 5_316);
    assert_eq!(ny.s.asked, 0, "by Y's call while X is not called: nothing");
}

// ---------------------------------------------------------------- A: what claims owe a reserve

/// T41-5 (low). What claims owe a reserve (84..93) stays above nothing when the note of coins that pays it is applied
/// before the note of legs that counted it. R (A's, 20 KAS) short 10 at 10 against W's reserve long, both behind; W
/// closes at 15: R pays 20.8 KAS into W's note of legs (which asks the 29.2 KAS still owed) and writes W a claim of
/// 29.2 KAS. A adds 40 KAS; the claim is applied, paying 29.2 KAS into a note of coins of W. Applied in the other order
/// (coins first, legs second) W has had all of its 50 KAS and still counts 29.2 KAS owed to it: its owner withdraws
/// nothing until it writes off what it is in fact not owed. As found; to turn when corrected.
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
    // A adds 40 KAS; the claim is paid into W's note of coins.
    let fa = coin(&w.a, 5_408);
    let (bd, next) = thb::reserve_deposit(&w.lib, &rx, &w.script("KpfBackedDeposit"), 40 * KAS, w.payer(&w.a, &fa)).unwrap();
    let sd = ok("A adds 40 KAS", &bd, &w.keys);
    let rx = find(&w, &sd, &next.hash(), next, 6_950);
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
    // A count below nothing holds no withdrawal; above nothing it does, as before.
    let fw = coin(&w.w, 5_412);
    let (bw, _) = eb::withdraw_behind(&w.lib, &rw2, &w.script("KpfResWithdrawBilateral"), KAS, w.payer(&w.w, &fw)).unwrap();
    ok("W withdraws while its count is below nothing", &bw, &w.keys);
    let (bw, _) = eb::withdraw_behind(&w.lib, &rw3, &w.script("KpfResWithdrawBilateral"), rw3.s.held, w.payer(&w.w, &fw)).unwrap();
    ok("W withdraws all once both notes are applied", &bw, &w.keys);
    let held_up = OLive { s: Reserve { cooldown: 1, ..rw3.s }, ..rw3.clone() };
    assert!(withdrawn(&held_up.s, KAS).is_err(), "a count above nothing still holds the withdrawal");
}

// ---------------------------------------------------------------- A: a share below a note's least

/// T41-6 (low). A claim whose share is below a ledger note's least (0.2 KAS) is never paid while nothing more comes in,
/// and a call ends only where every claim is whole: what the reserve holds for such claims stays in it, called for good,
/// that no script can take. A called reserve whose rows are empty owing ten claims of 5 KAS and holding 1.5 KAS (3 %):
/// each share is 0.15 KAS, refused at the script; the call cannot end. As found; to turn when corrected.
#[test]
fn t41_6_a_share_below_a_least_waits_for_good() {
    let w = world();
    let oa = open(&w, &w.a, 10 * KAS, 5_500);
    let rs = Reserve { called: T0, owed: 50 * KAS, basis: 50 * KAS, held: 150_000_000, ..oa.r.s };
    let rl = OLive { s: rs, value: (150_000_000 + KAS) as u64, op: op(5_501), ..oa.r.clone() };
    let claim = claim_of(rs.sid, 0, NONE, xk(&w.b), 5 * KAS);
    let cl = OLive { s: claim, value: NOTE_MIN as u64, id: oa.r.id, op: op(5_502), daa: 6_900 };
    assert!(share_paid(&rs, &claim, NOTE_MIN).is_err(), "the model: its part is below a note's least, it waits");
    let p = 15_000_000;
    let forged = SharePaid { reserve: Reserve { held: rs.held - p, basis: rs.basis - p, claims: kpf_protocol::reserve::Claims { paid1: rs.claims.paid1 + p, ..rs.claims }, ..rs }, paid: p, to_key: p, coins: None, again: Some(EitherNote { side: p, ..claim }) };
    let f = coin(&w.f, 5_503);
    refused("a share of 0.15 KAS paid by anyone, the claim kept", &eb::call_pay_behind_as(&w.lib, &rl, &cl, &w.script("KpfResCallPayBilateral"), &forged, w.payer(&w.f, &f)).unwrap(), &w.keys, 1);
    let (_, call) = oa.r.s.called_at([P10, 0, 0, 0], T0, 0);
    assert!(rs.call_off(&call).is_err(), "the call does not end while claims are owed");
    // CORRECTED: the claim's key ends it, its part of 0.15 KAS paid with the claim's own 0.2 KAS, the rest written off:
    // what the reserve owes is 4.85 KAS less. Ten such ends leave it owing nothing it has not paid, and the call ends.
    let fb = coin(&w.b, 5_504);
    let (b, sp) = eb::call_end_claim_behind(&w.lib, &rl, &cl, &w.script("KpfResCallPayBilateral"), w.payer(&w.b, &fb)).unwrap();
    let sg = ok("B ends its claim", &b, &w.keys);
    assert_eq!((sp.paid, sp.to_key), (p, p + NOTE_MIN));
    assert!(paid_to(&sg, &xk(&w.b)) as i64 >= p + NOTE_MIN);
    assert_eq!((sp.reserve.owed, sp.reserve.held), (50 * KAS - (5 * KAS - p), rs.held - p), "the rest of B's claim written off");
    assert!(writes(&w, &sg, &sp.reserve.hash()));
    let mut r = rs;
    for _ in 0..10 {
        r = share_ended(&r, &claim_of(rs.sid, 0, NONE, xk(&w.b), 5 * KAS), NOTE_MIN).unwrap().reserve;
    }
    assert_eq!(r.owed, r.claims.paid1, "every claim ended: what the reserve owes is what it paid");
    assert!(r.held < 10, "the reserve emptied but for rounding: {}", r.held);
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
