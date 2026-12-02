//! Review T32, at the engine: step 2 of the whole design as built at c21d184 (docs/DESIGN-STEP2-LEGS.md, its review's
//! section and "As built"), attacked by a reviewer with a generator and seeds of its own. Every script is run in the
//! rusty-kaspa engine by the builders of `two_build`; beside each verdict of the engine stands the model's (`two`) and,
//! for the gather and the net, a second reading of the script's arithmetic written here from the `.sil` alone
//! (`script_gather`, `script_net`), so that a refusal is a refusal of the rule and not of an output the test wrote.
//!
//! A test that documents a defect as it stands passes while asserting the defective behaviour; its comment names the
//! finding (T32-1 ..). Those of T32-2, T32-3 and T32-4 are turned round since the corrections (docs/DESIGN-STEP2-LEGS.md,
//! "T32's findings corrected"): each attack is kept, and now refused or undone.

use kaspa_consensus_core::hashing::sighash::{calc_schnorr_signature_hash, SigHashReusedValuesUnsync};
use kaspa_consensus_core::hashing::sighash_type::{SigHashType, SIG_HASH_ALL, SIG_HASH_ANY_ONE_CAN_PAY, SIG_HASH_NONE, SIG_HASH_SINGLE};
use kaspa_consensus_core::tx::{MutableTransaction, TransactionId, TransactionOutpoint, TransactionOutput, UtxoEntry};
use kaspa_consensus_core::Hash;
use kpf_protocol::cmarket::CMarket;
use kpf_protocol::cross::{XLeg, XTerms, MARGIN_MAX, SIDE_A, SIDE_B};
use kpf_protocol::oracle_build::{OBuilt, OLive, OPlan, OSigned};
use kpf_protocol::state::{sm8, LONG, SHORT};
use kpf_protocol::thin::leg_bytes;
use kpf_protocol::thin_build::{hash_spk, LibScript, Payer};
use kpf_protocol::two::*;
use kpf_protocol::two_build::{self as tb, code_of, two_lib_genesis, two_lib_names, two_lib_scripts};
use kpf_protocol::tx::{bv, Arg, KeySet, KeyUtxo, MIN_FEE_RATE};
use secp256k1::{Keypair, Message, Secp256k1, SecretKey};
use silverscript_abi::{ArtifactValue, TypeArtifact};

const KAS: i64 = 100_000_000;
const SC: i64 = 100_000_000;
const P10: i64 = 1_000_000_000;
const T0: i64 = 6_500;
const LANDED: u64 = 6_510;
const DISPUTED: u64 = 6_520;
const LATE: i64 = 100;
const BPS_: i64 = 10_000;

// ============================================================================ the world (as two_legs.rs builds it)

fn kp(seed: u8) -> Keypair {
    Keypair::from_secret_key(&Secp256k1::new(), &SecretKey::from_slice(&[seed; 32]).expect("a secret key"))
}
fn xk(k: &Keypair) -> [u8; 32] {
    k.x_only_public_key().0.serialize()
}
fn op(n: u32) -> TransactionOutpoint {
    let mut b = [0u8; 32];
    b[..4].copy_from_slice(&n.to_le_bytes());
    b[31] = 0x32;
    TransactionOutpoint { transaction_id: TransactionId::from_bytes(b), index: 0 }
}
fn fund_at(key: [u8; 32], n: u32, daa: u64) -> KeyUtxo {
    KeyUtxo { outpoint: op(50_000_000 + n), amount: 1_000 * KAS as u64, daa, key }
}
fn coin(who: &Keypair, n: u32) -> Vec<KeyUtxo> {
    vec![fund_at(xk(who), n, 6_000)]
}
fn terms() -> XTerms {
    XTerms { term: 6_048_000, mmr_bps: 500, g_bps: 50, liq_fee_bps: 50, keeper_fee_min: 10_000_000, carrier: 20_000_000, idle_daa: 864_000, grace_daa: 100, late_daa: LATE, quiet_daa: 20 }
}

struct W {
    a: Keypair,
    b: Keypair,
    c: Keypair,
    n: Keypair,
    f: Keypair,
    w: Keypair,
    keys: KeySet,
    lib: [u8; 32],
    scripts: Vec<LibScript>,
    oid: Hash,
    m1: CMarket,
    m2: CMarket,
}

impl W {
    fn script(&self, name: &str) -> LibScript {
        self.scripts.iter().find(|s| s.s == name).cloned().unwrap_or_else(|| panic!("{name}"))
    }
    fn payer<'a>(&self, who: &Keypair, funds: &'a [KeyUtxo]) -> Payer<'a> {
        Payer { funds, change_to: xk(who), rate: MIN_FEE_RATE }
    }
    fn tpl(&self, m: &CMarket) -> TwoTemplate {
        TwoTemplate { t: terms(), market: m.id(), committee: m.committee_id, scale: SC, price_max: m.p.price_max, dispute_daa: 600, bond_bps: 1_000 }
    }
    #[allow(clippy::too_many_arguments)]
    fn matched(&self, m: &CMarket, long: &Keypair, short: &Keypair, units: i64, x: i64, lm: i64, sm: i64, marked: bool) -> Two {
        self.matched_n(m, long, short, units * SC, x, lm, sm, marked)
    }
    /// The account a match writes of `n` base units (the model's `two_match`).
    #[allow(clippy::too_many_arguments)]
    fn matched_n(&self, m: &CMarket, long: &Keypair, short: &Keypair, n: i64, x: i64, lm: i64, sm: i64, marked: bool) -> Two {
        let t = self.tpl(m);
        let l = TwoOrder { tpl: t.hash(), owner: xk(long), way: TwoOrder::way_of(LONG, marked), left: n, limit: x, margin: lm, tip: 0, ask: 0, keep: 0, least: 0, end: 0 };
        let s = TwoOrder { owner: xk(short), way: TwoOrder::way_of(SHORT, marked), margin: sm, ..l };
        two_match(&t, &l, lm.max(NOTE_MIN), &s, sm.max(NOTE_MIN), n, x).expect("the model's match").account
    }
    fn ab(&self, units: i64, x: i64, marked: bool) -> Two {
        self.matched(&self.m1, &self.a, &self.b, units, x, 20 * KAS, 20 * KAS, marked)
    }
    fn live(&self, x: &Two, held: i64, daa: u64, n: u32) -> OLive<Two> {
        OLive { s: x.clone(), value: held as u64, id: Some(self.oid), op: op(n), daa }
    }
    fn at(&self, x: &Two, n: u32) -> OLive<Two> {
        self.live(x, x.pot(), 6_000, n)
    }
    fn who_of(&self, key: &[u8; 32]) -> &Keypair {
        [&self.a, &self.b, &self.c, &self.n, &self.f, &self.w].into_iter().find(|k| xk(k) == *key).expect("a key of the world")
    }
    fn gather(&self, x1: &OLive<Two>, x2: &OLive<Two>, both: impl Into<By>, n: u32, daa: u64) -> kpf_protocol::error::Result<(OBuilt, Two)> {
        tb::two_gather(&self.lib, x1, x2, &self.script("KpfTGather2"), both, self.payer(&self.f, &[fund_at(xk(&self.f), n, daa)]))
    }
    #[allow(clippy::too_many_arguments)]
    fn net(&self, x: &OLive<Two>, ia: usize, ib: usize, ep: i64, both: impl Into<By>, n: u32, daa: u64) -> kpf_protocol::error::Result<(OBuilt, TwoNet)> {
        tb::two_net(&self.lib, x, &self.script("KpfTNet2"), ia, ib, ep, both, self.payer(&self.f, &[fund_at(xk(&self.f), n, daa)]))
    }
    fn stated(&self, account: &OLive<Two>, st: &Stated, said: &[u8], n: u32) -> OLive<Stated> {
        let who = self.who_of(&st.claimer);
        let f = coin(who, n);
        let b = tb::two_state(&self.lib, account, &self.script("KpfTChange2"), st, said, self.payer(who, &f)).expect("a statement");
        let s = ok("a statement", &b, &self.keys);
        nth(&s, 0, *st, LANDED)
    }
}

fn world() -> W {
    let (a, b, c, n, f, w) = (kp(1), kp(2), kp(3), kp(4), kp(9), kp(5));
    let mut keys = KeySet::new();
    for k in [&a, &b, &c, &n, &f, &w] {
        keys.add_keypair(*k);
    }
    let cid = Hash::from_bytes([0x53; 32]);
    let m1 = CMarket::testnet(cid.as_bytes(), [0xc0; 32]);
    let m2 = CMarket::testnet(cid.as_bytes(), [0xc7; 32]);
    let funds = vec![fund_at(xk(&f), 1, 6_000)];
    let (g, lib) = two_lib_genesis(1, 10 * KAS as u64, None, Payer { funds: &funds, change_to: xk(&f), rate: MIN_FEE_RATE }).expect("genesis");
    let gs = g.sign(&keys).expect("genesis signed");
    let scripts = two_lib_scripts(&gs.tx, 6_000);
    W { a, b, c, n, f, w, keys, lib, scripts, oid: Hash::from_bytes([0x52; 32]), m1, m2 }
}

fn nth<T>(sg: &OSigned, i: usize, s: T, daa: u64) -> OLive<T> {
    let o = &sg.tx.outputs[i];
    OLive { s, value: o.value, id: o.covenant.map(|c| c.covenant_id), op: TransactionOutpoint { transaction_id: sg.tx.id(), index: i as u32 }, daa }
}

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
    run(b, keys).unwrap_or_else(|e| panic!("{what}: {e:?}"))
}
fn accepted(b: &OBuilt, keys: &KeySet) -> bool {
    run(b, keys).is_ok()
}
/// Refused by the engine at input `i` (a script), no transaction-level rule but mass.
fn refused_at(what: &str, b: &OBuilt, keys: &KeySet, i: usize) {
    match run(b, keys) {
        Err(No::Engine(inputs, tx)) => {
            let other: Vec<&String> = tx.iter().filter(|e| !e.starts_with("mass exceeds block limits")).collect();
            assert!(other.is_empty() && inputs.contains(&i), "{what}: refused, but not by input {i}: {inputs:?} {tx:?}");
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
fn set_spk(w: &W, b: &OBuilt, i: usize, h: &[u8; 32]) -> OBuilt {
    let mut c = b.clone();
    c.tx.outputs[i].script_public_key = hash_spk(&w.lib, h);
    c
}
fn set_value(b: &OBuilt, i: usize, v: u64) -> OBuilt {
    let mut c = b.clone();
    c.tx.outputs[i].value = v;
    c
}
fn with_daa(b: &OBuilt, at: usize, daa: u64) -> OBuilt {
    let mut c = b.clone();
    c.entries[at] = UtxoEntry::new(c.entries[at].amount, c.entries[at].script_public_key.clone(), daa, false, c.entries[at].covenant_id);
    c
}
fn swap_in(w: &W, b: &OBuilt, at: usize, h: &[u8; 32]) -> OBuilt {
    let mut b = b.clone();
    b.entries[at] = UtxoEntry::new(b.entries[at].amount, hash_spk(&w.lib, h), b.entries[at].block_daa_score, false, b.entries[at].covenant_id);
    if let OPlan::Contract { redeem, .. } = &mut b.plans[at] {
        *redeem = kpf_protocol::thin_artifacts::kit().object(&w.lib, h);
    }
    b
}

/// xorshift64*, seeded per test (seeds of this review: 0x7_32..).
struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_f491_4f6c_dd1d)
    }
    fn range(&mut self, lo: i64, hi: i64) -> i64 {
        lo + (self.next() % ((hi - lo + 1) as u64)) as i64
    }
    fn pick<T: Copy>(&mut self, v: &[T]) -> T {
        v[(self.next() % v.len() as u64) as usize]
    }
    fn one_in(&mut self, n: u64) -> bool {
        self.next() % n == 0
    }
}

fn kas(v: i64) -> f64 {
    v as f64 / KAS as f64
}
fn shown(x: &OLive<Two>) -> Shown<'_> {
    Shown { x: &x.s, held: x.value as i64, landed: x.daa as i64 }
}
fn gather_as(w: &W, x1: &OLive<Two>, x2: &OLive<Two>, out: &Two, value: u64, both: impl Into<By>, n: u32, daa: u64) -> OBuilt {
    tb::two_gather_as(&w.lib, x1, x2, &w.script("KpfTGather2"), out, value, 3, both, w.payer(&w.f, &[fund_at(xk(&w.f), n, daa)])).expect("built")
}
#[allow(clippy::too_many_arguments)]
fn net_as(w: &W, x: &OLive<Two>, ia: usize, ib: usize, ep: i64, net: &TwoNet, both: impl Into<By>, n: u32, daa: u64) -> OBuilt {
    tb::two_net_as(&w.lib, x, &w.script("KpfTNet2"), ia, ib, ep, net, 2, both, w.payer(&w.f, &[fund_at(xk(&w.f), n, daa)])).expect("built")
}

// ============================================================================ the script's arithmetic, read again

/// `KpfTNet2.worth` with the script's failure on overflow (`None`).
fn sworth(n: i64, x: i64, sc: i64) -> Option<i64> {
    if sc == 0 {
        return None;
    }
    let (q, m) = (n / sc, n % sc);
    q.checked_mul(x)?.checked_add(m.checked_mul(x / sc)?)?.checked_add(m.checked_mul(x % sc)? / sc)
}

/// What `KpfTGather2` writes of the two (lines 192-245), whatever its requires: `None` where its arithmetic fails.
fn script_gather(x1: &OLive<Two>, x2: &OLive<Two>) -> Option<Two> {
    let (a, b) = (&x1.s, &x2.s);
    let tn = a.a_key != b.a_key;
    let o = if tn { b.turned() } else { b.clone() };
    let later = |x: i64, y: i64| {
        let mut t = x.max(y);
        if t % 2 == 0 && x % 2 + y % 2 != 0 {
            t += 1;
        }
        t
    };
    let late = a.t.late_daa;
    let will = a.at_will.max(b.at_will).max((x1.daa as i64).checked_add(late.checked_mul(2)?)?).max((x2.daa as i64).checked_add(late * 2)?);
    Some(Two {
        legs: [a.legs.clone(), o.legs].concat(),
        a_margin: a.a_margin.checked_add(o.a_margin)?,
        b_margin: a.b_margin.checked_add(o.b_margin)?,
        at_will: will,
        a_cushion: a.a_cushion.checked_add(o.a_cushion)?,
        b_cushion: a.b_cushion.checked_add(o.b_cushion)?,
        a_price: 0,
        b_price: MARGIN_MAX,
        count: (a.count % MARK) + (b.count % MARK) + MARK * (a.count / MARK),
        a_time: later(a.a_time, o.a_time),
        b_time: later(a.b_time, o.b_time),
        ..a.clone()
    })
}

/// What `KpfTNet2` writes (lines 149-325), whatever its requires but those its arithmetic cannot pass.
fn script_net(x: &Two, landed: i64, ia: usize, ib: usize, ep: i64) -> Option<TwoNet> {
    let n = (x.count % MARK) as usize;
    if ib >= x.legs.len() || ia >= ib || n != x.legs.len() {
        return None;
    }
    let (la, lb) = (x.legs[ia], x.legs[ib]);
    let sc = la.scale;
    let (mut na, mut nb, d, cancel);
    if la.dir == lb.dir {
        let size = la.size.checked_add(lb.size)?;
        let w = sworth(la.size, la.entry, sc)?.checked_add(sworth(lb.size, lb.entry, sc)?)?;
        let we = sworth(size, ep, sc)?;
        na = Some(XLeg { size, entry: ep, ..la });
        nb = None;
        d = if la.dir == 2 { w - we } else { we - w };
        cancel = 0;
    } else {
        let u = la.size.min(lb.size);
        let (el, es) = if la.dir == 2 { (lb.entry, la.entry) } else { (la.entry, lb.entry) };
        let (wes, wel) = (sworth(u, es, sc)?, sworth(u, el, sc)?);
        d = wes - wel;
        cancel = wes.checked_add(wel)?;
        na = (la.size > u).then_some(XLeg { size: la.size - u, ..la });
        nb = (lb.size > u).then_some(XLeg { size: lb.size - u, ..lb });
    }
    let mut after = vec![];
    let mut wt: i64 = 0;
    for (i, l) in x.legs.iter().enumerate() {
        wt = wt.checked_add(sworth(l.size, l.entry, l.scale)?)?;
        if i == ia {
            after.extend(na.take());
        } else if i == ib {
            after.extend(nb.take());
        } else {
            after.push(*l);
        }
    }
    let (mut am, mut bm) = (x.a_margin.checked_add(d)?, x.b_margin.checked_sub(d)?);
    let will = x.at_will.max(landed.checked_add(x.t.late_daa.checked_mul(2)?)?);
    if after.is_empty() {
        if am < PAY_MIN {
            bm += am;
            am = 0;
        }
        if bm < PAY_MIN {
            am += bm;
            bm = 0;
        }
        return Some(TwoNet::Ends { pay_a: am, pay_b: bm });
    }
    let (mut ca, mut cb) = (x.a_cushion, x.b_cushion);
    if cancel > 0 {
        let k = wt / 562_949_953_421_312 + 1;
        let s = ((cancel / k).checked_mul(BPS_)?) / (wt / k);
        let cut = |c: i64| c - (c / BPS_) * s - ((c % BPS_) * s) / BPS_;
        ca = cut(ca);
        cb = cut(cb);
    }
    let (mut pa, mut pb) = (x.a_price, x.b_price);
    if after.len() == 1 {
        // (Since T32-4: a cover of whole units past the limit is the limit and one, with no product; a remainder whose
        // product with the scale passes 64 bits promises nothing, A's 0 and B's MARGIN_MAX.)
        let l = after[0];
        let z = l.size;
        if l.scale == 0 || z == 0 {
            return None;
        }
        let (top, big) = (l.price_max / l.scale, i64::MAX / l.scale);
        let past = l.price_max.checked_add(1)?;
        let mut none = false;
        let mut cover = |c: i64| -> Option<i64> {
            if c / z > top {
                return Some(past);
            }
            if c % z > big {
                none = true;
                return Some(past);
            }
            (c / z).checked_mul(l.scale)?.checked_add((c % z) * l.scale / z)
        };
        let (mut da, mut db) = (cover(ca)?, cover(cb)?);
        if l.dir == 2 {
            da = -da;
            db = -db;
        }
        pa = l.entry.checked_add(da)?.clamp(0, l.price_max);
        pb = l.entry.checked_sub(db)?.clamp(0, l.price_max);
        if none {
            (pa, pb) = (0, MARGIN_MAX);
        }
    }
    Some(TwoNet::Goes(Two { count: after.len() as i64 + MARK * (x.count / MARK), legs: after, a_margin: am, b_margin: bm, at_will: will, a_cushion: ca, b_cushion: cb, a_price: pa, b_price: pb, ..x.clone() }))
}

// ============================================================================ random accounts of this review

/// A leg of the market `m` (its head), `dir`, `size` base units at `entry`.
fn leg(w: &W, m: &CMarket, size: i64, dir: i64, entry: i64) -> XLeg {
    XLeg { size, dir, entry, ..w.tpl(m).leg(1, 1) }
}

/// An account between `ka` and `kb` written by hand, `n` legs (of market 1, or of both where `marked`), margins,
/// cushions, times and the rest drawn; the count its legs' and the mark.
fn hand_acct(w: &W, r: &mut Rng, ka: &Keypair, kb: &Keypair, n: usize, marked: bool) -> Two {
    let base = w.matched(&w.m1, ka, kb, 1, P10, 20 * KAS, 20 * KAS, marked);
    let legs: Vec<XLeg> = (0..n)
        .map(|_| {
            let m = if marked && r.one_in(2) { &w.m2 } else { &w.m1 };
            let size = match r.range(0, 9) {
                0 => r.range(1, 1_000),
                1 => r.range(1, 3) * 20 * SC,
                _ => r.range(SC / 10, 30 * SC),
            };
            leg(w, m, size, r.pick(&[LONG, SHORT]), r.range(P10 / 5, 3 * P10))
        })
        .collect();
    let mg = |r: &mut Rng| match r.range(0, 9) {
        0 => r.range(0, KAS),
        1 => MARGIN_MAX / 2 + r.range(-KAS, KAS),
        _ => r.range(NOTE_MIN, 80 * KAS),
    };
    let tm = |r: &mut Rng| if r.one_in(5) { r.pick(&[0i64, 2, 6_000, 6_001, 6_100, 6_299, 6_300, 7_001, 9_000]) } else { 0 };
    let (am, bm) = (mg(r), mg(r));
    Two {
        count: n as i64 + if marked { MARK } else { 0 },
        legs,
        a_margin: am,
        b_margin: bm,
        a_cushion: r.range(0, 15 * KAS),
        b_cushion: r.range(0, 15 * KAS),
        a_price: r.pick(&[0, P10]),
        b_price: r.pick(&[MARGIN_MAX, P10]),
        at_will: r.pick(&[0, 0, 6_100, 6_300]),
        a_time: tm(r),
        b_time: tm(r),
        ..base
    }
}

// ============================================================================ 1. the gather

/// Item 1 and 8, KpfTGather2 model against engine: 1,500 random pairs of this review's generator (hand-written
/// accounts of 1 to 6 legs, keys in place, turned, or of a third key; terms that differ; marks equal and not; one or
/// two markets; times nothing, even, odd and in the future; the time at will; held a sompi short, at and above the pot;
/// summed margins at MARGIN_MAX; a count one off; nobody's signature and both's), each built with the output the script
/// itself would write: the engine takes exactly what the model takes. Of each taken: every sompi of both in the one
/// (value, margins, cushions summed), and a sampled output a sompi or a DAA off refused.
#[test]
fn t32_gather_random() {
    let w = world();
    let mut r = Rng(0x7_3201);
    let (mut taken, mut refused, mut by_both, mut turned, mut alone) = (0, 0, 0, 0, 0);
    for i in 0..3_000u32 {
        let m1 = r.one_in(2);
        let n1 = r.range(1, 6) as usize;
        let n2 = r.range(1, (7 - n1 as i64).max(1)) as usize;
        let mut x1 = hand_acct(&w, &mut r, &w.a, &w.b, n1, m1);
        let (ka, kb) = match r.range(0, 9) {
            0 => (&w.a, &w.c),
            1 => (&w.c, &w.b),
            2..=5 => (&w.b, &w.a),
            _ => (&w.a, &w.b),
        };
        let m2 = if r.one_in(6) { !m1 } else { m1 };
        let mut x2 = hand_acct(&w, &mut r, ka, kb, n2, m2);
        // Without the mark, the second's legs mostly of the first's last leg's market (else refused).
        if !m2 && !r.one_in(5) {
            let head = *x1.legs.last().expect("a leg");
            for l in &mut x2.legs {
                *l = XLeg { size: l.size, dir: l.dir, entry: l.entry, ..head };
            }
        }
        match r.range(0, 24) {
            0 => x2.dispute_daa = 601,
            1 => x2.bond_bps = 999,
            2 => x2.t.late_daa = 101,
            3 => x1.count += 1,
            4 => x2.count += 1,
            5 => {
                x1.a_margin = MARGIN_MAX - x2.a_margin.min(MARGIN_MAX) + r.range(-1, 1);
            }
            _ => {}
        }
        let both = r.one_in(3);
        // (Since T32-2: one side's key alone, as often as nobody's.)
        let by = if both { By::Both } else if r.one_in(2) { r.pick(&[By::A, By::B]) } else { By::Nobody };
        let h1 = x1.pot() + r.pick(&[0, 0, 0, -1, KAS]);
        let h2 = x2.pot() + r.pick(&[0, 0, 0, -1, 3]);
        if h1 < 0 || h2 < 0 {
            continue;
        }
        let (l1, l2) = (w.live(&x1, h1, r.pick(&[6_000, 6_200]), 10_000 + 2 * i), w.live(&x2, h2, r.pick(&[6_000, 6_050]), 10_001 + 2 * i));
        let coin = r.pick(&[6_000u64, 6_299, 6_300, 6_400, 7_001, 9_000, 9_000, 9_000]);
        let model = Two::gather(&shown(&l1), &shown(&l2), coin as i64, by);
        let Some(out) = model.clone().ok().or_else(|| script_gather(&l1, &l2)) else { continue };
        if let Ok(m) = &model {
            assert_eq!(Some(m.clone()), script_gather(&l1, &l2), "case {i}: the model's account is the script's");
        }
        let b = gather_as(&w, &l1, &l2, &out, l1.value + l2.value, by, 20_000 + i, coin);
        let got = run(&b, &w.keys);
        assert_eq!(got.is_ok(), model.is_ok(), "case {i}: the engine {:?}, the model {:?}", got.as_ref().err(), model.as_ref().err());
        if let Ok(sg) = got {
            taken += 1;
            by_both += both as usize;
            alone += matches!(by, By::A | By::B) as usize;
            turned += (x1.a_key != x2.a_key) as usize;
            let o = if x1.a_key == x2.a_key { x2.clone() } else { x2.turned() };
            assert_eq!(sg.tx.outputs[0].value, l1.value + l2.value, "case {i}: what both held");
            assert_eq!((out.a_margin + out.b_margin, out.a_cushion, out.b_cushion), (x1.pot() + x2.pot(), x1.a_cushion + o.a_cushion, x1.b_cushion + o.b_cushion));
            // Every input's value is in an output of the id or the copy: the gatherer's change is its own coin's.
            let paid_in: u64 = sg.entries.iter().skip(3).map(|e| e.amount).sum();
            let change: u64 = sg.tx.outputs.iter().enumerate().filter(|(k, _)| *k != 0 && *k != 2).map(|(_, o)| o.value).sum();
            assert!(change <= paid_in, "case {i}: the change is no more than the funder's coins");
            if i % 5 == 0 {
                for bad in [Two { a_margin: out.a_margin + 1, b_margin: out.b_margin - 1, ..out.clone() }, Two { at_will: out.at_will - 1, ..out.clone() }, Two { a_time: out.a_time + 1, ..out.clone() }, Two { count: out.count - 1, ..out.clone() }, Two { a_cushion: out.a_cushion + 1, ..out.clone() }] {
                    refused_at(&format!("case {i}: the output changed"), &set_spk(&w, &b, 0, &bad.hash()), &w.keys, 2);
                }
                refused_at(&format!("case {i}: a sompi short"), &set_value(&b, 0, l1.value + l2.value - 1), &w.keys, 2);
            }
        } else {
            refused += 1;
        }
    }
    println!("t32_gather_random: {taken} taken ({by_both} by both, {alone} by one side alone, {turned} turned), {refused} refused, the engine as the model in each");
    assert!(alone >= 50, "{alone} taken by one side alone");
    assert!(taken >= 300 && refused >= 1_000 && by_both >= 100 && turned >= 150, "{taken} {refused} {by_both} {turned}");
}

/// Item 1: the first account shown by its last leg and the chain before it, forged; the second's legs shown out of
/// order, short of one, with a way turned that is not, or with another's: each refused at the gather's input. A gather
/// with the first and second swapped (the one account at the other slot, the other's keys) is the same account turned.
#[test]
fn t32_gather_forgeries() {
    let w = world();
    let mut r = Rng(0x7_3202);
    let mut runs = 0;
    for i in 0..60u32 {
        let n1 = r.range(2, 4) as usize;
        let n2 = r.range(2, 2) as usize;
        let mut x1 = hand_acct(&w, &mut r, &w.a, &w.b, n1, true);
        let mut x2 = hand_acct(&w, &mut r, &w.b, &w.a, n2, true);
        for x in [&mut x1, &mut x2] {
            (x.a_time, x.b_time, x.at_will, x.a_margin, x.b_margin) = (0, 0, 0, 20 * KAS, 20 * KAS);
        }
        let (l1, l2) = (w.at(&x1, 30_000 + 2 * i), w.at(&x2, 30_001 + 2 * i));
        let (good, out) = w.gather(&l1, &l2, false, 31_000 + i, 6_300).expect("a gather");
        ok("the gather", &good, &w.keys);
        // The first shown by a leg that is not its last (its first), with the chain of the rest before it.
        let others: Vec<XLeg> = x1.legs[1..].to_vec();
        refused_at("a last leg that is not the last", &with_arg(&with_arg(&good, 2, 4, bv(&leg_bytes(&x1.legs[0]))), 2, 5, bv(&chain_of([0; 32], &others))), &w.keys, 2);
        // The chain of another account before the true last leg.
        refused_at("the chain of another account", &with_arg(&good, 2, 5, bv(&chain_of([0; 32], &x2.legs[..1]))), &w.keys, 2);
        // The second's legs: swapped, one dropped, a way turned.
        let mut sw = x2.legs.clone();
        sw.swap(0, 1);
        refused_at("the second's legs out of order", &with_arg(&good, 2, 7, bv(&sw.iter().flat_map(leg_bytes).collect::<Vec<u8>>())), &w.keys, 2);
        refused_at("the second's legs short of one", &with_arg(&good, 2, 7, bv(&leg_bytes(&x2.legs[0]))), &w.keys, 2);
        let mut tw = x2.legs.clone();
        tw[0].dir = 3 - tw[0].dir;
        refused_at("a way turned that was not", &with_arg(&good, 2, 7, bv(&tw.iter().flat_map(leg_bytes).collect::<Vec<u8>>())), &w.keys, 2);
        // The one account written with the second's legs not turned.
        let unturned = Two { legs: [x1.legs.clone(), x2.legs.clone()].concat(), ..out.clone() };
        refused_at("the second's legs written unturned", &set_spk(&w, &good, 0, &unturned.hash()), &w.keys, 2);
        // The two the other way round: the same positions, the one account at the second's slot, turned.
        let (back, out2) = w.gather(&l2, &l1, false, 32_000 + i, 6_300).expect("the other way");
        ok("the other way round", &back, &w.keys);
        assert_eq!((out2.a_key, out2.b_key), (x2.a_key, x2.b_key));
        let o2 = out2.turned();
        assert_eq!((o2.a_margin, o2.b_margin, o2.a_cushion, o2.b_cushion), (out.a_margin, out.b_margin, out.a_cushion, out.b_cushion), "either order: the same two sides");
        for p in [P10 / 2, P10, 2 * P10] {
            let ps1 = vec![p; out.legs.len()];
            assert_eq!(due_at(&out, SIDE_A, &ps1), due_at(&o2, SIDE_A, &ps1), "case {i}: A's due either order at {p}");
        }
        runs += 9;
    }
    println!("t32_gather_forgeries: {runs} runs, every forgery refused at the gather");
}

/// Item 1: signatures. An account A stated on (an odd time) is gathered by both keys' signatures of the whole, or since
/// T32-2 by B's alone. A signature of any other kind (none, single, and each with only this input) reads as none (its
/// last byte is not 1): A's of another kind beside B's of the whole is B's gather alone, taken; B's of another kind
/// beside A's is A's alone, refused (A stated); where both stated, either refused. One key's signature in both places
/// refused; B's place empty refused (A's alone). On accounts never stated on, A's of another kind beside B's is B's
/// alone: taken, as nobody's would be. The same of a net.
#[test]
fn t32_gather_signatures() {
    let w = world();
    let x1 = Two { a_time: 7_001, ..w.ab(10, P10, false) };
    let x2 = w.ab(4, P10, false);
    let (l1, l2) = (w.at(&x1, 40_000), w.at(&x2, 40_001));
    let (bb, _) = w.gather(&l1, &l2, true, 40_002, 7_001).expect("by both");
    let sg = ok("by both", &bb, &w.keys);
    let verdict = |tx: &kaspa_consensus_core::tx::Transaction| kpf_protocol::verify::verify(tx, &sg.entries).is_ok();
    assert!(verdict(&resign(&sg.tx, &sg.entries, 2, &w.a, SIG_HASH_ALL)));
    let kinds = [SIG_HASH_NONE, SIG_HASH_SINGLE, SIG_HASH_ALL | SIG_HASH_ANY_ONE_CAN_PAY, SIG_HASH_NONE | SIG_HASH_ANY_ONE_CAN_PAY, SIG_HASH_SINGLE | SIG_HASH_ANY_ONE_CAN_PAY];
    for ty in kinds {
        assert!(verdict(&resign(&sg.tx, &sg.entries, 2, &w.a, ty)), "A's signature of the kind {}: B's gather alone (T32-2)", ty.to_u8());
        assert!(!verdict(&resign(&sg.tx, &sg.entries, 2, &w.b, ty)), "B's signature of the kind {}: A's alone, and A stated", ty.to_u8());
    }
    // Both stated: a signature of another kind leaves the other's alone, refused either way.
    let both_stated = Two { b_time: 7_003, ..x1.clone() };
    let (bb2, _) = w.gather(&w.at(&both_stated, 40_006), &w.at(&x2, 40_007), true, 40_008, 7_003).expect("by both");
    let sg3 = ok("by both, both stated", &bb2, &w.keys);
    for ty in kinds {
        for k in [&w.a, &w.b] {
            assert!(!kpf_protocol::verify::verify(&resign(&sg3.tx, &sg3.entries, 2, k, ty), &sg3.entries).is_ok(), "both stated: a signature of the kind {}", ty.to_u8());
        }
    }
    // A net of an account A stated on: the same.
    let xn = Two { a_time: 7_001, legs: vec![leg(&w, &w.m1, 3 * SC, LONG, P10), leg(&w, &w.m1, SC, SHORT, P10 * 11 / 10)], count: 2, a_price: 0, b_price: MARGIN_MAX, ..w.ab(10, P10, false) };
    let (nb, _) = w.net(&w.at(&xn, 40_009), 0, 1, 0, true, 40_010, 6_400).expect("netted by both");
    let sn = ok("netted by both", &nb, &w.keys);
    for ty in kinds {
        assert!(kpf_protocol::verify::verify(&resign(&sn.tx, &sn.entries, 1, &w.a, ty), &sn.entries).is_ok(), "the net: A's of the kind {}: B's alone", ty.to_u8());
        assert!(!kpf_protocol::verify::verify(&resign(&sn.tx, &sn.entries, 1, &w.b, ty), &sn.entries).is_ok(), "the net: B's of the kind {}: A's alone, A stated", ty.to_u8());
    }
    // A's signature in both places; B's place 65 bytes of nothing.
    let sig_of = |k: &Keypair| {
        let all = kpf_protocol::tx::sighash(&sg.tx, &sg.entries, 2);
        let mut s = Secp256k1::new().sign_schnorr_no_aux_rand(&Message::from_digest(all), k).as_ref().to_vec();
        s.push(0x01);
        s
    };
    let (sa, sb) = (sig_of(&w.a), sig_of(&w.b));
    let mut twice = sg.tx.clone();
    let ss = &mut twice.inputs[2].signature_script;
    let at = ss.windows(65).position(|x| x == sb.as_slice()).expect("B's signature");
    ss.splice(at..at + 65, sa.clone());
    assert!(!verdict(&twice), "A's signature in both places");
    let mut empty = sg.tx.clone();
    let ss = &mut empty.inputs[2].signature_script;
    let at = ss.windows(65).position(|x| x == sb.as_slice()).expect("B's signature");
    ss.splice(at..at + 65, vec![0u8; 65]);
    assert!(!verdict(&empty), "B's place empty");
    // Never stated on: a signature of another kind in A's place reads as none, and the gather is B's alone.
    let (l3, l4) = (w.at(&w.ab(10, P10, false), 40_003), w.at(&x2, 40_004));
    let (bb, _) = w.gather(&l3, &l4, true, 40_005, 6_300).expect("by both");
    let sg2 = ok("by both, never stated", &bb, &w.keys);
    let t = resign(&sg2.tx, &sg2.entries, 2, &w.a, SIG_HASH_NONE);
    assert!(kpf_protocol::verify::verify(&t, &sg2.entries).is_ok(), "A's signature of none reads as none on an account never stated on: B's alone");
}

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
    let mut new = sig.as_ref().to_vec();
    new.push(ty.to_u8());
    let mut tx2 = tx.clone();
    tx2.inputs[i].signature_script.splice(at + 1..at + 66, new);
    tx2
}

// ============================================================================ 2. the net

/// Item 2 and 8, KpfTNet2 model against engine: 1,500 random accounts of 2 to 6 legs of up to three heads (market 1,
/// market 2, and a head of another scale), sizes from a base unit to many orders, any pair named (in order or not, past
/// the count), the merged entry right, a unit off or 0, margins that a set-off takes below nothing, times odd and even,
/// nobody and both, a coin before the time at will, held a sompi short: the engine takes what the model takes, each
/// built with the output the script itself would write. Of each taken: the two margins' sum kept, the value kept (or,
/// at an end, both paid at their places and the surplus the sender's), and a sampled output a sompi off refused. Then
/// 20,000 more at the model alone: a set-off and a merge keep the margins' sum, and each side's due at 40 prices moves by
/// a sompi at the most.
#[test]
fn t32_net_random() {
    let w = world();
    let mut r = Rng(0x7_3203);
    let other_head = |m: &CMarket| XLeg { scale: 1_000_000_000, ..w.tpl(m).leg(1, 1) };
    let (mut taken, mut refused, mut ends, mut merges, mut setoffs) = (0, 0, 0, 0, 0);
    let make = |r: &mut Rng| -> (Two, usize, usize, i64) {
        let n = r.range(2, 6) as usize;
        let marked = r.one_in(2);
        let mut legs = vec![];
        for _ in 0..n {
            let head = match r.range(0, 5) {
                0 if marked => w.tpl(&w.m2).leg(1, 1),
                1 if marked => other_head(&w.m1),
                _ => w.tpl(&w.m1).leg(1, 1),
            };
            let size = match r.range(0, 7) {
                0 => r.range(1, 500),
                1 => 20 * SC * r.range(1, 40),
                _ => r.range(SC / 20, 25 * SC),
            };
            legs.push(XLeg { size, dir: if r.one_in(40) { 3 } else { r.pick(&[LONG, SHORT]) }, entry: r.range(1, 3 * P10), ..head });
        }
        // Often a pair of one head, the same size, so that a set-off cancels whole.
        if r.one_in(3) {
            legs[1] = XLeg { size: legs[0].size, dir: 3 - legs[0].dir.min(2), ..legs[0] };
            legs[1].entry = r.range(1, 3 * P10);
        }
        let base = w.ab(1, P10, false);
        let x = Two {
            count: n as i64 + if marked { MARK } else { 0 },
            legs,
            a_margin: if r.one_in(5) { r.range(0, 3 * KAS) } else { r.range(NOTE_MIN, 200 * KAS) },
            b_margin: if r.one_in(5) { r.range(0, 3 * KAS) } else { r.range(NOTE_MIN, 200 * KAS) },
            a_cushion: r.range(0, 60 * KAS),
            b_cushion: r.range(0, 60 * KAS),
            a_price: 0,
            b_price: MARGIN_MAX,
            at_will: r.pick(&[0, 0, 6_300]),
            a_time: if r.one_in(5) { r.pick(&[2, 6_001, 7_001, 6_100]) } else { 0 },
            b_time: if r.one_in(5) { r.pick(&[2, 6_001, 7_001, 6_100]) } else { 0 },
            ..base
        };
        let (ia, ib) = if r.one_in(10) { (r.range(0, 6) as usize, r.range(0, 6) as usize) } else { (0, 1) };
        let ep = match x.legs.get(ia).zip(x.legs.get(ib)) {
            Some((a, b)) if a.dir == b.dir => x.net_entry(ia, ib).unwrap_or(1) + r.pick(&[0, 0, 0, 0, -1, 1]),
            _ => r.pick(&[0, 0, 0, 0, 0, 1]),
        };
        (x, ia, ib, ep)
    };
    for i in 0..3_000u32 {
        let (x, ia, ib, ep) = make(&mut r);
        let both = r.one_in(4);
        // (Since T32-2 one side's key alone; since T32-3 the coin two latenesses after the landing: its edges.)
        let by = if both { By::Both } else if r.one_in(2) { r.pick(&[By::A, By::B]) } else { By::Nobody };
        let held = x.pot() + r.pick(&[0, 0, 0, -1, 2 * KAS]);
        let landed = r.pick(&[6_000u64, 6_100]);
        let coin = r.pick(&[6_000u64, 6_199, 6_200, 6_299, 6_300, 6_400, 6_400, 6_400]);
        let lx = w.live(&x, held, landed, 50_000 + i);
        let model = x.net(held, ia, ib, ep, landed as i64, coin as i64, by);
        let out = model.clone().ok().or_else(|| script_net(&x, landed as i64, ia, ib, ep)).unwrap_or_else(|| TwoNet::Goes(x.clone()));
        if let Ok(m) = &model {
            assert_eq!(Some(m.clone()), script_net(&x, landed as i64, ia, ib, ep), "case {i}: the model's net is the script's");
        }
        let b = net_as(&w, &lx, ia, ib, ep, &out, by, 51_000 + i, coin);
        let got = run(&b, &w.keys);
        assert_eq!(got.is_ok(), model.is_ok(), "case {i}: the engine {:?}, the model {:?}", got.as_ref().err(), model.as_ref().err());
        let Ok(sg) = got else {
            refused += 1;
            continue;
        };
        taken += 1;
        match &out {
            TwoNet::Goes(y) => {
                assert_eq!(y.pot(), x.pot(), "case {i}: the margins' sum");
                assert_eq!(sg.tx.outputs[0].value, lx.value, "case {i}: the value");
                if x.legs[ia].dir == x.legs[ib].dir {
                    merges += 1;
                    assert_eq!((y.a_cushion, y.b_cushion), (x.a_cushion, x.b_cushion));
                } else {
                    setoffs += 1;
                    assert!(y.a_cushion <= x.a_cushion && y.b_cushion <= x.b_cushion);
                }
                if i % 4 == 0 {
                    refused_at(&format!("case {i}: a sompi moved"), &set_spk(&w, &b, 0, &Two { a_margin: y.a_margin + 1, b_margin: y.b_margin - 1, ..y.clone() }.hash()), &w.keys, 1);
                }
            }
            TwoNet::Ends { pay_a, pay_b } => {
                ends += 1;
                assert_eq!(pay_a + pay_b, x.pot(), "case {i}: the end pays the pot");
                let m = sg.tx.outputs.len() - 1;
                if *pay_a > 0 {
                    assert_eq!((sg.tx.outputs[m].value as i64, sg.tx.outputs[m].script_public_key.clone()), (*pay_a, kpf_protocol::tx::p2pk_spk(&x.a_key)));
                    refused_at(&format!("case {i}: A a sompi short"), &set_value(&b, m, *pay_a as u64 - 1), &w.keys, 1);
                }
                if *pay_b > 0 {
                    assert_eq!((sg.tx.outputs[m - 1].value as i64, sg.tx.outputs[m - 1].script_public_key.clone()), (*pay_b, kpf_protocol::tx::p2pk_spk(&x.b_key)));
                }
                assert!(sg.tx.outputs.iter().all(|o| o.covenant.map(|c| c.covenant_id) != Some(w.oid)), "nothing under the id");
            }
        }
    }
    println!("t32_net_random: {taken} taken ({merges} merges, {setoffs} set-offs, {ends} ends), {refused} refused; the engine as the model in each");
    assert!(taken >= 500 && refused >= 1_000 && ends >= 25 && merges >= 150 && setoffs >= 250, "{taken} {refused} {ends} {merges} {setoffs}");
    // 20,000 at the model: the margins' sum and each side's due at 40 prices within a sompi.
    let (mut moved, mut most_up, mut most_down) = (0, 0i64, 0i64);
    for i in 0..20_000u32 {
        let (x, ia, ib, ep) = make(&mut r);
        let Ok(net) = x.net(x.pot(), ia, ib, ep, 6_000, 6_400, true) else { continue };
        let y = match &net {
            TwoNet::Goes(y) => y.clone(),
            TwoNet::Ends { .. } => continue,
        };
        assert_eq!(y.pot(), x.pot(), "case {i}");
        let raw = |z: &Two, p: &dyn Fn(&XLeg) -> i64| z.a_margin + z.legs.iter().map(|l| kpf_protocol::thin::leg_gain_at(l, p(l))).sum::<i64>();
        for _ in 0..40 {
            let (p1, p2) = (r.range(1, 3 * P10), r.range(1, 3 * P10));
            let pf = |l: &XLeg| if (l.market, l.scale) == (x.legs[ia].market, x.legs[ia].scale) { p1 } else { p2 };
            let d = raw(&y, &pf) - raw(&x, &pf);
            assert!((-1..=1).contains(&d), "case {i}: A's due moved {d}");
            moved += (d != 0) as usize;
            most_up = most_up.max(d);
            most_down = most_down.min(d);
        }
    }
    println!("t32_net_random, the model: a side's due moved by a sompi in {moved} of the price-cases, between {most_down} and {most_up}");
}

/// Item 2, "who gains by rounding; one unit at a time": a long of 1,000 units against B, then 300 short fills of one
/// base unit each set off against it, one net each (the most a stranger can do a unit at a time). A's due at 200
/// prices drifts by no more than a sompi a net, either way, and nobody chooses the sign at a price not yet known; each
/// net costs its sender the copy's 0.002 KAS and its fee, 200,000 sompi and more a sompi moved. A merge's rounding goes
/// to the long side by a sompi at the most.
#[test]
fn t32_net_rounding() {
    let w = world();
    let mut r = Rng(0x7_3204);
    let mut x = Two { count: 1, ..w.ab(1, P10 + 7, false) };
    x.legs[0].size = 1_000 * SC + 3;
    x.a_margin = 1_000 * KAS;
    x.b_margin = 1_000 * KAS;
    let start = x.clone();
    let prices: Vec<i64> = (0..200).map(|_| r.range(1, 3 * P10)).collect();
    let due = |y: &Two, p: i64| y.a_margin + y.legs.iter().map(|l| kpf_protocol::thin::leg_gain_at(l, p)).sum::<i64>();
    let mut nets = 0;
    let mut acc = vec![0i64; prices.len()];
    for k in 0..300 {
        let fill = leg(&w, &w.m1, 1, SHORT, r.range(P10 - 50, P10 + 50) + k % 3);
        let g = Two { legs: vec![x.legs[0], fill], count: 2, ..x.clone() };
        let TwoNet::Goes(y) = g.net(g.pot(), 0, 1, 0, 6_000, 6_400, false).expect("a set-off of one unit") else { panic!("goes on") };
        // The fill's own gain counted before the net: the account with it against the account after.
        for (j, p) in prices.iter().enumerate() {
            let d = due(&y, *p) - due(&g, *p);
            assert!((-1..=1).contains(&d), "net {k}: {d} at {p}");
            acc[j] += d;
        }
        x = y;
        nets += 1;
    }
    let (lo, hi) = (acc.iter().min().copied().unwrap_or(0), acc.iter().max().copied().unwrap_or(0));
    println!("t32_net_rounding: {nets} nets of one base unit; what they moved A's due by, summed, at 200 prices: from {lo} to {hi} sompi");
    assert!(lo >= -(nets as i64) && hi <= nets as i64);
    // The engine takes such a net (a one-unit fill set off against the long).
    let fill = leg(&w, &w.m1, 1, SHORT, P10);
    let g = Two { legs: vec![start.legs[0], fill], count: 2, ..start.clone() };
    let lg = w.at(&g, 60_000);
    let (b, _) = w.net(&lg, 0, 1, 0, false, 60_001, 6_400).expect("built");
    let sg = ok("a set-off of one base unit", &b, &w.keys);
    println!("t32_net_rounding: a net of one base unit costs its sender {} sompi of fee and 200,000 to the copy", sg.fee);
    assert!(sg.fee as i64 + 200_000 > 200_000);
    // A merge: the long side's due after is the two's or a sompi more, never less.
    for _ in 0..5_000 {
        let (sa, sb) = (r.range(1, 20 * SC), r.range(1, 20 * SC));
        let (ea, eb) = (r.range(1, 3 * P10), r.range(1, 3 * P10));
        let dir = r.pick(&[LONG, SHORT]);
        let m = Two { legs: vec![leg(&w, &w.m1, sa, dir, ea), leg(&w, &w.m1, sb, dir, eb)], count: 2, a_margin: 500 * KAS, b_margin: 500 * KAS, ..w.ab(1, P10, false) };
        let Some(ep) = m.net_entry(0, 1) else { continue };
        let TwoNet::Goes(y) = m.net(m.pot(), 0, 1, ep, 6_000, 6_400, false).expect("a merge") else { panic!() };
        let p = r.range(1, 3 * P10);
        let d = due(&y, p) - due(&m, p);
        let long_gains = if dir == LONG { d } else { -d };
        assert!((0..=1).contains(&long_gains), "the long side gains {long_gains}");
    }
}

/// Item 2: the cushions scaled and the bond's floor after a net (the review's L2, T29-12), in numbers on a story the
/// loser runs alone. B buys 10 at 10 KAS from A (19 KAS a side); later B sells 9 at 7.6 to A, bringing the least the
/// match asks (A's ask of it); B's own tool gathers and sets off (nobody signs). B's realized loss of 21.6 KAS moves
/// into A's margin; B's margin and both cushions fall. B's false close alone at the market's limit is then stated for
/// the least bond, 0.2 KAS, and, nobody disputing, applied: it takes the whole pot, A's 46 KAS among it. Before the
/// net, the same lie on the same two legs staked 4.68 KAS; before step 2, on the first account alone, 3.8 KAS for 19.
/// (T32-5: L2 as it stands, with the stake driven by the margin a net realizes, not by the cushion alone.)
#[test]
fn t32_l2_bond_after_net() {
    let w = world();
    let x1 = w.matched(&w.m1, &w.b, &w.a, 10, P10, 19 * KAS, 19 * KAS, false);
    let sell = P10 * 76 / 100;
    let ask = cushion(worth(9 * SC, sell, SC), 0, 500);
    let x2 = w.matched(&w.m1, &w.a, &w.b, 9, sell, ask, ask, false);
    let (g, one) = w.gather(&w.at(&x1, 61_000), &w.at(&x2, 61_001), false, 61_002, 6_300).expect("gathered");
    let gs = ok("gathered", &g, &w.keys);
    let lone = nth(&gs, 0, one.clone(), 6_300);
    let (nb, net) = w.net(&lone, 0, 1, 0, false, 61_003, 6_500).expect("set off");
    let ns = ok("set off by nobody", &nb, &w.keys);
    let TwoNet::Goes(after) = net else { panic!("goes on") };
    let lafter = nth(&ns, 0, after.clone(), 6_510);
    // B is side A of the account (it was the long of the first).
    assert_eq!(after.a_key, xk(&w.b));
    println!("L2: B's margin {} -> {} KAS, A's {} -> {} KAS; the cushions {} -> {} KAS", kas(one.a_margin), kas(after.a_margin), kas(one.b_margin), kas(after.b_margin), kas(one.a_cushion), kas(after.a_cushion));
    let pm = w.m1.p.price_max;
    let (before_bond, after_bond) = (one.bond_of(SIDE_A), after.bond_of(SIDE_A));
    let first_bond = x1.bond_of(SIDE_A);
    assert_eq!(after_bond, NOTE_MIN, "B's close alone stakes the least bond");
    // The lie: a close alone at the limit, every leg at it (one leg left).
    let (st, tk, e) = after.leave(SIDE_A, &[pm], T0, lafter.value as i64).expect("a close alone at the limit");
    assert_eq!(st.bond, NOTE_MIN);
    let s = w.stated(&lafter, &st, &tk.said(), 61_004);
    let sg = ok("the lie applied", &tb::two_settle(&w.lib, &s, &w.script("KpfTChangeSettle"), w.payer(&w.f, &coin(&w.f, 61_005))).expect("applied"), &w.keys);
    let to_b: u64 = sg.tx.outputs.iter().filter(|o| o.script_public_key == kpf_protocol::tx::p2pk_spk(&xk(&w.b))).map(|o| o.value).sum();
    let to_a: u64 = sg.tx.outputs.iter().filter(|o| o.script_public_key == kpf_protocol::tx::p2pk_spk(&xk(&w.a))).map(|o| o.value).sum();
    println!("L2: B's false close stakes {} KAS (before the net {} KAS; on the first account alone {} KAS) and takes {} KAS; A is paid {} KAS of its {} KAS margin; {e:?}", kas(after_bond), kas(before_bond), kas(first_bond), kas(to_b as i64 - after_bond), kas(to_a as i64), kas(after.b_margin));
    assert_eq!(to_a, 0, "A is paid nothing");
    assert!(to_b as i64 >= after.pot(), "B is paid the pot and its bond");
    assert!(before_bond > 20 * after_bond && first_bond > 15 * after_bond);
}

/// Item 2, the builder's hazard `net_promise_overflow` reached by real fills at the testnet's scale (10^8, an order
/// of 20 units at the most): A buys 20 units at 19 KAS 49 times from B, each fill gathered into the account and merged
/// (nobody signs). At the 49th merge, which leaves one leg of 980 units with a cushion of 931 KAS, the prices promised
/// would pass 64 bits (T32-4: the merge was refused, by nobody and by both). Turned round: it is taken by both ways at
/// the engine, nothing promised (A's 0 and B's MARGIN_MAX, the sentinel of several legs), as the script's arithmetic
/// read again says, and the tool's loop (`nets_of`) goes on to it. On the one leg left a take, a close alone and a step
/// are stated and answered right; it is added to, handed on and closed by both.
#[test]
fn t32_promise_overflow_reach() {
    let w = world();
    let px = 19 * KAS;
    let fill = || w.matched_n(&w.m1, &w.a, &w.b, 20 * SC, px, 40 * KAS, 40 * KAS, false);
    let mut acc = fill();
    let mut k = 1;
    let mut first = None;
    while k < 52 {
        let g = Two::gather(&Shown { x: &acc, held: acc.pot(), landed: 6_000 }, &Shown { x: &fill(), held: fill().pot(), landed: 6_000 }, 1_000_000, false).expect("gathered");
        k += 1;
        let ep = g.net_entry(0, 1).expect("an entry");
        let Ok(TwoNet::Goes(y)) = g.net(g.pot(), 0, 1, ep, 6_000, 1_000_000, false) else { panic!("the merge of fill {k} taken") };
        if (y.a_price, y.b_price) == (0, MARGIN_MAX) && first.is_none() {
            println!("T32-4: the merge of fill {k} promises nothing: the leg {} units, worth {} KAS, the cushions {} KAS", y.legs[0].size / SC, kas(worth(y.legs[0].size, px, SC)), kas(y.a_cushion));
            first = Some((k, Two { at_will: 0, ..g.clone() }));
        }
        acc = Two { at_will: 0, ..y };
    }
    let (k0, stuck) = first.expect("a merge whose promise would pass 64 bits");
    assert_eq!(k0, 49, "the 49th fill's merge is the first that promises nothing");
    let lx = w.at(&stuck, 62_000);
    let ep = stuck.net_entry(0, 1).expect("an entry");
    for both in [false, true] {
        let m = stuck.net(lx.value as i64, 0, 1, ep, 6_000, 6_400, both).expect("taken");
        assert_eq!(Some(m.clone()), script_net(&stuck, 6_000, 0, 1, ep), "the script's arithmetic, read again");
        let (b, _) = w.net(&lx, 0, 1, ep, both, 62_001 + both as u32, 6_400).expect("built");
        ok("the last merge", &b, &w.keys);
    }
    assert_eq!(tb::nets_of(&lx, &stuck.a_key).map(|n| (n.0, n.1, n.3)), Some((0, 1, By::Nobody)), "the tool's loop goes on to it");
    let Ok(TwoNet::Goes(one)) = stuck.net(lx.value as i64, 0, 1, ep, 6_000, 6_400, false) else { panic!("taken") };
    assert_eq!((one.legs.len(), one.a_price, one.b_price), (1, 0, MARGIN_MAX));
    // What else it does.
    let lo = w.at(&one, 62_005);
    let p = [px * 101 / 100];
    let (st, tk) = one.take(SIDE_A, KAS, &p, T0, one.pot()).expect("a take");
    assert!(states(&w, &lo, &st, &tk.said(), 62_010));
    end_is(&w, "a take on the leg promised nothing", &one, &st, &tk, true);
    let (st, tk, _) = one.leave(SIDE_B, &p, T0, one.pot()).expect("a close alone");
    assert!(states(&w, &lo, &st, &tk.said(), 62_011));
    end_is(&w, "a close alone on the leg promised nothing", &one, &st, &tk, true);
    let low = [px * 90 / 100];
    let thin = Two { a_margin: 20 * KAS, ..one.clone() };
    let (st, tk, _) = thin.liq(SIDE_A, &low, T0, thin.pot()).expect("a step");
    end_is(&w, "a step on the leg promised nothing", &thin, &st, &tk, true);
    ok("added to", &tb::two_add(&w.lib, &lo, &w.script("KpfTAdd2"), SIDE_B, KAS, w.payer(&w.f, &[fund_at(xk(&w.f), 62_012, 6_200)])).expect("added").0, &w.keys);
    ok("handed on", &tb::two_pass(&w.lib, &lo, &w.script("KpfTPass2"), SIDE_A, xk(&w.n), 0, w.payer(&w.n, &coin(&w.n, 62_013))).expect("handed").0, &w.keys);
    ok("closed by both", &tb::two_both(&w.lib, &lo, &w.script("KpfTBoth2"), one.pot() / 2, one.pot() - one.pot() / 2, w.payer(&w.f, &coin(&w.f, 62_014))).expect("closed"), &w.keys);
}

// ============================================================================ statements (as two_legs.rs builds them)

fn raw_stated(x: &Two, kind: i64, tk: &ATake, outs: Outs, t0: i64, held: i64, claimer: [u8; 32]) -> Stated {
    Stated { position: x.bound(kind, tk.side, t0).hash(), window: x.dispute_daa, late: x.t.late_daa, kind, t0, arg: tk.arg(), outs, bond: x.bond_of(stater_of(kind, tk.side)), claimer, held }
}
fn raw_take(x: &Two, side: i64, amount: i64, p: &[i64], t0: i64, held: i64) -> (Stated, ATake) {
    let tk = ATake { side, amount, rows: x.trace(p), skip: 0, leave: None };
    let key = x.key_of(side).expect("a side");
    let outs = match take_outs_of(x, side, t0, &tk.said(), &key, held) {
        Some(o) => Outs::read(&o).expect("outs"),
        None => Outs::of(&[Out { key: false, to: [1; 32], value: held - amount }, Out { key: true, to: key, value: amount }]).expect("outs"),
    };
    (raw_stated(x, KIND_ACCOUNT_TAKE, &tk, outs, t0, held, key), tk)
}
#[allow(clippy::too_many_arguments)]
fn raw_end(x: &Two, kind: i64, side: i64, p: &[i64], skip: i64, fee: i64, pays: &[([u8; 32], i64)], t0: i64, held: i64) -> (Stated, ATake) {
    let l = &x.legs[(skip.max(1) - 1) as usize];
    let leave = (skip > 0).then(|| (kpf_protocol::reserve::Head::of(l), kpf_protocol::reserve::units_of(l)));
    let tk = ATake { side, amount: fee, rows: x.trace_without(p, skip), skip, leave };
    let outs = Outs::of(&pays.iter().map(|(k, v)| Out { key: true, to: *k, value: *v }).collect::<Vec<_>>()).expect("the end's outputs");
    let claimer = x.key_of(stater_of(kind, side)).expect("a side");
    (raw_stated(x, kind, &tk, outs, t0, held, claimer), tk)
}
fn pointed_raw(w: &W, st: &Stated, n: u32) -> OLive<Pointed> {
    let q = Pointed { st: *st, disputer: xk(&w.w), point: 0 };
    OLive { value: (st.held + 2 * st.bond) as u64, s: q, id: Some(w.oid), op: op(n), daa: DISPUTED }
}
fn end_run(w: &W, x: &Two, st: &Stated, tk: &ATake, verdict: bool, n: u32) -> bool {
    let q = pointed_raw(w, st, n);
    let on = x.bound(st.kind, tk.side, st.t0);
    let name = if st.kind == KIND_ACCOUNT_TAKE { "KpfTStepEnd2" } else { "KpfTStepLiq2" };
    let (b, _) = tb::two_answer_end(&w.lib, &q, &on, tk, &w.script(name), xk(&w.c), w.payer(&w.c, &coin(&w.c, n + 1)), Some(verdict)).expect("an answer");
    accepted(&b, &w.keys)
}
fn end_is(w: &W, what: &str, x: &Two, st: &Stated, tk: &ATake, right: bool) {
    let on = x.bound(st.kind, tk.side, st.t0);
    assert_eq!(on.end_right(st.kind, tk, &st.claimer, &st.outs, st.held), right, "{what}: the model");
    assert!(end_run(w, x, st, tk, right, 70_000), "{what}: the end twin refuses the verdict {right}");
    assert!(!end_run(w, x, st, tk, !right, 70_002), "{what}: the end twin takes the verdict {}", !right);
}
fn states(w: &W, account: &OLive<Two>, st: &Stated, said: &[u8], n: u32) -> bool {
    let who = w.who_of(&st.claimer);
    let b = tb::two_state(&w.lib, account, &w.script("KpfTChange2"), st, said, w.payer(who, &coin(who, n))).expect("built");
    accepted(&b, &w.keys)
}

/// A reachable account of `n` legs: matches of the model gathered by the model (one market, or two with the mark),
/// each fill of 1 to 20 units at 5 to 15 KAS, either way, each side bringing its cushion and up to 25 KAS more.
fn real_acct(w: &W, r: &mut Rng, n: usize, marked: bool) -> Two {
    let mut acc: Option<Two> = None;
    for _ in 0..n {
        let m = if marked && r.one_in(2) { &w.m2 } else { &w.m1 };
        let units = r.range(1, 20);
        let x = r.range(P10 / 2, 3 * P10 / 2);
        let c = cushion(worth(units * SC, x, SC), 0, 500);
        let (lm, sm) = (c + r.range(NOTE_MIN, 25 * KAS), c + r.range(NOTE_MIN, 25 * KAS));
        let f = if r.one_in(2) { w.matched(m, &w.a, &w.b, units, x, lm, sm, marked) } else { w.matched(m, &w.b, &w.a, units, x, lm, sm, marked) };
        acc = Some(match acc {
            None => f,
            Some(a) => Two::gather(&Shown { x: &a, held: a.pot(), landed: 6_000 }, &Shown { x: &f, held: f.pot(), landed: 6_000 }, 1_000_000, false).expect("gathered"),
        });
    }
    Two { at_will: 0, ..acc.expect("a leg") }
}

/// Item 5: 1,500 random statements of this review's generator on accounts of one to six legs (one market, or two
/// marked), each kind, each side, with the margins set at the edges of each rule (a step a sompi either side of its
/// threshold, its fee a sompi either side of the largest leg's test, a take a sompi either side of the other side's
/// threshold (R9) and of its own floor, a close alone a sompi either side of the maintenance and the tolerance, a side's
/// due about 0.1 KAS (U4)), or drawn: KpfTChange2 takes every statement the model makes, with its bond the stater's
/// (a sompi less refused); the end twin takes the model's verdict of it and refuses the other; the statement with
/// one sompi moved between its payments, or its fee a sompi off, is answered wrong, as the model says. Every taken end is
/// the model's to the sompi (the twin holds the outputs to their hash).
#[test]
fn t32_statements_random() {
    let w = world();
    let mut r = Rng(0x7_3205);
    let (mut right, mut wrong, mut by_kind, mut by_n) = (0, 0, [0usize; 5], [0usize; 7]);
    let rate_lo = terms().mmr_bps - terms().g_bps;
    let rate_hi = terms().mmr_bps + terms().g_bps;
    let liq = |v: i64| (v / BPS_) * terms().liq_fee_bps + ((v % BPS_) * terms().liq_fee_bps) / BPS_;
    let mut i = 0u32;
    while right + wrong < 1_500 {
        i += 1;
        assert!(i < 20_000, "too few statements made");
        let n = r.range(1, 6) as usize;
        let mk = r.one_in(2);
        let x0 = real_acct(&w, &mut r, n, mk);
        let p: Vec<i64> = x0.legs.iter().map(|l| (l.entry + r.range(-l.entry / 6, l.entry / 6)).clamp(1, l.price_max)).collect();
        let kind = [KIND_ACCOUNT_TAKE, KIND_ACCOUNT_LIQ, KIND_ACCOUNT_LEAVE][(i % 3) as usize];
        let side = r.pick(&[SIDE_A, SIDE_B]);
        let other = 3 - side;
        let skip = x0.end_named();
        let rows = if kind == KIND_ACCOUNT_TAKE { x0.trace(&p) } else { x0.trace_without(&p, skip) };
        let last = *rows.last().expect("a row");
        let (ws, _) = last.asked(side);
        let (wo, _) = last.asked(other);
        let wl = Two::largest_leg(&rows);
        let d = r.pick(&[-1i64, 0, 0, 1]);
        // The due of `who` set to `t` by its margin (A's is am + gain, B's bm - gain), other margin as it was.
        let set = |x: &Two, who: i64, t: i64| -> Option<Two> {
            let mut y = x.clone();
            if who == SIDE_A {
                y.a_margin = t - last.gain;
            } else {
                y.b_margin = t + last.gain;
            }
            (y.a_margin >= 0 && y.b_margin >= 0 && y.a_margin <= MARGIN_MAX && y.b_margin <= MARGIN_MAX).then_some(y)
        };
        let edge = r.range(0, 5);
        let x = match (kind, edge) {
            (KIND_ACCOUNT_LIQ, 0) => set(&x0, side, rate_up(ws, rate_lo) + d),
            (KIND_ACCOUNT_LIQ, 1) => set(&x0, side, rate_up((ws - wl).max(0), rate_lo) + liq(wl) + d),
            (KIND_ACCOUNT_TAKE, 0) => set(&x0, other, rate_up(wo, rate_lo) + d),
            (KIND_ACCOUNT_LEAVE, 0) => set(&x0, side, rate_up(ws, rate_hi) + d),
            (_, 2) => set(&x0, side, PAY_MIN + d),
            _ => Some(x0.clone()),
        };
        let Some(x) = x else { continue };
        let held = x.pot() + r.pick(&[0, 0, 0, KAS]);
        let made = match kind {
            KIND_ACCOUNT_TAKE => {
                let max = x.take_max(side, &p);
                let amount = match r.range(0, 3) {
                    0 => max,
                    1 => max + 1,
                    _ => r.range(PAY_MIN, max.max(PAY_MIN)),
                };
                Some((x.take(side, amount, &p, T0, held).ok().map(|(s, t)| (s, t, None)), raw_take(&x, side, amount, &p, T0, held)))
            }
            _ => {
                let m = if kind == KIND_ACCOUNT_LIQ { x.liq(side, &p, T0, held) } else { x.leave(side, &p, T0, held) };
                match m {
                    Ok((s, t, e)) => Some((Some((s, t.clone(), Some(e))), (s, t))),
                    Err(_) => {
                        // Stated anyway, the pot split by the margins and the fee of the whole: answered wrong.
                        let fee = if kind == KIND_ACCOUNT_LIQ { liq(last.wa.max(last.wb)) } else { 0 };
                        let pa = x.a_margin.clamp(PAY_MIN, (held - fee - PAY_MIN).max(PAY_MIN));
                        let mut pays = vec![(x.a_key, pa), (x.b_key, (held - fee - pa).max(PAY_MIN))];
                        if fee >= PAY_MIN {
                            pays.push((x.key_of(stater_of(kind, side)).expect("a key"), fee));
                        }
                        Some((None, raw_end(&x, kind, side, &p, skip, fee, &pays, T0, held)))
                    }
                }
            }
        };
        let Some((model, (st_raw, tk_raw))) = made else { continue };
        let acct = w.live(&x, held, 6_000, 80_000 + i);
        match model {
            Some((st, tk, e)) => {
                // The model's statement: stated, its bond the stater's, its end right at the engine.
                assert_eq!(st.bond, two_bond(x.a_margin, x.b_margin, x.cushion_of(stater_of(kind, side)), x.bond_bps), "case {i}: the bond");
                assert!(states(&w, &acct, &st, &tk.said(), 81_000 + i), "case {i}: KpfTChange2 refuses the model's statement of kind {kind}");
                if i % 7 == 0 {
                    assert!(!states(&w, &acct, &Stated { bond: st.bond - 1, ..st }, &tk.said(), 82_000 + i), "case {i}: a bond a sompi short");
                }
                end_is(&w, &format!("case {i} kind {kind} side {side} n {n}"), &x, &st, &tk, true);
                // One sompi moved between two payments, or the fee a sompi off: wrong.
                if let Some(e) = e {
                    let v: Vec<Out> = st.outs.list().to_vec();
                    if v.len() >= 2 {
                        let mut v2 = v.clone();
                        v2[0].value -= 1;
                        v2[1].value += 1;
                        if let Some(o) = Outs::of(&v2) {
                            end_is(&w, &format!("case {i}: a sompi moved"), &x, &Stated { outs: o, ..st }, &tk, false);
                        }
                    }
                    if kind == KIND_ACCOUNT_LIQ && e.fee >= PAY_MIN {
                        let tk2 = ATake { amount: tk.amount + 1, ..tk.clone() };
                        let mut v3 = v.clone();
                        let last_out = v3.len() - 1;
                        v3[last_out].value += 1;
                        v3[0].value -= 1;
                        if let Some(o) = Outs::of(&v3) {
                            end_is(&w, &format!("case {i}: the fee a sompi more"), &x, &Stated { arg: tk2.arg(), outs: o, ..st }, &tk2, false);
                        }
                    }
                }
                right += 1;
            }
            None => {
                // Refused by the model: its end, stated anyway, is wrong at the engine (where KpfTChange2 takes it).
                if states(&w, &acct, &st_raw, &tk_raw.said(), 83_000 + i) {
                    end_is(&w, &format!("case {i}: refused by the tool, kind {kind}"), &x, &st_raw, &tk_raw, false);
                    wrong += 1;
                } else {
                    continue;
                }
            }
        }
        by_kind[kind as usize] += 1;
        by_n[n] += 1;
    }
    println!("t32_statements_random: {right} right and {wrong} wrong at the engine as the model says; by kind {:?}, by legs {:?}", &by_kind[2..], &by_n[1..]);
    assert!(right >= 700 && wrong >= 200 && by_n[1..].iter().all(|k| *k >= 100));
}

/// Item 5, R9 and the step are one rule read twice: over 30,000 random accounts and prices, a take by a side that is
/// answered wrong for the other side alone (R9) is exactly where the step of the other side is right, a step the taker
/// can state once its time has come: no price at which a winner can do neither (its floor aside).
#[test]
fn t32_r9_is_the_step() {
    let w = world();
    let mut r = Rng(0x7_3206);
    let (mut r9, mut checked) = (0, 0);
    for _ in 0..30_000 {
        let n = r.range(1, 6) as usize;
        let mk = r.one_in(2);
        let mut x = real_acct(&w, &mut r, n, mk);
        x.a_margin = r.range(0, 40 * KAS);
        x.b_margin = r.range(0, 40 * KAS);
        if x.pot() < NOTE_MIN {
            continue;
        }
        let p: Vec<i64> = x.legs.iter().map(|l| (l.entry + r.range(-l.entry / 4, l.entry / 4)).clamp(1, l.price_max)).collect();
        for side in [SIDE_A, SIDE_B] {
            let rows = x.trace(&p);
            let last = *rows.last().expect("a row");
            let bound = x.bound(KIND_ACCOUNT_TAKE, side, T0);
            let leaves = bound.leaves_stepped(side, &last);
            let step = x.bound(KIND_ACCOUNT_LIQ, 3 - side, T0).ended(KIND_ACCOUNT_LIQ, 3 - side, x.end_named(), &x.trace_without(&p, x.end_named()), &x.key_of(side).expect("a key")).is_some();
            assert_eq!(leaves, step, "a take that leaves the other to be stepped, and the step");
            r9 += leaves as usize;
            checked += 1;
        }
    }
    println!("t32_r9_is_the_step: {checked} side-cases, {r9} where a take is wrong for the other side and its step right");
    assert!(r9 >= 1_000);
}

// ============================================================================ 3. parity, and how long a winner is kept

/// Item 3 and 5: a winner kept from both a take and a step. A takes a gain at T0 (applied: A's time T0 + 2,601, odd);
/// the price then moves so that B is below its maintenance less the tolerance. A's take is wrong there (R9) and A's
/// step of B waits for A's time: refused at T0 + 2,600 (the rule's time before parity) and taken at T0 + 2,700, the
/// next grid time. The winner is kept 2,700 DAA after its own last statement (270 s at 10 blocks a second), 100 more
/// than before the parity (T32-6); only the winner's own statement writes its time, so a loser cannot lengthen it.
#[test]
fn t32_winner_kept() {
    let w = world();
    let x = w.ab(10, P10, false);
    let acct = w.at(&x, 90_000);
    let (st, tk) = x.take(SIDE_A, 3 * KAS, &[P10 * 11 / 10], T0, x.pot()).expect("A takes 3 KAS at 11");
    let s = w.stated(&acct, &st, &tk.said(), 90_001);
    let sg = ok("applied", &tb::two_settle(&w.lib, &s, &w.script("KpfTChangeSettle"), w.payer(&w.f, &coin(&w.f, 90_002))).expect("applied"), &w.keys);
    let after = x.bound(KIND_ACCOUNT_TAKE, SIDE_A, T0).took(SIDE_A, 3 * KAS, &tk.rows).expect("taken");
    assert_eq!(after.a_time, T0 + 2_601);
    let next = nth(&sg, 0, after.clone(), 7_000);
    let held = next.value as i64;
    let up = [P10 * 12 / 10];
    // A's take at 12 leaves B to be stepped: refused by the tool, and answered wrong.
    assert!(after.take(SIDE_A, PAY_MIN, &up, T0 + 2_700, held).is_err());
    let (st2, tk2) = raw_take(&after, SIDE_A, PAY_MIN, &up, T0 + 2_700, held);
    end_is(&w, "A's take that leaves B to be stepped", &after, &st2, &tk2, false);
    // A's step of B by its time.
    for (t0, taken) in [(T0 + 2_600, false), (T0 + 2_700, true)] {
        let r = after.liq(SIDE_B, &up, t0, held);
        assert_eq!(r.is_ok(), taken, "the model, a step of {t0}");
        let (st3, tk3) = match r {
            Ok((s, t, _)) => (s, t),
            Err(_) => {
                let (s, t, _) = after.liq(SIDE_B, &up, T0 + 2_700, held).expect("at its time");
                (Stated { t0, position: after.bound(KIND_ACCOUNT_LIQ, SIDE_B, t0).hash(), ..s }, t)
            }
        };
        assert_eq!(states(&w, &next, &st3, &tk3.said(), 90_003 + t0 as u32), taken, "A's step of B of {t0}");
    }
    println!("T32-6: A took at {T0}; at 12 KAS its take is wrong (B to be stepped) and its step waits until {}: kept {} DAA", T0 + 2_700, 2_700);
}

/// Item 3: the parity cannot be flipped. A side's time written by any path that writes it (a statement, a hand-over
/// of a stated side or not, a gather by both of every pair of parities, an addition, a net by both) keeps its parity:
/// over 20,000 random times and landings at the model, `later_time` and the hand-over's rule; at the engine, a gather
/// by both of each pair of parities (and an even time later than an odd one) writes the model's, odd where either was.
#[test]
fn t32_parity_kept() {
    let w = world();
    let mut r = Rng(0x7_3207);
    for _ in 0..20_000 {
        let (x, y) = (r.range(0, 1_000_000), r.range(0, 1_000_000));
        let t = later_time(x, y);
        assert!(t >= x.max(y) && t <= x.max(y) + 1);
        assert_eq!(t % 2 == 1, x % 2 == 1 || y % 2 == 1);
        let a = w.ab(1, P10, false);
        let z = Two { a_time: x, ..a };
        let landed = r.range(0, 1_000_000);
        if let Ok(p) = z.passed(SIDE_A, xk(&w.n), landed, x, z.pot()) {
            assert_eq!(p.a_time % 2, x % 2, "a hand-over keeps the parity");
            assert!(p.a_time >= x.max(landed + LATE));
        }
    }
    let mut k = 0u32;
    for (t1, t2) in [(0i64, 0i64), (6_001, 0), (0, 6_001), (6_001, 7_000), (7_000, 6_001), (6_001, 6_003), (6_002, 6_001), (6_100, 6_200)] {
        let x1 = Two { a_time: t1, ..w.ab(3, P10, false) };
        let x2 = Two { b_time: t2, ..w.matched(&w.m1, &w.b, &w.a, 2, P10, 20 * KAS, 20 * KAS, false) };
        let (b, one) = w.gather(&w.at(&x1, 91_000 + k), &w.at(&x2, 91_001 + k), true, 91_002 + k, 7_000).expect("by both");
        ok("by both", &b, &w.keys);
        assert_eq!(one.a_time, later_time(t1, t2), "{t1} and {t2}");
        assert_eq!(one.a_time % 2 == 1, t1 % 2 == 1 || t2 % 2 == 1);
        k += 3;
    }
}

// ============================================================================ 1 and 3. the hold by respends

/// Item 1 (the time at will two latenesses on, the review's L3): T32-3, turned round. A gather or a net by nobody (or by
/// one side alone) shows an input that landed two latenesses after each account it takes did, so one stranger respends
/// the account once in two latenesses: the reviewer's sequence (a gather, a net, a gather, a net, a fresh fill of the
/// two each gather) runs at 7,000, 7,200, 7,400 and 7,600 at the most, and each respend a lateness after the last (the
/// attack, which ran at 7,000, 7,100, 7,200 and 7,300) and a DAA before two latenesses is refused at the engine. A
/// stater has two latenesses between two (200 DAA, 20 s at 10 blocks a second). The cost of each respend is measured;
/// an addition by anyone already respends once half a lateness (shown: 0.2 KAS each, into a margin of the adder's
/// choosing).
#[test]
fn t32_hold_once_a_lateness() {
    let w = world();
    let x0 = w.ab(10, P10, false);
    let mut cur = w.live(&x0, x0.pot(), 6_000, 92_000);
    let mut costs = vec![];
    let mut at = 7_000u64;
    for step in 0..4u32 {
        let (b, next) = if step % 2 == 0 {
            // A fresh fill of the two, landed two latenesses before the gather.
            let y = if step == 0 { w.ab(1, P10, false) } else { w.matched(&w.m1, &w.b, &w.a, 1, P10, 20 * KAS, 20 * KAS, false) };
            let ly = w.live(&y, y.pot(), at - 2 * LATE as u64, 92_100 + step);
            w.gather(&cur, &ly, false, 92_200 + step, at).expect("a gather")
        } else {
            let ep = cur.s.net_entry(0, 1).expect("an entry");
            let (b, net) = w.net(&cur, 0, 1, ep, false, 92_300 + step, at).expect("a net");
            let TwoNet::Goes(y) = net else { panic!("goes on") };
            (b, y)
        };
        if step > 0 {
            let (input_f, script) = (b.tx.inputs.len() - 1, if step % 2 == 0 { 2 } else { 1 });
            refused_at(&format!("respend {step} a lateness after the last (the attack)"), &with_daa(&b, input_f, at - LATE as u64), &w.keys, script);
            refused_at(&format!("respend {step} a DAA before two latenesses after the last"), &with_daa(&b, input_f, at - 1), &w.keys, script);
        }
        let sg = ok(&format!("respend {step} at {at}"), &b, &w.keys);
        costs.push(sg.fee + 200_000);
        println!("T32-3: respend {step} lands at {at}; the next by nobody waits until {}", at + 2 * LATE as u64);
        assert_eq!(next.at_will, at as i64, "the time at will written: two latenesses after the inputs landed");
        cur = nth(&sg, 0, next.clone(), at);
        at += 2 * LATE as u64;
    }
    let per_day = 864_000 / (2 * LATE as u64);
    let avg: u64 = costs.iter().sum::<u64>() / costs.len() as u64;
    println!("T32-3: a respend every {} DAA at the most: {per_day} a day at 10 blocks a second, about {} sompi each (fee and the copy's 0.002 KAS): {} KAS a day, and a fill of the two every second respend", 2 * LATE, avg, kas((per_day * avg) as i64));
    // Additions by anyone, once half a lateness.
    let mut a = w.live(&x0, x0.pot(), 6_000, 92_400);
    for (k, coin_at) in [6_000u64, 6_100, 6_150, 6_200, 6_250].into_iter().enumerate() {
        let (b, y) = tb::two_add(&w.lib, &a, &w.script("KpfTAdd2"), SIDE_B, NOTE_MIN, w.payer(&w.b, &[fund_at(xk(&w.b), 92_410 + k as u32, coin_at)])).expect("an addition");
        let sg = ok("an addition", &b, &w.keys);
        if k >= 3 {
            refused_at("an addition a DAA early", &with_daa(&b, b.tx.inputs.len() - 1, coin_at - 1), &w.keys, 1);
        }
        a = nth(&sg, 0, y, coin_at);
    }
    println!("T32-3: additions by anyone (0.2 KAS each, into a margin of the adder's choosing) at 6,000, 6,100, 6,150, 6,200 and 6,250: once half a lateness");
}

// ============================================================================ 4. the mark

fn order(t: &TwoTemplate, owner: [u8; 32], way: i64, units: i64, limit: i64, margin: i64) -> TwoOrder {
    TwoOrder { tpl: t.hash(), owner, way, left: units * t.scale, limit, margin, tip: KAS / 10, ask: 0, keep: 0, least: 0, end: 0 }
}

/// Item 4: the sixteen pairs of ways (1, 2, 11, 12 at the long's place and at the short's) under each of the four `g`:
/// the match takes exactly the four pairs of a long way at the long's place and a short way at the short's, each
/// under its one `g`, and writes the count 1 or, where both are marked, 1,001; every other of the 64 is refused at the
/// match's input. The model refuses the same pairs.
#[test]
fn t32_mark_sixteen() {
    let w = world();
    let t = w.tpl(&w.m1);
    let ways = [LONG, SHORT, WAY_LONG_MARKED, WAY_SHORT_MARKED];
    let mut taken = 0;
    for (k, lw) in ways.into_iter().enumerate() {
        for (q, sw) in ways.into_iter().enumerate() {
            let lo = order(&t, xk(&w.a), lw, 10, P10, 20 * KAS);
            let so = order(&t, xk(&w.b), sw, 10, P10, 20 * KAS);
            let model = two_match(&t, &lo, lo.value(), &so, so.value(), 4 * SC, P10);
            let fits = [LONG, WAY_LONG_MARKED].contains(&lw) && [SHORT, WAY_SHORT_MARKED].contains(&sw);
            assert_eq!(model.is_ok(), fits, "the model, ways {lw} and {sw}");
            for g in 0..4i64 {
                let (glw, gsw) = (1 + 10 * (g % 2), 2 + 10 * (g / 2));
                // The match the script writes under g: of orders of the ways it hashes, then shown the pair's states.
                let base_l = TwoOrder { way: glw, ..lo };
                let base_s = TwoOrder { way: gsw, ..so };
                let n = 93_000 + 100 * k as u32 + 10 * q as u32 + g as u32;
                let l = OLive { s: base_l, value: base_l.value() as u64, id: Some(w.oid), op: op(n), daa: 6_000 };
                let s = OLive { s: base_s, value: base_s.value() as u64, id: Some(w.oid), op: op(n + 1_000), daa: 6_000 };
                let (b, m) = tb::two_match(&w.lib, &t, &l, &s, &w.script("KpfTMatch2"), 4 * SC, P10, w.payer(&w.f, &coin(&w.f, n + 2_000))).expect("matched");
                assert_eq!(m.account.count, if g == 3 { 1 + MARK } else { 1 });
                let b = swap_in(&w, &swap_in(&w, &b, 0, &lo.hash()), 1, &so.hash());
                let right = lw == glw && sw == gsw;
                assert_eq!(accepted(&b, &w.keys), right, "ways {lw} and {sw} under g {g}");
                taken += right as usize;
            }
        }
    }
    assert_eq!(taken, 4);
}

/// Item 4 and 7: the count as legs and the mark, at its edges: a count of 1,000 (no legs) or 1,007, a mark of 2, at the
/// gather and the net, model and engine; a mark of 2 carried by a net (no script writes one).
#[test]
fn t32_count_edges() {
    let w = world();
    let x = w.ab(10, P10, false);
    let y = w.ab(4, P10, false);
    // (A count of nothing with no mark isolates the gather's `n1 >= 1`; 1,000 with the mark is refused by the marks.)
    for (count, taken) in [(0i64, false), (1_000, false), (1_001, false), (1, true)] {
        let x1 = Two { count, ..x.clone() };
        let (l1, l2) = (w.at(&x1, 94_000 + count as u32), w.at(&y, 94_100 + count as u32));
        let m = Two::gather(&shown(&l1), &shown(&l2), 6_300, false);
        assert_eq!(m.is_ok(), taken, "the model, count {count}");
        let out = m.unwrap_or_else(|_| script_gather(&l1, &l2).expect("arithmetic"));
        assert_eq!(accepted(&gather_as(&w, &l1, &l2, &out, l1.value + l2.value, false, 94_200 + count as u32, 6_300), &w.keys), taken, "count {count}");
    }
    let legs7: Vec<XLeg> = (0..7).map(|k| leg(&w, &w.m1, SC * (k + 1), LONG, P10)).collect();
    for (count, legs, taken) in [(1_007i64, legs7.clone(), false), (2_002, legs7[..2].to_vec(), true), (1_000, vec![], false)] {
        let z = Two { count, legs, ..x.clone() };
        let lz = w.at(&z, 94_300 + count as u32);
        let ep = z.net_entry(0, 1).unwrap_or(1);
        let m = z.net(z.pot(), 0, 1, ep, 6_000, 6_400, false);
        assert_eq!(m.is_ok(), taken, "the net's model, count {count}");
        if let Some(o) = m.ok().or_else(|| script_net(&z, 6_000, 0, 1, ep)) {
            assert_eq!(accepted(&net_as(&w, &lz, 0, 1, ep, &o, false, 94_400 + count as u32, 6_400), &w.keys), taken, "the net, count {count}");
            if let TwoNet::Goes(a) = &o {
                if taken {
                    assert_eq!(a.count, 1 + 2 * MARK, "a mark of 2 carried (written by hand: no script writes it)");
                }
            }
        }
    }
}

// ============================================================================ 6. a lie that writes a count its chain does not have

/// Item 1 and 6: an account whose count and chain disagree, written by a lie nobody disputed (B's false take on two legs
/// whose last row's second chain is of three legs), and what it can then do. Nobody's gather refuses it (B's time odd);
/// both keys' gather takes it as the first account and writes the mismatch on (its count the field's) and refuses it as
/// the second; no net takes it; every statement on it, of either side, is answered wrong at its end, so neither side
/// leaves it alone while the other disputes (T32-7: locked to unilateral exits); it is added to, handed on and closed
/// by both.
#[test]
fn t32_count_chain_lie() {
    let w = world();
    let x1 = w.ab(10, P10, false);
    let x2 = w.ab(5, P10 * 11 / 10, false);
    let two = Two::gather(&Shown { x: &x1, held: x1.pot(), landed: 6_000 }, &Shown { x: &x2, held: x2.pot(), landed: 6_000 }, 6_300, false).expect("gathered");
    let two = Two { at_will: 0, ..two };
    let acct = w.at(&two, 95_000);
    let p = [P10 * 9 / 10, P10 * 9 / 10];
    let (_, mut tk) = raw_take(&two, SIDE_B, KAS, &p, T0, two.pot());
    let forged: Vec<XLeg> = vec![XLeg { entry: p[0], ..two.legs[0] }, XLeg { entry: p[1], ..two.legs[1] }, leg(&w, &w.m1, SC, LONG, P10)];
    let n = tk.rows.len();
    tk.rows[n - 1].h = chain_of([0; 32], &forged);
    let key = two.b_key;
    let outs = Outs::read(&take_outs_of(&two, SIDE_B, T0, &tk.said(), &key, two.pot()).expect("outs")).expect("outs");
    let st = raw_stated(&two, KIND_ACCOUNT_TAKE, &tk, outs, T0, two.pot(), key);
    let s = w.stated(&acct, &st, &tk.said(), 95_001);
    let sg = ok("the lie applied", &tb::two_settle(&w.lib, &s, &w.script("KpfTChangeSettle"), w.payer(&w.f, &coin(&w.f, 95_002))).expect("applied"), &w.keys);
    let after = Two { legs: forged.clone(), ..two.bound(KIND_ACCOUNT_TAKE, SIDE_B, T0).took(SIDE_B, KAS, &tk.rows).expect("taken") };
    assert_eq!(sg.tx.outputs[0].script_public_key, hash_spk(&w.lib, &after.hash()), "the account the lie wrote: count 2, three legs in its chain");
    assert_eq!((after.count, after.legs.len(), after.b_time % 2), (2, 3, 1));
    let la = nth(&sg, 0, after.clone(), 7_000);
    let y = w.ab(2, P10, false);
    let ly = w.at(&y, 95_003);
    let t = (after.b_time + 1) as u64;
    refused_at("gathered by nobody", &gather_as(&w, &la, &ly, &script_gather(&la, &ly).expect("arithmetic"), la.value + ly.value, false, 95_004, t), &w.keys, 2);
    let (gb, one) = w.gather(&la, &ly, true, 95_005, t).expect("by both, as the first");
    ok("gathered by both as the first", &gb, &w.keys);
    assert_eq!((one.count, one.legs.len()), (3, 4), "the mismatch written on");
    let back = gather_as(&w, &ly, &la, &script_gather(&ly, &la).expect("arithmetic"), la.value + ly.value, true, 95_006, t);
    refused_at("gathered by both as the second", &back, &w.keys, 2);
    // Since T32-2: A's key alone takes it as the first, by A's own will (the lie was B's: B's time odd); B's alone,
    // the liar's, does not.
    let (ga, _) = w.gather(&la, &ly, By::A, 95_007, t).expect("by A alone, as the first");
    ok("gathered by A alone as the first", &ga, &w.keys);
    refused_at("gathered by B alone: the liar's", &gather_as(&w, &la, &ly, &script_gather(&la, &ly).expect("arithmetic"), la.value + ly.value, By::B, 95_008, t), &w.keys, 2);
    for (ia, ib) in [(0usize, 1usize), (0, 2), (1, 2)] {
        if let Some(o) = script_net(&Two { count: 3, ..after.clone() }, 7_000, ia, ib, after.net_entry(ia, ib).unwrap_or(0)) {
            refused_at("netted by both", &net_as(&w, &la, ia, ib, after.net_entry(ia, ib).unwrap_or(0), &o, true, 95_010 + ia as u32 + ib as u32, t), &w.keys, 1);
        }
    }
    // Every statement on it is answered wrong, whatever its trace: of the count's rows, or of the chain's.
    let t1 = after.b_time + 99;
    let pa = [P10, P10, P10];
    for (kind, side) in [(KIND_ACCOUNT_TAKE, SIDE_A), (KIND_ACCOUNT_LEAVE, SIDE_A), (KIND_ACCOUNT_LIQ, SIDE_B), (KIND_ACCOUNT_LEAVE, SIDE_B)] {
        for rows_n in [2usize, 3] {
            let y = Two { legs: forged[..rows_n].to_vec(), ..after.clone() };
            let (st, tk) = if kind == KIND_ACCOUNT_TAKE {
                raw_take(&y, side, PAY_MIN, &pa[..rows_n], t1, la.value as i64)
            } else {
                raw_end(&y, kind, side, &pa[..rows_n], 0, 0, &[(after.a_key, after.a_margin.max(PAY_MIN)), (after.b_key, after.b_margin.max(PAY_MIN))], t1, la.value as i64)
            };
            let st = Stated { position: after.bound(kind, side, t1).hash(), ..st };
            let q = pointed_raw(&w, &st, 95_100);
            let on = after.bound(kind, side, t1);
            let name = if kind == KIND_ACCOUNT_TAKE { "KpfTStepEnd2" } else { "KpfTStepLiq2" };
            for verdict in [true, false] {
                let (b, _) = tb::two_answer_end(&w.lib, &q, &on, &tk, &w.script(name), xk(&w.c), w.payer(&w.c, &coin(&w.c, 95_101)), Some(verdict)).expect("an answer");
                assert_eq!(accepted(&b, &w.keys), !verdict, "kind {kind} side {side} with {rows_n} rows: the verdict {verdict}");
            }
        }
    }
    ok("added to", &tb::two_add(&w.lib, &la, &w.script("KpfTAdd2"), SIDE_A, KAS, w.payer(&w.f, &[fund_at(xk(&w.f), 95_200, 7_000)])).expect("added").0, &w.keys);
    ok("closed by both", &tb::two_both(&w.lib, &la, &w.script("KpfTBoth2"), after.pot() / 2, la.value as i64 - after.pot() / 2, w.payer(&w.f, &coin(&w.f, 95_201))).expect("closed"), &w.keys);
}

// ============================================================================ 7. the forms apart, of three legs

fn zeros(e: &silverscript_abi::SilEntryArtifact) -> Vec<ArtifactValue> {
    e.params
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
        .collect()
}

/// Input 1 runs `name.entry` with `vals`, argument `k` a push of `shown` whatever its type, beside an object of the
/// state `h` at input 0 that it names (as `two_step1.rs`'s `hand`): whether input 1 fails.
#[allow(clippy::too_many_arguments)]
fn hand_fails(w: &W, name: &str, entry: &str, mut vals: Vec<ArtifactValue>, k: usize, shown: &[u8], h: &[u8; 32], value: u64) -> bool {
    use kaspa_consensus_core::tx::CovenantBinding;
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
        let mark = kpf_protocol::tx::push_data(&vec![0xcd; mark_len]);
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
        UtxoEntry::new(value, kaspa_txscript::pay_to_script_hash_script(&obj), 6_000, false, Some(w.oid)),
        UtxoEntry::new(10 * KAS as u64, kaspa_txscript::pay_to_script_hash_script(&code), 6_000, false, Some(lid)),
    ];
    let outs = vec![
        TransactionOutput { value, script_public_key: hash_spk(&w.lib, h), covenant: Some(CovenantBinding { authorizing_input: 0, covenant_id: w.oid }) },
        TransactionOutput { value: 10 * KAS as u64 + 200_000, script_public_key: kaspa_txscript::pay_to_script_hash_script(&code), covenant: Some(CovenantBinding { authorizing_input: 1, covenant_id: lid }) },
    ];
    let tx = kaspa_consensus_core::tx::Transaction::new(1, ins, outs, 0, Default::default(), 0, vec![]);
    kpf_protocol::verify::run_inputs(&tx, &entries, kpf_protocol::verify::Meter::Free)[1].is_err()
}

/// Item 7: every parameter of every entry of the 87 that is not one of the nine that take an account of two by type,
/// shown an account of two of THREE legs of two markets (its moving part of 183 bytes, its own fixed part, terms and
/// root at the parameters of those names, zeros elsewhere) beside that account, fails; and does so as it fails on one
/// leg. The nine take it past their size checks (shown by the tests at the engine).
#[test]
fn t32_forms_three_legs() {
    let w = world();
    let three = {
        let a = w.matched(&w.m1, &w.a, &w.b, 10, P10, 20 * KAS, 20 * KAS, true);
        let b = w.matched(&w.m1, &w.b, &w.a, 4, P10 * 11 / 10, 8 * KAS, 8 * KAS, true);
        let c = w.matched(&w.m2, &w.a, &w.b, 3, 2 * P10, 12 * KAS, 12 * KAS, true);
        let g = |x: &Two, y: &Two| Two::gather(&Shown { x, held: x.pot(), landed: 6_000 }, &Shown { x: y, held: y.pot(), landed: 6_000 }, 1_000_000, false).expect("gathered");
        g(&g(&a, &b), &c)
    };
    let one = w.ab(10, P10, false);
    let mut runs = 0;
    let nine = ["KpfTAdd2.add", "KpfTBoth2.both", "KpfTChange2.state", "KpfTStepEnd2.answer", "KpfTStepLiq2.answer", "KpfTStepPrice2.answer", "KpfTPass2.pass", "KpfTGather2.gather", "KpfTNet2.net"];
    for name in two_lib_names() {
        let base = kpf_protocol::thin_artifacts::base(name).unwrap_or_else(|| panic!("{name}"));
        let c = base.contracts.values().next().expect("one contract");
        for (entry, e) in &c.entries {
            if nine.contains(&format!("{name}.{entry}").as_str()) {
                continue;
            }
            for (k, p) in e.params.iter().enumerate() {
                let len = match &p.ty {
                    TypeArtifact::FixedBytes { len } => Some(*len),
                    TypeArtifact::Bytes => None,
                    _ => continue,
                };
                if let Some(l) = len {
                    if ![138usize, 171, 180, 183].contains(&l) {
                        continue;
                    }
                }
                let mut verdicts = vec![];
                for x in [&three, &one] {
                    let mut vals = zeros(e);
                    for (i, q) in e.params.iter().enumerate() {
                        let qlen = match &q.ty {
                            TypeArtifact::FixedBytes { len } => *len,
                            _ => 0,
                        };
                        match q.name.as_str() {
                            "slotLen" => vals[i] = ArtifactValue::Int(kpf_protocol::thin_artifacts::kit().object_len() as i64),
                            "fixed" if qlen == 32 => vals[i] = ArtifactValue::Bytes(x.fixed_hash().to_vec()),
                            "terms" if qlen == 90 => vals[i] = ArtifactValue::Bytes(x.terms()),
                            "root" if qlen == 32 => vals[i] = ArtifactValue::Bytes(x.legs_root().to_vec()),
                            "form" if matches!(q.ty, TypeArtifact::Bytes) => vals[i] = ArtifactValue::Bytes(x.form()),
                            _ if qlen == 183 && i != k => vals[i] = ArtifactValue::Bytes(x.moving()),
                            _ => {}
                        }
                    }
                    verdicts.push(hand_fails(&w, name, entry, vals, k, &x.moving(), &x.hash(), x.pot() as u64));
                }
                assert!(verdicts[0], "{name}.{entry}: `{}` took an account of two of three legs", p.name);
                assert_eq!(verdicts[0], verdicts[1], "{name}.{entry}: `{}`: three legs and one differ", p.name);
                runs += 1;
            }
        }
    }
    println!("t32_forms_three_legs: {runs} parameters of the 87 shown an account of two of three legs, each refused as on one leg");
    assert!(runs >= 60, "{runs}");
}

/// Item 9, checks the builder's tests leave unpinned (a mutation that removed any of them would pass `two_legs.rs`):
/// the gather's third place naming the second (`who[2] == who[1]`), the net's three places naming one input, and a net
/// that ends the account writing nothing under the id. Each refused here at the script's input by that check alone.
/// Without the first two a copy names at a place it never reads an object its slot then lets go (KpfSlot trusts any
/// script of the library that names it).
#[test]
fn t32_unpinned_checks() {
    let w = world();
    let who = |v: [i64; 3]| bv(&v.iter().flat_map(|x| sm8(*x)).collect::<Vec<u8>>());
    let (x1, x2) = (w.ab(10, P10, false), w.ab(4, P10, false));
    let (good, _) = w.gather(&w.at(&x1, 96_000), &w.at(&x2, 96_001), false, 96_002, 6_300).expect("a gather");
    ok("the gather", &good, &w.keys);
    refused_at("the gather's third place naming the funder's coin", &with_arg(&good, 2, 0, who([0, 1, 3])), &w.keys, 2);
    let two = Two { legs: vec![leg(&w, &w.m1, 2 * SC, LONG, P10), leg(&w, &w.m1, 2 * SC, SHORT, P10 * 11 / 10)], count: 2, a_price: 0, b_price: MARGIN_MAX, ..x1.clone() };
    let lt = w.at(&two, 96_010);
    let (nb, net) = w.net(&lt, 0, 1, 0, false, 96_011, 6_300).expect("a net that ends it");
    assert!(matches!(net, TwoNet::Ends { .. }));
    let sg = ok("the end", &nb, &w.keys);
    refused_at("the net's second place elsewhere", &with_arg(&nb, 1, 0, who([0, 2, 0])), &w.keys, 1);
    refused_at("the net's third place elsewhere", &with_arg(&nb, 1, 0, who([0, 0, 2])), &w.keys, 1);
    // An account more under the id beside the end's payments, funded from the change.
    let mut more = nb.clone();
    more.tx.outputs[0].value -= NOTE_MIN as u64;
    more.tx.outputs.insert(2, TransactionOutput { value: NOTE_MIN as u64, script_public_key: hash_spk(&w.lib, &x1.hash()), covenant: Some(kaspa_consensus_core::tx::CovenantBinding { authorizing_input: 0, covenant_id: w.oid }) });
    more.output_labels.insert(2, "an account more".into());
    refused_at("an account written under the id at an end", &more, &w.keys, 1);
    println!("t32_unpinned_checks: the end paid {} outputs; each check refused alone", sg.tx.outputs.len());
    // What a fill of the two costs its sender (the supply a stranger's gathers need): a match.
    let t = w.tpl(&w.m1);
    let lo = order(&t, xk(&w.a), LONG, 10, P10, 20 * KAS);
    let so = order(&t, xk(&w.b), SHORT, 10, P10, 20 * KAS);
    let l = OLive { s: lo, value: lo.value() as u64, id: Some(w.oid), op: op(96_020), daa: 6_000 };
    let sh = OLive { s: so, value: so.value() as u64, id: Some(w.oid), op: op(96_021), daa: 6_000 };
    let (mb, _) = tb::two_match(&w.lib, &t, &l, &sh, &w.script("KpfTMatch2"), SC, P10, w.payer(&w.f, &coin(&w.f, 96_022))).expect("matched");
    let ms = ok("a fill", &mb, &w.keys);
    println!("T32-3: a fill (a match) costs its sender {} sompi of fee and 200,000 to the copy", ms.fee);
}

/// Item 3 and 6, T32-2, turned round. B, with margin above its floor, takes 0.1 KAS (a right take, applied) on its
/// account with A, A long 10 at 10: B's time is odd, so neither nobody's signature nor B's alone gathers that account
/// again. A then sells 10 to B (its hedge): a second account. Until B's time has passed (R3: a gather's coin lands
/// after all four sides' times) A cannot gather the two either, and B may step A's short in the second account at 10.2
/// KAS (right at the engine): that window stays. From B's time A's key alone (A's time even in both) gathers the two,
/// the two together are not below A's maintenance, and A's key alone nets them: the only two legs cancel whole and the
/// account ends, each paid its margin. The step B tried has no account left to be stated on.
#[test]
fn t32_counterparty_splits_margin() {
    let w = world();
    let x1 = w.ab(10, P10, false);
    let acct = w.at(&x1, 97_000);
    let (st, tk) = x1.take(SIDE_B, PAY_MIN, &[P10], T0, x1.pot()).expect("B takes 0.1 KAS at 10");
    let s = w.stated(&acct, &st, &tk.said(), 97_001);
    let sg = ok("applied", &tb::two_settle(&w.lib, &s, &w.script("KpfTChangeSettle"), w.payer(&w.f, &coin(&w.f, 97_002))).expect("applied"), &w.keys);
    let after = x1.bound(KIND_ACCOUNT_TAKE, SIDE_B, T0).took(SIDE_B, PAY_MIN, &tk.rows).expect("taken");
    let l1 = nth(&sg, 0, after.clone(), 7_000);
    let x2 = w.matched(&w.m1, &w.b, &w.a, 10, P10, 6 * KAS, 6 * KAS, false);
    let l2 = w.live(&x2, x2.pot(), 7_000, 97_003);
    let t = (after.b_time + 1) as u64;
    let would = script_gather(&l1, &l2).expect("arithmetic");
    // The attack as it ran: nobody's gather refused; B's alone refused too (B stated).
    assert!(Two::gather(&shown(&l1), &shown(&l2), t as i64, false).is_err());
    refused_at("A's two accounts gathered by nobody", &gather_as(&w, &l1, &l2, &would, l1.value + l2.value, false, 97_004, t), &w.keys, 2);
    assert!(Two::gather(&shown(&l1), &shown(&l2), t as i64, By::B).is_err());
    refused_at("gathered by B's key alone: B stated", &gather_as(&w, &l1, &l2, &would, l1.value + l2.value, By::B, 97_006, t), &w.keys, 2);
    // Before B's time A's alone is refused (R3), and B steps A's short in the second account: the window that stays.
    assert!(Two::gather(&shown(&l1), &shown(&l2), t as i64 - 2, By::A).is_err(), "R3: not before B's time");
    refused_at("gathered by A alone a DAA before B's time", &gather_as(&w, &l1, &l2, &would, l1.value + l2.value, By::A, 97_007, t - 2), &w.keys, 2);
    let up = P10 * 102 / 100;
    let (st2, tk2, e) = x2.liq(SIDE_B, &[up], T0, x2.pot()).expect("B steps A's short");
    assert!(states(&w, &l2, &st2, &tk2.said(), 97_005));
    end_is(&w, "B's step of A's hedge, within B's own time", &x2, &st2, &tk2, true);
    // From B's time: A's key alone gathers the two, and nets them.
    let (gb, one) = w.gather(&l1, &l2, By::A, 97_008, t).expect("gathered by A alone");
    let gs = ok("gathered by A's key alone", &gb, &w.keys);
    assert_eq!(one.b_time % 2, 1, "B's time kept odd: B never gathers or nets it alone");
    let rows = one.trace_without(&[up, up], 0);
    assert!(one.bound(KIND_ACCOUNT_LIQ, SIDE_A, 9_200).ended(KIND_ACCOUNT_LIQ, SIDE_A, 0, &rows, &one.b_key).is_none(), "together A is not below its maintenance");
    let lone = nth(&gs, 0, one.clone(), t);
    assert!(one.net(lone.value as i64, 0, 1, 0, t as i64, t as i64 + 2 * LATE, false).is_err(), "by nobody: B stated");
    assert!(one.net(lone.value as i64, 0, 1, 0, t as i64, t as i64 + 2 * LATE, By::B).is_err(), "by B alone: B stated");
    let (nb, net) = w.net(&lone, 0, 1, 0, By::A, 97_009, t + 2 * LATE as u64).expect("netted by A alone");
    let ns = ok("netted by A's key alone", &nb, &w.keys);
    let TwoNet::Ends { pay_a, pay_b } = net else { panic!("the only two legs cancel whole") };
    assert_eq!(pay_a + pay_b, one.pot(), "each paid its margin");
    assert!(ns.tx.outputs.iter().all(|o| o.covenant.map(|c| c.covenant_id) != Some(w.oid)), "no account left to step");
    println!("T32-2 turned round: B's take of 0.1 KAS; within B's time B may still step A's short in the second account for a fee of {} KAS; from it A's key alone gathers and nets the two, and the account ends: A paid {} KAS, B {} KAS", kas(e.fee), kas(pay_a), kas(pay_b));
}

// ============================================================================ round two: the corrections of d02b776

/// Round two, item 4: the four signers (nobody, A alone, B alone, both) drawn evenly over 2,000 gathers and 2,000 nets
/// of this review's generator, each side's time nothing, even, odd, past or to come in each account, turned or not,
/// the coin at both edges of each hold (a landing and two latenesses, a DAA before and at it) and of the times: the
/// engine takes exactly what the model takes, each built with the output the script itself would write.
#[test]
fn t32b_signers_random() {
    let w = world();
    let mut r = Rng(0x7_32b1);
    let signers = [By::Nobody, By::A, By::B, By::Both];
    let tm = |r: &mut Rng| r.pick(&[0i64, 0, 2, 6_100, 6_101, 6_001, 6_400, 6_501]);
    let (mut gt, mut gr, mut nt, mut nr) = ([0usize; 4], 0, [0usize; 4], 0);
    for i in 0..2_000u32 {
        let m = r.one_in(3);
        let (n1, n2) = (r.range(1, 3) as usize, r.range(1, 3) as usize);
        let mut x1 = hand_acct(&w, &mut r, &w.a, &w.b, n1, m);
        let mut x2 = if r.one_in(2) { hand_acct(&w, &mut r, &w.b, &w.a, n2, m) } else { hand_acct(&w, &mut r, &w.a, &w.b, n2, m) };
        if !m {
            let head = *x1.legs.last().expect("a leg");
            for l in &mut x2.legs {
                *l = XLeg { size: l.size, dir: l.dir, entry: l.entry, ..head };
            }
        }
        for x in [&mut x1, &mut x2] {
            (x.a_time, x.b_time, x.at_will) = (tm(&mut r), tm(&mut r), r.pick(&[0, 0, 6_200]));
            (x.a_margin, x.b_margin) = (r.range(NOTE_MIN, 50 * KAS), r.range(NOTE_MIN, 50 * KAS));
        }
        let (d1, d2) = (r.pick(&[6_000u64, 6_150]), r.pick(&[6_000u64, 6_100]));
        let (l1, l2) = (w.live(&x1, x1.pot(), d1, 110_000 + 2 * i), w.live(&x2, x2.pot(), d2, 110_001 + 2 * i));
        let coin = r.pick(&[d1 + 199, d1 + 200, d2 + 199, d2 + 200, 6_000, 6_400, 6_501, 6_600]);
        let k = (i % 4) as usize;
        let model = Two::gather(&shown(&l1), &shown(&l2), coin as i64, signers[k]);
        let out = model.clone().ok().or_else(|| script_gather(&l1, &l2)).expect("arithmetic");
        let got = accepted(&gather_as(&w, &l1, &l2, &out, l1.value + l2.value, signers[k], 120_000 + i, coin), &w.keys);
        assert_eq!(got, model.is_ok(), "gather {i} by {:?}: the model {:?}", signers[k], model.as_ref().err());
        if got {
            gt[k] += 1;
        } else {
            gr += 1;
        }
    }
    for i in 0..2_000u32 {
        let n = r.range(2, 4) as usize;
        let legs: Vec<XLeg> = (0..n).map(|_| leg(&w, &w.m1, r.range(SC / 10, 20 * SC), r.pick(&[LONG, SHORT]), r.range(P10 / 2, 2 * P10))).collect();
        let x = Two { count: n as i64, legs, a_margin: r.range(5 * KAS, 80 * KAS), b_margin: r.range(5 * KAS, 80 * KAS), a_cushion: r.range(0, 10 * KAS), b_cushion: r.range(0, 10 * KAS), a_price: 0, b_price: MARGIN_MAX, at_will: r.pick(&[0, 0, 6_300]), a_time: tm(&mut r), b_time: tm(&mut r), ..w.ab(1, P10, false) };
        let ep = x.net_entry(0, 1).unwrap_or(0);
        let d = r.pick(&[6_000u64, 6_150]);
        let coin = r.pick(&[d + 199, d + 200, 6_299, 6_300, 6_600, 6_000]);
        let k = (i % 4) as usize;
        let lx = w.live(&x, x.pot(), d, 130_000 + i);
        let model = x.net(x.pot(), 0, 1, ep, d as i64, coin as i64, signers[k]);
        let out = model.clone().ok().or_else(|| script_net(&x, d as i64, 0, 1, ep)).unwrap_or_else(|| TwoNet::Goes(x.clone()));
        let got = accepted(&net_as(&w, &lx, 0, 1, ep, &out, signers[k], 140_000 + i, coin), &w.keys);
        assert_eq!(got, model.is_ok(), "net {i} by {:?}: the model {:?}", signers[k], model.as_ref().err());
        if got {
            nt[k] += 1;
        } else {
            nr += 1;
        }
    }
    println!("t32b_signers_random: gathers taken by nobody, A, B, both {gt:?}, {gr} refused; nets {nt:?}, {nr} refused; the engine as the model in each");
    assert!(gt.iter().all(|t| *t >= 30) && nt.iter().all(|t| *t >= 30) && gr >= 500 && nr >= 500, "{gt:?} {gr} {nt:?} {nr}");
}

/// Round two, item 1: every end of a statement gives the account back with its stater's time odd. A's false take (a
/// sompi past its floor), disputed at its end and answered wrong by `KpfTStepEnd2`, restores the account with A's time
/// odd: A's key alone gathers it no more (at any later coin), nobody's neither; B's alone does, from A's time on.
#[test]
fn t32b_wrong_end_keeps_odd() {
    let w = world();
    let x = w.ab(10, P10, false);
    let acct = w.at(&x, 150_000);
    let p = [P10 * 11 / 10];
    let max = x.take_max(SIDE_A, &p);
    let (st, tk) = raw_take(&x, SIDE_A, max + 1, &p, T0, x.pot());
    let s = w.stated(&acct, &st, &tk.said(), 150_001);
    let q = OLive { s: Pointed { st, disputer: xk(&w.w), point: 0 }, value: s.value + st.bond as u64, id: Some(w.oid), op: op(150_002), daa: DISPUTED };
    let on = x.bound(KIND_ACCOUNT_TAKE, SIDE_A, T0);
    let (b, right) = tb::two_answer_end(&w.lib, &q, &on, &tk, &w.script("KpfTStepEnd2"), xk(&w.c), w.payer(&w.c, &coin(&w.c, 150_003)), None).expect("an answer");
    assert!(!right);
    let sg = ok("answered wrong", &b, &w.keys);
    let back = sg.tx.outputs.iter().position(|o| o.script_public_key == hash_spk(&w.lib, &on.hash())).expect("the account given back as bound");
    assert_eq!(on.a_time % 2, 1);
    let lb = nth(&sg, back, on.clone(), 7_000);
    let y = w.ab(3, P10, false);
    let ly = w.at(&y, 150_004);
    for (k, (by, coin_at, taken)) in [(By::A, 50_000u64, false), (By::Nobody, 50_000, false), (By::B, on.a_time as u64 - 1, false), (By::B, on.a_time as u64, true)].into_iter().enumerate() {
        let m = Two::gather(&shown(&lb), &shown(&ly), coin_at as i64, by);
        assert_eq!(m.is_ok(), taken, "{by:?} at {coin_at}");
        let out = m.ok().or_else(|| script_gather(&lb, &ly)).expect("arithmetic");
        assert_eq!(accepted(&gather_as(&w, &lb, &ly, &out, lb.value + ly.value, by, 150_010 + k as u32, coin_at), &w.keys), taken, "{by:?} at {coin_at}");
    }
}

/// Round two, T32-8: the winner that follows the tool's advice (`--take-surplus`, T32-5's remedy) hands the gathering
/// of that account to the loser for good. A's set-off realizes 6 KAS; A takes its surplus (a right take, applied): A's
/// time is odd. A then hedges with B (sells 4 at 11): A's key alone never gathers the hedge into the account (refused
/// at a coin 40,000 DAA later), nobody's neither; B's alone does, when B chooses. At 11.5 KAS B steps A's hedge for its
/// fee (right at the engine) where the two together, flat, could not be stepped.
#[test]
fn t32b_surplus_take_hands_over() {
    let w = world();
    let (s1, s2) = (w.ab(10, P10, false), w.matched(&w.m1, &w.b, &w.a, 6, P10 * 11 / 10, 20 * KAS, 20 * KAS, false));
    let x = Two::gather(&Shown { x: &s1, held: s1.pot(), landed: 6_000 }, &Shown { x: &s2, held: s2.pot(), landed: 6_000 }, 6_300, By::Nobody).expect("gathered");
    let Ok(TwoNet::Goes(y)) = x.net(x.pot(), 0, 1, 0, 6_000, 6_300, By::Nobody) else { panic!("set off") };
    let y = Two { at_will: 0, ..y };
    let ly = w.at(&y, 160_000);
    let p = [P10 * 11 / 10];
    let max = y.take_max(SIDE_A, &p);
    let (st, tk) = y.take(SIDE_A, max, &p, T0, y.pot()).expect("A takes its surplus");
    let s = w.stated(&ly, &st, &tk.said(), 160_001);
    let sg = ok("applied", &tb::two_settle(&w.lib, &s, &w.script("KpfTChangeSettle"), w.payer(&w.f, &coin(&w.f, 160_002))).expect("applied"), &w.keys);
    let after = y.bound(KIND_ACCOUNT_TAKE, SIDE_A, T0).took(SIDE_A, max, &tk.rows).expect("taken");
    let la = nth(&sg, 0, after.clone(), 7_000);
    let hedge = w.matched(&w.m1, &w.b, &w.a, 4, P10 * 11 / 10, 23 * KAS / 10, 23 * KAS / 10, false);
    let lh = w.live(&hedge, hedge.pot(), 7_000, 160_003);
    for (k, (by, coin_at, taken)) in [(By::A, 50_000u64, false), (By::Nobody, 50_000, false), (By::B, 50_000, true)].into_iter().enumerate() {
        let m = Two::gather(&shown(&la), &shown(&lh), coin_at as i64, by);
        assert_eq!(m.is_ok(), taken, "{by:?}");
        let out = m.ok().or_else(|| script_gather(&la, &lh)).expect("arithmetic");
        assert_eq!(accepted(&gather_as(&w, &la, &lh, &out, la.value + lh.value, by, 160_010 + k as u32, coin_at), &w.keys), taken, "{by:?}");
    }
    let up = P10 * 115 / 100;
    let (st2, tk2, e) = hedge.liq(SIDE_B, &[up], 9_200, hedge.pot()).expect("B steps A's hedge");
    assert!(states(&w, &lh, &st2, &tk2.said(), 160_020));
    end_is(&w, "B's step of A's hedge", &hedge, &st2, &tk2, true);
    let one = Two::gather(&shown(&la), &shown(&lh), 50_000, By::B).expect("together");
    let rows = one.trace_without(&[up, up], 0);
    assert!(one.bound(KIND_ACCOUNT_LIQ, SIDE_A, 50_000).ended(KIND_ACCOUNT_LIQ, SIDE_A, 0, &rows, &one.b_key).is_none(), "together A is not below its maintenance");
    println!("T32-8: A took its surplus of {} KAS (A's time {}): A's key never gathers its hedge into it; B steps the hedge for {} KAS", kas(max), after.a_time, kas(e.fee));
}

/// Round two, item 2: the hold. A stranger's best cadence is now once in two latenesses: a gather by nobody and a net by
/// A alone, in turn, at 7,000, 7,200, 7,400 and 7,600, each a DAA earlier refused; both signatures are not held (a net
/// by both one DAA after the account landed). The hold's new window, T32-9: A, near its maintenance, sells its 10 back
/// at 9.5 as a hedge; for 200 DAA after the hedge lands neither nobody's gather nor A's alone joins them, while B's step
/// of the first, stated at once, is right; together A could not be stepped.
#[test]
fn t32b_hold_cadence_and_hedge() {
    let w = world();
    let x0 = w.ab(10, P10, false);
    let mut cur = w.live(&x0, x0.pot(), 6_000, 170_000);
    let mut at = 7_000u64;
    for step in 0..4u32 {
        let by = if step % 2 == 0 { By::Nobody } else { By::A };
        let (b, next) = if step % 2 == 0 {
            let y = if step == 0 { w.ab(1, P10, false) } else { w.matched(&w.m1, &w.b, &w.a, 1, P10, 20 * KAS, 20 * KAS, false) };
            let ly = w.live(&y, y.pot(), at - 2 * LATE as u64, 170_100 + step);
            w.gather(&cur, &ly, by, 170_200 + step, at).expect("a gather")
        } else {
            let ep = cur.s.net_entry(0, 1).expect("an entry");
            let (b, net) = w.net(&cur, 0, 1, ep, by, 170_300 + step, at).expect("a net");
            let TwoNet::Goes(y) = net else { panic!("goes on") };
            (b, y)
        };
        let f = b.tx.inputs.len() - 1;
        // (T32-9, corrected: accounts that carry no time at will, touched by no gather, net or addition, join at once;
        // the one account they make carries one, and every respend of it after that is held two latenesses.)
        if step == 0 {
            assert!(accepted(&with_daa(&b, f, at - 1), &w.keys), "the first respend of accounts no gather touched is not held");
        } else {
            refused_at(&format!("respend {step} a DAA before two latenesses"), &with_daa(&b, f, at - 1), &w.keys, if step % 2 == 0 { 2 } else { 1 });
        }
        let sg = ok(&format!("respend {step} at {at}"), &b, &w.keys);
        cur = nth(&sg, 0, next, at);
        at += 2 * LATE as u64;
    }
    // Both: not held. An account that landed at 8,000, netted by both with a coin of 8,001.
    let two = Two { legs: vec![leg(&w, &w.m1, 2 * SC, LONG, P10), leg(&w, &w.m1, SC, SHORT, P10)], count: 2, a_price: 0, b_price: MARGIN_MAX, ..x0.clone() };
    let lt = w.live(&two, two.pot(), 8_000, 170_400);
    let (b, _) = w.net(&lt, 0, 1, 0, By::Both, 170_401, 8_001).expect("by both");
    ok("a net by both a DAA after the landing", &b, &w.keys);
    // The hedge's window.
    let x1 = Two { a_margin: 93 * KAS / 10, ..w.ab(10, P10, false) };
    let h = w.matched(&w.m1, &w.b, &w.a, 10, P10 * 95 / 100, 475 * KAS / 100, 475 * KAS / 100, false);
    let (l1, lh) = (w.live(&x1, x1.pot(), 6_000, 170_500), w.live(&h, h.pot(), 7_000, 170_501));
    let low = P10 * 945 / 1_000;
    let (st, tk, e) = x1.liq(SIDE_A, &[low], 7_000, x1.pot()).expect("B steps A's first account");
    assert!(states(&w, &l1, &st, &tk.said(), 170_502));
    end_is(&w, "B's step at once", &x1, &st, &tk, true);
    for (k, by) in [By::Nobody, By::A].into_iter().enumerate() {
        // (T32-9, corrected: the hedge, fresh from its match, joins the account it hedges with the first coin after it.)
        for (j, (coin_at, taken)) in [(7_001u64, true), (7_200, true)].into_iter().enumerate() {
            let m = Two::gather(&shown(&l1), &shown(&lh), coin_at as i64, by);
            assert_eq!(m.is_ok(), taken);
            let out = m.ok().or_else(|| script_gather(&l1, &lh)).expect("arithmetic");
            assert_eq!(accepted(&gather_as(&w, &l1, &lh, &out, l1.value + lh.value, by, 170_510 + 2 * k as u32 + j as u32, coin_at), &w.keys), taken, "{by:?} at {coin_at}");
        }
    }
    let one = Two::gather(&shown(&l1), &shown(&lh), 7_200, By::Nobody).expect("together");
    let rows = one.trace_without(&[low, low], 0);
    assert!(one.bound(KIND_ACCOUNT_LIQ, SIDE_A, 7_200).ended(KIND_ACCOUNT_LIQ, SIDE_A, 0, &rows, &one.b_key).is_none(), "together A is not below its maintenance");
    println!("T32-9, corrected: B's step of A's first account alone (fee {} KAS) would be right; A's hedge joins it at once, and together A is not stepped", kas(e.fee));
}

/// Round two, item 3: the sentinel at its edges and by the order of nets. (a) One leg left of 1,200 units at a scale of
/// 10^8: a cushion whose remainder is `(2^63 - 1) / scale` promises a price, one more promises nothing, for A's
/// cushion and for B's, at the engine as the model; a cover past the limit writes the limit. (b) T32-10: of three legs
/// (600 long at 10, 600 long at 30, 100 short at 20), merging first and then setting off promises a price where setting
/// off first and then merging writes the sentinel, for the same cushion: whoever nets first chooses, at the engine.
#[test]
fn t32b_sentinel_edges_and_order() {
    let w = world();
    let big = i64::MAX / SC;
    let pm = w.m1.p.price_max;
    let base = w.ab(1, P10, false);
    let two = |ca: i64, cb: i64, z: i64| Two { legs: vec![leg(&w, &w.m1, z / 2, LONG, 10 * KAS), leg(&w, &w.m1, z - z / 2, LONG, 10 * KAS)], count: 2, a_margin: 50_000 * KAS, b_margin: 50_000 * KAS, a_cushion: ca, b_cushion: cb, a_price: 0, b_price: MARGIN_MAX, at_will: 0, ..base.clone() };
    let mut n = 0u32;
    for (ca, cb, z, sentinel) in [(big, KAS, 1_200 * SC, false), (big + 1, KAS, 1_200 * SC, true), (KAS, big, 1_200 * SC, false), (KAS, big + 1, 1_200 * SC, true), (1_000_000_000_000_000, KAS, 1_000, false)] {
        let x = two(ca, cb, z);
        let lx = w.at(&x, 180_000 + n);
        let ep = x.net_entry(0, 1).expect("an entry");
        let TwoNet::Goes(y) = x.net(x.pot(), 0, 1, ep, 6_000, 6_400, By::Both).expect("taken") else { panic!("goes on") };
        assert_eq!(Some(TwoNet::Goes(y.clone())), script_net(&x, 6_000, 0, 1, ep));
        assert_eq!((y.a_price, y.b_price) == (0, MARGIN_MAX), sentinel, "ca {ca} cb {cb}");
        if z == 1_000 {
            assert_eq!(y.a_price, pm, "a cover past the limit writes the limit");
        }
        let (b, _) = w.net(&lx, 0, 1, ep, By::Both, 180_100 + n, 6_400).expect("built");
        ok("at the engine", &b, &w.keys);
        n += 1;
    }
    // (b) The order of nets.
    let legs = vec![leg(&w, &w.m1, 600 * SC, LONG, 10 * KAS), leg(&w, &w.m1, 600 * SC, LONG, 30 * KAS), leg(&w, &w.m1, 100 * SC, SHORT, 20 * KAS)];
    let acct = |c: i64| Two { legs: legs.clone(), count: 3, a_margin: 50_000 * KAS, b_margin: 50_000 * KAS, a_cushion: c, b_cushion: KAS, a_price: 0, b_price: MARGIN_MAX, at_will: 0, ..base.clone() };
    let goes = |r: kpf_protocol::error::Result<TwoNet>| match r {
        Ok(TwoNet::Goes(y)) => Some(Two { at_will: 0, ..y }),
        _ => None,
    };
    let first = |x: &Two| goes(x.net(x.pot(), 0, 1, x.net_entry(0, 1)?, 6_000, 6_400, By::Both)).and_then(|y| goes(y.net(y.pot(), 0, 1, 0, 6_000, 6_400, By::Both)));
    let second = |x: &Two| goes(x.net(x.pot(), 0, 2, 0, 6_000, 6_400, By::Both)).and_then(|y| goes(y.net(y.pot(), 0, 1, y.net_entry(0, 1)?, 6_000, 6_400, By::Both)));
    let none = |y: &Two| (y.a_price, y.b_price) == (0, MARGIN_MAX);
    let mut c = big;
    let found = loop {
        let (o1, o2) = (first(&acct(c)).expect("merge, set-off"), second(&acct(c)).expect("set-off, merge"));
        if none(&o1) != none(&o2) {
            break c;
        }
        c += big / 400;
        assert!(c < 2 * big, "no cushion found where the order chooses");
    };
    let x = acct(found);
    let mut outs = vec![];
    for (k, order) in [[(0usize, 1usize, true), (0, 1, false)], [(0, 2, false), (0, 1, true)]].into_iter().enumerate() {
        let mut cur = w.at(&x, 180_200 + k as u32);
        for (j, (ia, ib, merge)) in order.into_iter().enumerate() {
            let ep = if merge { cur.s.net_entry(ia, ib).expect("an entry") } else { 0 };
            let (b, net) = w.net(&cur, ia, ib, ep, By::Both, 180_300 + 10 * k as u32 + j as u32, 6_400).expect("built");
            let sg = ok("a net of the order", &b, &w.keys);
            let TwoNet::Goes(y) = net else { panic!("goes on") };
            cur = nth(&sg, 0, Two { at_will: y.at_will, ..y }, 6_400);
        }
        outs.push(cur.s.clone());
    }
    assert_ne!(none(&outs[0]), none(&outs[1]), "the order of the nets chooses the sentinel");
    println!("T32-10: a cushion of {} KAS on 1,100 units left: merge then set-off promises {:?}, set-off then merge {:?}", kas(found), (outs[0].a_price, outs[0].b_price), (outs[1].a_price, outs[1].b_price));
}

/// Round two, item 1, signatures of the one-side path: A's signature of the whole in B's place refused; the funder's
/// own signature of its coin (A funding A's gather alone) put in A's place refused (it signs another input); B's
/// signature in A's place refused.
#[test]
fn t32b_one_side_signatures() {
    let w = world();
    let x1 = Two { b_time: 7_001, ..w.ab(10, P10, false) };
    let x2 = w.ab(4, P10, false);
    let (l1, l2) = (w.at(&x1, 190_000), w.at(&x2, 190_001));
    let (b, _) = tb::two_gather(&w.lib, &l1, &l2, &w.script("KpfTGather2"), By::A, w.payer(&w.a, &[fund_at(xk(&w.a), 190_002, 7_001)])).expect("A alone, funded by A");
    let sg = ok("A alone", &b, &w.keys);
    let sig_of = |tx: &kaspa_consensus_core::tx::Transaction, k: &Keypair, i: usize| {
        let all = kpf_protocol::tx::sighash(tx, &sg.entries, i);
        let mut s = Secp256k1::new().sign_schnorr_no_aux_rand(&Message::from_digest(all), k).as_ref().to_vec();
        s.push(0x01);
        s
    };
    let verdict = |tx: &kaspa_consensus_core::tx::Transaction| kpf_protocol::verify::verify(tx, &sg.entries).is_ok();
    let sa = sig_of(&sg.tx, &w.a, 2);
    let place = |tx: &kaspa_consensus_core::tx::Transaction, old: &[u8], new: &[u8]| {
        let mut t = tx.clone();
        let ss = &mut t.inputs[2].signature_script;
        let at = ss.windows(old.len()).position(|x| x == old).expect("the place");
        ss.splice(at..at + old.len(), new.to_vec());
        t
    };
    assert!(verdict(&place(&sg.tx, &sa, &sa)), "the transaction as signed");
    // B's place holds 65 bytes of nothing: A's signature of the whole there.
    let zeros = [0u8; 65];
    let at_a = sg.tx.inputs[2].signature_script.windows(65).position(|x| x == sa.as_slice()).expect("A's");
    let mut t = sg.tx.clone();
    let ss = &mut t.inputs[2].signature_script;
    let at_b = ss[at_a + 65..].windows(65).position(|x| x == zeros).expect("B's place") + at_a + 65;
    ss.splice(at_b..at_b + 65, sa.clone());
    assert!(!verdict(&t), "A's signature in B's place");
    // The funder's signature of its own coin (input 3) in A's place.
    let fs = sg.tx.inputs[3].signature_script[1..66].to_vec();
    assert_eq!(fs[64], 0x01);
    assert!(!verdict(&place(&sg.tx, &sa, &fs)), "A's signature of its coin in A's place");
    assert!(!verdict(&place(&sg.tx, &sa, &sig_of(&sg.tx, &w.b, 2))), "B's signature in A's place");
}
