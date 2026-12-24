//! Bilateral positions, step 1, at the engine (docs/DESIGN-BILATERAL-STEP1.md 7.4; its section 10, S1 to S9, holds over
//! the sections above it). Every script of the five is run in the rusty-kaspa engine by the builders of
//! `bilateral_build`, against the model of `two`; a refusal is a transaction the builder made and then a test changed.
//!
//! Sizes (measured by `bilateral_sizes` below; signed transactions as the mass calculator counts their bytes, at the
//! tool's amounts): a placement 1,891 bytes, a match 4,483 (the long's rest written, the short used up), an
//! addition 1,580, a close by both 1,593. Compiled scripts: `KpfOrderPlace` 841, `KpfOrderMatch` 2,996, `KpfOrderCancel`
//! 1,370, `KpfBiDeposit` 549, `KpfBiCloseBoth` 420 bytes.

use std::collections::BTreeSet;

use kaspa_consensus_core::hashing::sighash::{calc_schnorr_signature_hash, SigHashReusedValuesUnsync};
use kaspa_consensus_core::hashing::sighash_type::{SigHashType, SIG_HASH_ALL, SIG_HASH_ANY_ONE_CAN_PAY, SIG_HASH_NONE, SIG_HASH_SINGLE};
use kaspa_consensus_core::tx::{CovenantBinding, MutableTransaction, ScriptPublicKey, TransactionId, TransactionOutpoint, TransactionOutput, UtxoEntry};
use kaspa_consensus_core::Hash;
use kpf_protocol::cross::{XLeg, XTerms, MARGIN_MAX, SIDE_A, SIDE_B};
use kpf_protocol::oracle_build::{OBuilt, OLive, OPlan, OSigned};
use kpf_protocol::state::{sm8, LONG, SHORT};
use kpf_protocol::thin_build::{hash_spk, Anchor, LibScript, Payer};
use kpf_protocol::bilateral::*;
use kpf_protocol::bilateral_artifacts::BILATERAL;
use kpf_protocol::bilateral_build::{self as tb, code_of, bilateral_lib_check, bilateral_lib_copy, bilateral_lib_names, bilateral_lib_scripts, bilateral_match_as, bilateral_registry_anchors as registry_anchors, bilateral_registry_genesis as registry_genesis};
use kpf_protocol::tx::{bv, iv, p2pk_spk, Arg, KeySet, KeyUtxo, MIN_FEE_RATE};
use secp256k1::{Keypair, Message, Secp256k1, SecretKey};
use silverscript_abi::{ArtifactValue, TypeArtifact};

const KAS: i64 = 100_000_000;
/// The scale of the template's market: 10^8 base units a unit.
const SC: i64 = 100_000_000;
/// 10 KAS a unit.
const P10: i64 = 1_000_000_000;
const T0: u64 = 6_500;

fn kp(seed: u8) -> Keypair {
    Keypair::from_secret_key(&Secp256k1::new(), &SecretKey::from_slice(&[seed; 32]).expect("a secret key"))
}
fn xk(k: &Keypair) -> [u8; 32] {
    k.x_only_public_key().0.serialize()
}
fn op(n: u32) -> TransactionOutpoint {
    let mut b = [0u8; 32];
    b[..4].copy_from_slice(&n.to_le_bytes());
    b[31] = 0x77;
    TransactionOutpoint { transaction_id: TransactionId::from_bytes(b), index: 0 }
}
fn fund(key: [u8; 32], n: u32) -> KeyUtxo {
    KeyUtxo { outpoint: op(10_000 + n), amount: 1_000 * KAS as u64, daa: T0, key }
}

struct W {
    a: Keypair,
    b: Keypair,
    c: Keypair,
    f: Keypair,
    keys: KeySet,
    lib: [u8; 32],
    genesis: kaspa_consensus_core::tx::Transaction,
    scripts: Vec<LibScript>,
    rid: Hash,
}

impl W {
    fn script(&self, name: &str) -> LibScript {
        kpf_protocol::split::any(&self.scripts, name).unwrap_or_else(|| panic!("{name}"))
    }
    fn payer<'a>(&self, who: &Keypair, funds: &'a [KeyUtxo]) -> Payer<'a> {
        Payer { funds, change_to: xk(who), rate: MIN_FEE_RATE }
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
    let (a, b, c, f) = (kp(1), kp(2), kp(3), kp(9));
    let mut keys = KeySet::new();
    for k in [&a, &b, &c, &f] {
        keys.add_keypair(*k);
    }
    let funds = vec![fund(xk(&f), 1)];
    // (A library of the twenty-eight of a reserve on either side too: 1,375 KAS at 11 KAS a copy.)
    let funds: Vec<kpf_protocol::tx::KeyUtxo> = funds.iter().map(|u| kpf_protocol::tx::KeyUtxo { amount: 2_500 * 100_000_000, ..u.clone() }).collect();
    let (g, lib) = tb::bilateral_lib_genesis_of(names, 1, 13 * KAS as u64, None, Payer { funds: &funds, change_to: xk(&f), rate: MIN_FEE_RATE }).expect("genesis");
    let gs = g.sign(&keys).expect("genesis signed");
    let scripts = kpf_protocol::fixtures::scripts_with_left(&gs.tx, 6_000);
    W { a, b, c, f, keys, lib, genesis: gs.tx, scripts, rid: Hash::from_bytes([0x52; 32]) }
}

fn terms() -> XTerms {
    XTerms { term: 6_048_000, mmr_bps: 500, g_bps: 50, liq_fee_bps: 50, keeper_fee_min: 10_000_000, carrier: 20_000_000, idle_daa: 864_000, grace_daa: 100, late_daa: 100, quiet_daa: 20 }
}
fn tpl() -> BilateralTerms {
    BilateralTerms { t: terms(), market: [0xc1; 32], committee: [0xc2; 32], scale: SC, price_max: 100_000_000_000_000, dispute_period: 600, bond_bps: 1_000 }
}
/// An order of `units` whole units at `limit`, bringing `margin` and `tip`; asks the maintenance, keeps the
/// maintenance, no min fill, no end.
fn order(t: &BilateralTerms, owner: [u8; 32], way: i64, units: i64, limit: i64, margin: i64, tip: i64) -> BilateralOrder {
    BilateralOrder { tpl: t.hash(), owner, direction: way, left: units * t.scale, price: limit, margin, tip, counter_margin: 0, margin_cap: 0, min_fill: 0, expiry: 0, fee: 0, first: 0, seed: [0; 8] }
}
fn live<T>(w: &W, s: T, value: i64, n: u32) -> OLive<T> {
    OLive { s, value: value as u64, id: Some(w.rid), op: op(n), daa: 6_000 }
}
fn coin(w: &W, who: &Keypair, n: u32) -> Vec<KeyUtxo> {
    let _ = w;
    vec![fund(xk(who), n)]
}

/// Why a transaction is refused: the builder, or the engine (the inputs that fail, the transaction-level errors).
#[derive(Debug)]
enum No {
    Builder(String),
    Engine(Vec<usize>, Vec<String>),
}

fn run(b: &OBuilt, keys: &KeySet) -> Result<OSigned, No> {
    let sg = b.sign(keys).map_err(|e| No::Builder(e.to_string()))?;
    let v = kpf_protocol::verify::verify(&sg.tx, &sg.entries);
    if v.is_ok() {
        Ok(sg)
    } else {
        Err(No::Engine((0..sg.tx.inputs.len()).filter(|i| !v.input_ok(*i)).collect(), v.tx_errors.clone()))
    }
}
fn ok(what: &str, b: &OBuilt, keys: &KeySet) -> OSigned {
    // (Every other part of its source refuses what this one takes: docs/DESIGN-SPLIT.md, decision 267.)
    b.refused_by_other_parts(keys).unwrap_or_else(|e| panic!("{what}: {e}"));
    run(b, keys).unwrap_or_else(|e| panic!("{what}: {e:?}"))
}
/// The engine refuses it: an input's script fails, and no transaction-level rule but the mass of failing inputs.
fn refused(what: &str, b: &OBuilt, keys: &KeySet) -> Vec<usize> {
    match run(b, keys) {
        Err(No::Engine(inputs, tx)) => {
            let other: Vec<&String> = tx.iter().filter(|e| !e.starts_with("mass exceeds block limits")).collect();
            assert!(other.is_empty() && !inputs.is_empty(), "{what}: refused for a reason that is no script's: {inputs:?} {tx:?}");
            inputs
        }
        Err(No::Builder(m)) => panic!("{what}: the builder, not the engine, refused it: {m}"),
        Ok(_) => panic!("{what}: ACCEPTED"),
    }
}
/// The engine refuses it at input `i` (the script of the operation).
fn refused_at(what: &str, b: &OBuilt, keys: &KeySet, i: usize) {
    let f = refused(what, b, keys);
    assert!(f.contains(&i), "{what}: refused, but not by input {i}: {f:?}");
}

/// `tx` with the signature of the whole by `k` in the signature script of input `i` replaced by a valid signature
/// of `k` of the kind `ty` (as `resign` of `auditT28_bilateral.rs`).
fn resign(tx: &kaspa_consensus_core::tx::Transaction, entries: &[UtxoEntry], i: usize, k: &Keypair, ty: SigHashType) -> kaspa_consensus_core::tx::Transaction {
    let secp = Secp256k1::new();
    let all = kpf_protocol::tx::sighash(tx, entries, i);
    let mut old = secp.sign_schnorr_no_aux_rand(&Message::from_digest(all), k).as_ref().to_vec();
    old.push(0x01);
    let pat = [vec![0x41], old].concat();
    let ss = &tx.inputs[i].signature_script;
    let at = ss.windows(pat.len()).position(|x| x == pat.as_slice()).expect("the signature in the script");
    let mt = MutableTransaction::with_entries(tx.clone(), entries.to_vec());
    let reused = SigHashReusedValuesUnsync::new();
    let h = calc_schnorr_signature_hash(&mt.as_verifiable(), i, ty, &reused).as_bytes();
    let sig = secp.sign_schnorr_no_aux_rand(&Message::from_digest(h), k);
    secp.verify_schnorr(&sig, &Message::from_digest(h), &k.x_only_public_key().0).expect("a valid signature of its kind");
    let mut new = sig.as_ref().to_vec();
    new.push(ty.to_u8());
    let mut tx2 = tx.clone();
    tx2.inputs[i].signature_script.splice(at + 1..at + 66, new);
    tx2
}

/// Review T28-2: valid signatures of `k` of every other kind (none, single, and each of the three with only this
/// input) in place of its signature of the whole at input `i` of `sg`: each refused by that input's script. The
/// signature of the whole put back the same way is taken.
fn not_of_the_whole(what: &str, sg: &OSigned, i: usize, k: &Keypair) {
    let verdict = |tx: &kaspa_consensus_core::tx::Transaction| {
        let v = kpf_protocol::verify::verify(tx, &sg.entries);
        (v.is_ok(), (0..tx.inputs.len()).filter(|j| !v.input_ok(*j)).collect::<Vec<_>>(), v.tx_errors.clone())
    };
    assert!(verdict(&resign(&sg.tx, &sg.entries, i, k, SIG_HASH_ALL)).0, "{what}: the signature of the whole put back is taken");
    for ty in [SIG_HASH_NONE, SIG_HASH_SINGLE, SIG_HASH_ALL | SIG_HASH_ANY_ONE_CAN_PAY, SIG_HASH_NONE | SIG_HASH_ANY_ONE_CAN_PAY, SIG_HASH_SINGLE | SIG_HASH_ANY_ONE_CAN_PAY] {
        let (ok, failed, tx_errors) = verdict(&resign(&sg.tx, &sg.entries, i, k, ty));
        assert!(!ok && failed == vec![i] && tx_errors.is_empty(), "{what}: a valid signature of the kind {} is not refused by its script alone: {failed:?} {tx_errors:?}", ty.to_u8());
    }
}

fn with_arg(b: &OBuilt, input: usize, i: usize, a: Arg) -> OBuilt {
    let mut c = b.clone();
    match &mut c.plans[input] {
        OPlan::Contract { args, .. } => args[i] = a,
        _ => panic!("input {input} is not a script"),
    }
    c
}
fn set_spk(b: &OBuilt, i: usize, spk: ScriptPublicKey) -> OBuilt {
    let mut c = b.clone();
    c.tx.outputs[i].script_public_key = spk;
    c
}
fn set_value(b: &OBuilt, i: usize, v: u64) -> OBuilt {
    let mut c = b.clone();
    c.tx.outputs[i].value = v;
    c
}
/// An output more, before the change, under `id` (or none).
fn push_out(b: &OBuilt, value: u64, spk: ScriptPublicKey, id: Option<(u16, Hash)>) -> OBuilt {
    let mut c = b.clone();
    let at = c.change.expect("a change");
    c.tx.outputs.insert(at, TransactionOutput { value, script_public_key: spk, covenant: id.map(|(a, h)| CovenantBinding { authorizing_input: a, covenant_id: h }) });
    c.output_labels.insert(at, "more".into());
    c.change = Some(at + 1);
    c
}
/// Output `i` taken out (it is not the change).
fn drop_out(b: &OBuilt, i: usize) -> OBuilt {
    let mut c = b.clone();
    let ch = c.change.expect("a change");
    assert_ne!(i, ch);
    c.tx.outputs.remove(i);
    c.output_labels.remove(i);
    c.change = Some(if ch > i { ch - 1 } else { ch });
    c
}
/// An input more: an object of the state `h` under `id`, named by input `l` at place `k`.
fn push_in(w: &W, b: &OBuilt, h: &[u8; 32], id: Hash, value: u64, n: u32, l: i64, k: i64) -> OBuilt {
    let mut c = b.clone();
    let redeem = kpf_protocol::thin_artifacts::kit().object(&w.lib, h);
    let spk = kaspa_txscript::pay_to_script_hash_script(&redeem);
    c.tx.inputs.push(kaspa_consensus_core::tx::TransactionInput::new_with_compute_budget(op(n), vec![], 0, 0));
    c.entries.push(UtxoEntry::new(value, spk, 6_000, false, Some(id)));
    c.plans.push(OPlan::Contract { which: kpf_protocol::oracle_build::OWhich::T("KpfObject"), redeem, entry: "go", args: vec![iv(l), iv(k)] });
    c.input_labels.push("an object more".into());
    c
}
fn who(j: i64, n: i64, q: i64) -> Arg {
    bv(&[j, n, q].iter().flat_map(|x| sm8(*x)).collect::<Vec<u8>>())
}

/// A side's birth as the match computes it: the first 8 bytes of `blake2b` of the seed and the landing, each a pushed
/// number of 8 bytes.
fn born_at(seed: &[u8; 8], landing: i64) -> Birth {
    kpf_protocol::committee::blake2b(&[&[0x08u8][..], &seed[..], &[0x08], &sm8(landing)].concat())[..8].try_into().unwrap()
}

/// What the script computes of two orders, whatever it refuses: the position, the tips, what rests.
fn raw(t: &BilateralTerms, l: &BilateralOrder, lv: i64, s: &BilateralOrder, sv: i64, n: i64, x: i64) -> BilateralMatched {
    let mmr = t.t.mmr_bps;
    let (am, lf, bm, sf) = (share(l.margin, n, l.left), share(l.tip, n, l.left), share(s.margin, n, s.left), share(s.tip, n, s.left));
    let w = worth(n, x, t.scale);
    let (ca, cb) = (counter_margin(w, l.counter_margin, mmr), counter_margin(w, s.counter_margin, mmr));
    let position = Bilateral {
        t: t.t,
        legs: vec![t.leg(n, x)],
        a_key: l.owner,
        b_key: s.owner,
        a_margin: am,
        b_margin: bm,
        cooldown: 0,
        dispute_period: t.dispute_period,
        bond_bps: t.bond_bps,
        a_counter_margin: ca,
        b_counter_margin: cb,
        birth: [born_at(&l.seed, 6_000), born_at(&s.seed, 6_000)],
        count: 1,
        a_cooldown: 0,
        b_cooldown: 0,
        fees: vec![],
    };
    // (What rests carries its order's first landing, and its side's birth as its seed: the orders here landed at 6,000.
    // Review IR20-1; docs/DESIGN-LAYOUT-W3.md, "As built, build BIRTH".)
    let rest = |o: &BilateralOrder, v: i64, m: i64, f: i64| {
        if o.left - n > 0 {
            BilateralRest::Order(BilateralOrder { left: o.left - n, margin: o.margin - m, tip: o.tip - f, first: if o.first > 0 { o.first } else { 6_000 }, seed: born_at(&o.seed, 6_000), ..*o }, v - m - f)
        } else if v - m - f >= PAY_MIN {
            BilateralRest::Back(v - m - f)
        } else {
            BilateralRest::Nothing
        }
    };
    BilateralMatched { position, tips: lf + sf, long: rest(l, lv, am, lf), short: rest(s, sv, bm, sf) }
}

/// The base case: A long 10 units at 10 KAS, B short 10 at 10 KAS, 20 KAS of margin each, a tip of 0.1 KAS each;
/// each order holds 5 KAS more than its margin and tip.
fn pair(w: &W) -> (BilateralTerms, OLive<BilateralOrder>, OLive<BilateralOrder>) {
    let t = tpl();
    let l = order(&t, xk(&w.a), LONG, 10, P10, 20 * KAS, KAS / 10);
    let s = order(&t, xk(&w.b), SHORT, 10, P10, 20 * KAS, KAS / 10);
    (t, live(w, l, l.margin + l.tip + 5 * KAS, 101), live(w, s, s.margin + s.tip + 5 * KAS, 102))
}

fn matched(w: &W, t: &BilateralTerms, l: &OLive<BilateralOrder>, s: &OLive<BilateralOrder>, n: i64, x: i64) -> (OBuilt, BilateralMatched) {
    tb::bilateral_match(&w.lib, t, l, s, &w.script("KpfOrderMatch"), n, x, w.payer(&w.f, &coin(w, &w.f, 7))).unwrap_or_else(|e| panic!("the match: {e}"))
}
/// The match of `m` written as given, its position with both side times the later landing of the two orders, made
/// even, as the script writes them (docs/DESIGN-EXIT-ONE.md, 2.2 (E)), so that what a test forges is refused for what it
/// forges and not for the times.
fn forced(w: &W, tb: &[u8], l: &OLive<BilateralOrder>, s: &OLive<BilateralOrder>, n: i64, x: i64, m: &BilateralMatched) -> OBuilt {
    let m = stamped(m, l, s);
    bilateral_match_as(&w.lib, tb, l, s, &w.script("KpfOrderMatch"), n, x, &m, w.payer(&w.f, &coin(w, &w.f, 7))).unwrap_or_else(|e| panic!("the forced match: {e}"))
}
/// `m` with both side times as a match of `l` and `s` writes them (`match_stamp`), and each side's birth of its order's
/// seed and landing (docs/DESIGN-LAYOUT-W3.md, "As built, build BIRTH").
fn stamped(m: &BilateralMatched, l: &OLive<BilateralOrder>, s: &OLive<BilateralOrder>) -> BilateralMatched {
    BilateralMatched { position: m.position.stamped(kpf_protocol::bilateral::match_stamp(l.daa, s.daa)), ..m.clone() }.born([l.s.seed, s.s.seed], [l.daa as i64, s.daa as i64])
}

/// A bilateral position as a match of the base case writes it, live under the registry's id.
fn position(w: &W) -> OLive<Bilateral> {
    let (t, l, s) = pair(w);
    let m = bilateral_match_model(&t, &l, &s);
    OLive { s: m.position.clone(), value: m.position.pot() as u64, id: Some(w.rid), op: op(301), daa: 6_000 }
}
fn bilateral_match_model(t: &BilateralTerms, l: &OLive<BilateralOrder>, s: &OLive<BilateralOrder>) -> BilateralMatched {
    kpf_protocol::bilateral::bilateral_match(t, &l.s, l.value as i64, &s.s, s.value as i64, l.s.left, P10).expect("the model's match")
}

// ----------------------------------------------------------------------------------------------- the layout

#[test]
fn bilateral_layout() {
    let w = world();
    let a = position(&w).s;
    let mv = a.moving();
    assert_eq!(mv.len(), 183);
    let at = |i: usize| kpf_protocol::state::int8(&mv[i..i + 8]);
    assert_eq!(&mv[1..33], &a.a_key);
    assert_eq!(&mv[34..66], &a.b_key);
    let want = [
        (67, a.a_margin),
        (76, a.b_margin),
        (85, 0),
        (94, a.t.late_daa),
        (103, a.dispute_period),
        (112, a.bond_bps),
        (121, a.a_counter_margin),
        (130, a.b_counter_margin),
        (157, 1),
        (166, 0),
        (175, 0),
    ];
    for (i, v) in want {
        assert_eq!(mv[i - 1], 0x08, "a push before {i}");
        assert_eq!(at(i), v, "the number at {i}");
    }
    // (The births at 138..156: A's and B's, each 8 bytes after its push. docs/DESIGN-LAYOUT-W3.md, "As built, build BIRTH".)
    assert_eq!((mv[138], mv[147]), (0x08, 0x08), "the births' two pushes");
    assert_eq!((&mv[139..147], &mv[148..156]), (&a.birth[0][..], &a.birth[1][..]), "A's birth at 139..147, B's at 148..156");
    assert_eq!(&mv[138..156], &birth_bytes(&a.birth)[..], "the births at 138..156");
    let back = Bilateral::from_parts(&a.terms(), a.legs.clone(), &mv).expect("read back");
    assert_eq!(back, a);
    let other = Bilateral { birth: [*b"eight by", *b"tes each"], ..a.clone() };
    let back = Bilateral::from_parts(&other.terms(), other.legs.clone(), &other.moving()).expect("any 16 bytes read back");
    assert_eq!(back.birth, [*b"eight by", *b"tes each"], "no number a birth holds is refused: no script reads it as one");
    let enc = BilateralObj::Position(a.clone()).encode();
    assert_eq!(BilateralObj::decode(&enc).expect("decoded"), BilateralObj::Position(a.clone()));
    for len in [138usize, 171, 180, 182, 184] {
        let m: Vec<u8> = (0..len).map(|i| mv.get(i).copied().unwrap_or(0)).collect();
        assert!(Bilateral::from_parts(&a.terms(), a.legs.clone(), &m).is_err(), "a moving part of {len} bytes");
    }
    let mut late = mv.clone();
    late[94..102].copy_from_slice(&sm8(a.t.late_daa + 1));
    assert!(Bilateral::from_parts(&a.terms(), a.legs.clone(), &late).is_err(), "a max delay not the terms'");
    // The template: the max delay is the terms', and the bytes are exactly a template's.
    let tb = tpl().bytes();
    assert_eq!(tb.len(), 201);
    assert_eq!(BilateralTerms::from_bytes(&tb).expect("a template"), tpl());
    let mut off = tb.clone();
    off[175..183].copy_from_slice(&sm8(101));
    assert!(BilateralTerms::from_bytes(&off).is_err());
}

// ----------------------------------------------------------------------------------------------- the forms apart

/// A zero of each parameter's type, `who` naming input 0 at every place.
fn zeros(e: &silverscript_abi::SilEntryArtifact) -> Vec<ArtifactValue> {
    // (Review T28-1: every argument zero, a script stops at its first line, before it reads what it is shown. The
    // test below gives real ones where they matter: `real`.)
    let vals: Vec<ArtifactValue> = e
        .params
        .iter()
        .map(|q| match &q.ty {
            TypeArtifact::Int => ArtifactValue::Int(0),
            TypeArtifact::Bool => ArtifactValue::Bool(false),
            TypeArtifact::Byte => ArtifactValue::Byte(0),
            TypeArtifact::FixedBytes { len } => ArtifactValue::Bytes(vec![0; *len]),
            TypeArtifact::Sig => ArtifactValue::Bytes(vec![0; 65]),
            TypeArtifact::Pubkey => ArtifactValue::Bytes(vec![0; 32]),
            _ => ArtifactValue::Bytes(vec![]),
        })
        .collect();
    // (A `who` of 24 zero bytes names input 0 at every place.)
    vals
}

/// An object in one of the forms the scripts open, told apart by the length of its moving part: the hash of its
/// fixed part, its terms and the root of its legs (what a script is shown of the fixed part), its moving part and
/// its state.
struct Form {
    fixed: [u8; 32],
    terms: Vec<u8>,
    root: [u8; 32],
    moving: Vec<u8>,
    hash: [u8; 32],
}

/// A real object of each form, of 138, 171, 180 and 183 bytes: a position no reserve covers (the form of 138 bytes),
/// a reserve-backed position, a reserve-backed position marked for an entry, a bilateral position.
fn forms(w: &W) -> Vec<Form> {
    let t = tpl();
    let x = kpf_protocol::thin::Position { t: t.t, legs: vec![t.leg(SC, P10)], a_key: xk(&w.a), b_key: xk(&w.b), a_margin: 20 * KAS, b_margin: 20 * KAS, cooldown: 0, dispute_period: 600, bond_bps: 1_000, a_counter_margin: 7 * KAS, b_counter_margin: 7 * KAS, reserve: None };
    let c = kpf_protocol::thin::Position { b_margin: 0, a_counter_margin: 1, b_counter_margin: 0, reserve: Some([0x5d; 32]), ..x.clone() };
    let m = kpf_protocol::backed::Marked(c.clone());
    let two = position(w).s;
    let of = |x: &kpf_protocol::thin::Position| Form { fixed: x.fixed_hash(), terms: x.terms(), root: x.legs_root(), moving: x.moving(), hash: x.hash() };
    let v = vec![of(&x), of(&c), Form { moving: m.moving(), hash: m.hash(), ..of(&c) }, Form { fixed: two.fixed_hash(), terms: two.terms(), root: two.legs_root(), moving: two.moving(), hash: two.hash() }];
    assert_eq!(v.iter().map(|f| f.moving.len()).collect::<Vec<_>>(), [138, 171, 180, 183]);
    v
}

/// The arguments of `e` where the form `f` is shown at `k` (review T28-1): the slot's length, the fixed part's hash,
/// terms and root of `f`'s object, input 0 at every place, a real moving part of its length at every other
/// parameter of a form's length; a zero of its type at any other.
fn real(e: &silverscript_abi::SilEntryArtifact, k: usize, f: &Form, all: &[Form]) -> Vec<ArtifactValue> {
    let mut vals = zeros(e);
    for (i, q) in e.params.iter().enumerate() {
        let len = match &q.ty {
            TypeArtifact::FixedBytes { len } => *len,
            _ => 0,
        };
        let v = match q.name.as_str() {
            "slotLen" => Some(ArtifactValue::Int(kpf_protocol::thin_artifacts::kit().object_len() as i64)),
            "fixed" if len == 32 => Some(ArtifactValue::Bytes(f.fixed.to_vec())),
            "terms" if len == 90 => Some(ArtifactValue::Bytes(f.terms.clone())),
            "root" if len == 32 => Some(ArtifactValue::Bytes(f.root.to_vec())),
            _ => all.iter().find(|g| i != k && g.moving.len() == len).map(|g| ArtifactValue::Bytes(g.moving.clone())),
        };
        if let Some(v) = v {
            vals[i] = v;
        }
    }
    vals
}

/// What the engine's log says of each opcode it ran (`with_opcode_execution_log_buffer`): its name, and the two
/// top items of the data stack before it, as the log prints them (`0x..`; the top last).
type Ops = Vec<(String, [String; 2])>;

#[derive(Default)]
struct Log {
    part: Vec<u8>,
    ops: Ops,
}

impl std::io::Write for Log {
    fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
        self.part.extend_from_slice(b);
        while let Some(i) = self.part.iter().position(|c| *c == b'\n') {
            let line: Vec<u8> = self.part.drain(..=i).collect();
            let line = String::from_utf8_lossy(&line);
            let op = line.trim_start_matches("Executing opcode: ").split([' ', ',']).next().unwrap_or_default().to_string();
            let stack = line.rsplit_once("dstack: [").map(|(_, s)| s.trim_end().trim_end_matches(']')).unwrap_or_default();
            let items: Vec<&str> = if stack.is_empty() { vec![] } else { stack.split(", ").map(|x| x.trim_matches('"')).collect() };
            let top = |d: usize| items.len().checked_sub(d).map(|j| items[j].to_string()).unwrap_or_default();
            self.ops.push((op, [top(2), top(1)]));
        }
        Ok(b.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// Input `i` of `tx` run in the engine with its log: the opcodes it ran, and whether it failed.
fn traced(tx: &kaspa_consensus_core::tx::Transaction, entries: &[UtxoEntry], i: usize) -> (Ops, bool) {
    use kaspa_txscript::{caches::Cache, covenants::CovenantsContext, EngineCtx, EngineFlags, TxScriptEngine};
    let populated = kaspa_consensus_core::tx::PopulatedTransaction::new(tx, entries.to_vec());
    let cov = CovenantsContext::from_tx(&populated).expect("the covenant context");
    let reused = kaspa_consensus_core::hashing::sighash::SigHashReusedValuesUnsync::new();
    let cache = Cache::new(10_000);
    let mut log = Log::default();
    let failed = {
        let mut vm = TxScriptEngine::from_transaction_input_with_script_units_limit(&populated, &tx.inputs[i], i, &entries[i], EngineCtx::new(&cache).with_reused(&reused).with_covenants_ctx(&cov), EngineFlags { sigop_script_units: 0u64.into() }, u64::MAX.into())
            .with_opcode_execution_log_buffer(&mut log);
        vm.execute().is_err()
    };
    (log.ops, failed)
}

/// A number as the engine's log prints it: its minimal encoding, little-endian, as hex.
fn num_hex(v: i64) -> String {
    let mut b = vec![];
    let mut m = v.unsigned_abs();
    while m > 0 {
        b.push((m & 0xff) as u8);
        m >>= 8;
    }
    if b.last().is_some_and(|x| x & 0x80 != 0) {
        b.push(if v < 0 { 0x80 } else { 0 });
    } else if v < 0 {
        *b.last_mut().expect("a byte") |= 0x80;
    }
    format!("0x{}", b.iter().map(|x| format!("{x:02x}")).collect::<String>())
}

/// `bad`, a moving part of a length the parameter does not take, fails at the check of that length: the opcode it
/// fails at is a check, a few opcodes after the last length it measured, and that length is `bad_len`. `good`, of a
/// length it takes, went the same way to that opcode, measured its own length there, and went on past it (the
/// positive control). Returns the place of the check in the log.
fn at_its_check(what: &str, bad: &(Ops, bool), bad_len: usize, good: &(Ops, bool), good_len: usize) -> usize {
    let (b, failed) = bad;
    assert!(*failed && !b.is_empty(), "{what}: TAKEN");
    let f = b.len() - 1;
    assert!(["OpNumEqualVerify", "OpVerify", "OpEqualVerify"].contains(&b[f].0.as_str()), "{what}: it failed at {}, which checks nothing", b[f].0);
    let s = b[..f].iter().rposition(|(op, _)| op == "OpSize").unwrap_or_else(|| panic!("{what}: it measured no length before it failed"));
    assert!(f - s <= 8, "{what}: it failed {} opcodes after the last length it measured", f - s);
    assert_eq!(b[s + 1].1[1], num_hex(bad_len as i64), "{what}: the last length it measured is not the moving part's");
    let g = &good.0;
    assert!(g.len() > f + 1, "{what}: a moving part of {good_len} bytes did not get past the check either");
    assert!(b.iter().zip(g.iter()).take(f + 1).all(|(x, y)| x.0 == y.0), "{what}: the two went different ways before the check");
    assert_eq!(g[s + 1].1[1], num_hex(good_len as i64), "{what}: the check did not measure the {good_len} bytes there");
    f
}

/// Input 1 runs `name.entry` with `vals` and argument `k` replaced by `shown` in the signature script built by hand
/// (a push of whatever length, where the entry's type says another), beside an object of the state `h` at input 0
/// that it names. The transaction and its entries.
fn hand(w: &W, name: &str, entry: &str, mut vals: Vec<ArtifactValue>, k: usize, shown: &[u8], h: &[u8; 32], value: u64) -> (kaspa_consensus_core::tx::Transaction, Vec<UtxoEntry>) {
    let base = kpf_protocol::thin_artifacts::base(name).unwrap_or_else(|| panic!("{name}"));
    let (cname, c) = base.contracts.iter().next().expect("one contract");
    let e = &c.entries[entry];
    let mark_len = match &e.params[k].ty {
        TypeArtifact::FixedBytes { len } => *len,
        _ => 0,
    };
    vals[k] = ArtifactValue::Bytes(if mark_len > 0 { vec![0xcd; mark_len] } else { shown.to_vec() });
    let mut sig = silverscript_abi::encode_contract_entry_sig_script(base, cname, entry, &vals).unwrap_or_else(|x| panic!("{name}.{entry}: {x:?}"));
    if mark_len > 0 {
        // The push of the marker, replaced by a push of what is shown.
        let mark = [kpf_protocol::tx::push_data(&vec![0xcd; mark_len])].concat();
        let at = sig.windows(mark.len()).position(|x| x == mark.as_slice()).expect("the marker");
        sig.splice(at..at + mark.len(), kpf_protocol::tx::push_data(shown));
    }
    let code = code_of(name).expect("its code").to_vec();
    sig.extend(kpf_protocol::tx::push_data(&code));
    let lid = Hash::from_bytes(w.lib);
    let obj = kpf_protocol::thin_artifacts::kit().object(&w.lib, h);
    let ins = vec![
        kaspa_consensus_core::tx::TransactionInput::new_with_compute_budget(op(1), kpf_protocol::tx::push_data(&obj), 0, 2_000),
        kaspa_consensus_core::tx::TransactionInput::new_with_compute_budget(op(2), sig, 0, 2_000),
    ];
    let entries = vec![
        UtxoEntry::new(value, kaspa_txscript::pay_to_script_hash_script(&obj), 6_000, false, Some(w.rid)),
        UtxoEntry::new(10 * KAS as u64, kaspa_txscript::pay_to_script_hash_script(&code), 6_000, false, Some(lid)),
    ];
    let outs = vec![
        TransactionOutput { value, script_public_key: hash_spk(&w.lib, h), covenant: Some(CovenantBinding { authorizing_input: 0, covenant_id: w.rid }) },
        TransactionOutput { value: 10 * KAS as u64 + 200_000, script_public_key: kaspa_txscript::pay_to_script_hash_script(&code), covenant: Some(CovenantBinding { authorizing_input: 1, covenant_id: lid }) },
    ];
    let tx = kaspa_consensus_core::tx::Transaction::new(1, ins, outs, 0, Default::default(), 0, vec![]);
    (tx, entries)
}

/// Whether input 1 of `hand`'s transaction fails.
fn hand_fails(w: &W, name: &str, entry: &str, vals: Vec<ArtifactValue>, k: usize, shown: &[u8], h: &[u8; 32], value: u64) -> bool {
    let (tx, entries) = hand(w, name, entry, vals, k, shown, h, value);
    kpf_protocol::verify::run_inputs(&tx, &entries, kpf_protocol::verify::Meter::Free)[1].is_err()
}

/// The scripts that take a moving part of any length (`byte[] moving`), and the lengths their bodies hold it to (the
/// paper's 1.3). A script that comes to take one is listed here before this test passes.
// (The price answer of a token position takes a moving part of 183 or 249 bytes: docs/DESIGN-TOKEN-LIVE.md, "As built,
// T1", 7; so do the row, price and companion scripts of options since O3a, docs/DESIGN-OPTIONS.md, decision 84. Of
// the four forms here, 183.)
// (The hand-over and the taking of an offer take both forms too, 183 and 249: docs/DESIGN-H3-H4.md, 2.)
const LISTED: [(&str, &[usize]); 10] = [("KpfBiHandOver", &[183]), ("KpfOfferTakeBilateral", &[183]), ("KpfStmtState", &[138, 171]), ("KpfStmtAnswerPrice", &[138, 171, 180]), ("KpfStmtAnswerWithdraw", &[138]), ("KpfStmtAnswerClose", &[138]), ("KpfBiAnswerPriceToken", &[183]), ("KpfBiAnswerRowOption", &[183]), ("KpfBiAnswerPriceOption", &[183]), ("KpfBiRiskOption", &[183])];

/// Every script of the library and the five (S6; review T28-1), and of a library written before 8 December 2026: no parameter of any entry is of 183 bytes but the
/// five's moving parts. Every parameter that holds a moving part (of 138, 171, 180 or 183 bytes by its type, or
/// `byte[] moving` of the four scripts of `LISTED`) is shown a real object of each of the four forms, with real
/// arguments (the slot's length, the object's fixed part, a real moving part at every other parameter of a form's
/// length), beside that object: each length it does not take fails at its check, in the engine's own log (the
/// compiler's size check of a typed parameter, measuring the moving part against the type's length; the length
/// list of the body), and each length it takes goes the same way to that check and past it. Every other parameter
/// of any length, shown the 183 bytes of a bilateral position, fails, as before. The five, shown a position, refuse it
/// at the same check. `aobj` and the position refuse 183.
#[test]
fn two_forms_apart() {
    let w = world();
    let bil = position(&w);
    let mv183 = bil.s.moving();
    let forms = forms(&w);
    let mut taken = BTreeSet::new();
    let mut listed = BTreeSet::new();
    let (mut runs, mut checked) = (0, 0);
    // (Every script of a library of the live forms, and the 65 no live library holds.)
    for name in tb::bilateral_lib_names().into_iter().chain(kpf_protocol::fixtures::left_names()) {
        // (A part of a source of several scripts takes what its source does: docs/DESIGN-SPLIT.md.)
        let src = kpf_protocol::split::whole_of(name);
        let base = kpf_protocol::thin_artifacts::base(name).unwrap_or_else(|| panic!("{name}"));
        let c = base.contracts.values().next().expect("one contract");
        for (entry, e) in &c.entries {
            for (k, p) in e.params.iter().enumerate() {
                let len = match &p.ty {
                    TypeArtifact::FixedBytes { len } => Some(*len),
                    TypeArtifact::Bytes => None,
                    _ => continue,
                };
                if len == Some(183) {
                    // (A merge shows two positions: `moving1` and `moving2`: docs/DESIGN-STEP2-LEGS.md 3.2; the sort's out
                    // two, `mp` and `mq`: docs/DESIGN-SORT-LIVE.md, "As built, S1".)
                    assert!((BILATERAL.contains(&name) || kpf_protocol::split::is_source(src) || kpf_protocol::token_artifacts::TOKEN.contains(&name) || kpf_protocol::token_artifacts::TOKEN_WITHDRAW.contains(&name) || kpf_protocol::option_artifacts::OPTION.contains(&name) || kpf_protocol::option_artifacts::OPTION_LEGS.contains(&name) || kpf_protocol::silence_artifacts::SILENCE.contains(&name)) && (p.name == "moving" || (["KpfBiMerge", "KpfBiMergeHoldingFee", "KpfBiMergeOption"].contains(&src) && ["moving1", "moving2"].contains(&p.name.as_str())) || (name == "KpfBiOut" && ["mp", "mq"].contains(&p.name.as_str()))), "{name}.{entry}: a parameter `{}` of 183 bytes", p.name);
                    taken.insert(format!("{src}.{entry}"));
                }
                // The lengths of the four forms the parameter takes.
                let takes: Vec<usize> = match len {
                    Some(l) if [138, 171, 180, 183].contains(&l) => vec![l],
                    Some(_) => continue,
                    None if p.name == "moving" => {
                        let (_, l) = LISTED.iter().find(|(n, _)| *n == src).unwrap_or_else(|| panic!("{name}.{entry} takes a moving part of any length, and LISTED does not say which"));
                        listed.insert(src);
                        l.to_vec()
                    }
                    None => {
                        // (Of any length and no moving part: a statement's bytes, legs, a path. Shown the 183 bytes,
                        // it fails, as before.)
                        assert!(hand_fails(&w, name, entry, real(e, k, &forms[3], &forms), k, &mv183, &bil.s.hash(), bil.value), "{name}.{entry} took a bilateral position as `{}`", p.name);
                        runs += 1;
                        continue;
                    }
                };
                let what = |f: &Form| format!("{name}.{entry}, `{}` shown {} bytes", p.name, f.moving.len());
                let traces: Vec<(Ops, bool)> = forms
                    .iter()
                    .map(|f| {
                        let (tx, entries) = hand(&w, name, entry, real(e, k, f, &forms), k, &f.moving, &f.hash, 40 * KAS as u64);
                        traced(&tx, &entries, 1)
                    })
                    .collect();
                let good: Vec<usize> = (0..forms.len()).filter(|i| takes.contains(&forms[*i].moving.len())).collect();
                assert!(!good.is_empty());
                for bad in (0..forms.len()).filter(|i| !good.contains(i)) {
                    for g in &good {
                        let f = at_its_check(&what(&forms[bad]), &traces[bad], forms[bad].moving.len(), &traces[*g], forms[*g].moving.len());
                        if let Some(l) = len {
                            assert_eq!(traces[bad].0[f].1, [num_hex(forms[bad].moving.len() as i64), num_hex(l as i64)], "{}: not the size check of its type", what(&forms[bad]));
                        }
                    }
                    runs += (bad == 3) as usize;
                }
                checked += 1;
            }
        }
    }
    // (Step 2's five take a bilateral position by type as well: docs/DESIGN-BILATERAL-STEP2.md 2.2 and 3.)
    // (Several legs' two as well: docs/DESIGN-STEP2-LEGS.md 3.2 and 3.3; and the offered side's taking:
    // docs/DESIGN-STEP3-OFFERED.md 2.3, which `LISTED` has since it takes both forms, as the hand-over; and the price's twin of a holding fee: docs/DESIGN-SWITCHES.md, B.9; and three of
    // token collateral: docs/DESIGN-TOKEN-LIVE.md, "As built, T1"; and the two of a withdrawal of one, "As built, T3"; and
    // six of options: docs/DESIGN-OPTIONS.md, "As built, O1"; and four of O2 with the drop, "As built, O2"; and the
    // statement of no price: docs/DESIGN-SILENCE.md, "As built".)
    assert_eq!(taken, ["KpfBiDeposit.deposit", "KpfBiCloseBoth.close", "KpfBiState.state", "KpfBiAnswerWithdraw.answer", "KpfBiAnswerClose.answer", "KpfBiAnswerPrice.answer", "KpfBiMerge.merge", "KpfBiNet.net", "KpfBiAnswerPriceHoldingFee.answer", "KpfBiMergeHoldingFee.merge", "KpfBiNetHoldingFee.net", "KpfBiOut.out", "KpfBiDepositToken.deposit", "KpfBiStateToken.state", "KpfBiAnswerCloseToken.answer", "KpfBiStateTokenWithdraw.state", "KpfBiAnswerWithdrawToken.answer", "KpfBiStateOption.state", "KpfBiAnswerCloseOption.answer", "KpfBiAnswerWithdrawOption.answer", "KpfBiMergeOption.merge", "KpfBiMergeOption.drop", "KpfBiRiskOptionLegs.risk", "KpfBiAnswerCloseOptionLegs.answer", "KpfBiAnswerWithdrawOptionLegs.answer", "KpfBiStateNoPrice.state"].iter().map(|s| s.to_string()).collect::<BTreeSet<_>>());
    assert_eq!(listed, LISTED.iter().map(|(n, _)| *n).collect::<BTreeSet<_>>(), "a script of LISTED takes no moving part of any length any more");
    println!("{checked} parameters that hold a moving part refused every other form at their checks and took their own past them; {runs} parameters of the library refused 183 bytes");
    assert!(runs >= 30, "only {runs} parameters were shown 183 bytes");
    assert!(checked >= 60, "only {checked} parameters hold a moving part");

    // `aobj` and the position refuse 183.
    let a = &bil.s;
    let as_position = [vec![20u8], a.terms(), vec![1], kpf_protocol::thin::leg_bytes(&a.legs[0]), a.moving()].concat();
    assert!(kpf_protocol::posobj::PosObj::decode(&as_position).is_err(), "aobj read a bilateral position");
    let fixed = [a.terms(), kpf_protocol::thin::leg_bytes(&a.legs[0]), kpf_protocol::thin::leg_bytes(&XLeg::none())].concat();
    assert_eq!(fixed.len(), 312);
    assert!(kpf_protocol::thin::ThinPosition::from_parts(&fixed, &a.moving()).is_err(), "a position of 183 bytes");

    // The five, shown a position (138) or a reserve-backed position (171) at their objects' places.
    let (t, l, s) = pair(&w);
    let pos = kpf_protocol::thin::Template { t: t.t, market: t.market, committee: t.committee, scale: t.scale, price_max: t.price_max, exit: 600, dispute_daa: 600, bond_bps: 1_000 }.position(xk(&w.a), xk(&w.b), SC, P10, 20 * KAS, 20 * KAS);
    let backed = kpf_protocol::thin::Position { t: t.t, legs: vec![t.leg(SC, P10)], a_key: xk(&w.a), b_key: xk(&w.b), a_margin: 20 * KAS, b_margin: 0, cooldown: 0, dispute_period: 600, bond_bps: 1_000, a_counter_margin: 1, b_counter_margin: 0, reserve: Some([0x5d; 32]) };
    let as_form = Form { fixed: pos.fixed_hash(), terms: pos.fixed()[..90].to_vec(), root: [0; 32], moving: pos.moving(), hash: pos.hash() };
    for (h, fixed, moving) in [(pos.hash(), pos.fixed_hash(), pos.moving()), (backed.hash(), backed.fixed_hash(), backed.moving())] {
        for (name, entry) in [("KpfBiDeposit", "deposit"), ("KpfBiCloseBoth", "close")] {
            let base = kpf_protocol::thin_artifacts::base(name).expect("a script");
            let e = &base.contracts.values().next().expect("one").entries[entry];
            let mut vals = zeros(e);
            vals[3] = ArtifactValue::Bytes(fixed.to_vec());
            assert!(hand_fails(&w, name, entry, vals, 4, &moving, &h, 40 * KAS as u64), "{name} took a moving part of {} bytes", moving.len());
            // (Review T28-1: with real arguments, at its size check, and the bilateral position taken past it.)
            if moving.len() == 138 {
                let run = |f: &Form| {
                    let (tx, entries) = hand(&w, name, entry, real(e, 4, f, &forms), 4, &f.moving, &f.hash, 40 * KAS as u64);
                    traced(&tx, &entries, 1)
                };
                let at = at_its_check(&format!("{name} shown a position"), &run(&as_form), 138, &run(&forms[3]), 183);
                assert_eq!(run(&as_form).0[at].1, [num_hex(138), num_hex(183)], "{name} shown a position: not the size check of its type");
            }
        }
        let swap = |b: &OBuilt, at: usize| {
            let mut b = b.clone();
            b.entries[at] = UtxoEntry::new(b.entries[at].amount, hash_spk(&w.lib, &h), 6_000, false, Some(w.rid));
            if let OPlan::Contract { redeem, .. } = &mut b.plans[at] {
                *redeem = kpf_protocol::thin_artifacts::kit().object(&w.lib, &h);
            }
            b
        };
        let (mb, _) = matched(&w, &t, &l, &s, l.s.left, P10);
        refused_at("KpfOrderMatch with a position or a reserve-backed account for the long order", &swap(&mb, 0), &w.keys, 2);
        let ob = tb::bilateral_cancel(&w.lib, &l, &w.script("KpfOrderCancel"), w.payer(&w.f, &coin(&w, &w.f, 8))).expect("an off");
        refused_at("KpfOrderCancel over a position or a reserve-backed position", &swap(&ob, 0), &w.keys, 1);
        let anchor: Anchor = OLive { s: (), value: KAS as u64, id: Some(w.rid), op: op(304), daa: 6_000 };
        let pb = tb::bilateral_place(&w.lib, &anchor, &w.script("KpfOrderPlace"), &l.s, w.payer(&w.a, &coin(&w, &w.a, 9))).expect("a placement");
        refused_at("KpfOrderPlace through a position or a reserve-backed position", &swap(&pb, 0), &w.keys, 1);
    }
}

// ----------------------------------------------------------------------------------------------- an order

/// The order with its field `k` (0 the way, then left, limit, margin, tip, ask, keep, least, end) set to `v`.
fn set_field(o: &BilateralOrder, k: usize, v: i64) -> BilateralOrder {
    let mut x = *o;
    *[&mut x.direction, &mut x.left, &mut x.price, &mut x.margin, &mut x.tip, &mut x.counter_margin, &mut x.margin_cap, &mut x.min_fill, &mut x.expiry, &mut x.fee].into_iter().nth(k).expect("a field") = v;
    x
}

#[test]
fn bilateral_place() {
    let w = world();
    let t = tpl();
    let o = BilateralOrder { counter_margin: 700, margin_cap: 900, min_fill: SC, expiry: 1_000_000, ..order(&t, xk(&w.a), LONG, 10, P10, 20 * KAS, KAS / 10) };
    let anchor: Anchor = OLive { s: (), value: KAS as u64, id: Some(w.rid), op: op(401), daa: 6_000 };
    let b = tb::bilateral_place(&w.lib, &anchor, &w.script("KpfOrderPlace"), &o, w.payer(&w.a, &coin(&w, &w.a, 11))).expect("a placement");
    let sg = ok("a placement", &b, &w.keys);
    not_of_the_whole("KpfOrderPlace, the owner's signature", &sg, 1, &w.a);
    assert_eq!(sg.tx.outputs[0].value as i64, o.margin + o.tip);
    assert_eq!(sg.tx.outputs[0].script_public_key, hash_spk(&w.lib, &o.hash()));
    assert_eq!(sg.tx.outputs[2].value, anchor.value);
    // A field at its edge is taken; a field out of its range is refused. The order is written as the fields say,
    // so that the range alone refuses. (One book a market: the order's reserve at 5, nothing; its ten numbers from 6, the
    // fee the last, 50,000 in size at the most; a direction of 21 or 32 taken.)
    let at = |k: usize, v: i64| set_spk(&with_arg(&b, 1, 6 + k, iv(v)), 0, hash_spk(&w.lib, &set_field(&o, k, v).hash()));
    let edges = [(0, 2), (0, 21), (0, 32), (9, 0), (9, 50_000), (9, -50_000), (1, 2_000_000_000), (1, 1), (2, 1), (3, 1), (4, 0), (5, 0), (5, 10_000), (6, 0), (6, 10_000), (7, 0), (7, 2_000_000_000), (8, 0), (8, 499_999_999_999)];
    for (k, v) in edges {
        ok(&format!("field {k} at {v}"), &at(k, v), &w.keys);
    }
    let out = [(0, 0), (0, 3), (1, 0), (1, 2_000_000_001), (2, 0), (3, 0), (3, MARGIN_MAX + 1), (4, -1), (4, MARGIN_MAX + 1), (5, -1), (5, 10_001), (6, -1), (6, 10_001), (7, -1), (7, 2_000_000_001), (8, -1), (8, 500_000_000_000), (0, 42), (9, 50_001), (9, -50_001)];
    for (k, v) in out {
        refused_at(&format!("field {k} at {v}"), &at(k, v), &w.keys, 1);
    }
    // Unsigned: another key's signature for the owner. Another key: the owner said another, the owner's signature.
    refused_at("a signature of another key", &with_arg(&b, 1, 17, Arg::Sig(xk(&w.c))), &w.keys, 1);
    // The seed, the twelfth number: the one the state is written with (docs/DESIGN-LAYOUT-W3.md, "As built, build BIRTH").
    refused_at("another seed than the state's", &with_arg(&b, 1, 16, bv(b"another ")), &w.keys, 1);
    let other = BilateralOrder { owner: xk(&w.c), ..o };
    refused_at("in another key's name", &set_spk(&with_arg(&b, 1, 4, bv(&other.owner)), 0, hash_spk(&w.lib, &other.hash())), &w.keys, 1);
    refused_at("not of the whole", &with_arg(&b, 1, 17, bv(&[vec![0x11; 64], vec![0x02]].concat())), &w.keys, 1);
    // The coins: a sompi short of margin and tip; below a note's least.
    refused_at("a sompi short", &set_value(&b, 0, (o.margin + o.tip - 1) as u64), &w.keys, 1);
    let small = BilateralOrder { margin: KAS / 10, tip: 0, ..o };
    let bs = tb::bilateral_place(&w.lib, &anchor, &w.script("KpfOrderPlace"), &small, w.payer(&w.a, &coin(&w, &w.a, 11))).expect("a small placement");
    assert_eq!(bs.tx.outputs[0].value as i64, NOTE_MIN, "a note's least, where margin and tip are less");
    ok("a small order at a note's least", &bs, &w.keys);
    refused_at("below a note's least", &set_value(&bs, 0, (NOTE_MIN - 1) as u64), &w.keys, 1);
    // The anchor: written again holding no less, at its place; no third output under the id.
    refused_at("the anchor a sompi short", &set_value(&b, 2, anchor.value - 1), &w.keys, 1);
    refused_at("the anchor not written again", &set_spk(&b, 2, hash_spk(&w.lib, &o.hash())), &w.keys, 1);
    refused_at("a third output under the id", &push_out(&b, KAS as u64, hash_spk(&w.lib, &o.hash()), Some((0, w.rid))), &w.keys, 1);
    // An object named at a place nobody reads.
    refused_at("places that differ", &with_arg(&b, 1, 0, who(0, 0, 1)), &w.keys, 1);
}

#[test]
fn bilateral_cancel() {
    let w = world();
    let (_, l, _) = pair(&w);
    let b = tb::bilateral_cancel(&w.lib, &l, &w.script("KpfOrderCancel"), w.payer(&w.f, &coin(&w, &w.f, 12))).expect("an off");
    let sg = ok("taken off", &b, &w.keys);
    assert_eq!((sg.tx.outputs[0].value, &sg.tx.outputs[0].script_public_key), (l.value, &p2pk_spk(&xk(&w.a))), "all to the owner at the order's index");
    not_of_the_whole("KpfOrderCancel.cancel, the owner's signature", &sg, 1, &w.a);
    refused_at("signed by another key", &with_arg(&b, 1, 18, Arg::Sig(xk(&w.c))), &w.keys, 1);
    refused_at("another seed than the order's", &with_arg(&b, 1, 17, bv(b"another ")), &w.keys, 1);
    refused_at("a sompi less", &set_value(&b, 0, l.value - 1), &w.keys, 1);
    refused_at("paid at another place", &push_out(&set_spk(&b, 0, p2pk_spk(&xk(&w.f))), l.value, p2pk_spk(&xk(&w.a)), None), &w.keys, 1);
    refused_at("an output under the id", &push_out(&b, KAS as u64, hash_spk(&w.lib, &l.s.hash()), Some((0, w.rid))), &w.keys, 1);
    let second = live(&w, BilateralOrder { left: 3 * SC, ..l.s }, l.value as i64, 103);
    refused_at("a second input under the id", &push_in(&w, &b, &second.s.hash(), w.rid, second.value, 103, 1, 0), &w.keys, 1);
}

#[test]
fn bilateral_refund() {
    let w = world();
    let t = tpl();
    let o = BilateralOrder { min_fill: 3 * SC, expiry: 7_000, ..order(&t, xk(&w.a), LONG, 10, P10, 20 * KAS, KAS) };
    let l = live(&w, o, o.margin + o.tip, 110);
    let late = vec![KeyUtxo { daa: 7_000, ..fund(xk(&w.c), 13) }];
    let (b, to_owner, k) = tb::bilateral_refund(&w.lib, &l, &w.script("KpfOrderCancel"), w.payer(&w.c, &late)).expect("an end");
    assert_eq!(k, share(o.tip, 3 * SC, o.left), "one min fill's share of the tip");
    assert_eq!(to_owner, l.value as i64 - k);
    let sg = ok("ended after its end", &b, &w.keys);
    assert_eq!(sg.tx.outputs[0].value as i64, to_owner);
    let change = sg.tx.outputs[2].value as i64;
    assert_eq!(change, late[0].amount as i64 + k - 200_000 - sg.fee as i64, "the ender keeps k, less the copy's fee and the network's");
    // An input a block before the end; the owner a sompi short of the rest.
    let mut early = b.clone();
    early.entries[2] = UtxoEntry::new(early.entries[2].amount, early.entries[2].script_public_key.clone(), 6_999, false, None);
    refused_at("an input that landed a block before the end", &early, &w.keys, 1);
    assert!(tb::bilateral_refund(&w.lib, &l, &w.script("KpfOrderCancel"), w.payer(&w.c, &[KeyUtxo { daa: 6_999, ..fund(xk(&w.c), 13) }])).is_err(), "the builder finds no input at or after the end");
    refused_at("the owner a sompi short", &set_value(&b, 0, (to_owner - 1) as u64), &w.keys, 1);
    refused_at("the owner paid elsewhere", &set_spk(&b, 0, p2pk_spk(&xk(&w.c))), &w.keys, 1);
    // A min fill of more than is left is all that is left, and the tip is then all the sender's, but a note's least.
    let tiny = BilateralOrder { margin: KAS / 10, tip: KAS * 15 / 100, min_fill: 20 * SC, expiry: 7_000, ..o };
    let lt = live(&w, tiny, KAS / 4, 111);
    let (bt, to_owner, k) = tb::bilateral_refund(&w.lib, &lt, &w.script("KpfOrderCancel"), w.payer(&w.c, &late)).expect("an end of a small order");
    assert_eq!((to_owner, k), (NOTE_MIN, KAS / 4 - NOTE_MIN), "the sender's part is capped so that a note's least goes back");
    ok("a capped end", &bt, &w.keys);
    refused_at("k a sompi above its cap", &set_value(&bt, 0, (NOTE_MIN - 1) as u64), &w.keys, 1);
    // An order of no end, once its input is 90 days old.
    let gtc = live(&w, BilateralOrder { expiry: 0, ..o }, o.margin + o.tip, 112);
    let (bg, to_owner, _) = tb::bilateral_refund(&w.lib, &gtc, &w.script("KpfOrderCancel"), w.payer(&w.c, &coin(&w, &w.c, 14))).expect("an end of a GTC order");
    let sg = ok("an order of no end after 90 days", &bg, &w.keys);
    assert_eq!(sg.tx.outputs[0].value as i64, to_owner);
    refused_at("ageb a DAA short", &with_arg(&bg, 1, 1, bv(&sm8(IDLE_DAA - 1))), &w.keys, 1);
    let mut young = bg.clone();
    young.tx.inputs[0].sequence = (IDLE_DAA - 1) as u64;
    assert!(run(&young, &w.keys).is_err(), "the order's input is held to the age the script is told");
    // A forged order: a tip below nothing, a value below a note's least.
    let neg = BilateralOrder { tip: -1, ..o };
    let ln = live(&w, neg, o.margin, 113);
    let bn = set_spk(&with_arg(&b, 1, 10, iv(-1)), 0, p2pk_spk(&xk(&w.a)));
    let mut bn = bn;
    bn.entries[0] = UtxoEntry::new(ln.value, hash_spk(&w.lib, &neg.hash()), 6_000, false, Some(w.rid));
    if let OPlan::Contract { redeem, .. } = &mut bn.plans[0] {
        *redeem = kpf_protocol::thin_artifacts::kit().object(&w.lib, &neg.hash());
    }
    refused_at("a tip below nothing", &bn, &w.keys, 1);
    assert!(neg.ended(ln.value as i64, 7_000, 0).is_err());
}

/// An order past its end that nobody ended is matched (soft, as KOB's); the tool's guard is its own (`order match`
/// without `--past-expiry`, in the command line's tests).
#[test]
fn bilateral_refund_soft() {
    let w = world();
    let (t, l, s) = pair(&w);
    let l = OLive { s: BilateralOrder { expiry: 6_100, ..l.s }, ..l };
    let (b, _) = matched(&w, &t, &l, &s, l.s.left, P10);
    ok("a match of an order past its end", &b, &w.keys);
    assert!(past_expiry(&l.s, 6_100) && !past_expiry(&l.s, 6_099) && !past_expiry(&s.s, i64::MAX - 1), "the tool's reading of an end");
}

// ----------------------------------------------------------------------------------------------- the match

#[test]
fn bilateral_match_whole() {
    let w = world();
    let (t, l, s) = pair(&w);
    let (b, m) = matched(&w, &t, &l, &s, l.s.left, P10);
    let a = &m.position;
    let wth = worth(l.s.left, P10, SC);
    assert_eq!(wth, 100 * KAS);
    assert_eq!((a.a_key, a.b_key, a.a_margin, a.b_margin), (xk(&w.a), xk(&w.b), 20 * KAS, 20 * KAS));
    assert_eq!((a.a_counter_margin, a.b_counter_margin), (5 * KAS, 5 * KAS), "an ask of 0 is the maintenance, 5 %");
    assert_eq!(a.birth, [kpf_protocol::bilateral::side_birth(&l.s.seed, l.daa as i64), kpf_protocol::bilateral::side_birth(&s.s.seed, s.daa as i64)], "each side's birth of its order's seed and landing");
    // (Each side's time the later landing of the two orders, made even: docs/DESIGN-EXIT-ONE.md, 2.2 (E).)
    assert_eq!((a.count, a.cooldown, a.a_cooldown, a.b_cooldown), (1, 0, 6_000, 6_000));
    assert_eq!(a.legs, vec![t.leg(10 * SC, P10)]);
    assert_eq!((m.long, m.short), (BilateralRest::Back(5 * KAS), BilateralRest::Back(5 * KAS)));
    assert_eq!(m.tips, 2 * KAS / 10);
    let sg = ok("a whole match", &b, &w.keys);
    // Each owner's surplus at its order's index, the copy at its own, the position after.
    assert_eq!((sg.tx.outputs[0].value, &sg.tx.outputs[0].script_public_key), (5 * KAS as u64, &p2pk_spk(&xk(&w.a))));
    assert_eq!((sg.tx.outputs[1].value, &sg.tx.outputs[1].script_public_key), (5 * KAS as u64, &p2pk_spk(&xk(&w.b))));
    assert_eq!((sg.tx.outputs[3].value as i64, &sg.tx.outputs[3].script_public_key), (a.pot(), &hash_spk(&w.lib, &a.hash())));
    // The tips are the sender's: its change is its coin and the tips, less the copy's fee and the network's.
    let ch = sg.tx.outputs.len() - 1;
    assert_eq!(sg.tx.outputs[ch].value as i64, 1_000 * KAS + m.tips - 200_000 - sg.fee as i64);
    refused_at("the position a sompi short", &set_value(&b, 3, (a.pot() - 1) as u64), &w.keys, 2);
    // Any byte of its moving part, and of its leg, off.
    let mv = a.moving();
    for i in 0..mv.len() {
        let mut x = mv.clone();
        x[i] ^= 0x01;
        let h = kpf_protocol::committee::blake2b(&[&[0x20][..], &a.fixed_hash(), &x].concat());
        refused_at(&format!("byte {i} of the moving part off"), &set_spk(&b, 3, hash_spk(&w.lib, &h)), &w.keys, 2);
    }
    for leg in [XLeg { entry: P10 + 1, ..a.legs[0] }, XLeg { size: a.legs[0].size - 1, ..a.legs[0] }, XLeg { dir: SHORT, ..a.legs[0] }] {
        let x = Bilateral { legs: vec![leg], ..a.clone() };
        refused_at("the leg off", &set_spk(&b, 3, hash_spk(&w.lib, &x.hash())), &w.keys, 2);
    }
}

#[test]
fn bilateral_match_parts() {
    let w = world();
    let t = tpl();
    // A long of 10 units, an odd margin and tip; three shorts of 3, 3 and 4. Each part is matched from what the
    // part before left on the chain.
    let lo = BilateralOrder { min_fill: SC, ..order(&t, xk(&w.a), LONG, 10, P10, 20 * KAS + 7, KAS / 10 + 3) };
    let mut long = live(&w, lo, lo.margin + lo.tip + 3 * KAS, 120);
    let (mut sum_m, mut sum_t) = (0, 0);
    for (i, units) in [3, 3, 4].into_iter().enumerate() {
        let so = order(&t, xk(&w.b), SHORT, units, P10, 10 * KAS, KAS / 10);
        let short = live(&w, so, so.margin + so.tip, 121 + i as u32);
        let (b, m) = matched(&w, &t, &long, &short, units * SC, P10);
        let sg = ok(&format!("part {i}"), &b, &w.keys);
        sum_m += m.position.a_margin;
        sum_t += share(long.s.tip, units * SC, long.s.left);
        match m.long {
            BilateralRest::Order(o, v) => {
                // What rests of the long is the second output of the id: here output 1.
                assert_eq!((sg.tx.outputs[1].value as i64, &sg.tx.outputs[1].script_public_key), (v, &hash_spk(&w.lib, &o.hash())));
                refused_at("a rest a sompi short", &set_value(&b, 1, (v - 1) as u64), &w.keys, 2);
                refused_at("a rest with its ask off", &set_spk(&b, 1, hash_spk(&w.lib, &BilateralOrder { counter_margin: o.counter_margin + 1, ..o }.hash())), &w.keys, 2);
                refused_at("a rest with its tip off", &set_spk(&b, 1, hash_spk(&w.lib, &BilateralOrder { tip: o.tip + 1, ..o }.hash())), &w.keys, 2);
                long = OLive { s: o, value: sg.tx.outputs[1].value, id: Some(w.rid), op: TransactionOutpoint { transaction_id: sg.tx.id(), index: 1 }, daa: 6_100 };
            }
            BilateralRest::Back(v) => {
                assert_eq!(i, 2);
                assert_eq!(v, 3 * KAS, "used up, its owner has what it held beyond its shares");
            }
            BilateralRest::Nothing => panic!("the long held 3 KAS more"),
        }
    }
    assert_eq!((sum_m, sum_t), (lo.margin, lo.tip), "the shares sum to what the order brought, to the sompi");
    // A rest below a note's least: refused by the model and by the script.
    let small = BilateralOrder { min_fill: 0, ..order(&t, xk(&w.a), LONG, 10, P10 / 100, KAS * 19 / 10, 0) };
    let ls = live(&w, small, small.margin, 130);
    let so = order(&t, xk(&w.b), SHORT, 9, P10 / 100, KAS, 0);
    let ss = live(&w, so, so.margin, 131);
    assert!(kpf_protocol::bilateral::bilateral_match(&t, &ls.s, ls.value as i64, &ss.s, ss.value as i64, 9 * SC, P10 / 100).is_err(), "the model refuses a rest below a note's least");
    let r = raw(&t, &ls.s, ls.value as i64, &ss.s, ss.value as i64, 9 * SC, P10 / 100);
    assert!(matches!(r.long, BilateralRest::Order(_, v) if v < NOTE_MIN));
    refused_at("a rest below a note's least", &forced(&w, &t.bytes(), &ls, &ss, 9 * SC, P10 / 100, &r), &w.keys, 2);
}

#[test]
fn bilateral_match_price() {
    let w = world();
    let t = BilateralTerms { price_max: 11 * KAS, ..tpl() };
    let l = live(&w, order(&t, xk(&w.a), LONG, 10, 11 * KAS, 20 * KAS, 0), 20 * KAS, 140);
    let s = live(&w, order(&t, xk(&w.b), SHORT, 10, 9 * KAS, 20 * KAS, 0), 20 * KAS, 141);
    // (Review IR20-1 and IR20-3: the price is the resting order's limit, the long's at one DAA score; both landed at 6,000
    // here. The short landed first: its limit.)
    let (b, _) = matched(&w, &t, &l, &s, 10 * SC, 11 * KAS);
    ok("x at the resting long's limit", &b, &w.keys);
    let s_first = OLive { daa: 5_998, ..s.clone() };
    let (b, _) = matched(&w, &t, &l, &s_first, 10 * SC, 9 * KAS);
    ok("x at the resting short's limit", &b, &w.keys);
    let wide = BilateralTerms { price_max: 12 * KAS, ..t };
    let lw = live(&w, BilateralOrder { tpl: wide.hash(), price: 12 * KAS, ..l.s }, 20 * KAS, 142);
    let sw = live(&w, BilateralOrder { tpl: wide.hash(), ..s.s }, 20 * KAS, 143);
    let (b, _) = matched(&w, &wide, &lw, &sw, 10 * SC, 12 * KAS);
    ok("x at the market's limit, the resting long's", &b, &w.keys);
    let l13 = live(&w, BilateralOrder { price: 13 * KAS, ..lw.s }, 20 * KAS, 142);
    for (tt, ll, x, what) in [(t, &l, 11 * KAS + 1, "a unit above the long's limit"), (t, &l, 9 * KAS - 1, "a unit below the short's limit"), (t, &l, 0, "x = 0"), (wide, &lw, 12 * KAS + 1, "a unit above the market's"), (t, &l, 9 * KAS, "the crossing short's limit where the long rests"), (t, &l, 10 * KAS, "a price between the limits, the sender's pick"), (wide, &l13, 12 * KAS, "the market's limit where the resting long's is above it")] {
        let ss = if ll.s.tpl == wide.hash() { &sw } else { &s };
        assert!(kpf_protocol::bilateral::bilateral_match(&tt, &ll.s, ll.value as i64, &ss.s, ss.value as i64, 10 * SC, x).is_err(), "the model: {what}");
        let r = raw(&tt, &ll.s, ll.value as i64, &ss.s, ss.value as i64, 10 * SC, x);
        refused_at(what, &forced(&w, &tt.bytes(), ll, ss, 10 * SC, x, &r), &w.keys, 2);
    }
}

#[test]
fn bilateral_match_margin() {
    let w = world();
    let t = tpl();
    // The long asks 7 % of 100 KAS: the short brings exactly 7 KAS. The short asks nothing: the maintenance, 5 KAS,
    // and the long brings exactly that.
    let l = live(&w, BilateralOrder { counter_margin: 700, ..order(&t, xk(&w.a), LONG, 10, P10, 5 * KAS, 0) }, 5 * KAS, 150);
    let s = live(&w, BilateralOrder { margin_cap: 700, ..order(&t, xk(&w.b), SHORT, 10, P10, 7 * KAS, 0) }, 7 * KAS, 151);
    let (b, m) = matched(&w, &t, &l, &s, 10 * SC, P10);
    assert_eq!((m.position.a_counter_margin, m.position.b_counter_margin), (7 * KAS, 5 * KAS));
    ok("each side at exactly the other's counter margin", &b, &w.keys);
    for (lm, sm, what) in [(5 * KAS - 1, 7 * KAS, "the long a sompi below the maintenance"), (5 * KAS, 7 * KAS - 1, "the short a sompi below the long's ask")] {
        let l2 = live(&w, BilateralOrder { margin: lm, ..l.s }, lm, 152);
        let s2 = live(&w, BilateralOrder { margin: sm, ..s.s }, sm, 153);
        assert!(kpf_protocol::bilateral::bilateral_match(&t, &l2.s, l2.value as i64, &s2.s, s2.value as i64, 10 * SC, P10).is_err(), "the model: {what}");
        let r = raw(&t, &l2.s, l2.value as i64, &s2.s, s2.value as i64, 10 * SC, P10);
        refused_at(what, &forced(&w, &t.bytes(), &l2, &s2, 10 * SC, P10, &r), &w.keys, 2);
    }
}

/// Review S4: an order says the most counter margin its owner accepts to be held to.
#[test]
fn bilateral_match_keep() {
    let w = world();
    let t = tpl();
    let l = live(&w, BilateralOrder { margin_cap: 600, ..order(&t, xk(&w.a), LONG, 10, P10, 20 * KAS, 0) }, 20 * KAS, 155);
    for (ask, keep, takes) in [(600, 600, true), (700, 600, false), (600, 0, false), (0, 0, true), (500, 0, true), (10_000, 10_000, true)] {
        let l = live(&w, BilateralOrder { margin_cap: keep, margin: 100 * KAS, ..l.s }, 100 * KAS, 155);
        let s = live(&w, BilateralOrder { counter_margin: ask, ..order(&t, xk(&w.b), SHORT, 10, P10, 100 * KAS, 0) }, 100 * KAS, 156);
        let model = kpf_protocol::bilateral::bilateral_match(&t, &l.s, l.value as i64, &s.s, s.value as i64, 10 * SC, P10);
        assert_eq!(model.is_ok(), takes, "the model: the short asks {ask}, the long keeps {keep}");
        let r = raw(&t, &l.s, l.value as i64, &s.s, s.value as i64, 10 * SC, P10);
        let b = forced(&w, &t.bytes(), &l, &s, 10 * SC, P10, &r);
        if takes {
            ok(&format!("asks {ask}, keeps {keep}"), &b, &w.keys);
        } else {
            refused_at(&format!("asks {ask}, keeps {keep}"), &b, &w.keys, 2);
        }
    }
    // Review T28-4: the mirror, the long asks and the short keeps.
    for (ask, keep, takes) in [(600, 600, true), (700, 600, false), (600, 0, false), (0, 0, true), (500, 0, true), (10_000, 10_000, true), (10_000, 9_999, false)] {
        let l = live(&w, BilateralOrder { counter_margin: ask, ..order(&t, xk(&w.a), LONG, 10, P10, 100 * KAS, 0) }, 100 * KAS, 157);
        let s = live(&w, BilateralOrder { margin_cap: keep, ..order(&t, xk(&w.b), SHORT, 10, P10, 100 * KAS, 0) }, 100 * KAS, 158);
        let model = kpf_protocol::bilateral::bilateral_match(&t, &l.s, l.value as i64, &s.s, s.value as i64, 10 * SC, P10);
        assert_eq!(model.is_ok(), takes, "the model: the long asks {ask}, the short keeps {keep}");
        let r = raw(&t, &l.s, l.value as i64, &s.s, s.value as i64, 10 * SC, P10);
        let b = forced(&w, &t.bytes(), &l, &s, 10 * SC, P10, &r);
        if takes {
            ok(&format!("the long asks {ask}, the short keeps {keep}"), &b, &w.keys);
        } else {
            refused_at(&format!("the long asks {ask}, the short keeps {keep}"), &b, &w.keys, 2);
        }
    }
}

#[test]
fn bilateral_match_units() {
    let w = world();
    let t = tpl();
    let l = live(&w, BilateralOrder { min_fill: 3 * SC, ..order(&t, xk(&w.a), LONG, 10, P10, 20 * KAS, 0) }, 20 * KAS, 160);
    let s = live(&w, order(&t, xk(&w.b), SHORT, 10, P10, 20 * KAS, 0), 20 * KAS, 161);
    let (b, _) = matched(&w, &t, &l, &s, 3 * SC, P10);
    ok("a min fill", &b, &w.keys);
    let l2 = live(&w, BilateralOrder { left: 2 * SC, margin: 4 * KAS, ..l.s }, 4 * KAS, 162);
    let (b, _) = matched(&w, &t, &l2, &s, 2 * SC, P10);
    ok("all that is left, below the least", &b, &w.keys);
    for (ll, n, what) in [(&l, 3 * SC - 1, "below a min fill and not all"), (&l, 10 * SC + 1, "above what is left")] {
        assert!(kpf_protocol::bilateral::bilateral_match(&t, &ll.s, ll.value as i64, &s.s, s.value as i64, n, P10).is_err(), "the model: {what}");
    }
    let r = raw(&t, &l.s, l.value as i64, &s.s, s.value as i64, 3 * SC - 1, P10);
    refused_at("below a min fill and not all", &forced(&w, &t.bytes(), &l, &s, 3 * SC - 1, P10, &r), &w.keys, 2);
    // Above what is left: the shares are written as they would be; the script asks n within both.
    let big = live(&w, BilateralOrder { left: 11 * SC, min_fill: 0, ..l.s }, 20 * KAS, 163);
    let r = raw(&t, &big.s, big.value as i64, &s.s, s.value as i64, 11 * SC, P10);
    let r = BilateralMatched { short: BilateralRest::Nothing, ..r };
    refused_at("above what the short has left", &forced(&w, &t.bytes(), &big, &s, 11 * SC, P10, &r), &w.keys, 2);
    // Review T28-3: the same with the short holding 10 KAS more than its margin, so that it pays the 22 KAS that 11
    // units take of its 20 (and 8 KAS go back to its owner): every other row holds, and `n <= sl` is what refuses.
    // The same short with 11 units left and that margin, the position and what goes back the same, is taken. The long
    // the same way.
    for long_over in [false, true] {
        let (lo, so) = if long_over {
            (live(&w, order(&t, xk(&w.a), LONG, 10, P10, 20 * KAS, 0), 30 * KAS, 167), live(&w, order(&t, xk(&w.b), SHORT, 11, P10, 20 * KAS, 0), 20 * KAS, 168))
        } else {
            (big.clone(), live(&w, s.s, 30 * KAS, 166))
        };
        let what = if long_over { "11 units of a long of 10, paid for by its surplus" } else { "11 units of a short of 10, paid for by its surplus" };
        assert!(kpf_protocol::bilateral::bilateral_match(&t, &lo.s, lo.value as i64, &so.s, so.value as i64, 11 * SC, P10).is_err(), "the model: {what}");
        let r = raw(&t, &lo.s, lo.value as i64, &so.s, so.value as i64, 11 * SC, P10);
        let over = if long_over { (&r.position.a_margin, &r.long) } else { (&r.position.b_margin, &r.short) };
        assert_eq!((*over.0, *over.1), (22 * KAS, BilateralRest::Back(8 * KAS)), "{what}: 22 KAS of margin, 8 KAS back");
        refused_at(what, &forced(&w, &t.bytes(), &lo, &so, 11 * SC, P10, &r), &w.keys, 2);
        let whole = |o: &OLive<BilateralOrder>| live(&w, BilateralOrder { left: 11 * SC, margin: 22 * KAS, ..o.s }, 30 * KAS, 169);
        let (lw, sw) = if long_over { (whole(&lo), so.clone()) } else { (lo.clone(), whole(&so)) };
        let m = kpf_protocol::bilateral::bilateral_match_at(&t, &lw.s, lw.value as i64, &sw.s, sw.value as i64, 11 * SC, P10, [6_000, 6_000]).expect("the model takes 11 units of 11");
        assert_eq!((&m.position, m.long, m.short), (&r.position, r.long, r.short), "the same position, and the same back to each owner");
        ok(&format!("{what}: the same with 11 units left"), &forced(&w, &t.bytes(), &lw, &sw, 11 * SC, P10, &m), &w.keys);
    }
    // A left above 2,000,000,000 (S2: a range a placement asks, asked again).
    let huge = BilateralTerms { scale: 1, ..t };
    let lh = live(&w, BilateralOrder { tpl: huge.hash(), left: 2_000_000_001, min_fill: 0, price: 1, ..l.s }, 20 * KAS, 164);
    let sh = live(&w, BilateralOrder { tpl: huge.hash(), left: 1_000, price: 1, ..s.s }, 20 * KAS, 165);
    assert!(kpf_protocol::bilateral::bilateral_match(&huge, &lh.s, lh.value as i64, &sh.s, sh.value as i64, 1_000, 1).is_err());
    let r = raw(&huge, &lh.s, lh.value as i64, &sh.s, sh.value as i64, 1_000, 1);
    refused_at("a left above 2,000,000,000", &forced(&w, &huge.bytes(), &lh, &sh, 1_000, 1, &r), &w.keys, 2);
}

/// Two orders of the template `tb` (its bytes as given), the base case's otherwise.
fn of_bytes(w: &W, tb: &[u8], n: u32) -> (OLive<BilateralOrder>, OLive<BilateralOrder>) {
    let h = kpf_protocol::committee::blake2b(tb);
    let t = tpl();
    let l = BilateralOrder { tpl: h, ..order(&t, xk(&w.a), LONG, 10, P10, 20 * KAS, 0) };
    let s = BilateralOrder { tpl: h, ..order(&t, xk(&w.b), SHORT, 10, P10, 20 * KAS, 0) };
    (live(w, l, 20 * KAS, n), live(w, s, 20 * KAS, n + 1))
}

#[test]
fn bilateral_match_template() {
    let w = world();
    let t = tpl();
    let tb = t.bytes();
    let (l, s) = of_bytes(&w, &tb, 170);
    let r = raw(&t, &l.s, l.value as i64, &s.s, s.value as i64, 10 * SC, P10);
    ok("the template as both signed it", &forced(&w, &tb, &l, &s, 10 * SC, P10, &r), &w.keys);
    // Two templates: the short's of another market.
    let t2 = BilateralTerms { market: [0xc9; 32], ..t };
    let s2 = live(&w, BilateralOrder { tpl: t2.hash(), ..s.s }, 20 * KAS, 172);
    assert!(kpf_protocol::bilateral::bilateral_match(&t, &l.s, l.value as i64, &s2.s, s2.value as i64, 10 * SC, P10).is_err());
    refused_at("two templates", &forced(&w, &tb, &l, &s2, 10 * SC, P10, &r), &w.keys, 2);
    // A byte of the template off: of neither order.
    let mut off = tb.clone();
    off[100] ^= 1;
    refused_at("a byte of the template off", &forced(&w, &off, &l, &s, 10 * SC, P10, &r), &w.keys, 2);
    // Templates both orders signed, that the script refuses: a max delay not the terms', no dispute period, no bond,
    // a maintenance rate of nothing or above 10,000, a leg beyond its bound.
    let set = |at: usize, v: i64| {
        let mut b = tb.clone();
        b[at..at + 8].copy_from_slice(&sm8(v));
        b
    };
    let mut late = set(175, 101);
    assert!(BilateralTerms::from_bytes(&late).is_err());
    for (bytes, what) in [(std::mem::take(&mut late), "a max delay not the terms'"), (set(184, 0), "a dispute period of 0"), (set(184, 864_001), "a dispute period above a day"), (set(193, 0), "a bond rate of 0"), (set(193, 10_001), "a bond rate above 10,000"), (set(10, 0), "a maintenance rate of 0"), (set(10, 10_001), "a maintenance rate above 10,000"), (set(166, MARGIN_MAX), "a leg beyond its bound"), (set(157, 0), "a scale of 0"), (set(157, 1_000_000_001), "a scale above 10^9"), ({ let mut m = set(73, 499_999_999_999); m[175..183].copy_from_slice(&sm8(499_999_999_999)); m }, "a max delay at the mark")] {
        let (l, s) = of_bytes(&w, &bytes, 174);
        if let Ok(tt) = BilateralTerms::from_bytes(&bytes) {
            assert!(kpf_protocol::bilateral::bilateral_match(&tt, &l.s, l.value as i64, &s.s, s.value as i64, 10 * SC, P10).is_err(), "the model: {what}");
        }
        refused_at(what, &forced(&w, &bytes, &l, &s, 10 * SC, P10, &r), &w.keys, 2);
    }
    // Review S2: forged orders (a statement nobody disputed can write any state under the id) are held to every
    // range again: a tip below nothing, an ask above 10,000, a keep above 10,000, a margin of nothing, an end past
    // the times.
    for (k, v, what) in [(4usize, -1i64, "a tip below nothing"), (5, 10_001, "an ask above 10,000"), (6, 10_001, "a keep above 10,000"), (8, 500_000_000_000, "an end past the times"), (7, -1, "a least below nothing"), (2, 0, "a limit of nothing")] {
        let lf = live(&w, set_field(&l.s, k, v), 40 * KAS, 176);
        let sf = live(&w, BilateralOrder { margin: 40 * KAS, margin_cap: 10_000, ..s.s }, 40 * KAS, 177);
        assert!(kpf_protocol::bilateral::bilateral_match(&t, &lf.s, lf.value as i64, &sf.s, sf.value as i64, 10 * SC, P10).is_err(), "the model: {what}");
        let r = raw(&t, &lf.s, lf.value as i64, &sf.s, sf.value as i64, 10 * SC, P10);
        refused_at(what, &forced(&w, &tb, &lf, &sf, 10 * SC, P10, &r), &w.keys, 2);
    }
}

/// Two orders of one key: no bilateral position (review C22, 3.2 row 3), by the model and by the script.
#[test]
fn bilateral_match_self() {
    let w = world();
    let (t, l, s) = pair(&w);
    let s = live(&w, BilateralOrder { owner: xk(&w.a), ..s.s }, s.value as i64, 180);
    assert!(kpf_protocol::bilateral::bilateral_match(&t, &l.s, l.value as i64, &s.s, s.value as i64, l.s.left, P10).is_err());
    let r = raw(&t, &l.s, l.value as i64, &s.s, s.value as i64, l.s.left, P10);
    refused_at("a self-match", &forced(&w, &t.bytes(), &l, &s, l.s.left, P10, &r), &w.keys, 2);
}

#[test]
fn bilateral_match_shape() {
    let w = world();
    let (t, l, s) = pair(&w);
    let n = 4 * SC;
    let (b, m) = matched(&w, &t, &l, &s, n, P10);
    // Both rest: the position (0), the long's rest (1), the copy (2), the short's rest (3), the change.
    ok("a part of both", &b, &w.keys);
    let tb = t.bytes();
    let longs = live(&w, BilateralOrder { direction: LONG, ..s.s }, s.value as i64, 190);
    let r = raw(&t, &l.s, l.value as i64, &longs.s, longs.value as i64, n, P10);
    refused_at("two longs", &forced(&w, &tb, &l, &longs, n, P10, &r), &w.keys, 2);
    let r = raw(&t, &s.s, s.value as i64, &l.s, l.value as i64, n, P10);
    refused_at("the short first", &forced(&w, &tb, &s, &l, n, P10, &r), &w.keys, 2);
    refused_at("who[2] is not who[1]", &with_arg(&b, 2, 0, who(0, 1, 0)), &w.keys, 2);
    refused_at("one order twice", &with_arg(&b, 2, 0, who(0, 0, 0)), &w.keys, 2);
    let third = live(&w, BilateralOrder { left: 3 * SC, ..s.s }, s.value as i64, 191);
    refused_at("a third input under the id", &push_in(&w, &b, &third.s.hash(), w.rid, third.value, 191, 2, 1), &w.keys, 2);
    refused_at("an output more under the id", &push_out(&b, KAS as u64, hash_spk(&w.lib, &m.position.hash()), Some((0, w.rid))), &w.keys, 2);
    refused_at("an output fewer under the id", &drop_out(&b, 3), &w.keys, 2);
    // The two orders under two ids.
    let mut bilateral_ids = b.clone();
    let e = bilateral_ids.entries[1].clone();
    bilateral_ids.entries[1] = UtxoEntry::new(e.amount, e.script_public_key.clone(), e.block_daa_score, false, Some(Hash::from_bytes([0x53; 32])));
    assert!(run(&bilateral_ids, &w.keys).is_err(), "two ids");
}

#[test]
fn bilateral_match_back() {
    let w = world();
    let t = tpl();
    for (extra, paid) in [(5 * KAS, true), (PAY_MIN, true), (PAY_MIN - 1, false), (0, false)] {
        let l = live(&w, order(&t, xk(&w.a), LONG, 10, P10, 20 * KAS, KAS / 10), 20 * KAS + KAS / 10 + extra, 200);
        let s = live(&w, order(&t, xk(&w.b), SHORT, 10, P10, 20 * KAS, 0), 20 * KAS, 201);
        let (b, m) = matched(&w, &t, &l, &s, 10 * SC, P10);
        let sg = ok(&format!("a surplus of {extra}"), &b, &w.keys);
        if paid {
            assert_eq!(m.long, BilateralRest::Back(extra));
            assert_eq!((sg.tx.outputs[0].value as i64, &sg.tx.outputs[0].script_public_key), (extra, &p2pk_spk(&xk(&w.a))));
            refused_at("paid to the sender's key", &set_spk(&b, 0, p2pk_spk(&xk(&w.f))), &w.keys, 2);
            refused_at("a sompi less", &set_value(&b, 0, (extra - 1) as u64), &w.keys, 2);
        } else {
            assert_eq!(m.long, BilateralRest::Nothing, "below 0.1 KAS, the sender's");
            assert_eq!(sg.tx.outputs[0].script_public_key, hash_spk(&w.lib, &m.position.hash()));
            let ch = sg.tx.outputs.iter().position(|o| o.script_public_key == p2pk_spk(&xk(&w.f))).expect("the sender's change");
            assert_eq!(sg.tx.outputs[ch].value as i64, 1_000 * KAS + KAS / 10 + extra - 200_000 - sg.fee as i64);
        }
    }
}

/// A match beside any other object of its id is refused by the match: a bilateral position (an addition beside), an
/// order (an off beside), two orders (a second match), an object of 171 bytes (a meeting). Under another id the
/// match itself is not what refuses.
#[test]
fn bilateral_match_beside() {
    let w = world();
    let (t, l, s) = pair(&w);
    let (b, _) = matched(&w, &t, &l, &s, l.s.left, P10);
    let pos = position(&w);
    let other = live(&w, BilateralOrder { left: 3 * SC, ..s.s }, s.value as i64, 211);
    let backed = kpf_protocol::thin::Position { t: t.t, legs: vec![t.leg(SC, P10)], a_key: xk(&w.c), b_key: xk(&w.b), a_margin: 20 * KAS, b_margin: 0, cooldown: 0, dispute_period: 600, bond_bps: 1_000, a_counter_margin: 1, b_counter_margin: 0, reserve: Some([0x5d; 32]) };
    let cases: Vec<(&str, Vec<[u8; 32]>)> = vec![("an addition", vec![pos.s.hash()]), ("an off", vec![other.s.hash()]), ("a second match", vec![other.s.hash(), BilateralOrder { left: 2 * SC, ..l.s }.hash()]), ("a meeting", vec![backed.hash()])];
    for (what, hs) in cases {
        for (id, same) in [(w.rid, true), (Hash::from_bytes([0x54; 32]), false)] {
            let mut x = b.clone();
            for (i, h) in hs.iter().enumerate() {
                x = push_in(&w, &x, h, id, 30 * KAS as u64, 212 + i as u32, 2, 0);
            }
            let sg = x.sign(&w.keys).expect("signed");
            let v = kpf_protocol::verify::verify(&sg.tx, &sg.entries);
            assert_eq!(v.input_ok(2), !same, "{what} beside the match, under {} id", if same { "its" } else { "another" });
            assert!(!v.is_ok(), "{what}: the object beside is named by no script");
        }
    }
}

struct Xs(u64);
impl Xs {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn below(&mut self, n: i64) -> i64 {
        (self.next() % n.max(1) as u64) as i64
    }
    fn one_in(&mut self, n: u64) -> bool {
        self.next() % n == 0
    }
}

/// 600 random pairs at scales 1, 100 and 10^8, the price the resting long's limit but now and then (review IR20): the
/// script takes what the model takes and refuses what it refuses;
/// each match taken, its position a sompi short, is refused. Each side's birth is of its order's seed and landing (the
/// prices promised are retired: docs/DESIGN-LAYOUT-W3.md, "As built, build BIRTH").
#[test]
fn bilateral_match_random() {
    let w = world();
    let mut rng = Xs(0x2b7e_1516_28ae_d2a6);
    let (mut taken, mut refused_n, mut unbuilt) = (0, 0, 0);
    for i in 0..600 {
        let scale = [1, 100, SC][i % 3];
        let pm = [1_000_000, 1_000_000_000, 1_000_000_000_000][rng.below(3) as usize];
        let t = BilateralTerms { scale, price_max: pm, ..tpl() };
        let span_l = if rng.one_in(3) { 2_000_000_000 } else { (100 * scale.max(10)).min(2_000_000_000) };
        let left_l = 1 + rng.below(span_l);
        let span_s = if rng.one_in(3) { 2_000_000_000 } else { (100 * scale.max(10)).min(2_000_000_000) };
        let left_s = 1 + rng.below(span_s);
        let n = if rng.one_in(25) { left_l.min(left_s) + 1 } else if rng.one_in(3) { left_l.min(left_s) } else { 1 + rng.below(left_l.min(left_s)) };
        let x = 1 + rng.below(pm);
        // (The price is the resting order's limit, the long's at one DAA score: review IR20-1 and IR20-3. Now and then
        // another limit, which both refuse.)
        let lp = if rng.one_in(20) { x - 1 } else if rng.one_in(12) { x + rng.below(pm - x + 1) } else { x };
        let sp = if rng.one_in(20) { x + 1 } else { 1 + rng.below(x) };
        let wn = if t.leg_ok(n) && x <= pm { worth(n, x, scale) } else { 0 };
        let (la, sa) = (if rng.one_in(2) { 0 } else { rng.below(3_000) }, if rng.one_in(2) { 0 } else { rng.below(3_000) });
        let keep = |r: &mut Xs, other: i64| if r.one_in(10) { other.max(500) - 1 } else if r.one_in(2) { 10_000 } else { other.max(500) };
        let (lk, sk) = (keep(&mut rng, sa), keep(&mut rng, la));
        // Margins about what the other side asks, sometimes less; never below 1 KAS, so that what is written fits.
        let need = |ask: i64, left: i64, r: &mut Xs| {
            let c = counter_margin(wn, ask, 500) as i128;
            let m = (c * left as i128 / n.max(1) as i128) * (50 + r.below(200)) as i128 / 100;
            (m as i64).clamp(KAS, MARGIN_MAX / 4)
        };
        let (lm, sm) = (need(sa, left_l, &mut rng), need(la, left_s, &mut rng));
        let (lt, st) = (rng.below(KAS), rng.below(KAS));
        let least = |r: &mut Xs, left: i64| if r.one_in(2) { 0 } else { r.below(left) + 1 };
        let lo = BilateralOrder { tpl: t.hash(), owner: xk(&w.a), direction: LONG, left: left_l, price: lp, margin: lm, tip: lt, counter_margin: la, margin_cap: lk, min_fill: least(&mut rng, left_l), expiry: 0, fee: 0, first: 0, seed: [0; 8] };
        let so = BilateralOrder { tpl: t.hash(), owner: xk(&w.b), direction: SHORT, left: left_s, price: sp, margin: sm, tip: st, counter_margin: sa, margin_cap: sk, min_fill: least(&mut rng, left_s), expiry: 0, fee: 0, first: 0, seed: [0; 8] };
        let extra = |r: &mut Xs| [0, PAY_MIN - 1, KAS, 5 * KAS][r.below(4) as usize];
        let (l, s) = (live(&w, lo, lm + lt + extra(&mut rng), 1_000 + 2 * i as u32), live(&w, so, sm + st + extra(&mut rng), 1_001 + 2 * i as u32));
        let model = kpf_protocol::bilateral::bilateral_match_at(&t, &l.s, l.value as i64, &s.s, s.value as i64, n, x, [l.daa as i64, s.daa as i64]);
        if !t.leg_ok(n) || n > left_l.min(left_s) {
            // (Beyond the leg's bound the worth is not computed here; above a left the shares are not.)
            assert!(model.is_err());
            continue;
        }
        let r = raw(&t, &l.s, l.value as i64, &s.s, s.value as i64, n, x);
        let writable = r.position.pot() > 0 && [r.long, r.short].iter().all(|q| !matches!(q, BilateralRest::Order(_, v) if *v < 0));
        if !writable {
            assert!(model.is_err());
            continue;
        }
        let b = match bilateral_match_as(&w.lib, &t.bytes(), &l, &s, &w.script("KpfOrderMatch"), n, x, &stamped(&r, &l, &s), w.payer(&w.f, &coin(&w, &w.f, 7))) {
            Ok(b) => b,
            Err(_) => {
                unbuilt += 1;
                continue;
            }
        };
        match (&model, run(&b, &w.keys)) {
            (Ok(m), Ok(_)) => {
                assert_eq!(m, &r, "case {i}: the model's match is what the script computes");
                taken += 1;
                let ao = (0..b.tx.outputs.len()).find(|k| b.tx.outputs[*k].script_public_key == hash_spk(&w.lib, &stamped(m, &l, &s).position.hash())).expect("the position");
                refused_at(&format!("case {i}: the position a sompi short"), &set_value(&b, ao, b.tx.outputs[ao].value - 1), &w.keys, 2);
                assert_eq!(stamped(m, &l, &s).position.birth, [kpf_protocol::bilateral::side_birth(&l.s.seed, l.daa as i64), kpf_protocol::bilateral::side_birth(&s.s.seed, s.daa as i64)], "case {i}: each side's birth of its order's seed and landing");
            }
            (Err(_), Err(No::Engine(f, _))) => {
                assert!(f.contains(&2), "case {i}: refused, but not by the match");
                refused_n += 1;
            }
            (Err(_), Err(No::Builder(_))) | (Ok(_), Err(No::Builder(_))) => unbuilt += 1,
            (Ok(_), Err(e)) => panic!("case {i}: the model takes it and the script refuses: {e:?}"),
            (Err(e), Ok(_)) => panic!("case {i}: the model refuses it ({e}) and the script takes it"),
        }
    }
    println!("random pairs: {taken} taken, {refused_n} refused by both, {unbuilt} not built (storage)");
    assert!(taken >= 100 && refused_n >= 100, "{taken} taken, {refused_n} refused");
}

/// At the edges: 2,000,000,000 units, a scale of 10^9, x at the market's limit, an ask of 100 %.
#[test]
fn bilateral_match_edges() {
    let w = world();
    let sc = 1_000_000_000;
    let n = 2_000_000_000;
    let pm = MARGIN_MAX / (n / sc + 1);
    let t = BilateralTerms { scale: sc, price_max: pm, ..tpl() };
    assert!(t.leg_ok(n) && !t.leg_ok(n + sc));
    let wn = worth(n, pm, sc);
    let l = live(&w, BilateralOrder { counter_margin: 10_000, margin_cap: 10_000, ..BilateralOrder { tpl: t.hash(), owner: xk(&w.a), direction: LONG, left: n, price: pm, margin: wn, tip: 0, counter_margin: 0, margin_cap: 0, min_fill: 0, expiry: 0, fee: 0, first: 0, seed: [0; 8] } }, wn, 220);
    let s = live(&w, BilateralOrder { counter_margin: 10_000, margin_cap: 10_000, ..BilateralOrder { tpl: t.hash(), owner: xk(&w.b), direction: SHORT, left: n, price: 1, margin: wn, tip: 0, counter_margin: 0, margin_cap: 0, min_fill: 0, expiry: 0, fee: 0, first: 0, seed: [0; 8] } }, wn, 221);
    let (b, m) = matched(&w, &t, &l, &s, n, pm);
    assert_eq!((m.position.a_counter_margin, m.position.b_counter_margin), (wn, wn), "an ask of 100 % is the worth");
    ok("at the edges", &b, &w.keys);
    // One past each edge: the model refuses, and so does the script.
    let t2 = BilateralTerms { price_max: pm + 1, ..t };
    let (l2, s2) = (live(&w, BilateralOrder { tpl: t2.hash(), price: pm + 1, ..l.s }, wn, 222), live(&w, BilateralOrder { tpl: t2.hash(), ..s.s }, wn, 223));
    assert!(kpf_protocol::bilateral::bilateral_match(&t2, &l2.s, l2.value as i64, &s2.s, s2.value as i64, n, pm).is_err(), "a leg beyond its bound");
    let r = raw(&t, &l.s, l.value as i64, &s.s, s.value as i64, n, pm);
    refused_at("a leg beyond its bound", &forced(&w, &t2.bytes(), &l2, &s2, n, pm, &r), &w.keys, 2);
    let scale_over = BilateralTerms { scale: sc + 1, price_max: 1_000, ..t };
    let (l3, s3) = (live(&w, BilateralOrder { tpl: scale_over.hash(), price: 1_000, ..l.s }, wn, 224), live(&w, BilateralOrder { tpl: scale_over.hash(), ..s.s }, wn, 225));
    assert!(kpf_protocol::bilateral::bilateral_match(&scale_over, &l3.s, l3.value as i64, &s3.s, s3.value as i64, n, 1_000).is_err(), "a scale above 10^9");
    refused_at("a scale above 10^9", &forced(&w, &scale_over.bytes(), &l3, &s3, n, 1_000, &r), &w.keys, 2);
    // Scale 1, 2,000,000,000 units, x at its limit.
    let t1 = BilateralTerms { scale: 1, price_max: MARGIN_MAX / (n + 1), ..tpl() };
    let wn1 = worth(n, t1.price_max, 1);
    let l1 = live(&w, BilateralOrder { tpl: t1.hash(), price: t1.price_max, margin: wn1, ..l.s }, wn1, 226);
    let s1 = live(&w, BilateralOrder { tpl: t1.hash(), margin: wn1, ..s.s }, wn1, 227);
    let (b1, _) = matched(&w, &t1, &l1, &s1, n, t1.price_max);
    ok("scale 1 at its edges", &b1, &w.keys);
}

// ----------------------------------------------------------------------------------------------- margin added

#[test]
fn bilateral_deposit() {
    let w = world();
    let pos = position(&w);
    let s = w.script("KpfBiDeposit");
    // A third key adds to B, then the funder to A at once, then after a max delay again.
    let (b, next) = tb::bilateral_deposit(&w.lib, &pos, &s, SIDE_B, KAS, w.payer(&w.c, &coin(&w, &w.c, 20))).expect("an addition");
    assert_eq!((next.b_margin, next.cooldown), (pos.s.b_margin + KAS, 6_000 + 100), "the time: the position's landing and its max delay");
    let sg = ok("C adds to B", &b, &w.keys);
    assert_eq!((sg.tx.outputs[0].value, &sg.tx.outputs[0].script_public_key), (pos.value + KAS as u64, &hash_spk(&w.lib, &next.hash())));
    let a2 = OLive { s: next.clone(), value: pos.value + KAS as u64, id: Some(w.rid), op: TransactionOutpoint { transaction_id: sg.tx.id(), index: 0 }, daa: 6_600 };
    let (b2, next2) = tb::bilateral_deposit(&w.lib, &a2, &s, SIDE_A, NOTE_MIN, w.payer(&w.f, &coin(&w, &w.f, 21))).expect("a second at once");
    assert_eq!((next2.a_margin, next2.cooldown), (next.a_margin + NOTE_MIN, 6_700));
    let sg2 = ok("a second at once, a note's least", &b2, &w.keys);
    let a3 = OLive { s: next2.clone(), value: a2.value + NOTE_MIN as u64, id: Some(w.rid), op: TransactionOutpoint { transaction_id: sg2.tx.id(), index: 0 }, daa: 6_650 };
    assert!(tb::bilateral_deposit(&w.lib, &a3, &s, SIDE_A, KAS, w.payer(&w.f, &[KeyUtxo { daa: 6_699, ..fund(xk(&w.f), 22) }])).is_err(), "a third before a max delay: no input at or after the time");
    let after = vec![KeyUtxo { daa: 6_700, ..fund(xk(&w.f), 22) }];
    let (b3, next3) = tb::bilateral_deposit(&w.lib, &a3, &s, SIDE_A, KAS, w.payer(&w.f, &after)).expect("a third after a max delay");
    assert_eq!(next3.cooldown, 6_750);
    ok("a third after a max delay", &b3, &w.keys);
    let mut early = b3.clone();
    early.entries[2] = UtxoEntry::new(early.entries[2].amount, early.entries[2].script_public_key.clone(), 6_699, false, None);
    refused_at("f a block early", &early, &w.keys, 1);
    // What is refused, the output written as the arguments say where they say something.
    let state = |x: &Bilateral| hash_spk(&w.lib, &x.hash());
    let forged = |delta: i64, x: &Bilateral| set_spk(&with_arg(&b, 1, 6, iv(delta)), 0, state(x));
    refused_at("an addition of nothing", &forged(0, &Bilateral { cooldown: 6_100, ..pos.s.clone() }), &w.keys, 1);
    refused_at("a sompi below a note's least", &set_value(&forged(NOTE_MIN - 1, &Bilateral { b_margin: pos.s.b_margin + NOTE_MIN - 1, cooldown: 6_100, ..pos.s.clone() }), 0, pos.value + (NOTE_MIN - 1) as u64), &w.keys, 1);
    ok("a note's least", &set_value(&forged(NOTE_MIN, &Bilateral { b_margin: pos.s.b_margin + NOTE_MIN, cooldown: 6_100, ..pos.s.clone() }), 0, pos.value + NOTE_MIN as u64), &w.keys);
    refused_at("side 3", &with_arg(&b, 1, 5, iv(3)), &w.keys, 1);
    refused_at("the time a block off", &set_spk(&b, 0, state(&Bilateral { cooldown: next.cooldown + 1, ..next.clone() })), &w.keys, 1);
    refused_at("the time a block early", &set_spk(&b, 0, state(&Bilateral { cooldown: next.cooldown - 1, ..next.clone() })), &w.keys, 1);
    for x in [Bilateral { a_counter_margin: next.a_counter_margin + 1, ..next.clone() }, Bilateral { birth: [*b"another ", *b"birth..."], ..next.clone() }, Bilateral { a_margin: next.a_margin + 1, ..next.clone() }, Bilateral { count: 2, ..next.clone() }] {
        refused_at("another number touched", &set_spk(&b, 0, state(&x)), &w.keys, 1);
    }
    refused_at("a sompi short", &set_value(&b, 0, pos.value + KAS as u64 - 1), &w.keys, 1);
    refused_at("an output more under the id", &push_out(&b, KAS as u64, state(&next), Some((0, w.rid))), &w.keys, 1);
    // Above MARGIN_MAX.
    let big = OLive { s: Bilateral { a_margin: MARGIN_MAX - KAS, ..pos.s.clone() }, ..pos.clone() };
    let (bb, nb) = tb::bilateral_deposit(&w.lib, &big, &s, SIDE_A, NOTE_MIN, w.payer(&w.f, &coin(&w, &w.f, 23))).expect("up to MARGIN_MAX");
    ok("up to MARGIN_MAX", &bb, &w.keys);
    assert!(big.s.added(SIDE_A, 2 * KAS, 6_000, 6_500).is_err());
    let over = Bilateral { a_margin: MARGIN_MAX + KAS, ..nb };
    refused_at("above MARGIN_MAX", &set_value(&set_spk(&with_arg(&bb, 1, 6, iv(2 * KAS)), 0, state(&over)), 0, big.value + 2 * KAS as u64), &w.keys, 1);
}

/// What either side is due, at any price, after a third party's addition to either side, is no less than before.
#[test]
fn bilateral_deposit_harmless() {
    let w = world();
    let a = position(&w).s;
    let mut rng = Xs(0x9e37_79b9_7f4a_7c15);
    for _ in 0..2_000 {
        let x = 1 + rng.below(3 * P10);
        let delta = NOTE_MIN + rng.below(50 * KAS);
        let (da, db) = (a.due_a(x), a.pot() - a.due_a(x));
        for side in [SIDE_A, SIDE_B] {
            let n = a.added(side, delta, 6_000, 6_000).expect("added");
            let (na, nb) = (n.due_a(x), n.pot() - n.due_a(x));
            assert!(na >= da && nb >= db, "at {x}, {delta} added to side {side}: A {da} -> {na}, B {db} -> {nb}");
        }
    }
}

// ----------------------------------------------------------------------------------------------- closed by both

#[test]
fn bilateral_close_both() {
    let w = world();
    let pos = position(&w);
    let s = w.script("KpfBiCloseBoth");
    let b = tb::bilateral_close_both(&w.lib, &pos, &s, 25 * KAS, 15 * KAS, w.payer(&w.f, &coin(&w, &w.f, 30))).expect("a close");
    let sg = ok("closed by both", &b, &w.keys);
    assert_eq!((sg.tx.outputs[0].value, &sg.tx.outputs[0].script_public_key), (25 * KAS as u64, &p2pk_spk(&xk(&w.a))));
    let last = sg.tx.outputs.len() - 1;
    assert_eq!((sg.tx.outputs[last].value, &sg.tx.outputs[last].script_public_key), (15 * KAS as u64, &p2pk_spk(&xk(&w.b))));
    refused_at("A's signature for B's", &with_arg(&b, 1, 6, Arg::Sig(xk(&w.a))), &w.keys, 1);
    refused_at("a third key's", &with_arg(&b, 1, 5, Arg::Sig(xk(&w.c))), &w.keys, 1);
    refused_at("one signature missing", &with_arg(&b, 1, 6, bv(&[0u8; 65])), &w.keys, 1);
    refused_at("not of the whole", &with_arg(&b, 1, 5, bv(&[vec![0x11; 64], vec![0x02]].concat())), &w.keys, 1);
    not_of_the_whole("KpfBiCloseBoth, A's signature", &sg, 1, &w.a);
    not_of_the_whole("KpfBiCloseBoth, B's signature", &sg, 1, &w.b);
    refused_at("an output under the id", &push_out(&b, KAS as u64, hash_spk(&w.lib, &pos.s.hash()), Some((0, w.rid))), &w.keys, 1);
    let second = OLive { s: Bilateral { b_margin: pos.s.b_margin + 1, ..pos.s.clone() }, op: op(305), ..pos.clone() };
    refused_at("a second input under the id", &push_in(&w, &b, &second.s.hash(), w.rid, second.value, 305, 1, 0), &w.keys, 1);
    // Any split the two sign, even all to one.
    ok("all to B", &tb::bilateral_close_both(&w.lib, &pos, &s, 0, 40 * KAS, w.payer(&w.f, &coin(&w, &w.f, 30))).expect("a close"), &w.keys);
    // Review T28-6: the two parts are all the position holds. A part left over (it would be the payer's), more than
    // it holds, or a part below nothing: refused by the model and the builder.
    assert_eq!(pos.value as i64, 40 * KAS);
    assert!(both_paid(pos.value as i64, 25 * KAS, 15 * KAS).is_ok() && both_paid(pos.value as i64, 0, 40 * KAS).is_ok());
    for (to_a, to_b) in [(25 * KAS, 15 * KAS - 1), (25 * KAS, 15 * KAS + 1), (0, 0), (-1, 40 * KAS + 1), (40 * KAS + 1, -1), (i64::MAX, i64::MAX)] {
        assert!(both_paid(pos.value as i64, to_a, to_b).is_err(), "the model: {to_a} and {to_b} of {}", pos.value);
        assert!(tb::bilateral_close_both(&w.lib, &pos, &s, to_a, to_b, w.payer(&w.f, &coin(&w, &w.f, 30))).is_err(), "the builder: {to_a} and {to_b} of {}", pos.value);
    }
}

// ----------------------------------------------------------------------------------------------- the whole

fn out_of(sg: &OSigned, i: usize, daa: u64) -> OLive<()> {
    let o = &sg.tx.outputs[i];
    OLive { s: (), value: o.value, id: o.covenant.map(|c| c.covenant_id), op: TransactionOutpoint { transaction_id: sg.tx.id(), index: i as u32 }, daa }
}
fn as_live<T>(o: OLive<()>, s: T) -> OLive<T> {
    OLive { s, value: o.value, id: o.id, op: o.op, daa: o.daa }
}

/// Placed, a part matched, added to by a third key, closed by both, the rest ended: what came in as coins went out
/// as coins, but for the network's fees, 0.002 KAS a use of a copy, and the anchors, which stay.
#[test]
fn bilateral_story() {
    let w = world();
    let t = tpl();
    let mut coins_in: u64 = 0;
    let mut coins_out: u64 = 0;
    let mut fees: u64 = 0;
    let mut uses: u64 = 0;
    let mut book = |sg: &OSigned, used: bool, coins: &[KeyUtxo]| {
        coins_in += coins.iter().map(|c| c.amount).sum::<u64>();
        coins_out += sg.tx.outputs.iter().filter(|o| o.covenant.is_none()).map(|o| o.value).sum::<u64>();
        fees += sg.fee;
        uses += used as u64;
    };
    let rc = vec![fund(xk(&w.f), 40)];
    let (rg, _) = registry_genesis(&w.lib, 2, KAS as u64, w.payer(&w.f, &rc)).expect("a registry");
    let rgs = ok("the registry", &rg, &w.keys);
    book(&rgs, false, &rc);
    let anchors = registry_anchors(&rgs.tx, &w.lib, 6_100);
    let anchored: u64 = anchors.iter().map(|a| a.value).sum();
    // A places a long of 10 units with an end; B a short of 4.
    let lo = BilateralOrder { expiry: 7_000, ..order(&t, xk(&w.a), LONG, 10, P10, 20 * KAS, KAS / 10) };
    let so = order(&t, xk(&w.b), SHORT, 4, P10, 10 * KAS, KAS / 10);
    let mut place = w.script("KpfOrderPlace");
    let mut placed = vec![];
    for (i, (o, who_k)) in [(lo, &w.a), (so, &w.b)].into_iter().enumerate() {
        let c = vec![fund(xk(who_k), 41 + i as u32)];
        let sg = ok("a placement", &tb::bilateral_place(&w.lib, &anchors[i], &place, &o, w.payer(who_k, &c)).expect("placed"), &w.keys);
        book(&sg, true, &c);
        placed.push(as_live(out_of(&sg, 0, 6_200), o));
        place = as_live(out_of(&sg, 1, 6_200), place.s);
    }
    // F matches 4 units: the long rests, the short is used up.
    let c = vec![fund(xk(&w.f), 43)];
    let (mb, m) = tb::bilateral_match(&w.lib, &t, &placed[0], &placed[1], &w.script("KpfOrderMatch"), 4 * SC, P10, w.payer(&w.f, &c)).expect("matched");
    let sg = ok("the match", &mb, &w.keys);
    book(&sg, true, &c);
    let BilateralRest::Order(rest, _) = m.long else { panic!("the long rests") };
    let pos = as_live(out_of(&sg, 0, 6_300), m.position.clone());
    let long_rest = as_live(out_of(&sg, 1, 6_300), rest);
    assert_eq!((pos.value as i64, long_rest.value as i64), (8 * KAS + 10 * KAS, 20 * KAS + KAS / 10 - 8 * KAS - KAS / 25));
    // C adds 1 KAS to B's side.
    let c = vec![fund(xk(&w.c), 44)];
    let (ab, added) = tb::bilateral_deposit(&w.lib, &pos, &w.script("KpfBiDeposit"), SIDE_B, KAS, w.payer(&w.c, &c)).expect("added");
    let sg = ok("the addition", &ab, &w.keys);
    book(&sg, true, &c);
    let pos = as_live(out_of(&sg, 0, 6_400), added);
    // A and B close it: 9 KAS to A, 10 to B.
    let c = vec![fund(xk(&w.f), 45)];
    let sg = ok("closed by both", &tb::bilateral_close_both(&w.lib, &pos, &w.script("KpfBiCloseBoth"), 9 * KAS, 10 * KAS, w.payer(&w.f, &c)).expect("closed"), &w.keys);
    book(&sg, true, &c);
    // C ends what rests of the long after its end.
    let c = vec![KeyUtxo { daa: 7_000, ..fund(xk(&w.c), 46) }];
    let (eb, to_a, k) = tb::bilateral_refund(&w.lib, &long_rest, &w.script("KpfOrderCancel"), w.payer(&w.c, &c)).expect("ended");
    let sg = ok("the rest ended", &eb, &w.keys);
    book(&sg, true, &c);
    assert_eq!(to_a + k, long_rest.value as i64);
    // Nothing of the users is left under the registry but the anchors, which went on as they were.
    assert_eq!(coins_in, coins_out + fees + uses * 200_000 + anchored, "coins in are coins out less the fees and 0.002 KAS a copy");
}

#[test]
fn bilateral_library() {
    let w = world();
    // (Step 2 grows the library to 85: docs/DESIGN-BILATERAL-STEP2.md 10, U1. `two2_library` holds step 2's five. Several
    // legs grow it to 87: docs/DESIGN-STEP2-LEGS.md 7.2 and its review's L4; `two3_library` holds the two. The offered
    // side grows it to 89: docs/DESIGN-STEP3-OFFERED.md 2.6; `offer_library` holds its two; the three twins of a
    // holding fee to 92: docs/DESIGN-SWITCHES.md, B.9; `fee_library_of_92` holds them.)
    // (Without the 171 family since 8 December 2026: 59, 124 before. docs/DESIGN-RESERVE-SOUND.md, "As built, the live
    // library without the 171 family". 55 since one book a market (60 before it): docs/DESIGN-ONE-BOOK.md. 56 since build
    // LEGS, the apply of a mark of several legs: docs/DESIGN-LAYOUT-W3.md, "As built, build LEGS". 57 with the sort's out, S1, on the review line; 61 with token collateral, T1; 64 with T2.)
    assert_eq!(bilateral_lib_names().len(), 132);
    assert_eq!(bilateral_lib_check(&w.genesis).expect("the library of 59"), w.lib);
    assert!(kpf_protocol::thin_build::lib_check(&w.genesis).is_err(), "the default build's check refuses a library with the five");
    // (2,000 KAS: with the feature `legacy` the default library writes the thin family's twenty-six too. Review IR10-8.)
    let funds = vec![KeyUtxo { amount: 2_000 * KAS as u64, ..fund(xk(&w.f), 50) }];
    let (g, _) = kpf_protocol::thin_build::lib_genesis(1, 10 * KAS as u64, w.payer(&w.f, &funds)).expect("a default library");
    let names: Vec<&str> = kpf_protocol::thin_build::lib_scripts(&g.tx, 6_000).iter().map(|s| s.s).collect();
    assert!(BILATERAL.iter().all(|n| !names.contains(n)), "a default library holds none of the five");
    let sizes: Vec<usize> = BILATERAL[..5].iter().map(|n| kpf_protocol::split::most_len(n)).collect();
    // (`KpfOrderPlace` is 842 bytes since step 2: its anchor's tag, 28, is a push where 7 was an opcode; 854 since several
    // legs, its ways 11 and 12. `KpfOrderMatch` is 3,061 since several legs: the orders' marks and the least dispute
    // period: docs/DESIGN-STEP2-LEGS.md 3.1.)
    // (`KpfOrderMatch` 3,089 since the exit's rebuild: each side's time stamped, docs/DESIGN-EXIT-ONE.md 2.2 (E).)
    // (One book a market, docs/DESIGN-ONE-BOOK.md: `KpfOrderPlace` 985 (the order of tag 32, its reserve and its fee),
    // `KpfOrderMatch` 2,887 (two orders of tag 32, the fee of the resting one, held to the limit over 200; 2,864 at 50 bp), `KpfOrderCancel` 1,513.
    // The corrections of review IR20: `KpfOrderPlace` 1,000, `KpfOrderMatch` 3,029, `KpfOrderCancel` 1,603. Build BIRTH,
    // docs/DESIGN-LAYOUT-W3.md, "As built, build BIRTH": each side's birth of its order's seed and landing in place of the
    // prices promised, the seed the order's twelfth number: `KpfOrderPlace` 1,018, `KpfOrderMatch` 3,022,
    // `KpfOrderCancel` 1,647.)
    assert_eq!(sizes, [626, 2_362, 390, 285, 2_500], "the compiled sizes");
    for &n in &BILATERAL[..5] {
        assert_eq!(kpf_protocol::bilateral_artifacts::manifest().contracts[n].script_len, kpf_protocol::split::most_len(n));
        assert_eq!(&code_of(n).expect("pinned")[..10], &[0x6b, 0x08, 1, 0, 0, 0, 0, 0, 0, 0], "{n} begins as KpfLibCopy asks");
    }
    let mut copy = w.script("KpfLibCopy");
    for (i, n) in BILATERAL[..5].iter().enumerate() {
        let b = bilateral_lib_copy(&w.lib, &copy, &w.script(n), 2, w.payer(&w.f, &coin(&w, &w.f, 51 + i as u32))).expect("copies");
        let sg = ok(&format!("copies of {n}"), &b, &w.keys);
        let made = bilateral_lib_scripts(&sg.tx, 6_200);
        assert_eq!(made.iter().filter(|s| s.s == *n).count(), 3, "{n}: the copy and two more");
        copy = made.into_iter().find(|s| s.s == "KpfLibCopy").expect("the copy of KpfLibCopy");
    }
}

/// Question 6 of the paper: an order paid at its own index (`KpfOrderCancel`) in one transaction with a payer that pays
/// at `outputs.length - 1 - 4 j` (`KpfResPayIou`, an IOU of a reserve under another id). The places differ:
/// an order's is below the count of inputs, the other at or above it.
#[test]
fn bilateral_paid_beside_a_payer() {
    use kpf_protocol::reserve::{Rest, Reserve, ReserveRow, RESERVE_CARRIER};
    // (A library written before 8 December 2026: a new one holds no copy of the scripts of the 171 family or of the eight.)
    let w = world_before();
    let sid_obj = Hash::from_bytes([0x73; 32]);
    let reserve = Reserve { t: terms(), rows: [ReserveRow::EMPTY; 4].into(), owner: xk(&w.c), held: 100 * KAS, cooldown: 0, dispute_period: 50, bond_bps: 1_000, sid: [0x5d; 32], basis: 0, called: 0, owed: 5 * KAS, claims: Default::default(), root: Reserve::root_opened(), dgross: 0 };
    let sh = OLive { s: reserve, value: (reserve.held + RESERVE_CARRIER) as u64, id: Some(sid_obj), op: op(501), daa: 6_000 };
    let note = Rest { sid: reserve.sid, key: xk(&w.b), amount: KAS };
    let nl = OLive { s: note, value: NOTE_MIN as u64, id: Some(sid_obj), op: op(502), daa: 6_000 };
    let (b, _, _) = kpf_protocol::thin_build::pay_iou(&w.lib, &sh, &nl, &w.script("KpfResPayIou"), w.payer(&w.f, &coin(&w, &w.f, 60))).expect("an IOU paid");
    ok("the payer alone", &b, &w.keys);
    let (_, l, _) = pair(&w);
    let mut x = b.clone();
    let a = x.tx.inputs.len();
    let kit = kpf_protocol::thin_artifacts::kit();
    x.tx.inputs.push(kaspa_consensus_core::tx::TransactionInput::new_with_compute_budget(l.op, vec![], 0, 0));
    x.entries.push(UtxoEntry::new(l.value, hash_spk(&w.lib, &l.s.hash()), l.daa, false, l.id));
    x.plans.push(OPlan::Contract { which: kpf_protocol::oracle_build::OWhich::T("KpfObject"), redeem: kit.object(&w.lib, &l.s.hash()), entry: "go", args: vec![iv(a as i64 + 1), iv(0)] });
    x.input_labels.push("order".into());
    let off = w.script("KpfOrderCancel");
    let code = code_of("KpfOrderCancelOwner").expect("pinned").to_vec();
    let o = &l.s;
    let mut args = vec![who(a as i64, a as i64, a as i64), bv(&sm8(0)), iv(kit.object_len() as i64), bv(&o.tpl), bv(&o.owner), bv(&[0u8; 32])];
    args.extend([o.direction, o.left, o.price, o.margin, o.tip, o.counter_margin, o.margin_cap, o.min_fill, o.expiry, o.fee, o.first].map(iv));
    args.push(bv(&o.seed));
    args.push(Arg::Sig(o.owner));
    x.tx.inputs.push(kaspa_consensus_core::tx::TransactionInput::new_with_compute_budget(off.op, vec![], 0, 0));
    x.entries.push(UtxoEntry::new(off.value, kaspa_txscript::pay_to_script_hash_script(&code), off.daa, false, off.id));
    x.plans.push(OPlan::Contract { which: kpf_protocol::oracle_build::OWhich::T("KpfOrderCancelOwner"), redeem: code.clone(), entry: "cancel", args });
    x.input_labels.push("KpfOrderCancel".into());
    let pay = x.tx.outputs.pop().expect("the note's key, last");
    let pay_label = x.output_labels.pop().expect("a label");
    while x.tx.outputs.len() < a {
        x.tx.outputs.push(TransactionOutput { value: KAS as u64, script_public_key: p2pk_spk(&xk(&w.f)), covenant: None });
        x.output_labels.push("filler".into());
    }
    x.tx.outputs.push(TransactionOutput { value: l.value, script_public_key: p2pk_spk(&xk(&w.a)), covenant: None });
    x.output_labels.push("the order's owner".into());
    x.tx.outputs.push(TransactionOutput { value: off.value + 200_000, script_public_key: kaspa_txscript::pay_to_script_hash_script(&code), covenant: Some(CovenantBinding { authorizing_input: a as u16 + 1, covenant_id: Hash::from_bytes(w.lib) }) });
    x.output_labels.push("KpfOrderCancel".into());
    x.tx.outputs.push(pay);
    x.output_labels.push(pay_label);
    let sg = ok("an order paid at its own index beside a payer from the end", &x, &w.keys);
    let m = sg.tx.outputs.len() - 1;
    assert_eq!((&sg.tx.outputs[a].script_public_key, &sg.tx.outputs[m].script_public_key), (&p2pk_spk(&xk(&w.a)), &p2pk_spk(&xk(&w.b))));
    assert!(a < sg.tx.inputs.len() && m >= sg.tx.inputs.len());
}

/// The sizes of the four transactions at the tool's amounts (recorded at the head of this file), and the storage
/// mass at the scripts' least (hazard 7): a match writing three outputs of a note's least is no transaction a block
/// takes.
#[test]
fn bilateral_sizes() {
    let w = world();
    let t = tpl();
    let anchor: Anchor = OLive { s: (), value: KAS as u64, id: Some(w.rid), op: op(601), daa: 6_000 };
    let lo = order(&t, xk(&w.a), LONG, 10, P10, 20 * KAS, KAS / 10);
    let place = ok("a placement", &tb::bilateral_place(&w.lib, &anchor, &w.script("KpfOrderPlace"), &lo, w.payer(&w.a, &coin(&w, &w.a, 61))).expect("placed"), &w.keys);
    let l = live(&w, lo, lo.margin + lo.tip, 602);
    let so = order(&t, xk(&w.b), SHORT, 4, P10, 10 * KAS, KAS / 10);
    let s = live(&w, so, so.margin + so.tip, 603);
    let (mb, _) = matched(&w, &t, &l, &s, 4 * SC, P10);
    let mat = ok("a match", &mb, &w.keys);
    let pos = position(&w);
    let (ab, _) = tb::bilateral_deposit(&w.lib, &pos, &w.script("KpfBiDeposit"), SIDE_A, KAS, w.payer(&w.f, &coin(&w, &w.f, 62))).expect("added");
    let add = ok("an addition", &ab, &w.keys);
    let both = ok("a close", &tb::bilateral_close_both(&w.lib, &pos, &w.script("KpfBiCloseBoth"), 20 * KAS, 20 * KAS, w.payer(&w.f, &coin(&w, &w.f, 63))).expect("closed"), &w.keys);
    let sizes = [place.mass.size, mat.mass.size, add.mass.size, both.mass.size];
    let storage = [place.mass.storage, mat.mass.storage, add.mass.storage, both.mass.storage];
    println!("sizes (bytes): placement {}, match {}, addition {}, close {}; storage masses {storage:?}", sizes[0], sizes[1], sizes[2], sizes[3]);
    // (A placement is a byte more since step 2: `KpfOrderPlace` pushes the anchor's tag, 28, where 7 was an opcode. Since
    // several legs, a placement is 1,904 and a match 4,549: the ways 11 and 12, the marks and the least period.)
    // (A match 4,577 since the exit's rebuild: KpfOrderMatch stamps each side's time, 28 bytes more.)
    // (One book a market, docs/DESIGN-ONE-BOOK.md: a placement 2,069, the order of tag 32 with its reserve and its fee; a
    // match 4,487, two orders of ten numbers in 10 arguments where 25 were. The fee's bound raised to 500 bp a day: a
    // placement 2,071, a match 4,510, the two scripts 2 and 23 bytes more. The corrections of review IR20: a placement
    // 2,084 (KpfOrderPlace writes the first landing, nothing), a match 4,670 (two orders of eleven numbers, their first
    // landings read and carried into what rests, the price held to the resting order's limit). Build BIRTH: a match
    // 4,614, the script 56 bytes less; then a placement 2,111, the order's seed, and a match 4,681, two orders of twelve
    // numbers, each side's birth of its order's seed and landing chained into what rests.)
    assert_eq!(sizes, [1_670, 3_923, 1_372, 1_409]);
    // At the scripts' least: a position and two rests of a note's least each.
    let lo = order(&t, xk(&w.a), LONG, 2, P10 / 10_000, NOTE_MIN, 0);
    let so = order(&t, xk(&w.b), SHORT, 2, P10 / 10_000, NOTE_MIN, 0);
    let (l, s) = (live(&w, lo, NOTE_MIN + NOTE_MIN / 2, 604), live(&w, so, NOTE_MIN + NOTE_MIN / 2, 605));
    let m = kpf_protocol::bilateral::bilateral_match(&t, &l.s, l.value as i64, &s.s, s.value as i64, SC, P10 / 10_000).expect("the model takes it");
    assert!(matches!((m.long, m.short), (BilateralRest::Order(_, a), BilateralRest::Order(_, b)) if a == NOTE_MIN && b == NOTE_MIN) && m.position.pot() == NOTE_MIN);
    let r = tb::bilateral_match(&w.lib, &t, &l, &s, &w.script("KpfOrderMatch"), SC, P10 / 10_000, w.payer(&w.f, &coin(&w, &w.f, 64)));
    let why = r.err().expect("three outputs of a note's least under ids are more storage mass than a block takes").to_string();
    println!("at the scripts' least: {}", why.chars().take(160).collect::<String>());
}
