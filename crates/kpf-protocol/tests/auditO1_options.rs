//! Options, step O1, the match of a series' book (`KpfOrderMatchOption`; docs/DESIGN-OPTIONS.md 2.2 to 2.5 and 9, "The
//! match"), at the engine. A library is written with the live library's scripts and the match beside them (no library's
//! genesis writes it yet); the orders stand under its id as a placement leaves them. Every refusal is an honest
//! forgery: the outputs the script would write were the one rule broken not there (`writes`, this file's mirror of the
//! script's arithmetic, held to the model `options::option_match` on every accepted match).
//!
//! - `match_p183o`: the page's example, a call of 10 units at K 10 and x 0.5: the premium of 5 KAS moved to the sompi, A
//!   at 0.2 and B at 15, the leg of 138 bytes, the mark and the base of 15; the stack and the size.
//! - `match_asks_and_base`: the asks of 2.4 (nothing for an order asking 0), the base at the holder's cap and at the
//!   maintenance's rate (cap 0: 5.25), a put, both orders marked, a fill in parts carrying the first landings and births.
//! - `match_refusals`: each rule of 2.4 broken alone, refused; each value written a sompi off, refused.

use kaspa_consensus_core::tx::{TransactionId, TransactionOutpoint};
use kaspa_consensus_core::Hash;
use kpf_protocol::bilateral::{match_stamp, side_birth, BilateralOrder, BilateralRest, BilateralTerms, Seed};
use kpf_protocol::bilateral_build as tb;
use kpf_protocol::cmarket::CMarket;
use kpf_protocol::committee::blake2b;
use kpf_protocol::cross::XTerms;
use kpf_protocol::option_build::{option_match_as, option_match_tx};
use kpf_protocol::options::{next_day_of, option_match, OptionMatched, Series, CALL, DAY_DAA, HOUR_DAA, PUT};
use kpf_protocol::oracle_build::{OBuilt, OLive, OSigned};
use kpf_protocol::state::{int8, sm8};
use kpf_protocol::thin_build::{hash_spk, LibScript, Payer};
use kpf_protocol::tx::{KeySet, KeyUtxo, MIN_FEE_RATE};
use secp256k1::{Keypair, Secp256k1, SecretKey};

#[allow(dead_code)]
mod stack;

const KAS: i64 = 100_000_000;
const SC: i64 = 100_000_000;
const CID: [u8; 32] = [0x63; 32];
const LANDED: u64 = 6_000;
/// The registry's id, which the orders and the positions stand under (not the library's).
const OID: [u8; 32] = [0x62; 32];

fn kp(seed: u8) -> Keypair {
    Keypair::from_secret_key(&Secp256k1::new(), &SecretKey::from_slice(&[seed; 32]).expect("a secret key"))
}
fn xk(k: &Keypair) -> [u8; 32] {
    k.x_only_public_key().0.serialize()
}
fn op(n: u32) -> TransactionOutpoint {
    let mut b = [0u8; 32];
    b[..4].copy_from_slice(&n.to_le_bytes());
    b[31] = 0x0f;
    TransactionOutpoint { transaction_id: TransactionId::from_bytes(b), index: 0 }
}
fn coin(who: &Keypair, n: u32) -> Vec<KeyUtxo> {
    vec![KeyUtxo { outpoint: op(10_000 + n), amount: 1_000 * KAS as u64, daa: LANDED, key: xk(who) }]
}
fn i9(v: i64) -> Vec<u8> {
    [&[0x08][..], &sm8(v)].concat()
}
fn p33(h: &[u8; 32]) -> Vec<u8> {
    [&[0x20][..], &h[..]].concat()
}

struct W {
    a: Keypair,
    b: Keypair,
    f: Keypair,
    keys: KeySet,
    lib: [u8; 32],
    script: LibScript,
    market: CMarket,
}

fn world() -> W {
    let (a, b, f) = (kp(1), kp(2), kp(9));
    let mut keys = KeySet::new();
    for k in [&a, &b, &f] {
        keys.add_keypair(*k);
    }
    let market = CMarket::testnet(Hash::from_bytes(CID).as_bytes(), [0xc0; 32]);
    let funds = vec![KeyUtxo { amount: 2_000 * KAS as u64, ..coin(&f, 1)[0] }];
    let mut names = tb::bilateral_lib_names();
    names.extend(kpf_protocol::option_artifacts::OPTION);
    let (g, lib) = tb::bilateral_lib_genesis_of(&names, 1, 11 * KAS as u64, None, Payer { funds: &funds, change_to: xk(&f), rate: MIN_FEE_RATE }).expect("genesis");
    let gs = g.sign(&keys).expect("genesis signed");
    let spk = tb::bilateral_script_spk("KpfOrderMatchOption").expect("the match is pinned");
    let i = gs.tx.outputs.iter().position(|o| o.script_public_key == spk).expect("the genesis writes the match");
    let script = OLive { s: "KpfOrderMatchOption", value: gs.tx.outputs[i].value, id: gs.tx.outputs[i].covenant.map(|c| c.covenant_id), op: TransactionOutpoint { transaction_id: gs.tx.id(), index: i as u32 }, daa: LANDED };
    W { a, b, f, keys, lib, script, market }
}

impl W {
    fn terms(&self) -> BilateralTerms {
        let t = XTerms { term: 6_048_000, mmr_bps: 500, g_bps: 50, liq_fee_bps: 50, keeper_fee_min: 10_000_000, carrier: 20_000_000, idle_daa: 864_000, grace_daa: 100, late_daa: 100, quiet_daa: 20 };
        BilateralTerms { t, market: self.market.id(), committee: self.market.committee_id, scale: SC, price_max: self.market.p.price_max, dispute_period: 600, bond_bps: 1_000 }
    }
    /// The series of the market: a call or a put at K, its first day after DAA 10,000.
    fn series(&self, code: i64, k: i64) -> Series {
        Series { terms: self.terms(), code, strike: k, day: next_day_of(&self.market.id(), 10_000, DAY_DAA) }
    }
    fn payer<'a>(&self, funds: &'a [KeyUtxo]) -> Payer<'a> {
        Payer { funds, change_to: xk(&self.f), rate: MIN_FEE_RATE }
    }
}

/// An order of the series `tpl` (its hash), standing under the library's id as a placement leaves it.
#[allow(clippy::too_many_arguments)]
fn order(_w: &W, tpl: [u8; 32], owner: &Keypair, way: i64, units: i64, limit: i64, margin: i64, ask: i64, cap: i64, n: u32) -> OLive<BilateralOrder> {
    let seed: Seed = [n as u8; 8];
    let o = BilateralOrder { tpl, owner: xk(owner), direction: way, left: units, price: limit, margin, tip: 0, counter_margin: ask, margin_cap: cap, min_fill: 0, expiry: 0, fee: 0, first: 0, seed };
    OLive { s: o, value: o.value() as u64, id: Some(Hash::from_bytes(OID)), op: op(n), daa: LANDED }
}

fn ok(what: &str, b: &OBuilt, keys: &KeySet) -> OSigned {
    let sg = b.sign(keys).unwrap_or_else(|e| panic!("{what}: the builder: {e}"));
    let v = kpf_protocol::verify::verify(&sg.tx, &sg.entries);
    assert!(v.is_ok(), "{what}: refused: {:?}", v.errors());
    sg
}
fn refused(what: &str, b: &OBuilt, keys: &KeySet) {
    let sg = b.sign(keys).unwrap_or_else(|e| panic!("{what}: the builder: {e}"));
    assert!(!kpf_protocol::verify::verify(&sg.tx, &sg.entries).is_ok(), "{what}: ACCEPTED");
}

/// What the script writes of a full fill of `long` and `short` of the series' bytes `t` (228, as given) for `n` at `x`,
/// with no rule held: the position's state hash and value, as the script computes them. Each order is used up (its
/// rest paid back where it is a payment).
fn writes(t: &[u8], long: &BilateralOrder, short: &BilateralOrder, n: i64, x: i64, landed: [u64; 2]) -> ([u8; 32], i64) {
    let v = |at: usize| int8(&t[at..at + 8]);
    let (mmr, sc, code, k) = (v(10), v(157), v(202), v(211));
    let quote = |n: i64, p: i64| (n / sc) * p + (n % sc) * (p / sc) + ((n % sc) * (p % sc)) / sc;
    let up = |w: i64, r: i64| (w / 10_000) * r + ((w % 10_000) * r + 9_999) / 10_000;
    let am = (long.margin / long.left) * n + ((long.margin % long.left) * n) / long.left;
    let bm = (short.margin / short.left) * n + ((short.margin % short.left) * n) / short.left;
    let pr = quote(n, x);
    let ns = if code == 3 { quote(n, k + x) } else { quote(n, k) };
    let (ka, wa, wb) = (long.margin_cap.max(mmr), long.counter_margin.max(mmr), short.counter_margin.max(mmr));
    let ca = if long.counter_margin > 0 { up(ns, wa) } else { 0 };
    let cb = if short.counter_margin > 0 { up(ns, wb) } else { 0 };
    let base = up(ns, ka).min(bm + pr);
    let leg = [&t[90..174], &i9(n), &i9(code + 8 * k), &i9(k), &t[219..228], &i9(x), &i9(0)].concat();
    let root = blake2b(&[&[0u8; 32][..], &leg].concat());
    let fixed = blake2b(&[i9(38), i9(base), t[..90].to_vec(), p33(&root)].concat());
    let (ba, bb) = (side_birth(&long.seed, landed[0] as i64), side_birth(&short.seed, landed[1] as i64));
    let g = ((long.direction / 10) % 2) * ((short.direction / 10) % 2);
    let ts = match_stamp(landed[0], landed[1]);
    let moving = [p33(&long.owner), p33(&short.owner), i9(am - pr), i9(bm + pr), i9(0), t[174..201].to_vec(), i9(ca), i9(cb), vec![0x08], ba.to_vec(), vec![0x08], bb.to_vec(), i9(1 + 1_000 * g), i9(ts), i9(ts)].concat();
    (blake2b(&[p33(&fixed), moving].concat()), am + bm)
}


/// A full fill built with the position `(hash, value)` written as given.
#[allow(clippy::too_many_arguments)]
fn build_as(w: &W, t: &[u8], long: &OLive<BilateralOrder>, short: &OLive<BilateralOrder>, n: i64, x: i64, pos: ([u8; 32], i64), k: u32) -> OBuilt {
    let f = coin(&w.f, k);
    let rest = |o: &OLive<BilateralOrder>, share: i64| {
        let back = o.value as i64 - share;
        if back >= 10_000_000 {
            BilateralRest::Back(back)
        } else {
            BilateralRest::Nothing
        }
    };
    let am = (long.s.margin / long.s.left) * n + ((long.s.margin % long.s.left) * n) / long.s.left;
    let bm = (short.s.margin / short.s.left) * n + ((short.s.margin % short.s.left) * n) / short.s.left;
    // (A position whose hash is the one given: an OptionMatched carries a position, so the builder is handed a model's
    // and its output replaced below.)
    let s = Series::from_bytes(t).unwrap_or_else(|_| w.series(CALL, 10 * KAS));
    let leg = s.leg(n, x);
    let x183 = kpf_protocol::bilateral::Bilateral {
        t: w.terms().t,
        legs: vec![],
        a_key: long.s.owner,
        b_key: short.s.owner,
        a_margin: am,
        b_margin: bm,
        cooldown: 0,
        dispute_period: 600,
        bond_bps: 1_000,
        a_counter_margin: 0,
        b_counter_margin: 0,
        birth: [[0; 8], [0; 8]],
        count: 1,
        a_cooldown: 0,
        b_cooldown: 0,
        fees: vec![],
    };
    let m = OptionMatched { position: kpf_protocol::options::OptionBilateral { x: x183, legs: vec![leg], base: 0, sid_a: [0; 32], sid_b: [0; 32] }, premium: 0, tips: 0, long: rest(long, am), short: rest(short, bm) };
    let mut b = option_match_as(&w.lib, t, long, short, &w.script, n, x, &m, w.payer(&f)).expect("built");
    let spk = hash_spk(&w.lib, &m.position.hash());
    let i = b.tx.outputs.iter().position(|o| o.script_public_key == spk).expect("the position's output");
    b.tx.outputs[i].script_public_key = hash_spk(&w.lib, &pos.0);
    b.tx.outputs[i].value = pos.1 as u64;
    b
}

/// The page's example (2.4, 3.3): A holds a call of 10 units at K 10 and x 0.5, bringing 5.2; B brings 10. The premium,
/// 5 KAS, moves to the sompi: A at 0.2, B at 15. The leg of 138 bytes (entry K, D, x, line 0), the mark 38 and the base,
/// B's 15 (A's cap of 1,500 bp of N_s, 105, is 15.75). Model and mirror agree; the engine takes it; its stack and size.
#[test]
fn match_p183o() {
    let w = world();
    let s = w.series(CALL, 10 * KAS);
    s.check().expect("a series of the market");
    assert_eq!(s.day % DAY_DAA, HOUR_DAA * s.hour());
    let (n, x) = (10 * SC, KAS / 2);
    let l = order(&w, s.hash(), &w.a, 1, n, x, 520_000_000, 0, 1_500, 1);
    let r = order(&w, s.hash(), &w.b, 2, n, x, 10 * KAS, 0, 0, 2);
    let f = coin(&w.f, 3);
    let (b, m) = option_match_tx(&w.lib, &s, &l, &r, &w.script, n, x, w.payer(&f)).expect("the match");
    assert_eq!(m.premium, 5 * KAS);
    assert_eq!((m.position.x.a_margin, m.position.x.b_margin, m.position.base), (20_000_000, 15 * KAS, 15 * KAS));
    assert_eq!((m.position.x.a_counter_margin, m.position.x.b_counter_margin), (0, 0), "orders asking 0 write no counter margin");
    let leg = &m.position.legs[0];
    assert_eq!((leg.size, leg.dir, leg.entry, leg.day, leg.premium, leg.line, leg.bytes().len()), (n, 3 + 8 * 10 * KAS, 10 * KAS, s.day, x, 0, 138));
    assert_eq!(writes(&s.bytes(), &l.s, &r.s, n, x, [LANDED, LANDED]), (m.position.hash(), m.position.x.pot()), "the mirror is the model");
    let sg = ok("P183-O matched", &b, &w.keys);
    assert_eq!(sg.tx.outputs[0].script_public_key, hash_spk(&w.lib, &m.position.hash()));
    let i = sg.input_labels.iter().position(|x| x == "KpfOrderMatchOption").expect("the match's input");
    let (failed, deepest) = stack::deepest_at(&sg, i);
    assert!(!failed && deepest < 244, "the match's stack: {deepest} of 244");
    println!("KpfOrderMatchOption: {} bytes; the match's stack held {deepest} items (of 244); the transaction {} bytes", kpf_protocol::option_artifacts::script("KpfOrderMatchOption").map(|c| c.len()).unwrap_or(0), sg.mass.size);
    // R of the writer at the match (the model, 2.6): at a price of 10, 5.00 at 5 % (a sompi a leg).
    let p = m.position.position();
    let t0 = LANDED as i64;
    assert_eq!(p.risk(2, &[10 * KAS], t0, 500).expect("R").total(), 5 * KAS + 1);
}

/// The asks and the base (2.4, 4 and 5): A asks 1,000 bp of N_s and B 600 (each its order's, above the maintenance);
/// the holder's cap 0 makes the base the maintenance's rate of N_s (5.25 on P183-O; c), the bond 1.05. A put, its
/// premium at most K. Both orders marked: the count 1,001. A fill in parts: what rests of each order carries its first
/// landing and its side's birth, and a second match of the rests at later landings is taken.
#[test]
fn match_asks_and_base() {
    let w = world();
    let s = w.series(CALL, 10 * KAS);
    let (n, x) = (10 * SC, KAS / 2);
    let l = order(&w, s.hash(), &w.a, 1, n, x, 520_000_000, 1_000, 1_500, 11);
    let r = order(&w, s.hash(), &w.b, 2, n, x, 11 * KAS, 600, 1_000, 12);
    let f = coin(&w.f, 13);
    let (b, m) = option_match_tx(&w.lib, &s, &l, &r, &w.script, n, x, w.payer(&f)).expect("the match");
    assert_eq!((m.position.x.a_counter_margin, m.position.x.b_counter_margin), (1_050_000_000, 630_000_000), "10 % and 6 % of N_s, 105 KAS");
    assert_eq!(m.position.base, 1_575_000_000, "the holder's cap of 1,500 bp of N_s, below B's 16 after the premium");
    ok("asks of both, the base at the holder's cap", &b, &w.keys);
    // A cap of 0, nothing asked: the base is the maintenance's rate of N_s, 5.25, and either side's bond 1.05 (c).
    let (l0, r0) = (order(&w, s.hash(), &w.a, 1, n, x, 520_000_000, 0, 0, 17), order(&w, s.hash(), &w.b, 2, n, x, 10 * KAS, 0, 0, 18));
    let f = coin(&w.f, 19);
    let (b, m) = option_match_tx(&w.lib, &s, &l0, &r0, &w.script, n, x, w.payer(&f)).expect("the match");
    assert_eq!(m.position.base, 525_000_000, "a cap of 0: the maintenance's rate of N_s");
    assert_eq!((m.position.position().bond(1), m.position.position().bond(2)), (Some(105_000_000), Some(105_000_000)));
    ok("the base at the maintenance", &b, &w.keys);
    // B asking more than A's cap accepts: refused by the model and the script.
    let r2 = order(&w, s.hash(), &w.b, 2, n, x, 11 * KAS, 600, 1_000, 14);
    let l2 = order(&w, s.hash(), &w.a, 1, n, x, 520_000_000, 0, 500, 15);
    assert!(option_match(&s, &l2.s, l2.value as i64, &r2.s, r2.value as i64, n, x, [LANDED as i64; 2]).is_err());
    refused("the writer asks above the holder's cap", &build_as(&w, &s.bytes(), &l2, &r2, n, x, writes(&s.bytes(), &l2.s, &r2.s, n, x, [LANDED; 2]), 16), &w.keys);
    // A put at K 9.5, x 0.4: N_s is K n.
    let p = w.series(PUT, 950_000_000);
    let (lp, rp) = (order(&w, p.hash(), &w.a, 11, n, 40_000_000, 5 * KAS, 0, 1_500, 21), order(&w, p.hash(), &w.b, 12, n, 40_000_000, 10 * KAS, 0, 0, 22));
    let f = coin(&w.f, 23);
    let (b, m) = option_match_tx(&w.lib, &p, &lp, &rp, &w.script, n, 40_000_000, w.payer(&f)).expect("a put");
    assert_eq!((m.premium, m.position.x.count, m.position.base), (4 * KAS, 1_001, 14 * KAS), "the premium 4, both marked, the base B's 14 (the cap 14.25)");
    assert_eq!(writes(&p.bytes(), &lp.s, &rp.s, n, 40_000_000, [LANDED; 2]).0, m.position.hash());
    ok("a put, both orders marked", &b, &w.keys);
    // A fill in parts: 4 of 10 units, then the rests matched later.
    let (lq, rq) = (order(&w, s.hash(), &w.a, 1, n, x, 6 * KAS, 0, 1_500, 31), order(&w, s.hash(), &w.b, 2, n, x, 12 * KAS, 0, 0, 32));
    let f = coin(&w.f, 33);
    let (b, m) = option_match_tx(&w.lib, &s, &lq, &rq, &w.script, 4 * SC, x, w.payer(&f)).expect("a part");
    let sg = ok("four of ten units", &b, &w.keys);
    let (BilateralRest::Order(lo, lv), BilateralRest::Order(so, sv)) = (m.long, m.short) else { panic!("both rest") };
    assert_eq!((lo.first, so.first, lo.seed, so.seed), (LANDED as i64, LANDED as i64, side_birth(&lq.s.seed, LANDED as i64), side_birth(&rq.s.seed, LANDED as i64)));
    let at = |o: &BilateralOrder, v: i64| {
        let spk = hash_spk(&w.lib, &o.hash());
        let i = sg.tx.outputs.iter().position(|x| x.script_public_key == spk).expect("a rest");
        OLive { s: *o, value: v as u64, id: Some(Hash::from_bytes(OID)), op: TransactionOutpoint { transaction_id: sg.tx.id(), index: i as u32 }, daa: 7_000 }
    };
    let (lr, sr) = (at(&lo, lv), at(&so, sv));
    let f = coin(&w.f, 34);
    let (b2, m2) = option_match_tx(&w.lib, &s, &lr, &sr, &w.script, 6 * SC, x, w.payer(&f)).expect("the rests");
    assert_eq!(m2.premium, 3 * KAS);
    ok("the rests matched at a later landing", &b2, &w.keys);
}

/// Each rule of 2.4 broken alone is refused at the engine: an honest forgery (what the script would write were the rule
/// not there) of each, beside the honest match taken. And every value written a sompi off.
#[test]
fn match_refusals() {
    let w = world();
    let s = w.series(CALL, 10 * KAS);
    let (n, x) = (10 * SC, KAS / 2);
    let mk = |tpl: [u8; 32], am: i64, bm: i64, k: u32| (order(&w, tpl, &w.a, 1, n, x, am, 0, 1_500, k), order(&w, tpl, &w.b, 2, n, x, bm, 0, 0, k + 1));
    let try_t = |what: &str, t: &[u8], l: &OLive<BilateralOrder>, r: &OLive<BilateralOrder>, x: i64, k: u32| {
        refused(what, &build_as(&w, t, l, r, n, x, writes(t, &l.s, &r.s, n, x, [l.daa, r.daa]), k), &w.keys);
    };
    // The honest one, built the same way, taken.
    let (l, r) = mk(s.hash(), 520_000_000, 10 * KAS, 100);
    let honest = build_as(&w, &s.bytes(), &l, &r, n, x, writes(&s.bytes(), &l.s, &r.s, n, x, [LANDED; 2]), 102);
    ok("the honest forgery", &honest, &w.keys);
    // A's share short of the premium by a sompi (the premium 5 KAS: A brings 4.99999999).
    let (l1, r1) = mk(s.hash(), 5 * KAS - 1, 10 * KAS, 110);
    assert!(option_match(&s, &l1.s, l1.value as i64, &r1.s, r1.value as i64, n, x, [LANDED as i64; 2]).is_err());
    try_t("A's share short of the premium", &s.bytes(), &l1, &r1, x, 112);
    // B's share before the premium below the maintenance's rate of N_s (5.25; A asks 0): 5.24999999 refused, 5.25 taken.
    let (l2, r2) = mk(s.hash(), 520_000_000, 525_000_000 - 1, 120);
    try_t("B's share below the maintenance of N_s", &s.bytes(), &l2, &r2, x, 122);
    let (l3, r3) = mk(s.hash(), 520_000_000, 525_000_000, 124);
    ok("B's share at the maintenance of N_s", &build_as(&w, &s.bytes(), &l3, &r3, n, x, writes(&s.bytes(), &l3.s, &r3.s, n, x, [LANDED; 2]), 126), &w.keys);
    // A fee on either order.
    let (mut l4, r4) = mk(s.hash(), 520_000_000, 10 * KAS, 130);
    l4.s.fee = 1;
    try_t("a fee on the holder's order", &s.bytes(), &l4, &r4, x, 132);
    let (l5, mut r5) = mk(s.hash(), 520_000_000, 10 * KAS, 134);
    r5.s.fee = -1;
    try_t("a fee on the writer's order", &s.bytes(), &l5, &r5, x, 136);
    // D off its market's hour (an hour later), and D not after an order's landing.
    let off = Series { day: s.day + HOUR_DAA, ..s };
    let (l6, r6) = mk(off.hash(), 520_000_000, 10 * KAS, 140);
    try_t("D off its market's hour", &off.bytes(), &l6, &r6, x, 142);
    let (mut l7, r7) = mk(s.hash(), 520_000_000, 10 * KAS, 144);
    l7.daa = s.day as u64;
    try_t("D not after the holder's landing", &s.bytes(), &l7, &r7, x, 146);
    let (l7b, mut r7b) = mk(s.hash(), 520_000_000, 10 * KAS, 147);
    r7b.s.first = s.day;
    try_t("D not after the writer's first landing", &s.bytes(), &l7b, &r7b, x, 148);
    // K at the limit, K at nothing, a code neither a call nor a put.
    for (what, ser) in [("K at the limit", Series { strike: s.terms.price_max, ..s }), ("K at nothing", Series { strike: 0, ..s }), ("code 4", Series { code: 4, ..s })] {
        let (l8, r8) = mk(ser.hash(), 520_000_000, 10 * KAS, 150);
        try_t(what, &ser.bytes(), &l8, &r8, x, 152);
    }
    // A put's premium above K, by a unit of the price.
    let p = Series { code: PUT, strike: KAS / 2 - 1, ..s };
    let (l9, r9) = mk(p.hash(), 520_000_000, 10 * KAS, 160);
    try_t("a put's premium above K", &p.bytes(), &l9, &r9, x, 162);
    // A call's premium above the limit: the limit at 0.4999 KAS... is below K; so a limit of 10^14 + 1 is the other bound.
    let big = Series { terms: BilateralTerms { price_max: 100_000_000_000_001, ..s.terms }, ..s };
    let (l10, r10) = mk(big.hash(), 520_000_000, 10 * KAS, 170);
    try_t("a limit above 10^14", &big.bytes(), &l10, &r10, x, 172);
    // A push byte of the terms other than 0x08 (the first term's): the orders of those 228 bytes, refused.
    let mut pushed = s.bytes();
    pushed[0] = 0x09;
    let (l11, r11) = mk(blake2b(&pushed), 520_000_000, 10 * KAS, 180);
    try_t("a push byte of the terms", &pushed, &l11, &r11, x, 182);
    let mut pushed = s.bytes();
    pushed[219] = 0x09;
    let (l12, r12) = mk(blake2b(&pushed), 520_000_000, 10 * KAS, 184);
    try_t("the push byte of D", &pushed, &l12, &r12, x, 186);
    // A futures order's terms: orders of the market's 201 bytes, shown the series.
    let (l13, r13) = mk(s.terms.hash(), 520_000_000, 10 * KAS, 190);
    try_t("orders of a futures book", &s.bytes(), &l13, &r13, x, 192);
    // Every value of the honest position a sompi off.
    let (h, v) = writes(&s.bytes(), &l.s, &r.s, n, x, [LANDED; 2]);
    let _ = h;
    refused("the position's value a sompi short", &build_as(&w, &s.bytes(), &l, &r, n, x, (h, v - 1), 200), &w.keys);
    for (what, base_d, a_d) in [("the base a sompi more", 1i64, 0i64), ("A's margin a sompi more", 0, 1)] {
        let t = s.bytes();
        let m = option_match(&s, &l.s, l.value as i64, &r.s, r.value as i64, n, x, [LANDED as i64; 2]).expect("the model");
        let mut p = m.position.clone();
        p.base += base_d;
        p.x.a_margin += a_d;
        p.x.b_margin -= a_d;
        refused(what, &build_as(&w, &t, &l, &r, n, x, (p.hash(), v), 210), &w.keys);
    }
}

/// The pinned match agrees with its manifest and `SHA256SUMS`; no library's genesis writes it (the live library's names
/// hold no script of options).
#[test]
fn match_pinned_beside_the_library() {
    use sha2::{Digest, Sha256};
    let sha = |b: &[u8]| Sha256::digest(b).iter().map(|x| format!("{x:02x}")).collect::<String>();
    let norm = |s: &str| s.replace("\r\n", "\n");
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../contracts");
    let m: serde_json::Value = serde_json::from_str(kpf_protocol::option_artifacts::manifest_text()).expect("manifest");
    for (name, text) in kpf_protocol::option_artifacts::artifact_texts() {
        assert_eq!(m["contracts"][name]["artifact_sha256"].as_str(), Some(sha(norm(text).as_bytes()).as_str()), "{name}");
    }
    let sums = std::fs::read_to_string(root.join("artifacts/option/SHA256SUMS")).expect("SHA256SUMS");
    for line in sums.lines() {
        let (h, path) = line.split_once("  ").expect("a sum's line");
        assert_eq!(h, sha(norm(&std::fs::read_to_string(root.join(path)).expect(path)).as_bytes()), "{path}");
    }
    assert_eq!(m["contracts"]["KpfOrderMatchOption"]["script_len"].as_u64(), Some(2_847));
    assert!(kpf_protocol::option_artifacts::OPTION.iter().all(|n| tb::bilateral_lib_names().contains(n)), "a library's genesis writes the seven of options, the match among them");
}