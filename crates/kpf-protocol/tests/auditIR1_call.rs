//! Review IR1 at the engine: the call of a reserve of the position with a switch a side, written again and built at
//! b47a42d (docs/DESIGN-RESERVE-EITHER-SIDE.md, "The call, written again", on paper and as built). The scripts run in the
//! rusty-kaspa engine by the builders of `either_build`, `bilateral_build` and `thin_build`, as `either_engine.rs` runs
//! them; the harness below is `auditT41_either.rs`'s.
//!
//! A test named `ir1_<n>_...` shows a fault: it PASSES WHEN THE ATTACK SUCCEEDS, asserting the faulty behaviour as found
//! ("to turn when corrected"). A test named `ir1_c_...` shows doors that held. Rebuild B (docs/DESIGN-IR-CORRECTIONS.md,
//! "As built") turned IR1-1 and IR1-5: `ir1_1_no_signature_opens_the_sweep_refused` and
//! `ir1_5_two_called_reserves_end_after_thirty_days` show the doors closed, and `ir1_1_the_owner_withdraws_while_owed`
//! the honest path. IR1-2 and IR1-3 are corrected in the tool, not here: their tests still pass as the attacks succeed.
//! With E2 a close that asks a reserve not the stater's stakes twice its ask at the bond rate (6 KAS in their books).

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

mod stack;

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

// ---------------------------------------------------------------- IR1-1: no signature opens the sweep

/// The old `forgo` entry of `KpfResWithdrawBilateral`, as it was pinned before rebuild B: its dispatch tag and its
/// arguments. The script no longer has it; a transaction that calls it is built here by hand.
const FORGO_ABI: &str = r#"{"dispatch_tag":"8fa1fbef","params":[{"name":"who","type":{"kind":"fixed_bytes","len":24}},{"name":"ageb","type":{"kind":"fixed_bytes","len":8}},{"name":"slotLen","type":{"kind":"int"}},{"name":"fixed","type":{"kind":"fixed_bytes","len":32}},{"name":"moving","type":{"kind":"fixed_bytes","len":171}},{"name":"s","type":{"kind":"sig"}}]}"#;

/// The signature script of the old `forgo` on the reserve `r`, held to the script now pinned (its redeem script): the
/// six arguments `forgo` took, a signature's 65 bytes, and the old dispatch tag.
fn forgo_by_hand(r: &Reserve) -> Vec<u8> {
    let text = kpf_protocol::either_artifacts::artifact_texts().iter().find(|(n, _)| *n == "KpfResWithdrawBilateral").expect("pinned").1;
    let mut v: serde_json::Value = serde_json::from_str(text).expect("an artifact");
    let entries = &mut v["contracts"]["KpfResWithdrawBilateral"]["entries"];
    assert!(entries.get("forgo").is_none(), "the pinned script has no `forgo`");
    entries["forgo"] = serde_json::from_str(FORGO_ABI).expect("the old entry");
    let abi: silverscript_abi::SilAbiArtifact = serde_json::from_value(v).expect("an artifact with the old entry");
    let b = |x: Vec<u8>| silverscript_abi::ArtifactValue::Bytes(x);
    let who: Vec<u8> = [0i64, 0, 0].iter().flat_map(|w| kpf_protocol::state::sm8(*w)).collect();
    let args = [b(who), b(kpf_protocol::state::sm8(0).to_vec()), silverscript_abi::ArtifactValue::Int(kpf_protocol::thin_artifacts::kit().object_len() as i64), b(r.fixed_hash().to_vec()), b(r.moving()), b([vec![0x11; 64], vec![0x01]].concat())];
    let s = silverscript_abi::encode_contract_entry_sig_script(&abi, "KpfResWithdrawBilateral", "forgo", &args).expect("encoded");
    [s, kpf_protocol::tx::push_data(tb::code_of("KpfResWithdrawBilateral").expect("pinned"))].concat()
}

/// IR1-1 (high), TURNED by rebuild B (docs/DESIGN-IR-CORRECTIONS.md, IR1-1; "As built"). The door is closed: `forgo` is
/// gone from `KpfResWithdrawBilateral`, and no signature moves what claims owe a reserve.
///
/// T41-3's chain, as the review ran it: X (A's reserve, 10 KAS) short 10 at 10 against Y (W's reserve, 15 KAS), both
/// behind; Y short 10 at 10 against C in the position with 30 KAS. At 15 Y's owner closes with X: X's note calls X; Y is
/// owed 50 KAS by X's claim. C closes with Y: Y's note calls Y; C has a claim of 50 KAS on Y. The review's attack: C is
/// paid its share of what Y holds now (16.6 KAS); the sweep is refused while Y is owed; W signed `forgo` under the call;
/// the sweep then ended C's claim at 16.6 KAS and W withdrew the 10.8 KAS X paid in later. Now: W's `forgo`, built by
/// hand with the old dispatch, is refused at the engine; the sweep waits while Y is owed (a claim to a key is not swept
/// by age); X's share and X's sweep come into Y and bring its count to nothing; C is paid 27.4 KAS in all, as in the
/// honest order; Y is emptied but for rounding, so W takes nothing.
#[test]
fn ir1_1_no_signature_opens_the_sweep_refused() {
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
    assert_eq!((c_honest, z_sweep.reserve.called), (2_740_000_000, 0), "the honest order: C has 27.4 KAS of its 50, the call ends");

    // 1. C's own loop pays C its share of what Y holds now.
    let (sg1, sp1, y1) = share(&w, &yc, &claim_z, 7_120);
    stack::deepest("KpfResCallPayBilateral (a share)", &sg1);
    assert_eq!(sp1.paid, 1_660_000_000);
    let again = sp1.again.expect("C's claim, part paid");
    let c_again = find(&w, &sg1, &again.hash(), again, 7_000);
    // 2. Its sweep waits while Y is owed: the model and the script; a claim to a key is not swept by age either.
    assert!(share_paid(&y1.s, &again, NOTE_MIN).is_err(), "the model: Y is still owed, a part below a least waits");
    assert!(share_paid_at(&y1.s, &again, NOTE_MIN, 2 * STALE_DAA).is_err(), "a claim to a key is not swept by age");
    let mut forged = share_paid(&Reserve { cooldown: 0, ..y1.s }, &again, NOTE_MIN).unwrap();
    forged.reserve.cooldown = y1.s.cooldown;
    let f = coin(&w.f, 7_122);
    refused("the sweep of C's claim while Y is still owed", &eb::call_pay_behind_as(&w.lib, &y1, &c_again, &w.script("KpfResCallPayBilateral"), &forged, w.payer(&w.f, &f)).unwrap(), &w.keys, 1);
    let aged = SharePaid { age: STALE_DAA, ..forged.clone() };
    let f = coin(&w.f, 7_131);
    refused("the same sweep at thirty days (a claim to a key)", &eb::call_pay_behind_as(&w.lib, &y1, &c_again, &w.script("KpfResCallPayBilateral"), &aged, w.payer(&w.f, &f)).unwrap(), &w.keys, 1);
    // 3. The attack transaction: W's write-off of what X owes Y, under the call, by the old `forgo` (its dispatch built
    // by hand on the pinned script): refused at the copy. Inputs and outputs as `forgo` wrote them: the reserve in and
    // out, the count at nothing.
    let f = coin(&w.f, 7_123);
    let shape = eb::back_behind_as(&w.lib, &y1, &w.script("KpfResWithdrawBilateral"), &Reserve { cooldown: 0, ..y1.s }, w.payer(&w.f, &f)).unwrap();
    let mut sf = shape.sign(&w.keys).expect("signed");
    sf.tx.inputs[1].signature_script = forgo_by_hand(&y1.s);
    let v = kpf_protocol::verify::verify(&sf.tx, &sf.entries);
    assert!(!v.input_ok(1), "W's `forgo`: ACCEPTED");
    // 4. X's share comes into Y (still called), and X's sweep of the rest (nothing is owed to X): Y's count to nothing.
    let (s4, spx_e, x2) = share(&w, &xc, &claim_x, 7_125);
    assert_eq!(spx_e.paid, 1_080_000_000, "X's share: all it holds, 10.8 KAS");
    let (coins, _) = spx_e.coins.unwrap();
    let coins = find(&w, &s4, &coins.hash(), coins, 7_000);
    let (_, _, y2) = apply_e(&w, &y1, &coins, &[], 7_126);
    assert_eq!((y2.s.called, owed_to(&y2.s), y2.s.held), (CALLED, 50 * KAS - spx_e.paid, y1.s.held + spx_e.paid));
    let x_again = find(&w, &s4, &spx_e.again.unwrap().hash(), spx_e.again.unwrap(), 7_000);
    let (s5, x_swept, x3) = share(&w, &x2, &x_again, 7_127);
    assert_eq!((x_swept.paid, x3.s.called), (0, 0), "X's sweep: nothing more, X's call ended");
    let (coins2, _) = x_swept.coins.unwrap();
    let coins2 = find(&w, &s5, &coins2.hash(), coins2, 7_000);
    let (_, _, y3) = apply_e(&w, &y2, &coins2, &[], 7_128);
    assert_eq!(owed_to(&y3.s), 0, "Y is owed nothing once X's claim is ended");
    // 5. C is paid its share again, then swept: 27.4 KAS in all, as in the honest order; the call ends.
    let (sg6, sp6, y4) = share(&w, &y3, &c_again, 7_129);
    let c_again2 = find(&w, &sg6, &sp6.again.unwrap().hash(), sp6.again.unwrap(), 7_000);
    let (sg7, sp7, y5) = share(&w, &y4, &c_again2, 7_130);
    stack::deepest("KpfResCallPayBilateral (a sweep)", &sg7);
    assert!(sp7.again.is_none(), "swept");
    let c_built = sp1.paid + sp6.paid + sp7.paid;
    println!("IR1-1 turned (sompi): C paid {c_honest} in the honest order, {c_built} at the engine with C's first share before X's; Y left {}", y5.s.held);
    assert_eq!(c_built, c_honest, "C is paid 27.4 KAS whatever the order, and whatever W signs");
    assert_eq!((y5.s.called, y5.s.owed), (0, 0), "the call ended with C's sweep");
    assert!(y5.s.held < 1_000, "Y emptied to its claims but rounding: W takes nothing");
}


/// IR1-1's honest path (rebuild B): the owner withdraws while its reserve is owed. X (A's reserve, 10 KAS) short 10 at
/// 10 against Y (W's reserve, 300 KAS), both behind. At 15 W closes: X's note asks 50 KAS and calls X; Y's leg leaves
/// and Y is owed 50 KAS, not called, backing nothing. W withdraws 100 KAS by its signature alone: taken, the count
/// unchanged; a withdrawal that also writes the count to nothing is refused at the script. X's share (10.8 KAS) comes
/// into Y later and takes the count down by as much; W withdraws again.
#[test]
fn ir1_1_the_owner_withdraws_while_owed() {
    let w = world();
    let n = 10 * SC;
    let ox = open(&w, &w.a, 10 * KAS, 7_150);
    let oy = open(&w, &w.w, 300 * KAS, 7_151);
    let long = place(&w, &order(&w, &w.w, Some(&oy), 1, n, P10, 0), 7_152);
    let short = place(&w, &order(&w, &w.a, Some(&ox), 2, n, P10, 0), 7_153);
    let e = enter(&w, &long, &short, Some(&oy), Some(&ox), n, P10, 7_154);
    let (y, x) = (e.ra.clone().unwrap(), e.rb.clone().unwrap());
    let legs = e.pos.s.x.legs.clone();
    let (note, _) = end(&w, &e.pos, KIND_POSITION_CLOSE, SIDE_A, P15, 7_155);
    let (s1, a1, xc) = apply_e(&w, &x, &note, &legs, 7_157);
    assert_eq!((a1.paid, xc.s.called), (0, CALLED), "X cannot pay 50 KAS: called");
    let (pn, _) = a1.payee_note.unwrap();
    let pn = find(&w, &s1, &pn.hash(), pn, 6_900);
    let (_, _, y) = apply_e(&w, &y, &pn, &legs, 7_158);
    assert_eq!((owed_to(&y.s), y.s.called, y.s.rows.iter().all(|r| r.gross == 0)), (50 * KAS, 0, true), "Y owed 50 KAS, not called, backing nothing");
    // W withdraws 100 KAS while owed: the model and the engine take it; the count stays.
    let after = withdrawn(&y.s, 100 * KAS).expect("the model: owed, and still withdrawn from");
    assert_eq!((owed_to(&after), after.held), (50 * KAS, y.s.held - 100 * KAS));
    let f = coin(&w.w, 7_159);
    let (b, next) = eb::withdraw_behind(&w.lib, &y, &w.script("KpfResWithdrawBilateral"), 100 * KAS, w.payer(&w.w, &f)).unwrap();
    assert_eq!(next, after);
    let sw = ok("W withdraws 100 KAS while Y is owed 50 KAS", &b, &w.keys);
    stack::deepest("KpfResWithdrawBilateral (a withdrawal while owed)", &sw);
    assert!(paid_to(&sw, &xk(&w.w)) as i64 >= 100 * KAS);
    let y2 = find(&w, &sw, &next.hash(), next, 7_000);
    // The same withdrawal writing the count to nothing: refused (no signature moves it).
    let f = coin(&w.w, 7_160);
    refused("a withdrawal that writes off what Y is owed", &eb::withdraw_behind_as(&w.lib, &y, &w.script("KpfResWithdrawBilateral"), 100 * KAS, &Reserve { cooldown: 0, ..after }, w.payer(&w.w, &f)).unwrap(), &w.keys, 1);
    // X's share comes in later: the count falls by it; W withdraws it.
    let (claim, _) = a1.claim.unwrap();
    let claim = find(&w, &s1, &claim.hash(), claim, 6_900);
    let (s2, sp, _) = share(&w, &xc, &claim, 7_161);
    let (coins, _) = sp.coins.unwrap();
    let coins = find(&w, &s2, &coins.hash(), coins, 7_000);
    let (_, _, y3) = apply_e(&w, &y2, &coins, &[], 7_162);
    assert_eq!((owed_to(&y3.s), y3.s.held), (50 * KAS - sp.paid, y2.s.held + sp.paid), "X's 10.8 KAS came in");
    let f = coin(&w.w, 7_163);
    ok("W withdraws all Y holds", &eb::withdraw_behind(&w.lib, &y3, &w.script("KpfResWithdrawBilateral"), y3.s.held, w.payer(&w.w, &f)).unwrap().0, &w.keys);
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
/// is paid. G's cost is its bond, 6 KAS here (twice what its note asks of R at the bond rate, E2 of rebuild B), lost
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
    // (With E2 of rebuild B the bond takes what the note asks of R, which is not the stater's: twice 30 KAS at 1,000 bp.)
    assert_eq!((st.bond, pos.s.x.bond_of(SIDE_B)), (6 * KAS, KAS), "the bond of anyone's close of this position: 6 KAS, where the side behind's base is 1 KAS");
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
    assert_eq!(paid_to(&sv, &xk(&w.w)), 0, "G's bond of 6 KAS lost, half to whoever ended it");
}

// ---------------------------------------------------------------- IR1-5: two called reserves that owe each other

/// IR1-5 (low), TURNED by rebuild B (docs/DESIGN-IR-CORRECTIONS.md, IR1-5). Two called reserves that owe each other
/// end thirty days after nothing moves: a claim to a reserve whose part is below a note's least is swept, unsigned, once
/// the called reserve and the claim are thirty days old, whatever is owed to the paying reserve
/// (`KpfResCallPayBilateral`, `ageb` of `STALE` or more; `either::share_paid_at`).
///
/// The review's state at the engine: R1 (A's) owes R2 a claim of 50 KAS, paid 10 KAS, holds 0.1 KAS and is owed 40 KAS
/// by R2 (R2 owes R1 a claim of 40 KAS, holding 0.05 KAS). The sweep of R1's claim to R2 is refused at thirty days less
/// one DAA and taken at thirty days: 0.1 KAS into R2 by a note of coins asking 40 KAS (the part and 39.9 written off), and
/// R1's call ends. R2's count falls to nothing, so its claim to R1 is swept by the gate as built: R2's call ends too.
/// A claim to a key is not swept by age (its key ends it).
#[test]
fn ir1_5_two_called_reserves_end_after_thirty_days() {
    let w = world();
    let o1 = open(&w, &w.a, 10 * KAS, 7_400);
    let o2 = open(&w, &w.w, 10 * KAS, 7_401);
    let r1 = Reserve { called: CALLED, owed: 50 * KAS, basis: 40 * KAS, held: 10_000_000, cooldown: 40 * KAS, claims: kpf_protocol::reserve::Claims { paid1: 10 * KAS, ..o1.r.s.claims }, ..o1.r.s };
    let rl = OLive { s: r1, value: (10_000_000 + KAS) as u64, op: op(7_402), ..o1.r.clone() };
    let c1 = claim_of(r1.sid, 10 * KAS, o2.r.s.sid, xk(&w.w), 50 * KAS);
    let cl = OLive { s: c1, value: NOTE_MIN as u64, id: o1.r.id, op: op(7_403), daa: 6_900 };
    assert!(share_paid(&r1, &c1, NOTE_MIN).is_err(), "unsigned and young: its part below a least waits while R1 is owed");
    assert!(share_paid_at(&r1, &c1, NOTE_MIN, STALE_DAA - 1).is_err(), "thirty days less one DAA: it waits");
    assert!(share_ended(&r1, &c1, NOTE_MIN).is_err(), "signed: a claim to a reserve is not ended by a key");
    let sweep = share_paid_at(&r1, &c1, NOTE_MIN, STALE_DAA).expect("thirty days: swept");
    assert_eq!((sweep.paid, sweep.age, sweep.reserve.called), (10_000_000, STALE_DAA, 0), "a part of 0.1 KAS; the age asked; R1's call ends (its one claim)");
    let (coins, cv) = sweep.coins.unwrap();
    assert_eq!((coins.sid, coins.asked, cv), (o2.r.s.sid, 40 * KAS, 10_000_000 + NOTE_MIN), "into R2: 0.1 KAS, asking the part and what was written off");
    // At the script: one DAA short of thirty days refused (the inputs that old), and with no age; thirty days taken.
    let short = SharePaid { age: STALE_DAA - 1, ..sweep.clone() };
    let f = coin(&w.f, 7_404);
    refused("the sweep at thirty days less one DAA", &eb::call_pay_behind_as(&w.lib, &rl, &cl, &w.script("KpfResCallPayBilateral"), &short, w.payer(&w.f, &f)).unwrap(), &w.keys, 1);
    let young = SharePaid { age: 0, ..sweep.clone() };
    let f = coin(&w.f, 7_405);
    refused("the sweep with no age", &eb::call_pay_behind_as(&w.lib, &rl, &cl, &w.script("KpfResCallPayBilateral"), &young, w.payer(&w.f, &f)).unwrap(), &w.keys, 1);
    let f = coin(&w.f, 7_406);
    let (b, sp) = eb::call_pay_behind_at(&w.lib, &rl, &cl, &w.script("KpfResCallPayBilateral"), STALE_DAA, w.payer(&w.f, &f)).expect("the sweep at thirty days");
    assert_eq!(sp, sweep);
    let s1 = ok("R1's claim to R2 swept at thirty days", &b, &w.keys);
    stack::deepest("KpfResCallPayBilateral (a sweep by age)", &s1);
    assert!(b.tx.inputs.iter().filter(|i| i.sequence == STALE_DAA as u64).count() == 2, "both objects held to thirty days");
    let r1_after = find(&w, &s1, &sp.reserve.hash(), sp.reserve, 7_000);
    let coins = find(&w, &s1, &coins.hash(), coins, 7_000);
    // R2: called, owes R1 a claim of 40 KAS, holds 0.05 KAS, is owed 40 KAS by R1's claim. R1's coins bring its count to
    // nothing; its claim to R1 is then swept by the gate as built, and R2's call ends.
    let r2 = Reserve { called: CALLED, owed: 40 * KAS, basis: 40 * KAS, held: 5_000_000, cooldown: 40 * KAS, ..o2.r.s };
    let r2l = OLive { s: r2, value: (5_000_000 + KAS) as u64, op: op(7_407), ..o2.r.clone() };
    let c2 = claim_of(r2.sid, 0, o1.r.s.sid, xk(&w.a), 40 * KAS);
    let c2l = OLive { s: c2, value: NOTE_MIN as u64, id: o2.r.id, op: op(7_408), daa: 6_900 };
    assert!(share_paid(&r2, &c2, NOTE_MIN).is_err(), "before R1's coins: R2 is owed, its claim waits");
    let (_, a2, r2b) = apply_e(&w, &r2l, &coins, &[], 7_409);
    assert_eq!((owed_to(&a2.reserve), r2b.s.held, r2b.s.called), (0, 15_000_000, CALLED), "R2 owed nothing, holding 0.15 KAS");
    let (s2, sp2, r2c) = share(&w, &r2b, &c2l, 7_410);
    stack::deepest("KpfResCallPayBilateral (a sweep as built)", &s2);
    assert_eq!((sp2.paid, sp2.age, r2c.s.called, r2c.s.owed), (15_000_000, 0, 0, 0), "R2's claim swept by the gate as built: its call ends");
    // R2's coins come into R1, not called any more: its count falls to nothing.
    let (c3, _) = sp2.coins.unwrap();
    let c3 = find(&w, &s2, &c3.hash(), c3, 7_100);
    let (_, a3, _) = apply_e(&w, &r1_after, &c3, &[], 7_411);
    assert_eq!((a3.reserve.called, owed_to(&a3.reserve)), (0, 0), "both reserves written not called, each owed nothing");
    // A claim to a key is not swept by age: refused at thirty days and more, by the model and at the script.
    let ck = claim_of(r1.sid, 10 * KAS, NONE, xk(&w.w), 50 * KAS);
    let ckl = OLive { s: ck, op: op(7_412), ..cl.clone() };
    assert!(share_paid_at(&r1, &ck, NOTE_MIN, 10 * STALE_DAA).is_err(), "a claim to a key waits whatever its age");
    let mut forged = share_paid(&Reserve { cooldown: 0, ..r1 }, &ck, NOTE_MIN).unwrap();
    forged.reserve.cooldown = r1.cooldown;
    forged.age = STALE_DAA;
    let f = coin(&w.f, 7_413);
    refused("a claim to a key swept at thirty days", &eb::call_pay_behind_as(&w.lib, &rl, &ckl, &w.script("KpfResCallPayBilateral"), &forged, w.payer(&w.f, &f)).unwrap(), &w.keys, 1);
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
