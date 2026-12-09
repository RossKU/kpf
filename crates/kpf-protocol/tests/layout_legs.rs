//! Build LEGS of docs/DESIGN-LAYOUT-W3.md (several legs behind a reserve, cells a and b, and a ticket's part of several
//! legs): marks and parts of a position of 249 bytes of two to four legs, each of its own market, one side behind its
//! reserve, stated by `KpfBiStateLegsBehind` (kind 2), answered by `KpfBiAnswerWithdrawBehind` and the row answers,
//! applied with the reserve by `KpfBiApplyWithdrawLegsBehind` or given back. Its tests at the engine
//! (`kpf_protocol::verify`), section 9.2's list, each transaction from the tool's builders, or from the model's
//! arithmetic where a test forges what no builder writes.
//!
//! - `marks_and_parts_of_two_to_four_legs`: of 2, 3 and 4 legs of as many markets, A behind (cell a) and B behind (cell
//!   b), a fee leg among them: a mark that settles, a part of the last leg by the side in the position and one by the
//!   side behind, each stated, answered RIGHT at point 0 and at its rows (where disputed), and applied: each row's units,
//!   gross and entries, `F`, the basis and held as the legs' move writes them.
//! - `given_back_where_the_test_fails`: a reserve that cannot pay the same move for its other rows: the mark given back,
//!   the reserve as it was, the stater's time `t0 + 701`; a stood mark given back by anyone after a grid step (`back`).
//! - `two_legs_of_one_market_refused`: the model refuses the mark (net them first); a stood one's apply, shown the one
//!   row twice, refused; `back` gives it back.
//! - `the_apply_holds_what_it_is_shown`: the apply of a part of three legs, a fee leg among them, with its mask a bit
//!   off, two legs' rows swapped, a row not the reserve's, the position given back where the reserve pays, or the
//!   reserve after it with its floors a sompi off: each refused by the apply alone.
//! - `a_tickets_part_of_leg_k_by_an_executor`: a ticket of leg 2 of three closing 5 units at its high level, executed by
//!   a stranger: stated, applied, the fee and its bond to it, leg 2 cut, the gain kept as margin.
//! - `random_books_hold_their_floors`: 4,000 random books of 2 to 4 legs, cells a and b, fee legs, cuts: wherever a mark
//!   is applied the reserve holds what it owes and its floors (`held - owed >= F`), its rows' units and gross whole;
//!   every 400th stated and applied at the engine, the script's outputs the model's.
//! - `sizes_stacks_and_masses_legs`: the bytes and the deepest stacks of the two scripts, pinned, and the masses of the
//!   statements and applies of four legs.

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
use kpf_protocol::exit::{self, Closes, ExitNote};
use kpf_protocol::oracle_build::{OBuilt, OLive, OPlan, OSigned};
use kpf_protocol::reserve::Reserve;
use kpf_protocol::state::{LONG, SHORT};
use kpf_protocol::thin::Cut;
use kpf_protocol::thin_build::{hash_spk, Anchor, LibScript, Payer};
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
const FEE: i64 = 20_000_000;
const TICKET: i64 = exit::TICKET_VALUE_DEFAULT;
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
    b[31] = 0x4d;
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
    /// The deepest stack each script input asked, over every transaction a test ran, where `stacks` (the engine's log of
    /// every opcode is slow for scripts this large: `sizes_stacks_and_masses_legs` alone reads it).
    most: RefCell<HashMap<String, usize>>,
    stacks: bool,
    /// The masses of the transactions measured: (what, size, compute, transient, storage).
    masses: RefCell<Vec<(String, u64, u64, u64, u64)>>,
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
    let markets = (0..4u8).map(|i| CMarket::testnet(cid.as_bytes(), [0xc0 + i; 32])).collect();
    let funds = vec![KeyUtxo { amount: 2_000 * KAS as u64, ..fund_at(xk(&f), 1, 6_000) }];
    let (g, lib) = eb::either_lib_genesis(1, 11 * KAS as u64, None, Payer { funds: &funds, change_to: xk(&f), rate: MIN_FEE_RATE }).expect("genesis");
    let gs = g.sign(&keys).expect("genesis signed");
    let scripts = eb::either_lib_scripts(&gs.tx, 6_000);
    W { a, b, c, f, keys, lib, scripts, oid: Hash::from_bytes([0x4d; 32]), markets, n: RefCell::new(100), most: RefCell::new(HashMap::new()), stacks: false, masses: RefCell::new(vec![]) }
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

fn measure(w: &W, what: &str, sg: &OSigned) {
    let m = &sg.mass;
    w.masses.borrow_mut().push((what.to_string(), m.size, m.compute, m.transient, m.storage));
}

/// A leg of a book: its units, its direction, its entry, its market (0 to 3) and its fee a unit a day (0: none).
type L = (i64, i64, i64, usize, i64);

/// A position of 249 bytes of the legs `legs`, the side `behind` behind its reserve holding `held` (each leg in its own
/// row, `rows[i]`, of that reserve, taken as `KpfResTakeLeg` takes it), the other side in the position with `margin`;
/// both counter margins 2 KAS; both sides' times 6,000. The position carries the mark where its legs are of several
/// markets, and the flag of a fee where a leg has one.
fn book_rows(w: &W, behind: i64, legs: &[L], rows: &[usize], margin: i64, held: i64, others: &[(usize, XLeg)]) -> (OLive<Either>, OLive<Reserve>) {
    let n = legs.len();
    let cm = w.markets[0].committee_id;
    let xl: Vec<XLeg> = legs.iter().map(|(u, d, e, m, _)| XLeg { market: w.markets[*m].id(), committee: cm, scale: SC, price_max: w.markets[*m].p.price_max, size: *u, dir: *d, entry: *e }).collect();
    let fees: Vec<Option<HoldingFee>> = legs.iter().map(|l| (l.4 != 0).then_some(HoldingFee { fee: l.4, from: 6_000 })).collect();
    let any_fee = fees.iter().any(|f| f.is_some());
    let owner = xk(w.side_key(behind));
    let mut r = reserve_opened(terms(), owner, held, 1_000);
    r.sid = [0x5a ^ (w.k() as u8), 0x5b, 0x5c, 0x5d, 0x5e, 0x5f, 0x60, 0x61, 0x62, 0x63, 0x64, 0x65, 0x66, 0x67, 0x68, 0x69, 0x6a, 0x6b, 0x6c, 0x6d, 0x6e, 0x6f, 0x70, 0x71, 0x72, 0x73, 0x74, 0x75, 0x76, 0x77, 0x78, 0x79];
    // (Another position's legs in the reserve's rows, backed by the same reserve: a row the mark's legs do not hold, or
    // more units in one they do.)
    for (row, l) in others {
        r = take_fee(&r, behind, l, None, *row).expect("the reserve takes another position's leg");
    }
    for (i, l) in xl.iter().enumerate() {
        r = take_fee(&r, behind, l, fees[i].as_ref(), rows[i]).expect("the reserve takes the leg");
    }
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
        birth: [7; 16],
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

fn book(w: &W, behind: i64, legs: &[L], margin: i64, held: i64) -> (OLive<Either>, OLive<Reserve>) {
    book_rows(w, behind, legs, &(0..legs.len()).collect::<Vec<_>>(), margin, held, &[])
}

/// The legs of a book of `n` legs of as many markets: A long 10 at 10, short 6 at 12, long 8 at 9, short 4 at 20,
/// the second with a fee A pays where `fee` (A short, the fee below nothing).
fn legs_of(n: usize, fee: bool) -> Vec<L> {
    let all = [(10 * SC, LONG, P10, 0usize, 0i64), (6 * SC, SHORT, px(1_200), 1, if fee { -DAY_FEE } else { 0 }), (8 * SC, LONG, px(900), 2, 0), (4 * SC, SHORT, px(2_000), 3, 0)];
    all[..n].to_vec()
}

/// A mark (or part) of several legs by `side` stated as the builder writes it, the reserve shown where the model asks:
/// the live statement, its statement, trace and what it writes.
#[allow(clippy::too_many_arguments)]
fn stated(w: &W, pos: &OLive<Either>, r: &OLive<Reserve>, side: i64, amount: i64, cut: Option<Cut>, a: &[i64], what: &str) -> (OLive<kpf_protocol::thin::Statement>, kpf_protocol::thin::Statement, kpf_protocol::thin::PosWithdraw, Marked) {
    let held = pos.value as i64;
    let shown = pos.s.mark_shows_legs(side, a, T0, held).map(|_| r);
    let by = w.side_key(side);
    let f = coin(by, w.k());
    let (b, st, tk, m) = eb::mark_legs_behind(&w.lib, pos, &w.script("KpfBiStateLegsBehind"), side, amount, cut, a, T0, shown, w.payer(by, &f)).unwrap_or_else(|e| panic!("{what}: {e}"));
    let sg = ok(w, what, &b);
    measure(w, &format!("{what}: the statement"), &sg);
    (nth(&sg, 0, st.clone(), LANDED), st, tk, m)
}

/// Point 0 of the mark disputed by `by` and answered by C: the verdict found (the model's), taken; the other refused.
fn point_zero(w: &W, live: &OLive<kpf_protocol::thin::Statement>, on: &Either, tk: &kpf_protocol::thin::PosWithdraw, by: &Keypair) -> bool {
    let fd = coin(by, w.k());
    let (bp, q) = tb::bilateral_point(&w.lib, live, &w.script("KpfStmtDisputePoint"), xk(by), 0, w.payer(by, &fd)).expect("a dispute");
    let q = nth(&ok(w, "point 0 disputed", &bp), 0, q, DISPUTED);
    let fc = coin(&w.c, w.k());
    let (ba, right) = eb::answer_withdraw_behind(&w.lib, &q, on, tk, &w.script("KpfBiAnswerWithdrawBehind"), xk(&w.c), w.payer(&w.c, &fc), None).expect("an answer");
    ok(w, "point 0 answered", &ba);
    let fc = coin(&w.c, w.k());
    let (forced, _) = eb::answer_withdraw_behind(&w.lib, &q, on, tk, &w.script("KpfBiAnswerWithdrawBehind"), xk(&w.c), w.payer(&w.c, &fc), Some(!right)).expect("built");
    assert!(!refused(w, &forced).is_empty(), "point 0: the other verdict is refused");
    right
}

/// Row `i` (from 1) disputed by `by` and answered by C: the verdict found, taken; the other refused.
fn row_answered(w: &W, live: &OLive<kpf_protocol::thin::Statement>, on: &Either, tk: &kpf_protocol::thin::PosWithdraw, i: usize, by: &Keypair) -> bool {
    let fd = coin(by, w.k());
    let at = 2 * i as i64 - 1;
    let (bp, q) = tb::bilateral_point(&w.lib, live, &w.script("KpfStmtDisputePoint"), xk(by), at, w.payer(by, &fd)).expect("a dispute");
    let q = nth(&ok(w, "a row disputed", &bp), 0, q, DISPUTED);
    let fc = coin(&w.c, w.k());
    let answer = |force: Option<bool>| -> (OBuilt, bool) {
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

/// The mark applied with its reserve by C, at the first time it could be: the transaction, what the model writes and
/// each leg's row.
fn applied(w: &W, live: &OLive<kpf_protocol::thin::Statement>, on: &Either, tk: &kpf_protocol::thin::PosWithdraw, r: &OLive<Reserve>, what: &str) -> (OSigned, MarkApplied, Vec<usize>) {
    let fa = coin(&w.c, w.k());
    let (b, ma, rows) = eb::apply_mark_legs_behind(&w.lib, live, on, tk, r, &w.script("KpfBiApplyWithdrawLegsBehind"), w.payer(&w.c, &fa)).unwrap_or_else(|e| panic!("{what}: {e}"));
    let sg = ok(w, what, &b);
    measure(w, &format!("{what}: the apply"), &sg);
    find(w, &sg, &ma.reserve.hash(), ma.reserve, 7_200);
    (sg, ma, rows)
}

/// What a reserve behind side `q` is after a mark of the legs of `pos` at the prices `a` of `t0` that cuts nothing,
/// counted here from the legs alone: each leg's row's entries moved by its notional at its price less at its entry,
/// `F` less the legs' floors at their entries (rounded down) and plus the floors at the prices (rounded up), held moved
/// by the side's whole gain (fees among it), the basis by its gain by the prices.
fn expected_after(r: &Reserve, pos: &Either, q: i64, a: &[i64], rows: &[usize], t0: i64) -> Reserve {
    let fb = floor_bps(&r.t);
    let mut s = *r;
    let (mut gp, mut gq, mut down, mut up) = (0i64, 0i64, 0i64, 0i64);
    for (i, l) in pos.x.legs.iter().enumerate() {
        let (we, wp) = (worth(l.size, l.entry, l.scale), worth(l.size, a[i], l.scale));
        let g = if (q == SIDE_A) == (l.dir == LONG) { wp - we } else { we - wp };
        gp += g;
        gq += g;
        if let Some(f) = pos.x.fee_of(i) {
            let owed = f.paid_to(l, t0).0;
            let a_pays = f.a_pays(l);
            gq += if a_pays == (q == SIDE_A) { -owed } else { owed };
        }
        down += (we / 10_000) * fb + ((we % 10_000) * fb) / 10_000;
        up += (wp / 10_000) * fb + ((wp % 10_000) * fb + 9_999) / 10_000;
        s.rows[rows[i]].entered = (s.rows[rows[i]].entered + wp - we).max(0);
    }
    s.held += gq;
    s.basis += gp;
    s.with_floors((r.floors() - down).max(0) + up)
}

/// Marks and parts of 2, 3 and 4 legs of as many markets (docs/DESIGN-LAYOUT-W3.md, 9.2, LEGS), A behind (cell a) and
/// B behind (cell b), the second leg with a fee A pays: a mark by the side in the position that settles its gain; a
/// part of the last leg by the side in the position, half its units; a part of the first by the side behind. Each
/// stated (`KpfBiStateLegsBehind`), applied (`KpfBiApplyWithdrawLegsBehind`): the reserve after each plain mark is the one
/// counted from the legs alone; after a part, the cut leg's row and the ledger lose its units. Of three legs, point 0
/// and every row are answered RIGHT before the apply.
#[test]
fn marks_and_parts_of_two_to_four_legs() {
    marks_and_parts_of_two_to_four_legs_in(&world(), &[2, 3, 4], &[SIDE_A, SIDE_B]);
}

fn marks_and_parts_of_two_to_four_legs_in(w: &W, ns: &[usize], cells: &[i64]) {
    for n in ns.iter().copied() {
        for behind in cells.iter().copied() {
            let p = 3 - behind;
            let legs = legs_of(n, true);
            // (The side in the position gains: where A is in the position its long legs rise and its short ones fall.)
            let a: Vec<i64> = legs.iter().map(|l| if (l.1 == LONG) == (p == SIDE_A) { l.2 * 103 / 100 } else { l.2 * 98 / 100 }).collect();
            // The plain mark, by the side in the position, nothing out.
            let (pos, r) = book(w, behind, &legs, 40 * KAS, 400 * KAS);
            let what = format!("{n} legs, behind {behind}: a mark");
            let (live, st, tk, m) = stated(w, &pos, &r, p, 0, None, &a, &what);
            let on = pos.s.bound(KIND_POSITION_WITHDRAW, p, T0);
            assert!(m.gain > 0, "{what}: the side in the position gains");
            if n == 3 {
                assert!(point_zero(w, &live, &on, &tk, w.side_key(behind)), "{what}: point 0 RIGHT");
                for i in 1..=n {
                    assert!(row_answered(w, &live, &on, &tk, i, w.side_key(behind)), "{what}: row {i} RIGHT");
                }
            }
            let (sg, ma, rows) = applied(w, &live, &on, &tk, &r, &what);
            assert!(ma.whole, "{what}: applied ({:?})", ma.why);
            assert_eq!(ma.reserve, expected_after(&r.s, &on, behind, &a, &rows, T0), "{what}: each row's entries, F, held and the basis as the legs' move writes them");
            for (i, row) in rows.iter().enumerate() {
                assert_eq!((ma.reserve.rows[*row].net, ma.reserve.rows[*row].gross), (r.s.rows[*row].net, r.s.rows[*row].gross), "{what}: leg {}'s row keeps its units", i + 1);
            }
            assert_eq!(ma.moved, -m.gain, "{what}: the reserve pays the side's gain");
            assert!(ma.reserve.held - ma.reserve.owed >= ma.reserve.floors(), "{what}: the reserve holds its floors");
            let after = find(w, &sg, &ma.position.hash(), ma.position.clone(), 7_200);
            assert!(after.s.x.legs.iter().zip(&a).all(|(l, x)| l.entry == *x), "{what}: every leg entered again at its row's price");
            assert_eq!(after.s.margin_of(p), pos.s.margin_of(p) + m.gain, "{what}: the gain kept as margin");
            assert_eq!(after.s.x.fee_of(1).unwrap().from, pos.s.x.fee_of(1).unwrap().paid_to(&pos.s.x.legs[1], T0).1.from, "{what}: the fee leg's clock moved");
            assert_eq!(paid_to(&sg, &st.stater_key), st.bond, "{what}: the stater has its bond");

            // A part of the last leg by the side in the position, half its units.
            let (pos, r) = book(w, behind, &legs, 40 * KAS, 400 * KAS);
            let k = n as i64;
            let u = pos.s.x.legs[n - 1].size / 2;
            let cut = pos.s.x.cut_k(k, u);
            let what = format!("{n} legs, behind {behind}: a part of leg {k}");
            let (live, _st, tk, m) = stated(w, &pos, &r, p, 0, Some(cut), &a, &what);
            let on = pos.s.bound(KIND_POSITION_WITHDRAW, p, T0);
            if n == 3 {
                assert!(point_zero(w, &live, &on, &tk, w.side_key(behind)), "{what}: point 0 RIGHT");
                assert!(row_answered(w, &live, &on, &tk, n, w.side_key(behind)), "{what}: row {k} RIGHT");
            }
            let (sg, ma, rows) = applied(w, &live, &on, &tk, &r, &what);
            assert!(ma.whole, "{what}: applied ({:?})", ma.why);
            let rk = rows[n - 1];
            let us = units_as(behind, &pos.s.x.legs[n - 1]).signum() * u;
            assert_eq!((ma.reserve.rows[rk].net, ma.reserve.rows[rk].gross), (r.s.rows[rk].net - us, r.s.rows[rk].gross - u), "{what}: the cut leg's row loses the piece's units");
            assert!(ma.reserve.held - ma.reserve.owed >= ma.reserve.floors(), "{what}: the reserve holds its floors");
            let after = find(w, &sg, &ma.position.hash(), ma.position.clone(), 7_200);
            assert_eq!(after.s.x.legs[n - 1].size, pos.s.x.legs[n - 1].size - u, "{what}: leg {k} cut");
            assert_eq!(m.cut, u);

            // A part of the first leg by the side behind: the side in the position paid its margin on the cut notional.
            let (pos, r) = book(w, behind, &legs, 40 * KAS, 400 * KAS);
            let u = pos.s.x.legs[0].size * 3 / 10;
            let cut = pos.s.x.cut_k(1, u);
            let what = format!("{n} legs, behind {behind}: a part of leg 1 by the side behind");
            let (live, _st, tk, m) = stated(w, &pos, &r, behind, 0, Some(cut), &a, &what);
            let on = pos.s.bound(KIND_POSITION_WITHDRAW, behind, T0);
            let (sg, ma, _) = applied(w, &live, &on, &tk, &r, &what);
            assert!(ma.whole, "{what}: applied ({:?})", ma.why);
            assert!(m.paid > 0, "{what}: the side in the position paid its margin on the cut notional");
            assert_eq!(paid_to(&sg, &pos.s.x.key_of(p).unwrap()), m.paid, "{what}: paid at its key");
            println!("{what}: the reserve moved {}, the side in the position paid {}", ma.moved, m.paid);
        }
    }
}

/// Given back where the test fails (docs/DESIGN-LAYOUT-W3.md, 3.3): B behind a reserve that backs, beside the three legs
/// of the position, another position's leg of a fourth market of 100 units, and holds little more than its floors. A
/// mark by A that settles A's gain of the move asks the reserve the same move for that row, which it does not hold
/// free: given back, the reserve written again as it was, A's time `t0 + 701`. Another such mark, stood, is given back
/// by anyone one grid step after it could first be applied (`back`): refused before the step.
#[test]
fn given_back_where_the_test_fails() {
    given_back_where_the_test_fails_in(&world());
}

fn given_back_where_the_test_fails_in(w: &W) {
    let legs = legs_of(3, false);
    let cm = w.markets[0].committee_id;
    let other = XLeg { market: w.markets[3].id(), committee: cm, scale: SC, price_max: w.markets[3].p.price_max, size: 100 * SC, dir: SHORT, entry: P10 };
    let a: Vec<i64> = legs.iter().map(|l| if l.1 == LONG { l.2 * 105 / 100 } else { l.2 * 95 / 100 }).collect();
    for give in [false, true] {
        // (The reserve the book writes is not used: the one below holds the legs' floors and a little more, enough for
        // the legs, not for the move of the other row.)
        let (pos, _) = book_rows(w, SIDE_B, &legs, &[0, 1, 2], 40 * KAS, 1_000 * KAS, &[]);
        let mut rs = reserve_opened(terms(), xk(&w.b), 200 * KAS, 1_000);
        rs.sid = pos.s.sid_b;
        rs = take_fee(&rs, SIDE_B, &other, None, 3).expect("the other row");
        for (i, l) in pos.s.x.legs.iter().enumerate() {
            rs = take_fee(&rs, SIDE_B, l, None, i).expect("a leg");
        }
        let need = rs.floors() + 2 * KAS;
        rs.held = need;
        let r = OLive { s: rs, value: rs.held as u64, id: Some(w.oid), op: op(w.k()), daa: 6_000 };
        let what = format!("a mark the reserve cannot pay ({})", if give { "back" } else { "the apply" });
        let (live, st, tk, m) = stated(w, &pos, &r, SIDE_A, 0, None, &a, &what);
        let on = pos.s.bound(KIND_POSITION_WITHDRAW, SIDE_A, T0);
        let (ma, _) = mark_applied_legs(&on, &tk, &st, &r.s).expect("the apply's verdict");
        assert!(!ma.whole, "{what}: the reserve does not pay A's gain of {} ({:?})", m.gain, ma.why);
        if !give {
            let (sg, ma, _) = applied(w, &live, &on, &tk, &r, &what);
            let back = find(w, &sg, &ma.position.hash(), ma.position.clone(), 7_200);
            assert_eq!(back.s.x.a_cooldown, T0 + 701, "{what}: A's time written t0 + 701");
            assert_eq!(back.value, pos.value, "{what}: the position holds what it held");
            find(w, &sg, &r.s.hash(), r.s, 7_200);
            assert_eq!(paid_to(&sg, &st.stater_key), st.bond, "{what}: the stater has its bond back");
        } else {
            let first = mark_first(&st, LANDED as i64);
            let fb = coin(&w.c, w.k());
            let early = eb::give_back_mark_legs_at(&w.lib, &live, &on, &tk, &w.script("KpfBiApplyWithdrawLegsBehind"), xk(&w.c), first + MARK_STANDS_DAA - 1, w.payer(&w.c, &fb)).expect("built");
            assert_eq!(refused(w, &early), vec![1], "{what}: refused before the grid step");
            let fb = coin(&w.f, w.k());
            let b = eb::give_back_mark_legs(&w.lib, &live, &on, &tk, &w.script("KpfBiApplyWithdrawLegsBehind"), xk(&w.c), w.payer(&w.f, &fb)).expect("built");
            let sg = ok(w, &what, &b);
            let back = find(w, &sg, &mark_given_back(&on, SIDE_A, T0).hash(), mark_given_back(&on, SIDE_A, T0), 7_300);
            assert_eq!(back.s.x.a_cooldown, T0 + 701);
            assert_eq!(paid_to(&sg, &xk(&w.c)), MARK_ENDER_PAY, "{what}: the ender paid");
        }
    }
}

/// Two legs of one market (docs/DESIGN-LAYOUT-W3.md, 3.2): the reserve holds them in one row. The model refuses the mark
/// (the tool nets first). Stated all the same as the script takes it, its apply showing the one row for both legs is
/// refused; one grid step after it could first be applied anyone gives it back.
#[test]
fn two_legs_of_one_market_refused() {
    two_legs_of_one_market_refused_in(&world());
}

fn two_legs_of_one_market_refused_in(w: &W) {
    let legs = [(10 * SC, LONG, P10, 0usize, 0i64), (4 * SC, LONG, px(1_100), 0, 0)];
    let (pos, r) = book_rows(w, SIDE_B, &legs, &[0, 0], 40 * KAS, 400 * KAS, &[]);
    let a = [px(1_030), px(1_030)];
    assert!(legs_rows(&r.s, &pos.s.x.legs).is_none(), "one row for two legs");
    let e = pos.s.marked_legs_by(SIDE_A, 0, None, &a, T0, pos.value as i64, None).expect_err("the model refuses it");
    assert!(e.to_string().contains("one market"), "{e}");
    // Stated as KpfBiStateLegsBehind takes it (it reads no row of the reserve).
    let b0 = pos.s.bound(KIND_POSITION_WITHDRAW, SIDE_A, T0);
    let rows = pos.s.x.trace_cut_at(&a, T0, None);
    let tk = kpf_protocol::thin::PosWithdraw::of_cut(SIDE_A, 0, rows, None);
    let m = b0.mark_next_legs(SIDE_A, 0, None, &tk.rows, pos.value as i64, T0).expect("its outputs");
    let outs = b0.mark_outs(&m, &tk.rows[1].h);
    let st = kpf_protocol::thin::Statement { position: b0.hash(), dispute_period: 600, max_delay: 100, kind: KIND_POSITION_WITHDRAW, t0: T0, arg: tk.arg(), outs, bond: b0.bond_of_end_shown(KIND_POSITION_WITHDRAW, SIDE_A, SIDE_B, m.gain.max(0), &xk(&w.a), None), stater_key: xk(&w.a), held: pos.value as i64 };
    let f = coin(&w.a, w.k());
    let sg = ok(w, "two legs of one market, stated", &eb::state_behind(&w.lib, &pos, &w.script("KpfBiStateLegsBehind"), &st, &tk.said(), SIDE_B, m.gain.max(0), w.payer(&w.a, &f)).expect("built"));
    let live = nth(&sg, 0, st.clone(), LANDED);
    // Its apply, shown the one row twice: refused by the apply.
    let next = m.next.clone();
    let ma = MarkApplied { whole: true, why: None, position: next, value: st.outs.list()[0].value, reserve: r.s, row: 0, moved: 0, to_stater: st.bond };
    let fa = coin(&w.c, w.k());
    let b = eb::apply_mark_legs_behind_as(&w.lib, &live, &b0, &tk, &r, &w.script("KpfBiApplyWithdrawLegsBehind"), &ma, &[0, 0], w.payer(&w.c, &fa)).expect("built");
    assert_eq!(refused(w, &b), vec![1], "the apply refuses one row for two legs");
    // Given back by anyone after the grid step.
    let fb = coin(&w.c, w.k());
    let b = eb::give_back_mark_legs(&w.lib, &live, &b0, &tk, &w.script("KpfBiApplyWithdrawLegsBehind"), xk(&w.c), w.payer(&w.c, &fb)).expect("built");
    ok(w, "two legs of one market: given back", &b);
}

/// What the apply is shown and writes (docs/DESIGN-LAYOUT-W3.md, 3.3): a part of leg 3 of three, leg 2 with a fee, B
/// behind, stood; its apply as the builder writes it taken. The same with the fee mask a bit off (the legs then fold to
/// another root), with the rows of legs 1 and 2 swapped (each leg's row is its market's), with a row the reserve keeps
/// for no leg (row 3), written as given back where the reserve pays, and with the reserve after it written with its
/// floors a sompi off: each refused by the apply (input 1) alone.
#[test]
fn the_apply_holds_what_it_is_shown() {
    let w = world();
    let legs = legs_of(3, true);
    let (pos, r) = book(&w, SIDE_B, &legs, 40 * KAS, 400 * KAS);
    let a: Vec<i64> = legs.iter().map(|l| if l.1 == LONG { l.2 * 103 / 100 } else { l.2 * 98 / 100 }).collect();
    let cut = pos.s.x.cut_k(3, pos.s.x.legs[2].size / 2);
    let (live, st, tk, _) = stated(&w, &pos, &r, SIDE_A, 0, Some(cut), &a, "a part of leg 3 of three");
    let on = pos.s.bound(KIND_POSITION_WITHDRAW, SIDE_A, T0);
    let (ma, rows) = mark_applied_legs(&on, &tk, &st, &r.s).expect("its verdict");
    assert!(ma.whole, "the reserve pays ({:?})", ma.why);
    let script = w.script("KpfBiApplyWithdrawLegsBehind");
    let built = |ma: &MarkApplied, rows: &[usize]| {
        let f = coin(&w.c, w.k());
        eb::apply_mark_legs_behind_as(&w.lib, &live, &on, &tk, &r, &script, ma, rows, w.payer(&w.c, &f)).expect("built")
    };
    let honest = built(&ma, &rows);
    ok(&w, "the apply as the builder writes it", &honest);
    assert_eq!(rows_code(&rows), 0b10_01_00, "two bits a leg, from the first");
    let forged = [
        ("the fee mask a bit off", with_arg(&honest, 1, 5, Arg::V(silverscript_abi::ArtifactValue::Int(3)))),
        ("the rows of legs 1 and 2 swapped", built(&ma, &[1, 0, 2])),
        ("a row the reserve keeps for no leg", built(&ma, &[0, 1, 3])),
        ("written as given back where the reserve pays", built(&MarkApplied { whole: false, position: mark_given_back(&on, SIDE_A, T0), value: st.held, reserve: r.s, moved: 0, to_stater: st.bond, ..ma.clone() }, &rows)),
        ("the reserve after with its floors a sompi off", built(&MarkApplied { reserve: ma.reserve.with_floors(ma.reserve.floors() + 1), ..ma.clone() }, &rows)),
    ];
    for (what, b) in forged {
        assert_eq!(refused(&w, &b), vec![1], "{what}: refused by the apply");
    }
}

/// A ticket's part of leg 2 of three (docs/DESIGN-LAYOUT-W3.md, 4.3; build LEGS): A in the position, B behind; A's
/// ticket of leg 2 (A short 6 at 12) whose low level takes 3 of its 6 units, executed by a stranger at a price of leg 2
/// past it: stated through the note, its amount the fee; applied: the stranger paid the fee and its bond, leg 2 with 3
/// units, A's gain at the prices kept as margin less the fee. A part at a price of leg 1 past the level and leg 2 not:
/// refused by the model.
#[test]
fn a_tickets_part_of_leg_k_by_an_executor() {
    a_tickets_part_of_leg_k_by_an_executor_in(&world());
}

fn a_tickets_part_of_leg_k_by_an_executor_in(w: &W) {
    let legs = legs_of(3, false);
    let (pos, r) = book(w, SIDE_B, &legs, 40 * KAS, 400 * KAS);
    let held = pos.value as i64;
    let lo = px(1_150);
    let c = Closes { k: 2, u_lo: 3 * SC, u_hi: 0 };
    let note = ExitNote { hu: exit::hu_249(&pos.s, SIDE_A, &c).unwrap(), key: pos.s.x.a_key, side: SIDE_A, lo, hi: 0, after: 0, expiry: 0, fee: FEE, k: 2, u_lo: 3 * SC, u_hi: 0 };
    note.check(TICKET).expect("a ticket the place takes");
    let n = w.k();
    let anchor: Anchor = OLive { s: (), value: KAS as u64, id: Some(w.oid), op: op(n), daa: 6_000 };
    let f = coin(&w.a, n);
    let sg = ok(w, "a ticket placed", &tb::bilateral_offer_place_as(&w.lib, &anchor, &w.script("KpfOfferPlaceBilateral"), &note.offer(), TICKET as u64, w.payer(&w.a, &f)).expect("a placement"));
    let note = find(w, &sg, &note.hash(), note, 6_000);
    let fired = (lo * 9_975) / 10_000;
    let a = [px(1_010), fired, px(905)];
    let f = coin(&w.f, w.k());
    let (b, st, tk, m) = eb::exit_part_legs_behind(&w.lib, &pos, &note, &w.script("KpfBiStateLegsBehind"), SIDE_A, 3 * SC, &a, T0, xk(&w.f), None, w.payer(&w.f, &f)).expect("the ticket's part");
    let sg = ok(w, "a ticket's part of leg 2 by a stranger", &b);
    measure(w, "a ticket's part of leg 2 of 3: the statement", &sg);
    assert_eq!(tk.amount, FEE, "its amount is the fee");
    let on = pos.s.bound_by(KIND_POSITION_WITHDRAW, SIDE_A, T0, &xk(&w.f));
    assert_eq!(on.hash(), pos.s.hash(), "a stranger writes no time");
    let live = nth(&sg, 0, st.clone(), LANDED);
    let (sa, ma, _) = applied(w, &live, &on, &tk, &r, "a ticket's part of leg 2 applied");
    assert!(ma.whole, "applied ({:?})", ma.why);
    assert_eq!(paid_to(&sa, &xk(&w.f)), FEE + st.bond, "the stranger: the fee and its bond");
    let after = find(w, &sa, &ma.position.hash(), ma.position.clone(), 7_200);
    assert_eq!(after.s.x.legs[1].size, 3 * SC, "leg 2 cut by 3 units");
    assert_eq!(after.s.x.a_margin, pos.s.x.a_margin + m.gain - FEE, "A's gain kept as margin, the fee out");
    // Leg 1 past the level and leg 2 not: no part.
    let f = coin(&w.f, w.k());
    assert!(eb::exit_part_legs_behind(&w.lib, &pos, &note, &w.script("KpfBiStateLegsBehind"), SIDE_A, 3 * SC, &[fired, px(1_200), px(905)], T0, xk(&w.f), None, w.payer(&w.f, &f)).is_err(), "the ticket reads row 2");
    let _ = held;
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

/// 4,000 random books (docs/DESIGN-LAYOUT-W3.md, 9.2): 2 to 4 legs of as many markets, A or B behind, units 1 to 50,
/// entries 5 to 20 KAS, a fee leg or none, a reserve holding its floors and 0 to 200 KAS more and another position's leg
/// in a free row or none; the side in the position or the side behind marks at prices within 20 % of the entries,
/// cutting a leg or not (the stater the side that gains, two times in three). Wherever the mark is applied, the reserve
/// holds what it owes and its floors, and every row's units and gross are what they were less the cut; given back, the
/// reserve as it was. Every `engine_every`th book the model states is stated and applied at the engine: the script
/// writes what the model writes.
#[test]
fn random_books_hold_their_floors() {
    random_books_hold_their_floors_in(&world(), 4_000, 100);
}

fn random_books_hold_their_floors_in(w: &W, books: usize, engine_every: usize) {
    let mut g = Rng(0x9e37_79b9_7f4a_7c15);
    let (mut whole, mut back, mut refused_model, mut at_engine) = (0, 0, 0, 0);
    let mut why: HashMap<String, usize> = HashMap::new();
    for i in 0..books {
        let n = 2 + g.up(3) as usize;
        let behind = 1 + g.up(2);
        let fee_at = g.up(n as u64 + 1) as usize;
        let legs: Vec<L> = (0..n).map(|k| ((1 + g.up(50)) * SC, if g.up(2) == 0 { LONG } else { SHORT }, (500 + g.up(1_500)) * 1_000_000, k, if k == fee_at { if g.up(2) == 0 { DAY_FEE } else { -DAY_FEE } } else { 0 })).collect();
        let cm = w.markets[0].committee_id;
        let other = (n < 4 && g.up(2) == 0).then(|| XLeg { market: w.markets[3].id(), committee: cm, scale: SC, price_max: w.markets[3].p.price_max, size: (1 + g.up(80)) * SC, dir: if g.up(2) == 0 { LONG } else { SHORT }, entry: (500 + g.up(1_500)) * 1_000_000 });
        let others: Vec<(usize, XLeg)> = other.into_iter().map(|l| (3usize, l)).collect();
        let (pos, r0) = book_rows(w, behind, &legs, &(0..n).collect::<Vec<_>>(), (5 + g.up(60)) * KAS, 10_000 * KAS, &others);
        let mut rs = r0.s;
        rs.held = rs.floors() + g.up(200) * KAS;
        let r = OLive { s: rs, value: rs.held as u64, id: r0.id, op: r0.op, daa: 6_000 };
        let a: Vec<i64> = legs.iter().map(|l| l.2 * (80 + g.up(41)) / 100).collect();
        let ga = pos.s.x.trace_without_at(&a, 0, T0).last().unwrap().gain;
        let winner = if ga >= 0 { SIDE_A } else { SIDE_B };
        let side = if g.up(3) == 0 { 1 + g.up(2) } else { winner };
        let cut = (g.up(2) == 0).then(|| {
            let k = 1 + g.up(n as u64) as i64;
            let size = pos.s.x.legs[k as usize - 1].size;
            pos.s.x.cut_k(k, 1 + g.up(size as u64 - 1))
        });
        let held = pos.value as i64;
        let shown = pos.s.mark_shows_legs(side, &a, T0, held).map(|_| &r.s);
        let (st, tk, m) = match pos.s.marked_legs_by(side, 0, cut, &a, T0, held, shown) {
            Ok(x) => x,
            Err(e) => {
                refused_model += 1;
                *why.entry(e.to_string().chars().take(90).collect()).or_insert(0) += 1;
                continue;
            }
        };
        let on = pos.s.bound(KIND_POSITION_WITHDRAW, side, T0);
        let (ma, rows) = mark_applied_legs(&on, &tk, &st, &r.s).expect("the apply's verdict");
        if ma.whole {
            whole += 1;
            let s = ma.reserve;
            assert!(s.held - s.owed >= s.floors(), "book {i}: held {} owed {} F {}", s.held, s.owed, s.floors());
            for (k, row) in rows.iter().enumerate() {
                let u = tk.cut_of().filter(|c| c.k == k as i64 + 1).map(|c| c.u).unwrap_or(0);
                let us = units_as(behind, &pos.s.x.legs[k]).signum() * u;
                assert_eq!((s.rows[*row].net, s.rows[*row].gross), (r.s.rows[*row].net - us, r.s.rows[*row].gross - u), "book {i}: leg {}'s row", k + 1);
            }
            assert_eq!(ma.moved, if behind == SIDE_A { m.gain.checked_neg().unwrap() } else { -m.gain }, "book {i}: the reserve moves by the side in the position's gain");
        } else {
            back += 1;
            assert_eq!(ma.reserve, r.s, "book {i}: given back, the reserve as it was");
        }
        if (whole + back) % engine_every == 1 {
            at_engine += 1;
            let shown_l = shown.map(|_| &r);
            let by = w.side_key(side);
            let f = coin(by, w.k());
            let (b, st2, tk2, _) = eb::mark_legs_behind(&w.lib, &pos, &w.script("KpfBiStateLegsBehind"), side, 0, cut, &a, T0, shown_l, w.payer(by, &f)).expect("built");
            assert_eq!((st2.clone(), tk2.clone()), (st.clone(), tk.clone()));
            let sg = ok(w, &format!("random book {i}: stated"), &b);
            let live = nth(&sg, 0, st, LANDED);
            applied(w, &live, &on, &tk, &r, &format!("random book {i}: {}", if ma.whole { "applied" } else { "given back" }));
        }
    }
    println!("{books} random books: {whole} applied, {back} given back, {refused_model} refused by the model; {at_engine} at the engine");
    let mut why: Vec<(String, usize)> = why.into_iter().collect();
    why.sort_by(|a, b| b.1.cmp(&a.1));
    for (y, c) in why.iter().take(6) {
        println!("  refused {c}: {y}");
    }
    assert!(whole > books / 4 && back > 0, "both ways are run");
}

/// The bytes and the deepest stacks of build LEGS's scripts, pinned exactly (of the engine's 244; the project's budget
/// 230), over the paths of four legs with A behind (a mark and parts, a fee leg among them, the reserve's test run: 190
/// at the most), the marks given back after the reserve's test fails (the deepest, 195) and the ticket's part (the
/// engine's log of every opcode of a script this large is slow: the rest of the file runs without it; the compiler's own
/// analysis of every path, the entry padded until refused, gives the same 195 and 126, 123 before build STEP-LEGS);
/// and the masses of the
/// transactions of four legs and of the ticket's part measured.
#[test]
fn sizes_stacks_and_masses_legs() {
    let w = W { stacks: true, ..world() };
    marks_and_parts_of_two_to_four_legs_in(&w, &[4], &[SIDE_A]);
    given_back_where_the_test_fails_in(&w);
    a_tickets_part_of_leg_k_by_an_executor_in(&w);
    let most = w.most.borrow();
    for n in ["KpfBiStateLegsBehind", "KpfBiApplyWithdrawLegsBehind", "KpfBiAnswerWithdrawBehind", "KpfStmtAnswerRow", "KpfBiAnswerRowHoldingFee"] {
        println!("{n}: {} bytes; deepest stack here {:?} of 244", tb::code_of(n).map(|c| c.len()).unwrap_or(0), most.get(n));
    }
    for (what, size, compute, transient, storage) in w.masses.borrow().iter().filter(|m| m.0.starts_with("4 legs") || m.0.starts_with("a ticket")) {
        println!("{what}: {size} bytes, compute mass {compute}, transient mass {transient}, storage mass {storage}");
    }
    let heaviest = w.masses.borrow().iter().map(|m| (m.1, m.3)).max().unwrap();
    println!("the heaviest transaction here: {} bytes, transient mass {}", heaviest.0, heaviest.1);
    assert!(heaviest.1 < 100_000, "below the standard transaction's 100,000 of transient mass");
    for (name, d) in most.iter() {
        assert!(*d < 230, "{name}: the stack held {d} items (the project's budget is 230 of the engine's 244)");
    }
    // (Build LEGS's pins: docs/DESIGN-LAYOUT-W3.md, "As built, build LEGS". The paper's trial of the apply was 12,786
    // bytes and 195.)
    assert_eq!(tb::code_of("KpfBiApplyWithdrawLegsBehind").unwrap().len(), 14_611, "KpfBiApplyWithdrawLegsBehind's bytes");
    // (Build STEP-LEGS, docs/DESIGN-LAYOUT-W3.md, "As built, build STEP-LEGS": the statement's step of several legs,
    // 4,481 bytes and 123 before it; the ticket's part reaches its deepest.)
    assert_eq!(tb::code_of("KpfBiStateLegsBehind").unwrap().len(), 4_662, "KpfBiStateLegsBehind's bytes (3,366 before build LEGS, 4,481 before build STEP-LEGS)");
    assert_eq!(most.get("KpfBiApplyWithdrawLegsBehind"), Some(&195), "the apply's deepest stack");
    assert_eq!(most.get("KpfBiStateLegsBehind"), Some(&126), "the statement's deepest stack (133 before build LEGS, 123 before build STEP-LEGS)");
    // (The heaviest: the apply of four legs with one reserve, a part by the side behind paying the side in the position:
    // 18,146 bytes, transient mass 72,584 of a standard transaction's 100,000.)
    assert_eq!(heaviest, (18_146, 72_584), "the heaviest transaction's bytes and transient mass");
}
