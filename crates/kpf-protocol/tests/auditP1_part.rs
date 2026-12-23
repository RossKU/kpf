//! Parts on the 183 form, P1 (docs/DESIGN-PORTS-LIVE.md, 3.3 and "As built, parts on the 183 form (P1)"), at the engine
//! (`kpf_protocol::verify`), each transaction from the tool's builders, or from the model's arithmetic where a test forges
//! what no builder writes. A part is the side's own withdrawal of the whole (kind 2) that also cuts the position's one leg
//! by u of its n units: `KpfBiState` states it (the cut in `said`'s 108..116, the one leg shown in the form, the position
//! after written with the cut leg's chain and both counter margins scaled to (n - u) / n rounded up, the amount nothing or
//! a payment, and the other side's margin on the cut units paid to its key: review IR19-2), `KpfBiAnswerWithdraw`
//! answers its end (the leg shown, the floor on what stays, the asks scaled, the other side not below its line on the
//! whole leg), and `KpfStmtApply` applies it as any withdrawal, paying each entry.
//!
//! What the other side is paid (review IR19-2): its margin after the part's gain, m, keeps `cut_scaled(m, n, u)` (its
//! margin a unit, rounded up toward it) and the rest, f, is the statement's last entry, to its key, where f is 0.1 KAS
//! (`PAY_MIN`) or more and the position as it goes on keeps a note's least (0.2 KAS) of both margins; else f stays in its
//! margin. A part's piece has a least (review IR19-3): `u * 10,000 >= n g` and worth 0.2 KAS at the price stated
//! (`part_least_refusal`); below it `KpfBiState` refuses the part.
//!
//! - `a_part_then_a_close_telescopes`: a part applied (the other side paid its margin on the cut units at the apply) and
//!   a later close pay each side what a close alone pays, to the sompi, at the part's own price; at another price they
//!   differ by the cut units' move between the two prices, exactly; nothing is left over.
//! - `every_line_of_the_end_a_sompi_off_is_refused`: each number of what a part writes, a sompi or a unit off (the other
//!   side's payment too, and the part as built before IR19-2), refused by `KpfBiState`; the floor on what stays answered
//!   RIGHT at it and WRONG a sompi past it, the other verdict refused.
//! - `the_cuts_edges`: 0 (a plain withdrawal; nothing taken out refused), the least cut (n g / 10,000 = 5,000,000 base
//!   units of a 10-unit leg) and n - 1 applied, a base unit below the least, n and -1 refused.
//! - `a_lied_part_is_answered_wrong_with_the_committees_citation`: a part at a lied price disputed at its price and
//!   answered WRONG with the committee's price note; the position again.
//! - `the_counter_margins_scale_up`: exact below 2^31 units, never below the exact ceiling and never above the margin
//!   above it, at random; a leg of 5,000,000,000 units cut at the engine.
//! - `the_other_side_not_below_its_line`: a part whose price leaves the other side below its line on the whole leg is
//!   answered WRONG, although what stays would hold it.
//! - `a_part_of_any_leg_is_made`: leg 2 of two legs, or a fee leg, since the statement layout (docs/DESIGN-LAYOUT-W3.md,
//!   3.1); a cut naming a row that is not there refused by the model and by `KpfBiState`.
//! - `a_lied_part_nets_toward_a_lied_close_never_past_it`: section 3.4's numbers on the 183 form, as built.
//! - `sizes_and_stacks_p1`: the two scripts' bytes before and after, and the deepest stack each asked here (of 244).

#![allow(dead_code)]

use std::cell::RefCell;
use std::collections::HashMap;

use kaspa_consensus_core::tx::{TransactionId, TransactionOutpoint};
use kaspa_consensus_core::Hash;
use kpf_protocol::bilateral::*;
use kpf_protocol::bilateral_build as tb;
use kpf_protocol::cite;
use kpf_protocol::cmarket::CMarket;
use kpf_protocol::committee::{blake2b, sign_price, Attestation, CommitteeParams, EpochTable, Member, SignedPrice, EMPTY_TABLE};
use kpf_protocol::cross::{XLeg, XTerms, SIDE_A};
use kpf_protocol::either_build as eb;
use kpf_protocol::oracle_build::{OBuilt, OLive, OSigned};
use kpf_protocol::state::{int8, sm8};
use kpf_protocol::thin_build::{self as thb, hash_spk, Cited, LibScript, Payer};
use kpf_protocol::tx::{p2pk_spk, KeySet, KeyUtxo, MIN_FEE_RATE};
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
/// The bytes of the two scripts before parts (dcbf920).
const BEFORE: [(&str, usize); 2] = [("KpfBiState", 2_804), ("KpfBiAnswerWithdraw", 2_273)];

fn kp(seed: u8) -> Keypair {
    Keypair::from_secret_key(&Secp256k1::new(), &SecretKey::from_slice(&[seed; 32]).expect("a secret key"))
}
fn xk(k: &Keypair) -> [u8; 32] {
    k.x_only_public_key().0.serialize()
}
fn op(n: u32) -> TransactionOutpoint {
    let mut b = [0u8; 32];
    b[..4].copy_from_slice(&n.to_le_bytes());
    b[31] = 0x70;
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
    members: [Keypair; 3],
    table: OLive<EpochTable>,
    chain: RefCell<Vec<(Hash, Hash)>>,
    /// The deepest stack each script input asked, over every transaction a test ran.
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
    /// A price note of the market for `T0` whose members each signed `x`, written at `x`, accepted by a chain block: its
    /// citation.
    fn cited_at(&self, x: i64) -> Cited {
        let market = self.market.id();
        let cid = Hash::from_bytes(CID);
        let signed: Vec<SignedPrice> = self.members.iter().map(|k| sign_price(k, &cid.as_bytes(), &market, T0, x)).collect();
        let att = Attestation::collect(&self.table.s, &cid.as_bytes(), &market, T0, &signed).expect("a quorum");
        let funds = vec![fund_at(xk(&self.f), 90 + self.chain.borrow().len() as u32, 6_000)];
        let (b, note) = thb::price_write(&self.lib, &self.script("KpfPriceWrite"), (&self.table, &att), xk(&self.f), self.payer(&self.f, &funds)).expect("a price note");
        let s = b.sign(&self.keys).expect("the note's transaction");
        let v = kpf_protocol::verify::verify(&s.tx, &s.entries);
        assert!((0..s.tx.inputs.len()).all(|i| v.input_ok(i)), "the price note is written");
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
    let members = [kp(101), kp(102), kp(103)];
    let mut keys = KeySet::new();
    for k in [&a, &b, &c, &f] {
        keys.add_keypair(*k);
    }
    let cid = Hash::from_bytes(CID);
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
    W { a, b, c, f, keys, lib, scripts, oid: Hash::from_bytes([0x54; 32]), market, members, table, chain: RefCell::new(vec![]), most: RefCell::new(HashMap::new()) }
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

/// What the outputs of `sg` pay to `key`.
fn paid_to(sg: &OSigned, key: &[u8; 32]) -> i64 {
    let spk = p2pk_spk(key);
    sg.tx.outputs.iter().filter(|o| o.script_public_key == spk).map(|o| o.value as i64).sum()
}

/// A position of 183 bytes from the model's match: A long `units` at 10 KAS against B, `margin` each, its orders landed
/// at 6,000 (both times stamped with it).
fn pos_m(w: &W, units: i64, margin: i64, n: u32) -> OLive<Bilateral> {
    let t = w.tpl();
    let lo = BilateralOrder { tpl: t.hash(), owner: xk(&w.a), direction: 1, left: units, price: P10, margin, tip: 0, counter_margin: 0, margin_cap: 0, min_fill: 0, expiry: 0, fee: 0, first: 0, seed: [0; 8] };
    let sh = BilateralOrder { owner: xk(&w.b), direction: 2, ..lo };
    let m = bilateral_match(&t, &lo, lo.value(), &sh, sh.value(), units, P10).expect("the model's match");
    let x = m.position.stamped(match_stamp(6_000, 6_000));
    OLive { s: x.clone(), value: x.pot() as u64, id: Some(w.oid), op: op(n), daa: 6_000 }
}

/// A part by `side` of `u` units at `p` and `t0`, taking out `amount`; stated (its stater's key signs), as the tool builds it.
#[allow(clippy::too_many_arguments)]
fn part(w: &W, pos: &OLive<Bilateral>, side: i64, amount: i64, u: i64, p: i64, t0: i64, n: u32) -> (OSigned, Statement, PosWithdraw) {
    let who = if side == SIDE_A { &w.a } else { &w.b };
    let f = coin(who, n);
    let (b, st, tk) = tb::bilateral_part(&w.lib, pos, &w.script("KpfBiState"), side, amount, u, &[p], t0, w.payer(who, &f)).unwrap_or_else(|e| panic!("a part of {u} at {p}: {e}"));
    (ok(w, "a part stated", &b), st, tk)
}

/// A statement applied once it stood (`KpfStmtApply`): what it paid.
fn apply(w: &W, live: &OLive<Statement>, n: u32) -> OSigned {
    let f = coin(&w.c, n);
    let b = tb::bilateral_apply(&w.lib, live, &w.script("KpfStmtApply"), w.payer(&w.c, &f)).expect("an apply");
    ok(w, "a statement applied", &b)
}

/// The outputs of a withdrawal by `side` that writes `after` and pays `amount` to the side's key (none where nothing), and
/// `paid` to the other side's key (a part's payment of its margin on the cut units, review IR19-2: none where nothing).
fn outs_of(x: &Bilateral, side: i64, after: &Bilateral, value: i64, amount: i64, paid: i64) -> Outs {
    let mut l = vec![Out { key: false, to: after.hash(), value }];
    if amount != 0 {
        l.push(Out { key: true, to: x.key_of(side).unwrap(), value: amount });
    }
    if paid != 0 {
        l.push(Out { key: true, to: x.key_of(3 - side).unwrap(), value: paid });
    }
    Outs::of(&l).expect("entries")
}

/// `KpfBiState` given `st` (its outputs forged) and `said`: the inputs that refuse it.
fn state_refused(w: &W, pos: &OLive<Bilateral>, st: &Statement, said: &[u8], n: u32) -> Vec<usize> {
    let who = if st.stater_key == xk(&w.a) { &w.a } else { &w.b };
    let f = coin(who, n);
    let b = tb::bilateral_state(&w.lib, pos, &w.script("KpfBiState"), st, said, w.payer(who, &f)).expect("built");
    refused(w, &b)
}

/// The next grid time at or after `t`.
fn grid_after(t: i64) -> i64 {
    (t + 99) / 100 * 100
}

// ---------------------------------------------------------------- a part, then a close

/// A part applied and then a close telescope against a close alone, to the sompi (3.3: the piece leaves at the new entry,
/// so its own gain is nothing; what moves is what the mark moves, and, review IR19-2, the other side's margin on the cut
/// units). A long 10 at 10 against B, 10 KAS each; A cuts 4 units at 10.20 and takes out all above its floor on the 6 that
/// stay; B's margin after A's gain, 8 KAS, keeps its share of the 6 units, ceil(8 x 6/10) = 4.8 KAS, and the 3.2 KAS on
/// the cut units are paid to B's key at the apply (the statement's third entry). Then A closes at 10.20 (each side paid,
/// over the part and the close, what a close alone at 10.20 pays) and, on a second position, at 10.50 (A paid less than a
/// close alone by exactly what the 4 cut units would have gained from 10.20 to 10.50, B more by as much). Nothing is left
/// in either.
#[test]
fn a_part_then_a_close_telescopes() {
    a_part_then_a_close_telescopes_in(&world());
}

fn a_part_then_a_close_telescopes_in(w: &W) {
    let (n, u, p1) = (10 * SC, 4 * SC, px(1_020));
    for (k, p2) in [p1, px(1_050)].into_iter().enumerate() {
        let k = 100 + 40 * k as u32;
        let pos = pos_m(w, n, 10 * KAS, k);
        assert_eq!((pos.s.a_counter_margin, pos.s.b_counter_margin), (5 * KAS, 5 * KAS), "the match's counter margins: 5 % of 100 KAS");
        let amount = pos.s.take_max_cut_at(SIDE_A, &[p1], T0, 1, u);
        // A's due at 10.20 is 12 KAS; its floor on 6 units at 10.20 is 5.5 % of 61.2 KAS, 3.366 KAS, above B's ask of 5 KAS
        // scaled to 6/10, 3 KAS.
        assert_eq!(amount, 12 * KAS - 336_600_000, "all above A's floor on what stays");
        let (sg, st, tk) = part(w, &pos, SIDE_A, amount, u, p1, T0, k + 1);
        assert_eq!(tk.cut(), u, "the cut is said");
        // B's margin after A's gain of 2 KAS is 8 KAS: it keeps cut_scaled(8, 10, 4) = 4.8 KAS and is paid 3.2 KAS (above
        // 0.1 KAS, within what the position as it goes on holds above a note's least: 3.366 + 8 - 0.2).
        let f = 32 * KAS / 10;
        assert_eq!((part_paid(8 * KAS, n, u), pos.s.part_pays(SIDE_A, amount, 1, u, &tk.rows)), (f, f), "B's margin on the cut units");
        assert_eq!(st.outs.list().len(), 3, "the position as it goes on, the amount to A, and B's margin on the cut units to B");
        assert_eq!(st.outs.list()[2], Out { key: true, to: xk(&w.b), value: f }, "the last entry: f to B's key");
        let live = nth(&sg, 0, st.clone(), LANDED);
        let sa = apply(w, &live, k + 2);
        if k == 100 {
            println!("a part's statement: {} bytes, fee {} sompi; its apply: {} bytes, fee {} sompi", sg.mass.size, sg.fee, sa.mass.size, sa.fee);
        }
        assert_eq!(paid_to(&sa, &xk(&w.a)), amount + st.bond, "A: the amount and its bond");
        assert_eq!(paid_to(&sa, &xk(&w.b)), f, "B: its margin on the cut units, at the part's apply");
        let on = pos.s.bound(KIND_POSITION_WITHDRAW, SIDE_A, T0);
        let after = on.after_of(&tk, T0).expect("the position after the part");
        assert_eq!(after.legs[0].size, n - u, "the leg keeps n - u units");
        assert_eq!(after.legs[0].entry, p1, "entered again at the price");
        assert_eq!((after.a_counter_margin, after.b_counter_margin), (3 * KAS, 3 * KAS), "both counter margins scaled to 6/10");
        assert_eq!((after.a_margin, after.b_margin), (12 * KAS - amount, 8 * KAS - f), "A's gain settled and its amount out; B keeps its share, 4.8 KAS");
        assert_eq!(after.b_cooldown, pos.s.b_cooldown, "B's time as it was: EXIT-ONE's (D) retired (docs/DESIGN-LAYOUT-W3.md, 4.1), its ticket stands");
        assert_eq!(after.a_cooldown, pos.s.next_time(T0).unwrap(), "A's time written: its own ticket ends");
        let cut = find(w, &sa, &after.hash(), after.clone(), (T0 + 700) as u64);
        assert_eq!(cut.value as i64, 20 * KAS - amount - f, "the position holds the pot less the amount and B's payment");
        // A closes at its next time.
        let t2 = grid_after(after.a_cooldown);
        let fa = coin(&w.a, k + 3);
        let (bc, sc, _, e1) = tb::bilateral_close(&w.lib, &cut, &w.script("KpfBiState"), SIDE_A, &[p2], t2, w.payer(&w.a, &fa)).expect("A's close of what stays");
        let sg2 = ok(w, "the close of what stays", &bc);
        if k == 100 {
            println!("the close of what stays: {} bytes, fee {} sompi", sg2.mass.size, sg2.fee);
        }
        let live2 = nth(&sg2, 0, sc.clone(), (t2 + 10) as u64);
        let sa2 = apply(w, &live2, k + 4);
        assert_eq!(paid_to(&sa2, &xk(&w.a)), e1.pay_a + sc.bond, "A: its due and its bond");
        assert_eq!(paid_to(&sa2, &xk(&w.b)), e1.pay_b, "B: its due");
        // A close alone at p2.
        let (_, _, e0) = pos.s.leave(SIDE_A, &[p2], t2, pos.value as i64).expect("a close alone");
        let l = pos.s.legs[0];
        let wn = |m: i64, x: i64| worth(m, x, l.scale);
        let moved = (wn(n, p1) - wn(n - u, p1)) - (wn(n, p2) - wn(n - u, p2));
        assert_eq!(amount + e1.pay_a, e0.pay_a + moved, "A: the part and the close, against a close alone, to the sompi");
        assert_eq!(f + e1.pay_b, e0.pay_b - moved, "B likewise: what the part paid it and the close");
        assert_eq!(amount + f + e1.pay_a + e1.pay_b + e1.to_applier, 20 * KAS, "nothing left over");
        if p2 == p1 {
            assert_eq!(moved, 0, "at the part's own price: a close alone, to the sompi");
        } else {
            assert_eq!(moved, -120_000_000, "4 units from 10.20 to 10.50: 1.2 KAS");
        }
        println!("a part of 4 at 10.20 then a close at {}: A {} + {} sompi, a close alone {}; B {} + {}, alone {}", p2, amount, e1.pay_a, e0.pay_a, f, e1.pay_b, e0.pay_b);
    }
}

// ---------------------------------------------------------------- every line a sompi off

/// Each number of what a part writes, a sompi or a unit off, is refused by `KpfBiState` (review T29-6: a withdrawal's
/// outputs are those its end holds it to): either margin, either counter margin (and both unscaled), the leg's units and
/// entry (and the leg uncut), the value the position holds, the amount paid, and what B is paid of its margin on the cut
/// units (review IR19-2: A cuts 4 of 10 at 10.20 taking out 1 KAS; B's margin after A's gain, 8 KAS, keeps 4.8 and is
/// paid 3.2 KAS, the third entry): a sompi more or less, not paid (the part as built before IR19-2), or paid to A's key.
/// The floor on what stays: the amount at it is answered RIGHT at point 0, a sompi past it WRONG (`KpfBiState` takes both:
/// it does not read the floor), each other verdict refused.
#[test]
fn every_line_of_the_end_a_sompi_off_is_refused() {
    every_line_of_the_end_a_sompi_off_is_refused_in(&world());
}

fn every_line_of_the_end_a_sompi_off_is_refused_in(w: &W) {
    let (n, u, p1) = (10 * SC, 4 * SC, px(1_020));
    let pos = pos_m(w, n, 10 * KAS, 200);
    let held = pos.value as i64;
    let amount = KAS;
    let (st, tk) = pos.s.take_cut(SIDE_A, amount, 1, u, &[p1], T0, held).expect("a part");
    let on = pos.s.bound(KIND_POSITION_WITHDRAW, SIDE_A, T0);
    let after = on.after_of(&tk, T0).unwrap();
    // B's margin after A's gain of 2 KAS: 8 KAS, of which it keeps ceil(8 x 6/10) = 4.8; 3.2 KAS paid to it.
    let paid = 32 * KAS / 10;
    assert_eq!(after.b_margin, 8 * KAS - paid, "B keeps its share of what stays");
    assert_eq!(st.outs, outs_of(&pos.s, SIDE_A, &after, held - amount - paid, amount, paid), "the model's outputs: the position, A's amount, B's payment");
    assert!(state_refused(w, &pos, &st, &tk.said(), 201).is_empty(), "the part as built is taken");
    let mut forged: Vec<(&str, Outs)> = vec![];
    let with = |f: &dyn Fn(&mut Bilateral)| {
        let mut y = after.clone();
        f(&mut y);
        outs_of(&pos.s, SIDE_A, &y, held - amount - paid, amount, paid)
    };
    forged.push(("A's margin a sompi more", with(&|y| y.a_margin += 1)));
    forged.push(("A's margin a sompi less", with(&|y| y.a_margin -= 1)));
    forged.push(("B's margin a sompi more", with(&|y| y.b_margin += 1)));
    forged.push(("B's margin a sompi less", with(&|y| y.b_margin -= 1)));
    forged.push(("A's ask a sompi more", with(&|y| y.a_counter_margin += 1)));
    forged.push(("A's ask a sompi less", with(&|y| y.a_counter_margin -= 1)));
    forged.push(("B's ask a sompi more", with(&|y| y.b_counter_margin += 1)));
    forged.push(("B's ask a sompi less", with(&|y| y.b_counter_margin -= 1)));
    forged.push(("both asks unscaled", with(&|y| (y.a_counter_margin, y.b_counter_margin) = (5 * KAS, 5 * KAS))));
    forged.push(("the leg a unit more", with(&|y| y.legs[0].size += 1)));
    forged.push(("the leg a unit less", with(&|y| y.legs[0].size -= 1)));
    forged.push(("the leg uncut", with(&|y| y.legs[0].size = n)));
    forged.push(("the entry a sompi more", with(&|y| y.legs[0].entry += 1)));
    forged.push(("the entry a sompi less", with(&|y| y.legs[0].entry -= 1)));
    forged.push(("B's time raised (EXIT-ONE's (D), retired)", with(&|y| y.b_cooldown = raised_time(pos.s.b_cooldown, T0))));
    forged.push(("the position holding a sompi more", outs_of(&pos.s, SIDE_A, &after, held - amount - paid + 1, amount, paid)));
    forged.push(("the position holding a sompi less", outs_of(&pos.s, SIDE_A, &after, held - amount - paid - 1, amount, paid)));
    forged.push(("the amount paid a sompi more", outs_of(&pos.s, SIDE_A, &after, held - amount - paid, amount + 1, paid)));
    forged.push(("the amount paid a sompi less", outs_of(&pos.s, SIDE_A, &after, held - amount - paid, amount - 1, paid)));
    forged.push(("the amount not paid", outs_of(&pos.s, SIDE_A, &after, held - amount - paid, 0, paid)));
    // B's payment (review IR19-2), each keeping the sum.
    forged.push(("B paid a sompi more, the position a sompi less", outs_of(&pos.s, SIDE_A, &after, held - amount - paid - 1, amount, paid + 1)));
    forged.push(("B paid a sompi less, the position a sompi more", outs_of(&pos.s, SIDE_A, &after, held - amount - paid + 1, amount, paid - 1)));
    forged.push(("B paid nothing, its margin kept whole (the part as built before IR19-2)", outs_of(&pos.s, SIDE_A, &Bilateral { b_margin: after.b_margin + paid, ..after.clone() }, held - amount, amount, 0)));
    let to_a = Outs::of(&[Out { key: false, to: after.hash(), value: held - amount - paid }, Out { key: true, to: xk(&w.a), value: amount }, Out { key: true, to: xk(&w.a), value: paid }]).expect("entries");
    forged.push(("B's payment to A's key", to_a));
    for (i, (what, o)) in forged.iter().enumerate() {
        let f = Statement { outs: *o, ..st };
        assert!(change_refusal(&pos.s, KIND_POSITION_WITHDRAW, T0, &tk.said(), &o.bytes(), &xk(&w.a), held).is_some(), "{what}: the model refuses it");
        assert_eq!(state_refused(w, &pos, &f, &tk.said(), 210 + i as u32), vec![1], "{what}: KpfBiState refuses it");
    }
    // The floor on what stays: all above it, and a sompi more.
    let most = pos.s.take_max_cut_at(SIDE_A, &[p1], T0, 1, u);
    for (k, (amt, want)) in [(most, true), (most + 1, false)].into_iter().enumerate() {
        let k = 240 + 10 * k as u32;
        let tk = PosWithdraw::of_cut(SIDE_A, amt, pos.s.trace_cut_at(&[p1], T0, 1, u), 1, SC, u);
        let outs = Outs::read(&take_outs_of(&pos.s, SIDE_A, T0, &tk.said(), &xk(&w.a), held).expect("KpfBiState's outputs")).expect("entries");
        let st = Statement { position: on.hash(), dispute_period: pos.s.dispute_period, max_delay: pos.s.t.late_daa, kind: KIND_POSITION_WITHDRAW, t0: T0, arg: tk.arg(), outs, bond: pos.s.bond_of(SIDE_A), stater_key: xk(&w.a), held };
        assert!(change_refusal(&pos.s, KIND_POSITION_WITHDRAW, T0, &tk.said(), &outs.bytes(), &xk(&w.a), held).is_none(), "KpfBiState's rule takes it");
        assert_eq!(on.end_right(KIND_POSITION_WITHDRAW, &tk, &xk(&w.a), &outs, held), want, "the model's verdict of {amt}");
        let f = coin(&w.a, k);
        let b = tb::bilateral_state(&w.lib, &pos, &w.script("KpfBiState"), &st, &tk.said(), w.payer(&w.a, &f)).expect("built");
        let live = nth(&ok(w, "a part at its floor, or a sompi past it", &b), 0, st, LANDED);
        let fd = coin(&w.b, k + 1);
        let (bp, q) = tb::bilateral_point(&w.lib, &live, &w.script("KpfStmtDisputePoint"), xk(&w.b), 0, w.payer(&w.b, &fd)).expect("a dispute");
        let q = nth(&ok(w, "B disputes its end", &bp), 0, q, DISPUTED);
        let fc = coin(&w.c, k + 2);
        let (ba, right) = tb::bilateral_answer_withdraw(&w.lib, &q, &on, &tk, &w.script("KpfBiAnswerWithdraw"), xk(&w.c), w.payer(&w.c, &fc), None).expect("an answer");
        assert_eq!(right, want);
        let sa = ok(w, if want { "point 0 of a part answered RIGHT" } else { "point 0 of a part answered WRONG" }, &ba);
        if !want {
            find(w, &sa, &on.hash(), on.clone(), 7_000);
        }
        let fc = coin(&w.c, k + 3);
        let (forced, _) = tb::bilateral_answer_withdraw(&w.lib, &q, &on, &tk, &w.script("KpfBiAnswerWithdraw"), xk(&w.c), w.payer(&w.c, &fc), Some(!want)).expect("built");
        assert!(!refused(w, &forced).is_empty(), "the other verdict is refused");
        // The answer is shown the root, of a part as of a withdrawal with no cut: no statement shows a leg
        // (docs/DESIGN-LAYOUT-W3.md, 3.1).
        assert_eq!(on.root_shown(&tk), on.legs_root().to_vec());
        assert_eq!(on.root_shown(&PosWithdraw { leave: None, ..tk.clone() }), on.legs_root().to_vec());
    }
}

// ---------------------------------------------------------------- the cut's edges

/// The cut's edges: 0 is a plain withdrawal (and nothing taken out with it is refused); the least cut and n - 1 units are
/// applied; a base unit below the least, n units (a close) and -1 are refused by the model and by `KpfBiState`.
///
/// The least (review IR19-3): `u * 10,000 >= n g`, here 10^9 x 50 / 10,000 = 5,000,000 base units (0.05 of a unit),
/// worth 0.51 KAS at 10.20, above the least worth of a piece, 0.2 KAS (which alone would ask 1,960,785). So
/// 5,000,000 is applied (B's margin on it, 8 - ceil(8 x 0.995) = 0.04 KAS, is below a payment: it stays, the position
/// the one entry) and 4,999,999 refused; one base unit, the edge before the least, is refused with it. n - 1 is applied:
/// B's 8 KAS keep ceil(8 KAS / 10^9) = 1 sompi and 7.99999999 KAS are paid to B at the apply (the position's 20 KAS less
/// that keep 12.00000001 KAS, above a note's least, so nothing caps it).
#[test]
fn the_cuts_edges() {
    the_cuts_edges_in(&world());
}

fn the_cuts_edges_in(w: &W) {
    let (n, p1) = (10 * SC, px(1_020));
    let least = n * terms().g_bps / 10_000;
    assert_eq!(least, 5_000_000, "the least cut of a 10-unit leg at the tolerance of 50 bp");
    let pos = pos_m(w, n, 10 * KAS, 300);
    let held = pos.value as i64;
    // The least in the model: the tolerance's share, and (at a lower price) the piece's worth of 0.2 KAS.
    let l = pos.s.legs[0];
    assert!(part_least_refusal(&l, least, p1, terms().g_bps).is_none() && part_least_refusal(&l, least - 1, p1, terms().g_bps).is_some());
    assert_eq!(worth(least, px(200), l.scale), PART_LEAST / 2, "at 2 KAS a unit the least share is worth 0.1 KAS");
    assert!(part_least_refusal(&l, 2 * least - 1, px(200), terms().g_bps).is_some() && part_least_refusal(&l, 2 * least, px(200), terms().g_bps).is_none(), "there the least is the 0.2 KAS piece: 10,000,000 base units");
    // u = 0: a withdrawal as built; nothing out with no cut, refused.
    let (st0, tk0) = pos.s.take_cut(SIDE_A, KAS, 0, 0, &[p1], T0, held).expect("a plain withdrawal");
    assert_eq!((tk0.cut(), tk0.leave), (0, None), "no cut is said");
    assert_eq!(pos.s.take(SIDE_A, KAS, &[p1], T0, held).unwrap().0, st0, "take is take_cut with no cut");
    assert!(state_refused(w, &pos, &st0, &tk0.said(), 301).is_empty(), "a plain withdrawal is taken");
    assert!(pos.s.take_cut(SIDE_A, 0, 0, 0, &[p1], T0, held).is_err(), "nothing out and no cut: refused by the model");
    let on = pos.s.bound(KIND_POSITION_WITHDRAW, SIDE_A, T0);
    let tkz = PosWithdraw::of_cut(SIDE_A, 0, pos.s.trace_at(&[p1], T0), 0, 0, 0);
    let after = on.took_at(SIDE_A, 0, &tkz.rows, T0).unwrap();
    let stz = Statement { arg: tkz.arg(), outs: outs_of(&pos.s, SIDE_A, &after, held, 0, 0), ..st0 };
    assert_eq!(state_refused(w, &pos, &stz, &tkz.said(), 302), vec![1], "KpfBiState refuses a withdrawal of nothing with no cut");
    // u = the least and u = n - 1, nothing taken out: applied.
    for (k, u) in [least, n - 1].into_iter().enumerate() {
        let k = 310 + 10 * k as u32;
        let pos = pos_m(w, n, 10 * KAS, k);
        let (sg, st, tk) = part(w, &pos, SIDE_A, 0, u, p1, T0, k + 1);
        // B's margin after A's gain is 8 KAS; what it is paid of it on the cut, by the notional that stays
        // (docs/DESIGN-LAYOUT-W3.md, 3.1): of n - 1 units, N 102 KAS and w a sompi short of it (quoteAt rounds the piece
        // down), so 11 sompi stay; above 2^31 sompi, N and N - w are divided by 5 first, N - w up to 3: B keeps 2 sompi
        // (1 by units before the layout).
        let (nw, ww) = (worth(n, p1, SC), worth(u, p1, SC));
        let f = if u == least { 0 } else { 8 * KAS - 2 };
        assert_eq!(f, part_paid(8 * KAS, nw, ww), "B's margin on the cut: below 0.1 KAS it stays");
        assert_eq!(st.outs.list().len(), if f == 0 { 1 } else { 2 }, "nothing taken out: the position, and B's payment where there is one");
        let sa = apply(w, &nth(&sg, 0, st.clone(), LANDED), k + 2);
        assert_eq!(paid_to(&sa, &xk(&w.a)), st.bond, "A: its bond alone");
        assert_eq!(paid_to(&sa, &xk(&w.b)), f, "B: its margin on the cut units");
        let after = pos.s.bound(KIND_POSITION_WITHDRAW, SIDE_A, T0).after_of(&tk, T0).unwrap();
        assert_eq!(after.legs[0].size, n - u);
        let want = cut_scaled(5 * KAS, nw, ww);
        assert_eq!((after.a_counter_margin, after.b_counter_margin), (want, want));
        assert_eq!(want, if u == least { 497_500_000 } else { 1 }, "the least leaves 99.5 % of the ask (4.975 KAS); n - 1 leaves 1 sompi");
        assert_eq!((after.a_margin, after.b_margin), (12 * KAS, 8 * KAS - f), "A's gain settled, nothing out; B keeps its share");
        find(w, &sa, &after.hash(), after, 7_200);
    }
    // A base unit below the least, and one base unit: refused by the model; stated with the outputs `KpfBiState` would
    // write of them, refused by it (the least, alone).
    for (k, u) in [least - 1, 1].into_iter().enumerate() {
        let k = 330 + k as u32;
        let e = pos.s.take_cut(SIDE_A, 0, 1, u, &[p1], T0, held).expect_err("below the least");
        assert!(e.to_string().contains("IR19-3"), "{u}: {e}");
        let tk = PosWithdraw::of_cut(SIDE_A, 0, pos.s.trace_cut_at(&[p1], T0, 1, u), 1, SC, u);
        let outs = Outs::read(&take_outs_of(&pos.s, SIDE_A, T0, &tk.said(), &xk(&w.a), held).expect("KpfBiState's outputs")).expect("entries");
        let st = Statement { arg: tk.arg(), outs, ..st0 };
        assert!(change_refusal(&pos.s, KIND_POSITION_WITHDRAW, T0, &tk.said(), &outs.bytes(), &xk(&w.a), held).is_some_and(|why| why.contains("IR19-3")), "{u}: the model's rule");
        assert_eq!(state_refused(w, &pos, &st, &tk.said(), k), vec![1], "{u}: KpfBiState refuses a part below the least");
    }
    // u = n and u = -1: refused by the model. The would-be outputs (the leg of 0 or n + 1 units) are forged from the
    // arithmetic, the asks unscaled, and refused. (Stated with `KpfBiState`'s own outputs, row 1's answer holds a cut to
    // 1 to n - 1 units: auditL_layout.rs.)
    for (k, u) in [n, -1].into_iter().enumerate() {
        let k = 340 + k as u32;
        assert!(pos.s.take_cut(SIDE_A, KAS, 1, u, &[p1], T0, held).is_err(), "{u}: refused by the model");
        let tk = PosWithdraw::of_cut(SIDE_A, KAS, pos.s.trace_cut_at(&[p1], T0, 1, u), 1, SC, u);
        let mut y = on.took_at(SIDE_A, KAS, &tk.rows, T0).unwrap();
        y.legs[0].size = n - u;
        let st = Statement { arg: tk.arg(), outs: outs_of(&pos.s, SIDE_A, &y, held - KAS, KAS, 0), ..st0 };
        assert!(change_refusal(&pos.s, KIND_POSITION_WITHDRAW, T0, &tk.said(), &st.outs.bytes(), &xk(&w.a), held).is_some());
        assert_eq!(state_refused(w, &pos, &st, &tk.said(), k), vec![1], "{u}: KpfBiState refuses it");
    }
}

// ---------------------------------------------------------------- a lied part

/// A part at a lied price (A states 10.50, the committee's 10) is disputed at its price and answered WRONG with the
/// committee's price note (`KpfBiAnswerPrice`): the position again, its stater's time written; the other verdict refused.
#[test]
fn a_lied_part_is_answered_wrong_with_the_committees_citation() {
    a_lied_part_is_answered_wrong_with_the_committees_citation_in(&world());
}

fn a_lied_part_is_answered_wrong_with_the_committees_citation_in(w: &W) {
    let (n, u, lie) = (10 * SC, 5 * SC, px(1_050));
    let pos = pos_m(w, n, 10 * KAS, 400);
    let amount = pos.s.take_max_cut_at(SIDE_A, &[lie], T0, 1, u);
    let (sg, st, tk) = part(w, &pos, SIDE_A, amount, u, lie, T0, 401);
    let live = nth(&sg, 0, st.clone(), LANDED);
    let on = pos.s.bound(KIND_POSITION_WITHDRAW, SIDE_A, T0);
    let point = on.wrong_point_at(KIND_POSITION_WITHDRAW, &tk, &st.stater_key, &st.outs, st.held, &[P10], T0).expect("a lie at 10.50 against 10");
    assert_eq!(point, 2, "its end and its row are right at the prices it states: the price is wrong");
    let fd = coin(&w.b, 402);
    let (bp, q) = tb::bilateral_point(&w.lib, &live, &w.script("KpfStmtDisputePoint"), xk(&w.b), point, w.payer(&w.b, &fd)).expect("a dispute");
    let q = nth(&ok(w, "B disputes the part's price", &bp), 0, q, DISPUTED);
    let cited = w.cited_at(P10);
    let fc = coin(&w.c, 403);
    let (ba, right) = tb::bilateral_answer_price(&w.lib, &q, &on, &tk, &w.script("KpfBiAnswerPrice"), (&w.script("KpfPriceCite"), &cited), xk(&w.c), w.payer(&w.c, &fc), None).expect("an answer");
    assert!(!right, "the committee's 10 against the part's 10.50: WRONG");
    let sa = ok(w, "a lied part answered WRONG with the citation", &ba);
    let again = find(w, &sa, &on.hash(), on.clone(), 7_000);
    assert_eq!(again.s.legs[0].size, n, "the leg uncut: the part does not stand");
    assert_eq!(paid_to(&sa, &xk(&w.b)), st.bond, "B: its bond back");
    let fc = coin(&w.c, 404);
    let (forced, _) = tb::bilateral_answer_price(&w.lib, &q, &on, &tk, &w.script("KpfBiAnswerPrice"), (&w.script("KpfPriceCite"), &cited), xk(&w.c), w.payer(&w.c, &fc), Some(true)).expect("built");
    assert!(!refused(w, &forced).is_empty(), "RIGHT of it is refused");
}

// ---------------------------------------------------------------- the counter margins

/// Both counter margins scale to (n - u) / n rounded up: exact below 2^31 units; above it never below the exact ceiling
/// and never above the margin, at random (100,000 draws). At the engine: a leg of 5,000,000,000 units (50 at a scale of
/// 10^8) cut by 1,234,567,891 units, the scaled asks on chain the model's.
#[test]
fn the_counter_margins_scale_up() {
    the_counter_margins_scale_up_in(&world());
}

fn the_counter_margins_scale_up_in(w: &W) {
    let exact = |c: i64, n: i64, u: i64| -> i64 {
        let (c, n, m) = (c as i128, n as i128, (n - u) as i128);
        ((c * m + n - 1) / n) as i64
    };
    let mut s: u64 = 0x9e37_79b9_7f4a_7c15;
    let mut next = || {
        s ^= s << 13;
        s ^= s >> 7;
        s ^= s << 17;
        s
    };
    let (mut over, mut most_over) = (0u64, 0i64);
    for _ in 0..100_000 {
        let n = 2 + (next() % (1u64 << (2 + next() % 59))) as i64;
        let u = 1 + (next() % (n as u64 - 1)) as i64;
        let c = (next() % (1u64 << (next() % 61))) as i64;
        let (got, want) = (cut_scaled(c, n, u), exact(c, n, u));
        assert!(got >= want && got <= c, "c {c}, n {n}, u {u}: {got} against the exact {want}");
        if n < CUT_SPLIT {
            assert_eq!(got, want, "below 2^31 units: exact");
        } else {
            // (n / k is 2^30 or more, so the ratio is high by 2 / 2^30 at the most: a part in 2^29 of the margin.)
            assert!(got - want <= c / (1 << 29) + 1, "c {c}, n {n}, u {u}: {got} against {want}");
            if got > want {
                over += 1;
                most_over = most_over.max(got - want);
            }
        }
    }
    println!("counter margins above 2^31 units: {over} of the draws above the exact ceiling, by {most_over} sompi at the most (a part in 2^29 of the margin at the most)");
    // At the engine.
    // (An order is of 2,000,000,000 units at the most; a leg this size is two legs combined by a net, KpfBiNet.)
    let (n, u, p1) = (50 * SC, 1_234_567_891, px(1_010));
    let mut big = pos_m(w, 10 * SC, 60 * KAS, 500).s;
    big.legs[0].size = n;
    (big.a_counter_margin, big.b_counter_margin) = (25 * KAS, 25 * KAS);
    big.check().expect("a position of one leg of 50 units");
    let pos = OLive { s: big.clone(), value: big.pot() as u64, id: Some(w.oid), op: op(500), daa: 6_000 };
    let (sg, st, tk) = part(w, &pos, SIDE_A, 0, u, p1, T0, 501);
    let sa = apply(w, &nth(&sg, 0, st, LANDED), 502);
    let after = pos.s.bound(KIND_POSITION_WITHDRAW, SIDE_A, T0).after_of(&tk, T0).unwrap();
    find(w, &sa, &after.hash(), after.clone(), 7_200);
    assert!(after.a_counter_margin >= exact(25 * KAS, n, u) && after.a_counter_margin <= 25 * KAS);
    println!("50 units cut by {u}: the asks {} (exact ceiling {})", after.a_counter_margin, exact(25 * KAS, n, u));
}

// ---------------------------------------------------------------- the other side's line

/// The other side not below its line (as built: on the whole leg, at the price stated). A long 10 at 10 against B, 10 KAS
/// each: at 10.53 B's due is 4.7 KAS, below 4.5 % of 105.3 KAS (4.7385), though above it on the 6 units a cut of 4
/// leaves (2.8431). A part there is refused by the model, stated anyway (`KpfBiState` takes it: it reads no line), and its
/// end answered WRONG; RIGHT refused. At 10.52 (B's due 4.8, its line 4.734) the same part is answered RIGHT.
#[test]
fn the_other_side_not_below_its_line() {
    the_other_side_not_below_its_line_in(&world());
}

fn the_other_side_not_below_its_line_in(w: &W) {
    let (n, u) = (10 * SC, 4 * SC);
    for (k, (p, want)) in [(px(1_053), false), (px(1_052), true)].into_iter().enumerate() {
        let k = 600 + 10 * k as u32;
        let pos = pos_m(w, n, 10 * KAS, k);
        let held = pos.value as i64;
        let on = pos.s.bound(KIND_POSITION_WITHDRAW, SIDE_A, T0);
        let tk = PosWithdraw::of_cut(SIDE_A, KAS, pos.s.trace_cut_at(&[p], T0, 1, u), 1, SC, u);
        assert_eq!(on.leaves_liquidated(SIDE_A, tk.rows.last().unwrap()), !want);
        assert_eq!(pos.s.take_cut(SIDE_A, KAS, 1, u, &[p], T0, held).is_ok(), want, "the model makes it where B stands at its line");
        let outs = Outs::read(&take_outs_of(&pos.s, SIDE_A, T0, &tk.said(), &xk(&w.a), held).unwrap()).unwrap();
        let st = Statement { position: on.hash(), dispute_period: pos.s.dispute_period, max_delay: pos.s.t.late_daa, kind: KIND_POSITION_WITHDRAW, t0: T0, arg: tk.arg(), outs, bond: pos.s.bond_of(SIDE_A), stater_key: xk(&w.a), held };
        let f = coin(&w.a, k + 1);
        let b = tb::bilateral_state(&w.lib, &pos, &w.script("KpfBiState"), &st, &tk.said(), w.payer(&w.a, &f)).expect("built");
        let live = nth(&ok(w, "a part at B's line, or past it", &b), 0, st, LANDED);
        let fd = coin(&w.b, k + 2);
        let (bp, q) = tb::bilateral_point(&w.lib, &live, &w.script("KpfStmtDisputePoint"), xk(&w.b), 0, w.payer(&w.b, &fd)).expect("a dispute");
        let q = nth(&ok(w, "B disputes the part's end", &bp), 0, q, DISPUTED);
        let fc = coin(&w.c, k + 3);
        let (ba, right) = tb::bilateral_answer_withdraw(&w.lib, &q, &on, &tk, &w.script("KpfBiAnswerWithdraw"), xk(&w.c), w.payer(&w.c, &fc), None).expect("an answer");
        assert_eq!(right, want, "at {p}");
        ok(w, "the part's end answered", &ba);
        let fc = coin(&w.c, k + 4);
        let (forced, _) = tb::bilateral_answer_withdraw(&w.lib, &q, &on, &tk, &w.script("KpfBiAnswerWithdraw"), xk(&w.c), w.payer(&w.c, &fc), Some(!want)).expect("built");
        assert!(!refused(w, &forced).is_empty(), "the other verdict is refused");
    }
}

// ---------------------------------------------------------------- no one leg

/// Since the statement layout (docs/DESIGN-LAYOUT-W3.md, 3.1) a part cuts any leg k, the cut written in row k's second
/// chain, and no statement shows a leg: a part of leg 2 of two legs, and of a leg with a holding fee, is made by the model
/// and taken by `KpfBiState` (the form is the root, 122 bytes); a cut naming a third leg of two is refused by both.
/// (Their ends and rows at the engine: auditL_layout.rs.)
#[test]
fn a_part_of_any_leg_is_made() {
    let w = world();
    let pos = pos_m(&w, 10 * SC, 10 * KAS, 700);
    let mut two = pos.s.clone();
    two.legs.push(XLeg { size: 2 * SC, dir: kpf_protocol::state::SHORT, entry: px(990), ..two.legs[0] });
    two.count += 1;
    two.check().expect("a position of two legs");
    let two = OLive { s: two.clone(), value: two.pot() as u64, id: Some(w.oid), op: op(701), daa: 6_000 };
    let held = two.value as i64;
    let prices = [px(1_020), px(1_020)];
    let (st, tk) = two.s.take_cut(SIDE_A, KAS, 2, SC, &prices, T0, held).expect("a part of leg 2 of two");
    assert_eq!((tk.cut_k(), tk.cut_scale(), tk.cut()), (2, SC, SC), "leg 2, its scale and the cut said");
    assert_eq!(two.s.form_for(KIND_POSITION_WITHDRAW, &tk.said()).len(), 122, "the form is the root: no leg shown");
    assert!(state_refused(&w, &two, &st, &tk.said(), 702).is_empty(), "KpfBiState takes a part of leg 2");
    assert!(two.s.take_cut(SIDE_A, KAS, 3, SC, &prices, T0, held).is_err(), "a third leg of two: refused by the model");
    // Forged: a cut naming leg 3 of two rows (outputs as KpfBiState would compute them): refused by KpfBiState.
    let bad = PosWithdraw::of_cut(SIDE_A, KAS, tk.rows.clone(), 3, SC, SC);
    assert!(change_refusal(&two.s, KIND_POSITION_WITHDRAW, T0, &bad.said(), &st.outs.bytes(), &xk(&w.a), held).is_some());
    let stb = Statement { arg: bad.arg(), ..st };
    assert_eq!(state_refused(&w, &two, &stb, &bad.said(), 703), vec![1], "KpfBiState refuses a cut naming a row that is not there");
    // A fee leg: the model makes it.
    let mut fee = pos.s.clone();
    fee.fees = vec![Some(HoldingFee { fee: 1_000, from: 6_000 })];
    fee.count += 2 * MARK;
    if fee.check().is_ok() {
        assert!(fee.cut_refusal(1, SC).is_none(), "a fee leg is a part's too");
        assert!(fee.take_cut(SIDE_A, KAS, 1, SC, &[px(1_020)], T0, held).is_ok());
    }
}

// ---------------------------------------------------------------- 3.4: a lied part

/// Section 3.4 on the 183 form, as built (docs/DESIGN-PORTS-LIVE.md): A long 10 at 10 against B, 10 KAS each, the truth
/// 10, the bond 2 KAS (twice the lesser margin at 10 %). A states the highest price at which B is not below its line on
/// the whole leg (the answer's check), cuts the leg to 10, 5, 2 or 1 units and takes out all above its floor on what
/// stays; undisputed, B liquidates what stays at 10. What A nets beyond its 10 KAS, and the catch probability at which
/// the lie breaks even, `net / (net + bond)`, against a lied close (B's whole margin, 10 KAS: 0.833). B is paid its
/// margin on the cut units at the part (review IR19-2): it comes out of B's own margin, not A's, so what A nets is as it
/// was (2.36842096, 4.10526306 and 4.68421043 KAS with 5, 2 and 1 units left; `auditIR16_part.rs` runs it at the engine).
#[test]
fn a_lied_part_nets_toward_a_lied_close_never_past_it() {
    let w = world();
    let pos = pos_m(&w, 10 * SC, 10 * KAS, 800);
    let x = &pos.s;
    let held = pos.value as i64;
    let bond = x.bond_of(SIDE_A);
    assert_eq!(bond, 2 * KAS);
    // The highest price (a sompi's grid) where a part's end is right: B at its line on the whole leg.
    let (mut lo, mut hi) = (P10, px(1_100));
    while hi - lo > 1 {
        let mid = (lo + hi) / 2;
        let last = *x.trace_at(&[mid], T0).last().unwrap();
        if x.bound(KIND_POSITION_WITHDRAW, SIDE_A, T0).leaves_liquidated(SIDE_A, &last) {
            hi = mid;
        } else {
            lo = mid;
        }
    }
    let lie = lo;
    let gain = x.legs[0].gain(lie);
    println!("the highest lied price B's line allows: {lie} sompi a unit (A's gain there {gain})");
    let lied_close = 10 * KAS;
    let mut last_net = i64::MIN;
    for left in [10i64, 5, 2, 1] {
        let u = (10 - left) * SC;
        let amount = x.take_max_cut_at(SIDE_A, &[lie], T0, 1, u);
        let tk = if u == 0 { x.take(SIDE_A, amount, &[lie], T0, held).map(|v| v.1) } else { x.take_cut(SIDE_A, amount, 1, u, &[lie], T0, held).map(|v| v.1) }.expect("the lied part is made");
        let after = x.bound(KIND_POSITION_WITHDRAW, SIDE_A, T0).after_of(&tk, T0).unwrap();
        // B liquidates what stays at the truth, at its next grid time.
        let t1 = grid_after(after.b_cooldown.max(T0 + 100));
        let back = match after.liq(SIDE_A, &[P10], t1, after.pot()) {
            Ok((_, _, e)) => e.pay_a,
            Err(_) => after.leave(SIDE_A, &[P10], t1, after.pot()).map(|v| v.2.pay_a).unwrap_or(0),
        };
        let net = amount + back - 10 * KAS;
        let be = net as f64 / (net + bond) as f64;
        println!("{left} unit(s) left: A takes out {amount}, gets {back} back from B's liquidation at 10; nets {net} sompi; break-even {be:.3} (a lied close: 10 KAS, {:.3})", lied_close as f64 / (lied_close + bond) as f64);
        assert!(net < lied_close, "a lied part nets less than a lied close");
        assert!(net >= last_net, "fewer units left nets more, never past a lied close");
        last_net = net;
    }
}

// ---------------------------------------------------------------- sizes and stacks

/// The two scripts' bytes before parts and now, and the deepest stack each asked over every path of this file on one
/// world, pinned exactly (review IR16-6; of 244, the project's budget 230). `KpfStmtApply`, which applies a part as any
/// withdrawal (the other side's payment one more entry), is unchanged. With the other side's payment and the part's least
/// (review IR19-2, IR19-3) `KpfBiState` is 3,418 bytes (3,147 before them) and its deepest stack here 134 (122 before);
/// `KpfBiAnswerWithdraw` 3,094 bytes (2,894) and 122 (121; 120 before the stater's line of review IR16-1).
#[test]
fn sizes_and_stacks_p1() {
    let w = world();
    a_part_then_a_close_telescopes_in(&w);
    every_line_of_the_end_a_sompi_off_is_refused_in(&w);
    the_cuts_edges_in(&w);
    a_lied_part_is_answered_wrong_with_the_committees_citation_in(&w);
    the_counter_margins_scale_up_in(&w);
    the_other_side_not_below_its_line_in(&w);
    for (name, was) in BEFORE {
        let now = kpf_protocol::split::most_len(name);
        let d = w.most.borrow().get(name).copied();
        println!("{name}: {was} -> {now} bytes ({:+}); deepest stack here {d:?} of 244", now as i64 - was as i64);
        assert!(d.is_some(), "{name}: run on a path of this file");
    }
    println!("KpfStmtApply: {} bytes (unchanged); deepest stack here {:?}", tb::code_of("KpfStmtApply").map(|c| c.len()).unwrap_or(0), w.most.borrow().get("KpfStmtApply"));
    for (name, d) in w.most.borrow().iter() {
        assert!(*d < 230, "{name}: the stack held {d} items (the project's budget is 230 of the engine's 244)");
    }
    let most = w.most.borrow();
    assert_eq!((most.get("KpfBiState").copied(), most.get("KpfBiAnswerWithdraw").copied(), most.get("KpfStmtApply").copied()), (Some(40), Some(55), Some(22)), "the deepest stacks of this file's paths (review IR16-6: pinned; KpfBiState 131 before build OUT, docs/DESIGN-LEG-OUT.md; 127 and 121 before build STEP, docs/DESIGN-LAYOUT-W3.md 2; 134 and 122 before the statement layout, docs/DESIGN-LAYOUT-W3.md; 122 and 121 before review IR19-2 and IR19-3; KpfBiAnswerWithdraw 120 before the stater's line of review IR16-1)");
}

#[allow(unused)]
fn unused(_: i64) -> [u8; 8] {
    sm8(int8(&[0; 8]))
}
