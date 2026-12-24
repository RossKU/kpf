//! A default in steps, build STEP (docs/DESIGN-LAYOUT-W3.md, 2, 9.1 and 9.2), at the engine (`kpf_protocol::verify`): each
//! transaction from the tool's builders, or from the model's arithmetic where a test forges what no builder writes.
//!
//! A step is a liquidation (kind 3) that names no leg and cuts leg k by u, stated by the other side's key on a side
//! below its line on the whole. u is the least that leaves the side at its floor on what stays (the maintenance and the
//! tolerance of N - w with what it keeps whole) after the fee, u - 1 not; the fee, its amount, is the liquidation rate of
//! the piece, FEE_MIN at the least (0.0196 KAS on the 183 form, 0.0368 behind a reserve) and the whole's fee at the
//! most. On the 183 form the stater is paid the fee and its own margin on the cut units in one entry (or, below a
//! payment, the fee goes into its margin); behind a reserve the fee is the amount, paid with its bond at the apply. The
//! position after has the stater's time at t0 + 701. A whole liquidation is WRONG where a step of the largest leg
//! restores, unless the least fee reaches the whole's fee.
//!
//! - `the_table_of_2_1_at_the_engine`: P183 at 9.42 to 9.05 stepped by the tool, each end answered RIGHT, each applied:
//!   the cut, the fee, what A keeps and what B is paid and keeps, to the sompi against the model and to 0.0001 KAS
//!   against the paper; at 9.045 no step, the whole RIGHT.
//! - `the_least_and_its_neighbours`: u RIGHT, u + 1 WRONG (not the least), u - 1 WRONG (not restoring), the fee a sompi
//!   off WRONG; a step by a stranger and by the side itself refused by `KpfBiState`.
//! - `a_whole_is_wrong_where_a_step_restores`: one leg and three legs (the largest leg shown), RIGHT where no step
//!   restores; a small book where the least fee reaches the whole's fee, RIGHT though a step restores; the 249 form.
//! - `the_close_answers_refuse_a_step`: on both forms; and the withdrawal answers refuse a whole liquidation.
//! - `the_stater_steps_again_from_t0_701`: the position after carries B's time t0 + 701; a second step at t0 + 800 is
//!   taken and at t0 + 700 refused; A's time and A's ticket as they were.
//! - `a_step_then_a_close_telescopes`: against a close alone at the close's price, to the sompi.
//! - `the_least_fee`: a book of 10 KAS whose fee is FEE_MIN; a book where the fee and the stater's margin on the cut are
//!   below a payment, the fee going into the stater's margin.
//! - `cells_a_and_b_either_way_round`: the 249 form: W's reserve takes the piece out, its floors fall, L's loss goes in,
//!   the fee is paid to W's key with its bond; given back where W's reserve is called.
//! - `a_lied_step_is_answered_wrong`: section 2.5's lied steps answered WRONG with the committee's citation; their nets
//!   at the engine, never past a lied whole.
//! - `random_books`: the model on random books: every step is the least, every whole refused exactly where the largest
//!   leg's step restores, every reserve holding its floors after a step behind it.
//! - `sizes_and_stacks_step`: the six scripts' bytes and the deepest stack each asked over this file's paths.

#![allow(dead_code)]

use std::cell::RefCell;
use std::collections::BTreeMap;

use kaspa_consensus_core::tx::{TransactionId, TransactionOutpoint};
use kaspa_consensus_core::Hash;
use kpf_protocol::bilateral::*;
use kpf_protocol::bilateral_build::{self as tb};
use kpf_protocol::cite;
use kpf_protocol::cmarket::CMarket;
use kpf_protocol::committee::{blake2b, sign_price, Attestation, CommitteeParams, EpochTable, Member, SignedPrice, EMPTY_TABLE};
use kpf_protocol::cross::{XLeg, XTerms, SIDE_A, SIDE_B};
use kpf_protocol::either::*;
use kpf_protocol::either_build::{self as eb, Behind};
use kpf_protocol::oracle_build::{OBuilt, OLive, OSigned};
use kpf_protocol::reserve::{units_of, Head, Reserve};
use kpf_protocol::state::{LONG, SHORT};
use kpf_protocol::thin_build::{self as thb, hash_spk, Anchor, Cited, LibScript, Payer};
use kpf_protocol::tx::{p2pk_spk, KeySet, KeyUtxo, MIN_FEE_RATE};
use secp256k1::{Keypair, Secp256k1, SecretKey};

mod stack;

const KAS: i64 = 100_000_000;
const SC: i64 = 100_000_000;
/// 10 KAS a unit.
const P10: i64 = 1_000_000_000;
const T0: i64 = 6_500;
const LANDED: u64 = 6_510;
/// The project's budget of stack items (the engine holds 244).
const BUDGET: usize = 230;

// The six scripts' bytes and deepest stacks as built (docs/DESIGN-LAYOUT-W3.md, "As built, build STEP"; build OUT,
// docs/DESIGN-LEG-OUT.md: KpfBiState 3,858 to 4,049, KpfBiAnswerWithdraw 3,858 to 3,948, KpfBiAnswerWithdrawBehind 4,322
// to 4,512; the corrections of review IR23: KpfBiState 4,049 to 4,052, KpfBiAnswerWithdraw 3,948 to 3,964; the
// corrections of review IR24, the scale said and the cut held: KpfBiState 4,052 to 4,068, KpfBiStateBehind 4,531 to
// 4,546; the corrections of review IR25, a trace not the position's read no further: KpfBiAnswerWithdraw 3,964 to 3,972, KpfBiAnswerClose 4,077
// to 4,088, KpfBiAnswerWithdrawBehind 4,512 to 4,535, KpfBiAnswerCloseBehind 3,819 to 3,823).
const STATE_LEN: usize = 2_202;
const ANSWER_LEN: usize = 2_500;
const CLOSE_LEN: usize = 2_725;
const STATE_B_LEN: usize = 2_362;
const ANSWER_B_LEN: usize = 2_670;
const CLOSE_B_LEN: usize = 2_287;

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
/// KAS to four places, as the paper writes them.
fn k4(v: i64) -> f64 {
    (v as f64 / 1e4).round() / 1e4
}

struct W {
    a: Keypair,
    b: Keypair,
    c: Keypair,
    d: Keypair,
    f: Keypair,
    members: [Keypair; 3],
    keys: KeySet,
    lib: [u8; 32],
    scripts: Vec<LibScript>,
    oid: Hash,
    cid: Hash,
    market: CMarket,
    table: OLive<EpochTable>,
    chain: RefCell<Vec<(Hash, Hash)>>,
    most: RefCell<BTreeMap<String, usize>>,
    n: RefCell<u32>,
}

impl W {
    fn script(&self, name: &str) -> LibScript {
        kpf_protocol::split::any(&self.scripts, name).unwrap_or_else(|| panic!("{name}"))
    }
    fn payer<'a>(&self, who: &Keypair, funds: &'a [KeyUtxo]) -> Payer<'a> {
        Payer { funds, change_to: xk(who), rate: MIN_FEE_RATE }
    }
    fn tpl(&self) -> BilateralTerms {
        BilateralTerms { t: terms(), market: self.market.id(), committee: self.market.committee_id, scale: SC, price_max: self.market.p.price_max, dispute_period: 600, bond_bps: 1_000 }
    }
    fn who_of(&self, key: &[u8; 32]) -> &Keypair {
        [&self.a, &self.b, &self.c, &self.d, &self.f].into_iter().find(|k| xk(k) == *key).expect("a key of the world")
    }
    fn k(&self) -> u32 {
        let mut n = self.n.borrow_mut();
        *n += 7;
        *n
    }
    /// Signed and run: taken by every input, or the test fails. The deepest stack of each script input is kept.
    fn ok(&self, what: &str, b: &OBuilt) -> OSigned {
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
        sg
    }
    /// Whether every input takes `b`, signed.
    fn takes(&self, b: &OBuilt) -> bool {
        let sg = b.sign(&self.keys).expect("signed");
        kpf_protocol::verify::verify(&sg.tx, &sg.entries).is_ok()
    }
    /// The committee's price of the market for `T0`, written as a note and accepted by a chain block: its citation.
    fn cited(&self, price: i64) -> Cited {
        let market = self.market.id();
        let signed: Vec<SignedPrice> = self.members.iter().map(|k| sign_price(k, &self.cid.as_bytes(), &market, T0, price)).collect();
        let att = Attestation::collect(&self.table.s, &self.cid.as_bytes(), &market, T0, &signed).expect("a quorum");
        let funds = vec![fund_at(xk(&self.f), 90 + self.k(), 6_000)];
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

impl Drop for W {
    fn drop(&mut self) {
        println!("the deepest stack each script asked here, of 244: {:?}", self.most.borrow());
    }
}

fn world() -> W {
    let (a, b, c, d, f) = (kp(1), kp(2), kp(3), kp(4), kp(9));
    let members = [kp(101), kp(102), kp(103)];
    let mut keys = KeySet::new();
    for k in [&a, &b, &c, &d, &f] {
        keys.add_keypair(*k);
    }
    let cid = Hash::from_bytes([0x53; 32]);
    let market = CMarket::testnet(cid.as_bytes(), [0xc0; 32]);
    let rp = CommitteeParams::testnet();
    let mut table = EMPTY_TABLE;
    for (i, wt) in [30i64, 22, 15].iter().enumerate() {
        table[i] = Member { key: xk(&members[i]), weight: wt * KAS };
    }
    let table = OLive { s: EpochTable { members: table, total: 67 * KAS, from: 6_000, until: 9_000, quorum_bps: rp.quorum_bps, spread_bps: rp.spread_bps, pay: [0; 32] }, value: KAS as u64, id: Some(cid), op: op(20), daa: 6_000 };
    let funds = vec![KeyUtxo { amount: 2_000 * KAS as u64, ..fund_at(xk(&f), 1, 6_000) }];
    let (g, lib) = eb::either_lib_genesis(1, 13 * KAS as u64, None, Payer { funds: &funds, change_to: xk(&f), rate: MIN_FEE_RATE }).expect("genesis");
    let gs = g.sign(&keys).expect("genesis signed");
    let scripts = eb::either_lib_scripts(&gs.tx, 6_000);
    W { a, b, c, d, f, members, keys, lib, scripts, oid: Hash::from_bytes([0x5e; 32]), cid, market, table, chain: RefCell::new(vec![]), most: RefCell::new(BTreeMap::new()), n: RefCell::new(100) }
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
fn paid_to(sg: &OSigned, key: &[u8; 32]) -> i64 {
    sg.tx.outputs.iter().filter(|o| o.script_public_key == p2pk_spk(key)).map(|o| o.value as i64).sum()
}

// ---------------------------------------------------------------- the 183 form

/// A position of 183 bytes from the model's match: A long (or short where `long` is false) `n` at `e` against B, the
/// margins `am` and `bm`, its legs replaced by `legs` where given (units, direction, entry), each side's time the match's.
fn pos183(w: &W, legs: &[(i64, i64, i64)], am: i64, bm: i64) -> OLive<Bilateral> {
    let t = w.tpl();
    let long = BilateralOrder { tpl: t.hash(), owner: xk(&w.a), direction: 1, left: 10 * SC, price: P10, margin: 10 * KAS, tip: 0, counter_margin: 0, margin_cap: 0, min_fill: 0, expiry: 0, fee: 0, first: 0, seed: [0; 8] };
    let short = BilateralOrder { owner: xk(&w.b), direction: 2, ..long };
    let m = bilateral_match(&t, &long, long.value(), &short, short.value(), 10 * SC, P10).expect("the model's match");
    let mut x = m.position.stamped(match_stamp(6_000, 6_000));
    let l0 = x.legs[0];
    x.legs = legs.iter().map(|&(u, d, e)| XLeg { size: u, dir: d, entry: e, ..l0 }).collect();
    x.count = legs.len() as i64;
    (x.a_margin, x.b_margin) = (am, bm);
    x.check().expect("a position of these legs");
    OLive { s: x.clone(), value: x.pot() as u64, id: Some(w.oid), op: op(w.k()), daa: 6_000 }
}

/// P183: A long 10 at 10 against B, 10 KAS each.
fn p183(w: &W) -> OLive<Bilateral> {
    pos183(w, &[(10 * SC, LONG, P10)], 10 * KAS, 10 * KAS)
}

/// The statement `st` (saying `tk`) on `pos` by its stater, through `KpfBiState`: built, and taken or not.
fn state(w: &W, pos: &OLive<Bilateral>, st: &Statement, tk: &PosWithdraw) -> OBuilt {
    let who = w.who_of(&st.stater_key);
    let f = coin(who, w.k());
    tb::bilateral_state(&w.lib, pos, &w.script("KpfBiState"), st, &tk.said(), w.payer(who, &f)).expect("built")
}

/// Point 0 of `st` (landed in `sg`) disputed by `by` and answered by the script its kind and cut take: the verdict, the
/// answer taken, the other verdict refused.
fn end_answered(w: &W, pos: &OLive<Bilateral>, sg: &OSigned, st: &Statement, tk: &PosWithdraw, by: &Keypair) -> bool {
    let live = nth(sg, 0, *st, LANDED);
    let fd = coin(by, w.k());
    let (bp, q) = tb::bilateral_point(&w.lib, &live, &w.script("KpfStmtDisputePoint"), xk(by), 0, w.payer(by, &fd)).expect("a dispute");
    let q = nth(&w.ok("point 0 disputed", &bp), 0, q, LANDED + 10);
    let on = pos.s.bound_by(st.kind, tk.side, st.t0, &st.stater_key);
    let name = if st.kind == KIND_POSITION_WITHDRAW || is_step(st.kind, tk) { "KpfBiAnswerWithdraw" } else { "KpfBiAnswerClose" };
    let answer = |force: Option<bool>| {
        let fc = coin(&w.c, w.k());
        tb::bilateral_answer_withdraw(&w.lib, &q, &on, tk, &w.script(name), xk(&w.c), w.payer(&w.c, &fc), force).expect("an answer")
    };
    let (ba, right) = answer(None);
    w.ok(if right { "the end answered RIGHT" } else { "the end answered WRONG" }, &ba);
    let (forced, _) = answer(Some(!right));
    assert!(!w.takes(&forced), "the other verdict is refused");
    right
}

/// The statement in `sg` applied by anyone, undisputed.
fn applied183(w: &W, sg: &OSigned, st: &Statement) -> OSigned {
    let live = nth(sg, 0, *st, LANDED);
    let f = coin(&w.f, w.k());
    w.ok("applied", &tb::bilateral_apply(&w.lib, &live, &w.script("KpfStmtApply"), w.payer(&w.f, &f)).expect("an apply"))
}

/// A whole liquidation of `side` at `a` of `t0` as the rule before build STEP wrote it (its fee the liquidation rate of
/// the greater notional, the side's due at the most; no refusal): what the model now refuses where a step restores.
fn whole(x: &Bilateral, side: i64, a: &[i64], t0: i64, held: i64) -> (Statement, PosWithdraw) {
    let named = x.end_named();
    let rows = x.trace_without_at(a, named, t0);
    let last = *rows.last().unwrap();
    let pot = x.pot();
    let mut am = (x.a_margin + last.gain).clamp(0, pot);
    let mut bm = pot - am;
    let mine = if side == SIDE_A { am } else { bm };
    let fee = rate_down(last.wa.max(last.wb), x.t.liq_fee_bps).min(mine);
    if side == SIDE_A {
        am -= fee;
    } else {
        bm -= fee;
    }
    if am < PAY_MIN {
        bm += am;
        am = 0;
    }
    if bm < PAY_MIN {
        am += bm;
        bm = 0;
    }
    let stater = x.key_of(3 - side).unwrap();
    let e = BilateralEnd { pay_a: am, pay_b: bm, fee, to_applier: 0 };
    let outs = x.end_outs(&e, &stater).expect("entries");
    let leave = (named == 1).then(|| (Head::of(&x.legs[0]), units_of(&x.legs[0])));
    let tk = PosWithdraw { side, amount: fee, rows, skip: named, leave };
    let b = x.bound(KIND_POSITION_LIQUIDATE, side, t0);
    (Statement { position: b.hash(), dispute_period: x.dispute_period, max_delay: x.t.late_daa, kind: KIND_POSITION_LIQUIDATE, t0, arg: tk.arg(), outs, bond: x.bond_of(3 - side), stater_key: stater, held }, tk)
}

/// The paper's table (2.1): A's price; then the cut, the fee, what A keeps, what B is paid, what B keeps (KAS).
const TABLE: [(i64, f64, f64, f64, f64, f64); 6] = [
    (942_000_000, 2.0828, 0.0981, 4.1019, 3.3889, 12.5092),
    (940_000_000, 2.4894, 0.1170, 3.8830, 4.1000, 12.0170),
    (930_000_000, 4.5484, 0.2115, 2.7885, 7.9438, 9.2677),
    (920_000_000, 6.6522, 0.3060, 1.6940, 12.2799, 6.0261),
    (910_000_000, 8.8022, 0.4005, 0.5995, 17.1247, 2.2758),
    (905_000_000, 9.8950, 0.4477, 0.0523, 19.7431, 0.2047),
];

/// Section 2.1's table on P183, stepped by B's tool at each price: `KpfBiState` takes it, its end is RIGHT, the apply
/// writes the model's position after and pays B the fee and its margin on the cut with its bond. At 9.045 no step
/// restores: the tool states the whole, RIGHT.
#[test]
fn the_table_of_2_1_at_the_engine() {
    let w = world();
    for (x, cut, fee, a_keeps, b_paid, b_keeps) in TABLE {
        let pos = p183(&w);
        let f = coin(&w.b, w.k());
        let (b, st, tk) = tb::bilateral_step(&w.lib, &pos, &w.script("KpfBiState"), SIDE_A, 1, &[x], T0, w.payer(&w.b, &f)).unwrap_or_else(|e| panic!("a step at {x}: {e}"));
        let sg = w.ok("a step stated", &b);
        let on = pos.s.bound(KIND_POSITION_LIQUIDATE, SIDE_A, T0);
        let after = on.step_after(&tk, T0).expect("the position after");
        let u = tk.cut();
        let b_got = st.outs.list().get(1).map(|o| o.value).unwrap_or(0);
        assert_eq!((k4(u), k4(tk.amount), k4(after.a_margin), k4(b_got), k4(after.b_margin)), (cut, fee, a_keeps, b_paid, b_keeps), "the paper's row at {x}");
        assert_eq!(after.legs[0].size, 10 * SC - u);
        assert_eq!(after.b_cooldown, T0 + 701, "B's time t0 + 701");
        assert_eq!(after.a_cooldown, pos.s.a_cooldown, "A's time as it was");
        assert!(end_answered(&w, &pos, &sg, &st, &tk, &w.a), "the step at {x} is RIGHT");
        let sa = applied183(&w, &sg, &st);
        assert_eq!(paid_to(&sa, &xk(&w.b)), b_got + st.bond, "B is paid the fee and its margin on the cut, and its bond");
        let live = find(&w, &sa, &after.hash(), after.clone(), (T0 + 700) as u64);
        assert_eq!(live.value as i64, pos.value as i64 - b_got, "the position holds what stays");
        println!("at {x}: cut {u} of {}, fee {}, A keeps {} on {}, B paid {b_got}, B keeps {}", 10 * SC, tk.amount, after.a_margin, after.legs[0].size, after.b_margin);
    }
    // At 9.045 no step restores: the tool states the whole, and its end is RIGHT.
    let pos = p183(&w);
    assert!(pos.s.step(SIDE_A, 1, &[904_500_000], T0, pos.value as i64).is_err(), "no step restores at 9.045");
    let (st, tk, e) = pos.s.liq_or_step(SIDE_A, &[904_500_000], T0, pos.value as i64).expect("stated").expect("below its line");
    assert!(e.is_some() && !is_step(st.kind, &tk), "the whole");
    assert_eq!(k4(tk.amount), 0.45, "the whole's fee: A's due, below liq N (2.1, the last row)");
    let sg = w.ok("the whole stated", &state(&w, &pos, &st, &tk));
    assert!(end_answered(&w, &pos, &sg, &st, &tk, &w.a), "the whole at 9.045 is RIGHT");
}

/// At 9.40 and 9.10: the least u RIGHT; u + 1 WRONG (not the least); u - 1 WRONG (not restoring); the least with its fee
/// a sompi off WRONG. Each is taken by `KpfBiState`, which judges no least. A step stated by a stranger, or by the side
/// itself, is refused by `KpfBiState`.
#[test]
fn the_least_and_its_neighbours() {
    let w = world();
    for x in [940_000_000, 910_000_000] {
        let pos = p183(&w);
        let held = pos.value as i64;
        let u = pos.s.least_step(SIDE_A, 1, &pos.s.trace_at(&[x], T0)).expect("a least step");
        for (what, cut, fee_off, want) in [("the least", u, 0, true), ("u + 1", u + 1, 0, false), ("u - 1", u - 1, 0, false), ("the fee a sompi more", u, 1, false), ("the fee a sompi less", u, -1, false)] {
            let (st, tk) = pos.s.step_stated(SIDE_A, 1, cut, &[x], T0, held).expect("taken by KpfBiState");
            let (st, tk) = if fee_off == 0 {
                (st, tk)
            } else {
                let tk = PosWithdraw { amount: tk.amount + fee_off, ..tk };
                let outs = Outs::read(&step_outs_of(&pos.s, SIDE_A, T0, &tk.said(), &st.stater_key, held).expect("outs")).expect("entries");
                (Statement { arg: tk.arg(), outs, ..st }, tk)
            };
            let sg = w.ok(what, &state(&w, &pos, &st, &tk));
            assert_eq!(end_answered(&w, &pos, &sg, &st, &tk, &w.a), want, "{what} at {x}");
            println!("at {x}: {what} ({cut}) answered {}", if want { "RIGHT" } else { "WRONG" });
        }
        // A stranger's step, and the side's own: refused by KpfBiState (the other side's key alone states a liquidation).
        let (st, tk) = pos.s.step_stated(SIDE_A, 1, u, &[x], T0, held).unwrap();
        for k in [&w.c, &w.a] {
            let outs = Outs::read(&step_outs_of(&pos.s, SIDE_A, T0, &tk.said(), &xk(k), held).expect("outs")).expect("entries");
            let st2 = Statement { stater_key: xk(k), outs, position: pos.s.bound_by(KIND_POSITION_LIQUIDATE, SIDE_A, T0, &xk(k)).hash(), ..st };
            assert!(!w.takes(&state(&w, &pos, &st2, &tk)), "a step by another key than B's is refused");
        }
    }
}

/// A whole liquidation where a step of the largest leg restores is WRONG (one leg at 9.40; three legs, the largest
/// shown, at 9.90); where none does, RIGHT (9.045; the three legs at 9.60). On a book of 3.5 KAS the least fee reaches the
/// whole's fee: the whole RIGHT though a step restores.
#[test]
fn a_whole_is_wrong_where_a_step_restores() {
    let w = world();
    let pos = p183(&w);
    let held = pos.value as i64;
    assert!(pos.s.liq(SIDE_A, &[940_000_000], T0, held).is_err(), "the model refuses the whole at 9.40");
    for (x, want) in [(940_000_000, false), (904_500_000, true)] {
        let (st, tk) = whole(&pos.s, SIDE_A, &[x], T0, held);
        let sg = w.ok("a whole stated", &state(&w, &pos, &st, &tk));
        assert_eq!(end_answered(&w, &pos, &sg, &st, &tk, &w.a), want, "the whole at {x}");
    }
    // Three legs of one market, A long 3, short 1, long 6 at 10; A 5 KAS, B 30. The largest is leg 3.
    let legs = [(3 * SC, LONG, P10), (SC, SHORT, P10), (6 * SC, LONG, P10)];
    let pos = pos183(&w, &legs, 5 * KAS, 30 * KAS);
    let held = pos.value as i64;
    let at = |p: i64| [p, p, p];
    let rows = pos.s.trace_at(&at(990_000_000), T0);
    assert_eq!(Bilateral::largest_leg_at(&rows).1, 3, "leg 3 the largest");
    assert!(pos.s.below_line(SIDE_A, rows.last().unwrap()), "A below its line at 9.90");
    assert!(pos.s.whole_refused(SIDE_A, &rows), "a step of leg 3 restores");
    let (st, tk) = whole(&pos.s, SIDE_A, &at(990_000_000), T0, held);
    let sg = w.ok("a whole of three legs stated", &state(&w, &pos, &st, &tk));
    assert!(!end_answered(&w, &pos, &sg, &st, &tk, &w.a), "the whole of three legs is WRONG where leg 3's step restores");
    let deep = 960_000_000;
    let rows = pos.s.trace_at(&at(deep), T0);
    assert!(!pos.s.whole_refused(SIDE_A, &rows), "no step of leg 3 restores at 9.60");
    let (st, tk, _) = pos.s.liq(SIDE_A, &at(deep), T0, held).expect("the whole at 9.60");
    let sg = w.ok("the whole of three legs at 9.60", &state(&w, &pos, &st, &tk));
    assert!(end_answered(&w, &pos, &sg, &st, &tk, &w.a), "RIGHT where no step of the largest leg restores");
    // The step the tool takes on three legs: the leg that needs the least cut, its end RIGHT.
    let (st, tk, e) = pos.s.liq_or_step(SIDE_A, &at(990_000_000), T0, held).unwrap().unwrap();
    assert!(e.is_none() && is_step(st.kind, &tk), "a step of one of three legs");
    let sg = w.ok("a step of one of three legs", &state(&w, &pos, &st, &tk));
    assert!(end_answered(&w, &pos, &sg, &st, &tk, &w.a), "RIGHT");
    println!("three legs at 9.90: the tool steps leg {} by {}", tk.cut_k(), tk.cut());
    // A book of 3.5 KAS (A long 0.35 at 10, 0.35 KAS each): the whole's fee at 9.40 is below FEE_MIN; the whole RIGHT.
    let pos = pos183(&w, &[(35 * SC / 100, LONG, P10)], 35 * KAS / 100, 35 * KAS / 100);
    let held = pos.value as i64;
    let rows = pos.s.trace_at(&[940_000_000], T0);
    assert!(pos.s.least_step(SIDE_A, 1, &rows).is_some(), "a step restores");
    assert!(rate_down(rows[0].wa, 50) <= STEP_FEE_MIN && !pos.s.whole_refused(SIDE_A, &rows), "the least fee reaches the whole's");
    let (st, tk, _) = pos.s.liq(SIDE_A, &[940_000_000], T0, held).expect("the whole allowed");
    let sg = w.ok("the whole of a small book", &state(&w, &pos, &st, &tk));
    assert!(end_answered(&w, &pos, &sg, &st, &tk, &w.a), "the whole RIGHT on a book of 3.5 KAS");
    // The 249 form: A in the position, B behind; the whole WRONG where a step restores, RIGHT where none does.
    let r0 = open(&w, &w.b, 100 * KAS);
    let (pos, _) = facing(&w, &r0, &w.b, &w.a, 1, 10 * KAS, 10 * SC, P10);
    for (x, want) in [(940_000_000, false), (904_000_000, true)] {
        let (st, tk, e) = whole_behind(&pos.s, SIDE_A, x, T0, pos.value as i64);
        let f = coin(&w.b, w.k());
        let b = eb::state_behind(&w.lib, &pos, &w.script("KpfBiStateBehind"), &st, &tk.said(), e.note.side, e.note.asked, w.payer(&w.b, &f)).expect("built");
        let sg = w.ok("a whole behind stated", &b);
        assert_eq!(end_behind_answered(&w, &pos.s, &sg, &st, &tk), want, "the whole behind at {x}");
    }
}

/// A step is answered by the withdrawal answers alone: `KpfBiAnswerClose` and `KpfBiAnswerCloseBehind` refuse to answer it
/// either way; `KpfBiAnswerWithdraw` and `KpfBiAnswerWithdrawBehind` refuse to answer a whole liquidation either way.
#[test]
fn the_close_answers_refuse_a_step() {
    let w = world();
    // 183.
    let pos = p183(&w);
    let held = pos.value as i64;
    let on = pos.s.bound(KIND_POSITION_LIQUIDATE, SIDE_A, T0);
    let (st, tk) = pos.s.step(SIDE_A, 1, &[940_000_000], T0, held).unwrap();
    let sg = w.ok("a step", &state(&w, &pos, &st, &tk));
    let q = disputed(&w, &sg, st, &w.a);
    for v in [true, false] {
        let fc = coin(&w.c, w.k());
        let b = tb::bilateral_answer_by(&w.lib, &q, &on, &tk, &w.script("KpfBiAnswerClose"), true, xk(&w.c), w.payer(&w.c, &fc), v).unwrap();
        assert!(!w.takes(&b), "KpfBiAnswerClose answers no step ({v})");
    }
    let (st2, tk2) = whole(&pos.s, SIDE_A, &[904_500_000], T0, held);
    let sg2 = w.ok("a whole", &state(&w, &pos, &st2, &tk2));
    let q2 = disputed(&w, &sg2, st2, &w.a);
    for v in [true, false] {
        let fc = coin(&w.c, w.k());
        let b = tb::bilateral_answer_by(&w.lib, &q2, &on, &tk2, &w.script("KpfBiAnswerWithdraw"), false, xk(&w.c), w.payer(&w.c, &fc), v).unwrap();
        assert!(!w.takes(&b), "KpfBiAnswerWithdraw answers no whole liquidation ({v})");
    }
    // A close that says a cut (16..24 nothing, 108..116 something): not stated since review A24A-3 (row k's answer would
    // read the cut of its leg). Were one stated, KpfBiAnswerClose answers it WRONG.
    let (cst, ctk, _) = pos.s.leave(SIDE_A, &[1_050_000_000], T0, held).expect("a close");
    let cut = PosWithdraw::of_cut(SIDE_A, 0, pos.s.trace_cut_at(&[1_050_000_000], T0, 1, SC), 1, SC, SC);
    let cst2 = Statement { arg: cut.arg(), ..cst };
    assert!(!pos.s.bound(KIND_POSITION_CLOSE, SIDE_A, T0).end_right(KIND_POSITION_CLOSE, &cut, &cst2.stater_key, &cst2.outs, held), "the model: wrong");
    assert!(!w.takes(&state(&w, &pos, &cst2, &cut)), "a close that says a cut is not stated");
    let q4 = OLive { s: Pointed { st: cst2, disputer: xk(&w.b), point: 0 }, value: (cst2.held + 2 * cst2.bond) as u64, id: pos.id, op: op(w.k()), daa: T0 as u64 + 20 };
    let on4 = pos.s.bound(KIND_POSITION_CLOSE, SIDE_A, T0);
    for v in [false, true] {
        let fc = coin(&w.c, w.k());
        let b = tb::bilateral_answer_by(&w.lib, &q4, &on4, &cut, &w.script("KpfBiAnswerClose"), true, xk(&w.c), w.payer(&w.c, &fc), v).unwrap();
        assert_eq!(w.takes(&b), !v, "a close that says a cut is answered WRONG ({v})");
    }
    let _ = ctk;
    // 249.
    let r0 = open(&w, &w.b, 100 * KAS);
    let (pos, r) = facing(&w, &r0, &w.b, &w.a, 1, 10 * KAS, 10 * SC, P10);
    let s = step249(&w, &pos, &r, SIDE_A, 940_000_000, T0);
    let q = disputed(&w, &s.sg, s.st.s, &w.a);
    for v in [true, false] {
        let f = coin(&w.d, w.k());
        let (b, _) = eb::answer_close_behind(&w.lib, &q, &s.on, &s.tk, &w.script("KpfBiAnswerCloseBehind"), xk(&w.d), w.payer(&w.d, &f), Some(v)).unwrap();
        assert!(!w.takes(&b), "KpfBiAnswerCloseBehind answers no step ({v})");
    }
    let (st3, tk3, e3) = whole_behind(&pos.s, SIDE_A, 904_000_000, T0, pos.value as i64);
    let f = coin(&w.b, w.k());
    let sg3 = w.ok("a whole behind", &eb::state_behind(&w.lib, &pos, &w.script("KpfBiStateBehind"), &st3, &tk3.said(), e3.note.side, e3.note.asked, w.payer(&w.b, &f)).unwrap());
    let q3 = disputed(&w, &sg3, st3, &w.a);
    let on3 = pos.s.bound(KIND_POSITION_LIQUIDATE, SIDE_A, T0);
    for v in [true, false] {
        let f = coin(&w.d, w.k());
        assert!(eb::answer_withdraw_behind(&w.lib, &q3, &on3, &tk3, &w.script("KpfBiAnswerWithdrawBehind"), xk(&w.d), w.payer(&w.d, &f), Some(v)).is_err(), "the builder gives no whole to the withdrawal answer");
        let f = coin(&w.d, w.k());
        let b = eb::answer_withdraw_behind_by(&w.lib, &q3, &on3, &tk3, &w.script("KpfBiAnswerWithdrawBehind"), xk(&w.d), w.payer(&w.d, &f), v).unwrap();
        assert!(!w.takes(&b), "KpfBiAnswerWithdrawBehind answers no whole liquidation ({v})");
    }
}

/// B steps A at 9.40, applied: the position after carries B's time t0 + 701 and A's as it was, so A's ticket fits it
/// still. At 9.30 B steps again at t0 + 800 (taken, RIGHT); at t0 + 700 `KpfBiState` refuses it.
#[test]
fn the_stater_steps_again_from_t0_701() {
    let w = world();
    let pos = p183(&w);
    let hu = kpf_protocol::exit::ticket_h_183(&pos.s, SIDE_A, 1, 0, 0).expect("A's ticket");
    let (st, tk) = pos.s.step(SIDE_A, 1, &[940_000_000], T0, pos.value as i64).unwrap();
    let sg = w.ok("a step", &state(&w, &pos, &st, &tk));
    let sa = applied183(&w, &sg, &st);
    let after = pos.s.bound(KIND_POSITION_LIQUIDATE, SIDE_A, T0).step_after(&tk, T0).unwrap();
    assert_eq!((after.b_cooldown, after.a_cooldown), (T0 + 701, pos.s.a_cooldown));
    assert_eq!(kpf_protocol::exit::ticket_h_183(&after, SIDE_A, 1, 0, 0).ok(), Some(hu), "A's ticket binds the position after as before: the step ends none of A's tickets");
    let live = find(&w, &sa, &after.hash(), after.clone(), (T0 + 710) as u64);
    let held = live.value as i64;
    assert!(after.step(SIDE_A, 1, &[930_000_000], T0 + 700, held).is_err(), "the model: before B's time");
    // At t0 + 700 KpfBiState refuses it (its stater's time has not come).
    let u7 = after.least_step(SIDE_A, 1, &after.trace_at(&[930_000_000], T0 + 700)).expect("a least step");
    let rows7 = after.trace_cut_at(&[930_000_000], T0 + 700, 1, u7);
    let fee7 = step_fee(worth(u7, 930_000_000, SC), rows7[0].wa, 50, STEP_FEE_MIN);
    let tk7 = PosWithdraw::of_cut(SIDE_A, fee7, rows7, 1, SC, u7);
    let outs7 = Outs::read(&step_outs_of(&after, SIDE_A, T0 + 700, &tk7.said(), &xk(&w.b), held).expect("outs")).expect("entries");
    let st7 = Statement { position: after.bound(KIND_POSITION_LIQUIDATE, SIDE_A, T0 + 700).hash(), dispute_period: 600, max_delay: 100, kind: KIND_POSITION_LIQUIDATE, t0: T0 + 700, arg: tk7.arg(), outs: outs7, bond: after.bond_of(SIDE_B), stater_key: xk(&w.b), held };
    let f = coin(&w.b, w.k());
    let b7 = tb::bilateral_state(&w.lib, &live, &w.script("KpfBiState"), &st7, &tk7.said(), w.payer(&w.b, &f)).unwrap();
    assert!(!w.takes(&b7), "a second step at t0 + 700 is refused");
    let f = coin(&w.b, w.k());
    let (b8, st8, tk8) = tb::bilateral_step(&w.lib, &live, &w.script("KpfBiState"), SIDE_A, 1, &[930_000_000], T0 + 800, w.payer(&w.b, &f)).expect("a second step");
    let sg8 = w.ok("a second step at t0 + 800", &b8);
    let live8 = nth(&sg8, 0, st8, (T0 + 810) as u64);
    let fd = coin(&w.a, w.k());
    let (bp, q) = tb::bilateral_point(&w.lib, &live8, &w.script("KpfStmtDisputePoint"), xk(&w.a), 0, w.payer(&w.a, &fd)).unwrap();
    let q = nth(&w.ok("disputed", &bp), 0, q, (T0 + 820) as u64);
    let on = after.bound(KIND_POSITION_LIQUIDATE, SIDE_A, T0 + 800);
    let fc = coin(&w.c, w.k());
    let (ba, right) = tb::bilateral_answer_withdraw(&w.lib, &q, &on, &tk8, &w.script("KpfBiAnswerWithdraw"), xk(&w.c), w.payer(&w.c, &fc), None).unwrap();
    w.ok("answered", &ba);
    assert!(right, "the second step is RIGHT");
    println!("a second step at t0 + 800 cuts {} more", tk8.cut());
}

/// B steps A at 9.40, applied; A closes what stays at 9.60. Against A's close alone at 9.60, each side's payments
/// differ by the step's fee and the cut units' move from 9.40 to 9.60, to the sompi; nothing is left over.
#[test]
fn a_step_then_a_close_telescopes() {
    let w = world();
    let pos = p183(&w);
    let held = pos.value as i64;
    let (st, tk) = pos.s.step(SIDE_A, 1, &[940_000_000], T0, held).unwrap();
    let sg = w.ok("a step", &state(&w, &pos, &st, &tk));
    let sa = applied183(&w, &sg, &st);
    let paid_b = st.outs.list()[1].value;
    let after = pos.s.bound(KIND_POSITION_LIQUIDATE, SIDE_A, T0).step_after(&tk, T0).unwrap();
    let live = find(&w, &sa, &after.hash(), after.clone(), (T0 + 710) as u64);
    let t1 = T0 + 1_000;
    let f = coin(&w.a, w.k());
    let (bc, sc, _, e1) = tb::bilateral_close(&w.lib, &live, &w.script("KpfBiState"), SIDE_A, &[960_000_000], t1, w.payer(&w.a, &f)).expect("A's close of what stays");
    let sgc = w.ok("the close", &bc);
    w.ok("the close applied", &tb::bilateral_apply(&w.lib, &nth(&sgc, 0, sc, (t1 + 10) as u64), &w.script("KpfStmtApply"), w.payer(&w.f, &coin(&w.f, w.k()))).unwrap());
    let (_, _, e0) = pos.s.leave(SIDE_A, &[960_000_000], t1, held).expect("a close alone");
    let u = tk.cut();
    let l = pos.s.legs[0];
    let cut_move = (worth(l.size, 960_000_000, l.scale) - worth(l.size - u, 960_000_000, l.scale)) - (worth(l.size, 940_000_000, l.scale) - worth(l.size - u, 940_000_000, l.scale));
    assert_eq!(e0.pay_a - e1.pay_a, tk.amount + cut_move, "A: the fee and the cut units' move from 9.40 to 9.60");
    assert_eq!(paid_b + e1.pay_b - e0.pay_b, tk.amount + cut_move, "B: the same, the other way");
    assert_eq!(paid_b + e1.pay_a + e1.pay_b + e1.to_applier, held, "nothing left over");
    println!("a step then a close at 9.60: A {} against {}, B {} + {} against {}", e1.pay_a, e0.pay_a, paid_b, e1.pay_b, e0.pay_b);
}

/// The least fee: on a book of 10 KAS (A long 1 at 10, 1 KAS each) the fee at 9.40 is FEE_MIN, and the cut counts it.
/// On a book where the stater's margin on the cut and the fee are below a payment, no entry is written: the fee goes
/// into B's margin and the position holds what it held. Each RIGHT and applied.
#[test]
fn the_least_fee() {
    let w = world();
    let pos = pos183(&w, &[(SC, LONG, P10)], KAS, KAS);
    let (st, tk) = pos.s.step(SIDE_A, 1, &[940_000_000], T0, pos.value as i64).expect("a step of a small book");
    assert_eq!(tk.amount, STEP_FEE_MIN, "the fee is the floor");
    assert!(rate_down(tk.cut_worth(), 50) < STEP_FEE_MIN);
    assert_eq!(k4(tk.cut()), 0.2642, "the paper's cut on 10 KAS (2.1's small books)");
    let sg = w.ok("a step of 10 KAS", &state(&w, &pos, &st, &tk));
    assert!(end_answered(&w, &pos, &sg, &st, &tk, &w.a));
    applied183(&w, &sg, &st);
    // A long 2 at 10, A 1 KAS, B nothing; at 9.94 A is below its line, B's margin 0.12 KAS: its share on the cut and
    // the fee are below 0.1 KAS.
    let pos = pos183(&w, &[(2 * SC, LONG, P10)], KAS, 0);
    let held = pos.value as i64;
    let (st, tk) = pos.s.step(SIDE_A, 1, &[994_000_000], T0, held).expect("a step");
    assert_eq!(st.outs.list().len(), 1, "no entry to the stater");
    assert_eq!(st.outs.list()[0].value, held, "the position holds what it held");
    let after = pos.s.bound(KIND_POSITION_LIQUIDATE, SIDE_A, T0).step_after(&tk, T0).unwrap();
    assert_eq!(after.b_margin, 12_000_000 + tk.amount, "the fee in B's margin, its margin on the cut kept");
    let sg = w.ok("a step paying no entry", &state(&w, &pos, &st, &tk));
    assert!(end_answered(&w, &pos, &sg, &st, &tk, &w.a));
    let sa = applied183(&w, &sg, &st);
    find(&w, &sa, &after.hash(), after.clone(), (T0 + 700) as u64);
    println!("fee {} into B's margin, B {} after", tk.amount, after.b_margin);
}

/// Section 2.5's lied steps: the truth 9.50 (A not liquidatable). B's step at a lie is answered WRONG at row 1's price
/// with the committee's citation. Undisputed and applied, it nets B the lie on the cut units and the fee: at the
/// truth A has lost exactly that, the paper's numbers, never past the lied whole's 5.002 KAS.
#[test]
fn a_lied_step_is_answered_wrong() {
    let w = world();
    let truth = 950_000_000;
    let cited = w.cited(truth);
    for (lie, gain) in [(942_000_000, 0.265), (930_000_000, 1.121), (910_000_000, 3.921)] {
        let pos = p183(&w);
        let held = pos.value as i64;
        let (st, tk) = pos.s.step(SIDE_A, 1, &[lie], T0, held).expect("a lied step, right at its price");
        let sg = w.ok("a lied step", &state(&w, &pos, &st, &tk));
        let live = nth(&sg, 0, st, LANDED);
        let fd = coin(&w.a, w.k());
        let (bp, q) = tb::bilateral_point(&w.lib, &live, &w.script("KpfStmtDisputePoint"), xk(&w.a), 2, w.payer(&w.a, &fd)).unwrap();
        let q = nth(&w.ok("row 1's price disputed", &bp), 0, q, LANDED + 10);
        let on = pos.s.bound(KIND_POSITION_LIQUIDATE, SIDE_A, T0);
        let fc = coin(&w.c, w.k());
        let (ba, right) = tb::bilateral_answer_price(&w.lib, &q, &on, &tk, &w.script("KpfBiAnswerPrice"), (&w.script("KpfPriceCite"), &cited), xk(&w.c), w.payer(&w.c, &fc), None).unwrap();
        w.ok("the price answered", &ba);
        assert!(!right, "the lie at {lie} is WRONG at the committee's 9.50");
        // Undisputed: applied at the engine. A's value at the truth before and after.
        let sa = applied183(&w, &sg, &st);
        let after = on.step_after(&tk, T0).unwrap();
        find(&w, &sa, &after.hash(), after.clone(), (T0 + 700) as u64);
        let before = pos.s.a_margin + worth(10 * SC, truth, SC) - worth(10 * SC, P10, SC);
        let l = after.legs[0];
        let now = after.a_margin + worth(l.size, truth, SC) - worth(l.size, l.entry, SC);
        let lost = before - now;
        assert!((lost - (worth(tk.cut(), truth, SC) - worth(tk.cut(), lie, SC) + tk.amount)).abs() <= 2, "the lie on the cut units and the fee, to the rounding of the leg's arithmetic");
        assert_eq!((lost as f64 / 1e5).round() / 1e3, gain, "the paper's gain at {lie}, to its three places");
        let be = lost as f64 / (lost + st.bond) as f64;
        println!("a lie at {lie}: B gains {lost} against a bond of {}, break-even {be:.3}", st.bond);
        assert!(lost < 500_200_000, "never past the lied whole");
    }
}

// ---------------------------------------------------------------- the 249 form

thread_local! {
    static TERMS: RefCell<std::collections::HashMap<[u8; 32], Vec<u8>>> = RefCell::new(Default::default());
}
fn known(b: Vec<u8>) -> [u8; 32] {
    let h = blake2b(&b);
    TERMS.with(|m| m.borrow_mut().insert(h, b));
    h
}
fn shown(h: &[u8; 32]) -> Vec<u8> {
    TERMS.with(|m| m.borrow().get(h).cloned()).unwrap_or_else(|| h.to_vec())
}

#[derive(Clone)]
struct Opened {
    r: OLive<Reserve>,
    seed: [u8; 32],
}

fn open(w: &W, owner: &Keypair, held: i64) -> Opened {
    let n = w.k();
    let anchor: Anchor = OLive { s: (), value: KAS as u64, id: Some(w.oid), op: op(n), daa: 6_000 };
    let f = coin(owner, n);
    let (b, r) = eb::reserve_open_bilateral(&w.lib, &anchor, &w.script("KpfResOpenBilateral"), terms(), w.tpl().committee, xk(owner), held, 1_000, w.payer(owner, &f)).expect("an opening");
    let sg = w.ok("a reserve opened", &b);
    Opened { r: find(w, &sg, &r.hash(), r, 6_000), seed: thb::reserve_seed(&anchor) }
}

fn order(tpl: [u8; 32], owner: &Keypair, r: Option<&Opened>, way: i64, units: i64, limit: i64, margin: i64) -> EitherOrder {
    EitherOrder {
        tpl,
        owner: xk(owner),
        sid: r.map(|o| o.r.s.sid).unwrap_or(NONE),
        direction: way + TAKES_BEHIND,
        left: units,
        price: limit,
        margin: if r.is_some() { margin.max(BEHIND_LEAST) } else { margin },
        tip: 0,
        counter_margin: 0,
        margin_cap: 0,
        min_fill: 0,
        expiry: 0,
        fee: 0,
        first: 0,
        seed: [0; 8],
    }
}

fn place(w: &W, o: &EitherOrder) -> OLive<EitherOrder> {
    let n = w.k();
    let anchor: Anchor = OLive { s: (), value: KAS as u64, id: Some(w.oid), op: op(n), daa: 6_000 };
    let who = w.who_of(&o.owner);
    let f = coin(who, n);
    let b = eb::place_behind(&w.lib, &anchor, &w.script("KpfOrderPlace"), o, &shown(&o.tpl), w.payer(who, &f)).expect("a placement");
    let sg = w.ok("an order placed", &b);
    find(w, &sg, &o.hash(), *o, 6_000)
}

/// `who` in the position on side `way` (1 long) with `margin`, against `owner` behind R (its row 0), of `n` units at
/// `x`: the position, and R after its take.
#[allow(clippy::too_many_arguments)]
fn facing(w: &W, r: &Opened, owner: &Keypair, who: &Keypair, way: i64, margin: i64, n: i64, x: i64) -> (OLive<Either>, Opened) {
    let tpl = known(w.tpl().bytes());
    let mine = place(w, &order(tpl, who, None, way, n, x, margin));
    let theirs = place(w, &order(tpl, owner, Some(r), 3 - way, n, x, 0));
    let (long, short) = if way == 1 { (&mine, &theirs) } else { (&theirs, &mine) };
    let t1 = w.scripts.iter().find(|s| s.s == "KpfResTakeLeg").cloned().expect("a take");
    let behind = Behind { reserve: &r.r, seed: r.seed, row: 0, take: &t1 };
    let (ba, bb) = if way == 1 { (None, Some(&behind)) } else { (Some(&behind), None) };
    let f = coin(&w.f, w.k());
    let (bt, mb) = eb::match_behind(&w.lib, &w.tpl(), long, short, ba, bb, &w.script("KpfOrderMatchBehind"), n, x, w.payer(&w.f, &f)).expect("a match");
    let sg = w.ok("a match", &bt);
    let pos = find(w, &sg, &mb.m.position.hash(), mb.m.position.clone(), 6_000);
    let after = mb.a.or(mb.b).expect("R took the leg");
    (pos, Opened { r: find(w, &sg, &after.hash(), after, 6_000), seed: r.seed })
}

/// A step on the 249 form, stated: the statement landed, its trace, what it writes, the position as it binds it.
struct Stepped {
    sg: OSigned,
    st: OLive<Statement>,
    tk: PosWithdraw,
    m: Marked,
    on: Either,
}

/// The side behind's step of `side` at `x` of `t0` by the tool (`step_behind`).
fn step249(w: &W, pos: &OLive<Either>, _r: &Opened, side: i64, x: i64, t0: i64) -> Stepped {
    let stater = w.who_of(&pos.s.x.key_of(3 - side).unwrap());
    let f = coin(stater, w.k());
    let (b, st, tk, m) = eb::step_behind(&w.lib, pos, &w.script("KpfBiStateBehind"), side, x, t0, None, w.payer(stater, &f)).unwrap_or_else(|e| panic!("a step behind at {x}: {e}"));
    let sg = w.ok("a step behind stated", &b);
    let on = pos.s.bound(KIND_POSITION_LIQUIDATE, side, t0);
    Stepped { st: nth(&sg, 0, st, t0 as u64 + 10), sg, tk, m, on }
}

/// A whole liquidation on the 249 form as the rule before build STEP wrote it (no refusal).
fn whole_behind(e: &Either, side: i64, x: i64, t0: i64, held: i64) -> (Statement, PosWithdraw, EitherEnd) {
    let rows = e.x.trace_without_at(&[x], 1, t0);
    let row = rows[0];
    let (p, q) = e.mark_sides().unwrap();
    assert_eq!(p, side);
    let gp = if p == SIDE_A { row.gain } else { -row.gain };
    let mp = e.margin_of(p);
    let avail = (mp + gp.min(0)).max(0);
    let fee = rate_down(row.wa.max(row.wb), e.x.t.liq_fee_bps).min(avail);
    let mut c = (-gp).max(0).min(mp) + fee;
    let mut due = mp - c;
    if due < PAY_MIN {
        c += due;
        due = 0;
    }
    let kp = e.x.key_of(p).unwrap();
    let note = EitherNote { sid: e.sid_of(q), root: e.x.legs_root(), side: q, payee: NONE, key: kp, asked: gp.max(0) };
    let end = EitherEnd { note, note_value: BEHIND_LEAST + c, due: (due >= PAY_MIN).then_some((kp, due)), fee };
    let outs = e.end_outs(&end);
    let l = &e.x.legs[0];
    let tk = PosWithdraw { side, amount: fee, rows, skip: 1, leave: Some((Head::of(l), units_of(l))) };
    let stater = e.x.key_of(q).unwrap();
    let b = e.bound(KIND_POSITION_LIQUIDATE, side, t0);
    let bond = e.bond_of_end(KIND_POSITION_LIQUIDATE, side, q, note.asked, &stater);
    (Statement { position: b.hash(), dispute_period: e.x.dispute_period, max_delay: e.x.t.late_daa, kind: KIND_POSITION_LIQUIDATE, t0, arg: tk.arg(), outs, bond, stater_key: stater, held }, tk, end)
}

/// A dispute of point 0 of the statement landed in `sg`, by `by`.
fn disputed(w: &W, sg: &OSigned, st: Statement, by: &Keypair) -> OLive<Pointed> {
    let live = nth(sg, 0, st, LANDED);
    let f = coin(by, w.k());
    let (b, q) = tb::bilateral_point(&w.lib, &live, &w.script("KpfStmtDisputePoint"), xk(by), 0, w.payer(by, &f)).expect("a dispute");
    nth(&w.ok("a dispute", &b), 0, q, LANDED + 10)
}

/// Point 0 of a whole on the 249 form disputed by the side and answered by `KpfBiAnswerCloseBehind`: the verdict, the
/// other refused.
fn end_behind_answered(w: &W, e: &Either, sg: &OSigned, st: &Statement, tk: &PosWithdraw) -> bool {
    let q = disputed(w, sg, *st, &w.a);
    let on = e.bound(KIND_POSITION_LIQUIDATE, tk.side, st.t0);
    let ans = |force: Option<bool>| {
        let f = coin(&w.d, w.k());
        eb::answer_close_behind(&w.lib, &q, &on, tk, &w.script("KpfBiAnswerCloseBehind"), xk(&w.d), w.payer(&w.d, &f), force).expect("an answer")
    };
    let (b, right) = ans(None);
    w.ok("the whole behind answered", &b);
    assert!(!w.takes(&ans(Some(!right)).0), "the other verdict refused");
    right
}


/// Cells (a) and (b) either way round: the side in the position, long (A against B behind) or short (B against A
/// behind), below its line, stepped by the side behind's key. Its end RIGHT; applied with W's reserve: the piece out of
/// its row at the new entry, its floors down, L's loss into it, the fee to W's key with its bond, the position after
/// the model's with W's time t0 + 701. Then the same step on a called reserve is given back, W's time t0 + 701.
#[test]
fn cells_a_and_b_either_way_round() {
    let w = world();
    for (way, x) in [(1, 940_000_000), (2, 1_060_000_000)] {
        let (l_key, w_key) = if way == 1 { (&w.a, &w.b) } else { (&w.b, &w.a) };
        let side = if way == 1 { SIDE_A } else { SIDE_B };
        let r0 = open(&w, w_key, 100 * KAS);
        let (pos, r) = facing(&w, &r0, w_key, l_key, way, 10 * KAS, 10 * SC, P10);
        let s = step249(&w, &pos, &r, side, x, T0);
        assert_eq!(s.st.s.stater_key, xk(w_key));
        let q = disputed(&w, &s.sg, s.st.s, l_key);
        let f = coin(&w.d, w.k());
        let (b, right) = eb::answer_withdraw_behind(&w.lib, &q, &s.on, &s.tk, &w.script("KpfBiAnswerWithdrawBehind"), xk(&w.d), w.payer(&w.d, &f), None).unwrap();
        w.ok("the step's end answered", &b);
        assert!(right, "way {way}: the step is RIGHT");
        let f = coin(&w.d, w.k());
        let (b, _) = eb::answer_withdraw_behind(&w.lib, &q, &s.on, &s.tk, &w.script("KpfBiAnswerWithdrawBehind"), xk(&w.d), w.payer(&w.d, &f), Some(false)).unwrap();
        assert!(!w.takes(&b), "WRONG refused");
        // Applied.
        let f = coin(&w.f, w.k());
        let (b, ma) = eb::apply_mark_behind(&w.lib, &s.st, &s.on, &s.tk, &r.r, &w.script("KpfBiApplyWithdrawBehind"), w.payer(&w.f, &f)).expect("an apply");
        assert!(ma.whole, "way {way}: applied ({:?})", ma.why);
        let sg = w.ok("a step applied", &b);
        assert_eq!(paid_to(&sg, &xk(w_key)), s.tk.amount + s.st.s.bond, "the fee to W's key with its bond");
        assert_eq!(ma.position.hash(), s.st.s.outs.list()[0].to, "the position the step names");
        assert_eq!(ma.position.x.time_of(3 - side), Some(T0 + 701), "W's time t0 + 701");
        assert_eq!(ma.position.x.time_of(side), pos.s.x.time_of(side), "L's time as it was");
        let (r0s, r1) = (&r.r.s, &ma.reserve);
        let row = r0s.rows.iter().position(|x| x.gross > 0).expect("the leg's row");
        assert_eq!(r0s.rows[row].gross - r1.rows[row].gross, s.tk.cut(), "the piece out of W's row");
        assert!(r1.floors() < r0s.floors(), "W's floors fall");
        assert_eq!(r1.held - r0s.held, -s.m.gain, "L's loss into W's reserve");
        assert!(r1.held - r1.owed >= r1.floors(), "W's reserve holds its floors");
        assert_eq!(ma.position.margin_of(side), pos.s.margin_of(side) + s.m.gain - s.tk.amount, "L's margin: its gain and the fee out");
        let l = &ma.position.x;
        let (due, line) = (l.margin_of(side), rate_up(worth(l.legs[0].size, x, SC), 550));
        assert!(due >= line && due - line < KAS / 100, "L stands at its floor on what stays: due {due}, floor {line}");
        println!("way {way} at {x}: cut {} of {}, fee {}, W's reserve {} to {}", s.tk.cut(), 10 * SC, s.tk.amount, r0s.held, r1.held);
        // The same step on W's reserve called: given back, W's time t0 + 701.
        let called = OLive { s: Reserve { called: 6_000, ..r.r.s }, op: op(w.k()), ..r.r.clone() };
        let f = coin(&w.f, w.k());
        let (b, ma) = eb::apply_mark_behind(&w.lib, &s.st, &s.on, &s.tk, &called, &w.script("KpfBiApplyWithdrawBehind"), w.payer(&w.f, &f)).expect("an apply");
        assert!(!ma.whole, "given back where W's reserve is called");
        w.ok("a step given back", &b);
        assert_eq!(ma.position.x.time_of(3 - side), Some(T0 + 701), "W's time t0 + 701 where given back");
        assert_eq!(ma.position, mark_given_back_by(&s.on, &xk(w_key), T0));
    }
}

/// The model on random books (4,000 on the 183 form of one to three legs, 2,000 behind a reserve): wherever the side is
/// below its line, every least step restores and its u - 1 does not, its fee is between FEE_MIN (or the whole's) and the
/// whole's; the whole is refused exactly where the largest leg's deepest step restores and the whole's fee is above
/// FEE_MIN; the position after keeps the side at its floor. Behind a reserve every step applied leaves the reserve
/// holding its floors.
#[test]
fn random_books() {
    let w = world();
    let mut seed: u64 = 0x5e9_7a11_c0de;
    let mut next = |m: u64| {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        seed % m
    };
    let base = p183(&w).s;
    let (mut steps, mut wholes, mut refused) = (0, 0, 0);
    for _ in 0..4_000 {
        let n = 1 + next(3) as usize;
        let mut x = base.clone();
        x.legs = (0..n).map(|_| XLeg { size: (1 + next(2_000)) as i64 * SC / 100, dir: if next(3) == 0 { SHORT } else { LONG }, entry: P10, ..base.legs[0] }).collect();
        x.count = n as i64;
        let gross: i64 = x.legs.iter().map(|l| worth(l.size, P10, SC)).sum();
        x.a_margin = gross * (3 + next(12) as i64) / 100;
        x.b_margin = gross * (3 + next(12) as i64) / 100;
        let p = P10 - (next(1_500) as i64) * 100_000 + 30_000_000;
        let a: Vec<i64> = vec![p; n];
        let rows = x.trace_at(&a, T0);
        let last = *rows.last().unwrap();
        for side in [SIDE_A, SIDE_B] {
            if !x.below_line(side, &last) {
                continue;
            }
            let (due, ws, e) = x.line_parts(side, &last);
            let wk = last.wa.max(last.wb);
            for k in 1..=n as i64 {
                let l = x.legs[k as usize - 1];
                let Some(u) = x.least_step(side, k, &rows) else { continue };
                let row = rows[k as usize - 1];
                let (wu, wv) = (worth(u, row.a, l.scale), worth(u - 1, row.a, l.scale));
                assert!(step_restores(due, ws, e, wu, wk, &x.t, STEP_FEE_MIN) && !step_restores(due, ws, e, wv, wk, &x.t, STEP_FEE_MIN), "the least");
                let fee = step_fee(wu, wk, 50, STEP_FEE_MIN);
                assert!(fee <= rate_down(wk, 50) && (fee >= STEP_FEE_MIN || fee == rate_down(wk, 50)));
                let held = x.pot();
                if let Ok((st, tk)) = x.step_stated(side, k, u, &a, T0, held) {
                    let on = x.bound(KIND_POSITION_LIQUIDATE, side, T0);
                    assert!(on.end_right(KIND_POSITION_LIQUIDATE, &tk, &st.stater_key, &st.outs, held), "the model's end of its own least step");
                    let after = on.step_after(&tk, T0).expect("after");
                    let left: i64 = after.legs.iter().map(|l| worth(l.size, p, SC)).sum();
                    assert!(after.margin_of(side) >= rate_up(left, 550) - 1, "the side at its floor after");
                    steps += 1;
                }
            }
            // The whole: refused exactly where the largest leg's deepest step restores, above FEE_MIN.
            let (_, kl) = Bilateral::largest_leg_at(&rows);
            let l = x.legs[kl - 1];
            let deepest = l.size >= 2 && step_restores(due, ws, e, worth(l.size - 1, rows[kl - 1].a, l.scale), wk, &x.t, STEP_FEE_MIN);
            let want = deepest && rate_down(wk, 50) > STEP_FEE_MIN;
            assert_eq!(x.whole_refused(side, &rows), want);
            if want {
                refused += 1;
                assert!(x.least_step(side, kl as i64, &rows).is_some(), "a refused whole has its step");
            } else {
                wholes += 1;
            }
        }
    }
    println!("183: {steps} least steps, {refused} wholes refused, {wholes} allowed");
    // Behind a reserve: a reserve of random size facing a side in the position of random margin, stepped at a random
    // price where the side is below its line; the step's apply (the model's) holds the reserve's floors.
    let (mut applied, mut back) = (0, 0);
    let r0 = open(&w, &w.b, 100 * KAS);
    let (pos, r) = facing(&w, &r0, &w.b, &w.a, 1, 10 * KAS, 10 * SC, P10);
    for _ in 0..2_000 {
        let mut e = pos.s.clone();
        e.x.a_margin = (5 + next(10) as i64) * KAS;
        let rs = Reserve { held: r.r.s.held - 70 * KAS + (next(80) as i64) * KAS, ..r.r.s };
        let x = P10 - (next(1_200) as i64) * 100_000;
        let rows = e.x.trace_without_at(&[x], 0, T0);
        if e.least_step(SIDE_A, &rows).is_none() {
            continue;
        }
        let held = e.pot();
        let Ok((st, tk, _)) = e.stepped_by(SIDE_A, x, T0, held, None) else { continue };
        let on = e.bound_by(KIND_POSITION_LIQUIDATE, SIDE_A, T0, &st.stater_key);
        let ma = mark_applied(&on, &tk, &st, &rs).expect("the apply's arithmetic");
        if ma.whole {
            assert!(ma.reserve.held - ma.reserve.owed >= ma.reserve.floors(), "the reserve holds its floors");
            applied += 1;
        } else {
            back += 1;
        }
    }
    println!("behind a reserve: {applied} steps applied, {back} given back");
    assert!(steps > 100 && refused > 100 && wholes > 100 && applied > 100);
}

/// The six scripts' bytes, pinned; the deepest stack each asked over the paths of this file (a step, its end, the
/// apply behind a reserve, the close answers), against the budget of 230.
#[test]
fn sizes_and_stacks_step() {
    for (name, len) in [("KpfBiState", STATE_LEN), ("KpfBiAnswerWithdraw", ANSWER_LEN), ("KpfBiAnswerClose", CLOSE_LEN), ("KpfBiStateBehind", STATE_B_LEN), ("KpfBiAnswerWithdrawBehind", ANSWER_B_LEN), ("KpfBiAnswerCloseBehind", CLOSE_B_LEN)] {
        let got = kpf_protocol::split::most_len(name);
        println!("{name}: {got} bytes");
        assert_eq!(got, len, "{name}'s size as pinned");
    }
    let w = world();
    // 183: a step, its end, applied; a whole of three legs and its end.
    let pos = p183(&w);
    let (st, tk) = pos.s.step(SIDE_A, 1, &[940_000_000], T0, pos.value as i64).unwrap();
    let sg = w.ok("a step", &state(&w, &pos, &st, &tk));
    end_answered(&w, &pos, &sg, &st, &tk, &w.a);
    let m = applied183(&w, &sg, &st).mass;
    println!("a step's apply on the 183 form: {} bytes, compute mass {}, storage mass {}", m.size, m.compute, m.storage);
    let m = &sg.mass;
    println!("a step's statement on the 183 form: {} bytes, compute mass {}, storage mass {}", m.size, m.compute, m.storage);
    let legs = [(3 * SC, LONG, P10), (SC, SHORT, P10), (6 * SC, LONG, P10)];
    let pos = pos183(&w, &legs, 5 * KAS, 30 * KAS);
    let (st, tk, _) = pos.s.liq(SIDE_A, &[960_000_000; 3], T0, pos.value as i64).unwrap();
    let sg = w.ok("a whole of three legs", &state(&w, &pos, &st, &tk));
    end_answered(&w, &pos, &sg, &st, &tk, &w.a);
    // 249: a step, its end, applied; a whole and its end.
    let r0 = open(&w, &w.b, 100 * KAS);
    let (pos, r) = facing(&w, &r0, &w.b, &w.a, 1, 10 * KAS, 10 * SC, P10);
    let s = step249(&w, &pos, &r, SIDE_A, 940_000_000, T0);
    let q = disputed(&w, &s.sg, s.st.s, &w.a);
    let f = coin(&w.d, w.k());
    w.ok("an end", &eb::answer_withdraw_behind(&w.lib, &q, &s.on, &s.tk, &w.script("KpfBiAnswerWithdrawBehind"), xk(&w.d), w.payer(&w.d, &f), None).unwrap().0);
    let f = coin(&w.f, w.k());
    let (b, _) = eb::apply_mark_behind(&w.lib, &s.st, &s.on, &s.tk, &r.r, &w.script("KpfBiApplyWithdrawBehind"), w.payer(&w.f, &f)).unwrap();
    let sa = w.ok("applied", &b);
    let m = &sa.mass;
    println!("a step's apply behind a reserve: {} bytes, compute mass {}, storage mass {}", m.size, m.compute, m.storage);
    let (st, tk, e) = whole_behind(&pos.s, SIDE_A, 904_000_000, T0, pos.value as i64);
    let f = coin(&w.b, w.k());
    let sg = w.ok("a whole behind", &eb::state_behind(&w.lib, &pos, &w.script("KpfBiStateBehind"), &st, &tk.said(), e.note.side, e.note.asked, w.payer(&w.b, &f)).unwrap());
    end_behind_answered(&w, &pos.s, &sg, &st, &tk);
    let most = w.most.borrow().clone();
    println!("the deepest stacks: {most:?}");
    for name in ["KpfBiState", "KpfBiAnswerWithdraw", "KpfBiAnswerClose", "KpfBiStateBehind", "KpfBiAnswerWithdrawBehind", "KpfBiAnswerCloseBehind", "KpfBiApplyWithdrawBehind"] {
        assert!(most.get(name).is_some_and(|d| *d <= BUDGET), "{name} measured within the budget");
    }
}
