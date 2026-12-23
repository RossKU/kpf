//! Review SP: one script a call (docs/DESIGN-SPLIT.md, "Review SP" and "The corrections of review SP"), at the engine.
//! Every transaction runs the pinned scripts. Each finding's attack is kept, and refused.
//!
//! - `sp1_a_stand_leaves_the_matches_their_window`: SP-1. `stand` spends a copy of the match only once it stood 40 DAA, so
//!   that whoever stands every copy as often as it may leaves each match 20 DAA of every 40.
//! - `sp2_a_ticket_on_a_position_of_options`: SP-2. A ticket placed before a merge nobody signs lives after it, and takes
//!   out or parts its own leg alone; `sp2_a_ticket_of_an_option_leg`: the same of an option's leg, at its day.
//! - `sp2_a_merge_and_a_ticket_on_both_forms`: which merges end a ticket, of futures and of options: the same ones.
//! - `sp3_a_companion_runs_beside_its_answer`: SP-3. A companion's copy is spent beside an end that names it alone.
//! - `sp4_no_part_cuts_an_ended_option`: SP-4, found while SP-2 was closed: such a part wrote a base below nothing, on
//!   which no statement is taken.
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
use kpf_protocol::bilateral::{Bilateral, BilateralOrder, BilateralTerms, By, Shown};
use kpf_protocol::bilateral_build::{self as tb};
use kpf_protocol::cmarket::CMarket;
use kpf_protocol::committee::blake2b;
use kpf_protocol::cross::{XLeg, XTerms};
use kpf_protocol::either::{EitherOrder, BEHIND_LEAST, TAKES_BEHIND};
use kpf_protocol::either_build::{self as eb, Behind};
use kpf_protocol::exit::{self, ticket_h_183, ExitNote};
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
/// `stand` asks the end's 40: the attack, each copy stood every 19 DAA, is refused at every age below it, and whoever
/// stands every copy as often as it may leaves each match the 20 DAA before the next.
#[test]
fn sp1_a_stand_leaves_the_matches_their_window() {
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
    let open = LANDED + 600;
    let m0 = w.ok("the match at the rest's end, on a copy nobody touched", &at(&matched(&copies[0]), open));
    // Each copy is stood just before the rest's end, and again as soon as it may be, all the open minute.
    let (mut spent, mut cost) = (0u64, 0u64);
    let mut t = open - 1;
    while t < open + 600 {
        for c in copies.iter_mut() {
            let f = w.coin(LANDED);
            let sg = w.ok("a copy stands", &stand(&w, c, &f, t));
            *c = LibScript { op: TransactionOutpoint { transaction_id: sg.tx.id(), index: 0 }, value: sg.tx.outputs[0].value, daa: t, ..c.clone() };
            cost += sg.fee + 200_000;
            spent += 1;
            for age in [1, 19, 20, 39] {
                let f = w.coin(LANDED);
                w.refused("a copy stands again too soon", &stand(&w, c, &f, t + age), 0);
            }
        }
        for c in &copies {
            w.refused("a match on a copy 19 DAA old", &at(&matched(c), t + 19), 2);
            w.ok("the match, 20 DAA after a stand", &at(&matched(c), t + 20));
            w.ok("and in the last DAA before the next", &at(&matched(c), t + 39));
        }
        t += 40;
    }
    // The end waits as long as it did, and its own stand holds it back by nothing.
    let last = copies[0].daa;
    let end = |copy: &LibScript, lock: u64| {
        let f = w.coin(LANDED);
        let terms = w.terms().bytes();
        let firm = eb::Firm { reserve: &bk.r, take: &take, end: &w.script("KpfOrderEndFirmBehind"), terms: &terms };
        at(&eb::cancel_behind(&w.lib, &bk.long, Some(&firm), copy, w.payer(&f)).expect("the end"), lock)
    };
    let e = end(&copies[0], last + 40);
    let i = e.input_labels.iter().position(|l| l == "KpfOrderEndFirmBehind").expect("the end's copy");
    w.refused("the owner's end 39 DAA after", &end(&copies[0], last + 39), i);
    w.ok("and at 40", &e);
    w.ok("on copies nobody touched, at the end of the open minute", &end(&w.copies("KpfOrderMatchBehind")[1], LANDED + 1_200));
    // A copy more made of one that just stood: a copy is made at any age, and each is one more to hold.
    let f = w.coin(LANDED);
    let lc = w.ok("a copy more by KpfLibCopy, of one just stood", &tb::bilateral_lib_copy(&w.lib, &w.script("KpfLibCopy"), &copies[0], 1, w.payer(&f)).expect("a copy"));
    // The option's match, the same rule.
    let o = w.copies("KpfOrderMatchWrittenOption").remove(0);
    let f = w.coin(LANDED);
    w.refused("the option's match stands too soon", &stand(&w, &o, &f, o.daa + 39), 0);
    let option = w.ok("and at 40", &stand(&w, &o, &f, o.daa + 40));
    let kas = |s: u64| s as f64 / KAS as f64;
    println!("{spent} stands of two copies in the open minute: {:.4} KAS, each match held 20 DAA of every 40; one stand {:.5} (the option's {:.5}); a match of one's own {:.5}; a copy more {:.5} and {} KAS put away", kas(cost), kas(cost / spent), kas(option.fee + 200_000), kas(m0.fee + 400_000), kas(lc.fee + 200_000), kas(lc.tx.outputs[2].value));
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

/// The ticket of these words that `key` places (`KpfOfferPlaceOne`, which reads no `h`).
fn placed(w: &W, key: &Keypair, n: ExitNote) -> OLive<ExitNote> {
    let anchor: Anchor = OLive { s: (), value: KAS as u64, id: Some(Hash::from_bytes(OID)), op: op(w.k()), daa: LANDED };
    let f = vec![KeyUtxo { outpoint: op(30_000 + w.k()), amount: 100 * KAS as u64, daa: LANDED, key: xk(key) }];
    let b = tb::bilateral_offer_place_as(&w.lib, &anchor, &w.script("KpfOfferPlaceBilateral"), &n.offer(), (n.fee + 20_000_000) as u64, Payer { change_to: xk(key), ..w.payer(&f) }).expect("the placement");
    nth(&w.ok("a ticket placed", &b), 0, n, LANDED)
}
fn applied(w: &W, sg: &OSigned, st: &Statement) -> OSigned {
    let obj = nth(sg, 0, *st, st.t0 as u64 + 10);
    let f = w.coin(st.t0 as u64);
    w.ok("applied", &tb::bilateral_apply(&w.lib, &obj, &w.script("KpfStmtApply"), w.payer(&f)).expect("the apply"))
}
fn paid_to(tx: &Transaction, key: &[u8; 32]) -> i64 {
    tx.outputs.iter().filter(|o| o.script_public_key == kpf_protocol::tx::p2pk_spk(key)).map(|o| o.value as i64).sum()
}

/// SP-2. A stop P placed on its futures position lives after a merge nobody signs with a position of options. Its level
/// that keeps nothing closed every leg; it takes its own leg out, before the day as at it, and the others go on. A level
/// that keeps units parts its leg. On a position of one leg it closes it. Any key states each.
#[test]
fn sp2_a_ticket_on_a_position_of_options() {
    let w = world();
    let c = xk(&w.c);
    let fee = 10_000_000;
    let note = |hu: [u8; 32], keep_lo: i64| ExitNote { hu, key: xk(&w.p), side: 1, lo: 9 * KAS, hi: 0, after: 0, expiry: 0, fee, k: 1, keep_lo, keep_hi: 0 };
    let (f1, x1) = futures(&w, 10 * SC, P10, 6_500);
    let stop = placed(&w, &w.p, note(ticket_h_183(&x1, 1, 1, 0, 0).expect("h"), 0));
    let part = placed(&w, &w.p, note(ticket_h_183(&x1, 1, 1, 4 * SC, 0).expect("h"), 4 * SC));
    // Merged by nobody with the call P wrote, then with another futures position of the same two.
    let two = merged(&w, &f1, false, &call(&w, 11 * KAS, 10 * SC), true, "the call merged");
    let (f2, _) = futures(&w, 3 * SC, P10, 0);
    let pos = merged(&w, &two, true, &f2, false, "a second futures leg merged");
    let x = &pos.s;
    let held = pos.value as i64;
    assert_eq!((x.legs.len(), stop.s.on_option(x), part.s.on_option(x)), (3, Some(stop.s), Some(part.s)), "both are tickets of the position merged");
    let state = w.script("KpfBiStateOption");

    // The attack: the whole closed through the stop, before the day and at it.
    let p = 890_000_000;
    let d = w.day();
    for t0 in [T0, d] {
        let (st, tk, _) = ticket_close(x, held, 1, &[p, p, p], t0, c, fee);
        let f = w.coin(t0 as u64);
        w.refused("SP-2: every leg closed through a stop of one", &ob::option_state_exit(&w.lib, &pos, &stop, &state, &st, &tk.said(), w.payer(&f)).expect("built"), 1);
    }

    // What the stop does: leg 1 out at 8.9, the call and leg 3 as they were, C paid the fee. RIGHT, and applied.
    for (t0, a) in [(T0, p), (d, p)] {
        let f = w.coin(t0 as u64);
        let (b, s) = ob::option_ticket(&w.lib, &pos, &stop, &state, &[a; 3], t0, c, w.payer(&f)).expect("the leg out");
        let sg = w.ok("C takes leg 1 out through the stop", &b);
        println!("a leg out through a ticket: {} bytes, fee {:.5} KAS, stated beside {}", sg.mass.size, sg.fee as f64 / KAS as f64, b.input_labels[1]);
        assert!(b.refused_by_other_parts(&w.keys).expect("only the ticket's part takes it") >= 2);
        assert!(sg.tx.outputs[2].script_public_key == thb::hash_spk(&w.lib, &stop.s.hash()) && sg.tx.outputs[2].value == stop.value, "the note again");
        let bound = x.bound_by(KIND_WITHDRAW, 1, t0, &c);
        for i in 0..3 {
            assert!(os::row_right(&bound, KIND_WITHDRAW, t0, &s.tk, &c, i), "row {i} is right");
        }
        end_is(&w, &disputed(&w, &sg, &s.st, 0), &bound, &s.tk, true, "leg 1 out RIGHT");
        // (Its rows, each answered by its script.)
        for i in 1..=3 {
            let q = disputed(&w, &sg, &s.st, 2 * i - 1);
            let f = w.coin(t0 as u64);
            let name = ob::row_answer_name(&bound, &s.tk, 2 * i - 1).expect("a row");
            let (b, v) = ob::option_answer_row_at(&w.lib, &q, &bound, &s.tk, 2 * i - 1, &w.script(name), xk(&w.f), w.payer(&f), None).expect("the row");
            assert!(v, "row {i}");
            w.ok("the row RIGHT", &b);
        }
        let after = s.after.clone().expect("the position after");
        assert_eq!((after.legs.len(), after.x.count % 1_000), (2, 2));
        assert_eq!(after.legs.iter().map(|l| (l.is_option(), l.size)).collect::<Vec<_>>(), vec![(true, 10 * SC), (false, 3 * SC)], "the legs nobody named");
        assert!(stop.s.on_option(&after).is_some() == (after.legs[1].dir == x.legs[0].dir), "leg 3 is of leg 1's market and direction: the ticket names it now");
        let sa = applied(&w, &sg, &s.st);
        assert_eq!(paid_to(&sa.tx, &c), fee + s.st.bond, "C has the fee and its bond");
        let on = nth(&sa, 0, after.clone(), t0 as u64 + 720);
        assert!(sa.tx.outputs[0].script_public_key == thb::hash_spk(&w.lib, &after.hash()), "the position goes on");
        // And it is a position like any other: the call withdrawn from by its writer.
        let t = t0 + 10_000;
        if t0 == T0 {
            let s = after.take(1, 0, &[P10, P10], t, on.value as i64, (0, 0), None).expect("a withdrawal of nothing");
            let f = w.coin(t as u64);
            w.ok("P states on what stays", &ob::option_state(&w.lib, &on, &state, &s.st, &s.tk.said(), w.payer(&f)).expect("built"));
        }
    }

    // A lie in it is refused or WRONG: another leg out than the ticket's; its units; a price short of the level; no fee.
    let f = w.coin(T0 as u64);
    let (good, s) = ob::option_ticket(&w.lib, &pos, &stop, &state, &[p; 3], T0, c, w.payer(&f)).expect("the leg out");
    let restate = |tk: &PosWithdraw, outs: Outs| Statement { arg: tk.arg(), outs, ..s.st };
    let other = PosWithdraw { skip: 3, rows: x.trace(&[p; 3], T0, 3, (0, 0), None), leave: Some(os::leave_of(&x.legs[2])), ..s.tk.clone() };
    w.refused("leg 3 out through a ticket of leg 1", &ob::option_state_exit(&w.lib, &pos, &stop, &state, &restate(&other, s.st.outs), &other.said(), w.payer(&f)).expect("built"), 1);
    let (head, units) = s.tk.leave.expect("the leg");
    let half = PosWithdraw { leave: Some((head, units / 2)), ..s.tk.clone() };
    w.refused("half its units said", &ob::option_state_exit(&w.lib, &pos, &stop, &state, &restate(&half, s.st.outs), &half.said(), w.payer(&f)).expect("built"), 1);
    let free = PosWithdraw { amount: 2 * fee, ..s.tk.clone() };
    w.refused("twice the fee", &ob::option_state_exit(&w.lib, &pos, &stop, &state, &restate(&free, s.st.outs), &free.said(), w.payer(&f)).expect("built"), 1);
    let theirs = OLive { s: ExitNote { key: c, ..stop.s }, ..stop.clone() };
    w.refused("C's own note of the same words", &ob::option_state_exit(&w.lib, &pos, &theirs, &state, &s.st, &s.tk.said(), w.payer(&f)).expect("built"), 1);
    let mut taken = good.clone();
    taken.tx.outputs[2].value -= 1;
    w.refused("a sompi taken from the note", &taken, 1);
    assert!(ob::option_ticket(&w.lib, &pos, &stop, &state, &[P10; 3], T0, c, w.payer(&f)).is_err(), "at 10 no level fires");
    // The side's own key takes no leg out: it states on its own, and no ticket is shown.
    let own = Statement { stater_key: xk(&w.p), ..s.st };
    w.refused("a leg out with no ticket", &ob::option_state(&w.lib, &pos, &state, &own, &s.tk.said(), w.payer(&f)).expect("built"), 1);

    // The part: leg 1 left 4 units, RIGHT, the rest as it was; the stop, which keeps nothing, parts nothing.
    let f = w.coin(T0 as u64);
    let (b, s) = ob::option_ticket(&w.lib, &pos, &part, &state, &[p; 3], T0, c, w.payer(&f)).expect("the part");
    let sg = w.ok("C's part through the ticket", &b);
    assert_eq!(s.after.as_ref().expect("after").legs.iter().map(|l| l.size).collect::<Vec<_>>(), vec![4 * SC, 10 * SC, 3 * SC]);
    end_is(&w, &disputed(&w, &sg, &s.st, 0), &x.bound_by(KIND_WITHDRAW, 1, T0, &c), &s.tk, true, "C's part RIGHT");
    w.refused("the part through the stop", &ob::option_state_exit(&w.lib, &pos, &stop, &state, &s.st, &s.tk.said(), w.payer(&f)).expect("built"), 1);

    // One leg: the stop closes it.
    let mut lone = OptionBilateral::of_futures(&x1).expect("a futures position");
    lone.base = 5 * KAS;
    lone.x.a_margin += 20 * KAS;
    let one = OLive { value: lone.pot() as u64, s: lone, id: f1.id, op: op(w.k()), daa: LANDED };
    let f = w.coin(T0 as u64);
    let (b, s) = ob::option_ticket(&w.lib, &one, &stop, &state, &[p], T0, c, w.payer(&f)).expect("the close");
    let sg = w.ok("C closes a position of one leg through the stop", &b);
    assert_eq!(s.st.kind, KIND_CLOSE);
    end_is(&w, &disputed(&w, &sg, &s.st, 0), &one.s.bound_by(KIND_CLOSE, 1, T0, &c), &s.tk, true, "the close RIGHT");
    assert_eq!(paid_to(&applied(&w, &sg, &s.st).tx, &c), fee + s.st.bond);
}

/// SP-2, of a ticket on an option's leg: its time at the day or after, and no level. Placed on the call alone, it closes
/// it at its day; merged by somebody with a futures position, it takes the call out, the futures leg and the asks as they
/// were, though the other legs' notional is less than the option's units are worth; and where every other leg ended too.
#[test]
fn sp2_a_ticket_of_an_option_leg() {
    let w = world();
    let (c, d, fee) = (xk(&w.c), w.day(), 10_000_000);
    let state = w.script("KpfBiStateOption");
    let lone = call(&w, 11 * KAS, 10 * SC);
    let words = |x: &OptionBilateral, k: i64, lo: i64, after: i64| ExitNote { hu: exit::ticket_h_option(x, 1, k, 0, 0).expect("h"), key: x.x.a_key, side: 1, lo, hi: 0, after, expiry: 0, fee, k, keep_lo: 0, keep_hi: 0 };
    let n = placed(&w, &w.q, words(&lone.s, 1, 0, d));
    let up = 12 * KAS;
    let f = w.coin(d as u64);
    let (b, s) = ob::option_ticket(&w.lib, &lone, &n, &state, &[up], d, c, w.payer(&f)).expect("the close at the day");
    let sg = w.ok("the call alone closed at its day", &b);
    assert_eq!(s.st.kind, KIND_CLOSE);
    end_is(&w, &disputed(&w, &sg, &s.st, 0), &lone.s.bound_by(KIND_CLOSE, 1, d, &c), &s.tk, true, "RIGHT");
    assert!(ob::option_ticket(&w.lib, &lone, &n, &state, &[up], d - 100, c, w.payer(&f)).is_err(), "not before its day");

    // Merged with a futures leg of 3 units, 30 KAS of notional beside 120 of the option's: the call keeps its side's time.
    let (f1, _) = futures(&w, 3 * SC, P10, 0);
    let pos = merged(&w, &lone, true, &f1, false, "the futures position merged");
    let x = &pos.s;
    assert_eq!(n.s.on_option(x), Some(n.s), "the ticket is of the position merged");
    let f = w.coin(d as u64);
    let (b, s) = ob::option_ticket(&w.lib, &pos, &n, &state, &[up, up], d, c, w.payer(&f)).expect("the call out");
    let sg = w.ok("the call out at its day", &b);
    let on = x.bound_by(KIND_WITHDRAW, 1, d, &c);
    end_is(&w, &disputed(&w, &sg, &s.st, 0), &on, &s.tk, true, "the call out RIGHT");
    let q = disputed(&w, &sg, &s.st, 1);
    let f = w.coin(d as u64);
    let (b, v) = ob::option_answer_row(&w.lib, &q, &on, &s.tk, &w.script("KpfBiAnswerRowOption"), xk(&w.f), w.payer(&f), None).expect("the row");
    assert!(v, "its row RIGHT");
    w.ok("its row RIGHT", &b);
    let after = s.after.expect("after");
    assert_eq!((after.legs.len(), after.legs[0].is_option(), after.base), (1, false, x.base), "the futures leg goes on, nothing scaled");
    assert_eq!((after.x.a_counter_margin, after.x.b_counter_margin), (x.x.a_counter_margin, x.x.b_counter_margin));
    assert_eq!(s.st.outs.list().len(), 2, "the position and the fee: nothing is paid out beside");
    // Q holds the call and is short 3 units: 10 KAS of payoff in, 6 of loss and the fee out.
    assert_eq!(after.x.a_margin, x.x.a_margin + 10 * KAS - 6 * KAS - fee, "the payoff is in Q's margin");

    // Every leg an option of the day: nothing has a notional, and the ticket's leg leaves all the same.
    let both = merged(&w, &lone, true, &call(&w, 13 * KAS, 2 * SC), true, "a second call merged");
    let m = placed(&w, &w.q, words(&both.s, 1, 0, d));
    let f = w.coin(d as u64);
    let (b, s) = ob::option_ticket(&w.lib, &both, &m, &state, &[up, up], d, c, w.payer(&f)).expect("one call out");
    let sg = w.ok("one of two calls out at the day", &b);
    end_is(&w, &disputed(&w, &sg, &s.st, 0), &both.s.bound_by(KIND_WITHDRAW, 1, d, &c), &s.tk, true, "RIGHT");

    // What the state refuses of a ticket on an option's leg: a time before the day, and a level.
    let f = w.coin(d as u64);
    let (_, s) = ob::option_ticket(&w.lib, &pos, &n, &state, &[up, up], d, c, w.payer(&f)).expect("the call out");
    for (what, lo, after) in [("a time before the day", 0, d - 100), ("a level", 13 * KAS, d)] {
        let n = placed(&w, &w.q, words(x, 1, lo, after));
        w.refused(what, &ob::option_state_exit(&w.lib, &pos, &n, &state, &s.st, &s.tk.said(), w.payer(&f)).expect("built"), 1);
    }
    // And a row that lets an unended option out by a withdrawal is WRONG, whoever wrote it.
    let mut early = s.tk.clone();
    early.rows = x.trace(&[P10, P10], T0, 1, (0, 0), None);
    assert!(!os::row_right(&x.bound_by(KIND_WITHDRAW, 1, T0, &c), KIND_WITHDRAW, T0, &early, &c, 0));
}

/// Which merges end a ticket, compared: a merge gives each side the time and the birth of the position whose time for it
/// is later, the first on a tie. So on both forms a ticket lives where its position's time is the later, and is dead,
/// never closing anything, where the other's is.
#[test]
fn sp2_a_merge_and_a_ticket_on_both_forms() {
    let w = world();
    for (mine, theirs, lives) in [(6_500, 6_000, true), (6_000, 6_500, false)] {
        // Two futures positions, by the futures' model.
        let ((_, x1), (_, mut x2)) = (futures(&w, 10 * SC, P10, mine), futures(&w, 3 * SC, P10, theirs));
        x2.birth = [[3; 8], [4; 8]];
        let n = ExitNote { hu: ticket_h_183(&x1, 1, 1, 0, 0).expect("h"), key: xk(&w.p), side: 1, lo: 9 * KAS, hi: 0, after: 0, expiry: 0, fee: 10_000_000, k: 1, keep_lo: 0, keep_hi: 0 };
        let one = Bilateral::merge(&Shown { x: &x1, held: x1.pot(), landed: 6_000 }, &Shown { x: &x2, held: x2.pot(), landed: 6_000 }, 8_000, By::Nobody).expect("the futures merged");
        assert_eq!(n.on_183(&one).is_some(), lives, "futures: my time {mine}, theirs {theirs}");
        // The futures position and a call whose sides' times are the other's.
        let (f1, _) = futures(&w, 10 * SC, P10, mine);
        let mut o = call(&w, 11 * KAS, 10 * SC);
        (o.s.x.a_cooldown, o.s.x.b_cooldown) = (theirs, theirs);
        let pos = merged(&w, &f1, false, &o, true, "merged by nobody");
        assert_eq!(n.on_option(&pos.s).is_some(), lives, "options: my time {mine}, theirs {theirs}");
    }
}

/// SP-4. A part of an option that ended: its units are worth something at the day's price and count in no notional. Of
/// more units than the notional is worth, the bond's base was scaled below nothing, which the state script takes no more:
/// either side's key left a position no key could close or liquidate. Refused where it is stated; and of fewer units, the
/// asks and the base were scaled for units that carried nothing: WRONG at the option's row.
#[test]
fn sp4_no_part_cuts_an_ended_option() {
    let w = world();
    let (f1, x1) = futures(&w, 3 * SC, P10, 6_500);
    let pos = merged(&w, &f1, false, &call(&w, 11 * KAS, 10 * SC), true, "the call merged");
    let (x, d, held) = (&pos.s, w.day(), pos.value as i64);
    for side in [1, 2] {
        let key = x.key_of(side).expect("a side");
        let bound = x.bound_by(KIND_WITHDRAW, side, d, &key);
        for (u, stated) in [(2 * SC, true), (5 * SC, false), (9 * SC, false)] {
            assert!(x.take(side, 0, &[P10, P10], d, held, (2, u), None).is_err(), "the tool states none");
            let tk = PosWithdraw::of_cut(side, 0, x.trace(&[P10, P10], d, 0, (2, u), None), 2, SC, u);
            let hd = risk_head(&bound, KIND_WITHDRAW, d, &tk.said()).expect("a head");
            let (outs, after) = withdraw_end(&bound, KIND_WITHDRAW, d, &tk, &key, held, &hd, None).expect("the end alone finds nothing wrong");
            assert_eq!(after.base >= 0, stated, "{u}: the base it writes {}", after.base);
            let st = Statement { position: bound.hash(), dispute_period: 600, max_delay: 100, kind: KIND_WITHDRAW, t0: d, arg: tk.arg(), outs, bond: x.bond_of(side), stater_key: key, held };
            let f = w.coin(d as u64);
            let b = ob::option_state(&w.lib, &pos, &w.script("KpfBiStateOption"), &st, &tk.said(), w.payer(&f)).expect("built");
            if !stated {
                w.refused("SP-4: a base below nothing", &b, 1);
                // Where it was taken, what stayed: no statement of either side, and a close both sign still ends it (that
                // script reads no base, and is the one the library had).
                let on = OLive { value: after.pot() as u64, s: after.clone(), id: pos.id, op: op(w.k()), daa: d as u64 + 720 };
                let t = d + 10_000;
                for who in [1, 2] {
                    let s = after.close(who, &[P10, P10], t, after.pot()).expect("the model counts no base");
                    let f = w.coin(t as u64);
                    w.refused("a close of what stays", &ob::option_state(&w.lib, &on, &w.script("KpfBiStateOption"), &s.st, &s.tk.said(), w.payer(&f)).expect("built"), 1);
                }
                let f = w.coin(t as u64);
                let shape = OLive { value: on.value, s: Bilateral { a_margin: after.x.a_margin, b_margin: after.x.b_margin, ..x1.clone() }, id: on.id, op: on.op, daa: on.daa };
                let mut both = tb::bilateral_close_both(&w.lib, &shape, &w.script("KpfBiCloseBoth"), after.x.a_margin, after.x.b_margin, w.payer(&f)).expect("a close by both");
                let redeem = kpf_protocol::thin_artifacts::kit().object(&w.lib, &after.hash());
                both.entries[0].script_public_key = kaspa_txscript::pay_to_script_hash_script(&redeem);
                let OPlan::Contract { redeem: r, .. } = &mut both.plans[0] else { panic!("the object") };
                *r = redeem;
                let OPlan::Contract { args, .. } = &mut both.plans[1] else { panic!("the script") };
                (args[3], args[4]) = (bv(after.fixed_hash().to_vec()), bv(after.moving()));
                let sg = w.ok("a close both sign", &both);
                assert_eq!((paid_to(&sg.tx, &after.x.a_key), paid_to(&sg.tx, &after.x.b_key)), (after.x.a_margin, after.x.b_margin), "each side its coins");
                continue;
            }
            let sg = w.ok("a part within the notional is stated", &b);
            let q = disputed(&w, &sg, &st, 3);
            let f = w.coin(d as u64);
            let (b, v) = ob::option_answer_row(&w.lib, &q, &bound, &tk, &w.script("KpfBiAnswerRowOption"), xk(&w.f), w.payer(&f), None).expect("the row");
            assert!(!v);
            w.ok("and WRONG at the option's row", &b);
        }
    }
}

// ---------------------------------------------------------------- the companions

/// The companion `name` on `args`, beside an input that names it as an end does: whether it takes them.
fn takes(name: &str, args: &[Arg]) -> bool {
    takes_beside(name, args, &[(true, [0, 0, 0])])
}
/// The companion `name` at input 0 on `args`, beside inputs whose signature scripts begin with these places, each under
/// the library's id or under none: whether it takes them. No other input's script is run.
fn takes_beside(name: &str, args: &[Arg], beside: &[(bool, [i64; 3])]) -> bool {
    let code = tb::code_of(name).expect("a script").to_vec();
    let spk = kaspa_txscript::pay_to_script_hash_script(&code);
    let lib = Hash::from_bytes([0x6c; 32]);
    let abi = kpf_protocol::thin_artifacts::base(name).expect("its artifact");
    let vals: Vec<ArtifactValue> = args.iter().map(|a| if let Arg::V(v) = a { v.clone() } else { panic!("no signature") }).collect();
    let mut sig = silverscript_abi::encode_contract_entry_sig_script(abi, abi.contracts.keys().next().expect("one contract"), "risk", &vals).expect("encoded");
    sig.extend(kpf_protocol::tx::push_data(&code));
    let out = |spk: &kaspa_consensus_core::tx::ScriptPublicKey, i: u16| TransactionOutput { value: 9 * KAS as u64 + 200_000, script_public_key: spk.clone(), covenant: Some(CovenantBinding { authorizing_input: i, covenant_id: lib }) };
    let (mut ins, mut outs, mut entries) = (vec![TransactionInput::new_with_compute_budget(op(7), sig, 0, 0)], vec![out(&spk, 0)], vec![UtxoEntry::new(9 * KAS as u64, spk, LANDED, false, Some(lib))]);
    let any = kaspa_txscript::pay_to_script_hash_script(b"another script");
    for (i, (of_lib, at)) in beside.iter().enumerate() {
        let sig = kpf_protocol::tx::push_data(&at.iter().flat_map(|x| sm8(*x)).collect::<Vec<u8>>());
        ins.push(TransactionInput::new_with_compute_budget(op(8 + i as u32), sig, 0, 0));
        entries.push(UtxoEntry::new(9 * KAS as u64, any.clone(), LANDED, false, of_lib.then_some(lib)));
        if *of_lib {
            outs.push(out(&any, i as u16 + 1));
        }
    }
    let tx = Transaction::new(1, ins, outs, 0, kaspa_consensus_core::subnets::SUBNETWORK_ID_NATIVE, 0, vec![]);
    kpf_protocol::verify::run_inputs(&tx, &entries, kpf_protocol::verify::Meter::Unlimited)[0].is_ok()
}

fn rng(mut seed: u64) -> impl FnMut(i64) -> i64 {
    move |m| {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        ((seed >> 33) as i64) % m
    }
}

/// SP-3. Anybody spent a companion's one copy with a position it made up, a block at a time, and a right liquidation
/// waited for it until its dispute lapsed. Each of the eight runs only beside one other input of the library that names
/// it at its second place, as the ends do: alone, beside a script that names something else, beside an input that is not
/// the library's, or among three, its copy is not spent.
#[test]
fn sp3_a_companion_runs_beside_its_answer() {
    let w = world();
    let mut next = rng(77);
    for source in ["KpfBiRiskOption", "KpfBiRiskOptionLegs"] {
        let n = if source == "KpfBiRiskOption" { 1 } else { 2 };
        let (x, a) = random_position(&w, n, &mut next);
        for part in kpf_protocol::split::parts_of(source) {
            let kind = if part.ends_with("Search") || part.ends_with("All") { KIND_LIQUIDATE } else { KIND_WITHDRAW };
            let u = if part.ends_with("Cut") { 1 } else { 0 };
            let sc = x.legs[0].scale;
            let tk = PosWithdraw::of_cut(1, 0, x.trace(&a, T0, 0, (1, u), None), 1, sc, u);
            let said = tk.said();
            let hd = risk_head(&x, kind, T0, &said).expect("a head");
            let mut args = ob::risk_args(&x, kind, T0, &said, &hd);
            if part.ends_with("Search") {
                let Some(p) = os::search_proof(&x, kind, T0, &said) else { panic!("{part}: a position with no proof") };
                *args.last_mut().expect("the proof") = bv(p);
            } else {
                *args.last_mut().expect("the proof") = bv(vec![]);
            }
            assert!(takes_beside(part, &args, &[(true, [1, 0, 0])]), "{part}: beside a script that names it");
            for (what, beside) in [
                ("alone, the attack", vec![]),
                ("beside a script that names another place", vec![(true, [1, 1, 1])]),
                ("named at the first place alone", vec![(true, [0, 1, 1])]),
                ("beside an input that is not the library's", vec![(false, [1, 0, 0])]),
                ("among three", vec![(true, [1, 0, 0]), (true, [1, 0, 0])]),
            ] {
                assert!(!takes_beside(part, &args, &beside), "{part} {what}: ACCEPTED");
            }
        }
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
