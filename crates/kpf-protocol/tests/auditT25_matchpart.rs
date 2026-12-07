//! Review T25: `KpfBidMatchPart` (docs/ARCHITECTURE.md 15.24, "a part"): `part`, what it is made of
//! (`KpfBidHitPart.hit` and `KpfOfferTakePart.take`), the engine's `Position::met_part`, the builder `thin_build::bid_match_part`.
//! A test named `p_N_...` is the review's point N; one named `held_...` is something that was tried and held.
//! Fixtures are those of `auditT24_meet`.

use kaspa_consensus_core::tx::{CovenantBinding, TransactionId, TransactionOutpoint, TransactionOutput};
use kaspa_consensus_core::Hash;
use kpf_protocol::ledger::Key;
use kpf_protocol::cmarket::CMarket;
use kpf_protocol::backed::{leg_more, Bid, MetPart, Offer};
use kpf_protocol::cross::{XLeg, XTerms};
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
    #[allow(dead_code)]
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
    world_scaled(0)
}
/// A world whose markets have the scale `scale` (0: the testnet's).
fn world_scaled(scale: i64) -> World {
    let (c, w, f) = (kp(2), kp(3), kp(9));
    let mut keys = KeySet::new();
    for k in [&c, &w, &f] {
        keys.add_keypair(*k);
    }
    let rid = Hash::from_bytes([0x52; 32]);
    let mut markets: Vec<CMarket> = (0..4u8)
        .map(|i| {
            let mut m = CMarket::testnet(rid.as_bytes(), [0xc0 + i; 32]);
            if scale > 0 {
                m.p.scale = scale;
            }
            m
        })
        .collect();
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
    /// What the position's output landed at (the note's too).
    landed: i64,
    /// What the note holds (a note's least where the user put no more into it).
    note_value: i64,
}

fn spec(w: &World) -> Spec {
    Spec { keeper: w.terms().keeper_fee_min, coins: 20 * KAS1, units: 10, entry: P10, user: xk(&w.w), bidder: xk(&w.f), price: P10 / 10 * 12, ask: 35 * KAS1, bid_value: 100 * KAS1, left_units: 6, cmax: 3 * KAS1, floor: KAS1, fmax: 0, upto: 0, leg_fee: 0, way: LONG, landed: 6_110, note_value: NOTE_MIN }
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
    let pos = OLive { s: next, value: sp.coins as u64, id: reserve.id, op: op(81), daa: sp.landed as u64 };
    let note = OLive { s: offer, value: sp.note_value as u64, id: reserve.id, op: op(82), daa: sp.landed as u64 };
    let bid = Bid { sid: reserve.s.sid, key: sp.bidder, tpl: Bid::template(&s.terms(), &l1), direction: sp.way, price: sp.price, left: sp.left_units * l1.scale, cmax: sp.cmax, floor: sp.floor, fmax: sp.fmax, upto: sp.upto };
    let bid = OLive { s: bid, value: sp.bid_value as u64, id: reserve.id, op: op(83), daa: 6_010 };
    let at = pos.s.cooldown as u64;
    Some(Cs { pos, note, bid, at, leg: l1 })
}

fn coin(cs: &Cs, who: &Keypair, n: u8) -> Vec<KeyUtxo> {
    vec![KeyUtxo { daa: cs.at, ..fund(xk(who), n) }]
}
/// Many small coins of the sender, which landed at the position's time: KIP-9 takes from a transaction's storage mass
/// what its inputs are many and small, which a transaction whose outputs hold little needs to be built at all.
fn coins_many(cs: &Cs, who: &Keypair, n: u8) -> Vec<KeyUtxo> {
    (0..n).map(|i| KeyUtxo { amount: 5 * KAS1 as u64, daa: cs.at, ..fund(xk(who), 150 + i) }).collect()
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
/// What the engine says: Some(true) accepted, Some(false) refused by a script, None refused by a transaction rule.
fn engine_says(b: &OBuilt, keys: &KeySet) -> Option<bool> {
    match run(b, keys) {
        Ok(_) => Some(true),
        Err(No::Engine(inputs, tx)) => {
            let other = tx.iter().any(|e| !e.starts_with("mass exceeds block limits"));
            if other || inputs.is_empty() {
                None
            } else {
                Some(false)
            }
        }
        Err(No::Builder(_)) => None,
    }
}

/// The base part meeting of a case, built by the rule, and the rule's outcome.
fn meeting(w: &World, cs: &Cs, sender: &[KeyUtxo]) -> (OBuilt, MetPart) {
    bid_match_part(&w.lib, &cs.pos, &cs.bid, &cs.note, &w.script("KpfBidMatchPart"), w.payer(&w.c, sender)).unwrap_or_else(|e| panic!("the rule's part meeting: {e}"))
}
fn forced(w: &World, cs: &Cs, m: &MetPart, sender: &[KeyUtxo]) -> Result<OBuilt, kpf_protocol::Error> {
    bid_match_part_as(&w.lib, &cs.pos, &cs.bid, &cs.note, m, &w.script("KpfBidMatchPart"), w.payer(&w.c, sender))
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

fn sil(name: &str) -> String {
    // (The thin position family's sources are in `contracts/legacy/positions/`, and the 171 family's in
    // `contracts/legacy/backed/` since 7 December 2026: the build with `legacy` reads them too. Review IR10-8.)
    let at = |dir: &str| std::fs::read_to_string(format!("{}/../../contracts/{dir}{name}.sil", env!("CARGO_MANIFEST_DIR")));
    at("").or_else(|_| at("legacy/positions/")).or_else(|_| at("legacy/backed/")).unwrap()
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
fn squash(s: &str) -> String {
    s.lines().map(|l| l.split("//").next().unwrap_or("")).collect::<String>().split_whitespace().collect()
}
fn norm(v: &[&str]) -> Vec<String> {
    v.iter().map(|s| s.split_whitespace().collect::<String>()).collect()
}

/// P1 (line for line). Every `require` of `KpfBidHitPart.hit` and of `KpfOfferTakePart.take`, whitespace taken out, against the
/// statements of `KpfBidMatchPart.match`: which are not there word for word, and which of the two lists they are.
#[test]
fn p_1_every_line_of_a_bids_part_and_an_offers_part_is_in_a_meeting_of_a_part_or_is_accounted_for() {
    let (mp_src, bid_src, off_src) = (sil("KpfBidMatchPart"), sil("KpfBidHitPart"), sil("KpfOfferTakePart"));
    let mine = statements(&body(&mp_src, "entry match("));
    // (the three scripts name their terms `tb`.)
    let bid = statements(&body(&bid_src, "entry hit("));
    let off = statements(&body(&off_src, "entry take("));
    let missing = |from: &[String]| -> Vec<String> { from.iter().filter(|s| !mine.contains(s)).cloned().collect() };
    let (mb, mo) = (missing(&bid), missing(&off));
    println!("--- of KpfBidHitPart.hit ({} statements), not in KpfBidMatchPart.match:", bid.len());
    for s in &mb {
        println!("   {s}");
    }
    println!("--- of KpfOfferTakePart.take ({} statements), not in KpfBidMatchPart.match:", off.len());
    for s in &mo {
        println!("   {s}");
    }
    println!("--- of KpfBidMatchPart.match ({} statements), in neither:", mine.len());
    for s in mine.iter().filter(|s| !bid.contains(s) && !off.contains(s)) {
        println!("   {s}");
    }
    // The bid's part: the third place (a meeting names three), the count of the id's inputs (two, three), the
    // units' bound against `left` (a meeting's units ARE `left`), the user's signature (a note stands for it), the
    // count of outputs (three, four), the bid's output (it holds less by p1 and the fee, not by pay) and the payment.
    let bid_expected = norm(&[
        "require(who.slice(16, 24) == who.slice(8, 16));",
        "require(OpCovInputCount(id) == 2);",
        "require(units <= left);",
        "signedBy(s, mv.slice(1, 33));",
        "require(OpCovOutputCount(id) == 3);",
        "require(tx.outputs[c1o].scriptPubKey == spkOf(rs, partOf(tb, lg, mv, size - units, coins - c1, mv.slice(0, 33), wt), slotLen));",
        "require(tx.outputs[c2].value >= tx.inputs[n].value - pay);",
        "require(tx.outputs[m].value >= pay);",
    ]);
    assert_eq!(mb, bid_expected, "the lines of KpfBidHitPart.hit that a meeting of a part does not have word for word");
    // The offer's part: the places, the note's place (q for n), the counts, the taker's signature, the note's price
    // (`ask` for `price`), the part's output (the bidder's key for `to`), the IOU (its place and `ask`).
    let off_expected = norm(&[
        "require(who.slice(16, 24) == who.slice(8, 16));",
        "require(byte[32](ns.slice(STATE_AT, STATE_AT + 32)) == blake2b(i9(NOTE_TAG) + mv.slice(138, 171) + i9(NOTE_OFFER) + p33(byte[32](rs.slice(STATE_AT, STATE_AT + 32))) + mv.slice(0, 33) + i9(price)));",
        "require(price - p1 >= NOTE_MIN);",
        "signedBy(t, byte[](to));",
        "require(OpCovInputCount(id) == 2);",
        "require(OpCovOutputCount(id) == 3);",
        "require(tx.outputs[c0].scriptPubKey == spkOf(rs, partOf(tb, lg, mv, units, c1, mv.slice(0, 1) + byte[](to), wt), slotLen));",
        "require(tx.outputs[c2].scriptPubKey == spkOf(rs, blake2b(i9(NOTE_TAG) + mv.slice(138, 171) + i9(NOTE_OFFER) + p33(h2) + mv.slice(0, 33) + i9(price - p1)), slotLen));",
        "require(tx.outputs[c2].value >= tx.inputs[n].value);",
    ]);
    assert_eq!(mo, off_expected, "the lines of KpfOfferTakePart.take that a meeting of a part does not have word for word");
    // (The rest's state is `h2` in a meeting of a part and in an offer's part, and written out in a bid's part: the same
    // call.)
    let h2 = squash("byte[32] h2 = partOf(tb, lg, mv, size - units, coins - c1, mv.slice(0, 33), wt);");
    for (src, head) in [(&mp_src, "entry match("), (&off_src, "entry take(")] {
        assert!(squash(&body(src, head)).contains(&h2));
    }
    // The helper functions are the bid's (and the offer's), word for word; the release too.
    for f in ["function p33(", "function i9(", "function slotOf(", "function goesOn(", "function spkOf(", "function timeOf(", "function feeOf(", "function partOf(", "entry release("] {
        let a = squash(&body(&mp_src, f));
        assert_eq!(a, squash(&body(&bid_src, f)), "{f} against KpfBidHitPart");
        if !f.contains("feeOf") {
            assert_eq!(a, squash(&body(&off_src, f)), "{f} against KpfOfferTakePart");
        }
    }
    // The constants a meeting repeats are the others'.
    for (k, v) in [("ORACLE_FEE = 200000", "KpfBidHitPart"), ("STATE_AT = 2", "KpfBidHitPart"), ("NOTE_TAG = 12", "KpfBidHitPart"), ("NOTE_BID = 25", "KpfBidHitPart"), ("NOTE_MIN = 20000000", "KpfBidHitPart"), ("NOTE_OFFER = 24", "KpfOfferTakePart"), ("NOTE_MIN = 20000000", "KpfOfferTakePart"), ("KEEPER_AT = 37", "KpfBidMatch")] {
        assert!(mp_src.contains(k) && sil(v).contains(k), "{k} {v}");
    }
    // The entry's own set of arguments is KpfBidMatch.match's (the same names in the same order, whose places the builder
    // and the loop write by position).
    let sig = |src: &str, head: &str| -> String { let at = src.find(head).unwrap(); src[at..at + src[at..].find(')').unwrap()].to_string() };
    assert_eq!(sig(&mp_src, "entry match(").replace("entry match(", ""), sig(&sil("KpfBidMatch"), "entry match(").replace("entry match(", ""));
}
/// What the rule (the script's lines, as `Position::met_part` is meant to have them) makes of a case, written by hand
/// and WITHOUT its bounds: a test builds the transaction the rule would build if no bound refused it. The leg's fee is
/// not counted (a case with one is built by the rule's own function).
fn hand(cs: &Cs) -> MetPart {
    let a = &cs.pos.s;
    let l = a.legs[0];
    let b = &cs.bid.s;
    let (units, size, ask) = (b.left as i128, l.size as i128, cs.note.s.price as i128);
    let c1 = ((a.a_margin as i128 * units) / size) as i64;
    let p1 = ((ask * units + size - 1) / size) as i64;
    let wt = a.at_will(cs.pos.daa as i64);
    let part = Position { legs: vec![XLeg { size: b.left, ..l }], a_margin: c1, a_key: b.key, cooldown: wt, ..a.clone() };
    let rest = Position { legs: vec![XLeg { size: l.size - b.left, ..l }], a_margin: a.a_margin - c1, cooldown: wt, ..a.clone() };
    let u = b.left / l.scale;
    let pay = if b.direction == LONG { c1 + u * b.price - u * l.entry } else { c1 + u * l.entry - u * b.price };
    // The fee of whoever sends is a meeting's, whole or part: the terms' least fee of a keeper, a note's least at the most,
    // no more than what is between the two limits (`pay - p1`); none where the bid's key is the user's.
    let keeper = a.t.keeper_fee_min.max(0).min(NOTE_MIN);
    let fee = if b.key == a.a_key { 0 } else { keeper.min(pay - p1).max(0) };
    let note = Offer { position: rest.hash(), price: cs.note.s.price - p1, ..cs.note.s };
    MetPart { part, rest, after: Bid { left: 0, ..*b }, note, pay, ask: p1, fee }
}

// ----------------------------------------------------------------------------------------------- 2: who loses

/// P2. The user, the bidder, the sender: each paid, held or written a sompi off the rule's. The base is the docs' case
/// (six units of ten at a bid of 12 and an ask of 35).
#[test]
fn p_2_who_loses_a_sompi_off() {
    let w = world();
    let cs = make(&w, &spec(&w)).unwrap();
    let sender = coin(&cs, &w.c, 90);
    let keys = only(&w.c);
    let (b, met) = meeting(&w, &cs, &sender);
    let sg = ok("the base", &b, &keys);
    assert_eq!(hand(&cs), met, "the rule by hand is Position::met_part's");
    let last = b.tx.outputs.len() - 1;
    assert_eq!(b.output_labels, ["the part", "KpfBidMatchPart", "the rest", "bid", "note", "change", "what the position's user is paid for the part"]);
    assert_eq!(b.tx.outputs[last].script_public_key, p2pk_spk(&cs.pos.s.a_key));
    let mut tried = 0;
    let mut m = |what: &str, f: &dyn Fn(&mut OBuilt)| {
        let mut t = b.clone();
        f(&mut t);
        let inputs = refused(what, &t, &keys);
        assert!(inputs.contains(&1), "{what}: the copy fails: {inputs:?}");
        tried += 1;
    };
    // The user.
    m("the user paid a sompi less", &|t| t.tx.outputs[last].value -= 1);
    m("the user paid to the sender's key", &|t| t.tx.outputs[last].script_public_key = p2pk_spk(&xk(&w.c)));
    m("the user paid to the bidder's key", &|t| t.tx.outputs[last].script_public_key = p2pk_spk(&xk(&w.f)));
    m("the user paid at the place before the last (the change in its place)", &|t| t.tx.outputs.swap(last - 1, last));
    m("the user paid nothing: the output removed", &|t| {
        t.tx.outputs.pop();
        t.output_labels.pop();
    });
    // The rest: the user's position, short of coins, to another key, with other units, another time.
    let rest = met.rest.clone();
    let set = |t: &mut OBuilt, k: usize, a: &Position| t.tx.outputs[k].script_public_key = out_spk(&w, &a.hash());
    m("the rest a sompi short of value", &|t| t.tx.outputs[2].value -= 1);
    m("the rest to the sender's key", &|t| set(t, 2, &Position { a_key: xk(&w.c), ..rest.clone() }));
    m("the rest to the bidder's key", &|t| set(t, 2, &Position { a_key: xk(&w.f), ..rest.clone() }));
    m("the rest with a coin less", &|t| set(t, 2, &Position { a_margin: rest.a_margin - 1, ..rest.clone() }));
    m("the rest with a coin more", &|t| set(t, 2, &Position { a_margin: rest.a_margin + 1, ..rest.clone() }));
    for (what, d) in [("a lot more", cs.leg.scale), ("a lot less", -cs.leg.scale), ("a sompi of a unit more", 1), ("a sompi of a unit less", -1)] {
        m(&format!("the rest with {what}"), &|t| set(t, 2, &Position { legs: vec![XLeg { size: rest.legs[0].size + d, ..rest.legs[0] }], ..rest.clone() }));
    }
    m("the rest with its time a DAA later", &|t| set(t, 2, &Position { cooldown: rest.cooldown + 1, ..rest.clone() }));
    m("the rest with its time a DAA earlier", &|t| set(t, 2, &Position { cooldown: rest.cooldown - 1, ..rest.clone() }));
    m("the rest with the old time", &|t| set(t, 2, &Position { cooldown: cs.pos.s.cooldown - 1, ..rest.clone() }));
    m("the rest with another entry", &|t| set(t, 2, &Position { legs: vec![XLeg { entry: rest.legs[0].entry + 1, ..rest.legs[0] }], ..rest.clone() }));
    m("the rest as the part is", &|t| set(t, 2, &met.part));
    m("the rest as the position was", &|t| set(t, 2, &cs.pos.s));
    // Its new note: another price, another key, another state, holding less than the old note.
    let note = met.note;
    let setn = |t: &mut OBuilt, n: &Offer| t.tx.outputs[4].script_public_key = out_spk(&w, &n.hash());
    m("the IOU at a price a sompi more", &|t| setn(t, &Offer { price: note.price + 1, ..note }));
    m("the IOU at a price a sompi less", &|t| setn(t, &Offer { price: note.price - 1, ..note }));
    m("the IOU at the whole price still", &|t| setn(t, &cs.note.s));
    m("the IOU by another key", &|t| setn(t, &Offer { key: xk(&w.c), ..note }));
    m("the IOU of another reserve", &|t| setn(t, &Offer { sid: [9; 32], ..note }));
    m("the IOU of the old position's state", &|t| setn(t, &Offer { position: cs.pos.s.hash(), ..note }));
    m("the IOU of the part's state", &|t| setn(t, &Offer { position: met.part.hash(), ..note }));
    m("the IOU of the rest with another time", &|t| setn(t, &Offer { position: Position { cooldown: rest.cooldown + 1, ..rest.clone() }.hash(), ..note }));
    m("the IOU holding a sompi less than the old note", &|t| t.tx.outputs[4].value -= 1);
    m("the note not written (a plain output)", &|t| {
        t.tx.outputs[4].script_public_key = p2pk_spk(&xk(&w.w));
        t.tx.outputs[4].covenant = None;
    });
    // The bidder: the part (its units and coins and template), the bid.
    let part = met.part.clone();
    for (what, d) in [("a lot more", cs.leg.scale), ("a lot less (a sender that chooses a smaller number)", -cs.leg.scale), ("a sompi of a unit more", 1), ("a sompi of a unit less", -1)] {
        m(&format!("the part with {what}"), &|t| set(t, 0, &Position { legs: vec![XLeg { size: part.legs[0].size + d, ..part.legs[0] }], ..part.clone() }));
    }
    m("the part a sompi short of value", &|t| t.tx.outputs[0].value -= 1);
    m("the part to the sender's key", &|t| set(t, 0, &Position { a_key: xk(&w.c), ..part.clone() }));
    m("the part left to the user", &|t| set(t, 0, &Position { a_key: xk(&w.w), ..part.clone() }));
    m("the part with a coin more", &|t| set(t, 0, &Position { a_margin: part.a_margin + 1, ..part.clone() }));
    m("the part with a coin less", &|t| set(t, 0, &Position { a_margin: part.a_margin - 1, ..part.clone() }));
    m("the part with another time", &|t| set(t, 0, &Position { cooldown: part.cooldown + 1, ..part.clone() }));
    m("the part of another market", &|t| set(t, 0, &Position { legs: vec![XLeg { market: w.markets[1].id(), ..part.legs[0] }], ..part.clone() }));
    m("the part of another scale", &|t| set(t, 0, &Position { legs: vec![XLeg { scale: part.legs[0].scale * 2, ..part.legs[0] }], ..part.clone() }));
    m("the part of another limit", &|t| set(t, 0, &Position { legs: vec![XLeg { price_max: part.legs[0].price_max - 1, ..part.legs[0] }], ..part.clone() }));
    m("the part of another way", &|t| set(t, 0, &Position { legs: vec![XLeg { dir: SHORT, ..part.legs[0] }], ..part.clone() }));
    m("the part of another entry", &|t| set(t, 0, &Position { legs: vec![XLeg { entry: part.legs[0].entry - 1, ..part.legs[0] }], ..part.clone() }));
    m("the part of other terms", &|t| set(t, 0, &Position { t: XTerms { late_daa: part.t.late_daa + 1, ..part.t }, ..part.clone() }));
    m("the part of the whole position's units and coins", &|t| set(t, 0, &Position { a_key: part.a_key, ..cs.pos.s.clone() }));
    let after = met.after;
    let setb = |t: &mut OBuilt, bd: &Bid| t.tx.outputs[3].script_public_key = out_spk(&w, &bd.hash());
    for (what, bad) in [
        ("key", Bid { key: xk(&w.c), ..after }),
        ("price", Bid { price: after.price + 1, ..after }),
        ("left a lot more (units left that it does not have)", Bid { left: cs.leg.scale, ..after }),
        ("left a sompi more", Bid { left: 1, ..after }),
        ("left the old", Bid { left: cs.bid.s.left, ..after }),
        ("left the position's units less the bid's", Bid { left: cs.leg.size - cs.bid.s.left, ..after }),
        ("cmax", Bid { cmax: after.cmax + 1, ..after }),
        ("floor", Bid { floor: after.floor - 1, ..after }),
        ("fmax", Bid { fmax: after.fmax + 1, ..after }),
        ("upto", Bid { upto: after.upto + 1, ..after }),
        ("way", Bid { direction: SHORT, ..after }),
        ("tpl", Bid { tpl: [7; 32], ..after }),
        ("sid", Bid { sid: [8; 32], ..after }),
    ] {
        m(&format!("the bid written with another {what}"), &|t| setb(t, &bad));
    }
    m("the bid a sompi short (the sender takes a sompi more than the fee)", &|t| t.tx.outputs[3].value -= 1);
    m("the bid short by the whole fee more", &|t| t.tx.outputs[3].value -= met.fee as u64);
    m("the bid not written (a plain output)", &|t| {
        t.tx.outputs[3].script_public_key = p2pk_spk(&xk(&w.f));
        t.tx.outputs[3].covenant = None;
    });
    m("the bid and the note in each other's places", &|t| t.tx.outputs.swap(3, 4));
    m("the part and the rest in each other's places", &|t| t.tx.outputs.swap(0, 2));
    m("the copy not going on (a sompi short of its fee)", &|t| t.tx.outputs[1].value -= 1);
    println!("{tried} mutations refused");
    // The sender has the fee, and no more.
    let back: u64 = sg.tx.outputs.iter().filter(|o| o.script_public_key == p2pk_spk(&xk(&w.c))).map(|o| o.value).sum();
    assert_eq!(back as i64, sender[0].amount as i64 + met.fee - sg.fee as i64 - 200_000, "the sender's gain is the fee less the network's and the copy's");
    assert_eq!(met.fee, w.terms().keeper_fee_min, "six of ten units pay the whole keeper's fee, as a whole meeting does (between the limits there are 3 KAS)");
    // More than the rule is taken is not refused where it is the sender's loss: the bid left a sompi more, the user paid
    // a sompi more, the rest a sompi more.
    for (what, k) in [("the bid left a sompi more", 3usize), ("the user paid a sompi more", last), ("the rest a sompi more", 2), ("the part a sompi more", 0), ("the note a sompi more", 4)] {
        let mut t = b.clone();
        t.tx.outputs[k].value += 1;
        ok(what, &t, &keys);
    }
}

/// P2 (the bounds of the bid, which a part holds as `KpfBidHitPart.hit` does). The case is given an outcome by hand where
/// the rule would refuse it: the coins a unit over `cmax`, `pay` under `floor`, a leg's fee over `fmax`, the bid
/// short of what it must hold, a bid's price over the leg's limit, a bid for the other way, the position outside the
/// bid's template. The same with the bound held is accepted (the `held` row).
#[test]
fn p_2_the_bidder_is_bound_to_what_it_bid_and_to_nothing_else() {
    let w = world();
    let keys = only(&w.c);
    let base = spec(&w);
    // pay is 24 KAS here (six units of ten from 10 to 12, and 12 of coins); c1 = 12 KAS: two a unit.
    let rows: Vec<(&str, Spec, bool)> = vec![
        ("held: cmax exactly the part's coins a unit", Spec { cmax: 2 * KAS1, ..base.clone() }, false),
        ("coins a sompi a unit over cmax", Spec { cmax: 2 * KAS1 - 1, ..base.clone() }, true),
        ("held: floor exactly pay / units", Spec { floor: 4 * KAS1, ..base.clone() }, false),
        ("pay a sompi a unit under floor", Spec { floor: 4 * KAS1 + 1, ..base.clone() }, true),
        ("held: the bid holds pay and a note's least", Spec { bid_value: 24 * KAS1 + NOTE_MIN, ..base.clone() }, false),
        ("the bid holds a sompi less than pay and a note's least", Spec { bid_value: 24 * KAS1 + NOTE_MIN - 1, ..base.clone() }, true),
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
        let built = bid_match_part(&w.lib, &cs.pos, &cs.bid, &cs.note, &w.script("KpfBidMatchPart"), w.payer(&w.c, &sender));
        assert_eq!(built.is_err(), refused_by_rule, "{what}: the builder's verdict: {:?}", built.as_ref().err());
        if refused_by_rule {
            // The engine, given what the rule would be without the bound.
            let t = forced(&w, &cs, &hand(&cs), &sender).unwrap();
            let ins = refused(what, &t, &keys);
            println!("refused: {what} (inputs that fail: {ins:?})");
        } else {
            let (b, _) = built.unwrap();
            let sg = ok(what, &b, &keys);
            println!("accepted: {what} (bid left {})", sg.tx.outputs[3].value);
        }
    }
    // The leg's fee over fmax, alone: the rule's own outcome of the held case (with the leg's fee in pay), the bid
    // written with an fmax a sompi less than the leg's fee a unit a day.
    let fee_sp = Spec { leg_fee: P10 / 40, fmax: P10 / 40, upto: 6_000 + 864_000, ..base.clone() };
    let held_cs = make(&w, &fee_sp).unwrap();
    let (_, held_m) = meeting(&w, &held_cs, &coin(&held_cs, &w.c, 93));
    let bad_cs = make(&w, &Spec { fmax: P10 / 40 - 1, ..fee_sp.clone() }).unwrap();
    let bad_m = MetPart { after: Bid { fmax: P10 / 40 - 1, ..held_m.after }, ..held_m.clone() };
    let t = forced(&w, &bad_cs, &bad_m, &coin(&bad_cs, &w.c, 93)).unwrap();
    refused("fmax a sompi under the leg's fee, all else the rule's", &t, &keys);
    assert!(held_m.pay < 24 * KAS1, "the leg's fee is in pay: {}", held_m.pay);
    // The position outside the bid's template: the bid is the same, the position's leg is another market, another
    // scale, another limit, other terms, another reserve.
    let cs = make(&w, &base).unwrap();
    let sender = coin(&cs, &w.c, 90);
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
        let t = forced(&w, &cs2, &hand(&cs2), &sender).unwrap();
        let ins = refused(what, &t, &keys);
        println!("refused: {what} (inputs that fail: {ins:?})");
    }
    // The bid's price a sompi over the leg's limit.
    let over = make(&w, &Spec { price: w.markets[0].p.price_max + 1, ..base.clone() }).unwrap();
    let t = forced(&w, &over, &hand(&over), &coin(&over, &w.c, 91)).unwrap();
    refused("a price a sompi over the leg's limit", &t, &keys);
    // A bid's left that is not a whole number of units (a sompi of a unit over): the units are not a multiple of the scale.
    let odd = Cs { bid: OLive { s: Bid { left: cs.bid.s.left + 1, ..cs.bid.s }, ..cs.bid.clone() }, ..cs.clone() };
    let t = forced(&w, &odd, &hand(&odd), &coin(&odd, &w.c, 94)).unwrap();
    refused("units that are no multiple of the scale", &t, &keys);
    // A position whose leg is an option: the way of the bid is 1 or 2, and an option's is 3.
    let opt = XLeg { dir: 3, committee: leg_more(6_000, 6_400, P10 / 10 * 11, KAS1 / 2), ..fleg(&w, 0, 10, LONG, P10) };
    let t_opt = w.terms();
    let base_opt = seeded_t(&w, t_opt);
    let pos_opt = Position { t: t_opt, legs: vec![opt], a_key: xk(&w.w), b_key: xk(&w.c), a_margin: 20 * KAS1, b_margin: 0, cooldown: 0, dispute_period: 600, bond_bps: 1_000, a_counter_margin: 1, b_counter_margin: 0, reserve: Some(base_opt.s.sid) };
    let (next_opt, offer_opt) = pos_opt.offered(35 * KAS1, 6_100).unwrap();
    let cs_opt = Cs {
        pos: OLive { s: next_opt.clone(), value: 20 * KAS1 as u64, id: base_opt.id, op: op(81), daa: 6_110 },
        note: OLive { s: offer_opt, value: NOTE_MIN as u64, id: base_opt.id, op: op(82), daa: 6_110 },
        bid: OLive { s: Bid { tpl: Bid::template(&pos_opt.terms(), &opt), left: 6 * opt.scale, ..cs.bid.s }, ..cs.bid.clone() },
        at: next_opt.cooldown as u64,
        leg: opt,
    };
    assert!(next_opt.met_part(&cs_opt.bid.s, cs_opt.bid.value as i64, &cs_opt.note.s, 6_110).is_err());
    let t = forced(&w, &cs_opt, &hand(&cs_opt), &coin(&cs_opt, &w.c, 95)).unwrap();
    refused("a position of an option leg", &t, &keys);
    // A position whose count of legs says two while it holds one, and a position of two legs shown as one.
    let bad_pos = Position { a_counter_margin: 2, ..cs.pos.s.clone() };
    let cs4 = Cs { pos: OLive { s: bad_pos.clone(), ..cs.pos.clone() }, note: OLive { s: Offer { position: bad_pos.hash(), ..cs.note.s }, ..cs.note.clone() }, ..cs.clone() };
    let t = forced(&w, &cs4, &hand(&cs4), &coin(&cs4, &w.c, 92)).unwrap();
    let ins = refused("a position that counts two legs and holds one", &t, &keys);
    println!("refused: a position whose count of legs is two (inputs that fail: {ins:?})");
    let two = Position { legs: vec![cs.pos.s.legs[0], fleg(&w, 1, 3, SHORT, P10)], a_counter_margin: 2, ..cs.pos.s.clone() };
    let (b, _) = meeting(&w, &cs, &sender);
    let redeem = kpf_protocol::thin_artifacts::kit().object(&w.lib, &two.hash());
    let mut t = b.clone();
    t.entries[0].script_public_key = kaspa_txscript::pay_to_script_hash_script(&redeem);
    if let OPlan::Contract { redeem: r, .. } = &mut t.plans[0] {
        *r = redeem;
    }
    refused("a position of two legs shown as one", &t, &keys);
}

// ----------------------------------------------------------------------------------------------- 3: the rounding

/// What the script makes of a case, written out from its lines (the split quotients of the script, in 128 bits, with
/// the closed forms beside them) and WITHOUT the leg's fee (a case of this model has none). Err names the line that
/// refuses the case.
#[derive(Debug, Clone, PartialEq)]
struct Rule {
    c1: i64,
    p1: i64,
    pay: i64,
    fee: i64,
}

fn model(cs: &Cs) -> Result<Rule, &'static str> {
    let a = &cs.pos.s;
    let l = a.legs[0];
    let b = &cs.bid.s;
    let (size, sc, xe) = (l.size as i128, l.scale as i128, l.entry as i128);
    let (units, ask, coins, price) = (b.left as i128, cs.note.s.price as i128, a.a_margin as i128, b.price as i128);
    let nm = NOTE_MIN as i128;
    if !(b.direction == 1 || b.direction == 2) || l.dir != b.direction {
        return Err("the leg is not of the bid's way");
    }
    if !(sc > 0 && units > 0 && units < size && units % sc == 0) {
        return Err("the units are not whole units, above nothing and fewer than the position's");
    }
    if !(price > 0 && price <= l.price_max as i128) {
        return Err("the bid's price is not within the leg's limit");
    }
    if (cs.pos.value as i128) < coins {
        return Err("the position holds less than its coins");
    }
    let c1 = (coins / size) * units + ((coins % size) * units) / size;
    assert_eq!(c1, coins * units / size, "the script's split quotient is the floor");
    if c1 < nm {
        return Err("the part's coins are under a note's least");
    }
    if coins - c1 < nm {
        return Err("the rest's coins are under a note's least");
    }
    let u = units / sc;
    let pay = if b.direction == 2 { c1 + u * xe - u * price } else { c1 + u * price - u * xe };
    if c1 > u * b.cmax as i128 {
        return Err("the part's coins are over cmax a unit");
    }
    if pay < u * b.floor as i128 {
        return Err("pay is under floor a unit");
    }
    if pay < nm {
        return Err("pay is under a note's least");
    }
    if pay > cs.bid.value as i128 - nm {
        return Err("pay is over what the bid holds less a note's least");
    }
    let p1 = (ask / size) * units + ((ask % size) * units + size - 1) / size;
    assert_eq!(p1, (ask * units + size - 1) / size, "the script's rounding up is the ceiling");
    if p1 < nm {
        return Err("the part's price is under a note's least");
    }
    if ask - p1 < nm {
        return Err("the rest's price is under a note's least");
    }
    if p1 > pay {
        return Err("the two do not cross: p1 is over pay");
    }
    // The fee is a whole meeting's: the terms' least fee of a keeper (a note's least at the most), whatever the units.
    let mut fee = (a.t.keeper_fee_min as i128).max(0).min(nm);
    if fee > pay - p1 {
        fee = pay - p1;
    }
    if b.key == a.a_key {
        fee = 0;
    }
    Ok(Rule { c1: c1 as i64, p1: p1 as i64, pay: pay as i64, fee: fee as i64 })
}

#[derive(Default, Debug)]
struct Tally {
    accepted: u32,
    refused_by_rule: u32,
    engine_refused: u32,
    inconclusive: u32,
    reasons: std::collections::BTreeMap<&'static str, u32>,
    with_fee: u32,
    capped: u32,
    /// Cases that pay the keeper's fee whole (not cut by what is between the limits), and of them those that a note's least cut.
    whole_fee: u32,
    at_note_min: u32,
    washes: u32,
    notes: Vec<String>,
    unminable: u32,
    vs_bid: u32,
    vs_offer: u32,
}

/// One case against the model, `Position::met_part`, the builder and the engine. Returns whether the rule accepts it.
/// Accepted: built by the rule, accepted by the engine, the amounts compared with the model's, and each amount a
/// sompi off refused. Refused by the model: `met_part` refuses too, and the engine, given what the rule would be
/// without the line that refuses it, refuses it too.
fn judge(w: &World, cs: &Cs, t: &mut Tally, what: &str) -> bool {
    let keys = only(&w.c);
    let sender = coins_many(cs, &w.c, 2);
    let md = model(cs);
    let r = cs.pos.s.met_part(&cs.bid.s, cs.bid.value as i64, &cs.note.s, cs.pos.daa as i64);
    assert_eq!(md.is_ok(), r.is_ok(), "{what}: the model says {md:?}; met_part says {:?}", r.as_ref().map(|_| "ok"));
    match (md, r) {
        (Ok(rule), Ok(met)) => {
            let a = &cs.pos.s;
            assert_eq!((met.part.a_margin, met.rest.a_margin, met.ask, met.pay, met.fee, met.note.price), (rule.c1, a.a_margin - rule.c1, rule.p1, rule.pay, rule.fee, cs.note.s.price - rule.p1), "{what}: met_part's numbers are the model's");
            assert_eq!(met, hand(cs), "{what}: by hand");
            assert_eq!((met.part.legs[0].size, met.rest.legs[0].size, met.after.left), (cs.bid.s.left, cs.leg.size - cs.bid.s.left, 0));
            // The user is paid what a taker at `ask` of the same units pays it; the bid pays no more than a fill of the same
            // units by the user would (`KpfBidHitPart.hit`); the price is whole.
            let (taken_part, taken_rest, taken_note, taken_paid) = a.taken_part(&cs.note.s, cs.bid.s.left, cs.bid.s.key, cs.pos.daa as i64).unwrap();
            assert_eq!((&taken_part, &taken_rest, &taken_note, taken_paid), (&met.part, &met.rest, &met.note, met.ask), "{what}: the same as KpfOfferTakePart.take");
            let (f_part, f_rest, f_after, f_pay) = a.filled_part(&cs.bid.s, cs.bid.value as i64, cs.bid.s.left, cs.pos.daa as i64).unwrap();
            assert_eq!((&f_part, &f_rest, &f_after, f_pay), (&met.part, &met.rest, &met.after, met.pay), "{what}: the same as KpfBidHitPart.hit");
            assert!(met.ask + met.fee <= met.pay, "{what}: the bidder pays no more than KpfBidHitPart.hit would");
            assert_eq!(met.ask + met.note.price, cs.note.s.price, "{what}: p1 and the rest are the whole ask");
            // (A part meeting whose outputs are too small for the block's storage mass is not built: KIP-9.)
            let b = match bid_match_part(&w.lib, &cs.pos, &cs.bid, &cs.note, &w.script("KpfBidMatchPart"), w.payer(&w.c, &sender)) {
                Ok((b, _)) => b,
                Err(e) if e.to_string().contains("too small to be mined") || e.to_string().contains("storage mass") => {
                    t.unminable += 1;
                    if t.notes.len() < 8 {
                        t.notes.push(format!("{what}: {e}"));
                    }
                    return true;
                }
                Err(e) => panic!("{what}: the rule's meeting is not built: {e}"),
            };
            let sg = ok(what, &b, &keys);
            let last = sg.tx.outputs.len() - 1;
            assert_eq!(
                (sg.tx.outputs[0].value, sg.tx.outputs[2].value, sg.tx.outputs[3].value, sg.tx.outputs[4].value, sg.tx.outputs[last].value),
                (rule.c1 as u64, cs.pos.value - rule.c1 as u64, cs.bid.value - (rule.p1 + rule.fee) as u64, cs.note.value, rule.p1 as u64),
                "{what}: the amounts"
            );
            let back: u64 = sg.tx.outputs.iter().filter(|o| o.script_public_key == p2pk_spk(&xk(&w.c))).map(|o| o.value).sum();
            let had: i64 = sender.iter().map(|c| c.amount as i64).sum();
            assert_eq!(back as i64, had + rule.fee - sg.fee as i64 - 200_000, "{what}: the sender has the fee and no more");
            // Each amount a sompi off.
            for (n, k) in [("the part", 0usize), ("the rest", 2), ("the bid", 3), ("the note", 4), ("the user", last)] {
                let mut m = b.clone();
                m.tx.outputs[k].value -= 1;
                assert!(is_refused(&m, &keys), "{what}: {n} a sompi short");
            }
            for (n, d) in [("the user's price a sompi less (the price rounded down)", -1i64), ("the price a sompi more", 1)] {
                if let Ok(m) = forced(w, cs, &MetPart { ask: met.ask + d, ..met.clone() }, &sender) {
                    assert!(is_refused(&m, &keys), "{what}: {n}");
                }
            }
            if let Ok(m) = forced(w, cs, &MetPart { fee: met.fee + 1, ..met.clone() }, &sender) {
                assert!(is_refused(&m, &keys), "{what}: a fee a sompi more");
            }
            for d in [-1i64, 1] {
                if let Ok(m) = forced(w, cs, &MetPart { part: Position { a_margin: met.part.a_margin + d, ..met.part.clone() }, ..met.clone() }, &sender) {
                    assert!(is_refused(&m, &keys), "{what}: the part's coins {d}");
                }
            }
            // The same units by the other two scripts, built and accepted by the engine: a bid's part (the user signs and is paid
            // what the bid pays) and an offer's part (a taker signs and the user is paid the part's price).
            let user_coin = vec![KeyUtxo { daa: cs.at, ..fund(xk(&w.w), 91) }];
            if let Ok((bp, ..)) = bid_hit_part(&w.lib, &cs.pos, &cs.bid, &w.script("KpfBidHitPart"), cs.bid.s.left, w.payer(&w.w, &user_coin)) {
                if let Some(true) = engine_says(&bp, &only(&w.w)) {
                    let sp = run(&bp, &only(&w.w)).ok().unwrap();
                    let paid = sp.tx.outputs.last().unwrap().value as i64;
                    assert_eq!(paid, met.pay, "{what}: KpfBidHitPart.hit pays the user what the bid pays");
                    assert!(met.ask + met.fee <= paid, "{what}: the bidder pays no more in a meeting than in a fill");
                    t.vs_bid += 1;
                }
            }
            let taker_coin = vec![KeyUtxo { daa: cs.at, ..fund(xk(&w.f), 92) }];
            if let Ok((bo, ..)) = offer_take_part(&w.lib, &cs.pos, &cs.note, &w.script("KpfOfferTakePart"), cs.bid.s.left, cs.bid.s.key, w.payer(&w.f, &taker_coin)) {
                if let Some(true) = engine_says(&bo, &only(&w.f)) {
                    let so = run(&bo, &only(&w.f)).ok().unwrap();
                    assert_eq!(so.tx.outputs.last().unwrap().value as i64, met.ask, "{what}: KpfOfferTakePart.take pays the user what a part meeting does");
                    // (and writes the same three objects and the same note.)
                    assert_eq!((so.tx.outputs[0].script_public_key.clone(), so.tx.outputs[2].script_public_key.clone(), so.tx.outputs[3].script_public_key.clone()), (sg.tx.outputs[0].script_public_key.clone(), sg.tx.outputs[2].script_public_key.clone(), sg.tx.outputs[4].script_public_key.clone()), "{what}: the same part, rest and IOU");
                    t.vs_offer += 1;
                }
            }
            t.accepted += 1;
            t.with_fee += (rule.fee > 0) as u32;
            t.capped += (rule.fee > 0 && rule.fee == rule.pay - rule.p1) as u32;
            let keeper = (a.t.keeper_fee_min as i128).max(0).min(NOTE_MIN as i128) as i64;
            t.whole_fee += (rule.fee > 0 && rule.fee == keeper) as u32;
            t.at_note_min += (rule.fee == NOTE_MIN) as u32;
            t.washes += (cs.bid.s.key == a.a_key) as u32;
            true
        }
        (Err(why), Err(_)) => {
            t.refused_by_rule += 1;
            *t.reasons.entry(why).or_default() += 1;
            if !what.starts_with("scale") {
                println!("refused by the rule: {what}: {why}");
            }
            // The engine, given the outcome the rule would make where the line that refuses did not.
            match forced(w, cs, &hand(cs), &sender) {
                Ok(b) => match engine_says(&b, &keys) {
                    Some(false) => t.engine_refused += 1,
                    Some(true) => panic!("{what}: the script ACCEPTS what the rule refuses ({why})"),
                    None => {
                        t.inconclusive += 1;
                        if t.notes.len() < 6 {
                            t.notes.push(format!("{what} ({why}): {:?}", run(&b, &keys).err()));
                        }
                    }
                },
                Err(e) => {
                    t.inconclusive += 1;
                    if t.notes.len() < 6 {
                        t.notes.push(format!("{what} ({why}): the builder: {e}"));
                    }
                }
            }
            false
        }
        _ => unreachable!(),
    }
}

/// The ask whose part's price (rounded up) is `p1`, the least such.
fn ask_for(p1: i64, units: i64, size: i64) -> i64 {
    (((p1 as i128 - 1) * size as i128) / units as i128 + 1) as i64
}

fn random_spec(x: &mut Xs, w: &World) -> Spec {
    let n = 2 + x.below(13);
    let left = match x.below(16) {
        0 => n,
        1 => n + 1,
        _ => 1 + x.below(n - 1),
    };
    let entry = [P10, P10, P10 / 10, P10 / 10, P10 / 100, 3_333_333_333, 123_456_789][x.below(7) as usize];
    let way = if x.below(3) == 0 { SHORT } else { LONG };
    // The coins: a tenth of the entry a unit to a half, as a margin must be; at least what lets a part hold a note's
    // least; and a few sompi that make the shares inexact.
    let coins = (n * entry / 10 + x.below(n * entry / 3 + 1)).max(2 * NOTE_MIN + x.below(5 * KAS1)) + [0, 0, 1, 7, 12_345][x.below(5) as usize];
    // The bid's price: either side of the entry.
    let price = (entry + x.below(entry / 4 + 1) - x.below(entry / 4 + 1)).max(1);
    let user = xk(&w.w);
    let bidder = if x.below(5) == 0 { user } else { xk(&w.f) };
    let keeper = [0, -1, 1, 7, NOTE_MIN - 1, NOTE_MIN, 3 * NOTE_MIN, 10_000_000, 10_000_000, i64::MAX][x.below(10) as usize];
    // What the whole position is worth at the bid's price; the ask is a share of it, and sometimes beyond it.
    let worth = coins + n * if way == LONG { price - entry } else { entry - price };
    let ask = (worth.max(NOTE_MIN) as i128 * [300, 600, 900, 950, 990, 1_000, 1_100][x.below(7) as usize] / 1_000) as i64 + [0, 0, 1, 3][x.below(4) as usize];
    let ask = ask.max(NOTE_MIN);
    let cmax = coins / n + [-1, 0, 1, 5, 1_000_000, 1_000_000, 1_000_000][x.below(7) as usize];
    Spec { keeper, coins, units: n, entry, user, bidder, price, ask, bid_value: worth.max(0) + NOTE_MIN + [0, 0, 1, 7, x.below(30 * KAS1), x.below(30 * KAS1), x.below(30 * KAS1)][x.below(7) as usize] + x.below(2) * 2 * NOTE_MIN, left_units: left, cmax: cmax.max(0), floor: [0, 0, 0, 1, 1_000_000][x.below(5) as usize], fmax: 0, upto: 0, leg_fee: 0, way, landed: 6_110, note_value: [NOTE_MIN, 3 * KAS1, 3 * KAS1, 3 * KAS1][x.below(4) as usize] }
}

/// P3. The rounding: `c1` floors, `p1` rounds up. On random cases of four scales, and on every edge, one by one:
/// `Position::met_part`, the builder and the script give the same amounts to the sompi; a case the model refuses is
/// refused by the script too (with each line that can refuse it seen at least once); the user is paid what
/// `KpfOfferTakePart.take` would pay it, the bidder pays no more than `KpfBidHitPart.hit` would.
#[test]
fn p_3_random_cases_are_the_models_to_the_sompi_in_four_scales() {
    let mut t = Tally::default();
    for (wi, scale) in [0i64, 1, 3, 1_000_000].into_iter().enumerate() {
        let w = world_scaled(scale);
        let mut x = Xs(0x25_5eed_0003 + wi as u64);
        let mut tried = 0;
        while tried < 130 {
            let sp = random_spec(&mut x, &w);
            let Some(cs) = make(&w, &sp) else { continue };
            tried += 1;
            judge(&w, &cs, &mut t, &format!("scale {scale} case {tried}"));
        }
    }
    println!("{t:#?}");
    assert!(t.accepted >= 120 && t.refused_by_rule >= 120, "{t:?}");
    assert!(t.engine_refused >= 90, "the engine's own verdict on the refused cases: {t:?}");
    assert!(t.with_fee > 40 && t.capped > 5 && t.washes > 10, "{t:?}");
    // The fee is a whole meeting's: paid whole (the keeper's fee, a note's least at the most) in many cases, cut by what is
    // between the limits in some, and a note's least in some where the terms' fee is more than that.
    assert!(t.whole_fee > 60 && t.at_note_min > 10, "{t:?}");
    assert!(t.vs_bid >= 100 && t.vs_offer >= 100, "the same units by KpfBidHitPart.hit and by KpfOfferTakePart.take, built and accepted: {t:?}");
}

/// P3 (the edges, one by one). The same judge, at each edge and a sompi to each side of it.
#[test]
fn p_3_the_edges_one_by_one() {
    let w = world();
    let sc = w.markets[0].p.scale;
    let mut t = Tally::default();
    // The base is a small position: ten units at 0.1 KAS, so that a note's least is a tenth of what it holds. The ask
    // is a share of what the position is worth at the bid's price.
    let common = Spec { entry: P10 / 100, price: P10 / 100 * 12 / 10, bid_value: 6 * KAS1, cmax: 50 * KAS1, floor: 0, note_value: 3 * KAS1, ..spec(&w) };
    let worth = |n: i64, coins: i64| coins + n * (common.price - common.entry);
    let mk = |n: i64, l: i64, coins: i64| Spec { units: n, left_units: l, coins, ask: (worth(n, coins) as i128 * 955 / 1000) as i64, ..common.clone() };
    let mut verdicts: Vec<(String, bool)> = vec![];
    let mut run = |what: &str, sp: Spec, t: &mut Tally| {
        let cs = make(&w, &sp).unwrap_or_else(|| panic!("{what}: not made"));
        let v = judge(&w, &cs, t, what);
        verdicts.push((what.to_string(), v));
        v
    };
    // Units at the position's ends: one unit stays; one unit goes; half.
    for (what, n, l) in [("one unit stays (units = size - scale)", 10, 9), ("one unit goes (units = scale)", 10, 1), ("one of two", 2, 1), ("a half of ten", 10, 5)] {
        assert!(run(what, mk(n, l, 2 * KAS1), &mut t), "{what} is met");
    }
    // The bid takes all the position has, or more: no part's. (`KpfBidMatch`'s.)
    for (what, l) in [("a bid for as many units as the position has", 10), ("a bid for a unit more", 11)] {
        assert!(!run(what, mk(10, l, 2 * KAS1), &mut t), "{what} is no part's");
    }
    // c1 exactly a note's least: the least coins with floor(coins x units / size) = NOTE_MIN, and a sompi less. (Ten
    // units, three of them: coins of 0.667 KAS.)
    let (n, l) = (10i64, 3i64);
    let (size, units) = (n * sc, l * sc);
    let coins_c1 = ((NOTE_MIN as i128 * size as i128 + units as i128 - 1) / units as i128) as i64;
    assert_eq!((coins_c1 as i128 * units as i128) / size as i128, NOTE_MIN as i128);
    assert!(run("c1 exactly a note's least", mk(n, l, coins_c1), &mut t));
    assert!(!run("c1 a sompi under a note's least", mk(n, l, coins_c1 - 1), &mut t));
    // The rest's coins exactly a note's least: the least coins with coins - c1 >= NOTE_MIN (nine units of ten go, so
    // that the part's coins are the larger).
    let (size9, units9) = (10 * sc, 9 * sc);
    let rest_of = |c: i64| c - ((c as i128 * units9 as i128) / size9 as i128) as i64;
    let mut coins_rest = NOTE_MIN * 10 / 1 - 50;
    while rest_of(coins_rest) < NOTE_MIN {
        coins_rest += 1;
    }
    assert_eq!((rest_of(coins_rest) >= NOTE_MIN, rest_of(coins_rest - 1) >= NOTE_MIN), (true, false));
    assert!(run("the rest's coins exactly a note's least", mk(10, 9, coins_rest), &mut t));
    assert!(!run("the rest's coins a sompi under a note's least", mk(10, 9, coins_rest - 1), &mut t));
    // p1 exactly a note's least: the least ask whose part's price is NOTE_MIN; and the ask before it.
    let ask_p1 = ask_for(NOTE_MIN, units, size);
    assert!(run("p1 exactly a note's least", Spec { ask: ask_p1, ..mk(n, l, 2 * KAS1) }, &mut t));
    assert!(!run("p1 a sompi under a note's least", Spec { ask: ask_p1 - 1, ..mk(n, l, 2 * KAS1) }, &mut t));
    // ask - p1 exactly a note's least: the least ask with ask - ceil(ask x units / size) >= NOTE_MIN (nine of ten).
    let rp = |a: i64| a - ((a as i128 * units9 as i128 + size9 as i128 - 1) / size9 as i128) as i64;
    let mut ask_rp = NOTE_MIN * 10 - 50;
    while rp(ask_rp) < NOTE_MIN {
        ask_rp += 1;
    }
    assert_eq!((rp(ask_rp) >= NOTE_MIN, rp(ask_rp - 1) >= NOTE_MIN), (true, false));
    assert!(run("ask - p1 exactly a note's least", Spec { ask: ask_rp, ..mk(10, 9, 2 * KAS1) }, &mut t));
    assert!(!run("ask - p1 a sompi under a note's least", Spec { ask: ask_rp - 1, ..mk(10, 9, 2 * KAS1) }, &mut t));
    // pay = p1: the largest ask whose p1 is at most what the bid pays. And a sompi more.
    let probe = make(&w, &mk(n, l, 2 * KAS1)).unwrap();
    let pay = hand(&probe).pay;
    let p1_of = |a: i64| ((a as i128 * units as i128 + size as i128 - 1) / size as i128) as i64;
    let mut ask_pay = ask_for(pay, units, size);
    while p1_of(ask_pay + 1) <= pay {
        ask_pay += 1;
    }
    assert_eq!((p1_of(ask_pay) <= pay, p1_of(ask_pay + 1) <= pay), (true, false));
    assert!(run("pay = p1 (no fee)", Spec { ask: ask_pay, ..mk(n, l, 2 * KAS1) }, &mut t));
    assert_eq!(model(&make(&w, &Spec { ask: ask_pay, ..mk(n, l, 2 * KAS1) }).unwrap()).unwrap().fee, 0, "pay = p1 leaves no fee");
    assert!(!run("p1 a sompi over pay", Spec { ask: ask_pay + 1, ..mk(n, l, 2 * KAS1) }, &mut t));
    // pay - p1 = the fee less one, the fee, the fee more: the fee is a whole meeting's (the terms' least fee of a keeper,
    // whatever the units), bound by what is between the limits. (The part of ten units that three are is 0.3: the least p1
    // of an ask steps by a third of a sompi, so each `pay - p1` is reached to the sompi.)
    let fee_whole = w.terms().keeper_fee_min.max(0).min(NOTE_MIN);
    assert!(fee_whole > 2, "the keeper's fee: {fee_whole}");
    for (what, d, fee) in [("pay - p1 = the keeper's fee less one", fee_whole - 1, fee_whole - 1), ("pay - p1 = the keeper's fee", fee_whole, fee_whole), ("pay - p1 = the keeper's fee and a sompi", fee_whole + 1, fee_whole)] {
        let a = ask_for(pay - d, units, size);
        let sp = Spec { ask: a, ..mk(n, l, 2 * KAS1) };
        let got = model(&make(&w, &sp).unwrap()).unwrap();
        assert_eq!(got.pay - got.p1, d, "{what}: pay - p1");
        assert_eq!(got.fee, fee, "{what}: the fee is the least of the keeper's fee and what is between");
        assert!(run(what, sp, &mut t));
        println!("{what}: pay {} p1 {} fee {}", got.pay, got.p1, got.fee);
    }
    // The bid holds exactly pay and a note's least, and a sompi less.
    assert!(run("the bid holds pay and a note's least", Spec { bid_value: pay + NOTE_MIN, ..mk(n, l, 2 * KAS1) }, &mut t));
    assert!(!run("the bid holds a sompi less than pay and a note's least", Spec { bid_value: pay + NOTE_MIN - 1, ..mk(n, l, 2 * KAS1) }, &mut t));
    // pay exactly a note's least: with c1 a note's least and the price the entry, pay = c1; a sompi of a unit
    // below the entry (a long loses a sompi a unit), pay is under it.
    let cp = mk(n, l, coins_c1);
    let at = make(&w, &Spec { price: common.entry, ask: ask_p1, ..cp.clone() }).unwrap();
    println!("pay = a note's least: model {:?}", model(&at));
    assert_eq!(model(&at).map(|r| r.pay), Ok(NOTE_MIN), "pay is exactly a note's least");
    assert!(run("pay exactly a note's least", Spec { price: common.entry, ask: ask_p1, ..cp.clone() }, &mut t));
    assert!(!run("pay a sompi under a note's least", Spec { price: common.entry - 1, ask: ask_p1, ..cp.clone() }, &mut t));
    // A short: met.
    assert!(run("a short met", Spec { way: SHORT, price: common.entry * 8 / 10, ..mk(n, l, 2 * KAS1) }, &mut t));
    println!("{t:#?}");
    for (what, v) in &verdicts {
        println!("{} {what}", if *v { "met    " } else { "refused" });
    }
    for r in [
        "the part's coins are under a note's least",
        "the rest's coins are under a note's least",
        "the part's price is under a note's least",
        "the rest's price is under a note's least",
        "the two do not cross: p1 is over pay",
        "pay is over what the bid holds less a note's least",
        "pay is under a note's least",
        "the units are not whole units, above nothing and fewer than the position's",
    ] {
        assert!(t.reasons.contains_key(r), "no case was refused by: {r}");
    }
    // (The two cases of a bid that takes the whole position or more are no part's: no outcome of them can be built.)
    assert!(t.inconclusive <= 2, "{t:?}");
}

// ----------------------------------------------------------------------------------------------- 4: the chain of parts (M9)

/// The case after a part meeting: the rest is the position, the IOU the note, and a new bid (the bidder
/// `key`, `left` units) stands. The rest's output landed at `landed`.
fn next_stage(cs: &Cs, met: &MetPart, key: [u8; 32], left_units: i64, landed: u64, n: u8) -> Cs {
    let c1 = met.part.a_margin as u64;
    let pos = OLive { s: met.rest.clone(), value: cs.pos.value - c1, id: cs.pos.id, op: op(200 + n), daa: landed };
    let note = OLive { s: met.note, value: cs.note.value, id: cs.note.id, op: op(210 + n), daa: landed };
    let bid = OLive { s: Bid { key, left: left_units * cs.leg.scale, ..cs.bid.s }, op: op(220 + n), ..cs.bid.clone() };
    Cs { at: met.rest.cooldown as u64, pos, note, bid, leg: cs.leg }
}

/// P4. After a part meeting the rest is offered again by its new note and its time is moved. It is met again by
/// another bid at once if a coin landed at or after its time (which the previous landing and a max delay sets); the
/// third waits a max delay. Each of the three is accepted by the engine, and each at the time before is refused.
#[test]
fn p_4_the_rest_is_met_again_after_its_time_and_not_before() {
    let w = world();
    let late = w.terms().late_daa;
    let base = Spec { left_units: 4, ..spec(&w) };
    let cs1 = make(&w, &base).unwrap();
    let keys = only(&w.c);
    // The first meeting: the position landed at 6,110 and its time is 6,200; the sender's coin landed at 6,200.
    let c1 = vec![KeyUtxo { daa: 6_200, ..fund(xk(&w.c), 90) }];
    let (b1, m1) = meeting(&w, &cs1, &c1);
    ok("the first part", &b1, &keys);
    assert_eq!(cs1.pos.s.cooldown, 6_200);
    assert_eq!(m1.rest.cooldown, 6_210, "the rest's time: the position's landing (6,110) and a max delay ({late})");
    assert_eq!(m1.part.cooldown, 6_210);
    // The second: the rest landed at 6,205 (the next block), the bidder B takes three of the six units left. A coin that
    // landed at 6,210 is enough; one that landed at 6,209 is not. (Where the rest's own output landed at or after its
    // time, no coin of the sender's is asked: the position shows its own time.)
    let cs2 = next_stage(&cs1, &m1, xk(&w.f), 3, 6_205, 1);
    let at = |daa: u64, n: u8| vec![KeyUtxo { daa, ..fund(xk(&w.c), n) }];
    let (b2, m2) = bid_match_part(&w.lib, &cs2.pos, &cs2.bid, &cs2.note, &w.script("KpfBidMatchPart"), w.payer(&w.c, &at(6_210, 91))).unwrap();
    ok("the second part, a block after the first, by a coin of 6,210", &b2, &keys);
    assert!(bid_match_part(&w.lib, &cs2.pos, &cs2.bid, &cs2.note, &w.script("KpfBidMatchPart"), w.payer(&w.c, &at(6_209, 91))).is_err(), "the builder: a coin of 6,209 does not show the time");
    let mut t = b2.clone();
    t.entries[4].block_daa_score = 6_209;
    refused("the second part by a coin that landed a DAA before the time", &t, &keys);
    assert_eq!(m2.rest.cooldown, 6_205 + late, "the rest of the second: the landing of the position it spent and a max delay");
    // The third: the rest of the second landed at 6,206. It needs a coin of 6,305 and waits a max delay.
    let cs3 = next_stage(&cs2, &m2, xk(&w.w), 1, 6_206, 2);
    assert!(bid_match_part(&w.lib, &cs3.pos, &cs3.bid, &cs3.note, &w.script("KpfBidMatchPart"), w.payer(&w.c, &at(6_300, 92))).is_err());
    let (b3, m3) = bid_match_part(&w.lib, &cs3.pos, &cs3.bid, &cs3.note, &w.script("KpfBidMatchPart"), w.payer(&w.c, &at(6_305, 92))).unwrap();
    ok("the third part by a coin of 6,305", &b3, &keys);
    let mut t = b3.clone();
    t.entries[4].block_daa_score = 6_304;
    refused("the third part by a coin of 6,304", &t, &keys);
    // (The third's bidder is the user: no fee.)
    // (Each of the first two pays the keeper's fee whole, whatever its units are of the position as it stands: 4 of 10, 3 of 6.)
    assert_eq!((m1.fee, m2.fee, m3.fee), (w.terms().keeper_fee_min, w.terms().keeper_fee_min, 0));
    println!("parts of 4, 3 and 1 of ten units: fees {} {} {}, user paid {} {} {}, rests' prices {} {} {}", m1.fee, m2.fee, m3.fee, m1.ask, m2.ask, m3.ask, m1.note.price, m2.note.price, m3.note.price);
    // The first bid and the second at once in one transaction (two meetings of the same position): refused by the counts.
    // The old note of the position (the first meeting's) cannot be met again: it is of the position's old state.
    let stale = Cs { note: cs1.note.clone(), ..cs2.clone() };
    assert!(bid_match_part(&w.lib, &stale.pos, &stale.bid, &stale.note, &w.script("KpfBidMatchPart"), w.payer(&w.c, &at(6_210, 93))).is_err(), "the old note is of the old position");
    let m_bad = hand(&Cs { note: OLive { s: Offer { position: stale.pos.s.hash(), ..stale.note.s }, ..stale.note.clone() }, ..stale.clone() });
    let t = forced(&w, &stale, &m_bad, &at(6_210, 93)).unwrap();
    refused("the first meeting's note beside the rest", &t, &keys);
}

/// What the meetings of a chain pay: a position of ten units is cut into nine parts of one unit by nine bids (parts, by
/// `KpfBidMatchPart`), and the last unit is met whole (by `KpfBidMatch`). `ask` is the user's whole price. A bid pays 6 KAS a unit
/// (4 of coins and 2 of gain), so the user's price of a unit is `ask / 10` and what is between is `6 KAS - ask / 10`.
/// Returns, of each meeting in order, its fee and what was between the user's price and the bid's pay, after the engine
/// accepted it (and, of a part, found the bid less by the user's price and the fee, and by nothing else).
fn chain_of_ten(w: &World, ask: i64) -> Vec<(i64, i64)> {
    let base = Spec { left_units: 1, coins: 40 * KAS1, ask, bid_value: 40 * KAS1, cmax: 10 * KAS1, ..spec(w) };
    let mut cs = make(w, &base).unwrap();
    let mut out = vec![];
    let mut landed = 6_110u64;
    for k in 0..9u8 {
        let coin_daa = cs.pos.s.cooldown.max(0) as u64 + 5;
        let sender = vec![KeyUtxo { daa: coin_daa, ..fund(xk(&w.c), 60 + k) }];
        let (b, met) = bid_match_part(&w.lib, &cs.pos, &cs.bid, &cs.note, &w.script("KpfBidMatchPart"), w.payer(&w.c, &sender)).unwrap_or_else(|e| panic!("part {k}: {e}"));
        let sg = ok(&format!("part {k}"), &b, &only(&w.c));
        assert_eq!(sg.tx.outputs[3].value as i64, cs.bid.value as i64 - met.ask - met.fee, "part {k}: the bid is less by the user's price and the fee, and by nothing else");
        out.push((met.fee, met.pay - met.ask));
        landed += 1;
        cs = next_stage(&cs, &met, xk(&w.f), 1, landed, k);
        cs.bid.value = 40 * KAS1 as u64;
    }
    // The last: a unit left, met whole by KpfBidMatch.
    assert_eq!(cs.pos.s.legs[0].size, cs.leg.scale);
    let sender = vec![KeyUtxo { daa: cs.at + 5, ..fund(xk(&w.c), 80) }];
    let (b, met) = bid_match(&w.lib, &cs.pos, &cs.bid, &cs.note, &w.script("KpfBidMatch"), false, w.payer(&w.c, &sender)).unwrap();
    ok("the last, whole", &b, &only(&w.c));
    out.push((met.fee, met.pay - met.ask));
    out
}

/// P4 (M9, the fees of a chain). Each meeting of one position, whole or part, pays its sender a keeper's fee at the most:
/// `min(keeper, NOTE_MIN, what is between the user's price and the bid's pay)`, out of its own bidder's price (a part's bid
/// is less by the user's price and the fee), whatever the units of the position are at that time. So a chain of k meetings
/// pays k of them at the most, and no more by the way it is cut. Where what is between is a KAS (ten times the keeper's fee)
/// every one of ten pays the keeper's fee whole; where it is 0.03 KAS every one pays what is between. (It showed before: a
/// fee was the part of the keeper's fee by the units of the position as it stood, 1/10, 1/9 ... 1/2, and the last whole
/// meeting paid all of it: the nine parts and the last summed to 2.93 keeper's fees, the harmonic number of ten, and there
/// was no bound on what the meetings of one position pay in all.)
#[test]
fn p_4_each_meeting_of_a_chain_pays_a_keepers_fee_at_the_most_so_k_meetings_pay_k_of_them_at_the_most() {
    let w = world();
    let keeper = w.terms().keeper_fee_min.max(0).min(NOTE_MIN);
    assert!(keeper > 0);
    // (a) What is between is over the keeper's fee (1 KAS against 0.1): every meeting pays the keeper's fee whole.
    let rows = chain_of_ten(&w, 50 * KAS1);
    let fees: Vec<i64> = rows.iter().map(|r| r.0).collect();
    println!("fees of a chain of ten, a KAS between each: {fees:?}; sum {}; the keeper's fee {keeper}", fees.iter().sum::<i64>());
    for (k, (fee, between)) in rows.iter().enumerate() {
        assert_eq!(*between, KAS1, "meeting {k}: what is between");
        assert_eq!(*fee, keeper.min(*between), "meeting {k}: min(keeper, NOTE_MIN, what is between)");
        assert_eq!(*fee, keeper, "meeting {k}: the keeper's fee whole, though the position has {} of its ten units", 10 - k);
    }
    assert_eq!(fees, vec![keeper; 10]);
    let sum: i64 = fees.iter().sum();
    assert_eq!(sum, 10 * keeper, "ten meetings pay ten keeper's fees: as many as they are, and no more");
    // (b) What is between is under the keeper's fee (0.03 KAS against 0.1): every meeting pays what is between, out of its own
    // bidder's price, and the sum is ten times it.
    let rows = chain_of_ten(&w, 5_970 * KAS1 / 100);
    let fees: Vec<i64> = rows.iter().map(|r| r.0).collect();
    println!("fees of a chain of ten, 0.03 KAS between each: {fees:?}; sum {}", fees.iter().sum::<i64>());
    for (k, (fee, between)) in rows.iter().enumerate() {
        assert_eq!(*between, 3_000_000, "meeting {k}: what is between");
        assert_eq!(*fee, keeper.min(*between), "meeting {k}: min(keeper, NOTE_MIN, what is between)");
        assert_eq!(*fee, *between, "meeting {k}: all of what is between, which is under the keeper's fee");
    }
    let sum: i64 = fees.iter().sum();
    assert_eq!(sum, 10 * 3_000_000);
    assert!(sum < 10 * keeper);
}

/// P4 (M9, the harm that is gone). A sender with a bid of its own takes eight of ten units first, so that another bidder's
/// one unit meets a bilateral position. The other bidder pays the keeper's fee and no more, as it does where the position was
/// not cut: the same pay, the same price of the user's, the same fee. (It showed before: a fee was the part of the
/// keeper's fee by the units of the position as it stood, and the victim's one unit of two paid 0.05 KAS where one of ten
/// paid 0.01: five times, by what the sender cut first.) The sender has the fee of each of its two meetings, the first
/// out of its own bid.
#[test]
fn p_4_a_sender_cannot_make_another_bidders_fee_larger_by_cutting_the_position_first() {
    let w = world();
    let keeper = w.terms().keeper_fee_min.max(0).min(NOTE_MIN);
    let keys = only(&w.c);
    // The victim's bid takes one unit of ten: it pays the keeper's fee.
    let victim = Spec { left_units: 1, ..spec(&w) };
    let cs = make(&w, &victim).unwrap();
    let direct = meeting(&w, &cs, &coin(&cs, &w.c, 90)).1;
    assert_eq!(direct.fee, keeper);
    // The sender's own bid (key c) takes eight units: it pays itself the keeper's fee, out of its own bid.
    let own = Spec { left_units: 8, bidder: xk(&w.c), ..spec(&w) };
    let cs_own = make(&w, &own).unwrap();
    let sender = coin(&cs_own, &w.c, 91);
    let (b1, m1) = meeting(&w, &cs_own, &sender);
    let sg1 = ok("the sender's own bid meets eight units", &b1, &keys);
    let back1: u64 = sg1.tx.outputs.iter().filter(|o| o.script_public_key == p2pk_spk(&xk(&w.c))).map(|o| o.value).sum();
    assert_eq!(m1.fee, keeper, "the sender's own bid pays the keeper's fee whole");
    // The victim's bid meets what is left: two units.
    let cs2 = next_stage(&cs_own, &m1, xk(&w.f), 1, 6_120, 1);
    assert_eq!(cs2.pos.s.legs[0].size, 2 * cs2.leg.scale, "the position the victim meets is of two units");
    let sender2 = vec![KeyUtxo { daa: cs2.at, ..fund(xk(&w.c), 92) }];
    let (b2, m2) = meeting(&w, &cs2, &sender2);
    let sg2 = ok("the victim's bid meets one of two units", &b2, &keys);
    let back2: u64 = sg2.tx.outputs.iter().filter(|o| o.script_public_key == p2pk_spk(&xk(&w.c))).map(|o| o.value).sum();
    assert_eq!(m2.fee, direct.fee, "the victim pays the same fee whether or not the position was cut before its bid");
    assert_eq!((m2.pay, m2.ask, m2.fee), (direct.pay, direct.ask, direct.fee), "and meets for the same pay and the same price of the user's");
    assert_eq!(m2.fee, keeper, "the keeper's fee whole, as a whole meeting's");
    // The sender's two transactions: what it pays and has.
    let net = (back1 as i64 - sender[0].amount as i64) + (back2 as i64 - sender2[0].amount as i64);
    println!("the victim's fee {} (direct {}); the sender's net of two meetings {} sompi (its own fee {} + {}, the network's {} + {}, the copy's 2 x 200000)", m2.fee, direct.fee, net, m1.fee, m2.fee, sg1.fee, sg2.fee);
    assert_eq!(net, m1.fee + m2.fee - (sg1.fee + sg2.fee) as i64 - 400_000);
    // The most a victim pays is the keeper's fee (as in a whole meeting), whatever the sender does.
    assert!(m2.fee <= keeper);
}

// ----------------------------------------------------------------------------------------------- 5: counts and the head

/// Another script's copy added to a transaction: its input and its output at the same index, its `who` and `f` said
/// as the transaction has its objects. The other script's own transaction (`other`) is one the engine accepts.
fn beside(b: &OBuilt, other: &OBuilt, label: &str, who: Vec<u8>, f_from_end: Option<usize>) -> (OBuilt, usize) {
    let ci = other.input_labels.iter().position(|l| l == label).unwrap_or_else(|| panic!("{label}: {:?}", other.input_labels));
    let mut t = b.clone();
    let at = t.tx.inputs.len();
    t.tx.inputs.push(other.tx.inputs[ci].clone());
    t.entries.push(other.entries[ci].clone());
    let mut plan = other.plans[ci].clone();
    if let OPlan::Contract { args, .. } = &mut plan {
        args[0] = bv(&who);
        if let Some(k) = f_from_end {
            let n = args.len();
            args[n - k] = iv(4);
        }
    }
    t.plans.push(plan);
    t.input_labels.push(format!("{label} (another script's copy)"));
    let mut co = other.tx.outputs[ci].clone();
    co.covenant = co.covenant.map(|c| CovenantBinding { authorizing_input: at as u16, covenant_id: c.covenant_id });
    // The copy's output stands at its input's index; what was there and after moves by one (the change, the user's
    // payment, which stays last).
    t.tx.outputs.insert(at, co);
    t.output_labels.insert(at, "another copy".into());
    t.change = t.change.map(|c| if c >= at { c + 1 } else { c });
    (t, at)
}

/// P5. `who` and the counts: one input named twice; the objects in the wrong places; a bid or a note or the position under
/// another id; a fifth output under the id and one fewer; a fourth input under the id (another note, another bid).
#[test]
fn p_5_the_places_the_ids_and_the_counts() {
    let w = world();
    let cs = make(&w, &spec(&w)).unwrap();
    let sender = coin(&cs, &w.c, 90);
    let keys = only(&w.c);
    let (b, _) = meeting(&w, &cs, &sender);
    ok("the base", &b, &keys);
    for (what, who) in [
        ("the bid named twice", who_of(0, 2, 2)),
        ("the note named twice", who_of(0, 3, 3)),
        ("the position named for the bid", who_of(0, 0, 3)),
        ("the position named for the note", who_of(0, 2, 0)),
        ("the position named for all three", who_of(0, 0, 0)),
        ("the position's place the bid's", who_of(2, 2, 3)),
        ("the places in a ring", who_of(2, 3, 0)),
        ("the bid and the note in each other's places", who_of(0, 3, 2)),
        ("the copy named as the bid", who_of(0, 1, 3)),
        ("the copy named as the note", who_of(0, 2, 1)),
        ("the copy named as the position", who_of(1, 2, 3)),
        ("the sender's coin named as the position", who_of(4, 2, 3)),
        ("the sender's coin named as the bid", who_of(0, 4, 3)),
        ("the sender's coin named as the note", who_of(0, 2, 4)),
        ("a place that is no input", who_of(0, 2, 9)),
        ("a place below nothing", who_of(0, 2, -1)),
        ("a place beyond the inputs by a wide margin", who_of(0, 2, 1 << 40)),
    ] {
        let t = with_arg(&b, 0, bv(&who));
        let ins = refused(what, &t, &keys);
        println!("refused: {what} (inputs that fail: {ins:?})");
    }
    // The objects at other inputs, named where they are: accepted (the places are read from `who`, not from the order).
    let mut t = b.clone();
    t.tx.inputs.swap(2, 3);
    t.entries.swap(2, 3);
    t.plans.swap(2, 3);
    t.input_labels.swap(2, 3);
    let go = |t: &mut OBuilt, input: usize, k: i64| match &mut t.plans[input] {
        OPlan::Contract { args, .. } => *args = vec![iv(1), iv(k)],
        _ => panic!("a slot"),
    };
    go(&mut t, 2, 2);
    go(&mut t, 3, 1);
    let t_named = with_arg(&t, 0, bv(&who_of(0, 3, 2)));
    ok("the bid and the note at the other inputs, named there", &t_named, &keys);
    refused("the same, named as before", &with_arg(&t, 0, bv(&who_of(0, 2, 3))), &keys);
    // Ids.
    let other = Some(Hash::from_bytes([0x74; 32]));
    for (what, cs2) in [
        ("a bid under another id", Cs { bid: OLive { id: other, ..cs.bid.clone() }, ..cs.clone() }),
        ("a note under another id", Cs { note: OLive { id: other, ..cs.note.clone() }, ..cs.clone() }),
        ("a position under another id", Cs { pos: OLive { id: other, ..cs.pos.clone() }, ..cs.clone() }),
        ("a bid under no id", Cs { bid: OLive { id: None, ..cs.bid.clone() }, ..cs.clone() }),
        ("a note under no id", Cs { note: OLive { id: None, ..cs.note.clone() }, ..cs.clone() }),
    ] {
        match bid_match_part(&w.lib, &cs2.pos, &cs2.bid, &cs2.note, &w.script("KpfBidMatchPart"), w.payer(&w.c, &sender)) {
            Err(e) => println!("(the builder: {what}: {e})"),
            Ok((t, _)) => {
                let ins = refused(what, &t, &keys);
                println!("refused: {what} (inputs that fail: {ins:?})");
            }
        }
    }
    // A fifth output under the id, and one fewer.
    let mut t = b.clone();
    let mut extra = t.tx.outputs[4].clone();
    extra.value = 5 * KAS1 as u64;
    t.tx.outputs.insert(5, extra);
    t.output_labels.insert(5, "a fifth".into());
    t.change = t.change.map(|c| c + 1);
    refused("a fifth output under the id (the note's state again)", &t, &keys);
    let mut t = b.clone();
    let mut extra = t.tx.outputs[3].clone();
    extra.value = 5 * KAS1 as u64;
    t.tx.outputs.insert(5, extra);
    t.output_labels.insert(5, "a fifth".into());
    t.change = t.change.map(|c| c + 1);
    refused("a fifth output under the id (the bid's state again)", &t, &keys);
    let mut t = b.clone();
    t.tx.outputs.remove(4);
    t.output_labels.remove(4);
    t.change = t.change.map(|c| c - 1);
    refused("no IOU: three outputs under the id", &t, &keys);
    // A fourth input under the id: another note of the same state, or another bid of the same state, spent beside and
    // named by nobody.
    for (what, redeem_of, value) in [("another note of the same state", cs.note.s.hash(), cs.note.value), ("another bid of the same state", cs.bid.s.hash(), cs.bid.value)] {
        let mut t = b.clone();
        let redeem = kpf_protocol::thin_artifacts::kit().object(&w.lib, &redeem_of);
        let spk = kaspa_txscript::pay_to_script_hash_script(&redeem);
        t.tx.inputs.push(kaspa_consensus_core::tx::TransactionInput::new_with_compute_budget(op(84), vec![], 0, 0));
        t.entries.push(kaspa_consensus_core::tx::UtxoEntry::new(value, spk, 6_110, false, cs.pos.id));
        t.plans.push(OPlan::Contract { which: kpf_protocol::oracle_build::OWhich::T("KpfObject"), redeem, entry: "go", args: vec![iv(1), iv(2)] });
        t.input_labels.push(what.into());
        let ins = refused(&format!("a fourth object under the id: {what}"), &t, &keys);
        println!("refused: a fourth object under the id, {what} (inputs that fail: {ins:?})");
    }
}

/// P5 (the same objects with another script beside). Each of `KpfBidHitPart.hit`, `KpfOfferTakePart.take`, `KpfOfferTake.take`,
/// `KpfBidMatch.match`, and the two `off`s is added to the part meeting, naming the same objects; its own transaction is
/// accepted by the engine. Each of the pairs is refused, by the other script's copy and not by this one's.
#[test]
fn p_5_no_other_script_runs_beside_a_part_meeting_of_the_same_objects() {
    let w = world();
    let cs = make(&w, &spec(&w)).unwrap();
    let sender = coin(&cs, &w.c, 90);
    let mut keys = only(&w.c);
    keys.add_keypair(w.w);
    keys.add_keypair(w.f);
    let (b, met) = meeting(&w, &cs, &sender);
    ok("the base", &b, &keys);
    // (A bid's part of six units: the user pays itself `pay`, so that its payment is what the part meeting pays at least.)
    let user_coin = vec![KeyUtxo { daa: cs.at, ..fund(xk(&w.w), 91) }];
    let bidder_coin = vec![KeyUtxo { daa: cs.at, ..fund(xk(&w.f), 92) }];
    let (bp, ..) = bid_hit_part(&w.lib, &cs.pos, &cs.bid, &w.script("KpfBidHitPart"), cs.bid.s.left, w.payer(&w.w, &user_coin)).unwrap();
    ok("the bid's part alone", &bp, &keys);
    let (op_, ..) = offer_take_part(&w.lib, &cs.pos, &cs.note, &w.script("KpfOfferTakePart"), cs.bid.s.left, xk(&w.f), w.payer(&w.f, &bidder_coin)).unwrap();
    ok("the offer's part alone", &op_, &keys);
    let (ot, _) = offer_take(&w.lib, &cs.pos, &cs.note, &w.script("KpfOfferTake"), xk(&w.f), w.payer(&w.f, &bidder_coin)).unwrap();
    ok("the offer's taking alone", &ot, &keys);
    let bo = bid_cancel(&w.lib, &cs.bid, &w.script("KpfBidCancel"), w.payer(&w.f, &bidder_coin)).unwrap();
    ok("the bid's off alone", &bo, &keys);
    let oo = offer_cancel(&w.lib, &cs.note, &w.script("KpfOfferCancel"), w.payer(&w.w, &user_coin)).unwrap();
    ok("the offer's off alone", &oo, &keys);
    // A whole meeting of the same objects, given an outcome by hand (the rule has none for a bid of fewer units).
    let whole = kpf_protocol::backed::Met { next: cs.pos.s.passed(cs.bid.s.key, cs.pos.daa as i64).unwrap(), after: Bid { left: 0, ..cs.bid.s }, pay: 24 * KAS1, ask: 35 * KAS1, fee: 0, own: false };
    let bm = bid_match_as(&w.lib, &cs.pos, &cs.bid, &cs.note, &whole, &w.script("KpfBidMatch"), w.payer(&w.c, &coin(&cs, &w.c, 93))).unwrap();
    let rows: Vec<(&str, &OBuilt, &str, Vec<u8>, Option<usize>)> = vec![
        ("KpfBidHitPart.hit", &bp, "KpfBidHitPart", who_of(0, 2, 2), Some(2)),
        ("KpfOfferTakePart.take", &op_, "KpfOfferTakePart", who_of(0, 3, 3), Some(2)),
        ("KpfOfferTake.take", &ot, "KpfOfferTake", who_of(0, 3, 3), Some(2)),
        ("KpfBidMatch.match", &bm, "KpfBidMatch", who_of(0, 2, 3), Some(1)),
        ("KpfBidCancel.cancel", &bo, "KpfBidCancel", who_of(2, 2, 2), None),
        ("KpfOfferCancel.cancel", &oo, "KpfOfferCancel", who_of(3, 3, 3), None),
    ];
    for (what, other, label, who, f) in rows {
        let (t, at) = beside(&b, other, label, who, f);
        let ins = refused(&format!("{what} beside a part meeting"), &t, &keys);
        println!("refused: {what} beside a part meeting (inputs that fail: {ins:?}; the other copy is input {at})");
        assert!(ins.contains(&at), "{what}: the other copy is the one that fails: {ins:?}");
        assert!(!ins.contains(&1), "{what}: the part meeting's own copy is not what fails: {ins:?}");
    }
    let _ = met;
}

/// P5 (static). The counts of the registry's id that every entry of the library asks: a part meeting asks three inputs
/// and four outputs, and no other entry asks that pair. Printed: every pair.
#[test]
fn p_5_no_other_entry_asks_three_inputs_and_four_outputs_of_the_id() {
    let mut pairs: Vec<(String, String, String)> = vec![];
    for name in kpf_protocol::thin_artifacts::SCRIPTS {
        let src = sil(name);
        let mut entry = String::from("(head)");
        let (mut ins, mut outs): (Vec<String>, Vec<String>) = (vec![], vec![]);
        let flush = |entry: &str, ins: &mut Vec<String>, outs: &mut Vec<String>, pairs: &mut Vec<(String, String, String)>| {
            if !ins.is_empty() || !outs.is_empty() {
                pairs.push((format!("{name}.{entry}"), ins.join("|"), outs.join("|")));
            }
            ins.clear();
            outs.clear();
        };
        for line in src.lines() {
            let l = line.trim();
            if l.starts_with("entry ") {
                flush(&entry, &mut ins, &mut outs, &mut pairs);
                entry = l.trim_start_matches("entry ").split('(').next().unwrap().to_string();
            }
            for (key, v) in [("OpCovInputCount(", &mut ins), ("OpCovOutputCount(", &mut outs)] {
                if let Some(at) = l.find(key) {
                    let rest = &l[at + key.len()..];
                    let var: String = rest.chars().take_while(|c| *c != ')').collect();
                    if var != "lib" {
                        v.push(rest.split("==").nth(1).unwrap_or("?").trim().trim_end_matches(';').trim_end_matches(')').trim().to_string());
                    }
                }
            }
        }
        flush(&entry, &mut ins, &mut outs, &mut pairs);
    }
    for (e, i, o) in &pairs {
        println!("{e}: inputs {i} outputs {o}");
    }
    let threes_fours: Vec<&String> = pairs.iter().filter(|(_, i, o)| i.contains('3') && o.contains('4')).map(|p| &p.0).collect();
    assert_eq!(threes_fours, vec!["KpfBidMatchPart.match"], "only a part meeting asks three inputs and four outputs");
    // Entries that ask three inputs (a join, a meeting, a part meeting): their outputs are 1 or 2 or 4, so none can be beside
    // another's three.
    for (e, i, o) in &pairs {
        if i.contains('3') {
            println!("three inputs: {e}: outputs {o}");
        }
    }
    // An entry that names objects of the registry by `who` and counts nothing of the id could run beside: list them.
    for name in kpf_protocol::thin_artifacts::SCRIPTS {
        let src = sil(name);
        if !src.contains("who") || src.contains("OpCovInputCount(id)") {
            continue;
        }
        println!("names objects and counts no id: {name}");
    }
}

/// P5 (the position's size). A bid that takes as many units as the position has, or more, is a whole meeting's
/// (`KpfBidMatch`, which accepts it) and no part's: the part script refuses it. (No outcome of it can be built by the
/// rule: the position's output is given more than its coins, so that the rest's output exists.)
#[test]
fn p_5_a_bid_for_the_whole_position_or_more_is_no_parts() {
    let w = world();
    let keys = only(&w.c);
    for (what, left) in [("as many units as the position has", 10), ("a unit more", 11), ("ten times", 100)] {
        let mut cs = make(&w, &Spec { left_units: left, ..spec(&w) }).unwrap();
        cs.pos.value += 2 * KAS1 as u64;
        let sender = coin(&cs, &w.c, 90);
        // Whole: met by KpfBidMatch.
        let (bm, mm) = bid_match(&w.lib, &cs.pos, &cs.bid, &cs.note, &w.script("KpfBidMatch"), false, w.payer(&w.c, &sender)).unwrap();
        ok(&format!("a bid for {what}, met whole"), &bm, &keys);
        assert!(cs.pos.s.met_part(&cs.bid.s, cs.bid.value as i64, &cs.note.s, cs.pos.daa as i64).is_err(), "{what}: met_part refuses it");
        // As a part by hand.
        let m = hand(&cs);
        if let Ok(t) = forced(&w, &cs, &m, &sender) {
            let ins = refused(&format!("a bid for {what}, as a part"), &t, &keys);
            println!("refused: a bid for {what}, as a part (inputs that fail: {ins:?}); met whole: ask {} fee {}", mm.ask, mm.fee);
        } else {
            println!("(the builder will not write a part of {what})");
        }
    }
    // And the other way: a bid of fewer units than the position has is no whole meeting's.
    let cs = make(&w, &spec(&w)).unwrap();
    assert!(cs.pos.s.met(&cs.bid.s, cs.bid.value as i64, &cs.note.s, cs.pos.daa as i64, false).is_err());
    let whole = kpf_protocol::backed::Met { next: cs.pos.s.passed(cs.bid.s.key, cs.pos.daa as i64).unwrap(), after: Bid { left: 0, ..cs.bid.s }, pay: 24 * KAS1, ask: 35 * KAS1, fee: 0, own: false };
    let t = bid_match_as(&w.lib, &cs.pos, &cs.bid, &cs.note, &whole, &w.script("KpfBidMatch"), w.payer(&w.c, &coin(&cs, &w.c, 91))).unwrap();
    refused("a bid for six of ten units, met whole by KpfBidMatch", &t, &keys);
}

// ----------------------------------------------------------------------------------------------- 6: time

/// P6. `f` names an input: one that landed before the position's time (refused), the bid or the note, the copy, an input
/// that is not there; the time written into the part and the rest (both the later of the position's time and its landing
/// and a max delay).
#[test]
fn p_6_the_input_that_shows_the_time_and_the_time_written() {
    let w = world();
    let cs = make(&w, &spec(&w)).unwrap();
    let late = w.terms().late_daa;
    let keys = only(&w.c);
    let sender = coin(&cs, &w.c, 90);
    let (b, met) = meeting(&w, &cs, &sender);
    let expiry = cs.pos.s.cooldown;
    assert_eq!((met.part.cooldown, met.rest.cooldown), (expiry.max(cs.pos.daa as i64 + late), expiry.max(cs.pos.daa as i64 + late)));
    // The same times as a bid's part writes.
    let (_, fp, fr, _, _) = bid_hit_part(&w.lib, &cs.pos, &cs.bid, &w.script("KpfBidHitPart"), cs.bid.s.left, w.payer(&w.w, &coin(&cs, &w.w, 91))).unwrap();
    assert_eq!((fp.cooldown, fr.cooldown), (met.part.cooldown, met.rest.cooldown), "a part of KpfBidHitPart.hit writes the same times");
    for (f, what, should) in [(0, "the position's own input (landed before its time)", false), (1, "the copy (its landing is the library's)", false), (2, "the bid (landed before the position's time)", false), (3, "the note (landed with the position)", false), (4, "the sender's coin", true), (5, "an input that is not there", false), (1 << 40, "an input far beyond", false)] {
        let t = with_arg(&b, 15, iv(f));
        match (should, run(&t, &keys)) {
            (true, Ok(_)) => {}
            (false, Err(No::Engine(ins, tx))) => {
                assert!(tx.is_empty(), "{tx:?}");
                println!("refused: f = {f}, {what} (inputs that fail: {ins:?})");
            }
            (s, r) => panic!("f = {f} {what}: should {s}: {:?}", r.map(|_| "accepted")),
        }
    }
    assert!(is_refused(&with_arg(&b, 15, iv(-1)), &keys), "f below nothing");
    // The bid landed at the position's time: f = 2 is enough where the sender's coin is early.
    let late_bid = Cs { bid: OLive { daa: expiry as u64, ..cs.bid.clone() }, ..cs.clone() };
    let early = vec![KeyUtxo { daa: 1, ..fund(xk(&w.c), 95) }];
    let (b2, _) = bid_match_part(&w.lib, &late_bid.pos, &late_bid.bid, &late_bid.note, &w.script("KpfBidMatchPart"), w.payer(&w.c, &early)).unwrap();
    ok("f = 2: the bid landed at the position's time, the sender's coin before it", &b2, &keys);
    assert!(is_refused(&with_arg(&b2, 15, iv(4)), &keys), "the early coin as the proof");
    // A position that has stood: the time written is its landing and a max delay, in the part and in the rest.
    let stood = Cs { pos: OLive { daa: expiry as u64 + 5 * late as u64, ..cs.pos.clone() }, ..cs.clone() };
    let coins = vec![KeyUtxo { daa: stood.pos.daa, ..fund(xk(&w.c), 96) }];
    let (b3, m3) = bid_match_part(&w.lib, &stood.pos, &stood.bid, &stood.note, &w.script("KpfBidMatchPart"), w.payer(&w.c, &coins)).unwrap();
    assert_eq!((m3.part.cooldown, m3.rest.cooldown), (stood.pos.daa as i64 + late, stood.pos.daa as i64 + late));
    ok("a position that has stood", &b3, &keys);
    for (k, a) in [(0usize, &m3.part), (2, &m3.rest)] {
        let mut t = b3.clone();
        t.tx.outputs[k].script_public_key = out_spk(&w, &Position { cooldown: expiry + late, ..a.clone() }.hash());
        refused(&format!("output {k}'s time written as if the position had not stood"), &t, &keys);
    }
    // The time of the note: the note is of the position's state with its time; a note written when the position's time was
    // another is no note of it (a note a max delay old).
    let before = Position { cooldown: cs.pos.s.cooldown - 1, ..cs.pos.s.clone() };
    let old_note = Cs { note: OLive { s: Offer { position: before.hash(), ..cs.note.s }, ..cs.note.clone() }, ..cs.clone() };
    let t = forced(&w, &old_note, &met, &sender).unwrap();
    refused("a note of the position before its time moved", &t, &keys);
}

// ----------------------------------------------------------------------------------------------- 7: the builder

/// Moves the position of a built part meeting from input 0 to input `j`, `j` of the sender's coins before it, and lays the
/// outputs out so that the user's payment stands at `len - 1 - 4j`, the copy's at its input's index and the four objects
/// of the id in their order.
fn position_at(b: &OBuilt, j: usize) -> OBuilt {
    assert!(j >= 1);
    let mut t = b.clone();
    let n_in = b.tx.inputs.len();
    assert!(n_in >= 4 + j);
    let mut order: Vec<usize> = (4..4 + j).collect();
    order.extend(0..4);
    order.extend(4 + j..n_in);
    t.tx.inputs = order.iter().map(|i| b.tx.inputs[*i].clone()).collect();
    t.entries = order.iter().map(|i| b.entries[*i].clone()).collect();
    t.plans = order.iter().map(|i| b.plans[*i].clone()).collect();
    t.input_labels = order.iter().map(|i| b.input_labels[*i].clone()).collect();
    let (pos_in, copy_in, bid_in, note_in) = (j, j + 1, j + 2, j + 3);
    let go = |t: &mut OBuilt, input: usize, l: i64, k: i64| match &mut t.plans[input] {
        OPlan::Contract { args, .. } => *args = vec![iv(l), iv(k)],
        _ => panic!("a slot"),
    };
    go(&mut t, pos_in, copy_in as i64, 0);
    go(&mut t, bid_in, copy_in as i64, 1);
    go(&mut t, note_in, copy_in as i64, 2);
    t = with_arg_at(&t, copy_in, 0, bv(&who_of(pos_in as i64, bid_in as i64, note_in as i64)));
    t = with_arg_at(&t, copy_in, 15, iv(0));
    let old = &b.tx.outputs;
    let (part_o, copy_o, rest_o, bid_o, note_o, change_o, user_o) = (old[0].clone(), old[1].clone(), old[2].clone(), old[3].clone(), old[4].clone(), old[5].clone(), old[old.len() - 1].clone());
    let len = (n_in + 4 * j + 1).max(copy_in + 6);
    let m = len - 1 - 4 * j;
    let filler = TransactionOutput { value: KAS1 as u64, script_public_key: change_o.script_public_key.clone(), covenant: None };
    let mut outs: Vec<Option<(TransactionOutput, String)>> = vec![None; len];
    let bind = |o: &TransactionOutput, a: u16| TransactionOutput { covenant: o.covenant.map(|c| CovenantBinding { authorizing_input: a, covenant_id: c.covenant_id }), ..o.clone() };
    outs[copy_in] = Some((bind(&copy_o, copy_in as u16), "copy".into()));
    outs[m] = Some((user_o, "user".into()));
    let mut free = (0..len).filter(|i| outs[*i].is_none()).collect::<Vec<_>>().into_iter();
    for (o, name) in [(part_o, "part"), (rest_o, "rest"), (bid_o, "bid"), (note_o, "note")] {
        outs[free.next().unwrap()] = Some((bind(&o, pos_in as u16), name.into()));
    }
    let ci = free.next().unwrap();
    outs[ci] = Some((change_o.clone(), "change".into()));
    for i in free {
        outs[i] = Some((filler.clone(), "filler".into()));
    }
    t.tx.outputs = outs.iter().map(|o| o.as_ref().unwrap().0.clone()).collect();
    t.output_labels = outs.iter().map(|o| o.as_ref().unwrap().1.clone()).collect();
    t.change = Some(ci);
    t
}

/// P7. The builder's places: the position at input 0, the copy at 1, the bid at 2, the note at 3, the sender's first coin
/// at 4, whatever the number of the sender's coins; the user's payment is the last output, at or after the inputs'
/// count. And the position at another input than 0 (the script's own arithmetic, which the builder does not use): the
/// payment at `len - 1 - 4j`, nowhere else.
#[test]
fn p_7_the_places_of_a_part_meeting_and_the_users_payment_at_any_input() {
    let w = world();
    let cs = make(&w, &spec(&w)).unwrap();
    for k in [1usize, 2, 5] {
        let coins: Vec<KeyUtxo> = (0..k).map(|i| KeyUtxo { daa: cs.at, ..fund(xk(&w.c), 100 + i as u8) }).collect();
        let (b, met) = meeting(&w, &cs, &coins);
        assert_eq!(b.input_labels[..5], ["position", "KpfBidMatchPart", "bid", "note", "funding"].map(String::from), "{:?}", b.input_labels);
        let sg = ok(&format!("{k} coins"), &b, &only(&w.c));
        let last = sg.tx.outputs.len() - 1;
        assert_eq!((sg.tx.outputs[last].script_public_key.clone(), sg.tx.outputs[last].value), (p2pk_spk(&cs.pos.s.a_key), met.ask as u64));
        assert!(last >= sg.tx.inputs.len(), "the user's payment is at or after the inputs' count: {last} {}", sg.tx.inputs.len());
        // The four objects of the id are the first four outputs under it, in this order.
        let under: Vec<usize> = (0..sg.tx.outputs.len()).filter(|i| sg.tx.outputs[*i].covenant.is_some_and(|c| c.authorizing_input == 0)).collect();
        assert_eq!(under.len(), 4);
        assert_eq!(under.iter().map(|i| b.output_labels[*i].as_str()).collect::<Vec<_>>(), ["the part", "the rest", "bid", "note"]);
        println!("{k} coins: {} inputs, {} outputs; the user's payment at {last}; the objects at {under:?}", sg.tx.inputs.len(), sg.tx.outputs.len());
    }
    let coins: Vec<KeyUtxo> = (0..3).map(|i| KeyUtxo { daa: cs.at, ..fund(xk(&w.c), 110 + i as u8) }).collect();
    let (b, _) = meeting(&w, &cs, &coins);
    for j in [1usize, 2, 3] {
        let t = position_at(&b, j);
        let sg = ok(&format!("the position at input {j}"), &t, &only(&w.c));
        let m = sg.tx.outputs.len() - 1 - 4 * j;
        println!("the position at input {j}: {} inputs {} outputs; the user's payment at {m}", sg.tx.inputs.len(), sg.tx.outputs.len());
        assert_eq!(sg.tx.outputs[m].script_public_key, p2pk_spk(&cs.pos.s.a_key));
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
        // A payment that stands before the inputs' count.
        let mut few = t.clone();
        let n_in = few.tx.inputs.len();
        let keep = n_in + 4 * j;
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
        assert!(run(&few, &only(&w.c)).is_err(), "j = {j}: a payment before the inputs' count is accepted");
    }
}

/// P7. The builder takes any of the sender's coins that landed late enough, and refuses where none did; `bid_match_part` and
/// `bid match` pick by the bid's units against the position's: every case of a bid of fewer units is a part's and every case
/// of as many or more is a whole one's (never both).
#[test]
fn p_7_the_builder_and_the_choice_between_a_whole_meeting_and_a_part() {
    let w = world();
    let cs = make(&w, &spec(&w)).unwrap();
    let keys = only(&w.c);
    let old = KeyUtxo { daa: 1, ..fund(xk(&w.c), 120) };
    let fresh = KeyUtxo { daa: cs.at, ..fund(xk(&w.c), 121) };
    let r = bid_match_part(&w.lib, &cs.pos, &cs.bid, &cs.note, &w.script("KpfBidMatchPart"), w.payer(&w.c, &[old.clone(), fresh.clone()]));
    let (b2, _) = r.expect("an old first coin and a fresh second: the builder shows the time by the second");
    ok("the builder's own: f = 5, the second coin", &b2, &keys);
    assert!(bid_match_part(&w.lib, &cs.pos, &cs.bid, &cs.note, &w.script("KpfBidMatchPart"), w.payer(&w.c, &[old.clone(), KeyUtxo { daa: 2, ..fund(xk(&w.c), 122) }])).is_err(), "no coin landed late enough");
    // A part meeting of a position that holds less than its coins says is not built.
    let mut short = cs.clone();
    short.pos.value -= 1;
    assert!(bid_match_part(&w.lib, &short.pos, &short.bid, &short.note, &w.script("KpfBidMatchPart"), w.payer(&w.c, &[fresh.clone()])).is_err());
    // Whole and part never both: over a spread of left from one unit to a dozen.
    for left in 1..=12 {
        let cs = make(&w, &Spec { left_units: left, ..spec(&w) }).unwrap();
        let whole = cs.pos.s.met(&cs.bid.s, cs.bid.value as i64, &cs.note.s, cs.pos.daa as i64, false);
        let part = cs.pos.s.met_part(&cs.bid.s, cs.bid.value as i64, &cs.note.s, cs.pos.daa as i64);
        println!("left {left} of 10: whole {} part {}", whole.is_ok(), part.is_ok());
        assert_eq!((whole.is_ok(), part.is_ok()), (left >= 10, left < 10), "left {left}");
    }
    // A bid whose left is not a whole number of units (a sompi of a unit over): neither.
    let cs = make(&w, &spec(&w)).unwrap();
    let odd = Bid { left: cs.bid.s.left + 1, ..cs.bid.s };
    assert!(cs.pos.s.met_part(&odd, cs.bid.value as i64, &cs.note.s, cs.pos.daa as i64).is_err());
    assert!(cs.pos.s.met(&odd, cs.bid.value as i64, &cs.note.s, cs.pos.daa as i64, false).is_err());
    // A position of two legs: neither.
    let two = Position { legs: vec![cs.pos.s.legs[0], fleg(&w, 1, 3, SHORT, P10)], a_counter_margin: 2, ..cs.pos.s.clone() };
    assert!(two.met_part(&cs.bid.s, cs.bid.value as i64, &cs.note.s, cs.pos.daa as i64).is_err());
}

// ----------------------------------------------------------------------------------------------- 8: sizes

/// P8. The bytes and the masses of a part meeting beside a whole meeting, a bid's part (`bid hit --units`) and an
/// offer's part (`offer take --units`) of the same position.
#[test]
fn p_8_sizes_of_a_part_meeting_a_whole_meeting_a_bids_part_and_an_offers_part() {
    let w = world();
    let cs = make(&w, &spec(&w)).unwrap();
    let sender = coin(&cs, &w.c, 90);
    let (b, met) = meeting(&w, &cs, &sender);
    let sg = ok("a part meeting", &b, &only(&w.c));
    let line = |what: &str, sg: &OSigned| println!("{what}: size {} compute {} transient {} storage {} fee_mass {} priority {} | fee {} | {} in {} out", sg.mass.size, sg.mass.compute, sg.mass.transient, sg.mass.storage, sg.mass.fee_mass, sg.mass.priority_mass, sg.fee, sg.tx.inputs.len(), sg.tx.outputs.len());
    line("meet part ", &sg);
    // A whole meeting of the same position with a bid of ten units.
    let whole_cs = make(&w, &Spec { left_units: 12, ..spec(&w) }).unwrap();
    let (bw, _) = bid_match(&w.lib, &whole_cs.pos, &whole_cs.bid, &whole_cs.note, &w.script("KpfBidMatch"), false, w.payer(&w.c, &coin(&whole_cs, &w.c, 91))).unwrap();
    let sw = ok("a whole meeting", &bw, &only(&w.c));
    line("meet whole", &sw);
    let user_coin = vec![KeyUtxo { daa: cs.at, ..fund(xk(&w.w), 92) }];
    let (bp, ..) = bid_hit_part(&w.lib, &cs.pos, &cs.bid, &w.script("KpfBidHitPart"), cs.bid.s.left, w.payer(&w.w, &user_coin)).unwrap();
    let sp = ok("a bid's part", &bp, &only(&w.w));
    line("bid part   ", &sp);
    let taker_coin = vec![KeyUtxo { daa: cs.at, ..fund(xk(&w.f), 93) }];
    let (bo, ..) = offer_take_part(&w.lib, &cs.pos, &cs.note, &w.script("KpfOfferTakePart"), cs.bid.s.left, xk(&w.f), w.payer(&w.f, &taker_coin)).unwrap();
    let so = ok("an offer's part", &bo, &only(&w.f));
    line("offer part ", &so);
    println!("the script of a part meeting: {} bytes; of KpfBidMatch {}; of KpfBidHitPart {}; of KpfOfferTakePart {}", kpf_protocol::thin_artifacts::kit().script("KpfBidMatchPart").unwrap().len(), kpf_protocol::thin_artifacts::kit().script("KpfBidMatch").unwrap().len(), kpf_protocol::thin_artifacts::kit().script("KpfBidHitPart").unwrap().len(), kpf_protocol::thin_artifacts::kit().script("KpfOfferTakePart").unwrap().len());
    assert_eq!(met.ask, 21 * KAS1);
}

/// P8 (what a note of the least costs a part meeting). The IOU is an output that holds what the note held, a
/// note's least (0.2 KAS) unless its user put more in: KIP-9 charges 10^12 x p^2 / value for it, 200,000 grams of the
/// block's 500,000. A part meeting with the least note weighs 212,612 grams of storage mass; the same with a note of 3 KAS
/// a tenth of it.
#[test]
fn p_8_the_note_of_the_least_makes_a_part_meeting_weigh_by_its_storage_mass() {
    let w = world();
    let mut rows = vec![];
    for (what, note_value) in [("a note of the least (0.2 KAS)", NOTE_MIN), ("a note of 1 KAS", KAS1), ("a note of 3 KAS", 3 * KAS1), ("a note of 10 KAS", 10 * KAS1)] {
        let cs = make(&w, &Spec { note_value, ..spec(&w) }).unwrap();
        let (b, _) = meeting(&w, &cs, &coin(&cs, &w.c, 90));
        let sg = ok(what, &b, &only(&w.c));
        println!("{what}: size {} compute {} storage {} priority {} -> {} to a block of 500,000", sg.mass.size, sg.mass.compute, sg.mass.storage, sg.mass.priority_mass, 500_000 / sg.mass.priority_mass);
        rows.push((note_value, sg.mass.priority_mass));
    }
    assert!(rows[0].1 > 200_000 && rows[0].1 < 250_000, "{rows:?}");
    assert!(rows[2].1 < 60_000, "{rows:?}");
    // The whole meeting's: 12,008 (41 a block).
    let cs = make(&w, &Spec { left_units: 12, ..spec(&w) }).unwrap();
    let (b, _) = bid_match(&w.lib, &cs.pos, &cs.bid, &cs.note, &w.script("KpfBidMatch"), false, w.payer(&w.c, &coin(&cs, &w.c, 91))).unwrap();
    let sg = ok("a whole meeting", &b, &only(&w.c));
    assert!(sg.mass.priority_mass < 13_000);
}

/// P9 (the script's arithmetic). `c1` and `p1` are split quotients whose remainder is multiplied by the units: both
/// are at most the position's size (in sompi of a unit), and the product is above 2^63 for a position of some forty
/// lots at the testnet's scale (10^8). The script then fails where the engine's model (128 bits) accepts. The same
/// formulas are `KpfBidHitPart.hit`'s and `KpfOfferTakePart.take`'s, which refuse the same positions. Printed: the first size that does.
#[test]
fn p_9_big_positions_are_refused_by_the_scripts_arithmetic_as_a_bids_part_and_an_offers_part_are() {
    let w = world();
    let keys = only(&w.c);
    let mut found = None;
    for n in [10i64, 20, 30, 38, 40, 45, 50, 60, 100] {
        // Coins at nine tenths of the size (in sompi) beyond three sizes: the remainder of the split is nine tenths of the size.
        let size = n * w.markets[0].p.scale;
        let coins = 3 * size + size / 10 * 9;
        let worth = coins + n * (P10 / 10 * 2);
        let sp = Spec { units: n, left_units: n - 1, coins, ask: (worth as i128 * 9 / 10) as i64 + 7_654_321, bid_value: 200 * KAS1 * n, cmax: 10 * KAS1, floor: 0, note_value: 3 * KAS1, ..spec(&w) };
        let Some(cs) = make(&w, &sp) else {
            println!("n = {n}: not made");
            continue;
        };
        let Ok((b, met)) = bid_match_part(&w.lib, &cs.pos, &cs.bid, &cs.note, &w.script("KpfBidMatchPart"), w.payer(&w.c, &coin(&cs, &w.c, 90))) else {
            println!("n = {n}: the model/builder refuses it");
            continue;
        };
        let verdict = engine_says(&b, &keys);
        // The same position by a bid's part and an offer's part.
        let user_coin = vec![KeyUtxo { daa: cs.at, ..fund(xk(&w.w), 91) }];
        let bp = bid_hit_part(&w.lib, &cs.pos, &cs.bid, &w.script("KpfBidHitPart"), cs.bid.s.left, w.payer(&w.w, &user_coin)).map(|x| engine_says(&x.0, &only(&w.w)));
        let bidder_coin = vec![KeyUtxo { daa: cs.at, ..fund(xk(&w.f), 92) }];
        let op = offer_take_part(&w.lib, &cs.pos, &cs.note, &w.script("KpfOfferTakePart"), cs.bid.s.left, xk(&w.f), w.payer(&w.f, &bidder_coin)).map(|x| engine_says(&x.0, &only(&w.f)));
        println!("n = {n}: size {} sompi; part meeting by the engine {verdict:?}; bid's part {bp:?}; offer's part {op:?}; model: c1 {} ask {}", cs.pos.s.legs[0].size, met.part.a_margin, met.ask);
        if verdict == Some(false) && found.is_none() {
            found = Some((n, bp.ok().flatten(), op.ok().flatten()));
        }
    }
    println!("first position the script refuses and the model accepts: {found:?}");
    assert_eq!(found.map(|f| (f.1, f.2)), Some((Some(false), Some(false))), "the part meeting, a bid's part and an offer's part are refused alike: {found:?}");
}

// ----------------------------------------------------------------------------------------------- 4b: nothing is left stuck

/// P4. After a part meeting nobody is stuck: the user takes the IOU off (and is paid what it held), the
/// bidder takes its bid, which has no unit left, off; the user offers its rest again; the bidder offers its part.
#[test]
fn p_4_after_a_part_meeting_each_object_can_be_spent_by_its_own() {
    let w = world();
    let cs = make(&w, &spec(&w)).unwrap();
    let (b, met) = meeting(&w, &cs, &coin(&cs, &w.c, 90));
    let sg = ok("the part meeting", &b, &only(&w.c));
    let landed = 7_000u64;
    let made = |k: usize| (sg.tx.outputs[k].value, op(230 + k as u8));
    let (note_v, note_op) = made(4);
    let (bid_v, bid_op) = made(3);
    let (rest_v, rest_op) = made(2);
    let (part_v, part_op) = made(0);
    let id = cs.pos.id;
    let note = OLive { s: met.note, value: note_v, id, op: note_op, daa: landed };
    let bid = OLive { s: met.after, value: bid_v, id, op: bid_op, daa: landed };
    let rest = OLive { s: met.rest.clone(), value: rest_v, id, op: rest_op, daa: landed };
    let part = OLive { s: met.part.clone(), value: part_v, id, op: part_op, daa: landed };
    let user_coin = vec![KeyUtxo { daa: landed, ..fund(xk(&w.w), 91) }];
    let bidder_coin = vec![KeyUtxo { daa: landed, ..fund(xk(&w.f), 92) }];
    let keys = {
        let mut k = only(&w.w);
        k.add_keypair(w.f);
        k
    };
    let off = offer_cancel(&w.lib, &note, &w.script("KpfOfferCancel"), w.payer(&w.w, &user_coin)).unwrap();
    let so = ok("the user takes the IOU off", &off, &keys);
    let back: u64 = so.tx.outputs.iter().filter(|o| o.script_public_key == p2pk_spk(&xk(&w.w))).map(|o| o.value).sum();
    assert!(back + so.fee + 200_000 >= user_coin[0].amount + note_v, "the user has what the note held: {back} {}", note_v);
    let boff = bid_cancel(&w.lib, &bid, &w.script("KpfBidCancel"), w.payer(&w.f, &bidder_coin)).unwrap();
    let sb = ok("the bidder takes its bid, which has no unit left, off", &boff, &keys);
    let back: u64 = sb.tx.outputs.iter().filter(|o| o.script_public_key == p2pk_spk(&xk(&w.f))).map(|o| o.value).sum();
    assert!(back + sb.fee + 200_000 >= bidder_coin[0].amount + bid_v, "the bidder has what the bid held: {back} {bid_v}");
    let (ro, _, _) = offer_place(&w.lib, &rest, &w.script("KpfOfferPlace"), 10 * KAS1, w.payer(&w.w, &user_coin)).unwrap();
    ok("the user offers its rest again", &ro, &keys);
    let (po, _, _) = offer_place(&w.lib, &part, &w.script("KpfOfferPlace"), 30 * KAS1, w.payer(&w.f, &bidder_coin)).unwrap();
    ok("the bidder offers its part", &po, &keys);
    // The bid with no unit left meets nothing: neither a part nor a whole.
    assert!(rest.s.met_part(&bid.s, bid_v as i64, &note.s, landed as i64).is_err());
    assert!(rest.s.met(&bid.s, bid_v as i64, &note.s, landed as i64, false).is_err());
}

/// P4. A position of ten units with 2.2 KAS is cut in single units by nine bids, and the tenth unit stays its user's
/// (a part is fewer units than all). What each part holds is a tenth of the coins, over a note's least; the user is
/// paid its ask in all, to the sompi, and what it is still asked for is what is left of it.
#[test]
fn p_4_a_position_is_cut_into_single_units_and_the_last_stays_its_users() {
    let w = world();
    let sp = Spec { left_units: 1, entry: P10 / 100, price: P10 / 100 * 12 / 10, coins: 22 * KAS1 / 10, ask: 23 * KAS1 / 10, bid_value: 6 * KAS1, cmax: 50 * KAS1, floor: 0, note_value: 3 * KAS1, ..spec(&w) };
    let mut cs = make(&w, &sp).unwrap();
    let mut paid = 0;
    let mut parts = 0;
    loop {
        match cs.pos.s.met_part(&cs.bid.s, cs.bid.value as i64, &cs.note.s, cs.pos.daa as i64) {
            Ok(met) => {
                assert!(met.part.a_margin >= NOTE_MIN && met.rest.a_margin >= NOTE_MIN && met.ask >= NOTE_MIN && met.note.price >= NOTE_MIN);
                paid += met.ask;
                parts += 1;
                cs = next_stage(&cs, &met, xk(&w.f), 1, cs.pos.daa + 1, parts as u8);
            }
            Err(e) => {
                println!("after {parts} parts: {e}");
                break;
            }
        }
    }
    println!("{parts} parts of one unit; the user was paid {paid} of 2.3 KAS, and holds {} unit(s) with {} coins, offered for {}", cs.pos.s.legs[0].size / cs.leg.scale, cs.pos.s.a_margin, cs.note.s.price);
    assert_eq!(parts, 9);
    assert_eq!(paid + cs.note.s.price, 23 * KAS1 / 10, "what was paid and what is still asked are the ask");
    assert_eq!(cs.pos.s.legs[0].size, cs.leg.scale);
    assert!(cs.pos.s.a_margin >= NOTE_MIN);
}
