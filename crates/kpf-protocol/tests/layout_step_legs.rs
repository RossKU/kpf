//! Build STEP-LEGS of docs/DESIGN-LAYOUT-W3.md (item 1 of several legs behind a reserve, cells a and b): a step of leg k
//! of a position of 249 bytes of two to four legs, each of its own market, one side behind its reserve, stated by
//! `KpfBiStateLegsBehind` (kind 3 that names no leg, flag 3), answered by `KpfBiAnswerWithdrawBehind` and the row
//! answers, applied with the reserve by `KpfBiApplyWithdrawLegsBehind` or given back; and a liquidation of the whole of
//! such a position, which names its largest leg, answered by `KpfBiAnswerCloseLegsBehind`: WRONG where a step of that
//! leg could be applied and restores, RIGHT where none does. Its tests at the engine (`kpf_protocol::verify`), section
//! 9.2's line, each transaction from the tool's builders, or from the model's arithmetic where a test forges what no
//! builder writes.
//!
//! - `steps_of_two_to_four_legs`: of 2, 3 and 4 legs of as many markets, B behind (cell b) and A behind (cell a), the
//!   side in the position below its line: the step of the largest leg and of another leg k, each stated, answered RIGHT
//!   (point 0, and every row of three), applied: leg k cut by the least, its row and the ledger less the piece, the
//!   side's loss into the reserve, the fee and the bond to the side behind's key, its time `t0 + 701`, the side's raised.
//! - `the_least_and_its_neighbours`: of three legs, the step of leg 2 by u RIGHT; by u + 1, u - 1 and with the fee a
//!   sompi off, each stated as `KpfBiStateLegsBehind` takes it and answered WRONG; each other verdict refused.
//! - `a_whole_of_several_legs`: WRONG where a step of its largest leg restores, RIGHT where none does, and at the edge
//!   a sompi each way; one naming another leg WRONG; one naming none and cutting nothing refused by the statement.
//! - `no_step_could_be_applied`: two legs of one market (one row of the reserve), and five legs: the whole RIGHT where
//!   the arithmetic of a step restores, the tool refuses the step; the legs shown a bit off refused by the answer.
//! - `the_answers_keep_to_their_kinds`: the close answer refuses a step of several legs, the withdrawal answer a whole.
//! - `given_back_where_the_reserve_is_called`: the step given back, the reserve as it was, the stater's time `t0 + 701`.
//! - `random_books_step_or_end`: 3,000 random books: every step the least, the whole refused exactly where a step of
//!   its largest leg restores, every reserve holding `F` after a step; some at the engine.
//! - `sizes_stacks_and_masses_step_legs`: the two scripts' bytes and deepest stacks pinned, and the masses.

use std::cell::RefCell;
use std::collections::HashMap;

use kaspa_consensus_core::tx::{TransactionId, TransactionOutpoint};
use kaspa_consensus_core::Hash;
use kpf_protocol::bilateral::*;
use kpf_protocol::bilateral_build as tb;
use kpf_protocol::cmarket::CMarket;
use kpf_protocol::cross::{XLeg, XTerms, SIDE_A, SIDE_B};
use kpf_protocol::either::*;
use kpf_protocol::either_build as eb;
use kpf_protocol::either_legs::*;
use kpf_protocol::oracle_build::{OBuilt, OLive, OPlan, OSigned};
use kpf_protocol::reserve::Reserve;
use kpf_protocol::state::{LONG, SHORT};
use kpf_protocol::thin_build::{hash_spk, LibScript, Payer};
use kpf_protocol::tx::{p2pk_spk, Arg, KeySet, KeyUtxo, MIN_FEE_RATE};
use secp256k1::{Keypair, Secp256k1, SecretKey};

mod stack;

const KAS: i64 = 100_000_000;
const SC: i64 = 100_000_000;
/// 10 KAS a unit.
const P10: i64 = 1_000_000_000;
const T0: i64 = 6_500;
const LANDED: u64 = 6_510;
const DISPUTED: u64 = 6_520;
const CID: [u8; 32] = [0x53; 32];
/// A fee a unit a day of a fee leg: 0.001 KAS (0.01 % of 10 KAS).
const DAY_FEE: i64 = 100_000;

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
    markets: Vec<CMarket>,
    n: RefCell<u32>,
    /// The deepest stack each script input asked, where `stacks` (the engine's log of every opcode is slow for scripts
    /// this large: `sizes_stacks_and_masses_step_legs` alone reads it).
    most: RefCell<HashMap<String, usize>>,
    stacks: bool,
    /// The masses of the transactions measured: (what, size, transient).
    masses: RefCell<Vec<(String, u64, u64)>>,
}

impl W {
    fn script(&self, name: &str) -> LibScript {
        self.scripts.iter().find(|s| s.s == name).cloned().unwrap_or_else(|| panic!("{name}"))
    }
    fn payer<'a>(&self, who: &Keypair, funds: &'a [KeyUtxo]) -> Payer<'a> {
        Payer { funds, change_to: xk(who), rate: MIN_FEE_RATE }
    }
    fn k(&self) -> u32 {
        let mut n = self.n.borrow_mut();
        *n += 1;
        *n
    }
    fn side_key(&self, side: i64) -> &Keypair {
        if side == SIDE_A {
            &self.a
        } else {
            &self.b
        }
    }
}

fn world() -> W {
    let (a, b, c, f) = (kp(1), kp(2), kp(3), kp(9));
    let mut keys = KeySet::new();
    for k in [&a, &b, &c, &f] {
        keys.add_keypair(*k);
    }
    let cid = Hash::from_bytes(CID);
    let markets = (0..4u8).map(|i| CMarket::testnet(cid.as_bytes(), [0xd0 + i; 32])).collect();
    let funds = vec![KeyUtxo { amount: 2_000 * KAS as u64, ..fund_at(xk(&f), 1, 6_000) }];
    let (g, lib) = eb::either_lib_genesis(1, 11 * KAS as u64, None, Payer { funds: &funds, change_to: xk(&f), rate: MIN_FEE_RATE }).expect("genesis");
    let gs = g.sign(&keys).expect("genesis signed");
    let scripts = eb::either_lib_scripts(&gs.tx, 6_000);
    W { a, b, c, f, keys, lib, scripts, oid: Hash::from_bytes([0x5e; 32]), markets, n: RefCell::new(100), most: RefCell::new(HashMap::new()), stacks: false, masses: RefCell::new(vec![]) }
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
    for (i, l) in b.input_labels.iter().enumerate().filter(|_| w.stacks) {
        if l.starts_with("Kpf") && l != "KpfObject" {
            let (_, d) = stack::deepest_at(&sg, i);
            let mut m = w.most.borrow_mut();
            let e = m.entry(l.clone()).or_insert(0);
            *e = (*e).max(d);
        }
    }
    w.masses.borrow_mut().push((what.to_string(), sg.mass.size, sg.mass.transient));
    sg
}

/// The inputs that refuse `b`, signed.
fn refused(w: &W, b: &OBuilt) -> Vec<usize> {
    let sg = b.sign(&w.keys).unwrap_or_else(|e| panic!("the builder: {e}"));
    let v = kpf_protocol::verify::verify(&sg.tx, &sg.entries);
    (0..sg.tx.inputs.len()).filter(|i| !v.input_ok(*i)).collect()
}

fn paid_to(sg: &OSigned, key: &[u8; 32]) -> i64 {
    let spk = p2pk_spk(key);
    sg.tx.outputs.iter().filter(|o| o.script_public_key == spk).map(|o| o.value as i64).sum()
}

fn with_arg(b: &OBuilt, input: usize, i: usize, a: Arg) -> OBuilt {
    let mut c = b.clone();
    match &mut c.plans[input] {
        OPlan::Contract { args, .. } => args[i] = a,
        _ => panic!("input {input} is not a script"),
    }
    c
}

/// A leg of a book: its units, its direction, its entry, its market (0 to 3) and its fee a unit a day (0: none).
type L = (i64, i64, i64, usize, i64);

/// A position of 249 bytes of the legs `legs`, the side `behind` behind its reserve holding `held` (each leg in its row
/// `rows[i]` of that reserve, taken as `KpfResTakeLeg` takes it), the other side in the position with `margin`; both
/// counter margins 2 KAS; both sides' times 6,000. The position carries the mark where its legs are of several
/// markets, and the flag of a fee where a leg has one. `called`: the reserve's call place (nothing: not called).
#[allow(clippy::too_many_arguments)]
fn book_rows(w: &W, behind: i64, legs: &[L], rows: &[usize], margin: i64, held: i64, called: i64) -> (OLive<Either>, OLive<Reserve>) {
    let n = legs.len();
    let cm = w.markets[0].committee_id;
    let xl: Vec<XLeg> = legs.iter().map(|(u, d, e, m, _)| XLeg { market: w.markets[*m].id(), committee: cm, scale: SC, price_max: w.markets[*m].p.price_max, size: *u, dir: *d, entry: *e }).collect();
    let fees: Vec<Option<HoldingFee>> = legs.iter().map(|l| (l.4 != 0).then_some(HoldingFee { fee: l.4, from: 6_000 })).collect();
    let any_fee = fees.iter().any(|f| f.is_some());
    let owner = xk(w.side_key(behind));
    let mut r = reserve_opened(terms(), owner, held, 1_000);
    let k = w.k() as u8;
    r.sid = [k, 0x5b, 0x5c, 0x5d, 0x5e, 0x5f, 0x60, 0x61, 0x62, 0x63, 0x64, 0x65, 0x66, 0x67, 0x68, 0x69, 0x6a, 0x6b, 0x6c, 0x6d, 0x6e, 0x6f, 0x70, 0x71, 0x72, 0x73, 0x74, 0x75, 0x76, 0x77, 0x78, 0x7a];
    for (i, l) in xl.iter().enumerate() {
        r = take_fee(&r, behind, l, fees[i].as_ref(), rows[i]).expect("the reserve takes the leg");
    }
    r.called = called;
    let marked = legs.iter().any(|l| l.3 != legs[0].3);
    let x = Bilateral {
        t: terms(),
        legs: xl,
        a_key: xk(&w.a),
        b_key: xk(&w.b),
        a_margin: if behind == SIDE_A { 0 } else { margin },
        b_margin: if behind == SIDE_B { 0 } else { margin },
        cooldown: 0,
        dispute_period: 600,
        bond_bps: 1_000,
        a_counter_margin: 2 * KAS,
        b_counter_margin: 2 * KAS,
        birth: [9; 16],
        count: n as i64 + if marked { MARK } else { 0 } + if any_fee { FEE_FLAG * MARK } else { 0 },
        a_cooldown: 6_000,
        b_cooldown: 6_000,
        fees: if any_fee { fees } else { vec![] },
    };
    let e = Either { x, sid_a: if behind == SIDE_A { r.sid } else { NONE }, sid_b: if behind == SIDE_B { r.sid } else { NONE } };
    e.check().expect("a position of this form");
    let pos = OLive { s: e.clone(), value: e.pot() as u64, id: Some(w.oid), op: op(w.k()), daa: 6_000 };
    let ro = OLive { s: r, value: r.held as u64, id: Some(w.oid), op: op(w.k()), daa: 6_000 };
    (pos, ro)
}

/// The legs of a book of `n` legs of as many markets: A long 10 at 10, short 6 at 12, long 8 at 9, short 4 at 20,
/// the second with a fee A pays where `fee` (A short, the fee below nothing).
fn legs_of(n: usize, fee: bool) -> Vec<L> {
    let all = [(10 * SC, LONG, P10, 0usize, 0i64), (6 * SC, SHORT, px(1_200), 1, if fee { -DAY_FEE } else { 0 }), (8 * SC, LONG, px(900), 2, 0), (4 * SC, SHORT, px(2_000), 3, 0)];
    all[..n].to_vec()
}

/// What the legs `legs` were entered at, in sompi.
fn notional(legs: &[L]) -> i64 {
    legs.iter().map(|l| worth(l.0, l.2, SC)).sum()
}

/// A book of `legs` with `behind` behind its reserve and the side in the position holding 6 % of the legs' notional:
/// above its line at the entries, below it after a move of 2 % against it.
fn book(w: &W, behind: i64, legs: &[L]) -> (OLive<Either>, OLive<Reserve>) {
    book_rows(w, behind, legs, &(0..legs.len()).collect::<Vec<_>>(), notional(legs) * 6 / 100, 1_000 * KAS, 0)
}

/// Each leg's price moved `bps` basis points against `p`, the side in the position: where `p` is A, its long legs down
/// and its short ones up; where it is B, the other way.
fn against(legs: &[L], p: i64, bps: i64) -> Vec<i64> {
    legs.iter().map(|l| if (l.1 == LONG) == (p == SIDE_A) { l.2 * (10_000 - bps) / 10_000 } else { l.2 * (10_000 + bps) / 10_000 }).collect()
}

/// A statement on `pos` stated by its stater as `KpfBiStateLegsBehind` takes it, landed at `LANDED`.
fn state(w: &W, what: &str, pos: &OLive<Either>, st: &Statement, tk: &PosWithdraw, ns: i64, asked: i64) -> OLive<Statement> {
    let by = if st.stater_key == xk(&w.a) { &w.a } else { &w.b };
    let f = coin(by, w.k());
    let sg = ok(w, what, &eb::state_behind(&w.lib, pos, &w.script("KpfBiStateLegsBehind"), st, &tk.said(), ns, asked, w.payer(by, &f)).unwrap_or_else(|e| panic!("{what}: {e}")));
    nth(&sg, 0, *st, LANDED)
}

/// The step of `side` of `pos` cutting leg `k` (0: the largest, the tool's) at the prices `a` of `T0`, by the other
/// side's key, as the tool builds it, stated: the live statement, its statement, trace and what it writes.
fn stepped(w: &W, pos: &OLive<Either>, side: i64, k: i64, a: &[i64], what: &str) -> (OLive<Statement>, Statement, PosWithdraw, Marked) {
    let by = w.side_key(3 - side);
    let f = coin(by, w.k());
    let s = w.script("KpfBiStateLegsBehind");
    let (b, st, tk, m) = if k == 0 { eb::step_behind_at(&w.lib, pos, &s, side, a, T0, w.payer(by, &f)) } else { eb::step_legs_behind(&w.lib, pos, &s, side, k, a, T0, w.payer(by, &f)) }.unwrap_or_else(|e| panic!("{what}: {e}"));
    let sg = ok(w, &format!("{what}: the statement"), &b);
    (nth(&sg, 0, st, LANDED), st, tk, m)
}

/// The step of `side` of `pos` by `u` units of leg `k` at the prices `a`, its amount `amount`, forged as
/// `KpfBiStateLegsBehind` takes it (its outputs the script's, whatever its end says): the statement and what it says.
fn forged_step(pos: &OLive<Either>, side: i64, k: i64, u: i64, amount: i64, a: &[i64]) -> (Statement, PosWithdraw, Marked) {
    let x = &pos.s;
    let held = pos.value as i64;
    let other = 3 - side;
    let key = x.x.key_of(other).unwrap();
    let cut = x.x.cut_k(k, u);
    let tk = PosWithdraw::of_cut(side, amount, x.x.trace_cut_at(a, T0, Some(cut)), Some(cut));
    let b = x.bound(KIND_POSITION_LIQUIDATE, side, T0);
    let m = b.step_next(side, amount, Some(cut), &tk.rows, held, T0).expect("its outputs");
    let outs = b.mark_outs(&m, &tk.rows[tk.rows.len() - 1].h);
    let bond = x.bond_of_end_shown(KIND_POSITION_LIQUIDATE, side, other, m.gain.max(0), &key, None);
    (Statement { position: b.hash(), dispute_period: x.x.dispute_period, max_delay: x.x.t.late_daa, kind: KIND_POSITION_LIQUIDATE, t0: T0, arg: tk.arg(), outs, bond, stater_key: key, held }, tk, m)
}

/// The liquidation of the whole of `side` of `pos` at the prices `a`, naming leg `named` (its head and units; 0: none),
/// its outputs the rule of the whole's (the note of the reserve behind, the side's due less its loss and the fee),
/// forged whatever its end says: the statement, what it says and the end.
fn forged_whole(pos: &OLive<Either>, side: i64, named: i64, a: &[i64]) -> (Statement, PosWithdraw, EitherEnd) {
    let x = &pos.s;
    let held = pos.value as i64;
    let key = x.x.key_of(3 - side).unwrap();
    let b = x.bound(KIND_POSITION_LIQUIDATE, side, T0);
    let largest = Bilateral::largest_leg_k(&x.x.trace_at(a, T0));
    let e = b.ended_whole(KIND_POSITION_LIQUIDATE, side, largest, &x.x.trace_without_at(a, largest, T0), &key, held).expect("the rule of the whole");
    let leave = usize::try_from(named - 1).ok().map(|i| (kpf_protocol::reserve::Head::of(&x.x.legs[i]), kpf_protocol::reserve::units_of(&x.x.legs[i])));
    let tk = PosWithdraw { side, amount: e.fee, rows: x.x.trace_without_at(a, named, T0), skip: named, leave };
    let bond = x.bond_of_end_shown(KIND_POSITION_LIQUIDATE, side, e.note.side, e.note.asked, &key, None);
    (Statement { position: b.hash(), dispute_period: x.x.dispute_period, max_delay: x.x.t.late_daa, kind: KIND_POSITION_LIQUIDATE, t0: T0, arg: tk.arg(), outs: x.end_outs(&e), bond, stater_key: key, held }, tk, e)
}

/// `point` of `live` disputed by `by`, landed.
fn disputed(w: &W, live: &OLive<Statement>, by: &Keypair, point: i64) -> OLive<Pointed> {
    let fd = coin(by, w.k());
    let (bp, q) = tb::bilateral_point(&w.lib, live, &w.script("KpfStmtDisputePoint"), xk(by), point, w.payer(by, &fd)).expect("a dispute");
    nth(&ok(w, "a point disputed", &bp), 0, q, DISPUTED)
}

/// Point 0 of `live` (on `on`, the position as bound) disputed by `by` and answered by C, by the step's answer
/// (`KpfBiAnswerWithdrawBehind`) where `step`, else the close's (`KpfBiAnswerCloseLegsBehind`): the verdict found (the
/// model's), taken; the other refused.
fn point_zero(w: &W, live: &OLive<Statement>, on: &Either, tk: &PosWithdraw, by: &Keypair, step: bool) -> bool {
    let q = disputed(w, live, by, 0);
    let answer = |force: Option<bool>| {
        let fc = coin(&w.c, w.k());
        if step {
            eb::answer_withdraw_behind(&w.lib, &q, on, tk, &w.script("KpfBiAnswerWithdrawBehind"), xk(&w.c), w.payer(&w.c, &fc), force).expect("an answer")
        } else {
            eb::answer_close_behind(&w.lib, &q, on, tk, &w.script("KpfBiAnswerCloseLegsBehind"), xk(&w.c), w.payer(&w.c, &fc), force).expect("an answer")
        }
    };
    let (ba, right) = answer(None);
    ok(w, &format!("point 0 answered ({})", if step { "a step" } else { "a whole" }), &ba);
    let (forced, _) = answer(Some(!right));
    assert!(!refused(w, &forced).is_empty(), "point 0: the other verdict is refused");
    right
}

/// Row `i` (from 1) of `live` disputed by `by` and answered by C: the verdict found, taken; the other refused.
fn row_answered(w: &W, live: &OLive<Statement>, on: &Either, tk: &PosWithdraw, i: usize, by: &Keypair) -> bool {
    let at = 2 * i as i64 - 1;
    let q = disputed(w, live, by, at);
    let answer = |force: Option<bool>| -> (OBuilt, bool) {
        let fc = coin(&w.c, w.k());
        if on.x.fee_of(i - 1).is_some() {
            eb::answer_row_fee_behind(&w.lib, &q, on, tk, at, &w.script("KpfBiAnswerRowHoldingFee"), xk(&w.c), w.payer(&w.c, &fc), force).expect("an answer")
        } else {
            tb::bilateral_answer_row(&w.lib, &q, tk, at, &on.x.chain_before(i - 1), &on.x.legs[i - 1], &w.script("KpfStmtAnswerRow"), xk(&w.c), w.payer(&w.c, &fc), force).expect("an answer")
        }
    };
    let (ba, right) = answer(None);
    ok(w, "a row answered", &ba);
    let (forced, _) = answer(Some(!right));
    assert!(!refused(w, &forced).is_empty(), "row {i}: the other verdict is refused");
    right
}

/// The step applied with its reserve by C, at the first time it could be: the transaction, what the model writes and
/// each leg's row.
fn applied(w: &W, live: &OLive<Statement>, on: &Either, tk: &PosWithdraw, r: &OLive<Reserve>, what: &str) -> (OSigned, MarkApplied, Vec<usize>) {
    let fa = coin(&w.c, w.k());
    let (b, ma, rows) = eb::apply_mark_legs_behind(&w.lib, live, on, tk, r, &w.script("KpfBiApplyWithdrawLegsBehind"), w.payer(&w.c, &fa)).unwrap_or_else(|e| panic!("{what}: {e}"));
    let sg = ok(w, &format!("{what}: the apply"), &b);
    find(w, &sg, &ma.reserve.hash(), ma.reserve, 7_200);
    (sg, ma, rows)
}

/// Steps of 2, 3 and 4 legs of as many markets (docs/DESIGN-LAYOUT-W3.md, 9.2, STEP-LEGS), B behind (cell b) and A
/// behind (cell a), the second leg with a fee A pays, the side in the position below its line after a move of 1.7 %
/// against it: the step of the largest leg (the tool's), and of the last other leg whose step restores (any leg, the
/// stater's choice), each the
/// least cut of its leg that brings the side to its floor. Each stated by `KpfBiStateLegsBehind`; of three legs, point
/// 0 and every row answered RIGHT; applied with the reserve: leg k cut by u, every leg entered again at its row's
/// price, leg k's row and the ledger less the piece, the side's loss into the reserve, the reserve holding its floors,
/// the fee and the bond to the side behind's key, the side's margin less the fee and its loss, its time raised, the
/// stater's `t0 + 701`.
#[test]
fn steps_of_two_to_four_legs() {
    steps_of_two_to_four_legs_in(&world(), &[2, 3, 4], &[SIDE_B, SIDE_A]);
}

fn steps_of_two_to_four_legs_in(w: &W, ns: &[usize], cells: &[i64]) {
    for n in ns.iter().copied() {
        for behind in cells.iter().copied() {
            let p = 3 - behind;
            let legs = legs_of(n, true);
            let a = against(&legs, p, 170);
            // (The largest leg, the tool's, and the last other leg whose step restores, the stater's choice.)
            let (pos0, _) = book(w, behind, &legs);
            let plain0 = pos0.s.x.trace_at(&a, T0);
            let kl = Bilateral::largest_leg_k(&plain0);
            let other = (1..=n as i64).rev().find(|k| *k != kl && pos0.s.step_least_leg(p, *k, &plain0).is_some()).expect("another leg whose step restores");
            for k in [0, other] {
                let (pos, r) = book(w, behind, &legs);
                let held = pos.value as i64;
                let what = format!("{n} legs, behind {behind}: a step of leg {}", if k == 0 { "the largest".to_string() } else { k.to_string() });
                let plain = pos.s.x.trace_at(&a, T0);
                let last = *plain.last().unwrap();
                assert!(pos.s.margin_of(p) + if p == SIDE_A { last.gain } else { -last.gain } < pos.s.mark_line(p, &last), "{what}: below its line");
                let (live, st, tk, m) = stepped(w, &pos, p, k, &a, &what);
                let c = tk.cut_of().expect("a step cuts");
                let kk = if k == 0 { Bilateral::largest_leg_k(&plain) } else { k };
                assert_eq!(c.k, kk, "{what}: the leg cut");
                assert_eq!(Some(c.u), pos.s.step_least_leg(p, kk, &plain), "{what}: the least");
                let x = a[(kk - 1) as usize];
                let wu = c.worth_at(x).unwrap();
                assert_eq!(tk.amount, liq_of(wu, terms().liq_fee_bps), "{what}: the fee on the piece");
                let on = pos.s.bound(KIND_POSITION_LIQUIDATE, p, T0);
                assert!(on.step_end_right_at(&tk, &st.stater_key, &st.outs, held, T0), "{what}: its end right");
                if n == 3 && k == 0 {
                    assert!(point_zero(w, &live, &on, &tk, w.side_key(p), true), "{what}: point 0 RIGHT");
                    for i in 1..=n {
                        assert!(row_answered(w, &live, &on, &tk, i, w.side_key(p)), "{what}: row {i} RIGHT");
                    }
                }
                let (sg, ma, rows) = applied(w, &live, &on, &tk, &r, &what);
                assert!(ma.whole, "{what}: applied ({:?})", ma.why);
                let rk = rows[(kk - 1) as usize];
                let us = units_as(behind, &pos.s.x.legs[(kk - 1) as usize]).signum() * c.u;
                assert_eq!((ma.reserve.rows[rk].net, ma.reserve.rows[rk].gross), (r.s.rows[rk].net - us, r.s.rows[rk].gross - c.u), "{what}: leg {kk}'s row loses the piece's units");
                for (i, row) in rows.iter().enumerate().filter(|(i, _)| *i as i64 != kk - 1) {
                    assert_eq!((ma.reserve.rows[*row].net, ma.reserve.rows[*row].gross), (r.s.rows[*row].net, r.s.rows[*row].gross), "{what}: leg {}'s row keeps its units", i + 1);
                }
                assert_eq!(ma.moved, -m.gain, "{what}: the side's loss into the reserve");
                assert!(m.gain < 0, "{what}: the side lost");
                assert!(ma.reserve.held - ma.reserve.owed >= ma.reserve.floors(), "{what}: the reserve holds its floors");
                assert_eq!(paid_to(&sg, &xk(w.side_key(behind))), tk.amount + st.bond, "{what}: the fee and the bond to the side behind's key");
                let after = find(w, &sg, &ma.position.hash(), ma.position.clone(), 7_200);
                assert_eq!(after.s.x.legs[(kk - 1) as usize].size, pos.s.x.legs[(kk - 1) as usize].size - c.u, "{what}: leg {kk} cut");
                assert!(after.s.x.legs.iter().zip(&a).all(|(l, y)| l.entry == *y), "{what}: every leg entered again at its row's price");
                assert_eq!(after.s.margin_of(p), pos.s.margin_of(p) + m.gain - tk.amount, "{what}: the side's margin less its loss and the fee");
                assert_eq!(after.s.x.time_of(behind), Some(T0 + 701), "{what}: the stater's time t0 + 701");
                assert_eq!(after.s.x.time_of(p), Some(T0 + 2), "{what}: the side's time raised");
                assert_eq!(after.value as i64, held + m.gain - tk.amount, "{what}: what the position holds");
            }
        }
    }
}

/// The least (docs/DESIGN-LAYOUT-W3.md, 2.3, of several legs): three legs, B behind, A below its line after a move of 2
/// % against it; the step of leg 2 by its least u answered RIGHT at point 0; by u + 1 (not the least), u - 1 (it does
/// not restore) and of u with the fee a sompi off, each stated as `KpfBiStateLegsBehind` takes it and its point 0
/// answered WRONG. Each other verdict refused.
#[test]
fn the_least_and_its_neighbours() {
    the_least_and_its_neighbours_in(&world());
}

fn the_least_and_its_neighbours_in(w: &W) {
    let legs = legs_of(3, false);
    let a = against(&legs, SIDE_A, 200);
    let (pos, _) = book(w, SIDE_B, &legs);
    let plain = pos.s.x.trace_at(&a, T0);
    let u = pos.s.step_least_leg(SIDE_A, 2, &plain).expect("a step of leg 2 restores");
    let fee = |u: i64| liq_of(pos.s.x.cut_k(2, u).worth_at(a[1]).unwrap(), terms().liq_fee_bps);
    let on = pos.s.bound(KIND_POSITION_LIQUIDATE, SIDE_A, T0);
    for (what, uu, amount, right) in [("u", u, fee(u), true), ("u + 1", u + 1, fee(u + 1), false), ("u - 1", u - 1, fee(u - 1), false), ("u, the fee a sompi off", u, fee(u) + 1, false)] {
        let (st, tk, m) = forged_step(&pos, SIDE_A, 2, uu, amount, &a);
        let live = state(w, &format!("the step of leg 2 by {what}"), &pos, &st, &tk, SIDE_B, m.gain.max(0));
        assert_eq!(point_zero(w, &live, &on, &tk, &w.a, true), right, "the step of leg 2 by {what}");
    }
}

/// The whole of several legs (docs/DESIGN-LAYOUT-W3.md, 2.1; build STEP-LEGS): three legs, B behind. After a move of 2
/// % against A, a step of the largest leg restores: the whole naming it answered WRONG, the model refusing it and
/// stating the step instead. After a move of 8 %, none does: the whole naming it answered RIGHT (the tool's), one
/// naming leg 3 WRONG. At the edge of the move where a cut of all the largest leg's units but one just restores, the
/// whole WRONG, and a basis point further RIGHT. A liquidation naming no leg and cutting nothing is refused by
/// `KpfBiStateLegsBehind` (a step cuts).
#[test]
fn a_whole_of_several_legs() {
    a_whole_of_several_legs_in(&world());
}

fn a_whole_of_several_legs_in(w: &W) {
    let legs = legs_of(3, false);
    let (pos, _) = book(w, SIDE_B, &legs);
    let held = pos.value as i64;
    let on = pos.s.bound(KIND_POSITION_LIQUIDATE, SIDE_A, T0);
    let largest = |a: &[i64]| Bilateral::largest_leg_k(&pos.s.x.trace_at(a, T0));
    // Where a step restores.
    let a = against(&legs, SIDE_A, 200);
    let e = pos.s.ends_by(KIND_POSITION_LIQUIDATE, SIDE_A, &a, T0, held).expect_err("the model refuses the whole");
    assert!(e.to_string().contains("a step of the largest leg"), "{e}");
    assert!(pos.s.stepped_at(SIDE_A, &a, T0, held).is_ok(), "the step instead");
    let (st, tk, _) = forged_whole(&pos, SIDE_A, largest(&a), &a);
    let live = state(w, "the whole where a step restores", &pos, &st, &tk, SIDE_B, 0);
    assert!(!point_zero(w, &live, &on, &tk, &w.a, false), "the whole where a step of the largest leg restores: WRONG");
    // Where none does.
    let a = against(&legs, SIDE_A, 800);
    assert!(pos.s.stepped_at(SIDE_A, &a, T0, held).is_err(), "no step restores at 8 %");
    let (st, tk, _) = pos.s.ends_by(KIND_POSITION_LIQUIDATE, SIDE_A, &a, T0, held).expect("the whole at 8 %");
    assert_eq!(tk.skip, largest(&a), "the whole names the largest leg");
    let live = state(w, "the whole where no step restores", &pos, &st, &tk, SIDE_B, 0);
    assert!(point_zero(w, &live, &on, &tk, &w.a, false), "the whole where no step restores: RIGHT");
    let (st, tk, _) = forged_whole(&pos, SIDE_A, 3, &a);
    assert_ne!(largest(&a), 3);
    let live = state(w, "the whole naming leg 3", &pos, &st, &tk, SIDE_B, 0);
    assert!(!point_zero(w, &live, &on, &tk, &w.a, false), "the whole naming another leg: WRONG");
    // The edge, in basis points of the move: the last where the whole is refused and the first where it is not.
    let refused_at = |bps: i64| {
        let a = against(&legs, SIDE_A, bps);
        let k = largest(&a);
        let l = pos.s.x.legs[(k - 1) as usize];
        let rows = pos.s.x.trace_without_at(&a, k, T0);
        on.ended_whole(KIND_POSITION_LIQUIDATE, SIDE_A, k, &rows, &xk(&w.b), held).is_some() && on.ended_said(KIND_POSITION_LIQUIDATE, SIDE_A, k, &rows, &xk(&w.b), held, Some((l.scale, kpf_protocol::reserve::units_of(&l)))).is_none()
    };
    let edge = (200..800).find(|b| !refused_at(*b)).expect("an edge");
    assert!(refused_at(edge - 1));
    for (bps, right) in [(edge - 1, false), (edge, true)] {
        let a = against(&legs, SIDE_A, bps);
        let (st, tk, _) = forged_whole(&pos, SIDE_A, largest(&a), &a);
        let live = state(w, &format!("the whole at {bps} basis points"), &pos, &st, &tk, SIDE_B, 0);
        assert_eq!(point_zero(w, &live, &on, &tk, &w.a, false), right, "the whole at the edge, {bps} basis points");
    }
    println!("the edge: a move of {edge} basis points against A");
    // Naming none, cutting nothing: a step that cuts nothing, refused by the statement.
    let a = against(&legs, SIDE_A, 800);
    let (st, tk, _) = forged_whole(&pos, SIDE_A, 0, &a);
    let f = coin(&w.b, w.k());
    let b = eb::state_behind(&w.lib, &pos, &w.script("KpfBiStateLegsBehind"), &st, &tk.said(), SIDE_B, 0, w.payer(&w.b, &f)).expect("built");
    assert_eq!(refused(w, &b), vec![1], "a liquidation naming no leg and cutting nothing is refused by KpfBiStateLegsBehind");
}

/// Where no step could be applied (docs/DESIGN-LAYOUT-W3.md, 3.2): `KpfBiApplyWithdrawLegsBehind` holds four legs at the
/// most, each in a row of its own. Two legs of one market (A long 10 at 10 and 4 at 11, B behind, one row) and five
/// legs (the fifth of the first's market): after a move of 1.7 % where a step of the largest leg would restore by its
/// arithmetic, the tool refuses the step and states the whole, answered RIGHT (the answer folds the legs it is shown:
/// they share a market). The same two legs in two markets: the whole WRONG. The answer shown the legs with their fees'
/// mask a bit off (they fold to another root): refused by the answer.
#[test]
fn no_step_could_be_applied() {
    no_step_could_be_applied_in(&world());
}

fn no_step_could_be_applied_in(w: &W) {
    for (what, legs, rows, apt) in [
        ("two legs of one market", vec![(10 * SC, LONG, P10, 0usize, 0i64), (4 * SC, LONG, px(1_100), 0, 0)], vec![0usize, 0], false),
        ("five legs", vec![(10 * SC, LONG, P10, 0usize, 0i64), (6 * SC, SHORT, px(1_200), 1, 0), (8 * SC, LONG, px(900), 2, 0), (4 * SC, SHORT, px(2_000), 3, 0), (2 * SC, LONG, px(1_050), 0, 0)], vec![0, 1, 2, 3, 0], false),
        ("two legs of two markets", vec![(10 * SC, LONG, P10, 0usize, 0i64), (4 * SC, LONG, px(1_100), 1, 0)], vec![0, 1], true),
    ] {
        let (pos, _) = book_rows(w, SIDE_B, &legs, &rows, notional(&legs) * 6 / 100, 1_000 * KAS, 0);
        let held = pos.value as i64;
        let a = against(&legs, SIDE_A, 170);
        let k = Bilateral::largest_leg_k(&pos.s.x.trace_at(&a, T0));
        assert!(pos.s.step_least_leg(SIDE_A, k, &pos.s.x.trace_at(&a, T0)).is_some(), "{what}: a step of the largest leg restores by its arithmetic");
        assert_eq!(pos.s.steppable_legs(), apt, "{what}: whether a step could be applied");
        let on = pos.s.bound(KIND_POSITION_LIQUIDATE, SIDE_A, T0);
        let (st, tk, _) = forged_whole(&pos, SIDE_A, k, &a);
        if !apt {
            assert!(pos.s.stepped_at(SIDE_A, &a, T0, held).is_err(), "{what}: the tool refuses the step");
            let (st2, tk2, _) = pos.s.ends_by(KIND_POSITION_LIQUIDATE, SIDE_A, &a, T0, held).expect("the whole");
            assert_eq!((st2, tk2.clone()), (st, tk.clone()), "{what}: the tool's whole is the one forged");
        }
        let live = state(w, &format!("{what}: the whole"), &pos, &st, &tk, SIDE_B, 0);
        assert_eq!(point_zero(w, &live, &on, &tk, &w.a, false), !apt, "{what}: the whole is {}", if apt { "WRONG" } else { "RIGHT" });
        if what == "two legs of one market" {
            // (The answer's legs shown a bit off: the 23rd argument, the mask; they fold to another root.)
            let live = state(w, "two legs of one market: the whole again", &pos, &st, &tk, SIDE_B, 0);
            let q = disputed(w, &live, &w.a, 0);
            let fc = coin(&w.c, w.k());
            let (b, _) = eb::answer_close_behind(&w.lib, &q, &on, &tk, &w.script("KpfBiAnswerCloseLegsBehind"), xk(&w.c), w.payer(&w.c, &fc), None).expect("an answer");
            ok(w, "the legs as they are", &b);
            let q = disputed(w, &state(w, "two legs of one market: the whole a third time", &pos, &st, &tk, SIDE_B, 0), &w.a, 0);
            let fc = coin(&w.c, w.k());
            let (b, _) = eb::answer_close_behind(&w.lib, &q, &on, &tk, &w.script("KpfBiAnswerCloseLegsBehind"), xk(&w.c), w.payer(&w.c, &fc), None).expect("an answer");
            assert_eq!(refused(w, &with_arg(&b, 1, 22, Arg::V(silverscript_abi::ArtifactValue::Int(1)))), vec![1], "the legs shown with the mask a bit off: refused by the answer");
        }
    }
}

/// Each answer keeps to its kind (docs/DESIGN-LAYOUT-W3.md, 2.2, of several legs): a step of three legs answered by
/// `KpfBiAnswerCloseLegsBehind`, either verdict, refused; a whole of three legs answered by
/// `KpfBiAnswerWithdrawBehind`, either verdict, refused.
#[test]
fn the_answers_keep_to_their_kinds() {
    let w = world();
    let legs = legs_of(3, false);
    let (pos, _) = book(&w, SIDE_B, &legs);
    let on = pos.s.bound(KIND_POSITION_LIQUIDATE, SIDE_A, T0);
    let a = against(&legs, SIDE_A, 200);
    let (live, _, tk, _) = stepped(&w, &pos, SIDE_A, 0, &a, "a step of three legs");
    let q = disputed(&w, &live, &w.a, 0);
    for v in [true, false] {
        let fc = coin(&w.c, w.k());
        let (b, _) = eb::answer_close_behind(&w.lib, &q, &on, &tk, &w.script("KpfBiAnswerCloseLegsBehind"), xk(&w.c), w.payer(&w.c, &fc), Some(v)).expect("built");
        assert!(!refused(&w, &b).is_empty(), "the close answer refuses a step ({v})");
    }
    let a = against(&legs, SIDE_A, 800);
    let (st, tk, _) = pos.s.ends_by(KIND_POSITION_LIQUIDATE, SIDE_A, &a, T0, pos.value as i64).expect("the whole");
    let live = state(&w, "a whole of three legs", &pos, &st, &tk, SIDE_B, 0);
    let q = disputed(&w, &live, &w.a, 0);
    assert!(eb::answer_withdraw_behind(&w.lib, &q, &on, &tk, &w.script("KpfBiAnswerWithdrawBehind"), xk(&w.c), w.payer(&w.c, &coin(&w.c, w.k())), None).is_err(), "the tool answers no whole by the withdrawal answer");
}

/// Given back where the reserve is called (docs/DESIGN-LAYOUT-W3.md, 2.3, as of one leg): three legs, B behind a
/// reserve whose call place is not nothing; B's step of A is stated and stands, and its apply gives the position back:
/// the reserve written again as it was, B's time written again as `t0 + 701`, A's as it was, the position holding what
/// it held, B's bond back.
#[test]
fn given_back_where_the_reserve_is_called() {
    let w = world();
    let legs = legs_of(3, false);
    let (pos, r) = book_rows(&w, SIDE_B, &legs, &[0, 1, 2], notional(&legs) * 6 / 100, 1_000 * KAS, 1);
    let a = against(&legs, SIDE_A, 200);
    let (live, st, tk, _) = stepped(&w, &pos, SIDE_A, 0, &a, "a step on a called reserve");
    let on = pos.s.bound(KIND_POSITION_LIQUIDATE, SIDE_A, T0);
    let (sg, ma, _) = applied(&w, &live, &on, &tk, &r, "a step on a called reserve");
    assert!(!ma.whole, "given back");
    let back = find(&w, &sg, &ma.position.hash(), ma.position.clone(), 7_200);
    assert_eq!(back.s.x.b_cooldown, T0 + 701, "B's time written again t0 + 701");
    assert_eq!(back.s.x.a_cooldown, pos.s.x.a_cooldown, "A's time as it was");
    assert_eq!(back.value, pos.value, "the position holds what it held");
    find(&w, &sg, &r.s.hash(), r.s, 7_200);
    assert_eq!(paid_to(&sg, &st.stater_key), st.bond, "B's bond back");
}

/// A small generator of numbers (xorshift), so that the books are the same at every run.
struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn up(&mut self, n: u64) -> i64 {
        (self.next() % n) as i64
    }
}

/// 3,000 random books (docs/DESIGN-LAYOUT-W3.md, 9.2): 2 to 4 legs of as many markets, A or B behind, units 1 to 50,
/// entries 5 to 20 KAS, a fee leg or none, the side in the position holding 3 to 12 % of the notional, each leg's price
/// moved against it by 0 to 15 %. Wherever the side stands below its line: where a cut of all the largest leg's units
/// but one restores, the whole is refused and the step of that leg is the least (it holds at u and not at u - 1), its
/// end right and, applied, the reserve holds what it owes and its floors, leg k's row less the piece; elsewhere the
/// whole is stated. Every `engine_every`th step is stated and applied at the engine.
#[test]
fn random_books_step_or_end() {
    random_books_step_or_end_in(&world(), 3_000, 40);
}

fn random_books_step_or_end_in(w: &W, books: usize, engine_every: usize) {
    let mut g = Rng(0x2545_f491_4f6c_dd1d);
    let (mut steps, mut wholes, mut above, mut applied_n, mut at_engine) = (0, 0, 0, 0, 0);
    for i in 0..books {
        let n = 2 + g.up(3) as usize;
        let behind = 1 + g.up(2);
        let p = 3 - behind;
        let fee_at = g.up(n as u64 + 1) as usize;
        let legs: Vec<L> = (0..n).map(|k| ((1 + g.up(50)) * SC, if g.up(2) == 0 { LONG } else { SHORT }, (500 + g.up(1_500)) * 1_000_000, k, if k == fee_at { if g.up(2) == 0 { DAY_FEE } else { -DAY_FEE } } else { 0 })).collect();
        let margin = notional(&legs) * (3 + g.up(10)) / 100;
        let (pos, r) = book_rows(w, behind, &legs, &(0..n).collect::<Vec<_>>(), margin, 10_000 * KAS, 0);
        let held = pos.value as i64;
        let a: Vec<i64> = legs.iter().map(|l| {
            let bps = g.up(1_500);
            if (l.1 == LONG) == (p == SIDE_A) { l.2 * (10_000 - bps) / 10_000 } else { l.2 * (10_000 + bps) / 10_000 }
        }).collect();
        let plain = pos.s.x.trace_at(&a, T0);
        let last = *plain.last().unwrap();
        let due = pos.s.margin_of(p) + if p == SIDE_A { last.gain } else { -last.gain };
        if due >= pos.s.mark_line(p, &last) {
            above += 1;
            continue;
        }
        let k = Bilateral::largest_leg_k(&plain);
        let l = pos.s.x.legs[(k - 1) as usize];
        let w1 = pos.s.x.cut_k(k, l.size - 1).worth_at(a[(k - 1) as usize]).unwrap();
        let restores = l.size >= 2 && pos.s.step_holds(p, &last, w1);
        let on = pos.s.bound(KIND_POSITION_LIQUIDATE, p, T0);
        let whole = pos.s.ends_by(KIND_POSITION_LIQUIDATE, p, &a, T0, held);
        match pos.s.stepped_at(p, &a, T0, held) {
            Ok((st, tk, m)) => {
                steps += 1;
                assert!(restores, "book {i}: a step only where a cut of all the largest leg's units but one restores");
                assert!(whole.is_err(), "book {i}: the whole refused where a step restores");
                let c = tk.cut_of().unwrap();
                assert_eq!(c.k, k, "book {i}: the largest leg");
                let wu = c.worth_at(a[(k - 1) as usize]).unwrap();
                let wv = pos.s.x.cut_k(k, c.u - 1).worth_at(a[(k - 1) as usize]).unwrap();
                assert!(pos.s.step_holds(p, &last, wu) && !pos.s.step_holds(p, &last, wv), "book {i}: the least");
                assert!(on.step_end_right_at(&tk, &st.stater_key, &st.outs, held, T0), "book {i}: its end right");
                let (ma, rows) = mark_applied_legs(&on, &tk, &st, &r.s).expect("the apply's verdict");
                if ma.whole {
                    applied_n += 1;
                    let s = ma.reserve;
                    assert!(s.held - s.owed >= s.floors(), "book {i}: held {} owed {} F {}", s.held, s.owed, s.floors());
                    let rk = rows[(k - 1) as usize];
                    assert_eq!(s.rows[rk].gross, r.s.rows[rk].gross - c.u, "book {i}: leg {k}'s row less the piece");
                    assert_eq!(ma.moved, -m.gain, "book {i}: the side's loss into the reserve");
                }
                if steps % engine_every == 1 {
                    at_engine += 1;
                    let (live, st2, tk2, _) = stepped(w, &pos, p, 0, &a, &format!("random book {i}"));
                    assert_eq!((st2, tk2.clone()), (st, tk.clone()));
                    let (_, ma2, _) = applied(w, &live, &on, &tk, &r, &format!("random book {i}"));
                    assert_eq!(ma2.whole, ma.whole);
                }
            }
            Err(_) => {
                wholes += 1;
                assert!(!restores || !pos.s.steppable_legs(), "book {i}: no step where one restores and could be applied");
                let (_, tk, _) = whole.unwrap_or_else(|e| panic!("book {i}: the whole: {e}"));
                assert_eq!(tk.skip, k, "book {i}: the whole names the largest leg");
            }
        }
    }
    println!("{books} random books: {steps} steps ({applied_n} applied), {wholes} wholes, {above} above the line; {at_engine} at the engine");
    assert!(steps > books / 10 && wholes > books / 20, "both ways are run");
}

/// The bytes and the deepest stacks of build STEP-LEGS's two scripts, pinned exactly (of the engine's 244; the project's
/// budget 230), over the paths of the steps of four legs (cell b and a), the least's neighbours, the wholes and where no
/// step could be applied (the engine's log of every opcode of a script this large is slow: the rest of the file runs
/// without it); and the masses of a step of four legs and its apply.
#[test]
fn sizes_stacks_and_masses_step_legs() {
    let w = W { stacks: true, ..world() };
    steps_of_two_to_four_legs_in(&w, &[4], &[SIDE_B]);
    the_least_and_its_neighbours_in(&w);
    a_whole_of_several_legs_in(&w);
    no_step_could_be_applied_in(&w);
    let most = w.most.borrow();
    for n in ["KpfBiStateLegsBehind", "KpfBiAnswerCloseLegsBehind", "KpfBiAnswerWithdrawBehind", "KpfBiApplyWithdrawLegsBehind", "KpfStmtAnswerRow", "KpfBiAnswerRowHoldingFee"] {
        println!("{n}: {} bytes; deepest stack here {:?} of 244", tb::code_of(n).map(|c| c.len()).unwrap_or(0), most.get(n));
    }
    for (what, size, transient) in w.masses.borrow().iter().filter(|m| m.0.starts_with("4 legs")) {
        println!("{what}: {size} bytes, transient mass {transient}");
    }
    for (name, d) in most.iter() {
        assert!(*d < 230, "{name}: the stack held {d} items (the project's budget is 230 of the engine's 244)");
    }
    // (Build STEP-LEGS's pins: docs/DESIGN-LAYOUT-W3.md, "As built, build STEP-LEGS". The compiler's own analysis of
    // every path, the entry padded until refused, gives 126 for the statement, the depth of a ticket's part, which
    // `layout_legs` runs, and 129 for the close answer, this file's.)
    assert_eq!(tb::code_of("KpfBiStateLegsBehind").unwrap().len(), 4_662, "KpfBiStateLegsBehind's bytes (4,481 before build STEP-LEGS)");
    assert_eq!(tb::code_of("KpfBiAnswerCloseLegsBehind").unwrap().len(), 5_422, "KpfBiAnswerCloseLegsBehind's bytes (3,539 before build STEP-LEGS)");
    assert_eq!(most.get("KpfBiStateLegsBehind"), Some(&124), "the statement's deepest stack on these paths (123 before build STEP-LEGS)");
    assert_eq!(most.get("KpfBiAnswerCloseLegsBehind"), Some(&129), "the close answer's deepest stack (124 before build STEP-LEGS)");
    assert_eq!(most.get("KpfBiApplyWithdrawLegsBehind"), Some(&190), "the apply's deepest stack on a step applied (195 where given back)");
    // (A step of four legs: its statement and its apply, bytes and transient mass, of a standard transaction's 100,000.)
    let masses = w.masses.borrow();
    let of = |what: &str| masses.iter().find(|m| m.0 == what).map(|m| (m.1, m.2));
    println!("the first whole of three legs answered at point 0, its legs shown: {:?} (bytes, transient mass)", of("point 0 answered (a whole)"));
    assert_eq!(of("4 legs, behind 2: a step of leg the largest: the statement"), Some((7_370, 29_480)), "a step of four legs, stated");
    assert_eq!(of("4 legs, behind 2: a step of leg the largest: the apply"), Some((18_051, 72_204)), "a step of four legs, applied");
}
