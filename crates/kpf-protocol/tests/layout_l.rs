//! Build L of docs/DESIGN-LAYOUT-W3.md (the statement layout): the cut written in the row of the leg it cuts, several
//! legs on the 183 form, a ticket that closes a part, and the birth (moving 138..156) bound in a ticket's `h`. Its tests
//! at the engine (`kpf_protocol::verify`), section 9.2, each transaction from the tool's builders, or from the model's
//! arithmetic where a test forges what no builder writes.
//!
//! - `the_cut_at_row_k_of_two_to_six_legs`: a part of leg k of positions of 2, 3 and 6 legs, stated; row k and another
//!   row answered RIGHT, point 0 RIGHT; row k WRONG where the scale said is a unit off, the units nothing or the leg's
//!   size, or the second chain's size a unit off; a cut naming a row that is not there refused by `KpfBiState`.
//! - `a_part_of_leg_two_of_three_then_a_close_telescopes`: applied, then a close: each side paid, over both, what a close
//!   alone pays at the part's price, and at another price apart by exactly the cut units' move.
//! - `no_statement_shows_a_leg`: a form of 201 bytes refused by `KpfBiState` and by `KpfBiStateBehind`.
//! - `a_ticket_reads_row_k`: a ticket of leg 2 of a position of two markets fires on row 2's price, not on row 1's.
//! - `a_stop_of_the_whole_and_a_take_of_five_units`: one note; the take's part executed by a stranger (no time), the
//!   counterparty (its own) and the side's key (the side's), each stated; the stranger's applied: the fee to it, B paid
//!   its margin on the cut notional, A's gain kept as margin; the stop's close stated; each level's other kind refused.
//! - `a_tickets_part_with_the_other_side_below_its_line_is_wrong`: point 0 answered WRONG, RIGHT refused.
//! - `a_late_strangers_part_is_voided`: the position back as it was, the stranger's cut burned, the ticket standing.
//! - `h_binds_the_birth_the_leg_and_the_units`: a ticket a byte off in the birth, k, uLo or uHi refused.
//! - `a_part_given_back_on_249_writes_no_time_for_a_stranger`: a ticket's part of the side in the position, the reserve
//!   behind failing its test: given back, no time written; the side's own close at the next grid time taken. The side's
//!   own part given back writes its time `t0 + 701`.
//! - `sizes_and_stacks_l`: the bytes and the deepest stacks of the scripts of build L, pinned.

use std::cell::RefCell;
use std::collections::HashMap;

use kaspa_consensus_core::tx::{TransactionId, TransactionOutpoint};
use kaspa_consensus_core::Hash;
use kpf_protocol::bilateral::*;
use kpf_protocol::bilateral_build as tb;
use kpf_protocol::cmarket::CMarket;
use kpf_protocol::committee::{CommitteeParams, EpochTable, Member, EMPTY_TABLE};
use kpf_protocol::cross::{XLeg, XTerms, SIDE_A};
use kpf_protocol::either::*;
use kpf_protocol::either_build::{self as eb, Behind};
use kpf_protocol::exit::{self, Closes, ExitNote};
use kpf_protocol::oracle_build::{OBuilt, OLive, OPlan, OSigned};
use kpf_protocol::reserve::Reserve;
use kpf_protocol::state::{LONG, SHORT};
use kpf_protocol::thin::Cut;
use kpf_protocol::thin_build::{self as thb, hash_spk, Anchor, LibScript, Payer};
use kpf_protocol::tx::{bv, p2pk_spk, Arg, KeySet, KeyUtxo, MIN_FEE_RATE};
use secp256k1::{Keypair, Secp256k1, SecretKey};

mod stack;

const KAS: i64 = 100_000_000;
const SC: i64 = 100_000_000;
/// 10 KAS a unit: the entry of every position here.
const P10: i64 = 1_000_000_000;
const T0: i64 = 6_500;
const LANDED: u64 = 6_510;
const DISPUTED: u64 = 6_520;
const CID: [u8; 32] = [0x53; 32];
const FEE: i64 = 20_000_000;
const TICKET: i64 = exit::TICKET_VALUE_DEFAULT;
const ENDER_PAY: i64 = 10_000_000;

fn kp(seed: u8) -> Keypair {
    Keypair::from_secret_key(&Secp256k1::new(), &SecretKey::from_slice(&[seed; 32]).expect("a secret key"))
}
fn xk(k: &Keypair) -> [u8; 32] {
    k.x_only_public_key().0.serialize()
}
fn op(n: u32) -> TransactionOutpoint {
    let mut b = [0u8; 32];
    b[..4].copy_from_slice(&n.to_le_bytes());
    b[31] = 0x4c;
    TransactionOutpoint { transaction_id: TransactionId::from_bytes(b), index: 0 }
}
fn fund_at(key: [u8; 32], n: u32, daa: u64) -> KeyUtxo {
    KeyUtxo { outpoint: op(10_000 + n), amount: 1_000 * KAS as u64, daa, key }
}
fn coin(who: &Keypair, n: u32) -> Vec<KeyUtxo> {
    vec![fund_at(xk(who), n, 6_000)]
}
fn terms() -> XTerms {
    XTerms { term: 6_048_000, mmr_bps: 500, g_bps: 50, liq_fee_bps: 50, keeper_fee_min: 10_000_000, carrier: 20_000_000, idle_daa: 864_000, grace_daa: 100, late_daa: 100, quiet_daa: 20 }
}
/// A price of `hundredths` hundredths of a KAS a unit, in sompi.
fn px(hundredths: i64) -> i64 {
    hundredths * 1_000_000
}

struct W {
    a: Keypair,
    b: Keypair,
    c: Keypair,
    f: Keypair,
    keys: KeySet,
    lib: [u8; 32],
    scripts: Vec<LibScript>,
    oid: Hash,
    market: CMarket,
    n: RefCell<u32>,
    /// The deepest stack each script input asked, over every transaction a test ran.
    most: RefCell<HashMap<String, usize>>,
}

impl W {
    fn script(&self, name: &str) -> LibScript {
        self.scripts.iter().find(|s| s.s == name).cloned().unwrap_or_else(|| panic!("{name}"))
    }
    fn payer<'a>(&self, who: &Keypair, funds: &'a [KeyUtxo]) -> Payer<'a> {
        Payer { funds, change_to: xk(who), rate: MIN_FEE_RATE }
    }
    fn tpl(&self) -> BilateralTerms {
        BilateralTerms { t: terms(), market: self.market.id(), committee: self.market.committee_id, scale: SC, price_max: self.market.p.price_max, dispute_period: 600, bond_bps: 1_000 }
    }
    fn who_of(&self, key: &[u8; 32]) -> &Keypair {
        [&self.a, &self.b, &self.c, &self.f].into_iter().find(|k| xk(k) == *key).expect("a key of the world")
    }
    /// A fresh number for an outpoint.
    fn k(&self) -> u32 {
        let mut n = self.n.borrow_mut();
        *n += 1;
        *n
    }
}

fn world() -> W {
    let (a, b, c, f) = (kp(1), kp(2), kp(3), kp(9));
    let mut keys = KeySet::new();
    for k in [&a, &b, &c, &f] {
        keys.add_keypair(*k);
    }
    let cid = Hash::from_bytes(CID);
    let market = CMarket::testnet(cid.as_bytes(), [0xc0; 32]);
    let rp = CommitteeParams::testnet();
    let mut table = EMPTY_TABLE;
    table[0] = Member { key: [1; 32], weight: 67 * KAS };
    let _ = EpochTable { members: table, total: 67 * KAS, from: 6_000, until: 9_000, quorum_bps: rp.quorum_bps, spread_bps: rp.spread_bps, pay: [0; 32] };
    let funds = vec![KeyUtxo { amount: 2_000 * KAS as u64, ..fund_at(xk(&f), 1, 6_000) }];
    let (g, lib) = eb::either_lib_genesis(1, 11 * KAS as u64, None, Payer { funds: &funds, change_to: xk(&f), rate: MIN_FEE_RATE }).expect("genesis");
    let gs = g.sign(&keys).expect("genesis signed");
    let scripts = eb::either_lib_scripts(&gs.tx, 6_000);
    W { a, b, c, f, keys, lib, scripts, oid: Hash::from_bytes([0x4c; 32]), market, n: RefCell::new(100), most: RefCell::new(HashMap::new()) }
}

fn nth<T>(sg: &OSigned, i: usize, s: T, daa: u64) -> OLive<T> {
    let o = &sg.tx.outputs[i];
    OLive { s, value: o.value, id: o.covenant.map(|c| c.covenant_id), op: TransactionOutpoint { transaction_id: sg.tx.id(), index: i as u32 }, daa }
}
fn find<T>(w: &W, sg: &OSigned, h: &[u8; 32], s: T, daa: u64) -> OLive<T> {
    let spk = hash_spk(&w.lib, h);
    let i = sg.tx.outputs.iter().position(|o| o.script_public_key == spk).expect("the object is written");
    nth(sg, i, s, daa)
}

/// Built, signed and run: taken by every input, or the test fails. The deepest stack of each script input is kept.
fn ok(w: &W, what: &str, b: &OBuilt) -> OSigned {
    let sg = b.sign(&w.keys).unwrap_or_else(|e| panic!("{what}: the builder: {e}"));
    let v = kpf_protocol::verify::verify(&sg.tx, &sg.entries);
    assert!(v.is_ok(), "{what}: refused at {:?}: {:?}", (0..sg.tx.inputs.len()).filter(|i| !v.input_ok(*i)).collect::<Vec<_>>(), v.errors());
    for (i, l) in b.input_labels.iter().enumerate() {
        if l.starts_with("Kpf") && l != "KpfObject" {
            let (_, d) = stack::deepest_at(&sg, i);
            let mut m = w.most.borrow_mut();
            let e = m.entry(l.clone()).or_insert(0);
            *e = (*e).max(d);
        }
    }
    sg
}

/// The inputs that refuse `b`, signed.
fn refused(w: &W, b: &OBuilt) -> Vec<usize> {
    let sg = b.sign(&w.keys).unwrap_or_else(|e| panic!("the builder: {e}"));
    let v = kpf_protocol::verify::verify(&sg.tx, &sg.entries);
    (0..sg.tx.inputs.len()).filter(|i| !v.input_ok(*i)).collect()
}

/// What the outputs of `sg` pay to `key`.
fn paid_to(sg: &OSigned, key: &[u8; 32]) -> i64 {
    let spk = p2pk_spk(key);
    sg.tx.outputs.iter().filter(|o| o.script_public_key == spk).map(|o| o.value as i64).sum()
}

/// `b` with the argument `i` of input `input` replaced (a forgery no builder writes).
fn with_arg(b: &OBuilt, input: usize, i: usize, a: Arg) -> OBuilt {
    let mut c = b.clone();
    match &mut c.plans[input] {
        OPlan::Contract { args, .. } => args[i] = a,
        _ => panic!("input {input} is not a script"),
    }
    c
}

// ---------------------------------------------------------------- the 183 form

/// A position of 183 bytes from the model's match: A long `units` at 10 KAS against B, `margin` each, its orders landed
/// at 6,000.
fn pos_m(w: &W, units: i64, margin: i64) -> OLive<Bilateral> {
    let t = w.tpl();
    let lo = BilateralOrder { tpl: t.hash(), owner: xk(&w.a), direction: 1, left: units, price: P10, margin, tip: 0, counter_margin: 0, margin_cap: 0, min_fill: 0, expiry: 0, fee: 0, first: 0 };
    let sh = BilateralOrder { owner: xk(&w.b), direction: 2, ..lo };
    let m = bilateral_match(&t, &lo, lo.value(), &sh, sh.value(), units, P10).expect("the model's match");
    let x = m.position.stamped(match_stamp(6_000, 6_000));
    OLive { s: x.clone(), value: x.pot() as u64, id: Some(w.oid), op: op(w.k()), daa: 6_000 }
}

/// A position of 183 bytes of the legs `legs` (units, direction, entry, market), A's margin `am` and B's `bm`, the mark
/// where its legs are of several markets. Its first leg is the match's leg as written, the others beside it.
fn pos_legs(w: &W, legs: &[(i64, i64, i64, [u8; 32])], am: i64, bm: i64) -> OLive<Bilateral> {
    let mut x = pos_m(w, legs[0].0, 10 * KAS).s;
    let first = x.legs[0];
    x.legs = legs.iter().map(|(u, d, e, m)| XLeg { size: *u, dir: *d, entry: *e, market: *m, ..first }).collect();
    let marked = legs.iter().any(|l| l.3 != first.market);
    x.count = legs.len() as i64 + if marked { MARK } else { 0 };
    x.a_margin = am;
    x.b_margin = bm;
    x.check().expect("a position of these legs");
    OLive { s: x.clone(), value: x.pot() as u64, id: Some(w.oid), op: op(w.k()), daa: 6_000 }
}

/// What a part of leg `k` by `u` units says at the prices `a`, the said cut `said` (the honest one where it is the
/// leg's), its rows cut by `chain_u` units at row k.
fn part_said(x: &Bilateral, side: i64, amount: i64, a: &[i64], said: Cut, chain_u: i64) -> PosWithdraw {
    let rows = x.trace_cut_at(a, T0, Some(Cut { u: chain_u, ..x.cut_k(said.k, chain_u) }));
    PosWithdraw::of_cut(side, amount, rows, Some(said))
}

/// A statement of kind 2 by A's key that says `tk`, its outputs `KpfBiState`'s (`take_outs_of`), stated: the live
/// statement, or the inputs that refuse it.
fn stated(w: &W, pos: &OLive<Bilateral>, tk: &PosWithdraw) -> Result<(OLive<Statement>, Statement), Vec<usize>> {
    let held = pos.value as i64;
    let outs = Outs::read(&take_outs_of(&pos.s, SIDE_A, T0, &tk.said(), &xk(&w.a), held).expect("KpfBiState's outputs")).expect("entries");
    let on = pos.s.bound(KIND_POSITION_WITHDRAW, SIDE_A, T0);
    let st = Statement { position: on.hash(), dispute_period: pos.s.dispute_period, max_delay: pos.s.t.late_daa, kind: KIND_POSITION_WITHDRAW, t0: T0, arg: tk.arg(), outs, bond: pos.s.bond_of(SIDE_A), stater_key: xk(&w.a), held };
    let f = coin(&w.a, w.k());
    let b = tb::bilateral_state(&w.lib, pos, &w.script("KpfBiState"), &st, &tk.said(), w.payer(&w.a, &f)).expect("built");
    let bad = refused(w, &b);
    if !bad.is_empty() {
        return Err(bad);
    }
    Ok((nth(&ok(w, "a statement as its stater writes it", &b), 0, st, LANDED), st))
}

/// Row `i` (from 1) of `tk` disputed by B and answered by C: the verdict found (the model's), taken; the other refused.
fn row_answered(w: &W, live: &OLive<Statement>, x: &Bilateral, tk: &PosWithdraw, i: usize) -> bool {
    let fd = coin(&w.b, w.k());
    let at = 2 * i as i64 - 1;
    let (bp, q) = tb::bilateral_point(&w.lib, live, &w.script("KpfStmtDisputePoint"), xk(&w.b), at, w.payer(&w.b, &fd)).expect("a dispute");
    let q = nth(&ok(w, "a row disputed", &bp), 0, q, DISPUTED);
    let prev = if i == 1 { [0u8; 32] } else { tk.rows[i - 2].g };
    let leg = x.legs[i - 1];
    let fc = coin(&w.c, w.k());
    let (ba, right) = tb::bilateral_answer_row(&w.lib, &q, tk, at, &prev, &leg, &w.script("KpfStmtAnswerRow"), xk(&w.c), w.payer(&w.c, &fc), None).expect("an answer");
    ok(w, "a row answered", &ba);
    let fc = coin(&w.c, w.k());
    let (forced, _) = tb::bilateral_answer_row(&w.lib, &q, tk, at, &prev, &leg, &w.script("KpfStmtAnswerRow"), xk(&w.c), w.payer(&w.c, &fc), Some(!right)).expect("built");
    assert!(!refused(w, &forced).is_empty(), "row {i}: the other verdict is refused");
    right
}

/// Point 0 of a withdrawal on `on` (the position as bound) disputed by `by` and answered by C: the verdict found, taken;
/// the other refused.
fn point_zero(w: &W, live: &OLive<Statement>, on: &Bilateral, tk: &PosWithdraw, by: &Keypair) -> bool {
    let fd = coin(by, w.k());
    let (bp, q) = tb::bilateral_point(&w.lib, live, &w.script("KpfStmtDisputePoint"), xk(by), 0, w.payer(by, &fd)).expect("a dispute");
    let q = nth(&ok(w, "point 0 disputed", &bp), 0, q, DISPUTED);
    let fc = coin(&w.c, w.k());
    let (ba, right) = tb::bilateral_answer_withdraw(&w.lib, &q, on, tk, &w.script("KpfBiAnswerWithdraw"), xk(&w.c), w.payer(&w.c, &fc), None).expect("an answer");
    ok(w, "point 0 answered", &ba);
    let fc = coin(&w.c, w.k());
    let (forced, _) = tb::bilateral_answer_withdraw(&w.lib, &q, on, tk, &w.script("KpfBiAnswerWithdraw"), xk(&w.c), w.payer(&w.c, &fc), Some(!right)).expect("built");
    assert!(!refused(w, &forced).is_empty(), "point 0: the other verdict is refused");
    right
}

/// A statement applied once it stood (`KpfStmtApply`).
fn apply(w: &W, live: &OLive<Statement>) -> OSigned {
    let f = coin(&w.c, w.k());
    let b = tb::bilateral_apply(&w.lib, live, &w.script("KpfStmtApply"), w.payer(&w.c, &f)).expect("an apply");
    ok(w, "a statement applied", &b)
}

/// A ticket placed through an anchor, holding `TICKET`.
fn placed(w: &W, note: ExitNote) -> OLive<ExitNote> {
    note.check(TICKET).expect("a ticket the place takes");
    let n = w.k();
    let anchor: Anchor = OLive { s: (), value: KAS as u64, id: Some(w.oid), op: op(n), daa: 6_000 };
    let who = w.who_of(&note.key);
    let f = coin(who, n);
    let b = tb::bilateral_offer_place_as(&w.lib, &anchor, &w.script("KpfOfferPlaceBilateral"), &note.offer(), TICKET as u64, w.payer(who, &f)).expect("a placement");
    let sg = ok(w, "a ticket placed", &b);
    find(w, &sg, &note.hash(), note, 6_000)
}

/// Side A's ticket of `x` with the levels `lo` and `hi`, of leg `k`, each level closing its units.
fn ticket(w: &W, x: &Bilateral, lo: i64, hi: i64, c: Closes) -> OLive<ExitNote> {
    let note = ExitNote { hu: exit::hu_183(x, SIDE_A, &c).unwrap(), key: x.a_key, side: SIDE_A, lo, hi, after: 0, expiry: 0, fee: FEE, k: c.k, u_lo: c.u_lo, u_hi: c.u_hi };
    placed(w, note)
}

/// The cut at row k of positions of two, three and six legs of one market (docs/DESIGN-LAYOUT-W3.md, 3.1): a part of the
/// last leg stated; its row and the first answered RIGHT, its point 0 RIGHT. Row k WRONG where the scale said is a unit
/// off, the units are nothing or the leg's size, or the second chain's size is a unit off. A cut of a row not there:
/// refused by `KpfBiState`. Of two legs the first leg cut too.
#[test]
fn the_cut_at_row_k_of_two_to_six_legs() {
    the_cut_at_row_k_of_two_to_six_legs_in(&world());
}

fn the_cut_at_row_k_of_two_to_six_legs_in(w: &W) {
    let m = w.market.id();
    for n in [2usize, 3, 6] {
        let legs: Vec<(i64, i64, i64, [u8; 32])> = (0..n).map(|i| (((i as i64) + 2) * SC, if i % 2 == 0 { LONG } else { SHORT }, px(1_000 + 5 * i as i64), m)).collect();
        let pos = pos_legs(w, &legs, 40 * KAS, 40 * KAS);
        let a: Vec<i64> = (0..n).map(|i| px(1_010 + 3 * i as i64)).collect();
        let ks: Vec<i64> = if n == 2 { vec![1, 2] } else { vec![n as i64] };
        for k in ks {
            let l = pos.s.legs[(k - 1) as usize];
            let u = l.size / 2;
            let honest = pos.s.cut_k(k, u);
            // The model's part: stated, its rows RIGHT, its end RIGHT.
            let (st, tk) = pos.s.take_part(SIDE_A, 0, Some(honest), &a, T0, pos.value as i64).expect("a part of leg k");
            assert_eq!(tk.cut_of(), Some(honest), "the cut said: leg k, its scale, the units");
            let (live, st2) = stated(w, &pos, &tk).unwrap_or_else(|v| panic!("{n} legs, leg {k}: refused at {v:?}"));
            assert_eq!(st2, st, "the model's statement is KpfBiState's");
            assert!(row_answered(w, &live, &pos.s, &tk, k as usize), "{n} legs: row {k} of a part RIGHT");
            let other = if k == 1 { 2 } else { 1 };
            assert!(row_answered(w, &live, &pos.s, &tk, other), "{n} legs: row {other} RIGHT");
            let on = pos.s.bound(KIND_POSITION_WITHDRAW, SIDE_A, T0);
            assert!(point_zero(w, &live, &on, &tk, &w.b), "{n} legs: point 0 RIGHT");
            // The edges, each stated (KpfBiState reads no leg) and its row k answered WRONG.
            let edges = [("the scale a unit off", Cut { scale: l.scale + 1, ..honest }, u, KAS), ("the units nothing", Cut { u: 0, ..honest }, 0, KAS), ("the units the leg's size", Cut { u: l.size, ..honest }, l.size, 0), ("the second chain's size a unit off", honest, u - 1, 0)];
            for (what, said, chain_u, amount) in edges {
                let tk = part_said(&pos.s, SIDE_A, amount, &a, said, chain_u);
                let (live, _) = stated(w, &pos, &tk).unwrap_or_else(|v| panic!("{n} legs, {what}: KpfBiState refused it at {v:?}"));
                assert!(!row_answered(w, &live, &pos.s, &tk, k as usize), "{n} legs, leg {k}: {what}: row {k} WRONG");
            }
            // A cut naming a row that is not there: KpfBiState reads row k and fails.
            let tk = part_said(&pos.s, SIDE_A, 0, &a, Cut { k: n as i64 + 1, ..honest }, 0);
            let tk = PosWithdraw { rows: pos.s.trace_cut_at(&a, T0, None), ..tk };
            let outs = Outs::of(&[Out { key: false, to: [7; 32], value: pos.value as i64 }]).unwrap();
            let on = pos.s.bound(KIND_POSITION_WITHDRAW, SIDE_A, T0);
            let st = Statement { position: on.hash(), dispute_period: pos.s.dispute_period, max_delay: pos.s.t.late_daa, kind: KIND_POSITION_WITHDRAW, t0: T0, arg: tk.arg(), outs, bond: pos.s.bond_of(SIDE_A), stater_key: xk(&w.a), held: pos.value as i64 };
            let f = coin(&w.a, w.k());
            let b = tb::bilateral_state(&w.lib, &pos, &w.script("KpfBiState"), &st, &tk.said(), w.payer(&w.a, &f)).expect("built");
            assert_eq!(refused(w, &b), vec![1], "{n} legs: a cut of row {} refused", n + 1);
        }
    }
}

/// A part of leg 2 of 3 (docs/DESIGN-LAYOUT-W3.md, 9.2): A long 10 at 10, short 4 at 10.10, long 6 at 9.90 against B,
/// 30 KAS each. A cuts 2 of leg 2's 4 units at 10.20 (every leg's price), nothing out, applied; then A closes all at
/// `p2`. On a twin, a close alone at `p2`. At 10.20 each side is paid over the part and the close what the close alone
/// pays it, to the sompi; at 10.80 A is paid the cut units' move more (A was short them and cut them at 10.20: 2 x 0.60
/// = 1.2 KAS), B as much less. Nothing is left over.
#[test]
fn a_part_of_leg_two_of_three_then_a_close_telescopes() {
    a_part_of_leg_two_of_three_then_a_close_telescopes_in(&world());
}

fn a_part_of_leg_two_of_three_then_a_close_telescopes_in(w: &W) {
    let m = w.market.id();
    let legs = [(10 * SC, LONG, P10, m), (4 * SC, SHORT, px(1_010), m), (6 * SC, LONG, px(990), m)];
    let (u, p1) = (2 * SC, px(1_020));
    for p2 in [p1, px(1_080)] {
        let pos = pos_legs(w, &legs, 30 * KAS, 30 * KAS);
        let twin = pos_legs(w, &legs, 30 * KAS, 30 * KAS);
        let held = pos.value as i64;
        let (st, tk) = pos.s.take_part(SIDE_A, 0, Some(pos.s.cut_k(2, u)), &[p1; 3], T0, held).expect("a part of leg 2");
        let fa = coin(&w.a, w.k());
        let sg = ok(w, "a part of leg 2 of 3", &tb::bilateral_state(&w.lib, &pos, &w.script("KpfBiState"), &st, &tk.said(), w.payer(&w.a, &fa)).expect("built"));
        let sa = apply(w, &nth(&sg, 0, st.clone(), LANDED));
        let after = pos.s.bound(KIND_POSITION_WITHDRAW, SIDE_A, T0).after_of(&tk, T0).expect("after the part");
        assert_eq!(after.legs.iter().map(|l| l.size).collect::<Vec<_>>(), vec![10 * SC, 2 * SC, 6 * SC], "leg 2 cut to 2 units");
        assert!(after.legs.iter().all(|l| l.entry == p1), "every leg entered again at its price");
        let a1 = paid_to(&sa, &xk(&w.a)) - st.bond;
        let b1 = paid_to(&sa, &xk(&w.b));
        let live = find(w, &sa, &after.hash(), after.clone(), 7_200);
        // The close of what stays, and the close alone on the twin, at p2, by A's key (its time come after the part's).
        let t1 = 9_200;
        let close = |x: &OLive<Bilateral>| -> (i64, i64) {
            let f = coin(&w.a, w.k());
            let (b, st, _, _) = tb::bilateral_close(&w.lib, x, &w.script("KpfBiState"), SIDE_A, &[p2; 3], t1, w.payer(&w.a, &f)).expect("a close");
            let sg = ok(w, "a close", &b);
            let sa = apply(w, &nth(&sg, 0, st.clone(), (t1 + 10) as u64));
            (paid_to(&sa, &xk(&w.a)) - st.bond, paid_to(&sa, &xk(&w.b)))
        };
        let (a2, b2) = close(&live);
        let (a0, b0) = close(&twin);
        assert_eq!(a1 + a2 + b1 + b2, a0 + b0, "nothing left over: the pot paid whole either way");
        let moved = 2 * (p2 - p1);
        assert_eq!(((a1 + a2) - a0, b0 - (b1 + b2)), (moved, moved), "at {p2}: apart by the cut units' move: A, short them, cut them before the price rose");
        println!("a part of leg 2 of 3 then a close at {p2}: A {} + {} against {}, B {} + {} against {}", a1, a2, a0, b1, b2, b0);
    }
}

/// No statement shows a leg (docs/DESIGN-LAYOUT-W3.md, 3.1): `KpfBiState` and `KpfBiStateBehind` are shown the terms and
/// the root, 122 bytes; their entries type `form` so, and a form of 201 bytes (the terms and the leg) is refused when the
/// transaction is signed, of a part and of a plain withdrawal alike.
#[test]
fn no_statement_shows_a_leg() {
    no_statement_shows_a_leg_in(&world());
}

fn no_statement_shows_a_leg_in(w: &W) {
    let pos = pos_m(w, 10 * SC, 10 * KAS);
    let leg_form = [pos.s.terms(), kpf_protocol::thin::leg_bytes(&pos.s.legs[0])].concat();
    for u in [0, 4 * SC] {
        let (st, tk) = pos.s.take_cut(SIDE_A, KAS, u, &[px(1_020)], T0, pos.value as i64).expect("a withdrawal");
        let f = coin(&w.a, w.k());
        let b = tb::bilateral_state(&w.lib, &pos, &w.script("KpfBiState"), &st, &tk.said(), w.payer(&w.a, &f)).expect("built");
        ok(w, "as the builder writes it, the root shown", &b);
        let e = with_arg(&b, 1, 10, bv(&leg_form)).sign(&w.keys).expect_err("a form of 201 bytes");
        assert!(e.to_string().contains("122"), "u {u}: {e}");
    }
    let (pos2, _) = p249(w, 300 * KAS);
    let leg_form = [pos2.s.x.terms(), pos2.s.x.leg_bytes_at(0)].concat();
    let shown = pos2.s.mark_shows(SIDE_A, px(1_020), T0, pos2.value as i64);
    assert!(shown.is_none());
    let f = coin(&w.a, w.k());
    let (b, ..) = eb::part_behind(&w.lib, &pos2, &w.script("KpfBiStateBehind"), SIDE_A, 0, 4 * SC, px(1_020), T0, None, w.payer(&w.a, &f)).expect("a part on 249");
    ok(w, "a part on 249 as the builder writes it", &b);
    let e = with_arg(&b, 1, 10, bv(&leg_form)).sign(&w.keys).expect_err("a form of 201 bytes");
    assert!(e.to_string().contains("122"), "249: {e}");
}

/// A ticket of leg 2 of a position of two markets (docs/DESIGN-LAYOUT-W3.md, 3.2): its trigger reads row 2's price. A
/// long 10 at 10 of market M and short 10 at 10 of market N (the position marked), A's ticket of leg 2 its stop at 10.40
/// (A short there: its stop is the high level). A stranger's close at row 2 past it and row 1 not: taken. At row 1 past
/// a level and row 2 not: the model refuses it; the same close, which a ticket of leg 1 at those levels takes, is refused
/// shown the ticket of leg 2.
#[test]
fn a_ticket_reads_row_k() {
    a_ticket_reads_row_k_in(&world());
}

fn a_ticket_reads_row_k_in(w: &W) {
    let legs = [(10 * SC, LONG, P10, w.market.id()), (10 * SC, SHORT, P10, [0x77; 32])];
    let pos = pos_legs(w, &legs, 30 * KAS, 30 * KAS);
    let held = pos.value as i64;
    let hi = px(1_040);
    let line = (hi * 10_025 + 9_999) / 10_000;
    let two = ticket(w, &pos.s, 0, hi, Closes { k: 2, u_lo: 0, u_hi: 0 });
    let one = ticket(w, &pos.s, 0, hi, Closes::WHOLE);
    // Row 2 past the level, row 1 not.
    let f = coin(&w.f, w.k());
    let (b, ..) = tb::bilateral_exit(&w.lib, &pos, &two, &w.script("KpfBiState"), SIDE_A, &[P10, line], T0, xk(&w.f), w.payer(&w.f, &f)).expect("an exit at row 2's price");
    ok(w, "a ticket of leg 2 executed at row 2's price", &b);
    // Row 1 past it, row 2 not: refused by the model; the statement a ticket of leg 1 makes, shown the ticket of leg 2.
    let f = coin(&w.f, w.k());
    assert!(tb::bilateral_exit(&w.lib, &pos, &two, &w.script("KpfBiState"), SIDE_A, &[line, P10], T0, xk(&w.f), w.payer(&w.f, &f)).is_err(), "the model refuses it");
    let (st, tk, _) = pos.s.exit_by(SIDE_A, &[line, P10], T0, held, xk(&w.f), &one.s).expect("a ticket of leg 1 fires at row 1");
    let f = coin(&w.f, w.k());
    ok(w, "the ticket of leg 1 at row 1's price", &tb::bilateral_state_exit(&w.lib, &pos, &one, &w.script("KpfBiState"), &st, &tk.said(), w.payer(&w.f, &f)).expect("built"));
    let f = coin(&w.f, w.k());
    let b = tb::bilateral_state_exit(&w.lib, &pos, &two, &w.script("KpfBiState"), &st, &tk.said(), w.payer(&w.f, &f)).expect("built");
    assert_eq!(refused(w, &b), vec![1], "the ticket of leg 2 does not fire at row 1's price");
}

/// The book of docs/DESIGN-LAYOUT-W3.md, 4.5: A long 10 at 10 with 10 KAS against B with 20 KAS. One note: stop all at
/// 9.60, take 5 units at 10.50, fee 0.2 KAS. At 10.53 the take's part is stated through it by a stranger (no time), by
/// B's key (B's time) and by A's own (A's), each taken; the stranger's applied: it is paid the fee and its bond, B its
/// margin on the cut notional (7.35 KAS), A goes on with 15.10 KAS and 5 units, both asks 2.50 KAS. At 10.53 a close of
/// the whole through the note is refused; at 9.57 the stop's close is taken, and a part there refused.
#[test]
fn a_stop_of_the_whole_and_a_take_of_five_units() {
    a_stop_of_the_whole_and_a_take_of_five_units_in(&world());
}

fn a_stop_of_the_whole_and_a_take_of_five_units_in(w: &W) {
    let pos = pos_legs(w, &[(10 * SC, LONG, P10, w.market.id())], 10 * KAS, 20 * KAS);
    let held = pos.value as i64;
    let (lo, hi) = (px(960), px(1_050));
    let c = Closes { k: 1, u_lo: 0, u_hi: 5 * SC };
    let note = ticket(w, &pos.s, lo, hi, c);
    let x = px(1_053);
    for by in [&w.f, &w.b, &w.a] {
        let f = coin(by, w.k());
        let (b, st, tk) = tb::bilateral_exit_part(&w.lib, &pos, &note, &w.script("KpfBiState"), SIDE_A, 5 * SC, &[x], T0, xk(by), w.payer(by, &f)).expect("the take's part");
        let sg = ok(w, "the take's part through the note", &b);
        let on = pos.s.bound_by(KIND_POSITION_WITHDRAW, SIDE_A, T0, &xk(by));
        assert_eq!(st.position, on.hash());
        let t_written = pos.s.next_time(T0).unwrap();
        let (ta, tb_) = (on.a_cooldown, on.b_cooldown);
        if by == &w.f {
            assert_eq!((ta, tb_), (pos.s.a_cooldown, pos.s.b_cooldown), "a stranger writes no time");
            assert_eq!(st.outs.list()[1], Out { key: true, to: xk(&w.f), value: FEE }, "the fee is the amount, to the stater");
            let sa = apply(w, &nth(&sg, 0, st.clone(), LANDED));
            assert_eq!(paid_to(&sa, &xk(&w.f)), FEE + st.bond, "the stranger: the fee and its bond");
            assert_eq!(paid_to(&sa, &xk(&w.b)), 735_000_000, "B: its margin on the cut notional");
            let after = pos.s.bound(KIND_POSITION_WITHDRAW, SIDE_A, T0).took_part_at(SIDE_A, FEE, tk.cut_of(), &tk.rows, T0).expect("after");
            let after = Bilateral { a_cooldown: pos.s.a_cooldown, ..after };
            assert_eq!((after.a_margin, after.b_margin, after.legs[0].size, after.a_counter_margin, after.b_counter_margin), (1_510_000_000, 735_000_000, 5 * SC, 250_000_000, 250_000_000));
            find(w, &sa, &after.hash(), after, 7_200);
        } else if by == &w.b {
            assert_eq!((ta, tb_), (pos.s.a_cooldown, t_written), "the counterparty writes its own time");
        } else {
            assert_eq!((ta, tb_), (t_written, pos.s.b_cooldown), "the side's key writes the side's time");
        }
    }
    // A close of the whole at 10.53 through the note: refused (the high level closes 5 units).
    let whole = ExitNote { hu: exit::hu_183(&pos.s, SIDE_A, &Closes::WHOLE).unwrap(), k: 1, u_lo: 0, u_hi: 0, ..note.s };
    let (st, tk, _) = pos.s.exit_by(SIDE_A, &[x], T0, held, xk(&w.f), &whole).expect("a close the whole ticket takes");
    assert!(pos.s.exit_by(SIDE_A, &[x], T0, held, xk(&w.f), &note.s).is_err(), "the model refuses a close at the take");
    let f = coin(&w.f, w.k());
    assert_eq!(refused(w, &tb::bilateral_state_exit(&w.lib, &pos, &note, &w.script("KpfBiState"), &st, &tk.said(), w.payer(&w.f, &f)).expect("built")), vec![1], "a close of the whole at the take refused");
    // The stop at 9.57: its close taken; a part there refused.
    let s = px(957);
    let f = coin(&w.f, w.k());
    let (b, ..) = tb::bilateral_exit(&w.lib, &pos, &note, &w.script("KpfBiState"), SIDE_A, &[s], T0, xk(&w.f), w.payer(&w.f, &f)).expect("the stop's close");
    ok(w, "the stop's close through the note", &b);
    let parted = ExitNote { hu: exit::hu_183(&pos.s, SIDE_A, &Closes { u_lo: 3 * SC, ..c }).unwrap(), u_lo: 3 * SC, ..note.s };
    let (st, tk) = pos.s.exit_part_by(SIDE_A, 3 * SC, &[s], T0, held, xk(&w.f), &parted).expect("a part a ticket of a part at the stop takes");
    let f = coin(&w.f, w.k());
    assert_eq!(refused(w, &tb::bilateral_state_exit(&w.lib, &pos, &note, &w.script("KpfBiState"), &st, &tk.said(), w.payer(&w.f, &f)).expect("built")), vec![1], "a part at the stop, which closes the whole, refused");
}

/// The take's part where B stands below its line (docs/DESIGN-LAYOUT-W3.md, 4.1): at 11.50 B's due is 5 KAS, below its
/// line of 5.175 (4.5 % of 115 KAS). The model refuses the part; stated as `KpfBiState` takes it, its point 0 is answered
/// WRONG, RIGHT refused: B's liquidation is the counterparty's to state.
#[test]
fn a_tickets_part_with_the_other_side_below_its_line_is_wrong() {
    a_tickets_part_with_the_other_side_below_its_line_is_wrong_in(&world());
}

fn a_tickets_part_with_the_other_side_below_its_line_is_wrong_in(w: &W) {
    let pos = pos_legs(w, &[(10 * SC, LONG, P10, w.market.id())], 10 * KAS, 20 * KAS);
    let held = pos.value as i64;
    let note = ticket(w, &pos.s, px(960), px(1_050), Closes { k: 1, u_lo: 0, u_hi: 5 * SC });
    let x = px(1_150);
    assert!(pos.s.exit_part_by(SIDE_A, 5 * SC, &[x], T0, held, xk(&w.f), &note.s).is_err(), "the model refuses it");
    let cut = pos.s.cut_k(1, 5 * SC);
    let tk = PosWithdraw::of_cut(SIDE_A, FEE, pos.s.trace_cut_at(&[x], T0, Some(cut)), Some(cut));
    let outs = Outs::read(&take_outs_of(&pos.s, SIDE_A, T0, &tk.said(), &xk(&w.f), held).expect("KpfBiState's outputs")).expect("entries");
    let on = pos.s.bound_by(KIND_POSITION_WITHDRAW, SIDE_A, T0, &xk(&w.f));
    let st = Statement { position: on.hash(), dispute_period: pos.s.dispute_period, max_delay: pos.s.t.late_daa, kind: KIND_POSITION_WITHDRAW, t0: T0, arg: tk.arg(), outs, bond: pos.s.bond_of(SIDE_A), stater_key: xk(&w.f), held };
    let f = coin(&w.f, w.k());
    let sg = ok(w, "the part stated anyway", &tb::bilateral_state_exit(&w.lib, &pos, &note, &w.script("KpfBiState"), &st, &tk.said(), w.payer(&w.f, &f)).expect("built"));
    assert!(!point_zero(w, &nth(&sg, 0, st, LANDED), &on, &tk, &w.b), "point 0 WRONG");
}

/// A late stranger's part (docs/DESIGN-LAYOUT-W3.md, 4.4; IR14-1): stated through the ticket, landed past its max delay,
/// voided by the stranger itself: the position again exactly as it was, the stranger's cut burned, the ticket standing.
#[test]
fn a_late_strangers_part_is_voided() {
    a_late_strangers_part_is_voided_in(&world());
}

fn a_late_strangers_part_is_voided_in(w: &W) {
    let pos = pos_legs(w, &[(10 * SC, LONG, P10, w.market.id())], 10 * KAS, 20 * KAS);
    let note = ticket(w, &pos.s, px(960), px(1_050), Closes { k: 1, u_lo: 0, u_hi: 5 * SC });
    let f = coin(&w.f, w.k());
    let (b, st, _) = tb::bilateral_exit_part(&w.lib, &pos, &note, &w.script("KpfBiState"), SIDE_A, 5 * SC, &[px(1_053)], T0, xk(&w.f), w.payer(&w.f, &f)).expect("the part");
    let sg = ok(w, "a stranger's part, late on purpose", &b);
    let again_note = find(w, &sg, &note.s.hash(), note.s, 6_800);
    let live = nth(&sg, 0, st.clone(), (T0 + 300) as u64);
    let on = pos.s.bound_by(KIND_POSITION_WITHDRAW, SIDE_A, T0, &xk(&w.f));
    assert_eq!(on.hash(), pos.s.hash(), "a stranger writes no time");
    let fv = coin(&w.c, w.k());
    let bv_ = tb::bilateral_void(&w.lib, &live, &on, &w.script("KpfStmtVoid"), xk(&w.f), w.payer(&w.c, &fv)).expect("its own void");
    let sv = ok(w, "the stranger voids its own late part", &bv_);
    let cut = ((st.bond - ENDER_PAY) / 4).max(ENDER_PAY).min(st.bond - ENDER_PAY);
    assert_eq!(st.bond - paid_to(&sv, &xk(&w.f)), cut, "the stranger's cut burned");
    let again = find(w, &sv, &pos.s.hash(), pos.s.clone(), 7_000);
    assert_eq!(again.value, pos.value, "the position again exactly as it was");
    assert!(again_note.s.of_183(&again.s), "the ticket stands on it");
}

/// `h` binds the birth (moving 138..156), the leg k and each level's units (docs/DESIGN-LAYOUT-W3.md, 4.2): a ticket whose
/// `h` is a byte off in any of them is refused by `KpfBiState`; the true one taken.
#[test]
fn h_binds_the_birth_the_leg_and_the_units() {
    h_binds_the_birth_the_leg_and_the_units_in(&world());
}

fn h_binds_the_birth_the_leg_and_the_units_in(w: &W) {
    let pos = pos_legs(w, &[(10 * SC, LONG, P10, w.market.id())], 10 * KAS, 20 * KAS);
    let c = Closes { k: 1, u_lo: 0, u_hi: 5 * SC };
    let good = ExitNote { hu: exit::hu_183(&pos.s, SIDE_A, &c).unwrap(), key: pos.s.a_key, side: SIDE_A, lo: px(960), hi: px(1_050), after: 0, expiry: 0, fee: FEE, k: 1, u_lo: 0, u_hi: 5 * SC };
    let x = px(1_053);
    let held = pos.value as i64;
    let (st, tk) = pos.s.exit_part_by(SIDE_A, 5 * SC, &[x], T0, held, xk(&w.f), &good).expect("the part");
    // (The birth a bit off in its first number, then in its last: build BIRTH's `born`.)
    let born = |i: usize| {
        let mut b = pos.s.birth;
        b[i] ^= 1;
        exit::hu_183(&pos.s.born(b), SIDE_A, &c).unwrap()
    };
    let offs = [
        ("the birth's first number a bit off", ExitNote { hu: born(0), ..good }),
        ("the birth's second number a bit off", ExitNote { hu: born(15), ..good }),
        ("k a unit off", ExitNote { hu: exit::hu_183(&pos.s, SIDE_A, &Closes { k: 2, ..c }).unwrap(), ..good }),
        ("uLo a unit off", ExitNote { hu: exit::hu_183(&pos.s, SIDE_A, &Closes { u_lo: 1, ..c }).unwrap(), ..good }),
        ("uHi a unit off", ExitNote { hu: exit::hu_183(&pos.s, SIDE_A, &Closes { u_hi: 5 * SC + 1, ..c }).unwrap(), ..good }),
    ];
    for (what, n) in offs {
        let note = placed(w, n);
        let f = coin(&w.f, w.k());
        assert_eq!(refused(w, &tb::bilateral_state_exit(&w.lib, &pos, &note, &w.script("KpfBiState"), &st, &tk.said(), w.payer(&w.f, &f)).expect("built")), vec![1], "{what}: refused");
    }
    let note = placed(w, good);
    let f = coin(&w.f, w.k());
    ok(w, "the ticket whose h is the side's", &tb::bilateral_state_exit(&w.lib, &pos, &note, &w.script("KpfBiState"), &st, &tk.said(), w.payer(&w.f, &f)).expect("built"));
}

// ---------------------------------------------------------------- the 249 form

struct Opened {
    r: OLive<Reserve>,
    seed: [u8; 32],
}

fn open(w: &W, owner: &Keypair, held: i64) -> Opened {
    let n = w.k();
    let anchor: Anchor = OLive { s: (), value: KAS as u64, id: Some(w.oid), op: op(n), daa: 6_000 };
    let f = coin(owner, n);
    let (b, r) = eb::reserve_open_bilateral(&w.lib, &anchor, &w.script("KpfResOpenBilateral"), terms(), w.tpl().committee, xk(owner), held, 1_000, w.payer(owner, &f)).expect("an opening");
    let sg = ok(w, "a reserve opened", &b);
    Opened { r: find(w, &sg, &r.hash(), r, 6_000), seed: thb::reserve_seed(&anchor) }
}

thread_local! {
    static TERMS: RefCell<HashMap<[u8; 32], Vec<u8>>> = RefCell::new(Default::default());
}
fn known(b: Vec<u8>) -> [u8; 32] {
    let h = kpf_protocol::committee::blake2b(&b);
    TERMS.with(|m| m.borrow_mut().insert(h, b));
    h
}
fn shown(h: &[u8; 32]) -> Vec<u8> {
    TERMS.with(|m| m.borrow().get(h).cloned()).unwrap_or_else(|| h.to_vec())
}

fn order(w: &W, owner: &Keypair, r: Option<&Opened>, way: i64, units: i64, margin: i64) -> EitherOrder {
    EitherOrder { tpl: known(w.tpl().bytes()), owner: xk(owner), sid: r.map(|o| o.r.s.sid).unwrap_or(NONE), direction: way + TAKES_BEHIND, left: units, price: P10, margin: if r.is_some() { margin.max(BEHIND_LEAST) } else { margin }, tip: 0, counter_margin: 0, margin_cap: 0, min_fill: 0, expiry: 0, fee: 0, first: 0 }
}

fn place_e(w: &W, o: &EitherOrder) -> OLive<EitherOrder> {
    let n = w.k();
    let anchor: Anchor = OLive { s: (), value: KAS as u64, id: Some(w.oid), op: op(n), daa: 6_000 };
    let who = w.who_of(&o.owner);
    let f = coin(who, n);
    let b = eb::place_behind(&w.lib, &anchor, &w.script("KpfOrderPlace"), o, &shown(&o.tpl), w.payer(who, &f)).expect("a placement");
    find(w, &ok(w, "an order placed", &b), &o.hash(), *o, 6_000)
}

/// A long 10 at 10 in the position with 10 KAS against B short behind a reserve holding `held`.
fn p249(w: &W, held: i64) -> (OLive<Either>, OLive<Reserve>) {
    let units = 10 * SC;
    let r = open(w, &w.b, held);
    let long = place_e(w, &order(w, &w.a, None, 1, units, 10 * KAS));
    let short = place_e(w, &order(w, &w.b, Some(&r), 2, units, 0));
    let takes: Vec<LibScript> = w.scripts.iter().filter(|s| s.s == "KpfResTakeLeg").cloned().collect();
    let bb = Behind { reserve: &r.r, seed: r.seed, row: 0, take: &takes[0] };
    let f = coin(&w.f, w.k());
    let (bt, mb) = eb::match_behind(&w.lib, &w.tpl(), &long, &short, None, Some(&bb), &w.script("KpfOrderMatchBehind"), units, P10, w.payer(&w.f, &f)).expect("a match");
    let sg = ok(w, "a match of one side behind", &bt);
    let pos = find(w, &sg, &mb.m.position.hash(), mb.m.position.clone(), 6_000);
    let rb = find(w, &sg, &mb.b.as_ref().unwrap().hash(), mb.b.clone().unwrap(), 6_000);
    (pos, rb)
}

/// A part of the side in the position on the 249 form given back where the reserve behind fails its test (B's reserve of
/// 12 KAS backs the leg's floor and cannot pay A's gain of 10 KAS at 11): through A's ticket by a stranger, the position
/// comes back with no time written (as it was), and A's own close at the next grid time is taken; A's own part given back
/// writes A's time `t0 + 701` (the mark's give-back time), its own close from the grid time after it.
#[test]
fn a_part_given_back_on_249_writes_no_time_for_a_stranger() {
    a_part_given_back_on_249_writes_no_time_for_a_stranger_in(&world());
}

fn a_part_given_back_on_249_writes_no_time_for_a_stranger_in(w: &W) {
    let x = px(1_100);
    for by in [&w.f, &w.a] {
        let (pos, rb) = p249(w, 12 * KAS);
        let held = pos.value as i64;
        let c = Closes { k: 1, u_lo: 0, u_hi: 5 * SC };
        let note = placed(w, ExitNote { hu: exit::hu_249(&pos.s, SIDE_A, &c).unwrap(), key: pos.s.x.a_key, side: SIDE_A, lo: 0, hi: px(1_050), after: 0, expiry: 0, fee: FEE, k: 1, u_lo: 0, u_hi: 5 * SC });
        let script = w.script("KpfBiStateBehind");
        let f = coin(by, w.k());
        let (sg, st, tk) = if by == &w.f {
            let shown = pos.s.mark_shows(SIDE_A, x, T0, held).map(|_| &rb);
            let (b, st, tk, _) = eb::exit_part_behind(&w.lib, &pos, &note, &script, SIDE_A, 5 * SC, x, T0, xk(by), shown, w.payer(by, &f)).expect("a ticket's part by a stranger");
            (ok(w, "a ticket's part on 249", &b), st, tk)
        } else {
            let shown = pos.s.mark_shows(SIDE_A, x, T0, held).map(|_| &rb);
            let (b, st, tk, _) = eb::part_behind(&w.lib, &pos, &script, SIDE_A, 0, 5 * SC, x, T0, shown, w.payer(by, &f)).expect("A's own part");
            (ok(w, "A's own part on 249", &b), st, tk)
        };
        let on = pos.s.bound_by(KIND_POSITION_WITHDRAW, SIDE_A, T0, &xk(by));
        let live = nth(&sg, 0, st.clone(), LANDED);
        let applied = mark_applied(&on, &tk, &st, &rb.s).expect("the apply's verdict");
        assert!(!applied.whole, "the reserve does not pay: given back ({:?})", applied.why);
        let fa = coin(&w.c, w.k());
        let (ba, ma) = eb::apply_mark_behind(&w.lib, &live, &on, &tk, &rb, &w.script("KpfBiApplyWithdrawBehind"), w.payer(&w.c, &fa)).expect("an apply");
        let sa = ok(w, "the part given back", &ba);
        let back = find(w, &sa, &ma.position.hash(), ma.position.clone(), 7_200);
        if by == &w.f {
            assert_eq!(back.s.x.a_cooldown, pos.s.x.a_cooldown, "a stranger's part given back writes no time");
        } else {
            assert_eq!(back.s.x.a_cooldown, T0 + 701, "the side's own part given back writes t0 + 701");
        }
        // A's own close at the next grid time after its time.
        let t1 = (back.s.x.a_cooldown.max(T0 + 100) + 99) / 100 * 100;
        let rbb = find(w, &sa, &rb.s.hash(), rb.s, 7_200);
        let ff = coin(&w.a, w.k());
        let shows = back.s.end_shows(kpf_protocol::thin::KIND_POSITION_CLOSE, SIDE_A, &[x], t1, back.value as i64);
        let built = match shows {
            Some(_) => eb::end_behind_shown(&w.lib, &back, &rbb, &script, kpf_protocol::thin::KIND_POSITION_CLOSE, SIDE_A, &[x], t1, w.payer(&w.a, &ff)),
            None => eb::end_behind_at(&w.lib, &back, &script, kpf_protocol::thin::KIND_POSITION_CLOSE, SIDE_A, &[x], t1, w.payer(&w.a, &ff)),
        }
        .expect("A's own close");
        ok(w, "A's own close at the next grid time", &built.0);
        println!("given back ({}): A's time {}, its close at {t1}", if by == &w.f { "a stranger's part" } else { "A's own part" }, back.s.x.a_cooldown);
    }
}

/// The bytes and the deepest stacks of build L's scripts over this file's paths, every test of it run on one world (of the
/// engine's 244; the project's budget 230), pinned exactly.
#[test]
fn sizes_and_stacks_l() {
    let w = world();
    the_cut_at_row_k_of_two_to_six_legs_in(&w);
    a_part_of_leg_two_of_three_then_a_close_telescopes_in(&w);
    no_statement_shows_a_leg_in(&w);
    a_ticket_reads_row_k_in(&w);
    a_stop_of_the_whole_and_a_take_of_five_units_in(&w);
    a_tickets_part_with_the_other_side_below_its_line_is_wrong_in(&w);
    a_late_strangers_part_is_voided_in(&w);
    h_binds_the_birth_the_leg_and_the_units_in(&w);
    a_part_given_back_on_249_writes_no_time_for_a_stranger_in(&w);
    let most = w.most.borrow();
    for n in ["KpfStmtAnswerRow", "KpfBiState", "KpfBiAnswerWithdraw", "KpfBiStateBehind", "KpfBiApplyWithdrawBehind", "KpfStmtApply"] {
        println!("{n}: {} bytes; deepest stack here {:?} of 244", tb::code_of(n).map(|c| c.len()).unwrap_or(0), most.get(n));
    }
    for (name, d) in most.iter() {
        assert!(*d < 230, "{name}: the stack held {d} items (the project's budget is 230 of the engine's 244)");
    }
}
