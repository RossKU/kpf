//! Review SP: one script a call (docs/DESIGN-SPLIT.md, "Review SP"), at the engine. Every transaction runs the pinned
//! scripts; what a test shows is what holds today, a finding as much as what held.
//!
//! - `sp1_stand_keeps_every_match_away`: SP-1. `stand` spends a copy of the match at any age, for its fee alone.
//! - `sp2_a_ticket_on_a_position_of_options`: `KpfBiStateTicketOption` built and run: a ticket placed before a merge
//!   nobody signs lives after it, and SP-2, its level that keeps nothing closes every leg.
//! - `sp_the_companions_at_the_edge`: the proof against the search, a sompi at a time around where the answer turns.
//! - `sp_the_search_of_five_legs_is_relayed`: the answer left to the companion that tries every cut is within a standard
//!   transaction's mass.
//! - `sp_who_names_whom`: every address one script of the library holds of another.
//! - `sp_a_genesis_of_other_scripts`: a name left out, written twice or in another's place.
//! - `sp_a_mark_of_options_with_two_items`: no script states one, and the give-back would lose nothing by it.
//! - `sp_the_firm_end_asks_the_match`: the end with another copy in the match's place.

#![allow(dead_code)]

use std::cell::RefCell;

use kaspa_consensus_core::tx::{CovenantBinding, Transaction, TransactionId, TransactionInput, TransactionOutpoint, TransactionOutput, UtxoEntry};
use kaspa_consensus_core::Hash;
use kpf_protocol::bilateral::{Bilateral, BilateralOrder, BilateralTerms, By};
use kpf_protocol::bilateral_build::{self as tb};
use kpf_protocol::cmarket::CMarket;
use kpf_protocol::committee::blake2b;
use kpf_protocol::cross::{XLeg, XTerms};
use kpf_protocol::either::{EitherOrder, BEHIND_LEAST, TAKES_BEHIND};
use kpf_protocol::either_build::{self as eb, Behind};
use kpf_protocol::exit::{exit_to, ticket_h_183, ExitNote};
use kpf_protocol::option_build::{self as ob, Merged};
use kpf_protocol::option_stmt::{self as os, close_end, close_outs, risk_head, withdraw_end, RiskHead, KIND_CLOSE, KIND_LIQUIDATE, KIND_WITHDRAW};
use kpf_protocol::options::{next_day_of, option_match, Leg, OptionBilateral, Series, CALL, DAY_DAA};
use kpf_protocol::oracle_build::{OBuilt, OLive, OPlan, OSigned, OWhich};
use kpf_protocol::reserve::Reserve;
use kpf_protocol::state::sm8;
use kpf_protocol::thin::{Outs, Pointed, PosWithdraw, Statement};
use kpf_protocol::thin_build::{self as thb, Anchor, LibScript, Payer};
use kpf_protocol::tx::{Arg, FeeMode, KeySet, KeyUtxo, MIN_FEE_RATE, STANDARD_MASS_MAX};
use secp256k1::{Keypair, Secp256k1, SecretKey};
use silverscript_abi::ArtifactValue;

const KAS: i64 = 100_000_000;
const SC: i64 = 100_000_000;
const P10: i64 = 10 * KAS;
const CID: [u8; 32] = [0x63; 32];
const OID: [u8; 32] = [0x62; 32];
const LANDED: u64 = 6_000;
const T0: i64 = 8_000;

fn kp(seed: u8) -> Keypair {
    Keypair::from_secret_key(&Secp256k1::new(), &SecretKey::from_slice(&[seed; 32]).expect("a secret key"))
}
fn xk(k: &Keypair) -> [u8; 32] {
    k.x_only_public_key().0.serialize()
}
fn op(n: u32) -> TransactionOutpoint {
    let mut b = [0u8; 32];
    b[..4].copy_from_slice(&n.to_le_bytes());
    b[31] = 0x59;
    TransactionOutpoint { transaction_id: TransactionId::from_bytes(b), index: 0 }
}
fn bv(b: Vec<u8>) -> Arg {
    Arg::V(ArtifactValue::Bytes(b))
}
fn iv(v: i64) -> Arg {
    Arg::V(ArtifactValue::Int(v))
}
fn places(a: i64, b: i64, c: i64) -> Arg {
    bv([a, b, c].iter().flat_map(|x| sm8(*x)).collect())
}

struct W {
    p: Keypair,
    q: Keypair,
    c: Keypair,
    f: Keypair,
    keys: KeySet,
    lib: [u8; 32],
    scripts: Vec<LibScript>,
    genesis: Transaction,
    market: CMarket,
    n: RefCell<u32>,
}

impl W {
    fn script(&self, name: &str) -> LibScript {
        kpf_protocol::split::any(&self.scripts, name).unwrap_or_else(|| panic!("{name} is not in the library"))
    }
    fn copies(&self, name: &str) -> Vec<LibScript> {
        self.scripts.iter().filter(|s| s.s == name).cloned().collect()
    }
    fn k(&self) -> u32 {
        let mut n = self.n.borrow_mut();
        *n += 7;
        *n
    }
    fn coin(&self, daa: u64) -> Vec<KeyUtxo> {
        vec![KeyUtxo { outpoint: op(10_000 + self.k()), amount: 1_000 * KAS as u64, daa, key: xk(&self.f) }]
    }
    fn payer<'a>(&self, funds: &'a [KeyUtxo]) -> Payer<'a> {
        Payer { funds, change_to: xk(&self.f), rate: MIN_FEE_RATE }
    }
    fn xterms(&self) -> XTerms {
        XTerms { term: 6_048_000, mmr_bps: 500, g_bps: 50, liq_fee_bps: 50, keeper_fee_min: 10_000_000, carrier: 20_000_000, idle_daa: 864_000, grace_daa: 100, late_daa: 100, quiet_daa: 20 }
    }
    fn terms(&self) -> BilateralTerms {
        BilateralTerms { t: self.xterms(), market: self.market.id(), committee: self.market.committee_id, scale: SC, price_max: self.market.p.price_max, dispute_period: 600, bond_bps: 1_000 }
    }
    fn day(&self) -> i64 {
        next_day_of(&self.market.id(), 10_000, DAY_DAA)
    }
    fn ok(&self, what: &str, b: &OBuilt) -> OSigned {
        let sg = b.sign(&self.keys).unwrap_or_else(|e| panic!("{what}: the builder: {e}"));
        let v = kpf_protocol::verify::verify(&sg.tx, &sg.entries);
        assert!(v.is_ok(), "{what}: refused at {:?}: {:?}", (0..sg.tx.inputs.len()).filter(|i| !v.input_ok(*i)).collect::<Vec<_>>(), v.errors());
        sg
    }
    /// Refused at input `i` among others.
    fn refused(&self, what: &str, b: &OBuilt, i: usize) {
        let sg = b.sign(&self.keys).unwrap_or_else(|e| panic!("{what}: the builder: {e}"));
        assert!(!kpf_protocol::verify::verify(&sg.tx, &sg.entries).input_ok(i), "{what}: ACCEPTED");
    }
}

fn world() -> W {
    let (p, q, c, f) = (kp(1), kp(2), kp(3), kp(9));
    let mut keys = KeySet::new();
    for k in [&p, &q, &c, &f] {
        keys.add_keypair(*k);
    }
    let market = CMarket::testnet(Hash::from_bytes(CID).as_bytes(), [0xc0; 32]);
    let funds = vec![KeyUtxo { outpoint: op(1), amount: 2_000 * KAS as u64, daa: LANDED, key: xk(&f) }];
    let (g, lib) = eb::either_lib_genesis(1, 13 * KAS as u64, None, Payer { funds: &funds, change_to: xk(&f), rate: MIN_FEE_RATE }).expect("genesis");
    let gs = g.sign(&keys).expect("genesis signed");
    let scripts = eb::either_lib_scripts(&gs.tx, LANDED);
    W { p, q, c, f, keys, lib, scripts, genesis: gs.tx, market, n: RefCell::new(100) }
}

fn nth<T>(sg: &OSigned, i: usize, s: T, daa: u64) -> OLive<T> {
    let o = &sg.tx.outputs[i];
    OLive { s, value: o.value, id: o.covenant.map(|c| c.covenant_id), op: TransactionOutpoint { transaction_id: sg.tx.id(), index: i as u32 }, daa }
}
fn find<T>(w: &W, sg: &OSigned, h: &[u8; 32], s: T, daa: u64) -> OLive<T> {
    let spk = thb::hash_spk(&w.lib, h);
    nth(sg, sg.tx.outputs.iter().position(|o| o.script_public_key == spk).expect("the object is written"), s, daa)
}

// ---------------------------------------------------------------- the firm end and the match

/// A copy of a match spent by its `stand` alone, a coin of the sender paying: input and output 0 the copy, 1 the change.
fn stand(w: &W, copy: &LibScript, funds: &[KeyUtxo], lock: u64) -> OBuilt {
    let code = tb::code_of(copy.s).expect("a script").to_vec();
    let spk = kaspa_txscript::pay_to_script_hash_script(&code);
    let lib = Hash::from_bytes(w.lib);
    let coin = &funds[0];
    let to = kpf_protocol::tx::p2pk_spk(&coin.key);
    let tx = Transaction::new(
        1,
        vec![TransactionInput::new_with_compute_budget(copy.op, vec![], 0, 0), TransactionInput::new_with_compute_budget(coin.outpoint, vec![], 0, 0)],
        vec![
            TransactionOutput { value: copy.value + 200_000, script_public_key: spk.clone(), covenant: Some(CovenantBinding { authorizing_input: 0, covenant_id: lib }) },
            TransactionOutput { value: coin.amount - 10_000_000, script_public_key: to.clone(), covenant: None },
        ],
        lock,
        kaspa_consensus_core::subnets::SUBNETWORK_ID_NATIVE,
        0,
        vec![],
    );
    OBuilt {
        tx,
        entries: vec![UtxoEntry::new(copy.value, spk, copy.daa, false, Some(lib)), UtxoEntry::new(coin.amount, to, coin.daa, false, None)],
        plans: vec![OPlan::Contract { which: OWhich::T(copy.s), redeem: code, entry: "stand", args: vec![iv(0)] }, OPlan::Key { key: coin.key }],
        input_labels: vec![copy.s.into(), "coin".into()],
        output_labels: vec![copy.s.into(), "change".into()],
        created: vec![],
        change: Some(1),
        rate: MIN_FEE_RATE,
        mode: FeeMode::Priority,
    }
}

/// B's reserve of 100 KAS and its order behind it, long 5 units at 10, and a taker's order in the position, both landed
/// at 6,000.
struct Book {
    r: OLive<Reserve>,
    seed: [u8; 32],
    long: OLive<EitherOrder>,
    short: OLive<EitherOrder>,
}
fn book(w: &W) -> Book {
    let anchor = |w: &W| -> Anchor { OLive { s: (), value: KAS as u64, id: Some(Hash::from_bytes(OID)), op: op(w.k()), daa: LANDED } };
    let own = |w: &W, k: &Keypair| vec![KeyUtxo { outpoint: op(20_000 + w.k()), amount: 1_000 * KAS as u64, daa: LANDED, key: xk(k) }];
    let a = anchor(w);
    let f = own(w, &w.q);
    let (b, r) = eb::reserve_open_bilateral(&w.lib, &a, &w.script("KpfResOpenBilateral"), w.xterms(), w.terms().committee, xk(&w.q), 100 * KAS, 1_000, Payer { change_to: xk(&w.q), ..w.payer(&f) }).expect("an opening");
    let sg = w.ok("B's reserve", &b);
    let r = find(w, &sg, &r.hash(), r, LANDED);
    let terms = w.terms().bytes();
    let order = |owner: &Keypair, sid: [u8; 32], way: i64, margin: i64| EitherOrder { tpl: blake2b(&terms), owner: xk(owner), sid, direction: way + TAKES_BEHIND, left: 5 * SC, price: P10, margin, tip: 0, counter_margin: 0, margin_cap: 0, min_fill: 0, expiry: 0, fee: 0, first: 0, seed: [0; 8] };
    let place = |o: EitherOrder, who: &Keypair| {
        let f = own(w, who);
        let b = eb::place_behind(&w.lib, &anchor(w), &w.script("KpfOrderPlace"), &o, &terms, Payer { change_to: xk(who), ..w.payer(&f) }).expect("a placement");
        let sg = w.ok("an order placed", &b);
        find(w, &sg, &o.hash(), o, LANDED)
    };
    let long = place(order(&w.q, r.s.sid, 1, BEHIND_LEAST), &w.q);
    let short = place(order(&w.p, [0; 32], 2, 10 * KAS), &w.p);
    Book { r, seed: thb::reserve_seed(&a), long, short }
}

/// SP-1. A match of a side behind a reserve spends a copy of itself only where that copy stood 20 DAA, and an order's
/// firm end only where it stood 40, so that no spend of the copies holds the takes back to the end (review IR10-1).
/// `stand` spends a copy written a block before, by anybody, with nothing of its own and for its fee alone: spent every
/// 19 DAA, no match lands on it, for as long as somebody pays. Before the split the cheapest spend was a match of the
/// spender's own (an order rested a minute and a quiet reserve for each) or a copy more by `KpfLibCopy`.
#[test]
fn sp1_stand_keeps_every_match_away() {
    let w = world();
    let bk = book(&w);
    let count = |n: &str| w.copies(n).len();
    assert_eq!((count("KpfOrderMatchBehind"), count("KpfResTakeLeg"), count("KpfOrderMatchWrittenOption"), count("KpfResTakeOption")), (2, 2, 1, 1), "the copies a genesis writes: of the option's match, one");
    let take = w.copies("KpfResTakeLeg").remove(0);
    let matched = |copy: &LibScript| {
        let f = w.coin(LANDED);
        let long = Behind { reserve: &bk.r, seed: bk.seed, row: 0, take: &take };
        eb::match_behind(&w.lib, &w.terms(), &bk.long, &bk.short, Some(&long), None, copy, 5 * SC, P10, w.payer(&f)).expect("the match").0
    };
    let at = |b: &OBuilt, t: u64| {
        let mut b = b.clone();
        b.tx.lock_time = t;
        b
    };
    let mut copies = w.copies("KpfOrderMatchBehind");
    let first = matched(&copies[0]);
    let open = LANDED + 600;
    let m0 = w.ok("the match at the rest's end, on a copy nobody touched", &at(&first, open));
    // Each copy is spent just before the rest's end and every 19 DAA after it, all the open minute.
    let (mut spent, mut cost) = (0u64, 0u64);
    let mut t = open - 1;
    while t < open + 600 {
        for c in copies.iter_mut() {
            let f = w.coin(LANDED);
            let sg = w.ok("a copy stands", &stand(&w, c, &f, t));
            *c = LibScript { op: TransactionOutpoint { transaction_id: sg.tx.id(), index: 0 }, value: sg.tx.outputs[0].value, daa: t, ..c.clone() };
            cost += sg.fee + 200_000;
            spent += 1;
        }
        for c in &copies {
            w.refused("a match on a copy 19 DAA old", &at(&matched(c), t + 19), 2);
        }
        t += 19;
    }
    // Then twenty DAA nobody spends the copies, and the match lands: before the end, which waits forty.
    let last = copies[0].daa;
    w.ok("the match, twenty DAA after the last", &at(&matched(&copies[0]), last + 20));
    let end = |lock: u64| {
        let f = w.coin(LANDED);
        let terms = w.terms().bytes();
        let firm = eb::Firm { reserve: &bk.r, take: &take, end: &w.script("KpfOrderEndFirmBehind"), terms: &terms };
        at(&eb::cancel_behind(&w.lib, &bk.long, Some(&firm), &copies[0], w.payer(&f)).expect("the end"), lock)
    };
    let e = end(last + 40);
    let i = e.input_labels.iter().position(|l| l == "KpfOrderEndFirmBehind").expect("the end's copy");
    w.refused("the owner's end 39 DAA after", &end(last + 39), i);
    w.ok("and at 40", &e);
    // The two spends there were.
    let f = w.coin(LANDED);
    let lc = w.ok("a copy more by KpfLibCopy", &tb::bilateral_lib_copy(&w.lib, &w.script("KpfLibCopy"), &w.copies("KpfOrderMatchBehind")[0], 1, w.payer(&f)).expect("a copy"));
    let f = w.coin(LANDED);
    let option = w.ok("the option's match stands too", &stand(&w, &w.copies("KpfOrderMatchWrittenOption")[0], &f, LANDED));
    let kas = |s: u64| s as f64 / KAS as f64;
    println!("{spent} spends of two copies hold the open minute: {:.4} KAS; one spend {:.5} (the option's {:.5}); before: a match of one's own {:.5}, a copy more {:.5} and {} KAS put away", kas(cost), kas(cost / spent), kas(option.fee + 200_000), kas(m0.fee + 400_000), kas(lc.fee + 200_000), kas(lc.tx.outputs[2].value));
    assert!(cost / spent < (m0.fee + 400_000) / 2, "less than half of the cheapest spend before");
}

/// The firm end beside another script's copy where the match's stands, or with the match's copy left out.
#[test]
fn sp_the_firm_end_asks_the_match() {
    let w = world();
    let bk = book(&w);
    let takes = w.copies("KpfResTakeLeg");
    let terms = w.terms().bytes();
    let f = w.coin(LANDED);
    let firm = eb::Firm { reserve: &bk.r, take: &takes[0], end: &w.script("KpfOrderEndFirmBehind"), terms: &terms };
    let b = eb::cancel_behind(&w.lib, &bk.long, Some(&firm), &w.copies("KpfOrderMatchBehind")[0], w.payer(&f)).expect("the end");
    w.ok("the firm end", &b);
    let i = b.input_labels.iter().position(|l| l == "KpfOrderEndFirmBehind").expect("the end's copy");
    let last = |to: i64| {
        let mut x = b.clone();
        let OPlan::Contract { args, .. } = &mut x.plans[i] else { panic!("a contract") };
        *args.last_mut().expect("m") = iv(to);
        x
    };
    for (what, m) in [("the take's copy", 3), ("the reserve", 2), ("the order", 0), ("itself", i as i64), ("the payer's coin", 5), ("no input", 9), ("below nothing", -1)] {
        w.refused(&format!("the match's place names {what}"), &last(m), i);
    }
}

// ---------------------------------------------------------------- positions of options

/// Q's `n` calls at `k` written by P, the premium half a KAS a unit.
fn call(w: &W, k: i64, n: i64) -> OLive<OptionBilateral> {
    let s = Series { terms: w.terms(), code: CALL, strike: k, day: w.day() };
    let o = |owner: &Keypair, way: i64, margin: i64, seed: u8| BilateralOrder { tpl: s.hash(), owner: xk(owner), direction: way, left: n, price: KAS / 2, margin, tip: 0, counter_margin: 0, margin_cap: 1_500, min_fill: 0, expiry: 0, fee: 0, first: 0, seed: [seed; 8] };
    let (l, r) = (o(&w.q, 1, 520_000_000, 1), o(&w.p, 2, 10 * KAS, 2));
    let m = option_match(&s, &l, l.value(), &r, r.value(), n, KAS / 2, [LANDED as i64; 2]).expect("the match");
    OLive { s: m.position.clone(), value: m.position.pot() as u64, id: Some(Hash::from_bytes(OID)), op: op(w.k()), daa: LANDED }
}
/// P long `n` units at `e` against Q, 10 KAS each, both sides' time `stamp`.
fn futures(w: &W, n: i64, e: i64, stamp: i64) -> (OLive<OptionBilateral>, Bilateral) {
    let t = w.terms();
    let leg = XLeg { market: t.market, committee: t.committee, scale: SC, price_max: t.price_max, size: n, dir: 1, entry: e };
    let x = Bilateral { t: t.t, legs: vec![leg], a_key: xk(&w.p), b_key: xk(&w.q), a_margin: 10 * KAS, b_margin: 10 * KAS, cooldown: 0, dispute_period: 600, bond_bps: 1_000, a_counter_margin: 0, b_counter_margin: 0, birth: [[1; 8], [2; 8]], count: 1, a_cooldown: stamp, b_cooldown: stamp, fees: vec![] };
    let o = OptionBilateral::of_futures(&x).expect("a futures position");
    (OLive { s: o, value: x.pot() as u64, id: Some(Hash::from_bytes(OID)), op: op(w.k()), daa: LANDED }, x)
}
fn merged(w: &W, f: &OLive<OptionBilateral>, fm: bool, o: &OLive<OptionBilateral>, om: bool, what: &str) -> OLive<OptionBilateral> {
    let coin = w.coin(ob::option_merge_coin_time(f, o, By::Nobody).max(LANDED as i64 + 1_000) as u64);
    let (b, out) = ob::option_merge_tx(&w.lib, &Merged { live: f, marked: fm }, &Merged { live: o, marked: om }, &w.script("KpfBiMergeOption"), By::Nobody, w.payer(&coin)).unwrap_or_else(|e| panic!("{what}: {e}"));
    let sg = w.ok(what, &b);
    let daa = (f.daa.max(o.daa) + 1_100).max(out.x.cooldown as u64);
    nth(&sg, 0, out, daa)
}

/// The `h` of a ticket of `side` on leg `k` of a position of options, as `KpfBiStateOption` builds it.
fn ticket_h(x: &OptionBilateral, side: i64, k: usize, keep_lo: i64, keep_hi: i64) -> [u8; 32] {
    let (mv, lk) = (x.moving(), x.legs[k - 1].bytes());
    let (time, birth) = (165 + 9 * (side as usize - 1), 129 + 9 * side as usize);
    blake2b(&[&x.terms()[..], &mv[time..time + 9], &mv[birth..birth + 9], &lk[..84], &lk[93..102], &sm8(keep_lo), &sm8(keep_hi)].concat())
}

/// `KpfBiStateTicketOption.state`, which no builder makes: `st` on the position (input 0) through the note `n` (input 2,
/// at places 1 and 2), the stater signing; the note again at output 2.
fn ticket_state(w: &W, pos: &OLive<OptionBilateral>, n: &OLive<ExitNote>, st: &Statement, said: &[u8], funds: &[KeyUtxo]) -> OBuilt {
    let mut b = ob::option_state(&w.lib, pos, &w.script("KpfBiStateOption"), st, said, w.payer(funds)).expect("the statement");
    let code = tb::code_of("KpfBiStateTicketOption").expect("the part").to_vec();
    let spk = kaspa_txscript::pay_to_script_hash_script(&code);
    b.entries[1].script_public_key = spk.clone();
    b.tx.outputs[1].script_public_key = spk;
    b.input_labels[1] = "KpfBiStateTicketOption".into();
    let k = n.s.k as usize;
    let (chain, leg) = if k <= pos.s.legs.len() { (pos.s.chain_before(k - 1), pos.s.legs[k - 1].bytes()) } else { ([0; 32], vec![0; 111]) };
    let OPlan::Contract { which, redeem, args, .. } = &mut b.plans[1] else { panic!("a contract") };
    (*which, *redeem) = (OWhich::T("KpfBiStateTicketOption"), code);
    args[0] = places(0, 2, 2);
    let at = args.len() - 2;
    args[at] = bv([n.s.xn().to_vec(), chain.to_vec(), leg].concat());
    // The note, as the object it is, at input and output 2.
    let note = kpf_protocol::thin_artifacts::kit().object(&w.lib, &n.s.hash());
    let nspk = kaspa_txscript::pay_to_script_hash_script(&note);
    let OPlan::Contract { which, entry, .. } = b.plans[0].clone() else { panic!("the object") };
    b.plans.insert(2, OPlan::Contract { which, redeem: note, entry, args: vec![iv(1), iv(1)] });
    b.input_labels.insert(2, "the exit note".into());
    b.entries.insert(2, UtxoEntry::new(n.value, nspk.clone(), n.daa, false, n.id));
    b.tx.inputs.insert(2, TransactionInput::new_with_compute_budget(n.op, vec![], 0, 0));
    b.tx.outputs.insert(2, TransactionOutput { value: n.value, script_public_key: nspk, covenant: Some(CovenantBinding { authorizing_input: 0, covenant_id: n.id.expect("under the id") }) });
    b.output_labels.insert(2, "the exit note again".into());
    b.change = b.change.map(|c| if c >= 2 { c + 1 } else { c });
    b
}

/// A close of the whole by `stater` through a ticket of `side` that pays it `fee`, at `a` a leg of `t0`.
fn ticket_close(x: &OptionBilateral, held: i64, side: i64, a: &[i64], t0: i64, stater: [u8; 32], fee: i64) -> (Statement, PosWithdraw, OptionBilateral) {
    let skip = if x.legs.len() == 1 { 1 } else { 0 };
    let tk = PosWithdraw { side, amount: 0, rows: x.trace(a, t0, skip, (0, 0), None), skip, leave: (skip == 1).then(|| os::leave_of(&x.legs[0])) };
    let bound = x.bound_by(KIND_CLOSE, side, t0, &stater);
    let hd = risk_head(&bound, KIND_CLOSE, t0, &tk.said()).expect("a head");
    let e = close_end(&bound, KIND_CLOSE, &tk, &stater, held, &hd).expect("the end");
    let outs = close_outs(&bound, side, e, &stater, Some(fee)).expect("its entries");
    let st = Statement { position: bound.hash(), dispute_period: x.x.dispute_period, max_delay: x.x.t.late_daa, kind: KIND_CLOSE, t0, arg: tk.arg(), outs, bond: x.bond_of(side), stater_key: stater, held };
    (st, tk, bound)
}

fn disputed(w: &W, sg: &OSigned, st: &Statement, point: i64) -> OLive<Pointed> {
    let obj = nth(sg, 0, *st, st.t0 as u64 + 10);
    let f = w.coin(st.t0 as u64);
    let (b, q) = tb::bilateral_point(&w.lib, &obj, &w.script("KpfStmtDisputePoint"), xk(&w.q), point, w.payer(&f)).expect("the dispute");
    nth(&w.ok("disputed", &b), 0, q, st.t0 as u64 + 20)
}
fn end_is(w: &W, q: &OLive<Pointed>, on: &OptionBilateral, tk: &PosWithdraw, right: bool, what: &str) {
    let (end, risk) = ob::end_names(q.s.st.kind, tk, on);
    for v in [right, !right] {
        let f = w.coin(q.s.st.t0 as u64);
        let (b, found) = ob::option_answer_end(&w.lib, q, on, tk, &w.script(end), &w.script(risk), xk(&w.f), w.payer(&f), Some(v), None).expect("the answer");
        assert_eq!(found, v, "{what}: the verdict stated");
        if v == right { w.ok(what, &b); } else { w.refused(&format!("{what}: the other verdict"), &b, 1) }
    }
}

/// `KpfBiStateTicketOption`, reached with no builder's help: any key places a note (`KpfOfferPlaceOne` reads no `h`), a
/// position of options stands under the notes' id, and anybody states through one. The ticket P placed on its futures
/// position lives after a merge nobody signs with a position of options. SP-2: at a level that keeps nothing, or its
/// time, it closes every leg, where `KpfBiState` takes a ticket's close of a position of one leg alone.
#[test]
fn sp2_a_ticket_on_a_position_of_options() {
    let w = world();
    let c = xk(&w.c);
    let fee = 10_000_000;
    let note = |hu: [u8; 32], lo: i64, after: i64, k: i64, keep_lo: i64| ExitNote { hu, key: xk(&w.p), side: 1, lo, hi: 0, after, expiry: 0, fee, k, keep_lo, keep_hi: 0 };
    let placed = |n: ExitNote| -> OLive<ExitNote> {
        let anchor: Anchor = OLive { s: (), value: KAS as u64, id: Some(Hash::from_bytes(OID)), op: op(w.k()), daa: LANDED };
        let f = vec![KeyUtxo { outpoint: op(30_000 + w.k()), amount: 100 * KAS as u64, daa: LANDED, key: xk(&w.p) }];
        let mut o = n.offer();
        o.to = exit_to(n.after);
        let b = tb::bilateral_offer_place_as(&w.lib, &anchor, &w.script("KpfOfferPlaceBilateral"), &o, (fee + 20_000_000) as u64, Payer { change_to: xk(&w.p), ..w.payer(&f) }).expect("the placement");
        nth(&w.ok("a ticket placed", &b), 0, n, LANDED)
    };
    // P's stop on its first futures leg, placed on that position alone, and one that leaves 4 of its 10 units.
    let (f1, x1) = futures(&w, 10 * SC, P10, 6_500);
    let stop = placed(note(ticket_h_183(&x1, 1, 1, 0, 0).expect("h"), 9 * KAS, 0, 1, 0));
    let part = placed(note(ticket_h_183(&x1, 1, 1, 4 * SC, 0).expect("h"), 9 * KAS, 0, 1, 4 * SC));
    // Merged by nobody with the call P wrote, then with another futures position of the same two.
    let two = merged(&w, &f1, false, &call(&w, 11 * KAS, 10 * SC), true, "the call merged");
    let (f2, _) = futures(&w, 3 * SC, P10, 0);
    let pos = merged(&w, &two, true, &f2, false, "a second futures leg merged");
    let x = &pos.s;
    let held = pos.value as i64;
    assert_eq!(x.legs.len(), 3);
    assert_eq!(ticket_h(x, 1, 1, 0, 0), stop.s.hu, "P's stop is a ticket of the position merged");

    // Before the day C closes the whole at 8.9 through the stop: the state takes it, and the option's row is WRONG.
    let p = 890_000_000;
    let (st, tk, bound) = ticket_close(x, held, 1, &[p, p, p], T0, c, fee);
    let f = w.coin(T0 as u64);
    let sg = w.ok("C's close through the stop, before the day", &ticket_state(&w, &pos, &stop, &st, &tk.said(), &f));
    let q = disputed(&w, &sg, &st, 3);
    let f = w.coin(T0 as u64);
    let (b, v) = ob::option_answer_row(&w.lib, &q, &bound, &tk, &w.script("KpfBiAnswerRowOption"), xk(&w.f), w.payer(&f), None).expect("the row");
    assert!(!v, "a close before the day is WRONG at the option's row");
    w.ok("the option's row WRONG", &b);

    // The part, before the day: leg 1 left 4 units, RIGHT, the rest of the position as it was.
    let u = 6 * SC;
    let tk = PosWithdraw::of_cut(1, fee, x.trace(&[p, p, p], T0, 0, (1, u), None), 1, SC, u);
    let bound = x.bound_by(KIND_WITHDRAW, 1, T0, &c);
    let hd = risk_head(&bound, KIND_WITHDRAW, T0, &tk.said()).expect("a head");
    let (outs, _) = withdraw_end(&bound, KIND_WITHDRAW, T0, &tk, &c, held, &hd, None).expect("the part's outputs");
    let st = Statement { position: bound.hash(), dispute_period: 600, max_delay: 100, kind: KIND_WITHDRAW, t0: T0, arg: tk.arg(), outs, bond: x.bond_of(1), stater_key: c, held };
    let f = w.coin(T0 as u64);
    let sg = w.ok("C's part through the ticket", &ticket_state(&w, &pos, &part, &st, &tk.said(), &f));
    end_is(&w, &disputed(&w, &sg, &st, 0), &bound, &tk, true, "C's part RIGHT");
    let f = w.coin(T0 as u64);
    w.refused("the part through the stop, which keeps nothing", &ticket_state(&w, &pos, &stop, &st, &tk.said(), &f), 1);

    // From the day the stop closes the whole: the call, leg 1 and leg 3, which no ticket names. RIGHT, applied, C paid.
    let d = w.day();
    let (st, tk, bound) = ticket_close(x, held, 1, &[p, p, p], d, c, fee);
    let f = w.coin(d as u64);
    let good = ticket_state(&w, &pos, &stop, &st, &tk.said(), &f);
    let sg = w.ok("C's close through the stop, at the day", &good);
    assert!(sg.tx.outputs[2].script_public_key == thb::hash_spk(&w.lib, &stop.s.hash()), "the note again");
    end_is(&w, &disputed(&w, &sg, &st, 0), &bound, &tk, true, "SP-2: the whole closed by a stop of one leg, RIGHT");
    let obj = nth(&sg, 0, st, d as u64 + 10);
    let f = w.coin(d as u64);
    let sa = w.ok("applied", &tb::bilateral_apply(&w.lib, &obj, &w.script("KpfStmtApply"), w.payer(&f)).expect("the apply"));
    let to_c: u64 = sa.tx.outputs.iter().filter(|o| o.script_public_key == kpf_protocol::tx::p2pk_spk(&c)).map(|o| o.value).sum();
    assert_eq!(to_c, (fee + st.bond) as u64, "C has the fee and its bond");
    assert!(sa.tx.outputs.iter().all(|o| o.covenant.is_none_or(|c| c.covenant_id != Hash::from_bytes(OID))), "nothing of the position goes on");

    // What it refuses: a price above the level; another key's note; a fee not the note's; a note not written again.
    let (st2, tk2, _) = ticket_close(x, held, 1, &[P10, P10, P10], d, c, fee);
    let f = w.coin(d as u64);
    w.refused("a price above the level", &ticket_state(&w, &pos, &stop, &st2, &tk2.said(), &f), 1);
    let theirs = OLive { s: ExitNote { key: c, ..stop.s }, ..stop.clone() };
    w.refused("C's own note of the same words", &ticket_state(&w, &pos, &theirs, &st, &tk.said(), &f), 1);
    let (st3, tk3, _) = ticket_close(x, held, 1, &[p, p, p], d, c, 2 * fee);
    w.refused("twice the note's fee", &ticket_state(&w, &pos, &stop, &st3, &tk3.said(), &f), 1);
    let mut taken = good.clone();
    taken.tx.outputs[2].value -= 1;
    w.refused("a sompi taken from the note", &taken, 1);

    // A ticket on the option's leg: its time at the day or after, and no level.
    for (what, lo, after, right) in [("at the day", 0, d, true), ("a time before the day", 0, d - 100, false), ("a level", 12 * KAS, d, false)] {
        let n = placed(note(ticket_h(x, 1, 2, 0, 0), lo, after, 2, 0));
        let f = w.coin(d as u64);
        let b = ticket_state(&w, &pos, &n, &st, &tk.said(), &f);
        if right { w.ok(what, &b); } else { w.refused(what, &b, 1) }
    }
    // No other part takes a ticket, and this one takes no statement without.
    for name in ["KpfBiStateWithdrawOption", "KpfBiStateCloseOption"] {
        let mut b = good.clone();
        let code = tb::code_of(name).expect("a part").to_vec();
        let spk = kaspa_txscript::pay_to_script_hash_script(&code);
        b.entries[1].script_public_key = spk.clone();
        b.tx.outputs[1].script_public_key = spk;
        let OPlan::Contract { redeem, .. } = &mut b.plans[1] else { panic!("a contract") };
        *redeem = code;
        w.refused(name, &b, 1);
    }
}

// ---------------------------------------------------------------- the companions

/// The companion `name` alone on `args`: whether it takes them.
fn takes(name: &str, args: &[Arg]) -> bool {
    let code = tb::code_of(name).expect("a script").to_vec();
    let spk = kaspa_txscript::pay_to_script_hash_script(&code);
    let lib = Hash::from_bytes([0x6c; 32]);
    let abi = kpf_protocol::thin_artifacts::base(name).expect("its artifact");
    let vals: Vec<ArtifactValue> = args.iter().map(|a| if let Arg::V(v) = a { v.clone() } else { panic!("no signature") }).collect();
    let mut sig = silverscript_abi::encode_contract_entry_sig_script(abi, abi.contracts.keys().next().expect("one contract"), "risk", &vals).expect("encoded");
    sig.extend(kpf_protocol::tx::push_data(&code));
    let out = TransactionOutput { value: 9 * KAS as u64 + 200_000, script_public_key: spk.clone(), covenant: Some(CovenantBinding { authorizing_input: 0, covenant_id: lib }) };
    let tx = Transaction::new(1, vec![TransactionInput::new_with_compute_budget(op(7), sig, 0, 0)], vec![out], 0, kaspa_consensus_core::subnets::SUBNETWORK_ID_NATIVE, 0, vec![]);
    kpf_protocol::verify::run_inputs(&tx, &[UtxoEntry::new(9 * KAS as u64, spk, LANDED, false, Some(lib))], kpf_protocol::verify::Meter::Unlimited)[0].is_ok()
}

fn rng(mut seed: u64) -> impl FnMut(i64) -> i64 {
    move |m| {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        ((seed >> 33) as i64) % m
    }
}

/// A random position of `n` legs of one market, sizes from one unit to 2,000 units of the scale.
fn random_position(w: &W, n: usize, next: &mut impl FnMut(i64) -> i64) -> (OptionBilateral, Vec<i64>) {
    let t = w.terms();
    let a = [1, 7, KAS / 1_000, KAS, 9 * KAS, t.price_max / 1_000][next(6) as usize].clamp(1, t.price_max) + next(9);
    let mut legs = vec![];
    for k in 0..n {
        let size = [1, 2, 3, 5, SC - 1, SC + next(SC), 40 * SC + next(SC), 2_000 * SC][next(8) as usize];
        let near = (a + [0, 1, -1, a / 20, -(a / 20), a / 3][next(6) as usize]).clamp(1, t.price_max);
        legs.push(if n > 1 && (k == 0 || next(2) == 0) {
            Leg::futures(t.market, t.committee, SC, size, next(2) == 0, near)
        } else {
            let mut l = Leg::option(t.market, t.committee, SC, size, next(2) == 0, next(2) == 0, near, T0 + 20_000, next(a.min(KAS) + 1));
            l.line = next(2);
            l
        }.with_limit(t.price_max));
    }
    let mut x = call(w, 11 * KAS, 10 * SC).s;
    x.legs = legs;
    x.x.count = n as i64;
    (x, vec![a; n])
}

/// Where the search's answer turns, a sompi of the side's margin at a time: the companion that tries every cut takes one
/// answer and not the other; the one that checks a proof never takes what it refuses, whatever cut is named and whatever
/// the weights (none, all of one, halves, all of every one, and the ones made for the position a few sompi away); it
/// takes nothing at another time than the statement's.
#[test]
fn sp_the_companions_at_the_edge() {
    let w = world();
    let mut next = rng(4_107);
    const ALL: i64 = 1 << 30;
    let corners: [[i64; 4]; 7] = [[0; 4], [ALL, 0, ALL, ALL], [0, ALL, ALL, ALL], [ALL / 2, ALL / 2, ALL, ALL], [ALL / 2, ALL / 2, ALL / 2, 0], [ALL, 0, 0, 0], [0, 0, ALL, ALL]];
    let sm = |v: &[i64]| bv(v.iter().flat_map(|x| sm8(*x)).collect());
    let (mut turns, mut points, mut left, mut tried, mut shown) = (0, 0, 0, 0, [0; 2]);
    for round in 0..90 {
        let n = [1, 1, 1, 1, 2, 3][round % 6];
        let source = if n == 1 { "KpfBiRiskOption" } else { "KpfBiRiskOptionLegs" };
        let (search, all) = (format!("{source}Search"), format!("{source}All"));
        let (x0, a) = random_position(&w, n, &mut next);
        for side in [1i64, 2] {
            let at = |m: i64| {
                let mut x = x0.clone();
                (x.x.a_margin, x.x.b_margin) = if side == 1 { (m, 5 * KAS) } else { (5 * KAS, m) };
                let tk = PosWithdraw { side, amount: 0, rows: x.trace(&a, T0, 0, (0, 0), None), skip: 0, leave: None };
                let said = tk.said();
                let hd = risk_head(&x, KIND_LIQUIDATE, T0, &said);
                (x, said, hd)
            };
            // (The least margin at which some cut restores, by halves; the search's answer rises with the margin.)
            let found = |m: i64| at(m).2.map(|h| h.found);
            let (mut lo, mut hi) = (0i64, 1i64 << 50);
            if found(lo) != Some(0) || found(hi) != Some(1) {
                continue;
            }
            while hi - lo > 1 {
                let m = lo + (hi - lo) / 2;
                if found(m) == Some(1) { hi = m } else { lo = m }
            }
            turns += 1;
            for d in [-40, -32, -9, -2, -1, 0, 1, 9, 33] {
                let m = hi + d;
                if m < 0 { continue }
                let (x, said, Some(hd)) = at(m) else { continue };
                let other = RiskHead { found: 1 - hd.found, ..hd.clone() };
                let args = |hd: &RiskHead, t0: i64, proof: Arg| {
                    let mut v = ob::risk_args(&x, KIND_LIQUIDATE, T0, &said, hd);
                    let l = v.len();
                    v[l - 1] = proof;
                    v[l - 3] = iv(t0);
                    v
                };
                points += 1;
                assert!(takes(&all, &args(&hd, T0, sm(&[]))) && !takes(&all, &args(&other, T0, sm(&[]))), "round {round}, side {side}, {d}: the search takes the model's answer alone");
                match os::search_proof(&x, KIND_LIQUIDATE, T0, &said) {
                    Some(p) => {
                        assert!(takes(&search, &args(&hd, T0, bv(p.clone()))), "round {round}, side {side}, {d}: the proof made is taken");
                        assert!(!takes(&search, &args(&hd, T0 + 1, bv(p))), "at another time");
                        shown[hd.found as usize] += 1;
                    }
                    None => left += 1,
                }
                if hd.found == 1 {
                    let mut ws: Vec<Vec<i64>> = corners.iter().map(|c| c.repeat(n)).collect();
                    for back in [40, 200] {
                        let (y, s2, _) = at((m - back).max(0));
                        if let Some(p) = os::search_proof(&y, KIND_LIQUIDATE, T0, &s2) {
                            ws.push(p.chunks(8).map(|c| i64::from_le_bytes(c.try_into().expect("eight"))).collect());
                        }
                    }
                    for p in ws {
                        assert!(!takes(&search, &args(&other, T0, sm(&p))), "round {round}, side {side}, {d}: weights {p:?} say none restores where one does");
                        tried += 1;
                    }
                } else {
                    for q in 0..7i64 {
                        for s in [-1, 0, 1, 2] {
                            let k = next(n as i64);
                            let p = if n == 1 { sm(&[q, s, 0, 0]) } else { sm(&[k, q, s, 0]) };
                            assert!(!takes(&search, &args(&other, T0, p)), "round {round}, side {side}, {d}: corner {q} and {s} said to restore");
                            tried += 1;
                        }
                    }
                }
                // (Weights outside nothing and one, and a proof of another length.)
                for p in [vec![ALL, 1, 0, 0], vec![-1, 0, 0, 0], vec![0, 0, ALL + 1, 0], vec![0, 0, 0, -1]] {
                    let none = RiskHead { found: 0, ..hd.clone() };
                    let all_one = x.legs.iter().all(|l| l.size < 2);
                    if n == 1 || !all_one {
                        let short = x.legs.iter().any(|l| l.size >= 2);
                        assert!(!(short || n == 1) || !takes(&search, &args(&none, T0, sm(&p.repeat(n)))), "round {round}: weights {p:?}");
                    }
                }
                assert!(!takes(&search, &args(&hd, T0, sm(&[0; 5]))), "a proof of 40 bytes");
            }
        }
    }
    println!("{turns} turns, {points} points: {} shown none, {} shown a cut, {left} left to the search that tries every cut; {tried} false proofs refused", shown[0], shown[1]);
    assert!(turns > 30 && shown[0] > 40 && shown[1] > 40 && left > 0);
}

/// A whole liquidation of five option legs answered beside the companion that tries every cut, as where no proof can be
/// made: taken, and within what a node relays, so that no statement is left without an answer.
#[test]
fn sp_the_search_of_five_legs_is_relayed() {
    let w = world();
    let t = w.terms();
    let mut x = call(&w, 11 * KAS, 10 * SC).s;
    x.legs = (0..5).map(|i| { let mut l = Leg::option(t.market, t.committee, SC, 10 * SC, i % 2 == 0, true, (9 + i) * KAS, T0 + 20_000, KAS / 2); l.line = 1; l.with_limit(t.price_max) }).collect();
    x.x.count = 5;
    (x.x.a_margin, x.x.b_margin) = (KAS, 40 * KAS);
    let a = [30 * KAS; 5];
    let held = x.pot();
    let side = 1;
    let rows = x.trace(&a, T0, 0, (0, 0), None);
    let mut tk = PosWithdraw { side, amount: 0, rows, skip: 0, leave: None };
    let key = xk(&w.q);
    let bound = x.bound_by(KIND_LIQUIDATE, side, T0, &x.x.b_key);
    let r = *tk.rows.last().expect("a row");
    let due = (x.x.a_margin + r.gain).clamp(0, held);
    tk.amount = (r.wa.max(r.wb) / 10_000 * 50).min(due);
    let st = Statement { position: bound.hash(), dispute_period: 600, max_delay: 100, kind: KIND_LIQUIDATE, t0: T0, arg: tk.arg(), outs: Outs::of(&[kpf_protocol::thin::Out { key: true, to: key, value: held }]).expect("an entry"), bond: x.bond_of(2), stater_key: x.x.b_key, held };
    let q = kpf_protocol::thin::Pointed { st, disputer: key, point: 0 };
    let live = OLive { value: (held + 2 * st.bond) as u64, s: q, id: Some(Hash::from_bytes(OID)), op: op(w.k()), daa: T0 as u64 + 20 };
    let f = w.coin(T0 as u64);
    let (end, risk) = ob::end_names(KIND_LIQUIDATE, &tk, &bound);
    let (b, right) = ob::option_answer_end(&w.lib, &live, &bound, &tk, &w.script(end), &w.script(risk), xk(&w.f), w.payer(&f), None, None).expect("the answer");
    let shown = w.ok("answered with a proof", &b);
    let i = b.input_labels.iter().position(|l| l.starts_with("KpfBiRiskOptionLegs")).expect("the companion");
    let mut s = b.clone();
    let code = tb::code_of("KpfBiRiskOptionLegsAll").expect("the part").to_vec();
    let (was, spk) = (s.entries[i].script_public_key.clone(), kaspa_txscript::pay_to_script_hash_script(&code));
    s.entries[i].script_public_key = spk.clone();
    for o in s.tx.outputs.iter_mut().filter(|o| o.script_public_key == was) {
        o.script_public_key = spk.clone();
    }
    let OPlan::Contract { which, redeem, args, .. } = &mut s.plans[i] else { panic!("a contract") };
    (*which, *redeem) = (OWhich::T("KpfBiRiskOptionLegsAll"), code);
    *args.last_mut().expect("the proof") = bv(vec![]);
    let all = w.ok("answered by the search", &s);
    println!("five legs, the verdict {right}: with a proof {:?}, by the search {:?}", shown.mass, all.mass);
    // (An option end's transient mass is past the 100,000 the tool holds other answers to, and a node takes it to a
    // block's 1,000,000: decision 75 of docs/DESIGN-OPTIONS.md.)
    assert!(all.mass.compute <= STANDARD_MASS_MAX && all.mass.storage <= STANDARD_MASS_MAX && all.mass.within_block_limits(), "the search is relayed: {:?}", all.mass);
}

// ---------------------------------------------------------------- names

/// Every address a script of the library holds of another script of it: the whole list.
#[test]
fn sp_who_names_whom() {
    let names = tb::bilateral_lib_names();
    let hashes: Vec<Vec<u8>> = names.iter().map(|n| tb::bilateral_script_spk(n).expect("a script").script()[2..34].to_vec()).collect();
    let mut got = vec![];
    for a in &names {
        let code = tb::code_of(a).expect("pinned");
        for (b, h) in names.iter().zip(&hashes) {
            if a != b && code.windows(32).any(|x| x == &h[..]) {
                got.push(format!("{a} {b}"));
            }
        }
    }
    got.sort();
    let mut want = vec![];
    let mut put = |a: &str, v: &[&str]| want.extend(v.iter().map(|b| format!("{a} {b}")));
    let (r, l) = ("KpfBiRiskOption", "KpfBiRiskOptionLegs");
    for (a, s) in [("KpfBiAnswerCloseOption", r), ("KpfBiAnswerCloseOptionBehind", r), ("KpfBiAnswerCloseOptionLegs", l)] {
        put(a, &[&format!("{s}Plain"), &format!("{s}Search"), &format!("{s}All")]);
    }
    for (a, s) in [("KpfBiAnswerWithdrawOption", r), ("KpfBiAnswerWithdrawOptionBehind", r), ("KpfBiAnswerWithdrawOptionLegs", l)] {
        put(a, &[&format!("{s}Plain"), &format!("{s}Cut")]);
    }
    for a in ["KpfBiAnswerNoPrice", "KpfBiAnswerPrice", "KpfBiAnswerPriceBehind", "KpfBiAnswerPriceHoldingFee", "KpfBiAnswerPriceHoldingFeeBehind", "KpfBiAnswerPriceLegsBehind", "KpfBiAnswerPriceOption", "KpfBiAnswerPriceToken"] {
        put(a, &["KpfPriceCite"]);
    }
    put("KpfBiApplyWithdrawBehind", &["KpfResSettleBilateral"]);
    put("KpfOrderMatchBehind", &["KpfResTakeLeg"]);
    put("KpfOrderMatchWrittenOption", &["KpfResTakeOption"]);
    put("KpfOrderEndFirmBehind", &["KpfOrderMatchBehind", "KpfResTakeLeg"]);
    put("KpfOrderEndFirmOption", &["KpfOrderMatchWrittenOption", "KpfResTakeOption"]);
    want.sort();
    assert_eq!(got, want);
}

/// A genesis with one name in another's place, for each of the 61 scripts the split made: refused by the check, which
/// names the one not there.
#[test]
fn sp_a_genesis_of_other_scripts() {
    let w = world();
    assert_eq!(tb::bilateral_lib_check(&w.genesis).expect("a library"), w.lib);
    let split: Vec<&str> = kpf_protocol::split::names().collect();
    for (i, n) in split.iter().enumerate() {
        let (spk, other) = (tb::bilateral_script_spk(n).expect("a script"), split[(i + 1) % split.len()]);
        let mut g = w.genesis.clone();
        for o in g.outputs.iter_mut().filter(|o| o.script_public_key == spk) {
            o.script_public_key = tb::bilateral_script_spk(other).expect("a script");
        }
        let e = tb::bilateral_lib_check(&g).expect_err("a name is not there").to_string();
        assert!(e.contains(n), "{n} written as {other}: {e}");
        // (The one name's bytes twice and all there: the id is of other outputs.)
        let mut g = w.genesis.clone();
        let extra = g.outputs.iter().find(|o| o.script_public_key == spk).expect("there").clone();
        g.outputs.push(extra);
        assert!(tb::bilateral_lib_check(&g).is_err(), "{n} written once more after the genesis was made");
    }
    // A source's own name is no script to write.
    assert!(kpf_protocol::split::PARTS.iter().all(|p| tb::bilateral_script_spk(p.source).is_err()));
}

// ---------------------------------------------------------------- the give-back

/// The give-back asks neither the kind 2 nor one entry of a mark on a position of options, as the option's own did. No
/// script states another: the statement with a second entry, or of kind 3, is refused by each part that states on such a
/// position. And had one been written, it is given back whole: the position holds what it held.
#[test]
fn sp_a_mark_of_options_with_two_items() {
    let w = world();
    let mut x = call(&w, 11 * KAS, 10 * SC).s;
    (x.sid_b, x.x.b_margin) = ([0x77; 32], 0);
    let pos = OLive { value: (x.pot() + BEHIND_LEAST) as u64, s: x.clone(), id: Some(Hash::from_bytes(OID)), op: op(w.k()), daa: LANDED };
    let held = pos.value as i64;
    let s = kpf_protocol::option_behind::mark_by(&x, 0, 10 * KAS, T0, held, None).expect("the holder's mark");
    let f = w.coin(T0 as u64);
    let b = ob::option_state(&w.lib, &pos, &w.script("KpfBiStateOptionBehind"), &s.st, &s.tk.said(), w.payer(&f)).expect("stated");
    w.ok("the mark as the tool states it", &b);
    let e = s.st.outs.list()[0];
    let two = Statement { outs: Outs::mark_paying(e.to, e.value - 20_000_000, Some((xk(&w.c), 20_000_000))), ..s.st };
    let extra = Statement { outs: Outs::mark_paying(e.to, e.value, Some((xk(&w.c), 20_000_000))), ..s.st };
    for (what, st) in [("two entries", two), ("two entries, the first whole", extra), ("kind 3", Statement { kind: KIND_LIQUIDATE, ..s.st }), ("kind 3, two entries", Statement { kind: KIND_LIQUIDATE, ..two })] {
        for part in ["KpfBiStateChangeHeldOption", "KpfBiStateCloseHeldOption", "KpfBiStateMarkWrittenOption", "KpfBiStateCloseWrittenOption"] {
            let mut b = ob::option_state(&w.lib, &pos, &w.script("KpfBiStateOptionBehind"), &st, &s.tk.said(), w.payer(&f)).expect("built");
            let code = tb::code_of(part).expect("a part").to_vec();
            let spk = kaspa_txscript::pay_to_script_hash_script(&code);
            b.entries[1].script_public_key = spk.clone();
            b.tx.outputs[1].script_public_key = spk;
            let OPlan::Contract { redeem, .. } = &mut b.plans[1] else { panic!("a contract") };
            *redeem = code;
            w.refused(&format!("{part}: {what}"), &b, 1);
        }
        // An object no script can write, given back.
        let on = x.bound_by(KIND_WITHDRAW, 1, T0, &s.st.stater_key);
        let obj = OLive { s: st, value: (held + st.bond) as u64, id: pos.id, op: op(w.k()), daa: T0 as u64 + 10 };
        let real = OLive { s: s.st, ..obj.clone() };
        let f = w.coin(T0 as u64 + 1_000);
        let mut b = ob::option_mark_back_tx(&w.lib, &real, &on, &s.tk, &w.script("KpfBiGiveBackBehind"), xk(&w.c), w.payer(&f)).expect("the give-back");
        let redeem = kpf_protocol::thin_artifacts::kit().object(&w.lib, &st.hash());
        b.entries[0].script_public_key = kaspa_txscript::pay_to_script_hash_script(&redeem);
        let OPlan::Contract { redeem: r, .. } = &mut b.plans[0] else { panic!("the object") };
        *r = redeem;
        let OPlan::Contract { args, .. } = &mut b.plans[1] else { panic!("the script") };
        (args[5], args[8]) = (iv(st.kind), bv(st.outs.bytes()));
        let sg = w.ok(&format!("given back: {what}"), &b);
        assert_eq!(sg.tx.outputs[0].value as i64, held, "the position holds what it held");
    }
}

