//! docs/DESIGN-STAKE-CAP.md as amended by its review (R1 to R13), the statement's side, at the engine, in a library of
//! the live forms of 91 names: an answer right keeps the disputer's bond in the object, whoever answered paid 0.1 KAS
//! (decision 206); a statement that stands again is applied a dispute period after it stood again, its kept bond shared
//! (a quarter of the bond to the stater, the rest to the copy: 201, 206), and is not disputed again (215);
//! `KpfStmtHold` freezes it (202), voids it beside a record of an emptied member (`KpfStruck`, written here under the
//! committee's id as a slash writes it: 204, 205) and thaws it after `W_MAX` (203; F burned, frozen once: 355, 356). Every transaction is the builders';
//! a forgery is the same with one rule broken.
//!
//! - `answer_right_keeps_the_bond_and_the_apply_shares_it`: the writer of P183-O withdraws 1 KAS, the holder disputes
//!   its end, answered RIGHT: 0.1 KAS to who answered, the rest kept; disputed again refused; applied a sompi of age
//!   short of a dispute period refused, then taken with the stater's bond and a quarter of it, the copy the rest.
//! - `freeze_void_thaw`: a fresh statement frozen refused, F below the bond refused; frozen; voided beside the record
//!   (the position as the change binds it, the stater's bond, F to `back`, the kept bond to the holder, the side it was
//!   against); a record of another committee, another market, a window that misses t0, or another script refused;
//!   the accomplice's own freeze naming itself paid F alone; thawed a DAA short of `W_MAX` refused, at `W_MAX` taken
//!   (F burned), and applied a dispute period after.
//! - `hold_sizes`: the transactions' sizes and compute masses, printed.

#![allow(dead_code)]

use std::cell::RefCell;
use std::collections::BTreeMap;

use kaspa_consensus_core::tx::{TransactionId, TransactionOutpoint};
use kaspa_consensus_core::Hash;
use kpf_protocol::bilateral::{BilateralOrder, BilateralTerms};
use kpf_protocol::bilateral_build::{self as tb};
use kpf_protocol::cmarket::CMarket;
use kpf_protocol::cross::XTerms;
use kpf_protocol::either_build as eb;
use kpf_protocol::hold::{self, Frozen, Struck, VoidShown, W_MAX};
use kpf_protocol::option_build::{self as ob};
use kpf_protocol::option_stmt::KIND_WITHDRAW;
use kpf_protocol::options::{next_day_of, option_match, OptionBilateral, Series, CALL, DAY_DAA};
use kpf_protocol::oracle_build::{OBuilt, OLive, OSigned};
use kpf_protocol::thin::{Pointed, Statement};
use kpf_protocol::thin::ORACLE_FEE;
use kpf_protocol::thin_build::{self as thb, LibScript, Payer, ANSWER_PAY};
use kpf_protocol::tx::{p2pk_spk, KeySet, KeyUtxo, MIN_FEE_RATE};
use secp256k1::{Keypair, Secp256k1, SecretKey};

mod stack;

const KAS: i64 = 100_000_000;
const SC: i64 = 100_000_000;
const CID: [u8; 32] = [0x63; 32];
const OID: [u8; 32] = [0x62; 32];
const LANDED: u64 = 6_000;
const BUDGET: usize = 230;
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
    b[31] = 0x5e;
    TransactionOutpoint { transaction_id: TransactionId::from_bytes(b), index: 0 }
}

struct W {
    p: Keypair,
    q: Keypair,
    c: Keypair,
    f: Keypair,
    keys: KeySet,
    lib: [u8; 32],
    scripts: Vec<LibScript>,
    market: CMarket,
    most: RefCell<BTreeMap<String, usize>>,
    sizes: RefCell<BTreeMap<String, (u64, u64, u64)>>,
    n: RefCell<u32>,
}

impl W {
    fn script(&self, name: &str) -> LibScript {
        kpf_protocol::split::any(&self.scripts, name).unwrap_or_else(|| panic!("{name} is not in the library"))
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
    fn terms(&self) -> BilateralTerms {
        let t = XTerms { term: 6_048_000, mmr_bps: 500, g_bps: 50, liq_fee_bps: 50, keeper_fee_min: 10_000_000, carrier: 20_000_000, idle_daa: 864_000, grace_daa: 100, late_daa: 100, quiet_daa: 20 };
        BilateralTerms { t, market: self.market.id(), committee: self.market.committee_id, scale: SC, price_max: self.market.p.price_max, dispute_period: 600, bond_bps: 1_000 }
    }
    fn day(&self) -> i64 {
        next_day_of(&self.market.id(), 10_000, DAY_DAA)
    }
    fn ok(&self, what: &str, b: &OBuilt) -> OSigned {
        // (Every other part of its source refuses what this one takes: docs/DESIGN-SPLIT.md, decision 267.)
        b.refused_by_other_parts(&self.keys).unwrap_or_else(|e| panic!("{what}: {e}"));
        let sg = b.sign(&self.keys).unwrap_or_else(|e| panic!("{what}: the builder: {e}"));
        let v = kpf_protocol::verify::verify(&sg.tx, &sg.entries);
        assert!(v.is_ok(), "{what}: refused at {:?}: {:?}", (0..sg.tx.inputs.len()).filter(|i| !v.input_ok(*i)).collect::<Vec<_>>(), v.errors());
        for (i, l) in sg.input_labels.iter().enumerate() {
            if l.starts_with("Kpf") && l != "KpfObject" {
                let (_, d) = stack::deepest_at(&sg, i);
                assert!(d <= BUDGET, "{l}: the stack held {d} items, beyond the budget of {BUDGET}");
                let mut m = self.most.borrow_mut();
                let e = m.entry(kpf_protocol::split::whole_label(l)).or_insert(0);
                *e = (*e).max(d);
            }
        }
        self.sizes.borrow_mut().insert(what.to_string(), (sg.mass.size, sg.mass.compute, sg.mass.storage));
        sg
    }
    fn refused(&self, what: &str, b: &OBuilt) {
        let sg = b.sign(&self.keys).unwrap_or_else(|e| panic!("{what}: the builder: {e}"));
        assert!(!kpf_protocol::verify::verify(&sg.tx, &sg.entries).is_ok(), "{what}: ACCEPTED");
    }
}

impl Drop for W {
    fn drop(&mut self) {
        println!("the deepest stack each script asked here, of 244: {:?}", self.most.borrow());
        println!("the transactions' (size, compute mass, storage mass): {:?}", self.sizes.borrow());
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
    assert_eq!(tb::bilateral_lib_names().len(), 132);
    W { p, q, c, f, keys, lib, scripts, market, most: RefCell::new(BTreeMap::new()), sizes: RefCell::new(BTreeMap::new()), n: RefCell::new(100) }
}

fn order(tpl: [u8; 32], owner: &Keypair, way: i64, units: i64, limit: i64, margin: i64, cap: i64, ask: i64, n: u8) -> BilateralOrder {
    BilateralOrder { tpl, owner: xk(owner), direction: way, left: units, price: limit, margin, tip: 0, counter_margin: ask, margin_cap: cap, min_fill: 0, expiry: 0, fee: 0, first: 0, seed: [n; 8] }
}

/// P183-O: Q holds 10 calls at 11 (x 0.5) written by P, Q bringing 5.2 and P 10 KAS. Side A is Q, side B P.
fn p183o(w: &W) -> OLive<OptionBilateral> {
    let s = Series { terms: w.terms(), code: CALL, strike: 11 * KAS, day: w.day() };
    let l = order(s.hash(), &w.q, 1, 10 * SC, KAS / 2, 520_000_000, 1_500, 0, 1);
    let r = order(s.hash(), &w.p, 2, 10 * SC, KAS / 2, 10 * KAS, 1_500, 0, 2);
    let m = option_match(&s, &l, l.value(), &r, r.value(), 10 * SC, KAS / 2, [LANDED as i64; 2]).expect("the match");
    OLive { s: m.position.clone(), value: m.position.pot() as u64, id: Some(Hash::from_bytes(OID)), op: op(w.k()), daa: LANDED }
}

fn nth<T>(sg: &OSigned, i: usize, s: T, daa: u64) -> OLive<T> {
    let o = &sg.tx.outputs[i];
    OLive { s, value: o.value, id: o.covenant.map(|c| c.covenant_id), op: TransactionOutpoint { transaction_id: sg.tx.id(), index: i as u32 }, daa }
}

fn paid_to(sg: &OSigned, key: &[u8; 32]) -> i64 {
    let spk = p2pk_spk(key);
    sg.tx.outputs.iter().filter(|o| o.script_public_key == spk).map(|o| o.value as i64).sum()
}

/// What the fixture has once the writer's withdrawal stood again: the position as it binds it, the statement's words,
/// the statement as stated, and the object standing again (landed at `T0 + 40`).
struct Stood {
    on: OptionBilateral,
    said: Vec<u8>,
    fresh: OLive<Statement>,
    again: OLive<Statement>,
}

/// `stood`, as if a price note had answered it: two marks, so that it is frozen (decision 354). Its object holds the same.
fn stood_priced(w: &W) -> Stood {
    let s = stood(w);
    let st = s.fresh.s.marked(2);
    Stood { again: OLive { s: st, ..s.again.clone() }, ..s }
}

/// P withdraws 1 KAS at 10 at `T0` (side B, the writer); Q disputes its end (point 0); `w.c` answers it RIGHT.
fn stood(w: &W) -> Stood {
    let pos = p183o(w);
    let x = &pos.s;
    let p10 = 10 * KAS;
    let s = x.take(2, KAS, &[p10], T0, pos.value as i64, (0, 0), None).expect("P's withdrawal");
    let on = x.bound_by(KIND_WITHDRAW, 2, T0, &xk(&w.p));
    let f = w.coin(T0 as u64);
    let b = ob::option_state(&w.lib, &pos, &w.script("KpfBiStateOption"), &s.st, &s.tk.said(), w.payer(&f)).expect("the statement");
    let sg = w.ok("the statement", &b);
    let fresh = nth(&sg, 0, s.st, T0 as u64 + 10);
    let f = w.coin(T0 as u64);
    let (bd, q) = tb::bilateral_point(&w.lib, &fresh, &w.script("KpfStmtDisputePoint"), xk(&w.q), 0, w.payer(&f)).expect("the dispute");
    let sgd = w.ok("the dispute", &bd);
    let qd: OLive<Pointed> = nth(&sgd, 0, q, T0 as u64 + 20);
    let f = w.coin(T0 as u64);
    // (Another key's answer: its pay an output of its own, 100,000 grams of storage mass; refused by nothing at the
    // engine, but no standard transaction.)
    let (b, v) = ob::option_answer_end(&w.lib, &qd, &on, &s.tk, &w.script("KpfBiAnswerWithdrawOption"), &w.script("KpfBiRiskOption"), xk(&w.c), w.payer(&f), None, None).expect("the answer");
    assert!(v, "the end is RIGHT");
    let sgc = w.ok("the answer right, by another key", &b);
    assert_eq!((paid_to(&sgc, &xk(&w.c)), paid_to(&sgc, &xk(&w.p))), (ANSWER_PAY, 0), "0.1 KAS to who answered, nothing to the stater");
    assert!(sgc.mass.storage > 100_000, "an output of 0.1 KAS of its own weighs the whole of a standard transaction");
    // The answer of the key that funds it: its pay its change, the last output (decision 217).
    let (b, _) = ob::option_answer_end(&w.lib, &qd, &on, &s.tk, &w.script("KpfBiAnswerWithdrawOption"), &w.script("KpfBiRiskOption"), xk(&w.f), w.payer(&f), None, None).expect("the answer");
    let sga = w.ok("the answer right", &b);
    let bond = s.st.bond;
    assert_eq!(sga.tx.outputs[0].value as i64, qd.value as i64 - ANSWER_PAY, "the object holds both bonds less 0.1 KAS");
    let last = sga.tx.outputs.last().expect("an output");
    assert!(last.script_public_key == p2pk_spk(&xk(&w.f)) && last.value as i64 >= ANSWER_PAY && paid_to(&sga, &xk(&w.p)) == 0, "the funder's change pays it, the stater nothing");
    assert!(sga.mass.storage <= 100_000 && sga.mass.compute <= 100_000, "a standard transaction");
    let again = nth(&sga, 0, s.st.again(), T0 as u64 + 40);
    assert_eq!(again.value as i64, s.st.held + 2 * bond - ANSWER_PAY);
    Stood { on, said: s.tk.said(), fresh, again }
}

#[test]
fn answer_right_keeps_the_bond_and_the_apply_shares_it() {
    let w = world();
    let s = stood(&w);
    let st = s.again.s;
    assert!(st.stands_again());
    // Decisions 215 and 354: not disputed again but at its first price.
    let f = w.coin(T0 as u64 + 40);
    assert!(tb::bilateral_point(&w.lib, &s.again, &w.script("KpfStmtDisputePoint"), xk(&w.q), 0, w.payer(&f)).is_err(), "the model refuses a second dispute");
    let (b, _) = thb::point_dispute_as(&w.lib, &s.again, None, &w.script("KpfStmtDisputePoint"), xk(&w.q), 0, &[], w.payer(&f)).expect("the forged dispute");
    w.refused("a second dispute of a statement that stands again", &b);
    // Decision 201: applied a dispute period after it stood again, not a DAA sooner (its answer landed early, as built
    // it waited too; the age is the object's own).
    let f = w.coin(T0 as u64 + 40 + 600);
    let b = thb::stated_apply_at(&w.lib, &s.again, &w.script("KpfStmtApply"), 599, w.payer(&f)).expect("the apply");
    w.refused("applied a DAA before a dispute period after it stood again", &b);
    let b = thb::stated_apply(&w.lib, &s.again, &w.script("KpfStmtApply"), w.payer(&f)).expect("the apply");
    let sg = w.ok("the apply of a statement that stands again", &b);
    // Decision 206: the stater has its bond and a quarter of it; the copy the fee and the rest of the kept bond.
    let bond = st.bond;
    let kept = bond - ANSWER_PAY;
    assert_eq!(paid_to(&sg, &xk(&w.p)), KAS + bond + bond / 4, "P: its 1 KAS, its bond and a quarter of the kept bond");
    let copy = &sg.tx.outputs[1];
    assert_eq!(copy.value as i64 - w.script("KpfStmtApply").value as i64, ORACLE_FEE + kept - bond / 4, "the copy: the fee and the rest of the kept bond");
    // A forged apply that pays the stater its bond alone: refused.
    let mut forged = b.clone();
    let last = forged.tx.outputs.len() - 1;
    forged.tx.outputs[last].value -= (bond / 4) as u64;
    w.refused("the stater paid its bond alone", &forged);
    let mut forged = b.clone();
    forged.tx.outputs[1].value -= 1;
    w.refused("the copy a sompi short of the kept bond", &forged);
}

#[test]
fn freeze_void_thaw() {
    let w = world();
    let s = stood_priced(&w);
    let st = s.again.s;
    let bond = st.bond;
    let script = w.script("KpfStmtHold");
    // Decision 202: a fresh statement is disputed, not frozen; F at least the bond.
    let f = w.coin(T0 as u64 + 40);
    assert!(hold::freeze_tx(&w.lib, &s.fresh, &script, xk(&w.c), bond, w.payer(&f)).is_err());
    let (b, _) = hold::freeze_as(&w.lib, &s.fresh, &script, xk(&w.c), bond, w.payer(&f)).expect("the forged freeze");
    w.refused("a fresh statement frozen", &b);
    let (b, _) = hold::freeze_as(&w.lib, &s.again, &script, xk(&w.c), bond - 1, w.payer(&f)).expect("the forged freeze");
    w.refused("F a sompi below the bond", &b);
    let (b, fr) = hold::freeze_tx(&w.lib, &s.again, &script, xk(&w.c), bond, w.payer(&f)).expect("the freeze");
    let sg = w.ok("the freeze", &b);
    let frozen: OLive<Frozen> = nth(&sg, 0, fr, T0 as u64 + 60);
    assert_eq!(frozen.value as i64, s.again.value as i64 + bond, "the hold holds F more");

    // Decision 205: the void beside the record of the leg's committee and market, its window holding t0.
    let shown = s.on.shown();
    let leg = s.on.legs[0].bytes();
    let v = VoidShown { shown: &shown, said: &s.said, i: 1, prev: [0; 32], leg: &leg };
    let rec = |c: [u8; 32], m: [u8; 32], first: i64, end: i64, id: [u8; 32]| OLive { s: Struck { committee: c, market: m, first, end }, value: hold::RECORD_VALUE as u64, id: Some(Hash::from_bytes(id)), op: op(w.k()), daa: T0 as u64 + 30_000 };
    let market = w.market.id();
    let good = rec(CID, market, T0 - 100, T0 + 100, CID);
    let f = w.coin(T0 as u64 + 400_000);
    let b = hold::void_tx(&w.lib, &frozen, &script, &good, &v, w.payer(&f)).expect("the void");
    let sg = w.ok("the void", &b);
    // (Its three payments, counted from the last output, are asked by no other script: beside one it refuses, A24C-F5.)
    assert_eq!(b.refused_beside_a_stranger(&w.keys).unwrap(), 1);
    let kept = bond - ANSWER_PAY;
    assert_eq!(sg.tx.outputs[0].script_public_key, thb::hash_spk(&w.lib, &st.position), "the position as the change binds it");
    assert_eq!(sg.tx.outputs[0].value as i64, st.held);
    assert_eq!((paid_to(&sg, &xk(&w.p)), paid_to(&sg, &xk(&w.c)), paid_to(&sg, &xk(&w.q))), (bond, bond, kept), "the stater's bond, F to back, the kept bond to Q, the side it was against");
    assert_eq!(sg.tx.outputs[2].script_public_key, good.s.spk(), "the record written again");
    // Each one thing off: refused.
    for (r, what) in [
        (rec([0x64; 32], market, T0 - 100, T0 + 100, [0x64; 32]), "a record of another committee"),
        (rec(CID, [0xc1; 32], T0 - 100, T0 + 100, CID), "a record of another market"),
        (rec(CID, market, T0 + 1, T0 + 100, CID), "a window that begins after t0"),
        (rec(CID, market, T0 - 100, T0 - 1, CID), "a window that ends before t0"),
        (rec(CID, market, T0 - 100, T0 + 100, [0x64; 32]), "the record under another id"),
    ] {
        let f = w.coin(T0 as u64 + 400_000);
        assert!(hold::void_tx(&w.lib, &frozen, &script, &r, &v, w.payer(&f)).is_err(), "{what}: the model refuses it");
        let b = hold::void_as(&w.lib, &frozen, &script, &r, &v, w.payer(&f)).expect("the forged void");
        w.refused(&format!("the void beside {what}"), &b);
    }
    // A record whose script is another's (a day note's at the same id): refused.
    let mut b = hold::void_as(&w.lib, &frozen, &script, &good, &v, w.payer(&f)).expect("the forged void");
    let note = kpf_protocol::committee::DayNote { committee: CID, market, day: T0, price: KAS, spread: 10, lo: KAS, hi: KAS };
    let nspk = kpf_protocol::tx::p2sh_spk(&kpf_protocol::committee_build::CObj::DayNote(note).redeem());
    b.entries[2] = kaspa_consensus_core::tx::UtxoEntry::new(b.entries[2].amount, nspk, b.entries[2].block_daa_score, false, b.entries[2].covenant_id);
    w.refused("a day note in place of the record", &b);
    // The kept bond to the side it was against, a sompi short: refused.
    let mut b = hold::void_tx(&w.lib, &frozen, &script, &good, &v, w.payer(&f)).expect("the void");
    let at = b.tx.outputs.len() - 3;
    b.tx.outputs[at].value -= 1;
    w.refused("the kept bond a sompi short", &b);

    // The accomplice's own freeze naming itself: the void pays it F alone, the kept bond to Q.
    let f = w.coin(T0 as u64 + 40);
    let (b, fr2) = hold::freeze_tx(&w.lib, &s.again, &script, xk(&w.p), bond, w.payer(&f)).expect("the freeze");
    let sg = w.ok("the stater's own freeze", &b);
    let frozen2: OLive<Frozen> = nth(&sg, 0, fr2, T0 as u64 + 60);
    let f = w.coin(T0 as u64 + 400_000);
    let b = hold::void_tx(&w.lib, &frozen2, &script, &good, &v, w.payer(&f)).expect("the void");
    let sg = w.ok("the void of the stater's own freeze", &b);
    assert_eq!((paid_to(&sg, &xk(&w.p)), paid_to(&sg, &xk(&w.q))), (2 * bond, kept), "P its bond and F, Q the kept bond");

    // Decisions 203 and 355: the thaw at W_MAX, F burned; then the apply a dispute period after.
    let f = w.coin(T0 as u64 + W_MAX as u64);
    let b = hold::thaw_at(&w.lib, &frozen, &script, W_MAX - 1, w.payer(&f)).expect("the thaw");
    w.refused("thawed a DAA short of W_MAX", &b);
    let b = hold::thaw_tx(&w.lib, &frozen, &script, w.payer(&f)).expect("the thaw");
    let sg = w.ok("the thaw", &b);
    assert_eq!(b.refused_beside_a_stranger(&w.keys).unwrap(), 1, "nor beside another script (A24C-F5)");
    assert_eq!((sg.tx.outputs[0].value as i64, paid_to(&sg, &xk(&w.p))), (s.again.value as i64, 0), "the statement again, nothing of F to the stater");
    assert!(sg.tx.outputs.iter().any(|o| o.script_public_key == kpf_protocol::lock::burn_spk() && o.value as i64 == bond), "F burned");
    let thawed = nth(&sg, 0, st.thawed(), T0 as u64 + W_MAX as u64 + 60);
    let f = w.coin(T0 as u64 + W_MAX as u64 + 700);
    let b = thb::stated_apply_at(&w.lib, &thawed, &w.script("KpfStmtApply"), 599, w.payer(&f)).expect("the apply");
    w.refused("applied before a dispute period after the thaw", &b);
    let b = thb::stated_apply(&w.lib, &thawed, &w.script("KpfStmtApply"), w.payer(&f)).expect("the apply");
    let sg = w.ok("the apply after the thaw", &b);
    assert_eq!(paid_to(&sg, &xk(&w.p)), KAS + bond + bond / 4, "P: its 1 KAS, its bond and a quarter of the kept bond");
    // Decision 356: frozen once.
    let f = w.coin(T0 as u64 + W_MAX as u64 + 100);
    assert!(hold::freeze_tx(&w.lib, &thawed, &script, xk(&w.c), bond, w.payer(&f)).is_err());
    let (b, _) = hold::freeze_as(&w.lib, &thawed, &script, xk(&w.c), bond, w.payer(&f)).expect("the freeze");
    w.refused("frozen again after the thaw", &b);
}

/// Decision 265 of docs/DESIGN-STAKE-CAP.md: an option statement that stands again, frozen as an object of its own
/// family (`OptionObj::Frozen`, kind 41): read back from its bytes, its hash the hold's; what its void shows read from it
/// (`hold::void_shown_option`) is what the script takes beside the record of the option leg's committee and market, and
/// nothing beside one of another market.
#[test]
fn decision_265_an_option_statement_frozen_as_its_object() {
    use kpf_protocol::option_stmt::OptionObj;
    let w = world();
    let s = stood_priced(&w);
    let st = s.again.s;
    let script = w.script("KpfStmtHold");
    let f = w.coin(T0 as u64 + 40);
    let (b, fr) = hold::freeze_tx(&w.lib, &s.again, &script, xk(&w.c), st.bond, w.payer(&f)).expect("the freeze");
    let sg = w.ok("the freeze", &b);
    let frozen: OLive<Frozen> = nth(&sg, 0, fr, T0 as u64 + 60);
    let obj = OptionObj::Frozen { of: Box::new(OptionObj::Statement { on: s.on.clone(), st, said: s.said.clone() }), back: xk(&w.c), f: st.bond };
    assert_eq!(OptionObj::decode(&obj.encode()).expect("read back"), obj);
    assert_eq!(obj.hash(), fr.hash(), "its state the hold's");
    assert_eq!(sg.tx.outputs[0].script_public_key, thb::hash_spk(&w.lib, &obj.hash()));
    let market = w.market.id();
    let good = OLive { s: Struck { committee: CID, market, first: T0 - 100, end: T0 + 100 }, value: hold::RECORD_VALUE as u64, id: Some(Hash::from_bytes(CID)), op: op(w.k()), daa: T0 as u64 + 30_000 };
    let shown = hold::void_shown_option(&obj, &good.s).expect("what the void shows");
    assert_eq!((shown.0.clone(), shown.2, shown.3, shown.4.clone()), (s.on.shown(), 1, [0u8; 32], s.on.legs[0].bytes()));
    assert!(hold::void_shown_option(&obj, &Struck { market: [0xc1; 32], ..good.s }).is_none(), "nothing of another market");
    let v = VoidShown { shown: &shown.0, said: &shown.1, i: shown.2, prev: shown.3, leg: &shown.4 };
    let f = w.coin(T0 as u64 + 400_000);
    let b = hold::void_tx(&w.lib, &frozen, &script, &good, &v, w.payer(&f)).expect("the void");
    w.ok("the void of the option's frozen object", &b);
}

/// A record's own entries: `read` writes it again at its own index; `copy` writes it twice, alone of the id.
#[test]
fn the_record_is_read_and_copied() {
    let s = Struck { committee: CID, market: [0xc0; 32], first: 1_000, end: 203_000 };
    assert_eq!(Struck::of_script(&s.script()), Some(Struck { committee: [0; 32], ..s }), "read back from its script, its committee the id it is under");
}
