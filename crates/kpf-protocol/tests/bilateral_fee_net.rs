//! The net's twin of a bilateral position with a holding fee (docs/DESIGN-SWITCHES.md, its last section,
//! "T38's findings corrected, and the net's twin"): `KpfBiNetHoldingFee` run in the rusty-kaspa engine by
//! `bilateral_build::bilateral_net_fee`, against the model `Bilateral::net_fee` over random pairs of legs, fees and
//! signers, each accepted as the model writes it and refused a sompi or a unit off; and the model alone over many more:
//! from the net on the netted position owes no less than the two legs did unless the side it is paid to signs (then no
//! more), within its stated rounding; no fee is forgiven; and no time a sender picks moves value without the signature
//! of the side it costs. The stack the twin asks at its deepest run and the transactions' sizes are printed.

use kaspa_consensus_core::tx::{TransactionId, TransactionOutpoint};
use kaspa_consensus_core::Hash;
use kpf_protocol::bilateral::*;
use kpf_protocol::bilateral_build::{self as tb, bilateral_lib_genesis, bilateral_lib_scripts, code_of};
use kpf_protocol::cmarket::CMarket;
use kpf_protocol::cross::{XLeg, XTerms};
use kpf_protocol::oracle_build::{OBuilt, OLive, OSigned};
use kpf_protocol::state::{LONG, SHORT};
use kpf_protocol::thin_build::{LibScript, Payer};
use kpf_protocol::tx::{KeySet, KeyUtxo, MIN_FEE_RATE};
use secp256k1::{Keypair, Secp256k1, SecretKey};

mod stack;

const KAS: i64 = 100_000_000;
const SC: i64 = 100_000_000;
/// 10 KAS a unit.
const P10: i64 = 1_000_000_000;
const LATE: i64 = 100;
const DAY: i64 = 864_000;
/// Where the net's coin landed.
const FL: i64 = 40_000_000;

fn kp(seed: u8) -> Keypair {
    Keypair::from_secret_key(&Secp256k1::new(), &SecretKey::from_slice(&[seed; 32]).expect("a secret key"))
}
fn xk(k: &Keypair) -> [u8; 32] {
    k.x_only_public_key().0.serialize()
}
fn op(n: u32) -> TransactionOutpoint {
    let mut b = [0u8; 32];
    b[..4].copy_from_slice(&n.to_le_bytes());
    b[31] = 0x4e;
    TransactionOutpoint { transaction_id: TransactionId::from_bytes(b), index: 0 }
}
fn fund_at(key: [u8; 32], n: u32, daa: i64) -> KeyUtxo {
    KeyUtxo { outpoint: op(30_000 + n), amount: 1_000 * KAS as u64, daa: daa as u64, key }
}
fn terms() -> XTerms {
    XTerms { term: 6_048_000, mmr_bps: 500, g_bps: 50, liq_fee_bps: 50, keeper_fee_min: 10_000_000, carrier: 20_000_000, idle_daa: 864_000, grace_daa: 100, late_daa: LATE, quiet_daa: 20 }
}

struct W {
    a: Keypair,
    b: Keypair,
    f: Keypair,
    keys: KeySet,
    lib: [u8; 32],
    scripts: Vec<LibScript>,
    oid: Hash,
    m1: CMarket,
}

fn world() -> W {
    let (a, b, f) = (kp(1), kp(2), kp(9));
    let mut keys = KeySet::new();
    for k in [&a, &b, &f] {
        keys.add_keypair(*k);
    }
    let m1 = CMarket::testnet([0x53; 32], [0xc0; 32]);
    let funds = vec![fund_at(xk(&f), 1, 6_000)];
    // (A library of the twenty-eight of a reserve on either side too: 1,375 KAS at 11 KAS a copy.)
    let funds: Vec<kpf_protocol::tx::KeyUtxo> = funds.iter().map(|u| kpf_protocol::tx::KeyUtxo { amount: 2_000 * 100_000_000, ..u.clone() }).collect();
    let (g, lib) = bilateral_lib_genesis(1, 11 * KAS as u64, None, Payer { funds: &funds, change_to: xk(&f), rate: MIN_FEE_RATE }).expect("genesis");
    let gs = g.sign(&keys).expect("genesis signed");
    let scripts = bilateral_lib_scripts(&gs.tx, 6_000);
    W { a, b, f, keys, lib, scripts, oid: Hash::from_bytes([0x52; 32]), m1 }
}

impl W {
    fn script(&self, name: &str) -> LibScript {
        self.scripts.iter().find(|s| s.s == name).cloned().unwrap_or_else(|| panic!("{name}"))
    }
    fn tpl(&self) -> BilateralTerms {
        BilateralTerms { t: terms(), market: self.m1.id(), committee: self.m1.committee_id, scale: SC, price_max: self.m1.p.price_max, dispute_period: 600, bond_bps: 1_000 }
    }
    /// A position of A and B under the count's flag with these legs and fees, each side's margin `m`.
    fn pos(&self, legs: &[(XLeg, Option<HoldingFee>)], m: i64) -> Bilateral {
        let t = self.tpl();
        let fees: Vec<Option<HoldingFee>> = legs.iter().map(|(_, f)| *f).collect();
        Bilateral {
            t: t.t,
            legs: legs.iter().map(|(l, _)| *l).collect(),
            a_key: xk(&self.a),
            b_key: xk(&self.b),
            a_margin: m,
            b_margin: m,
            cooldown: 0,
            dispute_period: t.dispute_period,
            bond_bps: t.bond_bps,
            a_counter_margin: KAS,
            b_counter_margin: KAS,
            birth: [*b"a fee ne", *b"t's pos."],
            count: legs.len() as i64 + MARK * FEE_FLAG,
            a_cooldown: 0,
            b_cooldown: 0,
            fees: if fees.iter().any(|f| f.is_some()) { fees } else { vec![] },
        }
    }
    fn leg(&self, units_sc: i64, dir: i64, x: i64) -> XLeg {
        XLeg { dir, ..self.tpl().leg(units_sc, x) }
    }
    fn live(&self, x: &Bilateral, n: u32) -> OLive<Bilateral> {
        OLive { s: x.clone(), value: x.pot() as u64, id: Some(self.oid), op: op(n), daa: 6_000 }
    }
    fn payer<'a>(&self, funds: &'a [KeyUtxo]) -> Payer<'a> {
        Payer { funds, change_to: xk(&self.f), rate: MIN_FEE_RATE }
    }
}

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
}

fn accepted(b: &OBuilt, keys: &KeySet) -> Option<OSigned> {
    let sg = b.sign(keys).ok()?;
    kpf_protocol::verify::verify(&sg.tx, &sg.entries).is_ok().then_some(sg)
}

/// A random pair at the places 0 and 1 (a third leg sometimes after them): one direction or two, each leg with a fee of
/// either sign or none, clocks up to 30 days apart, sizes of whole units or not; who signs; the time the cancelled units
/// are paid to.
fn random_case(w: &W, x: &mut Rng) -> (Bilateral, usize, usize, By) {
    let fee = |x: &mut Rng, e: i64| -> Option<HoldingFee> {
        match x.range(0, 4) {
            0 => None,
            k => {
                let u = if k == 1 { x.range(1, 3) } else { x.range(1, e / 200) };
                Some(HoldingFee { fee: if x.range(0, 1) == 0 { u } else { -u }, from: x.range(1_000, 30 * DAY) })
            }
        }
    };
    let size = |x: &mut Rng| if x.range(0, 2) == 0 { SC * x.range(1, 600) } else { x.range(1, 600 * SC) };
    let (ea, eb) = (P10 + x.range(-P10 / 40, P10 / 40), P10 + x.range(-P10 / 40, P10 / 40));
    let da = if x.range(0, 1) == 0 { LONG } else { SHORT };
    let db = if x.range(0, 2) == 0 { da } else { 3 - da };
    let la = (w.leg(size(x), da, ea), fee(x, ea));
    let lb = (w.leg(size(x), db, eb), fee(x, eb));
    let mut legs = vec![la, lb];
    if x.range(0, 3) == 0 {
        legs.push((w.leg(SC * x.range(1, 5), LONG, P10), Some(HoldingFee { fee: 3, from: 2_000 })));
    }
    let by = [By::Nobody, By::A, By::B, By::Both][x.range(0, 3) as usize];
    (w.pos(&legs, 3_000 * KAS), 0, 1, by)
}

/// The time the tool pays the cancelled units to where they owe a fee on balance (a random time from the later clock to
/// the coin's landing), else 0.
fn time_of(y: &Bilateral, x: &mut Rng) -> i64 {
    let t = y.net_fee_time(0, 1, FL);
    if t == 0 {
        return 0;
    }
    let rl = [y.fee_of(0), y.fee_of(1)].iter().flatten().map(|f| f.from).max().unwrap_or(0);
    x.range(rl, FL)
}

// ============================================================================ the engine against the model

/// `KpfBiNetHoldingFee` at the engine over random pairs: each net the model takes is accepted as the model writes it,
/// and refused with a margin a sompi off, the merged leg's fee a unit more or less, or its clock a tick off; each net the
/// model refuses for want of the signature of the side a fee on balance is paid to is refused by the script too. The
/// most stack and the largest transaction are printed.
#[test]
fn net_twin_against_the_model_engine() {
    let w = world();
    let script = w.script("KpfBiNetHoldingFee");
    let funds = vec![fund_at(xk(&w.f), 2, FL)];
    let mut x = Rng(0x0b1f_ee01);
    let (mut taken, mut refused_by_sign, mut other_refusals, mut most, mut biggest, mut ends, mut merged_fee) = (0, 0, 0, 0usize, 0u64, 0, 0);
    for n in 0..48u32 {
        let (y, ia, ib, by) = random_case(&w, &mut x);
        let ep = y.net_entry(ia, ib).unwrap_or(0);
        let t = time_of(&y, &mut x);
        let pos = w.live(&y, 100 + n);
        match y.net_fee_full(y.pot(), ia, ib, ep, t, 6_000, FL, by) {
            Ok((net, fees)) => {
                let (b, net2) = tb::bilateral_net_fee(&w.lib, &pos, &script, ia, ib, ep, t, by, w.payer(&funds)).expect("built");
                assert_eq!(net, net2);
                let sg = accepted(&b, &w.keys).unwrap_or_else(|| panic!("case {n}: the model's net refused at the engine: {y:?} {by:?} t {t}"));
                let (failed, d) = stack::deepest_at(&sg, 1);
                assert!(!failed && d < 244);
                most = most.max(d);
                biggest = biggest.max(sg.mass.size);
                taken += 1;
                let fp = fees.merged.map(|m| m.fee).unwrap_or(0);
                let f = 2;
                match &net {
                    BilateralNet::Ends { .. } => ends += 1,
                    BilateralNet::Goes(next) => {
                        // (Both births carried, docs/DESIGN-LAYOUT-W3.md, "As built, build BIRTH"; a byte off refused.)
                        assert_eq!(next.birth, y.birth, "case {n}: KpfBiNetHoldingFee carries the births");
                        let mut nb = next.birth;
                        nb[(n as usize % 16) / 8][n as usize % 8] ^= 1;
                        let bad = tb::bilateral_net_fee_as(&w.lib, &pos, &script, ia, ib, ep, fp, t, &BilateralNet::Goes(Bilateral { birth: nb, ..next.clone() }), f, by, w.payer(&funds)).unwrap();
                        assert!(accepted(&bad, &w.keys).is_none(), "case {n}: the birth a byte off taken");
                        let off = Bilateral { a_margin: next.a_margin + 1, b_margin: next.b_margin - 1, ..next.clone() };
                        let bad = tb::bilateral_net_fee_as(&w.lib, &pos, &script, ia, ib, ep, fp, t, &BilateralNet::Goes(off), f, by, w.payer(&funds)).unwrap();
                        assert!(accepted(&bad, &w.keys).is_none(), "case {n}: a margin a sompi off taken");
                        if let Some(m) = fees.merged {
                            merged_fee += 1;
                            for (what, du, dfrom) in [("a unit more", m.fee.signum(), 0), ("a unit less", -m.fee.signum(), 0), ("a tick earlier", 0, -864), ("a tick later", 0, 864)] {
                                let mut z = next.clone();
                                z.fees[ia] = Some(HoldingFee { fee: m.fee + du, from: m.from + dfrom });
                                if z.fees[ia].is_some_and(|g| g.fee == 0) {
                                    continue;
                                }
                                let bad = tb::bilateral_net_fee_as(&w.lib, &pos, &script, ia, ib, ep, m.fee + du, t, &BilateralNet::Goes(z), f, by, w.payer(&funds)).unwrap();
                                assert!(accepted(&bad, &w.keys).is_none(), "case {n}: the merged leg's fee {what} taken");
                            }
                        }
                    }
                }
            }
            Err(e) if e.to_string().contains("the side it is paid to signs") => {
                // (What the model writes where both sign, signed as `by`: the script refuses it.)
                let (net, fees) = y.net_fee_full(y.pot(), ia, ib, ep, t, 6_000, FL, By::Both).expect("both sign");
                let fp = fees.merged.map(|m| m.fee).unwrap_or(0);
                let b = tb::bilateral_net_fee_as(&w.lib, &pos, &script, ia, ib, ep, fp, t, &net, 2, by, w.payer(&funds)).unwrap();
                assert!(accepted(&b, &w.keys).is_none(), "case {n}: a fee on balance netted without its payee's signature");
                refused_by_sign += 1;
            }
            Err(_) => other_refusals += 1,
        }
    }
    println!("KpfBiNetHoldingFee: {} bytes (KpfBiNet {}); {taken} nets at the engine ({ends} ended the position, {merged_fee} wrote a merged fee leg), {refused_by_sign} refused for the payee's signature, {other_refusals} refused by the model for other reasons; the most stack {most} of 244; the largest transaction {biggest} bytes", code_of("KpfBiNetHoldingFee").unwrap().len(), code_of("KpfBiNet").unwrap().len());
    assert!(taken > 20 && refused_by_sign > 5 && merged_fee > 6, "{taken} {refused_by_sign} {merged_fee}");
}

/// A fee on balance between two cancelled legs, its receiver's time: the twin refuses `t` before the later clock or after
/// the coin's landing, and a `t` where none is owed; where nobody or the payer alone signs it refuses the net whatever `t`.
#[test]
fn net_twin_reads_a_time_only_with_its_receivers_signature_engine() {
    let w = world();
    let script = w.script("KpfBiNetHoldingFee");
    let funds = vec![fund_at(xk(&w.f), 3, FL)];
    // A long 10 units paying 1,000 sompi a unit a day from day 1, A short 6 units of no fee: the cancelled 6 units owe
    // B 6,000 sompi... a day on balance (A pays), from day 1.
    let la = (w.leg(10 * SC, LONG, P10), Some(HoldingFee { fee: 1_000, from: DAY }));
    let lb = (w.leg(6 * SC, SHORT, P10), None);
    let y = w.pos(&[la, lb], 3_000 * KAS);
    let pos = w.live(&y, 7);
    let t = 20 * DAY;
    for by in [By::Nobody, By::A] {
        assert!(y.net_fee(y.pot(), 0, 1, 0, t, 6_000, FL, by).is_err(), "{by:?}");
    }
    let (net, fees) = y.net_fee_full(y.pot(), 0, 1, 0, t, 6_000, FL, By::B).expect("B, paid on balance, signs");
    assert_eq!(fees.cancelled, (6_000, 6 * 19_000), "19 days of 6,000 sompi, rounded down");
    let (b, _) = tb::bilateral_net_fee(&w.lib, &pos, &script, 0, 1, 0, t, By::B, w.payer(&funds)).unwrap();
    accepted(&b, &w.keys).expect("B signs alone");
    let both = y.net_fee_full(y.pot(), 0, 1, 0, t, 6_000, FL, By::Both).unwrap().0;
    let unsigned = tb::bilateral_net_fee_as(&w.lib, &pos, &script, 0, 1, 0, 0, t, &both, 2, By::A, w.payer(&funds)).unwrap();
    assert!(accepted(&unsigned, &w.keys).is_none(), "A alone, the payer, reads no time");
    // An early t costs B alone: what B is paid grows with t.
    let paid = |t: i64| y.net_fee_full(y.pot(), 0, 1, 0, t, 6_000, FL, By::B).unwrap().1.cancelled.1;
    assert!(paid(DAY) == 0 && paid(2 * DAY) < paid(10 * DAY) && paid(10 * DAY) < paid(FL));
    for (what, tt) in [("t before the later clock", DAY - 1), ("t after the coin landed", FL + 1)] {
        assert!(y.net_fee(y.pot(), 0, 1, 0, tt, 6_000, FL, By::Both).is_err(), "{what}");
        let bad = tb::bilateral_net_fee_as(&w.lib, &pos, &script, 0, 1, 0, 0, tt, &net, 2, By::B, w.payer(&funds)).unwrap();
        assert!(accepted(&bad, &w.keys).is_none(), "{what}");
    }
    // Two legs that owe each other nothing on balance (the same signed fee, opposite directions) read no time.
    let lc = (w.leg(6 * SC, SHORT, P10), Some(HoldingFee { fee: 1_000, from: 3 * DAY }));
    let z = w.pos(&[la, lc], 3_000 * KAS);
    let (net, fees) = z.net_fee_full(z.pot(), 0, 1, 0, 0, 6_000, FL, By::Nobody).expect("nobody signs");
    assert_eq!(fees.cancelled.0, 0);
    assert_eq!(fees.early, 6_000 * 2, "A, of the earlier clock, pays its 6 units' two days to the later clock");
    assert!(z.net_fee(z.pot(), 0, 1, 0, 5 * DAY, 6_000, FL, By::Both).is_err(), "no time where none is owed");
    let zpos = w.live(&z, 8);
    let (b, net2) = tb::bilateral_net_fee(&w.lib, &zpos, &script, 0, 1, 0, 0, By::Nobody, w.payer(&funds)).unwrap();
    assert_eq!(net, net2);
    accepted(&b, &w.keys).expect("by nobody, from the clocks alone");
    // Two such legs that cancel whole and are all the position has end it: A, of the earlier clock, pays its two days.
    let lf = (w.leg(6 * SC, LONG, P10), Some(HoldingFee { fee: 1_000, from: DAY }));
    let e2 = w.pos(&[lf, lc], 3_000 * KAS);
    let (net, _) = e2.net_fee_full(e2.pot(), 0, 1, 0, 0, 6_000, FL, By::Nobody).unwrap();
    assert_eq!(net, BilateralNet::Ends { pay_a: 3_000 * KAS - 12_000, pay_b: 3_000 * KAS + 12_000 });
    let (b, _) = tb::bilateral_net_fee(&w.lib, &w.live(&e2, 11), &script, 0, 1, 0, 0, By::Nobody, w.payer(&funds)).unwrap();
    accepted(&b, &w.keys).expect("the position ends");
}

/// The flag stays: two legs of one direction whose fees, of two payers, cancel to a day of nothing net to one leg of no
/// fee, and the position keeps the flag with no fee leg; it is checked as a position, netted again by the twin and
/// merged by the merge's twin (both signing); `KpfBiMerge` refuses it.
#[test]
fn the_flag_stays_where_the_last_fee_leg_is_netted_away_engine() {
    let w = world();
    let script = w.script("KpfBiNetHoldingFee");
    let funds = vec![fund_at(xk(&w.f), 4, FL)];
    // A long 10 units paying 500 sompi a unit, and A long 5 units paid 1,000: the days are 5,000 each way.
    let la = (w.leg(10 * SC, LONG, P10), Some(HoldingFee { fee: 500, from: DAY }));
    let lb = (w.leg(5 * SC, LONG, P10), Some(HoldingFee { fee: -1_000, from: 2 * DAY }));
    let lc = (w.leg(3 * SC, LONG, P10), None);
    let y = w.pos(&[la, lb, lc], 3_000 * KAS);
    let (net, fees) = y.net_fee_full(y.pot(), 0, 1, y.net_entry(0, 1).unwrap(), 0, 6_000, FL, By::Nobody).unwrap();
    assert_eq!((fees.merged, fees.early), (None, 5_000), "no fee left; A, of the earlier clock, pays a day of 5,000 sompi");
    let BilateralNet::Goes(z) = &net else { panic!("goes on") };
    assert!(z.flagged() && !z.has_fee() && z.legs.len() == 2);
    z.check().expect("a flagged position with no fee leg is a position");
    let (b, _) = tb::bilateral_net_fee(&w.lib, &w.live(&y, 9), &script, 0, 1, y.net_entry(0, 1).unwrap(), 0, By::Nobody, w.payer(&funds)).unwrap();
    let sg = accepted(&b, &w.keys).expect("netted");
    let zl = OLive { s: z.clone(), value: sg.tx.outputs[0].value, id: Some(w.oid), op: TransactionOutpoint { transaction_id: sg.tx.id(), index: 0 }, daa: 6_100 };
    // Netted again, by the twin: two legs of one market and direction, of no fee.
    let ep = z.net_entry(0, 1).unwrap();
    let (b2, _) = tb::bilateral_net_fee(&w.lib, &zl, &script, 0, 1, ep, 0, By::Both, w.payer(&[fund_at(xk(&w.f), 5, FL)])).unwrap();
    accepted(&b2, &w.keys).expect("the twin nets a flagged position of no fee leg");
    assert!(z.net(zl.value as i64, 0, 1, ep, 6_100, FL, By::Both).is_ok(), "KpfBiNet's model takes it too (its legs are of 111 bytes): the tool sends the twin");
    // Merged by the merge's twin with a fee position of the same two keys.
    let other = w.pos(&[(w.leg(2 * SC, SHORT, P10), Some(HoldingFee { fee: 7, from: 5_000 }))], 50 * KAS);
    let ol = OLive { s: other.clone(), ..w.live(&other, 10) };
    let (m, one) = tb::bilateral_merge_fee(&w.lib, &zl, &ol, &w.script("KpfBiMergeHoldingFee"), w.payer(&[fund_at(xk(&w.f), 6, FL)])).expect("merged");
    accepted(&m, &w.keys).expect("the merge's twin takes it");
    assert!(one.flagged() && one.has_fee());
    let s1 = Shown { x: z, held: zl.value as i64, landed: 6_100 };
    let s2 = Shown { x: &other, held: other.pot(), landed: 6_000 };
    assert!(merge_refusal(&s1, &s2, FL, By::Both).is_some(), "KpfBiMerge refuses a flagged position");
}

// ============================================================================ the model over many pairs

/// What A owes B of the legs `legs` (each with its fee) at `t`: the fees counted as a statement counts them.
fn owed(legs: &[(XLeg, Option<HoldingFee>)], t: i64) -> i64 {
    legs.iter().map(|(l, f)| f.map(|f| -f.a_gain(l, t)).unwrap_or(0)).sum()
}

/// The model over 20,000 random pairs. One direction, one payer: from the later clock on, the payer pays (what it paid at
/// the net and what the merged leg counts) no less than the two legs would have, within 2 sompi, unless the side it pays
/// signs (then no more, within 2 sompi); two payers: within a sompi a unit a day and a tick's fee of the earlier leg.
/// Opposite directions: at the time they are paid to, the cancelled units' fees are paid as the two would count them,
/// within a tick's fee of the earlier leg and 4 sompi, and an earlier time pays its receiver less. Where no time is read,
/// the net is the same whenever its coin landed.
#[test]
fn net_twin_owes_no_less_than_the_two_unless_its_payee_signs_model() {
    let w = world();
    let mut x = Rng(0x0b1f_ee02);
    let (mut s_one, mut s_two, mut opp, mut most_more, mut most_less) = (0, 0, 0, 0i64, 0i64);
    for _ in 0..20_000 {
        let (y, ia, ib, by) = random_case(&w, &mut x);
        let (la, lb) = (y.legs[ia], y.legs[ib]);
        let (fa, fb) = (y.fee_of(ia), y.fee_of(ib));
        let ep = y.net_entry(ia, ib).unwrap_or(0);
        let t = time_of(&y, &mut x);
        let Ok((net, fees)) = y.net_fee_full(y.pot(), ia, ib, ep, t, 6_000, FL, by) else { continue };
        let rl = [fa, fb].iter().flatten().map(|f| f.from).max().unwrap_or(0);
        let early = fa.zip(fb).map(|(p, q)| p.from.min(q.from)).unwrap_or(rl);
        let tick_e = [(la, fa), (lb, fb)].iter().filter_map(|(l, f)| f.map(|f| f.day(l))).max().unwrap_or(0) / 1_000;
        if t == 0 {
            // (No time read: another coin's landing changes nothing.)
            assert_eq!(y.net_fee_full(y.pot(), ia, ib, ep, 0, 6_000, FL + 7 * DAY, by).unwrap().1, fees);
        }
        if la.dir == lb.dir {
            let merged_leg = XLeg { size: la.size + lb.size, entry: ep, ..la };
            let after = |t: i64| -fees.to_a + fees.merged.map(|m| -m.a_gain(&merged_leg, t)).unwrap_or(0);
            let one_payer = !matches!((fa, fb), (Some(p), Some(q)) if p.a_pays(&la) != q.a_pays(&lb));
            let units = (la.size + lb.size) / SC + 1;
            for k in 0..8 {
                let tt = rl + k * 37 * DAY / 3 + x.range(0, DAY);
                if tt - early > 900 * DAY {
                    continue;
                }
                let (b4, af) = (owed(&[(la, fa), (lb, fb)], tt), after(tt));
                if one_payer {
                    // (A pays where what A owes is above nothing.)
                    let a_pays = b4 > 0 || af > 0;
                    let (payer_signed_off, d) = if a_pays { (by.b_signs(), af - b4) } else { (by.a_signs(), b4 - af) };
                    if payer_signed_off {
                        assert!(d <= 2, "the payee signed: the payer pays no more: {d} at {tt}: {y:?} {by:?}");
                    } else {
                        assert!(d >= -2, "the payer pays no less: {d} at {tt}: {y:?} {by:?}");
                    }
                    most_more = most_more.max(d);
                    most_less = most_less.min(d);
                } else {
                    let days = (tt - rl) / DAY + 1;
                    assert!((af - b4).abs() <= (units + 2) * days + tick_e + 4, "two payers: {} at {tt}: {y:?} {by:?}", af - b4);
                }
            }
            if one_payer {
                s_one += 1;
            } else {
                s_two += 1;
            }
        } else {
            let u = la.size.min(lb.size);
            let cut = |l: XLeg| XLeg { size: u, ..l };
            let at = if t == 0 { rl.max(1) } else { t };
            let b4 = owed(&[(cut(la), fa), (cut(lb), fb)], at);
            assert!((-fees.to_a - b4).abs() <= tick_e + 4, "opposite: the cancelled units paid {} where the two count {b4} at {at}: {y:?} {by:?}", -fees.to_a);
            if t > rl + DAY {
                let earlier = y.net_fee_full(y.pot(), ia, ib, ep, t - DAY, 6_000, FL, by).unwrap().1;
                let receiver_a = fees.cancelled.0 < 0;
                let gets = |f: &NetFees| if receiver_a { f.to_a } else { -f.to_a };
                assert!(gets(&earlier) <= gets(&fees), "an earlier time pays its receiver no more");
            }
            opp += 1;
        }
        let _ = net;
    }
    println!("the model: {s_one} nets of one payer, {s_two} of two payers, {opp} of opposite directions; one payer, after less before at the most {most_more} sompi, at the least {most_less}");
    assert!(s_one > 2_000 && s_two > 300 && opp > 2_000, "{s_one} {s_two} {opp}");
}
