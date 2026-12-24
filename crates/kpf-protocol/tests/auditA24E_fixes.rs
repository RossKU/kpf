//! Review A24E, the fixes of the statement path (docs/audit/REVIEW-A24E-statement-fixes.md): the moves of a statement
//! enumerated, and a point nobody can answer looked for on every form without an option (`auditA24E_options.rs` has
//! those). The harness is `auditA24A_statements.rs`'s, copied.
//!
//! - `a24e_model_*`: a model of `KpfStmtDisputePoint`, the answers, `KpfStmtApply` and `KpfStmtHold`, written from the
//!   scripts, and every order of moves of a liar with any keys against a loop that acts a given delay after it could.
//! - `a24e_sweep_*`: every number a statement says at its edges, at the engine: some point WRONG, or all RIGHT.


use std::cell::RefCell;

use kaspa_consensus_core::tx::{TransactionId, TransactionOutpoint};
use kaspa_consensus_core::Hash;
use kpf_protocol::bilateral::*;
use kpf_protocol::bilateral_build::{self as tb, bilateral_lib_genesis, bilateral_lib_scripts};
use kpf_protocol::cite;
use kpf_protocol::cmarket::CMarket;
use kpf_protocol::committee::*;
use kpf_protocol::cross::{XTerms, SIDE_A};
use kpf_protocol::either::*;
use kpf_protocol::either_build::{self as eb, Behind};

use kpf_protocol::oracle_build::{OBuilt, OLive, OSigned};
use kpf_protocol::reserve::Reserve;
use kpf_protocol::state::{LONG, SHORT};
use kpf_protocol::thin::{Pointed, PosWithdraw, Statement, KIND_POSITION_CLOSE, P_PRICE, RIGHT_AGE};
use kpf_protocol::thin_build::{self as thb, Anchor, Cited, LibScript, Payer};
use kpf_protocol::tx::{p2pk_spk, KeySet, KeyUtxo, MIN_FEE_RATE};
use secp256k1::{Keypair, Secp256k1, SecretKey};

const KAS: i64 = 100_000_000;
const SC: i64 = 100_000_000;
const P10: i64 = 1_000_000_000;
const CID: [u8; 32] = [0x5c; 32];
const OID: [u8; 32] = [0x52; 32];
const T0: i64 = 6_500;

fn kp(seed: u8) -> Keypair {
    Keypair::from_secret_key(&Secp256k1::new(), &SecretKey::from_slice(&[seed; 32]).expect("a secret key"))
}
fn xk(k: &Keypair) -> [u8; 32] {
    k.x_only_public_key().0.serialize()
}
fn op(n: u32) -> TransactionOutpoint {
    let mut b = [0u8; 32];
    b[..4].copy_from_slice(&n.to_le_bytes());
    b[31] = 0x5c;
    TransactionOutpoint { transaction_id: TransactionId::from_bytes(b), index: 0 }
}
fn terms() -> XTerms {
    XTerms { term: 6_048_000, mmr_bps: 500, g_bps: 50, liq_fee_bps: 50, keeper_fee_min: 10_000_000, carrier: 20_000_000, idle_daa: 864_000, grace_daa: 100, late_daa: 100, quiet_daa: 20 }
}

struct W {
    a: Keypair,
    b: Keypair,
    c: Keypair,
    f: Keypair,
    keys: KeySet,
    lib: [u8; 32],
    scripts: Vec<LibScript>,
    market: CMarket,
    members: [Keypair; 3],
    table: OLive<EpochTable>,
    chain: RefCell<Vec<(Hash, Hash)>>,
    n: RefCell<u32>,
}

impl W {
    fn k(&self) -> u32 {
        let mut n = self.n.borrow_mut();
        *n += 3;
        *n
    }
    fn coin(&self, who: &Keypair) -> Vec<KeyUtxo> {
        vec![KeyUtxo { outpoint: op(10_000 + self.k()), amount: 1_000 * KAS as u64, daa: 3_000, key: xk(who) }]
    }
    fn payer<'a>(&self, who: &Keypair, funds: &'a [KeyUtxo]) -> Payer<'a> {
        Payer { funds, change_to: xk(who), rate: MIN_FEE_RATE }
    }
    fn script(&self, name: &str) -> LibScript {
        kpf_protocol::split::any(&self.scripts, name).unwrap_or_else(|| panic!("{name}"))
    }
    fn tpl(&self) -> BilateralTerms {
        BilateralTerms { t: terms(), market: self.market.id(), committee: self.market.committee_id, scale: SC, price_max: self.market.p.price_max, dispute_period: 600, bond_bps: 1_000 }
    }
    fn who_of(&self, key: &[u8; 32]) -> &Keypair {
        [&self.a, &self.b, &self.c, &self.f].into_iter().find(|k| xk(k) == *key).expect("a key of the world")
    }
    fn ok(&self, what: &str, b: &OBuilt) -> OSigned {
        let sg = b.sign(&self.keys).unwrap_or_else(|e| panic!("{what}: the builder: {e}"));
        let v = kpf_protocol::verify::verify(&sg.tx, &sg.entries);
        assert!(v.is_ok(), "{what}: refused at {:?}: {:?}", (0..sg.tx.inputs.len()).filter(|i| !v.input_ok(*i)).collect::<Vec<_>>(), v.errors());
        // (A24C-F5: whatever pays at an output counted from the last refuses a stranger's input, the second disputes' too.)
        b.refused_beside_a_stranger(&self.keys).unwrap_or_else(|e| panic!("{what}: {e}"));
        sg
    }
    fn refused(&self, what: &str, b: &OBuilt) {
        let sg = b.sign(&self.keys).unwrap_or_else(|e| panic!("{what}: the builder: {e}"));
        assert!(!kpf_protocol::verify::verify(&sg.tx, &sg.entries).is_ok(), "{what}: ACCEPTED");
    }
    /// The committee's price `price` of the market at `T0`, written as a note and accepted by a chain block: its citation.
    fn cited(&self, price: i64) -> Cited {
        self.cited_of(self.market.id(), price)
    }
    /// The same of the market `market`.
    fn cited_of(&self, market: [u8; 32], price: i64) -> Cited {
        let cid = self.market.committee_id;
        let signed: Vec<SignedPrice> = self.members.iter().map(|k| sign_price(k, &cid, &market, T0, price)).collect();
        let att = Attestation::collect(&self.table.s, &cid, &market, T0, &signed).expect("a quorum");
        let funds = self.coin(&self.f);
        let (b, note) = thb::price_write(&self.lib, &self.script("KpfPriceWrite"), (&self.table, &att), xk(&self.f), self.payer(&self.f, &funds)).expect("a note");
        let s = b.sign(&self.keys).expect("the note's transaction");
        let h = |k: u64| Hash::from_bytes(blake2b(&[&s.tx.id().as_bytes()[..], &k.to_le_bytes()].concat()));
        let lane: Vec<(Hash, u16, u32)> = (0..5).map(|k| (if k == 3 { s.tx.id() } else { h(k) }, 1u16, k as u32 + 1)).collect();
        let (_, activity_path) = cite::merkle(&cite::activity_leaves(&lane), 3);
        let wit = cite::Witness { block: h(100), merge_idx: 4, activity_path, lane_key: cite::native_lane_key(), parent_ref: h(101), context: cite::context(1_700_000_000_000, 6_600, 6_500), blue_score: 6_500, lanes_path: vec![(h(102), false), (h(103), true)], inactivity_shortcut: h(104), payload_and_ctx: h(105), parent_commitment: h(106) };
        self.chain.borrow_mut().push((wit.block, wit.commitment(&s.tx.id(), 1)));
        kpf_protocol::verify::set_chain_view(self.chain.borrow().clone());
        Cited::of(&s.tx, &self.lib, note, wit).expect("a citation")
    }
}

fn world() -> W {
    let (a, b, c, f) = (kp(1), kp(2), kp(3), kp(9));
    let mut keys = KeySet::new();
    for k in [&a, &b, &c, &f] {
        keys.add_keypair(*k);
    }
    let market = CMarket::testnet(CID, [0xc0; 32]);
    let funds = vec![KeyUtxo { outpoint: op(1), amount: 2_000 * KAS as u64, daa: 3_000, key: xk(&f) }];
    let (g, lib) = bilateral_lib_genesis(1, 13 * KAS as u64, None, Payer { funds: &funds, change_to: xk(&f), rate: MIN_FEE_RATE }).expect("genesis");
    let gs = g.sign(&keys).expect("genesis signed");
    let scripts = bilateral_lib_scripts(&gs.tx, 3_000);
    let members = [kp(101), kp(102), kp(103)];
    let rp = CommitteeParams::testnet();
    let mut m = EMPTY_TABLE;
    for (i, wt) in [30i64, 22, 15].iter().enumerate() {
        m[i] = Member { key: xk(&members[i]), weight: wt * KAS };
    }
    let table = OLive { s: EpochTable { members: m, total: 67 * KAS, from: 6_000, until: 9_000, quorum_bps: rp.quorum_bps, spread_bps: rp.spread_bps, pay: [0; 32] }, value: KAS as u64, id: Some(Hash::from_bytes(CID)), op: op(20), daa: 6_000 };
    W { a, b, c, f, keys, lib, scripts, market, members, table, chain: RefCell::new(vec![]), n: RefCell::new(100) }
}

fn nth<T>(sg: &OSigned, i: usize, s: T, daa: u64) -> OLive<T> {
    let o = &sg.tx.outputs[i];
    OLive { s, value: o.value, id: o.covenant.map(|c| c.covenant_id), op: TransactionOutpoint { transaction_id: sg.tx.id(), index: i as u32 }, daa }
}
fn paid_to(sg: &OSigned, key: &[u8; 32]) -> i64 {
    let spk = p2pk_spk(key);
    sg.tx.outputs.iter().filter(|o| o.script_public_key == spk).map(|o| o.value as i64).sum()
}
fn p183(w: &W) -> OLive<Bilateral> {
    let t = w.tpl();
    let l = BilateralOrder { tpl: t.hash(), owner: xk(&w.a), direction: LONG, left: 10 * SC, price: P10, margin: 20 * KAS, tip: 0, counter_margin: 0, margin_cap: 0, min_fill: 0, expiry: 0, fee: 0, first: 0, seed: [0; 8] };
    let s = BilateralOrder { owner: xk(&w.b), direction: SHORT, ..l };
    let x = bilateral_match(&t, &l, 20 * KAS, &s, 20 * KAS, 10 * SC, P10).expect("the match").position;
    OLive { value: x.pot() as u64, s: x, id: Some(Hash::from_bytes(OID)), op: op(w.k()), daa: 6_000 }
}
thread_local! {
    static TERMS: RefCell<std::collections::HashMap<[u8; 32], Vec<u8>>> = RefCell::new(Default::default());
}
fn known(b: Vec<u8>) -> [u8; 32] {
    let h = blake2b(&b);
    TERMS.with(|m| m.borrow_mut().insert(h, b));
    h
}
fn shown_terms(h: &[u8; 32]) -> Vec<u8> {
    TERMS.with(|m| m.borrow().get(h).cloned()).unwrap_or_else(|| h.to_vec())
}
fn anchor(n: u32) -> Anchor {
    OLive { s: (), value: KAS as u64, id: Some(Hash::from_bytes(OID)), op: op(n), daa: 6_000 }
}
fn find<T>(w: &W, sg: &OSigned, h: &[u8; 32], s: T, daa: u64) -> OLive<T> {
    let spk = thb::hash_spk(&w.lib, h);
    let i = sg.tx.outputs.iter().position(|o| o.script_public_key == spk).expect("the object is written");
    nth(sg, i, s, daa)
}
fn p249(w: &W) -> OLive<Either> {
    let n = 10 * SC;
    let k = w.k();
    let f = w.coin(&w.a);
    let (b, r) = eb::reserve_open_bilateral(&w.lib, &anchor(k), &w.script("KpfResOpenBilateral"), terms(), w.tpl().committee, xk(&w.a), 100 * KAS, 1_000, w.payer(&w.a, &f)).expect("an opening");
    let sg = w.ok("a reserve opened", &b);
    let ra = find(w, &sg, &r.hash(), r, 6_000);
    let seed = thb::reserve_seed(&anchor(k));
    let order = |owner: &Keypair, r: Option<&OLive<Reserve>>, way: i64, margin: i64| EitherOrder { tpl: known(w.tpl().bytes()), owner: xk(owner), sid: r.map(|o| o.s.sid).unwrap_or(NONE), direction: way + TAKES_BEHIND, left: n, price: P10, margin: if r.is_some() { margin.max(BEHIND_LEAST) } else { margin }, tip: 0, counter_margin: 0, margin_cap: 0, min_fill: 0, expiry: 0, fee: 0, first: 0, seed: [0; 8] };
    let place = |o: &EitherOrder| {
        let who = w.who_of(&o.owner);
        let f = w.coin(who);
        let b = eb::place_behind(&w.lib, &anchor(w.k()), &w.script("KpfOrderPlace"), o, &shown_terms(&o.tpl), w.payer(who, &f)).expect("a placement");
        let sg = w.ok("an order placed", &b);
        find(w, &sg, &o.hash(), *o, 6_000)
    };
    let long = place(&order(&w.b, None, 1, 20 * KAS));
    let short = place(&order(&w.a, Some(&ra), 2, 0));
    let t1 = w.scripts.iter().find(|s| s.s == "KpfResTakeLeg").cloned().expect("the take");
    let bb = Behind { reserve: &ra, seed, row: 0, take: &t1 };
    let f = w.coin(&w.f);
    let (bt, mb) = eb::match_behind(&w.lib, &w.tpl(), &long, &short, None, Some(&bb), &w.script("KpfOrderMatchBehind"), n, P10, w.payer(&w.f, &f)).expect("a match");
    let sg = w.ok("a match behind", &bt);
    find(w, &sg, &mb.m.position.hash(), mb.m.position.clone(), 6_000)
}


const M2: [u8; 32] = [0xd2; 32];
const M3: [u8; 32] = [0xd3; 32];

/// `x` with a leg of `units` at 10 more for each market given, its fee (sompi a unit a day) where not nothing.
fn with_legs(x: &Bilateral, more: &[([u8; 32], i64)]) -> Bilateral {
    let mut x = x.clone();
    for (market, fee) in more {
        x.legs.push(kpf_protocol::cross::XLeg { market: *market, ..x.legs[0] });
        x.count += 1;
        if *fee != 0 {
            x.fees.resize(x.legs.len(), None);
            *x.fees.last_mut().expect("a leg") = Some(HoldingFee { fee: *fee, from: 6_000 });
        }
    }
    if x.count % (2 * MARK) < MARK {
        x.count += MARK;
    }
    if !x.fees.is_empty() {
        x.fees.resize(x.legs.len(), None);
        x.count += 2 * MARK;
    }
    x
}

/// Both margins in the position: two markets, the second silent, then the first; three, two of them spoken of; and the

// ---------------------------------------------------------------- the moves of a statement, enumerated

/// One tick of the model, in DAA.
const TICK: i64 = 50;
const LATE: i64 = 100;
const PERIOD: i64 = 600;

/// When the committee's price of a leg can be cited, counted from the first dispute's landing.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Source {
    At(i64),
    Silent,
}
/// A statement: whether its end is true, and of each price whether it is true and what its source does. Its rows are
/// true: a right row is always there to be disputed.
#[derive(Clone, Debug)]
struct Said {
    end: bool,
    prices: Vec<(bool, Source)>,
}
impl Said {
    fn truth(&self) -> bool {
        self.end && self.prices.iter().all(|p| p.0)
    }
}
/// A point: the end, a row (true), a price.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Pt {
    End,
    Row,
    Price(usize),
}
/// Where the statement is: standing with its marks, a point disputed, or done. `ALL` marks: a late dispute dismissed.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum At {
    Stand { marks: u8, since: i64 },
    Point { marks: u8, pt: Pt, since: i64 },
    /// Frozen: with no record it thaws, is disputed no more, and is applied.
    Frozen,
    Applied,
    Back,
}
const ALL: u8 = 127;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
struct S {
    at: At,
    t: i64,
    first: i64,
}

fn bit(p: Pt) -> u8 {
    match p {
        Pt::Price(i) => 2 << i,
        _ => 1,
    }
}
impl Said {
    fn is_true(&self, p: Pt) -> bool {
        match p {
            Pt::End => self.end,
            Pt::Row => true,
            Pt::Price(i) => self.prices[i].0,
        }
    }
    /// From when a point has a proof, either way.
    fn proof(&self, p: Pt, first: i64) -> Option<i64> {
        match p {
            Pt::Price(i) => match self.prices[i].1 {
                Source::At(d) => Some(first + d),
                Source::Silent => None,
            },
            _ => Some(0),
        }
    }
    fn points(&self) -> Vec<Pt> {
        [Pt::End, Pt::Row].into_iter().chain((0..self.prices.len()).map(Pt::Price)).collect()
    }
    /// Every move the scripts give anybody at `s`, but an answer WRONG, which only the honest side wants.
    fn moves(&self, s: S) -> Vec<At> {
        let t = s.t;
        let last = LATE + LATE + PERIOD; // (Landed at the last DAA of its max delay.)
        let last = last - LATE;
        let mut v = vec![];
        match s.at {
            At::Stand { marks, since } => {
                for p in self.points() {
                    let taken = if marks == 0 { true } else { bit(p) > 1 && marks & bit(p) == 0 };
                    if taken {
                        v.push(At::Point { marks: marks | bit(p), pt: p, since: t });
                    }
                }
                if t - since >= PERIOD {
                    v.push(At::Applied);
                }
                if marks != 0 && t - since >= PERIOD / 2 {
                    v.push(At::Frozen);
                }
            }
            At::Point { marks, pt, since } => {
                let late = marks == bit(pt) && since > last;
                if late {
                    v.push(At::Stand { marks: ALL, since: t });
                }
                if self.is_true(pt) && t - since >= RIGHT_AGE && self.proof(pt, s.first).is_some_and(|d| t >= d) {
                    v.push(At::Stand { marks, since: t });
                }
                if !late && t - since >= P_PRICE {
                    v.push(At::Back);
                }
            }
            _ => {}
        }
        v
    }
    /// What a loop that lands its move `delay` after it could does of a false statement, and from when.
    fn against(&self, s: S, delay: i64) -> Option<(i64, At)> {
        match s.at {
            At::Stand { marks, since } => {
                let wrong = self.points().into_iter().find(|p| !self.is_true(*p))?;
                let open = |p: Pt| marks == 0 || (bit(p) > 1 && marks & bit(p) == 0);
                let named = if open(wrong) { Some(wrong) } else if matches!(wrong, Pt::Price(_)) { None } else { (0..self.prices.len()).map(Pt::Price).find(|p| open(*p)) }?;
                Some((since + delay, At::Point { marks: marks | bit(named), pt: named, since: s.t }))
            }
            At::Point { marks, pt, since } => {
                let by_wrong = self.points().into_iter().filter(|p| !self.is_true(*p)).filter_map(|p| self.proof(p, s.first)).map(|d| d.max(since) + delay).min();
                let late = marks == bit(pt) && since > LATE + PERIOD;
                let by_lapse = (!late).then_some(since + P_PRICE + delay);
                by_wrong.into_iter().chain(by_lapse).min().map(|d| (d, At::Back))
            }
            _ => None,
        }
    }
    /// What the stater's loop does of its own true statement.
    fn for_it(&self, s: S, delay: i64) -> Option<(i64, At)> {
        match s.at {
            At::Stand { since, .. } => Some((since + PERIOD + delay, At::Applied)),
            At::Point { marks, pt, since } => self.proof(pt, s.first).map(|d| (d.max(since + RIGHT_AGE) + delay, At::Stand { marks, since: s.t })),
            _ => None,
        }
    }
    /// Every end the moves reach, with the latest time of each, the loop's move forced once it is due and anybody else's
    /// before it: (applied, frozen, back, a state with no move ever).
    fn ends(&self, delay: i64) -> (Option<i64>, Option<i64>, Option<i64>, usize) {
        let mut seen = std::collections::HashSet::new();
        let mut todo = vec![S { at: At::Stand { marks: 0, since: LATE }, t: LATE, first: -1 }];
        let (mut applied, mut frozen, mut back, mut stuck) = (None, None, None, 0);
        while let Some(s) = todo.pop() {
            if !seen.insert(s) {
                continue;
            }
            let worst = |x: &mut Option<i64>| *x = Some(x.map_or(s.t, |v: i64| v.max(s.t)));
            match s.at {
                At::Applied => worst(&mut applied),
                At::Frozen => worst(&mut frozen),
                At::Back => worst(&mut back),
                _ => {
                    let mut next = self.moves(s);
                    let own = if self.truth() { self.for_it(s, delay) } else { self.against(s, delay) };
                    let due = own.is_some_and(|(d, _)| s.t >= d);
                    if due {
                        next.extend(own.map(|(_, a)| a));
                    }
                    for at in next {
                        let first = if s.first < 0 && matches!(at, At::Point { .. }) { s.t } else { s.first };
                        todo.push(S { at, t: s.t, first });
                    }
                    if !due {
                        // (Nobody waits longer than every wait of the scripts together: a state still open then has no move.)
                        let since = match s.at {
                            At::Stand { since, .. } | At::Point { since, .. } => since,
                            _ => s.t,
                        };
                        if s.t - since > 2_400 + delay {
                            stuck += usize::from(self.moves(s).is_empty());
                        } else {
                            todo.push(S { t: s.t + TICK, ..s });
                        }
                    }
                }
            }
        }
        (applied, frozen, back, stuck)
    }
}

/// Every false statement of one to three prices, each true or false and its source prompt (10 s), late (150 s after the
/// first dispute) or silent, its end true or false: the shortest delay of the watching loop at which some order of moves
/// ends it applied, or frozen (which ends applied, thirty days later).
#[test]
fn a24e_model_a_lie_ends_applied_only_past_these_delays() {
    let sources = [Source::At(100), Source::At(1_500), Source::Silent];
    let mut worst = std::collections::BTreeMap::new();
    let mut n = 0;
    for prices in 1..=3usize {
        for k in 0..6usize.pow(prices as u32) {
            let ps: Vec<_> = (0..prices).map(|i| k / 6usize.pow(i as u32) % 6).map(|x| (x % 2 == 0, sources[x / 2])).collect();
            for end in [true, false] {
                let s = Said { end, prices: ps.clone() };
                if s.truth() {
                    continue;
                }
                n += 1;
                let from = |f: &dyn Fn(&(Option<i64>, Option<i64>, Option<i64>, usize)) -> bool| (0..=1_800 / TICK).map(|d| d * TICK).find(|d| f(&s.ends(*d)));
                let lost = from(&|e| e.0.is_some() || e.1.is_some()).unwrap_or(9_999);
                assert_eq!(s.ends(0).3, 0, "a state with no move: {s:?}");
                let what = if !end { "the end false" } else { "a price false" };
                let spoken = if !end { s.prices.iter().any(|p| p.0 && p.1 != Source::Silent) } else { s.prices.iter().any(|p| !p.0 && p.1 != Source::Silent) };
                let key = (prices, what, spoken);
                let e = worst.entry(key).or_insert((lost, format!("{s:?}")));
                if lost < e.0 {
                    *e = (lost, format!("{s:?}"));
                }
            }
        }
    }
    println!("{n} false statements; (prices, what, a true price spoken / the false one spoken): the least delay that loses, and where");
    for (k, v) in &worst {
        println!("  {k:?}: {} DAA, {}", v.0, v.1);
    }
    assert!(worst.values().all(|v| v.0 >= 300), "a lie ends applied against a loop faster than 300 DAA");
}

/// Every true statement of one to three prices, its sources speaking: against every order of moves of a griefer its
/// stater's loop, `delay` behind, has it applied, never the position back with a bond lost; and by when.
#[test]
fn a24e_model_a_true_statement_is_held_no_longer_than_this() {
    for prices in 1..=3usize {
        for delay in [0, 100, 300, 550, 600] {
            let s = Said { end: true, prices: vec![(true, Source::At(100)); prices] };
            let e = s.ends(delay);
            println!("{prices} price(s), {delay} behind: applied by t0 + {:?}, frozen by {:?}, lapsed {:?}", e.0, e.1, e.2);
            assert_eq!(e.2.is_some(), delay >= 600, "undone by a lapse only where the answer RIGHT comes 600 late");
            assert_eq!(e.3, 0);
        }
    }
}

// ---------------------------------------------------------------- a point nobody can answer

const MAX: i64 = i64::MAX;

fn put(said: &mut [u8], at: usize, v: i64) {
    said[at..at + 8].copy_from_slice(&kpf_protocol::state::sm8(v));
}
fn takes(w: &W, b: &OBuilt) -> bool {
    b.sign(&w.keys).is_ok_and(|sg| kpf_protocol::verify::verify(&sg.tx, &sg.entries).is_ok())
}

/// How a form's points are answered: the point, the verdict, the disputed object and what it says.
type Answer<'a> = &'a dyn Fn(&OLive<Pointed>, &PosWithdraw, i64, bool) -> Vec<OBuilt>;
/// Whether the state script takes the statement saying these words: asked of one no point of which is WRONG, because a
/// side of neither 1 nor 2, or a cut's scale past its bounds, is refused there and nowhere else (decisions 360 to 363).
type Stated<'a> = &'a dyn Fn(&Statement, &[u8]) -> bool;

/// Every number of `said0` at its edges: one at a time beside each cut, and two at a time at the ends of 64 bits, with
/// each row's chain its own or one nobody opens. Points: 0, the end; 2i - 1, row i. No price is asked: a price that is
/// true is what the liar has. Dead: no point is WRONG and one is answered neither way.
fn sweep(w: &W, what: &str, st0: Statement, said0: &[u8], stated: Stated, answer: Answer) {
    let rows = (said0.len() - 116) / 112;
    let edges = [0, 1, -1, SC, -SC, 10 * SC, 1 << 31, 1 << 62, -(1 << 62), MAX - 1, MAX, -MAX, -(MAX / 7)];
    let far = [1 << 62, -(1 << 62), MAX, -MAX];
    let mut fields = vec![0usize, 8, 16, 91, 100, 108];
    fields.extend((0..rows).flat_map(|r| [0, 8, 16, 24, 32, 40].map(|f| 116 + 112 * r + f)));
    let mut all: Vec<Vec<(usize, i64)>> = vec![vec![]];
    for a in &fields {
        for v in edges {
            all.push(vec![(*a, v)]);
        }
    }
    for (i, a) in fields.iter().enumerate() {
        for b in &fields[i + 1..] {
            for v in far {
                for u in far {
                    all.push(vec![(*a, v), (*b, u)]);
                }
            }
        }
    }
    for cut in edges {
        for k in 1..=rows as i64 {
            all.push(vec![(16, 0), (100, k), (108, cut)]);
            for a in &fields {
                for v in [MAX, -MAX] {
                    all.push(vec![(16, 0), (100, k), (108, cut), (*a, v)]);
                }
            }
        }
    }
    let total = all.len();
    let raid = {
        let o = Out { key: true, to: st0.stater_key, value: st0.held - 20_000_000 };
        Outs::of(&[o]).expect("one payment")
    };
    let (mut n, mut unstated, mut dead) = (0usize, 0, vec![]);
    for (x, set) in all.iter().enumerate() {
        // (Which row's chain nobody opens: none, and for the single changes each in its turn.)
        let chains = if set.len() <= 1 { rows + 1 } else { 1 };
        for ch in 0..chains {
            // (The outputs: the stater's own, and the model's where the state script computes them.)
            for outs in if set.len() <= 1 { vec![raid, st0.outs] } else { vec![if x % 2 == 0 { raid } else { st0.outs }] } {
                let mut said = said0.to_vec();
                for (at, v) in set {
                    put(&mut said, *at, *v);
                }
                if ch > 0 {
                    let at = 116 + 112 * (ch - 1) + 48;
                    said[at..at + 32].copy_from_slice(&[7; 32]);
                }
                let Some(tk) = PosWithdraw::read(&said) else { continue };
                n += 1;
                let st = Statement { arg: blake2b(&said), outs, ..st0 };
                let q = OLive { s: Pointed { st, disputer: xk(&w.b), point: 0 }, value: (st.held + 2 * st.bond) as u64, id: Some(Hash::from_bytes(OID)), op: op(w.k()), daa: T0 as u64 + 20 };
                let one = |pt: i64, right: bool| {
                    let q = OLive { s: Pointed { point: if right { pt } else { 0 }, ..q.s }, ..q.clone() };
                    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| answer(&q, &tk, pt, right).iter().any(|b| takes(w, b)))).unwrap_or(false)
                };
                let points: Vec<i64> = (0..=rows as i64).map(|i| if i == 0 { 0 } else { 2 * i - 1 }).collect();
                if points.iter().any(|p| one(*p, false)) {
                    continue;
                }
                let right: Vec<bool> = points.iter().map(|p| one(*p, true)).collect();
                if right.iter().all(|r| *r) {
                    continue;
                }
                if !std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| stated(&st, &said))).unwrap_or(false) {
                    unstated += 1;
                } else {
                    dead.push((set.clone(), ch, outs == raid, right));
                }
            }
        }
    }
    println!("{what}: {total} changes, {n} statements, {unstated} answered neither way and refused where stated, {} with no answer: {:?}", dead.len(), &dead[..dead.len().min(10)]);
    assert!(n > 1_000, "{what}: {n}");
    assert!(dead.is_empty(), "{what}: a statement nobody can answer");
}

/// A row's answer of a futures leg, with or without a holding fee, on 183 bytes.
fn row_183(w: &W, on: &Bilateral, q: &OLive<Pointed>, tk: &PosWithdraw, pt: i64, right: bool) -> Vec<OBuilt> {
    let i = ((pt + 1) / 2) as usize;
    let f = w.coin(&w.f);
    let p = w.payer(&w.f, &f);
    let prev = on.chain_before(i - 1);
    if on.fee_of(i - 1).is_some() {
        tb::bilateral_answer_row_fee(&w.lib, q, on, tk, pt, &prev, &w.script("KpfBiAnswerRowHoldingFee"), xk(&w.f), p, Some(right)).into_iter().map(|b| b.0).collect()
    } else {
        tb::bilateral_answer_row(&w.lib, q, tk, pt, &prev, &on.legs[i - 1], &w.script("KpfStmtAnswerRow"), xk(&w.f), p, Some(right)).into_iter().map(|b| b.0).collect()
    }
}

/// Both margins in the position: two markets; two and a leg with a holding fee. A close, and a part of the second leg.
#[test]
fn a24e_sweep_several_legs_and_fees_of_both_margins() {
    std::panic::set_hook(Box::new(|_| {}));
    let w = world();
    let one = p183(&w).s;
    for (what, more) in [("two markets", vec![(M2, 0)]), ("a fee leg", vec![(M2, 10_000)]), ("three, the last with a fee", vec![(M2, 0), (M3, 10_000)])] {
        let x = with_legs(&one, &more);
        x.check().expect("a position of these legs");
        let prices = vec![P10; x.legs.len()];
        let close = x.leave(SIDE_A, &prices, T0, x.pot()).map(|(s, t, _)| (s, t)).expect("a close");
        let part = x.take_cut(SIDE_A, 0, 2, 5 * SC, &prices, T0, x.pot()).expect("a part");
        for (kind, (st, tk)) in [("a close", close), ("a part", part)] {
            let on = x.bound(st.kind, SIDE_A, T0);
            assert_eq!(on.hash(), st.position);
            let stated = |s: &Statement, said: &[u8]| {
                // (A part's outputs are what its state script computes; the model's are those.)
                let held = x.pot();
                let outs = if st.kind == KIND_POSITION_CLOSE { Some(s.outs) } else { kpf_protocol::bilateral::take_outs_of(&x, i64::from(said[0]), T0, said, &s.stater_key, held).and_then(|b| Outs::read(&b)) };
                let pos = OLive { value: held as u64, s: x.clone(), id: Some(Hash::from_bytes(OID)), op: op(w.k()), daa: 6_000 };
                let f = w.coin(&w.a);
                outs.is_some_and(|outs| tb::bilateral_state(&w.lib, &pos, &w.script("KpfBiState"), &Statement { outs, ..*s }, said, w.payer(&w.a, &f)).is_ok_and(|b| takes(&w, &b)))
            };
            assert!(stated(&st, &tk.said()), "the true one is stated");
            sweep(&w, &format!("183, {what}, {kind}"), st, &tk.said(), &stated, &|q, tk, pt, right| {
                if pt > 0 {
                    return row_183(&w, &on, q, tk, pt, right);
                }
                let f = w.coin(&w.f);
                let cut = st.kind != KIND_POSITION_CLOSE;
                tb::bilateral_answer_by(&w.lib, q, &on, tk, &w.script(if cut { "KpfBiAnswerWithdraw" } else { "KpfBiAnswerClose" }), !cut, xk(&w.f), w.payer(&w.f, &f), right).into_iter().collect()
            });
        }
    }
}

/// A side behind a reserve: one leg, two markets, a leg with a holding fee. The close of the side in the position.
#[test]
fn a24e_sweep_behind_a_reserve() {
    std::panic::set_hook(Box::new(|_| {}));
    let w = world();
    let one = p249(&w);
    for (what, more) in [("one leg", vec![]), ("two markets", vec![(M2, 0)]), ("a fee leg", vec![(M2, 10_000)])] {
        let mut p = one.s.clone();
        if !more.is_empty() {
            p.x = with_legs(&p.x, &more);
        }
        p.check().expect("a position of these legs");
        let prices = vec![P10; p.x.legs.len()];
        let (st, tk, _) = p.ends_by(KIND_POSITION_CLOSE, SIDE_A, &prices, T0, one.value as i64).expect("a close");
        let on = p.bound_by(KIND_POSITION_CLOSE, SIDE_A, T0, &st.stater_key);
        sweep(&w, &format!("249, {what}, a close"), st, &tk.said(), &|_, _| true, &|q, tk, pt, right| {
            let f = w.coin(&w.f);
            let pay = w.payer(&w.f, &f);
            if pt == 0 {
                return eb::answer_close_behind(&w.lib, q, &on, tk, &w.script(on.named("KpfBiAnswerCloseBehind")), xk(&w.f), pay, Some(right)).into_iter().map(|b| b.0).collect();
            }
            let i = ((pt + 1) / 2) as usize;
            if on.x.fee_of(i - 1).is_some() {
                return eb::answer_row_fee_behind(&w.lib, q, &on, tk, pt, &w.script("KpfBiAnswerRowHoldingFee"), xk(&w.f), pay, Some(right)).into_iter().map(|b| b.0).collect();
            }
            tb::bilateral_answer_row(&w.lib, q, tk, pt, &on.x.chain_before(i - 1), &on.x.legs[i - 1], &w.script("KpfStmtAnswerRow"), xk(&w.f), pay, Some(right)).into_iter().map(|b| b.0).collect()
        });
    }
}

/// A token position, both margins in it and one side behind a reserve: the token side's close.
#[test]
fn a24e_sweep_a_token_position() {
    use kpf_protocol::token::{TokenLeg, TokenPosition, NO_SIDS, VAULT_VALUE};
    use kpf_protocol::token_build as tkb;
    std::panic::set_hook(Box::new(|_| {}));
    let w = world();
    let tl = |side: i64| TokenLeg { market: M2, committee: CID, scale: KAS, cap: 2 * KAS, amount: 100 * KAS, side, h: 2_000, vault: [0x77; 32] };
    let two = p183(&w);
    let one = p249(&w);
    let p = &one.s;
    let inside = if p.sid_a == NONE { SIDE_A } else { 3 - SIDE_A };
    let forms = [("183", TokenPosition { x: two.s.clone(), tl: tl(SIDE_A), sids: NO_SIDS }, two.value as i64), ("249", TokenPosition { x: p.x.clone(), tl: tl(inside), sids: [p.sid_a, p.sid_b] }, one.value as i64)];
    for (form, t, held) in forms {
        let (st, tk, _) = t.close(t.tl.side, &[P10], KAS, T0, held + VAULT_VALUE).expect("the token side's close");
        let on = t.bound_by(st.kind, t.tl.side, T0, &st.stater_key);
        sweep(&w, &format!("{form}, a token leg, a close"), st, &tk.said(), &|_, _| true, &|q, tk, pt, right| {
            let f = w.coin(&w.f);
            let pay = || w.payer(&w.f, &f);
            match pt {
                // (The units shown: the model's, none, and every one.)
                0 => [on.answer_u(st.kind, tk, &st.stater_key), 0, on.tl.amount].into_iter().filter_map(|u| tkb::token_answer_close_u(&w.lib, q, &on, tk, &w.script(tkb::close_answer_of(&on)), xk(&w.f), pay(), right, u).ok()).map(|b| b.0).collect(),
                1 => tb::bilateral_answer_row(&w.lib, q, tk, 1, &[0; 32], &on.x.legs[0], &w.script("KpfStmtAnswerRow"), xk(&w.f), pay(), Some(right)).into_iter().map(|b| b.0).collect(),
                _ => tkb::token_answer_point_at(&w.lib, q, &on, tk, &w.script("KpfBiAnswerPriceToken"), None, pt, xk(&w.f), pay(), Some(right)).into_iter().map(|b| b.0).collect(),
            }
        });
    }
}

/// One price, true and spoken of, and a false end: A closes at 10, the committee's price, and pays itself 39.5 of the 40
/// KAS. It disputes that price itself and answers it RIGHT 1,200 DAA later. The statement then takes no dispute at any
/// point, and is applied 600 DAA on. So the other side has one window of 1,200 DAA for its answer WRONG, and no second
/// dispute where that is missed.
#[test]
fn a24e_1_a_false_end_behind_a_true_price_has_one_window() {
    let w = world();
    let pos = p183(&w);
    let (st, tk, _) = pos.s.leave(SIDE_A, &[P10], T0, pos.value as i64).expect("A's close");
    let outs = Outs::of(&[Out { key: true, to: xk(&w.a), value: 3_950_000_000 }, Out { key: true, to: xk(&w.b), value: 50_000_000 }]).unwrap();
    let st = Statement { outs, ..st };
    let f = w.coin(&w.a);
    let s = nth(&w.ok("stated", &tb::bilateral_state(&w.lib, &pos, &w.script("KpfBiState"), &st, &tk.said(), w.payer(&w.a, &f)).expect("built")), 0, st, T0 as u64 + 10);
    let on = pos.s.bound(KIND_POSITION_CLOSE, SIDE_A, T0);
    let f = w.coin(&w.a);
    let (b, q) = thb::point_dispute_said(&w.lib, &s, Some(&tk.said()), &w.script("KpfStmtDisputePoint"), xk(&w.a), 2, &[], w.payer(&w.a, &f)).expect("the dispute");
    let q = nth(&w.ok("A disputes its true price", &b), 0, q, T0 as u64 + 12);
    // (Within it, the end is WRONG at any age: what the other side has to land.)
    let f = w.coin(&w.b);
    let b = tb::bilateral_answer_by(&w.lib, &q, &on, &tk, &w.script("KpfBiAnswerClose"), true, xk(&w.b), w.payer(&w.b, &f), false).expect("the end WRONG");
    w.ok("the end WRONG within the window", &b);
    let c = w.cited(P10);
    let f = w.coin(&w.a);
    let (b, right) = tb::bilateral_answer_price_at(&w.lib, &q, &on, &tk, &w.script("KpfBiAnswerPrice"), (&w.script("KpfPriceCite"), &c), 2, xk(&w.a), w.payer(&w.a, &f), None).expect("the price");
    assert!(right);
    let again = nth(&w.ok("A's price RIGHT at 1,200", &b), 0, q.s.stood(), q.daa + RIGHT_AGE as u64);
    for point in 0..=14 {
        let f = w.coin(&w.b);
        let (b, _) = thb::point_dispute_as(&w.lib, &again, Some(&tk.said()), &w.script("KpfStmtDisputePoint"), xk(&w.b), point, &[], w.payer(&w.b, &f)).expect("built");
        w.refused("a dispute of what stands again", &b);
    }
    let f = w.coin(&w.f);
    let sg = w.ok("applied", &thb::stated_apply(&w.lib, &again, &w.script("KpfStmtApply"), w.payer(&w.f, &f)).expect("the apply"));
    assert!(paid_to(&sg, &xk(&w.a)) >= 3_950_000_000 && paid_to(&sg, &xk(&w.b)) == 50_000_000, "A has all but 0.5 KAS");
}
