//! Review T39 at the engine: the position with a switch a side (249 bytes) as built at 7b85453
//! (docs/DESIGN-RESERVE-EITHER-SIDE.md, section 9 and its "As built" sections). The scripts run in the rusty-kaspa
//! engine by the builders of `either_build`, as `either_engine.rs` runs them; the harness below is that file's.
//!
//! A test that shows a fault asserts the faulty behaviour as found and says "to turn when corrected".

use std::cell::RefCell;

use kaspa_consensus_core::tx::{TransactionId, TransactionOutpoint, UtxoEntry};
use kaspa_consensus_core::Hash;
use kpf_protocol::bilateral::*;
use kpf_protocol::bilateral_build::{self as tb};
use kpf_protocol::cite;
use kpf_protocol::cmarket::CMarket;
use kpf_protocol::committee::{blake2b, sign_price, Attestation, CommitteeParams, EpochTable, Member, SignedPrice, EMPTY_TABLE};
use kpf_protocol::cross::{XTerms, SIDE_A, SIDE_B};
use kpf_protocol::either::*;
use kpf_protocol::either_build::{self as eb, Behind};
use kpf_protocol::oracle_build::{OBuilt, OLive, OPlan, OSigned};
use kpf_protocol::reserve::Reserve;
use kpf_protocol::thin_build::{self as thb, hash_spk, Anchor, Cited, LibScript, Payer};
use kpf_protocol::tx::{KeySet, KeyUtxo, MIN_FEE_RATE};
use secp256k1::{Keypair, Secp256k1, SecretKey};

const KAS: i64 = 100_000_000;
const SC: i64 = 100_000_000;
/// 10 KAS a unit.
const P10: i64 = 1_000_000_000;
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
    b[31] = 0x39;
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
    members: [Keypair; 3],
    keys: KeySet,
    lib: [u8; 32],
    scripts: Vec<LibScript>,
    oid: Hash,
    cid: Hash,
    market: CMarket,
    table: OLive<EpochTable>,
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
    /// The committee's price of the market for `T0`, written as a note and accepted by a chain block: its citation.
    fn cited(&self, price: i64) -> Cited {
        let market = self.market.id();
        let signed: Vec<SignedPrice> = self.members.iter().map(|k| sign_price(k, &self.cid.as_bytes(), &market, T0, price)).collect();
        let att = Attestation::collect(&self.table.s, &self.cid.as_bytes(), &market, T0, &signed).expect("a quorum");
        let funds = vec![fund_at(xk(&self.f), 90, 6_000)];
        let (b, note) = thb::price_write(&self.lib, &self.script("KpfPriceWrite"), (&self.table, &att), xk(&self.f), self.payer(&self.f, &funds)).expect("a note");
        let s = b.sign(&self.keys).expect("the note's transaction");
        let h = |k: u64| Hash::from_bytes(blake2b(&[&s.tx.id().as_bytes()[..], &k.to_le_bytes()].concat()));
        let lane: Vec<(Hash, u16, u32)> = (0..5).map(|k| (if k == 3 { s.tx.id() } else { h(k) }, 1u16, k as u32 + 1)).collect();
        let (_, activity_path) = cite::merkle(&cite::activity_leaves(&lane), 3);
        let wit = cite::Witness { block: h(100), merge_idx: 4, activity_path, lane_key: cite::native_lane_key(), parent_ref: h(101), context: cite::context(1_700_000_000_000, 6_600, 6_500), blue_score: 6_500, lanes_path: vec![(h(102), false), (h(103), true)], inactivity_shortcut: h(104), payload_and_ctx: h(105), parent_commitment: h(106) };
        self.chain.borrow_mut().push((wit.block, wit.commitment(&s.tx.id(), 1)));
        kpf_protocol::verify::set_chain_view(self.chain.borrow().clone());
        Cited::of(&s.tx, &self.lib, note, wit).expect("a citation")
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
    let table = OLive { s: EpochTable { members: table, total: 67 * KAS, from: 6_000, until: 9_000, quorum_bps: rp.quorum_bps, spread_bps: rp.spread_bps }, value: KAS as u64, id: Some(cid), op: op(20), daa: 6_000 };
    let funds = vec![KeyUtxo { amount: 2_000 * KAS as u64, ..fund_at(xk(&f), 1, 6_000) }];
    let (g, lib) = eb::either_lib_genesis(1, 10 * KAS as u64, None, Payer { funds: &funds, change_to: xk(&f), rate: MIN_FEE_RATE }).expect("genesis");
    let gs = g.sign(&keys).expect("genesis signed");
    let scripts = eb::either_lib_scripts(&gs.tx, 6_000);
    W { a, b, c, f, w, members, keys, lib, scripts, oid: Hash::from_bytes([0x52; 32]), cid, market, table, chain: RefCell::new(vec![]) }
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

#[derive(Debug)]
enum No {
    Builder(String),
    Engine(Vec<usize>),
}
fn run(b: &OBuilt, keys: &KeySet) -> Result<OSigned, No> {
    let sg = b.sign(keys).map_err(|e| No::Builder(e.to_string()))?;
    let v = kpf_protocol::verify::verify(&sg.tx, &sg.entries);
    if v.is_ok() {
        Ok(sg)
    } else {
        Err(No::Engine((0..sg.tx.inputs.len()).filter(|i| !v.input_ok(*i)).collect()))
    }
}
fn ok(what: &str, b: &OBuilt, keys: &KeySet) -> OSigned {
    run(b, keys).unwrap_or_else(|e| panic!("{what}: {e:?}"))
}
fn refused_at(what: &str, b: &OBuilt, keys: &KeySet, i: usize) {
    match run(b, keys) {
        Err(No::Engine(inputs)) => assert!(inputs.contains(&i), "{what}: refused at {inputs:?}, not at {i}"),
        Err(No::Builder(m)) => panic!("{what}: the builder, not the engine, refused it: {m}"),
        Ok(_) => panic!("{what}: ACCEPTED"),
    }
}
/// Input `i`, an object, made the object of the state `h`.
fn set_object(w: &W, b: &OBuilt, i: usize, h: &[u8; 32]) -> OBuilt {
    let mut c = b.clone();
    let redeem = kpf_protocol::thin_artifacts::kit().object(&w.lib, h);
    c.entries[i] = UtxoEntry::new(c.entries[i].amount, kaspa_txscript::pay_to_script_hash_script(&redeem), c.entries[i].block_daa_score, false, c.entries[i].covenant_id);
    match &mut c.plans[i] {
        OPlan::Contract { redeem: r, .. } => *r = redeem,
        _ => panic!("input {i} is not an object"),
    }
    c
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

#[allow(clippy::too_many_arguments)]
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

/// The end `kind` on `side` at the price `p`: stated, applied. The note written, the end, the application.
fn end(w: &W, pos: &OLive<Either>, kind: i64, side: i64, p: i64, n: u32) -> (OLive<EitherNote>, EitherEnd, OSigned) {
    let st_key = pos.s.x.key_of(stater_of(kind, side)).unwrap();
    let who = w.who_of(&st_key);
    let f = coin(who, n);
    let (b, st, _, e) = eb::end_behind(&w.lib, pos, &w.script("KpfBiStateBehind"), kind, side, p, T0, w.payer(who, &f)).expect("a statement");
    let sg = ok("a statement", &b, &w.keys);
    let live = nth(&sg, 0, st, LANDED);
    let f = coin(&w.f, n + 1);
    let sa = ok("a statement applied", &tb::bilateral_apply(&w.lib, &live, &w.script("KpfStmtApply"), w.payer(&w.f, &f)).expect("applied"), &w.keys);
    let note = find(w, &sa, &e.note.hash(), e.note, 6_600);
    (note, e, sa)
}

fn apply(w: &W, r: &OLive<Reserve>, note: &OLive<EitherNote>, leg: Option<&kpf_protocol::cross::XLeg>, n: u32) -> (OSigned, Applied, OLive<Reserve>) {
    let f = coin(&w.f, n);
    let (b, a) = eb::apply_behind(&w.lib, r, note, leg, &w.script("KpfResApplyLeftBilateral"), w.payer(&w.f, &f)).expect("a note applied");
    let sg = ok("a note applied", &b, &w.keys);
    let after = find(w, &sg, &a.reserve.hash(), a.reserve, 6_000);
    (sg, a, after)
}

/// A withdrawal stated by `KpfResStateBilateral` on `r` at the prices `p`, run at the engine: the statement as it
/// landed, what it says, and the transaction.
fn withdraw_stated(w: &W, r: &OLive<Reserve>, amount: i64, p: [i64; 4], t0: i64, n: u32) -> (OLive<Statement>, kpf_protocol::reserve::Draw, OSigned) {
    let owner = w.who_of(&r.s.owner);
    let f = coin(owner, n);
    let (b, st, d) = eb::withdraw_stated_behind(&w.lib, r, &w.script("KpfResStateBilateral"), amount, p, t0, w.payer(owner, &f)).expect("a withdrawal stated");
    let sg = ok("a withdrawal stated", &b, &w.keys);
    (nth(&sg, 0, st, (t0 + 10) as u64), d, sg)
}

/// The point `pt` of the withdrawal `live` disputed by W's key: the dispute as it landed.
fn disputed(w: &W, live: &OLive<Statement>, pt: i64, n: u32) -> OLive<Pointed> {
    let f = coin(&w.w, n);
    let (bp, q) = tb::bilateral_point(&w.lib, live, &w.script("KpfStmtDisputePoint"), xk(&w.w), pt, w.payer(&w.w, &f)).expect("a dispute");
    nth(&ok("a dispute", &bp, &w.keys), 0, q, live.daa + 10)
}

// ---------------------------------------------------------------- T39-1

/// T39-1 (high): a reserve's owner withdraws, by a statement, coins its claims are owed. `KpfResWithdrawBilateral`
/// refuses a withdrawal while the reserve owes a claim, but `KpfResStateBilateral` and the built `KpfResAnswerWithdraw`
/// read nothing of what it owes (moving 76..84): the rule is `has + sn - basis >= need`.
///
/// A's reserve (12 KAS) backs A short 10 at 10 against B long in the position, and A long 10 at 10 against C short in
/// the position (20 KAS). At 13 KAS B closes: its note asks 30 KAS; applied, A's reserve pays what it holds and owes B
/// a claim of the rest. C closes: its note brings C's 20 KAS into A's reserve. A states a withdrawal of all of it
/// (its rows are empty): taken, judged RIGHT at point 0, applied. B's claim waits on a reserve that holds nothing.
/// To turn when corrected (`KpfResStateBilateral` refuses a reserve that owes, or the answer counts what it owes).
#[test]
fn t39_1_a_withdrawal_stated_while_claims_are_owed() {
    let w = world();
    let n = 10 * SC;
    let p13 = P10 * 13 / 10;
    let leg = w.tpl().leg(n, P10);
    let oa = open(&w, &w.a, 12 * KAS, 3_900);
    // P1: B long in the position, A short behind its reserve.
    let l1 = place(&w, &order(&w, &w.b, None, 1, n, P10, 20 * KAS), 3_901);
    let s1 = place(&w, &order(&w, &w.a, Some(&oa), 2, n, P10, 0), 3_902);
    let e1 = enter(&w, &l1, &s1, None, Some(&oa), n, P10, 3_903);
    let ra1 = Opened { r: e1.rb.clone().expect("A's reserve"), seed: oa.seed };
    // P2: A long behind the same reserve, C short in the position.
    let l2 = place(&w, &order(&w, &w.a, Some(&ra1), 1, n, P10, 0), 3_904);
    let s2 = place(&w, &order(&w, &w.c, None, 2, n, P10, 20 * KAS), 3_905);
    let e2 = enter(&w, &l2, &s2, Some(&ra1), None, n, P10, 3_906);
    let r = e2.ra.clone().expect("A's reserve after both");
    assert_eq!((r.s.rows[0].net, r.s.rows[0].gross), (0, 2 * n), "hedged: no net, two legs");
    // B closes at 13 (side A of P1, in the position): its note asks 30 KAS of A's reserve.
    let (note1, en1, _) = end(&w, &e1.pos, KIND_POSITION_CLOSE, SIDE_A, p13, 3_910);
    assert_eq!(en1.note.asked, 30 * KAS);
    let (_, a1, r1) = apply(&w, &r, &note1, Some(&leg), 3_912);
    let (claim, _) = a1.claim.expect("a claim of the rest");
    assert_eq!(claim.key, xk(&w.b));
    let owed = claim.asked;
    assert!(owed > 17 * KAS && r1.s.owed == owed && r1.s.held == 0);
    // C closes at 13 (side B of P2, in the position): C's margin comes into A's reserve.
    let (note2, _, _) = end(&w, &e2.pos, KIND_POSITION_CLOSE, SIDE_B, p13, 3_914);
    let (_, _, r2) = apply(&w, &r1, &note2, Some(&leg), 3_916);
    assert_eq!(r2.s.gross_sum(), 0, "no leg is open");
    assert!(r2.s.held > 20 * KAS, "C's 20 KAS and the least came in: {}", r2.s.held);
    assert_eq!(r2.s.owed, owed, "and B is still owed its claim");
    // The withdrawal at once is refused while it owes (the model and the script).
    assert!(withdrawn(&r2.s, r2.s.held).is_err());
    let f = coin(&w.a, 3_918);
    let forced = eb::withdraw_behind_as(&w.lib, &r2, &w.script("KpfResWithdrawBilateral"), r2.s.held, &Reserve { held: 0, ..r2.s }, w.payer(&w.a, &f)).expect("built");
    refused_at("KpfResWithdrawBilateral of a reserve that owes", &forced, &w.keys, 1);
    // The same, stated: taken by KpfResStateBilateral.
    let all = r2.s.held;
    let (live, d, _) = withdraw_stated(&w, &r2, all, [p13, 0, 0, 0], T0, 3_920);
    // Disputed at its end: the built KpfResAnswerWithdraw answers RIGHT, and a WRONG verdict is refused.
    let q = disputed(&w, &live, 0, 3_922);
    let f = coin(&w.c, 3_924);
    let (ab, right) = thb::reserve_answer_withdraw(&w.lib, &q, &r2.s, &d, &w.script("KpfResAnswerWithdraw"), xk(&w.c), w.payer(&w.c, &f), None).expect("an answer");
    assert!(right, "the rule reads nothing of the claims owed");
    ok("the withdrawal of a reserve that owes, answered RIGHT", &ab, &w.keys);
    let (abw, _) = thb::reserve_answer_withdraw(&w.lib, &q, &r2.s, &d, &w.script("KpfResAnswerWithdraw"), xk(&w.c), w.payer(&w.c, &f), Some(false)).expect("an answer");
    refused_at("the same answered WRONG", &abw, &w.keys, 1);
    // Applied (undisputed): the owner is paid all, the reserve holds nothing and still owes B.
    let fa = coin(&w.f, 3_926);
    let sa = ok("the withdrawal applied", &tb::bilateral_apply(&w.lib, &live, &w.script("KpfStmtApply"), w.payer(&w.f, &fa)).expect("applied"), &w.keys);
    assert_eq!(paid_to(&sa, &xk(&w.a)), all as u64 + live.s.bond as u64, "the owner: all the reserve held, and its bond back");
    let after = r2.s.drawn(all, T0);
    find(&w, &sa, &after.hash(), after, 7_200);
    assert_eq!((after.held, after.owed), (0, owed));
    // B's claim: nothing to pay it from.
    assert!(kpf_protocol::either::apply(&after, &claim, None, NOTE_MIN).is_err(), "B's claim waits on a reserve its owner emptied");
    println!("T39-1: the owner withdrew {} KAS while owing B a claim of {} KAS; B is paid nothing more", all as f64 / KAS as f64, owed as f64 / KAS as f64);
}

// ---------------------------------------------------------------- T39-2

/// T39-2 (high, the engine's half): a withdrawal stated at a false price is answered by the point of its price in the
/// list (5 and up, `KpfResAnswerPrice`), not by the point of the row (1 to 4, `KpfResAnswerRow`). The watch disputes a
/// false price of row i at point i + 1 (`bwatch_either.rs` 549, `judged_withdrawal`): a row point. Here A's reserve
/// (30 KAS) backs a long 10 at 10; the price is 10; A states a withdrawal of all 30 KAS at 13 (within the rule at 13,
/// beyond it at 10). Disputed at point 1, as the watch does: `KpfResAnswerRow` answers RIGHT (the row is right at the
/// price stated), the disputer's bond is lost and the statement stands again; a WRONG verdict at point 1 is refused.
/// Disputed at point 5: `KpfResAnswerPrice` with the committee's 10 answers WRONG. To turn when corrected (the watch
/// disputes the price's own point, 4 + its place in the list): this test then still passes; the watch's line is read.
#[test]
fn t39_2_a_false_price_disputed_at_a_row_point_stands() {
    let w = world();
    let n = 10 * SC;
    let p13 = P10 * 13 / 10;
    let oa = open(&w, &w.a, 30 * KAS, 3_930);
    let long = place(&w, &order(&w, &w.a, Some(&oa), 1, n, P10, 0), 3_931);
    let short = place(&w, &order(&w, &w.b, None, 2, n, P10, 20 * KAS), 3_932);
    let e = enter(&w, &long, &short, Some(&oa), None, n, P10, 3_933);
    let r = e.ra.clone().expect("A's reserve");
    assert!(r.s.draw_max([P10, 0, 0, 0]) < 30 * KAS, "at the true price A may not take all");
    assert_eq!(r.s.draw_max([p13, 0, 0, 0]), 30 * KAS, "at 13 it may");
    let (live, d, _) = withdraw_stated(&w, &r, 30 * KAS, [p13, 0, 0, 0], T0, 3_934);
    // Point 1, as the watch disputes it: the row answered RIGHT.
    let q1 = disputed(&w, &live, 1, 3_936);
    let f = coin(&w.a, 3_938);
    let (ab, right) = thb::reserve_answer_row(&w.lib, &q1, &r.s, &d, 1, &w.script("KpfResAnswerRow"), xk(&w.a), w.payer(&w.a, &f), None).expect("a row answered");
    assert!(right, "the row is right at the price stated");
    let sa = ok("the row of a false price answered RIGHT by its stater", &ab, &w.keys);
    assert!(paid_to(&sa, &xk(&w.w)) == 0, "the disputer's bond is not given back");
    let (abw, _) = thb::reserve_answer_row(&w.lib, &q1, &r.s, &d, 1, &w.script("KpfResAnswerRow"), xk(&w.a), w.payer(&w.a, &f), Some(false)).expect("built");
    refused_at("the row point answered WRONG", &abw, &w.keys, 1);
    // Point 5, the price's own: answered WRONG with the committee's 10.
    let q5 = disputed(&w, &live, 5, 3_940);
    let cited = w.cited(P10);
    let f = coin(&w.c, 3_942);
    let (ap, right) = thb::reserve_answer_price(&w.lib, &q5, &r.s, oa.seed, &d, 5, &w.script("KpfResAnswerPrice"), Some((&w.script("KpfPriceCite"), &cited)), xk(&w.c), w.payer(&w.c, &f), None).expect("a price answered");
    assert!(!right, "13 is not the committee's 10");
    ok("the price of the list answered WRONG", &ap, &w.keys);
}

/// T39-2 (high, its second half): a withdrawal whose trace lies in its last row's sums (what the net and the gross are
/// worth), at the true price. `KpfResAnswerWithdraw` reads the sums from what was said ("No row is read, because the sums
/// are the last row's"), so its end (point 0) is answered RIGHT; the lie is the row's (point 4, `KpfResAnswerRow`:
/// WRONG). The watch judges a withdrawal's end by the model's own trace of the amount and prices it reads
/// (`bwatch_either.rs` 533-535, `Reserve::draw_end_right`): it finds it WRONG at point 0 and disputes point 0, and its own
/// answer is built of the honest trace, whose hash is not the statement's. To turn when corrected (the watch takes the
/// first wrong point of the trace as said: `Reserve::trace_wrong_point`).
#[test]
fn t39_2b_a_false_sum_disputed_at_the_end_stands() {
    let w = world();
    let n = 10 * SC;
    let oa = open(&w, &w.a, 30 * KAS, 3_944);
    let long = place(&w, &order(&w, &w.a, Some(&oa), 1, n, P10, 0), 3_945);
    let short = place(&w, &order(&w, &w.b, None, 2, n, P10, 20 * KAS), 3_946);
    let e = enter(&w, &long, &short, Some(&oa), None, n, P10, 3_947);
    let r = e.ra.clone().expect("A's reserve");
    let all = r.s.held;
    let d = kpf_protocol::reserve::Draw { amount: all, prices: [P10, 0, 0, 0].into() };
    let honest = r.s.traced(&d, false).expect("a trace");
    let mut lie = honest.clone();
    let last = lie.rows.len() - 1;
    lie.rows[last].wn = 0;
    lie.rows[last].wg = 0;
    let said = lie.said();
    assert_ne!(said, honest.said());
    let read = kpf_protocol::reserve::Draw::read(&said).expect("the watch reads it");
    assert_eq!((read.amount, read.prices[0]), (d.amount, d.prices[0]), "the watch reads the same amount and price");
    assert!(!r.s.draw_end_right(&read, &r.s.owner, &Outs::of(&[Out { key: false, to: r.s.drawn(all, T0).hash(), value: r.value as i64 - all }, Out { key: true, to: r.s.owner, value: all }]).unwrap(), r.value as i64, T0), "the watch's judgment: WRONG at point 0");
    let outs = Outs::of(&[Out { key: false, to: r.s.drawn(all, T0).hash(), value: r.value as i64 - all }, Out { key: true, to: r.s.owner, value: all }]).unwrap();
    let st = Statement { position: r.s.hash(), dispute_period: WITHDRAW_PERIOD, max_delay: r.s.t.late_daa, kind: 5, t0: T0, arg: blake2b(&said), outs, bond: r.s.bond(), stater_key: r.s.owner, held: r.value as i64 };
    let f = coin(&w.a, 3_948);
    let sg = ok("a withdrawal of all, its last row's sums nothing", &eb::withdraw_stated_as(&w.lib, &r, &w.script("KpfResStateBilateral"), &st, &said, w.payer(&w.a, &f)).expect("built"), &w.keys);
    let live = nth(&sg, 0, st, LANDED);
    // Point 0, as the watch disputes it: the stater answers RIGHT with what it said.
    let q0 = disputed(&w, &live, 0, 3_950);
    let f = coin(&w.a, 3_952);
    let (ab, right) = thb::reserve_answer_withdraw_t(&w.lib, &q0, &r.s, &lie, &w.script("KpfResAnswerWithdraw"), xk(&w.a), w.payer(&w.a, &f), None).expect("answered");
    assert!(right);
    ok("the end of a withdrawal with false sums answered RIGHT", &ab, &w.keys);
    // The watch's own answer, of the honest trace: refused (its trace is not what was said).
    let f = coin(&w.c, 3_954);
    match thb::reserve_answer_withdraw(&w.lib, &q0, &r.s, &d, &w.script("KpfResAnswerWithdraw"), xk(&w.c), w.payer(&w.c, &f), None) {
        Ok((b, _)) => assert!(run(&b, &w.keys).is_err(), "the honest trace's answer is not of this statement"),
        Err(_) => {}
    }
    // Point 4, the row with the sums: WRONG.
    let q4 = disputed(&w, &live, 4, 3_956);
    let f = coin(&w.c, 3_958);
    let (ar, right) = thb::reserve_answer_row_t(&w.lib, &q4, &r.s, &lie, 4, &w.script("KpfResAnswerRow"), xk(&w.c), w.payer(&w.c, &f), None).expect("a row answered");
    assert!(!right);
    ok("the row of the false sums answered WRONG", &ar, &w.keys);
}

// ---------------------------------------------------------------- T39-3

/// T39-3 (high): the withdrawal rule counts a gain against a side in the position at the market, beyond what that side
/// can pay (its margin). A's reserve (150 KAS) backs A long 10 at 10 against B short in the position with the least it
/// may bring (5 KAS, 5 %), and A short 10 at 10 against C long in the position. At 20 KAS (B's loss 100, of which 5 can
/// be paid; nobody but A's key liquidates B) the row nets to nothing and the rule asks only the gross part: A withdraws
/// all but 12.5 KAS at the TRUE price, answered RIGHT. C's gain of 100 KAS is then paid about 13 KAS and a claim; B's 5
/// KAS come in later. No lie, no off-market price. To turn when corrected.
#[test]
fn t39_3_a_withdrawal_against_a_gain_the_other_side_cannot_pay() {
    let w = world();
    let n = 10 * SC;
    let p20 = 2 * P10;
    let leg = w.tpl().leg(n, P10);
    let oa = open(&w, &w.a, 150 * KAS, 3_950);
    // P1: A long behind its reserve, B short in the position with 5 KAS (the counter margin asked: the maintenance).
    let l1 = place(&w, &order(&w, &w.a, Some(&oa), 1, n, P10, 0), 3_951);
    let s1 = place(&w, &order(&w, &w.b, None, 2, n, P10, 5 * KAS), 3_952);
    let e1 = enter(&w, &l1, &s1, Some(&oa), None, n, P10, 3_953);
    assert_eq!(e1.pos.s.x.b_margin, 5 * KAS);
    let ra1 = Opened { r: e1.ra.clone().unwrap(), seed: oa.seed };
    // P2: C long in the position, A short behind the same reserve.
    let l2 = place(&w, &order(&w, &w.c, None, 1, n, P10, 20 * KAS), 3_954);
    let s2 = place(&w, &order(&w, &w.a, Some(&ra1), 2, n, P10, 0), 3_955);
    let e2 = enter(&w, &l2, &s2, None, Some(&ra1), n, P10, 3_956);
    let r = e2.rb.clone().expect("A's reserve after both");
    // At 20 the rule lets A take all but the gross part.
    let most = r.s.draw_max([p20, 0, 0, 0]);
    let need = r.s.requirement([p20, 0, 0, 0]).unwrap();
    assert_eq!(most, r.s.held - need);
    assert!(most > 135 * KAS, "{most}");
    let (live, d, _) = withdraw_stated(&w, &r, most, [p20, 0, 0, 0], T0, 3_958);
    let q = disputed(&w, &live, 0, 3_960);
    let f = coin(&w.c, 3_962);
    let (ab, right) = thb::reserve_answer_withdraw(&w.lib, &q, &r.s, &d, &w.script("KpfResAnswerWithdraw"), xk(&w.c), w.payer(&w.c, &f), None).expect("answered");
    assert!(right, "the rule at the true price lets it");
    ok("C's dispute answered RIGHT", &ab, &w.keys);
    let fa = coin(&w.f, 3_964);
    let sa = ok("applied", &tb::bilateral_apply(&w.lib, &live, &w.script("KpfStmtApply"), w.payer(&w.f, &fa)).expect("applied"), &w.keys);
    let drained = r.s.drawn(most, T0);
    let rd = find(&w, &sa, &drained.hash(), drained, 7_200);
    // C closes at 20: its note asks 100 KAS; A's reserve pays what it holds, the rest a claim.
    let (note2, en2, _) = end(&w, &e2.pos, KIND_POSITION_CLOSE, SIDE_A, p20, 3_966);
    assert_eq!(en2.note.asked, 100 * KAS);
    let (sg, a2, r3) = apply(&w, &rd, &note2, Some(&leg), 3_968);
    assert_eq!(paid_to(&sg, &xk(&w.c)), a2.to_key as u64);
    let (claim, _) = a2.claim.expect("a claim");
    // B's position ends (B closes): its 5 KAS come into A's reserve, which pays C's claim with them.
    let (note1, en1, _) = end(&w, &e1.pos, KIND_POSITION_CLOSE, SIDE_B, p20, 3_970);
    assert_eq!(en1.note.asked, 0);
    let (_, _, r4) = apply(&w, &r3, &note1, Some(&leg), 3_972);
    assert_eq!(r4.s.gross_sum(), 0);
    let claim_live = find(&w, &sg, &claim.hash(), claim, 6_000);
    let (_, a3, _) = apply(&w, &r4, &claim_live, None, 3_974);
    let c_paid = a2.to_key + a3.to_key;
    println!("T39-3: A withdrew {} KAS at the true price; C's gain of 100 KAS was paid {} KAS, {} KAS still owed", most as f64 / KAS as f64, c_paid as f64 / KAS as f64, (100 * KAS - c_paid) as f64 / KAS as f64);
    assert!(c_paid < 20 * KAS, "C is paid less than a fifth of its gain, where the reserve held 150 KAS: {c_paid}");
}

// ---------------------------------------------------------------- T39-4

/// T39-4 (medium): withdrawals stated back to back. The time a withdrawal writes is `t0 + 2 x max delay` (200 DAA), and
/// a statement is applied after its dispute period (600 DAA): so at its application the time has passed, and the owner
/// states the next at once. The reserve is a statement all the time but the instant between two transactions; no note
/// and no claim of its counterparties is applied meanwhile. The paper's "pause between them (twice the max delay)" is
/// spent inside the dispute period. To turn when corrected (a pause from the application, or a note voids it).
#[test]
fn t39_4_withdrawals_back_to_back_hold_every_note() {
    let w = world();
    let n = 10 * SC;
    let oa = open(&w, &w.a, 100 * KAS, 3_980);
    let long = place(&w, &order(&w, &w.a, Some(&oa), 1, n, P10, 0), 3_981);
    let short = place(&w, &order(&w, &w.b, None, 2, n, P10, 20 * KAS), 3_982);
    let e = enter(&w, &long, &short, Some(&oa), None, n, P10, 3_983);
    let mut r = e.ra.clone().unwrap();
    let mut t0 = T0;
    for k in 0..3u32 {
        let (live, _, _) = withdraw_stated(&w, &r, KAS / 2, [P10, 0, 0, 0], t0, 3_984 + 4 * k);
        let fa = coin(&w.f, 3_986 + 4 * k);
        let sa = ok("applied", &tb::bilateral_apply(&w.lib, &live, &w.script("KpfStmtApply"), w.payer(&w.f, &fa)).expect("applied"), &w.keys);
        let next = r.s.drawn(KAS / 2, t0);
        // Applied at the earliest, t0 + 600 and its landing; the next stated at that grid time is taken.
        let applied_at = (live.daa as i64 + WITHDRAW_PERIOD) as u64;
        assert!(next.cooldown <= t0 + WITHDRAW_PERIOD, "the time it writes ({}) is past when it is applied ({applied_at})", next.cooldown);
        r = find(&w, &sa, &next.hash(), next, applied_at);
        t0 += WITHDRAW_PERIOD;
    }
    println!("T39-4: three withdrawals of 0.5 KAS stated back to back, each at the grid time of the last one's application");
}

// ---------------------------------------------------------------- RE-2 boundaries

/// RE-2 at its boundaries, both ways: a side in the position facing a side behind is liquidated only below its
/// maintenance less the tolerance with its whole gain counted. Around the price where it crosses, the engine's verdict
/// on a liquidation stated by the side behind is the model's, sompi by sompi; and a close by the side in the position
/// pays the fee exactly where the model says (below its maintenance and the tolerance more).
#[test]
fn re2_boundaries_at_the_engine() {
    let w = world();
    let n = 10 * SC;
    let mut k = 4_100u32;
    for in_pos in [SIDE_A, SIDE_B] {
        k += 100;
        let behind = 3 - in_pos;
        let ob = open(&w, if behind == SIDE_A { &w.a } else { &w.b }, 500 * KAS, k);
        let wv = worth(n, P10, SC);
        let m = rate_up(wv, 500);
        let (la, lb) = if in_pos == SIDE_A { (None, Some(&ob)) } else { (Some(&ob), None) };
        let long = place(&w, &order(&w, &w.a, la, 1, n, P10, m), k + 1);
        let short = place(&w, &order(&w, &w.b, lb, 2, n, P10, m), k + 2);
        let e = enter(&w, &long, &short, la, lb, n, P10, k + 3);
        let held = e.pos.value as i64;
        let liq_ok = |p: i64| e.pos.s.ends_by(KIND_POSITION_LIQUIDATE, in_pos, &[p], T0, held).is_ok();
        // The price where a liquidation first stands: against the side in the position (down for a long, up for a short).
        let (mut lo, mut hi) = if in_pos == SIDE_A { (P10 / 2, P10) } else { (P10, 2 * P10) };
        // Search the edge: in_pos A, liq_ok(lo) and !liq_ok(hi); in_pos B, !liq_ok(lo) and liq_ok(hi).
        while hi - lo > 1 {
            let mid = (lo + hi) / 2;
            if liq_ok(mid) == (in_pos == SIDE_A) {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        for p in [lo - 1, lo, hi, hi + 1] {
            let model = liq_ok(p);
            // The liquidation stated with the outputs of the close by the side in the position and a fee: what a
            // side behind that lies says where the rule does not let it.
            let (st, tk, en) = match e.pos.s.ends_by(KIND_POSITION_LIQUIDATE, in_pos, &[p], T0, held) {
                Ok(x) => x,
                Err(_) => {
                    let (st, tk, en) = e.pos.s.ends_by(KIND_POSITION_CLOSE, in_pos, &[p], T0, held).expect("a close");
                    let bound = e.pos.s.bound(KIND_POSITION_LIQUIDATE, in_pos, T0);
                    let tk3 = PosWithdraw { amount: en.fee.max(1), ..tk };
                    (Statement { kind: KIND_POSITION_LIQUIDATE, stater_key: e.pos.s.x.key_of(behind).unwrap(), position: bound.hash(), arg: tk3.arg(), bond: e.pos.s.x.bond_of(behind), ..st }, tk3, en)
                }
            };
            let who = w.who_of(&st.stater_key);
            k += 10;
            let f = coin(who, k);
            let b = eb::state_behind(&w.lib, &e.pos, &w.script("KpfBiStateBehind"), &st, &tk.said(), behind, en.note.asked, w.payer(who, &f)).expect("built");
            let sg = ok("a liquidation stated", &b, &w.keys);
            let live = nth(&sg, 0, st, LANDED);
            let f = coin(&w.w, k + 1);
            let (bp, q) = tb::bilateral_point(&w.lib, &live, &w.script("KpfStmtDisputePoint"), xk(&w.w), 0, w.payer(&w.w, &f)).unwrap();
            let q = nth(&ok("disputed", &bp, &w.keys), 0, q, DISPUTED);
            let bound = e.pos.s.bound(KIND_POSITION_LIQUIDATE, in_pos, T0);
            let f = coin(&w.c, k + 2);
            let (ba, right) = eb::answer_close_behind(&w.lib, &q, &bound, &tk, &w.script("KpfBiAnswerCloseBehind"), xk(&w.c), w.payer(&w.c, &f), None).unwrap();
            assert_eq!(right, model, "the answer's verdict is the model's at {p}");
            ok("the model's verdict", &ba, &w.keys);
            let (bf, _) = eb::answer_close_behind(&w.lib, &q, &bound, &tk, &w.script("KpfBiAnswerCloseBehind"), xk(&w.c), w.payer(&w.c, &f), Some(!model)).unwrap();
            refused_at("the other verdict", &bf, &w.keys, 1);
            // The side in the position is never liquidated while it wins.
            let g = e.pos.s.x.trace_without_at(&[p], 1, T0)[0].gain;
            let gain = if in_pos == SIDE_A { g } else { -g };
            assert!(!(model && gain > 0), "liquidated while winning at {p}");
        }
        println!("RE-2: side {in_pos} in the position, a liquidation first stands at {} sompi a unit (entry {P10})", if in_pos == SIDE_A { lo } else { hi });
    }
}

// ---------------------------------------------------------------- the owner's addition by a 171 script

/// A reserve of this form is written by `KpfBackedDeposit` (the 171 family's addition, its owner's signature): the
/// engine takes it. The tool says `reserve deposit` is not built, and the chain reader (`bwatch_either::candidates`)
/// rebuilds no reserve after this script: by reading.
#[test]
fn backed_deposit_writes_a_reserve_of_this_form() {
    let w = world();
    let oa = open(&w, &w.a, 50 * KAS, 4_400);
    let f = coin(&w.a, 4_401);
    let (b, next) = thb::reserve_deposit(&w.lib, &oa.r, &w.script("KpfBackedDeposit"), 5 * KAS, w.payer(&w.a, &f)).expect("an addition");
    let sg = ok("KpfBackedDeposit on a reserve of a bilateral registry", &b, &w.keys);
    let after = find(&w, &sg, &next.hash(), next, 6_100);
    assert_eq!((after.s.held, after.s.dispute_period), (55 * KAS, 0));
    // Not without the owner's key: B's signature in its place is refused.
    let fb = coin(&w.b, 4_402);
    let shown = OLive { s: Reserve { owner: xk(&w.b), ..oa.r.s }, ..oa.r.clone() };
    let (bb, _) = thb::reserve_deposit(&w.lib, &shown, &w.script("KpfBackedDeposit"), 5 * KAS, w.payer(&w.b, &fb)).expect("built");
    refused_at("another key's addition", &set_object(&w, &bb, 0, &oa.r.s.hash()), &w.keys, 1);
}

// ---------------------------------------------------------------- the library's genesis

/// Item 6: the genesis of the library of 107 (and 109 outputs at one copy) at 9 and 10 KAS a copy, with and without the
/// fee pool of a committee, and with one script more (a third copy of `KpfResTakeLeg` standing for a 108th): its bytes
/// and storage mass, against a block's 500,000.
#[test]
fn library_genesis_masses() {
    let w = world();
    let names = tb::bilateral_lib_names();
    assert_eq!(names.len(), 107);
    let mut more = names.clone();
    more.push("KpfResTakeLeg");
    let funds = vec![KeyUtxo { amount: 3_000 * KAS as u64, ..fund_at(xk(&w.f), 4_500, 6_000) }];
    let cmt = Some([0x53; 32]);
    let mut seen = vec![];
    for (what, list, committee) in [("107", &names, None), ("107 and a fee pool", &names, cmt), ("108 and a fee pool", &more, cmt), ("108", &more, None)] {
        for value in [9i64, 10] {
            let r = tb::bilateral_lib_genesis_of(list, 1, (value * KAS) as u64, committee, w.payer(&w.f, &funds));
            let at = r.map(|(g, _)| run(&g, &w.keys).map(|s| (s.tx.outputs.len(), s.mass.size, s.mass.storage)));
            match &at {
                Ok(Ok((outs, size, storage))) => {
                    println!("{what} at {value} KAS a copy: {outs} outputs, {size} bytes, storage mass {storage} of 500,000");
                    seen.push((what, value, *storage));
                }
                other => println!("{what} at {value} KAS a copy: not taken ({})", format!("{other:?}").chars().take(120).collect::<String>()),
            }
        }
    }
    println!("the tool's least: {} sompi a copy", tb::bilateral_lib_copy_least(1));
    for (what, value, storage) in &seen {
        if *value == 10 {
            assert!(*storage < 500_000, "{what} at 10 KAS: {storage}");
        }
    }
}
