//! The indices the scripts no longer check themselves (docs/SIZE-V23.md, decisions 141 and 142), at the engine: a match
//! of side A behind its reserve (`KpfOrderMatchBehind` beside `KpfResTakeLeg`) whose arguments are moved one at a time.
//!
//! - The match finds each take as the input `ta` (or `tb`) of the library's id (`OpCovInputIdx`): `ta` naming the
//!   match's own copy, an input past the library's, or below zero, is refused.
//! - The take finds its side's order as the input `jo` of the reserve's id: `jo` naming the other side's order, the
//!   reserve itself, an input past the id's, or below zero, is refused.
//! - An object (`KpfObject.go`) named by an input `l` that is past the transaction's inputs or below zero has no id: the
//!   engine refuses the index, as `require(l < tx.inputs.length)` did; naming itself is refused as before.
//! - A place of the match's `who` that names no input is refused (`slotOf` reads that input's signature script).

use kaspa_consensus_core::tx::{TransactionId, TransactionOutpoint};
use kaspa_consensus_core::Hash;
use kpf_protocol::bilateral::*;
use kpf_protocol::cmarket::CMarket;
use kpf_protocol::cross::XTerms;
use kpf_protocol::either::*;
use kpf_protocol::either_build::{self as eb, Behind};
use kpf_protocol::oracle_build::{OBuilt, OLive, OPlan};
use kpf_protocol::reserve::Reserve;
use kpf_protocol::thin_build::{self as thb, hash_spk, Anchor, LibScript, Payer};
use kpf_protocol::tx::{bv, iv, Arg, KeySet, KeyUtxo, MIN_FEE_RATE};
use kpf_protocol::bilateral_build as tb;
use secp256k1::{Keypair, Secp256k1, SecretKey};

const KAS: i64 = 100_000_000;
const SC: i64 = 100_000_000;
const P10: i64 = 1_000_000_000;
const CID: [u8; 32] = [0x63; 32];

fn kp(seed: u8) -> Keypair {
    Keypair::from_secret_key(&Secp256k1::new(), &SecretKey::from_slice(&[seed; 32]).expect("a secret key"))
}
fn xk(k: &Keypair) -> [u8; 32] {
    k.x_only_public_key().0.serialize()
}
fn op(n: u32) -> TransactionOutpoint {
    let mut b = [0u8; 32];
    b[..4].copy_from_slice(&n.to_le_bytes());
    b[31] = 0x6d;
    TransactionOutpoint { transaction_id: TransactionId::from_bytes(b), index: 0 }
}
fn big(who: &Keypair, n: u32, amount: u64) -> Vec<KeyUtxo> {
    vec![KeyUtxo { outpoint: op(20_000 + n), amount, daa: 6_000, key: xk(who) }]
}
fn terms() -> XTerms {
    XTerms { term: 6_048_000, mmr_bps: 500, g_bps: 50, liq_fee_bps: 50, keeper_fee_min: 10_000_000, carrier: 20_000_000, idle_daa: 864_000, grace_daa: 100, late_daa: 100, quiet_daa: 20 }
}

struct W {
    a: Keypair,
    b: Keypair,
    f: Keypair,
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
    fn payer<'a>(&self, who: &Keypair, funds: &'a [KeyUtxo]) -> Payer<'a> {
        Payer { funds, change_to: xk(who), rate: MIN_FEE_RATE }
    }
    fn tpl(&self) -> BilateralTerms {
        BilateralTerms { t: terms(), market: self.market.id(), committee: self.market.committee_id, scale: SC, price_max: self.market.p.price_max, dispute_period: 600, bond_bps: 1_000 }
    }
    fn who_of(&self, key: &[u8; 32]) -> &Keypair {
        [&self.a, &self.b, &self.f].into_iter().find(|k| xk(k) == *key).expect("a key of the world")
    }
}

fn world() -> W {
    let (a, b, f) = (kp(1), kp(2), kp(9));
    let mut keys = KeySet::new();
    for k in [&a, &b, &f] {
        keys.add_keypair(*k);
    }
    let market = CMarket::testnet(Hash::from_bytes(CID).as_bytes(), [0xc0; 32]);
    let funds = big(&f, 1, 2_000 * KAS as u64);
    let (g, lib) = tb::bilateral_lib_genesis(1, 11 * KAS as u64, None, Payer { funds: &funds, change_to: xk(&f), rate: MIN_FEE_RATE }).expect("genesis");
    let gs = g.sign(&keys).expect("genesis signed");
    let scripts = tb::bilateral_lib_scripts(&gs.tx, 6_000);
    W { a, b, f, keys, lib, scripts, oid: Hash::from_bytes([0x62; 32]), market }
}

fn find<T>(w: &W, sg: &kpf_protocol::oracle_build::OSigned, h: &[u8; 32], s: T, daa: u64) -> OLive<T> {
    let spk = hash_spk(&w.lib, h);
    let i = sg.tx.outputs.iter().position(|o| o.script_public_key == spk).expect("the object is written");
    let o = &sg.tx.outputs[i];
    OLive { s, value: o.value, id: o.covenant.map(|c| c.covenant_id), op: TransactionOutpoint { transaction_id: sg.tx.id(), index: i as u32 }, daa }
}

/// Whether the engine takes `b`, and which inputs it refuses.
fn run(b: &OBuilt, keys: &KeySet) -> (bool, Vec<usize>) {
    let sg = b.sign(keys).expect("signed");
    let v = kpf_protocol::verify::verify(&sg.tx, &sg.entries);
    (v.is_ok(), (0..sg.tx.inputs.len()).filter(|i| !v.input_ok(*i)).collect())
}

/// `b` with the argument `i` of input `input` changed to `a`.
fn with_arg(b: &OBuilt, input: usize, i: usize, a: Arg) -> OBuilt {
    let mut c = b.clone();
    match &mut c.plans[input] {
        OPlan::Contract { args, .. } => args[i] = a,
        _ => panic!("input {input} is not a script"),
    }
    c
}

fn int(v: i64) -> Arg {
    iv(v)
}

/// A reserve of A, A's order behind it and B's in the position, and their match beside A's take: the long order at
/// input 0, the short at 1, the match at 2, the reserve at 3 and the take at 4.
fn a_match(w: &W) -> OBuilt {
    let anchor: Anchor = OLive { s: (), value: KAS as u64, id: Some(w.oid), op: op(1), daa: 6_000 };
    let f = big(&w.a, 1, 400 * KAS as u64);
    let (b, r) = eb::reserve_open_bilateral(&w.lib, &anchor, &w.script("KpfResOpenBilateral"), terms(), w.tpl().committee, xk(&w.a), 300 * KAS, 1_000, w.payer(&w.a, &f)).expect("an opening");
    let sg = b.sign(&w.keys).expect("signed");
    let reserve: OLive<Reserve> = find(w, &sg, &r.hash(), r, 6_000);
    let seed = thb::reserve_seed(&anchor);
    let place = |n: u32, who: &Keypair, sid: [u8; 32], way: i64, margin: i64| -> OLive<EitherOrder> {
        let o = EitherOrder { tpl: w.tpl().hash(), owner: xk(who), sid, direction: way + TAKES_BEHIND, left: 10 * SC, price: P10, margin, tip: 0, counter_margin: 0, margin_cap: 0, min_fill: 0, expiry: 0, fee: 0, first: 0, seed: [0; 8] };
        let anchor: Anchor = OLive { s: (), value: KAS as u64, id: Some(w.oid), op: op(n), daa: 6_000 };
        let f = big(w.who_of(&o.owner), n, 1_000 * KAS as u64);
        let b = eb::place_behind(&w.lib, &anchor, &w.script("KpfOrderPlace"), &o, &w.tpl().bytes(), w.payer(w.who_of(&o.owner), &f)).expect("a placement");
        let sg = b.sign(&w.keys).expect("signed");
        find(w, &sg, &o.hash(), o, 6_000)
    };
    let long = place(2, &w.a, reserve.s.sid, 1, BEHIND_LEAST);
    let short = place(3, &w.b, NONE, 2, 20 * KAS);
    let take = w.scripts.iter().find(|s| s.s == "KpfResTakeLeg").cloned().expect("a take");
    let behind = Behind { reserve: &reserve, seed, row: 0, take: &take };
    let f = big(&w.f, 4, 1_000 * KAS as u64);
    let (b, _) = eb::match_behind(&w.lib, &w.tpl(), &long, &short, Some(&behind), None, &w.script("KpfOrderMatchBehind"), 10 * SC, P10, w.payer(&w.f, &f)).expect("a match");
    b
}

#[test]
fn the_take_is_found_among_the_librarys_inputs() {
    let w = world();
    let b = a_match(&w);
    assert_eq!(run(&b, &w.keys), (true, vec![]), "the match as built: its take the library's input 1");
    // `ta` is the match's argument 12. Input 0 of the library's id is the match's own copy, which is no take; there is
    // no input 2 of it; and no input below zero.
    for (ta, what) in [(0, "the match's own copy"), (2, "an input past the library's"), (-1, "below zero")] {
        let (ok, at) = run(&with_arg(&b, 2, 12, int(ta)), &w.keys);
        assert!(!ok && at.contains(&2), "ta {ta}, {what}: refused at the match, not {at:?}");
    }
}

#[test]
fn the_takes_order_is_found_among_the_ids_inputs() {
    let w = world();
    let b = a_match(&w);
    // `jo` is the take's argument 11: A's order is the id's input 0.
    for (jo, what) in [(1, "the other side's order"), (2, "the reserve itself"), (3, "an input past the id's"), (-1, "below zero")] {
        let (ok, at) = run(&with_arg(&b, 4, 11, int(jo)), &w.keys);
        assert!(!ok && at.contains(&4), "jo {jo}, {what}: refused at the take, not {at:?}");
    }
}

#[test]
fn an_object_named_by_no_input_is_refused() {
    let w = world();
    let b = a_match(&w);
    // The long order's object (input 0) is spent by `go(l, k)`, its argument 0 the input of the script that names it
    // (the match, input 2).
    let n = b.tx.inputs.len() as i64;
    for (l, what) in [(n, "the first index past the inputs"), (n + 100, "far past them"), (-1, "below zero"), (0, "itself")] {
        let (ok, at) = run(&with_arg(&b, 0, 0, int(l)), &w.keys);
        assert!(!ok && at.contains(&0), "l {l}, {what}: refused at the object, not {at:?}");
    }
    // A place of the match's `who` that names no input: `slotOf` reads its signature script, which is not there.
    let mut who: Vec<u8> = Vec::new();
    for p in [n + 5, 1, 1] {
        who.extend(p.to_le_bytes());
    }
    let (ok, at) = run(&with_arg(&b, 2, 0, bv(&who)), &w.keys);
    assert!(!ok && at.contains(&2), "a place past the inputs: refused at the match, not {at:?}");
}
