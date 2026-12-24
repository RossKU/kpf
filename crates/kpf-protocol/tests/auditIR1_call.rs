//! Review IR1 at the engine: the call of a reserve of the position with a switch a side, written again and built at
//! b47a42d (docs/DESIGN-RESERVE-EITHER-SIDE.md, "The call, written again", on paper and as built). The scripts run in the
//! rusty-kaspa engine by the builders of `either_build`, `bilateral_build` and `thin_build`, as `either_engine.rs` runs
//! them; the harness below is `auditT41_either.rs`'s.
//!
//! A test named `ir1_<n>_...` shows a fault: it PASSES WHEN THE ATTACK SUCCEEDS, asserting the faulty behaviour as found
//! ("to turn when corrected"). A test named `ir1_c_...` shows doors that held. Rebuild B (docs/DESIGN-IR-CORRECTIONS.md,
//! "As built") turned IR1-1 and IR1-5: `ir1_1_no_signature_opens_the_sweep_refused` and
//! `ir1_5_two_called_reserves_end_after_thirty_days` show the doors closed, and `ir1_1_the_owner_withdraws_while_owed`
//! the honest path. IR1-2 and IR1-3 are corrected in the tool (docs/DESIGN-IR-CORRECTIONS.md, "As built, the tool"):
//! `ir1_2_..._refused` shows the funder's loop's answer taken and the claim paid at 13, `ir1_3_..._refused` the void the
//! tool sends taken and the position closed in time after it.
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
    let mut keys = KeySet::new();
    for k in [&a, &b, &c, &f, &w] {
        keys.add_keypair(*k);
    }
    let cid = Hash::from_bytes([0x53; 32]);
    let market = CMarket::testnet(cid.as_bytes(), [0xc0; 32]);
    let funds = vec![KeyUtxo { amount: 2_000 * KAS as u64, ..fund_at(xk(&f), 1, 6_000) }];
    let (g, lib) = eb::either_lib_genesis(1, 13 * KAS as u64, None, Payer { funds: &funds, change_to: xk(&f), rate: MIN_FEE_RATE }).expect("genesis");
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

/// The end `kind` on `side` at the price `p` (every leg's) of `t0`, by that end's own key: stated, landed ten DAA after
/// its time, applied. The note written and the end. The statement shows `shown`, the reserve its note asks, where one
/// is given (review IR5-3: a side's own close whose note asks the other side's reserve more than the position holds
/// shows it).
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
/// The end at `T0` showing `r`, the reserve its note asks (review IR5-3).
fn end_r(w: &W, pos: &OLive<Either>, r: &OLive<Reserve>, kind: i64, side: i64, p: i64, n: u32) -> (OLive<EitherNote>, EitherEnd) {
    end_shown_at(w, pos, Some(r), kind, side, p, T0, n)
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
/// R. The positions (B's, C's), B's claim, R called. Rebuild D: the note pays the leg's floor (5 KAS) at once and B's
/// claim is the rest, 25 KAS (was nothing paid and 30 KAS); R holds 20.8 KAS after it.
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
    let (note, _) = end_r(w, &ps[0], &r.r, KIND_POSITION_CLOSE, SIDE_A, P13, k + 10);
    let (s1, a1, rl) = apply_e(w, &r.r, &note, &ps[0].s.x.legs, k + 12);
    assert_eq!((a1.paid, rl.s.called, rl.s.owed, rl.s.held), (5 * KAS, CALLED, 25 * KAS, 2_080_000_000), "B's note calls R: the leg's floor, 5 KAS, paid at once, the rest a claim");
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
    let text = kpf_protocol::split::artifact_texts().iter().find(|(n, _)| *n == "KpfResWithdrawOwner").expect("pinned").1;
    let mut v: serde_json::Value = serde_json::from_str(text).expect("an artifact");
    let entries = &mut v["contracts"]["KpfResWithdrawBilateral"]["entries"];
    assert!(entries.get("forgo").is_none(), "the pinned script has no `forgo`");
    entries["forgo"] = serde_json::from_str(FORGO_ABI).expect("the old entry");
    let abi: silverscript_abi::SilAbiArtifact = serde_json::from_value(v).expect("an artifact with the old entry");
    let b = |x: Vec<u8>| silverscript_abi::ArtifactValue::Bytes(x);
    let who: Vec<u8> = [0i64, 0, 0].iter().flat_map(|w| kpf_protocol::state::sm8(*w)).collect();
    let args = [b(who), b(kpf_protocol::state::sm8(0).to_vec()), silverscript_abi::ArtifactValue::Int(kpf_protocol::thin_artifacts::kit().object_len() as i64), b(r.fixed_hash().to_vec()), b(r.moving()), b([vec![0x11; 64], vec![0x01]].concat())];
    let s = silverscript_abi::encode_contract_entry_sig_script(&abi, "KpfResWithdrawBilateral", "forgo", &args).expect("encoded");
    [s, kpf_protocol::tx::push_data(tb::code_of("KpfResWithdrawOwner").expect("pinned"))].concat()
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
/// honest order; Y is emptied but for rounding, so W takes nothing. Rebuild D: each note pays its leg's floor (5 KAS) at
/// once, so X owes Y 45 KAS and C's claim is 45 KAS (were 50); C's first share is still 16.6 KAS, X's share is 5.8 KAS
/// (was 10.8: 5 KAS came into Y at once), and C's 27.4 KAS count the 5 KAS of its floor paid at once.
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
    let (note, _) = end_r(&w, &e1.pos, &x, KIND_POSITION_CLOSE, SIDE_A, P15, 7_110);
    let legs1 = e1.pos.s.x.legs.clone();
    let (s1, a1, xc) = apply_e(&w, &x, &note, &legs1, 7_112);
    assert_eq!((a1.paid, xc.s.called), (5 * KAS, CALLED));
    let (claim_x, _) = a1.claim.unwrap();
    let claim_x = find(&w, &s1, &claim_x.hash(), claim_x, 6_900);
    assert_eq!((claim_x.s.payee, claim_x.s.asked), (y.s.sid, 45 * KAS), "X owes Y's reserve 45 KAS, its leg's floor paid at once");
    let (pn, _) = a1.payee_note.unwrap();
    let pn = find(&w, &s1, &pn.hash(), pn, 6_900);
    let (_, _, y) = apply_e(&w, &y, &pn, &legs1, 7_113);
    assert_eq!(owed_to(&y.s), 45 * KAS);
    // C closes with Y at 15: Y's note asks 50 KAS of what Y holds free, and calls Y.
    let (note2, _) = end_r(&w, &e2.pos, &y, KIND_POSITION_CLOSE, SIDE_A, P15, 7_114);
    let legs2 = e2.pos.s.x.legs.clone();
    let (s3, a3, yc) = apply_e(&w, &y, &note2, &legs2, 7_116);
    assert_eq!((a3.paid, yc.s.called), (5 * KAS, CALLED));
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
    let c_honest = a3.paid + spz.paid + z_sweep.paid;
    assert_eq!((c_honest, z_sweep.reserve.called), (2_740_000_000, 0), "the honest order: C has 27.4 KAS of its 50 (5 KAS at once), the call ends");

    // 1. C's own loop pays C its share of what Y holds now.
    let (sg1, sp1, y1) = share(&w, &yc, &claim_z, 7_120);
    stack::deepest("KpfResCallPayBilateral (a share)", &sg1);
    assert_eq!(sp1.paid, 1_660_000_000);
    let again = sp1.again.expect("C's claim, part paid");
    let c_again = find(&w, &sg1, &again.hash(), again, 7_000);
    // 2. Its sweep waits while Y is owed: the model and the script; a claim to a key is not swept by age either.
    assert!(share_paid(&y1.s, &again, NOTE_MIN).is_err(), "the model: Y is still owed, a part below a least waits");
    assert!(share_paid_at(&y1.s, &again, NOTE_MIN, 2 * STALE_DAA, None).is_err(), "a claim to a key is not swept by age");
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
    assert_eq!(spx_e.paid, 580_000_000, "X's share: all it holds, 5.8 KAS, its leg's floor paid at once");
    let (coins, _) = spx_e.coins.unwrap();
    let coins = find(&w, &s4, &coins.hash(), coins, 7_000);
    let (_, _, y2) = apply_e(&w, &y1, &coins, &[], 7_126);
    assert_eq!((y2.s.called, owed_to(&y2.s), y2.s.held), (CALLED, 45 * KAS - spx_e.paid, y1.s.held + spx_e.paid));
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
    let c_built = a3.paid + sp1.paid + sp6.paid + sp7.paid;
    println!("IR1-1 turned (sompi): C paid {c_honest} in the honest order, {c_built} at the engine with C's first share before X's; Y left {}", y5.s.held);
    assert_eq!(c_built, c_honest, "C is paid 27.4 KAS whatever the order, and whatever W signs");
    assert_eq!((y5.s.called, y5.s.owed), (0, 0), "the call ended with C's sweep");
    assert!(y5.s.held < 1_000, "Y emptied to its claims but rounding: W takes nothing");
}


/// IR1-1's honest path (rebuild B): the owner withdraws while its reserve is owed. X (A's reserve, 10 KAS) short 10 at
/// 10 against Y (W's reserve, 300 KAS), both behind. At 15 W closes: X's note asks 50 KAS and calls X; Y's leg leaves
/// and Y is owed the rest, not called, backing nothing. W withdraws 100 KAS by its signature alone: taken, the count
/// unchanged; a withdrawal that also writes the count to nothing is refused at the script. X's share comes into Y later
/// and takes the count down by as much; W withdraws again. Rebuild D: X's note pays the leg's floor (5 KAS) at once, so
/// Y is owed 45 KAS (was 50) and X's share is 5.8 KAS (was 10.8).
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
    let (note, _) = end_r(&w, &e.pos, &x, KIND_POSITION_CLOSE, SIDE_A, P15, 7_155);
    let (s1, a1, xc) = apply_e(&w, &x, &note, &legs, 7_157);
    assert_eq!((a1.paid, xc.s.called), (5 * KAS, CALLED), "X cannot pay 50 KAS: called, its leg's floor paid at once");
    let (pn, _) = a1.payee_note.unwrap();
    let pn = find(&w, &s1, &pn.hash(), pn, 6_900);
    let (_, _, y) = apply_e(&w, &y, &pn, &legs, 7_158);
    assert_eq!((owed_to(&y.s), y.s.called, y.s.rows.iter().all(|r| r.gross == 0)), (45 * KAS, 0, true), "Y owed 45 KAS, not called, backing nothing");
    // W withdraws 100 KAS while owed: the model and the engine take it; the count stays.
    let after = withdrawn(&y.s, 100 * KAS).expect("the model: owed, and still withdrawn from");
    assert_eq!((owed_to(&after), after.held), (45 * KAS, y.s.held - 100 * KAS));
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
    assert_eq!((sp.paid, owed_to(&y3.s), y3.s.held), (580_000_000, 45 * KAS - sp.paid, y2.s.held + sp.paid), "X's 5.8 KAS came in");
    let f = coin(&w.w, 7_163);
    ok("W withdraws all Y holds", &eb::withdraw_behind(&w.lib, &y3, &w.script("KpfResWithdrawBilateral"), y3.s.held, w.payer(&w.w, &f)).unwrap().0, &w.keys);
}

// ---------------------------------------------------------------- IR1-2: a close held off for free

/// IR1-2 (medium), TURNED by the tool (docs/DESIGN-IR-CORRECTIONS.md, IR1-2 a and b; "As built, the tool").
///
/// R is called (`called_book`); C's position is open. F (a claimant's loop's funder) states anyone's close of C's
/// position at the market, 13. The attack: C disputes its end, so that nobody answers it, the point lapses with both
/// bonds back, and C closes its own side later at a price that shrinks every other claim. Now a loop counts a statement
/// its funder stated as its own (`bwatch_either::duties`, `ours_stated`): F's loop answers the disputed end RIGHT within
/// the period. The engine takes the answer; C's bond is lost (half of it to F, stater and answerer, half to the pool);
/// the statement stands again and is applied: C's claim is counted at 13, and B is paid its share at 13. What is left of
/// the attack is the limit told (section 6): where nobody answers (no loop of the funder running), the point lapses free;
/// the lapse is shown too, so that a change of it is seen. Rebuild D: C's note pays its leg's floor (5 KAS) at once and
/// C's claim is 25 KAS (was 30); B's share is by floor weight, half of the 16.6 KAS R then holds, 8.3 KAS (was 13.3 KAS,
/// half of 26.6), so B has 13.3 KAS in all with its floor paid at once. (The old 6.14 KAS of a held-off close is not
/// counted again here.)
#[test]
fn ir1_2_a_close_of_a_called_reserves_position_held_off_for_free_refused() {
    let w = world();
    let (ps, cb, rl) = called_book(&w, 7_200);
    let pos = &ps[1];
    let ff = coin(&w.f, 7_220);
    let (b, st, tk, en) = eb::close_by_anyone(&w.lib, pos, &rl, &w.script("KpfBiStateBehind"), SIDE_B, &[P13], T0, xk(&w.f), w.payer(&w.f, &ff)).expect("anyone's close");
    let sg = ok("anyone's close of C's position at the market", &b, &w.keys);
    let rl = find(&w, &sg, &rl.s.hash(), rl.s, rl.daa);
    let live = nth(&sg, 0, st, LANDED);
    // (A key that is neither side's writes no time: the close binds the position as it was, docs/DESIGN-EXIT-ONE.md 2.3.)
    let on = pos.s.clone();
    assert!(on.end_right(KIND_POSITION_CLOSE, &tk, &st.stater_key, &st.outs, st.held), "the close is the rule's at its price");
    // The attack: C disputes its end.
    let fc = coin(&w.c, 7_221);
    let (bp, q) = tb::bilateral_point(&w.lib, &live, &w.script("KpfStmtDisputePoint"), xk(&w.c), 0, w.payer(&w.c, &fc)).unwrap();
    let q = nth(&ok("C disputes the end of anyone's close", &bp, &w.keys), 0, q, DISPUTED);
    // The funder's loop answers it RIGHT, within the period: taken.
    let fx = coin(&w.f, 7_222);
    let (ba, right) = eb::answer_close_behind(&w.lib, &q, &on, &tk, &w.script("KpfBiAnswerCloseBehind"), xk(&w.f), w.payer(&w.f, &fx), None).unwrap();
    assert!(right);
    let sa = ok("the answer RIGHT, sent by the funder's loop", &ba, &w.keys);
    assert!(writes(&w, &sa, &st.again().hash()), "the statement stands again");
    assert_eq!(paid_to(&sa, &xk(&w.c)), 0, "C, the disputer, has nothing back: its bond is lost");
    let to_f = paid_to(&sa, &xk(&w.f)) as i64 - (fx[0].amount as i64 - sa.fee as i64 - kpf_protocol::thin::ORACLE_FEE as i64);
    assert_eq!(to_f, kpf_protocol::thin_build::ANSWER_PAY, "0.1 KAS to the answerer, F; the rest of C's bond kept to the apply (decision 206 of docs/DESIGN-STAKE-CAP.md)");
    // The statement that stands again is applied: C's claim at 13, and B's share as if the close had stood.
    let again = find(&w, &sa, &st.again().hash(), st.again(), DISPUTED + 10);
    let fa = coin(&w.f, 7_223);
    let sp = ok("applied", &tb::bilateral_apply(&w.lib, &again, &w.script("KpfStmtApply"), w.payer(&w.f, &fa)).unwrap(), &w.keys);
    let note = find(&w, &sp, &en.note.hash(), en.note, 7_400);
    let legs = pos.s.x.legs.clone();
    let (sn, an, rl2) = apply_e(&w, &rl, &note, &legs, 7_224);
    assert!(rl2.s.rows.iter().all(|r| r.gross == 0), "R's rows empty");
    let (cc, _) = an.claim.expect("C's claim");
    let _ = find(&w, &sn, &cc.hash(), cc, 7_500);
    assert_eq!((an.paid, cc.asked), (5 * KAS, 25 * KAS), "C's claim at 13, its leg's floor paid at once");
    let (_, spb, _) = share(&w, &rl2, &cb, 7_225);
    assert_eq!(spb.paid, 830_000_000, "B is paid 8.3 KAS, its share at 13 (13.3 KAS with its floor paid at once)");
    // The limit that stays (section 6): where nobody answers, the point lapses with both bonds back.
    let fl = coin(&w.f, 7_226);
    let sl = ok("unanswered, the point lapses", &thb::point_lapse(&w.lib, &q, &w.script("KpfStmtDisputePoint"), w.payer(&w.f, &fl)).unwrap(), &w.keys);
    assert!(paid_to(&sl, &xk(&w.c)) as i64 >= st.bond, "where nobody answers, the disputer has its bond back (the limit told)");
}

// ---------------------------------------------------------------- IR1-3: a late close by anyone

/// IR1-3 (medium), TURNED by the tool (docs/DESIGN-IR-CORRECTIONS.md, IR1-3; "As built, the tool").
///
/// `KpfBiStateBehind` reads no landing, and anyone may state a close of a side behind a called reserve. G (a stranger:
/// W's key) states anyone's close of C's position at a time three max delays before it lands. It is taken, and nobody
/// can dispute or apply it (each refused by its script for the landing alone): the attack froze R's rows. Now the
/// command line (`statement void` of this form) and the loop (`bwatch_either::void_late`) send `KpfStmtVoid` with the
/// position's 282 bytes shown, as built here by `either_build`'s caller (`thin_build::stated_void_shown`): it is taken,
/// and the position stands again; a close in time is then stated, applied, and its note empties R's rows: B's claim is
/// paid its share. Since branch par/script (item 13) the void of a position of 249 bytes refunds as that of 183 bytes:
/// G, a stater of neither side, has 0.1 KAS of its bond of 4.16 KAS to the ender and a quarter of the rest burned (it
/// held the side for everybody until its time), 3.045 KAS back, where it lost all of it. Rebuild D: B's note paid its
/// leg's floor (5 KAS) at once, so R holds 20.8 KAS when G states (was 25.8): the bond is 4.16 KAS (was 5.16), G has
/// 3.045 KAS back (was 3.795), and B's share is 8.3 KAS (was 13.3; 13.3 KAS in all with its floor). A share is paid
/// while rows are open too, so the frozen row no longer holds B's share (7.9 KAS by floor weight while the late close
/// stands; it was refused).
#[test]
fn ir1_3_a_late_close_by_anyone_freezes_a_called_reserves_position_refused() {
    let w = world();
    let (ps, cb, rl) = called_book(&w, 7_300);
    let pos = &ps[1];
    let fg = coin(&w.w, 7_320);
    let (b, st, _, _) = eb::close_by_anyone(&w.lib, pos, &rl, &w.script("KpfBiStateBehind"), SIDE_B, &[P13], T0, xk(&w.w), w.payer(&w.w, &fg)).expect("anyone's close");
    let sg = ok("G's close, of a time three max delays before it lands: the script reads no landing", &b, &w.keys);
    let rl = find(&w, &sg, &rl.s.hash(), rl.s, rl.daa);
    // (E2 counts the 30 KAS the note asks of R at twice the bond rate; rebuild C, review IR4-5: no further than R, shown,
    // holds, 20.8 KAS.)
    assert_eq!((st.bond, pos.s.x.bond_of(SIDE_B)), (2 * rl.s.held / 10, KAS), "the bond of anyone's close of this position: 4.16 KAS, where the side behind's base is 1 KAS");
    assert_eq!(rl.s.held, 2_080_000_000);
    let landed = (T0 + 3 * pos.s.x.t.late_daa) as u64;
    assert!(!st.in_time(landed));
    // Disputed by nobody, applied by nobody: each refused by its script for the landing alone.
    let in_time = nth(&sg, 0, st, LANDED);
    let fd = coin(&w.c, 7_321);
    let (bd, _) = tb::bilateral_point(&w.lib, &in_time, &w.script("KpfStmtDisputePoint"), xk(&w.c), 0, w.payer(&w.c, &fd)).unwrap();
    refused_landed("a dispute of the late close", &bd, &w.keys, landed);
    let fa = coin(&w.f, 7_322);
    let ba = tb::bilateral_apply(&w.lib, &in_time, &w.script("KpfStmtApply"), w.payer(&w.f, &fa)).unwrap();
    refused_landed("the late close applied", &ba, &w.keys, landed);
    let late = nth(&sg, 0, st, landed);
    // (Rebuild D: open rows hold no share. While the late close stands B's claim could be paid by floor weight, C's
    // floor in the weight: 7.9 KAS of what R holds beyond its floors, 15.8 KAS.)
    assert!(rl.s.rows.iter().any(|r| r.gross != 0), "while it stands, R's rows keep C's leg");
    assert_eq!(share_paid(&rl.s, &cb.s, cb.value as i64).map(|s| s.paid).ok(), Some(790_000_000), "and B's share is paid even so, C's floor counted");
    // The tool's void, as `statement void` and the loop send it: the position's 282 bytes shown, the funder the ender.
    // (A key that is neither side's writes no time: the close binds the position as it was, docs/DESIGN-EXIT-ONE.md 2.3.)
    let on = pos.s.clone();
    let shown = [&[0x20u8][..], &on.fixed()[..], &on.moving()[..]].concat();
    assert_eq!(shown.len(), 282);
    let fv = coin(&w.f, 7_323);
    let sv = ok("the void the tool sends", &thb::stated_void_shown(&w.lib, &late, &shown, &w.script("KpfStmtVoid"), xk(&w.f), w.payer(&w.f, &fv)).unwrap(), &w.keys);
    assert!(writes(&w, &sv, &on.hash()), "the position again, as the close bound it");
    let cut = (st.bond - kpf_protocol::thin::VOID_ENDER_PAY) / 4;
    assert_eq!(paid_to(&sv, &xk(&w.w)) as i64, st.bond - kpf_protocol::thin::VOID_ENDER_PAY - cut, "G has 3.045 KAS of its 4.16 back");
    assert_eq!(st.bond - kpf_protocol::thin::VOID_ENDER_PAY - cut, 304_500_000);
    let to_f = paid_to(&sv, &xk(&w.f)) as i64 - (fv[0].amount as i64 - sv.fee as i64 - kpf_protocol::thin::ORACLE_FEE as i64);
    assert_eq!(to_f, kpf_protocol::thin::VOID_ENDER_PAY, "0.1 KAS to the ender");
    // The position again; a close in time (anyone's, at the next grid time after the side's time the late close wrote),
    // applied: R's rows empty and B's claim is paid its share.
    let back = find(&w, &sv, &on.hash(), on.clone(), (T0 + 400) as u64);
    let t1 = (back.s.x.time_of(SIDE_B).unwrap_or(T0) + 99) / 100 * 100;
    let ff = coin(&w.f, 7_324);
    let (b2, st2, _, en2) = eb::close_by_anyone(&w.lib, &back, &rl, &w.script("KpfBiStateBehind"), SIDE_B, &[P13], t1, xk(&w.f), w.payer(&w.f, &ff)).expect("anyone's close in time");
    let s2 = ok("anyone's close in time", &b2, &w.keys);
    let rl = find(&w, &s2, &rl.s.hash(), rl.s, rl.daa);
    let fa = coin(&w.f, 7_325);
    let sp = ok("applied", &tb::bilateral_apply(&w.lib, &nth(&s2, 0, st2, (t1 + 10) as u64), &w.script("KpfStmtApply"), w.payer(&w.f, &fa)).unwrap(), &w.keys);
    let note = find(&w, &sp, &en2.note.hash(), en2.note, (t1 + 700) as u64);
    let (_, _, rl2) = apply_e(&w, &rl, &note, &pos.s.x.legs, 7_326);
    assert!(rl2.s.rows.iter().all(|r| r.gross == 0), "R's rows empty");
    let (_, spb, _) = share(&w, &rl2, &cb, 7_327);
    assert_eq!(spb.paid, 830_000_000, "B is paid its share, 8.3 KAS (13.3 KAS with its floor paid at once)");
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
/// A claim to a key is not swept by age (its key ends it). Since rebuild C (review IR4-1) the sweep by age shows R2's
/// claim to R1 at place 2, as old, its rest (40 KAS) all R1 is owed: refused without it. Rebuild D: a share is by floor
/// weight, so each claim is written with the floor of its note's leg (5 KAS) and each reserve's `Eu` holds its one
/// claim's (the last claim not counted whole, which an unsigned sweep may end): the parts are as before, 0.1 KAS and
/// 0.15 KAS (claims written with no floor would share nothing).
#[test]
fn ir1_5_two_called_reserves_end_after_thirty_days() {
    let w = world();
    let o1 = open(&w, &w.a, 10 * KAS, 7_400);
    let o2 = open(&w, &w.w, 10 * KAS, 7_401);
    let e = 5 * KAS;
    let root = claim_root(e, false, 0);
    let r1 = Reserve { called: CALLED, owed: 50 * KAS, basis: 40 * KAS, held: 10_000_000, cooldown: 40 * KAS, claims: kpf_protocol::reserve::Claims { paid1: 10 * KAS, ..o1.r.s.claims }, ..o1.r.s }.with_level(e, 0, 0);
    let rl = OLive { s: r1, value: (10_000_000 + KAS) as u64, op: op(7_402), ..o1.r.clone() };
    let c1 = claim_with(r1.sid, 10 * KAS, o2.r.s.sid, xk(&w.w), 50 * KAS, root);
    let cl = OLive { s: c1, value: NOTE_MIN as u64, id: o1.r.id, op: op(7_403), daa: 6_900 };
    // (R2's claim to R1: the counter the sweep by age shows, review IR4-1.)
    let c2 = claim_with(o2.r.s.sid, 0, o1.r.s.sid, xk(&w.a), 40 * KAS, root);
    let c2l = OLive { s: c2, value: NOTE_MIN as u64, id: o2.r.id, op: op(7_408), daa: 6_900 };
    assert!(share_paid(&r1, &c1, NOTE_MIN).is_err(), "unsigned and young: its part below a least waits while R1 is owed");
    assert!(share_paid_at(&r1, &c1, NOTE_MIN, STALE_DAA - 1, Some(&c2)).is_err(), "thirty days less one DAA: it waits");
    assert!(share_paid_at(&r1, &c1, NOTE_MIN, STALE_DAA, None).is_err(), "IR4-1: no claim of R2 to R1 shown: it waits");
    assert!(share_ended(&r1, &c1, NOTE_MIN).is_err(), "signed: a claim to a reserve is not ended by a key");
    let sweep = share_paid_at(&r1, &c1, NOTE_MIN, STALE_DAA, Some(&c2)).expect("thirty days: swept");
    assert_eq!((sweep.paid, sweep.age, sweep.reserve.called), (10_000_000, STALE_DAA, 0), "a part of 0.1 KAS; the age asked; R1's call ends (its one claim)");
    let (coins, cv) = sweep.coins.unwrap();
    assert_eq!((coins.sid, coins.asked, cv), (o2.r.s.sid, 40 * KAS, 10_000_000 + NOTE_MIN), "into R2: 0.1 KAS, asking the part and what was written off");
    // At the script: one DAA short of thirty days refused (the inputs that old), and with no age; thirty days taken.
    let short = SharePaid { age: STALE_DAA - 1, ..sweep.clone() };
    let f = coin(&w.f, 7_404);
    refused("the sweep at thirty days less one DAA", &eb::call_pay_behind_shown(&w.lib, &rl, &cl, &w.script("KpfResCallPayBilateral"), &short, Some(&c2l), w.payer(&w.f, &f)).unwrap(), &w.keys, 1);
    let young = SharePaid { age: 0, ..sweep.clone() };
    let f = coin(&w.f, 7_405);
    refused("the sweep with no age", &eb::call_pay_behind_shown(&w.lib, &rl, &cl, &w.script("KpfResCallPayBilateral"), &young, Some(&c2l), w.payer(&w.f, &f)).unwrap(), &w.keys, 1);
    let f = coin(&w.f, 7_414);
    refused("IR4-1: the sweep at thirty days with no claim of R2 to R1 shown", &eb::call_pay_behind_as(&w.lib, &rl, &cl, &w.script("KpfResCallPayBilateral"), &sweep, w.payer(&w.f, &f)).unwrap(), &w.keys, 1);
    let f = coin(&w.f, 7_406);
    let (b, sp) = eb::call_pay_behind_at(&w.lib, &rl, &cl, &w.script("KpfResCallPayBilateral"), STALE_DAA, Some(&c2l), w.payer(&w.f, &f)).expect("the sweep at thirty days");
    assert_eq!(sp, sweep);
    let s1 = ok("R1's claim to R2 swept at thirty days", &b, &w.keys);
    stack::deepest("KpfResCallPayBilateral (a sweep by age)", &s1);
    assert!(b.tx.inputs.iter().filter(|i| i.sequence == STALE_DAA as u64).count() == 3, "the three objects held to thirty days");
    let c2l = find(&w, &s1, &c2.hash(), c2, 7_000);
    assert_eq!(c2l.value, NOTE_MIN as u64, "R2's claim to R1 written again as it was");
    let r1_after = find(&w, &s1, &sp.reserve.hash(), sp.reserve, 7_000);
    let coins = find(&w, &s1, &coins.hash(), coins, 7_000);
    // R2: called, owes R1 a claim of 40 KAS, holds 0.05 KAS, is owed 40 KAS by R1's claim. R1's coins bring its count to
    // nothing; its claim to R1 is then swept by the gate as built, and R2's call ends.
    let r2 = Reserve { called: CALLED, owed: 40 * KAS, basis: 40 * KAS, held: 5_000_000, cooldown: 40 * KAS, ..o2.r.s }.with_level(e, 0, 0);
    let r2l = OLive { s: r2, value: (5_000_000 + KAS) as u64, op: op(7_407), ..o2.r.clone() };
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
    let ck = claim_with(r1.sid, 10 * KAS, NONE, xk(&w.w), 50 * KAS, root);
    let ckl = OLive { s: ck, op: op(7_412), ..cl.clone() };
    assert!(share_paid_at(&r1, &ck, NOTE_MIN, 10 * STALE_DAA, Some(&c2)).is_err(), "a claim to a key waits whatever its age");
    let mut forged = share_paid(&Reserve { cooldown: 0, ..r1 }, &ck, NOTE_MIN).unwrap();
    forged.reserve.cooldown = r1.cooldown;
    forged.age = STALE_DAA;
    let f = coin(&w.f, 7_413);
    refused("a claim to a key swept at thirty days", &eb::call_pay_behind_as(&w.lib, &rl, &ckl, &w.script("KpfResCallPayBilateral"), &forged, w.payer(&w.f, &f)).unwrap(), &w.keys, 1);
}

// ---------------------------------------------------------------- checked: doors that held

/// Checked, no finding. On a called reserve's position, a stranger states no liquidation of the side in the position
/// and no close of it (the stranger's branch asks kind 4 of a side behind); and a called reserve of which a share was
/// paid is not brought back (both counts must be nothing), whatever is added to it. Rebuild D: the refused return writes
/// what `back` writes (its claims counted whole, the call count one more); the model takes it where no share was paid.
#[test]
fn ir1_c_doors_that_held() {
    let w = world();
    let (ps, cb, rl) = called_book(&w, 7_500);
    let pos = &ps[1];
    // A liquidation of C (side A, in the position) at 8.3, the rule's for R's owner, stated by F with R shown: since
    // build STEP a step, the least cut that restores C (docs/DESIGN-LAYOUT-W3.md, 2).
    let (st3, tk3, m3) = pos.s.stepped_by(SIDE_A, P8_3, T0, pos.value as i64, None).expect("the rule's step, by R's owner");
    let st3f = Statement { stater_key: xk(&w.f), ..st3 };
    for (what, shown) in [("a stranger's step, R shown", Some(&rl)), ("a stranger's step, nothing shown", None)] {
        let f = coin(&w.f, 7_520);
        refused(what, &eb::state_behind_shown(&w.lib, pos, &w.script("KpfBiStateBehind"), &st3f, &tk3.said(), m3.behind, m3.gain.max(0), shown, w.payer(&w.f, &f)).unwrap(), &w.keys, 1);
    }
    // A close of C's own side (in the position) stated by F with R shown.
    let (st4, tk4, e4) = pos.s.ends_by_shown(KIND_POSITION_CLOSE, SIDE_A, &[P13], T0, pos.value as i64, &rl.s).unwrap();
    let st4f = Statement { stater_key: xk(&w.f), ..st4 };
    assert!(pos.s.closed_by_anyone(SIDE_A, &[P13], T0, pos.value as i64, xk(&w.f), &rl.s).is_err(), "the model refuses a stranger's close of a side in the position");
    let f = coin(&w.f, 7_521);
    refused("a stranger's close of the side in the position", &eb::state_behind_shown(&w.lib, pos, &w.script("KpfBiStateBehind"), &st4f, &tk4.said(), e4.note.side, e4.note.asked, Some(&rl), w.payer(&w.f, &f)).unwrap(), &w.keys, 1);
    // R's rows emptied by anyone's close; B's claim paid its share; R stays called after it, even made whole, its claims counted whole.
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
    // (Review A24C-3: its claims count whole, and it stays called until they are paid.)
    assert_eq!(brought_back(&Reserve { called: 5_000, ..rl.s }).ok(), Some(Reserve { called: 5_000, ..rl.s }.with_level(0, rl.s.owed - rl.s.claims.paid2, rl.s.calls() + 1)), "the model: a share was paid, so it stays called");
    let unpaid = Reserve { claims: kpf_protocol::reserve::Claims { paid1: 0, ..rl.s.claims }, ..rl.s };
    assert_eq!(brought_back(&Reserve { called: 5_000, ..unpaid }).ok(), Some(Reserve { called: 0, ..unpaid }.with_level(0, rl.s.owed, rl.s.calls() + 1)), "the model: the same reserve, no share paid, is brought back");
    let f = coin(&w.f, 7_527);
    let back = Reserve { called: 0, ..rl.s }.with_level(0, rl.s.owed, rl.s.calls() + 1);
    refused("a called reserve brought back after a share", &eb::back_behind_as(&w.lib, &OLive { s: Reserve { called: 5_000, ..rl.s }, ..rl.clone() }, &w.script("KpfResWithdrawBilateral"), &back, w.payer(&w.f, &f)).unwrap(), &w.keys, 1);
}
