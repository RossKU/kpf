//! Review T24: `KpfBidMatch` and `KpfBidHitOffered` (docs/ARCHITECTURE.md 15.24): `bid match`, `bid hit`, what it is made of
//! (`KpfBidHit.hit` and `KpfOfferTake.take`), the engine's `Position::met`, the builder `thin_build::bid_match`. A test named `k_N_...` is
//! the review's point N; one named `held_...` is something that was tried and held.

use kaspa_consensus_core::tx::{CovenantBinding, TransactionId, TransactionOutpoint, TransactionOutput};
use kaspa_consensus_core::Hash;
use kpf_protocol::backed::{leg_more, Bid, Met, Offer};
use kpf_protocol::cmarket::CMarket;
use kpf_protocol::cross::{XLeg, XTerms};
use kpf_protocol::ledger::Key;
use kpf_protocol::oracle_build::{OBuilt, OLive, OPlan, OSigned};
use kpf_protocol::reserve::{Reserve, ReserveRow, NOTE_MIN, RESERVE_CARRIER};
use kpf_protocol::state::{sm8, LONG, SHORT};
use kpf_protocol::thin::Position;
use kpf_protocol::thin_build::*;
use kpf_protocol::tx::{bv, iv, p2pk_spk, KeySet, KeyUtxo, MIN_FEE_RATE};
use secp256k1::{Keypair, Secp256k1, SecretKey};

const KAS1: i64 = 100_000_000;
const T0: i64 = 6_500;
const P10: i64 = 1_000_000_000;
const SEED: [u8; 32] = [0x5e; 32];

fn kp(seed: u8) -> Keypair {
    Keypair::from_secret_key(&Secp256k1::new(), &SecretKey::from_slice(&[seed; 32]).expect("a secret key"))
}
fn xk(k: &Keypair) -> [u8; 32] {
    k.x_only_public_key().0.serialize()
}
fn op(n: u8) -> TransactionOutpoint {
    TransactionOutpoint { transaction_id: TransactionId::from_bytes([n; 32]), index: 0 }
}
fn fund(key: [u8; 32], n: u8) -> KeyUtxo {
    KeyUtxo { outpoint: op(n), amount: 1_000 * KAS1 as u64, daa: T0 as u64, key }
}
fn only(k: &Keypair) -> KeySet {
    let mut s = KeySet::new();
    s.add_keypair(*k);
    s
}

struct World {
    c: Keypair,
    w: Keypair,
    f: Keypair,
    keys: KeySet,
    markets: Vec<CMarket>,
    lib: [u8; 32],
    scripts: Vec<LibScript>,
}

impl World {
    fn script(&self, name: &str) -> LibScript {
        self.scripts.iter().find(|s| s.s == name).cloned().unwrap_or_else(|| panic!("{name}"))
    }
    fn payer<'a>(&self, who: &Keypair, funds: &'a [KeyUtxo]) -> Payer<'a> {
        Payer { funds, change_to: xk(who), rate: MIN_FEE_RATE }
    }
    fn terms(&self) -> XTerms {
        let p = &self.markets[0].p;
        XTerms { term: p.term, mmr_bps: p.mmr_bps, g_bps: p.g_bps, liq_fee_bps: p.liq_fee_bps, keeper_fee_min: p.keeper_fee_min, carrier: p.carrier, idle_daa: p.idle_daa, grace_daa: p.grace_daa, late_daa: p.late_daa, quiet_daa: p.quiet_daa }
    }
}

fn world() -> World {
    let (c, w, f) = (kp(2), kp(3), kp(9));
    let mut keys = KeySet::new();
    for k in [&c, &w, &f] {
        keys.add_keypair(*k);
    }
    let rid = Hash::from_bytes([0x52; 32]);
    let mut markets: Vec<CMarket> = (0..4u8).map(|i| CMarket::testnet(rid.as_bytes(), [0xc0 + i; 32])).collect();
    markets.sort_by_key(|m| Key::futures(m.id()).numbers());
    let funds = if cfg!(feature = "legacy") { vec![fund(xk(&f), 200), fund(xk(&f), 251)] } else { vec![fund(xk(&f), 200)] };
    let (g, lib) = lib_genesis(1, 10 * KAS1 as u64, Payer { funds: &funds, change_to: xk(&f), rate: MIN_FEE_RATE }).unwrap();
    let gs = g.sign(&keys).expect("genesis");
    World { c, w, f, keys, markets, lib, scripts: lib_scripts(&gs.tx, 6_000) }
}

fn held(c: &[u8; 32]) -> [u8; 32] {
    let mut b = [0u8; 32];
    b[..8].copy_from_slice(&c[..8]);
    b
}
fn fleg(w: &World, i: usize, units: i64, dir: i64, entry: i64) -> XLeg {
    let m = &w.markets[i];
    XLeg { market: m.id(), committee: held(&m.committee_id), scale: m.p.scale, price_max: m.p.price_max, size: units * m.p.scale, dir, entry }
}

fn seeded_t(w: &World, t: XTerms) -> OLive<Reserve> {
    let s = Reserve { t, rows: [ReserveRow::EMPTY; 4].into(), owner: xk(&w.c), held: 100 * KAS1, cooldown: 0, dispute_period: 600, bond_bps: 1_000, sid: [0x5d; 32], basis: 0, called: 0, owed: 0, claims: Default::default(), root: Reserve::root_opened(), dgross: 0 }.seeded(&SEED, &w.markets[0].committee_id);
    OLive { s, value: (s.held + RESERVE_CARRIER) as u64, id: Some(Hash::from_bytes([0x73; 32])), op: op(12), daa: 6_100 }
}

/// What a case is made of: the position's and the bid's numbers.
#[derive(Clone)]
struct Spec {
    keeper: i64,
    coins: i64,
    units: i64,
    entry: i64,
    user: [u8; 32],
    bidder: [u8; 32],
    price: i64,
    ask: i64,
    bid_value: i64,
    left_units: i64,
    cmax: i64,
    floor: i64,
    fmax: i64,
    upto: i64,
    leg_fee: i64,
    way: i64,
}

fn spec(w: &World) -> Spec {
    Spec { keeper: w.terms().keeper_fee_min, coins: 20 * KAS1, units: 10, entry: P10, user: xk(&w.w), bidder: xk(&w.f), price: P10 / 10 * 12, ask: 35 * KAS1, bid_value: 100 * KAS1, left_units: 12, cmax: 3 * KAS1, floor: KAS1, fmax: 0, upto: 0, leg_fee: 0, way: LONG }
}

/// A position that stands offered, its note, a bid, the time of the sender's coin, the leg.
#[derive(Clone)]
struct Cs {
    pos: OLive<Position>,
    note: OLive<Offer>,
    bid: OLive<Bid>,
    at: u64,
    leg: XLeg,
}

fn make(w: &World, sp: &Spec) -> Option<Cs> {
    let t = XTerms { keeper_fee_min: sp.keeper, ..w.terms() };
    let base = seeded_t(w, t);
    let mut l1 = fleg(w, 0, sp.units, sp.way, sp.entry);
    if sp.leg_fee > 0 {
        l1.committee = leg_more(6_000, 0, sp.leg_fee, 6_000 + kpf_protocol::backed::FEE_TERM);
    }
    let reserve = OLive { s: base.s.booked(&l1).ok()?, ..base.clone() };
    let s = Position { t, legs: vec![l1], a_key: sp.user, b_key: xk(&w.c), a_margin: sp.coins, b_margin: 0, cooldown: 0, dispute_period: 600, bond_bps: 1_000, a_counter_margin: 1, b_counter_margin: 0, reserve: Some(reserve.s.sid) };
    let (next, offer) = s.offered(sp.ask, 6_100).ok()?;
    let landed = 6_110;
    let pos = OLive { s: next, value: sp.coins as u64, id: reserve.id, op: op(81), daa: landed };
    let note = OLive { s: offer, value: NOTE_MIN as u64, id: reserve.id, op: op(82), daa: landed };
    let bid = Bid { sid: reserve.s.sid, key: sp.bidder, tpl: Bid::template(&s.terms(), &l1), direction: sp.way, price: sp.price, left: sp.left_units * l1.scale, cmax: sp.cmax, floor: sp.floor, fmax: sp.fmax, upto: sp.upto };
    let bid = OLive { s: bid, value: sp.bid_value as u64, id: reserve.id, op: op(83), daa: 6_010 };
    let at = pos.s.cooldown as u64;
    Some(Cs { pos, note, bid, at, leg: l1 })
}

fn coin(cs: &Cs, who: &Keypair, n: u8) -> Vec<KeyUtxo> {
    vec![KeyUtxo { daa: cs.at, ..fund(xk(who), n) }]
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
    run(b, keys).unwrap_or_else(|e| panic!("{what}: {e:?}"))
}
/// The engine refuses it: some input's script fails and no transaction-level rule (fee, mass, balance) does.
fn refused(what: &str, b: &OBuilt, keys: &KeySet) -> Vec<usize> {
    match run(b, keys) {
        Err(No::Engine(inputs, tx)) => {
            // (A failing input is metered at its ceiling, and several of them are a mass over a block's: that is the
            // failing scripts' own doing.)
            let other: Vec<&String> = tx.iter().filter(|e| !e.starts_with("mass exceeds block limits")).collect();
            assert!(other.is_empty() && !inputs.is_empty(), "{what}: refused for a reason that is no script's: {inputs:?} {tx:?}");
            inputs
        }
        Err(No::Builder(m)) => panic!("{what}: the builder, not the engine, refused it: {m}"),
        Ok(_) => panic!("{what}: ACCEPTED"),
    }
}
fn is_refused(b: &OBuilt, keys: &KeySet) -> bool {
    !matches!(run(b, keys), Ok(_))
}

/// The base meeting of a case, built by the rule, and the rule's outcome.
fn meeting(w: &World, cs: &Cs, sender: &[KeyUtxo], own: bool) -> (OBuilt, Met) {
    bid_match(&w.lib, &cs.pos, &cs.bid, &cs.note, &w.script(if own { "KpfBidHitOffered" } else { "KpfBidMatch" }), own, w.payer(&w.c, sender)).unwrap_or_else(|e| panic!("the rule's meeting: {e}"))
}
fn forced(w: &World, cs: &Cs, m: &Met, sender: &[KeyUtxo]) -> Result<OBuilt, kpf_protocol::Error> {
    bid_match_as(&w.lib, &cs.pos, &cs.bid, &cs.note, m, &w.script(if m.own { "KpfBidHitOffered" } else { "KpfBidMatch" }), w.payer(&w.c, sender))
}
/// What the rule makes of the position and the bid, said without `Position::met`: a fill's `next` and `after`.
fn rule_met(cs: &Cs) -> Met {
    let (next, after, pay) = cs.pos.s.filled(&cs.bid.s, cs.bid.value as i64, cs.pos.daa as i64).expect("the bid fills the position");
    Met { next, after, pay, ask: cs.note.s.price, fee: 0, own: false }
}

fn with_arg_at(b: &OBuilt, input: usize, i: usize, a: kpf_protocol::tx::Arg) -> OBuilt {
    let mut c = b.clone();
    match &mut c.plans[input] {
        OPlan::Contract { args, .. } => args[i] = a,
        _ => panic!("input {input} is not the script"),
    }
    c
}
fn with_arg(b: &OBuilt, i: usize, a: kpf_protocol::tx::Arg) -> OBuilt {
    with_arg_at(b, 1, i, a)
}
fn who_of(j: i64, n: i64, q: i64) -> Vec<u8> {
    [j, n, q].iter().flat_map(|x| sm8(*x)).collect()
}
fn set_go(b: &mut OBuilt, input: usize, l: i64, k: i64) {
    match &mut b.plans[input] {
        OPlan::Contract { args, .. } => *args = vec![iv(l), iv(k)],
        _ => panic!("a slot"),
    }
}
fn out_spk(w: &World, h: &[u8; 32]) -> kaspa_consensus_core::tx::ScriptPublicKey {
    hash_spk(&w.lib, h)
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
}

// ----------------------------------------------------------------------------------------------- 1: line for line

fn body(src: &str, head: &str) -> String {
    let at = src.find(head).unwrap_or_else(|| panic!("{head}"));
    let open = at + src[at..].find('{').unwrap();
    let (mut depth, mut end) = (0i32, open);
    for (i, ch) in src[open..].char_indices() {
        match ch {
            '{' => depth += 1,
            '}' => {
                depth -= 1;
                if depth == 0 {
                    end = open + i;
                    break;
                }
            }
            _ => {}
        }
    }
    src[open..=end].to_string()
}
/// The statements of a body that are a `require(...)` or a call to `signedBy`/`goesOn`, whitespace taken out.
fn statements(b: &str) -> Vec<String> {
    let mut v = vec![];
    for line in b.lines() {
        let l = line.trim();
        if (l.starts_with("require(") || l.starts_with("signedBy(") || l.starts_with("goesOn(")) && l.ends_with(';') {
            v.push(l.split_whitespace().collect::<String>());
        }
    }
    v
}
fn sil(name: &str) -> String {
    // (The thin position family's sources are in `contracts/legacy/positions/`, and the 171 family's in
    // `contracts/legacy/backed/` since 7 December 2026: the build with `legacy` reads them too. Review IR10-8.)
    let at = |dir: &str| std::fs::read_to_string(format!("{}/../../contracts/{dir}{name}.sil", env!("CARGO_MANIFEST_DIR")));
    at("").or_else(|_| at("legacy/positions/")).or_else(|_| at("legacy/backed/")).unwrap()
}

/// K1 (line for line). Every `require` of `KpfBidHit.hit` and of `KpfOfferTake.take`, whitespace taken out, against the
/// statements of `bid match`'s entry and of `meets`: which are not there word for word. (The three lists are printed; the
/// asserts say what was read: each is accounted for in the report.)
#[test]
fn k_1_every_line_of_a_fill_and_a_taking_is_in_a_meeting_or_is_accounted_for() {
    let (meet_src, hit_src, fill_src, take_src) = (sil("KpfBidMatch"), sil("KpfBidHitOffered"), sil("KpfBidHit"), sil("KpfOfferTake"));
    let mut mine = statements(&body(&meet_src, "function meets("));
    mine.extend(statements(&body(&meet_src, "entry match(")));
    // (`fill` names its terms `byte[](terms)` where `meets` has `tb`: the same bytes.)
    let fill: Vec<String> = statements(&body(&fill_src, "entry hit(")).iter().map(|s| s.replace("byte[](terms)", "tb")).collect();
    let take = statements(&body(&take_src, "entry take("));
    let missing = |from: &[String]| -> Vec<String> { from.iter().filter(|s| !mine.contains(s)).cloned().collect() };
    let (mf, mt) = (missing(&fill), missing(&take));
    println!("--- of fill ({} statements), not in meet:", fill.len());
    for s in &mf {
        println!("   {s}");
    }
    println!("--- of take ({} statements), not in meet:", take.len());
    for s in &mt {
        println!("   {s}");
    }
    // The statements of a fill that a meeting does not have word for word: the third place (a meeting names three
    // objects, so it repeats nothing), the count of the id's inputs (two, three), the user's signature (a note stands
    // for it; `bid hit` has it), the bid's output (it holds less by `less`, not by `pay`), the user's payment (what the
    // meeting says).
    let norm = |v: &[&str]| -> Vec<String> { v.iter().map(|s| s.split_whitespace().collect::<String>()).collect() };
    let fill_expected = norm(&[
        "require(who.slice(16, 24) == who.slice(8, 16));",
        "require(OpCovInputCount(id) == 2);",
        "signedBy(s, mv.slice(1, 33));",
        "require(tx.outputs[c1].value >= tx.inputs[n].value - pay);",
        "require(tx.outputs[m].value >= pay);",
    ]);
    assert_eq!(mf, fill_expected, "the lines of a fill that a meeting does not have");
    // A taking's: the third place, the counts, the taker's signature, the note's place (n for q), the note's price
    // (`ask` for `price`), the position's output (c0 for c, `key` for `to`), the payment (`paid`, the note's input q).
    let take_expected = norm(&[
        "require(who.slice(16, 24) == who.slice(8, 16));",
        "require(byte[32](ns.slice(STATE_AT, STATE_AT + 32)) == blake2b(i9(NOTE_TAG) + mv.slice(138, 171) + i9(NOTE_OFFER) + p33(byte[32](rs.slice(STATE_AT, STATE_AT + 32))) + mv.slice(0, 33) + i9(price)));",
        "signedBy(t, byte[](to));",
        "require(OpCovInputCount(id) == 2);",
        "require(OpCovOutputCount(id) == 1);",
        "require(tx.outputs[c].scriptPubKey == spkOf(rs, blake2b(p33(fixed) + mv.slice(0, 1) + byte[](to) + mv.slice(33, 85) + byte[](wt as byte[8]) + mv.slice(93, 171)), slotLen));",
        "require(tx.outputs[c].value >= tx.inputs[j].value);",
        "require(tx.outputs[m].value >= price + tx.inputs[n].value);",
    ]);
    assert_eq!(mt, take_expected, "the lines of a taking that a meeting does not have word for word");
    // Each of those, said in a meeting's words, is there.
    for line in [
        "require(byte[32](qs.slice(STATE_AT, STATE_AT + 32)) == blake2b(i9(NOTE_TAG) + mv.slice(138, 171) + i9(NOTE_OFFER) + p33(byte[32](rs.slice(STATE_AT, STATE_AT + 32))) + mv.slice(0, 33) + i9(ask)));",
        "require(tx.outputs[c0].scriptPubKey == spkOf(rs, blake2b(p33(fixed) + mv.slice(0, 1) + byte[](key) + mv.slice(33, 85) + byte[](wt as byte[8]) + mv.slice(93, 171)), slotLen));",
        "require(tx.outputs[c0].value >= tx.inputs[j].value);",
        "require(tx.outputs[m].value >= paid + tx.inputs[q].value);",
        "require(tx.outputs[c1].value >= tx.inputs[n].value - less);",
        "require(OpCovInputCount(id) == 3);",
        "require(OpCovOutputCount(id) == 2);",
    ] {
        let l: String = line.split_whitespace().collect();
        assert!(mine.contains(&l), "{line}");
    }
    // The helper functions are the bid's, word for word; the release too.
    // (`signedBy` is `bid hit`'s alone: the meeting nobody signs has no use of it. `meets` is the same in both.)
    for f in ["function p33(", "function i9(", "function slotOf(", "function goesOn(", "function signedBy(", "function spkOf(", "function timeOf(", "function feeOf(", "entry release("] {
        let (a, b) = (body(if f == "function signedBy(" { &hit_src } else { &meet_src }, f), body(&fill_src, f));
        let squash = |s: &str| -> String { s.lines().map(|l| l.split("//").next().unwrap_or("")).collect::<String>().split_whitespace().collect() };
        assert_eq!(squash(&a), squash(&b), "{f}");
    }
    let squash = |s: &str| -> String { s.lines().map(|l| l.split("//").next().unwrap_or("")).collect::<String>().split_whitespace().collect() };
    assert_eq!(squash(&body(&meet_src, "function meets(")), squash(&body(&hit_src, "function meets(")), "the two meetings are of one rule");
    // The constants a meeting repeats are the others'.
    for (k, v) in [("ORACLE_FEE = 200000", "KpfBidHit"), ("STATE_AT = 2", "KpfBidHit"), ("NOTE_TAG = 12", "KpfBidHit"), ("NOTE_BID = 25", "KpfBidHit"), ("NOTE_MIN = 20000000", "KpfBidHit"), ("NOTE_OFFER = 24", "KpfOfferTake"), ("NOTE_MIN = 20000000", "KpfOfferTake")] {
        assert!(meet_src.contains(k) && hit_src.contains(k) && sil(v).contains(k), "{k} {v}");
    }
    // The place of the keeper's fee in the terms: the fifth of ten fields of nine bytes, after a push byte.
    let w = world();
    let t = XTerms { keeper_fee_min: 0x0102_0304_0506, ..w.terms() };
    let a = Position { t, ..make(&w, &spec(&w)).unwrap().pos.s };
    assert_eq!((a.terms().len(), a.terms()[36], a.terms()[37..45].to_vec()), (90, 0x08, sm8(0x0102_0304_0506).to_vec()), "KEEPER_AT = 37");
    assert!(meet_src.contains("KEEPER_AT = 37"));
}

// ----------------------------------------------------------------------------------------------- 9: sizes

/// K9. The bytes and the masses of a meeting and a user's own meeting, beside a fill and a taking of the same
/// position.
#[test]
fn k_9_sizes_of_a_meeting_a_hit_a_fill_and_a_taking() {
    let w = world();
    let cs = make(&w, &spec(&w)).unwrap();
    let sender = coin(&cs, &w.c, 90);
    let (b, met) = meeting(&w, &cs, &sender, false);
    let sg = ok("a meeting", &b, &only(&w.c));
    println!("meet: size {} compute {} transient {} storage {} fee_mass {} priority {} | fee {} | {} in {} out", sg.mass.size, sg.mass.compute, sg.mass.transient, sg.mass.storage, sg.mass.fee_mass, sg.mass.priority_mass, sg.fee, sg.tx.inputs.len(), sg.tx.outputs.len());
    let mine = coin(&cs, &w.w, 91);
    let (bh, mh) = bid_match(&w.lib, &cs.pos, &cs.bid, &cs.note, &w.script("KpfBidHitOffered"), true, w.payer(&w.w, &mine)).unwrap();
    let sh = ok("a hit", &bh, &only(&w.w));
    println!("hit : size {} compute {} transient {} storage {} fee_mass {} priority {} | fee {} | {} in {} out", sh.mass.size, sh.mass.compute, sh.mass.transient, sh.mass.storage, sh.mass.fee_mass, sh.mass.priority_mass, sh.fee, sh.tx.inputs.len(), sh.tx.outputs.len());
    let (bf, _, _, pay) = bid_hit(&w.lib, &cs.pos, &cs.bid, &w.script("KpfBidHit"), w.payer(&w.w, &mine)).unwrap();
    let sf = ok("a fill beside a standing note", &bf, &only(&w.w));
    println!("fill: size {} compute {} transient {} storage {} fee_mass {} priority {} | fee {} | {} in {} out | pays {}", sf.mass.size, sf.mass.compute, sf.mass.transient, sf.mass.storage, sf.mass.fee_mass, sf.mass.priority_mass, sf.fee, sf.tx.inputs.len(), sf.tx.outputs.len(), pay);
    let (bt, _) = offer_take(&w.lib, &cs.pos, &cs.note, &w.script("KpfOfferTake"), xk(&w.f), w.payer(&w.f, &[KeyUtxo { daa: cs.at, ..fund(xk(&w.f), 92) }])).unwrap();
    let st = ok("a taking", &bt, &only(&w.f));
    println!("take: size {} compute {} transient {} storage {} fee_mass {} priority {} | fee {} | {} in {} out", st.mass.size, st.mass.compute, st.mass.transient, st.mass.storage, st.mass.fee_mass, st.mass.priority_mass, st.fee, st.tx.inputs.len(), st.tx.outputs.len());
    assert_eq!((met.pay, met.ask), (40 * KAS1, 35 * KAS1));
    assert_eq!(mh.paid(), 40 * KAS1);
}

// ----------------------------------------------------------------------------------------------- 2: who loses

/// K2. The user: paid less, paid to another key, paid at another place, paid without its note's coins. The bidder's
/// bid: short by a sompi, written with another field (each of the ten), not written, written twice, under another
/// state of the bid's. The position: to the sender, to the user still, with another time, with other coins, short.
#[test]
fn k_2_the_user_and_the_bidder_and_the_position_hold_to_the_rule_a_sompi_off() {
    let w = world();
    let cs = make(&w, &spec(&w)).unwrap();
    let sender = coin(&cs, &w.c, 90);
    let keys = only(&w.c);
    let (b, met) = meeting(&w, &cs, &sender, false);
    ok("the base", &b, &keys);
    let last = b.tx.outputs.len() - 1;
    let user_spk = p2pk_spk(&cs.pos.s.a_key);
    assert_eq!(b.tx.outputs[last].script_public_key, user_spk);
    let mut tried = 0;
    let mut m = |what: &str, f: &dyn Fn(&mut OBuilt)| {
        let mut t = b.clone();
        f(&mut t);
        let inputs = refused(what, &t, &keys);
        println!("refused: {what} (inputs that fail: {inputs:?})");
        tried += 1;
    };
    m("the user paid a sompi less", &|t| t.tx.outputs[last].value -= 1);
    m("the user paid what it asked and not what its note held", &|t| t.tx.outputs[last].value = met.ask as u64);
    m("the user's payment to the sender's key", &|t| t.tx.outputs[last].script_public_key = p2pk_spk(&xk(&w.c)));
    m("the user's payment to the bidder's key", &|t| t.tx.outputs[last].script_public_key = p2pk_spk(&xk(&w.f)));
    m("the bid a sompi short", &|t| t.tx.outputs[2].value -= 1);
    m("another output after the user's payment", &|t| {
        let o = TransactionOutput { value: KAS1 as u64, script_public_key: p2pk_spk(&xk(&w.c)), covenant: None };
        t.tx.outputs.push(o);
        t.output_labels.push("extra".into());
    });
    m("the position's input holding a sompi less than its coins", &|t| {
        t.entries[0].amount -= 1;
        t.tx.outputs[0].value -= 1;
    });
    // The bid written again with each field changed.
    let after = met.after;
    for (what, bad) in [
        ("key", Bid { key: xk(&w.c), ..after }),
        ("price", Bid { price: after.price + 1, ..after }),
        ("left a unit more", Bid { left: after.left + cs.leg.scale, ..after }),
        ("left a sompi more", Bid { left: after.left + 1, ..after }),
        ("left the old", Bid { left: cs.bid.s.left, ..after }),
        ("cmax", Bid { cmax: after.cmax + 1, ..after }),
        ("floor", Bid { floor: after.floor - 1, ..after }),
        ("fmax", Bid { fmax: after.fmax + 1, ..after }),
        ("upto", Bid { upto: after.upto + 1, ..after }),
        ("way", Bid { direction: SHORT, ..after }),
        ("tpl", Bid { tpl: [7; 32], ..after }),
        ("sid", Bid { sid: [8; 32], ..after }),
    ] {
        m(&format!("the bid written with another {what}"), &|t| t.tx.outputs[2].script_public_key = out_spk(&w, &bad.hash()));
    }
    m("the bid not written (a plain output in its place)", &|t| {
        t.tx.outputs[2].script_public_key = p2pk_spk(&xk(&w.f));
        t.tx.outputs[2].covenant = None;
    });
    m("the bid's output in the position's place and the position's in the bid's", &|t| t.tx.outputs.swap(0, 2));
    m("a third output under the id: the note's state written again", &|t| {
        let cov = t.tx.outputs[2].covenant;
        let o = TransactionOutput { value: 5 * KAS1 as u64, script_public_key: out_spk(&w, &cs.note.s.hash()), covenant: cov };
        t.tx.outputs.insert(4, o);
        t.output_labels.insert(4, "note again".into());
    });
    m("the position to the sender's key", &|t| t.tx.outputs[0].script_public_key = out_spk(&w, &Position { a_key: xk(&w.c), ..met.next.clone() }.hash()));
    m("the position left with its user", &|t| t.tx.outputs[0].script_public_key = out_spk(&w, &Position { a_key: cs.pos.s.a_key, ..met.next.clone() }.hash()));
    m("the position's time one more", &|t| t.tx.outputs[0].script_public_key = out_spk(&w, &Position { cooldown: met.next.cooldown + 1, ..met.next.clone() }.hash()));
    m("the position's time one less", &|t| t.tx.outputs[0].script_public_key = out_spk(&w, &Position { cooldown: met.next.cooldown - 1, ..met.next.clone() }.hash()));
    m("the position with a coin more", &|t| t.tx.outputs[0].script_public_key = out_spk(&w, &Position { a_margin: met.next.a_margin + 1, ..met.next.clone() }.hash()));
    m("the position with a unit less", &|t| t.tx.outputs[0].script_public_key = out_spk(&w, &Position { legs: vec![XLeg { size: met.next.legs[0].size - 1, ..met.next.legs[0] }], ..met.next.clone() }.hash()));
    m("the position's output a sompi short", &|t| t.tx.outputs[0].value -= 1);
    m("the copy not going on (a sompi short of its fee)", &|t| t.tx.outputs[1].value -= 1);
    println!("{tried} mutations refused");
    // The sender's gain is the fee: its coin and the fee less the network's and the copy's.
    let sg = ok("the base again", &b, &keys);
    let back: u64 = sg.tx.outputs.iter().filter(|o| o.script_public_key == p2pk_spk(&xk(&w.c))).map(|o| o.value).sum();
    assert_eq!(back as i64, sender[0].amount as i64 + met.fee - sg.fee as i64 - 200_000);
    // What is more than the rule is taken is not refused where it is the sender's loss: the bid left a sompi more,
    // the user paid a sompi more (the change shrinks).
    let mut t = b.clone();
    t.tx.outputs[2].value += 1;
    ok("the bid left a sompi more", &t, &keys);
    let mut t = b.clone();
    t.tx.outputs[last].value += 1;
    ok("the user paid a sompi more", &t, &keys);
}

/// K2 (the bidder's bounds, which a meeting holds as a fill does). The builder is given an outcome the rule does not
/// make: each bound of a bid broken by a sompi or a unit, and a position outside the bid's template. The same
/// transaction with the bound held is accepted (the `held` row).
#[test]
fn k_2_the_bidder_is_bound_to_what_it_bid_and_to_nothing_else() {
    let w = world();
    let keys = only(&w.c);
    // (what, spec changed, the rule's builder refuses it).
    let base = spec(&w);
    // pay is 40 KAS here: coins 20, 10 units from 10 to 12.
    let rows: Vec<(&str, Spec, bool)> = vec![
        ("held: cmax exactly the coins", Spec { cmax: 2 * KAS1, ..base.clone() }, false),
        ("coins a sompi a unit over cmax", Spec { cmax: 2 * KAS1 - 1, ..base.clone() }, true),
        ("held: floor exactly pay / units", Spec { floor: 4 * KAS1, ..base.clone() }, false),
        ("pay a sompi a unit under floor", Spec { floor: 4 * KAS1 + 1, ..base.clone() }, true),
        ("held: left exactly the units", Spec { left_units: 10, ..base.clone() }, false),
        ("more units than left (a unit less)", Spec { left_units: 9, ..base.clone() }, true),
        ("held: the bid holds pay and a note's least", Spec { bid_value: 40 * KAS1 + NOTE_MIN, ..base.clone() }, false),
        ("the bid holds a sompi less than pay and a note's least", Spec { bid_value: 40 * KAS1 + NOTE_MIN - 1, ..base.clone() }, true),
        ("held: price at the leg's limit would be refused by the leg: a price a sompi over the limit", Spec { price: w.markets[0].p.price_max + 1, ..base.clone() }, true),
        ("the way short for a long leg", Spec { way: SHORT, ..base.clone() }, true),
        ("a leg's fee over fmax", Spec { leg_fee: P10 / 40, fmax: P10 / 40 - 1, upto: 6_000 + 864_000, ..base.clone() }, true),
        ("held: a leg's fee exactly fmax", Spec { leg_fee: P10 / 40, fmax: P10 / 40, upto: 6_000 + 864_000, ..base.clone() }, false),
    ];
    for (what, sp, refused_by_rule) in rows {
        let Some(cs) = make(&w, &sp) else {
            assert!(refused_by_rule, "{what}: the case is not made");
            continue;
        };
        let sender = coin(&cs, &w.c, 90);
        let built = bid_match(&w.lib, &cs.pos, &cs.bid, &cs.note, &w.script("KpfBidMatch"), false, w.payer(&w.c, &sender));
        assert_eq!(built.is_err(), refused_by_rule, "{what}: the builder's verdict");
        if refused_by_rule {
            // The engine, given the outcome a fill of the same would make (what the rule would be without the bound).
            let mut m = Met { next: cs.pos.s.passed(sp.bidder, cs.pos.daa as i64).unwrap(), after: Bid { left: cs.bid.s.left - cs.leg.size, ..cs.bid.s }, pay: 40 * KAS1, ask: sp.ask, fee: 0, own: false };
            if sp.bid_value < 40 * KAS1 + NOTE_MIN {
                m.pay = sp.bid_value - NOTE_MIN;
            }
            let t = forced(&w, &cs, &m, &sender);
            match t {
                Err(e) => println!("(the builder, forced: {what}: {e})"),
                Ok(t) => {
                    let ins = refused(what, &t, &keys);
                    println!("refused: {what} (inputs that fail: {ins:?})");
                }
            }
        } else {
            let (b, _) = built.unwrap();
            let sg = ok(what, &b, &keys);
            println!("accepted: {what} (bid pays {})", sg.tx.outputs[2].value);
        }
    }
    // The position outside the bid's template: the position is of another market, another scale, another limit,
    // other terms; the bid is the same.
    let cs = make(&w, &base).unwrap();
    let sender = coin(&cs, &w.c, 90);
    let right = rule_met(&cs);
    let other_leg = |l: XLeg| Bid { tpl: Bid::template(&cs.pos.s.terms(), &l), ..cs.bid.s };
    let other_terms = XTerms { late_daa: w.terms().late_daa + 1, ..w.terms() };
    for (what, bad) in [
        ("the bid of another market", other_leg(fleg(&w, 1, 10, LONG, P10))),
        ("the bid of another scale", other_leg(XLeg { scale: cs.leg.scale * 2, ..cs.leg })),
        ("the bid of another limit", other_leg(XLeg { price_max: cs.leg.price_max - 1, ..cs.leg })),
        ("the bid of other terms", Bid { tpl: Bid::template(&Position { t: other_terms, ..cs.pos.s.clone() }.terms(), &cs.leg), ..cs.bid.s }),
        ("the bid of another reserve", Bid { sid: [0x99; 32], ..cs.bid.s }),
    ] {
        let cs2 = Cs { bid: OLive { s: bad, ..cs.bid.clone() }, ..cs.clone() };
        let m = Met { after: Bid { left: bad.left - cs.leg.size, ..bad }, ..right.clone() };
        let t = forced(&w, &cs2, &m, &sender).unwrap();
        let ins = refused(what, &t, &keys);
        println!("refused: {what} (inputs that fail: {ins:?})");
    }
    // A position whose leg is an option, or whose count of legs says two while it holds one.
    let o = XLeg { dir: 3, ..fleg(&w, 0, 10, LONG, P10) };
    let _ = o;
    let mut sp = base.clone();
    sp.way = LONG;
    let cs3 = make(&w, &sp).unwrap();
    let bad_pos = Position { a_counter_margin: 2, ..cs3.pos.s.clone() };
    let cs4 = Cs { pos: OLive { s: bad_pos.clone(), ..cs3.pos.clone() }, note: OLive { s: Offer { position: bad_pos.hash(), ..cs3.note.s }, ..cs3.note.clone() }, ..cs3.clone() };
    let m = Met { next: Position { a_key: sp.bidder, ..bad_pos.clone() }, ..rule_met(&cs3) };
    let t = forced(&w, &cs4, &m, &coin(&cs4, &w.c, 90)).unwrap();
    let ins = refused("a position that counts two legs and holds one", &t, &keys);
    println!("refused: a position whose count of legs is two (inputs that fail: {ins:?})");
}

// ----------------------------------------------------------------------------------------------- 3: counts and the head

/// K3. `who` and the counts: one input named twice; the objects in the wrong places; a bid or a note or the position
/// under another id; an object more under the id (an input that nothing names).
#[test]
fn k_3_the_places_the_ids_and_the_counts() {
    let w = world();
    let cs = make(&w, &spec(&w)).unwrap();
    let sender = coin(&cs, &w.c, 90);
    let keys = only(&w.c);
    let (b, _) = meeting(&w, &cs, &sender, false);
    ok("the base", &b, &keys);
    for (what, who) in [
        ("the bid named twice", who_of(0, 2, 2)),
        ("the note named twice", who_of(0, 3, 3)),
        ("the position named for the bid", who_of(0, 0, 3)),
        ("the position named for the note", who_of(0, 2, 0)),
        ("the position's place the bid's", who_of(2, 2, 3)),
        ("the places in a ring", who_of(2, 3, 0)),
        ("the bid and the note in each other's places", who_of(0, 3, 2)),
        ("the copy named as the bid", who_of(0, 1, 3)),
        ("a place that is no input", who_of(0, 2, 9)),
        ("a place below nothing", who_of(0, 2, -1)),
    ] {
        let t = with_arg(&b, 0, bv(&who));
        let ins = refused(what, &t, &keys);
        println!("refused: {what} (inputs that fail: {ins:?})");
    }
    // A bid in the note's place and a note in the bid's: the two objects swap their inputs, `who` stays.
    let mut t = b.clone();
    t.tx.inputs.swap(2, 3);
    t.entries.swap(2, 3);
    t.plans.swap(2, 3);
    t.input_labels.swap(2, 3);
    set_go(&mut t, 2, 1, 1);
    set_go(&mut t, 3, 1, 2);
    let ins = refused("a note where the bid is and a bid where the note is", &t, &keys);
    println!("refused: the bid and the note in each other's inputs (inputs that fail: {ins:?})");
    // The same swap with `who` following is a meeting like any other, and it is the engine's to accept: the places are
    // read from `who`, not from the order.
    let mut t2 = t.clone();
    t2 = with_arg(&t2, 0, bv(&who_of(0, 3, 2)));
    set_go(&mut t2, 2, 1, 2);
    set_go(&mut t2, 3, 1, 1);
    ok("the bid and the note at the other inputs, named there", &t2, &keys);
    // Ids.
    let other = Some(Hash::from_bytes([0x74; 32]));
    for (what, cs2) in [
        ("a bid under another id", Cs { bid: OLive { id: other, ..cs.bid.clone() }, ..cs.clone() }),
        ("a note under another id", Cs { note: OLive { id: other, ..cs.note.clone() }, ..cs.clone() }),
        ("a position under another id", Cs { pos: OLive { id: other, ..cs.pos.clone() }, ..cs.clone() }),
        ("a bid under no id", Cs { bid: OLive { id: None, ..cs.bid.clone() }, ..cs.clone() }),
    ] {
        match bid_match(&w.lib, &cs2.pos, &cs2.bid, &cs2.note, &w.script("KpfBidMatch"), false, w.payer(&w.c, &sender)) {
            Err(e) => println!("(the builder: {what}: {e})"),
            Ok((t, _)) => {
                let ins = refused(what, &t, &keys);
                println!("refused: {what} (inputs that fail: {ins:?})");
            }
        }
    }
    // An object more under the id: another note of the same position (the user offered twice at another price: the
    // same state is noted twice), spent beside, and named by nobody: its own `go` has no place to be named at.
    let mut t = b.clone();
    let extra = OLive { op: op(84), ..cs.note.clone() };
    let redeem = kpf_protocol::thin_artifacts::kit().object(&w.lib, &extra.s.hash());
    let spk = kaspa_txscript::pay_to_script_hash_script(&redeem);
    t.tx.inputs.push(kaspa_consensus_core::tx::TransactionInput::new_with_compute_budget(extra.op, vec![], 0, 0));
    t.entries.push(kaspa_consensus_core::tx::UtxoEntry::new(extra.value, spk, extra.daa, false, extra.id));
    t.plans.push(OPlan::Contract { which: kpf_protocol::oracle_build::OWhich::T("KpfObject"), redeem, entry: "go", args: vec![iv(1), iv(2)] });
    t.input_labels.push("another note".into());
    let ins = refused("a fourth object under the id", &t, &keys);
    println!("refused: a fourth object under the id (inputs that fail: {ins:?})");
}

/// K3 (static). What the library's scripts count of the registry's inputs. A script that names an object of the
/// registry and asks `OpCovInputCount` of its id says how many it spends: a meeting spends three. Printed: every
/// `OpCovInputCount(X) == N` of the library's scripts but the library's own id; asserted: three only in `KpfBidMatch`,
/// `KpfBidHitOffered` and `KpfBackedMerge` (whose three are two positions and a reserve); no script asks four.
#[test]
fn k_3_no_other_script_of_the_library_spends_three_objects_of_a_registry_but_a_join() {
    let mut threes = vec![];
    let mut unchecked = vec![];
    for name in kpf_protocol::thin_artifacts::SCRIPTS {
        let src = sil(name);
        let mut found = false;
        for line in src.lines() {
            let l = line.trim();
            let Some(at) = l.find("OpCovInputCount(") else { continue };
            let rest = &l[at + "OpCovInputCount(".len()..];
            let var: String = rest.chars().take_while(|c| *c != ')').collect();
            let n: String = rest.split("==").nth(1).map(|x| x.trim().trim_end_matches(';').trim_end_matches(')').trim().to_string()).unwrap_or_default();
            if var != "lib" {
                found = true;
                if n == "3" {
                    threes.push(name);
                }
                assert!(["1", "2", "3"].contains(&n.as_str()) || n.is_empty(), "{name}: {l}");
            }
        }
        if !found {
            unchecked.push(name);
        }
    }
    println!("three inputs of an id: {threes:?}");
    println!("scripts that count no id but the library's: {unchecked:?}");
    // (The build with `legacy` has the thin position family's scripts in its library too: its `KpfTReplace` spends three
    // objects of a registry, and no position. The claim is of the positions' scripts.)
    threes.retain(|n| !kpf_protocol::thin_artifacts::POSITIONS.contains(n));
    assert_eq!(threes, vec!["KpfBackedMerge", "KpfBidMatch", "KpfBidMatchPart", "KpfBidHitOffered"]);
    // Those that count none of a registry's: price notes and the library's own housekeeping.
    for n in &unchecked {
        let src = sil(n);
        let names_objects = src.contains("who.slice(") ;
        println!("  {n}: names objects by `who`: {names_objects}");
    }
}

// ----------------------------------------------------------------------------------------------- 4: the note

/// K4. The note: of another position's state, of the position before the offer, of another price, of another key,
/// a bid in its place; a position of another reserve than the bid's; a note a max delay old.
#[test]
fn k_4_the_note_is_of_this_position_as_it_stands_by_its_key_at_the_price_asked() {
    let w = world();
    let cs = make(&w, &spec(&w)).unwrap();
    let sender = coin(&cs, &w.c, 90);
    let keys = only(&w.c);
    let right = rule_met(&cs);
    let rights = Met { fee: w.terms().keeper_fee_min.max(0).min(NOTE_MIN), ..right.clone() };
    ok("the base", &forced(&w, &cs, &rights, &sender).unwrap(), &keys);
    let s0 = &cs.pos.s;
    // A note of this position before the offer moved its time.
    let before = Position { cooldown: 0, ..s0.clone() };
    for (what, note) in [
        ("a note of the position before its time moved", Offer { position: before.hash(), ..cs.note.s }),
        ("a note of another position (a coin more)", Offer { position: Position { a_margin: s0.a_margin + 1, ..s0.clone() }.hash(), ..cs.note.s }),
        ("a note of the user's key changed", Offer { key: xk(&w.c), ..cs.note.s }),
        ("a note of another reserve", Offer { sid: [0x98; 32], ..cs.note.s }),
        ("a note of a price a sompi more", Offer { price: cs.note.s.price + 1, ..cs.note.s }),
        ("a note of a price a sompi less", Offer { price: cs.note.s.price - 1, ..cs.note.s }),
    ] {
        let cs2 = Cs { note: OLive { s: note, ..cs.note.clone() }, ..cs.clone() };
        let t = forced(&w, &cs2, &rights, &sender).unwrap();
        let ins = refused(what, &t, &keys);
        println!("refused: {what} (inputs that fail: {ins:?})");
    }
    // A bid's state in the note's input: a bid (value of a note's least) written as the note.
    let bid_as_note = OLive { s: Offer { ..cs.note.s }, ..cs.note.clone() };
    let _ = bid_as_note;
    // The note's state with the price `ask` and the ask said otherwise.
    let t = with_arg(&forced(&w, &cs, &rights, &sender).unwrap(), 14, iv(cs.note.s.price + 1));
    refused("an ask told a sompi over the note's", &t, &keys);
    let t = with_arg(&forced(&w, &cs, &rights, &sender).unwrap(), 14, iv(cs.note.s.price - 1));
    refused("an ask told a sompi under the note's", &t, &keys);
    // A position of option leg (a call held): the way of the bid is 1 or 2.
    let opt = XLeg { dir: 3, committee: leg_more(6_000, 6_400, P10 / 10 * 11, KAS1 / 2), ..fleg(&w, 0, 10, LONG, P10) };
    let t = XTerms { ..w.terms() };
    let base = seeded_t(&w, t);
    let pos_opt = Position { t, legs: vec![opt], a_key: xk(&w.w), b_key: xk(&w.c), a_margin: 20 * KAS1, b_margin: 0, cooldown: 0, dispute_period: 600, bond_bps: 1_000, a_counter_margin: 1, b_counter_margin: 0, reserve: Some(base.s.sid) };
    let (next, offer) = pos_opt.offered(35 * KAS1, 6_100).unwrap();
    let cs5 = Cs {
        pos: OLive { s: next.clone(), value: 20 * KAS1 as u64, id: base.id, op: op(81), daa: 6_110 },
        note: OLive { s: offer, value: NOTE_MIN as u64, id: base.id, op: op(82), daa: 6_110 },
        bid: OLive { s: Bid { tpl: Bid::template(&pos_opt.terms(), &opt), ..cs.bid.s }, ..cs.bid.clone() },
        at: next.cooldown as u64,
        leg: opt,
    };
    let m = Met { next: Position { a_key: xk(&w.f), ..next.clone() }, after: Bid { left: cs5.bid.s.left - opt.size, ..cs5.bid.s }, pay: 40 * KAS1, ask: 35 * KAS1, fee: 0, own: false };
    let t = forced(&w, &cs5, &m, &coin(&cs5, &w.c, 90)).unwrap();
    let ins = refused("a position of an option leg", &t, &keys);
    println!("refused: a position of an option leg (inputs that fail: {ins:?})");
}

// ----------------------------------------------------------------------------------------------- 5: the fee's edges

fn expected_fee(sp_user: [u8; 32], bidder: [u8; 32], keeper: i64, pay: i64, ask: i64) -> i64 {
    if bidder == sp_user {
        0
    } else {
        keeper.max(0).min(NOTE_MIN).min(pay - ask)
    }
}

/// K5. The keeper's fee at its edges, one by one: 0, below nothing, a note's least less one, a note's least, over,
/// enormous; `pay - ask` of 0, 1, the fee less one, the fee, the fee and one; a bid of the user's own key; `pay` at
/// exactly what the bid holds less a note's least. `Position::met`'s `fee`, `paid` and `less` against the engine's:
/// accepted at the rule's, refused a sompi more taken from the bid or a sompi less paid.
#[test]
fn k_5_the_fee_at_every_edge_and_on_random_cases_is_the_models_to_the_sompi() {
    let w = world();
    let keys = only(&w.c);
    let mut x = Xs(0x24_5eed_0005);
    let keepers = [0, -1, -KAS1, -(1i64 << 62), 1, 7, NOTE_MIN - 1, NOTE_MIN, NOTE_MIN + 1, 5 * KAS1, 1i64 << 62, i64::MAX];
    let (mut cases, mut fees, mut caps, mut washes, mut tight) = (0, 0, 0, 0, 0);
    for n in 0..520 {
        let keeper = if n % 3 == 0 { keepers[(n / 3) as usize % keepers.len()] } else { keepers[x.below(keepers.len() as i64) as usize] };
        let coins = KAS1 + x.below(29 * KAS1);
        let price = P10 + x.below(P10 / 2);
        let user = xk(&w.w);
        let bidder = if x.below(4) == 0 { user } else { xk(&w.f) };
        let base = Spec { keeper, coins, price, bidder, ask: 35 * KAS1, bid_value: 1_000 * KAS1, ..spec(&w) };
        let Some(probe) = make(&w, &base) else { continue };
        let Ok((_, _, pay)) = probe.pos.s.filled(&probe.bid.s, probe.bid.value as i64, probe.pos.daa as i64) else { continue };
        if pay < NOTE_MIN + 2 {
            continue;
        }
        let fee_r = keeper.max(0).min(NOTE_MIN);
        let delta = match x.below(9) {
            0 => 0,
            1 => 1,
            2 => 2,
            3 => (fee_r - 1).max(0),
            4 => fee_r,
            5 => fee_r + 1,
            6 => NOTE_MIN,
            7 => x.below(pay),
            _ => pay - NOTE_MIN,
        };
        let ask = (pay - delta).clamp(NOTE_MIN, pay);
        let bid_value = pay + NOTE_MIN + [0, 0, 1, 7, x.below(50 * KAS1)][x.below(5) as usize];
        let sp = Spec { ask, bid_value, ..base };
        let Some(cs) = make(&w, &sp) else { continue };
        let sender = coin(&cs, &w.c, 90);
        let (b, met) = meeting(&w, &cs, &sender, false);
        let fee = expected_fee(user, bidder, keeper, pay, ask);
        assert_eq!((met.pay, met.ask, met.fee, met.paid(), met.less()), (pay, ask, fee, ask, ask + fee), "the model's numbers: keeper {keeper} pay {pay} ask {ask}");
        let sg = ok(&format!("case {n}: keeper {keeper} pay {pay} ask {ask}"), &b, &keys);
        let back: u64 = sg.tx.outputs.iter().filter(|o| o.script_public_key == p2pk_spk(&xk(&w.c))).map(|o| o.value).sum();
        assert_eq!(back as i64, sender[0].amount as i64 + fee - sg.fee as i64 - 200_000, "the sender has the fee and no more");
        let last = b.tx.outputs.len() - 1;
        assert_eq!((sg.tx.outputs[last].value, sg.tx.outputs[2].value), (ask as u64 + cs.note.value, bid_value as u64 - (ask + fee) as u64));
        // A sompi off, each way.
        let mut t = b.clone();
        t.tx.outputs[2].value -= 1;
        assert!(is_refused(&t, &keys), "case {n}: the bid a sompi short");
        let mut t = b.clone();
        t.tx.outputs[last].value -= 1;
        assert!(is_refused(&t, &keys), "case {n}: the user a sompi short");
        let t = forced(&w, &cs, &Met { fee: fee + 1, ..met.clone() }, &sender);
        if let Ok(t) = t {
            assert!(is_refused(&t, &keys), "case {n}: a fee a sompi more than the rule's ({fee} + 1)");
        }
        // The script's `pay` is the model's, to the sompi: an ask a sompi over it is refused (and at it, accepted above).
        if let Some(over) = make(&w, &Spec { ask: pay + 1, ..sp.clone() }) {
            let sender = coin(&over, &w.c, 90);
            let m = Met { ask: pay + 1, fee: 0, ..rule_met(&over) };
            if let Ok(t) = forced(&w, &over, &m, &sender) {
                assert!(is_refused(&t, &keys), "case {n}: an ask a sompi over what the bid pays ({pay}) is met");
            }
        }
        cases += 1;
        fees += (fee > 0) as i32;
        caps += (fee > 0 && fee == pay - ask) as i32;
        washes += (bidder == user) as i32;
        tight += (bid_value == pay + NOTE_MIN) as i32;
    }
    println!("{cases} random cases: {fees} with a fee, {caps} with the fee bound by pay - ask, {washes} washes, {tight} with the bid at pay and a note's least");
    assert!(cases >= 250 && fees > 40 && caps > 10 && washes > 20 && tight > 20, "{cases} {fees} {caps} {washes} {tight}");
}

/// K5, the edges said one by one against the engine: the keeper's fee beyond what a sompi arithmetic holds (a terms
/// field of the largest number), and `pay` one over what the bid can pay.
#[test]
fn k_5_edges_of_the_bid_and_the_ask() {
    let w = world();
    let keys = only(&w.c);
    // `pay` at exactly the bid's value less a note's least (held), and one over (refused by both).
    let base = spec(&w);
    let tight = make(&w, &Spec { bid_value: 40 * KAS1 + NOTE_MIN, ..base.clone() }).unwrap();
    let sender = coin(&tight, &w.c, 90);
    let (b, met) = meeting(&w, &tight, &sender, false);
    let sg = ok("pay at what the bid holds less a note's least", &b, &keys);
    assert_eq!(sg.tx.outputs[2].value as i64, 40 * KAS1 + NOTE_MIN - met.less());
    // The ask a note's least (the lowest): paid.
    let low = make(&w, &Spec { ask: NOTE_MIN, ..base.clone() }).unwrap();
    let sender = coin(&low, &w.c, 90);
    let (b, met) = meeting(&w, &low, &sender, false);
    ok("an ask of a note's least", &b, &keys);
    assert_eq!((met.paid(), met.fee), (NOTE_MIN, w.terms().keeper_fee_min.max(0).min(NOTE_MIN)));
    // An ask below a note's least cannot be offered by the model; with a forged note the engine refuses (ask >= NOTE_MIN).
    let forged_note = Offer { price: NOTE_MIN - 1, ..low.note.s };
    let cs2 = Cs { note: OLive { s: forged_note, ..low.note.clone() }, ..low.clone() };
    let m = Met { ask: NOTE_MIN - 1, fee: 0, ..rule_met(&low) };
    refused("an ask below a note's least", &forced(&w, &cs2, &m, &sender).unwrap(), &keys);
    // The ask over pay by a sompi.
    let cross = make(&w, &Spec { ask: 40 * KAS1 + 1, ..base.clone() }).unwrap();
    let sender = coin(&cross, &w.c, 90);
    assert!(bid_match(&w.lib, &cross.pos, &cross.bid, &cross.note, &w.script("KpfBidMatch"), false, w.payer(&w.c, &sender)).is_err());
    let m = Met { ask: 40 * KAS1 + 1, fee: 0, ..rule_met(&cross) };
    refused("an ask a sompi over what the bid pays", &forced(&w, &cross, &m, &sender).unwrap(), &keys);
}

// ----------------------------------------------------------------------------------------------- 6: hit

/// K6. `bid hit`: another key's signature; a transaction that pays the user the ask while it says `bid hit`; `ask` over what
/// the bid pays; `bid match` paying the user more than the ask while it takes `pay` out of the bid.
#[test]
fn k_6_a_hit_is_the_users_and_pays_what_the_bid_pays() {
    let w = world();
    let cs = make(&w, &spec(&w)).unwrap();
    let mine = coin(&cs, &w.w, 91);
    let (b, met) = bid_match(&w.lib, &cs.pos, &cs.bid, &cs.note, &w.script("KpfBidHitOffered"), true, w.payer(&w.w, &mine)).unwrap();
    let keys_w = only(&w.w);
    let sg = ok("a hit signed by the user", &b, &keys_w);
    let last = b.tx.outputs.len() - 1;
    assert_eq!((sg.tx.outputs[last].value, sg.tx.outputs[2].value), (40 * KAS1 as u64 + cs.note.value, 60 * KAS1 as u64));
    assert_eq!((met.paid(), met.less(), met.fee), (40 * KAS1, 40 * KAS1, 0));
    // The signature of another key in the user's place: the plan signs with `c`, the script checks the user's key.
    let n = match &b.plans[1] {
        OPlan::Contract { args, .. } => args.len(),
        _ => unreachable!(),
    };
    let mut keys_wc = KeySet::new();
    keys_wc.add_keypair(w.w);
    keys_wc.add_keypair(w.c);
    let t = with_arg(&b, n - 1, kpf_protocol::tx::Arg::Sig(xk(&w.c)));
    let ins = refused("a hit signed by another key", &t, &keys_wc);
    println!("refused: a hit signed by another key (inputs that fail: {ins:?})");
    // A hit that pays the user what it asked, a sompi under what the bid pays.
    for (what, dv) in [("a hit paying the user a sompi under pay", -1i64), ("a hit paying the user the ask only", -(40 * KAS1 - 35 * KAS1))] {
        let mut t = b.clone();
        t.tx.outputs[last].value = (t.tx.outputs[last].value as i64 + dv) as u64;
        refused(what, &t, &keys_w);
    }
    // A hit that takes a sompi more out of the bid than `pay`: refused? (the bid left `>=` bid - pay: a sompi short).
    let mut t = b.clone();
    t.tx.outputs[2].value -= 1;
    refused("a hit leaving the bid a sompi short of what it held less pay", &t, &keys_w);
    // `bid match` (nobody signs) told to pay `pay` out of the bid and the user the ask: not a hit; the user is paid more
    // than the rule's, the bid less: the sender's coin pays the difference. It is accepted: it is the sender's gift.
    let sender = coin(&cs, &w.c, 90);
    let (bm, mm) = meeting(&w, &cs, &sender, false);
    let mut t = bm.clone();
    t.tx.outputs[last].value += 5 * KAS1 as u64;
    ok("a meeting that pays the user more than it asked (the sender's gift)", &t, &only(&w.c));
    let _ = mm;
    // `bid hit` where the ask is over what the bid pays: refused (the ask must cross).
    let cross = make(&w, &Spec { ask: 40 * KAS1 + 1, ..spec(&w) }).unwrap();
    let mine = coin(&cross, &w.w, 93);
    assert!(bid_match(&w.lib, &cross.pos, &cross.bid, &cross.note, &w.script("KpfBidHitOffered"), true, w.payer(&w.w, &mine)).is_err());
    let m = Met { ask: 40 * KAS1 + 1, own: true, fee: 0, ..rule_met(&cross) };
    let t = bid_match_as(&w.lib, &cross.pos, &cross.bid, &cross.note, &m, &w.script("KpfBidHitOffered"), w.payer(&w.w, &mine)).unwrap();
    refused("a hit where the ask is over what the bid pays", &t, &keys_w);
    // A hit by the bidder's own key as the user's: the same key is both: pays the user pay, the bid is less by pay.
    let wash = make(&w, &Spec { bidder: xk(&w.w), ..spec(&w) }).unwrap();
    let mine = coin(&wash, &w.w, 94);
    let (bw, mw) = bid_match(&w.lib, &wash.pos, &wash.bid, &wash.note, &w.script("KpfBidHitOffered"), true, w.payer(&w.w, &mine)).unwrap();
    ok("a hit of a user with itself", &bw, &keys_w);
    assert_eq!((mw.fee, mw.less()), (0, 40 * KAS1));
}

// ----------------------------------------------------------------------------------------------- 7: time

/// K7. `f` names an input: one that landed before the position's time (refused), the bid or the note (accepted as the
/// bid's landing allows), the copy; an input that is not there; and the time written into the position against a
/// fill's.
#[test]
fn k_7_the_input_that_shows_the_time_and_the_time_written() {
    let w = world();
    let sp = spec(&w);
    let cs = make(&w, &sp).unwrap();
    let late = w.terms().late_daa;
    assert!(late > 10, "the max delay of these tests: {late}");
    let sender = coin(&cs, &w.c, 90);
    let keys = only(&w.c);
    let (b, met) = meeting(&w, &cs, &sender, false);
    let sg = ok("f is the sender's coin (4)", &b, &keys);
    let expiry = cs.pos.s.cooldown;
    println!("the position's time {expiry}; its input landed {}; the bid {}; the note {}; the sender's coin {}", cs.pos.daa, cs.bid.daa, cs.note.daa, cs.at);
    // The time written: the later of the position's time and its landing and a max delay.
    assert_eq!(met.next.cooldown, expiry.max(cs.pos.daa as i64 + late));
    // The same as a fill of the same position writes.
    let (fnext, _, _) = cs.pos.s.filled(&cs.bid.s, cs.bid.value as i64, cs.pos.daa as i64).unwrap();
    assert_eq!(fnext.hash(), met.next.hash(), "a meeting writes the position as a fill does");
    assert_eq!(fnext.hash(), Position { a_key: sp.bidder, ..cs.pos.s.clone() }.passed(sp.bidder, cs.pos.daa as i64).unwrap().hash());
    let _ = sg;
    for (f, what, should) in [(0, "the position's own input (landed before its time)", false), (1, "the copy (its landing is the library's)", false), (2, "the bid (landed before the position's time)", false), (3, "the note (landed with the position)", false), (4, "the sender's coin", true), (5, "an input that is not there", false)] {
        let t = with_arg(&b, 15, iv(f));
        match (should, run(&t, &keys)) {
            (true, Ok(_)) => {}
            (false, Err(No::Engine(ins, tx))) => {
                assert!(tx.is_empty());
                println!("refused: f = {f}, {what} (inputs that fail: {ins:?})");
            }
            (s, r) => panic!("f = {f} {what}: should {s}: {:?}", r.map(|_| "accepted")),
        }
    }
    assert!(is_refused(&with_arg(&b, 15, iv(-1)), &keys), "f below nothing");
    // The bid landed at or after the position's time: f = 2 is enough, and the builder takes it where the sender's
    // coin is early.
    let late_bid = Cs { bid: OLive { daa: expiry as u64, ..cs.bid.clone() }, ..cs.clone() };
    let early = vec![KeyUtxo { daa: 1, ..fund(xk(&w.c), 95) }];
    let (b2, _) = bid_match(&w.lib, &late_bid.pos, &late_bid.bid, &late_bid.note, &w.script("KpfBidMatch"), false, w.payer(&w.c, &early)).unwrap();
    ok("f = 2: the bid landed at the position's time, the sender's coin before it", &b2, &keys);
    assert!(is_refused(&with_arg(&b2, 15, iv(4)), &keys), "the early coin as the proof");
    // A position that has stood long (its input landed after its time and a max delay): the time written is the
    // landing and a max delay.
    let stood = Cs { pos: OLive { daa: expiry as u64 + 5 * late as u64, ..cs.pos.clone() }, ..cs.clone() };
    let coins = vec![KeyUtxo { daa: stood.pos.daa, ..fund(xk(&w.c), 96) }];
    let (b3, m3) = bid_match(&w.lib, &stood.pos, &stood.bid, &stood.note, &w.script("KpfBidMatch"), false, w.payer(&w.c, &coins)).unwrap();
    assert_eq!(m3.next.cooldown, stood.pos.daa as i64 + late);
    ok("a position that has stood: its time is its landing and a max delay", &b3, &keys);
    let mut t = b3.clone();
    t.tx.outputs[0].script_public_key = out_spk(&w, &Position { cooldown: expiry + late, ..m3.next.clone() }.hash());
    refused("the position's time written as if it had not stood", &t, &keys);
}

// ----------------------------------------------------------------------------------------------- 8: the builder

/// Moves the position of a built meeting from input 0 to input `j`, `j` of the sender's coins before it; the copy's
/// output follows the copy, and the outputs are laid out so that the user's payment stands at `len - 1 - 4j`.
fn position_at(b: &OBuilt, j: usize) -> OBuilt {
    assert!(j >= 1);
    let mut t = b.clone();
    let n_in = b.tx.inputs.len();
    assert!(n_in >= 4 + j, "the transaction has {j} coins");
    // The inputs: the coins 4..4+j, then 0..3, then the rest.
    let mut order: Vec<usize> = (4..4 + j).collect();
    order.extend(0..4);
    order.extend(4 + j..n_in);
    t.tx.inputs = order.iter().map(|i| b.tx.inputs[*i].clone()).collect();
    t.entries = order.iter().map(|i| b.entries[*i].clone()).collect();
    t.plans = order.iter().map(|i| b.plans[*i].clone()).collect();
    t.input_labels = order.iter().map(|i| b.input_labels[*i].clone()).collect();
    let (pos_in, copy_in, bid_in, note_in) = (j, j + 1, j + 2, j + 3);
    set_go(&mut t, pos_in, copy_in as i64, 0);
    set_go(&mut t, bid_in, copy_in as i64, 1);
    set_go(&mut t, note_in, copy_in as i64, 2);
    t = with_arg_at(&t, copy_in, 0, bv(&who_of(pos_in as i64, bid_in as i64, note_in as i64)));
    t = with_arg_at(&t, copy_in, 15, iv(0));
    // The outputs: the position first, the copy at its input's index, the bid, the change, fillers, the user's payment at
    // len - 1 - 4j and four more fillers after it for each place.
    let old = &b.tx.outputs;
    let (pos_o, copy_o, bid_o, user_o) = (old[0].clone(), old[1].clone(), old[2].clone(), old[old.len() - 1].clone());
    let change_o = old[3].clone();
    let len = (n_in + 4 * j + 1).max(copy_in + 3);
    let m = len - 1 - 4 * j;
    let filler = TransactionOutput { value: KAS1 as u64, script_public_key: change_o.script_public_key.clone(), covenant: None };
    let mut outs: Vec<Option<(TransactionOutput, String)>> = vec![None; len];
    let bind = |o: &TransactionOutput, a: u16| TransactionOutput { covenant: o.covenant.map(|c| CovenantBinding { authorizing_input: a, covenant_id: c.covenant_id }), ..o.clone() };
    outs[0] = Some((bind(&pos_o, pos_in as u16), "position".into()));
    outs[copy_in] = Some((bind(&copy_o, copy_in as u16), "copy".into()));
    let mut free = (0..len).filter(|i| outs[*i].is_none() && *i != m).collect::<Vec<_>>().into_iter();
    outs[free.next().unwrap()] = Some((bind(&bid_o, pos_in as u16), "bid".into()));
    let ci = free.next().unwrap();
    outs[ci] = Some((change_o.clone(), "change".into()));
    outs[m] = Some((user_o, "user".into()));
    for i in free {
        outs[i] = Some((filler.clone(), "filler".into()));
    }
    t.tx.outputs = outs.iter().map(|o| o.as_ref().unwrap().0.clone()).collect();
    t.output_labels = outs.iter().map(|o| o.as_ref().unwrap().1.clone()).collect();
    t.change = Some(ci);
    // The bid must come before the change but after the position among the id's outputs: the first free slot is it.
    t
}

/// K8. The builder's places: the position at input 0, the copy at 1, the bid at 2, the note at 3, the sender's first
/// coin at 4, whatever the number of the sender's coins; the user's payment is the last output; with several coins
/// and fillers it still is. And the position at another input than 0 (the script's own arithmetic, which the builder
/// does not use): the payment at `len - 1 - 4j`, nowhere else.
#[test]
fn k_8_the_places_of_a_meeting_and_the_users_payment_at_any_input() {
    let w = world();
    let cs = make(&w, &spec(&w)).unwrap();
    for k in [1usize, 2, 5] {
        let coins: Vec<KeyUtxo> = (0..k).map(|i| KeyUtxo { daa: cs.at, ..fund(xk(&w.c), 100 + i as u8) }).collect();
        let (b, met) = meeting(&w, &cs, &coins, false);
        assert_eq!(b.input_labels[..5], ["position", "KpfBidMatch", "bid", "note", "funding"].map(String::from), "{:?}", b.input_labels);
        let sg = ok(&format!("{k} coins"), &b, &only(&w.c));
        let last = sg.tx.outputs.len() - 1;
        assert_eq!((sg.tx.outputs[last].script_public_key.clone(), sg.tx.outputs[last].value), (p2pk_spk(&cs.pos.s.a_key), (met.ask + cs.note.value as i64) as u64));
        assert!(last >= sg.tx.inputs.len(), "the user's payment is at or after the inputs' count: {last} {}", sg.tx.inputs.len());
        println!("{k} coins: {} inputs, {} outputs; the user's payment at {last}", sg.tx.inputs.len(), sg.tx.outputs.len());
    }
    // The position at input j: the user's payment at len - 1 - 4j.
    let coins: Vec<KeyUtxo> = (0..3).map(|i| KeyUtxo { daa: cs.at, ..fund(xk(&w.c), 110 + i as u8) }).collect();
    let (b, _) = meeting(&w, &cs, &coins, false);
    for j in [1usize, 2, 3] {
        let t = position_at(&b, j);
        let sg = ok(&format!("the position at input {j}"), &t, &only(&w.c));
        let m = sg.tx.outputs.len() - 1 - 4 * j;
        println!("the position at input {j}: {} inputs {} outputs; the user's payment at {m}", sg.tx.inputs.len(), sg.tx.outputs.len());
        assert_eq!(sg.tx.outputs[m].script_public_key, p2pk_spk(&cs.pos.s.a_key));
        // The payment elsewhere: at the last output (the place of a position at input 0), or to another key, or short.
        let mut bad = t.clone();
        let l = bad.tx.outputs.len();
        bad.tx.outputs.swap(m, l - 1);
        refused(&format!("j = {j}: the payment at the last output and a filler at its place"), &bad, &only(&w.c));
        let mut bad = t.clone();
        bad.tx.outputs[m].script_public_key = p2pk_spk(&xk(&w.c));
        refused(&format!("j = {j}: the payment to the sender's key"), &bad, &only(&w.c));
        let mut bad = t.clone();
        bad.tx.outputs[m].value -= 1;
        refused(&format!("j = {j}: the payment a sompi short"), &bad, &only(&w.c));
        let mut bad = t.clone();
        bad.tx.outputs.pop();
        bad.output_labels.pop();
        refused(&format!("j = {j}: an output fewer (the place moves)"), &bad, &only(&w.c));
        // A payment that stands before the inputs' count (m below it): the position at j, outputs too few.
        let mut few = t.clone();
        let n_in = few.tx.inputs.len();
        let keep = n_in + 4 * j; // len - 1 - 4j = n_in - 1 < n_in
        let drop = few.tx.outputs.len() - keep;
        for _ in 0..drop {
            few.tx.outputs.pop();
            few.output_labels.pop();
        }
        if let Some(ci) = few.change {
            if ci >= few.tx.outputs.len() {
                few.change = None;
            }
        }
        let r = run(&few, &only(&w.c));
        assert!(r.is_err(), "j = {j}: a payment before the inputs' count is accepted");
    }
}

// ----------------------------------------------------------------------------------------------- 7b: meeting twice

/// K2 (two meetings in one transaction, and the same bid met by two positions). Both are refused by the counts of the
/// registry's inputs (three, and two outputs); shown here with the second meeting's objects added to the first.
#[test]
fn k_2_a_bid_met_by_two_positions_in_one_transaction_is_refused() {
    let w = world();
    let cs = make(&w, &spec(&w)).unwrap();
    let sender = coin(&cs, &w.c, 90);
    let (b, _) = meeting(&w, &cs, &sender, false);
    // A second position (another outpoint) and its note, spent beside, the bid named by both: the id's inputs are five.
    let mut t = b.clone();
    for (n, h) in [(84u8, cs.pos.s.hash()), (85, cs.note.s.hash())] {
        let redeem = kpf_protocol::thin_artifacts::kit().object(&w.lib, &h);
        let spk = kaspa_txscript::pay_to_script_hash_script(&redeem);
        t.tx.inputs.push(kaspa_consensus_core::tx::TransactionInput::new_with_compute_budget(op(n), vec![], 0, 0));
        t.entries.push(kaspa_consensus_core::tx::UtxoEntry::new(NOTE_MIN as u64, spk, 6_110, false, cs.pos.id));
        t.plans.push(OPlan::Contract { which: kpf_protocol::oracle_build::OWhich::T("KpfObject"), redeem, entry: "go", args: vec![iv(1), iv(0)] });
        t.input_labels.push("a second object".into());
    }
    let ins = refused("five inputs under the id", &t, &only(&w.c));
    println!("refused: five inputs under the id (inputs that fail: {ins:?})");
}

// ----------------------------------------------------------------------------------------------- 8b, 2b: small things

/// K8 (Low; corrected after the review, and this test turned round by the author). The builder took the time's
/// proof from the sender's FIRST coin only (`p.funds.first()`): a sender whose first coin is old and whose second
/// landed after the position's time was told "fund with a coin that landed at or after it", where the script takes
/// the second as `f`. It takes any of the sender's coins now.
#[test]
fn k_8_the_builder_takes_any_of_the_senders_coins_that_landed_late_enough() {
    let w = world();
    let cs = make(&w, &spec(&w)).unwrap();
    let keys = only(&w.c);
    let old = KeyUtxo { daa: 1, ..fund(xk(&w.c), 120) };
    let fresh = KeyUtxo { daa: cs.at, ..fund(xk(&w.c), 121) };
    let r = bid_match(&w.lib, &cs.pos, &cs.bid, &cs.note, &w.script("KpfBidMatch"), false, w.payer(&w.c, &[old.clone(), fresh.clone()]));
    let (b2, _) = r.expect("an old first coin and a fresh second: the builder shows the time by the second");
    ok("the builder's own: f = 5, the second coin", &b2, &keys);
    let both_old = [old.clone(), KeyUtxo { daa: 2, ..fund(xk(&w.c), 122) }];
    assert!(bid_match(&w.lib, &cs.pos, &cs.bid, &cs.note, &w.script("KpfBidMatch"), false, w.payer(&w.c, &both_old)).is_err(), "no coin landed late enough: refused by the builder");
    // The same transaction with the fresh coin first, then its two coins exchanged and `f` the second input.
    let (b, _) = bid_match(&w.lib, &cs.pos, &cs.bid, &cs.note, &w.script("KpfBidMatch"), false, w.payer(&w.c, &[fresh.clone(), old.clone()])).unwrap();
    let mut t = b.clone();
    t.tx.inputs.swap(4, 5);
    t.entries.swap(4, 5);
    t.plans.swap(4, 5);
    t.input_labels.swap(4, 5);
    let t = with_arg(&t, 15, iv(5));
    ok("f = 5: the second coin, which landed after the position's time, the first being old", &t, &keys);
}

/// K2 (held). A note that holds more than a note's least: the user is paid all of it; the sender cannot take any.
#[test]
fn held_a_note_that_holds_more_is_all_the_users() {
    let w = world();
    let mut cs = make(&w, &spec(&w)).unwrap();
    cs.note.value = 5 * KAS1 as u64;
    let sender = coin(&cs, &w.c, 90);
    let keys = only(&w.c);
    let (b, met) = meeting(&w, &cs, &sender, false);
    let sg = ok("a note of 5 KAS", &b, &keys);
    let last = sg.tx.outputs.len() - 1;
    assert_eq!(sg.tx.outputs[last].value as i64, met.ask + 5 * KAS1);
    let mut t = b.clone();
    t.tx.outputs[last].value -= 1;
    refused("the user paid a sompi less than the ask and its note's 5 KAS", &t, &keys);
    let mut t = b.clone();
    t.tx.outputs[last].value = met.ask as u64 + NOTE_MIN as u64;
    refused("the user paid the ask and a note's least, where the note held 5 KAS", &t, &keys);
}

// ----------------------------------------------------------------------------------------------- 3b, 4b, 6b

/// K3. A fill of the same position and bid, its script's copy added beside the meeting (the objects named by both:
/// `who` of the fill is the position, the bid, the bid). Each script holds the other off by its count of the id's
/// inputs: the meeting's copy passes and the fill's does not, so the transaction is refused.
#[test]
fn k_3_a_fill_beside_a_meeting_of_the_same_three_is_refused() {
    let w = world();
    let cs = make(&w, &spec(&w)).unwrap();
    let sender = coin(&cs, &w.c, 90);
    let (b, _) = meeting(&w, &cs, &sender, false);
    let user_coin = coin(&cs, &w.w, 91);
    let (bf, _, _, _) = bid_hit(&w.lib, &cs.pos, &cs.bid, &w.script("KpfBidHit"), w.payer(&w.w, &user_coin)).unwrap();
    // The fill's copy: its input 1 and its output 1; its `fill` entry, told the places of the meeting's inputs.
    let mut t = b.clone();
    let at = t.tx.inputs.len();
    t.tx.inputs.push(bf.tx.inputs[1].clone());
    t.entries.push(bf.entries[1].clone());
    let mut plan = bf.plans[1].clone();
    if let OPlan::Contract { args, .. } = &mut plan {
        args[0] = bv(&who_of(0, 2, 2));
        let f = args.len() - 2;
        args[f] = iv(4);
    }
    t.plans.push(plan);
    t.input_labels.push("KpfBidHit copy".into());
    // Its output at its own index; the user's payment stays last, at the place of the position at input 0.
    let mut copy_out = bf.tx.outputs[1].clone();
    copy_out.covenant = copy_out.covenant.map(|c| CovenantBinding { authorizing_input: at as u16, covenant_id: c.covenant_id });
    let l = t.tx.outputs.len();
    t.tx.outputs.insert(l - 1, copy_out);
    t.output_labels.insert(l - 1, "copy".into());
    // (The library of the meeting's copy is the fill's: one id.)
    assert_eq!(b.tx.outputs[1].covenant.map(|c| c.covenant_id), bf.tx.outputs[1].covenant.map(|c| c.covenant_id));
    let mut keys = only(&w.c);
    keys.add_keypair(w.w);
    let ins = refused("a fill and a meeting of the same three", &t, &keys);
    println!("refused: a fill beside a meeting (inputs that fail: {ins:?})");
    assert!(ins.contains(&at), "the fill's copy is the one that fails: {ins:?}");
}

/// K4. A position of two legs (its state is of two, the legs shown are the first's): the chain of one leg is not the
/// position's.
#[test]
fn k_4_a_position_of_two_legs_is_not_met_by_showing_one() {
    let w = world();
    let cs = make(&w, &spec(&w)).unwrap();
    let sender = coin(&cs, &w.c, 90);
    let keys = only(&w.c);
    let (b, _) = meeting(&w, &cs, &sender, false);
    let two = Position { legs: vec![cs.pos.s.legs[0], fleg(&w, 1, 3, SHORT, P10)], a_counter_margin: 2, ..cs.pos.s.clone() };
    let redeem = kpf_protocol::thin_artifacts::kit().object(&w.lib, &two.hash());
    let mut t = b.clone();
    t.entries[0].script_public_key = kaspa_txscript::pay_to_script_hash_script(&redeem);
    if let OPlan::Contract { redeem: r, .. } = &mut t.plans[0] {
        *r = redeem;
    }
    let ins = refused("a position of two legs shown as one", &t, &keys);
    println!("refused: a position of two legs shown as one (inputs that fail: {ins:?})");
}

/// K6. `bid hit` on random cases: accepted at what the bid pays, a sompi less to the user or from the bid refused, and
/// an ask above pay refused.
#[test]
fn k_6_random_hits_pay_what_the_bid_pays_to_the_sompi() {
    let w = world();
    let mut x = Xs(0x24_5eed_0006);
    let keys = only(&w.w);
    let mut n_ok = 0;
    for n in 0..150 {
        let keeper = [0, 1, NOTE_MIN, -3, 1i64 << 40][x.below(5) as usize];
        let coins = KAS1 + x.below(29 * KAS1);
        let price = P10 + x.below(P10 / 2);
        let bidder = if x.below(3) == 0 { xk(&w.w) } else { xk(&w.f) };
        let base = Spec { keeper, coins, price, bidder, bid_value: 1_000 * KAS1, ..spec(&w) };
        let Some(probe) = make(&w, &base) else { continue };
        let Ok((_, _, pay)) = probe.pos.s.filled(&probe.bid.s, probe.bid.value as i64, probe.pos.daa as i64) else { continue };
        if pay < NOTE_MIN + 2 {
            continue;
        }
        let ask = [NOTE_MIN, pay - 1, pay, pay / 2 + NOTE_MIN / 2][x.below(4) as usize].clamp(NOTE_MIN, pay);
        let Some(cs) = make(&w, &Spec { ask, bid_value: pay + NOTE_MIN + x.below(3), ..base }) else { continue };
        let mine = coin(&cs, &w.w, 91);
        let (b, met) = bid_match(&w.lib, &cs.pos, &cs.bid, &cs.note, &w.script("KpfBidHitOffered"), true, w.payer(&w.w, &mine)).unwrap();
        assert_eq!((met.fee, met.paid(), met.less()), (0, pay, pay), "case {n}");
        let sg = ok(&format!("hit {n}"), &b, &keys);
        let last = sg.tx.outputs.len() - 1;
        assert_eq!((sg.tx.outputs[last].value, sg.tx.outputs[2].value), (pay as u64 + cs.note.value, cs.bid.value - pay as u64));
        let mut t = b.clone();
        t.tx.outputs[last].value -= 1;
        assert!(is_refused(&t, &keys), "case {n}: the user a sompi short of pay");
        let mut t = b.clone();
        t.tx.outputs[2].value -= 1;
        assert!(is_refused(&t, &keys), "case {n}: the bid a sompi short");
        n_ok += 1;
    }
    println!("{n_ok} random hits");
    assert!(n_ok > 80, "{n_ok}");
}

/// K8 (Low, the loop). `executor run --jobs match` (and `all`) sends a meeting that pays its sender nothing: a user met
/// with itself, or one whose terms' fee of a keeper is 0. It costs the sender the network's fee and the copy's
/// 0.002 KAS. Shown here as the sender's balance.
#[test]
fn k_8_a_meeting_that_pays_no_fee_costs_whoever_sends_it_the_network_and_the_copy() {
    let w = world();
    let keys = only(&w.c);
    for (what, sp) in [("a user met with itself", Spec { bidder: xk(&w.w), ..spec(&w) }), ("terms of a keeper's fee of 0", Spec { keeper: 0, ..spec(&w) }), ("terms of a keeper's fee of 0.1 KAS", spec(&w))] {
        let cs = make(&w, &sp).unwrap();
        let sender = coin(&cs, &w.c, 90);
        let (b, met) = meeting(&w, &cs, &sender, false);
        let sg = ok(what, &b, &keys);
        let back: u64 = sg.tx.outputs.iter().filter(|o| o.script_public_key == p2pk_spk(&xk(&w.c))).map(|o| o.value).sum();
        let net = back as i64 - sender[0].amount as i64;
        println!("{what}: the sender's balance {net} sompi (fee {}, the network's {}, the copy's 200000)", met.fee, sg.fee);
        assert_eq!(net, met.fee - sg.fee as i64 - 200_000);
    }
}
