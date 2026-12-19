//! The sort on the live forms, step S1 (docs/DESIGN-SORT-LIVE.md, 12.2, 12.9 and "As built, S1"): `KpfBiOut` at the
//! engine (`kpf_protocol::verify`), each transaction from the tool's builder (`sort::bilateral_out`), or from what the
//! script would write (`sort::out_written`) where a test forges what no builder writes. K is the participant in the
//! middle, X and Y the stayers; P the position re-paired whole, Q the other, R the position of X and Y, Q' what stays of Q.
//!
//! - `out_example_of_2_1`: the paper's example to the sompi, of equal sizes and with Q of 25 units (split): R, Q', K's
//!   pay, the coins before and after. Refused as first written (the asks as amounts), taken as corrected (12.3).
//! - `out_each_rule_at_its_edge`: the pot rule (i) and (ii), the asks against each stayer's floor at its own entry, the least, each a
//!   sompi short refused and exact passed; a piece below the least passed with Y's signature; equal sizes take no least;
//!   K's top-up of Y's margin taken.
//! - `out_refusals`: every refusal of 2.6, at the model and at the engine.
//! - `out_writes_and_copies`: what R and Q' write, each field a unit off refused: the births (BIRTH rule 5: a byte off of
//!   each), the times, the margins, the asks, the count and the mark, the position cooldown, the units left.
//! - `out_diff_both_ways_and_k_pays`: `diff` both signs and every letter of K; where K's pay falls below nothing its own
//!   coin pays it.
//! - `out_rest_and_cooldowns`: the rest a DAA short; R's and Q''s position cooldown as a merge writes it; a stranger's
//!   merge of R refused within two max delays of its landing and taken at them; Q' keeps Q's count and mark.
//! - `out_tickets_follow`: X's ticket's `h` on P is the same on R, Y's on Q the same on R and on Q', K's on Q the same on
//!   Q' (`exit::hu_183`), where each side keeps its letter; Y's ends where its letter changes.
//! - `out_four_copies`: `library copy` writes three more copies of `KpfBiOut`; two outs of two middles on two copies are
//!   taken side by side; two on one copy spend one outpoint.
//! - `out_random_at_41_prices`: 10,000 random pairs at the model, every out it takes checked at 41 prices with the least
//!   payment in (each stayer short by less than 0.1 KAS a position, the split stayer by less than 0.2 over its two, K
//!   above its lines' worth by less than 0.1); 400 at the engine, which takes exactly what the model takes.
//! - `out_sizes_stacks_and_genesis`: `KpfBiOut`'s bytes and the deepest stack over every path of this file pinned (of
//!   244; the project's budget 230), an out's bytes and masses, and the genesis of the live library with it.
//! - Review IR21 (`docs/audit/REVIEW-IR21-sort-out.md`): `ir21_1_y_held_to_its_floor_at_its_own_entry` (Y held to an ask at
//!   P's entry, which K chooses: refused, exact at Y's floor at Q's entry), `ir21_2_the_out_waits_the_middles_side_times`
//!   (K's side time in P or in Q a DAA ahead refused, at it taken), `ir21_what_holds` (P named twice, the third place, the
//!   slot's length, the copy's fee, Q under another id, Q' before R, the pieces at a k above 1) and
//!   `ir21_random_far_and_extreme` (entries within half the price, margins to 30 %, asks to 10 %, sizes to 4 x 10^9, top-ups:
//!   the least payment the most a stayer loses at 41 prices; the engine as the model).
//! - The merge of token collateral (step T1) with the sort: `a_token_position_is_never_sorted_merged_or_netted` (a token
//!   position at P or at Q of an out, or in a merge or a net by nobody, refused at the script where its plain twin is taken).

use std::cell::RefCell;
use std::collections::HashMap;

use kaspa_consensus_core::tx::{TransactionId, TransactionOutpoint};
use kaspa_consensus_core::Hash;
use kpf_protocol::bilateral::*;
use kpf_protocol::bilateral_build::{self as tb, bilateral_lib_genesis, bilateral_lib_names, bilateral_lib_scripts};
use kpf_protocol::cmarket::CMarket;
use kpf_protocol::cross::{XTerms, SIDE_A, SIDE_B};
use kpf_protocol::exit;
use kpf_protocol::oracle_build::{OBuilt, OLive, OPlan, OSigned};
use kpf_protocol::sort::{self, Out, OutSigns};
use kpf_protocol::state::{LONG, SHORT};
use kpf_protocol::thin_build::{hash_spk, LibScript, Payer};
use kpf_protocol::tx::{bv, KeySet, KeyUtxo, MIN_FEE_RATE};
use secp256k1::{Keypair, Secp256k1, SecretKey};

mod stack;

const KAS: i64 = 100_000_000;
const SC: i64 = 100_000_000;
/// 10 KAS a unit.
const P10: i64 = 1_000_000_000;
/// Where the positions land.
const LANDED: u64 = 6_000;

fn kp(seed: u8) -> Keypair {
    Keypair::from_secret_key(&Secp256k1::new(), &SecretKey::from_slice(&[seed; 32]).expect("a secret key"))
}
fn xk(k: &Keypair) -> [u8; 32] {
    k.x_only_public_key().0.serialize()
}
fn op(n: u32) -> TransactionOutpoint {
    let mut b = [0u8; 32];
    b[..4].copy_from_slice(&n.to_le_bytes());
    b[31] = 0x5a;
    TransactionOutpoint { transaction_id: TransactionId::from_bytes(b), index: 0 }
}
fn fund_at(key: [u8; 32], n: u32, daa: u64) -> KeyUtxo {
    KeyUtxo { outpoint: op(10_000 + n), amount: 1_000 * KAS as u64, daa, key }
}

fn terms() -> XTerms {
    XTerms { term: 6_048_000, mmr_bps: 500, g_bps: 50, liq_fee_bps: 50, keeper_fee_min: 10_000_000, carrier: 20_000_000, idle_daa: 864_000, grace_daa: 100, late_daa: 100, quiet_daa: 20 }
}

struct W {
    /// K, X and Y, and three more keys for a second middle.
    k: Keypair,
    x: Keypair,
    y: Keypair,
    k2: Keypair,
    x2: Keypair,
    y2: Keypair,
    f: Keypair,
    keys: KeySet,
    lib: [u8; 32],
    genesis: kaspa_consensus_core::tx::Transaction,
    scripts: Vec<LibScript>,
    oid: Hash,
    m1: CMarket,
    m2: CMarket,
    /// The deepest stack each script input asked, over every transaction a test ran (where `measure`: the random test
    /// runs at the engine without the log, which is slow).
    most: RefCell<HashMap<String, usize>>,
    measure: std::cell::Cell<bool>,
}

fn world() -> W {
    let (k, x, y, k2, x2, y2, f) = (kp(1), kp(2), kp(3), kp(4), kp(5), kp(6), kp(9));
    let mut keys = KeySet::new();
    for z in [&k, &x, &y, &k2, &x2, &y2, &f] {
        keys.add_keypair(*z);
    }
    let cid = Hash::from_bytes([0x53; 32]);
    let m1 = CMarket::testnet(cid.as_bytes(), [0xc0; 32]);
    let m2 = CMarket::testnet(cid.as_bytes(), [0xc7; 32]);
    let funds = vec![KeyUtxo { amount: 2_000 * KAS as u64, ..fund_at(xk(&f), 1, LANDED) }];
    let (g, lib) = bilateral_lib_genesis(1, 11 * KAS as u64, None, Payer { funds: &funds, change_to: xk(&f), rate: MIN_FEE_RATE }).expect("genesis");
    let gs = g.sign(&keys).expect("genesis signed");
    let scripts = bilateral_lib_scripts(&gs.tx, LANDED);
    W { k, x, y, k2, x2, y2, f, keys, lib, genesis: gs.tx, scripts, oid: Hash::from_bytes([0x52; 32]), m1, m2, most: RefCell::new(HashMap::new()), measure: std::cell::Cell::new(true) }
}

impl W {
    fn script(&self, name: &str) -> LibScript {
        self.scripts.iter().find(|s| s.s == name).cloned().unwrap_or_else(|| panic!("{name}"))
    }
    fn tpl(&self, m: &CMarket) -> BilateralTerms {
        BilateralTerms { t: terms(), market: m.id(), committee: m.committee_id, scale: SC, price_max: m.p.price_max, dispute_period: 600, bond_bps: 1_000 }
    }
    /// The position a match writes of `long` long at `x` against `short`, marked or not, with `units` (of the scale SC)
    /// written into its leg (an order holds 20 whole units at the most; the margins and asks each test writes).
    fn matched(&self, m: &CMarket, long: &[u8; 32], short: &[u8; 32], units: i64, x: i64, marked: bool) -> Bilateral {
        let t = self.tpl(m);
        let l = BilateralOrder { tpl: t.hash(), owner: *long, direction: BilateralOrder::way_of(LONG, marked), left: SC, price: x, margin: 20 * KAS, tip: 0, counter_margin: 0, margin_cap: 0, min_fill: 0, expiry: 0, fee: 0, first: 0, seed: [0; 8] };
        let s = BilateralOrder { owner: *short, direction: BilateralOrder::way_of(SHORT, marked), ..l };
        let mut x = bilateral_match(&t, &l, 20 * KAS, &s, 20 * KAS, SC, x).expect("the model's match").position;
        x.legs[0].size = units;
        x
    }
    fn live(&self, x: &Bilateral, held: i64, daa: u64, n: u32) -> OLive<Bilateral> {
        OLive { s: x.clone(), value: held as u64, id: Some(self.oid), op: op(n), daa }
    }
    fn at(&self, x: &Bilateral, n: u32) -> OLive<Bilateral> {
        self.live(x, x.pot(), LANDED, n)
    }
    fn payer<'a>(&self, who: &[u8; 32], funds: &'a [KeyUtxo]) -> Payer<'a> {
        Payer { funds, change_to: *who, rate: MIN_FEE_RATE }
    }
    /// The out of `p` and `q` by the tool's builder, K's coin of 1,000 KAS paying.
    fn out(&self, p: &OLive<Bilateral>, q: &OLive<Bilateral>, signs: OutSigns, n: u32) -> kpf_protocol::error::Result<(OBuilt, Out)> {
        let k = sort::middle_of(&p.s, &q.s).map(|m| m.k).unwrap_or(xk(&self.k));
        sort::bilateral_out(&self.lib, p, q, &self.script("KpfBiOut"), signs, 0, self.payer(&k, &[fund_at(k, n, LANDED)]))
    }
    /// The out of `p` and `q` as `o` writes it (a forgery), at the lock time `lock`.
    fn out_as(&self, p: &OLive<Bilateral>, q: &OLive<Bilateral>, o: &Out, signs: OutSigns, lock: i64, n: u32) -> OBuilt {
        let k = o.middle.k;
        sort::bilateral_out_as(&self.lib, p, q, &self.script("KpfBiOut"), o, signs, lock, self.payer(&k, &[fund_at(k, n, LANDED)])).expect("built")
    }
}

/// Why a transaction is refused: the builder, or the engine (the inputs that fail, the transaction-level errors).
#[derive(Debug)]
enum No {
    Builder(String),
    Engine(Vec<usize>, Vec<String>),
}

fn run(w: &W, b: &OBuilt) -> Result<OSigned, No> {
    let sg = b.sign(&w.keys).map_err(|e| No::Builder(e.to_string()))?;
    let v = kpf_protocol::verify::verify(&sg.tx, &sg.entries);
    if v.is_ok() {
        for (i, l) in b.input_labels.iter().enumerate().filter(|_| w.measure.get()) {
            if l.starts_with("Kpf") && l != "KpfObject" {
                let (_, d) = stack::deepest_at(&sg, i);
                let mut m = w.most.borrow_mut();
                let e = m.entry(l.clone()).or_insert(0);
                *e = (*e).max(d);
            }
        }
        Ok(sg)
    } else {
        Err(No::Engine((0..sg.tx.inputs.len()).filter(|i| !v.input_ok(*i)).collect(), v.tx_errors.clone()))
    }
}
fn ok(w: &W, what: &str, b: &OBuilt) -> OSigned {
    run(w, b).unwrap_or_else(|e| panic!("{what}: {e:?}"))
}
fn accepted(w: &W, b: &OBuilt) -> bool {
    run(w, b).is_ok()
}
/// The engine refuses it at input `i` (2: the script of the out), for no reason that is no script's.
fn refused_at(w: &W, what: &str, b: &OBuilt, i: usize) {
    match run(w, b) {
        Err(No::Engine(inputs, tx)) => {
            let other: Vec<&String> = tx.iter().filter(|e| !e.starts_with("mass exceeds block limits")).collect();
            assert!(other.is_empty() && inputs.contains(&i), "{what}: refused, but at {inputs:?} {tx:?}");
        }
        Err(No::Builder(m)) => panic!("{what}: the builder, not the engine, refused it: {m}"),
        Ok(_) => panic!("{what}: ACCEPTED"),
    }
}
fn set_spk(w: &W, b: &OBuilt, i: usize, h: &[u8; 32]) -> OBuilt {
    let mut c = b.clone();
    c.tx.outputs[i].script_public_key = hash_spk(&w.lib, h);
    c
}
fn with_arg(b: &OBuilt, input: usize, i: usize, a: kpf_protocol::tx::Arg) -> OBuilt {
    let mut c = b.clone();
    match &mut c.plans[input] {
        OPlan::Contract { args, .. } => args[i] = a,
        _ => panic!("input {input} is not a script"),
    }
    c
}
fn shown(x: &OLive<Bilateral>) -> Shown<'_> {
    sort::shown(x)
}

/// One pair of positions of K, by numbers: K long in P (else short), K's letter in P and in Q (A or B: a position
/// written turned where the match would put K at the other letter), the units and entries, the four margins, the four
/// asks (X's of K, K's of X, Y's of K, K's of Y), the marks.
#[derive(Clone, Copy, Debug)]
struct Case {
    long_in_p: bool,
    kp: i64,
    kq: i64,
    up: i64,
    uq: i64,
    ep: i64,
    eq: i64,
    mkp: i64,
    mx: i64,
    mkq: i64,
    my: i64,
    ax: i64,
    bx: i64,
    ay: i64,
    by: i64,
    mark_p: bool,
    mark_q: bool,
}

/// 2.1's example: K long 10 at 10.00 against X (K 5.6 KAS, X 10) and short 10 at 10.02 against Y (K 5.6, Y 10), every ask
/// the maintenance of its notional.
fn example() -> Case {
    Case { long_in_p: true, kp: SIDE_A, kq: SIDE_B, up: 10 * SC, uq: 10 * SC, ep: P10, eq: P10 + P10 / 500, mkp: 560_000_000, mx: 10 * KAS, mkq: 560_000_000, my: 10 * KAS, ax: 5 * KAS, bx: 5 * KAS, ay: 501_000_000, by: 501_000_000, mark_p: true, mark_q: true }
}

/// Sets `key`'s margin and ask in `x`.
fn set_side(x: &mut Bilateral, key: &[u8; 32], margin: i64, ask: i64) {
    if x.a_key == *key {
        x.a_margin = margin;
        x.a_counter_margin = ask;
    } else {
        assert_eq!(x.b_key, *key);
        x.b_margin = margin;
        x.b_counter_margin = ask;
    }
}

/// P and Q of the case, between the keys `k`, `x` and `y`, with births of their own.
fn pq_of(w: &W, c: &Case, k: &[u8; 32], x: &[u8; 32], y: &[u8; 32]) -> (Bilateral, Bilateral) {
    let m = &w.m1;
    let mut p = if c.long_in_p { w.matched(m, k, x, c.up, c.ep, c.mark_p) } else { w.matched(m, x, k, c.up, c.ep, c.mark_p) };
    let mut q = if c.long_in_p { w.matched(m, y, k, c.uq, c.eq, c.mark_q) } else { w.matched(m, k, y, c.uq, c.eq, c.mark_q) };
    if (p.a_key == *k) != (c.kp == SIDE_A) {
        p = p.turned();
    }
    if (q.a_key == *k) != (c.kq == SIDE_A) {
        q = q.turned();
    }
    set_side(&mut p, k, c.mkp, c.bx);
    set_side(&mut p, x, c.mx, c.ax);
    set_side(&mut q, k, c.mkq, c.by);
    set_side(&mut q, y, c.my, c.ay);
    p.birth = [[0x11; 8], [0x12; 8]];
    q.birth = [[0x21; 8], [0x22; 8]];
    (p, q)
}
fn pq(w: &W, c: &Case) -> (Bilateral, Bilateral) {
    pq_of(w, c, &xk(&w.k), &xk(&w.x), &xk(&w.y))
}

/// The engine takes the out of the case where the model does, and refuses at the script, with what it would write,
/// where the model does not; the model's reason holds `why`.
fn edge(w: &W, what: &str, c: &Case, signs: OutSigns, why: &str, n: u32) {
    let (p, q) = pq(w, c);
    let (lp, lq) = (w.at(&p, n), w.at(&q, n + 1));
    let lock = sort::out_lock(&lp, &lq);
    match sort::out_refusal(&shown(&lp), &shown(&lq), lock, signs, 0) {
        None => {
            assert!(why.is_empty(), "{what}: the model takes it, and should refuse it ({why})");
            let (b, _) = w.out(&lp, &lq, signs, n + 2).expect("an out");
            ok(w, what, &b);
        }
        Some(m) => {
            assert!(!why.is_empty() && m.contains(why), "{what}: the model refuses it for `{m}`, not `{why}`");
            let o = sort::out_written(&shown(&lp), &shown(&lq), 0).expect("what it would write");
            refused_at(w, what, &w.out_as(&lp, &lq, &o, signs, lock, n + 2), 2);
        }
    }
}

// ============================================================================ the paper's example

#[test]
fn out_example_of_2_1() {
    let w = world();
    let (k, x, y) = (xk(&w.k), xk(&w.x), xk(&w.y));
    // Equal sizes.
    let c = example();
    let (p, q) = pq(&w, &c);
    assert_eq!((p.a_key, p.b_key, q.a_key, q.b_key), (k, x, y, k), "K long in P at A, short in Q at B");
    let (lp, lq) = (w.at(&p, 100), w.at(&q, 101));
    let (b, o) = w.out(&lp, &lq, OutSigns::default(), 102).expect("the out");
    let sg = ok(&w, "2.1's out", &b);
    assert_eq!(o.diff, 20_000_000, "diff 0.2 KAS");
    assert_eq!((o.r.a_key, o.r.b_key), (y, x), "R: Y at K's letter, X at its own");
    assert_eq!((o.r.a_margin, o.r.b_margin), (980_000_000, 10 * KAS), "Y 9.8, X 10");
    assert_eq!((o.r.a_counter_margin, o.r.b_counter_margin), (501_000_000, 5 * KAS), "Y's ask of X its ask of K; X's carried");
    assert_eq!(o.r.legs, p.legs, "R keeps P's leg");
    assert_eq!(o.r.birth, [q.birth[0], p.birth[1]], "R: Y's birth from Q, X's from P");
    assert!(o.rest.is_none());
    assert_eq!(o.pay, 1_140_000_000, "K is paid 11.4");
    assert_eq!(o.r_value + o.pay, 3_120_000_000, "the coins: 31.2 before and after");
    assert_eq!(sg.tx.outputs[0].value as i64, o.r_value);
    assert_eq!(sg.tx.outputs[0].script_public_key, hash_spk(&w.lib, &o.r.hash()));
    // K's change holds its pay less the fee: K's coin of 1,000 KAS and 11.4 more.
    let change = sg.tx.outputs[1].value as i64;
    assert_eq!(change, 1_000 * KAS + o.pay - sg.fee as i64 - 200_000, "K's change: its coin, its pay, less the fee and the copy's 0.002");
    println!("2.1: R {} KAS (Y 9.8, X 10), K paid 11.4, the fee {} sompi, {} bytes", o.r_value as f64 / 1e8, sg.fee, sg.mass.size);
    // The asks as first written (12.3): Y's ask 5.01 above K's of X, 5.00, refused; as corrected, the floor at R's entry
    // (5.5) is above both.
    assert_eq!(sort::out_floor(&p), 550_000_000);
    assert!(501_000_000 > c.bx, "as first written, 5.01 > 5.00 refused this example");
    // Q of 25 units: Y 25 and K 14; the piece Y 10 and K 5.6; Q' K short 15 at 10.02 against Y, Y 15, K 8.4; the asks
    // 12.525 each, the piece's 5.01 rounded up, the rest's 7.515.
    let c25 = Case { uq: 25 * SC, my: 25 * KAS, mkq: 14 * KAS, ay: 1_252_500_000, by: 1_252_500_000, ..c };
    let (p, q) = pq(&w, &c25);
    let (lp, lq) = (w.at(&p, 110), w.at(&q, 111));
    let (b, o) = w.out(&lp, &lq, OutSigns::default(), 112).expect("the split out");
    let sg = ok(&w, "2.1's out with Q of 25", &b);
    let rest = o.rest.clone().expect("Q'");
    assert_eq!((o.r.a_margin, o.r.b_margin, o.r.a_counter_margin), (980_000_000, 10 * KAS, 501_000_000));
    assert_eq!(rest.legs[0].size, 15 * SC);
    assert_eq!((rest.a_key, rest.b_key), (y, k));
    assert_eq!((rest.a_margin, rest.b_margin), (15 * KAS, 840_000_000), "Q': Y 15, K 8.4");
    assert_eq!((rest.a_counter_margin, rest.b_counter_margin), (751_500_000, 751_500_000), "the rest's asks the whole less the piece's");
    assert_eq!(rest.birth, q.birth, "Q' keeps Q's births");
    assert_eq!((rest.a_cooldown, rest.b_cooldown, rest.count), (q.a_cooldown, q.b_cooldown, q.count));
    assert_eq!(o.pay, 1_140_000_000, "K is paid 11.4");
    assert_eq!(o.r_value + o.rest_value + o.pay, 5_460_000_000, "the coins: 54.6 before and after (R 19.8, Q' 23.4, K 11.4)");
    assert_eq!(sg.tx.outputs[1].script_public_key, hash_spk(&w.lib, &rest.hash()));
    assert_eq!(sg.tx.outputs[1].value as i64, o.rest_value);
}

// ============================================================================ each rule at its edge

#[test]
fn out_each_rule_at_its_edge() {
    let w = world();
    let c = example();
    let none = OutSigns::default();
    // (i): Y's margin in R, its piece less diff (0.2 KAS), at least K's margin in P.
    edge(&w, "(i) exact", &Case { my: c.mkp + 20_000_000, ..c }, none, "", 200);
    edge(&w, "(i) a sompi short", &Case { my: c.mkp + 20_000_000 - 1, ..c }, none, "pot rule (i)", 210);
    // (ii): X's margin less diff at least K's margin on the piece of Q.
    edge(&w, "(ii) exact", &Case { mx: c.mkq + 20_000_000, ..c }, none, "", 220);
    edge(&w, "(ii) a sompi short", &Case { mx: c.mkq + 20_000_000 - 1, ..c }, none, "pot rule (ii)", 230);
    // (ii) with a split: K's piece rounded up (K 14 KAS of 25 units: 5.6 on 10).
    let c25 = Case { uq: 25 * SC, my: 25 * KAS, mkq: 14 * KAS + 1, ay: 1_252_500_000, by: 1_252_500_000, ..c };
    let piece_k = sort::piece(14 * KAS + 1, 10 * SC, 25 * SC, true);
    assert_eq!(piece_k, 560_000_001, "rounded up");
    edge(&w, "(ii) split exact", &Case { mx: piece_k + 20_000_000, ..c25 }, none, "", 240);
    edge(&w, "(ii) split a sompi short", &Case { mx: piece_k + 20_000_000 - 1, ..c25 }, none, "pot rule (ii)", 250);
    // The asks against each stayer's floor at its own entry (review IR21-1): X's ask at max(K's of Y, Y's floor at Q's
    // entry, 5.511 KAS); Y's ask on the piece at max(K's of X, X's floor at P's entry, R's, 5.5 KAS).
    assert_eq!(sort::out_floor_y(&pq(&w, &c).0, &pq(&w, &c).1), 551_100_000);
    edge(&w, "X's ask at Y's floor", &Case { ax: 551_100_000, ..c }, none, "", 260);
    edge(&w, "X's ask a sompi above Y's floor", &Case { ax: 551_100_001, ..c }, none, "the asks: X's ask", 270);
    edge(&w, "X's ask at K's of Y", &Case { ax: 6 * KAS, by: 6 * KAS, ay: 5 * KAS, ..c }, none, "", 280);
    edge(&w, "X's ask a sompi above K's of Y", &Case { ax: 6 * KAS + 1, by: 6 * KAS, ay: 5 * KAS, ..c }, none, "the asks: X's ask", 290);
    edge(&w, "Y's ask at the floor", &Case { ay: 550_000_000, ..c }, none, "", 300);
    edge(&w, "Y's ask a sompi above the floor", &Case { ay: 550_000_001, ..c }, none, "the asks: Y's ask", 310);
    edge(&w, "Y's ask at K's of X", &Case { ay: 6 * KAS, bx: 6 * KAS, ..c }, none, "", 320);
    edge(&w, "Y's ask a sompi above K's of X", &Case { ay: 6 * KAS + 1, bx: 6 * KAS, ..c }, none, "the asks: Y's ask", 330);
    // Y's ask of a split rounded up: 12.525 KAS of 25 units is 5.01 on 10; one sompi more is 5.01 and one.
    edge(&w, "Y's split ask at the floor", &Case { ay: 1_375_000_000, ..c25.with_mkq(14 * KAS) }, none, "", 340);
    edge(&w, "Y's split ask a sompi above the floor", &Case { ay: 1_375_000_001, ..c25.with_mkq(14 * KAS) }, none, "the asks: Y's ask", 350);
    // The least: Q of 25 split, Y's margin in Q' (its rest, 15/25 of it) at 1 KAS exactly and a sompi short; Y's in R the
    // same.
    let thin = Case { uq: 25 * SC, mkq: 14 * KAS, ay: 1_252_500_000, by: 1_252_500_000, ..c };
    // Y's rest is my - floor(my 10/25): at my = 5/3 KAS (166,666,667 sompi) the rest is 100,000,001; at 166,666,666 it is
    // 100,000,000; the piece 66,666,666 and 66,666,667 less diff: Y's margin in R is under the least and under (i) there.
    // So the least is shown on Q' with Y's margin in R lifted by K's top-up, and on R with a rich Q'.
    let y_rest = |my: i64| my - sort::piece(my, 10 * SC, 25 * SC, false);
    assert_eq!(y_rest(166_666_667), 100_000_001);
    edge(&w, "Y's margin in R below the least, unsigned", &Case { my: 25 * KAS, mkp: 50_000_000, mx: 10 * KAS, ..thin }.with_my_piece(100_000_000 - 1 + 20_000_000), none, "the least", 360);
    edge(&w, "Y's margin in R at the least, unsigned", &Case { my: 25 * KAS, mkp: 50_000_000, ..thin }.with_my_piece(100_000_000 + 20_000_000), none, "", 370);
    edge(&w, "Y's margin in R below the least, signed by Y", &Case { my: 25 * KAS, mkp: 50_000_000, ..thin }.with_my_piece(100_000_000 - 1 + 20_000_000), OutSigns { x: false, y: true }, "", 380);
    // Equal sizes take no least: Y's margin in R of 0.6 KAS.
    edge(&w, "equal sizes, Y's margin in R below 1 KAS", &Case { my: 80_000_000, mkp: 50_000_000, ..c }, none, "", 390);
    // Q' below the least: Y's rest under 1 KAS, its piece rich enough.
    let qrest = Case { up: 20 * SC, uq: 21 * SC, mkq: 14 * KAS, mkp: 5 * KAS, mx: 20 * KAS, ay: KAS, by: KAS, ax: KAS, bx: KAS, ..c };
    fn y_rest21(my: i64) -> i64 {
        my - sort::piece(my, 20 * SC, 21 * SC, false)
    }
    // Y's rest of 21 units is my / 21 rounded up: my = 21 KAS leaves 1 KAS, a sompi less leaves 1 KAS less a sompi.
    assert_eq!(y_rest21(21 * KAS), KAS);
    assert_eq!(y_rest21(21 * KAS - 21), KAS - 1);
    edge(&w, "Y's margin in Q' at the least", &Case { my: 21 * KAS, ..qrest }, none, "", 400);
    edge(&w, "Y's margin in Q' below the least", &Case { my: 21 * KAS - 21, ..qrest }, none, "the least", 410);
    edge(&w, "Y's margin in Q' below the least, signed by Y", &Case { my: 21 * KAS - 21, ..qrest }, OutSigns { x: false, y: true }, "", 420);
    // K's top-up of Y's margin in R (the script reads it from what R holds): (i) failing by 0.1 KAS is met by K's 0.1 KAS.
    let short = Case { my: c.mkp + 20_000_000 - 10_000_000, ..c };
    let (p, q) = pq(&w, &short);
    let (lp, lq) = (w.at(&p, 430), w.at(&q, 431));
    let lock = sort::out_lock(&lp, &lq);
    assert!(sort::out(&shown(&lp), &shown(&lq), lock, none, 9_999_999).is_err());
    let o = sort::out(&shown(&lp), &shown(&lq), lock, none, 10_000_000).expect("topped up");
    ok(&w, "K's top-up of Y's margin", &w.out_as(&lp, &lq, &o, none, lock, 432));
    let o2 = sort::out_written(&shown(&lp), &shown(&lq), 9_999_999).expect("written");
    refused_at(&w, "K's top-up a sompi short", &w.out_as(&lp, &lq, &o2, none, lock, 433), 2);
}

impl Case {
    fn with_mkq(self, mkq: i64) -> Case {
        Case { mkq, ..self }
    }
    /// Y's margin `my` such that its piece of Q (u of uq units) is `piece`, the least such.
    fn with_my_piece(self, piece: i64) -> Case {
        let my = (0..=self.uq / SC * 2).map(|d| (piece * self.uq + self.up - 1) / self.up + d - self.uq / SC).find(|m| sort::piece(*m, self.up, self.uq, false) == piece).expect("a margin of that piece");
        Case { my: my.max(0), ..self }
    }
}

// ============================================================================ the refusals of 2.6

#[test]
fn out_refusals() {
    let w = world();
    let c = example();
    let none = OutSigns::default();
    let (k, x, y) = (xk(&w.k), xk(&w.x), xk(&w.y));
    let (p, q) = pq(&w, &c);
    let (lp, lq) = (w.at(&p, 500), w.at(&q, 501));
    assert_eq!(sort::out_lock(&lp, &lq), LANDED as i64 + sort::REST_DAA);
    let (good, o) = w.out(&lp, &lq, none, 502).expect("an out");
    ok(&w, "the out refusals start from", &good);
    let model = |a: &OLive<Bilateral>, b: &OLive<Bilateral>| sort::out_refusal(&shown(a), &shown(b), sort::out_lock(a, b), none, 0);
    let forged = |a: &OLive<Bilateral>, b: &OLive<Bilateral>, n: u32| {
        let mut o = sort::out_written(&shown(a), &shown(b), 0).unwrap_or_else(|_| o.clone());
        // (What a refused out would hold, where its numbers are past any coin: the script refuses it before it reads it.)
        let sane = |v: i64| if (0..=1_000_000 * KAS).contains(&v) { v } else { 10 * KAS };
        (o.r_value, o.rest_value) = (sane(o.r_value), sane(o.rest_value));
        w.out_as(a, b, &o, none, sort::out_lock(a, b), n)
    };
    let refuse = |what: &str, a: &Bilateral, b: &Bilateral, why: &str, n: u32| {
        let (la, lb) = (w.at(a, n), w.at(b, n + 1));
        let m = model(&la, &lb).unwrap_or_else(|| panic!("{what}: the model takes it"));
        assert!(m.contains(why), "{what}: `{m}`");
        refused_at(&w, what, &forged(&la, &lb, n + 2), 2);
    };
    // Two legs (a merge of two): not one leg.
    let p2 = Bilateral::merge(&shown(&lp), &shown(&w.at(&p, 503)), 7_000, true).expect("two legs");
    {
        let la = w.at(&p2, 504);
        let m = model(&la, &lq).expect("refused");
        assert!(m.contains("one leg"), "{m}");
        let o2 = Out { r: o.r.clone(), ..o.clone() };
        // (The script is shown one leg of 111 bytes: a position of two is a state no leg hashes to.)
        refused_at(&w, "two legs", &w.out_as(&la, &lq, &o2, none, sort::out_lock(&la, &lq), 505), 2);
    }
    // The flag of a holding fee in the count.
    refuse("the fee flag in P's count", &Bilateral { count: 1 + 2 * MARK, ..p.clone() }, &q, "no flag", 510);
    // The periods differ.
    refuse("the dispute period differs", &Bilateral { dispute_period: 700, ..p.clone() }, &q, "dispute period", 520);
    // The leg's head differs: another market.
    let mut qm = q.clone();
    qm.legs[0].market = w.m2.id();
    refuse("another market", &p, &qm, "one market", 530);
    let mut ql = q.clone();
    ql.legs[0].price_max -= 1;
    refuse("another limit", &p, &ql, "one market", 540);
    // K not one side of each: Q between X's other counterparty Y and a fourth key.
    let mut q4 = q.clone();
    q4.b_key = xk(&w.k2);
    refuse("no key shared", &p, &q4, "share one key", 550);
    // X is Y.
    let mut qx = q.clone();
    qx.a_key = x;
    refuse("X is Y", &p, &qx, "share one key", 560);
    // K long in both.
    let mut qd = q.clone();
    qd.legs[0].dir = SHORT;
    refuse("K long in both", &p, &qd, "long in one and short", 570);
    // P larger than Q.
    refuse("n_P above n_Q", &Bilateral { legs: vec![sized(&p.legs[0], 11 * SC)], ..p.clone() }, &q, "the smaller", 580);
    // R's leg past its bound (a lie's leg, review T29-9's way), its entry nothing, above the limit.
    let lim = p.legs[0].price_max;
    let big = (kpf_protocol::cross::MARGIN_MAX / lim) * SC;
    refuse("R's leg past its bound", &Bilateral { legs: vec![sized(&p.legs[0], big)], ..p.clone() }, &Bilateral { legs: vec![sized(&q.legs[0], big)], ..q.clone() }, "bound", 590);
    let mut p0 = p.clone();
    p0.legs[0].entry = 0;
    refuse("R's entry nothing", &p0, &q, "bound", 600);
    let mut pl = p.clone();
    pl.legs[0].entry = lim + 1;
    refuse("R's entry above the limit", &pl, &q, "bound", 610);
    // A margin below nothing (X's).
    refuse("X's margin below nothing", &Bilateral { b_margin: -1, ..p.clone() }, &q, "below nothing", 620);
    // A position holding less than its margins.
    {
        let la = w.live(&p, p.pot() - 1, LANDED, 630);
        assert!(model(&la, &lq).expect("refused").contains("holds less"));
        refused_at(&w, "P holds a sompi less than its margins", &forged(&la, &lq, 631), 2);
    }
    // The rest: the lock time a DAA short, each position.
    for (i, which) in [0u64, 1].into_iter().enumerate() {
        let (la, lb) = if which == 0 { (w.live(&p, p.pot(), LANDED + 1, 640), lq.clone()) } else { (lp.clone(), w.live(&q, q.pot(), LANDED + 1, 641)) };
        let o = sort::out_written(&shown(&la), &shown(&lb), 0).expect("written");
        let short = sort::out_lock(&la, &lb) - 1;
        assert!(sort::out_refusal(&shown(&la), &shown(&lb), short, none, 0).expect("refused").contains("rested"));
        refused_at(&w, &format!("the rest a DAA short ({i})"), &w.out_as(&la, &lb, &o, none, short, 642 + i as u32), 2);
        ok(&w, "the rest exact", &w.out_as(&la, &lb, &o, none, short + 1, 644 + i as u32));
    }
    // A position cooldown: the lock time a DAA before it.
    {
        let pc = Bilateral { cooldown: 7_000, ..p.clone() };
        let la = w.at(&pc, 650);
        let o = sort::out_written(&shown(&la), &shown(&lq), 0).expect("written");
        assert!(sort::out_refusal(&shown(&la), &shown(&lq), 6_999, none, 0).expect("refused").contains("cooldown"));
        refused_at(&w, "the lock time a DAA before P's cooldown", &w.out_as(&la, &lq, &o, none, 6_999, 651), 2);
        ok(&w, "the lock time at P's cooldown", &w.out_as(&la, &lq, &o, none, 7_000, 652));
    }
    // Signatures: no K's (65 bytes of nothing, or another key's), no X's on an unmarked P, no Y's on an unmarked Q.
    refused_at(&w, "no signature of K", &with_arg(&good, 2, 8, bv(&[0u8; 65])), 2);
    refused_at(&w, "X signs in K's place", &with_arg(&good, 2, 8, kpf_protocol::tx::Arg::Sig(x)), 2);
    let pu = Bilateral { count: 1, ..p.clone() };
    refuse("P lacks the mark, X does not sign", &pu, &q, "X signs", 660);
    {
        let (la, lb) = (w.at(&pu, 670), w.at(&q, 671));
        let (b, _) = w.out(&la, &lb, OutSigns { x: true, y: false }, 672).expect("signed by X");
        ok(&w, "P lacks the mark, X signs", &b);
        refused_at(&w, "X's signature by Y's key", &with_arg(&b, 2, 9, kpf_protocol::tx::Arg::Sig(y)), 2);
    }
    let qu = Bilateral { count: 1, ..q.clone() };
    refuse("Q lacks the mark, Y does not sign", &p, &qu, "Y signs", 680);
    {
        let (la, lb) = (w.at(&p, 690), w.at(&qu, 691));
        let (b, o) = w.out(&la, &lb, OutSigns { x: false, y: true }, 692).expect("signed by Y");
        ok(&w, "Q lacks the mark, Y signs", &b);
        assert_eq!(o.r.count, 1, "a stayer that signed without the mark leaves R unmarked");
    }
    // Outputs under the id: R missing (the change in its place), Q' written where Q is not split, another output.
    {
        let mut b = good.clone();
        b.tx.outputs[0].covenant = None;
        refused_at(&w, "R not under the id", &b, 2);
        let mut b = good.clone();
        let extra = kaspa_consensus_core::tx::TransactionOutput { value: KAS as u64, script_public_key: hash_spk(&w.lib, &o.r.hash()), covenant: Some(kaspa_consensus_core::tx::CovenantBinding { authorizing_input: 1, covenant_id: w.oid }) };
        b.tx.outputs.push(extra);
        refused_at(&w, "a second output under the id", &b, 2);
    }
    let _ = k;
}

/// A leg with another size.
fn sized(l: &kpf_protocol::cross::XLeg, size: i64) -> kpf_protocol::cross::XLeg {
    kpf_protocol::cross::XLeg { size, ..*l }
}

// ============================================================================ what R and Q' write

#[test]
fn out_writes_and_copies() {
    let w = world();
    let none = OutSigns::default();
    let c = Case { uq: 25 * SC, my: 25 * KAS, mkq: 14 * KAS, ay: 1_252_500_000, by: 1_252_500_000, ..example() };
    let (mut p, mut q) = pq(&w, &c);
    // Side times: X's even in P, Y's even in Q, K's odd in both (it withdrew first: 4.2).
    p.b_cooldown = 5_800;
    p.a_cooldown = 5_701;
    q.a_cooldown = 5_600;
    q.b_cooldown = 5_701;
    let (lp, lq) = (w.at(&p, 700), w.at(&q, 701));
    let lock = sort::out_lock(&lp, &lq);
    let (b, o) = w.out(&lp, &lq, none, 702).expect("an out");
    ok(&w, "the out", &b);
    let (r, rest) = (o.r.clone(), o.rest.clone().expect("Q'"));
    // R: X's birth (B, 147..156) and time from P, Y's (A in Q, A in R) from Q; K's time gone.
    assert_eq!((r.birth[0], r.birth[1]), (q.birth[0], p.birth[1]));
    assert_eq!((r.a_cooldown, r.b_cooldown), (5_600, 5_800));
    assert_eq!(rest.birth, q.birth);
    assert_eq!((rest.a_cooldown, rest.b_cooldown), (5_600, 5_701), "Q' keeps both times, K's odd one among them");
    // The cooldown: the later of both and of each landing and two max delays.
    assert_eq!(r.cooldown, LANDED as i64 + 200);
    assert_eq!(rest.cooldown, r.cooldown);
    let off = |b: [Birth; 2], k: usize| {
        let mut b = b;
        b[k / 8][k % 8] ^= 1;
        b
    };
    // A byte off of each birth, refused: R's X's and Y's, Q''s both.
    for k in [0usize, 7, 8, 15] {
        refused_at(&w, &format!("R's birth byte {k} off"), &set_spk(&w, &b, 0, &Bilateral { birth: off(r.birth, k), ..r.clone() }.hash()), 2);
        refused_at(&w, &format!("Q''s birth byte {k} off"), &set_spk(&w, &b, 1, &Bilateral { birth: off(rest.birth, k), ..rest.clone() }.hash()), 2);
    }
    // Each side's time a DAA off; R's and Q''s cooldown; the margins, the asks; the count and the mark; Q''s units.
    let bad_r = [
        Bilateral { a_cooldown: r.a_cooldown + 1, ..r.clone() },
        Bilateral { b_cooldown: r.b_cooldown - 1, ..r.clone() },
        Bilateral { cooldown: r.cooldown - 1, ..r.clone() },
        Bilateral { a_counter_margin: r.a_counter_margin - 1, ..r.clone() },
        Bilateral { b_counter_margin: r.b_counter_margin + 1, ..r.clone() },
        Bilateral { b_margin: r.b_margin - 1, a_margin: r.a_margin + 1, ..r.clone() },
        Bilateral { count: 1, ..r.clone() },
        Bilateral { a_key: xk(&w.k), ..r.clone() },
    ];
    for (i, bad) in bad_r.iter().enumerate() {
        refused_at(&w, &format!("R written otherwise ({i})"), &set_spk(&w, &b, 0, &bad.hash()), 2);
    }
    let mut less = rest.clone();
    less.legs[0].size += 1;
    let bad_q = [
        Bilateral { a_cooldown: rest.a_cooldown + 2, ..rest.clone() },
        Bilateral { b_cooldown: rest.b_cooldown + 2, ..rest.clone() },
        Bilateral { cooldown: rest.cooldown + 1, ..rest.clone() },
        Bilateral { a_margin: rest.a_margin + 1, ..rest.clone() },
        Bilateral { b_margin: rest.b_margin + 1, ..rest.clone() },
        Bilateral { a_counter_margin: rest.a_counter_margin + 1, ..rest.clone() },
        Bilateral { b_counter_margin: rest.b_counter_margin - 1, ..rest.clone() },
        Bilateral { count: 1, ..rest.clone() },
        less,
    ];
    for (i, bad) in bad_q.iter().enumerate() {
        refused_at(&w, &format!("Q' written otherwise ({i})"), &set_spk(&w, &b, 1, &bad.hash()), 2);
    }
    // Q' holding a sompi less than its two margins; R holding a sompi less than its margins (Y's margin is read from it:
    // its piece less diff, a sompi short).
    let mut b2 = b.clone();
    b2.tx.outputs[1].value -= 1;
    refused_at(&w, "Q' holds a sompi less", &b2, 2);
    let o2 = sort::out_written(&shown(&lp), &shown(&lq), 0).expect("written");
    let mut b3 = w.out_as(&lp, &lq, &o2, none, lock, 703);
    b3.tx.outputs[0].value -= 1;
    refused_at(&w, "R holds a sompi less", &b3, 2);
    // The asks of the piece and the rest sum to the whole: Y's 12.525 KAS, 5.01 and 7.515.
    assert_eq!(r.a_counter_margin + rest.a_counter_margin, q.a_counter_margin);
    assert_eq!(rest.b_counter_margin + sort::piece(q.b_counter_margin, 10 * SC, 25 * SC, true), q.b_counter_margin);
}

// ============================================================================ diff both ways, K's every letter

#[test]
fn out_diff_both_ways_and_k_pays() {
    let w = world();
    let none = OutSigns::default();
    let (k, x, y) = (xk(&w.k), xk(&w.x), xk(&w.y));
    let mut n = 800;
    for long_in_p in [true, false] {
        for kp in [SIDE_A, SIDE_B] {
            for kq in [SIDE_A, SIDE_B] {
                for (ep, eq) in [(P10, P10 + P10 / 500), (P10 + P10 / 500, P10)] {
                    let c = Case { long_in_p, kp, kq, ep, eq, mkp: 560_000_000, mkq: 560_000_000, mx: 10 * KAS, my: 10 * KAS, ax: 5 * KAS, bx: 5 * KAS, ay: 5 * KAS, by: 5 * KAS, ..example() };
                    let (p, q) = pq(&w, &c);
                    let (lp, lq) = (w.at(&p, n), w.at(&q, n + 1));
                    let (b, o) = w.out(&lp, &lq, none, n + 2).expect("an out");
                    ok(&w, &format!("long {long_in_p}, K at {kp} and {kq}, entries {ep} {eq}"), &b);
                    let gain = if long_in_p { eq - ep } else { ep - eq } * 10;
                    assert_eq!(o.diff, gain, "diff");
                    assert_eq!(o.pay, 2 * 560_000_000 + gain);
                    assert_eq!(o.r.margin_of(kp), 10 * KAS - gain, "Y's margin moved by diff, at K's letter");
                    assert_eq!(o.r.key_of(kp), Some(y));
                    assert_eq!(o.r.key_of(3 - kp), Some(x));
                    assert_eq!(o.middle.k, k);
                    n += 3;
                }
            }
        }
    }
    // K's locked loss beyond its margins: K long at 10.50, short at 10.00 (diff -5 KAS on 10 units), K 1 KAS a position:
    // its pay is 2 - 5 = -3 KAS, paid by its own coin into Y's margin in R.
    let c = Case { ep: P10 + P10 / 20, eq: P10, mkp: KAS, mkq: KAS, mx: 20 * KAS, my: 20 * KAS, ax: 5 * KAS, bx: 5 * KAS, ay: 5 * KAS, by: 5 * KAS, ..example() };
    let (p, q) = pq(&w, &c);
    let (lp, lq) = (w.at(&p, 900), w.at(&q, 901));
    let (b, o) = w.out(&lp, &lq, none, 902).expect("an out");
    let sg = ok(&w, "K's pay below nothing", &b);
    assert_eq!(o.diff, -5 * KAS);
    assert_eq!(o.pay, -3 * KAS);
    assert_eq!(o.r.a_margin, 25 * KAS, "Y's margin in R: 20 and K's 5 of locked loss");
    assert_eq!(sg.tx.outputs[1].value as i64, 1_000 * KAS - 3 * KAS - sg.fee as i64 - 200_000, "K's coin paid it");
    let _ = (k, x);
}

// ============================================================================ the rest and the cooldowns

#[test]
fn out_rest_and_cooldowns() {
    let w = world();
    let none = OutSigns::default();
    let c = Case { uq: 25 * SC, my: 25 * KAS, mkq: 14 * KAS, ay: 1_252_500_000, by: 1_252_500_000, mark_p: true, mark_q: true, ..example() };
    let (p, q) = pq(&w, &c);
    let (lp, lq) = (w.live(&p, p.pot(), 6_000, 1_000), w.live(&q, q.pot(), 6_150, 1_001));
    let (b, o) = w.out(&lp, &lq, none, 1_002).expect("an out");
    let sg = ok(&w, "the out", &b);
    assert_eq!(b.tx.lock_time, 6_750, "the rest: 600 after the later landing");
    assert_eq!(o.r.cooldown, 6_350, "the later landing and two max delays");
    assert_eq!(o.rest.as_ref().map(|s| (s.count, s.marked())), Some((q.count, true)), "Q' keeps Q's count and mark");
    // R lands at 6,800: a stranger's merge of R with another position of X and Y, by nobody, waits two max delays after it.
    let landed = 6_800u64;
    let r = OLive { s: o.r.clone(), value: o.r_value as u64, id: Some(w.oid), op: TransactionOutpoint { transaction_id: sg.tx.id(), index: 0 }, daa: landed };
    let other = w.matched(&w.m1, &xk(&w.y), &xk(&w.x), 3 * SC, P10, true);
    let lo = w.at(&other, 1_010);
    let s = shown;
    assert!(merge_refusal(&s(&r), &s(&lo), landed as i64 + 199, By::Nobody).is_some(), "a merge by nobody a DAA before two max delays");
    assert!(merge_refusal(&s(&r), &s(&lo), landed as i64 + 200, By::Nobody).is_none(), "and at them");
    let merge = |daa: u64, n: u32| tb::bilateral_merge_as(&w.lib, &r, &lo, &w.script("KpfBiMerge"), &Bilateral::merge(&s(&r), &s(&lo), landed as i64 + 200, By::Nobody).expect("a merge"), r.value + lo.value, 3, By::Nobody, w.payer(&xk(&w.f), &[fund_at(xk(&w.f), n, daa)])).expect("built");
    refused_at(&w, "a stranger's merge of R within two max delays", &merge(landed + 199, 1_011), 2);
    ok(&w, "a stranger's merge of R at two max delays", &merge(landed + 200, 1_012));
    // The position cooldowns: the later of P's and Q's where later than the landings'.
    let (p2, q2) = (Bilateral { cooldown: 7_100, ..p.clone() }, Bilateral { cooldown: 7_300, ..q.clone() });
    let (lp2, lq2) = (w.at(&p2, 1_020), w.at(&q2, 1_021));
    let (b, o) = w.out(&lp2, &lq2, none, 1_022).expect("an out");
    ok(&w, "the out after both cooldowns", &b);
    assert_eq!((b.tx.lock_time, o.r.cooldown), (7_300, 7_300));
}

// ============================================================================ tickets follow

#[test]
fn out_tickets_follow() {
    let w = world();
    let c = Case { uq: 25 * SC, my: 25 * KAS, mkq: 14 * KAS, ay: 1_252_500_000, by: 1_252_500_000, ..example() };
    let (mut p, mut q) = pq(&w, &c);
    p.b_cooldown = 5_800;
    q.a_cooldown = 5_600;
    let (lp, lq) = (w.at(&p, 1_100), w.at(&q, 1_101));
    let (b, o) = w.out(&lp, &lq, OutSigns::default(), 1_102).expect("an out");
    ok(&w, "the out", &b);
    let rest = o.rest.clone().expect("Q'");
    // X is B in P and in R; Y is A in Q and in R; K is B in Q and Q'.
    let hu = |x: &Bilateral, side: i64| exit::hu_183(x, side).expect("an h");
    assert_eq!(hu(&o.r, SIDE_B), hu(&p, SIDE_B), "X's ticket on P fits R");
    assert_eq!(hu(&o.r, SIDE_A), hu(&q, SIDE_A), "Y's ticket on Q fits R");
    assert_eq!(hu(&rest, SIDE_A), hu(&q, SIDE_A), "Y's ticket on Q fits Q' (twins by descent)");
    assert_eq!(hu(&rest, SIDE_B), hu(&q, SIDE_B), "K's ticket on Q fits Q'");
    // Where Y's letter changes (Q written turned: Y at B), its ticket of Q does not fit R; X's still does.
    let ct = Case { kq: SIDE_A, ..c };
    let (mut p, mut q) = pq(&w, &ct);
    p.b_cooldown = 5_800;
    q.b_cooldown = 5_600;
    let (lp, lq) = (w.at(&p, 1_110), w.at(&q, 1_111));
    let (b, o) = w.out(&lp, &lq, OutSigns::default(), 1_112).expect("an out");
    ok(&w, "the out, Y's letter changed", &b);
    assert_eq!(o.r.a_key, xk(&w.y));
    assert_ne!(hu(&o.r, SIDE_A), hu(&q, SIDE_B), "Y's ticket ends where its letter changes: its loop places it again");
    assert_eq!(hu(&o.r, SIDE_B), hu(&p, SIDE_B), "X's still fits");
}

// ============================================================================ four copies

#[test]
fn out_four_copies() {
    let w = world();
    let none = OutSigns::default();
    // `library copy`: three more copies of KpfBiOut beside the genesis' one.
    let copier = w.script("KpfLibCopy");
    let one = w.script("KpfBiOut");
    let funds = [fund_at(xk(&w.f), 1_200, LANDED)];
    let b = tb::bilateral_lib_copy(&w.lib, &copier, &one, 3, w.payer(&xk(&w.f), &funds)).expect("copies");
    let sg = ok(&w, "three more copies of KpfBiOut", &b);
    let copies: Vec<LibScript> = tb::bilateral_lib_scripts(&sg.tx, LANDED).into_iter().filter(|s| s.s == "KpfBiOut").collect();
    assert_eq!(copies.len(), 4, "the genesis' copy written again and three more");
    // Two middles, K with X and Y and K2 with X2 and Y2, each out on a copy of its own: both taken, no input shared.
    let c = example();
    let (p1, q1) = pq(&w, &c);
    let (p2, q2) = pq_of(&w, &c, &xk(&w.k2), &xk(&w.x2), &xk(&w.y2));
    let (l1, m1) = (w.at(&p1, 1_210), w.at(&q1, 1_211));
    let (l2, m2) = (w.at(&p2, 1_212), w.at(&q2, 1_213));
    let build = |p: &OLive<Bilateral>, q: &OLive<Bilateral>, copy: &LibScript, n: u32| {
        let k = sort::middle_of(&p.s, &q.s).expect("a middle").k;
        sort::bilateral_out(&w.lib, p, q, copy, none, 0, w.payer(&k, &[fund_at(k, n, LANDED)])).expect("an out").0
    };
    let (a, b2) = (build(&l1, &m1, &copies[1], 1_214), build(&l2, &m2, &copies[2], 1_215));
    let (sa, sb) = (ok(&w, "K's out on copy 1", &a), ok(&w, "K2's out on copy 2", &b2));
    let ins = |s: &OSigned| s.tx.inputs.iter().map(|i| i.previous_outpoint).collect::<Vec<_>>();
    assert!(ins(&sa).iter().all(|o| !ins(&sb).contains(o)), "two outs on two copies share no input: both land in one block");
    // Two on one copy: both spend its outpoint, so the first to land stands.
    let c2 = build(&l2, &m2, &copies[1], 1_216);
    ok(&w, "K2's out on copy 1", &c2);
    assert_eq!(c2.tx.inputs[2].previous_outpoint, a.tx.inputs[2].previous_outpoint);
    // `library create` writes them: SORT_COPIES.
    assert_eq!(tb::SORT_COPIES, ["KpfBiOut"]);
}

// ============================================================================ random pairs at 41 prices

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
    fn one_in(&mut self, n: u64) -> bool {
        self.next() % n == 0
    }
}

/// What `side` is paid at the end of `x` at the price `p`: its due, a due below `PAY_MIN` added to the other side's (A's
/// first, as the ends do).
fn paid(x: &Bilateral, side: i64, p: i64) -> i64 {
    let mut a = due_at(x, SIDE_A, &[p]);
    let mut b = x.pot() - a;
    if a < PAY_MIN {
        b += a;
        a = 0;
    }
    if b < PAY_MIN {
        a += b;
        b = 0;
    }
    if side == SIDE_A {
        a
    } else {
        b
    }
}

fn side_of(x: &Bilateral, key: &[u8; 32]) -> i64 {
    if x.a_key == *key {
        SIDE_A
    } else {
        SIDE_B
    }
}

#[test]
fn out_random_at_41_prices() {
    let w = world();
    let (k, x, y) = (xk(&w.k), xk(&w.x), xk(&w.y));
    let mut r = Rng(0x5047_0007);
    let (mut taken, mut engine, mut engine_taken) = (0u32, 0u32, 0u32);
    let (mut x_short, mut y_short, mut k_above) = (0i64, 0i64, 0i64);
    let mut checks = 0u64;
    w.measure.set(false);
    for i in 0..10_000u32 {
        let up = r.range(1, 100) * SC;
        let uq = if r.one_in(2) { up } else { up + r.range(1, 100) * SC };
        let entry = |r: &mut Rng| P10 + r.range(-P10 / 100, P10 / 100);
        let (ep, eq) = (entry(&mut r), entry(&mut r));
        let rate = |r: &mut Rng, lean: bool| if lean { r.range(550, 600) } else { r.range(600, 2_000) };
        let lean = !r.one_in(4);
        let (rk1, rk2, rx, ry) = (rate(&mut r, lean), rate(&mut r, lean), rate(&mut r, false), rate(&mut r, false));
        let m = |n: i64, e: i64, rt: i64| (worth(n, e, SC) / 10_000) * rt;
        let ask = |n: i64, e: i64| counter_margin(worth(n, e, SC), 0, 500);
        let c = Case {
            long_in_p: r.one_in(2),
            kp: if r.one_in(2) { SIDE_A } else { SIDE_B },
            kq: if r.one_in(2) { SIDE_A } else { SIDE_B },
            up,
            uq,
            ep,
            eq,
            mkp: m(up, ep, rk1),
            mx: m(up, ep, rx),
            mkq: m(uq, eq, rk2),
            my: m(uq, eq, ry),
            ax: ask(up, ep),
            bx: ask(up, ep),
            ay: ask(uq, eq),
            by: ask(uq, eq),
            mark_p: true,
            mark_q: true,
        };
        let (p, q) = pq(&w, &c);
        let (lp, lq) = (w.at(&p, 2_000 + 3 * i), w.at(&q, 2_001 + 3 * i));
        let lock = sort::out_lock(&lp, &lq);
        let model = sort::out(&shown(&lp), &shown(&lq), lock, OutSigns::default(), 0);
        if i % 25 == 0 {
            engine += 1;
            let o = model.clone().unwrap_or_else(|_| sort::out_written(&shown(&lp), &shown(&lq), 0).expect("written"));
            let got = accepted(&w, &w.out_as(&lp, &lq, &o, OutSigns::default(), lock, 2_002 + 3 * i));
            assert_eq!(got, model.is_ok(), "case {i}: the engine {got}, the model {:?}", model.as_ref().err());
            engine_taken += got as u32;
        }
        let Ok(o) = model else { continue };
        taken += 1;
        let rest = o.rest.clone();
        let pay = o.pay;
        for j in 0..41 {
            let px = P10 * 6 / 10 + j * (P10 * 8 / 10) / 40;
            let xb = paid(&p, side_of(&p, &x), px);
            let xa = paid(&o.r, side_of(&o.r, &x), px);
            let yb = paid(&q, side_of(&q, &y), px);
            let ya = paid(&o.r, side_of(&o.r, &y), px) + rest.as_ref().map(|s| paid(s, side_of(s, &y), px)).unwrap_or(0);
            let kb = paid(&p, side_of(&p, &k), px) + paid(&q, side_of(&q, &k), px);
            let ka = pay + rest.as_ref().map(|s| paid(s, side_of(s, &k), px)).unwrap_or(0);
            x_short = x_short.max(xb - xa);
            y_short = y_short.max(yb - ya);
            k_above = k_above.max(ka - kb);
            assert!(xb - xa < PAY_MIN, "case {i} at {px}: X short by {}", xb - xa);
            let cap = if rest.is_some() { 2 * PAY_MIN } else { PAY_MIN };
            assert!(yb - ya < cap, "case {i} at {px}: Y short by {}", yb - ya);
            assert!(ka - kb < PAY_MIN + 2, "case {i} at {px}: K above its lines by {}", ka - kb);
            // The coins: what P and Q hold is what R, Q' and K's pay hold.
            assert_eq!(p.pot() + q.pot(), o.r_value + o.rest_value + pay);
            checks += 1;
        }
    }
    println!("random outs: {taken} of 10,000 taken by the pot rule; {checks} checks at 41 prices; X short by {} sompi at most, Y by {}, K above its lines by {}; at the engine {engine_taken} of {engine} taken, as the model", x_short, y_short, k_above);
    assert!(taken >= 2_000, "{taken}");
    assert!(engine_taken >= 50 && engine - engine_taken >= 50, "{engine_taken} of {engine}");
}

// ============================================================================ review IR21

/// Review IR21-1: Y held to an ask at P's entry, which K chooses. K long 10 units at 100 KAS a unit against X (in the
/// attack a key of K's own: a match of its two keys, or a lie of its own on P nobody disputes, writes any entry up to the
/// limit), X asking the floor at that entry, 55 KAS; K short 10 at 10 against Y (Y 10 KAS, K 5.6, each asking the
/// maintenance, 5 KAS). Struck again at 100, Y's margin is raised by K's locked loss (900 KAS, K's coin) and its line is
/// the same; but X's ask of 55 KAS now holds Y's withdrawals and is the least of Y's bond, where Y agreed to K's ask of 5
/// at its own entry. As first built the out took it (the floor read at R's entry, 55); each stayer is now held to its own
/// floor, Y's at Q's entry (5.5 KAS), exact there.
#[test]
fn ir21_1_y_held_to_its_floor_at_its_own_entry() {
    let w = world();
    let none = OutSigns::default();
    let c = Case { ep: 10 * P10, eq: P10, mkp: 55 * KAS, mx: 55 * KAS, mkq: 560_000_000, my: 10 * KAS, ax: 55 * KAS, bx: 50 * KAS, ay: 5 * KAS, by: 5 * KAS, ..example() };
    let (p, q) = pq(&w, &c);
    let (lp, lq) = (w.at(&p, 4_000), w.at(&q, 4_001));
    let o = sort::out_written(&shown(&lp), &shown(&lq), 0).expect("what it would write");
    assert_eq!(o.diff, -900 * KAS, "K's locked loss");
    let (y, ya) = (xk(&w.y), SIDE_A);
    assert_eq!((o.r.a_key, o.r.a_margin, o.r.b_counter_margin), (y, 910 * KAS, 55 * KAS), "Y at A in R, its margin 910, X's ask of it 55");
    // What it does to Y, at the price of its own entry (10): its due is 10 KAS before and after; before, it could take
    // out 4.5 KAS (its floor 5.5) and stated on a bond of 1.12 KAS; after, nothing, on a bond of 11 KAS, above all it is due.
    let yq = side_of(&q, &y);
    assert_eq!((due_at(&q, yq, &[P10]), due_at(&o.r, ya, &[P10])), (10 * KAS, 10 * KAS));
    assert_eq!(q.take_max(yq, &[P10]), 450_000_000);
    assert_eq!(o.r.take_max(ya, &[P10]), 0, "Y held to 55 KAS of the 10 it is due");
    assert_eq!((q.bond_of(yq), o.r.bond_of(ya)), (112_000_000, 11 * KAS));
    // Refused: X's ask (55) above K's ask of Y (5) and Y's floor at its own entry (5.5).
    assert_eq!((worth(10 * SC, P10, SC) / 10_000) * 550, 550_000_000, "Y's floor at its own entry: 5.5 % of 100 KAS");
    edge(&w, "X's ask at P's far entry", &c, none, "the asks: X's ask", 4_010);
    // Exact at Y's own floor, a sompi above refused.
    edge(&w, "X's ask at Y's floor at its own entry", &Case { ax: 550_000_000, ..c }, none, "", 4_020);
    edge(&w, "X's ask a sompi above Y's floor", &Case { ax: 550_000_001, ..c }, none, "the asks: X's ask", 4_030);
    // The other way round (P's entry below Q's), X is held to its own floor at P's entry: Y's ask on the piece at that
    // floor taken, a sompi above refused; X's ask at Y's floor at Q's entry (55 KAS) taken.
    let d = Case { ep: P10, eq: 10 * P10, mkp: 560_000_000, mx: 960 * KAS, mkq: 55 * KAS, my: 1_000 * KAS, ax: 55 * KAS, bx: 5 * KAS, ay: 550_000_000, by: 50 * KAS, ..example() };
    edge(&w, "Y's ask at X's floor at its own entry", &d, none, "", 4_040);
    edge(&w, "Y's ask a sompi above X's floor", &Case { ay: 550_000_001, ..d }, none, "the asks: Y's ask", 4_050);
}

/// Review IR21-2: the out waits the middle's side times. K stated on P (or Q): its side time there is odd and past the
/// rest. A hand-over waits it (T29-2), and so does every change of a key at a letter; as first built the out did not, so K
/// handed its side to a key of its own (Y, through a position of its own), which stated again at once. Refused a DAA before
/// K's time, taken at it; the tool's lock time is it.
#[test]
fn ir21_2_the_out_waits_the_middles_side_times() {
    let w = world();
    let none = OutSigns::default();
    let c = example();
    let rest = LANDED as i64 + sort::REST_DAA;
    for (i, (in_p, kt)) in [(true, 8_001i64), (false, 8_101)].into_iter().enumerate() {
        let (mut p, mut q) = pq(&w, &c);
        // (K is A in P and B in Q.)
        if in_p {
            p.a_cooldown = kt;
        } else {
            q.b_cooldown = kt;
        }
        let n = 4_100 + 10 * i as u32;
        let (lp, lq) = (w.at(&p, n), w.at(&q, n + 1));
        let o = sort::out_written(&shown(&lp), &shown(&lq), 0).expect("written");
        for lock in [rest, kt - 1] {
            assert!(sort::out_refusal(&shown(&lp), &shown(&lq), lock, none, 0).expect("refused").contains("side time"), "{lock}");
            refused_at(&w, &format!("K's time in {} at {lock}", if in_p { "P" } else { "Q" }), &w.out_as(&lp, &lq, &o, none, lock, n + 2), 2);
        }
        assert_eq!(sort::out_lock(&lp, &lq), kt);
        ok(&w, "at K's time", &w.out_as(&lp, &lq, &o, none, kt, n + 3));
        let (b, _) = w.out(&lp, &lq, none, n + 4).expect("the tool's out");
        assert_eq!(b.tx.lock_time as i64, kt);
        ok(&w, "the tool's out", &b);
    }
    // X's and Y's times are carried, not waited: theirs to wait at their next statement.
    let (mut p, mut q) = pq(&w, &c);
    (p.b_cooldown, q.a_cooldown) = (9_001, 9_101);
    let (lp, lq) = (w.at(&p, 4_150), w.at(&q, 4_151));
    assert_eq!(sort::out_lock(&lp, &lq), rest);
    let (b, o) = w.out(&lp, &lq, none, 4_152).expect("an out");
    ok(&w, "the stayers' times carried", &b);
    assert_eq!((o.r.a_cooldown, o.r.b_cooldown), (9_101, 9_001));
}

/// What holds against K, a sender, or a stayer forging the out: each refused at the script.
#[test]
fn ir21_what_holds() {
    let w = world();
    let none = OutSigns::default();
    let c = example();
    let (p, q) = pq(&w, &c);
    let (lp, lq) = (w.at(&p, 4_200), w.at(&q, 4_201));
    let (good, _) = w.out(&lp, &lq, none, 4_202).expect("an out");
    ok(&w, "the out these start from", &good);
    let who = |a: i64, b: i64, c: i64| bv(&[a, b, c].iter().flat_map(|v| v.to_le_bytes()).collect::<Vec<u8>>());
    // P named twice (the same position as P and Q), and Q's third place not Q's.
    refused_at(&w, "P at both places", &with_arg(&good, 2, 0, who(0, 0, 0)), 2);
    refused_at(&w, "the third place not Q's", &with_arg(&good, 2, 0, who(0, 1, 0)), 2);
    // Another length of the slot (an object's script read off its place).
    for d in [-1i64, 1] {
        let len = kpf_protocol::thin_artifacts::kit().object_len() as i64 + d;
        assert_eq!(kpf_protocol::thin_artifacts::kit().object_len() as i64, match &good.plans[2] {
            OPlan::Contract { args, .. } => match &args[2] {
                kpf_protocol::tx::Arg::V(silverscript_abi::ArtifactValue::Int(v)) => *v,
                _ => panic!("slotLen"),
            },
            _ => panic!("the copy"),
        });
        refused_at(&w, &format!("slotLen {d:+}"), &with_arg(&good, 2, 2, kpf_protocol::tx::Arg::V(silverscript_abi::ArtifactValue::Int(len))), 2);
    }
    // The copy short of its fee by a sompi.
    let mut b = good.clone();
    b.tx.outputs[2].value -= 1;
    refused_at(&w, "the copy a sompi short of its fee", &b, 2);
    // Q under another id: two positions of two registries.
    let lq2 = OLive { id: Some(Hash::from_bytes([0x5c; 32])), ..lq.clone() };
    let o = sort::out_written(&shown(&lp), &shown(&lq2), 0).expect("written");
    refused_at(&w, "Q under another id", &w.out_as(&lp, &lq2, &o, none, sort::out_lock(&lp, &lq2), 4_203), 2);
    // A split with Q' first and R second under the id.
    let c25 = Case { uq: 25 * SC, my: 25 * KAS, mkq: 14 * KAS, ay: 1_252_500_000, by: 1_252_500_000, ..c };
    let (p, q) = pq(&w, &c25);
    let (lp, lq) = (w.at(&p, 4_210), w.at(&q, 4_211));
    let (good, _) = w.out(&lp, &lq, none, 4_212).expect("a split");
    ok(&w, "the split", &good);
    let mut b = good.clone();
    b.tx.outputs.swap(0, 1);
    refused_at(&w, "Q' before R", &b, 2);
    // The pieces at a k above 1 (Q of 2^31 + 1 units, P of 2^31): the piece is all of Q's margins, so Q' would hold
    // none of Y's: the least refuses it unsigned. P of 2^30 of them: the pieces half, within 2^-30 of the share. And P of
    // one unit of them: the piece of every margin nothing, so Y's margin in R is K's top-up alone, held to (i) and the
    // least; Q' keeps all. The engine as the model.
    let big = Case { up: 1 << 31, uq: (1 << 31) + 1, ep: P10 / 1_000, eq: P10 / 1_000, mkp: KAS, mx: 20 * KAS, mkq: 2 * KAS, my: 20 * KAS, ax: KAS, bx: KAS, ay: KAS, by: KAS, ..c };
    assert_eq!(sort::piece(20 * KAS, 1 << 31, (1 << 31) + 1, false), 20 * KAS, "k = 2: 2^30 of 2^30");
    {
        let (p, q) = pq(&w, &big);
        let (lp, lq) = (w.at(&p, 4_220), w.at(&q, 4_221));
        let lock = sort::out_lock(&lp, &lq);
        let m = sort::out_refusal(&shown(&lp), &shown(&lq), lock, none, 0).expect("refused");
        assert!(m.contains("the least"), "{m}");
        // (Q' would hold nothing, which no block takes: K adds a coin to it, which the script allows.)
        let mut o = sort::out_written(&shown(&lp), &shown(&lq), 0).expect("written");
        assert_eq!(o.rest.as_ref().map(|s| (s.a_margin, s.b_margin, s.legs[0].size)), Some((0, 0, 1)));
        o.rest_value = KAS;
        refused_at(&w, "k above 1, Q' left with none of Y's margin", &w.out_as(&lp, &lq, &o, none, lock, 4_222), 2);
    }
    edge(&w, "k above 1, half of Q", &Case { up: 1 << 30, ax: KAS / 2, ..big }, none, "", 4_230);
    let one = Case { up: 1, ax: 0, ..big };
    assert_eq!(sort::piece(20 * KAS, 1, (1 << 31) + 1, false), 0);
    {
        let (p, q) = pq(&w, &one);
        let (lp, lq) = (w.at(&p, 4_240), w.at(&q, 4_241));
        let lock = sort::out_lock(&lp, &lq);
        let m = sort::out_refusal(&shown(&lp), &shown(&lq), lock, none, 0).expect("refused");
        assert!(m.contains("pot rule (i)"), "{m}");
        let o = sort::out(&shown(&lp), &shown(&lq), lock, none, KAS).expect("K's top-up of 1 KAS");
        assert_eq!(o.rest.as_ref().map(|s| (s.margin_of(SIDE_A), s.margin_of(SIDE_B))), Some((20 * KAS, 2 * KAS)), "Q' keeps all");
        ok(&w, "one unit of 2^31 + 1, K's top-up", &w.out_as(&lp, &lq, &o, none, lock, 4_242));
        let o2 = sort::out_written(&shown(&lp), &shown(&lq), KAS - 1).expect("written");
        refused_at(&w, "one unit, K's top-up a sompi short", &w.out_as(&lp, &lq, &o2, none, lock, 4_243), 2);
    }
}

/// Random pairs far apart: entries within half the price, margins 0 to 30 % of the notional, asks 0 to 10 %, sizes of
/// one unit to Q's of 4 x 10^9 (k above 1), K's letters, ways and top-ups drawn. Every out the model takes is checked at
/// 41 prices from 0.3 to 1.7 of the price: each stayer short by less than the least payment a position, K above its
/// lines by less; the coins kept. A sample at the engine takes exactly what the model takes.
#[test]
fn ir21_random_far_and_extreme() {
    let w = world();
    let (k, x, y) = (xk(&w.k), xk(&w.x), xk(&w.y));
    let mut r = Rng(0x1721_0021);
    let (mut taken, mut engine, mut engine_taken, mut checks) = (0u32, 0u32, 0u32, 0u64);
    let (mut x_short, mut y_short, mut k_above) = (0i64, 0i64, 0i64);
    w.measure.set(false);
    for i in 0..4_000u32 {
        let huge = r.one_in(8);
        let up = if huge { r.range(1, 4_000_000_000) } else { r.range(1, 100) * SC };
        let uq = if r.one_in(2) { up } else if huge { r.range(up, 4_000_000_000) } else { up + r.range(1, 100) * SC };
        let entry = |r: &mut Rng| P10 + r.range(-P10 / 2, P10 / 2);
        let (ep, eq) = (entry(&mut r), entry(&mut r));
        let m = |r: &mut Rng, n: i64, e: i64| (worth(n, e, SC) / 10_000) * r.range(0, 3_000);
        let ask = |r: &mut Rng, n: i64, e: i64| (worth(n, e, SC) / 10_000) * r.range(0, 1_000);
        let c = Case {
            long_in_p: r.one_in(2),
            kp: if r.one_in(2) { SIDE_A } else { SIDE_B },
            kq: if r.one_in(2) { SIDE_A } else { SIDE_B },
            up,
            uq,
            ep,
            eq,
            mkp: m(&mut r, up, ep),
            mx: m(&mut r, up, ep),
            mkq: m(&mut r, uq, eq),
            my: m(&mut r, uq, eq),
            ax: ask(&mut r, up, ep),
            bx: ask(&mut r, up, ep),
            ay: ask(&mut r, uq, eq),
            by: ask(&mut r, uq, eq),
            mark_p: true,
            mark_q: true,
        };
        let top = if r.one_in(3) { r.range(0, 5 * KAS) } else { 0 };
        let (p, q) = pq(&w, &c);
        let (lp, lq) = (w.at(&p, 20_000 + 3 * i), w.at(&q, 20_001 + 3 * i));
        let lock = sort::out_lock(&lp, &lq);
        let model = sort::out(&shown(&lp), &shown(&lq), lock, OutSigns::default(), top);
        if i % 40 == 0 {
            if let Ok(o) = model.clone().or_else(|_| sort::out_written(&shown(&lp), &shown(&lq), top)) {
                let sane = |v: i64| (KAS / 2..=1_000_000 * KAS).contains(&v);
                if sane(o.r_value) && (o.rest.is_none() || sane(o.rest_value)) && o.pay > -900 * KAS {
                    engine += 1;
                    let got = accepted(&w, &w.out_as(&lp, &lq, &o, OutSigns::default(), lock, 20_002 + 3 * i));
                    assert_eq!(got, model.is_ok(), "case {i}: the engine {got}, the model {:?}", model.as_ref().err());
                    engine_taken += got as u32;
                }
            }
        }
        let Ok(o) = model else { continue };
        taken += 1;
        let rest = o.rest.clone();
        assert_eq!(p.pot() + q.pot(), o.r_value + o.rest_value + o.pay, "case {i}: the coins");
        for j in 0..41 {
            let px = P10 * 3 / 10 + j * (P10 * 14 / 10) / 40;
            let xb = paid(&p, side_of(&p, &x), px);
            let xa = paid(&o.r, side_of(&o.r, &x), px);
            let yb = paid(&q, side_of(&q, &y), px);
            let ya = paid(&o.r, side_of(&o.r, &y), px) + rest.as_ref().map(|s| paid(s, side_of(s, &y), px)).unwrap_or(0);
            let kb = paid(&p, side_of(&p, &k), px) + paid(&q, side_of(&q, &k), px);
            let ka = o.pay + rest.as_ref().map(|s| paid(s, side_of(s, &k), px)).unwrap_or(0);
            x_short = x_short.max(xb - xa);
            y_short = y_short.max(yb - ya);
            k_above = k_above.max(ka - kb);
            assert!(xb - xa < PAY_MIN, "case {i} at {px}: X short by {}", xb - xa);
            let cap = if rest.is_some() { 2 * PAY_MIN } else { PAY_MIN };
            assert!(yb - ya < cap, "case {i} at {px}: Y short by {}", yb - ya);
            assert!(ka - kb < PAY_MIN + 2, "case {i} at {px}: K above its lines by {}", ka - kb);
            checks += 1;
        }
    }
    println!("IR21 random: {taken} of 4,000 taken; {checks} checks at 41 prices; X short by {x_short} sompi at most, Y by {y_short}, K above its lines by {k_above}; at the engine {engine_taken} of {engine} taken, as the model");
    assert!(taken >= 200, "{taken}");
    assert!(engine_taken >= 5 && engine - engine_taken >= 5, "{engine_taken} of {engine}");
}

// ============================================================================ sizes, stacks and the genesis

#[test]
fn out_sizes_stacks_and_genesis() {
    let w = world();
    // Every path of this file but the random one, for the deepest stack.
    let c = example();
    let none = OutSigns::default();
    let mut n = 3_000;
    for long_in_p in [true, false] {
        for (kp, kq) in [(SIDE_A, SIDE_B), (SIDE_B, SIDE_A), (SIDE_A, SIDE_A), (SIDE_B, SIDE_B)] {
            for split in [false, true] {
                for mark in [true, false] {
                    let base = Case { long_in_p, kp, kq, mark_p: mark, mark_q: mark, ..c };
                    let cc = if split { Case { uq: 25 * SC, my: 25 * KAS, mkq: 14 * KAS, ay: 1_252_500_000, by: 1_252_500_000, ..base } } else { base };
                    let (p, q) = pq(&w, &cc);
                    let (lp, lq) = (w.at(&p, n), w.at(&q, n + 1));
                    let signs = OutSigns { x: !mark, y: !mark };
                    let (b, _) = w.out(&lp, &lq, signs, n + 2).expect("an out");
                    ok(&w, "a path", &b);
                    n += 3;
                }
            }
        }
    }
    let len = tb::code_of("KpfBiOut").expect("KpfBiOut").len();
    let most = w.most.borrow().get("KpfBiOut").copied();
    // An out's transaction, equal and split.
    let (p, q) = pq(&w, &c);
    let (lp, lq) = (w.at(&p, 3_500), w.at(&q, 3_501));
    let sg = ok(&w, "equal sizes", &w.out(&lp, &lq, none, 3_502).expect("an out").0);
    let c25 = Case { uq: 25 * SC, my: 25 * KAS, mkq: 14 * KAS, ay: 1_252_500_000, by: 1_252_500_000, ..c };
    let (p, q) = pq(&w, &c25);
    let (lp, lq) = (w.at(&p, 3_510), w.at(&q, 3_511));
    let sg2 = ok(&w, "a split", &w.out(&lp, &lq, none, 3_512).expect("an out").0);
    println!("KpfBiOut: {len} bytes; the deepest stack {most:?} of 244 (the budget 230)");
    for (what, s) in [("equal sizes", &sg), ("a split", &sg2)] {
        println!("an out of {what}: {} bytes, compute mass {}, transient {}, storage {}, the fee {} sompi", s.mass.size, s.mass.compute, s.mass.transient, s.mass.storage, s.fee);
        assert!(s.mass.compute < 100_000 && s.mass.transient < 100_000 && s.mass.storage < 100_000, "{what}: a mass of 100,000 or more");
    }
    assert_eq!(len, OUT_BYTES, "KpfBiOut's pinned size");
    assert_eq!(most, Some(OUT_STACK), "KpfBiOut's deepest stack on this file's paths");
    for (name, d) in w.most.borrow().iter() {
        assert!(*d < 230, "{name}: the stack held {d} items (the project's budget is 230 of the engine's 244)");
    }
    // The genesis of the live library: 57 names with the out, one output more than before it, and 62 since token
    // collateral (docs/DESIGN-TOKEN-LIVE.md, "As built, T1"); the least copy stayed 6 KAS with the out and was 7 with the
    // five (6.40). Since the review line was joined to main's T2, T3, O1 and O2: 79, 8 KAS a copy (7.91); since O3a 83, 9
    // KAS a copy (8.27); since O3b 86, 9 KAS a copy (8.53).
    let names = bilateral_lib_names();
    assert_eq!(names.len(), 91);
    assert_eq!(names.iter().filter(|n| **n == "KpfBiOut").count(), 1);
    let least = tb::bilateral_lib_copy_least(1);
    assert_eq!(least, 9 * KAS as u64, "the least copy");
    let funds = vec![KeyUtxo { amount: 2_000 * KAS as u64, ..fund_at(xk(&w.f), 4_000, LANDED) }];
    for value in [11 * KAS as u64, least] {
        let (g, _) = bilateral_lib_genesis(1, value, None, Payer { funds: &funds, change_to: xk(&w.f), rate: MIN_FEE_RATE }).expect("genesis");
        let gs = g.sign(&w.keys).expect("signed");
        let outs = gs.tx.outputs.iter().filter(|o| o.covenant.is_some()).count();
        println!("the genesis at {} KAS a copy: {} names, {} outputs under the id, {} bytes, storage mass {}", value / KAS as u64, names.len(), outs, gs.mass.size, gs.mass.storage);
        assert_eq!(outs, GENESIS_OUTPUTS);
        assert!(gs.mass.storage < 500_000, "the genesis fits a block");
    }
    // A library written before the out (the 56 of 9 December 2026, before token collateral too) is still read; one with
    // the out is read too; one with the out and without another of the 62 is refused.
    let later = |n: &&str| [&kpf_protocol::token_artifacts::TOKEN[..], &kpf_protocol::token_artifacts::TOKEN_BEHIND, &kpf_protocol::token_artifacts::TOKEN_WITHDRAW, &kpf_protocol::token_artifacts::TOKEN_HAND, &kpf_protocol::option_artifacts::OPTION, &kpf_protocol::option_artifacts::OPTION_LEGS, &kpf_protocol::option_artifacts::OPTION_BEHIND, &kpf_protocol::option_artifacts::OPTION_WRITER, &kpf_protocol::silence_artifacts::SILENCE, &kpf_protocol::hold_artifacts::HOLD].iter().any(|l| l.contains(n));
    let before: Vec<&'static str> = names.iter().copied().filter(|n| *n != "KpfBiOut" && !later(n)).collect();
    assert_eq!(before.len(), 56);
    let (g, _) = tb::bilateral_lib_genesis_of(&before, 1, 11 * KAS as u64, None, Payer { funds: &funds, change_to: xk(&w.f), rate: MIN_FEE_RATE }).expect("a genesis of 56");
    assert!(tb::bilateral_lib_check(&g.sign(&w.keys).expect("signed").tx).is_ok(), "a library of 56 written before the out");
    assert!(tb::bilateral_lib_check(&w.genesis).is_ok(), "a library of 90");
    assert!(tb::lib_has_out(&w.scripts));
    assert!(!tb::lib_has_out(&bilateral_lib_scripts(&g.tx, 0)));
    // (The list of a library written before 8 December 2026 holds no out.)
    assert!(!tb::bilateral_lib_names_before().contains(&"KpfBiOut"));
}

/// `KpfBiOut`'s compiled bytes and its deepest stack over `out_sizes_stacks_and_genesis`'s paths, as measured.
const OUT_BYTES: usize = 2_309;
const OUT_STACK: usize = 53;
/// The outputs a genesis of the live library writes under its id with one copy of each script: the 86, a second copy of
/// `KpfPriceCite` and of each of the two scripts a match behind a reserve runs, three more of the dispute and of
/// `KpfBiState`.
const GENESIS_OUTPUTS: usize = 91 + 1 + 2 + 6;


// ============================================================================ a token position (step T1)

/// The transaction `b` with the object of the state `h` (holding `value`) in place of the position at input `i`, as
/// it stands under the registry's id. What every argument shows is kept.
fn with_object_at(w: &W, b: &OBuilt, i: usize, h: &[u8; 32], value: u64) -> OBuilt {
    let mut c = b.clone();
    c.entries[i].script_public_key = hash_spk(&w.lib, h);
    c.entries[i].amount = value;
    match &mut c.plans[i] {
        OPlan::Contract { redeem, .. } => *redeem = kpf_protocol::thin_artifacts::kit().object(&w.lib, h),
        _ => panic!("input {i} is not an object"),
    }
    c
}
/// The same with the token position `t`.
fn with_token_at(w: &W, b: &OBuilt, i: usize, t: &kpf_protocol::token::TokenPosition, value: u64) -> OBuilt {
    with_object_at(w, b, i, &t.hash(), value)
}

/// A token position (docs/DESIGN-TOKEN-LIVE.md, "As built, T1": the fixed part marked, the token leg the last of the
/// root's chain, the count one more) is no position the out re-pairs, at P or at Q, and none a stranger's merge or net
/// takes by nobody's signature, which the participant's loop now sends by default: the out, the merge and the net of
/// its plain twin (the same terms, futures legs, moving part and coins, no token leg) are taken, and each of them with
/// the token position's object at that input (shown the twin's moving part, or its own) is refused at the script. The
/// loop reads no token object at all (`crates/kpf-cli/tests/token_cli.rs`); this is the chain's own guard.
#[test]
fn a_token_position_is_never_sorted_merged_or_netted() {
    use kpf_protocol::token::{TokenLeg, TokenPosition, VAULT_VALUE};
    let w = world();
    let none = OutSigns::default();
    let leg = |x: &Bilateral, side: i64| TokenLeg { market: [0x71; 32], committee: x.legs[0].committee, scale: 1, cap: 50_000_000, amount: 100, side, h: 3_000, vault: [0x76; 32] };
    let token = |x: &Bilateral, key: &[u8; 32]| TokenPosition::of(x.clone(), leg(x, if x.a_key == *key { SIDE_A } else { SIDE_B })).expect("a token position");
    let (p, q) = pq(&w, &example());
    let (lp, lq) = (w.at(&p, 1_900), w.at(&q, 1_901));
    let (b, _) = w.out(&lp, &lq, none, 1_902).expect("an out");
    ok(&w, "the out of the plain twins", &b);
    // (The twin holding the token position's coins, 1 KAS more for its vault note, is taken: what is refused below is the
    // token position's state.)
    ok(&w, "the out, P holding 1 KAS more", &with_object_at(&w, &b, 0, &p.hash(), p.pot() as u64 + VAULT_VALUE as u64));
    ok(&w, "the out, Q holding 1 KAS more", &with_object_at(&w, &b, 1, &q.hash(), q.pot() as u64 + VAULT_VALUE as u64));
    // At P: X's tokens in P. At Q: Y's tokens in Q, and K's.
    let tp = token(&p, &xk(&w.x));
    assert_eq!((tp.count(), tp.x.count), (p.count + 1, p.count));
    refused_at(&w, "the out with a token position at P", &with_token_at(&w, &b, 0, &tp, p.pot() as u64 + VAULT_VALUE as u64), 2);
    refused_at(&w, "the out with a token position at P, shown its own moving part", &with_arg(&with_token_at(&w, &b, 0, &tp, p.pot() as u64 + VAULT_VALUE as u64), 2, 4, bv(&tp.moving())), 2);
    for key in [xk(&w.y), xk(&w.k)] {
        let tq = token(&q, &key);
        refused_at(&w, "the out with a token position at Q", &with_token_at(&w, &b, 1, &tq, q.pot() as u64 + VAULT_VALUE as u64), 2);
        refused_at(&w, "the out with a token position at Q, shown its own moving part", &with_arg(&with_token_at(&w, &b, 1, &tq, q.pot() as u64 + VAULT_VALUE as u64), 2, 6, bv(&tq.moving())), 2);
    }
    // The model and the loop take positions of both margins alone: a token position is never among `outs_of`'s.

    // A merge by nobody of two positions of K and X, one of them a token position.
    let p2 = w.matched(&w.m1, &xk(&w.k), &xk(&w.x), 3 * SC, P10, true);
    let (l1, l2) = (w.at(&p, 1_910), w.at(&p2, 1_911));
    let s = shown;
    let merged = Bilateral::merge(&s(&l1), &s(&l2), LANDED as i64 + 200, By::Nobody).expect("a merge by nobody");
    let merge = tb::bilateral_merge_as(&w.lib, &l1, &l2, &w.script("KpfBiMerge"), &merged, l1.value + l2.value, 3, By::Nobody, w.payer(&xk(&w.f), &[fund_at(xk(&w.f), 1_912, LANDED + 200)])).expect("built");
    ok(&w, "the merge of the plain twins", &merge);
    // (The merge and the net write what their input holds: the token position is shown holding its twin's coins, so that
    // its state is the one thing that differs.)
    for (i, x) in [(0usize, &p), (1, &p2)] {
        let t = token(x, &xk(&w.k));
        refused_at(&w, "a merge by nobody with a token position", &with_token_at(&w, &merge, i, &t, x.pot() as u64), 2);
    }

    // A net by nobody of the merged position's two legs (one market, one direction: combined), and of its token twin.
    let lm = w.live(&merged, merged.pot(), LANDED, 1_920);
    let net = merged.net(lm.value as i64, 0, 1, P10, LANDED as i64, LANDED as i64 + 200, By::Nobody).expect("a net by nobody");
    let nb = tb::bilateral_net_as(&w.lib, &lm, &w.script("KpfBiNet"), 0, 1, P10, &net, 2, By::Nobody, w.payer(&xk(&w.f), &[fund_at(xk(&w.f), 1_921, LANDED + 200)])).expect("built");
    ok(&w, "the net of the plain twin", &nb);
    let tm = token(&merged, &xk(&w.x));
    refused_at(&w, "a net by nobody of a token position", &with_token_at(&w, &nb, 0, &tm, merged.pot() as u64), 1);
}
