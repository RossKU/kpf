//! Review T28 at the engine: bilateral positions, step 1 (docs/DESIGN-BILATERAL-STEP1.md; its section 10 holds).
//! Independent of `bilateral_step1.rs`: its own generators and seeds, its own forced transactions. Each test says
//! whether it shows the scripts sound or documents a defect as it stands.

use kaspa_consensus_core::hashing::sighash::{calc_schnorr_signature_hash, SigHashReusedValuesUnsync};
use kaspa_consensus_core::hashing::sighash_type::{SigHashType, SIG_HASH_ALL, SIG_HASH_ANY_ONE_CAN_PAY, SIG_HASH_NONE, SIG_HASH_SINGLE};
use kaspa_consensus_core::tx::{CovenantBinding, MutableTransaction, Transaction, TransactionId, TransactionOutpoint, TransactionOutput, UtxoEntry};
use kaspa_consensus_core::Hash;
use kpf_protocol::cross::{XTerms, MARGIN_MAX, SIDE_A};
use kpf_protocol::oracle_build::{OBuilt, OLive, OPlan, OSigned};
use kpf_protocol::state::{sm8, LONG, SHORT};
use kpf_protocol::thin_build::{hash_spk, Anchor, LibScript, Payer};
use kpf_protocol::bilateral::*;
use kpf_protocol::bilateral_build::{self as tb, code_of, bilateral_lib_genesis, bilateral_lib_scripts, bilateral_match_as};
use kpf_protocol::tx::{bv, iv, Arg, KeySet, KeyUtxo, MIN_FEE_RATE};
use secp256k1::{Keypair, Message, Secp256k1, SecretKey};
use silverscript_abi::{ArtifactValue, TypeArtifact};

const KAS: i64 = 100_000_000;
const SC: i64 = 100_000_000;
const P10: i64 = 1_000_000_000;

fn kp(seed: u8) -> Keypair {
    Keypair::from_secret_key(&Secp256k1::new(), &SecretKey::from_slice(&[seed; 32]).expect("a secret key"))
}
fn xk(k: &Keypair) -> [u8; 32] {
    k.x_only_public_key().0.serialize()
}
fn op(n: u32) -> TransactionOutpoint {
    let mut b = [0u8; 32];
    b[..4].copy_from_slice(&n.to_le_bytes());
    b[31] = 0x28;
    TransactionOutpoint { transaction_id: TransactionId::from_bytes(b), index: 0 }
}
fn fund(key: [u8; 32], n: u32, daa: u64) -> KeyUtxo {
    KeyUtxo { outpoint: op(50_000 + n), amount: 10_000 * KAS as u64, daa, key }
}

struct W {
    a: Keypair,
    b: Keypair,
    f: Keypair,
    keys: KeySet,
    lib: [u8; 32],
    scripts: Vec<LibScript>,
    rid: Hash,
}
impl W {
    fn script(&self, name: &str) -> LibScript {
        self.scripts.iter().find(|s| s.s == name).cloned().unwrap_or_else(|| panic!("{name}"))
    }
    fn payer<'a>(&self, funds: &'a [KeyUtxo]) -> Payer<'a> {
        Payer { funds, change_to: xk(&self.f), rate: MIN_FEE_RATE }
    }
}
fn world() -> W {
    let (a, b, c, f) = (kp(11), kp(12), kp(13), kp(19));
    let mut keys = KeySet::new();
    for k in [&a, &b, &c, &f] {
        keys.add_keypair(*k);
    }
    let funds = vec![fund(xk(&f), 1, 6_000)];
    // (A library of the twenty-eight of a reserve on either side too: 1,375 KAS at 11 KAS a copy.)
    let funds: Vec<kpf_protocol::tx::KeyUtxo> = funds.iter().map(|u| kpf_protocol::tx::KeyUtxo { amount: 2_000 * 100_000_000, ..u.clone() }).collect();
    let (g, lib) = bilateral_lib_genesis(1, 11 * KAS as u64, None, Payer { funds: &funds, change_to: xk(&f), rate: MIN_FEE_RATE }).expect("genesis");
    let gs = g.sign(&keys).expect("genesis signed");
    let scripts = bilateral_lib_scripts(&gs.tx, 6_000);
    W { a, b, f, keys, lib, scripts, rid: Hash::from_bytes([0x61; 32]) }
}
fn terms(mmr: i64, late: i64) -> XTerms {
    XTerms { term: 6_048_000, mmr_bps: mmr, g_bps: 50, liq_fee_bps: 50, keeper_fee_min: 10_000_000, carrier: 20_000_000, idle_daa: 864_000, grace_daa: 100, late_daa: late, quiet_daa: 20 }
}
fn tpl() -> BilateralTerms {
    BilateralTerms { t: terms(500, 100), market: [0xd1; 32], committee: [0xd2; 32], scale: SC, price_max: 100_000_000_000_000, dispute_period: 600, bond_bps: 1_000 }
}
fn order(t: &BilateralTerms, owner: [u8; 32], way: i64, left: i64, limit: i64, margin: i64, tip: i64) -> BilateralOrder {
    BilateralOrder { tpl: t.hash(), owner, direction: way, left, price: limit, margin, tip, counter_margin: 0, margin_cap: 0, min_fill: 0, expiry: 0, fee: 0, first: 0, seed: [0; 8] }
}
fn live<T>(w: &W, s: T, value: i64, n: u32) -> OLive<T> {
    OLive { s, value: value as u64, id: Some(w.rid), op: op(n), daa: 6_000 }
}

#[derive(Debug)]
enum No {
    Builder(String),
    Engine(Vec<usize>, Vec<String>),
}
fn run(b: &OBuilt, keys: &KeySet) -> Result<OSigned, No> {
    let sg = b.sign(keys).map_err(|e| No::Builder(e.to_string()))?;
    verdict(&sg.tx, &sg.entries).map(|_| sg)
}
fn verdict(tx: &Transaction, entries: &[UtxoEntry]) -> Result<(), No> {
    let v = kpf_protocol::verify::verify(tx, entries);
    if v.is_ok() {
        Ok(())
    } else {
        Err(No::Engine((0..tx.inputs.len()).filter(|i| !v.input_ok(*i)).collect(), v.tx_errors.clone()))
    }
}
fn ok(what: &str, b: &OBuilt, keys: &KeySet) -> OSigned {
    run(b, keys).unwrap_or_else(|e| panic!("{what}: {e:?}"))
}
fn refused_at(what: &str, b: &OBuilt, keys: &KeySet, i: usize) {
    match run(b, keys) {
        Err(No::Engine(inputs, tx)) => {
            let other: Vec<&String> = tx.iter().filter(|e| !e.starts_with("mass exceeds block limits")).collect();
            assert!(other.is_empty(), "{what}: refused for a reason that is no script's: {tx:?}");
            assert!(inputs.contains(&i), "{what}: refused, but not by input {i}: {inputs:?}");
        }
        Err(No::Builder(m)) => panic!("{what}: the builder refused it: {m}"),
        Ok(_) => panic!("{what}: ACCEPTED"),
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
fn set_spk(b: &OBuilt, i: usize, spk: kaspa_consensus_core::tx::ScriptPublicKey) -> OBuilt {
    let mut c = b.clone();
    c.tx.outputs[i].script_public_key = spk;
    c
}
fn set_value(b: &OBuilt, i: usize, v: u64) -> OBuilt {
    let mut c = b.clone();
    c.tx.outputs[i].value = v;
    c
}

struct Xs(u64);
impl Xs {
    fn next(&mut self) -> u64 {
        // splitmix64: another generator than the builder's xorshift.
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }
    fn below(&mut self, n: i64) -> i64 {
        (self.next() % n.max(1) as u64) as i64
    }
    fn range(&mut self, lo: i64, hi: i64) -> i64 {
        lo + self.below(hi - lo + 1)
    }
    fn one_in(&mut self, n: u64) -> bool {
        self.next() % n == 0
    }
}

/// A side's birth as the match computes it: the first 8 bytes of `blake2b` of the seed and the landing, each a pushed
/// number of 8 bytes.
fn born_at(seed: &[u8; 8], landing: i64) -> Birth {
    kpf_protocol::committee::blake2b(&[&[0x08u8][..], &seed[..], &[0x08], &landing.to_le_bytes()].concat())[..8].try_into().unwrap()
}

/// What KpfOrderMatch writes of two orders, whatever it refuses (computed here independently of the model's code).
fn raw(t: &BilateralTerms, l: &BilateralOrder, lv: i64, s: &BilateralOrder, sv: i64, n: i64, x: i64) -> BilateralMatched {
    let sh = |v: i64, left: i64| (v / left) * n + ((v % left) * n) / left;
    let (am, lf, bm, sf) = (sh(l.margin, l.left), sh(l.tip, l.left), sh(s.margin, s.left), sh(s.tip, s.left));
    let sc = t.scale;
    let wv = (n / sc) * x + (n % sc) * (x / sc) + ((n % sc) * (x % sc)) / sc;
    let up = |r: i64| (wv / 10_000) * r + ((wv % 10_000) * r + 9_999) / 10_000;
    let (qa, qb) = (l.counter_margin.max(t.t.mmr_bps), s.counter_margin.max(t.t.mmr_bps));
    let (ca, cb) = (up(qa), up(qb));
    let position = Bilateral { t: t.t, legs: vec![t.leg(n, x)], a_key: l.owner, b_key: s.owner, a_margin: am, b_margin: bm, cooldown: 0, dispute_period: t.dispute_period, bond_bps: t.bond_bps, a_counter_margin: ca, b_counter_margin: cb, birth: [born_at(&l.seed, 6_000), born_at(&s.seed, 6_000)], count: 1, a_cooldown: 0, b_cooldown: 0, fees: vec![] };
    let rest = |o: &BilateralOrder, v: i64, m: i64, f: i64| {
        if o.left - n > 0 {
            // (What rests carries its order's first landing, and its side's birth as its seed: both landed at 6,000. Review
            // IR20-1; docs/DESIGN-LAYOUT-W3.md, "As built, build BIRTH".)
            BilateralRest::Order(BilateralOrder { left: o.left - n, margin: o.margin - m, tip: o.tip - f, first: if o.first > 0 { o.first } else { 6_000 }, seed: born_at(&o.seed, 6_000), ..*o }, v - m - f)
        } else if v - m - f >= PAY_MIN {
            BilateralRest::Back(v - m - f)
        } else {
            BilateralRest::Nothing
        }
    };
    BilateralMatched { position, tips: lf + sf, long: rest(l, lv, am, lf), short: rest(s, sv, bm, sf) }
}

fn forced(w: &W, tbytes: &[u8], l: &OLive<BilateralOrder>, s: &OLive<BilateralOrder>, n: i64, x: i64, m: &BilateralMatched) -> Result<OBuilt, String> {
    let c = vec![fund(xk(&w.f), 7, 6_000)];
    // (The match writes each side's time as the later landing of the two orders, made even: docs/DESIGN-EXIT-ONE.md, 2.2 (E);
    // and each side's birth of its order's seed and landing: docs/DESIGN-LAYOUT-W3.md, "As built, build BIRTH".)
    let m = m.clone().born([l.s.seed, s.s.seed], [l.daa as i64, s.daa as i64]);
    let m = BilateralMatched { position: m.position.stamped(kpf_protocol::bilateral::match_stamp(l.daa, s.daa)), ..m };
    bilateral_match_as(&w.lib, tbytes, l, s, &w.script("KpfOrderMatch"), n, x, &m, w.payer(&c)).map_err(|e| e.to_string())
}

/// A field of an order set out of its range, at its edge plus or minus one (S2: a forged order).
fn forge(o: &BilateralOrder, r: &mut Xs) -> BilateralOrder {
    let mut x = *o;
    match r.below(9) {
        0 => x.left = 2_000_000_001,
        1 => x.price = 0,
        2 => x.margin = 0,
        3 => x.tip = -1,
        4 => x.counter_margin = 10_001,
        5 => x.margin_cap = 10_001,
        6 => x.min_fill = -1,
        7 => x.min_fill = 2_000_000_001,
        _ => x.expiry = if r.one_in(2) { -1 } else { 500_000_000_000 },
    }
    x
}

/// T28 (sound): 2,000 random matches of another generator than the builder's, at the engine against the model:
/// forged orders (every range a placement asks, one at a time), units above a left with the surplus to pay for it,
/// prices outside each limit, templates at and past each range, self-matches. The script takes exactly what the
/// model takes; of what is taken, the position, the rests and the paybacks are the model's, and each a sompi short
/// is refused.
#[test]
fn t28_match_random() {
    let w = world();
    let mut r = Xs(0x7428_0001_dead_beef);
    let (mut taken, mut refused, mut unbuilt, mut skipped) = (0, 0, 0, 0);
    for i in 0..2_000u32 {
        let scale = [1, 1_000, SC, 1_000_000_000][r.below(4) as usize];
        let pm = [10_000, 10_000_000_000, 100_000_000_000_000][r.below(3) as usize];
        let mmr = if r.one_in(15) { [0, 10_001][r.below(2) as usize] } else { [1, 500, 2_500, 10_000][r.below(4) as usize] };
        let dispute = if r.one_in(20) { [0, 864_001][r.below(2) as usize] } else { r.range(1, 864_000) };
        let bond = if r.one_in(20) { [0, 10_001][r.below(2) as usize] } else { r.range(1, 10_000) };
        let t = BilateralTerms { t: terms(mmr, r.range(0, 1_000)), scale, price_max: pm, dispute_period: dispute, bond_bps: bond, ..tpl() };
        let span = if r.one_in(4) { 2_000_000_000 } else { 50 * scale.min(1_000_000) };
        let ll = r.range(1, span);
        let span = if r.one_in(4) { 2_000_000_000 } else { 50 * scale.min(1_000_000) };
        let sl = r.range(1, span);
        let over = r.one_in(10);
        let n = if over { ll.min(sl) + r.range(1, 3) } else if r.one_in(3) { ll.min(sl) } else { r.range(1, ll.min(sl)) };
        let x = if r.one_in(25) { pm + 1 } else { r.range(1, pm) };
        // (The price is the resting order's limit, the long's at one DAA score: review IR20-1 and IR20-3. Now and then
        // another limit, which both refuse.)
        let lp = if r.one_in(15) { (x - 1).max(1) } else if r.one_in(8) { r.range(x, pm.max(x) + 5) } else { x };
        let sp = if r.one_in(15) { x + 1 } else { r.range(1, x) };
        let wn = if t.leg_ok(n) { worth(n, x, scale) } else { 0 };
        let la = if r.one_in(2) { 0 } else { r.range(0, 10_000) };
        let sa = if r.one_in(2) { 0 } else { r.range(0, 10_000) };
        let lkeep = if r.one_in(6) { r.range(0, sa.max(mmr.clamp(0, 10_000))) } else { 10_000 };
        let skeep = if r.one_in(6) { r.range(0, la.max(mmr.clamp(0, 10_000))) } else { 10_000 };
        // Each side brings about what the other asks of n units (scaled to its whole left), sometimes less.
        let bring = |ask: i64, left: i64, r: &mut Xs| {
            let c = counter_margin(wn, ask, mmr.clamp(1, 10_000)) as i128;
            let m = (c * left as i128 / n.max(1) as i128) * r.range(60, 220) as i128 / 100;
            (m as i64).clamp(KAS / 2, MARGIN_MAX / 8)
        };
        let (lm, sm) = (bring(sa, ll, &mut r), bring(la, sl, &mut r));
        let (lt, st) = (r.below(2 * KAS), r.below(2 * KAS));
        let lleast = if r.one_in(2) { 0 } else { r.range(1, ll) };
        let sleast = if r.one_in(2) { 0 } else { r.range(1, sl) };
        let lend = if r.one_in(3) { r.range(1, 499_999_999_999) } else { 0 };
        let mut lo = BilateralOrder { tpl: t.hash(), owner: xk(&w.a), direction: LONG, left: ll, price: lp, margin: lm, tip: lt, counter_margin: la, margin_cap: lkeep, min_fill: lleast, expiry: lend, fee: 0, first: 0, seed: [0; 8] };
        let mut so = BilateralOrder { tpl: t.hash(), owner: if r.one_in(40) { xk(&w.a) } else { xk(&w.b) }, direction: SHORT, left: sl, price: sp, margin: sm, tip: st, counter_margin: sa, margin_cap: skeep, min_fill: sleast, expiry: 0, fee: 0, first: 0, seed: [0; 8] };
        if r.one_in(10) {
            lo = forge(&lo, &mut r);
        }
        if r.one_in(10) {
            so = forge(&so, &mut r);
        }
        let extra = |r: &mut Xs| [0, PAY_MIN - 1, PAY_MIN, r.below(10 * KAS)][r.below(4) as usize];
        // What each order holds: its margin and tip and an extra, and where n is above its left, the shares of n.
        let hold = |o: &BilateralOrder, e: i64| {
            let base = o.margin.max(0) + o.tip.max(0) + e;
            if n > o.left && o.left > 0 {
                base.max(share(o.margin, n, o.left) + share(o.tip, n, o.left) + e)
            } else {
                base
            }
        };
        let (lv, sv) = (hold(&lo, extra(&mut r)), hold(&so, extra(&mut r)));
        let (l, s) = (live(&w, lo, lv, 2_000 + 2 * i), live(&w, so, sv, 2_001 + 2 * i));
        let model = kpf_protocol::bilateral::bilateral_match_at(&t, &l.s, lv, &s.s, sv, n, x, [l.daa as i64, s.daa as i64]);
        // What cannot be written as a transaction (an amount below nothing, a worth not computed): the model refuses.
        let computable = t.leg_ok(n) && n > 0 && l.s.left > 0 && s.s.left > 0 && x <= pm + 1;
        if !computable {
            assert!(model.is_err(), "case {i}: the model takes what is not computed");
            skipped += 1;
            continue;
        }
        let m = raw(&t, &l.s, lv, &s.s, sv, n, x);
        let neg = |q: &BilateralRest| matches!(q, BilateralRest::Order(_, v) if *v < 0);
        if m.position.pot() <= 0 || m.position.a_margin < 0 || m.position.b_margin < 0 || neg(&m.long) || neg(&m.short) {
            assert!(model.is_err(), "case {i}: the model takes what writes a negative amount");
            skipped += 1;
            continue;
        }
        let b = match forced(&w, &t.bytes(), &l, &s, n, x, &m) {
            Ok(b) => b,
            Err(_) => {
                unbuilt += 1;
                continue;
            }
        };
        match (&model, run(&b, &w.keys)) {
            (Ok(mm), Ok(sg)) => {
                assert_eq!(mm, &m, "case {i}: the model writes what the script asks");
                taken += 1;
                // A sompi short anywhere an owner is paid or kept: refused by the match.
                let find = |h: &[u8; 32]| sg.tx.outputs.iter().position(|o| o.script_public_key == hash_spk(&w.lib, h)).expect("written");
                let mut shorts = vec![find(&mm.clone().born([l.s.seed, s.s.seed], [l.daa as i64, s.daa as i64]).position.stamped(kpf_protocol::bilateral::match_stamp(l.daa, s.daa)).hash())];
                for q in [&mm.long, &mm.short] {
                    if let BilateralRest::Order(o, _) = q {
                        shorts.push(find(&o.hash()));
                    }
                }
                if let BilateralRest::Back(_) = mm.long {
                    shorts.push(0);
                }
                if let BilateralRest::Back(_) = mm.short {
                    shorts.push(1);
                }
                for at in shorts {
                    refused_at(&format!("case {i}: output {at} a sompi short"), &set_value(&b, at, b.tx.outputs[at].value - 1), &w.keys, 2);
                }
            }
            (Err(_), Err(No::Engine(f, tx))) => {
                assert!(f.contains(&2), "case {i}: refused, but not by the match: {f:?} {tx:?}");
                refused += 1;
            }
            (_, Err(No::Builder(_))) => unbuilt += 1,
            (Ok(_), Err(e)) => panic!("case {i}: the model takes it and the script refuses: {e:?}"),
            (Err(e), Ok(_)) => panic!("case {i}: the model refuses it ({e}) and the SCRIPT TAKES IT"),
        }
    }
    println!("T28 matches: {taken} taken, {refused} refused by both, {unbuilt} not built (storage), {skipped} not computable (model refuses)");
    assert!(taken >= 250 && refused >= 250, "{taken} taken, {refused} refused");
}

/// T28 (sound): units above what an order has left, the order holding enough besides to pay the shares: only
/// `n <= sl` (or `n <= ll`) refuses. (`bilateral_match_units` shows "above what the short has left" with a short that
/// cannot pay the shares, so `sv >= 0` refuses there and the row itself is not shown.)
#[test]
fn t28_units_above_left() {
    let w = world();
    let t = tpl();
    let l = live(&w, order(&t, xk(&w.a), LONG, 12 * SC, P10, 30 * KAS, 0), 30 * KAS, 3_001);
    let s = live(&w, order(&t, xk(&w.b), SHORT, 10 * SC, P10, 20 * KAS, 0), 30 * KAS, 3_002);
    let n = 11 * SC;
    assert!(kpf_protocol::bilateral::bilateral_match(&t, &l.s, l.value as i64, &s.s, s.value as i64, n, P10).is_err());
    let m = raw(&t, &l.s, l.value as i64, &s.s, s.value as i64, n, P10);
    assert_eq!(m.position.b_margin, 22 * KAS, "the short would bring 22 KAS of margin for 11 units it never ordered");
    assert!(matches!(m.short, BilateralRest::Back(v) if v == 8 * KAS), "and hold enough to pay it: sv >= 0");
    refused_at("11 units of a short of 10, paid for by its surplus", &forced(&w, &t.bytes(), &l, &s, n, P10, &m).expect("built"), &w.keys, 2);
    // The long the same way.
    let l2 = live(&w, order(&t, xk(&w.a), LONG, 10 * SC, P10, 20 * KAS, 0), 30 * KAS, 3_003);
    let s2 = live(&w, order(&t, xk(&w.b), SHORT, 12 * SC, P10, 30 * KAS, 0), 30 * KAS, 3_004);
    let m2 = raw(&t, &l2.s, l2.value as i64, &s2.s, s2.value as i64, n, P10);
    refused_at("11 units of a long of 10, paid for by its surplus", &forced(&w, &t.bytes(), &l2, &s2, n, P10, &m2).expect("built"), &w.keys, 2);
}

/// T28 (sound): the short's keep (`qa <= kb`), which `bilateral_match_keep` does not vary: the long asks 7 %, the short
/// keeps 6 %. Refused by the model and the script; at a keep of 7 % taken.
#[test]
fn t28_short_keep() {
    let w = world();
    let t = tpl();
    for (keep, takes) in [(600, false), (699, false), (700, true), (0, false)] {
        let l = live(&w, BilateralOrder { counter_margin: 700, ..order(&t, xk(&w.a), LONG, 10 * SC, P10, 20 * KAS, 0) }, 20 * KAS, 3_010);
        let s = live(&w, BilateralOrder { margin_cap: keep, ..order(&t, xk(&w.b), SHORT, 10 * SC, P10, 20 * KAS, 0) }, 20 * KAS, 3_011);
        let model = kpf_protocol::bilateral::bilateral_match(&t, &l.s, l.value as i64, &s.s, s.value as i64, 10 * SC, P10);
        assert_eq!(model.is_ok(), takes, "the model, a keep of {keep}");
        let m = raw(&t, &l.s, l.value as i64, &s.s, s.value as i64, 10 * SC, P10);
        let b = forced(&w, &t.bytes(), &l, &s, 10 * SC, P10, &m).expect("built");
        if takes {
            ok("the short keeps what the long asks", &b, &w.keys);
        } else {
            refused_at(&format!("the short keeps {keep}"), &b, &w.keys, 2);
        }
    }
}

/// T28 (sound): 1,000 parts of one unit each, at the engine, of a long order whose margin and tip do not divide:
/// every part is taken, the shares of margin and tip sum to what the order brought, to the sompi, and the extra it
/// held goes back to its owner at the last part. Rounding moves no sompi between owners or to a sender.
#[test]
fn t28_thousand_parts() {
    let w = world();
    let t = BilateralTerms { scale: 1, ..tpl() };
    let parts = 1_000i64;
    let lm = parts * KAS + 999;
    let lt = 3 * KAS + 997;
    let extra = KAS / 3;
    let lo = order(&t, xk(&w.a), LONG, parts, KAS, lm, lt);
    let mut long = live(&w, lo, lm + lt + extra, 4_000);
    let (mut sum_m, mut sum_t, mut back) = (0i64, 0i64, 0i64);
    for i in 0..parts {
        let so = order(&t, xk(&w.b), SHORT, 1, KAS, KAS, 0);
        let short = live(&w, so, KAS, 4_001 + i as u32);
        let c = vec![fund(xk(&w.f), 9, 6_000)];
        let (b, m) = tb::bilateral_match(&w.lib, &t, &long, &short, &w.script("KpfOrderMatch"), 1, KAS, w.payer(&c)).unwrap_or_else(|e| panic!("part {i}: {e}"));
        let sg = ok(&format!("part {i}"), &b, &w.keys);
        sum_m += m.position.a_margin;
        sum_t += share(long.s.tip, 1, long.s.left);
        match m.long {
            BilateralRest::Order(o, v) => {
                let at = sg.tx.outputs.iter().position(|q| q.script_public_key == hash_spk(&w.lib, &o.hash())).expect("the rest");
                long = OLive { s: o, value: v as u64, id: Some(w.rid), op: TransactionOutpoint { transaction_id: sg.tx.id(), index: at as u32 }, daa: 6_100 };
            }
            BilateralRest::Back(v) => back = v,
            BilateralRest::Nothing => panic!("part {i}: the extra was the owner's"),
        }
    }
    assert_eq!((sum_m, sum_t, back), (lm, lt, extra), "margin, tip and extra, to the sompi");
}

// ------------------------------------------------------------------------------------------------ additions

/// What KpfBiDeposit writes, whatever it refuses.
fn raw_added(a: &Bilateral, side: i64, delta: i64, landed: i64) -> Bilateral {
    let mut n = a.clone();
    if side == 1 {
        n.a_margin = a.a_margin.saturating_add(delta);
    } else {
        n.b_margin = a.b_margin.saturating_add(delta);
    }
    n.cooldown = a.cooldown.max(landed.saturating_add(a.t.late_daa));
    n
}

/// T28 (sound): 300 random additions at the engine against `Bilateral::added`: positions as a match writes them and
/// forged ones (any margins, times and max delay under the id), sides 0 to 3, amounts about a note's least and
/// MARGIN_MAX, the input shown landing before, at and after the position cooldown. The script takes exactly what the
/// model takes, and writes the model's state.
#[test]
fn t28_add_random() {
    let w = world();
    let mut r = Xs(0x7428_0002_feed_f00d);
    let (mut taken, mut refused) = (0, 0);
    let base_t = tpl();
    for i in 0..300u32 {
        let late = r.range(0, 5_000);
        let t = BilateralTerms { t: terms(500, late), ..base_t };
        let (am, bm) = if r.one_in(5) { (MARGIN_MAX - r.below(3 * KAS), r.range(0, 50 * KAS)) } else { (r.range(KAS, 50 * KAS), r.range(KAS, 50 * KAS)) };
        let at_will = if r.one_in(3) { 0 } else { r.range(0, 20_000) };
        let a = Bilateral { t: t.t, legs: vec![t.leg(10 * SC, P10)], a_key: xk(&w.a), b_key: xk(&w.b), a_margin: am, b_margin: bm, cooldown: at_will, dispute_period: 600, bond_bps: 1_000, a_counter_margin: 5 * KAS, b_counter_margin: 5 * KAS, birth: [[0; 8]; 2], count: 1, a_cooldown: 0, b_cooldown: 0, fees: vec![] };
        let landed = r.range(1_000, 20_000) as u64;
        let value = (am.min(100 * KAS) + bm) as u64;
        let pos = OLive { s: a.clone(), value, id: Some(w.rid), op: op(5_000 + i), daa: landed };
        let side = [1, 2, 1, 2, 0, 3][r.below(6) as usize];
        let delta = [NOTE_MIN - 1, NOTE_MIN, r.range(NOTE_MIN, 20 * KAS), 1, KAS][r.below(5) as usize];
        let f_landed = match r.below(3) {
            0 => at_will - 1,
            1 => at_will,
            _ => at_will + r.range(1, 1_000),
        }
        .max(0);
        let model = a.added(side, delta, landed as i64, f_landed);
        // Built as valid (side 1, a note's least, a coin far in the future), then made the case.
        let base = OLive { s: Bilateral { a_margin: 0, ..a.clone() }, ..pos.clone() };
        let c = vec![fund(xk(&w.f), 30 + (i % 7), 1_000_000_000)];
        let (b0, _) = tb::bilateral_deposit(&w.lib, &base, &w.script("KpfBiDeposit"), SIDE_A, NOTE_MIN, w.payer(&c)).expect("a valid addition");
        // The position as it is: its state, its arguments.
        let mut b = b0.clone();
        b.entries[0] = UtxoEntry::new(value, hash_spk(&w.lib, &a.hash()), landed, false, Some(w.rid));
        if let OPlan::Contract { redeem, .. } = &mut b.plans[0] {
            *redeem = kpf_protocol::thin_artifacts::kit().object(&w.lib, &a.hash());
        }
        b = with_arg(&b, 1, 3, bv(&a.fixed_hash()));
        b = with_arg(&b, 1, 4, bv(&a.moving()));
        b = with_arg(&b, 1, 5, iv(side));
        b = with_arg(&b, 1, 6, iv(delta));
        b.entries[2] = UtxoEntry::new(b.entries[2].amount, b.entries[2].script_public_key.clone(), f_landed as u64, false, None);
        let next = raw_added(&a, side, delta, landed as i64);
        b = set_spk(&b, 0, hash_spk(&w.lib, &next.hash()));
        b = set_value(&b, 0, value + delta.max(0) as u64);
        match (&model, run(&b, &w.keys)) {
            (Ok(m), Ok(_)) => {
                assert_eq!(m, &next, "case {i}: the model writes what the script asks");
                taken += 1;
                refused_at(&format!("case {i}: a sompi short"), &set_value(&b, 0, value + delta as u64 - 1), &w.keys, 1);
            }
            (Err(_), Err(No::Engine(f, _))) => {
                assert!(f.contains(&1), "case {i}: refused, but not by the addition");
                refused += 1;
            }
            (_, Err(No::Builder(m))) => panic!("case {i}: not built: {m}"),
            (Ok(_), Err(e)) => panic!("case {i}: the model takes it and the script refuses: {e:?}"),
            (Err(e), Ok(_)) => panic!("case {i}: the model refuses it ({e}) and the SCRIPT TAKES IT"),
        }
    }
    println!("T28 additions: {taken} taken, {refused} refused by both");
    assert!(taken >= 60 && refused >= 60);
}

// ------------------------------------------------------------------------------------------------ ends

/// The order at input 0 of `b` (a `KpfOrderCancel` transaction) replaced by `o` holding `value`.
fn swap_order(w: &W, b: &OBuilt, o: &BilateralOrder, value: u64) -> OBuilt {
    let mut c = b.clone();
    c.entries[0] = UtxoEntry::new(value, hash_spk(&w.lib, &o.hash()), c.entries[0].block_daa_score, false, Some(w.rid));
    if let OPlan::Contract { redeem, .. } = &mut c.plans[0] {
        *redeem = kpf_protocol::thin_artifacts::kit().object(&w.lib, &o.hash());
    }
    let mut c = with_arg(&c, 1, 3, bv(&o.tpl));
    c = with_arg(&c, 1, 4, bv(&o.owner));
    // (One book a market: the order's reserve, nothing, at 5; its eleven numbers from 6, the fee and the first landing the last.)
    for (k, v) in [o.direction, o.left, o.price, o.margin, o.tip, o.counter_margin, o.margin_cap, o.min_fill, o.expiry, o.fee, o.first].into_iter().enumerate() {
        c = with_arg(&c, 1, 6 + k, iv(v));
    }
    c
}

/// T28 (sound): 300 random ends at the engine against `BilateralOrder::ended`: orders with an end and of none, placed
/// and forged (a tip below nothing, units out of range, an end below nothing or past the times, a value below a
/// note's least), the input shown landing a block before, at and after the end, the age a DAA short and enough.
/// The owner is paid what the model says and no sompi less.
#[test]
fn t28_end_random() {
    let w = world();
    let mut r = Xs(0x7428_0003_0bad_cafe);
    let t = tpl();
    let (mut taken, mut refused) = (0, 0);
    for i in 0..300u32 {
        let span = if r.one_in(3) { 2_000_000_000 } else { 1_000 };
        let left = r.range(1, span);
        let tip = if r.one_in(3) { r.below(5 * KAS) } else { r.below(MARGIN_MAX / 4) };
        let least = [0, 1, r.range(1, left), left, left + r.range(1, 10), -5][r.below(6) as usize];
        let gtc = r.one_in(3);
        let end = if gtc { 0 } else { r.range(7_000, 1_000_000) };
        let mut o = BilateralOrder { min_fill: least, expiry: end, ..order(&t, xk(&w.a), LONG, left, P10, 20 * KAS, tip) };
        if r.one_in(8) {
            match r.below(5) {
                0 => o.tip = -r.range(1, 10),
                1 => o.left = 2_000_000_001,
                2 => o.left = 0,
                3 => o.expiry = -1,
                _ => o.expiry = 500_000_000_000,
            }
        }
        let value = [NOTE_MIN - 1, NOTE_MIN, r.range(NOTE_MIN, 30 * KAS), 25 * KAS][r.below(4) as usize];
        let landed = match r.below(3) {
            0 => o.expiry - 1,
            1 => o.expiry,
            _ => o.expiry + r.range(1, 100_000),
        }
        .max(0);
        let age = if r.one_in(3) { IDLE_DAA - 1 } else { IDLE_DAA + r.below(1_000) };
        let model = o.ended(value, landed, if o.expiry > 0 { 0 } else { age });
        // Built as valid (a placed order with an end, a coin far in the future), then made the case.
        let valid = BilateralOrder { expiry: 7_000, tip: 0, min_fill: 0, left: 10, ..o };
        let lv = live(&w, valid, 25 * KAS, 6_000 + i);
        let c = vec![fund(xk(&w.f), 40 + (i % 7), 2_000_000_000_000)];
        let (b0, _, _) = tb::bilateral_refund(&w.lib, &lv, &w.script("KpfOrderCancel"), w.payer(&c)).expect("a valid end");
        let mut b = swap_order(&w, &b0, &o, value as u64);
        b.entries[2] = UtxoEntry::new(b.entries[2].amount, b.entries[2].script_public_key.clone(), landed as u64, false, None);
        if o.expiry <= 0 {
            b = with_arg(&b, 1, 1, bv(&sm8(age)));
            b.tx.inputs[0].sequence = age.max(0) as u64;
        }
        // What the script pays the owner, whatever it refuses.
        let u = o.min_fill.max(1).min(o.left.max(1));
        let k = if o.left > 0 { ((o.tip / o.left) * u + ((o.tip % o.left) * u) / o.left).min(value - NOTE_MIN) } else { 0 };
        let to_owner = (value - k).max(0) as u64;
        b = set_value(&b, 0, to_owner);
        match (&model, run(&b, &w.keys)) {
            (Ok((own, kk)), Ok(_)) => {
                assert_eq!((*own as u64, *kk), (to_owner, k), "case {i}: the model pays what the script asks");
                taken += 1;
                refused_at(&format!("case {i}: the owner a sompi short"), &set_value(&b, 0, to_owner - 1), &w.keys, 1);
            }
            (Err(_), Err(No::Engine(f, _))) => {
                assert!(f.contains(&1) || f.contains(&0), "case {i}: refused, but not by the end or its order");
                refused += 1;
            }
            (_, Err(No::Builder(m))) => panic!("case {i}: not built: {m}"),
            (Ok(_), Err(e)) => panic!("case {i}: the model takes it and the script refuses: {e:?}"),
            (Err(e), Ok(_)) => panic!("case {i}: the model refuses it ({e}) and the SCRIPT TAKES IT"),
        }
    }
    println!("T28 ends: {taken} taken, {refused} refused by both");
    assert!(taken >= 60 && refused >= 60);
}

// ------------------------------------------------------------------------------------------------ signatures

/// Replaces, in the signature script of input `i`, the SIGHASH_ALL signature of `k` by one of another type.
fn resign(tx: &Transaction, entries: &[UtxoEntry], i: usize, k: &Keypair, ty: SigHashType) -> Transaction {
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
    // The new signature is a valid one of its type.
    secp.verify_schnorr(&sig, &Message::from_digest(h), &k.x_only_public_key().0).expect("valid");
    let mut new = sig.as_ref().to_vec();
    new.push(ty.to_u8());
    let mut tx2 = tx.clone();
    tx2.inputs[i].signature_script.splice(at + 1..at + 66, new);
    tx2
}

/// T28 (sound): real signatures of SIGHASH_NONE and SIGHASH_SINGLE, valid ones, are refused where the scripts ask
/// a signature of the whole: either side's in `KpfBiCloseBoth`, the owner's in `KpfOrderPlace` and `KpfOrderCancel.cancel`. The
/// SIGHASH_ALL one put back the same way is taken. (`bilateral_close_both` and `bilateral_place` show "not of the whole" with 64
/// bytes of 0x11, which no key signed: that fails `checkSig` whatever the type byte, and does not show the row.)
#[test]
fn t28_sighash_types() {
    let w = world();
    let t = tpl();
    let l = live(&w, order(&t, xk(&w.a), LONG, 10 * SC, P10, 20 * KAS, KAS / 10), 21 * KAS, 7_001);
    let s = live(&w, order(&t, xk(&w.b), SHORT, 10 * SC, P10, 20 * KAS, KAS / 10), 21 * KAS, 7_002);
    let m = kpf_protocol::bilateral::bilateral_match(&t, &l.s, l.value as i64, &s.s, s.value as i64, 10 * SC, P10).expect("matched");
    let pos = OLive { s: m.position.clone(), value: m.position.pot() as u64, id: Some(w.rid), op: op(7_003), daa: 6_000 };
    let c = vec![fund(xk(&w.f), 60, 6_000)];
    let both = ok("closed by both", &tb::bilateral_close_both(&w.lib, &pos, &w.script("KpfBiCloseBoth"), 25 * KAS, 15 * KAS, w.payer(&c)).expect("a close"), &w.keys);
    let anchor: Anchor = OLive { s: (), value: KAS as u64, id: Some(w.rid), op: op(7_004), daa: 6_000 };
    let ca = vec![fund(xk(&w.a), 61, 6_000)];
    let place = ok("placed", &tb::bilateral_place(&w.lib, &anchor, &w.script("KpfOrderPlace"), &l.s, Payer { funds: &ca, change_to: xk(&w.a), rate: MIN_FEE_RATE }).expect("placed"), &w.keys);
    let off = ok("taken off", &tb::bilateral_cancel(&w.lib, &l, &w.script("KpfOrderCancel"), w.payer(&c)).expect("off"), &w.keys);
    let cases: [(&str, &OSigned, &Keypair); 4] = [("KpfBiCloseBoth, A", &both, &w.a), ("KpfBiCloseBoth, B", &both, &w.b), ("KpfOrderPlace", &place, &w.a), ("KpfOrderCancel.cancel", &off, &w.a)];
    for (what, sg, k) in cases {
        let same = resign(&sg.tx, &sg.entries, 1, k, SIG_HASH_ALL);
        assert!(verdict(&same, &sg.entries).is_ok(), "{what}: SIGHASH_ALL put back is taken");
        for ty in [SIG_HASH_NONE, SIG_HASH_SINGLE, SIG_HASH_ALL | SIG_HASH_ANY_ONE_CAN_PAY] {
            let x = resign(&sg.tx, &sg.entries, 1, k, ty);
            match verdict(&x, &sg.entries) {
                Err(No::Engine(f, _)) => assert!(f.contains(&1), "{what}: refused, but not by the script"),
                other => panic!("{what}: a signature of type {} {other:?}", ty.to_u8()),
            }
        }
    }
}

// ------------------------------------------------------------------------------------------------ the tests' claims

/// T28 (documents a defect of a test, passes): `two_forms_apart`'s harness (`hand_fails`, copied here as it is)
/// reports "fails" for the RIGHT input too: `KpfBiDeposit.deposit` shown the 183 bytes and the fixed part of the very position
/// beside it. Every argument but the one shown is zero, so `slotLen` is 0 and every script stops at
/// `require(slotLen > STATE_AT + 32)` before it reads a moving part. The test's 30-odd "refused 183 bytes" (and
/// "the five, shown a position or a covered account") would pass if a script took 183 bytes.
#[test]
fn t28_forms_apart_is_vacuous() {
    let w = world();
    let t = tpl();
    let l = live(&w, order(&t, xk(&w.a), LONG, 10 * SC, P10, 20 * KAS, 0), 20 * KAS, 8_001);
    let s = live(&w, order(&t, xk(&w.b), SHORT, 10 * SC, P10, 20 * KAS, 0), 20 * KAS, 8_002);
    let a = kpf_protocol::bilateral::bilateral_match(&t, &l.s, l.value as i64, &s.s, s.value as i64, 10 * SC, P10).expect("matched").position;
    let base = kpf_protocol::thin_artifacts::base("KpfBiDeposit").expect("KpfBiDeposit");
    let e = &base.contracts.values().next().expect("one").entries["deposit"];
    let mut vals: Vec<ArtifactValue> = e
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
    vals[3] = ArtifactValue::Bytes(a.fixed_hash().to_vec());
    vals[4] = ArtifactValue::Bytes(a.moving());
    let fails = |vals: &[ArtifactValue]| {
        let (cname, _) = base.contracts.iter().next().expect("one contract");
        let mut sig = silverscript_abi::encode_contract_entry_sig_script(base, cname, "deposit", vals).expect("encoded");
        let code = code_of("KpfBiDeposit").expect("its code").to_vec();
        sig.extend(kpf_protocol::tx::push_data(&code));
        let lid = Hash::from_bytes(w.lib);
        let h = a.hash();
        let obj = kpf_protocol::thin_artifacts::kit().object(&w.lib, &h);
        let value = a.pot() as u64;
        let ins = vec![
            kaspa_consensus_core::tx::TransactionInput::new_with_compute_budget(op(1), kpf_protocol::tx::push_data(&obj), 0, 2_000),
            kaspa_consensus_core::tx::TransactionInput::new_with_compute_budget(op(2), sig, 0, 2_000),
        ];
        let entries = vec![UtxoEntry::new(value, kaspa_txscript::pay_to_script_hash_script(&obj), 6_000, false, Some(w.rid)), UtxoEntry::new(10 * KAS as u64, kaspa_txscript::pay_to_script_hash_script(&code), 6_000, false, Some(lid))];
        let outs = vec![
            TransactionOutput { value, script_public_key: hash_spk(&w.lib, &h), covenant: Some(CovenantBinding { authorizing_input: 0, covenant_id: w.rid }) },
            TransactionOutput { value: 10 * KAS as u64 + 200_000, script_public_key: kaspa_txscript::pay_to_script_hash_script(&code), covenant: Some(CovenantBinding { authorizing_input: 1, covenant_id: lid }) },
        ];
        let tx = Transaction::new(1, ins, outs, 0, Default::default(), 0, vec![]);
        kpf_protocol::verify::run_inputs(&tx, &entries, kpf_protocol::verify::Meter::Free)[1].is_err()
    };
    assert!(fails(&vals), "the harness says KpfBiDeposit refused the bilateral position it is made for");
    // With the slot's length given, the same call gets past the slot and fails later (the addition of nothing):
    // the harness never reached the moving part.
    vals[2] = ArtifactValue::Int(kpf_protocol::thin_artifacts::kit().object_len() as i64);
    assert!(fails(&vals), "and fails for the addition of nothing");
}

/// T28 (documents a disagreement, passes): `KpfOrderMatch` reads the template's numbers at their places and never its
/// push bytes, so two orders of a template whose market push is 0x21 (not a template `BilateralTerms::from_bytes`
/// reads, so none the model or the tool can match) are matched by the script, and the position's fixed part holds
/// that byte. Only orders whose owners hashed such bytes (or forged ones, S2) meet so.
#[test]
fn t28_template_push_bytes() {
    let w = world();
    let t = tpl();
    let mut tb_ = t.bytes();
    tb_[90] = 0x21;
    assert!(BilateralTerms::from_bytes(&tb_).is_err(), "no template the model reads");
    let h = kpf_protocol::committee::blake2b(&tb_);
    let l = live(&w, BilateralOrder { tpl: h, ..order(&t, xk(&w.a), LONG, 10 * SC, P10, 20 * KAS, 0) }, 20 * KAS, 9_001);
    let s = live(&w, BilateralOrder { tpl: h, ..order(&t, xk(&w.b), SHORT, 10 * SC, P10, 20 * KAS, 0) }, 20 * KAS, 9_002);
    let m = raw(&t, &l.s, l.value as i64, &s.s, s.value as i64, 10 * SC, P10);
    let m = BilateralMatched { position: m.position.stamped(kpf_protocol::bilateral::match_stamp(l.daa, s.daa)), ..m }.born([l.s.seed, s.s.seed], [l.daa as i64, s.daa as i64]);
    let b = forced(&w, &tb_, &l, &s, 10 * SC, P10, &m).expect("built");
    // The position as the script writes it: the fixed part of the template's bytes as they are.
    let leg = [tb_[90..174].to_vec(), [8u8].to_vec(), sm8(10 * SC).to_vec(), [8u8].to_vec(), sm8(1).to_vec(), [8u8].to_vec(), sm8(P10).to_vec()].concat();
    let root = kpf_protocol::committee::blake2b(&[[0u8; 32].to_vec(), leg].concat());
    let fixed = kpf_protocol::committee::blake2b(&[tb_[..90].to_vec(), vec![0x20], root.to_vec()].concat());
    let state = kpf_protocol::committee::blake2b(&[vec![0x20], fixed.to_vec(), m.position.moving()].concat());
    let ao = b.tx.outputs.iter().position(|o| o.script_public_key == hash_spk(&w.lib, &m.position.hash())).expect("the position");
    ok("matched with a template of a push byte off", &set_spk(&b, ao, hash_spk(&w.lib, &state)), &w.keys);
}

/// T28 (sound): what rests of both orders, written in the other order (the short's first), is refused.
#[test]
fn t28_rests_swapped() {
    let w = world();
    let t = tpl();
    let l = live(&w, order(&t, xk(&w.a), LONG, 10 * SC, P10, 20 * KAS, 0), 20 * KAS, 9_101);
    let s = live(&w, order(&t, xk(&w.b), SHORT, 10 * SC, P10, 20 * KAS, 0), 20 * KAS, 9_102);
    let c = vec![fund(xk(&w.f), 70, 6_000)];
    let (b, m) = tb::bilateral_match(&w.lib, &t, &l, &s, &w.script("KpfOrderMatch"), 4 * SC, P10, w.payer(&c)).expect("a part of both");
    let (BilateralRest::Order(lo, _), BilateralRest::Order(so, _)) = (m.long, m.short) else { panic!("both rest") };
    let find = |h: &[u8; 32]| b.tx.outputs.iter().position(|o| o.script_public_key == hash_spk(&w.lib, h)).expect("written");
    let (i, j) = (find(&lo.hash()), find(&so.hash()));
    let mut x = b.clone();
    x.tx.outputs.swap(i, j);
    refused_at("the rests swapped", &x, &w.keys, 2);
}
