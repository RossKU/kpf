//! The statement layout, build L (docs/DESIGN-LAYOUT-W3.md, 9.1 and 9.2; section 4 as written again on 9 December 2026),
//! on the 183 form, at the engine (`kpf_protocol::verify`): each transaction from the tool's builders, or from the
//! model's arithmetic where a test forges what no builder writes.
//!
//! A cut is written in the trace's row of the leg it cuts: `said`'s 91..99 the leg's scale, 100..108 the leg k and
//! 108..116 the cut u; row k's answer (`KpfStmtAnswerRow`, `KpfBiAnswerRowHoldingFee`) holds them to the leg and writes
//! the leg cut in its second chain, and every state script and end takes the position after from the last row's second
//! chain. No statement shows a leg. A ticket names its leg k, whose identity it binds (shown to the state script and
//! opened against row k's chain), and each level says the units of leg k it keeps: nothing is the whole (a close),
//! else a part executed by anyone for the ticket's fee. The ticket binds no units, entries or margins: it outlives a part
//! of another key's.
//!
//! - `the_cut_at_row_k_of_two_to_six_legs`: a part of leg k of positions of 2 to 6 legs, stated by the tool; row k
//!   disputed and answered RIGHT; the position after the model's.
//! - `a_cut_row_is_wrong_at_its_edges`: the scale a unit off, u nothing, u the size, the chain's size a unit off: each
//!   taken by `KpfBiState`, which reads no leg, and answered WRONG at row k; a fee leg's row the same; a cut naming a row
//!   that is not there refused by `KpfBiState`.
//! - `a_part_of_leg_2_of_3_then_a_close_telescopes`: against a close alone, to the sompi.
//! - `a_ticket_on_leg_2_fires_on_row_2`: two markets; row 1 past the level refused, row 2 past it taken; a leg shown that
//!   is not leg k refused.
//! - `a_stop_of_the_whole_and_a_keep_in_one_note`: section 4.5's book; executed by a stranger, the counterparty and the
//!   side's own key; the fee and B's margin on the cut paid at the apply; the ticket stands after a stranger's part, its
//!   keep cuts nothing again and its stop closes what stays.
//! - `the_part_is_wrong_where_the_other_side_is_below_its_line`, `a_late_strangers_part_is_voided`.
//! - `the_tickets_h_binds_each_field`: the side's own birth (A's 138..147, not B's 147..156), the terms, leg k's market,
//!   scale and direction, each keep; not k.
//! - `a_ticket_follows_its_leg_to_another_place`: the leg bound by what it is, not its place (a merge appends legs).
//! - `sizes_and_stacks_l`: the four scripts' bytes, and the deepest stack each asked over this file's paths.

#![allow(dead_code)]

use std::cell::RefCell;
use std::collections::HashMap;

use kaspa_consensus_core::tx::{TransactionId, TransactionOutpoint};
use kaspa_consensus_core::Hash;
use kpf_protocol::bilateral::*;
use kpf_protocol::bilateral_build::{self as tb, code_of};
use kpf_protocol::cmarket::CMarket;
use kpf_protocol::committee::{blake2b, CommitteeParams, EpochTable, Member, EMPTY_TABLE};
use kpf_protocol::cross::{XLeg, XTerms, MARGIN_MAX, SIDE_A, SIDE_B};
use kpf_protocol::either_build as eb;
use kpf_protocol::exit::{self, ExitNote};
use kpf_protocol::oracle_build::{OBuilt, OLive, OPlan, OSigned};
use kpf_protocol::reserve::Head;
use kpf_protocol::state::{sm8, LONG, SHORT};
use kpf_protocol::thin_build::{hash_spk, Anchor, LibScript, Payer};
use kpf_protocol::tx::{bv, p2pk_spk, Arg, KeySet, KeyUtxo, MIN_FEE_RATE};
use secp256k1::{Keypair, Secp256k1, SecretKey};

mod stack;

const KAS: i64 = 100_000_000;
const SC: i64 = 100_000_000;
/// 10 KAS a unit.
const P10: i64 = 1_000_000_000;
/// The book of section 4.5: a stop of all at 9.60 (it fires at 9.576), a keep of 5 at 10.50 (it fires at 10.52625).
const STOP: i64 = 960_000_000;
const STOP_LINE: i64 = 957_600_000;
const TAKE: i64 = 1_050_000_000;
const TAKE_AT: i64 = 1_053_000_000;
const T0: i64 = 6_500;
const LANDED: u64 = 6_510;
const DISPUTED: u64 = 6_520;
const CID: [u8; 32] = [0x53; 32];
const FEE: i64 = 20_000_000;
const TICKET: i64 = exit::TICKET_VALUE_DEFAULT;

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
    most: RefCell<HashMap<String, usize>>,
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
        [&self.a, &self.b, &self.c, &self.f].into_iter().find(|k| xk(k) == *key).expect("a key of the world")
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
    let _ = (CommitteeParams::testnet(), EMPTY_TABLE, Member { key: [0; 32], weight: 0 }, None::<EpochTable>);
    let funds = vec![KeyUtxo { amount: 2_000 * KAS as u64, ..fund_at(xk(&f), 1, 6_000) }];
    let (g, lib) = eb::either_lib_genesis(1, 13 * KAS as u64, None, Payer { funds: &funds, change_to: xk(&f), rate: MIN_FEE_RATE }).expect("genesis");
    let gs = g.sign(&keys).expect("genesis signed");
    let scripts = eb::either_lib_scripts(&gs.tx, 6_000);
    W { a, b, c, f, keys, lib, scripts, oid: Hash::from_bytes([0x4c; 32]), market, most: RefCell::new(HashMap::new()) }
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
            let e = m.entry(kpf_protocol::split::whole_label(l)).or_insert(0);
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

/// `b` with the argument `i` of input `input` changed to `a`.
fn with_arg(b: &OBuilt, input: usize, i: usize, a: Arg) -> OBuilt {
    let mut c = b.clone();
    match &mut c.plans[input] {
        OPlan::Contract { args, .. } => args[i] = a,
        _ => panic!("input {input} is not a script"),
    }
    c
}

fn paid_to(sg: &OSigned, key: &[u8; 32]) -> i64 {
    let spk = p2pk_spk(key);
    sg.tx.outputs.iter().filter(|o| o.script_public_key == spk).map(|o| o.value as i64).sum()
}

fn grid_after(t: i64) -> i64 {
    (t + 99) / 100 * 100
}

/// A position of 183 bytes from the model's match (A long 10 at 10, its orders landed at 6,000), its legs replaced by
/// `legs` (units, direction, entry, market), the margins `am` and `bm`, the count marked where `marked`: what a merge of
/// positions of these legs writes (its births the match's: docs/DESIGN-LAYOUT-W3.md, "As built, build BIRTH").
fn pos_legs(w: &W, legs: &[(i64, i64, i64, [u8; 32])], am: i64, bm: i64, marked: bool, n: u32) -> OLive<Bilateral> {
    let t = w.tpl();
    let long = BilateralOrder { tpl: t.hash(), owner: xk(&w.a), direction: 1, left: 10 * SC, price: P10, margin: am, tip: 0, counter_margin: 0, margin_cap: 0, min_fill: 0, expiry: 0, fee: 0, first: 0, seed: [0; 8] };
    let short = BilateralOrder { owner: xk(&w.b), direction: 2, margin: bm, ..long };
    let m = bilateral_match(&t, &long, long.value(), &short, short.value(), 10 * SC, P10).expect("the model's match");
    let mut x = m.position.stamped(match_stamp(6_000, 6_000));
    let l0 = x.legs[0];
    x.legs = legs.iter().map(|&(u, d, e, mk)| XLeg { size: u, dir: d, entry: e, market: mk, ..l0 }).collect();
    x.count = legs.len() as i64 + if marked { MARK } else { 0 };
    x.check().expect("a position of these legs");
    OLive { s: x.clone(), value: x.pot() as u64, id: Some(w.oid), op: op(n), daa: 6_000 }
}

/// A part's or a withdrawal's statement `tk` by `stater`, its outputs `KpfBiState`'s (`take_outs_of`), stated: through
/// the side's ticket `note` where given. `KpfBiState` reads no leg: what a row says wrongly lands, and is answered.
fn stated(w: &W, pos: &OLive<Bilateral>, tk: &PosWithdraw, stater: &Keypair, note: Option<&OLive<ExitNote>>, n: u32) -> (OSigned, Statement) {
    let held = pos.value as i64;
    let key = xk(stater);
    let outs = Outs::read(&take_outs_of(&pos.s, tk.side, T0, &tk.said(), &key, held).expect("KpfBiState's outputs")).expect("entries");
    let on = pos.s.bound_by(KIND_POSITION_WITHDRAW, tk.side, T0, &key);
    let st = Statement { position: on.hash(), dispute_period: pos.s.dispute_period, max_delay: pos.s.t.late_daa, kind: KIND_POSITION_WITHDRAW, t0: T0, arg: tk.arg(), outs, bond: pos.s.bond_of(tk.side), stater_key: key, held };
    let f = coin(stater, n);
    let b = match note {
        None => tb::bilateral_state(&w.lib, pos, &w.script("KpfBiState"), &st, &tk.said(), w.payer(stater, &f)),
        Some(nt) => tb::bilateral_state_exit(&w.lib, pos, nt, &w.script("KpfBiState"), &st, &tk.said(), w.payer(stater, &f)),
    }
    .expect("built");
    (ok(w, "a statement as its stater writes it", &b), st)
}

/// Row k of the statement `st` (landed in `sg`) disputed by B and answered: the verdict, the answer taken, the other
/// verdict refused.
fn row_answered(w: &W, pos: &OLive<Bilateral>, sg: &OSigned, st: &Statement, tk: &PosWithdraw, k: i64, n: u32) -> bool {
    let live = nth(sg, 0, *st, LANDED);
    let point = 2 * k - 1;
    let fd = coin(&w.b, n);
    let (bp, q) = tb::bilateral_point(&w.lib, &live, &w.script("KpfStmtDisputePoint"), xk(&w.b), point, w.payer(&w.b, &fd)).expect("a dispute");
    let q = nth(&ok(w, "B disputes row k", &bp), 0, q, DISPUTED);
    let i = k as usize;
    let prev = pos.s.chain_before(i - 1);
    let on = pos.s.bound_by(KIND_POSITION_WITHDRAW, tk.side, T0, &st.stater_key);
    let answer = |force: Option<bool>, m: u32| {
        let fc = coin(&w.c, m);
        if pos.s.fee_of(i - 1).is_some() {
            tb::bilateral_answer_row_fee(&w.lib, &q, &on, tk, point, &prev, &w.script("KpfBiAnswerRowHoldingFee"), xk(&w.c), w.payer(&w.c, &fc), force)
        } else {
            tb::bilateral_answer_row(&w.lib, &q, tk, point, &prev, &pos.s.legs[i - 1], &w.script("KpfStmtAnswerRow"), xk(&w.c), w.payer(&w.c, &fc), force)
        }
        .expect("an answer")
    };
    let (ba, right) = answer(None, n + 1);
    ok(w, if right { "row k answered RIGHT" } else { "row k answered WRONG" }, &ba);
    let (forced, _) = answer(Some(!right), n + 2);
    assert!(!refused(w, &forced).is_empty(), "the other verdict is refused");
    right
}

// ---------------------------------------------------------------- the cut at row k

/// A part of leg k (1, the middle, the last) of positions of 2 to 6 legs of one market, alternately long and short,
/// stated by the tool with nothing taken out; on 2, 4 and 6 legs row k disputed and answered RIGHT. The position after:
/// leg k one unit less at its row's price, every other leg entered again at its own, the root the last row's second chain.
#[test]
fn the_cut_at_row_k_of_two_to_six_legs() {
    let w = world();
    let mut n = 1_000u32;
    for legs in 2..=6usize {
        let spec: Vec<(i64, i64, i64, [u8; 32])> = (0..legs).map(|i| ((2 + i as i64) * SC, if i % 2 == 0 { LONG } else { SHORT }, P10 + 10_000_000 * i as i64, w.market.id())).collect();
        let prices: Vec<i64> = (0..legs).map(|i| P10 + 5_000_000 * i as i64).collect();
        let mut ks = vec![1, (legs as i64 + 1) / 2, legs as i64];
        ks.dedup();
        for k in ks {
            n += 20;
            let pos = pos_legs(&w, &spec, 60 * KAS, 60 * KAS, false, n);
            let held = pos.value as i64;
            let (st, tk) = pos.s.take_cut(SIDE_A, 0, k, SC, &prices, T0, held).unwrap_or_else(|e| panic!("{legs} legs, leg {k}: {e}"));
            assert_eq!((tk.cut_k(), tk.cut_scale(), tk.cut()), (k, SC, SC));
            let fa = coin(&w.a, n + 1);
            let (b, st2, _) = tb::bilateral_part_leg(&w.lib, &pos, &w.script("KpfBiState"), SIDE_A, 0, k, SC, &prices, T0, w.payer(&w.a, &fa)).expect("the tool's part");
            assert_eq!(st2, st);
            let sg = ok(&w, &format!("a part of leg {k} of {legs}"), &b);
            let after = pos.s.bound(KIND_POSITION_WITHDRAW, SIDE_A, T0).after_of(&tk, T0).expect("the position after");
            for (i, l) in after.legs.iter().enumerate() {
                let want = spec[i].0 - if i as i64 + 1 == k { SC } else { 0 };
                assert_eq!((l.size, l.entry), (want, prices[i]), "{legs} legs, leg {}: its units and its new entry", i + 1);
            }
            assert_eq!(after.legs_root(), tk.rows.last().unwrap().h, "the root after is the last row's second chain");
            assert_eq!(st.outs.list()[0].to, after.hash());
            if legs % 2 == 0 && (k == legs as i64 || k == 1) {
                assert!(row_answered(&w, &pos, &sg, &st, &tk, k, n + 5), "{legs} legs: row {k} of an honest part is RIGHT");
            }
        }
        println!("a part of {legs} legs: stated at each of its rows");
    }
}

/// Row k of a part of leg 2 of 3 is WRONG at its edges, each statement taken by `KpfBiState` (it reads no leg and no
/// row's chain): the scale said a unit off, u nothing with k said, u the leg's size, the row's chain cut a unit more
/// than u. The honest part's row RIGHT. A fee leg's row (`KpfBiAnswerRowHoldingFee`) the same: RIGHT as built, WRONG
/// with its chain a unit off. A cut naming a fourth row of three is refused by `KpfBiState` itself.
#[test]
fn a_cut_row_is_wrong_at_its_edges() {
    let w = world();
    let spec = [(2 * SC, LONG, P10, w.market.id()), (3 * SC, SHORT, P10, w.market.id()), (4 * SC, LONG, P10, w.market.id())];
    let prices = [P10 + 10_000_000, P10 - 20_000_000, P10 + 30_000_000];
    let u = SC;
    let cases: Vec<(&str, Box<dyn Fn(&Bilateral) -> PosWithdraw>, bool)> = vec![
        ("the honest part", Box::new(move |x: &Bilateral| PosWithdraw::of_cut(SIDE_A, 0, x.trace_cut_at(&prices, T0, 2, u), 2, SC, u)), true),
        ("the scale a unit off", Box::new(move |x: &Bilateral| PosWithdraw::of_cut(SIDE_A, 0, x.trace_cut_at(&prices, T0, 2, u), 2, SC + 1, u)), false),
        ("u nothing, k said", Box::new(move |x: &Bilateral| PosWithdraw { side: SIDE_A, amount: KAS, rows: x.trace_at(&prices, T0), skip: 0, leave: Some((Head { market: [0; 32], committee: [0; 32], scale: SC, price_max: 2 }, 0)) }), false),
        ("u the size", Box::new(move |x: &Bilateral| PosWithdraw::of_cut(SIDE_A, 0, x.trace_cut_at(&prices, T0, 2, 3 * SC), 2, SC, 3 * SC)), false),
        ("the chain's size a unit off", Box::new(move |x: &Bilateral| PosWithdraw::of_cut(SIDE_A, 0, x.trace_cut_at(&prices, T0, 2, u + 1), 2, SC, u)), false),
    ];
    let mut n = 2_000u32;
    for (what, make, want) in cases {
        n += 20;
        let pos = pos_legs(&w, &spec, 60 * KAS, 60 * KAS, false, n);
        let tk = make(&pos.s);
        let (sg, st) = stated(&w, &pos, &tk, &w.a, None, n + 1);
        let right = row_answered(&w, &pos, &sg, &st, &tk, 2, n + 5);
        assert_eq!(right, want, "{what}: row 2");
        println!("{what}: row 2 answered {}", if right { "RIGHT" } else { "WRONG" });
    }
    // A cut naming a row that is not there: KpfBiState refuses it (said is shorter than its leg k).
    let pos = pos_legs(&w, &spec, 60 * KAS, 60 * KAS, false, 2_200);
    let (st, tk) = pos.s.take(SIDE_A, KAS, &prices, T0, pos.value as i64).expect("a plain withdrawal");
    let bad = PosWithdraw::of_cut(SIDE_A, KAS, tk.rows.clone(), 4, SC, u);
    assert!(change_refusal(&pos.s, KIND_POSITION_WITHDRAW, T0, &bad.said(), &st.outs.bytes(), &xk(&w.a), pos.value as i64).is_some());
    let f = coin(&w.a, 2_201);
    let b = tb::bilateral_state(&w.lib, &pos, &w.script("KpfBiState"), &Statement { arg: bad.arg(), ..st }, &bad.said(), w.payer(&w.a, &f)).expect("built");
    assert_eq!(refused(&w, &b), vec![1], "KpfBiState refuses a cut of leg 4 of 3");
    // A fee leg: a position of one leg with a holding fee, its part's row RIGHT; its chain a unit off WRONG.
    let t = w.tpl();
    let lo = BilateralOrder { tpl: t.hash(), owner: xk(&w.a), direction: 1, left: 10 * SC, price: P10, margin: 10 * KAS, tip: 0, counter_margin: 0, margin_cap: 0, min_fill: 0, expiry: 0, fee: 5_000, first: 0, seed: [0; 8] };
    let sh = BilateralOrder { owner: xk(&w.b), direction: 2, fee: -5_000, ..lo };
    for (k, (cut_rows, want)) in [(u, true), (u + 1, false)].into_iter().enumerate() {
        let m = bilateral_match_at(&t, &lo, lo.value(), &sh, sh.value(), 10 * SC, P10, [6_000, 6_000]).expect("a fee match");
        let x = m.position.stamped(match_stamp(6_000, 6_000));
        let pos = OLive { s: x.clone(), value: x.pot() as u64, id: Some(w.oid), op: op(2_300 + k as u32), daa: 6_000 };
        let tk = PosWithdraw::of_cut(SIDE_A, 0, x.trace_cut_at(&[P10 + 10_000_000], T0, 1, cut_rows), 1, SC, u);
        let (sg, st) = stated(&w, &pos, &tk, &w.a, None, 2_310 + 10 * k as u32);
        assert_eq!(row_answered(&w, &pos, &sg, &st, &tk, 1, 2_315 + 10 * k as u32), want, "the fee leg's row, its chain cut by {cut_rows}");
    }
}

/// Decision 423, the holding fee's row: whatever cut a statement says of a fee leg, its row is answered. No state script
/// takes a cut below 1; the disputed object is written here as if one had. `size - u` of -(2^63 - 1) passes 64 bits: as
/// `KpfBiAnswerRowHoldingFee` was, neither verdict was taken.
#[test]
fn a24a_3_a_fee_legs_row_is_answered_whatever_the_cut() {
    let w = world();
    let t = w.tpl();
    let lo = BilateralOrder { tpl: t.hash(), owner: xk(&w.a), direction: 1, left: 10 * SC, price: P10, margin: 10 * KAS, tip: 0, counter_margin: 0, margin_cap: 0, min_fill: 0, expiry: 0, fee: 5_000, first: 0, seed: [0; 8] };
    let sh = BilateralOrder { owner: xk(&w.b), direction: 2, fee: -5_000, ..lo };
    let m = bilateral_match_at(&t, &lo, lo.value(), &sh, sh.value(), 10 * SC, P10, [6_000, 6_000]).expect("a fee match");
    let x = m.position.stamped(match_stamp(6_000, 6_000));
    let pos = OLive { s: x.clone(), value: x.pot() as u64, id: Some(w.oid), op: op(2_400), daa: 6_000 };
    let honest = PosWithdraw::of_cut(SIDE_A, 0, x.trace_cut_at(&[P10], T0, 1, SC), 1, SC, SC);
    let (_, st) = stated(&w, &pos, &honest, &w.a, None, 2_401);
    let on = pos.s.bound_by(KIND_POSITION_WITHDRAW, SIDE_A, T0, &st.stater_key);
    for (i, u) in [SC, 0, -1, -SC, 10 * SC, i64::MAX, -i64::MAX].into_iter().enumerate() {
        let mut said = honest.said();
        said[108..116].copy_from_slice(&kpf_protocol::state::sm8(u));
        let tk = PosWithdraw::read(&said).expect("read");
        let st = Statement { arg: tk.arg(), ..st };
        let q = OLive { s: Pointed { st, disputer: xk(&w.b), point: 1 }, value: (st.held + 2 * st.bond) as u64, id: pos.id, op: op(2_410 + i as u32), daa: DISPUTED };
        let taken = [false, true].map(|v| {
            let fc = coin(&w.c, 2_420 + i as u32);
            let (b, _) = tb::bilateral_answer_row_fee(&w.lib, &q, &on, &tk, 1, &[0; 32], &w.script("KpfBiAnswerRowHoldingFee"), xk(&w.c), w.payer(&w.c, &fc), Some(v)).expect("built");
            refused(&w, &b).is_empty()
        });
        assert_eq!(taken, if u == SC { [false, true] } else { [true, false] }, "a cut of {u}: (WRONG, RIGHT)");
    }
}

/// A part of leg 2 of 3 (A takes out all above its floor on what stays), applied, then A's close at the same prices:
/// each side paid, over the two, what a close alone pays, to the sompi; nothing left over.
#[test]
fn a_part_of_leg_2_of_3_then_a_close_telescopes() {
    let w = world();
    let spec = [(2 * SC, LONG, P10, w.market.id()), (3 * SC, SHORT, P10, w.market.id()), (4 * SC, LONG, P10, w.market.id())];
    let prices = [P10 + 10_000_000, P10 - 20_000_000, P10 + 30_000_000];
    let pos = pos_legs(&w, &spec, 30 * KAS, 30 * KAS, false, 3_000);
    let held = pos.value as i64;
    let u = 2 * SC;
    let amount = pos.s.take_max_cut_at(SIDE_A, &prices, T0, 2, u);
    let fa = coin(&w.a, 3_001);
    let (b, st, tk) = tb::bilateral_part_leg(&w.lib, &pos, &w.script("KpfBiState"), SIDE_A, amount, 2, u, &prices, T0, w.payer(&w.a, &fa)).expect("a part of leg 2");
    let sg = ok(&w, "a part of leg 2 of 3", &b);
    let paid = st.outs.list()[1..].iter().filter(|o| o.to == xk(&w.b)).map(|o| o.value).sum::<i64>();
    let fc = coin(&w.c, 3_002);
    let ab = tb::bilateral_apply(&w.lib, &nth(&sg, 0, st, LANDED), &w.script("KpfStmtApply"), w.payer(&w.c, &fc)).expect("an apply");
    let sa = ok(&w, "the part applied", &ab);
    assert_eq!(paid_to(&sa, &xk(&w.b)), paid, "B paid its margin on the cut at the apply");
    let after = pos.s.bound(KIND_POSITION_WITHDRAW, SIDE_A, T0).after_of(&tk, T0).expect("after");
    let cut = find(&w, &sa, &after.hash(), after.clone(), (T0 + 700) as u64);
    let t2 = grid_after(after.a_cooldown);
    let fa = coin(&w.a, 3_003);
    let (bc, sc, _, e1) = tb::bilateral_close(&w.lib, &cut, &w.script("KpfBiState"), SIDE_A, &prices, t2, w.payer(&w.a, &fa)).expect("A's close of what stays");
    let sg2 = ok(&w, "the close of what stays", &bc);
    let fc = coin(&w.c, 3_004);
    let ab2 = tb::bilateral_apply(&w.lib, &nth(&sg2, 0, sc, (t2 + 10) as u64), &w.script("KpfStmtApply"), w.payer(&w.c, &fc)).expect("an apply");
    ok(&w, "the close applied", &ab2);
    let (_, _, e0) = pos.s.leave(SIDE_A, &prices, t2, held).expect("a close alone");
    assert_eq!(amount + e1.pay_a, e0.pay_a, "A: the part and the close, against a close alone, to the sompi");
    assert_eq!(paid + e1.pay_b, e0.pay_b, "B: what the part paid it and the close");
    assert_eq!(amount + paid + e1.pay_a + e1.pay_b + e1.to_applier, held, "nothing left over");
    println!("leg 2 of 3 cut by 2 units: A {amount} + {} against {}; B {paid} + {} against {}", e1.pay_a, e0.pay_a, e1.pay_b, e0.pay_b);
}

// ---------------------------------------------------------------- tickets

/// A note of `side` of `x` naming leg `k`, with the levels and keeps given, placed by the side's key.
#[allow(clippy::too_many_arguments)]
fn note(w: &W, x: &Bilateral, side: i64, k: i64, lo: i64, hi: i64, keep_lo: i64, keep_hi: i64, n: u32) -> OLive<ExitNote> {
    let hu = exit::ticket_h_183(x, side, k, keep_lo, keep_hi).expect("the ticket's h");
    placed(w, ExitNote { hu, key: x.key_of(side).unwrap(), side, lo, hi, after: 0, expiry: 0, fee: FEE, k, keep_lo, keep_hi }, n)
}

/// The ticket `nt` placed by its key, its leg and keeps in the placement's payload where they are not of the whole of leg
/// 1 (docs/DESIGN-LAYOUT-W3.md, 4.2), read back from it.
fn placed(w: &W, nt: ExitNote, n: u32) -> OLive<ExitNote> {
    nt.check(TICKET).expect("an exit note place takes");
    let anchor: Anchor = OLive { s: (), value: KAS as u64, id: Some(w.oid), op: op(n), daa: 6_000 };
    let who = w.who_of(&nt.key);
    let f = coin(who, n);
    let b = tb::bilateral_offer_place_noted(&w.lib, &anchor, &w.script("KpfOfferPlaceBilateral"), &nt.offer(), TICKET as u64, w.payer(who, &f), exit::ticket_payload(&[nt])).expect("a placement");
    let sg = ok(w, "a ticket placed", &b);
    let told = exit::tickets_of_payload(&sg.tx.payload);
    if nt.k != 1 || nt.keep_lo != 0 || nt.keep_hi != 0 {
        assert_eq!(told, vec![(nt.hash(), nt.k, nt.keep_lo, nt.keep_hi)], "the placement says the leg and the keeps");
    } else {
        assert!(sg.tx.payload.is_empty() && told.is_empty(), "a ticket of the whole of leg 1 says nothing");
    }
    find(w, &sg, &nt.hash(), nt, 6_000)
}

/// A close of `side` at `a` of `t0` by `by` through `nt`, as the model's arithmetic writes it (no refusal checked): the
/// end's dues with the fee out of the side's, the fee the last entry.
fn forged_close(x: &Bilateral, side: i64, a: &[i64], t0: i64, held: i64, by: [u8; 32]) -> (Statement, PosWithdraw) {
    let named = x.end_named();
    let rows = x.trace_without_at(a, named, t0);
    let b = x.bound_by(KIND_POSITION_CLOSE, side, t0, &by);
    let e = b.ended(KIND_POSITION_CLOSE, side, named, &rows, &by).expect("an end");
    let e = b.exit_end(&e, side, &by, FEE).expect("the fee");
    let mut list = b.end_outs(&e, &by).expect("entries").list().to_vec();
    list.push(Out { key: true, to: by, value: FEE });
    let outs = Outs::of(&list).expect("entries");
    let leave = (named == 1).then(|| (Head::of(&x.legs[0]), kpf_protocol::reserve::units_of(&x.legs[0])));
    let tk = PosWithdraw { side, amount: e.fee, rows, skip: named, leave };
    (Statement { position: b.hash(), dispute_period: x.dispute_period, max_delay: x.t.late_daa, kind: KIND_POSITION_CLOSE, t0, arg: tk.arg(), outs, bond: x.bond_of(side), stater_key: by, held }, tk)
}

/// A ticket on leg 2 of a position of two markets fires on row 2's price and not on row 1's. A long 10 of market 1 and 5
/// of market 2, 30 KAS each; A's stop at 9.60 on leg 2, keeping nothing: at row 1 past the line and row 2 at 10 the
/// model refuses leg 2's leg out and `KpfBiState` refuses it stated anyway; at row 2 past it, a stranger's leg out of leg 2
/// is taken (build OUT, docs/DESIGN-LEG-OUT.md: on two legs the stop is of its leg, and no close goes through the
/// ticket). The same shown leg 1 for leg 2 (its chain does not open row 2's), or through a ticket whose identity is leg
/// 1's: refused.
#[test]
fn a_ticket_on_leg_2_fires_on_row_2() {
    let w = world();
    let m2 = [0xd2; 32];
    let spec = [(10 * SC, LONG, P10, w.market.id()), (5 * SC, LONG, P10, m2)];
    let pos = pos_legs(&w, &spec, 30 * KAS, 30 * KAS, true, 4_000);
    let held = pos.value as i64;
    let x = &pos.s;
    let nt = note(&w, x, SIDE_A, 2, STOP, 0, 0, 0, 4_001);
    let script = w.script("KpfBiState");
    // Row 1 past the line, row 2 at 10: no trigger. (Build OUT, docs/DESIGN-LEG-OUT.md: on two legs the stop that keeps
    // nothing takes leg 2 out; a close through the ticket is refused there whatever the prices.)
    assert!(x.out_by(SIDE_A, &[STOP_LINE, P10], T0, held, xk(&w.f), &nt.s).is_err(), "row 1's price fires nothing");
    let rows = x.trace_without_at(&[STOP_LINE, P10], 2, T0);
    let tk = PosWithdraw::of_leg_out(SIDE_A, FEE, rows, 2, &x.legs[1]);
    let outs = Outs::read(&take_outs_of(x, SIDE_A, T0, &tk.said(), &xk(&w.f), held).expect("outputs")).expect("entries");
    let st = Statement { position: x.hash(), dispute_period: x.dispute_period, max_delay: x.t.late_daa, kind: KIND_POSITION_WITHDRAW, t0: T0, arg: tk.arg(), outs, bond: x.bond_of(SIDE_A), stater_key: xk(&w.f), held };
    let f = coin(&w.f, 4_002);
    let b = tb::bilateral_state_exit(&w.lib, &pos, &nt, &script, &st, &tk.said(), w.payer(&w.f, &f)).expect("built");
    assert_eq!(refused(&w, &b), vec![1], "KpfBiState refuses a leg out at row 1's price past the level");
    assert!(x.exit_by(SIDE_A, &[P10, STOP_LINE], T0, held, xk(&w.f), &nt.s).is_err(), "no close through a ticket of two legs");
    // Row 2 past the line: taken, leg 2 out.
    let f = coin(&w.f, 4_003);
    let (b, st2, tk2) = tb::bilateral_ticket_out(&w.lib, &pos, &nt, &script, SIDE_A, &[P10, STOP_LINE], T0, xk(&w.f), w.payer(&w.f, &f)).expect("a stranger's leg out at row 2's price");
    ok(&w, "a stranger's leg out of leg 2 fired by row 2", &b);
    assert_eq!(tk2.leg_out(), 2);
    assert_eq!(st2.position, x.hash(), "a stranger writes no time");
    // The same, shown leg 1 and the chain before it for leg 2: xn is KpfBiState's twelfth argument (after the three of
    // every object script's head).
    let mut xn1 = nt.s.xn().to_vec();
    xn1.extend_from_slice(&x.chain_before(0));
    xn1.extend_from_slice(&x.leg_bytes_at(0));
    assert_eq!(refused(&w, &with_arg(&b, 1, 11, bv(&xn1))), vec![1], "a leg shown that is not leg k: refused");
    // A ticket whose h binds leg 1's identity for k = 2.
    let id1 = exit::leg_identity(x, 1).unwrap();
    let t = x.time_of(SIDE_A).unwrap();
    let hu = blake2b(&[x.terms(), [&[0x08u8][..], &sm8(t)].concat(), x.moving()[138..147].to_vec(), id1, sm8(0).to_vec(), sm8(0).to_vec()].concat());
    let off = placed(&w, ExitNote { hu, ..nt.s }, 4_004);
    assert_eq!(off.s.on_183(x).map(|n| n.k), Some(1), "the model: the ticket's leg is leg 1, whatever k it says");
    let f = coin(&w.f, 4_005);
    let b = tb::bilateral_state_exit(&w.lib, &pos, &off, &script, &st2, &tk2.said(), w.payer(&w.f, &f)).expect("built");
    assert_eq!(refused(&w, &b), vec![1], "a ticket binding leg 1's identity is refused shown leg 2 and its row");
}

/// Section 4.5's book: A long 10 at 10 with 10 KAS against B with 20; A's ticket: stop all at 9.60, keep 5 at 10.50,
/// fee 0.2 KAS.
fn book45(w: &W, n: u32) -> (OLive<Bilateral>, OLive<ExitNote>) {
    let pos = pos_legs(w, &[(10 * SC, LONG, P10, w.market.id())], 10 * KAS, 20 * KAS, false, n);
    let nt = note(w, &pos.s, SIDE_A, 1, STOP, TAKE, 0, 5 * SC, n + 1);
    (pos, nt)
}

/// The keep of 5 at 10.50 fires at 10.53 (the line 10.52625): executed by a stranger, by the counterparty and by A's own
/// key through the note. The statement writes no time (a stranger), B's own (the counterparty), A's (A's key). At the
/// apply the stater is paid the fee and its bond, B its margin on the cut units (7.35 KAS), A keeps 15.10, both asks
/// scale to 2.50. After a stranger's part the ticket stands: its keep cuts nothing again (5 of 5), its stop closes what
/// stays; after A's own, it is dead (A's time written).
#[test]
fn a_stop_of_the_whole_and_a_keep_in_one_note() {
    let w = world();
    let script = w.script("KpfBiState");
    for (k, who) in [&w.f, &w.b, &w.a].into_iter().enumerate() {
        let n = 5_000 + 100 * k as u32;
        let (pos, nt) = book45(&w, n);
        let x = &pos.s;
        let f = coin(who, n + 2);
        let (b, st, tk) = tb::bilateral_ticket_part(&w.lib, &pos, &nt, &script, SIDE_A, &[TAKE_AT], T0, xk(who), w.payer(who, &f)).expect("the keep's part");
        let sg = ok(&w, "a part through the ticket", &b);
        if k == 0 {
            println!("a part through a ticket: {} bytes, compute mass {}, storage mass {}; the note {} sompi in and out", sg.mass.size, sg.mass.compute, sg.mass.storage, nt.value);
        }
        let nt2 = find(&w, &sg, &nt.s.hash(), nt.s, LANDED);
        assert_eq!(nt2.value, nt.value, "the note written again as it was");
        assert_eq!((tk.cut_k(), tk.cut(), tk.amount), (1, 5 * SC, FEE), "leg 1 cut to the 5 units the level keeps; the fee the amount");
        let on = x.bound_by(KIND_POSITION_WITHDRAW, SIDE_A, T0, &xk(who));
        assert_eq!(st.position, on.hash());
        let next = x.next_time(T0).unwrap();
        match k {
            0 => assert_eq!((on.a_cooldown, on.b_cooldown), (x.a_cooldown, x.b_cooldown), "a stranger writes no time"),
            1 => assert_eq!((on.a_cooldown, on.b_cooldown), (x.a_cooldown, next), "the counterparty writes its own time"),
            _ => assert_eq!((on.a_cooldown, on.b_cooldown), (next, x.b_cooldown), "the side's own key writes the side's time"),
        }
        let fb = st.outs.list().iter().filter(|o| o.key && o.to == xk(&w.b) && o.value == 735_000_000).count();
        assert_eq!(fb, 1, "B's margin on the cut units, 7.35 KAS, an entry");
        let fc = coin(&w.c, n + 3);
        let ab = tb::bilateral_apply(&w.lib, &nth(&sg, 0, st, LANDED), &w.script("KpfStmtApply"), w.payer(&w.c, &fc)).expect("an apply");
        let sa = ok(&w, "the part applied", &ab);
        let bonus = if k == 1 { 735_000_000 } else { 0 };
        assert_eq!(paid_to(&sa, &xk(who)), FEE + st.bond + bonus, "the stater: the fee and its bond (and B its margin on the cut)");
        if k != 1 {
            assert_eq!(paid_to(&sa, &xk(&w.b)), 735_000_000, "B: its margin on the cut units");
        }
        let after = on.after_of(&tk, T0).expect("the position after");
        assert_eq!((after.a_margin, after.b_margin, after.a_counter_margin, after.b_counter_margin), (1_510_000_000, 735_000_000, 250_000_000, 250_000_000), "A keeps 15.10, B 7.35, both asks 2.50");
        assert_eq!((after.legs[0].size, after.legs[0].entry), (5 * SC, TAKE_AT));
        if k == 2 {
            assert!(!nt.s.of_183(&after), "A's own execution wrote A's time: its ticket is dead, the loop places the next");
            continue;
        }
        assert!(nt.s.of_183(&after), "the ticket stands after another key's part");
        let live = find(&w, &sa, &after.hash(), after.clone(), (T0 + 700) as u64);
        let t1 = grid_after(after.b_cooldown.max(T0 + 700));
        assert!(after.part_by(SIDE_A, &[TAKE_AT + 10_000_000], t1, live.value as i64, xk(&w.f), &nt.s).is_err(), "the keep of 5 of 5 cuts nothing again");
        let f = coin(&w.f, n + 4);
        let (bx, stx, _, _) = tb::bilateral_exit(&w.lib, &live, &nt2, &script, SIDE_A, &[STOP_LINE], t1, xk(&w.f), w.payer(&w.f, &f)).expect("the stop closes what stays");
        ok(&w, "the stop of the whole after the part", &bx);
        assert_eq!(stx.position, after.hash(), "a stranger again writes no time");
    }
}

/// The part is WRONG where the other side is below its line on the whole: the book of 4.5 with B holding 10 KAS, at 10.53
/// B's due 4.7 against its line 4.7385. The model refuses the stranger's part; stated anyway (`KpfBiState` reads no line),
/// its end is answered WRONG, the position again as it was.
#[test]
fn the_part_is_wrong_where_the_other_side_is_below_its_line() {
    let w = world();
    let pos = pos_legs(&w, &[(10 * SC, LONG, P10, w.market.id())], 10 * KAS, 10 * KAS, false, 6_000);
    let nt = note(&w, &pos.s, SIDE_A, 1, STOP, TAKE, 0, 5 * SC, 6_001);
    let held = pos.value as i64;
    assert!(pos.s.part_by(SIDE_A, &[TAKE_AT], T0, held, xk(&w.f), &nt.s).is_err(), "the model refuses it");
    let tk = PosWithdraw::of_cut(SIDE_A, FEE, pos.s.trace_cut_at(&[TAKE_AT], T0, 1, 5 * SC), 1, SC, 5 * SC);
    let (sg, st) = stated(&w, &pos, &tk, &w.f, Some(&nt), 6_002);
    let live = nth(&sg, 0, st, LANDED);
    let fd = coin(&w.b, 6_003);
    let (bp, q) = tb::bilateral_point(&w.lib, &live, &w.script("KpfStmtDisputePoint"), xk(&w.b), 0, w.payer(&w.b, &fd)).expect("a dispute");
    let q = nth(&ok(&w, "B disputes the part's end", &bp), 0, q, DISPUTED);
    let fc = coin(&w.c, 6_004);
    let (ba, right) = tb::bilateral_answer_withdraw(&w.lib, &q, &pos.s, &tk, &w.script("KpfBiAnswerWithdraw"), xk(&w.c), w.payer(&w.c, &fc), None).expect("an answer");
    assert!(!right, "B below its line: WRONG");
    let sa = ok(&w, "the part answered WRONG", &ba);
    find(&w, &sa, &pos.s.hash(), pos.s.clone(), 7_000);
    let fc = coin(&w.c, 6_005);
    let (forced, _) = tb::bilateral_answer_withdraw(&w.lib, &q, &pos.s, &tk, &w.script("KpfBiAnswerWithdraw"), xk(&w.c), w.payer(&w.c, &fc), Some(true)).expect("built");
    assert!(!refused(&w, &forced).is_empty(), "RIGHT refused");
}

/// A stranger's part landed late is voided: the position as it was, nothing of the note's coins in it; the stranger's cut
/// burned (it has its bond less the ender's pay and the cut); the ticket stands and executes again (IR14-1).
#[test]
fn a_late_strangers_part_is_voided() {
    let w = world();
    let (pos, nt) = book45(&w, 7_000);
    let f = coin(&w.f, 7_002);
    let (b, st, _) = tb::bilateral_ticket_part(&w.lib, &pos, &nt, &w.script("KpfBiState"), SIDE_A, &[TAKE_AT], T0, xk(&w.f), w.payer(&w.f, &f)).expect("a part");
    let sg = ok(&w, "a stranger's part", &b);
    let nt = find(&w, &sg, &nt.s.hash(), nt.s, 6_800);
    let live = nth(&sg, 0, st, (T0 + 300) as u64);
    let fv = coin(&w.a, 7_003);
    let bv = tb::bilateral_void(&w.lib, &live, &pos.s, &w.script("KpfStmtVoid"), xk(&w.c), w.payer(&w.a, &fv)).expect("a void");
    let sv = ok(&w, "the late part voided", &bv);
    let again = find(&w, &sv, &pos.s.hash(), pos.s.clone(), 7_000);
    assert_eq!(again.value, pos.value, "the position as it was");
    let cut = (st.bond - 10_000_000) / 4;
    assert_eq!(paid_to(&sv, &xk(&w.f)), st.bond - 10_000_000 - cut, "the stranger: its bond less the ender's pay and the cut, burned; no fee");
    assert!(nt.s.of_183(&again.s), "the ticket stands");
    let f = coin(&w.f, 7_004);
    let (b, ..) = tb::bilateral_ticket_part(&w.lib, &again, &nt, &w.script("KpfBiState"), SIDE_A, &[TAKE_AT], T0 + 600, xk(&w.f), w.payer(&w.f, &f)).expect("the ticket executes again");
    ok(&w, "the part executed again after a late one voided", &b);
}

/// The ticket's `h` binds the side's own birth (A's 9 bytes at 138..147: one birth a side, docs/DESIGN-LAYOUT-W3.md 5),
/// the terms, leg k's identity (its market, scale and direction among it) and each keep, and not k: a note whose `h` is a byte
/// off in any, the rest of it true, is refused by the model and by `KpfBiState`, shown the honest part. B's birth
/// (147..156) is not bound: A's ticket stands on a position whose B birth differs, and a stranger parts through it.
#[test]
fn the_tickets_h_binds_each_field() {
    let w = world();
    let (pos, nt) = book45(&w, 8_000);
    let x = &pos.s;
    let held = pos.value as i64;
    let (st, tk) = x.part_by(SIDE_A, &[TAKE_AT], T0, held, xk(&w.f), &nt.s).expect("the honest part");
    let t = x.time_of(SIDE_A).unwrap();
    let id = exit::leg_identity(x, 1).unwrap();
    let h = |terms: Vec<u8>, mv: &[u8], id: &[u8], lo: i64, hi: i64| blake2b(&[terms, [&[0x08u8][..], &sm8(t)].concat(), mv[138..147].to_vec(), id.to_vec(), sm8(lo).to_vec(), sm8(hi).to_vec()].concat());
    assert_eq!(h(x.terms(), &x.moving(), &id, 0, 5 * SC), nt.s.hu, "the ticket's h, as the script rebuilds it: no k in it");
    let mut mv = x.moving();
    mv[140] ^= 1;
    let mut terms = x.terms();
    terms[12] ^= 1;
    let off = |i: usize| {
        let mut v = id.clone();
        v[i] ^= 1;
        v
    };
    let cases: Vec<(&str, [u8; 32])> = vec![
        ("A's birth (138..147) a byte off", h(x.terms(), &mv, &id, 0, 5 * SC)),
        ("the terms a byte off", h(terms, &x.moving(), &id, 0, 5 * SC)),
        ("leg k's market", h(x.terms(), &x.moving(), &off(5), 0, 5 * SC)),
        ("leg k's scale", h(x.terms(), &x.moving(), &off(67), 0, 5 * SC)),
        ("leg k's direction", h(x.terms(), &x.moving(), &off(85), 0, 5 * SC)),
        ("the low keep", h(x.terms(), &x.moving(), &id, 1, 5 * SC)),
        ("the high keep", h(x.terms(), &x.moving(), &id, 0, 5 * SC + 1)),
    ];
    for (i, (what, hu)) in cases.into_iter().enumerate() {
        let bad = placed(&w, ExitNote { hu, ..nt.s }, 8_010 + 10 * i as u32);
        assert!(!bad.s.of_183(x), "{what}: the model");
        let f = coin(&w.f, 8_015 + 10 * i as u32);
        let b = tb::bilateral_state_exit(&w.lib, &pos, &bad, &w.script("KpfBiState"), &st, &tk.said(), w.payer(&w.f, &f)).expect("built");
        assert_eq!(refused(&w, &b), vec![1], "{what}: KpfBiState refuses the note");
    }
    // The honest note is taken.
    let f = coin(&w.f, 8_100);
    let b = tb::bilateral_state_exit(&w.lib, &pos, &nt, &w.script("KpfBiState"), &st, &tk.said(), w.payer(&w.f, &f)).expect("built");
    ok(&w, "the honest note", &b);
    // B's birth another: A's ticket stands, and a stranger parts through it; A's birth another: dead.
    let xb = Bilateral { birth: [x.birth[0], *b"B, other"], ..x.clone() };
    assert!(xb.moving()[138..147] == x.moving()[138..147] && xb.moving()[147..156] != x.moving()[147..156]);
    assert!(nt.s.of_183(&xb), "the model: B's birth is not A's ticket's");
    let pb = OLive { s: xb.clone(), value: pos.value, id: Some(w.oid), op: op(8_200), daa: 6_000 };
    let f = coin(&w.f, 8_201);
    let (b, ..) = tb::bilateral_ticket_part(&w.lib, &pb, &nt, &w.script("KpfBiState"), SIDE_A, &[TAKE_AT], T0, xk(&w.f), w.payer(&w.f, &f)).expect("a part where B's birth differs");
    ok(&w, "a stranger's part through A's ticket, B's birth another", &b);
    let xa = Bilateral { birth: [*b"A, other", x.birth[1]], ..x.clone() };
    assert!(!nt.s.of_183(&xa), "the model: A's birth another, A's ticket is dead");
}

/// A ticket follows its position through what others do (docs/DESIGN-LAYOUT-W3.md, 4.1): it binds its leg by what the leg
/// is, not by its place, so a merge that appends the other position's legs before it (BIRTH: the merged position takes
/// the side's birth and time from the input whose time is later) leaves it firing. A's ticket on X (legs: market 1 long,
/// market 3 long), stop of the whole at 9.60 on leg 1; Y has the same terms, A's time and birth and the legs market 2
/// long, market 1 long, market 3 long (X's leg 1 now at place 2). On Y the model places the ticket at leg 2; a stranger's
/// leg out at row 2's price past the line is taken, taking that leg out alone (build OUT, docs/DESIGN-LEG-OUT.md: a stop
/// is of its own market's leg); at row 1 past the line (market 2's) it is not. A part through the keep of a ticket on X's leg 1 cuts Y's leg 2.
#[test]
fn a_ticket_follows_its_leg_to_another_place() {
    let w = world();
    let (m2, m3) = ([0xd2; 32], [0xd3; 32]);
    let x = pos_legs(&w, &[(10 * SC, LONG, P10, w.market.id()), (5 * SC, LONG, P10, m3)], 30 * KAS, 30 * KAS, true, 9_300);
    let y = pos_legs(&w, &[(4 * SC, LONG, P10, m2), (10 * SC, LONG, P10, w.market.id()), (5 * SC, LONG, P10, m3)], 30 * KAS, 30 * KAS, true, 9_310);
    assert_eq!((y.s.terms(), y.s.time_of(SIDE_A), exit::side_birth(&y.s.moving(), SIDE_A)), (x.s.terms(), x.s.time_of(SIDE_A), exit::side_birth(&x.s.moving(), SIDE_A)), "one side's terms, time and birth");
    let nt = note(&w, &x.s, SIDE_A, 1, STOP, 0, 0, 0, 9_320);
    assert_eq!(nt.s.on_183(&y.s).map(|n| n.k), Some(2), "the ticket's leg is at place 2 of Y");
    let on = OLive { s: nt.s.on_183(&y.s).unwrap(), ..nt.clone() };
    let held = y.value as i64;
    let script = w.script("KpfBiState");
    assert!(y.s.out_by(SIDE_A, &[STOP_LINE, P10, P10], T0, held, xk(&w.f), &on.s).is_err(), "row 1's price (market 2's) fires nothing");
    let f = coin(&w.f, 9_330);
    let (b, st, tk) = tb::bilateral_ticket_out(&w.lib, &y, &on, &script, SIDE_A, &[P10, STOP_LINE, P10], T0, xk(&w.f), w.payer(&w.f, &f)).expect("a stranger's leg out at row 2's price");
    ok(&w, "a stranger's leg out of Y through X's ticket, fired at its leg's new place", &b);
    assert_eq!((st.position, tk.leg_out()), (y.s.hash(), 2), "no time written; the ticket's leg alone leaves");
    // The same note shown with k = 1 on Y (market 2's leg): refused, the leg not the one it binds.
    let k1 = OLive { s: ExitNote { k: 1, ..on.s }, ..on.clone() };
    let mut xn1 = k1.s.xn().to_vec();
    xn1.extend_from_slice(&y.s.chain_before(0));
    xn1.extend_from_slice(&y.s.leg_bytes_at(0));
    assert_eq!(refused(&w, &with_arg(&b, 1, 11, bv(&xn1))), vec![1], "leg 1 shown for the ticket's leg: refused");
    // A keep: 5 of X's leg 1 at 10.50, executed on Y at row 2 by a stranger, cuts Y's leg 2 to 5.
    let nk = note(&w, &x.s, SIDE_A, 1, 0, TAKE, 0, 5 * SC, 9_340);
    let onk = OLive { s: nk.s.on_183(&y.s).unwrap(), ..nk.clone() };
    let f = coin(&w.f, 9_350);
    let (b, _, tk) = tb::bilateral_ticket_part(&w.lib, &y, &onk, &script, SIDE_A, &[P10, TAKE_AT, P10], T0, xk(&w.f), w.payer(&w.f, &f)).expect("a part of Y's leg 2");
    ok(&w, "a stranger's part of Y's leg 2 through X's ticket", &b);
    assert_eq!((tk.cut_k(), tk.cut()), (2, 5 * SC), "leg 2 cut to the keep");
}

// ---------------------------------------------------------------- sizes and stacks

/// The four scripts of the 183 form build L changes, their bytes (before: 3,418, 3,094, 2,694 and 2,978) and the deepest
/// stack each asked over this file's paths on one world (of 244; the project's budget 230).
#[test]
fn sizes_and_stacks_l() {
    let size = |n: &str| kpf_protocol::split::most_len(n);
    assert_eq!([size("KpfBiState"), size("KpfBiAnswerWithdraw"), size("KpfStmtAnswerRow"), size("KpfBiAnswerRowHoldingFee")], [2_202, 2_446, 1_646, 1_642], "build OUT (docs/DESIGN-LEG-OUT.md): KpfBiState 3,858 to 4,049, KpfBiAnswerWithdraw 3,858 to 3,948; the corrections of review IR23: KpfBiState 4,049 to 4,052, KpfBiAnswerWithdraw 3,948 to 3,964; the corrections of review IR24: KpfBiState 4,052 to 4,068, the scale said and the cut held; the corrections of review IR25: KpfBiAnswerWithdraw 3,964 to 3,972, a trace not the position's read no further; the corrections of review IR26: KpfBiState 4,068 to 4,081, what is said held to six rows");
    let w = world();
    let pos = pos_legs(&w, &[(10 * SC, LONG, P10, w.market.id()), (5 * SC, SHORT, P10, w.market.id())], 30 * KAS, 30 * KAS, false, 9_000);
    let prices = [P10 + 10_000_000, P10 - 10_000_000];
    let tk = PosWithdraw::of_cut(SIDE_A, 0, pos.s.trace_cut_at(&prices, T0, 2, SC), 2, SC, SC);
    let (sg, st) = stated(&w, &pos, &tk, &w.a, None, 9_001);
    assert!(row_answered(&w, &pos, &sg, &st, &tk, 2, 9_005));
    let (book, nt) = book45(&w, 9_100);
    let f = coin(&w.f, 9_102);
    let (b, st, tk) = tb::bilateral_ticket_part(&w.lib, &book, &nt, &w.script("KpfBiState"), SIDE_A, &[TAKE_AT], T0, xk(&w.f), w.payer(&w.f, &f)).expect("a part");
    let sg = ok(&w, "a stranger's part", &b);
    let live = nth(&sg, 0, st, LANDED);
    let fd = coin(&w.b, 9_103);
    let (bp, q) = tb::bilateral_point(&w.lib, &live, &w.script("KpfStmtDisputePoint"), xk(&w.b), 0, w.payer(&w.b, &fd)).expect("a dispute");
    let q = nth(&ok(&w, "a dispute of the part's end", &bp), 0, q, DISPUTED);
    let fc = coin(&w.c, 9_104);
    let (ba, right) = tb::bilateral_answer_withdraw(&w.lib, &q, &book.s, &tk, &w.script("KpfBiAnswerWithdraw"), xk(&w.c), w.payer(&w.c, &fc), None).expect("an answer");
    assert!(right);
    ok(&w, "the stranger's part's end answered RIGHT", &ba);
    let most = w.most.borrow();
    let mut names: Vec<_> = most.iter().collect();
    names.sort();
    for (name, d) in &names {
        println!("{name}: {} bytes; deepest stack here {d} of 244", size(name));
        assert!(**d < 230, "{name}: beyond the project's budget");
    }
    let got: Vec<(&str, usize)> = names.iter().map(|(n, d)| (n.as_str(), **d)).collect();
    // (Build OUT, docs/DESIGN-LEG-OUT.md: KpfBiState 131 to 138.)
    assert_eq!(got, vec![("KpfBiAnswerWithdraw", 54), ("KpfBiState", 40), ("KpfOfferPlaceBilateral", 20), ("KpfStmtAnswerRow", 41), ("KpfStmtDisputePoint", 22)], "the deepest stacks of these paths, pinned");
    let _ = (SIDE_B, MARGIN_MAX);
}
