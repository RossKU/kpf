//! The reserve, second part: the withdrawal (`KpfResAnswerWithdraw`, `KpfResAnswerPrice`, `KpfResVoidWithdrawByNote`; kind 5 of `KpfStmtState`;
//! docs/ARCHITECTURE-CLEARING.md 6a). A reserve's holder states what it withdraws and a price a row; the reserve keeps its
//! requirement at those prices; a dispute names the end or a row's price; and a note to the reserve that is not
//! applied ends the withdrawal. Every transaction is built, signed and run through `verify::verify`.

use kaspa_consensus_core::tx::{TransactionId, TransactionOutpoint};
use kaspa_consensus_core::Hash;
use kpf_protocol::cite;
use kpf_protocol::cmarket::CMarket;
use kpf_protocol::committee::*;
use kpf_protocol::cross::{XLeg, XTerms, SIDE_A};
use kpf_protocol::oracle_build::{OBuilt, OLive, OSigned};
use kpf_protocol::reserve::{Draw, RowHead, Reserve, ReserveRow, NOTE_MIN, RESERVE_CARRIER};
use kpf_protocol::state::LONG;
use kpf_protocol::thin::{Position, Out, Outs, Pointed, Statement, KIND_POSITION_WITHDRAW, KIND_RESERVE_WITHDRAW};
use kpf_protocol::thin_build::*;
use kpf_protocol::tx::{p2pk_spk, KeySet, KeyUtxo, MIN_FEE_RATE};
use secp256k1::{Keypair, Secp256k1, SecretKey};
use std::cell::RefCell;

const KAS1: i64 = 100_000_000;
const T0: i64 = 6_500;
const P10: i64 = 1_000_000_000;

fn kp(seed: u8) -> Keypair {
    Keypair::from_secret_key(&Secp256k1::new(), &SecretKey::from_slice(&[seed; 32]).expect("a secret key"))
}
fn xk(k: &Keypair) -> [u8; 32] {
    k.x_only_public_key().0.serialize()
}
fn op(n: u8) -> TransactionOutpoint {
    TransactionOutpoint { transaction_id: TransactionId::from_bytes([n; 32]), index: 0 }
}
fn fund(key: [u8; 32], n: u8) -> KeyUtxo {
    // (A coin that landed at the tests' time: an entry of that time, and what is done at will, show one.)
    KeyUtxo { outpoint: op(n), amount: 1_000 * KAS1 as u64, daa: T0 as u64, key }
}
fn accepted(b: &OBuilt, keys: &KeySet) -> bool {
    match b.sign(keys) {
        Ok(sg) => kpf_protocol::verify::verify(&sg.tx, &sg.entries).is_ok(),
        Err(_) => false,
    }
}
fn signed(what: &str, b: &OBuilt, keys: &KeySet) -> OSigned {
    let sg = b.sign(keys).unwrap_or_else(|e| panic!("{what}: {e}"));
    let v = kpf_protocol::verify::verify(&sg.tx, &sg.entries);
    assert!(v.is_ok(), "{what}: {:?}", v.errors());
    for k in 0..b.tx.outputs.len() {
        if Some(k) == b.change || b.output_labels[k] == "filler" {
            continue;
        }
        let mut t = b.clone();
        t.tx.outputs[k].value -= 1;
        assert!(!accepted(&t, keys), "{what}: a sompi less at output {k} ({}) is accepted", b.output_labels[k]);
    }
    println!("{what}: {} bytes, fee {} sompi", sg.mass.size, sg.fee);
    sg
}
fn nth<T>(sg: &OSigned, i: usize, s: T, daa: u64) -> OLive<T> {
    let o = &sg.tx.outputs[i];
    OLive { s, value: o.value, id: o.covenant.map(|c| c.covenant_id), op: TransactionOutpoint { transaction_id: sg.tx.id(), index: i as u32 }, daa }
}

struct World {
    c: Keypair,
    w: Keypair,
    f: Keypair,
    members: [Keypair; 3],
    keys: KeySet,
    rid: Hash,
    markets: Vec<CMarket>,
    table: OLive<EpochTable>,
    lib: [u8; 32],
    scripts: Vec<LibScript>,
    chain: RefCell<Vec<(Hash, Hash)>>,
}

impl World {
    fn script(&self, name: &str) -> LibScript {
        self.scripts.iter().find(|s| s.s == name).cloned().unwrap_or_else(|| panic!("{name}"))
    }
    fn payer<'a>(&self, who: &Keypair, funds: &'a [KeyUtxo]) -> Payer<'a> {
        Payer { funds, change_to: xk(who), rate: MIN_FEE_RATE }
    }
    fn terms(&self) -> XTerms {
        let p = &self.markets[0].p;
        XTerms { term: p.term, mmr_bps: p.mmr_bps, g_bps: p.g_bps, liq_fee_bps: p.liq_fee_bps, keeper_fee_min: p.keeper_fee_min, carrier: p.carrier, idle_daa: p.idle_daa, grace_daa: p.grace_daa, late_daa: p.late_daa, quiet_daa: p.quiet_daa }
    }
    fn head(&self, i: usize) -> RowHead {
        let m = &self.markets[i];
        RowHead { key: kpf_protocol::ledger::Key::futures(m.id()), scale: m.p.scale, price_max: m.p.price_max }
    }
    /// The clearing party's reserve: 100 KAS; in market 0 it is 60 units short over 140 of legs, in market 1 it is
    /// 10 long over 30, every leg entered at 10 (what its legs were entered at: 500 KAS short); two rows are empty.
    fn reserve(&self) -> OLive<Reserve> {
        let scale = self.markets[0].p.scale;
        let rows = [ReserveRow::of(self.head(0), -60 * scale, 140 * scale), ReserveRow::of(self.head(1), 10 * scale, 30 * scale), ReserveRow::EMPTY, ReserveRow::EMPTY];
        let s = Reserve { t: self.terms(), rows: rows.into(), owner: xk(&self.c), held: 100 * KAS1, cooldown: 0, dispute_period: 600, bond_bps: 1_000, sid: [0x5d; 32], basis: -500 * KAS1, called: 0, owed: 0, claims: Default::default(), root: Reserve::root_opened(), dgross: 0 }.seeded(&SEED, &self.markets[0].committee_id);
        OLive { s, value: (s.held + RESERVE_CARRIER) as u64, id: Some(Hash::from_bytes([0x73; 32])), op: op(12), daa: 6_100 }
    }
    fn cited(&self, i: usize, price: i64) -> Cited {
        let market = self.markets[i].id();
        let signed_prices: Vec<SignedPrice> = self.members.iter().map(|k| sign_price(k, &self.rid.as_bytes(), &market, T0, price)).collect();
        let att = Attestation::collect(&self.table.s, &self.rid.as_bytes(), &market, T0, &signed_prices).expect("a quorum");
        let funds = vec![fund(xk(&self.f), 90)];
        let (b, note) = price_write(&self.lib, &self.script("KpfPriceWrite"), (&self.table, &att), xk(&self.f), self.payer(&self.f, &funds)).unwrap();
        let s = b.sign(&self.keys).expect("the note's transaction");
        let h = |k: u64| Hash::from_bytes(blake2b(&[&s.tx.id().as_bytes()[..], &k.to_le_bytes()].concat()));
        let lane: Vec<(Hash, u16, u32)> = (0..5).map(|k| (if k == 3 { s.tx.id() } else { h(k) }, 1u16, k as u32 + 1)).collect();
        let (_, activity_path) = cite::merkle(&cite::activity_leaves(&lane), 3);
        let wit = cite::Witness { block: h(100), merge_idx: 4, activity_path, lane_key: cite::native_lane_key(), parent_ref: h(101), context: cite::context(1_700_000_000_000, 6_600, 6_500), blue_score: 6_500, lanes_path: vec![(h(102), false), (h(103), true)], inactivity_shortcut: h(104), payload_and_ctx: h(105), parent_commitment: h(106) };
        self.chain.borrow_mut().push((wit.block, wit.commitment(&s.tx.id(), 1)));
        kpf_protocol::verify::set_chain_view(self.chain.borrow().clone());
        Cited::of(&s.tx, &self.lib, note, wit).unwrap()
    }
    /// The withdraw `st` stated on the reserve (its bytes `said`), landed at 6,510.
    fn stated(&self, reserve: &OLive<Reserve>, st: &Statement, said: &[u8]) -> OLive<Statement> {
        let who = if st.stater_key == xk(&self.c) { &self.c } else { &self.w };
        let f = [fund(xk(who), 30)];
        let s = &reserve.s;
        let b = state_raw(&self.lib, reserve, &s.fixed_hash(), &s.moving(), st, said, s.form(), &self.script("KpfStmtState"), self.payer(who, &f)).unwrap();
        let sg = b.sign(&self.keys).expect("stated");
        assert!(kpf_protocol::verify::verify(&sg.tx, &sg.entries).is_ok(), "the withdrawal is stated");
        nth(&sg, 0, *st, 6_510)
    }
    fn pointed(&self, st: &OLive<Statement>, point: i64) -> OLive<Pointed> {
        let f = [fund(xk(&self.w), 31)];
        let (b, q) = point_dispute(&self.lib, st, &self.script("KpfStmtDisputePoint"), xk(&self.w), point, self.payer(&self.w, &f)).unwrap();
        let s = b.sign(&self.keys).expect("pointed");
        assert!(kpf_protocol::verify::verify(&s.tx, &s.entries).is_ok());
        nth(&s, 0, q, 6_520)
    }
}

fn world() -> World {
    let (c, w, f) = (kp(2), kp(3), kp(9));
    let members = [kp(101), kp(102), kp(103)];
    let mut keys = KeySet::new();
    for k in [&c, &w, &f] {
        keys.add_keypair(*k);
    }
    let rid = Hash::from_bytes([0x52; 32]);
    let rp = CommitteeParams::testnet();
    // (In the order of their keys: the rows a test puts at the places 0, 1, 2 are the first rows of a trace. Docs 17.8d.)
    let mut markets: Vec<CMarket> = (0..4u8).map(|i| CMarket::testnet(rid.as_bytes(), [0xc0 + i; 32])).collect();
    markets.sort_by_key(|m| kpf_protocol::ledger::Key::futures(m.id()).numbers());
    let mut table = EMPTY_TABLE;
    for (i, wt) in [30i64, 22, 15].iter().enumerate() {
        table[i] = Member { key: xk(&members[i]), weight: wt * KAS1 };
    }
    let table = OLive { s: EpochTable { members: table, total: 67 * KAS1, from: 6_000, until: 9_000, quorum_bps: rp.quorum_bps, spread_bps: rp.spread_bps }, value: KAS1 as u64, id: Some(rid), op: op(20), daa: 6_000 };
    let funds = if cfg!(feature = "legacy") { vec![fund(xk(&f), 200), fund(xk(&f), 251)] } else { vec![fund(xk(&f), 200)] };
    let (g, lib) = lib_genesis(1, 10 * KAS1 as u64, Payer { funds: &funds, change_to: xk(&f), rate: MIN_FEE_RATE }).unwrap();
    let gs = g.sign(&keys).expect("genesis");
    World { c, w, f, members, keys, rid, markets, table, lib, scripts: lib_scripts(&gs.tx, 6_000), chain: RefCell::new(vec![]) }
}

const PRICES: [i64; 4] = [P10, P10, 0, 0];

/// What a withdrawal at the prices `d` gives says on the reserve `s`: its trace (docs 17.8b). And a call.
fn said(s: &Reserve, d: &Draw) -> Vec<u8> {
    s.traced(d, false).expect("a trace").said()
}
fn said_c(s: &Reserve, d: &Draw) -> Vec<u8> {
    s.traced(d, true).expect("a trace").said()
}
/// The point of the price of the row `r` (from 1): 4 and the place its price has in the list, from 1.
fn price_point(s: &Reserve, d: &Draw, r: usize) -> i64 {
    5 + s.traced(d, false).expect("a trace").rows[r - 1].at
}

/// The 32 bytes of a futures leg as it stands in a reserve-backed position: its time, then nothing (no fee: docs 17.2,
/// 15.19). The time is the first eight bytes of the test's committee, as these legs had it before a leg said a fee.
fn held(c: &[u8; 32]) -> [u8; 32] {
    let mut b = [0u8; 32];
    b[..8].copy_from_slice(&c[..8]);
    b
}

/// The leg as it is said before it enters: with its reserve's committee, where it then says its time and its fee.
#[allow(dead_code)]
fn raw(c: [u8; 32], l: XLeg) -> XLeg {
    XLeg { committee: c, ..l }
}

#[test]
fn the_owner_draws_what_is_above_the_requirement_and_no_more() {
    let w = world();
    let reserve = w.reserve();
    let s = &reserve.s;
    // At 10: the net is worth 600 and 100 KAS, the gross 1,400 and 300. 5 % of 700 and 0.5 % of 1,700, and the
    // tolerance (0.5 %) of that more: 43.7175 KAS. It holds 50.
    let need = s.requirement(&PRICES).unwrap();
    // (5.5 % of the 700 KAS the net units are worth, and 3.13 % of the 1,700 the gross are: the upper level, with the
    // upper rate on the gross of docs 17.8f; it was 2.25 %, 3,825,000,000.)
    assert_eq!(need, 3_850_000_000 + 5_321_000_000);
    assert_eq!((s.equity(&PRICES), s.level(&PRICES, false)), (Some(100 * KAS1), Some(3_150_000_000 + 2_975_000_000)), "its equity is what it holds: its legs stand where they entered; the lower level is 4.5 % and 1.75 %");
    let max = s.draw_max(&PRICES);
    assert_eq!(max, 100 * KAS1 - need);
    let f = [fund(xk(&w.c), 30)];
    let (b, st, d) = reserve_withdraw(&w.lib, &reserve, &w.script("KpfStmtState"), max, PRICES, T0, w.payer(&w.c, &f)).unwrap();
    let sg = signed("withdraw stated", &b, &w.keys);
    assert_eq!((st.kind, st.stater_key, st.bond), (KIND_RESERVE_WITHDRAW, xk(&w.c), 10 * KAS1));
    assert_eq!(s.draw_wrong_point(&d, &st.stater_key, &st.outs, reserve.value as i64, T0, &PRICES), None);
    // Applied after the dispute period: the reserve holds the amount less, the amount and the bond to the owner.
    let live = nth(&sg, 0, st, 6_510);
    let f = [fund(xk(&w.w), 31)];
    let b = stated_apply(&w.lib, &live, &w.script("KpfStmtApply"), w.payer(&w.w, &f)).unwrap();
    let r = signed("withdraw applied", &b, &w.keys);
    let n = r.tx.outputs.len();
    assert_eq!((r.tx.outputs[0].value, &r.tx.outputs[0].script_public_key), (reserve.value - max as u64, &hash_spk(&w.lib, &s.drawn(max, T0).hash())));
    assert_eq!((r.tx.outputs[n - 1].value, &r.tx.outputs[n - 1].script_public_key), (max as u64, &p2pk_spk(&xk(&w.c))));
    // A sompi more is not stated by the tool; stated all the same, its end is answered wrong.
    assert!(reserve_withdraw(&w.lib, &reserve, &w.script("KpfStmtState"), max + 1, PRICES, T0, w.payer(&w.c, &f)).is_err());
    let lies: Vec<(&str, Statement, Draw)> = vec![
        ("a sompi more", { let d = Draw { amount: max + 1, prices: PRICES.into() }; Statement { arg: kpf_protocol::committee::blake2b(&said(s, &d)), outs: Outs::of(&[Out { key: false, to: s.drawn(max + 1, T0).hash(), value: reserve.value as i64 - max - 1 }, Out { key: true, to: xk(&w.c), value: max + 1 }]).unwrap(), ..st } }, Draw { amount: max + 1, prices: PRICES.into() }),
        ("another key than the owner's", Statement { stater_key: xk(&w.w), outs: Outs::of(&[Out { key: false, to: s.drawn(max, T0).hash(), value: reserve.value as i64 - max }, Out { key: true, to: xk(&w.w), value: max }]).unwrap(), ..st }, d),
        ("rows of its own making in the reserve that goes on", Statement { outs: Outs::of(&[Out { key: false, to: Reserve { rows: [ReserveRow::EMPTY; 4].into(), ..s.drawn(max, T0) }.hash(), value: reserve.value as i64 - max }, Out { key: true, to: xk(&w.c), value: max }]).unwrap(), ..st }, d),
        ("a market with no price", { let d = Draw { amount: KAS1, prices: [P10, 0, 0, 0].into() }; Statement { arg: kpf_protocol::committee::blake2b(&said(s, &d)), outs: Outs::of(&[Out { key: false, to: s.drawn(KAS1, T0).hash(), value: reserve.value as i64 - KAS1 }, Out { key: true, to: xk(&w.c), value: KAS1 }]).unwrap(), ..st } }, Draw { amount: KAS1, prices: [P10, 0, 0, 0].into() }),
    ];
    for (what, lie, d) in lies {
        assert!(!s.draw_end_right(&d, &lie.stater_key, &lie.outs, reserve.value as i64, T0), "{what}");
        // (Step 1: a withdrawal by another key than the owner's is refused when stated, where its end was answered wrong.)
        if lie.stater_key != xk(&w.c) {
            let fw = [fund(xk(&w.w), 30)];
            let b = state_raw(&w.lib, &reserve, &s.fixed_hash(), &s.moving(), &lie, &said(&reserve.s, &d), s.form(), &w.script("KpfStmtState"), w.payer(&w.w, &fw)).unwrap();
            assert!(!accepted(&b, &w.keys), "{what}: refused when stated");
            continue;
        }
        let q = w.pointed(&w.stated(&reserve, &lie, &said(&reserve.s, &d)), 0);
        let (b, right) = reserve_answer_withdraw(&w.lib, &q, s, &d, &w.script("KpfResAnswerWithdraw"), xk(&w.w), w.payer(&w.w, &f), None).unwrap();
        assert!(!right, "{what}");
        let sg = signed(&format!("withdraw's end answered wrong: {what}"), &b, &w.keys);
        assert_eq!((sg.tx.outputs[0].value, &sg.tx.outputs[0].script_public_key), (reserve.value, &hash_spk(&w.lib, &s.hash())), "{what}: the reserve again");
        let forced = reserve_answer_withdraw(&w.lib, &q, s, &d, &w.script("KpfResAnswerWithdraw"), xk(&w.w), w.payer(&w.w, &f), Some(true));
        assert!(forced.is_err() || !accepted(&forced.unwrap().0, &w.keys), "{what}: answered right");
    }
    // The end of the withdrawal that is the rule's is answered right, and not wrong.
    let q = w.pointed(&live, 0);
    let (b, right) = reserve_answer_withdraw(&w.lib, &q, s, &d, &w.script("KpfResAnswerWithdraw"), xk(&w.w), w.payer(&w.w, &f), None).unwrap();
    assert!(right);
    signed("withdraw's end answered right", &b, &w.keys);
    let forced = reserve_answer_withdraw(&w.lib, &q, s, &d, &w.script("KpfResAnswerWithdraw"), xk(&w.w), w.payer(&w.w, &f), Some(false));
    assert!(forced.is_err() || !accepted(&forced.unwrap().0, &w.keys));
}

/// Section 13, stage 1. A reserve knows what its side has gained or lost: its equity is what it holds and what its
/// net units are worth, less what its legs were entered at. A withdraw leaves that at the upper level, is of coins it
/// holds, and is not made while the reserve is called.
#[test]
fn a_withdrawal_is_of_the_equity_above_the_upper_level_of_coins_and_not_while_called() {
    let w = world();
    let reserve = w.reserve();
    let s = &reserve.s;
    let held = reserve.value as i64;
    let f = [fund(xk(&w.w), 31)];
    // The end of a withdrawal of `amount` at `prices`, stated by the owner whatever the rule says, answered at the engine.
    let judged = |what: &str, on: &OLive<Reserve>, amount: i64, prices: [i64; 4]| -> bool {
        let x = &on.s;
        let d = Draw { amount, prices: prices.into() };
        let outs = Outs::of(&[Out { key: false, to: x.drawn(amount, T0).hash(), value: on.value as i64 - amount }, Out { key: true, to: xk(&w.c), value: amount }]).unwrap();
        let st = Statement { position: x.hash(), dispute_period: x.dispute_period, max_delay: x.t.late_daa, kind: KIND_RESERVE_WITHDRAW, t0: T0, arg: kpf_protocol::committee::blake2b(&said(x, &d)), outs, bond: x.bond(), stater_key: xk(&w.c), held: on.value as i64 };
        let q = w.pointed(&w.stated(on, &st, &said(&on.s, &d)), 0);
        let (b, right) = reserve_answer_withdraw(&w.lib, &q, x, &d, &w.script("KpfResAnswerWithdraw"), xk(&w.w), w.payer(&w.w, &f), None).unwrap();
        signed(&format!("{what}: the end of a withdrawal answered {}", if right { "right" } else { "wrong" }), &b, &w.keys);
        let forced = reserve_answer_withdraw(&w.lib, &q, x, &d, &w.script("KpfResAnswerWithdraw"), xk(&w.w), w.payer(&w.w, &f), Some(!right));
        assert!(forced.is_err() || !accepted(&forced.unwrap().0, &w.keys), "{what}: answered the other way");
        right
    };
    let _ = held;
    // Market 0, where its side is 60 units short from 10, stands at 11: it has lost 60 KAS, and its equity is 40,
    // below what it is asked. It holds 100 KAS, and withdraws none of them.
    let up = [P10 * 11 / 10, P10, 0, 0];
    assert_eq!((s.equity(&up), s.draw_max(&up)), (Some(40 * KAS1), 0));
    assert!(!judged("a reserve that lost withdraws a sompi", &reserve, 1, up));
    // At 9 it has gained 60: its equity is 160. What it withdraws is of its equity above the upper level, and of the
    // coins it holds: the gain is in its users' margins until their legs leave.
    let down = [P10 * 9 / 10, P10, 0, 0];
    let need = s.requirement(&down).unwrap();
    assert_eq!((s.equity(&down), s.draw_max(&down)), (Some(160 * KAS1), 160 * KAS1 - need));
    assert!(judged("the most at 9", &reserve, 160 * KAS1 - need, down));
    assert!(!judged("a sompi more at 9", &reserve, 160 * KAS1 - need + 1, down));
    let far = [P10 / 2, P10, 0, 0];
    assert_eq!((s.equity(&far), s.draw_max(&far)), (Some(400 * KAS1), 100 * KAS1), "of coins: it holds 100");
    assert!(judged("all its coins at 5", &reserve, 100 * KAS1, far));
    assert!(!judged("a sompi more than its coins", &reserve, 100 * KAS1 + 1, far));
    // A reserve that is called withdraws nothing.
    let called = OLive { s: Reserve { called: 6_400, ..*s }, ..reserve.clone() };
    assert_eq!(called.s.draw_max(&PRICES), 0);
    assert!(!judged("a called reserve withdraws", &called, KAS1, PRICES));
    assert!(judged("the same reserve, not called", &reserve, KAS1, PRICES));
    // And a reserve is opened with no leg and not called (the reserve's test opens one: thin_reserve.rs).
}

#[test]
fn a_price_that_understates_the_requirement_is_answered_by_the_committees() {
    let w = world();
    let reserve = w.reserve();
    let s = &reserve.s;
    // The owner states market 0 at 8 (the committee's price is 10): the requirement looks smaller and more is withdrawn.
    let low = [P10 * 8 / 10, P10, 0, 0];
    let max = s.draw_max(&low);
    assert!(max > s.draw_max(&PRICES));
    let (st, d) = s.draw(max, low, T0, reserve.value as i64).unwrap();
    assert_eq!(s.draw_wrong_point(&d, &st.stater_key, &st.outs, reserve.value as i64, T0, &PRICES), Some(price_point(s, &d, 1)), "the end follows from the prices stated: the price of row 1 is the point");
    let (p1, p2) = (price_point(s, &d, 1), price_point(s, &d, 2));
    assert_eq!((p1.min(p2), p1.max(p2)), (5, 6), "two prices in the list: the points 5 and 6");
    let live = w.stated(&reserve, &st, &said(&reserve.s, &d));
    let f = [fund(xk(&w.w), 32)];
    let cite1 = w.script("KpfPriceCite");
    let q = w.pointed(&live, p1);
    let c = w.cited(0, P10);
    let (b, right) = reserve_answer_price(&w.lib, &q, s, SEED, &d, p1, &w.script("KpfResAnswerPrice"), Some((&cite1, &c)), xk(&w.w), w.payer(&w.w, &f), None).unwrap();
    assert!(!right);
    let sg = signed("row's price answered wrong", &b, &w.keys);
    assert_eq!(sg.tx.inputs.len(), 4, "the object, the script, one citation and a coin");
    assert_eq!((sg.tx.outputs[0].value, &sg.tx.outputs[0].script_public_key), (reserve.value, &hash_spk(&w.lib, &s.hash())), "the reserve again");
    let forced = reserve_answer_price(&w.lib, &q, s, SEED, &d, p1, &w.script("KpfResAnswerPrice"), Some((&cite1, &c)), xk(&w.w), w.payer(&w.w, &f), Some(true));
    assert!(forced.is_err() || !accepted(&forced.unwrap().0, &w.keys));
    // The price of row 2 is the committee's: right; a point beyond the list is of nothing: right, with no
    // citation.
    let q = w.pointed(&live, p2);
    let c = w.cited(1, P10 + P10 / 400);
    let (b, right) = reserve_answer_price(&w.lib, &q, s, SEED, &d, p2, &w.script("KpfResAnswerPrice"), Some((&cite1, &c)), xk(&w.w), w.payer(&w.w, &f), None).unwrap();
    assert!(right);
    signed("row's price answered right", &b, &w.keys);
    for point in [7i64, 8, 77] {
        let q = w.pointed(&live, point);
        let (b, right) = reserve_answer_price(&w.lib, &q, s, SEED, &d, point, &w.script("KpfResAnswerPrice"), None, xk(&w.w), w.payer(&w.w, &f), None).unwrap();
        assert!(right);
        signed(&format!("point {point} of nothing answered right"), &b, &w.keys);
        let forced = reserve_answer_price(&w.lib, &q, s, SEED, &d, point, &w.script("KpfResAnswerPrice"), None, xk(&w.w), w.payer(&w.w, &f), Some(false));
        assert!(forced.is_err() || !accepted(&forced.unwrap().0, &w.keys), "a point of nothing is answered wrong");
    }
    // Under a dispute of another point, the wrong price ends the withdrawal all the same.
    let q = w.pointed(&live, 77);
    let c = w.cited(0, P10);
    let (b, right) = reserve_answer_price(&w.lib, &q, s, SEED, &d, p1, &w.script("KpfResAnswerPrice"), Some((&cite1, &c)), xk(&w.w), w.payer(&w.w, &f), None).unwrap();
    assert!(!right);
    signed("row's price answered wrong under a dispute of another point", &b, &w.keys);
}

#[test]
fn a_reserve_takes_a_withdrawal_and_no_other_statement_and_a_position_takes_no_draw() {
    let w = world();
    let reserve = w.reserve();
    let s = &reserve.s;
    let (st, d) = s.draw(KAS1, PRICES, T0, reserve.value as i64).unwrap();
    let f = [fund(xk(&w.c), 30)];
    // A take, a step of a liquidation, a leg's leaving stated on a reserve: refused when stated (their end would
    // follow from a row of the stater's own, and no row of it could be opened by anybody).
    for kind in [KIND_POSITION_WITHDRAW, 3, 4] {
        let said = vec![0u8; 116 + 88];
        let odd = Statement { kind, arg: blake2b(&said), ..st };
        let b = state_raw(&w.lib, &reserve, &s.fixed_hash(), &s.moving(), &odd, &said, s.form(), &w.script("KpfStmtState"), w.payer(&w.c, &f)).unwrap();
        assert!(!accepted(&b, &w.keys), "kind {kind} is stated on a reserve");
    }
    // (The withdrawal is: the control.)
    let b = state_raw(&w.lib, &reserve, &s.fixed_hash(), &s.moving(), &st, &said(s, &d), s.form(), &w.script("KpfStmtState"), w.payer(&w.c, &f)).unwrap();
    assert!(accepted(&b, &w.keys));
    // A withdrawal of other bytes than an amount and four prices, or without the reserve's form: refused.
    for (what, said, form) in [("39 bytes", said(s, &d)[..39].to_vec(), s.form()), ("no form", said(s, &d), vec![]), ("another reserve's form", said(s, &d), Reserve { held: 1, rows: [ReserveRow::EMPTY; 4].into(), ..*s }.form())] {
        let odd = Statement { arg: blake2b(&said), ..st };
        let b = state_raw(&w.lib, &reserve, &s.fixed_hash(), &s.moving(), &odd, &said, form, &w.script("KpfStmtState"), w.payer(&w.c, &f)).unwrap();
        assert!(!accepted(&b, &w.keys), "a withdrawal is stated with {what}");
    }
    // A withdrawal stated on a reserve-backed position (an object of 171 bytes with a second key): refused.
    let position = Position { t: w.terms(), legs: vec![], a_key: xk(&w.c), b_key: xk(&w.w), a_margin: 50 * KAS1, b_margin: 0, cooldown: 9_000_000, dispute_period: 600, bond_bps: 1_000, a_counter_margin: 0, b_counter_margin: 0, reserve: Some(s.sid) };
    let live = OLive { s: (), value: 50 * KAS1 as u64, id: reserve.id, op: op(14), daa: 6_100 };
    let on = Statement { position: position.hash(), ..st };
    let b = state_raw(&w.lib, &live, &position.fixed_hash(), &position.moving(), &on, &said(s, &d), position.form(), &w.script("KpfStmtState"), w.payer(&w.c, &f)).unwrap();
    assert!(!accepted(&b, &w.keys), "a withdrawal is stated on a position");
    let _ = SIDE_A;
}


#[test]
fn a_reserve_too_large_to_compute_is_withdrawn_from_by_no_answer() {
    let w = world();
    let mut reserve = w.reserve();
    // The owner signed for legs of 40 thousand million units in a market: at a price of 10 their worth is beyond 64
    // bits, and the engine's integers are checked.
    let scale = w.markets[0].p.scale;
    reserve.s.rows[0] = ReserveRow::of(w.head(0), -40_000_000_000 * scale, 40_000_000_000 * scale);
    let s = &reserve.s;
    let d = Draw { amount: KAS1, prices: PRICES.into() };
    assert_eq!(s.requirement(&PRICES), None);
    assert_eq!(s.draw_end_judged(&d, &xk(&w.c), T0), None, "the script cannot compute it");
    assert_eq!(s.draw_max(&PRICES), 0);
    assert!(s.draw(KAS1, PRICES, T0, reserve.value as i64).is_err(), "the tool states no withdraw on it");
    // Stated all the same (with the sums of a reserve that can be computed) and disputed at the row: no verdict is
    // accepted, so the dispute lapses and the withdrawal ends. (The end reads no row: docs 17.8b.)
    let t = w.reserve().s.traced(&d, false).unwrap();
    assert_eq!(s.trace_row_judged(&t, 1, false), None);
    let outs = Outs::of(&[Out { key: false, to: s.drawn(KAS1, T0).hash(), value: reserve.value as i64 - KAS1 }, Out { key: true, to: xk(&w.c), value: KAS1 }]).unwrap();
    let st = Statement { position: s.hash(), dispute_period: s.dispute_period, max_delay: s.t.late_daa, kind: KIND_RESERVE_WITHDRAW, t0: T0, arg: t.arg(), outs, bond: s.bond(), stater_key: xk(&w.c), held: reserve.value as i64 };
    let q = w.pointed(&w.stated(&reserve, &st, &t.said()), 1);
    let f = [fund(xk(&w.w), 34)];
    assert!(reserve_answer_row_t(&w.lib, &q, s, &t, 1, &w.script("KpfResAnswerRow"), xk(&w.w), w.payer(&w.w, &f), None).is_err());
    for verdict in [true, false] {
        let forced = reserve_answer_row_t(&w.lib, &q, s, &t, 1, &w.script("KpfResAnswerRow"), xk(&w.w), w.payer(&w.w, &f), Some(verdict));
        assert!(forced.is_err() || !accepted(&forced.unwrap().0, &w.keys), "the row is answered {verdict}");
    }
    let b = point_lapse(&w.lib, &q, &w.script("KpfStmtDisputePoint"), w.payer(&w.w, &f)).unwrap();
    let sg = signed("withdraw nobody can answer lapses", &b, &w.keys);
    assert_eq!((sg.tx.outputs[0].value, &sg.tx.outputs[0].script_public_key), (reserve.value, &hash_spk(&w.lib, &s.hash())), "the reserve again");
    // A withdrawal that is wrong before any worth is computed (another key than the owner's): its end would be answered
    // wrong all the same; since step 1 it is refused when stated.
    let lie = Statement { stater_key: xk(&w.w), outs: Outs::of(&[Out { key: false, to: s.drawn(KAS1, T0).hash(), value: reserve.value as i64 - KAS1 }, Out { key: true, to: xk(&w.w), value: KAS1 }]).unwrap(), ..st };
    assert_eq!(s.draw_end_judged(&d, &lie.stater_key, T0), Some(false));
    let b = state_raw(&w.lib, &reserve, &s.fixed_hash(), &s.moving(), &lie, &t.said(), s.form(), &w.script("KpfStmtState"), w.payer(&w.w, &f)).unwrap();
    assert!(!accepted(&b, &w.keys), "a withdrawal of a reserve too large, by another key: refused when stated");
}

struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn range(&mut self, lo: i64, hi: i64) -> i64 {
        lo + (self.next() % (hi - lo + 1) as u64) as i64
    }
}

/// Review 32 did not reach a random comparison of the reserve's arithmetic between model and script: here it is for
/// the withdrawal. Random reserves (rows of odd units, empty rows, what they hold), random withdraws around the most that is
/// withdrawn (a sompi more, a sompi less, nothing, by another key, a price of nothing or beyond the limit, outputs a
/// sompi off): `KpfResAnswerWithdraw` accepts the model's verdict and not the other; and for a row's price against a
/// committee's near it, `KpfResAnswerPrice` the same.
#[test]
fn the_withdrawals_answers_agree_with_the_model_on_random_reserves() {
    let w = world();
    let base = w.reserve();
    let scale = w.markets[0].p.scale;
    let pm = w.markets[0].p.price_max;
    let mut r = Rng(0x9e37_79b9_7f4a_7c15);
    let f = [fund(xk(&w.w), 36)];
    let (mut rights, mut wrongs, mut prices_right, mut prices_wrong) = (0, 0, 0, 0);
    for case in 0..60 {
        let mut reserve = base.clone();
        for i in 0..4 {
            reserve.s.rows[i] = if r.range(0, 3) == 0 {
                ReserveRow::EMPTY
            } else {
                let gross = r.range(0, 60) * scale + r.range(0, scale - 1);
                ReserveRow::of(w.head(i), r.range(-gross, gross), gross)
            };
        }
        reserve.s.held = r.range(20, 200) * KAS1 + r.range(0, KAS1 - 1);
        // What its legs were entered at: near what its net units are worth at 10, so that its equity is near what
        // it holds; and now and then it is called.
        reserve.s.basis = reserve.s.rows.iter().map(|x| x.net / scale * P10).sum::<i64>() + r.range(-60, 60) * KAS1;
        reserve.s.called = if r.range(0, 19) == 0 { 6_000 } else { 0 };
        reserve.value = (reserve.s.held + RESERVE_CARRIER) as u64;
        let s = &reserve.s;
        let mut prices = [0i64; 4];
        for (i, p) in prices.iter_mut().enumerate() {
            *p = match r.range(0, 59) {
                0 => 0,
                1 => pm + 1,
                2 => pm,
                _ => P10 / 10 * r.range(5, 15) + r.range(0, 999),
            };
            if s.rows[i].head() == RowHead::EMPTY && r.range(0, 1) == 0 {
                *p = 0;
            }
        }
        let max = s.draw_max(&prices);
        let amount = match r.range(0, 11) {
            0 | 1 => max + 1,
            2 => 0,
            3 => -1,
            4 => s.held + 1,
            5 => r.range(1, s.held),
            6 | 7 => max - 1,
            8 => r.range(1, max.max(1)),
            _ => max,
        };
        let stater_key = if r.range(0, 14) == 0 { xk(&w.w) } else { xk(&w.c) };
        let held = reserve.value as i64;
        let off = if r.range(0, 14) == 0 { 1 } else { 0 };
        let outs = Outs::of(&[Out { key: false, to: s.drawn(amount, T0).hash(), value: held - amount }, Out { key: true, to: stater_key, value: amount - off }]).filter(|_| amount - off > 0 && amount < held).unwrap_or_else(|| Outs::of(&[Out { key: false, to: s.hash(), value: held - 1 }, Out { key: true, to: stater_key, value: 1 }]).unwrap());
        let d = Draw { amount, prices: prices.into() };
        let st = Statement { position: s.hash(), dispute_period: s.dispute_period, max_delay: s.t.late_daa, kind: KIND_RESERVE_WITHDRAW, t0: T0, arg: kpf_protocol::committee::blake2b(&said(s, &d)), outs, bond: s.bond(), stater_key, held };
        // (The end is judged by the trace's last sums; a row that has no price is wrong at its own point.)
        let t = s.traced(&d, false).expect("a trace");
        let rows = (1..=4).all(|r| s.trace_row_judged(&t, r, false) == Some(true));
        let right = s.draw_trace_end_right(&t, &stater_key, &st.outs, held, T0);
        assert_eq!(right && rows, s.draw_end_right(&d, &stater_key, &st.outs, held, T0), "case {case}: the trace's verdict is the end's over the rows");
        assert!(s.draw_end_judged(&d, &stater_key, T0).is_some(), "case {case}: within what a script computes");
        if !rows {
            let r = (1..=4).find(|r| s.trace_row_judged(&t, *r, false) != Some(true)).unwrap() as i64;
            let q = OLive { s: Pointed { st, disputer: xk(&w.w), point: r }, value: reserve.value + 2 * st.bond as u64, id: reserve.id, op: op(40), daa: 6_520 };
            let (b, said) = reserve_answer_row(&w.lib, &q, s, &d, r, &w.script("KpfResAnswerRow"), xk(&w.f), w.payer(&w.w, &f), None).unwrap();
            assert!(!said && accepted(&b, &w.keys), "case {case}: a row with no price is answered wrong");
        }
        if right && rows {
            assert!(amount <= max && amount > 0 && off == 0 && stater_key == s.owner, "case {case}: right only within the most that is withdrawn");
            rights += 1;
        } else {
            wrongs += 1;
        }
        // The statement, disputed at its end (the object as the dispute leaves it: the reserve's value and two bonds).
        let q = OLive { s: Pointed { st, disputer: xk(&w.w), point: 0 }, value: reserve.value + 2 * st.bond as u64, id: reserve.id, op: op(40), daa: 6_520 };
        let (b, said) = reserve_answer_withdraw(&w.lib, &q, s, &d, &w.script("KpfResAnswerWithdraw"), xk(&w.f), w.payer(&w.w, &f), None).unwrap();
        assert_eq!(said, right);
        assert!(accepted(&b, &w.keys), "case {case}: the model's verdict ({right}) is not the script's");
        let other = reserve_answer_withdraw(&w.lib, &q, s, &d, &w.script("KpfResAnswerWithdraw"), xk(&w.f), w.payer(&w.w, &f), Some(!right));
        assert!(other.is_err() || !accepted(&other.unwrap().0, &w.keys), "case {case}: the script takes the other verdict ({})", !right);
        // A row's price against a committee's near it (a case in three: a citation is a large transaction).
        if case % 3 == 0 {
            let at = r.range(1, 4);
            let row = s.rows[at as usize - 1];
            if row.head() != RowHead::EMPTY {
                let stated = prices[at as usize - 1];
                let g = s.t.g_bps;
                let c = match r.range(0, 5) {
                    0 => stated * 10_000 / (10_000 - g) + r.range(-2, 2),
                    1 => stated * 10_000 / (10_000 + g) + r.range(-2, 2),
                    2 => stated,
                    _ => (stated + r.range(-stated / 50, stated / 50)).max(1),
                }
                .clamp(1, pm);
                let pt = price_point(s, &d, at as usize);
                let q = OLive { s: Pointed { st, disputer: xk(&w.w), point: pt }, ..q.clone() };
                let cited = w.cited(at as usize - 1, c);
                let cite1 = w.script("KpfPriceCite");
                let right = s.draw_price_right(&d, at as usize, c);
                let (b, said) = reserve_answer_price(&w.lib, &q, s, SEED, &d, pt, &w.script("KpfResAnswerPrice"), Some((&cite1, &cited)), xk(&w.f), w.payer(&w.w, &f), None).unwrap();
                assert_eq!(said, right);
                assert!(accepted(&b, &w.keys), "case {case}: row {at} at {stated} against {c}: the model's verdict ({right}) is not the script's");
                let other = reserve_answer_price(&w.lib, &q, s, SEED, &d, pt, &w.script("KpfResAnswerPrice"), Some((&cite1, &cited)), xk(&w.f), w.payer(&w.w, &f), Some(!right));
                assert!(other.is_err() || !accepted(&other.unwrap().0, &w.keys), "case {case}: row {at}: the script takes the other verdict");
                if right { prices_right += 1 } else { prices_wrong += 1 }
            }
        }
    }
    println!("ends: {rights} right, {wrongs} wrong; prices: {prices_right} right, {prices_wrong} wrong");
    assert!(rights >= 8 && wrongs >= 8 && prices_right >= 2 && prices_wrong >= 2, "both verdicts are met: {rights} {wrongs} {prices_right} {prices_wrong}");
}

#[test]
fn what_is_kept_of_a_reserve_a_note_and_a_withdrawal_reads_back_as_it_was_written() {
    use kpf_protocol::posobj::{PosObj, Host};
    let w = world();
    let reserve = w.reserve();
    let s = &reserve.s;
    let (st, d) = s.draw(KAS1, PRICES, T0, reserve.value as i64).unwrap();
    let leg = XLeg { market: w.markets[0].id(), committee: w.markets[0].committee_id, scale: w.markets[0].p.scale, price_max: w.markets[0].p.price_max, size: 500 * w.markets[0].p.scale, dir: LONG, entry: P10 };
    let position = Position { t: w.terms(), legs: vec![leg, XLeg { dir: -LONG, ..leg }], a_key: xk(&w.w), b_key: xk(&w.c), a_margin: 50 * KAS1, b_margin: 3, cooldown: 9_000_000, dispute_period: 600, bond_bps: 1_000, a_counter_margin: 7, b_counter_margin: 9, reserve: Some(s.sid) };
    let plain = Position { reserve: None, legs: vec![], ..position.clone() };
    let all = vec![
        PosObj::Reserve(*s),
        PosObj::Position(position.clone()),
        PosObj::Position(plain),
        PosObj::Left(Left { sid: s.sid, legs: vec![leg, XLeg { dir: -LONG, ..leg }], key: xk(&w.w), asked: 3 * KAS1 }),
        PosObj::Left(Left { sid: s.sid, legs: vec![leg], key: xk(&w.w), asked: -3 * KAS1 }),
        PosObj::Rest(Rest { sid: s.sid, key: xk(&w.w), amount: 3 * KAS1 }),
        PosObj::Rest(Rest { sid: s.sid, key: xk(&w.w), amount: 3 * KAS1 }),
        PosObj::Statement { on: Host::Reserve(*s), st, said: said(s, &d) },
        PosObj::Pointed { on: Host::Reserve(*s), q: Pointed { st, disputer: xk(&w.w), point: 3 }, said: said(s, &d) },
    ];
    for o in &all {
        let b = o.encode();
        let back = PosObj::decode(&b).unwrap_or_else(|e| panic!("{}: {e}", o.kind()));
        assert_eq!((&back, back.hash()), (o, o.hash()), "{}", o.kind());
        // A byte more, a byte less, and another kind: refused.
        assert!(PosObj::decode(&[&b[..], &[0]].concat()).is_err() && PosObj::decode(&b[..b.len() - 1]).is_err(), "{}", o.kind());
        let mut other = b.clone();
        other[0] = if b[0] == 20 { 21 } else { 20 };
        assert!(PosObj::decode(&other).is_err(), "{} read as another kind", o.kind());
    }
    // A statement whose bytes are not of its kind (a withdrawal's 40 bytes on a position) is not one.
    let odd = PosObj::Statement { on: Host::Position(position), st: Statement { kind: KIND_POSITION_WITHDRAW, ..st }, said: said(s, &d) };
    assert!(PosObj::decode(&odd.encode()).is_err());
    assert_eq!(all[0].least_value(), s.held + RESERVE_CARRIER);
}

// ---------------------------------------------------------------- section 13, stage 2: the notes of a leaving

use kpf_protocol::reserve::{Left, Rest};
use kpf_protocol::state::SHORT;

fn fleg(w: &World, i: usize, units: i64, dir: i64, entry: i64) -> XLeg {
    let m = &w.markets[i];
    XLeg { market: m.id(), committee: held(&m.committee_id), scale: m.p.scale, price_max: m.p.price_max, size: units * m.p.scale, dir, entry }
}

/// A reserve of 100 KAS with no leg, to book legs in by hand (the statement of an entry does it: stage 4).
fn bare(w: &World) -> OLive<Reserve> {
    let x = w.reserve();
    OLive { s: Reserve { rows: [ReserveRow::EMPTY; 4].into(), basis: 0, ..x.s }, ..x }
}

/// A note that legs left, applied (whole, by the script for its number of legs): the reserve after, what was paid,
/// the IOU, and the transaction.
fn left_all(w: &World, what: &str, reserve: &OLive<Reserve>, note: &OLive<Left>) -> (OLive<Reserve>, i64, Option<Rest>, OSigned) {
    let f = [fund(xk(&w.w), 43)];
    let (b, next, rest) = apply_left(&w.lib, reserve, note, &w.script(left_script_on(&(reserve).s, (note).s.legs.len())), w.payer(&w.w, &f)).unwrap();
    let sg = signed(&format!("{what}: a note of {} applied", note.s.legs.len()), &b, &w.keys);
    let paid = (reserve.s.held - next.held).max(0);
    (nth(&sg, 0, next, reserve.daa + 1), paid, rest, sg)
}

fn left_note(reserve: &OLive<Reserve>, n: &Left, k: u8) -> OLive<Left> {
    OLive { s: n.clone(), value: NOTE_MIN as u64, id: reserve.id, op: op(60 + k), daa: 6_200 }
}

/// A leg is in the books from its entry; the note that legs left takes each out of its row and out of what the
/// legs were entered at. Whatever the order the notes are applied in, the books end as they began.
#[test]
fn the_note_that_legs_left_takes_them_out_of_the_books_whatever_the_order() {
    let w = world();
    let base = bare(&w);
    let scale = w.markets[0].p.scale;
    // Six legs of three users in three markets.
    let legs = [fleg(&w, 0, 10, LONG, P10), fleg(&w, 0, 4, SHORT, P10 * 11 / 10), fleg(&w, 1, 7, LONG, P10), fleg(&w, 1, 7, SHORT, P10 * 9 / 10), fleg(&w, 2, 3, LONG, 2 * P10), fleg(&w, 0, 5, LONG, P10 * 12 / 10)];
    let mut s = base.s;
    for l in &legs {
        s = s.booked(l).unwrap();
    }
    assert_eq!([s.rows[0].net, s.rows[0].gross, s.rows[1].net, s.rows[1].gross, s.rows[2].net, s.rows[2].gross].map(|x| x / scale), [-11, 19, 0, 14, -3, 3]);
    assert_eq!(s.basis, -183 * KAS1, "what the legs were entered at: side B's units times their entries");
    // At 10, 10 and 20 its users have lost 13 KAS between them: its equity is what it holds and those.
    assert_eq!(s.equity(&[P10, P10, 2 * P10, 0]), Some(113 * KAS1));
    // Three notes: a user's two legs of market 0; one leg, for which 3 KAS are asked; three legs of two markets.
    let sid = s.sid;
    let notes = [
        Left { sid, legs: vec![legs[0], legs[5]], key: xk(&w.w), asked: 0 },
        Left { sid, legs: vec![legs[1]], key: xk(&w.c), asked: 3 * KAS1 },
        Left { sid, legs: vec![legs[2], legs[3], legs[4]], key: xk(&w.w), asked: 0 },
    ];
    for order in [[0usize, 1, 2], [0, 2, 1], [1, 0, 2], [1, 2, 0], [2, 0, 1], [2, 1, 0]] {
        let mut reserve = OLive { s, ..base.clone() };
        for (k, i) in order.iter().enumerate() {
            let note = left_note(&reserve, &notes[*i], *i as u8);
            let (next, paid, rest, sg) = left_all(&w, &format!("legs left: note {i} in place {k}"), &reserve, &note);
            assert_eq!((paid, rest), (notes[*i].asked, None));
            if paid > 0 {
                assert!(pays(&sg, &xk(&w.c), paid));
            }
            reserve = next;
        }
        assert_eq!((reserve.s.rows, reserve.s.basis, reserve.s.held, reserve.value), ([ReserveRow::EMPTY; 4].into(), 0, 97 * KAS1, (97 * KAS1 + RESERVE_CARRIER) as u64), "order {order:?}");
    }
    // A leg that leaves at its entry with nothing asked changes nothing of the equity at that price.
    let (after, at, paid, rest) = s.left(&Left { sid, legs: vec![legs[2]], key: xk(&w.w), asked: 0 }).unwrap();
    assert_eq!((at, paid, rest, after.equity(&[P10, P10, 2 * P10, 0])), (vec![1], 0, None, s.equity(&[P10, P10, 2 * P10, 0])));
    // A note is of six legs at most (a position has no more: section 14.2): of six it is applied in one
    // transaction, the books as they began; of seven by nothing.
    let seven: Vec<XLeg> = (0..7).map(|k| fleg(&w, k % 3, 2 + k as i64, if k % 2 == 0 { LONG } else { SHORT }, P10 + k as i64 * KAS1)).collect();
    let mut t = base.s;
    for l in &seven[..6] {
        t = t.booked(l).unwrap();
    }
    let note = Left { sid, legs: seven[..6].to_vec(), key: xk(&w.c), asked: 7 * KAS1 };
    let full = OLive { s: t, ..base.clone() };
    let (end, paid, rest, _) = left_all(&w, "six legs left", &full, &left_note(&full, &note, 9));
    assert_eq!((end.s.rows, end.s.basis, end.s.held, paid, rest), ([ReserveRow::EMPTY; 4].into(), 0, 93 * KAS1, 7 * KAS1, None));
    let more = OLive { s: t.booked(&seven[6]).unwrap(), ..base.clone() };
    assert!(more.s.left(&Left { sid, legs: seven, key: xk(&w.c), asked: 0 }).is_err(), "a note of seven legs");
}

/// What a reserve does not hold goes on as an IOU; nothing is paid while it is called; and what is no
/// note of legs in its books is not applied.
#[test]
fn what_a_reserve_does_not_hold_goes_on_as_a_note_of_the_rest_and_nothing_is_paid_while_it_is_called() {
    let w = world();
    let base = bare(&w);
    let leg = fleg(&w, 0, 10, LONG, P10);
    let s = base.s.booked(&leg).unwrap();
    let reserve = OLive { s, ..base.clone() };
    let f = [fund(xk(&w.w), 43)];
    // 130 KAS are asked of a reserve that holds 100: it pays the 100, and 30 go on: the IOU, counted in
    // what the reserve owes when it is written (review 54, F94).
    let n = Left { sid: s.sid, legs: vec![leg], key: xk(&w.c), asked: 130 * KAS1 };
    let (b, next, rest) = apply_left(&w.lib, &reserve, &left_note(&reserve, &n, 0), &w.script(left_script_on(&(&reserve).s, (&left_note(&reserve, &n, 0)).s.legs.len())), w.payer(&w.w, &f)).unwrap();
    let sg = signed("legs left: more asked than the reserve holds", &b, &w.keys);
    let rest = rest.expect("the rest goes on");
    let k = sg.tx.outputs.len();
    assert_eq!((next.held, next.owed, next.rows, next.basis, rest, sg.tx.outputs[k - 1].value), (0, 30 * KAS1, [ReserveRow::EMPTY; 4].into(), 0, Rest { sid: s.sid, key: xk(&w.c), amount: 30 * KAS1 }, 100 * KAS1 as u64));
    assert_eq!(sg.tx.outputs[2].script_public_key, hash_spk(&w.lib, &rest.hash()));
    let at0 = s.left(&n).unwrap().1;
    for (what, owed) in [("the rest written and not counted", 0), ("counted twice", 60 * KAS1)] {
        let r = apply_left_as(&w.lib, &reserve, &left_note(&reserve, &n, 0), &at0, Reserve { owed, ..next }, 100 * KAS1, Some(rest), &w.script(left_script_on(&(&reserve).s, (&left_note(&reserve, &n, 0)).s.legs.len())), w.payer(&w.w, &f));
        assert!(r.is_err() || !accepted(&r.unwrap().0, &w.keys), "{what}");
    }
    // The reserve holds 50 again: the rest is paid, is owed no more, and nothing goes on.
    let funded = OLive { s: Reserve { held: 50 * KAS1, ..next }, value: (50 * KAS1 + RESERVE_CARRIER) as u64, ..nth(&sg, 0, next, 6_300) };
    let rnote = nth(&sg, 2, rest, 6_300);
    let (b, after, more) = pay_iou(&w.lib, &funded, &rnote, &w.script("KpfResPayIou"), w.payer(&w.w, &f)).unwrap();
    signed("the rest paid", &b, &w.keys);
    assert_eq!((after.held, after.owed, more), (20 * KAS1, 0, None));
    assert!(pay_iou(&w.lib, &OLive { s: Reserve { held: 0, ..next }, ..funded.clone() }, &rnote, &w.script("KpfResPayIou"), w.payer(&w.w, &f)).is_err(), "a reserve that holds nothing pays nothing");
    // It holds 10: 10 are paid, and 20 go on, still owed.
    let part = OLive { s: Reserve { held: 10 * KAS1, ..next }, value: (10 * KAS1 + RESERVE_CARRIER) as u64, ..funded.clone() };
    let (b, pafter, pmore) = pay_iou(&w.lib, &part, &rnote, &w.script("KpfResPayIou"), w.payer(&w.w, &f)).unwrap();
    signed("the rest paid in part", &b, &w.keys);
    assert_eq!((pafter.held, pafter.owed, pmore), (0, 20 * KAS1, Some(Rest { amount: 20 * KAS1, ..rest })));
    // An IOU of more than its reserve owes was never counted: it is spent, and nothing is paid (so that
    // it ends no withdrawal for good), called or not.
    for called in [0, 6_400] {
        let never = OLive { s: Reserve { owed: 29 * KAS1, called, ..funded.s }, ..funded.clone() };
        let (b, same, gone) = pay_iou(&w.lib, &never, &rnote, &w.script("KpfResPayIou"), w.payer(&w.w, &f)).unwrap();
        let sg = signed("an IOU that was never counted, spent", &b, &w.keys);
        assert_eq!((same, gone), (never.s, None));
        assert_eq!((sg.tx.outputs[0].value, &sg.tx.outputs[0].script_public_key), (never.value, &hash_spk(&w.lib, &never.s.hash())));
        assert!(!pays(&sg, &rnote.s.key, 30 * KAS1) && !pays(&sg, &rnote.s.key, 29 * KAS1));
    }

    // While the reserve is called nothing is paid here: all that a note asks goes on as the IOU, counted
    // (the call's own script pays it its share: docs 14.6); one that asks nothing is applied (the leg is out of
    // the books).
    let called = OLive { s: Reserve { called: 6_400, ..s }, ..reserve.clone() };
    // (The legs entered long before the call: what they ask is of the first class. Docs 17.8c.)
    let n = Left { legs: entered(&n.legs, 0), ..n.clone() };
    let (b, cnext, crest) = apply_left(&w.lib, &called, &left_note(&called, &n, 0), &w.script(left_script_on(&(&called).s, (&left_note(&called, &n, 0)).s.legs.len())), w.payer(&w.w, &f)).unwrap();
    let sg = signed("a note that asks, applied to a called reserve: all of it is the rest", &b, &w.keys);
    assert_eq!((cnext.held, cnext.owed, cnext.rows, cnext.basis, cnext.called), (s.held, n.asked, [ReserveRow::EMPTY; 4].into(), 0, 6_400), "nothing is paid, and what is asked is owed");
    assert_eq!(crest, Some(Rest { sid: s.sid, key: n.key, amount: n.asked }));
    assert_eq!((sg.tx.outputs[0].value, &sg.tx.outputs[0].script_public_key), (called.value, &hash_spk(&w.lib, &cnext.hash())));
    assert_eq!(out_of(&sg, &hash_spk(&w.lib, &crest.unwrap().hash())).1, NOTE_MIN as u64, "the IOU");
    assert!(!pays(&sg, &n.key, n.asked.min(s.held)), "a called reserve pays no note");
    let (open_next, at, paid, open_rest) = s.left(&n).unwrap();
    let r = apply_left_as(&w.lib, &called, &left_note(&called, &n, 0), &at, Reserve { called: 6_400, ..open_next }, paid, open_rest, &w.script(left_script_on(&(&called).s, (&left_note(&called, &n, 0)).s.legs.len())), w.payer(&w.w, &f));
    assert!(r.is_err() || !accepted(&r.unwrap().0, &w.keys), "a called reserve pays a note");
    let at_c = called.s.left(&n).unwrap().1;
    for (what, reserve_after, note_after) in [
        ("the rest is not counted", Reserve { owed: 0, ..cnext }, crest),
        ("counted twice", Reserve { owed: 2 * n.asked, ..cnext }, crest),
        ("a note of a sompi more", cnext, Some(Rest { amount: n.asked + 1, ..crest.unwrap() })),
    ] {
        let r = apply_left_as(&w.lib, &called, &left_note(&called, &n, 0), &at_c, reserve_after, 0, note_after, &w.script(left_script_on(&(&called).s, (&left_note(&called, &n, 0)).s.legs.len())), w.payer(&w.w, &f));
        assert!(r.is_err() || !accepted(&r.unwrap().0, &w.keys), "{what}");
    }
    let quiet = Left { asked: 0, ..n.clone() };
    let (b, out, _) = apply_left(&w.lib, &called, &left_note(&called, &quiet, 1), &w.script(left_script_on(&(&called).s, (&left_note(&called, &quiet, 1)).s.legs.len())), w.payer(&w.w, &f)).unwrap();
    signed("legs left a called reserve's books, nothing asked", &b, &w.keys);
    assert_eq!((out.rows, out.basis, out.called), ([ReserveRow::EMPTY; 4].into(), 0, 6_400));
    // An IOU is not paid by this script while its reserve is called.
    assert!(pay_iou(&w.lib, &OLive { s: Reserve { called: 6_400, ..funded.s }, ..funded.clone() }, &rnote, &w.script("KpfResPayIou"), w.payer(&w.w, &f)).is_err(), "a called reserve pays an IOU in full");

    // What is not applied: a leg that is in no row; a leg larger than its row has; a leg read out of another row;
    // the books left with the leg in them; what the legs were entered at left as it was.
    let other = Left { legs: vec![fleg(&w, 1, 10, LONG, P10)], ..quiet.clone() };
    assert!(apply_left(&w.lib, &reserve, &left_note(&reserve, &other, 2), &w.script(left_script_on(&(&reserve).s, (&left_note(&reserve, &other, 2)).s.legs.len())), w.payer(&w.w, &f)).is_err());
    let big = Left { legs: vec![fleg(&w, 0, 11, LONG, P10)], ..quiet.clone() };
    assert!(apply_left(&w.lib, &reserve, &left_note(&reserve, &big, 3), &w.script(left_script_on(&(&reserve).s, (&left_note(&reserve, &big, 3)).s.legs.len())), w.payer(&w.w, &f)).is_err());
    let (good, at, _, _) = s.left(&quiet).unwrap();
    let lies: Vec<(&str, Vec<usize>, Reserve)> = vec![
        ("the leg read out of another row", vec![1], good),
        ("the leg left in its row", at.clone(), Reserve { rows: s.rows, ..good }),
        ("what the legs were entered at left as it was", at.clone(), Reserve { basis: s.basis, ..good }),
        ("more held than there was", at.clone(), Reserve { held: good.held + 1, ..good }),
    ];
    for (what, at, next) in lies {
        let r = apply_left_as(&w.lib, &reserve, &left_note(&reserve, &quiet, 4), &at, next, 0, None, &w.script(left_script_on(&(&reserve).s, (&left_note(&reserve, &quiet, 4)).s.legs.len())), w.payer(&w.w, &f));
        assert!(r.is_err() || !accepted(&r.unwrap().0, &w.keys), "{what}");
    }
    let (b, _, _) = apply_left_as(&w.lib, &reserve, &left_note(&reserve, &quiet, 4), &at, good, 0, None, &w.script(left_script_on(&(&reserve).s, (&left_note(&reserve, &quiet, 4)).s.legs.len())), w.payer(&w.w, &f)).unwrap();
    assert!(accepted(&b, &w.keys), "the control");
    // A note of two legs is applied by the script of two to six, in one transaction: both legs out and what is
    // asked paid. There is no state of the books between the two (review 48, F76): with one leg left in, with
    // the other's row as it was, or by the script of one leg, it is refused.
    let two = fleg(&w, 1, 3, SHORT, P10);
    let both = OLive { s: s.booked(&two).unwrap(), ..reserve.clone() };
    let pair = Left { sid: s.sid, legs: vec![leg, two], key: xk(&w.c), asked: 4 * KAS1 };
    let pnote = left_note(&both, &pair, 5);
    let (done, at, paid, rest) = both.s.left(&pair).unwrap();
    assert_eq!((done.rows, done.basis, done.held, paid, rest), ([ReserveRow::EMPTY; 4].into(), 0, 96 * KAS1, 4 * KAS1, None));
    let (b, _, _) = apply_left_as(&w.lib, &both, &pnote, &at, done, paid, None, &w.script(left_script_on(&(&both).s, (&pnote).s.legs.len())), w.payer(&w.w, &f)).unwrap();
    signed("a note of two legs applied whole", &b, &w.keys);
    let half = Reserve { rows: s.rows, basis: s.basis, ..done };
    let r = apply_left_as(&w.lib, &both, &pnote, &at, half, paid, None, &w.script(left_script_on(&(&both).s, (&pnote).s.legs.len())), w.payer(&w.w, &f));
    assert!(r.is_err() || !accepted(&r.unwrap().0, &w.keys), "one leg left in the books");
    let r = apply_left_as(&w.lib, &both, &pnote, &[at[0], at[0]], done, paid, None, &w.script(left_script_on(&(&both).s, (&pnote).s.legs.len())), w.payer(&w.w, &f));
    assert!(r.is_err() || !accepted(&r.unwrap().0, &w.keys), "the second leg read out of the first's row");
    assert!(apply_left(&w.lib, &both, &pnote, &w.script(left_script_on(&(&both).s, 1)), w.payer(&w.w, &f)).is_err() || !accepted(&apply_left(&w.lib, &both, &pnote, &w.script(left_script_on(&(&both).s, 1)), w.payer(&w.w, &f)).unwrap().0, &w.keys), "by the script of one leg");
}

/// Until the note that legs left is applied the books have legs that are gone: what they lost reads as the reserve's
/// equity. A withdrawal stated meanwhile is ended by that note, whatever it asks; and by an IOU, which is
/// what the reserve owes and its books do not say.
#[test]
fn a_note_that_legs_left_or_a_note_of_the_rest_that_is_not_applied_ends_a_withdrawal() {
    let w = world();
    let base = bare(&w);
    // A user is short 10 units from 10: the reserve's side is long them.
    let leg = fleg(&w, 0, 10, SHORT, P10);
    // (It owes 5 KAS by an IOU, which it counted when the note was written.)
    let s = Reserve { owed: 5 * KAS1, ..base.s.booked(&leg).unwrap() };
    let reserve = OLive { s, ..base.clone() };
    // The leg left at 12; its note is not applied. At 12 the books read 20 KAS gained, and the owner withdraws on them.
    let at12 = [P10 * 12 / 10, 0, 0, 0];
    assert_eq!(s.equity(&at12), Some(120 * KAS1));
    let (st, d) = s.draw(s.draw_max(&at12), at12, T0, reserve.value as i64).unwrap();
    let live = w.stated(&reserve, &st, &said(&reserve.s, &d));
    let f = [fund(xk(&w.w), 37)];
    let script = w.script("KpfResVoidWithdrawByNote");
    let note = OLive { s: Left { sid: s.sid, legs: vec![leg], key: xk(&w.w), asked: 0 }, value: NOTE_MIN as u64, id: reserve.id, op: op(70), daa: 6_400 };
    let b = void_withdraw_by_note_left(&w.lib, &live, &st, None, &s, &note, &script, xk(&w.w), w.payer(&w.w, &f)).unwrap();
    let sg = signed("a withdrawal ended by a note that legs left", &b, &w.keys);
    assert_eq!((sg.tx.outputs[0].value, &sg.tx.outputs[0].script_public_key), (reserve.value, &hash_spk(&w.lib, &s.hash())), "the reserve again");
    assert_eq!(sg.tx.outputs[2].script_public_key, hash_spk(&w.lib, &note.s.hash()), "the note goes on as it is");
    // One that landed after the statement ends nothing, nor one to another reserve.
    assert!(void_withdraw_by_note_left(&w.lib, &live, &st, None, &s, &OLive { daa: 6_520, ..note.clone() }, &script, xk(&w.w), w.payer(&w.w, &f)).is_err());
    let elsewhere = OLive { s: Left { sid: [0x44; 32], ..note.s.clone() }, ..note.clone() };
    assert!(void_withdraw_by_note_left(&w.lib, &live, &st, None, &s, &elsewhere, &script, xk(&w.w), w.payer(&w.w, &f)).is_err());
    // An IOU that is not paid ends a withdrawal too.
    let rest = OLive { s: Rest { sid: s.sid, key: xk(&w.w), amount: 5 * KAS1 }, value: NOTE_MIN as u64, id: reserve.id, op: op(71), daa: 6_400 };
    let b = void_withdraw_by_note_iou(&w.lib, &live, &st, None, &s, &rest, &script, xk(&w.w), w.payer(&w.w, &f)).unwrap();
    signed("a withdrawal ended by an IOU", &b, &w.keys);
    // One of more than the reserve owes was never counted: it ends no withdrawal (review 55, F96), and is spent for nothing.
    let never = OLive { s: Rest { amount: 5 * KAS1 + 1, ..rest.s }, ..rest.clone() };
    assert!(void_withdraw_by_note_iou(&w.lib, &live, &st, None, &s, &never, &script, xk(&w.w), w.payer(&w.w, &f)).is_err());
    let mut t = b.clone();
    for o in t.tx.outputs.iter_mut().filter(|o| o.script_public_key == hash_spk(&w.lib, &rest.s.hash())) {
        o.script_public_key = hash_spk(&w.lib, &never.s.hash());
    }
    assert!(!accepted(&t, &w.keys), "an IOU that was never counted ends a withdrawal");
    // A note of other legs than the object shown is no such note: the transaction of the one, with the other's legs.
    let (mut t, other) = (b.clone(), Rest { amount: 6 * KAS1, ..rest.s });
    t.tx.outputs[2].script_public_key = hash_spk(&w.lib, &other.hash());
    assert!(!accepted(&t, &w.keys), "the note is written on as another");
}

// ---------------------------------------------------------------- section 13, stage 3: a reserve-backed position's own statements

use kpf_protocol::backed::{CSaid, ALL, KIND_C_LEG_CLOSE, KIND_C_LIQUIDATE, KIND_C_WITHDRAW};

/// A reserve-backed position of the user's (`w`) under the reserve: its coins, its legs, nothing of the clearing side.
/// Futures legs as they stand in a reserve-backed position they entered at `t`: each says that time where the leg given has
/// its committee (docs 17.2). A token leg names its vault there, and is as it is. (A position made by hand with the
/// legs as `fleg` gives them says a time that no call's is near: under a call its legs are young.)
fn entered(legs: &[XLeg], t: i64) -> Vec<XLeg> {
    legs.iter().map(|l| if l.dir == kpf_protocol::backed::DIR_SPOT { *l } else { kpf_protocol::backed::leg_entered(l, t) }).collect()
}

fn cov(w: &World, reserve: &OLive<Reserve>, legs: &[XLeg], coins: i64) -> OLive<Position> {
    let s = Position { t: w.terms(), legs: legs.to_vec(), a_key: xk(&w.w), b_key: xk(&w.c), a_margin: coins, b_margin: 0, cooldown: 0, dispute_period: 600, bond_bps: 1_000, a_counter_margin: legs.len() as i64, b_counter_margin: 0, reserve: Some(reserve.s.sid) };
    OLive { s, value: coins as u64, id: reserve.id, op: op(80), daa: 6_100 }
}

/// The statement `st` stated on the position as it is given (what the script of a statement takes, it takes).
fn pos_stated(w: &World, pos: &OLive<Position>, st: &Statement, said: &[u8]) -> OLive<Statement> {
    let who = if st.stater_key == xk(&w.c) { &w.c } else if st.stater_key == xk(&w.f) { &w.f } else { &w.w };
    let f = [fund(xk(who), 34)];
    let b = position_state(&w.lib, pos, &w.script("KpfStmtState"), st, said, w.payer(who, &f)).unwrap();
    let sg = b.sign(&w.keys).expect("stated");
    let v = kpf_protocol::verify::verify(&sg.tx, &sg.entries);
    assert!(v.is_ok(), "the statement is stated: {:?}", v.errors());
    nth(&sg, 0, *st, 6_510)
}

/// Whether the statement `st` on the position is taken when stated (step 1: not by a key its kind is not stated by).
fn pos_state_taken(w: &World, pos: &OLive<Position>, st: &Statement, said: &[u8]) -> bool {
    let who = if st.stater_key == xk(&w.c) { &w.c } else if st.stater_key == xk(&w.f) { &w.f } else { &w.w };
    let f = [fund(xk(who), 34)];
    position_state(&w.lib, pos, &w.script("KpfStmtState"), st, said, w.payer(who, &f)).is_ok_and(|b| accepted(&b, &w.keys))
}

/// The end of a statement, disputed and answered: the model's verdict is taken, the other refused.
fn end_answered(w: &World, what: &str, pos: &OLive<Position>, live: &OLive<Statement>, s: &CSaid, want: bool) {
    let f = [fund(xk(&w.w), 35)];
    let q = w.pointed(live, 0);
    let (b, right) = backed_answer_withdraw_close(&w.lib, &q, &pos.s, s, &w.script(match live.s.kind { 12 => "KpfBackedAnswerSplit", 13 => "KpfBackedAnswerMark", 14 | 15 => "KpfBackedAnswerTokenOut", _ => "KpfBackedAnswerWithdrawClose" }), xk(&w.f), w.payer(&w.w, &f), None).unwrap();
    assert_eq!(right, want, "{what}");
    signed(&format!("{what}: the end answered {}", if right { "right" } else { "wrong" }), &b, &w.keys);
    let (b, _) = backed_answer_withdraw_close(&w.lib, &q, &pos.s, s, &w.script(match live.s.kind { 12 => "KpfBackedAnswerSplit", 13 => "KpfBackedAnswerMark", 14 | 15 => "KpfBackedAnswerTokenOut", _ => "KpfBackedAnswerWithdrawClose" }), xk(&w.f), w.payer(&w.w, &f), Some(!want)).unwrap();
    assert!(!accepted(&b, &w.keys), "{what}: the other verdict is taken");
}

/// A statement of the rule's on a reserve-backed position, stated (with `backed_state`), and applied after its dispute period.
#[allow(clippy::too_many_arguments)]
fn c_applied(w: &World, what: &str, pos: &OLive<Position>, kind: i64, amount: i64, skip: i64, a: &[i64], stater_key: &Keypair) -> (OLive<Statement>, CSaid, kpf_protocol::backed::COutcome, OSigned) {
    let f = [fund(xk(stater_key), 33)];
    let (b, st, s, o) = backed_state(&w.lib, pos, &w.script("KpfStmtState"), kind, amount, skip, a, T0, xk(stater_key), w.payer(stater_key, &f)).unwrap();
    let sg = signed(&format!("{what}: stated"), &b, &w.keys);
    assert_eq!(pos.s.c_wrong_point(kind, &s, &st.stater_key, &st.outs, pos.value as i64, T0, a), None, "{what}");
    let live = nth(&sg, 0, st, 6_510);
    let b = stated_apply(&w.lib, &live, &w.script("KpfStmtApply"), w.payer(stater_key, &f)).unwrap();
    let sg2 = signed(&format!("{what}: applied"), &b, &w.keys);
    (live, s, o, sg2)
}

fn out_of<'a>(sg: &'a OSigned, spk: &kaspa_consensus_core::tx::ScriptPublicKey) -> (usize, u64) {
    let k = sg.tx.outputs.iter().position(|o| &o.script_public_key == spk).expect("the output");
    (k, sg.tx.outputs[k].value)
}

/// The two legs of the tests: long 10 units of market 0 from 10, short 5 of market 1 from 10.
/// Whether the transaction pays exactly `value` to the key (the payer's change goes to a key too).
fn pays(sg: &OSigned, key: &[u8; 32], value: i64) -> bool {
    sg.tx.outputs.iter().any(|o| o.script_public_key == p2pk_spk(key) && o.value == value as u64)
}

fn two_legs(w: &World) -> Vec<XLeg> {
    vec![fleg(w, 0, 10, LONG, P10), fleg(w, 1, 5, SHORT, P10)]
}

/// A take leaves the coins at the maintenance of what the legs are worth and at what the legs that lost have lost:
/// what a leg gained is no coin.
#[test]
fn a_withdrawal_from_a_reserve_backed_position_leaves_the_coins_at_the_maintenance_and_at_what_its_legs_lost() {
    let w = world();
    let reserve = bare(&w);
    let pos = cov(&w, &reserve, &two_legs(&w), 100 * KAS1);
    // At 12 and 11: the long gained 20, the short lost 5. Worth 120 and 55: 5.5 % of 175 is 9.625; and the 5.
    let a = [P10 * 12 / 10, P10 * 11 / 10];
    // And a note's least, which is no coin of the position's (review 47, F75).
    let keep = 9_625 * KAS1 / 1_000 + 5 * KAS1 + NOTE_MIN;
    let max = 100 * KAS1 - keep;
    let f = [fund(xk(&w.w), 33)];
    assert!(backed_state(&w.lib, &pos, &w.script("KpfStmtState"), KIND_C_WITHDRAW, max + 1, 0, &a, T0, xk(&w.w), w.payer(&w.w, &f)).is_err(), "a sompi more");
    assert!(backed_state(&w.lib, &pos, &w.script("KpfStmtState"), KIND_C_WITHDRAW, max, 0, &a, T0, xk(&w.c), w.payer(&w.c, &f)).is_err(), "by another key");
    let (live, s, o, sg) = c_applied(&w, "a withdrawal", &pos, KIND_C_WITHDRAW, max, 0, &a, &w.w);
    let after = o.after.clone().unwrap();
    assert_eq!((after.a_margin, after.legs.clone(), sg.tx.outputs[0].value, &sg.tx.outputs[0].script_public_key), (keep, pos.s.legs.clone(), keep as u64, &hash_spk(&w.lib, &after.hash())));
    assert!(pays(&sg, &xk(&w.w), max));
    end_answered(&w, "a withdrawal", &pos, &live, &s, true);
    // A sompi more, stated all the same: its end is wrong.
    let more = CSaid { amount: max + 1, ..s.clone() };
    let outs = Outs::of(&[Out { key: false, to: pos.s.c_hash(keep - 1, &pos.s.legs_root()), value: keep - 1 }, Out { key: true, to: xk(&w.w), value: max + 1 }]).unwrap();
    let lie = Statement { arg: more.arg(), outs, ..live.s };
    assert_eq!(pos.s.c_wrong_point(KIND_C_WITHDRAW, &more, &lie.stater_key, &lie.outs, pos.value as i64, T0, &a), Some(0));
    end_answered(&w, "a withdrawal of a sompi more", &pos, &pos_stated(&w, &pos, &lie, &more.said()), &more, false);
    // The rule's take paid to another key: wrong.
    let outs = Outs::of(&[live.s.outs.list()[0], Out { key: true, to: xk(&w.f), value: max }]).unwrap();
    let lie = Statement { outs, ..live.s };
    end_answered(&w, "a withdrawal paid to another", &pos, &pos_stated(&w, &pos, &lie, &s.said()), &s, false);
}

/// A leaving is of one leg or of all. A leg that gained leaves alone where the coins that stay are at the
/// maintenance of the legs that stay and at what they have lost; one that lost, where the coins pay what it lost.
/// Of all, the reserve is asked the net, once. What a leaving writes is one note; applied, the books lose the legs.
#[test]
fn a_leaving_of_one_leg_or_of_all_writes_one_note_and_the_books_lose_the_legs() {
    let w = world();
    let legs = two_legs(&w);
    let base = bare(&w);
    let reserve = OLive { s: base.s.booked(&legs[0]).unwrap().booked(&legs[1]).unwrap(), ..base.clone() };
    let a = [P10 * 12 / 10, P10 * 11 / 10];
    let f = [fund(xk(&w.w), 43)];

    // (a) The long, which gained 20, leaves alone from a position of 100 KAS: asked 20 less 1 % of its 120.
    let pos = cov(&w, &reserve, &legs, 100 * KAS1);
    let (live, s, o, sg) = c_applied(&w, "a leg that gained leaves alone", &pos, KIND_C_LEG_CLOSE, 0, 1, &a, &w.w);
    let (after, note) = (o.after.clone().unwrap(), o.note.clone().unwrap());
    assert_eq!((note.asked, note.legs.clone(), note.key, after.a_margin, after.legs.clone()), (188 * KAS1 / 10, vec![legs[0]], xk(&w.w), 100 * KAS1, vec![legs[1]]));
    assert_eq!((sg.tx.outputs[0].value, &sg.tx.outputs[0].script_public_key), (100 * KAS1 as u64, &hash_spk(&w.lib, &after.hash())));
    let (k, v) = out_of(&sg, &hash_spk(&w.lib, &note.hash()));
    // (Docs 15.21: the note holds, besides its least, 5 KAS of the statement's bond for its user.)
    assert_eq!(v, (NOTE_MIN + kpf_protocol::reserve::NOTE_BACK) as u64);
    end_answered(&w, "a leg that gained leaves alone", &pos, &live, &s, true);
    let (b, next, rest) = apply_left(&w.lib, &reserve, &nth(&sg, k, note.clone(), 6_600), &w.script(left_script_on(&(&reserve).s, (&nth(&sg, k, note.clone(), 6_600)).s.legs.len())), w.payer(&w.w, &f)).unwrap();
    let ap = signed("its note applied", &b, &w.keys);
    // (The short stays in the row it was booked in; the long's row is no market's again.)
    let alone = base.s.booked(&legs[1]).unwrap();
    assert_eq!((next.rows[0], next.rows[1], next.basis, next.held, rest), (ReserveRow::EMPTY, alone.rows[0], alone.basis, 100 * KAS1 - note.asked, None));
    assert!(pays(&ap, &xk(&w.w), note.asked + kpf_protocol::reserve::NOTE_BACK), "what the reserve pays, and what the note held for its user (docs 15.21)");

    // (b) From a position of 5 KAS it does not leave alone (the short that stays asks 3.025 and lost 5). All
    // leave: the net is 15, less 1 % of the 175 they are worth; the user has its coins.
    let poor = cov(&w, &reserve, &legs, 5 * KAS1);
    assert!(backed_state(&w.lib, &poor, &w.script("KpfStmtState"), KIND_C_LEG_CLOSE, 0, 1, &a, T0, xk(&w.w), w.payer(&w.w, &f)).is_err());
    let (live, s, o, sg) = c_applied(&w, "every leg leaves", &poor, KIND_C_LEG_CLOSE, 0, ALL, &a, &w.w);
    let note = o.note.clone().unwrap();
    assert_eq!((o.after.clone(), o.paid, note.asked, note.legs.clone()), (None, 5 * KAS1, 1_325 * KAS1 / 100, legs.clone()));
    assert_eq!(out_of(&sg, &hash_spk(&w.lib, &note.hash())).1, (NOTE_MIN + kpf_protocol::reserve::NOTE_BACK) as u64);
    end_answered(&w, "every leg leaves", &poor, &live, &s, true);
    let (k, _) = out_of(&sg, &hash_spk(&w.lib, &note.hash()));
    let (end, paid, rest, _) = left_all(&w, "the note of every leg", &reserve, &nth(&sg, k, note.clone(), 6_600));
    assert_eq!((end.s.rows, end.s.basis, end.s.held, paid, rest), ([ReserveRow::EMPTY; 4].into(), 0, 100 * KAS1 - note.asked, note.asked, None));
    // The lie the second test is for: the long leaves alone from the poor position, and is asked for.
    let rows = poor.s.c_trace(&a, 1).unwrap();
    let lone = CSaid { amount: 0, skip: 1, lc: kpf_protocol::backed::chain_of_one(&legs[0]), head: poor.s.c_head(), rows };
    let asked = Left { sid: reserve.s.sid, legs: vec![legs[0]], key: xk(&w.w), asked: 188 * KAS1 / 10 };
    let outs = Outs::with_notes(&[(Out { key: false, to: poor.s.c_hash(5 * KAS1, &lone.rows[1].h), value: 5 * KAS1 }, false), (Out { key: false, to: asked.hash(), value: NOTE_MIN }, true)]).unwrap();
    let lie = Statement { kind: KIND_C_LEG_CLOSE, arg: lone.arg(), outs, ..live.s };
    assert_eq!(poor.s.c_wrong_point(KIND_C_LEG_CLOSE, &lone, &lie.stater_key, &lie.outs, poor.value as i64, T0, &a), Some(0));
    end_answered(&w, "a leg that gained leaves alone from coins that do not hold the other", &poor, &pos_stated(&w, &poor, &lie, &lone.said()), &lone, false);

    // (c) The short, which lost 5, leaves alone: the position pays the 5, and the note holds them.
    let (live, s, o, sg) = c_applied(&w, "a leg that lost leaves alone", &pos, KIND_C_LEG_CLOSE, 0, 2, &a, &w.w);
    let (after, note) = (o.after.clone().unwrap(), o.note.clone().unwrap());
    assert_eq!((note.asked, after.a_margin, after.legs.clone(), sg.tx.outputs[0].value), (-5 * KAS1, 95 * KAS1, vec![legs[0]], 95 * KAS1 as u64));
    let (k, v) = out_of(&sg, &hash_spk(&w.lib, &note.hash()));
    // (What the position paid, and the 5 KAS of the statement's bond the note holds for its user: docs 15.21.)
    assert_eq!(v, (NOTE_MIN + 5 * KAS1 + kpf_protocol::reserve::NOTE_BACK) as u64);
    end_answered(&w, "a leg that lost leaves alone", &pos, &live, &s, true);
    let (b, next, rest) = apply_left(&w.lib, &reserve, &nth(&sg, k, note.clone(), 6_600), &w.script(left_script_on(&(&reserve).s, (&nth(&sg, k, note.clone(), 6_600)).s.legs.len())), w.payer(&w.w, &f)).unwrap();
    let ap = signed("the note of a leg that lost applied", &b, &w.keys);
    assert_eq!((next.rows, next.basis, next.held, rest, ap.tx.outputs[0].value), (base.s.booked(&legs[0]).unwrap().rows, base.s.booked(&legs[0]).unwrap().basis, 105 * KAS1, None, (105 * KAS1 + RESERVE_CARRIER) as u64));

    // (d) Every leg leaves at a net loss (9 and 11: 10 and 5 lost): the position pays 15, the user has 85.
    let down = [P10 * 9 / 10, P10 * 11 / 10];
    let (_, _, o, sg) = c_applied(&w, "every leg leaves at a loss", &pos, KIND_C_LEG_CLOSE, 0, ALL, &down, &w.w);
    let note = o.note.clone().unwrap();
    assert_eq!((o.paid, note.asked, out_of(&sg, &hash_spk(&w.lib, &note.hash())).1), (85 * KAS1, -15 * KAS1, (NOTE_MIN + 15 * KAS1 + kpf_protocol::reserve::NOTE_BACK) as u64));
    // (e) From 10 KAS: the coins pay as far as they go, a note's least staying with the user.
    let thin = cov(&w, &reserve, &legs, 10 * KAS1);
    let (_, _, o, _) = c_applied(&w, "every leg leaves from coins that do not pay", &thin, KIND_C_LEG_CLOSE, 0, ALL, &down, &w.w);
    assert_eq!((o.paid, o.note.clone().unwrap().asked), (NOTE_MIN, -(10 * KAS1 - NOTE_MIN)));
    // A leg that lost more than the coins does not leave alone.
    assert!(backed_state(&w.lib, &cov(&w, &reserve, &legs, 4 * KAS1), &w.script("KpfStmtState"), KIND_C_LEG_CLOSE, 0, 2, &a, T0, xk(&w.w), w.payer(&w.w, &f)).is_err());
    // Nobody but the user states a leaving.
    assert!(backed_state(&w.lib, &pos, &w.script("KpfStmtState"), KIND_C_LEG_CLOSE, 0, ALL, &a, T0, xk(&w.c), w.payer(&w.c, &f)).is_err());
}

/// A step of the user's liquidation: below its maintenance on the net; the leg named lost and the coins pay what
/// it lost and the fee, and it leaves; else every leg leaves. Not of a user that stands; not naming a leg that
/// gained while another lost.
#[test]
fn a_liquidation_of_a_reserve_backed_positions_liquidation_takes_a_leg_that_lost_or_every_leg() {
    let w = world();
    let base = bare(&w);
    let f = [fund(xk(&w.f), 33)];
    let liq = w.terms().liq_fee_bps;
    // Long 10 of market 0 from 10, long 2 of market 1 from 10; 9.9 KAS. At 9.5 and 10: 5 lost; worth 95 and 20;
    // 4.5 % of 115 is 5.175, and the position stands at 4.9.
    let legs = vec![fleg(&w, 0, 10, LONG, P10), fleg(&w, 1, 2, LONG, P10)];
    let reserve = OLive { s: base.s.booked(&legs[0]).unwrap().booked(&legs[1]).unwrap(), ..base.clone() };
    let a = [P10 * 95 / 100, P10];
    let pos = cov(&w, &reserve, &legs, 99 * KAS1 / 10);
    let fee = 95 * KAS1 / 10_000 * liq;
    let (live, s, o, sg) = c_applied(&w, "a step: the leg that lost leaves", &pos, KIND_C_LIQUIDATE, 0, 1, &a, &w.c);
    let (after, note) = (o.after.clone().unwrap(), o.note.clone().unwrap());
    assert_eq!((s.amount, o.fee, note.asked, after.a_margin, after.legs.clone()), (fee, fee, -5 * KAS1, 99 * KAS1 / 10 - 5 * KAS1 - fee, vec![legs[1]]));
    assert_eq!((sg.tx.outputs[0].value, out_of(&sg, &hash_spk(&w.lib, &note.hash())).1), ((99 * KAS1 / 10 - 5 * KAS1 - fee) as u64, (NOTE_MIN + 5 * KAS1) as u64));
    end_answered(&w, "a step", &pos, &live, &s, true);
    // The fee stated a sompi more: wrong.
    let more = CSaid { amount: fee + 1, ..s.clone() };
    let lie = Statement { arg: more.arg(), ..live.s };
    end_answered(&w, "a step with another fee", &pos, &pos_stated(&w, &pos, &lie, &more.said()), &more, false);
    // Naming the leg that did not lose, while the other lost: no step.
    assert!(backed_state(&w.lib, &pos, &w.script("KpfStmtState"), KIND_C_LIQUIDATE, 0, 2, &a, T0, xk(&w.c), w.payer(&w.c, &f)).is_err());
    // A user that stands is not liquidated (10 KAS more).
    assert!(backed_state(&w.lib, &cov(&w, &reserve, &legs, 199 * KAS1 / 10), &w.script("KpfStmtState"), KIND_C_LIQUIDATE, 0, 1, &a, T0, xk(&w.c), w.payer(&w.c, &f)).is_err());

    // The coins do not pay what the leg named lost (5.1 KAS; at 9.5 and 9: 5 and 2 lost; a note's least stays): every
    // leg leaves. The coins pay 4.9 of the 7, and nothing is left for a fee.
    let low = [P10 * 95 / 100, P10 * 9 / 10];
    let small = cov(&w, &reserve, &legs, 51 * KAS1 / 10);
    let (live, s, o, sg) = c_applied(&w, "a step: every leg leaves", &small, KIND_C_LIQUIDATE, 0, 1, &low, &w.c);
    let note = o.note.clone().unwrap();
    assert_eq!((o.after.clone(), o.fee, o.paid, note.asked, note.legs.clone()), (None, 0, NOTE_MIN, -(51 * KAS1 / 10 - NOTE_MIN), legs.clone()));
    assert_eq!(out_of(&sg, &hash_spk(&w.lib, &note.hash())).1, (51 * KAS1 / 10) as u64);
    // (Docs 17.4, 17.8h.) With 5.3 the coins pay the leg named, and no fee before what the other lost: it leaves
    // alone, for no fee: the position lacks less after it than before (it is asked for one leg, not two).
    let mid = cov(&w, &reserve, &legs, 53 * KAS1 / 10);
    let (_, s1, o1, _) = c_applied(&w, "a step: the leg named leaves alone, for no fee", &mid, KIND_C_LIQUIDATE, 0, 1, &low, &w.c);
    let after1 = o1.after.clone().unwrap();
    assert_eq!((after1.legs.clone(), after1.a_margin, s1.amount, o1.note.clone().unwrap().asked), (vec![legs[1]], 53 * KAS1 / 10 - 5 * KAS1, 0, -5 * KAS1));
    end_answered(&w, "a step in which every leg leaves", &small, &live, &s, true);

    // A position of one leg: the step takes it and leaves a position of no leg, with the coins that are left. 9
    // KAS, long 10 from 10 at 9.5: 5 lost, and the fee of 95.
    let one = vec![legs[0]];
    let single = cov(&w, &OLive { s: base.s.booked(&one[0]).unwrap(), ..base.clone() }, &one, 9 * KAS1);
    let (_, s, o, _) = c_applied(&w, "a step on a position of one leg", &single, KIND_C_LIQUIDATE, 0, 1, &a[..1], &w.c);
    let after = o.after.clone().unwrap();
    assert_eq!((after.legs.len(), after.a_counter_margin, after.a_margin, s.amount, o.note.clone().unwrap().asked), (0, 0, 9 * KAS1 - 5 * KAS1 - fee, fee, -5 * KAS1));
    assert_eq!(after.b_counter_margin, 0, "a step writes no time");
}

/// The legs are counted and the position says a time (section 14.2). A take and a leaving write their own time and
/// twice the longest a statement lives, and a statement of the user's before the time the position says has a
/// wrong end; a step is held to no time. A position of no leg takes a withdrawal, stated with no row.
#[test]
fn a_reserve_backed_position_counts_its_legs_and_says_the_time_before_which_its_user_states_nothing() {
    let w = world();
    let base = bare(&w);
    let legs = two_legs(&w);
    let a = [P10, P10];
    let f = [fund(xk(&w.w), 33)];
    let pos = cov(&w, &base, &legs, 100 * KAS1);
    let life = pos.s.t.late_daa + 2 * pos.s.dispute_period;
    // A take: the position it leaves says the time.
    let (_, _, o, _) = c_applied(&w, "a withdrawal that writes its time", &pos, KIND_C_WITHDRAW, KAS1, 0, &a, &w.w);
    let after = o.after.clone().unwrap();
    assert_eq!((after.a_counter_margin, after.b_counter_margin), (2, T0 + 2 * life));
    // Before that time its user states nothing: not a withdrawal, not a leaving; a step is held to no time.
    let held = OLive { s: after.clone(), value: after.a_margin as u64, ..pos.clone() };
    for (kind, amount, skip) in [(KIND_C_WITHDRAW, KAS1, 0), (KIND_C_LEG_CLOSE, 0, 1), (KIND_C_LEG_CLOSE, 0, ALL)] {
        // (Review T31: the last time of the grid before the position's time, where it was a DAA before it.)
        assert!(backed_state(&w.lib, &held, &w.script("KpfStmtState"), kind, amount, skip, &a, T0 + 2 * life - 100, xk(&w.w), w.payer(&w.w, &f)).is_err(), "kind {kind} before the position's time");
        assert!(backed_state(&w.lib, &held, &w.script("KpfStmtState"), kind, amount, skip, &a, T0 + 2 * life, xk(&w.w), w.payer(&w.w, &f)).is_ok(), "kind {kind} at the position's time");
    }
    // Stated all the same before the time: its end is answered wrong.
    let early = Position { b_counter_margin: T0 + 1, ..pos.s.clone() };
    let early = OLive { s: early, ..pos.clone() };
    let (st, s, _) = Position { b_counter_margin: 0, ..early.s.clone() }.c_state(KIND_C_WITHDRAW, KAS1, 0, &a, T0, early.value as i64, xk(&w.w)).unwrap();
    let lie = Statement { position: early.s.hash(), ..st };
    assert_eq!(early.s.c_end_judged(KIND_C_WITHDRAW, &s, &lie.stater_key, &lie.outs, early.value as i64, T0), Some(false));
    end_answered(&w, "a withdrawal before the position's time", &early, &pos_stated(&w, &early, &lie, &s.said()), &s, false);
    // A step of a position that says a time (its user below its maintenance) is the rule's.
    let low = [P10 * 9 / 10, P10 * 11 / 10];
    let poor = cov(&w, &base, &legs, 6 * KAS1);
    let poor = OLive { s: Position { b_counter_margin: T0 + 1_000, ..poor.s.clone() }, ..poor };
    let (_, _, o, _) = c_applied(&w, "a step before the position's time", &poor, KIND_C_LIQUIDATE, 0, 1, &low, &w.c);
    assert!(o.after.is_none(), "every leg left: the coins do not pay what both lost");
    // A leaving of one leg counts one less, and writes the time.
    let (_, _, o, _) = c_applied(&w, "a leaving that counts a leg less", &pos, KIND_C_LEG_CLOSE, 0, 2, &a, &w.w);
    let after = o.after.clone().unwrap();
    assert_eq!((after.legs.len(), after.a_counter_margin, after.b_counter_margin), (1, 1, T0 + 2 * life));
    // The position's only leg leaves alone: a position of no leg is left, and it takes a withdrawal stated with no row.
    let one = cov(&w, &base, &legs[..1], 50 * KAS1);
    let (_, _, o, _) = c_applied(&w, "the only leg leaves alone", &one, KIND_C_LEG_CLOSE, 0, 1, &a[..1], &w.w);
    let none = o.after.clone().unwrap();
    assert_eq!((none.legs.len(), none.a_counter_margin, none.a_margin), (0, 0, 50 * KAS1));
    let empty = OLive { s: Position { b_counter_margin: 0, ..none.clone() }, value: 50 * KAS1 as u64, ..one.clone() };
    let (live, s, o, sg) = c_applied(&w, "a withdrawal from a position of no leg", &empty, KIND_C_WITHDRAW, 50 * KAS1 - NOTE_MIN, 0, &[], &w.w);
    assert_eq!((s.rows.len(), o.after.clone().unwrap().a_margin, sg.tx.outputs[0].value), (0, NOTE_MIN, NOTE_MIN as u64));
    end_answered(&w, "a withdrawal from a position of no leg", &empty, &live, &s, true);
    assert!(backed_state(&w.lib, &empty, &w.script("KpfStmtState"), KIND_C_WITHDRAW, 50 * KAS1 - NOTE_MIN + 1, 0, &[], T0, xk(&w.w), w.payer(&w.w, &f)).is_err(), "a note's least stays");
    assert!(backed_state(&w.lib, &empty, &w.script("KpfStmtState"), KIND_C_LEG_CLOSE, 0, ALL, &[], T0, xk(&w.w), w.payer(&w.w, &f)).is_err(), "no leaving of no leg");
    // A position whose count is not its legs', or of seven legs, is none of this form.
    assert!(Position { a_counter_margin: 1, ..pos.s.clone() }.c_check().is_err());
    let seven: Vec<XLeg> = (0..7).map(|_| legs[0]).collect();
    assert!(Position { legs: seven, a_counter_margin: 7, ..pos.s.clone() }.c_check().is_err());
}

/// The rows and the prices of a statement on a reserve-backed position are answered a point at a time; and a point nobody
/// answers costs the stater its bond.
#[test]
fn the_rows_and_prices_of_a_reserve_backed_positions_statement_are_answered_and_a_point_nobody_answers_costs_the_claimer() {
    let w = world();
    let legs = two_legs(&w);
    let base = seeded(&w);
    let reserve = OLive { s: base.s.booked(&legs[0]).unwrap().booked(&legs[1]).unwrap(), ..base.clone() };
    let a = [P10 * 12 / 10, P10 * 11 / 10];
    let pos = cov(&w, &reserve, &legs, 100 * KAS1);
    let f = [fund(xk(&w.w), 36)];
    let (live, s, _, _) = c_applied(&w, "a leaving", &pos, KIND_C_LEG_CLOSE, 0, 1, &a, &w.w);
    let row_script = w.script("KpfBackedAnswerRow");
    let chains = [[0u8; 32], s.rows[0].g];
    // Each row, disputed, is answered right; the other verdict is refused.
    for i in 1..=2i64 {
        let q = w.pointed(&live, 2 * i - 1);
        let (b, right) = backed_answer_row(&w.lib, &q, &s, 2 * i - 1, &chains[i as usize - 1], (i as usize).checked_sub(2).map(|k| &legs[k]), &legs[i as usize - 1], &row_script, xk(&w.f), w.payer(&w.w, &f), None).unwrap();
        assert!(right);
        signed(&format!("row {i} answered right"), &b, &w.keys);
        let (b, _) = backed_answer_row(&w.lib, &q, &s, 2 * i - 1, &chains[i as usize - 1], (i as usize).checked_sub(2).map(|k| &legs[k]), &legs[i as usize - 1], &row_script, xk(&w.f), w.payer(&w.w, &f), Some(false)).unwrap();
        assert!(!accepted(&b, &w.keys), "row {i} answered wrong");
    }
    // Rows that are not the rule's: the leg that leaves counted as staying; the staying leg's loss left out; a
    // chain of staying legs that passes the leg by; the leg that leaves alone named by another chain.
    let good = &s.rows;
    let mut lies: Vec<(&str, CSaid, i64)> = vec![];
    let mut r = good.clone();
    r[0].ws = r[0].w;
    lies.push(("the leg that leaves counted with those that stay", CSaid { rows: r, ..s.clone() }, 1));
    let mut r = good.clone();
    r[1].ls = 0;
    lies.push(("what the leg that stays lost left out", CSaid { rows: r, ..s.clone() }, 3));
    let mut r = good.clone();
    r[1].h = r[0].h;
    lies.push(("the leg that stays passed by", CSaid { rows: r, ..s.clone() }, 3));
    lies.push(("the leg that leaves named by another chain", CSaid { lc: kpf_protocol::backed::chain_of_one(&legs[1]), ..s.clone() }, 1));
    let mut r = good.clone();
    r[0].gl += 1;
    r[1].gl += 1;
    lies.push(("a sompi more gained by the leg that leaves", CSaid { rows: r, ..s.clone() }, 1));
    for (what, lie, point) in lies {
        let st = Statement { arg: lie.arg(), ..live.s };
        // (Whatever its end: the row is the point.)
        let wrong = pos.s.c_rows_wrong_point_by(&lie.rows, &a, &|i, l, before, row| kpf_protocol::backed::c_row_judged(&before.g, i.checked_sub(1).map(|k| &pos.s.legs[k]), l, before, row, i as i64 + 1, &lie));
        assert_eq!(wrong, Some(point), "{what}");
        let q = w.pointed(&pos_stated(&w, &pos, &st, &lie.said()), point);
        let i = ((point + 1) / 2) as usize;
        let (b, right) = backed_answer_row(&w.lib, &q, &lie, point, &chains[i - 1], i.checked_sub(2).map(|k| &legs[k]), &legs[i - 1], &row_script, xk(&w.f), w.payer(&w.w, &f), None).unwrap();
        assert!(!right, "{what}");
        signed(&format!("{what}: answered wrong"), &b, &w.keys);
        let (b, _) = backed_answer_row(&w.lib, &q, &lie, point, &chains[i - 1], i.checked_sub(2).map(|k| &legs[k]), &legs[i - 1], &row_script, xk(&w.f), w.payer(&w.w, &f), Some(true)).unwrap();
        assert!(!accepted(&b, &w.keys), "{what}: answered right");
    }
    // A price: within the tolerance of the committee's it is right, beyond it wrong.
    let cite1 = w.script("KpfPriceCite");
    let q = w.pointed(&live, 2);
    let near = w.cited(0, a[0] * 1_004 / 1_000);
    let (b, right) = backed_answer_price_seeded(&w.lib, &q, &pos.s, &s, &w.script("KpfStmtAnswerPrice"), (&cite1, &near), SEED, xk(&w.f), w.payer(&w.w, &f), None).unwrap();
    assert!(right);
    signed("a price answered right", &b, &w.keys);
    let far = w.cited(0, a[0] * 102 / 100);
    let (b, right) = backed_answer_price_seeded(&w.lib, &q, &pos.s, &s, &w.script("KpfStmtAnswerPrice"), (&cite1, &far), SEED, xk(&w.f), w.payer(&w.w, &f), None).unwrap();
    assert!(!right);
    signed("a price answered wrong", &b, &w.keys);
    // A point nobody answers: the position again, and the stater's bond is lost, half to the disputer.
    let q = w.pointed(&live, 4);
    let b = point_lapse(&w.lib, &OLive { daa: 6_520, ..q.clone() }, &w.script("KpfStmtDisputePoint"), w.payer(&w.w, &f)).unwrap();
    let sg = signed("a point of a leaving that nobody answered", &b, &w.keys);
    let bond = live.s.bond;
    assert_eq!((sg.tx.outputs[0].value, &sg.tx.outputs[0].script_public_key), (pos.value, &hash_spk(&w.lib, &pos.s.hash())));
    // (Docs 15.21: what of the bond is the note's is no part of what the point costs: the stater has it back.)
    let back = kpf_protocol::reserve::note_back(live.s.kind, bond);
    assert_eq!(back, kpf_protocol::reserve::NOTE_BACK);
    assert!(pays(&sg, &q.s.disputer, bond + (bond - back) / 2) && pays(&sg, &live.s.stater_key, back));
}

struct Xs(u64);
impl Xs {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn range(&mut self, lo: i64, hi: i64) -> i64 {
        lo + (self.next() % (hi - lo + 1) as u64) as i64
    }
}

/// On random positions of one to four legs, at random prices, with random coins: whatever the model lets be stated
/// is answered right at the engine, and the same statement with another amount, wrong.
#[test]
fn on_random_reserve_backed_positions_the_end_is_the_models() {
    let w = world();
    let base = bare(&w);
    let mut g = Xs(0x9e37_79b9_7f4a_7c15);
    let f = [fund(xk(&w.w), 33)];
    let (mut stated, mut refused) = ([0usize; 3], 0usize);
    for round in 0..70 {
        let n = g.range(1, 4) as usize;
        let legs: Vec<XLeg> = (0..n).map(|_| fleg(&w, g.range(0, 3) as usize, g.range(50, 150), if g.range(0, 1) == 0 { LONG } else { SHORT }, P10 * g.range(80, 120) / 100)).collect();
        let a: Vec<i64> = legs.iter().map(|l| l.entry * g.range(90, 110) / 100).collect();
        let worth: i64 = legs.iter().zip(&a).map(|(l, p)| l.size / w.markets[0].p.scale * p).sum();
        let kind = [KIND_C_WITHDRAW, KIND_C_LEG_CLOSE, KIND_C_LIQUIDATE][round % 3];
        // (Coins enough to take of, about what a leaving turns on, and too few to stand.)
        let pct = match kind {
            KIND_C_WITHDRAW => g.range(20, 60),
            KIND_C_LEG_CLOSE => g.range(1, 25),
            _ => g.range(1, 6),
        };
        // (No fewer than 3 KAS: a bond of less is paid back in outputs the builders fill up to what a node relays.)
        let coins = (worth * pct / 100).max(3 * KAS1);
        let pos = cov(&w, &base, &legs, coins);
        let loser = (0..n).find(|i| (legs[*i].dir == LONG) == (a[*i] < legs[*i].entry) && a[*i] != legs[*i].entry).map(|i| i as i64 + 1);
        let skip = match kind {
            KIND_C_WITHDRAW => 0,
            KIND_C_LEG_CLOSE if g.range(0, 3) == 0 => ALL,
            KIND_C_LIQUIDATE => loser.unwrap_or(1),
            _ => g.range(1, n as i64),
        };
        let amount = if kind == KIND_C_WITHDRAW { (coins * g.range(1, 40) / 100).max(1) } else { 0 };
        let who = if kind == KIND_C_LIQUIDATE { &w.c } else { &w.w };
        let Ok((_, st, s, _)) = backed_state(&w.lib, &pos, &w.script("KpfStmtState"), kind, amount, skip, &a, T0, xk(who), w.payer(who, &f)) else {
            refused += 1;
            continue;
        };
        stated[(kind - KIND_C_WITHDRAW) as usize] += 1;
        let what = format!("round {round}, kind {kind}, {n} legs, skip {skip}");
        let live = pos_stated(&w, &pos, &st, &s.said());
        end_answered(&w, &what, &pos, &live, &s, true);
        // The same with a sompi more stated as the amount: of a withdrawal, more than its outputs say; of the others,
        // not the fee.
        let more = CSaid { amount: s.amount + 1, ..s.clone() };
        let lie = Statement { arg: more.arg(), ..st };
        assert_eq!(pos.s.c_end_judged(kind, &more, &lie.stater_key, &lie.outs, pos.value as i64, T0), Some(false), "{what}");
        end_answered(&w, &format!("{what}, a sompi more"), &pos, &pos_stated(&w, &pos, &lie, &more.said()), &more, false);
    }
    println!("random reserve-backed positions: {} takes, {} leavings, {} steps stated and answered; {refused} the rule did not allow", stated[0], stated[1], stated[2]);
    assert!(stated.iter().all(|k| *k >= 5), "{stated:?}");
}


/// The life of a statement (section 14.1). A right answer is anyone's, and of the disputer's bond a quarter is the
/// stater's and a quarter whoever answered's. The statement stands again and keeps its max delay: written at or
/// after the last time to dispute (its time, its max delay and a dispute period) it is applied at once. A dispute
/// that landed after that time is dismissed by anyone, and lapses nothing.
#[test]
fn a_statement_lives_no_longer_than_its_lateness_and_two_dispute_periods() {
    let w = world();
    let base = bare(&w);
    let legs = two_legs(&w);
    let a = [P10 * 12 / 10, P10 * 11 / 10];
    let pos = cov(&w, &OLive { s: base.s.booked(&legs[0]).unwrap().booked(&legs[1]).unwrap(), ..base.clone() }, &legs, 100 * KAS1);
    let f = [fund(xk(&w.f), 36)];
    let (b, st, s, o) = backed_state(&w.lib, &pos, &w.script("KpfStmtState"), KIND_C_LEG_CLOSE, 0, 1, &a, T0, xk(&w.w), w.payer(&w.w, &[fund(xk(&w.w), 33)])).unwrap();
    let live = nth(&signed("a leaving stated", &b, &w.keys), 0, st, 6_510);
    let last = st.last_dispute();
    assert_eq!((last, st.again().max_delay, st.again().lateness(), st.again().last_dispute(), st.again().again()), (T0 + pos.s.t.late_daa + 600, kpf_protocol::thin::LATE_AGAIN + pos.s.t.late_daa, pos.s.t.late_daa, last, st.again()));
    // Its end is disputed in time, and answered right by a third party (the funder): a quarter of the disputer's
    // bond each to the stater and to it, half to the copy.
    let q = w.pointed(&live, 0);
    assert!((q.daa as i64) <= last);
    let (b, right) = backed_answer_withdraw_close(&w.lib, &q, &pos.s, &s, &w.script("KpfBackedAnswerWithdrawClose"), xk(&w.f), w.payer(&w.f, &f), None).unwrap();
    assert!(right);
    let sg = signed("the end answered right by a third party", &b, &w.keys);
    let quarter = st.bond / 4;
    assert!(pays(&sg, &xk(&w.w), quarter) && pays(&sg, &xk(&w.f), quarter));
    assert_eq!((sg.tx.outputs[0].value, &sg.tx.outputs[0].script_public_key, sg.tx.outputs[1].value), (live.value, &hash_spk(&w.lib, &st.again().hash()), w.script("KpfBackedAnswerWithdrawClose").value + (200_000 + st.bond - 2 * quarter) as u64));
    assert!(point_dismiss(&w.lib, &q, &w.script("KpfStmtDisputePoint"), xk(&w.f), w.payer(&w.f, &f)).is_err(), "a dispute in time is not dismissed");
    // The statement that stands again, written at the last time to dispute: applied at once. Written before it:
    // after a dispute period.
    for (daa, age) in [(last as u64, 0u64), (last as u64 - 1, 600)] {
        let again = nth(&sg, 0, st.again(), daa);
        let b = stated_apply(&w.lib, &again, &w.script("KpfStmtApply"), w.payer(&w.f, &f)).unwrap();
        assert_eq!(b.tx.inputs[0].sequence, age, "written at {daa}");
        let ap = signed(&format!("the statement that stands again, written at {daa}, applied"), &b, &w.keys);
        assert_eq!(&ap.tx.outputs[0].script_public_key, &hash_spk(&w.lib, &o.after.clone().unwrap().hash()));
    }
    // A dispute of the statement that stands again, landed after the last time: dismissed by anyone, a quarter of
    // its bond to the stater and a quarter to who dismissed it; it does not lapse.
    // (Of the statement written before the last time: one written at or after it is disputed by nothing.)
    assert!(point_dispute(&w.lib, &nth(&sg, 0, st.again(), last as u64), &w.script("KpfStmtDisputePoint"), xk(&w.c), 0, w.payer(&w.c, &[fund(xk(&w.c), 37)])).is_err());
    let again = nth(&sg, 0, st.again(), last as u64 - 1);
    let (b, late) = point_dispute(&w.lib, &again, &w.script("KpfStmtDisputePoint"), xk(&w.c), 0, w.payer(&w.c, &[fund(xk(&w.c), 37)])).unwrap();
    let dsg = b.sign(&w.keys).expect("disputed");
    assert!(kpf_protocol::verify::verify(&dsg.tx, &dsg.entries).is_ok(), "a dispute cannot be held to a time when it is made");
    let lq = nth(&dsg, 0, late, last as u64 + 1);
    assert!(point_lapse(&w.lib, &lq, &w.script("KpfStmtDisputePoint"), w.payer(&w.f, &f)).is_err(), "it lapses nothing");
    let b = point_dismiss(&w.lib, &lq, &w.script("KpfStmtDisputePoint"), xk(&w.f), w.payer(&w.f, &f)).unwrap();
    let ds = signed("a dispute that landed after the last time, dismissed", &b, &w.keys);
    assert!(pays(&ds, &xk(&w.w), quarter) && pays(&ds, &xk(&w.f), quarter));
    assert_eq!((ds.tx.outputs[0].value, &ds.tx.outputs[0].script_public_key), (again.value, &hash_spk(&w.lib, &st.again().hash())), "the statement again, as it stood");
    // One that landed at the last time is in time: not dismissed; it lapses (at the stater's cost, for this kind).
    let inq = nth(&dsg, 0, late, last as u64);
    assert!(point_dismiss(&w.lib, &inq, &w.script("KpfStmtDisputePoint"), xk(&w.f), w.payer(&w.f, &f)).is_err());
    let b = point_lapse(&w.lib, &inq, &w.script("KpfStmtDisputePoint"), w.payer(&w.f, &f)).unwrap();
    signed("a dispute that landed at the last time lapses", &b, &w.keys);
}

// ---------------------------------------------------------------- section 14.3: an entry stated with the reserve

use kpf_protocol::backed::{CEnterSaid, Marked, KIND_C_ENTER};

/// What the id of the reserve of these tests is the hash of beside its committee, its terms and its periods.
const SEED: [u8; 32] = [0x5e; 32];

/// A reserve of 100 KAS with no leg, whose id is what an entry holds it to: the hash of a seed, of the committee of
/// the markets, and of the terms and periods of the positions under it.
fn seeded(w: &World) -> OLive<Reserve> {
    let x = bare(w);
    let sid = kpf_protocol::reserve::reserve_sid(&SEED, &w.markets[0].committee_id, &x.s.terms(), &x.s.moving()[93..120]);
    OLive { s: Reserve { sid, ..x.s }, ..x }
}

/// An entry is stated in a transaction that spends the reserve: its books have the leg from there. The statement
/// stands on the position marked; applied, the position has the leg, counts it, and says its time. It is disputed a
/// point at a time as a reserve-backed position's statements are.
#[test]
fn an_entry_is_stated_with_the_reserve_and_the_books_have_the_leg_from_there() {
    let w = world();
    let reserve = seeded(&w);
    let pos = cov(&w, &reserve, &[], 20 * KAS1);
    let leg = fleg(&w, 0, 10, LONG, P10);
    let f = [fund(xk(&w.w), 33)];
    let enter = w.script("KpfBackedOpenLeg");
    let life = pos.s.t.late_daa + 2 * pos.s.dispute_period;
    // A position of no leg and 20 KAS; a long of 10 units from 10 enters, with 5 KAS more.
    let (b, st, said, marked, after, next) = open_leg_state(&w.lib, &pos, &reserve, &enter, SEED, raw(w.markets[0].committee_id, leg), 5 * KAS1, &[], T0, w.payer(&w.w, &f)).unwrap();
    let sg = signed("an entry stated with the reserve", &b, &w.keys);
    assert_eq!((st.kind, st.stater_key, st.position, st.held, st.bond), (KIND_C_ENTER, xk(&w.w), marked.hash(), 25 * KAS1, 25 * KAS1 / 10));
    assert_eq!((marked.0.legs.clone(), marked.0.a_margin, marked.0.a_counter_margin, marked.moving().len()), (vec![kpf_protocol::backed::leg_entered(&leg, T0)], 25 * KAS1, 1, 180));
    // (And the reserve says its time: no withdrawal before this entry is settled or ended.)
    assert_eq!((next, said.r), (Reserve { cooldown: T0 + life, ..reserve.s.booked(&leg).unwrap() }, 0), "the books have the leg");
    assert_eq!((sg.tx.outputs[0].value, &sg.tx.outputs[0].script_public_key), ((25 * KAS1 + st.bond) as u64, &hash_spk(&w.lib, &st.hash())));
    assert_eq!((sg.tx.outputs[2].value, &sg.tx.outputs[2].script_public_key), (reserve.value, &hash_spk(&w.lib, &next.hash())));
    assert_eq!(Position::c_enter_wrong_point(&marked, &said, &st.stater_key, &st.outs, st.held, T0, &[P10]), None);
    // Applied after its dispute period: the position with the leg, unmarked, counted, with its time.
    let live = nth(&sg, 0, st, 6_510);
    let b = stated_apply(&w.lib, &live, &w.script("KpfStmtApply"), w.payer(&w.w, &f)).unwrap();
    let ap = signed("the entry applied", &b, &w.keys);
    assert_eq!((after.legs.clone(), after.a_margin, after.a_counter_margin, after.b_counter_margin, after.moving().len()), (vec![kpf_protocol::backed::leg_entered(&leg, T0)], 25 * KAS1, 1, T0 + 2 * life, 171));
    assert_eq!((ap.tx.outputs[0].value, &ap.tx.outputs[0].script_public_key), (25 * KAS1 as u64, &hash_spk(&w.lib, &after.hash())));
    // The position it becomes takes a reserve-backed position's statements (after its time).
    let entered = nth(&ap, 0, after.clone(), 6_600);
    assert!(backed_state(&w.lib, &entered, &w.script("KpfStmtState"), KIND_C_LEG_CLOSE, 0, 1, &[P10], T0 + 2 * life, xk(&w.w), w.payer(&w.w, &f)).is_ok());
    // (Review T31: the last time of the grid before the position's time, where it was a DAA before it.)
    assert!(backed_state(&w.lib, &entered, &w.script("KpfStmtState"), KIND_C_LEG_CLOSE, 0, 1, &[P10], T0 + 2 * life - 100, xk(&w.w), w.payer(&w.w, &f)).is_err());

    // Its points. The end and the row, right; the other verdict refused.
    let ff = [fund(xk(&w.f), 36)];
    let q = w.pointed(&live, 0);
    let (b, right) = answer_open_leg(&w.lib, &q, &marked, &said, &w.script("KpfBackedAnswerOpenLeg"), xk(&w.f), w.payer(&w.f, &ff), None).unwrap();
    assert!(right);
    signed("the end of an entry answered right", &b, &w.keys);
    let (b, _) = answer_open_leg(&w.lib, &q, &marked, &said, &w.script("KpfBackedAnswerOpenLeg"), xk(&w.f), w.payer(&w.f, &ff), Some(false)).unwrap();
    assert!(!accepted(&b, &w.keys));
    let q = w.pointed(&live, 1);
    let (b, right) = open_leg_answer_row(&w.lib, &q, &said, 1, &[0; 32], None, &said.leg, &w.script("KpfBackedAnswerRow"), xk(&w.f), w.payer(&w.f, &ff), None).unwrap();
    assert!(right);
    signed("the row of the leg that enters answered right", &b, &w.keys);
    let (b, _) = open_leg_answer_row(&w.lib, &q, &said, 1, &[0; 32], None, &leg, &w.script("KpfBackedAnswerRow"), xk(&w.f), w.payer(&w.f, &ff), Some(false)).unwrap();
    assert!(!accepted(&b, &w.keys));
    // A point beyond the trace is of nothing: right.
    let q = w.pointed(&live, 7);
    let (b, right) = open_leg_answer_row(&w.lib, &q, &said, 7, &[0; 32], None, &leg, &w.script("KpfBackedAnswerRow"), xk(&w.f), w.payer(&w.f, &ff), None).unwrap();
    assert!(right);
    signed("a point of an entry that is of nothing", &b, &w.keys);
    // The price of the leg, its own: within the tolerance of the committee price right, beyond it wrong.
    let cite1 = w.script("KpfPriceCite");
    let q = w.pointed(&live, 2);
    let near = w.cited(0, P10 * 1_004 / 1_000);
    let (b, right) = open_leg_answer_price(&w.lib, &q, &marked, &said, &w.script("KpfStmtAnswerPrice"), (&cite1, &near), SEED, xk(&w.f), w.payer(&w.f, &ff), None).unwrap();
    assert!(right);
    signed("the price of an entry answered right", &b, &w.keys);
    let far = w.cited(0, P10 * 102 / 100);
    let (b, right) = open_leg_answer_price(&w.lib, &q, &marked, &said, &w.script("KpfStmtAnswerPrice"), (&cite1, &far), SEED, xk(&w.f), w.payer(&w.f, &ff), None).unwrap();
    assert!(!right);
    let wrong = signed("the price of an entry answered wrong", &b, &w.keys);
    assert_eq!((wrong.tx.outputs[0].value, &wrong.tx.outputs[0].script_public_key), (25 * KAS1 as u64, &hash_spk(&w.lib, &marked.hash())), "the marked position again");
    // A price nobody answers ends the entry at the cost of nobody: the marked position again, both bonds back.
    let b = point_lapse(&w.lib, &q, &w.script("KpfStmtDisputePoint"), w.payer(&w.f, &ff)).unwrap();
    let lapsed = signed("a price of an entry that nobody answered", &b, &w.keys);
    assert_eq!((lapsed.tx.outputs[0].value, &lapsed.tx.outputs[0].script_public_key), (25 * KAS1 as u64, &hash_spk(&w.lib, &marked.hash())));
    assert!(pays(&lapsed, &xk(&w.w), st.bond), "the bond of the stater back, and of the disputer (the same key here)");

    // An entry that ended is undone by anyone, for the fee of a keeper out of the coins of the position: the
    // position without the leg, and the note that the leg did not enter; applied, the books are as they were.
    let m_live: OLive<Marked> = nth(&lapsed, 0, marked.clone(), 6_700);
    let (b, back, note) = cancel_leg(&w.lib, &m_live, &w.script("KpfBackedCancelLeg"), w.payer(&w.f, &ff)).unwrap();
    let off = signed("an entry that ended, undone", &b, &w.keys);
    let fee = pos.s.t.keeper_fee_min;
    assert_eq!((back.legs.len(), back.a_counter_margin, back.a_margin, back.b_counter_margin, back.moving().len()), (0, 0, 25 * KAS1 - fee, 0, 171));
    assert_eq!((off.tx.outputs[0].value, &off.tx.outputs[0].script_public_key), ((25 * KAS1 - fee) as u64, &hash_spk(&w.lib, &back.hash())));
    assert_eq!((off.tx.outputs[2].value, &off.tx.outputs[2].script_public_key), (NOTE_MIN as u64, &hash_spk(&w.lib, &note.hash())));
    // (No output of the fee: what the transaction leaves is its funder's. Review 51, F83.)
    assert!(fee > 0 && !pays(&off, &xk(&w.f), fee));
    let booked = nth(&sg, 2, next, 6_511);
    let (b, ledger) = apply_unentered(&w.lib, &booked, &nth(&off, 2, note, 6_701), &w.script(left_script_on(&(&booked).s, 1)), w.payer(&w.f, &ff)).unwrap();
    signed("the note that the leg did not enter, applied", &b, &w.keys);
    assert_eq!((ledger.rows, ledger.basis, ledger.held, ledger.cooldown), (reserve.s.rows, reserve.s.basis, reserve.s.held, T0 + life));
}

/// What the stating of an entry refuses, and an entry of a user that does not stand; and a gain of a leg is margin
/// for the leg that enters.
#[test]
fn an_entry_is_refused_or_answered_wrong_and_a_gain_is_margin_for_it() {
    let w = world();
    let reserve = seeded(&w);
    let leg = fleg(&w, 0, 10, LONG, P10);
    let f = [fund(xk(&w.w), 33)];
    let enter = w.script("KpfBackedOpenLeg");
    let life = w.terms().late_daa + 2 * 600;
    let other_committee = XLeg { committee: [0x99; 32], ..leg };
    // A statement made by hand: the marked position, the trace, the position it becomes.
    let by_hand = |pos: &OLive<Position>, m: Marked, prices: &[i64], reserve: &OLive<Reserve>, r: usize| {
        // (The leg as it enters: it says the statement's time. The row's head has the committee of the leg given.)
        let raw = *m.0.legs.last().unwrap();
        let l = kpf_protocol::backed::leg_entered(&raw, T0);
        let m = {
            let mut legs = m.0.legs.clone();
            *legs.last_mut().unwrap() = l;
            Marked(Position { legs, ..m.0.clone() })
        };
        let rows = m.0.c_trace(prices, 0).unwrap();
        let said = CEnterSaid { add: m.0.a_margin - pos.s.a_margin, r: r as i64, leg: l, head: m.0.c_head(), place: rows.len() as i64, rows };
        let after = Position { b_counter_margin: T0 + 2 * life, ..m.0.clone() };
        let held = pos.value as i64 + said.add;
        let st = Statement { position: m.hash(), dispute_period: 600, max_delay: w.terms().late_daa, kind: KIND_C_ENTER, t0: T0, arg: said.arg(), outs: Outs::of(&[Out { key: false, to: after.hash(), value: held }]).unwrap(), bond: m.0.bond(), stater_key: xk(&w.w), held };
        let mut next = reserve.s;
        next.rows[r] = ReserveRow::of(RowHead::of(&raw), next.rows[r].net + if l.dir == LONG { -l.size } else { l.size }, next.rows[r].gross + l.size);
        next.basis += if l.dir == LONG { -(l.size / l.scale * l.entry) } else { l.size / l.scale * l.entry };
        next.cooldown = next.cooldown.max(T0 + life);
        let b = open_leg_state_as(&w.lib, pos, reserve, &enter, SEED, if raw.committee[8..] == [0u8; 24] { w.markets[0].committee_id } else { raw.committee }, &st, &said, &next, w.payer(&w.w, &f));
        (b, st, said)
    };
    let mark = |a: &Position, l: XLeg| {
        let mut legs = a.legs.clone();
        legs.push(l);
        Marked(Position { legs, a_counter_margin: a.a_counter_margin + 1, ..a.clone() })
    };
    // The control: by hand, an entry the script takes.
    let pos = cov(&w, &reserve, &[], 20 * KAS1);
    let (b, _, _) = by_hand(&pos, mark(&pos.s, leg), &[P10], &reserve, 0);
    assert!(accepted(&b.unwrap(), &w.keys), "the control");
    // Refused where it is stated: a seventh leg; before the time of the position; a count below nothing; a called
    // reserve; a row of another market, and a second row for a market that has one; a leg that is none.
    let six: Vec<XLeg> = (0..6).map(|_| leg).collect();
    let full = cov(&w, &reserve, &six, 200 * KAS1);
    assert!(full.s.c_marked(&leg, 0, T0).is_none());
    let (b, _, _) = by_hand(&full, mark(&full.s, leg), &[P10; 7], &reserve, 0);
    assert!(b.is_err() || !accepted(&b.unwrap(), &w.keys), "a seventh leg");
    let early = OLive { s: Position { b_counter_margin: T0 + 1, ..pos.s.clone() }, ..pos.clone() };
    let (b, _, _) = by_hand(&early, mark(&early.s, leg), &[P10], &reserve, 0);
    assert!(b.is_err() || !accepted(&b.unwrap(), &w.keys), "before the time of the position");
    let below = OLive { s: Position { a_counter_margin: -3, ..pos.s.clone() }, ..pos.clone() };
    let (b, _, _) = by_hand(&below, mark(&below.s, leg), &[P10], &reserve, 0);
    assert!(b.is_err() || !accepted(&b.unwrap(), &w.keys), "a count below nothing");
    let called = OLive { s: Reserve { called: 6_400, ..reserve.s }, ..reserve.clone() };
    let (b, _, _) = by_hand(&pos, mark(&pos.s, leg), &[P10], &called, 0);
    assert!(b.is_err() || !accepted(&b.unwrap(), &w.keys), "a called reserve");
    let other = OLive { s: reserve.s.booked(&fleg(&w, 1, 3, SHORT, P10)).unwrap(), ..reserve.clone() };
    let (b, _, _) = by_hand(&pos, mark(&pos.s, leg), &[P10], &other, 0);
    assert!(b.is_err() || !accepted(&b.unwrap(), &w.keys), "a row of another market");
    let has = OLive { s: reserve.s.booked(&leg).unwrap(), ..reserve.clone() };
    let (b, _, _) = by_hand(&pos, mark(&pos.s, leg), &[P10], &has, 1);
    assert!(b.is_err() || !accepted(&b.unwrap(), &w.keys), "a second row for a market that has one");
    assert!(has.s.entered(&leg, 1, T0).is_err() && has.s.entered(&leg, 0, T0).is_ok() && other.s.entered(&leg, 0, T0).is_err() && other.s.entered(&leg, 1, T0).is_ok());
    // A leg of another committee than the reserve's: the reserve's id is the hash of its committee (review 51, F80).
    assert!(open_leg_state(&w.lib, &pos, &reserve, &enter, SEED, other_committee, 0, &[], T0, w.payer(&w.w, &f)).is_err());
    let (b, _, _) = by_hand(&pos, mark(&pos.s, other_committee), &[P10], &reserve, 0);
    assert!(b.is_err() || !accepted(&b.unwrap(), &w.keys), "a leg of another committee");
    // The reserve written without its time, or with another: refused.
    let m0 = mark(&pos.s, kpf_protocol::backed::leg_entered(&leg, T0));
    let (st0, said0, _, _) = pos.s.c_enter(leg, 0, 0, &[], T0, pos.value as i64).unwrap();
    assert_eq!(st0.position, m0.hash());
    for (what, time) in [("no time written", 0), ("a time before the entry is settled", T0 + life - 1), ("a later time than the entry asks", T0 + life + 1)] {
        let next = Reserve { cooldown: time, ..reserve.s.entered(&leg, 0, T0).unwrap() };
        let b = open_leg_state_as(&w.lib, &pos, &reserve, &enter, SEED, w.markets[0].committee_id, &st0, &said0, &next, w.payer(&w.w, &f));
        assert!(b.is_err() || !accepted(&b.unwrap(), &w.keys), "{what}");
    }
    // An entry's time is a max delay after the last (review 57, F103): what it writes is a max delay or more after
    // what the reserve says. A reserve that says exactly that much less takes it; a block more, and it does not
    // (by the model, and at the engine with the reserve put in).
    let late = reserve.s.t.late_daa;
    let edge = OLive { s: Reserve { cooldown: T0 + life - late, ..reserve.s }, ..reserve.clone() };
    assert_eq!(edge.s.entered(&leg, 0, T0).unwrap().cooldown, T0 + life);
    let b = open_leg_state_as(&w.lib, &pos, &edge, &enter, SEED, w.markets[0].committee_id, &st0, &said0, &edge.s.entered(&leg, 0, T0).unwrap(), w.payer(&w.w, &f)).unwrap();
    assert!(accepted(&b, &w.keys), "an entry a max delay after the last");
    let near = OLive { s: Reserve { cooldown: T0 + life - late + 1, ..reserve.s }, ..reserve.clone() };
    assert!(near.s.entered(&leg, 0, T0).is_err());
    let b = open_leg_state_as(&w.lib, &pos, &near, &enter, SEED, w.markets[0].committee_id, &st0, &said0, &Reserve { cooldown: T0 + life, ..edge.s.entered(&leg, 0, T0).unwrap() }, w.payer(&w.w, &f));
    assert!(b.is_err() || !accepted(&b.unwrap(), &w.keys), "an entry a block less than a max delay after the last");
    // (So a second entry at the same time is no entry: a max delay later it is.)
    let once = reserve.s.entered(&leg, 0, T0).unwrap();
    assert!(once.entered(&leg, 0, T0).is_err() && once.entered(&leg, 0, T0 + late - 1).is_err() && once.entered(&leg, 0, T0 + late).is_ok());
    for (what, bad) in [("no direction", XLeg { dir: 5, ..leg }), ("no size", XLeg { size: 0, ..leg }), ("an entry beyond the limit of its market", XLeg { entry: leg.price_max + 1, ..leg })] {
        assert!(pos.s.c_marked(&bad, 0, T0).is_none(), "{what}");
        let m = mark(&pos.s, bad);
        let rows = vec![kpf_protocol::backed_row::CRow { a: bad.entry, q: bad.entry, ..kpf_protocol::backed_row::CRow::ZERO }];
        let said = CEnterSaid { add: 0, r: 0, leg: bad, head: kpf_protocol::backed_row::CHead { rate: 550, tolerance: 50, t: 0, lines: 0 }, place: rows.len() as i64, rows };
        let st = Statement { position: m.hash(), dispute_period: 600, max_delay: w.terms().late_daa, kind: KIND_C_ENTER, t0: T0, arg: said.arg(), outs: Outs::of(&[Out { key: false, to: m.0.hash(), value: pos.value as i64 }]).unwrap(), bond: m.0.bond(), stater_key: xk(&w.w), held: pos.value as i64 };
        let b = open_leg_state_as(&w.lib, &pos, &reserve, &enter, SEED, w.markets[0].committee_id, &st, &said, &reserve.s, w.payer(&w.w, &f));
        assert!(b.is_err() || !accepted(&b.unwrap(), &w.keys), "{what}");
    }

    // A user that does not stand with the leg (3 KAS for a leg worth 100): the model states no such entry; stated
    // all the same, its end is answered wrong, and the marked position is left to be undone.
    let poor = cov(&w, &reserve, &[], 3 * KAS1);
    assert!(poor.s.c_enter(leg, 0, 0, &[], T0, poor.value as i64).is_err());
    let (b, st, said) = by_hand(&poor, mark(&poor.s, leg), &[P10], &reserve, 0);
    let m = mark(&poor.s, kpf_protocol::backed::leg_entered(&leg, T0));
    let sg = signed("an entry of a user that does not stand, stated", &b.unwrap(), &w.keys);
    assert_eq!(Position::c_enter_wrong_point(&m, &said, &st.stater_key, &st.outs, st.held, T0, &[P10]), Some(0));
    let ff = [fund(xk(&w.f), 36)];
    let q = w.pointed(&nth(&sg, 0, st, 6_510), 0);
    let (b, right) = answer_open_leg(&w.lib, &q, &m, &said, &w.script("KpfBackedAnswerOpenLeg"), xk(&w.f), w.payer(&w.f, &ff), None).unwrap();
    assert!(!right);
    let ended = signed("its end answered wrong", &b, &w.keys);
    assert_eq!(&ended.tx.outputs[0].script_public_key, &hash_spk(&w.lib, &m.hash()));
    let (b, _) = answer_open_leg(&w.lib, &q, &m, &said, &w.script("KpfBackedAnswerOpenLeg"), xk(&w.f), w.payer(&w.f, &ff), Some(true)).unwrap();
    assert!(!accepted(&b, &w.keys));
    // The last row of another leg than the one said: its row is answered wrong.
    let pos2 = cov(&w, &reserve, &[], 20 * KAS1);
    let (_, st2, said2) = by_hand(&pos2, mark(&pos2.s, leg), &[P10], &reserve, 0);
    let m2 = mark(&pos2.s, said2.leg);
    let twin = XLeg { size: leg.size + 1, ..said2.leg };
    let lie = CEnterSaid { leg: twin, ..said2.clone() };
    let lst = Statement { arg: lie.arg(), ..st2 };
    assert_eq!(Position::c_enter_wrong_point(&m2, &lie, &lst.stater_key, &lst.outs, lst.held, T0, &[P10]), Some(1));

    // A gain of a leg is margin for the leg that enters: 6 KAS and a long of 10 units from 10. At 10 a second leg
    // of 100 KAS of worth does not enter on those coins; at 12 (20 gained) it does.
    let held = cov(&w, &reserve, &[leg], 6 * KAS1);
    let second = fleg(&w, 1, 10, SHORT, P10);
    assert!(held.s.c_enter(second, 0, 1, &[P10], T0, held.value as i64).is_err());
    let (st, said, m, _) = held.s.c_enter(second, 0, 1, &[P10 * 12 / 10], T0, held.value as i64).unwrap();
    let booked = OLive { s: reserve.s.booked(&leg).unwrap(), ..reserve.clone() };
    let b = open_leg_state_as(&w.lib, &held, &booked, &enter, SEED, w.markets[0].committee_id, &st, &said, &booked.s.entered(&second, 1, T0).unwrap(), w.payer(&w.w, &f)).unwrap();
    let sg = signed("a second leg enters on what the first gained", &b, &w.keys);
    let q = w.pointed(&nth(&sg, 0, st, 6_510), 0);
    let (b, right) = answer_open_leg(&w.lib, &q, &m, &said, &w.script("KpfBackedAnswerOpenLeg"), xk(&w.f), w.payer(&w.f, &ff), None).unwrap();
    assert!(right);
    signed("its end answered right", &b, &w.keys);
}

// ---------------------------------------------------------------- sections 14.4 and 14.5: a reserve is not held under withdraws, and a withdrawal waits for entries

use kpf_protocol::thin_build::Pending;

/// A withdraw writes, in the reserve it leaves, a time before which no withdrawal is stated again: its own time and twice the
/// longest a statement lives. A withdrawal stated before the time the reserve says has a wrong end.
#[test]
fn a_withdrawal_writes_a_time_before_which_no_draw_is_stated_again() {
    let w = world();
    let reserve = w.reserve();
    let s = reserve.s;
    let life = s.t.late_daa + 2 * s.dispute_period;
    let f = [fund(xk(&w.c), 30)];
    let (st, d) = s.draw(KAS1, PRICES, T0, reserve.value as i64).unwrap();
    let after = s.drawn(KAS1, T0);
    assert_eq!((s.cooldown, after.cooldown, after.held), (0, T0 + 2 * life, s.held - KAS1));
    let live = w.stated(&reserve, &st, &said(&reserve.s, &d));
    let b = stated_apply(&w.lib, &live, &w.script("KpfStmtApply"), w.payer(&w.c, &f)).unwrap();
    let sg = signed("a withdrawal applied: the reserve says its time", &b, &w.keys);
    assert_eq!(&sg.tx.outputs[0].script_public_key, &hash_spk(&w.lib, &after.hash()));
    // The next withdraw: not before that time.
    let held = nth(&sg, 0, after, 6_600);
    // (Review T31: the last time of the grid before, where it was a DAA before.)
    assert!(after.draw(KAS1, PRICES, T0 + 2 * life - 100, held.value as i64).is_err());
    let (st2, d2) = after.draw(KAS1, PRICES, T0 + 2 * life, held.value as i64).unwrap();
    assert_eq!(after.draw_wrong_point(&d2, &st2.stater_key, &st2.outs, held.value as i64, T0 + 2 * life, &PRICES), None);
    // Stated all the same before it (the same withdraw, said of the time T0 again): its end is answered wrong.
    let again = Reserve { cooldown: 0, ..after };
    let (st0, d0) = again.draw(KAS1, PRICES, T0, held.value as i64).unwrap();
    let lie = Statement { position: after.hash(), ..st0 };
    assert_eq!(after.draw_end_judged(&d0, &lie.stater_key, T0), Some(false));
    let q = w.pointed(&w.stated(&held, &lie, &said(&held.s, &d0)), 0);
    let ff = [fund(xk(&w.f), 36)];
    let (b, right) = reserve_answer_withdraw(&w.lib, &q, &after, &d0, &w.script("KpfResAnswerWithdraw"), xk(&w.f), w.payer(&w.f, &ff), None).unwrap();
    assert!(!right);
    signed("a withdrawal before the time the reserve says, answered wrong", &b, &w.keys);
    let (b, _) = reserve_answer_withdraw(&w.lib, &q, &after, &d0, &w.script("KpfResAnswerWithdraw"), xk(&w.f), w.payer(&w.f, &ff), Some(true)).unwrap();
    assert!(!accepted(&b, &w.keys));
}

/// An entry is in the books of the reserve from its statement and may yet not enter. It writes the time of the
/// reserve: no withdrawal is stated before the entry is settled or ended. An entry that ended and is not undone ends a
/// withdraw where it is shown: the marked position it left, or the note that the leg did not enter.
#[test]
fn no_draw_is_stated_before_an_entry_is_settled_and_one_that_ended_ends_a_withdrawal() {
    let w = world();
    let base = seeded(&w);
    let pos = cov(&w, &base, &[], 20 * KAS1);
    let leg = fleg(&w, 0, 10, LONG, P10);
    let f = [fund(xk(&w.w), 33)];
    let ff = [fund(xk(&w.f), 36)];
    let life = pos.s.t.late_daa + 2 * pos.s.dispute_period;
    let (b, st, _said, marked, _, next) = open_leg_state(&w.lib, &pos, &base, &w.script("KpfBackedOpenLeg"), SEED, raw(w.markets[0].committee_id, leg), 0, &[], T0, w.payer(&w.w, &f)).unwrap();
    let sg = signed("an entry stated", &b, &w.keys);
    let entry = nth(&sg, 0, st, 6_510);
    let reserve = nth(&sg, 2, next, 6_510);
    // At 9 the leg lost 10 KAS, which the books read as gained: a withdraw on that is of what is owed only if the leg
    // enters. Before the time the entry wrote, no withdrawal is stated; at it, the entry is settled or ended.
    let at9 = [P10 * 9 / 10, 0, 0, 0];
    assert_eq!((next.equity(&at9), base.s.equity(&at9), next.cooldown), (Some(110 * KAS1), Some(100 * KAS1), T0 + life));
    // (Review T31: the last time of the grid before, where it was a DAA before.)
    assert!(next.draw(KAS1, at9, T0 + life - 100, reserve.value as i64).is_err());
    let t1 = T0 + life;
    let (dst, d) = next.draw(next.draw_max(&at9), at9, t1, reserve.value as i64).unwrap();
    assert_eq!(d.amount, 100 * KAS1, "all it holds, on books that have the leg");
    // The entry ended (its price was answered by nobody) and is not undone: the marked position ends the withdrawal.
    let q = w.pointed(&entry, 2);
    let b = point_lapse(&w.lib, &q, &w.script("KpfStmtDisputePoint"), w.payer(&w.f, &ff)).unwrap();
    let lapsed = signed("the price of the entry lapses", &b, &w.keys);
    let m_live: OLive<Marked> = nth(&lapsed, 0, marked.clone(), 6_700);
    // (The withdrawal, landed a block after its time.)
    let draw = OLive { daa: t1 as u64 + 1, ..w.stated(&reserve, &dst, &said(&reserve.s, &d)) };
    let script = w.script("KpfResVoidWithdrawByOpenLeg");
    let ended = |what: &str, pending: Pending, value: u64, state: [u8; 32]| {
        let b = void_withdraw_by_open_leg(&w.lib, &draw, &dst, None, &next, pending, &script, xk(&w.f), w.payer(&w.f, &ff)).unwrap();
        let s = signed(what, &b, &w.keys);
        assert_eq!((s.tx.outputs[0].value, &s.tx.outputs[0].script_public_key), (reserve.value, &hash_spk(&w.lib, &next.hash())), "{what}: the reserve again");
        assert_eq!((s.tx.outputs[2].value, &s.tx.outputs[2].script_public_key), (value, &hash_spk(&w.lib, &state)), "{what}: what is shown goes on");
        assert!(pays(&s, &xk(&w.f), dst.bond / 2), "{what}: half of the bond to who showed it");
    };
    ended("a withdrawal ended by a marked position", Pending::Marked(&m_live), m_live.value, marked.hash());
    // Undone: the note that the leg did not enter ends it, whenever it landed.
    let (b, _, note) = cancel_leg(&w.lib, &m_live, &w.script("KpfBackedCancelLeg"), w.payer(&w.f, &ff)).unwrap();
    let off = signed("the entry undone", &b, &w.keys);
    let n_live = nth(&off, 2, note, 6_800);
    ended("a withdrawal ended by the note that a leg did not enter", Pending::Note(&n_live), NOTE_MIN as u64, note.hash());
    // A disputed withdraw is ended the same, its disputer the bond back.
    let dq = w.pointed(&draw, 1);
    let b = void_withdraw_by_open_leg(&w.lib, &dq, &dst, Some((dq.s.disputer, 1)), &next, Pending::Marked(&m_live), &script, xk(&w.f), w.payer(&w.f, &ff)).unwrap();
    let s = signed("a disputed withdraw ended by a marked position", &b, &w.keys);
    assert!(pays(&s, &dq.s.disputer, dst.bond) && pays(&s, &xk(&w.f), dst.bond / 2));
    // Nothing of another reserve ends it.
    let elsewhere = Marked(Position { reserve: Some([0x44; 32]), ..marked.0.clone() });
    let e_live = OLive { s: elsewhere.clone(), ..m_live.clone() };
    assert!(void_withdraw_by_open_leg(&w.lib, &draw, &dst, None, &next, Pending::Marked(&e_live), &script, xk(&w.f), w.payer(&w.f, &ff)).is_err());
    // The note applied: the books are as they were, and the withdrawal of what the reserve is good for is the rule.
    let (b, ledger) = apply_unentered(&w.lib, &reserve, &n_live, &w.script(left_script_on(&(&reserve).s, 1)), w.payer(&w.f, &ff)).unwrap();
    signed("the note that the leg did not enter, applied", &b, &w.keys);
    assert_eq!((ledger.rows, ledger.basis, ledger.equity(&at9)), (base.s.rows, base.s.basis, Some(100 * KAS1)));
}

/// A note of a leg that is not in the books is applied by nothing: the scripts of legs write none, but a statement
/// nobody disputed could, and it would end every withdrawal for good. Anyone spends it, the reserve as it is; and no note
/// of legs that are in the books is spent so.
#[test]
fn a_note_of_a_leg_that_is_not_in_the_books_is_spent_and_changes_nothing() {
    let w = world();
    let base = seeded(&w);
    let ff = [fund(xk(&w.f), 36)];
    let (leg, absent) = (fleg(&w, 0, 10, LONG, P10), fleg(&w, 1, 4, SHORT, P10));
    let reserve = OLive { s: base.s.booked(&leg).unwrap(), ..base.clone() };
    let void = w.script("KpfResVoidLeft");
    // The note that a leg did not enter, of a leg no row has.
    let ghost = kpf_protocol::backed::Unentered { sid: reserve.s.sid, leg: absent, key: xk(&w.w) };
    let g_live = OLive { s: ghost, value: NOTE_MIN as u64, id: reserve.id, op: op(61), daa: 6_200 };
    assert!(apply_unentered(&w.lib, &reserve, &g_live, &w.script(left_script_on(&(&reserve).s, 1)), w.payer(&w.f, &ff)).is_err());
    let b = void_unentered(&w.lib, &reserve, &g_live, &void, w.payer(&w.f, &ff)).unwrap();
    let sg = signed("a note of a leg that is in no row, spent", &b, &w.keys);
    assert_eq!((sg.tx.outputs[0].value, &sg.tx.outputs[0].script_public_key), (reserve.value, &hash_spk(&w.lib, &reserve.s.hash())), "the reserve as it is");
    // A note that two legs left, one of them in no row; and one of more units than the row has.
    for (what, legs) in [("one leg of two is in no row", vec![leg, absent]), ("more units than the row has", vec![leg, leg])] {
        let n = Left { sid: reserve.s.sid, legs, key: xk(&w.w), asked: 3 * KAS1 };
        let live = left_note(&reserve, &n, 7);
        assert!(reserve.s.left(&n).is_err(), "{what}");
        let k = reserve.s.gone_at(&n).expect(what);
        let b = void_left(&w.lib, &reserve, &live, k, &void, w.payer(&w.f, &ff)).unwrap();
        let sg = signed(&format!("{what}: spent"), &b, &w.keys);
        assert_eq!(&sg.tx.outputs[0].script_public_key, &hash_spk(&w.lib, &reserve.s.hash()), "{what}: nothing is paid and the books are as they were");
    }
    // A note that holds what a position paid: the reserve holds it from there (review 52, F84), and no less.
    let paid = Left { sid: reserve.s.sid, legs: vec![absent], key: xk(&w.w), asked: -3 * KAS1 };
    let live = OLive { value: paid.value() as u64, ..left_note(&reserve, &paid, 9) };
    let after = reserve.s.voided(&paid).unwrap();
    assert_eq!((after.held, after.rows, after.basis), (reserve.s.held + 3 * KAS1, reserve.s.rows, reserve.s.basis));
    let b = void_left(&w.lib, &reserve, &live, 0, &void, w.payer(&w.f, &ff)).unwrap();
    let sg = signed("a note that held what a position paid, spent", &b, &w.keys);
    assert_eq!((sg.tx.outputs[0].value, &sg.tx.outputs[0].script_public_key), (reserve.value + 3 * KAS1 as u64, &hash_spk(&w.lib, &after.hash())), "the reserve holds what the note held");
    for (what, value, state) in [("the reserve as it was, and the coins whoever spends it's", reserve.value, reserve.s), ("the state says more and the output holds no more", reserve.value, after), ("a sompi less", reserve.value + 3 * KAS1 as u64 - 1, after)] {
        let mut bad = b.clone();
        bad.tx.outputs[0].value = value;
        bad.tx.outputs[0].script_public_key = hash_spk(&w.lib, &state.hash());
        assert!(!accepted(&bad, &w.keys), "{what}");
    }
    assert!(reserve.s.voided(&Left { legs: vec![leg], ..paid.clone() }).is_err());
    // A note of legs that are in the books is not spent so, whichever leg is named; it is applied.
    let real = Left { sid: reserve.s.sid, legs: vec![leg], key: xk(&w.w), asked: 3 * KAS1 };
    assert_eq!(reserve.s.gone_at(&real), None);
    let b = void_left(&w.lib, &reserve, &left_note(&reserve, &real, 8), 0, &void, w.payer(&w.f, &ff)).unwrap();
    assert!(!accepted(&b, &w.keys), "a note of a leg that is in the books is spent as if it were not");
    let came = kpf_protocol::backed::Unentered { sid: reserve.s.sid, leg, key: xk(&w.w) };
    let c_live = OLive { s: came, value: NOTE_MIN as u64, id: reserve.id, op: op(62), daa: 6_200 };
    let b = void_unentered(&w.lib, &reserve, &c_live, &void, w.payer(&w.f, &ff)).unwrap();
    assert!(!accepted(&b, &w.keys), "the note of a leg that is in the books");
    let (b, ledger) = apply_unentered(&w.lib, &reserve, &c_live, &w.script(left_script_on(&(&reserve).s, 1)), w.payer(&w.f, &ff)).unwrap();
    signed("it is applied", &b, &w.keys);
    assert_eq!((ledger.rows, ledger.basis), (base.s.rows, base.s.basis));
}

/// A note is not taken at its word (review 53, F86): where it says it holds what a position paid, its reserve takes
/// what the note's output holds above a note's least, and no more than the note says. A wrong statement nobody
/// disputed writes a note that says anything: it is cleared at nobody's cost, whatever it says.
#[test]
fn a_note_that_says_it_holds_more_than_it_does_gives_its_reserve_what_it_holds() {
    let w = world();
    let base = seeded(&w);
    let ff = [fund(xk(&w.f), 36)];
    let (leg, absent) = (fleg(&w, 0, 10, LONG, P10), fleg(&w, 1, 4, SHORT, P10));
    let reserve = OLive { s: base.s.booked(&leg).unwrap(), ..base.clone() };
    let held = reserve.s.held;
    // (What the note says it holds, what its output holds, what the reserve takes.)
    let cases = [
        (-600 * KAS1, NOTE_MIN, 0),
        (-600 * KAS1, NOTE_MIN + 3 * KAS1, 3 * KAS1),
        (-3 * KAS1, NOTE_MIN + 3 * KAS1, 3 * KAS1),
        (-3 * KAS1, NOTE_MIN + 5 * KAS1, 3 * KAS1),
        (-3 * KAS1, NOTE_MIN - 1, 0),
        (-(i64::MAX - 5), NOTE_MIN + KAS1, KAS1),
        (-(i64::MAX - 5), NOTE_MIN, 0),
    ];
    for (k, (asked, holds, more)) in cases.into_iter().enumerate() {
        assert_eq!(kpf_protocol::reserve::held_for(asked, holds), more, "case {k}");
        // A leg of the books: applied.
        let n = Left { sid: reserve.s.sid, legs: vec![leg], key: xk(&w.w), asked };
        let live = OLive { value: holds as u64, ..left_note(&reserve, &n, 10 + k as u8) };
        let (b, next, rest) = apply_left(&w.lib, &reserve, &live, &w.script(left_script_on(&(&reserve).s, (&live).s.legs.len())), w.payer(&w.f, &ff)).unwrap();
        let sg = signed(&format!("case {k}: a note saying {asked} and holding {holds}, applied"), &b, &w.keys);
        assert_eq!((next.held, next.rows, next.basis, rest), (held + more, base.s.rows, base.s.basis, None), "case {k}");
        assert_eq!((sg.tx.outputs[0].value, &sg.tx.outputs[0].script_public_key), (reserve.value + more as u64, &hash_spk(&w.lib, &next.hash())), "case {k}");
        // The reserve written as holding a sompi more than the note held for it, or a sompi less: refused.
        for d in [1i64, -1] {
            if more + d < 0 {
                continue;
            }
            let mut bad = b.clone();
            bad.tx.outputs[0].script_public_key = hash_spk(&w.lib, &Reserve { held: held + more + d, ..next }.hash());
            bad.tx.outputs[0].value = (reserve.value as i64 + more + d.max(0)) as u64;
            assert!(!accepted(&bad, &w.keys), "case {k}: the reserve written holding {d} more");
        }
        // A leg of no row: spent, the reserve holding the same more.
        let v = Left { legs: vec![absent], ..n.clone() };
        let live = OLive { value: holds as u64, ..left_note(&reserve, &v, 30 + k as u8) };
        let after = reserve.s.voided_holding(&v, holds).unwrap();
        assert_eq!((after.held, after.rows, after.basis), (held + more, reserve.s.rows, reserve.s.basis), "case {k}");
        let b = void_left(&w.lib, &reserve, &live, 0, &w.script("KpfResVoidLeft"), w.payer(&w.f, &ff)).unwrap();
        let sg = signed(&format!("case {k}: the same note of a leg in no row, spent"), &b, &w.keys);
        assert_eq!((sg.tx.outputs[0].value, &sg.tx.outputs[0].script_public_key), (reserve.value + more as u64, &hash_spk(&w.lib, &after.hash())), "case {k}");
    }
    // Two legs, by the script of several: the same.
    let two = OLive { s: reserve.s.booked(&fleg(&w, 1, 4, SHORT, P10)).unwrap(), ..reserve.clone() };
    let n = Left { sid: two.s.sid, legs: vec![leg, fleg(&w, 1, 4, SHORT, P10)], key: xk(&w.w), asked: -600 * KAS1 };
    let live = OLive { value: (NOTE_MIN + 2 * KAS1) as u64, ..left_note(&two, &n, 50) };
    let (b, next, _) = apply_left(&w.lib, &two, &live, &w.script(left_script_on(&(&two).s, (&live).s.legs.len())), w.payer(&w.f, &ff)).unwrap();
    signed("a note of two legs saying 600 KAS and holding 2, applied", &b, &w.keys);
    assert_eq!((next.held, next.rows, next.basis), (held + 2 * KAS1, base.s.rows, base.s.basis));
}

// ---------------------------------------------------------------- the call (docs/ARCHITECTURE-CLEARING.md 14.6)

use kpf_protocol::reserve::{Called, CALL_HOLD, KIND_CALL};

/// A call of `on` at `prices`, stated by the watcher whatever the rule says of it, with the outputs of a call that
/// is the rule's (the fee `fee` to the caller, the call at the prices `shown`).
fn call_said(w: &World, on: &OLive<Reserve>, prices: [i64; 4], shown: [i64; 4], fee: i64, amount: i64) -> (Statement, Draw) {
    let x = &on.s;
    let d = Draw { amount, prices: prices.into() };
    let (next, call) = x.called_at(&shown, T0, fee);
    let mut v = vec![(Out { key: false, to: next.hash(), value: on.value as i64 - fee - CALL_HOLD }, false), (Out { key: false, to: call.hash(), value: CALL_HOLD }, true)];
    if fee > 0 {
        v.push((Out { key: true, to: xk(&w.w), value: fee }, false));
    }
    (Statement { position: x.hash(), dispute_period: x.dispute_period, max_delay: x.t.late_daa, kind: KIND_CALL, t0: T0, arg: kpf_protocol::committee::blake2b(&said_c(x, &d)), outs: Outs::with_notes(&v).unwrap(), bond: x.call_bond(), stater_key: xk(&w.w), held: on.value as i64 }, d)
}

/// A reserve whose equity, each price moved the tolerance in its favour, is below its lower level is called by
/// anyone: the statement, applied, writes the reserve called and the call, an object of its own, and pays the caller
/// the terms' least fee of a keeper. A reserve at its level, or called, is not called.
#[test]
fn a_reserve_below_its_lower_level_is_called_by_anyone_and_the_call_is_an_object_of_its_own() {
    let w = world();
    let reserve = w.reserve();
    let s = &reserve.s;
    let fee = s.t.keeper_fee_min;
    // Market 0, where its side is 60 units short from 10, stands at 11. In its favour: 10.945 there and 10.05 in
    // market 1 (where it is 10 long). Its equity is 100 - 656.7 + 100.5 + 500 = 43.8 KAS; the lower level, 4.5 %
    // of the net's 757.2 and 1.75 % of the gross's 1,833.8, is 66.1655. At 10.5 it has 73.65 against 63.6.
    let up = [P10 * 11 / 10, P10, 0, 0];
    let near = [P10 * 105 / 100, P10, 0, 0];
    assert_eq!(s.call_end_judged(&Draw { amount: 0, prices: up.into() }, T0, reserve.value as i64), Some((true, fee)));
    assert!(s.call_due(&up) && !s.call_due(&near) && !s.call_due(&PRICES));
    let f = [fund(xk(&w.w), 30)];
    assert!(reserve_call(&w.lib, &reserve, &w.script("KpfStmtState"), near, T0, xk(&w.w), w.payer(&w.w, &f)).is_err());
    let (b, st, d) = reserve_call(&w.lib, &reserve, &w.script("KpfStmtState"), up, T0, xk(&w.w), w.payer(&w.w, &f)).unwrap();
    let sg = signed("call stated", &b, &w.keys);
    // Its bond: the reserve's (a tenth of the 100 KAS it holds), no more than a hundred fees, no less than a note's.
    assert_eq!((st.kind, st.stater_key, st.bond), (KIND_CALL, xk(&w.w), (10 * KAS1).min(100 * fee).max(NOTE_MIN)));
    assert_eq!(sg.tx.outputs[0].value, reserve.value + st.bond as u64);
    assert_eq!(s.call_wrong_point(&d, &st.stater_key, &st.outs, reserve.value as i64, T0, &up), None);
    assert_eq!(s.call_wrong_point(&d, &st.stater_key, &st.outs, reserve.value as i64, T0, &PRICES), Some(price_point(s, &d, 1)), "at the committee's 10 the price of row 1 is the point");
    // Applied after the dispute period.
    let live = nth(&sg, 0, st, 6_510);
    let ff = [fund(xk(&w.f), 31)];
    let b = stated_apply(&w.lib, &live, &w.script("KpfStmtApply"), w.payer(&w.f, &ff)).unwrap();
    let r = signed("call applied", &b, &w.keys);
    let (next, call) = s.called_at(&up, T0, fee);
    assert_eq!((next.called, next.held, next.rows, next.basis), (T0, s.held - fee, s.rows, s.basis));
    assert_eq!((r.tx.outputs[0].value, &r.tx.outputs[0].script_public_key), (reserve.value - fee as u64 - CALL_HOLD as u64, &hash_spk(&w.lib, &next.hash())), "the reserve called");
    assert_eq!(out_of(&r, &hash_spk(&w.lib, &call.hash())).1, CALL_HOLD as u64, "the call");
    assert_eq!(call, Called { sid: s.sid, time: T0, heads: [w.head(0), w.head(1), RowHead::EMPTY, RowHead::EMPTY].into(), prices: up.into() });
    assert!(pays(&r, &xk(&w.w), fee) && pays(&r, &xk(&w.w), st.bond), "the fee and the bond to the caller");
    // A called reserve is not called again, and nothing is withdrawn from it.
    assert!(!next.call_due(&up) && next.draw_max(&[P10 / 2, P10, 0, 0]) == 0);

    // The end of a call, stated whatever the rule says, answered at the engine.
    let judged = |what: &str, on: &OLive<Reserve>, st: &Statement, d: &Draw| -> bool {
        let q = w.pointed(&w.stated(on, st, &said_c(&on.s, &d)), 0);
        let (b, right) = answer_call(&w.lib, &q, &on.s, d, &w.script("KpfResAnswerCall"), xk(&w.f), w.payer(&w.f, &ff), None).unwrap();
        assert_eq!(right, on.s.call_trace_end_right(&on.s.traced(d, true).unwrap(), &st.stater_key, &st.outs, on.value as i64, T0), "{what}");
        let sg = signed(&format!("{what}: the end of a call answered {}", if right { "right" } else { "wrong" }), &b, &w.keys);
        if !right {
            assert_eq!((sg.tx.outputs[0].value, &sg.tx.outputs[0].script_public_key), (on.value, &hash_spk(&w.lib, &on.s.hash())), "{what}: the reserve again");
        }
        let forced = answer_call(&w.lib, &q, &on.s, d, &w.script("KpfResAnswerCall"), xk(&w.f), w.payer(&w.f, &ff), Some(!right));
        assert!(forced.is_err() || !accepted(&forced.unwrap().0, &w.keys), "{what}: answered the other way");
        right
    };
    let (st, d) = call_said(&w, &reserve, up, up, fee, 0);
    assert!(judged("the call that is the rule's", &reserve, &st, &d));
    let (st, d) = call_said(&w, &reserve, near, near, fee, 0);
    assert!(!judged("a reserve at its lower level", &reserve, &st, &d));
    let (st, d) = call_said(&w, &reserve, PRICES, PRICES, fee, 0);
    assert!(!judged("a reserve whose legs stand where they entered", &reserve, &st, &d));
    let called = OLive { s: Reserve { called: 6_400, ..*s }, ..reserve.clone() };
    let (st, d) = call_said(&w, &called, up, up, fee, 0);
    assert!(!judged("a called reserve", &called, &st, &d));
    let (st, d) = call_said(&w, &reserve, up, up, fee, 1);
    assert!(!judged("something where a withdrawal says its amount", &reserve, &st, &d));
    let (st, d) = call_said(&w, &reserve, up, up, fee + 1, 0);
    assert!(!judged("a sompi more than the fee", &reserve, &st, &d));
    let (st, d) = call_said(&w, &reserve, up, up, 0, 0);
    assert!(!judged("no fee, and the reserve holding what the fee is", &reserve, &st, &d));
    let (st, d) = call_said(&w, &reserve, up, near, fee, 0);
    assert!(!judged("a call of other prices than those stated", &reserve, &st, &d));
    let (st, d) = call_said(&w, &reserve, [P10 * 11 / 10, 0, 0, 0], [P10 * 11 / 10, 0, 0, 0], fee, 0);
    // (A row with a market and no price is wrong at its own point: the end reads no row. Docs 17.8b.)
    {
        let q = w.pointed(&w.stated(&reserve, &st, &said_c(s, &d)), 2);
        let (b, right) = reserve_answer_row(&w.lib, &q, s, &d, 2, &w.script("KpfResAnswerRow"), xk(&w.f), w.payer(&w.f, &ff), None).unwrap();
        assert!(!right);
        signed("a row with a market and no price: answered wrong", &b, &w.keys);
    }
    let (st, d) = call_said(&w, &reserve, up, up, fee, 0);
    let not_called = { let (next, call) = s.called_at(&up, 0, fee); Outs::with_notes(&[(Out { key: false, to: next.hash(), value: reserve.value as i64 - fee - CALL_HOLD }, false), (Out { key: false, to: call.hash(), value: CALL_HOLD }, true), (Out { key: true, to: xk(&w.w), value: fee }, false)]).unwrap() };
    assert!(!judged("the reserve written not called", &reserve, &Statement { outs: not_called, ..st }, &d));
    let other_rows = { let (next, call) = s.called_at(&up, T0, fee); Outs::with_notes(&[(Out { key: false, to: Reserve { rows: [ReserveRow::EMPTY; 4].into(), ..next }.hash(), value: reserve.value as i64 - fee - CALL_HOLD }, false), (Out { key: false, to: call.hash(), value: CALL_HOLD }, true), (Out { key: true, to: xk(&w.w), value: fee }, false)]).unwrap() };
    assert!(!judged("rows of the caller's making in the reserve that goes on", &reserve, &Statement { outs: other_rows, ..st }, &d));
    // A reserve that holds less than the fee pays none, and is called all the same; its bond is a note's least.
    let poor = OLive { s: Reserve { held: fee - 1, ..*s }, value: (fee - 1 + RESERVE_CARRIER) as u64, ..reserve.clone() };
    assert_eq!((poor.s.call_end_judged(&Draw { amount: 0, prices: PRICES.into() }, T0, poor.value as i64), poor.s.call_bond()), (Some((true, 0)), NOTE_MIN));
    let (st, d) = call_said(&w, &poor, PRICES, PRICES, 0, 0);
    assert!(judged("a reserve that holds less than the fee", &poor, &st, &d));
    let (b, st2, _) = reserve_call(&w.lib, &poor, &w.script("KpfStmtState"), PRICES, T0, xk(&w.w), w.payer(&w.w, &f)).unwrap();
    signed("a reserve that holds next to nothing is called", &b, &w.keys);
    assert_eq!(st2.bond, NOTE_MIN);
}

/// The prices of a call are the caller's to show: a row's price is answered with the committee's, and a point
/// nobody answers ends the call at the caller's cost.
#[test]
fn the_prices_of_a_call_are_the_callers_to_show() {
    let w = world();
    let reserve = w.reserve();
    let s = &reserve.s;
    let up = [P10 * 11 / 10, P10, 0, 0];
    let f = [fund(xk(&w.w), 30)];
    let ff = [fund(xk(&w.f), 32)];
    let (b, st, d) = reserve_call(&w.lib, &reserve, &w.script("KpfStmtState"), up, T0, xk(&w.w), w.payer(&w.w, &f)).unwrap();
    let live = nth(&signed("call stated", &b, &w.keys), 0, st, 6_510);
    let cite1 = w.script("KpfPriceCite");
    // The committee's price of market 0 is 10: the call's 11 is wrong, and the reserve is again.
    let p1 = price_point(s, &d, 1);
    let q = w.pointed(&live, p1);
    let c = w.cited(0, P10);
    let (b, right) = reserve_answer_price(&w.lib, &q, s, SEED, &d, p1, &w.script("KpfResAnswerPrice"), Some((&cite1, &c)), xk(&w.f), w.payer(&w.f, &ff), None).unwrap();
    assert!(!right);
    let sg = signed("a call's price answered wrong", &b, &w.keys);
    assert_eq!((sg.tx.outputs[0].value, &sg.tx.outputs[0].script_public_key), (reserve.value, &hash_spk(&w.lib, &s.hash())), "the reserve again");
    let forced = reserve_answer_price(&w.lib, &q, s, SEED, &d, p1, &w.script("KpfResAnswerPrice"), Some((&cite1, &c)), xk(&w.f), w.payer(&w.f, &ff), Some(true));
    assert!(forced.is_err() || !accepted(&forced.unwrap().0, &w.keys));
    // It is 11: right, and the call stands again.
    let c = w.cited(0, P10 * 11 / 10);
    let (b, right) = reserve_answer_price(&w.lib, &q, s, SEED, &d, p1, &w.script("KpfResAnswerPrice"), Some((&cite1, &c)), xk(&w.f), w.payer(&w.f, &ff), None).unwrap();
    assert!(right);
    let sg = signed("a call's price answered right", &b, &w.keys);
    assert_eq!(&sg.tx.outputs[0].script_public_key, &hash_spk(&w.lib, &st.again().hash()), "the call stands again");
    // The script that answers a withdrawal's end opens no call, and the call's none of a withdrawal.
    let q0 = w.pointed(&live, 0);
    assert!(reserve_answer_withdraw(&w.lib, &q0, s, &d, &w.script("KpfResAnswerWithdraw"), xk(&w.f), w.payer(&w.f, &ff), None).is_err());
    let max = s.draw_max(&PRICES);
    let (dst, dd) = s.draw(max, PRICES, T0, reserve.value as i64).unwrap();
    let dq = w.pointed(&w.stated(&reserve, &dst, &said(&reserve.s, &dd)), 0);
    assert!(answer_call(&w.lib, &dq, s, &dd, &w.script("KpfResAnswerCall"), xk(&w.f), w.payer(&w.f, &ff), None).is_err());
    // A point nobody answers: the reserve again, and the caller's bond is lost, half to the disputer.
    let q = w.pointed(&live, 2);
    let b = point_lapse(&w.lib, &q, &w.script("KpfStmtDisputePoint"), w.payer(&w.f, &ff)).unwrap();
    let sg = signed("a point of a call that nobody answered", &b, &w.keys);
    assert_eq!((sg.tx.outputs[0].value, &sg.tx.outputs[0].script_public_key), (reserve.value, &hash_spk(&w.lib, &s.hash())), "the reserve again");
    assert!(pays(&sg, &xk(&w.w), st.bond + st.bond / 2), "the disputer has its bond and half of the caller's");
}

/// On random reserves and prices the end of a call takes its model's verdict, and no other.
#[test]
fn the_end_of_a_call_agrees_with_the_model_on_random_reserves() {
    let w = world();
    let base = w.reserve();
    let scale = w.markets[0].p.scale;
    let pm = w.markets[0].p.price_max;
    let fee = base.s.t.keeper_fee_min;
    let mut r = Rng(0x243f_6a88_85a3_08d3);
    let f = [fund(xk(&w.w), 36)];
    let (mut rights, mut wrongs, mut due_unpaid) = (0, 0, 0);
    for case in 0..80 {
        let mut reserve = base.clone();
        for i in 0..4 {
            reserve.s.rows[i] = if r.range(0, 3) == 0 {
                ReserveRow::EMPTY
            } else {
                let gross = r.range(0, 60) * scale + r.range(0, scale - 1);
                ReserveRow::of(w.head(i), r.range(-gross, gross), gross)
            };
        }
        // What it holds, and what its legs were entered at: so that its equity at 10 is near its lower level there.
        let at10 = [P10; 4];
        let level = reserve.s.level(&at10, false).unwrap_or(0);
        reserve.s.basis = reserve.s.rows.iter().map(|x| x.net / scale * P10).sum::<i64>();
        reserve.s.held = match r.range(0, 9) {
            0 => r.range(0, fee.max(1)),
            1 => level,
            _ => (level + r.range(-20, 20) * KAS1 / 4).max(0),
        };
        reserve.s.called = if r.range(0, 19) == 0 { 6_000 } else { 0 };
        reserve.value = (reserve.s.held + RESERVE_CARRIER) as u64;
        let s = &reserve.s;
        let mut prices = [0i64; 4];
        for (i, p) in prices.iter_mut().enumerate() {
            *p = match r.range(0, 59) {
                0 => 0,
                1 => pm + 1,
                2 => pm,
                _ => P10 / 100 * r.range(95, 105) + r.range(0, 999),
            };
            if s.rows[i].head() == RowHead::EMPTY && r.range(0, 1) == 0 {
                *p = 0;
            }
        }
        let held = reserve.value as i64;
        let amount = if r.range(0, 19) == 0 { 1 } else { 0 };
        let judged = s.call_end_judged(&Draw { amount, prices: prices.into() }, T0, held);
        assert!(judged.is_some(), "case {case}: within what a script computes");
        let pay = judged.unwrap().1;
        let paid = match r.range(0, 11) {
            0 => pay + 1,
            1 if pay > 0 => 0,
            _ => pay,
        };
        let (st, d) = call_said(&w, &reserve, prices, prices, paid, amount);
        // (The end is judged by the trace's last sums; a row that has no price is wrong at its own point, where
        // the end over the rows stopped and was wrong itself.)
        let t = s.traced(&d, true).expect("a trace");
        let rows = (1..=4).all(|r| s.trace_row_judged(&t, r, true) == Some(true));
        let right = s.call_trace_end_right(&t, &st.stater_key, &st.outs, held, T0);
        assert_eq!(right && rows, judged.unwrap().0 && paid == pay, "case {case}");
        if !rows {
            let r = (1..=4).find(|r| s.trace_row_judged(&t, *r, true) != Some(true)).unwrap() as i64;
            let q = OLive { s: Pointed { st, disputer: xk(&w.c), point: r }, value: reserve.value + 2 * st.bond as u64, id: reserve.id, op: op(40), daa: 6_520 };
            let (b, said) = reserve_answer_row(&w.lib, &q, s, &d, r, &w.script("KpfResAnswerRow"), xk(&w.f), w.payer(&w.w, &f), None).unwrap();
            assert!(!said && accepted(&b, &w.keys), "case {case}: a row with no price is answered wrong");
        }
        if right {
            rights += 1;
            if pay == 0 { due_unpaid += 1 }
        } else {
            wrongs += 1;
        }
        let q = OLive { s: Pointed { st, disputer: xk(&w.c), point: 0 }, value: reserve.value + 2 * st.bond as u64, id: reserve.id, op: op(40), daa: 6_520 };
        let (b, said) = answer_call(&w.lib, &q, s, &d, &w.script("KpfResAnswerCall"), xk(&w.f), w.payer(&w.w, &f), None).unwrap();
        assert_eq!(said, right);
        assert!(accepted(&b, &w.keys), "case {case}: the model's verdict ({right}) is not the script's");
        let other = answer_call(&w.lib, &q, s, &d, &w.script("KpfResAnswerCall"), xk(&w.f), w.payer(&w.w, &f), Some(!right));
        assert!(other.is_err() || !accepted(&other.unwrap().0, &w.keys), "case {case}: the script takes the other verdict ({})", !right);
    }
    println!("ends of a call: {rights} right ({due_unpaid} with no fee), {wrongs} wrong");
    assert!(rights >= 10 && wrongs >= 10, "both verdicts are met: {rights} {wrongs}");
}

// ---------------------------------------------------------------- under a call (docs 14.6)

use kpf_protocol::backed::CallClose;

/// The note of a call's step (tag 9, with what its young legs gained), applied to its called reserve: the reserve
/// after, and the claim of the first class where the note asks (what the tests of before the second class look at).
#[allow(clippy::type_complexity)]
fn step_apply(w: &World, reserve: &OLive<Reserve>, note: &OLive<Left>, young: i64, p: Payer) -> (OBuilt, Reserve, Option<Rest>) {
    let (b, next, claim) = apply_left_called(&w.lib, reserve, note, kpf_protocol::reserve::NOTE_LIQUIDATE, young, &w.script(left_script_on(&(reserve).s, (note).s.legs.len())), p).unwrap();
    assert!(claim.is_none_or(|c| c.amount2 == 0 && c.paid1 == 0), "a claim of the first class");
    (b, next, claim.map(|c| Rest { sid: c.sid, key: c.key, amount: c.amount1 }))
}

/// The reserve called and its call, as objects (what the settlement of a call writes: the tests above).
fn called_objs(reserve: &OLive<Reserve>, prices: [i64; 4], daa: u64) -> (OLive<Reserve>, OLive<Called>) {
    let fee = reserve.s.t.keeper_fee_min.min(reserve.s.held);
    let (next, call) = reserve.s.called_at(&prices, T0, fee);
    (OLive { s: next, value: reserve.value - fee as u64 - CALL_HOLD as u64, id: reserve.id, op: op(90), daa }, OLive { s: call, value: CALL_HOLD as u64, id: reserve.id, op: op(91), daa })
}

/// A called reserve, whole: its positions are liquidated by anyone at the call's prices (as they stand, or under a
/// statement that landed at or after the call's time), each writing its note; what the notes ask are claims, paid
/// at one share once no row has a unit; and the call ends where nothing is owed.
#[test]
fn a_called_reserves_positions_are_liquidated_its_claims_paid_at_one_share_and_its_call_ends() {
    let w = world();
    // (The positions' legs entered long before the call: 17.9.)
    let cov = |w: &World, reserve: &OLive<Reserve>, legs: &[XLeg], coins: i64| cov(w, reserve, &entered(legs, 0), coins);
    let base = seeded(&w);
    let (ff, fw) = ([fund(xk(&w.f), 36)], [fund(xk(&w.w), 37)]);
    let fee = base.s.t.keeper_fee_min;
    // Three positions in market 0, each of one leg from 10: long 10 (the watcher's, 20 KAS), short 4 (the funder's,
    // 5 KAS), long 5 (the watcher's again, 20 KAS). The reserve is 11 units short over 19, and holds 20 KAS.
    let (l1, l2, l3) = (fleg(&w, 0, 10, LONG, P10), fleg(&w, 0, 4, SHORT, P10), fleg(&w, 0, 5, LONG, P10));
    let ledger = base.s.booked(&l1).unwrap().booked(&l2).unwrap().booked(&l3).unwrap();
    let reserve = OLive { s: Reserve { held: 20 * KAS1, ..ledger }, value: (20 * KAS1 + RESERVE_CARRIER) as u64, ..base.clone() };
    let a1 = cov(&w, &reserve, &[l1], 20 * KAS1);
    let a2 = { let x = cov(&w, &reserve, &[l2], 5 * KAS1); OLive { s: Position { a_key: xk(&w.f), ..x.s.clone() }, op: op(81), ..x } };
    let a3 = OLive { op: op(82), ..cov(&w, &reserve, &[l3], 20 * KAS1) };
    // At 13 the reserve has lost 33 KAS: it is called.
    let p13 = [P10 * 13 / 10, 0, 0, 0];
    assert!(reserve.s.call_due(&p13));
    let (called, call) = called_objs(&reserve, p13, 6_600);
    let step_s = w.script("KpfResCallClose");

    // The first position, as it stands: its leg gained 30 KAS. Its coins go back to its user less the fee; the note
    // asks the 30.
    let (b, s1) = call_close(&w.lib, &a1, &a1.s, None, &call, &step_s, w.payer(&w.f, &ff)).unwrap();
    let sg = signed("a position liquidated under a call: its leg gained", &b, &w.keys);
    // (The note's least is the position's own: whoever steps adds nothing. Review 54, F93.)
    assert_eq!(s1, CallClose { at: vec![0], gain: 30 * KAS1, pay: 0, fee, user: 20 * KAS1 - NOTE_MIN - fee, claimer_bond: 0, disputer_bond: 0, note: Left { sid: reserve.s.sid, legs: vec![kpf_protocol::backed::leg_entered(&l1, 0)], key: xk(&w.w), asked: 30 * KAS1 }, young: 0, after: None });
    assert_eq!((sg.tx.outputs[0].value, &sg.tx.outputs[0].script_public_key), (CALL_HOLD as u64, &hash_spk(&w.lib, &call.s.hash())), "the call again, as it is");
    assert_eq!(out_of(&sg, &hash_spk(&w.lib, &s1.note_hash())).1, NOTE_MIN as u64, "the note");
    // (The fee is no output: what the transaction leaves is its funder's.)
    assert!(pays(&sg, &xk(&w.w), s1.user) && !pays(&sg, &xk(&w.f), fee));
    let n1 = nth(&sg, 2, s1.note.clone(), 6_610);
    // What the step does not make: a note that asks more, the user paid less, no fee.
    for (what, lie) in [
        ("a note that asks a sompi more", CallClose { note: Left { asked: s1.note.asked + 1, ..s1.note.clone() }, ..s1.clone() }),
        ("a note that asks nothing", CallClose { note: Left { asked: 0, ..s1.note.clone() }, ..s1.clone() }),
        ("the user paid a sompi less", CallClose { user: s1.user - 1, ..s1.clone() }),
        ("a note of another key", CallClose { note: Left { key: xk(&w.f), ..s1.note.clone() }, ..s1.clone() }),
    ] {
        let b = call_close_as(&w.lib, &a1, &a1.s, None, &call, &lie, &step_s, w.payer(&w.f, &ff));
        assert!(b.is_err() || !accepted(&b.unwrap(), &w.keys), "{what}");
    }
    // The call of another reserve steps nothing of this one; and a position of no leg is not liquidated.
    let other = OLive { s: Called { sid: [0x44; 32], ..call.s }, ..call.clone() };
    assert!(call_close(&w.lib, &a1, &a1.s, None, &other, &step_s, w.payer(&w.f, &ff)).is_err());
    let b = call_close_as(&w.lib, &a1, &a1.s, None, &other, &s1, &step_s, w.payer(&w.f, &ff));
    assert!(b.is_err() || !accepted(&b.unwrap(), &w.keys), "the call of another reserve");
    let none = cov(&w, &reserve, &[], 20 * KAS1);
    assert!(call_close(&w.lib, &none, &none.s, None, &call, &step_s, w.payer(&w.f, &ff)).is_err());

    // The second: its leg lost 12 KAS and it has 5: it pays 4.8 (a note's least staying), which the note holds.
    // What is left for its user after the fee is under a note's least: no output of it (it is whoever steps's).
    let (b, s2) = call_close(&w.lib, &a2, &a2.s, None, &call, &step_s, w.payer(&w.w, &fw)).unwrap();
    let sg = signed("a position liquidated under a call: its leg lost more than it has", &b, &w.keys);
    assert_eq!((s2.gain, s2.pay, s2.note.asked, s2.fee, s2.user), (-12 * KAS1, 5 * KAS1 - NOTE_MIN, -(5 * KAS1 - NOTE_MIN), 0, 0));
    assert_eq!(out_of(&sg, &hash_spk(&w.lib, &s2.note_hash())).1, (NOTE_MIN + s2.pay) as u64, "the note holds what the position paid");
    let n2 = nth(&sg, 2, s2.note.clone(), 6_610);
    let b = call_close_as(&w.lib, &a2, &a2.s, None, &call, &CallClose { pay: s2.pay - 1, ..s2.clone() }, &step_s, w.payer(&w.w, &fw));
    assert!(b.is_err() || !accepted(&b.unwrap(), &w.keys), "the note holds a sompi less than the position paid");

    // The third carries a withdrawal its user stated after the call (it landed at 6,610, the call's time is 6,500): the
    // statement is ended, its bond back, and the position liquidated. Disputed, both bonds go back.
    // (Review T31: of the time 6,600 of the members' grid, where it was 6,605.)
    let (st, said, _) = a3.s.c_state(KIND_C_WITHDRAW, KAS1, 0, &[P10 * 13 / 10], 6_600, a3.value as i64, xk(&w.w)).unwrap();
    let live = OLive { daa: 6_610, ..pos_stated(&w, &a3, &st, &said.said()) };
    let (b, s3) = call_close(&w.lib, &live, &a3.s, Some((&st, None)), &call, &step_s, w.payer(&w.f, &ff)).unwrap();
    let sg = signed("a position liquidated under a call, over a statement that landed after it", &b, &w.keys);
    // (The bond of a statement the user stated is paid with its coins, in one output.)
    assert_eq!((s3.gain, s3.note.asked, s3.user, s3.claimer_bond, s3.disputer_bond), (15 * KAS1, 15 * KAS1, 20 * KAS1 - NOTE_MIN - fee + st.bond, 0, 0));
    assert!(pays(&sg, &xk(&w.w), s3.user) && !pays(&sg, &xk(&w.w), st.bond));
    let n3 = nth(&sg, 2, s3.note.clone(), 6_620);
    let q = OLive { daa: 6_620, ..w.pointed(&live, 0) };
    let (b, s3d) = call_close(&w.lib, &q, &a3.s, Some((&st, Some((xk(&w.w), 0)))), &call, &step_s, w.payer(&w.f, &ff)).unwrap();
    assert_eq!(s3d, CallClose { disputer_bond: st.bond, ..s3.clone() });
    let sg = signed("the same, the statement disputed", &b, &w.keys);
    assert!(pays(&sg, &xk(&w.w), s3.user) && pays(&sg, &xk(&w.w), st.bond), "the disputer's bond back");
    // A statement of before the call's time (stated at 6,400, landed at 6,410) stands: the step does not end it,
    // nor where it is disputed after the call (the object spent is then the dispute's: review 54, F90).
    let (st0, said0, _) = a3.s.c_state(KIND_C_WITHDRAW, KAS1, 0, &[P10 * 13 / 10], 6_400, a3.value as i64, xk(&w.w)).unwrap();
    let early = OLive { daa: 6_410, ..pos_stated(&w, &a3, &st0, &said0.said()) };
    let over0 = a3.s.call_close_over(&call.s, a3.value as i64, Some((st0.bond, st0.stater_key, false))).unwrap();
    assert!(call_close(&w.lib, &early, &a3.s, Some((&st0, None)), &call, &step_s, w.payer(&w.f, &ff)).is_err());
    let b = call_close_as(&w.lib, &early, &a3.s, Some((&st0, None)), &call, &over0, &step_s, w.payer(&w.f, &ff));
    assert!(b.is_err() || !accepted(&b.unwrap(), &w.keys), "a statement that landed before the call's time is ended by a step");
    let q0 = OLive { daa: 6_600, ..w.pointed(&early, 0) };
    let over0d = a3.s.call_close_over(&call.s, a3.value as i64, Some((st0.bond, st0.stater_key, true))).unwrap();
    assert!(call_close(&w.lib, &q0, &a3.s, Some((&st0, Some((xk(&w.w), 0)))), &call, &step_s, w.payer(&w.f, &ff)).is_err());
    let b = call_close_as(&w.lib, &q0, &a3.s, Some((&st0, Some((xk(&w.w), 0)))), &call, &over0d, &step_s, w.payer(&w.f, &ff));
    assert!(b.is_err() || !accepted(&b.unwrap(), &w.keys), "a statement of before the call, disputed after it, is ended by a step");
    // (Answered right after the call it stands again, written anew: it is held to its own time still.)
    let again = OLive { s: st0.again(), daa: 6_650, ..early.clone() };
    assert!(call_close(&w.lib, &again, &a3.s, Some((&st0.again(), None)), &call, &step_s, w.payer(&w.f, &ff)).is_err());
    let b = call_close_as(&w.lib, &again, &a3.s, Some((&st0.again(), None)), &call, &over0, &step_s, w.payer(&w.f, &ff));
    assert!(b.is_err() || !accepted(&b.unwrap(), &w.keys), "a statement of before the call that stands again is ended by a step");

    // The notes applied to the called reserve: the legs out of the books; what they ask, claims; what one holds, the
    // reserve's.
    let pay_s = w.script("KpfResCallPay");
    let (b, sh1, c1) = step_apply(&w, &called, &n1, s1.young, w.payer(&w.f, &ff));
    let sg = signed("the first note, to the called reserve", &b, &w.keys);
    let (sh1, c1) = (nth(&sg, 0, sh1, 6_630), nth(&sg, 2, c1.unwrap(), 6_630));
    // (A claim is not paid while a row has a unit.)
    assert!(call_pay_iou(&w.lib, &sh1, &c1, &pay_s, w.payer(&w.f, &ff)).is_err());
    let b = call_pay_iou_as(&w.lib, &sh1, &c1, Reserve { owed: 0, ..sh1.s }, 0, &pay_s, w.payer(&w.f, &ff));
    assert!(b.is_err() || !accepted(&b.unwrap(), &w.keys), "a claim paid while a row has a unit");
    let (b, sh2, none) = step_apply(&w, &sh1, &n2, s2.young, w.payer(&w.f, &ff));
    let sh2 = nth(&signed("the second note: what it holds is the reserve's", &b, &w.keys), 0, sh2, 6_640);
    assert_eq!((none, sh2.s.held, sh2.s.owed), (None, called.s.held + s2.pay, 30 * KAS1));
    let (b, sh3, c3) = step_apply(&w, &sh2, &n3, s3.young, w.payer(&w.f, &ff));
    let sg = signed("the third note", &b, &w.keys);
    let (sh3, c3) = (nth(&sg, 0, sh3, 6_650), nth(&sg, 2, c3.unwrap(), 6_650));
    assert_eq!((sh3.s.rows, sh3.s.basis, sh3.s.owed, sh3.s.held), ([ReserveRow::EMPTY; 4].into(), 0, 45 * KAS1, 20 * KAS1 - fee + s2.pay));
    // (The call does not end while something is owed.)
    assert!(end_call(&w.lib, &sh3, &call, &pay_s, w.payer(&w.f, &ff)).is_err());
    let b = end_call_as(&w.lib, &sh3, &call, Reserve { called: 0, ..sh3.s }, &pay_s, w.payer(&w.f, &ff));
    assert!(b.is_err() || !accepted(&b.unwrap(), &w.keys), "the call ended while claims are owed");

    // The claims (docs 17.8c): 24.7 KAS held against 45 owed. None is paid before the call's time, a max delay and
    // three dispute periods: an input that landed then shows the time.
    use kpf_protocol::reserve::{Claim, Claims};
    let as_claim = |n: &OLive<Rest>| OLive { s: n.s.claim(), value: n.value, id: n.id, op: n.op, daa: n.daa };
    let (c1, c3) = (as_claim(&c1), as_claim(&c3));
    let held = sh3.s.held;
    let due = sh3.s.claims_time().unwrap();
    assert_eq!(due, T0 + w.terms().late_daa + 3 * 600);
    assert!(call_pay_claim(&w.lib, &sh3, &c1, &pay_s, w.payer(&w.f, &ff)).is_err(), "before the time of the claims");
    let (next, paid, left) = sh3.s.claim_paid_at(&c1.s, due).unwrap();
    let b = call_pay_claim_as(&w.lib, &sh3, &c1, next, paid, left, &pay_s, w.payer(&w.f, &ff));
    assert!(b.is_err() || !accepted(&b.unwrap(), &w.keys), "a claim paid before the time of the claims");
    assert!(sh3.s.claim_paid_at(&c1.s, due - 1).is_err());
    let fl = [KeyUtxo { daa: due as u64, ..fund(xk(&w.f), 36) }];
    // The first (30) is counted in a unit of a thousand sompi (45 KAS is above 3,000,000,000 sompi): it has at
    // most 7 parts in ten million less than its exact part. It is not whole: it goes on, with what it was paid.
    let (b, sh4, p1, left1) = call_pay_claim(&w.lib, &sh3, &c1, &pay_s, w.payer(&w.f, &fl)).unwrap();
    let sg = signed("a claim paid its part", &b, &w.keys);
    let exact = (30 * KAS1 as i128 * held as i128 / (45 * KAS1) as i128) as i64;
    assert!(p1 <= exact && exact - p1 <= exact / 1_000_000, "{p1} against {exact}");
    assert_eq!((sh4.held, sh4.owed, sh4.claims), (held - p1, 45 * KAS1, Claims { paid1: p1, owed2: 0, paid2: 0 }), "what is owed does not fall: what was paid is said beside it");
    assert_eq!(left1, Some(Claim { paid1: p1, ..c1.s }));
    assert!(pays(&sg, &xk(&w.w), p1));
    assert_eq!((sg.tx.outputs[0].value, &sg.tx.outputs[0].script_public_key), (sh3.value - p1 as u64, &hash_spk(&w.lib, &sh4.hash())));
    assert_eq!((sg.tx.outputs[2].value, &sg.tx.outputs[2].script_public_key), (c1.value, &hash_spk(&w.lib, &left1.unwrap().hash())), "the claim again");
    // (A copy of the reserve, for the closure: the compiler does not take `..sh3.s` there.)
    let before: Reserve = sh3.s;
    let paid_as = move |d: i64| -> Reserve {
        let mut x = before;
        x.held = held - d;
        x.claims = Claims { paid1: d, owed2: 0, paid2: 0 };
        x
    };
    for (what, next, paid, left) in [
        ("a sompi more", paid_as(p1 + 1), p1 + 1, Some(Claim { paid1: p1 + 1, ..c1.s })),
        ("all of it", paid_as(30 * KAS1.min(held)), (30 * KAS1).min(held), None),
        ("the claim spent while it is not whole", sh4, p1, None),
        ("the claim again as it was", sh4, p1, Some(c1.s)),
        ("what is owed falling", Reserve { owed: 15 * KAS1, ..sh4 }, p1, left1),
        ("the reserve no poorer", Reserve { held, ..sh4 }, p1, left1),
        ("nothing said of what was paid", Reserve { claims: Claims::default(), ..sh4 }, p1, left1),
    ] {
        let b = call_pay_claim_as(&w.lib, &sh3, &c1, next, paid, left, &pay_s, w.payer(&w.f, &fl));
        assert!(b.is_err() || !accepted(&b.unwrap(), &w.keys), "{what}");
    }
    // The other claim (15) has the same part of the same sum, whatever was paid before it.
    let (sh4, c1) = (nth(&sg, 0, sh4, due as u64 + 10), nth(&sg, 2, left1.unwrap(), due as u64 + 10));
    let (b, sh5, p3, left3) = call_pay_claim(&w.lib, &sh4, &c3, &pay_s, w.payer(&w.f, &fl)).unwrap();
    let sg = signed("the other claim paid its part", &b, &w.keys);
    assert!((p3 as i128 * 30 - p1 as i128 * 15).abs() <= 30 * 15 * 1_000, "one share: {p1} of 30 and {p3} of 15");
    assert_eq!((sh5.owed, sh5.claims.paid1, sh5.held), (45 * KAS1, p1 + p3, held - p1 - p3));
    let (sh5, c3) = (nth(&sg, 0, sh5, due as u64 + 20), nth(&sg, 2, left3.unwrap(), due as u64 + 20));
    // Nothing more is paid of what there is (a claim's part less what it was paid is nothing), and the call does
    // not end while what was paid is not what is owed: the reserve stays called.
    assert!(call_pay_claim(&w.lib, &sh5, &c1, &pay_s, w.payer(&w.f, &fl)).is_err());
    assert!(end_call(&w.lib, &sh5, &call, &pay_s, w.payer(&w.f, &fl)).is_err());
    let b = end_call_as(&w.lib, &sh5, &call, Reserve { called: 0, owed: 0, claims: Claims::default(), ..sh5.s }, &pay_s, w.payer(&w.f, &fl));
    assert!(b.is_err() || !accepted(&b.unwrap(), &w.keys), "the call ended while claims are owed");
    // Coins reach the reserve late (its owner's, here; what a position that owes pays is the same): they are the
    // claims', whose parts are of all the reserve ever held for them (review 65, F114).
    let fc = [fund(xk(&w.c), 38)];
    let (b, sh6) = reserve_deposit(&w.lib, &sh5, &w.script("KpfBackedDeposit"), 30 * KAS1, w.payer(&w.c, &fc)).unwrap();
    let sg = signed("coins reach a called reserve after its claims were paid their parts", &b, &w.keys);
    let sh6 = nth(&sg, 0, sh6, due as u64 + 30);
    let (b, sh7, q1, left) = call_pay_claim(&w.lib, &sh6, &c1, &pay_s, w.payer(&w.f, &fl)).unwrap();
    let sg = signed("the first claim paid whole", &b, &w.keys);
    assert_eq!((q1, left, sg.tx.outputs.iter().filter(|o| o.script_public_key == hash_spk(&w.lib, &c1.s.hash())).count()), (30 * KAS1 - p1, None, 0), "what it was not paid; spent");
    assert!(pays(&sg, &xk(&w.w), q1 + c1.value as i64), "what it was not paid, and what its note held");
    let sh7 = nth(&sg, 0, sh7, due as u64 + 40);
    assert!(end_call(&w.lib, &sh7, &call, &pay_s, w.payer(&w.f, &fl)).is_err());
    let (b, sh8, q3, left) = call_pay_claim(&w.lib, &sh7, &c3, &pay_s, w.payer(&w.f, &fl)).unwrap();
    let sg = signed("the last claim paid whole", &b, &w.keys);
    assert_eq!((q3, left, sh8.claims.paid1, sh8.owed), (15 * KAS1 - p3, None, 45 * KAS1, 45 * KAS1));
    // The call ends: the reserve is not called, owes nothing, and has what the claims left of the late coins.
    let sh8 = nth(&sg, 0, sh8, due as u64 + 50);
    let (b, open) = end_call(&w.lib, &sh8, &call, &pay_s, w.payer(&w.f, &fl)).unwrap();
    let sg = signed("the call ends", &b, &w.keys);
    assert_eq!((open.called, open.owed, open.claims, open.held, open.rows), (0, 0, Claims::default(), held + 30 * KAS1 - 45 * KAS1, [ReserveRow::EMPTY; 4].into()));
    assert_eq!((sg.tx.outputs[0].value, &sg.tx.outputs[0].script_public_key), (sh8.value + CALL_HOLD as u64, &hash_spk(&w.lib, &open.hash())));
    let b = end_call_as(&w.lib, &sh8, &call, sh8.s, &pay_s, w.payer(&w.f, &fl));
    assert!(b.is_err() || !accepted(&b.unwrap(), &w.keys), "the call spent and the reserve still called");
    let b = end_call_as(&w.lib, &sh8, &call, Reserve { called: 0, ..sh8.s }, &pay_s, w.payer(&w.f, &fl));
    assert!(b.is_err() || !accepted(&b.unwrap(), &w.keys), "the call ended and the claims' numbers left as they were");
}

/// A reserve that holds more than it owes by claims pays each in full; one that holds less pays a part and the claim
/// goes on; and a part below a note's least waits (the claim is not spent, and the call does not end).
#[test]
fn a_claim_is_paid_no_more_than_it_asks_and_a_reserve_of_nothing_pays_nothing() {
    use kpf_protocol::reserve::{Claim, Claims};
    let w = world();
    let base = seeded(&w);
    let ff = [fund(xk(&w.f), 36)];
    let pay_s = w.script("KpfResCallPay");
    let claim = |amount: i64, k: u8| OLive { s: Rest { sid: base.s.sid, key: xk(&w.w), amount }, value: NOTE_MIN as u64, id: base.id, op: op(70 + k), daa: 6_600 };
    for (what, held, owed, amount) in [
        ("more held than owed", 50 * KAS1, 30 * KAS1, 30 * KAS1),
        ("as much held as owed", 30 * KAS1, 30 * KAS1, 12 * KAS1),
        ("nothing held", 0, 30 * KAS1, 12 * KAS1),
        ("a sompi held", 1, 30 * KAS1, 30 * KAS1),
        ("a sompi held, of a part", 1, 30 * KAS1, 29 * KAS1),
        ("half, exact below 30 KAS owed", 10 * KAS1 + 1, 20 * KAS1 + 2, 7 * KAS1),
        ("a third of 3,000 KAS owed, in thousands of sompi", 1_000 * KAS1, 3_000 * KAS1, 300 * KAS1),
        ("a claim below a note's least, covered: paid whole whatever its size", 50 * KAS1, 30 * KAS1, NOTE_MIN / 4),
    ] {
        let s = Reserve { held, owed, called: 6_400, ..base.s };
        let live = OLive { s, value: (held + RESERVE_CARRIER) as u64, ..base.clone() };
        let c = OLive { s: claim(amount, 1).s.claim(), value: NOTE_MIN as u64, id: base.id, op: op(71), daa: 6_600 };
        let fl = [KeyUtxo { daa: s.claims_time().unwrap() as u64, ..fund(xk(&w.f), 36) }];
        let exact = (amount as i128 * held as i128 / owed as i128).min(amount as i128) as i64;
        match s.claim_paid_at(&c.s, i64::MAX) {
            Ok((next, p, left)) => {
                assert!(p <= exact && exact - p <= exact / 1_000_000 + 1, "{what}: {p} against {exact}");
                if owed < 3_000_000_000 || held >= owed {
                    assert_eq!(p, exact, "{what}");
                }
                assert_eq!((left.is_none(), next.owed, next.claims.paid1), (p == amount, owed, p), "{what}");
                let (b, n2, p2, l2) = call_pay_claim(&w.lib, &live, &c, &pay_s, w.payer(&w.f, &fl)).unwrap();
                assert_eq!((n2, p2, l2), (next, p, left));
                let sg = signed(&format!("{what}: a claim of {amount} paid {p}"), &b, &w.keys);
                // (The payment that makes a claim whole pays what its note held as well, whatever the part's size.)
                assert!(pays(&sg, &xk(&w.w), if left.is_none() { p + NOTE_MIN } else { p }), "{what}");
                if left.is_none() {
                    let short = call_pay_claim_as(&w.lib, &live, &c, next, p, left, &pay_s, w.payer(&w.f, &fl)).unwrap();
                    let mut short = short;
                    let last = short.tx.outputs.len() - 1;
                    short.tx.outputs[last].value -= 1;
                    assert!(!accepted(&short, &w.keys), "{what}: a sompi less to the claim's key");
                }
                let more = Reserve { held: held - p - 1, claims: Claims { paid1: p + 1, ..next.claims }, ..next };
                let b = call_pay_claim_as(&w.lib, &live, &c, more, p + 1, left.map(|l| Claim { paid1: l.paid1 + 1, ..l }), &pay_s, w.payer(&w.f, &fl));
                assert!(b.is_err() || !accepted(&b.unwrap(), &w.keys), "{what}: a sompi more");
            }
            Err(_) => {
                // A part below a note's least waits: the claim is not spent for it, nor paid it.
                assert!(exact < NOTE_MIN && exact < amount, "{what}");
                for (next, paid, left) in [
                    (Reserve { held: held - exact, claims: Claims { paid1: exact, owed2: 0, paid2: 0 }, ..s }, exact, Some(Claim { paid1: exact, ..c.s })),
                    (Reserve { held: held - exact, claims: Claims { paid1: amount, owed2: 0, paid2: 0 }, ..s }, exact, None),
                    (s, 0, Some(c.s)),
                ] {
                    let b = call_pay_claim_as(&w.lib, &live, &c, next, paid, left, &pay_s, w.payer(&w.f, &fl));
                    assert!(b.is_err() || !accepted(&b.unwrap(), &w.keys), "{what}: a part below a note's least");
                }
            }
        }
    }
    let _ = &ff;
    // The second class (docs 17.8c; no script writes a claim of it yet: the reserves and claims are made by hand):
    // it is paid of what the reserve ever held beyond what the first class is owed, and never before it.
    for (what, held, owed, cl, amounts, want) in [
        ("the first whole and half the second", 40 * KAS1, 30 * KAS1, Claims { paid1: 0, owed2: 20 * KAS1, paid2: 0 }, (30 * KAS1, 0, 10 * KAS1, 0), Some((35 * KAS1, false))),
        ("nothing beyond what the first is owed: the second waits", 20 * KAS1, 30 * KAS1, Claims { paid1: 0, owed2: 20 * KAS1, paid2: 0 }, (0, 0, 10 * KAS1, 0), None),
        ("a claim of the second alone, while the first is still owed", 40 * KAS1, 30 * KAS1, Claims { paid1: 0, owed2: 20 * KAS1, paid2: 0 }, (0, 0, 20 * KAS1, 0), Some((10 * KAS1, false))),
        ("the first paid already: all that is held is the second's", 15 * KAS1, 30 * KAS1, Claims { paid1: 30 * KAS1, owed2: 20 * KAS1, paid2: 0 }, (0, 0, 20 * KAS1, 0), Some((15 * KAS1, false))),
        ("the second covered: whole", 25 * KAS1, 30 * KAS1, Claims { paid1: 30 * KAS1, owed2: 20 * KAS1, paid2: 5 * KAS1 }, (0, 0, 20 * KAS1, 5 * KAS1), Some((15 * KAS1, true))),
        ("a claim of both, the first paid in part before", 30 * KAS1, 40 * KAS1, Claims { paid1: 10 * KAS1, owed2: 10 * KAS1, paid2: 0 }, (40 * KAS1, 10 * KAS1, 10 * KAS1, 0), Some((30 * KAS1, false))),
    ] {
        let s = Reserve { held, owed, called: 6_400, claims: cl, ..base.s };
        let live = OLive { s, value: (held + RESERVE_CARRIER) as u64, ..base.clone() };
        let c = OLive { s: Claim { sid: s.sid, key: xk(&w.w), amount1: amounts.0, paid1: amounts.1, amount2: amounts.2, paid2: amounts.3 }, value: NOTE_MIN as u64, id: base.id, op: op(72), daa: 6_600 };
        let fl = [KeyUtxo { daa: s.claims_time().unwrap() as u64, ..fund(xk(&w.f), 36) }];
        let got = s.claim_paid_at(&c.s, i64::MAX).ok();
        assert_eq!(got.map(|(_, p, left)| (p, left.is_none())), want, "{what}");
        match got {
            Some((next, p, left)) => {
                // (No more is paid than is held, and the first class is never left short by the second.)
                assert!(next.held >= 0 && next.held >= (next.owed - next.claims.paid1).min(next.held), "{what}");
                assert!(next.claims.paid2 <= (held + cl.paid1 + cl.paid2 - owed).max(0), "{what}: the second class has no more than what is beyond the first");
                let (b, n2, p2, l2) = call_pay_claim(&w.lib, &live, &c, &pay_s, w.payer(&w.f, &fl)).unwrap();
                assert_eq!((n2, p2, l2), (next, p, left));
                signed(&format!("{what}: paid {p}"), &b, &w.keys);
                let more = Reserve { held: next.held - 1, claims: Claims { paid2: next.claims.paid2 + 1, ..next.claims }, ..next };
                let b = call_pay_claim_as(&w.lib, &live, &c, more, p + 1, left.map(|l| Claim { paid2: l.paid2 + 1, ..l }), &pay_s, w.payer(&w.f, &fl));
                assert!(b.is_err() || !accepted(&b.unwrap(), &w.keys), "{what}: a sompi more to the second class");
            }
            None => {
                let b = call_pay_claim_as(&w.lib, &live, &c, Reserve { held: held - KAS1, claims: Claims { paid2: cl.paid2 + KAS1, ..cl }, ..s }, KAS1, Some(Claim { paid2: KAS1, ..c.s }), &pay_s, w.payer(&w.f, &fl));
                assert!(b.is_err() || !accepted(&b.unwrap(), &w.keys), "{what}: paid all the same");
            }
        }
    }
    // A claim of more than is owed, of nothing, to another reserve, or on a reserve that is not called: not paid.
    let s = Reserve { held: 50 * KAS1, owed: 30 * KAS1, called: 6_400, ..base.s };
    assert!(s.claim_paid(&claim(30 * KAS1 + 1, 2).s).is_err() && s.claim_paid(&claim(0, 2).s).is_err() && s.claim_paid(&Rest { sid: [0x44; 32], ..claim(KAS1, 2).s }).is_err());
    assert!(Reserve { called: 0, ..s }.claim_paid(&claim(KAS1, 2).s).is_err());
    let live = OLive { s: Reserve { called: 0, ..s }, value: (50 * KAS1 + RESERVE_CARRIER) as u64, ..base.clone() };
    let b = call_pay_iou_as(&w.lib, &live, &claim(KAS1, 2), Reserve { held: 49 * KAS1, owed: 29 * KAS1, called: 0, ..s }, KAS1, &pay_s, w.payer(&w.f, &ff));
    assert!(b.is_err() || !accepted(&b.unwrap(), &w.keys), "a claim paid by a reserve that is not called");
}

/// On random positions and calls, a step is the model's and no other.
#[test]
fn on_random_positions_a_liquidation_under_a_call_is_the_models() {
    let w = world();
    let base = seeded(&w);
    let ff = [fund(xk(&w.f), 36)];
    let step_s = w.script("KpfResCallClose");
    let mut r = Rng(0x13198a2e03707344);
    let (mut gained, mut lost, mut short_of, mut dust) = (0, 0, 0, 0);
    for case in 0..60 {
        // A call of four rows, one a market, at prices near 10.
        let mut ledger = base.s;
        for i in 0..4 {
            ledger = ledger.booked(&fleg(&w, i, 1, LONG, P10)).unwrap();
        }
        let mut prices = [0i64; 4];
        for p in prices.iter_mut() {
            *p = P10 / 100 * r.range(70, 130) + r.range(0, 999);
        }
        let reserve = OLive { s: ledger, ..base.clone() };
        let (_, call) = called_objs(&reserve, prices, 6_600);
        let n = r.range(1, 6) as usize;
        let legs: Vec<XLeg> = (0..n).map(|_| fleg(&w, r.range(0, 3) as usize, r.range(1, 40), if r.range(0, 1) == 0 { LONG } else { SHORT }, P10 / 100 * r.range(80, 120) + r.range(0, 999))).collect();
        let coins = match r.range(0, 5) {
            0 => r.range(0, NOTE_MIN + 10_000_000),
            1 => NOTE_MIN + r.range(0, 30_000_000),
            _ => r.range(1, 600) * KAS1 + r.range(0, KAS1 - 1),
        };
        let pos = cov(&w, &reserve, &legs, coins);
        let step = pos.s.call_close(&call.s, coins).expect("a step");
        if step.gain >= 0 { gained += 1 } else if step.pay < -step.gain { short_of += 1 } else { lost += 1 }
        if step.user == 0 { dust += 1 }
        let least = NOTE_MIN.min(coins - step.pay);
        assert!(step.pay + least + step.fee + step.user == coins || (step.user == 0 && coins - step.pay - least - step.fee < NOTE_MIN), "case {case}: the coins are the note's, the fee's and the user's");
        let (b, said) = call_close(&w.lib, &pos, &pos.s, None, &call, &step_s, w.payer(&w.f, &ff)).unwrap();
        assert_eq!(said, step);
        assert!(accepted(&b, &w.keys), "case {case}: the model's step is not the script's: {step:?}");
        let mut lies = vec![CallClose { note: Left { asked: step.note.asked + 1, ..step.note.clone() }, ..step.clone() }, CallClose { note: Left { asked: step.note.asked - 1, ..step.note.clone() }, ..step.clone() }];
        if step.user > 0 {
            lies.push(CallClose { user: step.user - 1, ..step.clone() });
        }
        if step.pay > 0 {
            lies.push(CallClose { pay: step.pay - 1, ..step.clone() });
        }
        for (k, lie) in lies.iter().enumerate() {
            let b = call_close_as(&w.lib, &pos, &pos.s, None, &call, lie, &step_s, w.payer(&w.f, &ff));
            assert!(b.is_err() || !accepted(&b.unwrap(), &w.keys), "case {case}: lie {k} is taken: {lie:?}");
        }
    }
    println!("steps under a call: {gained} gained, {lost} lost and paid, {short_of} lost more than they had, {dust} with nothing left for the user");
    assert!(gained >= 8 && lost >= 8 && short_of >= 3 && dust >= 2, "{gained} {lost} {short_of} {dust}");
}

/// An entry stated at or after the call's time is ended by anyone who shows the call: the marked position again,
/// the bonds back. One that landed before stands.
#[test]
fn an_entry_that_landed_after_the_call_is_ended_by_showing_the_call() {
    let w = world();
    let base = seeded(&w);
    let ff = [fund(xk(&w.f), 36)];
    let leg = fleg(&w, 0, 10, LONG, P10);
    let pos = cov(&w, &base, &[], 20 * KAS1);
    let (st, _said, marked, _after) = pos.s.c_enter(leg, 5 * KAS1, 0, &[], T0 + 100, pos.value as i64 + 5 * KAS1).unwrap();
    let reserve = OLive { s: base.s.booked(&leg).unwrap(), ..base.clone() };
    let (_, call) = called_objs(&reserve, [P10, 0, 0, 0], 6_600);
    let script = w.script("KpfResCallVoidOpenLeg");
    let live = OLive { s: st, value: (st.held + st.bond) as u64, id: base.id, op: op(85), daa: 6_610 };
    let b = call_void_open_leg(&w.lib, &live, &st, None, &marked, &call, &script, w.payer(&w.f, &ff)).unwrap();
    let sg = signed("an entry ended by the call", &b, &w.keys);
    assert_eq!((sg.tx.outputs[0].value, &sg.tx.outputs[0].script_public_key), (st.held as u64, &hash_spk(&w.lib, &marked.hash())), "the marked position again");
    assert_eq!(out_of(&sg, &hash_spk(&w.lib, &call.s.hash())).1, CALL_HOLD as u64, "the call again");
    assert!(pays(&sg, &st.stater_key, st.bond));
    // Disputed: both bonds back.
    let q = OLive { s: Pointed { st, disputer: xk(&w.c), point: 2 }, value: (st.held + 2 * st.bond) as u64, id: live.id, op: live.op, daa: live.daa };
    let b = call_void_open_leg(&w.lib, &q, &st, Some((xk(&w.c), 2)), &marked, &call, &script, w.payer(&w.f, &ff)).unwrap();
    let sg = signed("an entry disputed, ended by the call", &b, &w.keys);
    assert!(pays(&sg, &st.stater_key, st.bond) && pays(&sg, &xk(&w.c), st.bond));
    // One of before the call's time (stated at 6,600, landed at 6,610, under a call of 6,611) stands, disputed
    // after the call or not; and the call of another reserve ends nothing.
    let later = OLive { s: Called { time: 6_611, ..call.s }, ..call.clone() };
    let q_after = OLive { s: q.s, value: q.value, id: q.id, op: q.op, daa: 6_700 };
    assert!(call_void_open_leg(&w.lib, &q_after, &st, Some((xk(&w.c), 2)), &marked, &later, &script, w.payer(&w.f, &ff)).is_err());
    assert!(call_void_open_leg(&w.lib, &live, &st, None, &marked, &later, &script, w.payer(&w.f, &ff)).is_err());
    let b = call_void_open_leg(&w.lib, &OLive { daa: 6_700, ..live.clone() }, &st, None, &marked, &later, &script, w.payer(&w.f, &ff)).unwrap();
    let mut t = b.clone();
    assert!(accepted(&t, &w.keys), "(landed at 6,700, after a call of 6,611: ended)");
    // (The same transaction, its object's place in the chain before the call's time.)
    for e in t.entries.iter_mut().take(1) {
        e.block_daa_score = 6_610;
    }
    assert!(!accepted(&t, &w.keys), "an entry that landed before the call's time is ended");
    let other = OLive { s: Called { sid: [0x44; 32], ..call.s }, ..call.clone() };
    assert!(call_void_open_leg(&w.lib, &live, &st, None, &marked, &other, &script, w.payer(&w.f, &ff)).is_err());
}

/// Review 54, F89 and F88. A position whose output holds less than it must pay is liquidated all the same, for what
/// the output holds (its leg leaves the books, and the claims of its reserve are paid). And a statement on a reserve
/// has a bond of a note's least at the least, whatever the reserve holds.
#[test]
fn a_position_that_holds_less_than_it_says_is_liquidated_and_a_small_reserves_draw_has_a_bond() {
    let w = world();
    let base = seeded(&w);
    let ff = [fund(xk(&w.f), 36)];
    let leg = fleg(&w, 0, 10, SHORT, P10);
    let reserve = OLive { s: base.s.booked(&leg).unwrap(), ..base.clone() };
    let (_, call) = called_objs(&reserve, [P10 * 14 / 10, 0, 0, 0], 6_600);
    // The position says 1,000 KAS and its output holds 30; its leg lost 40 at the call's price.
    let x = cov(&w, &reserve, &[leg], 1_000 * KAS1);
    let thin = OLive { value: 30 * KAS1 as u64, ..x };
    let (b, step) = call_close(&w.lib, &thin, &thin.s, None, &call, &w.script("KpfResCallClose"), w.payer(&w.f, &ff)).unwrap();
    let sg = signed("a position whose output holds less than it lost, liquidated", &b, &w.keys);
    assert_eq!((step.gain, step.pay, step.note.asked, step.fee, step.user), (-40 * KAS1, 30 * KAS1, -30 * KAS1, 0, 0), "it pays what its output holds");
    assert_eq!(out_of(&sg, &hash_spk(&w.lib, &step.note_hash())).1, (NOTE_MIN + 30 * KAS1) as u64);
    // (The note then gives the reserve what it holds above its least: the 30.)
    let note = nth(&sg, 2, step.note.clone(), 6_610);
    let (called, _) = called_objs(&reserve, [P10 * 14 / 10, 0, 0, 0], 6_600);
    let (b, after, _) = step_apply(&w, &called, &note, step.young, w.payer(&w.f, &ff));
    signed("its note applied", &b, &w.keys);
    assert_eq!((after.held, after.rows), (called.s.held + 30 * KAS1, [ReserveRow::EMPTY; 4].into()));

    // A reserve of 1 KAS at a tenth: its bond would be 0.1 KAS; a withdrawal's is a KAS at the least (review 56, F101).
    let small = OLive { s: Reserve { held: KAS1, ..base.s }, value: (KAS1 + RESERVE_CARRIER) as u64, ..base.clone() };
    assert_eq!(small.s.bond(), KAS1);
    let fc = [fund(xk(&w.c), 30)];
    let (b, st, d) = reserve_withdraw(&w.lib, &small, &w.script("KpfStmtState"), KAS1 / 2, [0; 4], T0, w.payer(&w.c, &fc)).unwrap();
    let sg = signed("a small reserve's withdrawal stated", &b, &w.keys);
    assert_eq!((st.bond, sg.tx.outputs[0].value), (KAS1, small.value + KAS1 as u64));
    let cheap = Statement { bond: KAS1 / 10, ..st };
    let b = state_raw(&w.lib, &small, &small.s.fixed_hash(), &small.s.moving(), &cheap, &said(&small.s, &d), small.s.form(), &w.script("KpfStmtState"), w.payer(&w.c, &fc)).unwrap();
    assert!(!accepted(&b, &w.keys), "a withdrawal stated at the reserve's rate of what it holds, below a KAS");
    // And a reserve-backed position's statement has a bond of a note's least at the least (F100): a position of 1 KAS.
    let leg1 = fleg(&w, 1, 1, LONG, P10);
    let tiny = cov(&w, &reserve, &[leg1], KAS1);
    assert_eq!((tiny.s.bond(), tiny.s.c_bond()), (KAS1 / 10, NOTE_MIN));
    let (st, said, _) = tiny.s.c_state(KIND_C_LEG_CLOSE, 0, ALL, &[P10], T0, tiny.value as i64, xk(&w.w)).unwrap();
    assert_eq!(st.bond, NOTE_MIN + kpf_protocol::reserve::NOTE_BACK, "the floor, and what the leaving's note holds for its user (docs 15.21)");
    pos_stated(&w, &tiny, &st, &said.said());
    assert!(position_state(&w.lib, &tiny, &w.script("KpfStmtState"), &Statement { bond: KAS1 / 10, ..st }, &said.said(), w.payer(&w.w, &[fund(xk(&w.w), 34)])).is_err());
    let b = state_raw(&w.lib, &tiny, &tiny.s.fixed_hash(), &tiny.s.moving(), &Statement { bond: KAS1 / 10, ..st }, &said.said(), tiny.s.form(), &w.script("KpfStmtState"), w.payer(&w.w, &[fund(xk(&w.w), 34)])).unwrap();
    assert!(!accepted(&b, &w.keys), "a leaving stated at the position's rate of its coins, below a note's least");
}

// ---------------------------------------------------------------- a position changes hands (docs 15)

/// A reserve-backed position is handed to another key by its user and whoever takes it: the position again under the other
/// key, nothing else of it changed, the reserve not shown; what the taker pays the leaver is in the transaction. And
/// two positions of one user under one reserve become one: the legs and the coins of both, the later time; the reserve
/// shown, as it is, and not called.
#[test]
fn a_position_changes_hands_and_two_of_one_user_become_one() {
    let w = world();
    let base = seeded(&w);
    let (l1, l2) = (fleg(&w, 0, 10, LONG, P10), fleg(&w, 1, 5, SHORT, P10));
    let reserve = OLive { s: base.s.booked(&l1).unwrap().booked(&l2).unwrap(), ..base.clone() };
    let a1 = cov(&w, &reserve, &[l1], 20 * KAS1);
    // The watcher's position goes to the funder, who pays 3 KAS for it.
    let ff = [fund(xk(&w.f), 36)];
    let (b, mine) = position_hand_over(&w.lib, &a1, &w.script("KpfBackedHandOver"), xk(&w.f), 0, w.payer(&w.f, &ff)).unwrap();
    let sg = signed("a position handed over", &b, &w.keys);
    // (The position says the time before which nothing is done on it at will again: when its output landed, and a
    // max delay. Review 57, F104.)
    let late = a1.s.t.late_daa;
    assert_eq!(mine, Position { a_key: xk(&w.f), cooldown: a1.daa as i64 + late, ..a1.s.clone() });
    assert_eq!((sg.tx.outputs[0].value, &sg.tx.outputs[0].script_public_key), (a1.value, &hash_spk(&w.lib, &mine.hash())));
    // (What the taker pays the leaver is in the same transaction, and no script's: the two signatures hold it.)
    let (paid, _) = position_hand_over(&w.lib, &a1, &w.script("KpfBackedHandOver"), xk(&w.f), 3 * KAS1, w.payer(&w.f, &ff)).unwrap();
    assert!(accepted(&paid, &w.keys));
    assert!(pays(&paid.sign(&w.keys).unwrap(), &xk(&w.w), 3 * KAS1), "the leaver is paid in the same transaction");
    assert_eq!(sg.tx.inputs.len(), 3, "the position, the script and the taker's coin: no reserve");
    // Not: the position written with other coins, another leg's entry, another time, or holding less.
    for (what, other) in [
        ("a coin more in it", Position { a_margin: mine.a_margin + 1, ..mine.clone() }),
        ("no time written", Position { cooldown: 0, ..mine.clone() }),
        ("a time a block sooner", Position { cooldown: mine.cooldown - 1, ..mine.clone() }),
        ("a leg at another entry", Position { legs: vec![XLeg { entry: P10 / 2, ..l1 }], ..mine.clone() }),
        ("no time before which its user states nothing", Position { b_counter_margin: mine.b_counter_margin + 1, ..mine.clone() }),
        ("another reserve", Position { reserve: Some([0x44; 32]), ..mine.clone() }),
        ("the clearing party's key changed with it", Position { b_key: xk(&w.f), ..mine.clone() }),
    ] {
        let mut t = b.clone();
        t.tx.outputs[0].script_public_key = hash_spk(&w.lib, &other.hash());
        assert!(!accepted(&t, &w.keys), "{what}");
    }
    let mut t = b.clone();
    t.tx.outputs[0].value -= 1;
    assert!(!accepted(&t, &w.keys), "the position holds a sompi less");
    // Whoever takes it signs: the same transaction signed without the taker's key on the position is refused.
    let mut only = KeySet::new();
    only.add_keypair(w.w);
    assert!(b.sign(&only).is_err() || !accepted(&b, &only), "handed over without the taker's signature");
    // Handed on at once it is not: the taker's coin landed before the time the position now says. With a coin that
    // landed at that time, it is; and an addition waits the same way.
    let handed = OLive { s: mine.clone(), daa: 6_150, ..a1.clone() };
    let old_coin = [KeyUtxo { daa: 0, ..fund(xk(&w.w), 38) }];
    assert!(position_hand_over(&w.lib, &handed, &w.script("KpfBackedHandOver"), xk(&w.w), 0, w.payer(&w.w, &old_coin)).is_err());
    assert!(position_deposit(&w.lib, &handed, &w.script("KpfBackedDeposit"), SIDE_A, KAS1, w.payer(&w.f, &old_coin)).is_err());
    let new_coin = [KeyUtxo { daa: mine.cooldown as u64, ..fund(xk(&w.w), 39) }];
    let (b, back) = position_hand_over(&w.lib, &handed, &w.script("KpfBackedHandOver"), xk(&w.w), 0, w.payer(&w.w, &new_coin)).unwrap();
    signed("handed on, a max delay later", &b, &w.keys);
    assert_eq!((back.a_key, back.cooldown), (xk(&w.w), mine.cooldown.max(6_150 + late)));
    // (The same transaction with the coin a block older: refused at the engine.)
    let mut t = b.clone();
    for e in t.entries.iter_mut().skip(2).take(1) {
        e.block_daa_score = mine.cooldown as u64 - 1;
    }
    assert!(!accepted(&t, &w.keys), "handed on before the time the position says");
    let new_f = [KeyUtxo { daa: mine.cooldown as u64, ..fund(xk(&w.f), 40) }];
    let (b, more) = position_deposit(&w.lib, &handed, &w.script("KpfBackedDeposit"), SIDE_A, KAS1, w.payer(&w.f, &new_f)).unwrap();
    signed("added to, a max delay later", &b, &w.keys);
    assert_eq!((more.a_margin, more.cooldown), (mine.a_margin + KAS1, mine.cooldown.max(6_150 + late)));
    let mut t = b.clone();
    for e in t.entries.iter_mut().skip(2).take(1) {
        e.block_daa_score = mine.cooldown as u64 - 1;
    }
    assert!(!accepted(&t, &w.keys), "added to before the time the position says");
    // The position is the taker's from there: a statement of its own, and the old user states none.
    let held = a1.value as i64;
    assert!(mine.c_state(KIND_C_WITHDRAW, KAS1, 0, &[P10], T0, held, xk(&w.f)).is_ok() && mine.c_state(KIND_C_WITHDRAW, KAS1, 0, &[P10], T0, held, xk(&w.w)).is_err());

    // Two positions of one user: a long of 10 with 20 KAS, a short of 5 with 8 KAS and a time; joined.
    let a2 = { let x = cov(&w, &reserve, &[l2], 8 * KAS1); OLive { s: Position { b_counter_margin: 7_000, ..x.s.clone() }, op: op(81), ..x } };
    let fw = [fund(xk(&w.w), 37)];
    let join = w.script("KpfBackedMerge");
    let (b, one) = position_merge(&w.lib, &a1, &a2, &reserve, &join, w.payer(&w.w, &fw)).unwrap();
    let sg = signed("two positions joined", &b, &w.keys);
    assert_eq!((one.legs.clone(), one.a_margin, one.a_counter_margin, one.b_counter_margin), (vec![l1, l2], 28 * KAS1, 2, 7_000));
    assert_eq!((sg.tx.outputs[0].value, &sg.tx.outputs[0].script_public_key), (a1.value + a2.value, &hash_spk(&w.lib, &one.hash())));
    assert_eq!((sg.tx.outputs[2].value, &sg.tx.outputs[2].script_public_key), (reserve.value, &hash_spk(&w.lib, &reserve.s.hash())), "the reserve as it is");
    // (One position of the two: a gain of the one's leg stands for the other's in its user's standing.)
    assert!(one.c_check().is_ok());
    for (what, other) in [
        ("a coin more than the two had", Position { a_margin: one.a_margin + 1, ..one.clone() }),
        ("the earlier of the two times", Position { b_counter_margin: 0, ..one.clone() }),
        ("one leg of the two", Position { legs: vec![l1], a_counter_margin: 1, ..one.clone() }),
        ("the legs the other way round", Position { legs: vec![l2, l1], ..one.clone() }),
    ] {
        let mut t = b.clone();
        t.tx.outputs[0].script_public_key = hash_spk(&w.lib, &other.hash());
        assert!(!accepted(&t, &w.keys), "{what}");
    }
    let mut t = b.clone();
    t.tx.outputs[2].script_public_key = hash_spk(&w.lib, &Reserve { held: reserve.s.held + 1, ..reserve.s }.hash());
    assert!(!accepted(&t, &w.keys), "the reserve written otherwise");
    // Not joined: under a called reserve; another user's; of another reserve; more than six legs between them.
    let called = OLive { s: Reserve { called: 6_400, ..reserve.s }, ..reserve.clone() };
    assert!(position_merge(&w.lib, &a1, &a2, &called, &join, w.payer(&w.w, &fw)).is_err());
    let theirs = OLive { s: mine.clone(), ..a1.clone() };
    assert!(position_merge(&w.lib, &theirs, &a2, &reserve, &join, w.payer(&w.w, &fw)).is_err());
    let elsewhere = OLive { s: Position { reserve: Some([0x44; 32]), ..a2.s.clone() }, ..a2.clone() };
    assert!(position_merge(&w.lib, &a1, &elsewhere, &reserve, &join, w.payer(&w.w, &fw)).is_err());
    let four = cov(&w, &reserve, &[l1, l1, l1, l1], 20 * KAS1);
    let three = OLive { op: op(82), ..cov(&w, &reserve, &[l2, l2, l2], 20 * KAS1) };
    assert!(position_merge(&w.lib, &four, &three, &reserve, &join, w.payer(&w.w, &fw)).is_err());
    let two = OLive { op: op(83), ..cov(&w, &reserve, &[l2, l2], 20 * KAS1) };
    let (b, six) = position_merge(&w.lib, &four, &two, &reserve, &join, w.payer(&w.w, &fw)).unwrap();
    signed("four legs and two joined: six", &b, &w.keys);
    assert_eq!((six.legs.len(), six.a_counter_margin), (6, 6));
}

/// Review 58, F105. A statement out of its time is ended by anyone for half its bond, and the other half stays in
/// the script's copy: its own stater has no round for two fees. And an entry's time is not ahead of the chain:
/// the transaction shows an input that landed at or after it.
#[test]
fn a_statement_out_of_its_time_costs_half_its_bond_and_an_entry_is_not_of_a_time_ahead() {
    let w = world();
    let base = seeded(&w);
    let leg = fleg(&w, 0, 10, LONG, P10);
    let reserve = OLive { s: base.s.booked(&leg).unwrap(), ..base.clone() };
    let pos = cov(&w, &reserve, &[leg], 20 * KAS1);
    let ff = [fund(xk(&w.f), 36)];
    // A take of a time ahead (7,500; it lands at 6,510): nothing applies or disputes it; anyone ends it.
    let (st, said, _) = pos.s.c_state(KIND_C_WITHDRAW, KAS1, 0, &[P10], 7_500, pos.value as i64, xk(&w.w)).unwrap();
    let live = pos_stated(&w, &pos, &st, &said.said());
    assert!(!st.in_time(live.daa));
    assert!(stated_apply(&w.lib, &live, &w.script("KpfStmtApply"), w.payer(&w.f, &ff)).is_err() || !accepted(&stated_apply(&w.lib, &live, &w.script("KpfStmtApply"), w.payer(&w.f, &ff)).unwrap(), &w.keys));
    let late = w.script("KpfStmtVoid");
    let b = stated_void(&w.lib, &live, &late, xk(&w.f), w.payer(&w.f, &ff)).unwrap();
    let sg = signed("a statement of a time ahead, ended", &b, &w.keys);
    assert_eq!((sg.tx.outputs[0].value, &sg.tx.outputs[0].script_public_key), (pos.value, &hash_spk(&w.lib, &pos.s.hash())), "the position again");
    assert!(pays(&sg, &xk(&w.f), st.bond / 2) && !pays(&sg, &xk(&w.f), st.bond), "half the bond to whoever ends it");
    // (The whole bond to whoever ends it, the copy keeping none of it: refused.)
    let mut t = b.clone();
    t.tx.outputs[1].value -= (st.bond - st.bond / 2) as u64;
    let n = t.tx.outputs.len();
    t.tx.outputs[n - 1].value += (st.bond - st.bond / 2) as u64;
    assert!(!accepted(&t, &w.keys), "the whole bond to whoever ends a statement out of its time");
    // One that landed in time is not ended so.
    let (st2, said2, _) = pos.s.c_state(KIND_C_WITHDRAW, KAS1, 0, &[P10], T0, pos.value as i64, xk(&w.w)).unwrap();
    let live2 = pos_stated(&w, &pos, &st2, &said2.said());
    assert!(stated_void(&w.lib, &live2, &late, xk(&w.f), w.payer(&w.f, &ff)).is_err());

    // An entry of a time ahead of every input of its transaction is not stated.
    let user = cov(&w, &base, &[], 20 * KAS1);
    let fw = [fund(xk(&w.w), 37)];
    let enter = w.script("KpfBackedOpenLeg");
    assert!(open_leg_state(&w.lib, &user, &base, &enter, SEED, raw(w.markets[0].committee_id, leg), 5 * KAS1, &[], T0 + 1, w.payer(&w.w, &fw)).is_err(), "the funder's coin landed a block before the entry's time");
    let (b, ..) = open_leg_state(&w.lib, &user, &base, &enter, SEED, raw(w.markets[0].committee_id, leg), 5 * KAS1, &[], T0, w.payer(&w.w, &fw)).unwrap();
    assert!(accepted(&b, &w.keys));
    // (The same transaction, the coin shown a block older than the entry's time: refused at the engine.)
    let mut t = b.clone();
    for e in t.entries.iter_mut().skip(3).take(1) {
        e.block_daa_score = T0 as u64 - 1;
    }
    assert!(!accepted(&t, &w.keys), "an entry of a time ahead of the input it shows");
}

// ---------------------------------------------------------------- one position made two (docs 16.2)

/// A leg leaves a reserve-backed account for a position of its own, by its user's statement: each of the two stands by
/// itself at the prices stated, no note is written and the reserve is not shown. The new position is then joined to
/// another, or handed over: a leg moves between positions, and a part of a position is sold.
#[test]
fn a_leg_leaves_a_position_for_one_of_its_own_and_each_of_the_two_stands() {
    use kpf_protocol::backed::KIND_C_SPLIT;
    let w = world();
    let base = seeded(&w);
    let legs = two_legs(&w);
    let reserve = OLive { s: base.s.booked(&legs[0]).unwrap().booked(&legs[1]).unwrap(), ..base.clone() };
    let pos = cov(&w, &reserve, &legs, 40 * KAS1);
    let a = [P10, P10];
    // The short of 5 units of market 1 (worth 50 KAS) leaves with 10 KAS: 30 stay with the long of 10 (worth 100).
    let (live, said, o, sg) = c_applied(&w, "a leg leaves for a position of its own", &pos, KIND_C_SPLIT, 10 * KAS1, 2, &a, &w.w);
    let (stays, new) = (o.after.clone().unwrap(), o.split.clone().unwrap());
    assert_eq!((o.note.clone(), o.paid, o.fee), (None, 0, 0), "no note: the books are as they were");
    assert_eq!((stays.legs.clone(), stays.a_margin, stays.a_counter_margin), (vec![legs[0]], 30 * KAS1, 1));
    assert_eq!((new.legs.clone(), new.a_margin, new.a_counter_margin, new.a_key, new.reserve), (vec![legs[1]], 10 * KAS1, 1, pos.s.a_key, pos.s.reserve));
    assert_eq!((stays.b_counter_margin, new.b_counter_margin), (live.s.t0 + 2 * (pos.s.t.late_daa + 2 * pos.s.dispute_period), stays.b_counter_margin), "both say the time a statement of the user's writes");
    assert_eq!((sg.tx.outputs[0].value, &sg.tx.outputs[0].script_public_key), (30 * KAS1 as u64, &hash_spk(&w.lib, &stays.hash())));
    assert_eq!(out_of(&sg, &hash_spk(&w.lib, &new.hash())).1, 10 * KAS1 as u64, "the new position, under the same id");
    assert!(stays.c_check().is_ok() && new.c_check().is_ok());
    // Its end is answered right; and the ends that are not the rule's, wrong.
    end_answered(&w, "a split", &pos, &live, &said, true);
    let up = pos.s.t.mmr_bps + pos.s.t.g_bps;
    let need = |worth: i64| NOTE_MIN + (worth * up + 9_999) / 10_000;
    let lie = |what: &str, amount: i64, skip: i64, stater_key: [u8; 32], t0: i64, want: bool| {
        let rows = pos.s.c_trace(&a, skip.max(1)).unwrap();
        let lc = kpf_protocol::backed::chain_of_one(&pos.s.legs[(skip.max(1) - 1) as usize]);
        let s = CSaid { amount, skip, lc, head: pos.s.c_head(), rows };
        let judged = pos.s.c_end(KIND_C_SPLIT, &s, &stater_key, pos.value as i64, t0).unwrap();
        assert_eq!(judged.is_some(), want, "{what}: the model");
        // (Stated with the outputs of the rule where it has any; else with those of the split above.)
        let outs = judged.map(|o| o.outs).unwrap_or(o.outs);
        let st = Statement { position: pos.s.hash(), dispute_period: pos.s.dispute_period, max_delay: pos.s.t.late_daa, kind: KIND_C_SPLIT, t0, arg: s.arg(), outs, bond: pos.s.c_bond(), stater_key, held: pos.value as i64 };
        // (Step 1: by a key its kind is not stated by, refused when stated, where its end was answered wrong.)
        if !kpf_protocol::thin::may_state(st.kind, &pos.s.a_key, &pos.s.b_key, &st.stater_key) {
            assert!(!pos_state_taken(&w, &pos, &st, &s.said()), "{what}: refused when stated");
            return;
        }
        let live = pos_stated(&w, &pos, &st, &s.said());
        end_answered(&w, what, &pos, &live, &s, want);
    };
    lie("the least the new position stands by", need(50 * KAS1), 2, xk(&w.w), T0, true);
    lie("a sompi less than the new position stands by", need(50 * KAS1) - 1, 2, xk(&w.w), T0, false);
    lie("the most that leaves the position that stays standing", 40 * KAS1 - need(100 * KAS1), 2, xk(&w.w), T0, true);
    lie("a sompi more than leaves the position that stays standing", 40 * KAS1 - need(100 * KAS1) + 1, 2, xk(&w.w), T0, false);
    lie("by another key than the user's", 10 * KAS1, 2, xk(&w.f), T0, false);
    lie("no leg named", 10 * KAS1, 0, xk(&w.w), T0, false);
    lie("nothing with the leg", 0, 2, xk(&w.w), T0, false);
    // A position of one leg is not made two.
    let one = cov(&w, &reserve, &legs[..1], 40 * KAS1);
    assert!(one.s.c_state(KIND_C_SPLIT, 10 * KAS1, 1, &[P10], T0, one.value as i64, xk(&w.w)).is_err());
    // A leg that lost carries what it lost: at 12 the short of 5 has lost 10 KAS, and stands alone with 13.5 more.
    let up12 = [P10, P10 * 12 / 10];
    let least = NOTE_MIN + (60 * KAS1 * up + 9_999) / 10_000 + 10 * KAS1;
    assert!(pos.s.c_state(KIND_C_SPLIT, least, 2, &up12, T0, pos.value as i64, xk(&w.w)).is_ok());
    assert!(pos.s.c_state(KIND_C_SPLIT, least - 1, 2, &up12, T0, pos.value as i64, xk(&w.w)).is_err());

    // The new position is joined to another of its user's (a leg moved), or handed over (a part sold).
    let new_live = OLive { s: new.clone(), value: 10 * KAS1 as u64, id: pos.id, op: op(86), daa: 6_700 };
    let other = OLive { op: op(87), ..cov(&w, &reserve, &[fleg(&w, 2, 3, LONG, P10)], 20 * KAS1) };
    let reserve2 = OLive { s: reserve.s.booked(&fleg(&w, 2, 3, LONG, P10)).unwrap(), ..reserve.clone() };
    let fw = [fund(xk(&w.w), 37)];
    let (b, moved) = position_merge(&w.lib, &other, &new_live, &reserve2, &w.script("KpfBackedMerge"), w.payer(&w.w, &fw)).unwrap();
    signed("the leg joined to another position: it moved", &b, &w.keys);
    assert_eq!((moved.legs.clone(), moved.a_margin, moved.b_counter_margin), (vec![fleg(&w, 2, 3, LONG, P10), legs[1]], 30 * KAS1, new.b_counter_margin));
    let ff = [fund(xk(&w.f), 36)];
    let (b, sold) = position_hand_over(&w.lib, &new_live, &w.script("KpfBackedHandOver"), xk(&w.f), 0, w.payer(&w.f, &ff)).unwrap();
    signed("the leg's position handed over: a part sold", &b, &w.keys);
    assert_eq!((sold.a_key, sold.legs.clone()), (xk(&w.f), vec![legs[1]]));
}

// ---------------------------------------------------------------- a gain withdrawn of a leg that stays (docs 16.3)

use kpf_protocol::backed::KIND_C_MARK;
use kpf_protocol::reserve::MarkNote;

fn mark_note(sg: &OSigned, w: &World, n: &MarkNote, daa: u64) -> OLive<MarkNote> {
    let (k, _) = out_of(sg, &hash_spk(&w.lib, &n.hash()));
    nth(sg, k, *n, daa)
}

/// The user of a reserve-backed position takes a gain out of a leg that stays: the leg is from now entered at a price
/// between its entry and the price stated, and what it gained up to there is asked of the reserve. What it keeps
/// unrealized is the band a leaving takes, so that the mark and the leaving together ask what the leaving alone
/// would have. No unit moves, and the reserve's equity is what it was at any price.
#[test]
fn a_gain_is_taken_out_of_a_leg_that_stays_and_the_band_is_taken_once() {
    use kpf_protocol::posobj::{outcome, PosObj, Host};
    let w = world();
    let base = seeded(&w);
    let legs = two_legs(&w);
    let reserve = OLive { s: base.s.booked(&legs[0]).unwrap().booked(&legs[1]).unwrap(), ..base.clone() };
    let pos = cov(&w, &reserve, &legs, 40 * KAS1);
    let fw = [fund(xk(&w.w), 44)];
    let (g2, up) = (2 * pos.s.t.g_bps, pos.s.t.mmr_bps + pos.s.t.g_bps);
    let band = |worth: i64| (worth * g2 + 9_999) / 10_000;

    // The long of 10 units from 10, at 12: its new entry is the nearest to 12 that leaves the band of 120 KAS
    // unrealized, and what it gained up to there is asked of the reserve. The coins stay.
    let up12 = [P10 * 12 / 10, P10];
    let ne = pos.s.mark_entry(&legs[0], up12[0]).unwrap();
    let asked = 10 * ne - 100 * KAS1;
    assert!(ne < up12[0] && asked > 0 && 10 * (up12[0] - ne) >= band(120 * KAS1) && 10 * (up12[0] - ne - 1) < band(120 * KAS1));
    let (live1, said1, o1, sg) = c_applied(&w, "a gain withdrawn of a leg that stays", &pos, KIND_C_MARK, 0, 1, &up12, &w.w);
    let (after, note) = (o1.after.clone().unwrap(), o1.mark.unwrap());
    assert_eq!((said1.amount, o1.note.clone(), o1.split.clone(), o1.paid, o1.fee), (ne, None, None, 0, 0));
    assert_eq!((note, note.value()), (MarkNote { sid: reserve.s.sid, leg: legs[0], entry: ne, key: xk(&w.w), asked }, NOTE_MIN));
    let marked = XLeg { entry: ne, ..legs[0] };
    assert_eq!((after.legs.clone(), after.a_margin, after.a_counter_margin), (vec![marked, legs[1]], 40 * KAS1, 2));
    assert_eq!(after.b_counter_margin, live1.s.t0 + 2 * (pos.s.t.late_daa + 2 * pos.s.dispute_period), "it writes the position's time");
    assert_eq!((sg.tx.outputs[0].value, &sg.tx.outputs[0].script_public_key), (40 * KAS1 as u64, &hash_spk(&w.lib, &after.hash())));
    assert!(after.c_check().is_ok());
    end_answered(&w, "a mark", &pos, &live1, &said1, true);
    // (What is kept of it reads back, and the statement's outcome is the position and the note.)
    assert_eq!(PosObj::decode(&PosObj::Mark(note).encode()).unwrap(), PosObj::Mark(note));
    assert_eq!(outcome(&Host::Position(pos.s.clone()), &live1.s, &said1.said()), vec![PosObj::Position(after.clone()), PosObj::Mark(note)]);

    // Its note is applied: the reserve pays, what its legs were entered at takes the new entry, and its equity is
    // what it was at any price. No row moves.
    let note1 = mark_note(&sg, &w, &note, 6_700);
    assert_eq!(note1.value, (NOTE_MIN + kpf_protocol::reserve::NOTE_BACK) as u64);
    let (b, next, rest) = apply_mark(&w.lib, &reserve, &note1, &w.script(mark_script_on(&(&reserve).s)), w.payer(&w.w, &fw)).unwrap();
    let sg = signed("the note that a leg was marked, applied", &b, &w.keys);
    assert!(pays(&sg, &xk(&w.w), asked + kpf_protocol::reserve::NOTE_BACK) && rest.is_none(), "what the reserve pays, and what the note held for its user (docs 15.21)");
    assert_eq!((next.held, next.rows, next.owed), (reserve.s.held - asked, reserve.s.rows, 0));
    assert_eq!(next.basis, base.s.booked(&marked).unwrap().booked(&legs[1]).unwrap().basis, "the books say the new entry");
    for p in [[P10 * 12 / 10, P10, 0, 0], [P10 / 2, P10 * 3, 0, 0], [P10 * 5, P10 / 3, 0, 0]] {
        assert_eq!(next.equity(&p), reserve.s.equity(&p));
    }
    // (The reserve written with what its legs were entered at as it was, or paying a sompi less: refused.)
    let b = apply_mark_as(&w.lib, &reserve, &note1, Reserve { basis: reserve.s.basis, ..next }, asked, None, &w.script(mark_script_on(&(&reserve).s)), w.payer(&w.w, &fw)).unwrap().0;
    assert!(!accepted(&b, &w.keys), "the books as they were");
    let b = apply_mark_as(&w.lib, &reserve, &note1, Reserve { held: next.held + 1, ..next }, asked - 1, None, &w.script(mark_script_on(&(&reserve).s)), w.payer(&w.w, &fw)).unwrap().0;
    assert!(!accepted(&b, &w.keys), "a sompi less paid");
    // The band is taken once: the leg then leaves at the same price, and the two together ask what the leaving
    // alone asks. Its two notes end the books the same whichever is applied first.
    let (_, _, o) = after.c_state(KIND_C_LEG_CLOSE, 0, 1, &up12, after.b_counter_margin, 40 * KAS1, xk(&w.w)).unwrap();
    let gone = o.note.unwrap();
    let alone = pos.s.c_state(KIND_C_LEG_CLOSE, 0, 1, &up12, T0, 40 * KAS1, xk(&w.w)).unwrap().2.note.unwrap();
    assert_eq!((asked + gone.asked, alone.asked, gone.legs.clone()), (20 * KAS1 - band(120 * KAS1), 20 * KAS1 - band(120 * KAS1), vec![marked]));
    let first = next.left(&gone).unwrap().0;
    let other = reserve.s.left(&gone).unwrap().0.marked(&note).unwrap().0;
    assert_eq!((first, first.basis), (other, base.s.booked(&legs[1]).unwrap().basis), "whatever the order");

    // A reserve that holds less than is asked pays what it holds and owes the rest; a called one pays nothing.
    let small = OLive { s: Reserve { held: 5 * KAS1, ..reserve.s }, value: (5 * KAS1 + RESERVE_CARRIER) as u64, ..reserve.clone() };
    let (b, next, rest) = apply_mark(&w.lib, &small, &note1, &w.script(mark_script_on(&(&small).s)), w.payer(&w.w, &fw)).unwrap();
    let sg = signed("a mark's note to a reserve that holds less", &b, &w.keys);
    assert!(pays(&sg, &xk(&w.w), 5 * KAS1 + kpf_protocol::reserve::NOTE_BACK), "the 5 KAS the reserve holds, and the 5 KAS the note held for its user");
    assert_eq!((next.held, next.owed, rest), (0, asked - 5 * KAS1, Some(Rest { sid: reserve.s.sid, key: xk(&w.w), amount: asked - 5 * KAS1 })));
    let called = OLive { s: Reserve { called: 6_400, ..reserve.s }, ..reserve.clone() };
    // (Of a leg that entered long before the call: of the first class. Of one that is young at it: of the second.)
    let old1 = OLive { s: MarkNote { leg: kpf_protocol::backed::leg_entered(&note1.s.leg, 0), ..note1.s }, ..note1.clone() };
    let (b, next, rest) = apply_mark(&w.lib, &called, &old1, &w.script(mark_script_on(&(&called).s)), w.payer(&w.w, &fw)).unwrap();
    signed("a mark's note to a called reserve", &b, &w.keys);
    assert_eq!((next.held, next.owed, next.claims.owed2, rest.map(|r| r.amount)), (reserve.s.held, asked, 0, Some(asked)));
    let young1 = OLive { s: MarkNote { leg: kpf_protocol::backed::leg_entered(&note1.s.leg, 6_399), ..note1.s }, ..note1.clone() };
    assert!(apply_mark(&w.lib, &called, &young1, &w.script(mark_script_on(&(&called).s)), w.payer(&w.w, &fw)).is_err(), "of the second class: no IOU of the first");
    let (b, next, claim) = apply_mark_called(&w.lib, &called, &young1, &w.script(mark_script_on(&(&called).s)), w.payer(&w.w, &fw)).unwrap();
    signed("a mark's note of a leg that is young at the call: a claim of the second class", &b, &w.keys);
    assert_eq!((next.held, next.owed, next.claims.owed2, claim.map(|c| (c.amount1, c.amount2))), (reserve.s.held, 0, asked, Some((0, asked))));
    let first = apply_mark_as_called(&w.lib, &called, &young1, Reserve { owed: asked, ..called.s }, 0, Some(kpf_protocol::reserve::Claim { sid: reserve.s.sid, key: xk(&w.w), amount1: asked, paid1: 0, amount2: 0, paid2: 0 }), &w.script(mark_script_on(&(&called).s)), w.payer(&w.w, &fw));
    assert!(first.is_err() || !accepted(&first.unwrap().0, &w.keys), "a young leg's mark counted in the first class");
    // It is applied whatever the rows hold: to a reserve with no unit of the leg's market.
    let (b, next, _) = apply_mark(&w.lib, &base, &note1, &w.script(mark_script_on(&(&base).s)), w.payer(&w.w, &fw)).unwrap();
    signed("a mark's note to a reserve whose rows have nothing of the leg", &b, &w.keys);
    assert_eq!((next.rows, next.basis), (base.s.rows, base.s.basis - asked));
    // To another reserve it is not applied; and a note that asks other than the leg gained between its two entries
    // (a statement nobody disputed wrote it) is applied by nothing.
    let elsewhere = OLive { s: Reserve { sid: [0x77; 32], ..reserve.s }, ..reserve.clone() };
    assert!(apply_mark(&w.lib, &elsewhere, &note1, &w.script(mark_script_on(&(&elsewhere).s)), w.payer(&w.w, &fw)).is_err());
    for more in [1, -1, 50 * KAS1] {
        let lie = OLive { s: MarkNote { asked: asked + more, ..note }, ..note1.clone() };
        assert!(reserve.s.marked(&lie.s).is_err());
        let said = Reserve { held: reserve.s.held - asked - more, basis: next_basis(&reserve.s, &note), ..reserve.s };
        let b = apply_mark_as(&w.lib, &reserve, &lie, said, asked + more, None, &w.script(mark_script_on(&(&reserve).s)), w.payer(&w.w, &fw)).unwrap().0;
        assert!(!accepted(&b, &w.keys), "a note that asks {more} more than the leg gained");
    }

    // A short that gained: 5 units from 10, at 8. Its new entry is above 8.
    let dn8 = [P10, P10 * 8 / 10];
    let ne2 = pos.s.mark_entry(&legs[1], dn8[1]).unwrap();
    let asked2 = 50 * KAS1 - 5 * ne2;
    assert!(ne2 > dn8[1] && asked2 > 0 && 5 * (ne2 - dn8[1]) >= band(40 * KAS1));
    let (live2, said2, o2, sg) = c_applied(&w, "a gain withdrawn of a short", &pos, KIND_C_MARK, 0, 2, &dn8, &w.w);
    let (after2, short_note) = (o2.after.clone().unwrap(), o2.mark.unwrap());
    assert_eq!((short_note.asked, short_note.entry, after2.legs[1].entry, after2.legs[0]), (asked2, ne2, ne2, legs[0]));
    end_answered(&w, "a mark of a short", &pos, &live2, &said2, true);
    let (b, next, _) = apply_mark(&w.lib, &reserve, &mark_note(&sg, &w, &short_note, 6_700), &w.script(mark_script_on(&(&reserve).s)), w.payer(&w.w, &fw)).unwrap();
    signed("the note of a marked short, applied", &b, &w.keys);
    for p in [[P10, P10 * 8 / 10, 0, 0], [P10 * 4, P10 / 4, 0, 0]] {
        assert_eq!((next.equity(&p), next.held), (reserve.s.equity(&p), reserve.s.held - asked2));
    }

    // The ends that are not the rule's.
    let lie = |what: &str, x: &OLive<Position>, a: &[i64; 2], ne: i64, skip: i64, stater_key: [u8; 32], want: bool| {
        // (No trace is written of a mark at an entry out of the leg's range: such a statement shows the rows of the
        // nearest one that is.)
        let rows = x.s.c_trace_marked(a, skip.max(1), ne).or_else(|| x.s.c_trace_marked(a, skip.max(1), ne.max(1))).unwrap();
        let lc = kpf_protocol::backed::chain_of_one(&x.s.legs[(skip.max(1) - 1) as usize]);
        let s = CSaid { amount: ne, skip, lc, head: x.s.c_head(), rows };
        let judged = x.s.c_end(KIND_C_MARK, &s, &stater_key, x.value as i64, T0).unwrap();
        assert_eq!(judged.is_some(), want, "{what}: the model");
        // (Stated with the outputs of the rule where it has any; else with those of the first mark above.)
        let outs = judged.map(|o| o.outs).unwrap_or(o1.outs);
        let st = Statement { position: x.s.hash(), dispute_period: x.s.dispute_period, max_delay: x.s.t.late_daa, kind: KIND_C_MARK, t0: T0, arg: s.arg(), outs, bond: x.s.c_bond_for(KIND_C_MARK, 0), stater_key, held: x.value as i64 };
        // (Step 1: by a key its kind is not stated by, refused when stated, where its end was answered wrong.)
        if !kpf_protocol::thin::may_state(st.kind, &x.s.a_key, &x.s.b_key, &st.stater_key) {
            assert!(!pos_state_taken(&w, x, &st, &s.said()), "{what}: refused when stated");
            return;
        }
        let live = pos_stated(&w, x, &st, &s.said());
        end_answered(&w, what, x, &live, &s, want);
    };
    lie("the nearest entry the band allows", &pos, &up12, ne, 1, xk(&w.w), true);
    lie("an entry a step nearer the price than the band allows", &pos, &up12, ne + 1, 1, xk(&w.w), false);
    lie("an entry at the price: no band", &pos, &up12, up12[0], 1, xk(&w.w), false);
    lie("an entry beyond the price", &pos, &up12, up12[0] * 2, 1, xk(&w.w), false);
    lie("an entry further from the price: less taken", &pos, &up12, P10 * 11 / 10, 1, xk(&w.w), true);
    lie("the leg's own entry: nothing gained up to it", &pos, &up12, P10, 1, xk(&w.w), false);
    lie("an entry below the leg's own: a loss is no mark", &pos, &up12, P10 * 9 / 10, 1, xk(&w.w), false);
    lie("no entry", &pos, &up12, 0, 1, xk(&w.w), false);
    lie("by another key than the user's", &pos, &up12, ne, 1, xk(&w.f), false);
    lie("no leg named", &pos, &up12, ne, 0, xk(&w.w), false);
    lie("every leg named", &pos, &up12, ne, ALL, xk(&w.w), false);
    lie("a leg that gained nothing beyond the band", &pos, &[P10 * 101 / 100, P10], P10 * 1_005 / 1_000, 1, xk(&w.w), false);
    let waits = OLive { s: Position { b_counter_margin: T0 + 1, ..pos.s.clone() }, ..pos.clone() };
    lie("before the position's time", &waits, &up12, ne, 1, xk(&w.w), false);
    // The position stands as after a withdrawal: a note's least and the maintenance and tolerance of 170 KAS.
    let need = NOTE_MIN + (170 * KAS1 * up + 9_999) / 10_000;
    lie("the least coins that stand", &cov(&w, &reserve, &legs, need), &up12, ne, 1, xk(&w.w), true);
    lie("a sompi less than stands", &cov(&w, &reserve, &legs, need - 1), &up12, ne, 1, xk(&w.w), false);
    // (What another leg lost is counted alone: at 12 the short has lost 10 KAS.)
    let both = [P10 * 12 / 10, P10 * 12 / 10];
    let need = NOTE_MIN + (180 * KAS1 * up + 9_999) / 10_000 + 10 * KAS1;
    lie("the least coins that stand beside a leg that lost", &cov(&w, &reserve, &legs, need), &both, ne, 1, xk(&w.w), true);
    lie("a sompi less, beside a leg that lost", &cov(&w, &reserve, &legs, need - 1), &both, ne, 1, xk(&w.w), false);

    // The rows: right as a mark's; wrong as a leaving's, and wrong where the marked leg is said to keep more
    // than it does, or the other leg adds to that sum.
    let row_script = w.script("KpfBackedAnswerRow");
    for (at, prev, leg) in [(1i64, [0u8; 32], legs[0]), (3, said1.rows[0].g, legs[1])] {
        let q = w.pointed(&live1, at);
        let (b, right) = backed_answer_row(&w.lib, &q, &said1, at, &prev, if at == 1 { None } else { Some(&legs[0]) }, &leg, &row_script, xk(&w.f), w.payer(&w.w, &fw), None).unwrap();
        assert!(right);
        signed(&format!("a mark's row at the point {at} answered right"), &b, &w.keys);
        let (b, _) = backed_answer_row(&w.lib, &q, &said1, at, &prev, if at == 1 { None } else { Some(&legs[0]) }, &leg, &row_script, xk(&w.f), w.payer(&w.w, &fw), Some(false)).unwrap();
        assert!(!accepted(&b, &w.keys), "a mark's row at the point {at} answered wrong");
    }
    let mut kept_more = said1.rows.clone();
    kept_more[0].gain += KAS1;
    kept_more[1].gain += KAS1;
    let mut other_adds = said1.rows.clone();
    other_adds[1].gain += KAS1;
    let mut passed = said1.rows.clone();
    passed[0].h = [0; 32];
    for (what, rows, at, prev, leg) in [
        ("a leaving's rows", pos.s.c_trace(&up12, 1).unwrap(), 1i64, [0u8; 32], legs[0]),
        ("the marked leg said to keep more", kept_more, 1, [0u8; 32], legs[0]),
        ("the other leg adding to what the marked leg keeps", other_adds, 3, said1.rows[0].g, legs[1]),
        ("the marked leg passed by in the chain of the legs", passed, 1, [0u8; 32], legs[0]),
    ] {
        let bent = CSaid { rows, ..said1.clone() };
        let st = Statement { arg: bent.arg(), ..live1.s };
        let live = pos_stated(&w, &pos, &st, &bent.said());
        let q = w.pointed(&live, at);
        let (b, right) = backed_answer_row(&w.lib, &q, &bent, at, &prev, if at == 1 { None } else { Some(&legs[0]) }, &leg, &row_script, xk(&w.f), w.payer(&w.w, &fw), None).unwrap();
        assert!(!right, "{what}");
        signed(&format!("a mark with {what}: the row answered wrong"), &b, &w.keys);
        let (b, _) = backed_answer_row(&w.lib, &q, &bent, at, &prev, if at == 1 { None } else { Some(&legs[0]) }, &leg, &row_script, xk(&w.f), w.payer(&w.w, &fw), Some(true)).unwrap();
        assert!(!accepted(&b, &w.keys), "a mark with {what}, answered right");
    }
}

/// What a reserve's legs were entered at once a note of a mark is applied, whatever it asks.
fn next_basis(s: &Reserve, n: &MarkNote) -> i64 {
    s.marked(&MarkNote { asked: 10 * n.entry - 100 * KAS1, ..*n }).unwrap().0.basis
}

/// Review 60, F108. A note that a leg was marked, not applied, ends a withdrawal as a note that legs left does: the
/// reserve holds coins that are asked of it. One the reserve would not apply ends none.
#[test]
fn a_note_of_a_mark_that_is_not_applied_ends_a_withdrawal() {
    let w = world();
    let base = bare(&w);
    // A user is short 10 units from 10: at 9 it marked the leg to 9.5 and is owed 5 KAS, which the reserve holds.
    let leg = fleg(&w, 0, 10, SHORT, P10);
    let s = base.s.booked(&leg).unwrap();
    let reserve = OLive { s, ..base.clone() };
    let at9 = [P10 * 9 / 10, 0, 0, 0];
    let (st, d) = s.draw(s.draw_max(&at9), at9, T0, reserve.value as i64).unwrap();
    let live = w.stated(&reserve, &st, &said(&reserve.s, &d));
    let f = [fund(xk(&w.w), 37)];
    let script = w.script("KpfResVoidWithdrawByNote");
    let n = MarkNote { sid: s.sid, leg, entry: P10 * 95 / 100, key: xk(&w.w), asked: 5 * KAS1 };
    assert!(s.marked(&n).is_ok());
    let note = OLive { s: n, value: NOTE_MIN as u64, id: reserve.id, op: op(72), daa: 6_400 };
    let b = void_withdraw_by_note_mark(&w.lib, &live, &st, None, &s, &note, &script, xk(&w.w), w.payer(&w.w, &f)).unwrap();
    let sg = signed("a withdrawal ended by a note that a leg was marked", &b, &w.keys);
    assert_eq!((sg.tx.outputs[0].value, &sg.tx.outputs[0].script_public_key), (reserve.value, &hash_spk(&w.lib, &s.hash())), "the reserve again");
    assert_eq!(sg.tx.outputs[2].script_public_key, hash_spk(&w.lib, &n.hash()), "the note goes on as it is");
    // One that landed after the statement ends nothing.
    assert!(void_withdraw_by_note_mark(&w.lib, &live, &st, None, &s, &OLive { daa: 6_520, ..note.clone() }, &script, xk(&w.w), w.payer(&w.w, &f)).is_err());
    // One the reserve would not apply ends none: it asks a sompi more or less than the leg gained, or is of a leg
    // that lost between its entries, or is to another reserve.
    for lie in [MarkNote { asked: 5 * KAS1 + 1, ..n }, MarkNote { asked: 5 * KAS1 - 1, ..n }, MarkNote { entry: P10 * 105 / 100, ..n }, MarkNote { sid: [0x44; 32], ..n }] {
        let other = OLive { s: lie, ..note.clone() };
        assert!(void_withdraw_by_note_mark(&w.lib, &live, &st, None, &s, &other, &script, xk(&w.w), w.payer(&w.w, &f)).is_err());
        let b = void_withdraw_by_note_mark_as(&w.lib, &live, &st, None, &s, &other, &script, xk(&w.w), w.payer(&w.w, &f)).unwrap();
        assert!(!accepted(&b, &w.keys), "a note the reserve would not apply ends a withdrawal: {lie:?}");
    }
}

// ---------------------------------------------------------------- a token leg in a reserve-backed position (docs 16.12)

use kpf_protocol::backed::DIR_SPOT;

/// A token leg: `units` of a token priced by market `i`, held by the vault `[0x99; 32]`, at a discount of 20 %.
fn tleg(w: &World, i: usize, units: i64) -> XLeg {
    let m = &w.markets[i];
    XLeg { market: m.id(), committee: [0x99; 32], scale: m.p.scale, price_max: m.p.price_max, size: units * m.p.scale, dir: DIR_SPOT, entry: 2_000 }
}

/// What a token leg counts at a price: its worth less the discount, rounded down, and a sompi.
fn counted(units: i64, price: i64) -> i64 {
    units * price / 10_000 * 8_000 + 1
}

/// A token leg counts as coins, at its worth less its discount, for what leaves a position as coins and for its
/// user's standing; and nothing for the legs' worth. A statement of these kinds names no token leg, and "every
/// leg" is not while one is held.
#[test]
fn a_token_leg_counts_as_coins_at_a_discount_and_is_named_by_no_statement_of_these_kinds() {
    use kpf_protocol::backed::{c_row_judged_of, KIND_C_SPLIT};
    let w = world();
    let base = seeded(&w);
    // A long of 1,000 units from 10 (worth 10,000 KAS: 600 of maintenance and tolerance at these terms' rates,
    // whatever they are: `up` below) and 100 tokens priced by market 1, at 10: they count 800 KAS and a sompi.
    let long = fleg(&w, 0, 1_000, LONG, P10);
    let tok = tleg(&w, 1, 100);
    let reserve = OLive { s: base.s.booked(&long).unwrap(), ..base.clone() };
    let pos = cov(&w, &reserve, &[long, tok], 10 * KAS1);
    assert!(pos.s.c_check().is_ok());
    let up = pos.s.t.mmr_bps + pos.s.t.g_bps;
    let need = (10_000 * KAS1 * up + 9_999) / 10_000;
    let m = 10 * KAS1 - NOTE_MIN;
    let a = [P10, P10];
    let rows = pos.s.c_trace(&a, 0).unwrap();
    assert_eq!((rows[1].tk, rows[1].w, rows[1].gain, rows[1].ls), (counted(100, P10), 10_000 * KAS1, 0, 0), "the tokens count in the sixth sum and in no other");
    assert!(counted(100, P10) + m > need, "the tokens carry the long");

    // A take: what the tokens count carries the legs, and the user takes its coins out; no more than the coins.
    let (live, said, o, sg) = c_applied(&w, "a withdrawal from a position that holds tokens", &pos, KIND_C_WITHDRAW, m, 0, &a, &w.w);
    assert_eq!((o.after.clone().unwrap().a_margin, sg.tx.outputs[0].value), (NOTE_MIN, NOTE_MIN as u64));
    end_answered(&w, "a withdrawal the tokens carry", &pos, &live, &said, true);
    assert!(pos.s.c_state(KIND_C_WITHDRAW, m + 1, 0, &a, T0, pos.value as i64, xk(&w.w)).is_err(), "a sompi more than the coins");
    // (Without the token leg the same position takes nothing.)
    let bare_pos = cov(&w, &reserve, &[long], 10 * KAS1);
    assert!(bare_pos.s.c_state(KIND_C_WITHDRAW, 1, 0, &a[..1], T0, bare_pos.value as i64, xk(&w.w)).is_err());
    // Where the tokens are worth less the test binds: at a price where they count what is asked less half the
    // coins, the user takes half its coins (and what the price's rounding leaves), no more.
    let p_low = (need - m / 2) / 80 / 100 * 100;
    let low = [P10, p_low];
    let most = m + counted(100, p_low) - need;
    assert!(most > 0 && most < m);
    let lie = |what: &str, amount: i64, want: bool| {
        let s = CSaid { amount, skip: 0, lc: [0; 32], head: pos.s.c_head(), rows: pos.s.c_trace(&low, 0).unwrap() };
        let judged = pos.s.c_end(KIND_C_WITHDRAW, &s, &xk(&w.w), pos.value as i64, T0).unwrap();
        assert_eq!(judged.is_some(), want, "{what}: the model");
        let outs = judged.map(|o| o.outs).unwrap_or(o.outs);
        let st = Statement { position: pos.s.hash(), dispute_period: pos.s.dispute_period, max_delay: pos.s.t.late_daa, kind: KIND_C_WITHDRAW, t0: T0, arg: s.arg(), outs, bond: pos.s.c_bond(), stater_key: xk(&w.w), held: pos.value as i64 };
        // (Step 1: by a key its kind is not stated by, refused when stated, where its end was answered wrong.)
        if !kpf_protocol::thin::may_state(st.kind, &pos.s.a_key, &pos.s.b_key, &st.stater_key) {
            assert!(!pos_state_taken(&w, &pos, &st, &s.said()), "{what}: refused when stated");
            return;
        }
        let live = pos_stated(&w, &pos, &st, &s.said());
        end_answered(&w, what, &pos, &live, &s, want);
    };
    lie("the most the tokens leave", most, true);
    lie("a sompi more than the tokens leave", most + 1, false);

    // The rows: the token leg's row is right as it counts, and wrong where it counts nothing, or its worth whole,
    // or adds to the legs' worth.
    let fw = [fund(xk(&w.w), 44)];
    let row_script = w.script("KpfBackedAnswerRow");
    for (at, prev, leg) in [(1i64, [0u8; 32], long), (3, said.rows[0].g, tok)] {
        let q = w.pointed(&live, at);
        let (b, right) = backed_answer_row(&w.lib, &q, &said, at, &prev, if at == 1 { None } else { Some(&long) }, &leg, &row_script, xk(&w.f), w.payer(&w.w, &fw), None).unwrap();
        assert!(right);
        signed(&format!("a row of a position that holds tokens, at the point {at}, answered right"), &b, &w.keys);
        let (b, _) = backed_answer_row(&w.lib, &q, &said, at, &prev, if at == 1 { None } else { Some(&long) }, &leg, &row_script, xk(&w.f), w.payer(&w.w, &fw), Some(false)).unwrap();
        assert!(!accepted(&b, &w.keys), "the row at the point {at} answered wrong");
    }
    let good = &said.rows;
    let mut nothing = good.clone();
    nothing[1].tk = 0;
    let mut whole = good.clone();
    whole[1].tk = 1_000 * KAS1 + 1;
    let mut worth_too = good.clone();
    worth_too[1].w += 1_000 * KAS1;
    let mut futures_adds = good.clone();
    futures_adds[0].tk = KAS1;
    futures_adds[1].tk += KAS1;
    for (what, rows, at, prev, leg) in [
        ("the tokens counting nothing", nothing, 3i64, good[0].g, tok),
        ("the tokens counted at their worth whole", whole, 3, good[0].g, tok),
        ("the tokens among the legs' worth", worth_too, 3, good[0].g, tok),
        ("a futures leg adding to what the tokens count", futures_adds, 1, [0u8; 32], long),
    ] {
        let bent = CSaid { rows, ..said.clone() };
        let st = Statement { arg: bent.arg(), ..live.s };
        let lv = pos_stated(&w, &pos, &st, &bent.said());
        let q = w.pointed(&lv, at);
        let (b, right) = backed_answer_row(&w.lib, &q, &bent, at, &prev, if at == 1 { None } else { Some(&long) }, &leg, &row_script, xk(&w.f), w.payer(&w.w, &fw), None).unwrap();
        assert!(!right, "{what}");
        signed(&format!("{what}: the row answered wrong"), &b, &w.keys);
        let (b, _) = backed_answer_row(&w.lib, &q, &bent, at, &prev, if at == 1 { None } else { Some(&long) }, &leg, &row_script, xk(&w.f), w.payer(&w.w, &fw), Some(true)).unwrap();
        assert!(!accepted(&b, &w.keys), "{what}, answered right");
    }
    // A token leg is named by no leaving, step, split or mark: its row is wrong there, whatever it sums.
    for kind in [KIND_C_LEG_CLOSE, KIND_C_LIQUIDATE, KIND_C_SPLIT, KIND_C_MARK] {
        let named = CSaid { amount: 0, skip: 2, lc: kpf_protocol::backed::chain_of_one(&tok), head: pos.s.c_head(), rows: good.clone() };
        assert_eq!(c_row_judged_of(kind, &good[0].g, Some(&long), &tok, &good[0], &good[1], 2, &named), Some(false));
    }
    let named = CSaid { amount: 0, skip: 2, lc: kpf_protocol::backed::chain_of_one(&tok), head: pos.s.c_head(), rows: good.clone() };
    let st = Statement { kind: KIND_C_LEG_CLOSE, arg: named.arg(), bond: pos.s.c_bond_for(KIND_C_LEG_CLOSE, 0), ..live.s };
    let lv = pos_stated(&w, &pos, &st, &named.said());
    let q = w.pointed(&lv, 3);
    let (b, right) = backed_answer_row(&w.lib, &q, &named, 3, &good[0].g, Some(&long), &tok, &row_script, xk(&w.f), w.payer(&w.w, &fw), None).unwrap();
    assert!(!right);
    signed("a leaving that names a token leg: its row answered wrong", &b, &w.keys);
    // (And a discount beyond the whole is no token leg's.)
    let odd = XLeg { entry: 10_001, ..tok };
    assert!(cov(&w, &reserve, &[long, odd], 10 * KAS1).s.c_check().is_err());

    // The standing: at 9.8 the long has lost 200 KAS. With 10 KAS alone the user is a step's; with the tokens,
    // which count 800, it is not. At 9.5 (500 lost) it is, with the tokens too.
    let mild = [P10 * 98 / 100, P10];
    assert!(bare_pos.s.c_state(KIND_C_LIQUIDATE, 0, 1, &mild[..1], T0, bare_pos.value as i64, xk(&w.c)).is_ok(), "a step's without the tokens");
    assert!(pos.s.c_state(KIND_C_LIQUIDATE, 0, 1, &mild, T0, pos.value as i64, xk(&w.c)).is_err(), "not a step's with them");
    let down = [P10 * 95 / 100, P10];
    assert!(pos.s.c_state(KIND_C_LIQUIDATE, 0, 1, &down, T0, pos.value as i64, xk(&w.c)).is_ok(), "a step's at 9.5, with the tokens too");
    // (Its coins do not pay the leg, and it holds tokens: the position is not taken whole. The leg leaves, the coins
    // pay what they can, and the position owes the rest: docs 16.18. A step of every leg is not stated of it.)
    let few = cov(&w, &reserve, &[long, tleg(&w, 1, 10)], 10 * KAS1);
    assert!(few.s.c_trace(&down, 1).unwrap()[1].tk == counted(10, P10));
    assert!(few.s.c_state(KIND_C_LIQUIDATE, 0, ALL, &down, T0, few.value as i64, xk(&w.c)).is_err(), "every leg, while tokens are held");
    let (live, said, o, sg) = c_applied(&w, "a step of a leg the coins do not pay, on a position that holds tokens", &few, KIND_C_LIQUIDATE, 0, 1, &down, &w.c);
    let owing = o.after.clone().unwrap();
    let paid = 10 * KAS1 - NOTE_MIN;
    assert_eq!((owing.legs.clone(), owing.a_margin, owing.b_margin, o.fee, said.amount), (vec![tleg(&w, 1, 10)], NOTE_MIN, 500 * KAS1 - paid, 0, 0));
    assert_eq!(owing.b_counter_margin, T0 + few.s.t.late_daa + few.s.dispute_period, "it writes the position's time: a sale is stated at or after it");
    assert_eq!((o.note.clone().unwrap().asked, sg.tx.outputs[0].value, &sg.tx.outputs[0].script_public_key), (-paid, NOTE_MIN as u64, &hash_spk(&w.lib, &owing.hash())));
    end_answered(&w, "a step that makes a position owe", &few, &live, &said, true);
    // (The same step said with a fee the coins do not pay, or of a position that then owes nothing: wrong.)
    assert_eq!(few.s.c_end(KIND_C_LIQUIDATE, &CSaid { amount: KAS1, ..said.clone() }, &xk(&w.c), few.value as i64, T0), Some(None));
    // A position that owes is liquidated again, and does nothing else of these kinds.
    let two_long = cov(&w, &reserve, &[long, fleg(&w, 0, 100, LONG, P10), tleg(&w, 1, 10)], 10 * KAS1);
    let a3d = [P10 * 95 / 100, P10 * 95 / 100, P10];
    let (_, _, o1) = two_long.s.c_state(KIND_C_LIQUIDATE, 0, 1, &a3d, T0, two_long.value as i64, xk(&w.c)).unwrap();
    let mid = o1.after.unwrap();
    assert!(mid.b_margin > 0 && mid.legs.len() == 2 && mid.c_check().is_ok());
    let (_, _, o2) = mid.c_state(KIND_C_LIQUIDATE, 0, 1, &a3d[1..], T0, NOTE_MIN, xk(&w.c)).unwrap();
    assert_eq!(o2.after.unwrap().b_margin, mid.b_margin + 50 * KAS1, "what the second leg lost is owed too");
    assert!(mid.c_state(KIND_C_WITHDRAW, 1, 0, &a3d[1..], T0 + 1_000, NOTE_MIN, xk(&w.w)).is_err() && mid.passed(xk(&w.f), 7_000).is_err() && mid.owes_nothing().is_err());

    // A split and a mark take what the tokens count as a withdrawal does.
    let short = fleg(&w, 1, 5, SHORT, P10);
    let two = cov(&w, &reserve, &[long, short, tok], 10 * KAS1);
    let a3 = [P10, P10, P10];
    let need_short = NOTE_MIN + (50 * KAS1 * up + 9_999) / 10_000;
    let (live, said, o, _) = c_applied(&w, "a split of a position that holds tokens", &two, KIND_C_SPLIT, need_short, 2, &a3, &w.w);
    assert_eq!((o.after.clone().unwrap().legs, o.split.clone().unwrap().legs), (vec![long, tok], vec![short]), "the tokens stay with the position that stays");
    end_answered(&w, "a split the tokens carry", &two, &live, &said, true);
    assert!(cov(&w, &reserve, &[long, short], 10 * KAS1).s.c_state(KIND_C_SPLIT, need_short, 2, &a3[..2], T0, 10 * KAS1, xk(&w.w)).is_err(), "not without them");
    let up12 = [P10 * 12 / 10, P10];
    let (live, said, o, _) = c_applied(&w, "a mark in a position that holds tokens", &pos, KIND_C_MARK, 0, 1, &up12, &w.w);
    assert!(o.mark.unwrap().asked > 0 && o.after.clone().unwrap().legs[1] == tok);
    end_answered(&w, "a mark the tokens carry", &pos, &live, &said, true);
    assert!(bare_pos.s.c_state(KIND_C_MARK, 0, 1, &up12[..1], T0, bare_pos.value as i64, xk(&w.w)).is_err(), "not without them");
}

// ---------------------------------------------------------------- tokens leave, or are sold in a step (docs 16.12)

use kpf_protocol::backed::{VaultNote, KIND_C_TOK_OUT, KIND_C_TOK_SOLD};

/// A token leg leaves its position by the user's statement where the position stands without it, and is sold in a
/// step where a step is due and no step on a futures leg is: either writes the position without the leg and a
/// ticket, to the user or to the stater, who pays the position the leg's worth less the liquidation fee's rate.
#[test]
fn tokens_leave_by_their_users_statement_or_are_sold_in_a_liquidation_and_either_writes_a_vault_note() {
    use kpf_protocol::posobj::{outcome, PosObj, Host};
    use kpf_protocol::backed::{c_row_judged_of, chain_of_one};
    let w = world();
    let base = seeded(&w);
    let long = fleg(&w, 0, 1_000, LONG, P10);
    let tok = tleg(&w, 1, 100);
    let reserve = OLive { s: base.s.booked(&long).unwrap(), ..base.clone() };
    let t = w.terms();
    let up = t.mmr_bps + t.g_bps;
    let need = (10_000 * KAS1 * up + 9_999) / 10_000;
    let a = [P10, P10];
    let fw = [fund(xk(&w.w), 44)];

    // While the tokens carry the long they do not leave. With coins that carry it alone, they do: the position goes
    // on without the leg, at the time a statement of its user's writes, and a ticket is the user's.
    let poor = cov(&w, &reserve, &[long, tok], 10 * KAS1);
    assert!(poor.s.c_state(KIND_C_TOK_OUT, 0, 2, &a, T0, poor.value as i64, xk(&w.w)).is_err());
    let rich = cov(&w, &reserve, &[long, tok], NOTE_MIN + need);
    let (live, said, o, sg) = c_applied(&w, "tokens leave", &rich, KIND_C_TOK_OUT, 0, 2, &a, &w.w);
    let (after, vault_note) = (o.after.clone().unwrap(), o.vault_note.unwrap());
    assert_eq!(vault_note, VaultNote { chain: chain_of_one(&tok), key: xk(&w.w) });
    assert_eq!((after.legs.clone(), after.a_margin, after.a_counter_margin), (vec![long], NOTE_MIN + need, 1));
    assert_eq!(after.b_counter_margin, live.s.t0 + 2 * (t.late_daa + 2 * rich.s.dispute_period));
    assert_eq!((said.rows[1].gl, said.rows[1].tk, said.rows[1].h, said.rows[1].w), (1_000 * KAS1, 0, said.rows[0].h, 10_000 * KAS1), "the leg's worth whole, counted for nothing, out of the chain");
    assert_eq!((sg.tx.outputs[0].value, &sg.tx.outputs[0].script_public_key), (rich.value, &hash_spk(&w.lib, &after.hash())));
    assert_eq!(out_of(&sg, &hash_spk(&w.lib, &vault_note.hash())).1, NOTE_MIN as u64);
    end_answered(&w, "tokens that leave", &rich, &live, &said, true);
    assert_eq!(PosObj::decode(&PosObj::VaultNote(vault_note).encode()).unwrap(), PosObj::VaultNote(vault_note));
    assert_eq!(outcome(&Host::Position(rich.s.clone()), &live.s, &said.said()), vec![PosObj::Position(after.clone()), PosObj::VaultNote(vault_note)]);

    // The price of the token leg's row is the reserve's committee's: the citation is of the leg's market, and the
    // script opens the reserve's id for the committee. The futures leg's is answered as ever.
    let (cite1, price) = (w.script("KpfPriceCite"), w.script("KpfStmtAnswerPrice"));
    for (point, i, c, want) in [(4i64, 1usize, P10 * 1_004 / 1_000, true), (4, 1, P10 * 102 / 100, false), (2, 0, P10 * 1_004 / 1_000, true)] {
        let q = w.pointed(&live, point);
        let cited = w.cited(i, c);
        let (b, right) = backed_answer_price_seeded(&w.lib, &q, &rich.s, &said, &price, (&cite1, &cited), SEED, xk(&w.f), w.payer(&w.w, &fw), None).unwrap();
        assert_eq!(right, want);
        signed(&format!("the price of the row {} of a position that holds tokens, answered {}", i + 1, if want { "right" } else { "wrong" }), &b, &w.keys);
        let (b, _) = backed_answer_price_seeded(&w.lib, &q, &rich.s, &said, &price, (&cite1, &cited), SEED, xk(&w.f), w.payer(&w.w, &fw), Some(!want)).unwrap();
        assert!(!accepted(&b, &w.keys), "the other verdict on the price of the row {}", i + 1);
    }
    // (With another seed the reserve's id is not opened: no citation answers the token's price.)
    assert!(backed_answer_price_seeded(&w.lib, &w.pointed(&live, 4), &rich.s, &said, &price, (&cite1, &w.cited(1, P10)), [0x11; 32], xk(&w.f), w.payer(&w.w, &fw), None).is_err());

    // The ends that are not the rule's; and the rows.
    let lie = |what: &str, x: &OLive<Position>, kind: i64, prices: &[i64; 2], amount: i64, skip: i64, stater_key: [u8; 32], want: bool| {
        // (The token leg is the second of every position here: the trace names it, whatever the statement says.)
        let named = 2i64;
        let s = CSaid { amount, skip, lc: chain_of_one(&x.s.legs[named as usize - 1]), head: x.s.c_head(), rows: x.s.c_trace_tok(kind, prices, named).unwrap() };
        let judged = x.s.c_end(kind, &s, &stater_key, x.value as i64, T0).unwrap();
        assert_eq!(judged.is_some(), want, "{what}: the model");
        let outs = judged.map(|o| o.outs).unwrap_or(o.outs);
        let st = Statement { position: x.s.hash(), dispute_period: x.s.dispute_period, max_delay: x.s.t.late_daa, kind, t0: T0, arg: s.arg(), outs, bond: x.s.c_bond_for(kind, 0), stater_key, held: x.value as i64 };
        // (Step 1: by a key its kind is not stated by, refused when stated, where its end was answered wrong.)
        if !kpf_protocol::thin::may_state(st.kind, &x.s.a_key, &x.s.b_key, &st.stater_key) {
            assert!(!pos_state_taken(&w, x, &st, &s.said()), "{what}: refused when stated");
            return;
        }
        let live = pos_stated(&w, x, &st, &s.said());
        end_answered(&w, what, x, &live, &s, want);
    };
    lie("a sompi less than stands without the tokens", &cov(&w, &reserve, &[long, tok], NOTE_MIN + need - 1), KIND_C_TOK_OUT, &a, 0, 2, xk(&w.w), false);
    lie("tokens taken out by another key", &rich, KIND_C_TOK_OUT, &a, 0, 2, xk(&w.f), false);
    lie("something where a withdrawal has its amount", &rich, KIND_C_TOK_OUT, &a, 1, 2, xk(&w.w), false);
    lie("no leg named", &rich, KIND_C_TOK_OUT, &a, 0, 0, xk(&w.w), false);
    lie("every leg named", &rich, KIND_C_TOK_OUT, &a, 0, ALL, xk(&w.w), false);
    let waits = OLive { s: Position { b_counter_margin: T0 + 1, ..rich.s.clone() }, ..rich.clone() };
    lie("before the position's time", &waits, KIND_C_TOK_OUT, &a, 0, 2, xk(&w.w), false);
    // A futures leg named by these kinds: the model writes no such trace; its row is wrong, and so is the end,
    // which is shown the leg named and asks a token leg (review 62, F109).
    assert!(rich.s.c_trace_tok(KIND_C_TOK_OUT, &a, 1).is_none() && rich.s.c_state(KIND_C_TOK_OUT, 0, 1, &a, T0, rich.value as i64, xk(&w.w)).is_err());
    for kind in [KIND_C_TOK_OUT, KIND_C_TOK_SOLD] {
        let s = CSaid { amount: 0, skip: 1, lc: chain_of_one(&long), head: rich.s.c_head(), rows: rich.s.c_trace(&a, 0).unwrap() };
        assert_eq!(c_row_judged_of(kind, &[0; 32], None, &long, &kpf_protocol::backed_row::CRow::ZERO, &s.rows[0], 1, &s), Some(false));
        let every = CSaid { skip: ALL, ..s.clone() };
        assert_eq!(c_row_judged_of(kind, &s.rows[0].g, Some(&long), &tok, &s.rows[0], &s.rows[1], 2, &every), Some(false));
    }
    let s = CSaid { amount: 0, skip: 1, lc: chain_of_one(&long), head: rich.s.c_head(), rows: rich.s.c_trace(&a, 0).unwrap() };
    assert_eq!(rich.s.c_end(KIND_C_TOK_OUT, &s, &xk(&w.w), rich.value as i64, T0), Some(None), "the leg named is no token leg");
    let lv = pos_stated(&w, &rich, &Statement { arg: s.arg(), ..live.s }, &s.said());
    end_answered(&w, "tokens leave, a futures leg named", &rich, &lv, &s, false);
    let (b, right) = backed_answer_row(&w.lib, &w.pointed(&lv, 1), &s, 1, &[0u8; 32], None, &long, &w.script("KpfBackedAnswerRow"), xk(&w.f), w.payer(&w.w, &fw), None).unwrap();
    assert!(!right);
    signed("tokens leave, a futures leg named: its row answered wrong", &b, &w.keys);
    let q = w.pointed(&live, 3);
    let (b, right) = backed_answer_row(&w.lib, &q, &said, 3, &said.rows[0].g, Some(&long), &tok, &w.script("KpfBackedAnswerRow"), xk(&w.f), w.payer(&w.w, &fw), None).unwrap();
    assert!(right);
    signed("tokens leave: the token leg's row answered right", &b, &w.keys);

    // A position that owes nothing is sold from by nobody; and one that owes takes no tokens out.
    assert!(rich.s.c_state(KIND_C_TOK_SOLD, 0, 2, &a, T0, rich.value as i64, xk(&w.c)).is_err());
}

/// A position that owes its reserve (docs 16.18): anyone sells a token leg of it, the reserve paid first; anyone pays
/// what it owes; and it does nothing else until it owes nothing.
#[test]
fn a_position_that_owes_is_sold_from_or_paid_for_and_does_nothing_else() {
    use kpf_protocol::backed::chain_of_one;
    use kpf_protocol::reserve::Owed;
    let w = world();
    let base = seeded(&w);
    let reserve = base.clone();
    let tok = tleg(&w, 1, 10);
    let t = w.terms();
    // A position of 10 tokens (worth 100 KAS at 10) and a note's least of coins, that owes 30 KAS.
    let whole = cov(&w, &reserve, &[tok], NOTE_MIN);
    let owes = 30 * KAS1;
    let ower = OLive { s: Position { b_margin: owes, ..whole.s.clone() }, ..whole.clone() };
    assert!(ower.s.c_check().is_ok() && ower.s.owes_nothing().is_err());
    let a = [P10];
    let pay = ower.s.tok_price(&tok, P10).unwrap();
    assert_eq!(pay, 100 * KAS1 - 100 * KAS1 / 10_000 * t.liq_fee_bps);
    // It takes nothing out, is handed to nobody and is entered by no leg.
    assert!(ower.s.c_state(KIND_C_TOK_OUT, 0, 1, &a, T0, ower.value as i64, xk(&w.w)).is_err());
    assert!(ower.s.passed(xk(&w.f), 7_000).is_err());
    let ff = [fund(xk(&w.f), 36)];
    assert!(position_hand_over(&w.lib, &ower, &w.script("KpfBackedHandOver"), xk(&w.f), 0, w.payer(&w.f, &ff)).is_err());

    // The sale: the stater pays the leg's worth less the fee's rate; 30 KAS of it to the reserve, by a note that
    // holds them; the rest is the position's coins. The position owes nothing after, and holds no leg.
    let (live, said, o, sg) = c_applied(&w, "a sale of a token leg of a position that owes", &ower, KIND_C_TOK_SOLD, 0, 1, &a, &w.c);
    let (after, vault_note, owed) = (o.after.clone().unwrap(), o.vault_note.unwrap(), o.owed.unwrap());
    assert_eq!((said.amount, vault_note, owed), (pay, VaultNote { chain: chain_of_one(&tok), key: xk(&w.c) }, Owed { sid: reserve.s.sid, amount: owes }));
    assert_eq!((after.legs.len(), after.a_margin, after.b_margin, after.a_counter_margin), (0, NOTE_MIN + pay - owes, 0, 0));
    assert_eq!((live.s.bond, live.value), (pay / 100, ower.value + (pay / 100) as u64), "a sale's bond is a hundredth of what it pays; the statement holds nothing of the payment");
    assert_eq!((sg.tx.outputs[0].value, &sg.tx.outputs[0].script_public_key), ((NOTE_MIN + pay - owes) as u64, &hash_spk(&w.lib, &after.hash())));
    assert_eq!((out_of(&sg, &hash_spk(&w.lib, &vault_note.hash())).1, out_of(&sg, &hash_spk(&w.lib, &owed.hash())).1), (NOTE_MIN as u64, (NOTE_MIN + owes) as u64));
    end_answered(&w, "a sale", &ower, &live, &said, true);
    let sale_lie = |what: &str, x: &OLive<Position>, amount: i64, stater_key: [u8; 32], want: bool| {
        let s = CSaid { amount, skip: 1, lc: chain_of_one(&tok), head: x.s.c_head(), rows: x.s.c_trace_tok(KIND_C_TOK_SOLD, &a, 1).unwrap() };
        let judged = x.s.c_end(KIND_C_TOK_SOLD, &s, &stater_key, x.value as i64, T0).unwrap();
        assert_eq!(judged.is_some(), want, "{what}: the model");
        let outs = judged.map(|o| o.outs).unwrap_or(o.outs);
        let st = Statement { position: x.s.hash(), dispute_period: x.s.dispute_period, max_delay: x.s.t.late_daa, kind: KIND_C_TOK_SOLD, t0: T0, arg: s.arg(), outs, bond: x.s.c_bond_for(KIND_C_TOK_SOLD, amount), stater_key, held: x.value as i64 };
        // (Step 1: by a key its kind is not stated by, refused when stated, where its end was answered wrong.)
        if !kpf_protocol::thin::may_state(st.kind, &x.s.a_key, &x.s.b_key, &st.stater_key) {
            assert!(!pos_state_taken(&w, x, &st, &s.said()), "{what}: refused when stated");
            return;
        }
        let live = pos_stated(&w, x, &st, &s.said());
        end_answered(&w, what, x, &live, &s, want);
    };
    sale_lie("a sompi less paid for the tokens", &ower, pay - 1, xk(&w.f), false);
    sale_lie("more paid for the tokens: the rest to the coins", &ower, pay + KAS1, xk(&w.f), true);
    sale_lie("a sale of a position that owes nothing", &whole, pay, xk(&w.f), false);
    sale_lie("a sale before the position's time", &OLive { s: Position { b_counter_margin: T0 + 1, ..ower.s.clone() }, ..ower.clone() }, pay, xk(&w.f), false);
    // (Where more is owed than is paid, all of it is the reserve's, and the position still owes.)
    let deep = OLive { s: Position { b_margin: 500 * KAS1, ..whole.s.clone() }, ..whole.clone() };
    let (_, _, od) = deep.s.c_state(KIND_C_TOK_SOLD, 0, 1, &a, T0, deep.value as i64, xk(&w.c)).unwrap();
    assert_eq!((od.after.clone().unwrap().b_margin, od.after.unwrap().a_margin, od.owed.unwrap().amount), (500 * KAS1 - pay, NOTE_MIN, pay));

    // The note of what was paid is applied to the reserve: it holds that much more. One whose output holds less
    // gives what it holds.
    let fw = [fund(xk(&w.w), 44)];
    let owed_script = w.script("KpfBackedPayOwed");
    let (k, _) = out_of(&sg, &hash_spk(&w.lib, &owed.hash()));
    let note = nth(&sg, k, owed, 6_700);
    let (b, next) = owed_apply(&w.lib, &reserve, &note, &owed_script, w.payer(&w.w, &fw)).unwrap();
    signed("the note of what a position paid, applied", &b, &w.keys);
    assert_eq!((next.held, next.rows, next.basis, next.owed), (reserve.s.held + owes, reserve.s.rows, reserve.s.basis, reserve.s.owed));
    let b = owed_apply_as(&w.lib, &reserve, &note, Reserve { held: next.held + 1, ..next }, &owed_script, w.payer(&w.w, &fw)).unwrap();
    assert!(!accepted(&b, &w.keys), "a sompi more than the note holds");
    let thin = OLive { value: (NOTE_MIN + 5 * KAS1) as u64, ..note.clone() };
    let (b, next) = owed_apply(&w.lib, &reserve, &thin, &owed_script, w.payer(&w.w, &fw)).unwrap();
    signed("a note of a payment that holds less than it says", &b, &w.keys);
    assert_eq!(next.held, reserve.s.held + 5 * KAS1);
    assert!(owed_apply(&w.lib, &OLive { s: Reserve { sid: [0x77; 32], ..reserve.s }, ..reserve.clone() }, &note, &owed_script, w.payer(&w.w, &fw)).is_err());
    let called = OLive { s: Reserve { called: 6_400, ..reserve.s }, ..reserve.clone() };
    let (b, next) = owed_apply(&w.lib, &called, &note, &owed_script, w.payer(&w.w, &fw)).unwrap();
    signed("a note of a payment applied to a called reserve", &b, &w.keys);
    assert_eq!(next.held, reserve.s.held + owes);

    // Anyone pays what a position owes: all of it, or a KAS or more.
    let (b, paid_up, n) = owed_pay(&w.lib, &ower, &owed_script, owes, w.payer(&w.f, &ff)).unwrap();
    let sg = signed("what a position owes, paid", &b, &w.keys);
    assert_eq!((paid_up.b_margin, n, sg.tx.outputs[0].value, &sg.tx.outputs[0].script_public_key), (0, Owed { sid: reserve.s.sid, amount: owes }, ower.value, &hash_spk(&w.lib, &paid_up.hash())));
    assert_eq!(out_of(&sg, &hash_spk(&w.lib, &n.hash())).1, (NOTE_MIN + owes) as u64);
    assert!(paid_up.owes_nothing().is_ok() && paid_up.c_state(KIND_C_TOK_OUT, 0, 1, &a, T0, ower.value as i64, xk(&w.w)).is_ok(), "then its tokens leave by its user's statement");
    let (b, part, _) = owed_pay(&w.lib, &ower, &owed_script, KAS1, w.payer(&w.f, &ff)).unwrap();
    signed("a KAS of what a position owes, paid", &b, &w.keys);
    assert_eq!(part.b_margin, owes - KAS1);
    for amount in [KAS1 - 1, owes + 1, 0] {
        assert!(owed_pay(&w.lib, &ower, &owed_script, amount, w.payer(&w.f, &ff)).is_err());
        let said = Position { b_margin: owes - amount, ..ower.s.clone() };
        let b = owed_pay_as(&w.lib, &ower, &owed_script, amount, &said, &Owed { sid: reserve.s.sid, amount }, w.payer(&w.f, &ff)).unwrap();
        assert!(!accepted(&b, &w.keys), "{amount} paid of {owes} owed");
    }
    assert!(owed_pay(&w.lib, &whole, &owed_script, KAS1, w.payer(&w.f, &ff)).is_err(), "a position that owes nothing is paid for by nobody");

    // A sale nobody applies: as old as a max delay and a dispute period it is ended by anyone, for half its bond.
    let fc = [fund(xk(&w.c), 46)];
    let life = live.s.sale_life() as u64;
    assert_eq!(life as i64, t.late_daa + ower.s.dispute_period);
    let b = token_out_lapse(&w.lib, &live, &w.script("KpfBackedAnswerTokenOut"), xk(&w.c), life, w.payer(&w.c, &fc)).unwrap();
    let lp = signed("a sale nobody applied, ended", &b, &w.keys);
    assert_eq!((lp.tx.outputs[0].value, &lp.tx.outputs[0].script_public_key, b.tx.inputs[0].sequence), (ower.value, &hash_spk(&w.lib, &ower.s.hash()), life));
    assert!(pays(&lp, &xk(&w.c), live.s.bond / 2));
    let b = token_out_lapse(&w.lib, &live, &w.script("KpfBackedAnswerTokenOut"), xk(&w.c), life - 1, w.payer(&w.c, &fc)).unwrap();
    assert!(!accepted(&b, &w.keys), "a sale ended a block before its life is over");
}

/// Under a call a position that holds token legs is liquidated as any, whatever its tokens are worth: its futures
/// legs leave by a note that names them alone, its coins pay what they can, and it goes on with its token legs,
/// owing the rest (docs 16.18). The step is never refused for the tokens: a call reaches its end.
#[test]
fn the_call_close_takes_the_futures_legs_and_leaves_the_position_with_its_tokens_owing_the_rest() {
    let w = world();
    // (The positions' legs entered long before the call: 17.9.)
    let cov = |w: &World, reserve: &OLive<Reserve>, legs: &[XLeg], coins: i64| cov(w, reserve, &entered(legs, 0), coins);
    let base = seeded(&w);
    let ff = [fund(xk(&w.f), 36)];
    let fee = base.s.t.keeper_fee_min;
    let (long, tok) = (fleg(&w, 0, 10, LONG, P10), tleg(&w, 1, 10));
    let ledger = base.s.booked(&long).unwrap();
    let reserve = OLive { s: Reserve { held: 20 * KAS1, ..ledger }, value: (20 * KAS1 + RESERVE_CARRIER) as u64, ..base.clone() };
    // The call's price is 8: the long of 10 units from 10 has lost 20 KAS.
    let (called, call) = called_objs(&reserve, [P10 * 8 / 10, 0, 0, 0], 6_600);
    let step_s = w.script("KpfResCallClose");

    // A position of the long, 10 tokens and 5 KAS: a KAS stays in it and a note's least is the note's, so the coins
    // pay 3.8, and the position goes on with its tokens and that KAS, owing 16.2. It says the time of its landing, a
    // max delay and a dispute period.
    let poor = cov(&w, &reserve, &[long, tok], 5 * KAS1);
    let (b, st) = call_close(&w.lib, &poor, &poor.s, None, &call, &step_s, w.payer(&w.f, &ff)).unwrap();
    let sg = signed("the call's step on a position that holds tokens and whose coins do not pay", &b, &w.keys);
    let next = st.after.clone().unwrap();
    let paid = 5 * KAS1 - NOTE_MIN - KAS1;
    assert_eq!((st.gain, st.pay, st.user, st.fee, st.note.legs.clone(), st.note.asked), (-20 * KAS1, paid, 0, 0, vec![kpf_protocol::backed::leg_entered(&long, 0)], -paid));
    assert_eq!((next.legs.clone(), next.a_margin, next.b_margin, next.a_counter_margin), (vec![tok], KAS1, 20 * KAS1 - paid, 1));
    assert_eq!(next.b_counter_margin, poor.daa as i64 + poor.s.t.late_daa + poor.s.dispute_period);
    assert_eq!(out_of(&sg, &hash_spk(&w.lib, &next.hash())).1, KAS1 as u64, "the position that goes on holds the KAS it kept");
    assert_eq!(out_of(&sg, &hash_spk(&w.lib, &st.note_hash())).1, (NOTE_MIN + paid) as u64);
    assert!(next.c_check().is_ok() && next.owes_nothing().is_err());
    // (Its note is of the futures leg alone, and the called reserve applies it.)
    let fw = [fund(xk(&w.w), 37)];
    let (k, v) = out_of(&sg, &hash_spk(&w.lib, &st.note_hash()));
    let note = OLive { s: st.note.clone(), value: v, id: reserve.id, op: kaspa_consensus_core::tx::TransactionOutpoint { transaction_id: sg.tx.id(), index: k as u32 }, daa: 6_700 };
    let (b, after_note, rest) = step_apply(&w, &called, &note, st.young, w.payer(&w.w, &fw));
    signed("the note of the call's step on such a position, applied", &b, &w.keys);
    assert_eq!((after_note.held, after_note.rows[0].gross, rest), (called.s.held + paid, 0, None));
    // What is written otherwise is refused: the position owing a sompi less, with a sompi of coins, not going on
    // at all, or the note naming the token leg too.
    // (One of a note's least alone: nothing is paid, whoever steps puts the KAS in, and the position owes all.)
    let least = cov(&w, &reserve, &[long, tok], NOTE_MIN);
    let (b, sl) = call_close(&w.lib, &least, &least.s, None, &call, &step_s, w.payer(&w.f, &ff)).unwrap();
    let sgl = signed("the call's step on a position of a note's least that holds tokens", &b, &w.keys);
    let nl = sl.after.clone().unwrap();
    assert_eq!((sl.pay, nl.a_margin, nl.b_margin, out_of(&sgl, &hash_spk(&w.lib, &nl.hash())).1), (0, 0, 20 * KAS1, KAS1 as u64));
    for (what, lie) in [
        ("owing a sompi less", kpf_protocol::backed::CallClose { after: Some(Position { b_margin: next.b_margin - 1, ..next.clone() }), ..st.clone() }),
        ("said to hold a sompi more of coins", kpf_protocol::backed::CallClose { after: Some(Position { a_margin: KAS1 + 1, ..next.clone() }), ..st.clone() }),
        ("at the time it had", kpf_protocol::backed::CallClose { after: Some(Position { b_counter_margin: poor.s.b_counter_margin, ..next.clone() }), ..st.clone() }),
        ("not going on", kpf_protocol::backed::CallClose { after: None, ..st.clone() }),
        ("its note naming the token leg", kpf_protocol::backed::CallClose { note: Left { legs: vec![long, tok], ..st.note.clone() }, ..st.clone() }),
    ] {
        let b = call_close_as(&w.lib, &poor, &poor.s, None, &call, &lie, &step_s, w.payer(&w.f, &ff)).unwrap();
        assert!(!accepted(&b, &w.keys), "the position {what}");
    }

    // One whose coins pay: it owes nothing and goes on with its tokens and what is left; its time is as it was.
    let rich = cov(&w, &reserve, &[long, tok], 30 * KAS1);
    let (b, st) = call_close(&w.lib, &rich, &rich.s, None, &call, &step_s, w.payer(&w.f, &ff)).unwrap();
    signed("the call's step on a position that holds tokens and whose coins pay", &b, &w.keys);
    let next = st.after.clone().unwrap();
    assert_eq!((st.pay, st.user, next.a_margin, next.b_margin, next.b_counter_margin, next.legs.clone()), (20 * KAS1, 0, 30 * KAS1 - 20 * KAS1 - NOTE_MIN - fee, 0, rich.s.b_counter_margin, vec![tok]));
    assert!(next.owes_nothing().is_ok());
    // A position of token legs alone has nothing in the call's rows: no step of it.
    let only = cov(&w, &reserve, &[tok], 5 * KAS1);
    assert!(call_close(&w.lib, &only, &only.s, None, &call, &step_s, w.payer(&w.f, &ff)).is_err());
    // A position that owed before owes that and what this step adds.
    let owed_before = OLive { s: Position { b_margin: 7 * KAS1, ..poor.s.clone() }, ..poor.clone() };
    let (b, st) = call_close(&w.lib, &owed_before, &owed_before.s, None, &call, &step_s, w.payer(&w.f, &ff)).unwrap();
    signed("the call's step on a position that owed already", &b, &w.keys);
    assert_eq!(st.after.unwrap().b_margin, 7 * KAS1 + 20 * KAS1 - paid);
    // What its legs gained is set against what it owes (review 64, F112): at a call's price of 12 the long gained
    // 20 KAS; the position owed 7; the note asks 13 and the position owes nothing.
    let (_, call12) = called_objs(&reserve, [P10 * 12 / 10, 0, 0, 0], 6_600);
    let (b, st) = call_close(&w.lib, &owed_before, &owed_before.s, None, &call12, &step_s, w.payer(&w.f, &ff)).unwrap();
    signed("the call's step on a position that owes and whose leg gained", &b, &w.keys);
    assert_eq!((st.gain, st.note.asked, st.after.clone().unwrap().b_margin, st.after.unwrap().b_counter_margin), (20 * KAS1, 13 * KAS1, 0, owed_before.s.b_counter_margin));
    let more = OLive { s: Position { b_margin: 50 * KAS1, ..poor.s.clone() }, ..poor.clone() };
    let (_, st) = call_close(&w.lib, &more, &more.s, None, &call12, &step_s, w.payer(&w.f, &ff)).unwrap();
    assert_eq!((st.note.asked, st.after.unwrap().b_margin), (0, 30 * KAS1));
}

/// Review 64, F112. A leg that gained, liquidated off a position that owes its reserve: what it asks is set against
/// what the position owes, and nothing is paid to the user's key while the position owes.
#[test]
fn what_a_leg_that_gained_asks_is_set_against_what_its_position_owes() {
    let w = world();
    let base = seeded(&w);
    let (long, tok) = (fleg(&w, 0, 10, LONG, P10), tleg(&w, 1, 10));
    let reserve = OLive { s: base.s.booked(&long).unwrap(), ..base.clone() };
    let whole = cov(&w, &reserve, &[long, tok], 5 * KAS1);
    let g2 = 2 * whole.s.t.g_bps;
    let fee = 115 * KAS1 / 10_000 * whole.s.t.liq_fee_bps;
    // At 11.5 the long of 10 units from 10 has gained 15 KAS: less the band of 115, it asks so much.
    let a = [P10 * 115 / 100, P10];
    let asks = 15 * KAS1 - (115 * KAS1 * g2 + 9_999) / 10_000;
    assert!(asks > 0);
    // The position owes 200: below its level whatever the long gained and the tokens count. The long is liquidated:
    // its note asks nothing, and the position owes that much less.
    let ower = OLive { s: Position { b_margin: 200 * KAS1, ..whole.s.clone() }, ..whole.clone() };
    let (live, said, o, sg) = c_applied(&w, "a step of a leg that gained, on a position that owes", &ower, KIND_C_LIQUIDATE, 0, 1, &a, &w.c);
    let after = o.after.clone().unwrap();
    assert_eq!((o.note.clone().unwrap().asked, after.b_margin, after.a_margin, after.legs.clone(), o.fee), (0, 200 * KAS1 - asks, 5 * KAS1 - fee, vec![tok], fee));
    assert_eq!((sg.tx.outputs[0].value, &sg.tx.outputs[0].script_public_key), ((5 * KAS1 - fee) as u64, &hash_spk(&w.lib, &after.hash())));
    assert!(!pays(&sg, &xk(&w.w), asks), "nothing to the user's key");
    end_answered(&w, "a gain set against what is owed", &ower, &live, &said, true);
    // (A position that owes little is no step's: it stands.)
    let little = OLive { s: Position { b_margin: 2 * KAS1, ..whole.s.clone() }, ..whole.clone() };
    let rows = little.s.c_trace(&a, 1).unwrap();
    let s = CSaid { amount: 0, skip: 1, lc: kpf_protocol::backed::chain_of_one(&long), head: little.s.c_head(), rows };
    assert_eq!(little.s.c_end(KIND_C_LIQUIDATE, &CSaid { amount: fee, ..s }, &xk(&w.c), little.value as i64, T0), Some(None));
    let some = OLive { s: Position { b_margin: 100 * KAS1 + 5 * KAS1, ..whole.s.clone() }, ..whole.clone() };
    let (_, _, o) = some.s.c_state(KIND_C_LIQUIDATE, 0, 1, &a, T0, some.value as i64, xk(&w.c)).unwrap();
    assert_eq!((o.note.unwrap().asked, o.after.unwrap().b_margin), (0, 105 * KAS1 - asks));
}

// ---------------------------------------------------------------- the vault (docs 16.12, step 5)

use kpf_protocol::backed::Vault;
use kpf_protocol::kob::TokenState;

/// The covenant id of the tests' token (the reference KCC-20 program).
const TOKEN_ID: [u8; 32] = [0x7c; 32];

/// `amount` base units of the tests' token owned by `key`, in an output of a KAS that landed at the tests' time.
fn tokens_of(key: [u8; 32], amount: i64, n: u8) -> OLive<TokenState> {
    OLive { s: TokenState::p2pk(amount, key, Hash::from_bytes([0; 32])), value: KAS1 as u64, id: Some(Hash::from_bytes(TOKEN_ID)), op: op(n), daa: T0 as u64 }
}

/// Signed and run through the engine (the token's own script beside ours), with no test of each output's value:
/// what a vault and a token output hold is whoever funds them's to say.
fn run(what: &str, b: &OBuilt, keys: &KeySet) -> OSigned {
    let sg = b.sign(keys).unwrap_or_else(|e| panic!("{what}: {e}"));
    let v = kpf_protocol::verify::verify(&sg.tx, &sg.entries);
    assert!(v.is_ok(), "{what}: {:?}", v.errors());
    println!("{what}: {} bytes, fee {} sompi", sg.mass.size, sg.fee);
    sg
}

/// Tokens enter a reserve-backed position: a token leg at the end of its legs, a vault born for it under an id of its
/// own, and the tokens owned by that id. They count as coins from there. They leave by the user's statement, which
/// writes a ticket, and the vault pays the ticket: the tokens to its key, the vault ended.
#[test]
fn tokens_enter_a_position_by_a_vault_born_for_them_and_leave_by_a_vault_note() {
    let w = world();
    let base = seeded(&w);
    let long = fleg(&w, 0, 10, LONG, P10);
    let reserve = OLive { s: base.s.booked(&long).unwrap(), ..base.clone() };
    let pos = cov(&w, &reserve, &[long], 30 * KAS1);
    let (scale, pmax) = (w.markets[0].p.scale, w.markets[0].p.price_max);
    let fw = [fund(xk(&w.w), 44)];
    let add = w.script("KpfBackedDepositToken");
    // Of the user's 150 tokens, 100 enter at a discount of 20 %. The user and the reserve's holder sign.
    let mine = tokens_of(xk(&w.w), 150 * scale, 50);
    let (b, next, vault, leg, custody) = deposit_token(&w.lib, &pos, &add, &mine, 100 * scale, 2_000, scale, pmax, w.payer(&w.w, &fw)).unwrap();
    let sg = run("tokens enter a position", &b, &w.keys);
    assert_eq!((next.legs.clone(), next.a_counter_margin, next.a_margin, next.b_margin), (vec![long, leg], 2, 30 * KAS1, 0));
    assert_eq!((leg.dir, leg.size, leg.entry, leg.market), (DIR_SPOT, 100 * scale, 2_000, vault.token.market()));
    assert_eq!((vault.rid, vault.amount, vault.token.id), (pos.id.unwrap().as_bytes(), 100 * scale, TOKEN_ID));
    assert_eq!((sg.tx.outputs[0].value, &sg.tx.outputs[0].script_public_key), (pos.value, &hash_spk(&w.lib, &next.hash())));
    // The vault is born under an id of its own, which the leg names and the tokens are owned by.
    let vid = sg.tx.outputs[2].covenant.unwrap().covenant_id;
    assert_eq!((leg.committee, custody.owner, custody.scheme, custody.borrow, custody.amount), (vid.as_bytes(), vid.as_bytes(), 4, 0, 100 * scale));
    assert_ne!(Some(vid), pos.id);
    assert_eq!(sg.tx.outputs[2].script_public_key, hash_spk(&w.lib, &vault.hash()));
    assert_eq!((&sg.tx.outputs[3].script_public_key, sg.tx.outputs[3].covenant.unwrap().covenant_id), (&custody.spk(), Hash::from_bytes(TOKEN_ID)));
    assert_eq!(sg.tx.outputs[4].script_public_key, TokenState::p2pk(50 * scale, xk(&w.w), Hash::from_bytes([0; 32])).spk(), "the rest of the user's tokens");
    // (The tokens written to another owner, or of another amount; the position without the leg: refused.)
    for (k, spk) in [(3usize, TokenState::covid(100 * scale, pos.id.unwrap(), Hash::from_bytes([0; 32])).spk()), (3, TokenState::covid(99 * scale, vid, Hash::from_bytes([0; 32])).spk()), (0, hash_spk(&w.lib, &pos.s.hash()))] {
        let mut t = b.clone();
        t.tx.outputs[k].script_public_key = spk;
        assert!(!accepted(&t, &w.keys), "the deposit with output {k} written otherwise");
    }
    // What the tool refuses: a position that owes, a discount under the fee's rate and the tolerance twice, more
    // tokens than the user has, another's tokens.
    let t = w.terms();
    assert!(deposit_token(&w.lib, &OLive { s: Position { b_margin: KAS1, ..pos.s.clone() }, ..pos.clone() }, &add, &mine, 100 * scale, 2_000, scale, pmax, w.payer(&w.w, &fw)).is_err());
    assert!(deposit_token(&w.lib, &pos, &add, &mine, 100 * scale, t.liq_fee_bps + 2 * t.g_bps - 1, scale, pmax, w.payer(&w.w, &fw)).is_err());
    assert!(deposit_token(&w.lib, &pos, &add, &mine, 100 * scale, t.liq_fee_bps + 2 * t.g_bps, scale, pmax, w.payer(&w.w, &fw)).is_ok());
    assert!(deposit_token(&w.lib, &pos, &add, &mine, 151 * scale, 2_000, scale, pmax, w.payer(&w.w, &fw)).is_err());
    assert!(deposit_token(&w.lib, &pos, &add, &tokens_of(xk(&w.f), 150 * scale, 51), 100 * scale, 2_000, scale, pmax, w.payer(&w.w, &fw)).is_err());

    // The tokens count: the position's take is carried by them (the long alone asks 6 KAS of maintenance and
    // tolerance at these terms' rates, whatever they are; with the tokens the user takes its coins out).
    let held = OLive { s: next.clone(), value: pos.value, id: pos.id, op: op(92), daa: 6_700 };
    let a = [P10, P10];
    assert_eq!(held.s.c_trace(&a, 0).unwrap()[1].tk, counted(100, P10));
    assert!(held.s.c_state(KIND_C_WITHDRAW, 30 * KAS1 - NOTE_MIN, 0, &a, T0, held.value as i64, xk(&w.w)).is_ok());
    assert!(pos.s.c_state(KIND_C_WITHDRAW, 30 * KAS1 - NOTE_MIN, 0, &a[..1], T0, pos.value as i64, xk(&w.w)).is_err());

    // They leave: the user's statement writes a ticket, and the vault pays it.
    let (_, _, o, sg2) = c_applied(&w, "tokens leave the position they entered", &held, KIND_C_TOK_OUT, 0, 2, &a, &w.w);
    let vault_note = o.vault_note.unwrap();
    assert_eq!((vault_note.key, o.after.clone().unwrap().legs), (xk(&w.w), vec![long]));
    let (k, _) = out_of(&sg2, &hash_spk(&w.lib, &vault_note.hash()));
    let (vault_live, vault_note_live, custody_live) = (nth(&sg, 2, vault, 6_700), nth(&sg2, k, vault_note, 6_800), nth(&sg, 3, custody.clone(), 6_700));
    assert_eq!((vault_live.id, vault_note_live.id, custody_live.id), (Some(vid), pos.id, Some(Hash::from_bytes(TOKEN_ID))));
    let pay = w.script("KpfBackedPayVaultNote");
    let (b, paid) = backed_pay_vault_note(&w.lib, &vault_live, &vault_note_live, &custody_live, &leg, &pay, w.payer(&w.w, &fw)).unwrap();
    let sg3 = run("a ticket paid by its vault", &b, &w.keys);
    assert_eq!((paid.amount, paid.owner, paid.scheme), (100 * scale, xk(&w.w), 0));
    assert_eq!((&sg3.tx.outputs[0].script_public_key, sg3.tx.outputs[0].covenant.unwrap().covenant_id), (&paid.spk(), Hash::from_bytes(TOKEN_ID)));
    assert!(sg3.tx.outputs.iter().all(|x| x.covenant.is_none_or(|c| c.covenant_id != vid)), "nothing goes on under the vault's id");
    // (The tokens to another key, or fewer of them: refused. A ticket to another key, of another leg, or under
    // another id than the vault says, pays nothing.)
    for spk in [TokenState::p2pk(100 * scale, xk(&w.f), Hash::from_bytes([0; 32])).spk(), TokenState::p2pk(99 * scale, xk(&w.w), Hash::from_bytes([0; 32])).spk()] {
        let mut t = b.clone();
        t.tx.outputs[0].script_public_key = spk;
        assert!(!accepted(&t, &w.keys), "the tokens paid otherwise");
    }
    let other_key = OLive { s: VaultNote { key: xk(&w.f), ..vault_note }, ..vault_note_live.clone() };
    let b2 = backed_pay_vault_note(&w.lib, &vault_live, &other_key, &custody_live, &leg, &pay, w.payer(&w.f, &[fund(xk(&w.f), 36)])).unwrap().0;
    run("a ticket of the same leg to another key (the stater of a sale) paid", &b2, &w.keys);
    let other_leg = XLeg { size: 99 * scale, ..leg };
    assert!(backed_pay_vault_note(&w.lib, &vault_live, &vault_note_live, &custody_live, &other_leg, &pay, w.payer(&w.w, &fw)).is_err());
    let elsewhere = OLive { id: Some(Hash::from_bytes([0x55; 32])), ..vault_note_live.clone() };
    assert!(backed_pay_vault_note(&w.lib, &vault_live, &elsewhere, &custody_live, &leg, &pay, w.payer(&w.w, &fw)).is_err(), "a ticket under another id than the vault says");
    let _ = Vault { ..vault };
}

/// 17.9 (review T2, F116): a leg says the time it entered, and under a call the legs of a position that entered
/// less than T before the call's time (T twice a max delay and a dispute period) are counted together: nothing where
/// together they gained, paid where together they lost. An owner's leg of any size, entered and called, is no
/// claim.
#[test]
fn under_a_call_the_young_legs_of_a_position_ask_nothing() {
    let w = world();
    let base = bare(&w);
    let ff = [fund(xk(&w.f), 36)];
    let (long, short) = (fleg(&w, 0, 10, LONG, P10), fleg(&w, 0, 10, SHORT, P10));
    let ledger = base.s.booked(&long).unwrap().booked(&long).unwrap().booked(&long).unwrap();
    let reserve = OLive { s: Reserve { held: 20 * KAS1, ..ledger }, value: (20 * KAS1 + RESERVE_CARRIER) as u64, ..base.clone() };
    // At 13 the reserve is called, at the time T0. A leg is young where it entered after T0 less T.
    let p13 = [P10 * 13 / 10, 0, 0, 0];
    assert!(reserve.s.call_due(&p13));
    let (_, call) = called_objs(&reserve, p13, 6_600);
    assert_eq!(call.s.time, T0);
    let step_s = w.script("KpfResCallClose");
    let t = 2 * (w.terms().late_daa + 600);
    let (old, young) = (T0 - t, T0 - t + 1);
    let pos = |legs: Vec<XLeg>| cov(&w, &reserve, &legs, 40 * KAS1);
    let at = |l: &XLeg, time: i64| kpf_protocol::backed::leg_entered(l, time);
    for (what, legs, gain) in [
        ("a long that entered T before the call: old, it asks what it gained", vec![at(&long, old)], 30 * KAS1),
        ("a long that entered a block later: young, it asks nothing", vec![at(&long, young)], 0),
        ("a long that entered at the call's time", vec![at(&long, T0)], 0),
        ("a long that says a time after the call's", vec![at(&long, T0 + 1_000_000)], 0),
        ("a short that is young: it pays what it lost", vec![at(&short, young)], -30 * KAS1),
        ("a long and a short entered together, young: nothing either way", vec![at(&long, young), at(&short, T0 - 1)], 0),
        ("an old long and a young short: the young loss is paid, set against the old gain", vec![at(&long, old), at(&short, young)], 0),
        ("an old short and a young long: the old loss is paid, the young gain is nothing", vec![at(&short, old), at(&long, young)], -30 * KAS1),
        ("two old longs and a young long", vec![at(&long, old), at(&long, 0), at(&long, young)], 60 * KAS1),
    ] {
        let a = pos(legs);
        let (b, st) = call_close(&w.lib, &a, &a.s, None, &call, &step_s, w.payer(&w.f, &ff)).unwrap();
        assert_eq!(st.gain, gain, "{what}");
        assert_eq!(st.note.asked, if gain >= 0 { gain } else { -st.pay }, "{what}");
        assert!(accepted(&b, &w.keys), "{what}");
    }
    // What the step does not make: the young long's note asking what the leg gained.
    let a = pos(vec![at(&long, young)]);
    let (_, st) = call_close(&w.lib, &a, &a.s, None, &call, &step_s, w.payer(&w.f, &ff)).unwrap();
    let lie = CallClose { gain: 30 * KAS1, note: Left { asked: 30 * KAS1, ..st.note.clone() }, ..st.clone() };
    let b = call_close_as(&w.lib, &a, &a.s, None, &call, &lie, &step_s, w.payer(&w.f, &ff));
    assert!(b.is_err() || !accepted(&b.unwrap(), &w.keys), "a young leg's gain is asked by no note");
    // And the young short's step paying nothing.
    let a = pos(vec![at(&short, young)]);
    let (_, st) = call_close(&w.lib, &a, &a.s, None, &call, &step_s, w.payer(&w.f, &ff)).unwrap();
    assert_eq!(st.pay, 30 * KAS1);
    let lie = CallClose { gain: 0, pay: 0, user: st.user + st.pay, note: Left { asked: 0, ..st.note.clone() }, ..st.clone() };
    let b = call_close_as(&w.lib, &a, &a.s, None, &call, &lie, &step_s, w.payer(&w.f, &ff));
    assert!(b.is_err() || !accepted(&b.unwrap(), &w.keys), "a young leg that lost pays");

    // The time is written where the leg enters: the statement's own (the position's leg says it, whatever the leg
    // given said), and an entry stated with a leg of another time is refused.
    let seeded = seeded(&w);
    let f = [fund(xk(&w.w), 33)];
    let enter = w.script("KpfBackedOpenLeg");
    let empty = cov(&w, &seeded, &[], 20 * KAS1);
    let (b, st, said, _, after, next) = open_leg_state(&w.lib, &empty, &seeded, &enter, SEED, raw(w.markets[0].committee_id, long), 5 * KAS1, &[], T0, w.payer(&w.w, &f)).unwrap();
    assert!(accepted(&b, &w.keys));
    assert_eq!((kpf_protocol::backed::leg_time(&said.leg), kpf_protocol::backed::leg_time(&after.legs[0]), said.leg.committee[8..].to_vec()), (T0, T0, vec![0u8; 24]));
    assert_eq!(next.rows[0].head(), RowHead::of(&said.leg), "the row is named by the key of the leg's market, and says no committee");
    for (what, more) in [("an earlier time", kpf_protocol::backed::leg_more(T0 - t, 0, 0, 0)), ("the committee, as a leg was", w.markets[0].committee_id), ("a day", kpf_protocol::backed::leg_more(T0, 9_000, 0, 0)), ("a premium", kpf_protocol::backed::leg_more(T0, 0, 0, 5))] {
        let lied = XLeg { committee: more, ..said.leg };
        let mut legs = empty.s.legs.clone();
        legs.push(lied);
        let marked = Marked(Position { legs, a_counter_margin: 1, a_margin: empty.s.a_margin + said.add, ..empty.s.clone() });
        // (A leg that says its committee says a fee no sum fits, where a futures leg says its fee: the rows of the
        // leg as it was. Docs 15.19.)
        let said2 = CEnterSaid { leg: lied, rows: marked.0.c_trace(&[P10], 0).unwrap_or_else(|| said.rows.clone()), ..said.clone() };
        let st2 = Statement { position: marked.hash(), arg: said2.arg(), ..st.clone() };
        let b = open_leg_state_as(&w.lib, &empty, &seeded, &enter, SEED, w.markets[0].committee_id, &st2, &said2, &next, w.payer(&w.w, &f));
        assert!(b.is_err() || !accepted(&b.unwrap(), &w.keys), "an entry whose leg says {what}");
    }
}

/// 17.8b: a withdrawal says a trace (an amount, the list of its prices in order, a row of sums a row of the books), and a
/// dispute names one point of it: 0 the end (no row is read), 1 to 4 a row, 5 and above a price of the list.
#[test]
fn a_draws_trace_is_answered_a_row_at_a_time() {
    use kpf_protocol::reserve::{Priced, Traced};
    let w = world();
    let reserve = w.reserve();
    let s = &reserve.s;
    let f = [fund(xk(&w.w), 32)];
    let (st, d) = s.draw(s.draw_max(&PRICES), PRICES, T0, reserve.value as i64).unwrap();
    let t = s.traced(&d, false).unwrap();
    assert_eq!((t.said().len(), t.e, t.n, t.list.len(), t.rows.len()), (184 + 56 * 2, 2, 4, 2, 4));
    assert!(t.list[0].below(&t.list[1]) && t.list.iter().all(|x| x.day == 0 && x.price == P10));
    assert_eq!(st.arg, t.arg());
    let live = w.stated(&reserve, &st, &t.said());
    let row_s = w.script("KpfResAnswerRow");
    // Every row is right, the two with no market as well; no other verdict is taken.
    for at in 1..=4i64 {
        let q = w.pointed(&live, at);
        let (b, right) = reserve_answer_row(&w.lib, &q, s, &d, at, &row_s, xk(&w.w), w.payer(&w.w, &f), None).unwrap();
        assert!(right);
        let sg = signed(&format!("row {at} of a withdrawal's trace answered right"), &b, &w.keys);
        assert_eq!(&sg.tx.outputs[0].script_public_key, &hash_spk(&w.lib, &st.again().hash()), "the withdrawal stands again");
        let forced = reserve_answer_row(&w.lib, &q, s, &d, at, &row_s, xk(&w.w), w.payer(&w.w, &f), Some(false));
        assert!(forced.is_err() || !accepted(&forced.unwrap().0, &w.keys), "row {at} answered wrong");
    }
    // What is said otherwise is wrong at its own point, and the withdrawal ends there: the reserve again.
    let stated = |lie: &Traced| (Statement { arg: lie.arg(), ..st }, lie.said());
    let wrong_row = |what: &str, lie: &Traced, at: i64, point: i64| {
        let (lst, said) = stated(lie);
        let q = w.pointed(&w.stated(&reserve, &lst, &said), point);
        let (b, right) = reserve_answer_row_t(&w.lib, &q, s, lie, at, &row_s, xk(&w.w), w.payer(&w.w, &f), None).unwrap();
        assert!(!right, "{what}");
        let sg = signed(&format!("{what}: answered wrong"), &b, &w.keys);
        assert_eq!((sg.tx.outputs[0].value, &sg.tx.outputs[0].script_public_key), (reserve.value, &hash_spk(&w.lib, &s.hash())), "{what}: the reserve again");
        let forced = reserve_answer_row_t(&w.lib, &q, s, lie, at, &row_s, xk(&w.w), w.payer(&w.w, &f), Some(true));
        assert!(forced.is_err() || !accepted(&forced.unwrap().0, &w.keys), "{what}: answered right");
    };
    let moved = |i: usize, f: usize, by: i64| {
        let mut lie = t.clone();
        let x = &mut lie.rows[i];
        *[&mut x.place, &mut x.at, &mut x.wn, &mut x.wg, &mut x.sn][f] += by;
        lie
    };
    wrong_row("a sum of the net's worth a sompi less in the second row", &moved(1, 2, -1), 2, 2);
    wrong_row("the gross's worth more in the first row", &moved(0, 3, 5), 1, 1);
    wrong_row("the signed worth of the first row turned", &Traced { rows: { let mut r = t.rows.clone(); r[0].sn = -r[0].sn; r }, ..t.clone() }, 1, 1);
    wrong_row("a row with no market that adds something", &moved(2, 2, 1), 3, 3);
    wrong_row("a row that says another place in the books", &moved(1, 0, 1), 2, 2);
    wrong_row("a row that names the other price", &Traced { rows: { let mut r = t.rows.clone(); r[0].at = 1 - r[0].at; r }, ..t.clone() }, 1, 1);
    wrong_row("a row that names a place beyond the list", &moved(0, 1, 7), 1, 1);
    wrong_row("a row that names a place below nothing", &moved(0, 1, -5), 1, 1);
    wrong_row("a wrong row under a dispute of the end", &moved(1, 2, -1), 2, 0);
    // (A wrong row leaves the rows after it wrong or right by their own sums: the last row's is what the end reads.)
    let less = { let mut lie = t.clone(); for r in lie.rows.iter_mut().skip(1) { r.wn -= 1_000_000; } lie };
    assert_eq!((1..=4).map(|at| s.trace_row_judged(&less, at, false)).collect::<Vec<_>>(), vec![Some(true), Some(false), Some(true), Some(true)]);

    // The end: the counts as written.
    for (what, lie) in [("a count of prices that is not the list's", Traced { e: t.e + 1, ..t.clone() }), ("three rows written", Traced { n: 3, ..t.clone() })] {
        let (lst, said) = stated(&lie);
        let q = w.pointed(&w.stated(&reserve, &lst, &said), 0);
        let (b, right) = reserve_answer_withdraw_t(&w.lib, &q, s, &lie, &w.script("KpfResAnswerWithdraw"), xk(&w.w), w.payer(&w.w, &f), None).unwrap();
        assert!(!right, "{what}");
        signed(&format!("{what}: the end answered wrong"), &b, &w.keys);
        let forced = reserve_answer_withdraw_t(&w.lib, &q, s, &lie, &w.script("KpfResAnswerWithdraw"), xk(&w.w), w.payer(&w.w, &f), Some(true));
        assert!(forced.is_err() || !accepted(&forced.unwrap().0, &w.keys), "{what}: answered right");
    }
    // The list: out of its order, or a market twice, is wrong at the second with nothing cited; an entry of a day
    // the same (until the day is built).
    let swapped = Traced { list: vec![t.list[1], t.list[0]], rows: t.rows.iter().map(|r| kpf_protocol::reserve::TraceRow { at: 1 - r.at, ..*r }).collect(), ..t.clone() };
    let twice = Traced { list: vec![t.list[0], t.list[0]], ..t.clone() };
    let dated = Traced { list: vec![t.list[0], Priced { day: 7_000, ..t.list[1] }], ..t.clone() };
    for (what, lie) in [("the list out of its order", &swapped), ("a market twice in the list", &twice), ("a price of a day", &dated)] {
        let (lst, said) = stated(lie);
        let q = w.pointed(&w.stated(&reserve, &lst, &said), 6);
        let (b, right) = reserve_answer_price_t(&w.lib, &q, s, SEED, lie, 6, &w.script("KpfResAnswerPrice"), None, xk(&w.w), w.payer(&w.w, &f), None).unwrap();
        assert!(!right, "{what}");
        let sg = signed(&format!("{what}: answered wrong with nothing cited"), &b, &w.keys);
        assert_eq!(sg.tx.inputs.len(), 3, "the object, the script and a coin");
        let forced = reserve_answer_price_t(&w.lib, &q, s, SEED, lie, 6, &w.script("KpfResAnswerPrice"), None, xk(&w.w), w.payer(&w.w, &f), Some(true));
        assert!(forced.is_err() || !accepted(&forced.unwrap().0, &w.keys), "{what}: answered right");
    }
    // An entry no row of the reserve is of, of a market the committee does not sign: nobody cites its price (it costs
    // whoever wrote it). (Of a market it signs, such an entry is priced as any other: stage 1 of the tree, review T9, Q2.)
    let stray = Priced { market: [0x7f; 32], limit: t.list[0].limit, day: 0, price: P10 };
    let mut list = vec![t.list[0], t.list[1], stray];
    list.sort_by_key(|x| x.numbers());
    let at_of = |m: &[u8; 32]| list.iter().position(|x| x.market == *m).unwrap() as i64;
    let rows = t.rows.iter().enumerate().map(|(i, r)| kpf_protocol::reserve::TraceRow { at: if i < 2 { at_of(&s.rows[i].key.market) } else { 0 }, ..*r }).collect();
    let with = Traced { e: 3, list: list.clone(), rows, ..t.clone() };
    assert!((1..=4).all(|at| s.trace_row_judged(&with, at, false) == Some(true)));
    let (lst, said) = stated(&with);
    let point = 5 + at_of(&[0x7f; 32]);
    let q = w.pointed(&w.stated(&reserve, &lst, &said), point);
    let c = w.cited(0, P10);
    assert!(reserve_answer_price_t(&w.lib, &q, s, SEED, &with, point, &w.script("KpfResAnswerPrice"), Some((&w.script("KpfPriceCite"), &c)), xk(&w.w), w.payer(&w.w, &f), None).is_err());
    assert!(reserve_answer_price_t(&w.lib, &q, s, SEED, &with, point, &w.script("KpfResAnswerPrice"), None, xk(&w.w), w.payer(&w.w, &f), None).is_err());

    // Where it is stated: a length that is no trace's is refused.
    for said in [t.said()[..t.said().len() - 1].to_vec(), [t.said(), vec![0]].concat(), t.said()[..183].to_vec(), [t.said(), vec![0; 56 * 3]].concat()] {
        let lst = Statement { arg: kpf_protocol::committee::blake2b(&said), ..st };
        let b = state_raw(&w.lib, &reserve, &s.fixed_hash(), &s.moving(), &lst, &said, s.form(), &w.script("KpfStmtState"), w.payer(&w.c, &[fund(xk(&w.c), 33)]));
        assert!(b.is_err() || !accepted(&b.unwrap(), &w.keys), "a statement of {} bytes", said.len());
    }
    let b = state_raw(&w.lib, &reserve, &s.fixed_hash(), &s.moving(), &st, &t.said(), s.form(), &w.script("KpfStmtState"), w.payer(&w.c, &[fund(xk(&w.c), 33)])).unwrap();
    assert!(accepted(&b, &w.keys), "the control");
}

/// 17.8c: what the young legs of a position gained under a call is a claim of the second class, less their band,
/// and not nothing: an owner that brings a call about is not rid of what its newest users gained (review T3, L4).
/// The same leg leaving by its user's own statement is of the second class as well (L1), and so is whatever is
/// counted once anything was paid (review T4, T29).
#[test]
fn what_the_young_legs_of_a_position_gained_is_a_claim_of_the_second_class() {
    use kpf_protocol::reserve::{Claim, Claims, NOTE_LEFT, NOTE_LIQUIDATE};
    let w = world();
    let base = bare(&w);
    let ff = [fund(xk(&w.f), 36)];
    let fee = base.s.t.keeper_fee_min;
    // A user's long of 5 units from 10, entered 100 blocks before the call; the owner's own long of 1,000 units
    // from 13, entered at the call's time: the reserve, of 20 KAS, is called at 13.
    let (user_leg, own_leg) = (fleg(&w, 0, 5, LONG, P10), fleg(&w, 0, 1_000, LONG, P10 * 13 / 10));
    let ledger = base.s.booked(&user_leg).unwrap().booked(&own_leg).unwrap();
    let reserve = OLive { s: Reserve { held: 20 * KAS1, ..ledger }, value: (20 * KAS1 + RESERVE_CARRIER) as u64, ..base.clone() };
    let p13 = [P10 * 13 / 10, 0, 0, 0];
    assert!(reserve.s.call_due(&p13));
    let (called, call) = called_objs(&reserve, p13, 6_600);
    let step_s = w.script("KpfResCallClose");
    let user = cov(&w, &reserve, &entered(&[user_leg], T0 - 100), 20 * KAS1);
    let own = { let x = cov(&w, &reserve, &entered(&[own_leg], T0), 800 * KAS1); OLive { s: Position { a_key: xk(&w.f), ..x.s.clone() }, op: op(81), ..x } };

    // The user's step: its leg is young; what it gained (15) is asked by nothing of the first class, and is said
    // as the young's, less the band (the tolerance twice of 65, the leg's worth at the call).
    let (b, su) = call_close(&w.lib, &user, &user.s, None, &call, &step_s, w.payer(&w.f, &ff)).unwrap();
    let sg = signed("a young leg that gained, liquidated under a call", &b, &w.keys);
    let band = (65 * KAS1 * 2 * w.terms().g_bps + 9_999) / 10_000;
    assert_eq!((su.gain, su.note.asked, su.young), (0, 0, 15 * KAS1 - band));
    assert_eq!(out_of(&sg, &hash_spk(&w.lib, &su.note_hash())).1, NOTE_MIN as u64, "the note of tag 9, with both amounts");
    let nu = nth(&sg, 2, su.note.clone(), 6_610);
    // What the step does not write: the young's amount more, without its band, or as what is asked.
    for (what, lie) in [
        ("a sompi more to the young", CallClose { young: su.young + 1, ..su.clone() }),
        ("the young's gain without its band", CallClose { young: 15 * KAS1, ..su.clone() }),
        ("the young's gain asked of the first class", CallClose { gain: 15 * KAS1, young: 0, note: Left { asked: 15 * KAS1 - band, ..su.note.clone() }, ..su.clone() }),
        ("nothing said of it", CallClose { young: 0, ..su.clone() }),
    ] {
        let b = call_close_as(&w.lib, &user, &user.s, None, &call, &lie, &step_s, w.payer(&w.f, &ff));
        assert!(b.is_err() || !accepted(&b.unwrap(), &w.keys), "{what}");
    }
    // The owner's own: entered and called at one price, it gained nothing; nothing is said of it.
    let (b, so) = call_close(&w.lib, &own, &own.s, None, &call, &step_s, w.payer(&w.f, &ff)).unwrap();
    let sg = signed("the owner's own leg, liquidated", &b, &w.keys);
    assert_eq!((so.gain, so.note.asked, so.young), (0, 0, 0));
    let no = nth(&sg, 2, so.note.clone(), 6_620);

    // The notes applied to the called reserve: the user's is counted of the second class; the owner's asks nothing.
    let (b, sh1, cu) = apply_left_called(&w.lib, &called, &nu, NOTE_LIQUIDATE, su.young, &w.script(left_script_on(&(&called).s, (&nu).s.legs.len())), w.payer(&w.f, &ff)).unwrap();
    let sg = signed("a step's note that says what the young gained, applied", &b, &w.keys);
    assert_eq!((sh1.owed, sh1.claims, cu), (0, Claims { paid1: 0, owed2: su.young, paid2: 0 }, Some(Claim { sid: reserve.s.sid, key: xk(&w.w), amount1: 0, paid1: 0, amount2: su.young, paid2: 0 })));
    // (Counted otherwise: of the first class; more; none; and the note said to be a position's own.)
    for (what, next, claim) in [
        ("of the first class", Reserve { owed: su.young, claims: Claims::default(), ..sh1 }, Some(Claim { amount1: su.young, amount2: 0, ..cu.unwrap() })),
        ("a sompi more", Reserve { claims: Claims { owed2: su.young + 1, ..sh1.claims }, ..sh1 }, Some(Claim { amount2: su.young + 1, ..cu.unwrap() })),
        ("no claim written", sh1, None),
    ] {
        let b = apply_left_as_called(&w.lib, &called, &nu, NOTE_LIQUIDATE, su.young, &[0], next, 0, claim, &w.script(left_script_on(&(&called).s, (&nu).s.legs.len())), w.payer(&w.f, &ff));
        assert!(b.is_err() || !accepted(&b.unwrap().0, &w.keys), "{what}");
    }
    let as6 = apply_left_as_called(&w.lib, &called, &nu, NOTE_LEFT, 0, &[0], sh1, 0, cu, &w.script(left_script_on(&(&called).s, (&nu).s.legs.len())), w.payer(&w.f, &ff));
    assert!(as6.is_err() || !accepted(&as6.unwrap().0, &w.keys), "a step's note shown as a position's own");
    // (A step's note is held to its legs: what the young gained, where no leg of it is young, is refused.)
    let old_note = OLive { s: Left { legs: entered(&[user_leg], 0), ..nu.s.clone() }, ..nu.clone() };
    assert!(called.s.left_class(&old_note.s, NOTE_LIQUIDATE, su.young, NOTE_MIN).is_err());
    let (sh1, cu) = (nth(&sg, 0, sh1, 6_630), nth(&sg, 2, cu.unwrap(), 6_630));
    let (b, sh2, none) = apply_left_called(&w.lib, &sh1, &no, NOTE_LIQUIDATE, 0, &w.script(left_script_on(&(&sh1).s, (&no).s.legs.len())), w.payer(&w.f, &ff)).unwrap();
    let sh2 = nth(&signed("the owner's note: nothing asked, nothing counted", &b, &w.keys), 0, sh2, 6_640);
    assert_eq!((none, sh2.s.rows, sh2.s.claims.owed2), (None, [ReserveRow::EMPTY; 4].into(), su.young));

    // The claim is paid from the time of the claims: the reserve holds more than it owes, so it is whole. The call
    // ends only then; the reserve is open again with what is left, and the user has what its leg gained less the
    // band (and what its note held).
    let pay_s = w.script("KpfResCallPay");
    let due = sh2.s.claims_time().unwrap();
    let fl = [KeyUtxo { daa: due as u64, ..fund(xk(&w.f), 36) }];
    assert!(end_call(&w.lib, &sh2, &call, &pay_s, w.payer(&w.f, &fl)).is_err(), "the owner does not have its reserve back while the young's claim stands");
    let b = end_call_as(&w.lib, &sh2, &call, Reserve { called: 0, owed: 0, claims: Claims::default(), ..sh2.s }, &pay_s, w.payer(&w.f, &fl));
    assert!(b.is_err() || !accepted(&b.unwrap(), &w.keys), "the call ended over a claim of the second class");
    let (b, sh3, paid, left) = call_pay_claim(&w.lib, &sh2, &cu, &pay_s, w.payer(&w.f, &fl)).unwrap();
    let sg = signed("the young's claim paid whole", &b, &w.keys);
    assert_eq!((paid, left, sh3.claims), (su.young, None, Claims { paid1: 0, owed2: su.young, paid2: su.young }));
    assert!(pays(&sg, &xk(&w.w), su.young + NOTE_MIN));
    let sh3 = nth(&sg, 0, sh3, due as u64 + 10);
    let (b, open) = end_call(&w.lib, &sh3, &call, &pay_s, w.payer(&w.f, &fl)).unwrap();
    signed("the call ends", &b, &w.keys);
    assert_eq!((open.called, open.owed, open.claims, open.held), (0, 0, Claims::default(), 20 * KAS1 - fee - su.young));

    // L1: the same leg, not liquidated, leaves by its user's own statement after the call: the note of a position's
    // own (tag 6) is of the second class, whole, where a leg of it is young.
    let asked = 14 * KAS1;
    let own_note = OLive { s: Left { asked, ..nu.s.clone() }, value: NOTE_MIN as u64, id: reserve.id, op: op(83), daa: 6_700 };
    assert!(apply_left(&w.lib, &called, &own_note, &w.script(left_script_on(&(&called).s, (&own_note).s.legs.len())), w.payer(&w.f, &ff)).is_err(), "no IOU of the first class");
    let (b, shl, cl) = apply_left_called(&w.lib, &called, &own_note, NOTE_LEFT, 0, &w.script(left_script_on(&(&called).s, (&own_note).s.legs.len())), w.payer(&w.f, &ff)).unwrap();
    signed("a young leg's own leaving, applied to its called reserve: a claim of the second class", &b, &w.keys);
    assert_eq!((shl.owed, shl.claims.owed2, cl.map(|c| (c.amount1, c.amount2))), (0, asked, Some((0, asked))));
    let b = apply_left_as_called(&w.lib, &called, &own_note, NOTE_LEFT, 0, &[0], Reserve { owed: asked, claims: Claims::default(), ..shl }, 0, Some(Claim { amount1: asked, amount2: 0, ..cl.unwrap() }), &w.script(left_script_on(&(&called).s, (&own_note).s.legs.len())), w.payer(&w.f, &ff));
    assert!(b.is_err() || !accepted(&b.unwrap().0, &w.keys), "a young leg's leaving counted of the first class");
    // (And of a leg that entered T before the call: of the first.)
    let old_own = OLive { s: Left { legs: entered(&[user_leg], T0 - 2 * (w.terms().late_daa + 600)), ..own_note.s.clone() }, ..own_note.clone() };
    let (b, sho, co) = apply_left_called(&w.lib, &called, &old_own, NOTE_LEFT, 0, &w.script(left_script_on(&(&called).s, (&old_own).s.legs.len())), w.payer(&w.f, &ff)).unwrap();
    signed("an old leg's own leaving, applied to its called reserve: a claim of the first class", &b, &w.keys);
    assert_eq!((sho.owed, sho.claims.owed2, co.map(|c| (c.amount1, c.amount2))), (asked, 0, Some((asked, 0))));

    // T29: once anything was paid to a claim, what is counted is of the second class, whatever its legs.
    let paid_before = OLive { s: Reserve { owed: 5 * KAS1, claims: Claims { paid1: KAS1, owed2: 0, paid2: 0 }, ..called.s }, ..called.clone() };
    let (b, shp, cp) = apply_left_called(&w.lib, &paid_before, &old_own, NOTE_LEFT, 0, &w.script(left_script_on(&(&paid_before).s, (&old_own).s.legs.len())), w.payer(&w.f, &ff)).unwrap();
    signed("an old leg's note counted after a claim was paid: of the second class", &b, &w.keys);
    assert_eq!((shp.owed, shp.claims.owed2, cp.map(|c| (c.amount1, c.amount2))), (5 * KAS1, asked, Some((0, asked))));
    let b = apply_left_as_called(&w.lib, &paid_before, &old_own, NOTE_LEFT, 0, &[0], Reserve { owed: 5 * KAS1 + asked, ..paid_before.s.left_class(&old_own.s, NOTE_LEFT, 0, NOTE_MIN).map(|x| Reserve { claims: paid_before.s.claims, ..x.0 }).unwrap() }, 0, Some(Claim { amount1: asked, amount2: 0, ..cp.unwrap() }), &w.script(left_script_on(&(&paid_before).s, (&old_own).s.legs.len())), w.payer(&w.f, &ff));
    assert!(b.is_err() || !accepted(&b.unwrap().0, &w.keys), "a note counted late, of the first class");
}

/// 17.8c, the row's gate: a leg enters only where what its reserve holds, less what it owes, is at least the upper
/// requirement of the leg's row with the leg, at the leg's own entry (8.63 % of a leg alone, with these terms; 7.75 %
/// before the upper rate on the gross of docs 17.8f); or
/// where the row is asked no more with the leg than without it. An owner's leg of any size is paid for first.
#[test]
fn a_leg_enters_only_where_its_reserve_holds_its_rows_requirement_or_the_row_is_asked_no_more() {
    let w = world();
    let base = seeded(&w);
    let f = [fund(xk(&w.w), 33)];
    let enter = w.script("KpfBackedOpenLeg");
    let holding = |held: i64, ledger: Reserve| OLive { s: Reserve { held, ..ledger }, value: (held + RESERVE_CARRIER) as u64, ..base.clone() };
    // (The rates: the maintenance rate and the tolerance on the net; on the gross, the upper rate of docs 17.8f: half
    // of the lower rates on the gross and on the net together, the tolerance more than the lower rate on the gross at
    // the least. It was the lower rate on the gross and the tolerance.)
    let t = w.terms();
    let (rn, rg) = (t.mmr_bps + t.g_bps, kpf_protocol::reserve::gross_rate_up(&t));
    let need = |net: i64, gross: i64| (net * 10 * KAS1 * rn + 9_999) / 10_000 + (gross * 10 * KAS1 * rg + 9_999) / 10_000;
    // An entry as the script is shown it, on a reserve that holds `held`: taken, or refused, at the engine. (Stated
    // past the model where the model refuses: the reserve after is the one a reserve that holds enough would write.)
    let entry = |what: &str, held: i64, ledger: Reserve, leg: XLeg, r: usize| -> bool {
        let reserve = holding(held, ledger);
        let pos = cov(&w, &reserve, &[], 2_000 * KAS1);
        let (st, said, _, _) = pos.s.c_enter(leg, 0, r as i64, &[], T0, pos.value as i64).unwrap();
        let rich = Reserve { held: i64::MAX / 4, ..reserve.s }.entered(&leg, r, T0).expect("a reserve that holds enough takes the leg");
        let next = Reserve { held, ..rich };
        let model = reserve.s.entered(&leg, r, T0);
        assert_eq!(model.as_ref().ok(), model.is_ok().then_some(&next), "{what}: the model's reserve after");
        let b = open_leg_state_as(&w.lib, &pos, &reserve, &enter, SEED, w.markets[0].committee_id, &st, &said, &next, w.payer(&w.w, &f)).unwrap();
        let taken = accepted(&b, &w.keys);
        assert_eq!(taken, model.is_ok(), "{what}: the engine and the model");
        assert_eq!(open_leg_state(&w.lib, &pos, &reserve, &enter, SEED, raw(w.markets[0].committee_id, leg), 0, &[], T0, w.payer(&w.w, &f)).is_ok(), taken, "{what}: the builder");
        taken
    };
    // A row of its own: a leg of n units at 10 asks 8.63 % of 10 n KAS of what the reserve holds (7.75 % before docs
    // 17.8f).
    assert_eq!((rn + rg, need(100, 100)), (863, 863 * KAS1 / 10));
    assert!(entry("a leg its reserve holds the requirement of", 100 * KAS1, base.s, fleg(&w, 0, 100, LONG, P10), 0));
    assert!(entry("held to the sompi", need(100, 100), base.s, fleg(&w, 0, 100, LONG, P10), 0));
    assert!(!entry("a sompi less held", need(100, 100) - 1, base.s, fleg(&w, 0, 100, LONG, P10), 0));
    assert!(!entry("a leg of 1,000 units into a reserve of 20 KAS", 20 * KAS1, base.s, fleg(&w, 0, 1_000, LONG, P10 * 13 / 10), 0));
    // (The leg asks 1,121.9 KAS: 8.63 % of 13,000. The reserve was paid up with 1,100 where it asked 1,007.5.)
    assert!(entry("the same, its reserve paid up", 1_200 * KAS1, base.s, fleg(&w, 0, 1_000, LONG, P10 * 13 / 10), 0));
    // What the reserve owes is not what it holds for a new leg.
    let owing = Reserve { owed: 30 * KAS1, ..base.s };
    assert!(!entry("a reserve that owes: what it holds less what it owes", need(100, 100) + 30 * KAS1 - 1, owing, fleg(&w, 0, 100, LONG, P10), 0));
    assert!(entry("a reserve that owes, and holds that much more", need(100, 100) + 30 * KAS1, owing, fleg(&w, 0, 100, LONG, P10), 0));
    // A leg that sets its row off is not refused, whatever the reserve holds: users long 200 units (the row asks
    // 172.6 KAS); a short of 100 units brings it to 148.9. (155 and 122.5 before docs 17.8f.)
    let long200 = base.s.booked(&fleg(&w, 0, 200, LONG, P10)).unwrap();
    assert_eq!((need(200, 200), need(100, 300)), (1_726 * KAS1 / 10, 1_489 * KAS1 / 10));
    assert!(entry("a short that sets the row off, into a reserve of 1 KAS", KAS1, long200, fleg(&w, 0, 100, SHORT, P10), 0));
    assert!(!entry("a long more on a row the reserve does not hold the requirement of", KAS1, long200, fleg(&w, 0, 1, LONG, P10), 0));
    // (A short that turns the row and asks more than it did is held to what the reserve holds.)
    assert!(need(200, 600) > need(200, 200));
    assert!(!entry("a short that turns the row, into a reserve of 1 KAS", KAS1, long200, fleg(&w, 0, 400, SHORT, P10), 0));
    assert!(entry("the same, held", need(200, 600), long200, fleg(&w, 0, 400, SHORT, P10), 0));
    // Another row's legs are not counted: the gate is of the leg's own row.
    assert!(entry("a leg in a second row, the first row's requirement not counted", need(50, 50), long200, fleg(&w, 1, 50, LONG, P10), 1));
}

/// 17.8e: what only a called reserve needs is in scripts of its own. A note is applied to a reserve that is not called
/// by `KpfResApplyLeft` (of several legs: `KpfResApplyLeftMany`; of a mark: `KpfResApplyMark`), which carry nothing of the classes of
/// claims; to a called reserve by their twins `KpfResApplyLeftCalled`, `KpfResApplyLeftManyCalled`, `KpfResApplyMarkCalled`. Each holds its reserve to
/// its state: the same transaction with the other of the pair is refused, both ways.
#[test]
fn a_note_is_applied_by_the_script_of_its_reserves_state_and_not_by_its_twin() {
    use kpf_protocol::reserve::MarkNote;
    let w = world();
    let base = bare(&w);
    let f = [fund(xk(&w.f), 61)];
    let (l0, l1) = (fleg(&w, 0, 2, LONG, P10), fleg(&w, 1, 3, SHORT, P10));
    let ledger = base.s.booked(&l0).unwrap().booked(&l1).unwrap();
    for called in [0i64, 6_400] {
        let reserve = OLive { s: Reserve { called, ..ledger }, ..base.clone() };
        let (own, twin) = if called == 0 { ("", "Called") } else { ("Called", "") };
        // A note of one leg, and of two.
        for legs in [vec![l0], vec![l0, l1]] {
            let note = left_note(&reserve, &Left { sid: reserve.s.sid, legs: entered(&legs, 0), key: xk(&w.w), asked: KAS1 }, 0);
            let name = if legs.len() == 1 { "KpfResApplyLeft" } else { "KpfResApplyLeftMany" };
            assert_eq!(left_script_on(&reserve.s, legs.len()), format!("{name}{own}"));
            let (b, _, _) = apply_left_called(&w.lib, &reserve, &note, kpf_protocol::reserve::NOTE_LEFT, 0, &w.script(&format!("{name}{own}")), w.payer(&w.f, &f)).unwrap();
            assert!(accepted(&b, &w.keys), "called {called}: a note of {} applied by {name}{own}", legs.len());
            let (b, _, _) = apply_left_called(&w.lib, &reserve, &note, kpf_protocol::reserve::NOTE_LEFT, 0, &w.script(&format!("{name}{twin}")), w.payer(&w.f, &f)).unwrap();
            assert!(!accepted(&b, &w.keys), "called {called}: a note of {} applied by the twin {name}{twin}", legs.len());
            // (And a script of another number of legs is no copy of either: the builder refuses it.)
            let other = if legs.len() == 1 { "KpfResApplyLeftMany" } else { "KpfResApplyLeft" };
            assert!(apply_left_called(&w.lib, &reserve, &note, kpf_protocol::reserve::NOTE_LEFT, 0, &w.script(other), w.payer(&w.f, &f)).is_err());
        }
        // A note of a mark.
        let mark = OLive { s: MarkNote { sid: reserve.s.sid, leg: entered(&[l0], 0)[0], entry: P10 * 11 / 10, key: xk(&w.w), asked: 2 * KAS1 }, value: NOTE_MIN as u64, id: reserve.id, op: op(62), daa: 6_300 };
        assert_eq!(mark_script_on(&reserve.s), format!("KpfResApplyMark{own}"));
        if let Ok((b, _, _)) = apply_mark_called(&w.lib, &reserve, &mark, &w.script(&format!("KpfResApplyMark{own}")), w.payer(&w.f, &f)) {
            assert!(accepted(&b, &w.keys), "called {called}: a mark's note applied by KpfResApplyMark{own}");
            let (b, _, _) = apply_mark_called(&w.lib, &reserve, &mark, &w.script(&format!("KpfResApplyMark{twin}")), w.payer(&w.f, &f)).unwrap();
            assert!(!accepted(&b, &w.keys), "called {called}: a mark's note applied by the twin");
        } else {
            panic!("the mark's note is the rule's");
        }
    }
}

/// S1 (review T7), in numbers (the model the rate was chosen by: the third of its three is the rule since docs
/// 17.8f, `reserve::gross_rate_up`): a leaving raises its row's requirement and nothing asks the
/// reserve to hold it. A reserve that holds exactly its upper requirement (what a withdrawal and an entry's gate leave it),
/// after any of its legs leave at the same prices: is it below its lower level, where a call is due at once? The
/// requirement is a rate on the worth of the net units and a rate on the worth of the gross (docs 12); the lower
/// level's are the maintenance rate less the tolerance, and half the maintenance rate less three tolerances.
/// For three upper rates on the gross: today's (the lower one and a tolerance), half the upper rate on the net
/// (what review T7 and I proposed first), and half the two lower rates together.
#[test]
fn s1_what_a_reserve_that_held_its_upper_requirement_holds_after_legs_leave() {
    let (mmr, g) = (500i64, 50i64);
    let (rn_up, rn_lo, rg_lo) = (mmr + g, mmr - g, (mmr - 3 * g) / 2);
    let need = |net: i64, gross: i64, rn: i64, rg: i64| (net.abs() * rn + gross * rg + 9_999) / 10_000;
    let mut r = Rng(0x51);
    let mut table = vec![];
    for (what, rg_up) in [("today: the lower rate and a tolerance", rg_lo + g), ("half the upper rate on the net", rn_up / 2), ("half the two lower rates together", (rn_lo + rg_lo + 1) / 2)] {
        // (Worth in KAS of the longs and of the shorts of each of up to four rows; the reserve holds its upper
        // requirement; then every short, or every long, or a part, leaves.)
        let (mut worst, mut below, mut cases) = (0i64, 0, 0);
        for _ in 0..20_000 {
            let rows: Vec<(i64, i64)> = (0..r.range(1, 4)).map(|_| (r.range(0, 1_000_000), r.range(0, 1_000_000))).collect();
            let held: i64 = rows.iter().map(|(l, s)| need(l - s, l + s, rn_up, rg_up)).sum();
            let left: Vec<(i64, i64)> = rows.iter().map(|(l, s)| match r.range(0, 3) { 0 => (*l, 0), 1 => (0, *s), 2 => (*l, r.range(0, *s)), _ => (r.range(0, *l), *s) }).collect();
            let lower: i64 = left.iter().map(|(l, s)| need(l - s, l + s, rn_lo, rg_lo)).sum();
            cases += 1;
            if held < lower {
                below += 1;
                // (How far below, in parts in ten thousand of the larger side that stays.)
                let side: i64 = left.iter().map(|x: &(i64, i64)| x.0.max(x.1)).sum::<i64>().max(1);
                worst = worst.max((lower - held) * 10_000 / side);
            }
        }
        // What it costs: the upper requirement of a row set off whole, and of a one-sided row, in parts in ten
        // thousand of one side.
        let (hedged, one) = (need(0, 2_000_000, rn_up, rg_up) / 100, need(1_000_000, 1_000_000, rn_up, rg_up) / 100);
        println!("S1, {what} ({rg_up} bps on the gross): below the lower level after legs left in {below} of {cases}, by {worst} bps of the side that stays at the most; a row set off is asked {hedged} bps of one side, a one-sided row {one}");
        table.push((rg_up, below, worst, hedged, one));
    }
    // Today's rate and the first proposal leave a reserve below its lower level; half the two lower rates together
    // never does: a row set off holds what its larger side alone is asked at the lower level.
    assert!(table[0].1 > 0 && table[1].1 > 0 && table[2].1 == 0, "{table:?}");
    assert_eq!((table[0].0, table[1].0, table[2].0), (225, 275, 313));
    assert_eq!((table[0].3, table[1].3, table[2].3), (450, 550, 626));
    assert_eq!((table[0].4, table[1].4, table[2].4), (775, 825, 863));
}

/// Docs 17.4, 17.8h (stage 1): what a reserve-backed position is asked is what its legs can lose by a move of the rate, the
/// legs of one market that stand next to one another counted together. At the engine: a hedge is asked what each
/// of its legs lost alone and nothing more; the two with another market's leg between them are asked as two; two
/// prices in a group, a leg before that is not the leg before, and a head that is not the position's are answered
/// wrong or not at all; a leg that lost leaves where what stays is at the level of an entry; and a step is due by
/// one price a group.
#[test]
fn legs_of_one_market_next_to_one_another_are_asked_what_they_can_lose_together() {
    use kpf_protocol::backed::{c_row_judged_of, CSaid, KIND_C_LEG_CLOSE, KIND_C_LIQUIDATE, KIND_C_WITHDRAW};
    use kpf_protocol::backed_row::{crow_after, CHead, Part};
    use kpf_protocol::state::SHORT;
    let w = world();
    let reserve = bare(&w);
    let (long, short, other) = (fleg(&w, 0, 10, LONG, P10), fleg(&w, 0, 10, SHORT, P10), fleg(&w, 1, 5, LONG, P10));
    let fw = [fund(xk(&w.w), 33)];
    let state = |pos: &OLive<Position>, kind: i64, amount: i64, skip: i64, a: &[i64]| backed_state(&w.lib, pos, &w.script("KpfStmtState"), kind, amount, skip, a, T0, xk(&w.w), w.payer(&w.w, &fw));

    // A hedge at 11: the short lost 10, the long gained 10; each is worth 110. It is asked the 10 and a note's
    // least (where the rate on what the two are worth asked 12.1 more).
    let pair = cov(&w, &reserve, &[long, short], 100 * KAS1);
    let a = [P10 * 11 / 10; 2];
    let keep = 10 * KAS1 + NOTE_MIN;
    let max = 100 * KAS1 - keep;
    assert!(state(&pair, KIND_C_WITHDRAW, max + 1, 0, &a).is_err(), "a sompi more");
    let (live, s, o, _) = c_applied(&w, "a withdrawal from a hedge", &pair, KIND_C_WITHDRAW, max, 0, &a, &w.w);
    assert_eq!((o.after.clone().unwrap().a_margin, s.head, s.said().len()), (keep, pair.s.c_head(), 80 + 2 * 256));
    assert_eq!((s.rows[0].closed(), s.rows[1].closed(), s.rows[1].ls, s.rows[1].w), (Some((605 * KAS1 / 100, 605 * KAS1 / 100)), Some((0, 0)), 10 * KAS1, 220 * KAS1));
    end_answered(&w, "a withdrawal from a hedge", &pair, &live, &s, true);
    // The two rows are right, each shown its leg (the second, the leg before as well).
    let row_script = w.script("KpfBackedAnswerRow");
    for (at, prev, before, leg) in [(1i64, [0u8; 32], None, long), (3, s.rows[0].g, Some(&long), short)] {
        let (b, right) = backed_answer_row(&w.lib, &w.pointed(&live, at), &s, at, &prev, before, &leg, &row_script, xk(&w.f), w.payer(&w.w, &fw), None).unwrap();
        assert!(right);
        signed(&format!("a hedge's row {at} answered right"), &b, &w.keys);
    }
    // The second row shown another leg before, or none: answered by neither verdict (the leg before is asked).
    assert!(backed_answer_row(&w.lib, &w.pointed(&live, 3), &s, 3, &s.rows[0].g, Some(&other), &short, &row_script, xk(&w.f), w.payer(&w.w, &fw), None).is_err());
    for (lb, v) in [(Some(&other), true), (Some(&other), false), (None, true), (None, false)] {
        let (b, _) = backed_answer_row(&w.lib, &w.pointed(&live, 3), &s, 3, &s.rows[0].g, lb, &short, &row_script, xk(&w.f), w.payer(&w.w, &fw), Some(v)).unwrap();
        assert!(!accepted(&b, &w.keys), "a row answered {v} with a leg before that does not open the row before's chain");
    }

    // Two prices in one group: the model writes no such trace. Stated all the same (the second row as if its leg
    // began a group of its own, a sompi higher), its second row is wrong.
    assert!(pair.s.c_trace(&[a[0], a[0] + 1], 0).is_none() && state(&pair, KIND_C_WITHDRAW, KAS1, 0, &[a[0], a[0] + 1]).is_err());
    let second = crow_after(KIND_C_WITHDRAW, &s.head, 0, 0, &s.rows[0], None, &short, a[0] + 1, a[0] + 1, Part::Stays).unwrap().unwrap();
    let two = CSaid { rows: vec![s.rows[0], second], ..s.clone() };
    assert_eq!(c_row_judged_of(KIND_C_WITHDRAW, &two.rows[0].g, Some(&long), &short, &two.rows[0], &two.rows[1], 2, &two), Some(false));
    let lv = pos_stated(&w, &pair, &Statement { arg: two.arg(), ..live.s }, &two.said());
    let (b, right) = backed_answer_row(&w.lib, &w.pointed(&lv, 3), &two, 3, &two.rows[0].g, Some(&long), &short, &row_script, xk(&w.f), w.payer(&w.w, &fw), None).unwrap();
    assert!(!right);
    signed("two prices in one group: the second row answered wrong", &b, &w.keys);
    let (b, _) = backed_answer_row(&w.lib, &w.pointed(&lv, 3), &two, 3, &two.rows[0].g, Some(&long), &short, &row_script, xk(&w.f), w.payer(&w.w, &fw), Some(true)).unwrap();
    assert!(!accepted(&b, &w.keys), "two prices in one group, answered right");

    // A head that is not the position's: the rows are right as it has them, and the end is wrong. (T a block more;
    // and a rate a point less, with the rows it makes.)
    let late = CSaid { head: CHead { t: s.head.t + 1, ..s.head }, ..s.clone() };
    end_answered(&w, "a head of another T", &pair, &pos_stated(&w, &pair, &Statement { arg: late.arg(), ..live.s }, &late.said()), &late, false);
    let less = CHead { rate: s.head.rate - 1, ..s.head };
    let rows = kpf_protocol::backed_row::ctrace(KIND_C_WITHDRAW, &less, 0, &pair.s.legs, &a, &a, |_| Part::Stays).unwrap();
    let low = CSaid { head: less, rows, ..s.clone() };
    assert_eq!(c_row_judged_of(KIND_C_WITHDRAW, &[0; 32], None, &long, &kpf_protocol::backed_row::CRow::ZERO, &low.rows[0], 1, &low), Some(true), "a row is right by the head its statement says");
    end_answered(&w, "a head of a rate a point less", &pair, &pos_stated(&w, &pair, &Statement { arg: low.arg(), ..live.s }, &low.said()), &low, false);

    // The same two legs with another market's leg between them are not counted together: asked 6.05 each, 2.75
    // for the leg between, and what the short lost.
    let apart = cov(&w, &reserve, &[long, other, short], 100 * KAS1);
    let a3 = [P10 * 11 / 10, P10, P10 * 11 / 10];
    let keep3 = 2 * 605 * KAS1 / 100 + 275 * KAS1 / 100 + 10 * KAS1 + NOTE_MIN;
    assert!(state(&apart, KIND_C_WITHDRAW, 100 * KAS1 - keep3 + 1, 0, &a3).is_err());
    let (_, _, o, _) = c_applied(&w, "a withdrawal from two legs of one market that are apart", &apart, KIND_C_WITHDRAW, 100 * KAS1 - keep3, 0, &a3, &w.w);
    assert_eq!(o.after.unwrap().a_margin, keep3);

    // A leg that lost leaves by its user's statement where the coins pay it and what stays is at the level of an
    // entry (N65). A short of market 0 that lost 10 at 11 and a long of market 1 that lost 5 at 9: without the
    // short the position is asked 2.475 of the long's 45, and has lost 5 more.
    let legs = [short, other];
    let prices = [P10 * 11 / 10, P10 * 9 / 10];
    let need = 15 * KAS1 + 2_475 * KAS1 / 1_000 + NOTE_MIN;
    assert!(need - NOTE_MIN - 10 * KAS1 > 0, "the coins pay the leg in both cases");
    assert!(state(&cov(&w, &reserve, &legs, need - 1), KIND_C_LEG_CLOSE, 0, 1, &prices).is_err(), "what stays would be under");
    let (lv, s8, o, _) = c_applied(&w, "a leg that lost leaves, what stays at the level of an entry", &cov(&w, &reserve, &legs, need), KIND_C_LEG_CLOSE, 0, 1, &prices, &w.w);
    assert_eq!((o.after.clone().unwrap().legs, o.after.unwrap().a_margin, o.note.unwrap().asked), (vec![other], need - 10 * KAS1, -10 * KAS1));
    end_answered(&w, "a leg that lost leaves", &cov(&w, &reserve, &legs, need), &lv, &s8, true);

    // Review T14, O1. The committee says 10 throughout; a long of 10 entered at 9.95 and a short of 10 next to it
    // at 10.05, each within the tolerance of its own statement: at 10 they have gained 1 KAS together by the prices
    // alone, and are asked nothing. Every leg leaves by its user's statement: the band is the entries' part, the
    // tolerance of the 200 they are worth (1 KAS), and nothing of the net: nothing is asked of the reserve. (By the
    // band of the net alone the KAS was paid.) A sompi more gained, and it is asked.
    let entered = [fleg(&w, 0, 10, LONG, P10 * 995 / 1_000), fleg(&w, 0, 10, SHORT, P10 * 1_005 / 1_000)];
    let hedge = cov(&w, &reserve, &entered, 10 * KAS1);
    let (lv, s_all, o, _) = c_applied(&w, "every leg of a hedge entered at two prices leaves", &hedge, KIND_C_LEG_CLOSE, 0, kpf_protocol::backed::ALL, &[P10; 2], &w.w);
    assert_eq!((s_all.rows[1].gain, s_all.rows[1].closed(), o.note.clone().unwrap().asked, o.after.is_none()), (KAS1, Some((0, 0)), 0, true));
    end_answered(&w, "every leg of a hedge entered at two prices leaves", &hedge, &lv, &s_all, true);
    let wider = [fleg(&w, 0, 10, LONG, P10 * 995 / 1_000 - 1), entered[1]];
    let (_, _, o) = cov(&w, &reserve, &wider, 10 * KAS1).s.c_state(KIND_C_LEG_CLOSE, 0, kpf_protocol::backed::ALL, &[P10; 2], T0, 10 * KAS1, xk(&w.w)).unwrap();
    assert_eq!(o.note.unwrap().asked, 10);

    // A step is due by one price a group. The hedge with a KAS above a note's least loses nothing at any price:
    // it is not due (by the lower rate on what its legs are worth it was, with 220 KAS of them). A long alone that
    // lost 5 at 9.5, with 9: due by the price a lower rate below, which its row says.
    assert!(backed_state(&w.lib, &cov(&w, &reserve, &[long, short], NOTE_MIN + KAS1), &w.script("KpfStmtState"), KIND_C_LIQUIDATE, 0, 1, &a, T0, xk(&w.c), w.payer(&w.c, &fw)).is_err(), "a hedge is not due");
    let alone = cov(&w, &reserve, &[long], NOTE_MIN + 9 * KAS1);
    let (lv, s9, o, _) = c_applied(&w, "a step due by one price", &alone, KIND_C_LIQUIDATE, 0, 1, &[P10 * 95 / 100], &w.c);
    let dq = P10 * 95 / 100 * 450 / 10_000;
    assert_eq!((s9.rows[0].a, s9.rows[0].q, s9.rows[0].m, s9.rows[0].gain), (P10 * 95 / 100, P10 * 95 / 100 - dq, -10 * dq, -5 * KAS1));
    assert_eq!(o.note.unwrap().asked, -5 * KAS1);
    end_answered(&w, "a step due by one price", &alone, &lv, &s9, true);
    // Stated at a price further than the lower rate, or at the row's own (where the position is not under): wrong.
    for (what, q) in [("a step's price beyond the lower rate", P10 * 95 / 100 - dq - 1), ("a step's price that does not show it due", P10 * 95 / 100)] {
        let bent = match crow_after(KIND_C_LIQUIDATE, &s9.head, 0, 0, &kpf_protocol::backed_row::CRow::ZERO, None, &alone.s.legs[0], P10 * 95 / 100, q, Part::Leaves).unwrap() {
            Some(row) => CSaid { rows: vec![row], ..s9.clone() },
            // (No right row at that price: the row of the rule's with the price put in.)
            None => CSaid { rows: vec![kpf_protocol::backed_row::CRow { q, ..s9.rows[0] }], ..s9.clone() },
        };
        let lv = pos_stated(&w, &alone, &Statement { arg: bent.arg(), ..lv.s }, &bent.said());
        assert!(alone.s.c_wrong_point(KIND_C_LIQUIDATE, &bent, &lv.s.stater_key, &lv.s.outs, alone.value as i64, T0, &[P10 * 95 / 100]).is_some(), "{what}");
        let judged = c_row_judged_of(KIND_C_LIQUIDATE, &[0; 32], None, &alone.s.legs[0], &kpf_protocol::backed_row::CRow::ZERO, &bent.rows[0], 1, &bent).unwrap();
        if judged {
            end_answered(&w, what, &alone, &lv, &bent, false);
        } else {
            let (b, right) = backed_answer_row(&w.lib, &w.pointed(&lv, 1), &bent, 1, &[0; 32], None, &alone.s.legs[0], &row_script, xk(&w.f), w.payer(&w.w, &fw), None).unwrap();
            assert!(!right, "{what}");
            signed(&format!("{what}: its row answered wrong"), &b, &w.keys);
        }
    }
}

/// An option leg of market `i` in a reserve-backed position (docs 17.2, 17.8i): `way` 3 a call held, 4 a call written, 5 a
/// put held, 6 a put written; its 32 bytes say the time it entered, its day, its strike and its premium a unit.
fn oleg(w: &World, i: usize, way: i64, units: i64, strike: i64, entry: i64, day: i64, premium: i64) -> XLeg {
    XLeg { dir: way, committee: kpf_protocol::backed::leg_more(6_000, day, strike, premium), ..fleg(w, i, units, LONG, entry) }
}

/// Docs 17.8i (the option leg in a position), at the engine. Positions with option legs are made here as objects
/// are (the entry with its premium is 17.8's seventh step). A held option is asked its premium; a covered call
/// what the long loses below and the premium it was paid; an option is named by no leaving; an ended leg has no
/// row; in a step a futures leg leaves from beside a held option whose premium the coins hold (N71), a held
/// option named beside it takes every leg (E13), and a leg that gained does not leave alone where the coins do
/// not hold the premiums that stay (review T14, O3): every leg leaves, in the order loss, premium, fee.
#[test]
fn an_option_leg_is_asked_its_premium_and_what_it_can_lose_with_its_group() {
    use kpf_protocol::backed::{c_row_judged_at, CSaid, ALL, KIND_C_LEG_CLOSE, KIND_C_MARK, KIND_C_LIQUIDATE, KIND_C_WITHDRAW};
    use kpf_protocol::backed_row::CRow;
    let w = world();
    let reserve = bare(&w);
    let fw = [fund(xk(&w.w), 33)];
    let far = T0 + 10_000;
    let state = |pos: &OLive<Position>, kind: i64, amount: i64, skip: i64, a: &[i64]| backed_state(&w.lib, pos, &w.script("KpfStmtState"), kind, amount, skip, a, T0, xk(&w.w), w.payer(&w.w, &fw));
    let row_script = w.script("KpfBackedAnswerRow");

    // A call held alone: 10 units struck at 10, for a premium of half a KAS a unit. Asked its premium, at any
    // price (its line of nothing loses what it is worth exercised: nothing); and a note's least.
    let call = oleg(&w, 0, 3, 10, P10, P10, far, KAS1 / 2);
    let alone = cov(&w, &reserve, &[call], 20 * KAS1);
    let keep = 5 * KAS1 + NOTE_MIN;
    assert!(state(&alone, KIND_C_WITHDRAW, 20 * KAS1 - keep + 1, 0, &[P10]).is_err());
    let (live, s, o, _) = c_applied(&w, "a withdrawal beside a held call", &alone, KIND_C_WITHDRAW, 20 * KAS1 - keep, 0, &[P10], &w.w);
    assert_eq!((o.after.unwrap().a_margin, s.rows[0].pa, s.rows[0].ps, s.rows[0].closed(), s.rows[0].w, s.rows[0].ns), (keep, 5 * KAS1, 5 * KAS1, Some((0, 0)), 0, 0));
    end_answered(&w, "a withdrawal beside a held call", &alone, &live, &s, true);
    let (b, right) = backed_answer_row(&w.lib, &w.pointed(&live, 1), &s, 1, &[0; 32], None, &call, &row_script, xk(&w.f), w.payer(&w.w, &fw), None).unwrap();
    assert!(right);
    signed("a held call's row answered right", &b, &w.keys);
    // Each number of its row that an option leg writes, a sompi off: the row is wrong, and answered so.
    let mut bent_n = 0;
    for k in 0..7 {
        let mut r = s.rows[0];
        *[&mut r.pa, &mut r.ps, &mut r.po, &mut r.ns, &mut r.ba, &mut r.ddb, &mut r.dub][k] += 1;
        let bent = CSaid { rows: vec![r], ..s.clone() };
        assert_eq!(c_row_judged_at(KIND_C_WITHDRAW, T0, &[0; 32], None, &call, &CRow::ZERO, &r, 1, &bent), Some(false));
        let lv = pos_stated(&w, &alone, &Statement { arg: bent.arg(), ..live.s }, &bent.said());
        let (b, right) = backed_answer_row(&w.lib, &w.pointed(&lv, 1), &bent, 1, &[0; 32], None, &call, &row_script, xk(&w.f), w.payer(&w.w, &fw), None).unwrap();
        assert!(!right);
        signed(&format!("a held call's row with its number {k} a sompi off, answered wrong"), &b, &w.keys);
        let (b, _) = backed_answer_row(&w.lib, &w.pointed(&lv, 1), &bent, 1, &[0; 32], None, &call, &row_script, xk(&w.f), w.payer(&w.w, &fw), Some(true)).unwrap();
        assert!(!accepted(&b, &w.keys));
        bent_n += 1;
    }
    assert_eq!(bent_n, 7);
    // No leaving and no mark names an option; and an ended leg has no row: nothing is stated on its position.
    assert!(state(&alone, KIND_C_LEG_CLOSE, 0, 1, &[P10]).is_err() && state(&alone, KIND_C_LEG_CLOSE, 0, ALL, &[P10]).is_err() && state(&alone, KIND_C_MARK, P10, 1, &[P10 * 12 / 10]).is_err());
    let ended = cov(&w, &reserve, &[oleg(&w, 0, 3, 10, P10, P10, T0, KAS1 / 2)], 20 * KAS1);
    assert!(state(&ended, KIND_C_WITHDRAW, KAS1, 0, &[P10]).is_err() && cov(&w, &reserve, &[oleg(&w, 0, 3, 10, P10, P10, T0 + 1, KAS1 / 2)], 20 * KAS1).s.c_state(KIND_C_WITHDRAW, KAS1, 0, &[P10], T0, 20 * KAS1, xk(&w.w)).is_ok());

    // A covered call: a long of 10 and a call written on 10 at 11, for a premium of 0.2 a unit that the owner put
    // in the position. Asked what the long loses below (5.5 % of 100), nothing more above, and the 2 KAS of the
    // premium (never margin for the long). By the rate on what the two are worth it was 11 and the premium.
    let long = fleg(&w, 0, 10, LONG, P10);
    let written = oleg(&w, 0, 4, 10, P10 * 11 / 10, P10, far, KAS1 / 5);
    let backed = cov(&w, &reserve, &[long, written], 30 * KAS1);
    let keep = 55 * KAS1 / 10 + 2 * KAS1 + NOTE_MIN;
    assert!(state(&backed, KIND_C_WITHDRAW, 30 * KAS1 - keep + 1, 0, &[P10; 2]).is_err());
    let (live, s, _, _) = c_applied(&w, "a withdrawal from a covered call", &backed, KIND_C_WITHDRAW, 30 * KAS1 - keep, 0, &[P10; 2], &w.w);
    assert_eq!((s.rows[1].closed().unwrap().0, s.rows[1].pa, s.rows[1].ns, s.rows[1].w), (55 * KAS1 / 10, 2 * KAS1, 2, 100 * KAS1));
    end_answered(&w, "a withdrawal from a covered call", &backed, &live, &s, true);
    let (b, right) = backed_answer_row(&w.lib, &w.pointed(&live, 3), &s, 3, &s.rows[0].g, Some(&long), &written, &row_script, xk(&w.f), w.payer(&w.w, &fw), None).unwrap();
    assert!(right);
    signed("a written call's row, next to its long, answered right", &b, &w.keys);
    // The long leaves by its user's statement only where the call alone stands: asked what it loses above.
    // (A call written at the money: alone it is asked what it loses above, 5.5, and its premium of 2.)
    let at_money = oleg(&w, 0, 4, 10, P10, P10, far, KAS1 / 5);
    assert!(state(&cov(&w, &reserve, &[long, at_money], NOTE_MIN + 75 * KAS1 / 10 - 1), KIND_C_LEG_CLOSE, 0, 1, &[P10; 2]).is_err());
    assert!(state(&cov(&w, &reserve, &[long, at_money], NOTE_MIN + 75 * KAS1 / 10), KIND_C_LEG_CLOSE, 0, 1, &[P10; 2]).is_ok());

    // A step. A long of 10 from 10 beside a call held at 11 for a premium of 5 KAS, at 9.5: the long lost 5. With
    // coins of 12 the position is due (after a move of the lower rate it has less than its premium). The long is
    // named: it leaves alone, for the fee of its worth; the held call goes on, its premium in the coins (N71).
    let held = oleg(&w, 0, 3, 10, P10 * 11 / 10, P10, far, KAS1 / 2);
    let low = [P10 * 95 / 100; 2];
    let due = cov(&w, &reserve, &[long, held], NOTE_MIN + 12 * KAS1);
    let (lv, s9, o, _) = c_applied(&w, "a step: a long leaves from beside a held call", &due, KIND_C_LIQUIDATE, 0, 1, &low, &w.c);
    let after = o.after.clone().unwrap();
    let fee = 475 * KAS1 / 1_000;
    assert_eq!((after.legs.clone(), after.a_margin, s9.amount, o.note.clone().unwrap().asked), (vec![held], NOTE_MIN + 12 * KAS1 - 5 * KAS1 - fee, fee, -5 * KAS1));
    end_answered(&w, "a step: a long leaves from beside a held call", &due, &lv, &s9, true);
    assert!(after.c_state(KIND_C_LIQUIDATE, 0, 1, &low[..1], T0, after.a_margin, xk(&w.c)).is_err(), "the held call alone, its premium in the coins, is not due");
    // The held call named, the long staying: a held option is named alone only beside held options: every leg
    // leaves. The coins pay the 5 the long lost, then the call's premium of 5, then the fee of what was asked
    // (5.225 and the premium, by the fee's rate over the rate).
    let (lv, s9, o, _) = c_applied(&w, "a step: a held call named beside a long takes every leg", &due, KIND_C_LIQUIDATE, 0, 2, &low, &w.c);
    let fee_all = (5_225 * KAS1 / 1_000 + 5 * KAS1) * 50 / 550;
    assert_eq!((o.after.is_none(), s9.rows[1].ns, s9.amount, o.note.clone().unwrap().asked, o.paid), (true, 256 + 1, fee_all, -10 * KAS1, NOTE_MIN + 2 * KAS1 - fee_all));
    end_answered(&w, "a step: a held call named beside a long takes every leg", &due, &lv, &s9, true);

    // Review T14, O3. A long of 10 from 10 that gained 5 at 10.5, beside a call held at 12 for a premium of 10 KAS;
    // coins 6.1: the premium stands on what the long gained, and the position is due. The long named: it gained,
    // no leg that stays has lost, and the position would lack less without it; but the coins do not hold the
    // premium that stays: every leg leaves. What the legs gained beyond the band (3.95 of the 5) is set against
    // the premium, the coins pay 6.05 more of it: the reserve has the 10; the fee is what is left, 0.05.
    let dear = oleg(&w, 0, 3, 10, P10 * 12 / 10, P10, far, KAS1);
    let up = [P10 * 105 / 100; 2];
    let o3 = cov(&w, &reserve, &[long, dear], NOTE_MIN + 61 * KAS1 / 10);
    let (lv, s9, o, _) = c_applied(&w, "a step: a leg that gained beside a premium the coins do not hold", &o3, KIND_C_LIQUIDATE, 0, 1, &up, &w.c);
    let band = s9.rows[1].band().unwrap();
    assert_eq!((band, s9.rows[1].gain, s9.rows[1].po), (105 * KAS1 / 100, 5 * KAS1, 10 * KAS1));
    assert_eq!((o.after.is_none(), o.note.clone().unwrap().asked, s9.amount, o.paid), (true, -605 * KAS1 / 100, 5 * KAS1 / 100, NOTE_MIN));
    end_answered(&w, "a step: a leg that gained beside a premium the coins do not hold", &o3, &lv, &s9, true);
    // With coins that hold the premium the position is not due.
    assert!(cov(&w, &reserve, &[long, dear], NOTE_MIN + 10 * KAS1).s.c_state(KIND_C_LIQUIDATE, 0, 1, &up, T0, NOTE_MIN + 10 * KAS1, xk(&w.c)).is_err());

    // A put held against a long. Far from its day the user's statement counts it along its line of being
    // exercised: the two are asked nothing but the premium. Within T of its day it is counted only where it
    // loses: the long is asked whole.
    let t = alone.s.c_head().t;
    let put = |day: i64| oleg(&w, 0, 5, 10, P10, P10, day, KAS1 / 10);
    let asked = |day: i64| {
        let x = cov(&w, &reserve, &[long, put(day)], 30 * KAS1);
        let (_, s, _) = x.s.c_state(KIND_C_WITHDRAW, KAS1, 0, &[P10; 2], T0, 30 * KAS1, xk(&w.w)).unwrap();
        (s.rows[1].closed().unwrap().0, s.head.lines)
    };
    assert_eq!((asked(far), asked(T0 + t + 1), asked(T0 + t)), ((0, 0b10), (0, 0b10), (55 * KAS1 / 10, 0)));
}

// ----------------------------------------------------------------------------------------------------------------
// 17.8j, A2: a reserve's dated rows are listed and taken out (`KpfResPutRowOption`, `KpfResRemoveRowOption`).

/// The owner lists a call of market 0 (the head takes an empty place; the day's leaf is put in with the row), a put
/// of the same day (no second leaf) and a call of another day; takes them out again, a day's leaf last; and the
/// reserve is as it was. Each transaction at the engine; each with one thing changed refused.
#[test]
fn a_dated_row_is_listed_and_taken_out_at_the_engine() {
    use kpf_protocol::ledger::{Ledger, Key, Row, OF_CALLS, OF_PUTS};
    use kpf_protocol::reserve::RowOutBy;
    let w = world();
    let h = w.head(0);
    let (scale, limit, market) = (h.scale, h.price_max, h.key.market);
    let s0 = bare(&w);
    let b0 = Ledger::opened();
    let mut n = 60u8;
    let mut coin = || {
        n += 1;
        [fund(xk(&w.c), n)]
    };
    let call = Key { market, day: 900_000, of: OF_CALLS, strike: P10 };
    let put = Key { of: OF_PUTS, ..call };
    let later = Key { day: 1_800_000, ..call };
    let (rin, rout) = (w.script("KpfResPutRowOption"), w.script("KpfResRemoveRowOption"));
    // Listed: the first row of its day.
    let ff = coin();
    let (b, s1, b1) = put_row_option(&w.lib, &s0, &b0, &rin, call, scale, limit, 2, 1, Some(5), w.payer(&w.c, &ff)).unwrap();
    let sg = signed("a dated row listed with its day's leaf", &b, &w.keys);
    assert_eq!(s1.rows[2], ReserveRow { entered: 2, ..ReserveRow::of(h, 0, 0) });
    let l1 = nth(&sg, 0, s1, 6_200);
    // (Refused: by another key than the owner's; the reserve after as the model has it and no other.)
    let other = OLive { s: Reserve { owner: xk(&w.w), ..s0.s }, ..s0.clone() };
    let fw = [fund(xk(&w.w), 99)];
    assert!(put_row_option(&w.lib, &other, &b0, &rin, call, scale, limit, 2, 1, Some(5), w.payer(&w.w, &fw)).is_ok_and(|(b, _, _)| accepted(&b, &w.keys)), "(control) a reserve of another owner lists its own row");
    for (what, wrong) in [
        ("the count one, not two", Reserve { rows: { let mut r = s1.rows; r[2].entered = 1; r }, ..s1 }),
        ("the root of before", Reserve { root: s0.s.root, ..s1 }),
        ("the head at another scale", Reserve { rows: { let mut r = s1.rows; r[2].scale = scale / 10; r }, ..s1 }),
        ("a unit in the head", Reserve { rows: { let mut r = s1.rows; r[2].gross = 1; r }, ..s1 }),
    ] {
        let mut t = b.clone();
        t.tx.outputs[0].script_public_key = hash_spk(&w.lib, &wrong.hash());
        assert!(!accepted(&t, &w.keys), "{what}");
    }
    // A second row of the day: no second leaf; and a row of another day, with its leaf.
    let ff = coin();
    let (b, s2, b2) = put_row_option(&w.lib, &l1, &b1, &rin, put, scale, limit, 2, 3, None, w.payer(&w.c, &ff)).unwrap();
    let sg = signed("a second row of a day", &b, &w.keys);
    let l2 = nth(&sg, 0, s2, 6_210);
    let ff = coin();
    let (b, s3, b3) = put_row_option(&w.lib, &l2, &b2, &rin, later, scale, limit, 2, 9, Some(10), w.payer(&w.c, &ff)).unwrap();
    let sg = signed("a row of another day", &b, &w.keys);
    let l3 = nth(&sg, 0, s3, 6_220);
    assert_eq!((s3.rows[2].entered, b3.in_order().len()), (5, 6));
    assert!(b3.well_linked() && b3.root() == s3.root);
    // A futures leg enters the head and leaves: the head stands, counting its five leaves.
    assert_eq!(s3.entered(&fleg(&w, 0, 1, LONG, P10), 2, T0).unwrap().rows[2].entered, 5);
    // Taken out. A day's leaf stays while a row of its day stands; a row by anyone only where its day is written or
    // the reserve is called; by its owner at any time.
    let day = Key::day_of(market, 900_000);
    let ff = coin();
    assert!(remove_row_option(&w.lib, &l3, &b3, &rout, &day, RowOutBy::Owner, w.payer(&w.c, &ff)).is_err());
    assert!(remove_row_option(&w.lib, &l3, &b3, &rout, &call, RowOutBy::DayWritten, w.payer(&w.f, &ff)).is_err() && remove_row_option(&w.lib, &l3, &b3, &rout, &call, RowOutBy::Called, w.payer(&w.f, &ff)).is_err());
    let (b, s4, b4) = remove_row_option(&w.lib, &l3, &b3, &rout, &call, RowOutBy::Owner, w.payer(&w.c, &ff)).unwrap();
    let sg = signed("a row taken out by its owner", &b, &w.keys);
    let l4 = nth(&sg, 0, s4, 6_230);
    // (Of a called reserve, and of a written day, by anyone: with the books of each.)
    let called = OLive { s: Reserve { called: 6_000, ..l4.s }, ..l4.clone() };
    let ff2 = [fund(xk(&w.f), 98)];
    let (bc, _, _) = remove_row_option(&w.lib, &called, &b4, &rout, &put, RowOutBy::Called, w.payer(&w.f, &ff2)).unwrap();
    signed("a row of a called reserve taken out by anyone", &bc, &w.keys);
    let mut bw = b4.clone();
    let at = bw.place_of(&day).unwrap();
    bw.leaves[at] = Some(Row { entered: P10, ..bw.leaves[at].unwrap() });
    let written = OLive { s: Reserve { root: bw.root(), ..l4.s }, ..l4.clone() };
    let (bd, _, _) = remove_row_option(&w.lib, &written, &bw, &rout, &put, RowOutBy::DayWritten, w.payer(&w.f, &ff2)).unwrap();
    signed("a row of a written day taken out by anyone", &bd, &w.keys);
    assert!(put_row_option(&w.lib, &written, &bw, &rin, Key { strike: 2 * P10, ..call }, scale, limit, 2, 20, None, w.payer(&w.c, &ff)).is_err(), "a row listed for a written day");
    let ff = coin();
    let (b, s5, b5) = remove_row_option(&w.lib, &l4, &b4, &rout, &put, RowOutBy::Owner, w.payer(&w.c, &ff)).unwrap();
    let sg = signed("the last row of a day taken out", &b, &w.keys);
    let l5 = nth(&sg, 0, s5, 6_240);
    let ff = coin();
    let (b, s6, b6) = remove_row_option(&w.lib, &l5, &b5, &rout, &day, RowOutBy::DayWritten, w.payer(&w.f, &ff2)).unwrap();
    let sg = signed("a day's leaf taken out by anyone", &b, &w.keys);
    let l6 = nth(&sg, 0, s6, 6_250);
    let (b, s7, b7) = remove_row_option(&w.lib, &l6, &b6, &rout, &later, RowOutBy::Owner, w.payer(&w.c, &ff)).unwrap();
    let sg = signed("the other day's row", &b, &w.keys);
    let l7 = nth(&sg, 0, s7, 6_260);
    let ff = coin();
    let (b, s8, b8) = remove_row_option(&w.lib, &l7, &b7, &rout, &Key::day_of(market, 1_800_000), RowOutBy::Owner, w.payer(&w.c, &ff)).unwrap();
    signed("the last leaf: the head leaves with it", &b, &w.keys);
    assert_eq!((s8.rows, s8.root, b8.root()), (s0.s.rows, s0.s.root, b0.root()), "the reserve as it was");
}

// ----------------------------------------------------------------------------------------------------------------
// 17.8j, A3: a withdrawal's and a call's trace over the dated rows (`KpfResAnswerRowOption`; the statement with dated rows in
// `KpfStmtState`, `KpfResAnswerRow`, `KpfResAnswerWithdraw`).

/// A reserve of a futures row and three dated rows of its market, two with units (written by hand: no leg enters a
/// dated row yet). A withdrawal and a call say the trace with its dated rows, the head's leaf first: stated (its length
/// held), every point answered right and no other verdict taken: the four rows by `KpfResAnswerRow`, the dated rows
/// and the point beyond the last by `KpfResAnswerRowOption`. A number of a dated row moved, a row left out and a trace
/// that says no dated row are answered wrong at their own point. The end counts what the dated rows are asked.
#[test]
fn a_dated_row_of_a_trace_is_answered_at_the_engine() {
    use kpf_protocol::ledger::{Ledger, Key, Row, OF_CALLS, OF_PUTS};
    use kpf_protocol::reserve::{trace_dated_point, Traced};
    let w = world();
    let h = w.head(0);
    let (scale, limit, market) = (h.scale, h.price_max, h.key.market);
    let base = bare(&w);
    let (mut s, mut b) = (base.s, Ledger::opened());
    let keys = [Key { market, day: 900_000, of: OF_CALLS, strike: P10 / 100 * 103 }, Key { market, day: 900_000, of: OF_PUTS, strike: P10 / 100 * 102 }, Key { market, day: 1_800_000, of: OF_CALLS, strike: P10 }];
    for k in keys {
        let free: Vec<usize> = (0..64).filter(|i| b.leaves[*i].is_none()).collect();
        let stands = b.row(&Key::day_of(k.market, k.day)).is_some();
        (s, b) = s.row_in(&b, k, scale, limit, 0, free[0], (!stands).then_some(free[1])).unwrap();
    }
    // (The clearing side wrote 30 calls at 10.3 and holds 20 puts at 10.2, both within a move of the rate of the
    // price, 10; the third row has no unit. Ten futures short.)
    for (k, net, gross) in [(keys[0], -30 * scale, 30 * scale), (keys[1], 20 * scale, 20 * scale)] {
        let at = b.place_of(&k).unwrap();
        b.leaves[at] = Some(Row { net, gross, ..b.leaves[at].unwrap() });
        s = Reserve { root: b.root(), dgross: s.dgross + gross, ..s };
    }
    s.rows[0] = ReserveRow { net: -10 * scale, gross: 40 * scale, ..s.rows[0] };
    s.basis = -100 * KAS1;
    let reserve = OLive { s, ..base };
    let s = &reserve.s;
    let f = [fund(xk(&w.w), 32)];
    let (row_s, row_d) = (w.script("KpfResAnswerRow"), w.script("KpfResAnswerRowOption"));
    let mut sizes = vec![];
    for call in [false, true] {
        // (The reserve is not due for a call: a call is stated all the same, and its rows are answered as they are.)
        let (dst, dd) = s.draw(KAS1, PRICES, T0, reserve.value as i64).unwrap();
        let (st0, d) = if call { (Statement { kind: kpf_protocol::reserve::KIND_CALL, bond: s.call_bond(), stater_key: xk(&w.w), ..dst }, Draw { amount: 0, ..dd }) } else { (dst, dd) };
        let t = s.traced_with(&b, &d, call, T0).unwrap();
        let nd = t.dated.len();
        // (The head's leaf, three rows and two days' leaves.)
        assert_eq!((nd, t.list.len(), t.said().len()), (6, 1, 184 + 56 + 9 + 80 * 6));
        assert!(t.dated.last().unwrap().ro > 0 && t.dated.last().unwrap().nk == Key::HEAD.hash());
        let st = Statement { arg: t.arg(), ..st0 };
        let live = w.stated(&reserve, &st, &t.said());
        // Every point is answered right, and wrong by nobody.
        for at in 1..=4i64 {
            let q = w.pointed(&live, at);
            let (bb, right) = reserve_answer_row_t(&w.lib, &q, s, &t, at, &row_s, xk(&w.w), w.payer(&w.w, &f), None).unwrap();
            assert!(right && accepted(&bb, &w.keys), "the futures row {at} of a trace with dated rows");
        }
        for k in 1..=nd as i64 + 1 {
            let q = w.pointed(&live, trace_dated_point(k as usize));
            let (bb, right) = reserve_answer_row_option(&w.lib, &q, s, &b, &t, k, &row_d, xk(&w.w), w.payer(&w.w, &f), None).unwrap();
            assert!(right);
            let sg = signed(&format!("the dated row {k} of a {} answered right", if call { "call" } else { "draw" }), &bb, &w.keys);
            sizes.push(sg.mass.size);
            assert_eq!(&sg.tx.outputs[0].script_public_key, &hash_spk(&w.lib, &st.again().hash()), "the statement stands again");
            let forced = reserve_answer_row_option(&w.lib, &q, s, &b, &t, k, &row_d, xk(&w.w), w.payer(&w.w, &f), Some(false));
            assert!(forced.is_err() || !accepted(&forced.unwrap().0, &w.keys), "the dated row {k} answered wrong");
        }
        // What is said otherwise is wrong at its own point: the reserve again.
        let wrong = |what: &str, lie: &Traced, k: i64| {
            let lst = Statement { arg: lie.arg(), ..st };
            let q = w.pointed(&w.stated(&reserve, &lst, &lie.said()), trace_dated_point(k as usize));
            let (bb, right) = reserve_answer_row_option(&w.lib, &q, s, &b, lie, k, &row_d, xk(&w.w), w.payer(&w.w, &f), None).unwrap();
            assert!(!right, "{what}");
            let sg = signed(&format!("{what}: answered wrong"), &bb, &w.keys);
            assert_eq!((sg.tx.outputs[0].value, &sg.tx.outputs[0].script_public_key), (reserve.value, &hash_spk(&w.lib, &s.hash())), "{what}: the reserve again");
            let forced = reserve_answer_row_option(&w.lib, &q, s, &b, lie, k, &row_d, xk(&w.w), w.payer(&w.w, &f), Some(true));
            assert!(forced.is_err() || !accepted(&forced.unwrap().0, &w.keys), "{what}: answered right");
        };
        let moved = |k: usize, f: usize, by: i64| {
            let mut lie = t.clone();
            let x = &mut lie.dated[k - 1];
            *[&mut x.place, &mut x.at, &mut x.wn, &mut x.wg, &mut x.sn, &mut x.ro][f] += by;
            lie
        };
        // (In the keys' order: the head, the calls at 10.3, the puts at 10.2, their day's leaf, the call of the later
        // day, its day's leaf.)
        wrong("what the dated rows are asked a sompi less at the written calls", &moved(2, 5, -1), 2);
        wrong("the clearing side's worth a sompi more at the held puts", &moved(3, 4, 1), 3);
        wrong("the gross's worth more at a row of no unit", &moved(5, 3, 7), 5);
        wrong("the head's leaf at another place", &moved(1, 0, 1), 1);
        wrong("the head's row with something asked", &moved(1, 5, 1), 1);
        wrong("a day's leaf that adds to the net's worth", &moved(4, 2, 1), 4);
        let mut cut = t.clone();
        cut.dated.pop();
        wrong("the last leaf left out", &cut, nd as i64);
        let mut gap = t.clone();
        gap.dated.remove(2);
        wrong("a row left out in the middle", &gap, 3);
        let mut blind = t.clone();
        blind.dated.clear();
        wrong("no dated row said by a reserve that has them", &blind, 1);
        // The end counts what the dated rows are asked: a withdrawal that would be right by the four rows alone is wrong.
        if !call {
            let most = |t: &Traced| (1..=200i64).rev().map(|x| x * KAS1 / 2).find(|a| s.draw_trace_end_judged(&Traced { amount: *a, ..t.clone() }, &s.owner, T0) == Some(true)).unwrap_or(0);
            let (with, without) = (most(&t), most(&blind));
            assert!(with > 0 && without > with, "the dated rows ask {} of the reserve", without - with);
            let (st2, d2) = s.draw(without, PRICES, T0, reserve.value as i64).unwrap();
            let t2 = s.traced_with(&b, &d2, false, T0).unwrap();
            let live2 = w.stated(&reserve, &Statement { arg: t2.arg(), ..st2 }, &t2.said());
            let q = w.pointed(&live2, 0);
            let (bb, right) = reserve_answer_withdraw_t(&w.lib, &q, s, &t2, &w.script("KpfResAnswerWithdraw"), xk(&w.w), w.payer(&w.w, &f), None).unwrap();
            assert!(!right, "a withdrawal of what the four rows alone allow");
            signed("a withdrawal that leaves less than the dated rows ask: its end answered wrong", &bb, &w.keys);
            let forced = reserve_answer_withdraw_t(&w.lib, &q, s, &t2, &w.script("KpfResAnswerWithdraw"), xk(&w.w), w.payer(&w.w, &f), Some(true));
            assert!(forced.is_err() || !accepted(&forced.unwrap().0, &w.keys));
            println!("the dated rows ask {} sompi more of the reserve: a withdrawal of {with} at the most, {without} by the four rows alone", without - with);
        }
    }
    println!("a dated row answered: {} to {} bytes", sizes.iter().min().unwrap(), sizes.iter().max().unwrap());
}

// ----------------------------------------------------------------------------------------------------------------
// 17.8j, B1: an option enters (`KpfBackedOpenLegOption`; the leg an entry says in `KpfBackedAnswerRow`).

/// The owner lists two series of market 0 (calls at 11 and calls at 9, one day). A user's position takes a call it
/// HOLDS at 11 (out of the money at its entry, 10): the statement is made with the reserve, whose tree's row has the
/// leg from there (the clearing side wrote ten units; nothing entered); the entry's end and its row are answered
/// right, and wrong by nobody; applied, the position has the leg with its day, strike and premium. Then a call the
/// user WRITES at 9 (in the money by 1 a unit): the row and the reserve's one number take what it is worth exercised
/// at its entry. Refused: another reserve after (the row without the leg, its units the other way, the root or the
/// sum as before); a series that is not listed; another scale; a day within T of the statement's time, by the
/// row; a reserve that does not hold what the row is asked with the leg.
#[test]
fn an_option_enters_a_reserve_backed_position_and_its_row_in_the_reserves_tree() {
    use kpf_protocol::ledger::{Ledger, Key, Row, OF_CALLS};
    let w = world();
    let h = w.head(0);
    let scale = h.scale;
    let base = seeded(&w);
    let committee = w.markets[0].committee_id;
    let day = T0 + 1_000_000;
    let (k11, k9) = (Key { market: h.key.market, day, of: OF_CALLS, strike: P10 / 10 * 11 }, Key { market: h.key.market, day, of: OF_CALLS, strike: P10 / 10 * 9 });
    let (s1, b1) = base.s.row_in(&Ledger::opened(), k11, scale, h.price_max, 0, 1, Some(2)).unwrap();
    let (s2, b2) = s1.row_in(&b1, k9, scale, h.price_max, 0, 3, None).unwrap();
    let reserve = OLive { s: s2, ..base.clone() };
    let enter = w.script("KpfBackedOpenLegOption");
    let f = [fund(xk(&w.w), 33)];
    let life = reserve.s.t.late_daa + 2 * reserve.s.dispute_period;

    // A call held: ten units at 11 for 0.5 a unit, into a position of 20 KAS.
    let pos = cov(&w, &reserve, &[], 20 * KAS1);
    let held = oleg(&w, 0, 3, 10, P10 / 10 * 11, P10, day, KAS1 / 2);
    let (b, st, said, marked, after, next, b3) = open_leg_option_state(&w.lib, &pos, &reserve, &b2, &enter, SEED, committee, held, 0, &[], T0, w.payer(&w.w, &f)).unwrap();
    let sg = signed("an option's entry stated with the reserve", &b, &w.keys);
    let entered = kpf_protocol::backed::leg_entered(&held, T0);
    assert_eq!(kpf_protocol::backed_row::option_of(&entered).map(|o| (o.call, o.held, o.day, o.strike, o.premium)), Some((true, true, day, P10 / 10 * 11, KAS1 / 2)), "the leg keeps its day, strike and premium, and says the time it entered");
    assert_eq!((marked.0.legs.clone(), said.leg), (vec![entered], entered));
    let row = b3.row(&k11).unwrap();
    assert_eq!((row.net, row.gross, row.entered), (-10 * scale, 10 * scale, 0), "the clearing side wrote ten units, out of the money at the entry");
    assert_eq!(next, Reserve { root: b3.root(), dgross: 10 * scale, cooldown: T0 + life, ..reserve.s }, "the reserve: the root, the sum of the gross, its time; the four rows as they were");
    assert_eq!((sg.tx.outputs[2].value, &sg.tx.outputs[2].script_public_key), (reserve.value, &hash_spk(&w.lib, &next.hash())));
    // (Another reserve after: refused.)
    let other = |row: Row| {
        let mut b = b2.clone();
        let at = b.place_of(&k11).unwrap();
        b.leaves[at] = Some(row);
        b.root()
    };
    let r0 = b2.row(&k11).unwrap();
    for (what, wrong) in [
        ("the root as before", Reserve { root: reserve.s.root, ..next }),
        ("the sum of the gross as before", Reserve { dgross: 0, ..next }),
        ("the units the other way", Reserve { root: other(Row { net: 10 * scale, gross: 10 * scale, ..r0 }), ..next }),
        ("a unit less in the row", Reserve { root: other(Row { net: -10 * scale + 1, gross: 10 * scale, ..r0 }), ..next }),
        ("something entered", Reserve { root: other(Row { net: -10 * scale, gross: 10 * scale, entered: 1, ..r0 }), ..next }),
        ("the reserve's number of what was entered moved", Reserve { basis: 1, ..next }),
        ("the reserve's time as before", Reserve { cooldown: reserve.s.cooldown, ..next }),
    ] {
        let mut t = b.clone();
        t.tx.outputs[2].script_public_key = hash_spk(&w.lib, &wrong.hash());
        assert!(!accepted(&t, &w.keys), "{what}");
    }
    // Its points: the end and the row of the leg that enters, right; the other verdict refused.
    let live = nth(&sg, 0, st, 6_510);
    let ff = [fund(xk(&w.f), 36)];
    let q = w.pointed(&live, 0);
    let (bb, right) = answer_open_leg(&w.lib, &q, &marked, &said, &w.script("KpfBackedAnswerOpenLeg"), xk(&w.f), w.payer(&w.f, &ff), None).unwrap();
    assert!(right);
    signed("the end of an option's entry answered right", &bb, &w.keys);
    let (bb, _) = answer_open_leg(&w.lib, &q, &marked, &said, &w.script("KpfBackedAnswerOpenLeg"), xk(&w.f), w.payer(&w.f, &ff), Some(false)).unwrap();
    assert!(!accepted(&bb, &w.keys));
    let q = w.pointed(&live, 1);
    let (bb, right) = open_leg_answer_row(&w.lib, &q, &said, 1, &[0; 32], None, &said.leg, &w.script("KpfBackedAnswerRow"), xk(&w.f), w.payer(&w.f, &ff), None).unwrap();
    assert!(right);
    signed("the row of the option that enters answered right", &bb, &w.keys);
    let (bb, _) = open_leg_answer_row(&w.lib, &q, &said, 1, &[0; 32], None, &said.leg, &w.script("KpfBackedAnswerRow"), xk(&w.f), w.payer(&w.f, &ff), Some(false)).unwrap();
    assert!(!accepted(&bb, &w.keys));
    // Applied: the position with the leg.
    let bb = stated_apply(&w.lib, &live, &w.script("KpfStmtApply"), w.payer(&w.w, &f)).unwrap();
    let ap = signed("the option's entry applied", &bb, &w.keys);
    assert_eq!((after.legs.clone(), after.a_margin, after.a_counter_margin), (vec![entered], 20 * KAS1, 1));
    assert_eq!(&ap.tx.outputs[0].script_public_key, &hash_spk(&w.lib, &after.hash()));

    // A call written at 9, in the money by 1 a unit at its entry: the owner's premium (2 a unit) is added with it.
    let reserve2 = OLive { s: Reserve { cooldown: 0, ..next }, ..reserve.clone() };
    let pos2 = cov(&w, &reserve2, &[], 40 * KAS1);
    let written = oleg(&w, 0, 4, 10, P10 / 10 * 9, P10, day, 2 * KAS1);
    let (b, _, said2, _, _, next2, b4) = open_leg_option_state(&w.lib, &pos2, &reserve2, &b3, &enter, SEED, committee, written, 20 * KAS1, &[], T0, w.payer(&w.w, &f)).unwrap();
    signed("a written call's entry stated", &b, &w.keys);
    let row = b4.row(&k9).unwrap();
    assert_eq!((row.net, row.gross, row.entered, next2.basis, next2.dgross, said2.add), (10 * scale, 10 * scale, 10 * KAS1, 10 * KAS1, 20 * scale, 20 * KAS1), "the clearing side holds ten units worth 1 each exercised at the entry");

    // Refused by the rule: a series that is not listed; another scale; a day within T of the statement's time (the
    // position's row); a called reserve.
    let none = oleg(&w, 0, 3, 10, P10 / 10 * 12, P10, day, KAS1 / 2);
    assert!(open_leg_option_state(&w.lib, &pos, &reserve, &b2, &enter, SEED, committee, none, 0, &[], T0, w.payer(&w.w, &f)).is_err(), "a series that is not listed");
    assert!(open_leg_option_state(&w.lib, &pos, &reserve, &b2, &enter, SEED, committee, XLeg { scale: scale / 10, ..held }, 0, &[], T0, w.payer(&w.w, &f)).is_err(), "another scale than the row's");
    let called = OLive { s: Reserve { called: 6_000, ..reserve.s }, ..reserve.clone() };
    assert!(open_leg_option_state(&w.lib, &pos, &called, &b2, &enter, SEED, committee, held, 0, &[], T0, w.payer(&w.w, &f)).is_err(), "a called reserve");
    let near = Key { day: T0 + 10, ..k11 };
    let (s5, b5) = reserve.s.row_in(&b2, near, scale, h.price_max, 0, 7, Some(8)).unwrap();
    let soon = oleg(&w, 0, 3, 10, P10 / 10 * 11, P10, T0 + 10, KAS1 / 2);
    assert!(open_leg_option_state(&w.lib, &pos, &OLive { s: s5, ..reserve.clone() }, &b5, &enter, SEED, committee, soon, 0, &[], T0, w.payer(&w.w, &f)).is_err(), "an option within T of its day");
    // The row's gate: a reserve that holds 1 KAS takes no ten calls held at 9.9 (the row is asked what it loses by a
    // move of the rate up); with what the row is asked, it does.
    let k99 = Key { strike: P10 / 100 * 99, ..k11 };
    let (s6, b6) = reserve.s.row_in(&b2, k99, scale, h.price_max, 0, 9, None).unwrap();
    let itm = oleg(&w, 0, 3, 100, P10 / 100 * 99, P10, day, KAS1 / 2);
    let pos3 = cov(&w, &reserve, &[], 200 * KAS1);
    let poor = OLive { s: Reserve { held: KAS1, ..s6 }, value: (KAS1 + RESERVE_CARRIER) as u64, ..reserve.clone() };
    assert!(open_leg_option_state(&w.lib, &pos3, &poor, &b6, &enter, SEED, committee, itm, 0, &[], T0, w.payer(&w.w, &f)).is_err(), "the row's gate");
    let rich = OLive { s: Reserve { held: 100 * KAS1, ..s6 }, value: (100 * KAS1 + RESERVE_CARRIER) as u64, ..reserve.clone() };
    let (b, _, _, _, _, _, _) = open_leg_option_state(&w.lib, &pos3, &rich, &b6, &enter, SEED, committee, itm, 0, &[], T0, w.payer(&w.w, &f)).unwrap();
    signed("an entry into a row whose gate the reserve holds", &b, &w.keys);
    // (And at the engine the same statement on the poor reserve is refused, with the reserve after the model would
    // write were there no gate.)
    let (st_p, said_p, _, _) = pos3.s.c_enter(itm, 0, 0, &[], T0, pos3.value as i64).unwrap();
    let after_p = Reserve { held: KAS1, ..s6.entered_d(&b6, &kpf_protocol::backed::leg_entered(&itm, T0), T0).map(|x| x.0).unwrap_or(s6) };
    let forced = open_leg_option_state_as(&w.lib, &pos3, &poor, &b6, &enter, SEED, committee, &st_p, &said_p, &after_p, w.payer(&w.w, &f));
    assert!(forced.is_err() || !accepted(&forced.unwrap(), &w.keys), "the gate, at the engine");
}

// ----------------------------------------------------------------------------------------------------------------
// 17.8j, B2: the premium of an option the user writes returns to the reserve's holder where its entry is undone.

/// A call written at 9 for 2 a unit, ten units: its entry adds its premium, 20 KAS, exactly (a sompi more or less
/// is stated by nobody, and refused by `KpfBackedOpenLegOption`). Where the entry ended and is undone (`KpfBackedCancelLeg`), the 20
/// KAS return to the position's second key, the reserve's holder's, before the keeper's fee: the position has what it
/// had, less the fee. To another key, or a sompi less: refused. A premium of less than a note's least stays in the
/// position. (An option the user holds adds what its user likes, and nothing returns.)
#[test]
fn a_written_options_premium_returns_to_the_owner_where_its_entry_is_undone() {
    use kpf_protocol::ledger::{Ledger, Key, OF_CALLS};
    use kpf_protocol::backed::CEnterSaid;
    let w = world();
    let h = w.head(0);
    let base = seeded(&w);
    let committee = w.markets[0].committee_id;
    let day = T0 + 1_000_000;
    let k9 = Key { market: h.key.market, day, of: OF_CALLS, strike: P10 / 10 * 9 };
    let (s1, b1) = base.s.row_in(&Ledger::opened(), k9, h.scale, h.price_max, 0, 1, Some(2)).unwrap();
    let reserve = OLive { s: s1, ..base.clone() };
    let enter = w.script("KpfBackedOpenLegOption");
    let f = [fund(xk(&w.w), 33)];
    let ff = [fund(xk(&w.f), 36)];
    let pos = cov(&w, &reserve, &[], 40 * KAS1);
    let written = oleg(&w, 0, 4, 10, P10 / 10 * 9, P10, day, 2 * KAS1);
    for more in [20 * KAS1 - 1, 20 * KAS1 + 1, 0] {
        assert!(open_leg_option_state(&w.lib, &pos, &reserve, &b1, &enter, SEED, committee, written, more, &[], T0, w.payer(&w.w, &f)).is_err(), "a written option's entry adding {more}");
    }
    let (b, st, said, marked, _, next, _) = open_leg_option_state(&w.lib, &pos, &reserve, &b1, &enter, SEED, committee, written, 20 * KAS1, &[], T0, w.payer(&w.w, &f)).unwrap();
    signed("a written call's entry, adding its premium", &b, &w.keys);
    // (At the engine: the same entry saying a sompi more added.)
    let more = CEnterSaid { add: said.add + 1, ..said.clone() };
    let forced = open_leg_option_state_as(&w.lib, &pos, &reserve, &b1, &enter, SEED, committee, &Statement { arg: more.arg(), held: st.held + 1, ..st }, &more, &next, w.payer(&w.w, &f));
    assert!(forced.is_err() || !accepted(&forced.unwrap(), &w.keys), "a written option's entry that adds a sompi more than its premium");
    // The entry ended: the marked position again. Undone.
    assert_eq!(marked.0.a_margin, 60 * KAS1);
    let m = OLive { s: marked.clone(), value: marked.0.a_margin as u64, id: pos.id, op: op(90), daa: 6_700 };
    let (b, after, note) = cancel_leg(&w.lib, &m, &w.script("KpfBackedCancelLeg"), w.payer(&w.f, &ff)).unwrap();
    let sg = signed("a written option's entry undone: its premium returns to the owner", &b, &w.keys);
    let fee = w.terms().keeper_fee_min;
    assert_eq!((after.legs.len(), after.a_margin, note.leg), (0, 40 * KAS1 - fee, marked.0.legs[0]));
    assert!(pays(&sg, &xk(&w.c), 20 * KAS1), "the 20 KAS to the reserve's holder");
    assert_eq!((sg.tx.outputs[0].value, &sg.tx.outputs[0].script_public_key), ((40 * KAS1 - fee) as u64, &hash_spk(&w.lib, &after.hash())));
    // (To another key: refused.)
    let mut t = b.clone();
    let at = t.tx.outputs.iter().position(|o| o.script_public_key == p2pk_spk(&xk(&w.c)) && o.value == 20 * KAS1 as u64).expect("the output that returns the premium");
    t.tx.outputs[at].script_public_key = p2pk_spk(&xk(&w.w));
    assert!(!accepted(&t, &w.keys), "the premium returned to the user");
    // A premium of less than a note's least stays in the position; an option held returns nothing.
    for (what, leg, more) in [("a written call of a premium of 0.1 KAS", oleg(&w, 0, 4, 10, P10 / 10 * 9, P10, day, KAS1 / 100), KAS1 / 10), ("a held call", oleg(&w, 0, 3, 10, P10 / 10 * 9, P10, day, 2 * KAS1), 7 * KAS1)] {
        let (_, _, _, marked, _, _, _) = open_leg_option_state(&w.lib, &pos, &reserve, &b1, &enter, SEED, committee, leg, more, &[], T0, w.payer(&w.w, &f)).unwrap();
        let m = OLive { s: marked.clone(), value: marked.0.a_margin as u64, id: pos.id, op: op(91), daa: 6_700 };
        let (b, after, _) = cancel_leg(&w.lib, &m, &w.script("KpfBackedCancelLeg"), w.payer(&w.f, &ff)).unwrap();
        let sg = signed(&format!("{what}: its entry undone"), &b, &w.keys);
        assert_eq!(after.a_margin, 40 * KAS1 + more - fee, "{what}: what was added stays");
        assert!(!sg.tx.outputs.iter().any(|o| o.script_public_key == p2pk_spk(&xk(&w.c))), "{what}: nothing to the owner");
    }
}

// ----------------------------------------------------------------------------------------------------------------
// 17.8j, B3: a note of an option leg is applied to its reserve (`KpfResApplyLeftOption`).

/// A call held at 11 entered (ten units; the clearing side wrote them). Its note takes it out of its dated row:
/// where the position paid its premium (the note asks 5 KAS below nothing and holds them), the reserve holds 5 KAS
/// more, as coins, and the row, the root, the sum of the gross and the reserve's number are as before the entry;
/// where the leg gained, the reserve pays its user. The note that the leg did not enter (its entry ended) takes it
/// out the same way, and pays nothing. Another reserve after is refused; a note of a leg that is in no row, or of
/// more units than its row has, is applied by nothing.
#[test]
fn a_note_of_an_option_leg_takes_it_out_of_its_row() {
    use kpf_protocol::ledger::{Ledger, Key, Row, OF_CALLS};
    use kpf_protocol::reserve::Left;
    let w = world();
    let h = w.head(0);
    let scale = h.scale;
    let base = seeded(&w);
    let committee = w.markets[0].committee_id;
    let day = T0 + 1_000_000;
    let (k11, k9) = (Key { market: h.key.market, day, of: OF_CALLS, strike: P10 / 10 * 11 }, Key { market: h.key.market, day, of: OF_CALLS, strike: P10 / 10 * 9 });
    let (s1, b1) = base.s.row_in(&Ledger::opened(), k11, scale, h.price_max, 0, 1, Some(2)).unwrap();
    let (s2, b2) = s1.row_in(&b1, k9, scale, h.price_max, 0, 3, None).unwrap();
    let reserve = OLive { s: s2, ..base.clone() };
    let f = [fund(xk(&w.w), 33)];
    let ff = [fund(xk(&w.f), 36)];
    let (enter, left_d) = (w.script("KpfBackedOpenLegOption"), w.script("KpfResApplyLeftOption"));
    let pos = cov(&w, &reserve, &[], 20 * KAS1);
    let held = oleg(&w, 0, 3, 10, P10 / 10 * 11, P10, day, KAS1 / 2);
    let (_, _, _, marked, _, next, b3) = open_leg_option_state(&w.lib, &pos, &reserve, &b2, &enter, SEED, committee, held, 0, &[], T0, w.payer(&w.w, &f)).unwrap();
    let leg = kpf_protocol::backed::leg_entered(&held, T0);
    let with = OLive { s: next, ..reserve.clone() };
    let before = Reserve { cooldown: next.cooldown, ..reserve.s };
    assert_eq!((next.dgross, b3.row(&k11).unwrap().net), (10 * scale, -10 * scale));

    // The leg left in a step, its premium paid: the note holds the 5 KAS.
    let n = Left { sid: next.sid, legs: vec![leg], key: xk(&w.w), asked: -5 * KAS1 };
    let note = OLive { value: (NOTE_MIN + 5 * KAS1) as u64, ..left_note(&with, &n, 1) };
    let (b, after, ledger, rest) = apply_left_option(&w.lib, &with, &b3, &note, &left_d, w.payer(&w.f, &ff)).unwrap();
    let sg = signed("a note of an option leg applied: the premium is the reserve's coins", &b, &w.keys);
    assert_eq!((after, ledger.root(), rest), (Reserve { held: before.held + 5 * KAS1, ..before }, b2.root(), None), "the reserve as before the entry, holding the premium");
    assert_eq!((sg.tx.outputs[0].value, &sg.tx.outputs[0].script_public_key), (with.value + 5 * KAS1 as u64, &hash_spk(&w.lib, &after.hash())));
    // (Another reserve after: refused.)
    let other = |row: Row| {
        let mut x = b3.clone();
        let at = x.place_of(&k11).unwrap();
        x.leaves[at] = Some(row);
        x.root()
    };
    let r3 = b3.row(&k11).unwrap();
    for (what, wrong) in [
        ("the root with the leg still in its row", Reserve { root: next.root, ..after }),
        ("the sum of the gross as with the leg", Reserve { dgross: next.dgross, ..after }),
        ("the row's net left, its gross taken", Reserve { root: other(Row { gross: 0, ..r3 }), ..after }),
        ("the units taken the other way", Reserve { root: other(Row { net: -20 * scale, gross: 0, ..r3 }), ..after }),
        ("the reserve's number of what was entered moved", Reserve { basis: 1, ..after }),
        ("the premium not taken", Reserve { held: before.held, ..after }),
    ] {
        let mut t = b.clone();
        t.tx.outputs[0].script_public_key = hash_spk(&w.lib, &wrong.hash());
        assert!(!accepted(&t, &w.keys), "{what}");
    }
    // The leg gained 3 KAS (less its premium, in what the position's end asked): the reserve pays its user.
    let n = Left { asked: 3 * KAS1, ..n.clone() };
    let note = left_note(&with, &n, 2);
    let (b, after, _, rest) = apply_left_option(&w.lib, &with, &b3, &note, &left_d, w.payer(&w.f, &ff)).unwrap();
    let sg = signed("a note of an option leg that gained applied", &b, &w.keys);
    assert_eq!((after, rest), (Reserve { held: before.held - 3 * KAS1, ..before }, None));
    assert!(pays(&sg, &xk(&w.w), 3 * KAS1));
    // The entry ended and was undone: the note that the leg did not enter takes it out, and pays nothing.
    let m = OLive { s: marked.clone(), value: marked.0.a_margin as u64, id: pos.id, op: op(90), daa: 6_700 };
    let (bo, _, un) = cancel_leg(&w.lib, &m, &w.script("KpfBackedCancelLeg"), w.payer(&w.f, &ff)).unwrap();
    let so = signed("an option's entry undone", &bo, &w.keys);
    let unote = nth(&so, 2, un, 6_710);
    let (b, after, ledger) = apply_unentered_option(&w.lib, &with, &b3, &unote, &left_d, w.payer(&w.f, &ff)).unwrap();
    signed("the note that an option did not enter applied", &b, &w.keys);
    assert_eq!((after, ledger.root()), (before, b2.root()), "the reserve as before the entry");
    // A written call (in the money at its entry): the row and the reserve's number lose what was entered.
    let pos2 = cov(&w, &with, &[], 40 * KAS1);
    let written = oleg(&w, 0, 4, 10, P10 / 10 * 9, P10, day, 2 * KAS1);
    let with0 = OLive { s: Reserve { cooldown: 0, ..next }, ..reserve.clone() };
    let (_, _, _, _, _, next2, b4) = open_leg_option_state(&w.lib, &pos2, &with0, &b3, &enter, SEED, committee, written, 20 * KAS1, &[], T0, w.payer(&w.w, &f)).unwrap();
    assert_eq!((next2.basis, b4.row(&k9).unwrap().entered), (10 * KAS1, 10 * KAS1));
    let both_in = OLive { s: next2, ..reserve.clone() };
    let nw = Left { sid: next2.sid, legs: vec![kpf_protocol::backed::leg_entered(&written, T0)], key: xk(&w.w), asked: 0 };
    let (b, after, ledger, _) = apply_left_option(&w.lib, &both_in, &b4, &left_note(&both_in, &nw, 3), &left_d, w.payer(&w.f, &ff)).unwrap();
    signed("a note of a written call applied", &b, &w.keys);
    assert_eq!((after.basis, after.dgross, ledger.root()), (0, 10 * scale, b3.root()), "the books with the held call alone");
    // Applied by nothing: a leg of a series that is not listed, a leg of more units than its row has, a futures leg
    // by this script, a note of two legs; a called reserve.
    let stray = Left { legs: vec![kpf_protocol::backed::leg_entered(&oleg(&w, 0, 3, 10, P10 / 10 * 12, P10, day, KAS1 / 2), T0)], ..n.clone() };
    let more = Left { legs: vec![kpf_protocol::backed::leg_entered(&oleg(&w, 0, 3, 11, P10 / 10 * 11, P10, day, KAS1 / 2), T0)], ..n.clone() };
    let fut = Left { legs: vec![kpf_protocol::backed::leg_entered(&fleg(&w, 0, 1, LONG, P10), T0)], ..n.clone() };
    let two = Left { legs: vec![leg, leg], ..n.clone() };
    for (what, x) in [("a series that is not listed", &stray), ("more units than the row has", &more), ("a futures leg", &fut), ("two legs", &two)] {
        assert!(apply_left_option(&w.lib, &with, &b3, &left_note(&with, x, 4), &left_d, w.payer(&w.f, &ff)).is_err(), "{what}");
    }
    let called = OLive { s: Reserve { called: 6_000, ..next }, ..reserve.clone() };
    assert!(apply_left_option(&w.lib, &called, &b3, &left_note(&called, &n, 5), &left_d, w.payer(&w.f, &ff)).is_err(), "a called reserve");
    // (At the engine: the note of eleven units on the row of ten, with the reserve after written as if it had them.)
    let forced = apply_left_option_of(&w.lib, &with, &b3, &left_note(&with, &more, 6), &more, more.hash(), kpf_protocol::reserve::NOTE_LEFT, before, 0, None, &left_d, w.payer(&w.f, &ff));
    assert!(forced.is_err() || !accepted(&forced.unwrap(), &w.keys), "a note of more units than the row has, at the engine");
}

// ----------------------------------------------------------------------------------------------------------------
// 17.8j, B3: a note of several legs of which some have a day (`KpfResApplyLeftManyOption`).

/// A position of a long futures leg and a call held at 11 is taken whole: its note is of two legs. Applied, the
/// futures leg leaves its row among the four and the call the leaf of its series, and the reserve is as before the
/// two entered, with what the note paid. A note of two calls of one series: the second is shown the row as the
/// first left it. Another reserve after, and a path of the books as they were for the second leg, are refused.
#[test]
fn a_note_of_several_legs_takes_the_option_legs_out_of_their_rows() {
    use kpf_protocol::ledger::{Ledger, Key, OF_CALLS};
    use kpf_protocol::reserve::Left;
    let w = world();
    let h = w.head(0);
    let scale = h.scale;
    let base = seeded(&w);
    let committee = w.markets[0].committee_id;
    let day = T0 + 1_000_000;
    let k11 = Key { market: h.key.market, day, of: OF_CALLS, strike: P10 / 10 * 11 };
    let (s1, b1) = base.s.row_in(&Ledger::opened(), k11, scale, h.price_max, 0, 1, Some(2)).unwrap();
    let ff = [fund(xk(&w.f), 36)];
    let all_d = w.script("KpfResApplyLeftManyOption");
    // The books with a long of 10 units from 10 and two calls held at 11 (4 and 6 units).
    let long = kpf_protocol::backed::leg_entered(&fleg(&w, 0, 10, LONG, P10), T0);
    let (c4, c6) = (kpf_protocol::backed::leg_entered(&oleg(&w, 0, 3, 4, P10 / 10 * 11, P10, day, KAS1 / 2), T0), kpf_protocol::backed::leg_entered(&oleg(&w, 0, 3, 6, P10 / 10 * 11, P10, day, KAS1 / 2), T0));
    let sf = s1.entered(&long, 0, T0).unwrap();
    let (sa, ba) = Reserve { cooldown: 0, ..sf }.entered_d(&b1, &c4, T0).unwrap();
    let (sb, bb) = Reserve { cooldown: 0, ..sa }.entered_d(&ba, &c6, T0).unwrap();
    let with = OLive { s: sb, ..base.clone() };
    assert_eq!((sb.rows[0].gross, sb.dgross, bb.row(&k11).unwrap().net), (10 * scale, 10 * scale, -10 * scale));
    // A long and a call, taken whole: the position paid 7 KAS (a loss and a premium).
    let n = Left { sid: sb.sid, legs: vec![long, c4], key: xk(&w.w), asked: -7 * KAS1 };
    let note = OLive { value: (NOTE_MIN + 7 * KAS1) as u64, ..left_note(&with, &n, 1) };
    let (b, after, ledger, rest) = apply_left_option(&w.lib, &with, &bb, &note, &all_d, w.payer(&w.f, &ff)).unwrap();
    let sg = signed("a note of a futures leg and an option leg applied", &b, &w.keys);
    assert_eq!((after.rows[0].gross, after.rows[0].entered, after.dgross, after.held, ledger.row(&k11).unwrap().net, rest), (0, 2, 6 * scale, sb.held + 7 * KAS1, -6 * scale, None), "the head stands with its count, the row has the six units of the other call");
    assert_eq!(&sg.tx.outputs[0].script_public_key, &hash_spk(&w.lib, &after.hash()));
    for (what, wrong) in [("the root as with the call", Reserve { root: sb.root, ..after }), ("the sum as with the call", Reserve { dgross: sb.dgross, ..after }), ("the futures row as it was", Reserve { rows: sb.rows, ..after })] {
        let mut t = b.clone();
        t.tx.outputs[0].script_public_key = hash_spk(&w.lib, &wrong.hash());
        assert!(!accepted(&t, &w.keys), "{what}");
    }
    // Two calls of one series: the second is shown the row as the first left it.
    let n2 = Left { sid: sb.sid, legs: vec![c4, c6], key: xk(&w.w), asked: 0 };
    let note2 = left_note(&with, &n2, 2);
    let (b, after, ledger, _) = apply_left_option(&w.lib, &with, &bb, &note2, &all_d, w.payer(&w.f, &ff)).unwrap();
    signed("a note of two option legs of one series applied", &b, &w.keys);
    assert_eq!((after.dgross, after.root, ledger.root(), after.rows[0].gross), (0, b1.root(), b1.root(), 10 * scale), "the row empty again; the futures leg stays");
    // (The second leg shown the row as it was before the first left: refused.)
    let (_, _, at, paid, rest) = with.s.left_d(&bb, &n2, note2.value as i64).unwrap();
    let mut stale = apply_left_many_option_of(&w.lib, &with, &bb, &note2, &at, after, paid, rest, &all_d, w.payer(&w.f, &ff)).unwrap();
    let shown = bb.shown(&k11).unwrap();
    let args = match &mut stale.plans[1] {
        kpf_protocol::oracle_build::OPlan::Contract { args, .. } => args,
        _ => panic!("the script's copy"),
    };
    let last = args.len();
    let (mut leaves, mut besides) = (vec![], vec![]);
    for _ in 0..2 {
        leaves.extend(shown.row.bytes()[9..].to_vec());
        besides.extend(shown.beside.iter().flat_map(|x| x.to_vec()));
    }
    args[last - 3] = kpf_protocol::tx::Arg::V(silverscript_abi::ArtifactValue::Bytes(leaves));
    args[last - 1] = kpf_protocol::tx::Arg::V(silverscript_abi::ArtifactValue::Bytes(besides));
    assert!(!accepted(&stale, &w.keys), "the second leg of a row shown the row as it was");
    // Applied by nothing: a called reserve.
    let called = OLive { s: Reserve { called: 6_000, ..sb }, ..with.clone() };
    assert!(apply_left_option(&w.lib, &called, &bb, &left_note(&called, &n2, 3), &all_d, w.payer(&w.f, &ff)).is_err());
}

// ----------------------------------------------------------------------------------------------------------------
// 17.8j, C1: a call's step takes an option leg (`KpfResCallClose`).

/// A reserve is called at 12, the entries at 10. A position of a long of ten and a call held at 11 (ten units): the
/// long gained 20 KAS and the call is worth 10 exercised where it was worth nothing: the step asks 30. A call
/// written at 11 beside the long: 10. A put held at 9: nothing of it. No premium moves. A held call that entered
/// less than T before the call's time is young: what it gained is a claim of the second class, less the band of
/// the underlying's worth. An option whose day is at or before the call's time is liquidated by nothing here (it has
/// ended: step D). Another outcome is refused.
#[test]
fn a_call_close_takes_an_option_leg_at_what_it_is_worth_exercised() {
    use kpf_protocol::reserve::{Called, CALL_HOLD};
    let w = world();
    let base = seeded(&w);
    let h = w.head(0);
    let day = 1_000_000;
    let ctime = 6_400;
    let p12 = P10 / 10 * 12;
    let call = OLive { s: Called { sid: base.s.sid, time: ctime, heads: [h, RowHead::default(), RowHead::default(), RowHead::default()].into(), prices: [p12, 0, 0, 0].into() }, value: CALL_HOLD as u64, id: base.id, op: op(91), daa: 6_500 };
    let f = [fund(xk(&w.f), 36)];
    let step_s = w.script("KpfResCallClose");
    // (Every leg says the time it entered: 4,000, more than T before the call's time: T is 1,400 at step 1's
    // dispute periods of 600, where it was 300 and the legs entered at 6,000.)
    let long = kpf_protocol::backed::leg_entered(&fleg(&w, 0, 10, LONG, P10), 4_000);
    let opt = |way: i64, strike: i64, time: i64, d: i64| XLeg { committee: kpf_protocol::backed::leg_more(time, d, strike, KAS1 / 2), ..oleg(&w, 0, way, 10, strike, P10, d, KAS1 / 2) };
    let mut said = vec![];
    for (what, legs, gain, young) in [
        ("a long and a call held at 11", vec![long, opt(3, P10 / 10 * 11, 4_000, day)], 30 * KAS1, 0),
        ("a long and a call written at 11", vec![long, opt(4, P10 / 10 * 11, 4_000, day)], 10 * KAS1, 0),
        ("a long and a put held at 9", vec![long, opt(5, P10 / 10 * 9, 4_000, day)], 20 * KAS1, 0),
        ("a put written at 13 alone", vec![opt(6, P10 / 10 * 13, 4_000, day)], 20 * KAS1, 0),
        ("a call held at 11 alone", vec![opt(3, P10 / 10 * 11, 4_000, day)], 10 * KAS1, 0),
        // (Young: entered at 6,300, the call's time 6,400 and T 1,400. Its 10 KAS less the band, twice the
        // tolerance of the underlying's larger worth, 120 KAS: 1.2.)
        ("a long and a young call held at 11", vec![long, opt(3, P10 / 10 * 11, 6_300, day)], 20 * KAS1, 10 * KAS1 - 12 * KAS1 / 10),
    ] {
        let pos = cov(&w, &base, &legs, 60 * KAS1);
        let (b, step) = call_close(&w.lib, &pos, &pos.s, None, &call, &step_s, w.payer(&w.f, &f)).unwrap_or_else(|e| panic!("{what}: {e:?}"));
        let sg = signed(&format!("a call's step: {what}"), &b, &w.keys);
        assert_eq!((step.gain, step.young, step.note.legs.clone()), (gain, young, legs.clone()), "{what}");
        // (Another outcome: refused.)
        for (wrong, other) in [("a KAS more gained", kpf_protocol::backed::CallClose { note: kpf_protocol::reserve::Left { asked: step.note.asked + KAS1, ..step.note.clone() }, ..step.clone() }), ("a leg left out of the note", kpf_protocol::backed::CallClose { note: kpf_protocol::reserve::Left { legs: legs[..legs.len() - 1].to_vec(), ..step.note.clone() }, ..step.clone() })] {
            let t = call_close_as(&w.lib, &pos, &pos.s, None, &call, &other, &step_s, w.payer(&w.f, &f));
            assert!(t.is_err() || !accepted(&t.unwrap(), &w.keys), "{what}: {wrong}");
        }
        said.push(format!("{what}: {} asked, {} of the young; {} bytes", step.note.asked, step.young, sg.mass.size));
    }
    // An option whose day is at or before the call's time stays in its position, as a token leg does: the long is
    // liquidated, and the option leaves at its day's price (`KpfBackedExpireLeg`). Review T19, second round.
    for d in [ctime, ctime - 1] {
        let ended = opt(3, P10 / 10 * 11, 4_000, d);
        let pos = cov(&w, &base, &[long, ended], 60 * KAS1);
        let (b, step) = call_close(&w.lib, &pos, &pos.s, None, &call, &step_s, w.payer(&w.f, &f)).unwrap();
        assert!(accepted(&b, &w.keys), "an option of the day {d} under a call of {ctime}");
        assert_eq!((step.note.legs.clone(), step.note.asked, step.after.as_ref().map(|a| a.legs.clone())), (vec![long], 20 * KAS1, Some(vec![ended])));
    }
    // (A position of ended options alone is liquidated by nothing: no leg of it leaves.)
    let pos = cov(&w, &base, &[opt(3, P10 / 10 * 11, 4_000, ctime)], 60 * KAS1);
    assert!(call_close(&w.lib, &pos, &pos.s, None, &call, &step_s, w.payer(&w.f, &f)).is_err());
    let pos = cov(&w, &base, &[long, opt(3, P10 / 10 * 11, 4_000, ctime + 1)], 60 * KAS1);
    assert!(call_close(&w.lib, &pos, &pos.s, None, &call, &step_s, w.payer(&w.f, &f)).is_ok_and(|(b, _)| accepted(&b, &w.keys)), "an option of the day after the call's time");
    println!("C1: {said:#?}");
}

// ----------------------------------------------------------------------------------------------------------------
// 17.8j, C2: a called reserve with option legs: every position liquidated, every note applied, the claims paid, the call
// ended (`KpfResCallClose`, `KpfResApplyLeftManyOptionCalled`, `KpfResApplyLeftOptionCalled`, `KpfResCallPay`).

/// A reserve has a long of ten and a call held at 11 of one user, and the same call written by another (entries at
/// 10). It is called at 12. The first position is liquidated: its note, of two legs, asks 30 KAS; applied to the called
/// reserve (`KpfResApplyLeftManyOptionCalled`) it takes the long out of its row and the call out of its leaf, and what it asks is a
/// claim. The second is liquidated: it lost 10 KAS, which its note holds; applied (`KpfResApplyLeftOptionCalled`), the reserve holds 10
/// more and the series' row is empty. No row has a unit: the claim is paid and the call ends. Another reserve after
/// an application is refused; neither script takes a reserve that is not called; the note that an option did not
/// enter is applied to the called reserve and asks nothing.
#[test]
fn a_called_reserve_with_option_legs_is_liquidated_applied_paid_and_ended() {
    use kpf_protocol::ledger::{Ledger, Key, OF_CALLS};
    use kpf_protocol::reserve::{CALL_HOLD, NOTE_LIQUIDATE};
    let w = world();
    let base = seeded(&w);
    let h = w.head(0);
    let scale = h.scale;
    let day = 1_000_000;
    let (ctime, p12) = (6_400, P10 / 10 * 12);
    let k11 = Key { market: h.key.market, day, of: OF_CALLS, strike: P10 / 10 * 11 };
    let f = [fund(xk(&w.f), 36)];
    // The books: listed, and the three legs entered at 4,000 (long before the call: T is 1,400 at step 1).
    let long = kpf_protocol::backed::leg_entered(&fleg(&w, 0, 10, LONG, P10), 4_000);
    let opt = |way: i64| XLeg { committee: kpf_protocol::backed::leg_more(4_000, day, P10 / 10 * 11, KAS1 / 2), ..oleg(&w, 0, way, 10, P10 / 10 * 11, P10, day, KAS1 / 2) };
    let (held_call, written_call) = (opt(3), opt(4));
    let (s1, b1) = base.s.row_in(&Ledger::opened(), k11, scale, h.price_max, 0, 1, Some(2)).unwrap();
    let s2 = s1.entered(&long, 0, 4_000).unwrap();
    let (s3, b3) = Reserve { cooldown: 0, ..s2 }.entered_d(&b1, &held_call, 4_000).unwrap();
    let (s4, b4) = Reserve { cooldown: 0, ..s3 }.entered_d(&b3, &written_call, 4_000).unwrap();
    assert_eq!((b4.row(&k11).unwrap().net, s4.dgross, s4.rows[0].gross), (0, 20 * scale, 10 * scale));
    // Called at 12.
    let (called_s, call_s) = Reserve { held: 50 * KAS1, ..s4 }.called_at_with(&b4, [p12, 0, 0, 0], ctime, 0);
    assert_eq!(call_s.list().len(), 1);
    let reserve = OLive { s: called_s, value: (called_s.held + RESERVE_CARRIER) as u64, ..base.clone() };
    let call = OLive { s: call_s, value: CALL_HOLD as u64, id: base.id, op: op(91), daa: 6_500 };
    // The first position: a long and the call held. Its step's note asks 30.
    let pos_a = cov(&w, &reserve, &[long, held_call], 60 * KAS1);
    let (b, step_a) = call_close(&w.lib, &pos_a, &pos_a.s, None, &call, &w.script("KpfResCallClose"), w.payer(&w.f, &f)).unwrap();
    let sg = signed("the position of a long and a held call liquidated under the call", &b, &w.keys);
    assert_eq!((step_a.note.asked, step_a.young, step_a.note.legs.len()), (30 * KAS1, 0, 2));
    let note_a = nth(&sg, 2, step_a.note.clone(), 6_600);
    let (b, after_a, books_a, claim_a) = apply_left_option_called(&w.lib, &reserve, &b4, &note_a, NOTE_LIQUIDATE, step_a.young, &w.script("KpfResApplyLeftManyOptionCalled"), w.payer(&w.f, &f)).unwrap();
    let sg = signed("a step's note of a futures leg and an option leg applied to the called reserve", &b, &w.keys);
    let claim_a = claim_a.expect("what the note asks is a claim");
    assert_eq!((after_a.rows[0].gross, after_a.dgross, after_a.owed, books_a.row(&k11).unwrap().net, claim_a.amount1, claim_a.amount2), (0, 10 * scale, 30 * KAS1, 10 * scale, 30 * KAS1, 0), "the long and the held call are out; the claim is of the first class");
    for (what, wrong) in [("the root as before", Reserve { root: reserve.s.root, ..after_a }), ("the sum as before", Reserve { dgross: reserve.s.dgross, ..after_a }), ("nothing owed", Reserve { owed: 0, ..after_a }), ("the futures row as it was", Reserve { rows: reserve.s.rows, ..after_a })] {
        let mut t = b.clone();
        t.tx.outputs[0].script_public_key = hash_spk(&w.lib, &wrong.hash());
        assert!(!accepted(&t, &w.keys), "{what}");
    }
    let reserve_a = nth(&sg, 0, after_a, 6_610);
    let claim_note = nth(&sg, 2, claim_a, 6_610);
    // The second position: the call written. It lost 10 KAS, which its note holds.
    let pos_b = cov(&w, &reserve, &[written_call], 40 * KAS1);
    let (b, step_b) = call_close(&w.lib, &pos_b, &pos_b.s, None, &call, &w.script("KpfResCallClose"), w.payer(&w.f, &f)).unwrap();
    let sg = signed("the position of a written call liquidated under the call", &b, &w.keys);
    assert_eq!((step_b.note.asked, step_b.pay), (-10 * KAS1, 10 * KAS1));
    let note_b = nth(&sg, 2, step_b.note.clone(), 6_620);
    let (b, after_b, books_b, claim_b) = apply_left_option_called(&w.lib, &reserve_a, &books_a, &note_b, NOTE_LIQUIDATE, step_b.young, &w.script("KpfResApplyLeftOptionCalled"), w.payer(&w.f, &f)).unwrap();
    let sg = signed("a step's note of one option leg applied to the called reserve", &b, &w.keys);
    assert_eq!((after_b.dgross, after_b.held, after_b.gross_sum(), books_b.root(), claim_b), (0, 60 * KAS1, 0, b1.root(), None), "no row has a unit, and the reserve holds the 10 KAS more");
    let reserve_b = nth(&sg, 0, after_b, 6_630);
    // No row has a unit: the claim is paid, and the call ends.
    let fl = [KeyUtxo { daa: after_b.claims_time().unwrap() as u64, ..fund(xk(&w.f), 37) }];
    let (b, after_c, paid, left) = call_pay_claim(&w.lib, &reserve_b, &claim_note, &w.script("KpfResCallPay"), w.payer(&w.f, &fl)).unwrap();
    let sg = signed("the claim of the first position paid", &b, &w.keys);
    assert_eq!((paid, left, after_c.held), (30 * KAS1, None, 30 * KAS1));
    // (The payment that makes a claim whole pays its key the part and what the claim's note held, in one output.)
    assert!(pays(&sg, &xk(&w.w), 30 * KAS1 + NOTE_MIN));
    let reserve_c = nth(&sg, 0, after_c, 6_900);
    let (b, ended) = end_call(&w.lib, &reserve_c, &call, &w.script("KpfResCallPay"), w.payer(&w.f, &fl)).unwrap();
    signed("the call ended", &b, &w.keys);
    assert_eq!((ended.called, ended.owed, ended.rows[0].entered, ended.root), (0, 0, 2, b1.root()), "the reserve is not called; its head counts the two leaves of the series listed");
    // A reserve that is not called: neither script applies a note to it.
    let open = OLive { s: Reserve { held: 50 * KAS1, ..s4 }, ..reserve.clone() };
    let own = kpf_protocol::reserve::Left { sid: s4.sid, legs: vec![written_call], key: xk(&w.w), asked: 0 };
    let t = apply_left_option_called_of(&w.lib, &open, &b4, &left_note(&open, &own, 7), &own, own.hash(), NOTE_LEFT_TAG, 0, &[], open.s.left_d(&b4, &own, NOTE_MIN).unwrap().0, 0, None, &w.script("KpfResApplyLeftOptionCalled"), w.payer(&w.f, &f));
    assert!(t.is_err() || !accepted(&t.unwrap(), &w.keys), "KpfResApplyLeftOptionCalled on a reserve that is not called");
    // The note that an option did not enter, on the called reserve: applied, nothing asked.
    let un = kpf_protocol::backed::Unentered { sid: called_s.sid, leg: written_call, key: xk(&w.w) };
    let unote = OLive { s: un, value: NOTE_MIN as u64, id: base.id, op: op(93), daa: 6_640 };
    let (b, after_u, _) = apply_unentered_option_called(&w.lib, &reserve, &b4, &unote, &w.script("KpfResApplyLeftOptionCalled"), w.payer(&w.f, &f)).unwrap();
    signed("the note that an option did not enter applied to the called reserve", &b, &w.keys);
    assert_eq!((after_u.dgross, after_u.owed), (10 * scale, 0));
}

const NOTE_LEFT_TAG: i64 = kpf_protocol::reserve::NOTE_LEFT;

// ----------------------------------------------------------------------------------------------------------------
// 17.8j, C3 (review T18, W2): a note of an option leg that no leaf of the reserve's tree takes is spent
// (`KpfResVoidLeftOption`).

/// A reserve's tree has the series of calls at 11, ten units written. A note of a call at 12 (no leaf of its key: the
/// leaf before is shown), a note of twenty units at 11, and a note of two legs of six at 11 (twelve together) are
/// spent, the reserve as it is. A note the tree takes is not spent. A futures leg named is refused; the option leg of
/// the same note named is taken. Books that are not the reserve's, and another reserve after, are refused.
#[test]
fn a_note_of_an_option_leg_that_no_leaf_takes_is_spent() {
    use kpf_protocol::ledger::{Ledger, Key, OF_CALLS};
    use kpf_protocol::reserve::Left;
    let w = world();
    let base = seeded(&w);
    let h = w.head(0);
    let scale = h.scale;
    let day = 1_000_000;
    let (p11, p12) = (P10 / 10 * 11, P10 / 10 * 12);
    let k11 = Key { market: h.key.market, day, of: OF_CALLS, strike: p11 };
    let f = [fund(xk(&w.f), 36)];
    let opt = |units: i64, strike: i64| XLeg { committee: kpf_protocol::backed::leg_more(6_000, day, strike, KAS1 / 2), ..oleg(&w, 0, 4, units, strike, P10, day, KAS1 / 2) };
    let long = kpf_protocol::backed::leg_entered(&fleg(&w, 0, 10, LONG, P10), 6_000);
    let (s1, b1) = base.s.row_in(&Ledger::opened(), k11, scale, h.price_max, 0, 1, Some(2)).unwrap();
    let s2 = s1.entered(&long, 0, 6_000).unwrap();
    let (s3, b3) = Reserve { cooldown: 0, ..s2 }.entered_d(&b1, &opt(10, p11), 6_000).unwrap();
    assert_eq!(b3.row(&k11).unwrap().gross, 10 * scale);
    let reserve = OLive { s: Reserve { held: 50 * KAS1, ..s3 }, value: (50 * KAS1 + RESERVE_CARRIER) as u64, ..base.clone() };
    let script = w.script("KpfResVoidLeftOption");
    let note = |legs: Vec<XLeg>| Left { sid: reserve.s.sid, legs, key: xk(&w.w), asked: 0 };
    let void = |n: &Left, k: usize, ledger: &Ledger| void_left_option(&w.lib, &reserve, ledger, &left_note(&reserve, n, 7), n, n.hash(), NOTE_LEFT_TAG, 0, k, &script, w.payer(&w.f, &f));
    // Spent: no leaf of the key; more units than the leaf; more units together.
    let unlisted = note(vec![opt(10, p12)]);
    for (what, n) in [("a call at 12, of no leaf", unlisted.clone()), ("twenty units where the leaf has ten", note(vec![opt(20, p11)])), ("two legs of six where the leaf has ten", note(vec![opt(6, p11), opt(6, p11)]))] {
        assert_eq!(reserve.s.gone_at_d(&b3, &n), Some(0), "{what}");
        let b = void(&n, 0, &b3).unwrap_or_else(|e| panic!("{what}: {e:?}"));
        signed(&format!("a note spent: {what}"), &b, &w.keys);
        // (Another reserve after: refused.)
        let mut t = b.clone();
        t.tx.outputs[0].script_public_key = hash_spk(&w.lib, &Reserve { dgross: 0, ..reserve.s }.hash());
        assert!(!accepted(&t, &w.keys), "{what}: another reserve after");
    }
    // A note the tree takes is not spent.
    let good = note(vec![opt(10, p11)]);
    assert_eq!(reserve.s.gone_at_d(&b3, &good), None);
    let t = void(&good, 0, &b3);
    assert!(t.is_err() || !accepted(&t.unwrap(), &w.keys), "a note the tree takes");
    // A futures leg named: refused. The option leg of the same note named: spent.
    let mixed = note(vec![long, opt(10, p12)]);
    assert_eq!(reserve.s.gone_at_d(&b3, &mixed), Some(1));
    let t = void(&mixed, 0, &b3);
    assert!(t.is_err() || !accepted(&t.unwrap(), &w.keys), "a futures leg named");
    signed("a note of a futures leg and an option leg of no leaf spent", &void(&mixed, 1, &b3).unwrap(), &w.keys);
    // Books that are not the reserve's: refused.
    let t = void(&unlisted, 0, &b1);
    assert!(t.is_err() || !accepted(&t.unwrap(), &w.keys), "books that are not the reserve's");
}

// ----------------------------------------------------------------------------------------------------------------
// 17.8j, D1: a reserve's price of a day is written into its books, once (`KpfResWriteExpiry`).

/// A reserve's tree has a series of the day 7,000 and its day's leaf, not written. Beside the committee's note of the
/// market and the day the leaf is written with the price, and the reserve's note of the day is written; a price
/// above the market's limit is written as the limit. Refused: a note of another committee, of another day, of a
/// spread beyond the tolerance; another price in the leaf; a leaf that is written. "None" is written with no note
/// by an input of the fallback's time, and not by one of the block before.
#[test]
fn a_days_leaf_is_written_once_by_the_committees_note_or_none() {
    use kpf_protocol::ledger::{Ledger, DaySaid, Key, OF_CALLS};
    use kpf_protocol::thin::{Day, DAY_MIN};
    let w = world();
    let base = seeded(&w);
    let h = w.head(0);
    let day = 7_000;
    let market = h.key.market;
    let kd = Key::day_of(market, day);
    let f = [fund(xk(&w.f), 36)];
    let (s1, b1) = base.s.row_in(&Ledger::opened(), Key { market, day, of: OF_CALLS, strike: P10 / 10 * 11 }, h.scale, h.price_max, 0, 1, Some(2)).unwrap();
    assert_eq!(b1.row(&kd).unwrap().day_said(), Some(DaySaid::NotWritten));
    let reserve = OLive { s: s1, ..base.clone() };
    let script = w.script("KpfResWriteExpiry");
    let committee = w.markets[0].committee_id;
    let lid = Some(kaspa_hashes::Hash::from_bytes(w.lib));
    let cnote = |c: [u8; 32], d: i64, price: i64, spread: i64| OLive { s: Day { committee: c, market, day: d, price, spread_bps: spread }, value: DAY_MIN as u64, id: lid, op: op(95), daa: 7_100 };
    // The price.
    let n = cnote(committee, day, P10 / 10 * 12, 0);
    let (b, next, after, note) = write_expiry(&w.lib, &reserve, &b1, &script, market, day, Some((&n, SEED)), w.payer(&w.f, &f)).unwrap();
    let sg = signed("a day's leaf written with the committee's price", &b, &w.keys);
    assert_eq!((after.row(&kd).unwrap().day_said(), note.price, note.none, next.root), (Some(DaySaid::Price(P10 / 10 * 12)), P10 / 10 * 12, false, after.root()));
    assert_eq!(sg.tx.outputs[3].script_public_key, expiry_price_spk(&note));
    // (Another price in the leaf, and in the reserve's note: refused.)
    let (wn, wb, wnote) = reserve.s.day_in(&b1, market, day, Some(P10)).map(|(s, b, n)| (s, b, n)).unwrap();
    let _ = wb;
    for (what, t) in [("another price in the leaf", write_expiry_as(&w.lib, &reserve, &b1, &script, market, day, Some((&n, SEED)), wn, note, w.payer(&w.f, &f))), ("another price in the reserve's note", write_expiry_as(&w.lib, &reserve, &b1, &script, market, day, Some((&n, SEED)), next, wnote, w.payer(&w.f, &f)))] {
        assert!(t.is_err() || !accepted(&t.unwrap(), &w.keys), "{what}");
    }
    // A price above the market's limit: the limit.
    let high = cnote(committee, day, h.price_max + 5, 0);
    let (b, _, after_h, note_h) = write_expiry(&w.lib, &reserve, &b1, &script, market, day, Some((&high, SEED)), w.payer(&w.f, &f)).unwrap();
    signed("a day's price above the market's limit written as the limit", &b, &w.keys);
    assert_eq!((after_h.row(&kd).unwrap().day_said(), note_h.price), (Some(DaySaid::Price(h.price_max)), h.price_max));
    // Refused: another committee's note; a note of another day; a spread beyond the tolerance.
    for (what, bad) in [("another committee's note", cnote([0x77; 32], day, P10, 0)), ("a note of another day", cnote(committee, day + 1, P10, 0)), ("a spread beyond the tolerance", cnote(committee, day, P10, reserve.s.t.g_bps))] {
        let (nx, _, nt) = reserve.s.day_in(&b1, market, day, Some(bad.s.price)).unwrap();
        let t = write_expiry_as(&w.lib, &reserve, &b1, &script, market, day, Some((&bad, SEED)), nx, nt, w.payer(&w.f, &f));
        assert!(t.is_err() || !accepted(&t.unwrap(), &w.keys), "{what}");
    }
    // Written once: neither a price nor "none" after.
    let reserve2 = nth(&sg, 0, next, 7_200);
    assert!(write_expiry(&w.lib, &reserve2, &after, &script, market, day, Some((&n, SEED)), w.payer(&w.f, &f)).is_err());
    assert!(write_expiry(&w.lib, &reserve2, &after, &script, market, day, None, w.payer(&w.f, &f)).is_err());
    let (nx, _, nt) = reserve.s.day_in(&b1, market, day, None).unwrap();
    let t = write_expiry_as(&w.lib, &reserve2, &after, &script, market, day, None, Reserve { root: nx.root, ..reserve2.s }, nt, w.payer(&w.f, &f));
    assert!(t.is_err() || !accepted(&t.unwrap(), &w.keys), "none over a price");
    // "None": by an input of the fallback's time, not of the block before.
    let at = reserve.s.day_fallback(day).unwrap() as u64;
    let late = [KeyUtxo { daa: at, ..fund(xk(&w.f), 37) }];
    let (b, next_n, after_n, note_n) = write_expiry(&w.lib, &reserve, &b1, &script, market, day, None, w.payer(&w.f, &late)).unwrap();
    signed("a day's leaf written with none", &b, &w.keys);
    assert_eq!((after_n.row(&kd).unwrap().day_said(), note_n.none, note_n.price, next_n.root), (Some(DaySaid::None), true, 0, after_n.root()));
    let early = [KeyUtxo { daa: at - 1, ..fund(xk(&w.f), 37) }];
    let (b, _, _, _) = write_expiry(&w.lib, &reserve, &b1, &script, market, day, None, w.payer(&w.f, &early)).unwrap();
    assert!(!accepted(&b, &w.keys), "none before the fallback's time");
}

// ----------------------------------------------------------------------------------------------------------------
// 17.8j, D2 (after review T19, X3): a dated row of an ended day in a trace (`KpfResAnswerRowOption`).

/// The clearing side wrote 30 calls at 9 of a day that has ended. No withdrawal is traced while the row has a unit,
/// whatever its day's leaf says, and a withdrawal that counts the row is answered wrong at it. A call counts the row by
/// its leaf: written with the price 10, what the calls are worth exercised there against the reserve, 30 KAS, and
/// nothing asked; written "none", what the legs were entered at; not written, as a row of a day to come. Every
/// point of a call is answered right, and wrong by nobody.
#[test]
fn a_dated_row_of_an_ended_day_is_counted_by_its_days_leaf() {
    use kpf_protocol::ledger::{Ledger, Key, Row, OF_CALLS};
    use kpf_protocol::reserve::trace_dated_point;
    let w = world();
    let h = w.head(0);
    let (scale, limit, market) = (h.scale, h.price_max, h.key.market);
    let base = bare(&w);
    let key = Key { market, day: T0 - 10, of: OF_CALLS, strike: P10 / 10 * 9 };
    let kd = Key::day_of(market, key.day);
    let (s0, mut b0) = base.s.row_in(&Ledger::opened(), key, scale, limit, 0, 1, Some(2)).unwrap();
    let at = b0.place_of(&key).unwrap();
    b0.leaves[at] = Some(Row { net: -30 * scale, gross: 30 * scale, entered: -5 * KAS1, ..b0.leaves[at].unwrap() });
    let f = [fund(xk(&w.w), 32)];
    let row_d = w.script("KpfResAnswerRowOption");
    let reserve_of = |b: &Ledger| OLive { s: Reserve { root: b.root(), dgross: 30 * scale, basis: -100 * KAS1, ..s0 }, ..base.clone() };
    for (what, b, adds) in [("a price", b0.moved(&kd, 0, 0, P10).unwrap(), Some(-30 * KAS1)), ("none", b0.moved(&kd, 1, 0, 0).unwrap(), Some(-5 * KAS1)), ("not written", b0.clone(), None)] {
        let reserve = reserve_of(&b);
        let s = &reserve.s;
        let (dst, dd) = s.draw(KAS1, PRICES, T0, reserve.value as i64).unwrap();
        // A withdraw: none is traced, and one that counts the row as a call would is answered wrong at the row.
        assert!(s.traced_with(&b, &dd, false, T0).is_none(), "{what}: no withdrawal is traced");
        let lie = s.traced_with(&b, &dd, true, T0).unwrap();
        let q = w.pointed(&w.stated(&reserve, &Statement { arg: lie.arg(), ..dst }, &lie.said()), trace_dated_point(2));
        let (bb, right) = reserve_answer_row_option(&w.lib, &q, s, &b, &lie, 2, &row_d, xk(&w.w), w.payer(&w.w, &f), None).unwrap();
        assert!(!right, "{what}");
        signed(&format!("a withdrawal over a row of an ended day ({what}) answered wrong"), &bb, &w.keys);
        // A call.
        let (st0, d) = (Statement { kind: kpf_protocol::reserve::KIND_CALL, bond: s.call_bond(), stater_key: xk(&w.w), ..dst }, Draw { amount: 0, ..dd });
        let t = s.traced_with(&b, &d, true, T0).unwrap();
        // (The head's leaf, the row, the day's leaf.)
        assert_eq!(t.dated.len(), 3);
        let (head, row) = (t.dated[0], t.dated[1]);
        match adds {
            Some(a) => assert_eq!((row.sn - head.sn, row.wg - head.wg, row.ro, row.at), (a, 0, 0, 0), "{what}"),
            None => assert!(row.wg > head.wg, "{what}: a call counts it as a row of a day to come"),
        }
        let st = Statement { arg: t.arg(), ..st0 };
        let live = w.stated(&reserve, &st, &t.said());
        for k in 1..=4i64 {
            let q = w.pointed(&live, trace_dated_point(k as usize));
            let (bb, right) = reserve_answer_row_option(&w.lib, &q, s, &b, &t, k, &row_d, xk(&w.w), w.payer(&w.w, &f), None).unwrap();
            assert!(right, "{what}: {k}");
            signed(&format!("the dated row {k} of a call over an ended day ({what}) answered right"), &bb, &w.keys);
            let forced = reserve_answer_row_option(&w.lib, &q, s, &b, &t, k, &row_d, xk(&w.w), w.payer(&w.w, &f), Some(false));
            assert!(forced.is_err() || !accepted(&forced.unwrap().0, &w.keys), "{what}: the dated row {k} answered wrong");
        }
        // (A KAS more in the row's sum: wrong at its point.)
        let mut lie = t.clone();
        lie.dated[1].sn += KAS1;
        let q = w.pointed(&w.stated(&reserve, &Statement { arg: lie.arg(), ..st0 }, &lie.said()), trace_dated_point(2));
        let (bb, right) = reserve_answer_row_option(&w.lib, &q, s, &b, &lie, 2, &row_d, xk(&w.w), w.payer(&w.w, &f), None).unwrap();
        assert!(!right && accepted(&bb, &w.keys), "{what}: a KAS more in the row's sum");
    }
}

// ----------------------------------------------------------------------------------------------------------------
// 17.8j, D3 (after review T19, X1 and X2): an ended option leg leaves its position at its day's price (`KpfBackedExpireLeg`).

/// A call at 11 of ten units is held by one position (beside a long) and written by another; entries at 10, a
/// premium of 5 KAS. Its day's leaf is written with 12. The held one: it gained 10 and pays its premium: the reserve
/// pays 5 KAS into the position, which keeps its long; a reserve that holds 3 pays 3 and owes the rest by a note; a
/// called reserve as well. The written one: it lost 10, which its coins pay the reserve; a position of 5 KAS pays what
/// it has above a note's least and owes the rest. By "none" a leg leaves with nothing paid. Refused: a leaf not
/// written, a futures leg named, another position or another reserve after.
#[test]
fn an_ended_option_leg_leaves_its_position_at_its_days_price() {
    use kpf_protocol::ledger::{Ledger, Key, OF_CALLS};
    let w = world();
    let base = seeded(&w);
    let h = w.head(0);
    let scale = h.scale;
    let market = h.key.market;
    let day = 6_400;
    let (p11, p12) = (P10 / 10 * 11, P10 / 10 * 12);
    let k11 = Key { market, day, of: OF_CALLS, strike: p11 };
    let f = [fund(xk(&w.f), 36)];
    let long = kpf_protocol::backed::leg_entered(&fleg(&w, 0, 10, LONG, P10), 6_000);
    let opt = |way: i64| XLeg { committee: kpf_protocol::backed::leg_more(6_000, day, p11, KAS1 / 2), ..oleg(&w, 0, way, 10, p11, P10, day, KAS1 / 2) };
    let (held_call, written_call) = (opt(3), opt(4));
    let (s1, b1) = base.s.row_in(&Ledger::opened(), k11, scale, h.price_max, 0, 1, Some(2)).unwrap();
    let s2 = s1.entered(&long, 0, 6_000).unwrap();
    let (s3, b3) = Reserve { cooldown: 0, ..s2 }.entered_d(&b1, &held_call, 6_000).unwrap();
    let (s4, b4) = Reserve { cooldown: 0, ..s3 }.entered_d(&b3, &written_call, 6_000).unwrap();
    let script = w.script("KpfBackedExpireLeg");
    let live = |s: Reserve| OLive { s, value: (s.held + RESERVE_CARRIER) as u64, ..base.clone() };
    // Before the leaf is written: no leg leaves.
    let unwritten = live(Reserve { held: 50 * KAS1, ..s4 });
    let pos_a = cov(&w, &unwritten, &[long, held_call], 60 * KAS1);
    assert!(expire_leg(&w.lib, &unwritten, &b4, &pos_a, 1, &script, w.payer(&w.f, &f)).is_err(), "a leaf not written");
    // The leaf written with 12.
    let (s5, b5, _) = unwritten.s.day_in(&b4, market, day, Some(p12)).unwrap();
    let reserve = live(s5);
    assert!(expire_leg(&w.lib, &reserve, &b5, &pos_a, 0, &script, w.payer(&w.f, &f)).is_err(), "a futures leg named");
    let (b, next, after, pos, delta, claim) = expire_leg(&w.lib, &reserve, &b5, &pos_a, 1, &script, w.payer(&w.f, &f)).unwrap();
    let sg = signed("an ended held call leaves its position: the reserve pays what it gained less its premium", &b, &w.keys);
    assert_eq!((delta, pos.a_margin, pos.legs.clone(), next.held, next.dgross, after.row(&k11).unwrap().net, claim), (5 * KAS1, 65 * KAS1, vec![long], 45 * KAS1, 10 * scale, 10 * scale, None));
    assert_eq!((sg.tx.outputs[0].value, sg.tx.outputs[2].value), ((45 * KAS1 + RESERVE_CARRIER) as u64, (65 * KAS1) as u64));
    for (what, o, wrong) in [("a KAS more in the position", 2usize, kpf_protocol::thin::Position { a_margin: pos.a_margin + KAS1, ..pos.clone() }.hash()), ("the leg still in the position", 2, pos_a.s.hash()), ("the reserve holding what it held", 0, Reserve { held: reserve.s.held, ..next }.hash()), ("the row as it was", 0, Reserve { root: reserve.s.root, ..next }.hash())] {
        let mut t = b.clone();
        t.tx.outputs[o].script_public_key = hash_spk(&w.lib, &wrong);
        assert!(!accepted(&t, &w.keys), "{what}");
    }
    // (The leg at another price: what the model has with 11 written is refused by the books of 12.)
    let (s11, b11, _) = unwritten.s.day_in(&b4, market, day, Some(p11)).unwrap();
    let (n11, _, a11, d11, _) = live(s11).s.day_end(&b11, &pos_a.s, 1, pos_a.value as i64, pos_a.daa as i64).unwrap();
    let t = expire_leg_as(&w.lib, &reserve, &b5, &pos_a, 1, Reserve { root: next.root, ..n11 }, &a11, d11, None, &script, w.payer(&w.f, &f));
    assert!(t.is_err() || !accepted(&t.unwrap(), &w.keys), "the leg at another price than the leaf's");
    // A reserve that holds 3 KAS: it pays 3 into the position and owes the rest, 2, by a note to the user's key (X2);
    // not where the position has a leg that may lose (X8).
    let short = live(Reserve { held: 3 * KAS1, ..s5 });
    assert!(expire_leg(&w.lib, &short, &b5, &pos_a, 1, &script, w.payer(&w.f, &f)).is_err(), "the rest of a position with a long");
    let (na, _, aa, da, ca) = live(Reserve { held: 100 * KAS1, ..s5 }).s.day_end(&b5, &pos_a.s, 1, pos_a.value as i64, pos_a.daa as i64).unwrap();
    let forced = expire_leg_as(&w.lib, &short, &b5, &pos_a, 1, Reserve { held: 0, owed: na.owed + 2 * KAS1, ..na }, &kpf_protocol::thin::Position { a_margin: aa.a_margin - 2 * KAS1, ..aa.clone() }, da - 2 * KAS1, Some(kpf_protocol::reserve::Claim { sid: na.sid, key: xk(&w.w), amount1: 2 * KAS1, paid1: 0, amount2: 0, paid2: 0 }), &script, w.payer(&w.f, &f));
    assert!(ca.is_none() && (forced.is_err() || !accepted(&forced.unwrap(), &w.keys)), "the rest of a position with a long, at the engine");
    let pos_a = cov(&w, &short, &[held_call], 60 * KAS1);
    let (b, next_s, _, pos_s, delta_s, claim_s) = expire_leg(&w.lib, &short, &b5, &pos_a, 0, &script, w.payer(&w.f, &f)).unwrap();
    let sg_s = signed("an ended held call of a reserve that holds less: what it holds, and an IOU", &b, &w.keys);
    let claim_s = claim_s.expect("an IOU");
    assert_eq!((delta_s, pos_s.a_margin, next_s.held, next_s.owed - short.s.owed, claim_s.amount1, claim_s.key), (3 * KAS1, 63 * KAS1, 0, 2 * KAS1, 2 * KAS1, xk(&w.w)));
    assert_eq!(sg_s.tx.outputs[3].script_public_key, hash_spk(&w.lib, &claim_s.hash()));
    let t = expire_leg_as(&w.lib, &short, &b5, &pos_a, 0, next_s, &pos_s, delta_s, None, &script, w.payer(&w.f, &f));
    assert!(t.is_err() || !accepted(&t.unwrap(), &w.keys), "the rest with no note");
    // A called reserve as well (X1): the leg leaves at its day's price, not at a call's.
    // The reserve pays nothing under a call: what the leg gained is a claim of the first class (X6). Not while the
    // position has a leg a step takes (X8), and no leg of a day after the call's time (X7).
    let called = live(Reserve { called: 6_450, ..s5 });
    let (b, next_c, _, pos_c, delta_c, claim_c) = expire_leg(&w.lib, &called, &b5, &pos_a, 0, &script, w.payer(&w.f, &f)).unwrap();
    signed("an ended held call leaves its position under a call, at its day's price: a claim", &b, &w.keys);
    assert_eq!((delta_c, pos_c.a_margin, next_c.called, next_c.held, next_c.owed - called.s.owed, claim_c.map(|c| c.amount1)), (0, 60 * KAS1, 6_450, 50 * KAS1, 5 * KAS1, Some(5 * KAS1)));
    let with_long = cov(&w, &called, &[long, held_call], 60 * KAS1);
    assert!(expire_leg(&w.lib, &called, &b5, &with_long, 1, &script, w.payer(&w.f, &f)).is_err(), "under a call, a position with a leg a step takes");
    let early = live(Reserve { called: 6_300, ..s5 });
    assert!(expire_leg(&w.lib, &early, &b5, &pos_a, 0, &script, w.payer(&w.f, &f)).is_err(), "under a call, a leg of a day after the call's time");
    let (ne, _, ae, de, ce) = reserve.s.day_end(&b5, &pos_a.s, 0, pos_a.value as i64, pos_a.daa as i64).unwrap();
    let forced = expire_leg_as(&w.lib, &early, &b5, &pos_a, 0, Reserve { called: 6_300, ..ne }, &ae, de, ce, &script, w.payer(&w.f, &f));
    assert!(forced.is_err() || !accepted(&forced.unwrap(), &w.keys), "under a call, a leg of a day after the call's time, at the engine");
    // A position of 5 KAS with both legs, under a call (X9): the held one first. What it gained, 5, is no note to
    // the key while the other ended leg is left: the reserve owes it to the position. The written one then lost 10:
    // the 5 pay first, the coins 4.8, and 0.2 is owed. In the other order the same is left.
    let both = cov(&w, &called, &[held_call, written_call], 5 * KAS1);
    let (b, nx1, bx1, ax1, dx1, cx1) = expire_leg(&w.lib, &called, &b5, &both, 0, &script, w.payer(&w.f, &f)).unwrap();
    let sgx = signed("under a call, an ended leg that gained beside one that lost: held in the position", &b, &w.keys);
    assert_eq!((dx1, ax1.b_margin, cx1, nx1.owed - called.s.owed, sgx.tx.outputs.len() >= 3), (0, -5 * KAS1, None, 5 * KAS1, true));
    let (sx, axl) = (nth(&sgx, 0, nx1, 6_460), nth(&sgx, 2, ax1.clone(), 6_460));
    let (b, nx2, _, ax2, dx2, cx2) = expire_leg(&w.lib, &sx, &bx1, &axl, 0, &script, w.payer(&w.f, &f)).unwrap();
    signed("under a call, the leg that lost is ended after: what the reserve owed the position pays first", &b, &w.keys);
    assert_eq!((dx2, ax2.a_margin, ax2.b_margin, ax2.legs.len(), cx2, nx2.owed, nx2.held), (-(5 * KAS1 - NOTE_MIN), NOTE_MIN, NOTE_MIN, 0, None, called.s.owed, called.s.held + 5 * KAS1 - NOTE_MIN));
    let (_, _, ay1, _, cy1) = called.s.day_end(&b5, &both.s, 1, both.value as i64, both.daa as i64).unwrap();
    // (Review T20, Y3: the leg that lost, first, takes no coin while the other is left: its 10 are owed, whole.)
    assert_eq!((ay1.a_margin, ay1.b_margin), (5 * KAS1, 10 * KAS1));
    let (ny2, _, ay2, _, cy2) = { let (n1, b1x, _, _, _) = called.s.day_end(&b5, &both.s, 1, both.value as i64, both.daa as i64).unwrap(); n1.day_end(&b1x, &ay1, 0, both.value as i64, both.daa as i64).unwrap() };
    assert_eq!((cy1, cy2, ay2.b_margin, ay2.legs.len(), ny2.owed, ny2.held), (None, None, NOTE_MIN, 0, called.s.owed, called.s.held + 5 * KAS1 - NOTE_MIN), "the other order leaves the same");
    // The written one: it lost 10, which its coins pay.
    let reserve2 = nth(&sg, 0, next, 6_500);
    let pos_b = cov(&w, &reserve2, &[written_call], 40 * KAS1);
    let (b, next2, after2, pos2, delta2, _) = expire_leg(&w.lib, &reserve2, &after, &pos_b, 0, &script, w.payer(&w.f, &f)).unwrap();
    signed("an ended written call leaves its position: its coins pay what it lost", &b, &w.keys);
    assert_eq!((delta2, pos2.a_margin, pos2.legs.len(), pos2.b_margin, next2.held, next2.dgross, after2.root()), (-10 * KAS1, 30 * KAS1, 0, 0, 55 * KAS1, 0, b1.moved(&Key::day_of(market, day), 0, 0, p12).unwrap().root()));
    // A position of 5 KAS: it pays what it has above a note's least, and owes the rest.
    let poor = cov(&w, &reserve2, &[written_call], 5 * KAS1);
    let (b, next3, _, pos3, delta3, _) = expire_leg(&w.lib, &reserve2, &after, &poor, 0, &script, w.payer(&w.f, &f)).unwrap();
    signed("an ended written call of a position that cannot pay: what it has, and the rest owed", &b, &w.keys);
    assert_eq!((delta3, pos3.a_margin, pos3.b_margin, next3.held), (-(5 * KAS1 - NOTE_MIN), NOTE_MIN, 5 * KAS1 + NOTE_MIN, 50 * KAS1 - NOTE_MIN));
    assert_eq!(pos3.b_counter_margin, poor.daa as i64 + poor.s.t.late_daa + poor.s.dispute_period);
    // By "none": nothing gained or lost, and no premium paid.
    let (sn, bn, _) = unwritten.s.day_in(&b4, market, day, None).unwrap();
    let reserve_n = live(sn);
    let (b, next_n, _, pos_n, delta_n, _) = expire_leg(&w.lib, &reserve_n, &bn, &pos_a, 0, &script, w.payer(&w.f, &f)).unwrap();
    signed("an ended held call leaves by none", &b, &w.keys);
    assert_eq!((delta_n, pos_n.a_margin, pos_n.legs.len(), next_n.held), (0, 60 * KAS1, 0, 50 * KAS1));
}

// ---------------------------------------------------------------- an order as an object (docs 15.13)

/// A reserve-backed position is offered by its user for a price: the position again, its time a max delay after, and the
/// note of the offer, which is of that state. Whoever pays the price takes it, a max delay after, and signs; the
/// user is paid the price and what the note held. The key of a note spends it. A note is of one state of one
/// position: of the position changed, nobody takes it.
#[test]
fn a_position_is_offered_and_taken_or_its_offer_is_spent() {
    use kpf_protocol::backed::Offer;
    let w = world();
    let base = seeded(&w);
    let l1 = fleg(&w, 0, 10, LONG, P10);
    let reserve = OLive { s: base.s.booked(&l1).unwrap(), ..base.clone() };
    let a1 = cov(&w, &reserve, &[l1], 20 * KAS1);
    let late = a1.s.t.late_daa;
    let script = w.script("KpfOfferPlace");
    let (take_script, off_script) = (w.script("KpfOfferTake"), w.script("KpfOfferCancel"));
    let ff = [fund(xk(&w.f), 36)];
    let mut only_f = KeySet::new();
    only_f.add_keypair(w.f);
    // The user offers it for 7 KAS (anyone funds; the user signs).
    let (b, offered, offer) = offer_place(&w.lib, &a1, &script, 7 * KAS1, w.payer(&w.f, &ff)).unwrap();
    let sg = signed("a position offered", &b, &w.keys);
    assert_eq!(offered, Position { cooldown: a1.daa as i64 + late, ..a1.s.clone() });
    assert_eq!(offer, Offer { sid: reserve.s.sid, position: offered.hash(), key: xk(&w.w), price: 7 * KAS1 });
    assert_eq!((sg.tx.outputs[0].value, sg.tx.outputs[2].value), (a1.value, NOTE_MIN as u64));
    for (what, other) in [("another price", Offer { price: 6 * KAS1, ..offer }), ("of the position as it was", Offer { position: a1.s.hash(), ..offer }), ("another key", Offer { key: xk(&w.f), ..offer }), ("another reserve", Offer { sid: [0x44; 32], ..offer })] {
        let mut t = b.clone();
        t.tx.outputs[2].script_public_key = hash_spk(&w.lib, &other.hash());
        assert!(!accepted(&t, &w.keys), "a note of {what}");
    }
    for (what, other) in [("handed over", Position { a_key: xk(&w.f), ..offered.clone() }), ("with no time written", a1.s.clone()), ("with a coin more", Position { a_margin: offered.a_margin + 1, ..offered.clone() })] {
        let mut t = b.clone();
        t.tx.outputs[0].script_public_key = hash_spk(&w.lib, &other.hash());
        assert!(!accepted(&t, &w.keys), "the position {what} by an offer");
    }
    let mut t = b.clone();
    t.tx.outputs[2].value -= 1;
    assert!(!accepted(&t, &w.keys), "a note that holds less than a note's least");
    assert!(b.sign(&only_f).is_err() || !accepted(&b, &only_f), "offered without its user's signature");
    assert!(offer_place(&w.lib, &a1, &script, NOTE_MIN - 1, w.payer(&w.f, &ff)).is_err(), "a price no output pays");
    // Taken: not in the block of the offer; a max delay after, by whoever signs and pays.
    let landed = a1.daa + 10;
    let (pos, note) = (nth(&sg, 0, offered.clone(), landed), nth(&sg, 2, offer, landed));
    let old = [KeyUtxo { daa: landed, ..fund(xk(&w.f), 37) }];
    assert!(offer_take(&w.lib, &pos, &note, &take_script, xk(&w.f), w.payer(&w.f, &old)).is_err(), "taken before the position's time");
    let new = [KeyUtxo { daa: offered.cooldown as u64, ..fund(xk(&w.f), 38) }];
    let (b, mine) = offer_take(&w.lib, &pos, &note, &take_script, xk(&w.f), w.payer(&w.f, &new)).unwrap();
    let sg2 = signed("an offered position taken", &b, &w.keys);
    assert_eq!(mine, Position { a_key: xk(&w.f), cooldown: offered.cooldown.max(landed as i64 + late), ..offered.clone() });
    assert_eq!((sg2.tx.outputs[0].value, &sg2.tx.outputs[0].script_public_key), (a1.value, &hash_spk(&w.lib, &mine.hash())));
    assert!(pays(&sg2, &xk(&w.w), 7 * KAS1 + NOTE_MIN), "the user is paid the price and what the note held");
    let last = b.tx.outputs.len() - 1;
    let mut t = b.clone();
    t.tx.outputs[last].value -= 1;
    assert!(!accepted(&t, &w.keys), "the user paid a sompi less");
    let mut t = b.clone();
    t.tx.outputs[last].script_public_key = t.tx.outputs[2].script_public_key.clone();
    assert!(!accepted(&t, &w.keys), "the price paid to another key");
    for (what, other) in [("a coin more in it", Position { a_margin: mine.a_margin + 1, ..mine.clone() }), ("no time written", Position { cooldown: offered.cooldown - 1, ..mine.clone() }), ("its user's key still", offered.clone())] {
        let mut t = b.clone();
        t.tx.outputs[0].script_public_key = hash_spk(&w.lib, &other.hash());
        assert!(!accepted(&t, &w.keys), "taken, {what}");
    }
    let mut t = b.clone();
    t.tx.outputs[0].value -= 1;
    assert!(!accepted(&t, &w.keys), "the position holds a sompi less");
    // (The same transaction with the taker's coin a block older: refused at the engine.)
    let mut t = b.clone();
    for e in t.entries.iter_mut().skip(3).take(1) {
        e.block_daa_score = offered.cooldown as u64 - 1;
    }
    assert!(!accepted(&t, &w.keys), "the taker's coin landed before the position's time");
    // Whoever takes it signs: the user's key and a coin of the user's withdrawal it for nobody else.
    let fw = [KeyUtxo { daa: offered.cooldown as u64, ..fund(xk(&w.w), 39) }];
    let mut only_w = KeySet::new();
    only_w.add_keypair(w.w);
    let (t, _) = offer_take(&w.lib, &pos, &note, &take_script, xk(&w.f), w.payer(&w.w, &fw)).unwrap();
    assert!(t.sign(&only_w).is_err() || !accepted(&t, &only_w), "taken for a key that did not sign");
    // The position changed (an addition): the note is of no position, and nobody takes it.
    let changed = OLive { s: Position { a_margin: offered.a_margin + KAS1, ..offered.clone() }, ..pos.clone() };
    assert!(offer_take(&w.lib, &changed, &note, &take_script, xk(&w.f), w.payer(&w.f, &new)).is_err());
    // The key of the note spends it; another key does not.
    let b = offer_cancel(&w.lib, &note, &off_script, w.payer(&w.f, &ff)).unwrap();
    signed("an offer spent by its key", &b, &w.keys);
    assert!(b.sign(&only_f).is_err() || !accepted(&b, &only_f), "an offer spent without its key's signature");
}

// ---------------------------------------------------------------- a bid as an object (docs 15.14)

/// Coins that wait for a position. A bid is opened through an anchor; the user of a position of one futures leg of
/// the bid's description hands it to the bidder's key by its own signature alone and is paid the position's coins
/// and what the leg gained at the bid's price; the bid goes on with the units less; the bidder spends it.
#[test]
fn a_bid_is_opened_filled_part_by_part_and_spent() {
    use kpf_protocol::backed::Bid;
    let w = world();
    let base = seeded(&w);
    let (l1, l2, l3) = (fleg(&w, 0, 10, LONG, P10), fleg(&w, 0, 2, LONG, P10), fleg(&w, 0, 5, SHORT, P10));
    let reserve = OLive { s: base.s.booked(&l1).unwrap().booked(&l2).unwrap().booked(&l3).unwrap(), ..base.clone() };
    let script = w.script("KpfBidPlace");
    let (fill_script, off_script) = (w.script("KpfBidHit"), w.script("KpfBidCancel"));
    let ff = [fund(xk(&w.f), 36)];
    let fw = [fund(xk(&w.w), 37)];
    let (mut only_w, mut only_f) = (KeySet::new(), KeySet::new());
    only_w.add_keypair(w.w);
    only_f.add_keypair(w.f);
    let a1 = cov(&w, &reserve, &[l1], 20 * KAS1);
    let late = a1.s.t.late_daa;
    // The funder's bid: longs of the market, 12 units at 12 KAS a unit; coins a unit 3 KAS at the most, worth a
    // unit 1 KAS at the least; 100 KAS in it.
    let bid = Bid { sid: reserve.s.sid, key: xk(&w.f), tpl: Bid::template(&a1.s.terms(), &l1), direction: LONG, price: P10 / 10 * 12, left: 12 * l1.scale, cmax: 3 * KAS1, floor: KAS1, fmax: 0, upto: 0 };
    let anchor: Anchor = OLive { s: (), value: KAS1 as u64, id: reserve.id, op: op(81), daa: 6_000 };
    let b = bid_place(&w.lib, &anchor, &script, &bid, 100 * KAS1 as u64, w.payer(&w.f, &ff)).unwrap();
    let sg = signed("a bid opened through an anchor", &b, &w.keys);
    let at = sg.tx.outputs.iter().position(|o| o.script_public_key == hash_spk(&w.lib, &bid.hash())).expect("the bid");
    assert_eq!(sg.tx.outputs[at].value, 100 * KAS1 as u64);
    for (what, other) in [("of no way", Bid { direction: 3, ..bid }), ("of no price", Bid { price: 0, ..bid }), ("of no unit", Bid { left: 0, ..bid })] {
        assert!(bid_place(&w.lib, &anchor, &script, &other, 100 * KAS1 as u64, w.payer(&w.f, &ff)).is_err(), "a bid {what}");
        let mut t = b.clone();
        t.tx.outputs[at].script_public_key = hash_spk(&w.lib, &other.hash());
        assert!(!accepted(&t, &w.keys), "a bid {what}, at the engine");
    }
    let live_bid = nth(&sg, at, bid, 6_010);
    // The watcher's position of the long of ten from 10, 20 KAS of coins: at 12 it is worth 40. Its user signs, and
    // nobody else.
    let (b, mine, after, pay) = bid_hit(&w.lib, &a1, &live_bid, &fill_script, w.payer(&w.w, &fw)).unwrap();
    let sg2 = signed("a position handed to a bid", &b, &w.keys);
    assert!(accepted(&b, &only_w), "the bidder does not sign a fill");
    assert_eq!((pay, after, mine.clone()), (40 * KAS1, Bid { left: 2 * l1.scale, ..bid }, Position { a_key: xk(&w.f), cooldown: a1.daa as i64 + late, ..a1.s.clone() }));
    assert_eq!((sg2.tx.outputs[0].value, &sg2.tx.outputs[0].script_public_key), (a1.value, &hash_spk(&w.lib, &mine.hash())));
    assert_eq!((sg2.tx.outputs[2].value, &sg2.tx.outputs[2].script_public_key), (60 * KAS1 as u64, &hash_spk(&w.lib, &after.hash())));
    assert!(pays(&sg2, &xk(&w.w), 40 * KAS1), "the user is paid its coins and what the leg gained at the bid's price");
    let last = b.tx.outputs.len() - 1;
    let tampered: Vec<(&str, Box<dyn Fn(&mut OBuilt)>)> = vec![
        ("the user paid a sompi less", Box::new(|t: &mut OBuilt| t.tx.outputs[last].value -= 1)),
        ("the user's payment to the bidder", Box::new(|t: &mut OBuilt| t.tx.outputs[last].script_public_key = p2pk_spk(&xk(&w.f)))),
        ("the bid holding a sompi less", Box::new(|t: &mut OBuilt| t.tx.outputs[2].value -= 1)),
        ("the bid with its units as they were", Box::new(|t: &mut OBuilt| t.tx.outputs[2].script_public_key = hash_spk(&w.lib, &bid.hash()))),
        ("the bid at another price", Box::new(|t: &mut OBuilt| t.tx.outputs[2].script_public_key = hash_spk(&w.lib, &Bid { price: bid.price + 1, ..after }.hash()))),
        ("the bid in another key's name", Box::new(|t: &mut OBuilt| t.tx.outputs[2].script_public_key = hash_spk(&w.lib, &Bid { key: xk(&w.w), ..after }.hash()))),
        ("the position still its user's", Box::new(|t: &mut OBuilt| t.tx.outputs[0].script_public_key = hash_spk(&w.lib, &Position { cooldown: mine.cooldown, ..a1.s.clone() }.hash()))),
        ("the position with a coin more", Box::new(|t: &mut OBuilt| t.tx.outputs[0].script_public_key = hash_spk(&w.lib, &Position { a_margin: mine.a_margin + 1, ..mine.clone() }.hash()))),
        ("the position holding a sompi less", Box::new(|t: &mut OBuilt| t.tx.outputs[0].value -= 1)),
    ];
    for (what, f) in &tampered {
        let mut t = b.clone();
        f(&mut t);
        assert!(!accepted(&t, &w.keys), "{what}");
    }
    let (t, ..) = bid_hit(&w.lib, &a1, &live_bid, &fill_script, w.payer(&w.f, &ff)).unwrap();
    assert!(t.sign(&only_f).is_err() || !accepted(&t, &only_f), "handed to a bid without its user's signature");
    // What a bid does not take.
    let no = |a: &OLive<Position>, bd: &OLive<Bid>| bid_hit(&w.lib, a, bd, &fill_script, w.payer(&w.w, &fw)).is_err();
    let of = |legs: &[XLeg], coins: i64| cov(&w, &reserve, legs, coins);
    assert!(no(&of(&[l3], 20 * KAS1), &live_bid), "a short");
    assert!(no(&of(&[l1, l2], 20 * KAS1), &live_bid), "two legs");
    assert!(no(&of(&[fleg(&w, 0, 13, LONG, P10)], 20 * KAS1), &live_bid), "more units than it still takes");
    assert!(no(&of(&[l1], 31 * KAS1), &live_bid), "more coins a unit than it takes");
    assert!(no(&of(&[fleg(&w, 0, 10, LONG, P10 / 10 * 13)], 19 * KAS1), &live_bid), "worth less a unit than its floor at its price");
    assert!(no(&of(&[fleg(&w, 1, 10, LONG, P10)], 20 * KAS1), &live_bid), "another market");
    let owing = OLive { s: Position { b_margin: 1, ..a1.s.clone() }, ..a1.clone() };
    assert!(no(&owing, &live_bid), "a position that owes");
    let owed = OLive { s: Position { b_margin: -1, ..a1.s.clone() }, ..a1.clone() };
    assert!(no(&owed, &live_bid), "a position that is owed");
    let elsewhere = OLive { s: Position { reserve: Some([0x44; 32]), ..a1.s.clone() }, ..a1.clone() };
    assert!(no(&elsewhere, &live_bid), "another reserve's");
    let poor = OLive { value: 30 * KAS1 as u64, ..live_bid.clone() };
    assert!(no(&a1, &poor), "a bid that does not hold what the position is worth");
    // The rest of it: two units more, and then no unit.
    let next_bid = nth(&sg2, 2, after, 6_200);
    let a2 = of(&[l2], 4 * KAS1);
    assert!(no(&a1, &next_bid), "ten units where two are left");
    let (b, _, done, pay2) = bid_hit(&w.lib, &a2, &next_bid, &fill_script, w.payer(&w.w, &fw)).unwrap();
    let sg3 = signed("a bid filled to its last unit", &b, &w.keys);
    assert_eq!((pay2, done.left, sg3.tx.outputs[2].value), (8 * KAS1, 0, 52 * KAS1 as u64));
    let spent = nth(&sg3, 2, done, 6_300);
    assert!(no(&a2, &spent), "a bid of no unit left");
    // The bidder spends it; nobody else.
    let b = bid_cancel(&w.lib, &spent, &off_script, w.payer(&w.f, &ff)).unwrap();
    signed("a bid spent by its key", &b, &w.keys);
    let t = bid_cancel(&w.lib, &spent, &off_script, w.payer(&w.w, &fw)).unwrap();
    assert!(t.sign(&only_w).is_err() || !accepted(&t, &only_w), "a bid spent without its key's signature");
}

/// A part of a position (docs 15.14): whole units of an offered position of one futures leg are taken, with its
/// coins and its price in their proportion, and the rest stays its user's, offered for the rest; whole units of an
/// position are handed to a bid, and the rest stays. The reserve's books are to the sompi what they were.
#[test]
fn a_part_of_a_position_is_taken_from_an_offer_and_handed_to_a_bid() {
    use kpf_protocol::backed::{Bid, Offer};
    let w = world();
    let base = seeded(&w);
    let l1 = fleg(&w, 0, 10, LONG, P10);
    let reserve = OLive { s: base.s.booked(&l1).unwrap(), ..base.clone() };
    let a1 = cov(&w, &reserve, &[l1], 20 * KAS1);
    let late = a1.s.t.late_daa;
    let (offer_s, offer_part_s, offer_take_s) = (w.script("KpfOfferPlace"), w.script("KpfOfferTakePart"), w.script("KpfOfferTake"));
    let (bid_open_s, bid_part_s) = (w.script("KpfBidPlace"), w.script("KpfBidHitPart"));
    let ff = [fund(xk(&w.f), 36)];
    let (mut only_w, mut only_f) = (KeySet::new(), KeySet::new());
    only_w.add_keypair(w.w);
    only_f.add_keypair(w.f);
    let units = |n: i64| n * l1.scale;
    // Offered for 40 KAS: 12 a unit on the book.
    let (b, offered, offer) = offer_place(&w.lib, &a1, &offer_s, 40 * KAS1, w.payer(&w.f, &ff)).unwrap();
    let sg = signed("a position offered", &b, &w.keys);
    let landed = a1.daa + 10;
    let (pos, note) = (nth(&sg, 0, offered.clone(), landed), nth(&sg, 2, offer, landed));
    let coin = |n: u8, daa: i64, k: [u8; 32]| [KeyUtxo { daa: daa as u64, ..fund(k, n) }];
    let c1 = coin(38, offered.cooldown, xk(&w.f));
    // Three units of the ten: 6 KAS of its coins go with them, and 12 KAS are paid.
    let (b, part, rest, note2, paid) = offer_take_part(&w.lib, &pos, &note, &offer_part_s, units(3), xk(&w.f), w.payer(&w.f, &c1)).unwrap();
    let sg2 = signed("a part of an offered position taken", &b, &w.keys);
    let time = offered.cooldown.max(landed as i64 + late);
    assert_eq!(paid, 12 * KAS1);
    assert_eq!(part, Position { legs: vec![XLeg { size: units(3), ..l1 }], a_margin: 6 * KAS1, a_key: xk(&w.f), cooldown: time, ..offered.clone() });
    assert_eq!(rest, Position { legs: vec![XLeg { size: units(7), ..l1 }], a_margin: 14 * KAS1, cooldown: time, ..offered.clone() });
    assert_eq!(note2, Offer { position: rest.hash(), price: 28 * KAS1, ..offer });
    assert_eq!((sg2.tx.outputs[0].value, sg2.tx.outputs[2].value, sg2.tx.outputs[3].value), (6 * KAS1 as u64, 14 * KAS1 as u64, NOTE_MIN as u64));
    assert!(pays(&sg2, &xk(&w.w), 12 * KAS1), "the user is paid the part's price");
    assert_eq!(base.s.booked(&part.legs[0]).unwrap().booked(&rest.legs[0]).unwrap(), reserve.s, "the two legs are to the reserve's books what the one was");
    let last = b.tx.outputs.len() - 1;
    let of = |a: &Position, n: i64, coins: i64| Position { legs: vec![XLeg { size: units(n), ..l1 }], a_margin: coins, ..a.clone() };
    let tampered: Vec<(&str, usize, [u8; 32])> = vec![
        ("the part of four units", 0, of(&part, 4, 6 * KAS1).hash()),
        ("the part with a coin more", 0, of(&part, 3, 6 * KAS1 + 1).hash()),
        ("the part still its user's", 0, Position { a_key: xk(&w.w), ..part.clone() }.hash()),
        ("the rest of eight units", 2, of(&rest, 8, 14 * KAS1).hash()),
        ("the rest with a coin more", 2, of(&rest, 7, 14 * KAS1 + 1).hash()),
        ("the rest in the taker's hands", 2, Position { a_key: xk(&w.f), ..rest.clone() }.hash()),
        ("the rest offered for a sompi less", 3, Offer { price: note2.price - 1, ..note2 }.hash()),
        ("the note of the position as it was", 3, Offer { price: note2.price, ..offer }.hash()),
        ("the note in the taker's name", 3, Offer { key: xk(&w.f), ..note2 }.hash()),
    ];
    for (what, at, h) in &tampered {
        let mut t = b.clone();
        t.tx.outputs[*at].script_public_key = hash_spk(&w.lib, h);
        assert!(!accepted(&t, &w.keys), "{what}");
    }
    for (what, at) in [("the part holding a sompi less", 0), ("the rest holding a sompi less", 2), ("the note holding a sompi less", 3), ("the user paid a sompi less", last)] {
        let mut t = b.clone();
        t.tx.outputs[at].value -= 1;
        assert!(!accepted(&t, &w.keys), "{what}");
    }
    let (t, ..) = offer_take_part(&w.lib, &pos, &note, &offer_part_s, units(3), xk(&w.f), w.payer(&w.w, &coin(39, offered.cooldown, xk(&w.w)))).unwrap();
    assert!(t.sign(&only_w).is_err() || !accepted(&t, &only_w), "a part taken for a key that did not sign");
    let no = |n: i64| offer_take_part(&w.lib, &pos, &note, &offer_part_s, n, xk(&w.f), w.payer(&w.f, &c1)).is_err();
    assert!(no(units(3) + 1) && no(units(10)) && no(0) && no(units(11)), "a part is of whole units, fewer than all");
    // The rest, seven units and 14 KAS, its note of 28: five of them go to a bid for longs at 12 a unit. The rest
    // of the rest stays its user's, and the note of 28 is of no position.
    let (rest_live, note2_live) = (nth(&sg2, 2, rest.clone(), landed + 20), nth(&sg2, 3, note2, landed + 20));
    let bid = Bid { sid: reserve.s.sid, key: xk(&w.f), tpl: Bid::template(&a1.s.terms(), &l1), direction: LONG, price: P10 / 10 * 12, left: units(5), cmax: 3 * KAS1, floor: KAS1, fmax: 0, upto: 0 };
    let anchor: Anchor = OLive { s: (), value: KAS1 as u64, id: reserve.id, op: op(81), daa: 6_000 };
    let b = bid_place(&w.lib, &anchor, &bid_open_s, &bid, 100 * KAS1 as u64, w.payer(&w.f, &ff)).unwrap();
    let sgb = signed("a bid opened", &b, &w.keys);
    let at = sgb.tx.outputs.iter().position(|o| o.script_public_key == hash_spk(&w.lib, &bid.hash())).expect("the bid");
    let live_bid = nth(&sgb, at, bid, 6_010);
    let cw = coin(40, rest.cooldown, xk(&w.w));
    let (b, mine, left, after, pay) = bid_hit_part(&w.lib, &rest_live, &live_bid, &bid_part_s, units(5), w.payer(&w.w, &cw)).unwrap();
    let sg3 = signed("a part of a position handed to a bid", &b, &w.keys);
    assert!(accepted(&b, &only_w), "the bidder does not sign");
    let time2 = rest.cooldown.max(landed as i64 + 20 + late);
    assert_eq!((pay, after), (20 * KAS1, Bid { left: 0, ..bid }));
    assert_eq!(mine, Position { legs: vec![XLeg { size: units(5), ..l1 }], a_margin: 10 * KAS1, a_key: xk(&w.f), cooldown: time2, ..rest.clone() });
    assert_eq!(left, Position { legs: vec![XLeg { size: units(2), ..l1 }], a_margin: 4 * KAS1, cooldown: time2, ..rest.clone() });
    assert_eq!((sg3.tx.outputs[0].value, sg3.tx.outputs[2].value, sg3.tx.outputs[3].value), (10 * KAS1 as u64, 4 * KAS1 as u64, 80 * KAS1 as u64));
    assert!(pays(&sg3, &xk(&w.w), 20 * KAS1), "the user is paid the part's coins and what its units gained at the bid's price");
    let last = b.tx.outputs.len() - 1;
    let tampered: Vec<(&str, usize, [u8; 32])> = vec![
        ("the part of six units", 0, of(&mine, 6, 10 * KAS1).hash()),
        ("the part still its user's", 0, Position { a_key: xk(&w.w), ..mine.clone() }.hash()),
        ("the rest with a coin more", 2, of(&left, 2, 4 * KAS1 + 1).hash()),
        ("the rest in the bidder's hands", 2, Position { a_key: xk(&w.f), ..left.clone() }.hash()),
        ("the bid with its units as they were", 3, bid.hash()),
        ("the bid at another price", 3, Bid { price: bid.price - 1, ..after }.hash()),
    ];
    for (what, at, h) in &tampered {
        let mut t = b.clone();
        t.tx.outputs[*at].script_public_key = hash_spk(&w.lib, h);
        assert!(!accepted(&t, &w.keys), "{what}");
    }
    for (what, at) in [("the part holding a sompi less", 0), ("the rest holding a sompi less", 2), ("the bid holding a sompi less", 3), ("the user paid a sompi less", last)] {
        let mut t = b.clone();
        t.tx.outputs[at].value -= 1;
        assert!(!accepted(&t, &w.keys), "{what}");
    }
    let (t, ..) = bid_hit_part(&w.lib, &rest_live, &live_bid, &bid_part_s, units(5), w.payer(&w.f, &coin(41, rest.cooldown, xk(&w.f)))).unwrap();
    assert!(t.sign(&only_f).is_err() || !accepted(&t, &only_f), "a part handed to a bid without its user's signature");
    assert!(bid_hit_part(&w.lib, &rest_live, &live_bid, &bid_part_s, units(6), w.payer(&w.w, &cw)).is_err(), "more units than the bid still takes");
    assert!(bid_hit_part(&w.lib, &rest_live, &live_bid, &bid_part_s, units(7), w.payer(&w.w, &cw)).is_err(), "all of it is handed over whole");
    // (The IOU was of the rest as it stood: of two units it takes nothing.)
    let rest2 = nth(&sg3, 2, left, landed + 40);
    assert!(offer_take(&w.lib, &rest2, &note2_live, &offer_take_s, xk(&w.f), w.payer(&w.f, &coin(42, time2, xk(&w.f)))).is_err());
}

/// Legs made one (docs 15.15): two futures legs of a position, of one market and one way, become one by its user:
/// the units summed, the entry the price at which the sum is worth what the two were, rounded against the user,
/// the time the later of the two. The reserve is not shown: its rows count the same units, and what its legs were
/// entered at reads lower by the rounding, under a sompi a unit, and never higher.
#[test]
fn two_legs_of_one_market_and_way_are_made_one() {
    let w = world();
    let base = seeded(&w);
    let at = |l: XLeg, t0: i64| kpf_protocol::backed::leg_entered(&l, t0);
    let (la, lb, lc) = (at(fleg(&w, 0, 10, LONG, P10), 6_000), at(fleg(&w, 0, 3, LONG, P10 / 10 * 13), 6_050), at(fleg(&w, 1, 5, SHORT, P10), 6_020));
    let reserve = OLive { s: base.s.booked(&la).unwrap().booked(&lb).unwrap().booked(&lc).unwrap(), ..base.clone() };
    let a1 = cov(&w, &reserve, &[la, lc, lb], 40 * KAS1);
    let late = a1.s.t.late_daa;
    let script = w.script("KpfBackedNet");
    let fw = [fund(xk(&w.w), 36)];
    let ff = [fund(xk(&w.f), 37)];
    let mut only_f = KeySet::new();
    only_f.add_keypair(w.f);
    // Ten from 10 and three from 13: 139 KAS over thirteen units, a long: the entry rounded up.
    let (b, next) = position_net(&w.lib, &a1, &script, 0, 2, w.payer(&w.w, &fw)).unwrap();
    let sg = signed("two legs made one", &b, &w.keys);
    let entry = (10 * P10 + 3 * (P10 / 10 * 13) + 12) / 13;
    let merged = XLeg { committee: kpf_protocol::backed::leg_more(6_050, 0, 0, 0), size: 13 * la.scale, entry, ..la };
    assert_eq!(next, Position { legs: vec![merged, lc], a_counter_margin: 2, cooldown: a1.daa as i64 + late, ..a1.s.clone() });
    assert_eq!((sg.tx.outputs[0].value, &sg.tx.outputs[0].script_public_key), (a1.value, &hash_spk(&w.lib, &next.hash())));
    // The reserve's books: the same units; what the legs were entered at, lower by under a sompi a unit.
    let (two, one) = (base.s.booked(&la).unwrap().booked(&lb).unwrap(), base.s.booked(&merged).unwrap());
    assert_eq!((one.rows[0].net, one.rows[0].gross), (two.rows[0].net, two.rows[0].gross));
    assert!((0..13).contains(&(two.basis - one.basis)), "the clearing side's number of the one is lower than of the two by {} sompi", two.basis - one.basis);
    // Not: an entry a sompi better or worse than the rounding, an earlier time, the count as it was, a coin more.
    let other = |f: &dyn Fn(&mut Position)| {
        let mut x = next.clone();
        f(&mut x);
        position_net_as(&w.lib, &a1, &script, 0, 2, &x, w.payer(&w.w, &fw))
    };
    for (what, t) in [
        ("an entry a sompi lower", other(&|x| x.legs[0].entry -= 1)),
        ("an entry a sompi higher", other(&|x| x.legs[0].entry += 1)),
        ("the earlier of the two times", other(&|x| x.legs[0].committee = la.committee)),
        ("a unit more", other(&|x| x.legs[0].size += la.scale)),
        ("the count of legs as it was", other(&|x| x.a_counter_margin = 3)),
        ("a coin more", other(&|x| x.a_margin += 1)),
        ("no time written", other(&|x| x.cooldown = 0)),
        ("the other leg gone with it", other(&|x| x.legs.truncate(1))),
    ] {
        assert!(t.is_err() || !accepted(&t.unwrap(), &w.keys), "{what}");
    }
    let mut t = b.clone();
    t.tx.outputs[0].value -= 1;
    assert!(!accepted(&t, &w.keys), "the position holds a sompi less");
    let (t, _) = position_net(&w.lib, &a1, &script, 0, 2, w.payer(&w.f, &ff)).unwrap();
    assert!(t.sign(&only_f).is_err() || !accepted(&t, &only_f), "made one without its user's signature");
    // What is not made one.
    let no = |a: &OLive<Position>, i: usize, k: usize| position_net(&w.lib, a, &script, i, k, w.payer(&w.w, &fw)).is_err();
    assert!(no(&a1, 0, 1) && no(&a1, 1, 2), "legs of two markets");
    assert!(no(&a1, 2, 0) && no(&a1, 0, 0) && no(&a1, 0, 3), "the first named first, and legs the position has");
    assert!(no(&cov(&w, &reserve, &[la, at(fleg(&w, 0, 3, SHORT, P10), 6_050)], 40 * KAS1), 0, 1), "a long and a short");
    assert!(no(&OLive { s: Position { b_margin: 1, ..a1.s.clone() }, ..a1.clone() }, 0, 2), "a position that owes");
    // Two shorts: seven from 10 and three from 11 (103 KAS over ten units): the entry rounded down.
    let (sa, sb) = (at(fleg(&w, 0, 7, SHORT, P10), 6_000), at(fleg(&w, 0, 3, SHORT, P10 / 10 * 11 + 1), 5_900));
    let a2 = cov(&w, &reserve, &[sa, sb], 40 * KAS1);
    let (b, short) = position_net(&w.lib, &a2, &script, 0, 1, w.payer(&w.w, &fw)).unwrap();
    signed("two shorts made one", &b, &w.keys);
    let want = (7 * P10 + 3 * (P10 / 10 * 11 + 1)) / 10;
    assert_eq!((short.legs.len(), short.legs[0].entry, short.legs[0].size, kpf_protocol::backed::leg_time(&short.legs[0])), (1, want, 10 * sa.scale, 6_000));
    let (two, one) = (base.s.booked(&sa).unwrap().booked(&sb).unwrap(), base.s.booked(&short.legs[0]).unwrap());
    assert!((0..10).contains(&(two.basis - one.basis)), "the clearing side's number of the one is lower than of the two by {} sompi", two.basis - one.basis);
    for d in [-1i64, 1] {
        let mut x = short.clone();
        x.legs[0].entry += d;
        let t = position_net_as(&w.lib, &a2, &script, 0, 1, &x, w.payer(&w.w, &fw));
        assert!(t.is_err() || !accepted(&t.unwrap(), &w.keys), "a short's entry {d} from the rounding");
    }
}

/// Docs 15.19, engine (docs/DESIGN-SWITCHES.md, B.5). A futures leg enters with a fee a unit a day of either sign and
/// its end: the statement's leg says them after its time, `KpfBackedOpenLeg` takes the fee at its cap (the entry over
/// 200 in size) and the entry's rows are the model's; a fee above the cap, a fee with no end, or a time back, is
/// stated by no builder and refused by the script where it is written by hand.
#[test]
fn docs_15_19_a_leg_enters_with_a_fee_within_the_cap_and_no_other() {
    use kpf_protocol::backed::{fee_day, fee_unit, leg_entered_with, leg_more, FEE_TERM};
    let w = world();
    let reserve = seeded(&w);
    let pos = cov(&w, &reserve, &[], 20 * KAS1);
    let leg = raw(w.markets[0].committee_id, fleg(&w, 0, 10, LONG, P10));
    let f = [fund(xk(&w.w), 33)];
    let enter = w.script("KpfBackedOpenLeg");
    let state = |unit: i64| open_leg_state_fee(&w.lib, &pos, &reserve, &enter, SEED, leg, unit, 5 * KAS1, &[], T0, w.payer(&w.w, &f));
    for unit in [1, -1, P10 / 400, P10 / 200, -P10 / 200] {
        let (b, st, said, marked, after, _) = state(unit).unwrap();
        signed(&format!("an entry of a leg with a fee of {unit} a unit a day"), &b, &w.keys);
        assert_eq!((said.leg, marked.0.legs.clone(), after.legs.clone()), (leg_entered_with(&leg, T0, unit), vec![said.leg], vec![said.leg]));
        assert_eq!((said.leg.committee, fee_unit(&said.leg), fee_day(&said.leg)), (leg_more(T0, 0, unit, T0 + FEE_TERM), unit, Some(10 * unit.abs())));
        assert_eq!(Position::c_enter_wrong_point(&marked, &said, &st.stater_key, &st.outs, st.held, T0, &[P10]), None);
    }
    assert!(state(P10 / 200 + 1).is_err() && state(-P10 / 200 - 1).is_err(), "no builder states a fee above the cap, of either sign");
    // By hand: the statement of the cap's entry, its leg saying another fee.
    let (_, st, said, _, _, next) = state(P10 / 200).unwrap();
    for (what, more) in [("a fee above the cap", leg_more(T0, 0, P10 / 200 + 1, T0 + FEE_TERM)), ("a fee above the cap below nothing", leg_more(T0, 0, -P10 / 200 - 1, T0 + FEE_TERM)), ("a time back", leg_more(T0, 864, P10 / 400, T0 + FEE_TERM)), ("a fee with no end", leg_more(T0, 0, P10 / 400, 0)), ("an end beyond 30 days", leg_more(T0, 0, P10 / 400, T0 + FEE_TERM + 1))] {
        let lied = XLeg { committee: more, ..said.leg };
        let marked = Marked(Position { legs: vec![lied], a_counter_margin: 1, a_margin: pos.s.a_margin + said.add, ..pos.s.clone() });
        let said2 = CEnterSaid { leg: lied, ..said.clone() };
        let st2 = Statement { position: marked.hash(), arg: said2.arg(), ..st.clone() };
        let b = open_leg_state_as(&w.lib, &pos, &reserve, &enter, SEED, w.markets[0].committee_id, &st2, &said2, &next, w.payer(&w.w, &f));
        assert!(b.is_err() || !accepted(&b.unwrap(), &w.keys), "an entry whose leg says {what}");
    }
}

/// Docs 15.21, engine. What a note of legs holds for its user is in the bond of the statement that writes it,
/// and nobody else has it. The bond of a leaving and of a mark is 5 KAS more than the rule's (a withdrawal's and a
/// keeper's step's are not), and the script of a statement takes no other. Applied by another key: the note
/// holds its least, which that key put, and the 5 KAS; the stater is paid the bond less them. The note applied
/// by another key: the note's key has what the reserve pays and the 5 KAS, and who applied it the least. A
/// leaving that landed out of its time: the stater has the 5 KAS back and whoever ends it half of the rest.
/// Refused: the rule's bond alone on a leaving, 5 KAS more on a withdrawal, the 5 KAS left with the stater at the
/// settlement, the 5 KAS to whoever ends a late statement. (A point nobody answers: the test of the rows above.)
#[test]
fn docs_15_21_what_a_note_holds_for_its_user_is_in_the_bond_and_comes_back_on_every_path() {
    use kpf_protocol::reserve::{back_for, note_back, NOTE_BACK};
    let w = world();
    let legs = two_legs(&w);
    let base = bare(&w);
    let reserve = OLive { s: base.s.booked(&legs[0]).unwrap().booked(&legs[1]).unwrap(), ..base.clone() };
    let a = [P10 * 12 / 10, P10 * 11 / 10];
    let (fw, ff) = ([fund(xk(&w.w), 43)], [fund(xk(&w.f), 44)]);
    let pos = cov(&w, &reserve, &legs, 100 * KAS1);
    let change = w.script("KpfStmtState");
    let at = |sg: &OBuilt, key: &Keypair, v: i64| sg.tx.outputs.iter().position(|x| x.script_public_key == p2pk_spk(&xk(key)) && x.value == v as u64).expect("the payment");

    // The bond.
    let rule = pos.s.c_bond();
    assert_eq!([KIND_C_WITHDRAW, KIND_C_LEG_CLOSE, KIND_C_LIQUIDATE, KIND_C_MARK].map(|k| pos.s.c_bond_for(k, 0) - rule), [0, NOTE_BACK, 0, NOTE_BACK]);
    let (b, st, s, o) = backed_state(&w.lib, &pos, &change, KIND_C_LEG_CLOSE, 0, 1, &a, T0, xk(&w.w), w.payer(&w.w, &fw)).unwrap();
    let sg = signed("15.21: a leaving stated", &b, &w.keys);
    assert_eq!((st.bond, sg.tx.outputs[0].value), (rule + NOTE_BACK, pos.value + (rule + NOTE_BACK) as u64));
    let raw = |st: &Statement, said: &[u8]| state_raw(&w.lib, &pos, &pos.s.fixed_hash(), &pos.s.moving(), st, said, pos.s.form(), &change, w.payer(&w.w, &fw)).unwrap();
    assert!(accepted(&raw(&st, &s.said()), &w.keys) && !accepted(&raw(&Statement { bond: rule, ..st }, &s.said()), &w.keys), "a leaving with the rule's bond alone");
    let (tk, tsaid, _) = pos.s.c_state(KIND_C_WITHDRAW, KAS1, 0, &a, T0, pos.value as i64, xk(&w.w)).unwrap();
    assert!(tk.bond == rule && accepted(&raw(&tk, &tsaid.said()), &w.keys) && !accepted(&raw(&Statement { bond: rule + NOTE_BACK, ..tk }, &tsaid.said()), &w.keys), "a withdrawal with 5 KAS more");

    // Applied by another key.
    let live = nth(&sg, 0, st, 6_510);
    let b = stated_apply(&w.lib, &live, &w.script("KpfStmtApply"), w.payer(&w.f, &ff)).unwrap();
    let ap = signed("15.21: the leaving applied by another", &b, &w.keys);
    let note = o.note.clone().unwrap();
    let (k, v) = out_of(&ap, &hash_spk(&w.lib, &note.hash()));
    assert_eq!((v, note.value(), note.asked > 0), ((NOTE_MIN + NOTE_BACK) as u64, NOTE_MIN, true));
    assert!(pays(&ap, &xk(&w.w), rule) && !pays(&ap, &xk(&w.w), st.bond), "the stater is paid the bond less what the note holds of it");
    let mut t = b.clone();
    let c = at(&b, &w.w, rule);
    t.tx.outputs[k].value -= NOTE_BACK as u64;
    t.tx.outputs[c].value += NOTE_BACK as u64;
    assert!(!accepted(&t, &w.keys), "the 5 KAS paid to the stater, the note holding its least");

    // The note applied by another key.
    let nl = nth(&ap, k, note.clone(), 6_600);
    assert_eq!(back_for(note.asked, nl.value as i64), NOTE_BACK);
    let (b, next, rest) = apply_left(&w.lib, &reserve, &nl, &w.script(left_script_on(&(&reserve).s, 1)), w.payer(&w.f, &ff)).unwrap();
    let sg2 = signed("15.21: its note applied by another", &b, &w.keys);
    assert!(rest.is_none() && next.held == reserve.s.held - note.asked && pays(&sg2, &xk(&w.w), note.asked + NOTE_BACK), "the note's key has what the reserve pays and the 5 KAS");
    let gain = sg2.tx.outputs.iter().filter(|x| x.script_public_key == p2pk_spk(&xk(&w.f))).map(|x| x.value as i64).sum::<i64>() - 1_000 * KAS1;
    assert!(gain > 0 && gain < NOTE_MIN, "who applies the note has its least, less the fees: {gain}");

    // Out of its time.
    let (st7, s7, _) = pos.s.c_state(KIND_C_LEG_CLOSE, 0, 1, &a, 7_500, pos.value as i64, xk(&w.w)).unwrap();
    let late = pos_stated(&w, &pos, &st7, &s7.said());
    let b = stated_void(&w.lib, &late, &w.script("KpfStmtVoid"), xk(&w.f), w.payer(&w.f, &ff)).unwrap();
    let sg3 = signed("15.21: a leaving of a time ahead, ended", &b, &w.keys);
    assert_eq!((sg3.tx.outputs[0].value, note_back(st7.kind, st7.bond)), (pos.value, NOTE_BACK));
    let (c, e) = (at(&b, &w.w, NOTE_BACK), at(&b, &w.f, rule / 2));
    let mut t = b.clone();
    t.tx.outputs[c].value -= NOTE_BACK as u64;
    t.tx.outputs[e].value += NOTE_BACK as u64;
    assert!(!accepted(&t, &w.keys), "the 5 KAS to whoever ends a late statement");
}

/// Docs 15.21, engine, what the first test leaves: the 5 KAS go to no other key. The note's payment made to
/// whoever applies the note, or the 5 KAS left out of it, refused; a point of the leaving disputed by another
/// key and answered by nobody: the stater has the 5 KAS, the disputer its bond and half of the rule's, and the
/// 5 KAS to the disputer are refused.
#[test]
fn docs_15_21_the_five_kas_of_a_note_go_to_no_other_key() {
    use kpf_protocol::reserve::NOTE_BACK;
    let w = world();
    let legs = two_legs(&w);
    let base = bare(&w);
    let reserve = OLive { s: base.s.booked(&legs[0]).unwrap().booked(&legs[1]).unwrap(), ..base.clone() };
    let a = [P10 * 12 / 10, P10 * 11 / 10];
    let (fw, ff) = ([fund(xk(&w.w), 43)], [fund(xk(&w.f), 44)]);
    let pos = cov(&w, &reserve, &legs, 100 * KAS1);
    let rule = pos.s.c_bond();
    let at = |sg: &OBuilt, key: &Keypair, v: i64| sg.tx.outputs.iter().position(|x| x.script_public_key == p2pk_spk(&xk(key)) && x.value == v as u64).expect("the payment");
    let (b, st, _, o) = backed_state(&w.lib, &pos, &w.script("KpfStmtState"), KIND_C_LEG_CLOSE, 0, 1, &a, T0, xk(&w.w), w.payer(&w.w, &fw)).unwrap();
    let live = nth(&signed("15.21: a leaving stated", &b, &w.keys), 0, st, 6_510);

    // The note's payment.
    let ap = signed("15.21: applied", &stated_apply(&w.lib, &live, &w.script("KpfStmtApply"), w.payer(&w.f, &ff)).unwrap(), &w.keys);
    let note = o.note.clone().unwrap();
    let (k, _) = out_of(&ap, &hash_spk(&w.lib, &note.hash()));
    let (b, _, _) = apply_left(&w.lib, &reserve, &nth(&ap, k, note.clone(), 6_600), &w.script(left_script_on(&(&reserve).s, 1)), w.payer(&w.f, &ff)).unwrap();
    let c = at(&b, &w.w, note.asked + NOTE_BACK);
    let mut t = b.clone();
    t.tx.outputs[c].script_public_key = p2pk_spk(&xk(&w.f));
    assert!(accepted(&b, &w.keys) && !accepted(&t, &w.keys), "the note's payment made to whoever applies the note");
    let mut t = b.clone();
    t.tx.outputs[c].value -= NOTE_BACK as u64;
    assert!(!accepted(&t, &w.keys), "the note's key paid what the reserve pays alone");

    // A point nobody answers, disputed by another key.
    let (pb, q) = point_dispute(&w.lib, &live, &w.script("KpfStmtDisputePoint"), xk(&w.f), 0, w.payer(&w.f, &ff)).unwrap();
    let ps = signed("15.21: a point of the leaving disputed by another", &pb, &w.keys);
    assert_eq!(ps.tx.outputs[0].value, live.value + (rule + NOTE_BACK) as u64, "the disputer's bond is the statement's");
    let lb = point_lapse(&w.lib, &nth(&ps, 0, q, 6_520), &w.script("KpfStmtDisputePoint"), w.payer(&w.f, &ff)).unwrap();
    let ls = signed("15.21: the point lapses", &lb, &w.keys);
    assert_eq!(ls.tx.outputs[0].value, pos.value, "the position again");
    let (c, e) = (at(&lb, &w.w, NOTE_BACK), at(&lb, &w.f, rule + NOTE_BACK + rule / 2));
    let mut t = lb.clone();
    t.tx.outputs[c].value -= NOTE_BACK as u64;
    t.tx.outputs[e].value += NOTE_BACK as u64;
    assert!(!accepted(&t, &w.keys), "the 5 KAS to the disputer of a point nobody answered");
}


// ================================================================ review T31's findings corrected
//
// docs/DESIGN-STEP1-HARDENING.md, its last sections: the members' grid held by `KpfStmtState` (the stop of step 1
// settled), an entry of the grid time before its coin (T31-4), the half of a late statement's bond and of a late
// disputer's burned (T31-5), each end script's own check of who stated (T31-6), a trace of fewer rows than legs
// (T31-7). Objects made by hand where a statement's script refuses what an end script is tested on.

/// The grid. `KpfStmtState` takes a statement of a time of the members' grid alone (a multiple of 100 DAA), of any kind
/// on any object: a reserve-backed position's take and a reserve's withdrawal, the same statement a DAA off, half a grid off and a
/// DAA short of the next refused at the engine, at the grid's times taken. The model and the builders refuse the same.
#[test]
fn t31_grid_a_statement_off_the_members_grid_is_refused_by_the_script_and_by_the_model() {
    let w = world();
    let pos = cov(&w, &bare(&w), &two_legs(&w), 100 * KAS1);
    let a = [P10 * 12 / 10, P10 * 11 / 10];
    let f = [fund(xk(&w.w), 33)];
    let (b, st, s, _) = backed_state(&w.lib, &pos, &w.script("KpfStmtState"), KIND_C_WITHDRAW, KAS1, 0, &a, T0, xk(&w.w), w.payer(&w.w, &f)).unwrap();
    assert!(accepted(&b, &w.keys), "a withdrawal of a time of the grid");
    for t0 in [T0 - 100, T0 + 100, 0] {
        assert!(accepted(&position_state(&w.lib, &pos, &w.script("KpfStmtState"), &Statement { t0, ..st }, &s.said(), w.payer(&w.w, &f)).unwrap(), &w.keys), "a withdrawal of {t0}, a time of the grid");
    }
    for t0 in [T0 - 1, T0 + 1, T0 + 50, T0 + 99] {
        let off = Statement { t0, ..st };
        assert!(!accepted(&position_state(&w.lib, &pos, &w.script("KpfStmtState"), &off, &s.said(), w.payer(&w.w, &f)).unwrap(), &w.keys), "a withdrawal of {t0}, off the grid: refused by the script");
        assert!(pos.s.c_state(KIND_C_WITHDRAW, KAS1, 0, &a, t0, pos.value as i64, xk(&w.w)).is_err(), "and by the model");
        assert!(backed_state(&w.lib, &pos, &w.script("KpfStmtState"), KIND_C_WITHDRAW, KAS1, 0, &a, t0, xk(&w.w), w.payer(&w.w, &f)).is_err(), "and by the builder");
    }
    // A withdrawal.
    let reserve = w.reserve();
    let sh = &reserve.s;
    let max = sh.draw_max(&PRICES);
    let fc = [fund(xk(&w.c), 30)];
    let (_, dst, d) = reserve_withdraw(&w.lib, &reserve, &w.script("KpfStmtState"), max, PRICES, T0, w.payer(&w.c, &fc)).unwrap();
    let drawn = |t0: i64| accepted(&state_raw(&w.lib, &reserve, &sh.fixed_hash(), &sh.moving(), &Statement { t0, ..dst }, &said(sh, &d), sh.form(), &w.script("KpfStmtState"), w.payer(&w.c, &fc)).unwrap(), &w.keys);
    assert!(drawn(T0) && drawn(T0 + 100), "a withdrawal of a time of the grid");
    for t0 in [T0 + 1, T0 + 20, T0 + 99] {
        assert!(!drawn(t0), "a withdrawal of {t0}: refused by the script");
        assert!(sh.draw(max, PRICES, t0, reserve.value as i64).is_err() && reserve_withdraw(&w.lib, &reserve, &w.script("KpfStmtState"), max, PRICES, t0, w.payer(&w.c, &fc)).is_err(), "a withdrawal of {t0}: by the model and the builder");
    }
    assert!(kpf_protocol::thin::statable_time(0) && kpf_protocol::thin::statable_time(T0) && !kpf_protocol::thin::statable_time(T0 + 1) && !kpf_protocol::thin::statable_time(-100));
}

/// T31-4 (the tool alone; `KpfBackedOpenLeg` unchanged). `KpfBackedOpenLeg` takes an entry of any time up to the landing of an
/// input of its transaction (the funder's coin, input 3, where the position and the reserve landed before it). The tool
/// states an entry at the last time of the members' grid no later than ten DAA before its coin (`reserve_cmds::entry_t0`),
/// so that its price point is cited: taken. One after the coin's landing (the coin's own DAA and one; the next time of
/// the grid) is refused by the builder, and, built with a coin of that time and shown the coin as it landed, by the
/// script.
#[test]
fn t31_4_an_entry_of_the_grid_time_before_its_coin_is_taken_and_one_after_its_coin_is_refused() {
    use kaspa_consensus_core::tx::UtxoEntry;
    let w = world();
    let reserve = seeded(&w);
    let pos = cov(&w, &reserve, &[], 20 * KAS1);
    let leg = raw(w.markets[0].committee_id, fleg(&w, 0, 10, LONG, P10));
    let enter = w.script("KpfBackedOpenLeg");
    let landed = 6_555u64;
    let coin = [KeyUtxo { daa: landed, ..fund(xk(&w.w), 33) }];
    let entry = |t0: i64, c: &[KeyUtxo]| open_leg_state(&w.lib, &pos, &reserve, &enter, SEED, leg, 5 * KAS1, &[], t0, w.payer(&w.w, c));
    let t0 = (landed as i64 - 10).div_euclid(100) * 100;
    assert_eq!(t0, T0, "the last time of the grid no later than ten DAA before the coin");
    let (b, st, ..) = entry(t0, &coin).unwrap();
    signed("an entry of the time of the grid before its coin", &b, &w.keys);
    assert_eq!((st.t0, st.kind), (T0, KIND_C_ENTER));
    assert_eq!(b.tx.inputs[3].previous_outpoint, coin[0].outpoint, "the coin is the input the script reads");
    // (The script takes any time up to the coin's landing: the landing itself, off the grid, as well.)
    assert!(accepted(&entry(landed as i64, &coin).unwrap().0, &w.keys), "an entry of the coin's own time");
    for after in [landed as i64 + 1, T0 + 100] {
        assert!(entry(after, &coin).is_err(), "the builder refuses an entry of {after}, after its coin landed at {landed}");
        let later = [KeyUtxo { daa: after as u64, ..coin[0] }];
        let (b, ..) = entry(after, &later).unwrap();
        assert!(accepted(&b, &w.keys), "with a coin that landed at {after}, an entry of {after} is taken");
        let mut t = b.clone();
        t.entries[3] = UtxoEntry { block_daa_score: landed, ..t.entries[3].clone() };
        assert!(!accepted(&t, &w.keys), "an entry of {after}, its coin landed at {landed}: refused by the script");
    }
}

/// Of a statement (`st`, kind `kind`, bond `bond`, by the user) whose object held `held`: a copy made by hand.
fn stated_by_hand(w: &World, kind: i64, bond: i64, held: i64, t0: i64) -> Statement {
    Statement { position: [0x41; 32], dispute_period: 600, max_delay: w.terms().late_daa, kind, t0, arg: [0x42; 32], outs: Outs::of(&[Out { key: true, to: xk(&w.w), value: held }]).unwrap(), bond, stater_key: xk(&w.w), held }
}

/// T31-5. `KpfStmtVoid`: of a statement that landed after its max delay, half the bond (less what its note would
/// have held, which goes back) to whoever ends it at the last output, and the other half to the burn script at the
/// output before, where the copy kept it for the fee pool. Of a withdrawal, a leaving (5 KAS back two before the last) and
/// a withdrawal, at the least bond and above it: every output to the sompi, a sompi less anywhere refused (the burn too),
/// the burn paid to the sender refused, the burn and the ender swapped refused, the copy gaining the fee alone.
#[test]
fn t31_5_a_late_statements_half_bond_is_burned_and_not_kept_by_the_copy() {
    use kpf_protocol::reserve::{DRAW_BOND_MIN, NOTE_BACK};
    let w = world();
    let burn = kpf_protocol::lock::burn_spk();
    let late = w.script("KpfStmtVoid");
    for (n, (kind, bond)) in [(KIND_C_WITHDRAW, NOTE_MIN), (KIND_C_WITHDRAW, 10 * KAS1 + 1), (KIND_C_LEG_CLOSE, NOTE_MIN + NOTE_BACK), (KIND_C_LEG_CLOSE, 10 * KAS1 + NOTE_BACK), (KIND_RESERVE_WITHDRAW, DRAW_BOND_MIN)].into_iter().enumerate() {
        let held = 5 * KAS1;
        let st = stated_by_hand(&w, kind, bond, held, T0);
        let live = OLive { s: st, value: (held + bond) as u64, id: Some(Hash::from_bytes([0x73; 32])), op: op(60 + n as u8), daa: (T0 + st.max_delay + 1) as u64 };
        assert!(!st.in_time(live.daa));
        for sender in [&w.f, &w.w] {
            let f = [fund(xk(sender), 61)];
            let b = stated_void(&w.lib, &live, &late, xk(&w.f), w.payer(sender, &f)).unwrap();
            let sg = signed(&format!("T31-5: a statement of kind {kind}, bond {bond}, ended as late"), &b, &w.keys);
            let m = sg.tx.outputs.len() - 1;
            let back = kpf_protocol::reserve::note_back(kind, bond);
            let half = (bond - back) / 2;
            let burned = void_burned(&st);
            assert_eq!(burned, bond - back - half);
            assert_eq!((sg.tx.outputs[0].value as i64, &sg.tx.outputs[0].script_public_key), (held, &hash_spk(&w.lib, &st.position)), "the object again");
            assert_eq!(sg.tx.outputs[1].value, late.value + kpf_protocol::thin::ORACLE_FEE as u64, "the copy gains the fee alone");
            assert_eq!((&sg.tx.outputs[m].script_public_key, sg.tx.outputs[m].value as i64), (&p2pk_spk(&xk(&w.f)), half), "half to the ender, last");
            assert_eq!((&sg.tx.outputs[m - 1].script_public_key, sg.tx.outputs[m - 1].value as i64), (&burn, burned), "the other half burned, before it");
            if back > 0 {
                assert_eq!((&sg.tx.outputs[m - 2].script_public_key, sg.tx.outputs[m - 2].value as i64), (&p2pk_spk(&xk(&w.w)), back), "the note's 5 KAS back to the stater");
            }
            let mut t = b.clone();
            t.tx.outputs[m - 1].script_public_key = p2pk_spk(&xk(sender));
            assert!(!accepted(&t, &w.keys), "the burned half to the sender");
            let mut t = b.clone();
            t.tx.outputs.swap(m - 1, m);
            assert!(!accepted(&t, &w.keys), "the burn and the ender swapped");
            // (The half kept in the copy, as before: refused.)
            let mut t = b.clone();
            t.tx.outputs[1].value += burned as u64;
            t.tx.outputs[m - 1].value -= burned as u64;
            assert!(!accepted(&t, &w.keys), "the half to the copy, where it went before");
        }
    }
}

/// T31-5. `KpfStmtDisputePoint.dismiss`: of the bond of a disputer whose dispute landed after the last time to dispute, a
/// quarter to the stater at the last output and a quarter to whoever dismissed it two before (half to the stater
/// where a quarter is below 0.1 KAS), and the rest to the burn script at the output before the last, where the copy
/// kept it for the fee pool. At the least bond and above the split: every output to the sompi, a sompi less anywhere
/// refused, the burn paid to the sender refused, the copy gaining the fee alone.
#[test]
fn t31_5_a_late_disputers_half_bond_is_burned_and_not_kept_by_the_copy() {
    let w = world();
    let burn = kpf_protocol::lock::burn_spk();
    let point = w.script("KpfStmtDisputePoint");
    for (n, (kind, bond)) in [(KIND_C_WITHDRAW, NOTE_MIN), (KIND_C_WITHDRAW, 4 * ANSWER_PAY_MIN - 1), (KIND_C_WITHDRAW, 4 * ANSWER_PAY_MIN), (KIND_RESERVE_WITHDRAW, 10 * KAS1 + 3), (KIND_C_ENTER, 2 * KAS1)].into_iter().enumerate() {
        let held = 5 * KAS1;
        let st = stated_by_hand(&w, kind, bond, held, T0);
        let q = Pointed { st, disputer: xk(&w.c), point: 1 };
        let live = OLive { s: q, value: (held + 2 * bond) as u64, id: Some(Hash::from_bytes([0x73; 32])), op: op(70 + n as u8), daa: (st.last_dispute() + 1) as u64 };
        for sender in [&w.f, &w.c] {
            let f = [fund(xk(sender), 71)];
            let b = point_dismiss(&w.lib, &live, &point, xk(&w.f), w.payer(sender, &f)).unwrap();
            let sg = signed(&format!("T31-5: a late dispute of kind {kind}, bond {bond}, dismissed"), &b, &w.keys);
            let m = sg.tx.outputs.len() - 1;
            let quarter = bond / 4;
            let split = quarter >= ANSWER_PAY_MIN;
            let burned = dismiss_burned(&st);
            assert_eq!(burned, if split { bond - 2 * quarter } else { bond - bond / 2 });
            assert_eq!((sg.tx.outputs[0].value as i64, &sg.tx.outputs[0].script_public_key), (held + bond, &hash_spk(&w.lib, &st.again().hash())), "the statement stands again");
            assert_eq!(sg.tx.outputs[1].value, point.value + kpf_protocol::thin::ORACLE_FEE as u64, "the copy gains the fee alone");
            assert_eq!((&sg.tx.outputs[m].script_public_key, sg.tx.outputs[m].value as i64), (&p2pk_spk(&xk(&w.w)), if split { quarter } else { bond / 2 }), "the stater, last");
            assert_eq!((&sg.tx.outputs[m - 1].script_public_key, sg.tx.outputs[m - 1].value as i64), (&burn, burned), "the rest burned, before it");
            if split {
                assert_eq!((&sg.tx.outputs[m - 2].script_public_key, sg.tx.outputs[m - 2].value as i64), (&p2pk_spk(&xk(&w.f)), quarter), "a quarter to who dismissed it");
            }
            let mut t = b.clone();
            t.tx.outputs[m - 1].script_public_key = p2pk_spk(&xk(sender));
            assert!(!accepted(&t, &w.keys), "the burned half to the sender");
            let mut t = b.clone();
            t.tx.outputs[1].value += burned as u64;
            t.tx.outputs[m - 1].value -= burned as u64;
            assert!(!accepted(&t, &w.keys), "the half to the copy, where it went before");
        }
    }
}

/// T31-6. The end of the user's own statement `st` (its words `s`) on `acct`, made by hand as a stranger's (`w.f`)
/// and as the user's, disputed at its end by the reserve's holder: `KpfStmtState` refuses the stranger's when stated, and
/// the end script `name` still answers it wrong by its own check of who stated (at the model's verdict, taken to the
/// sompi; the other verdict refused); the user's, made the same way, is answered right.
fn ends_who_stated(w: &World, what: &str, pos: &OLive<Position>, st: &Statement, s: &CSaid, name: &str) {
    let f = [fund(xk(&w.c), 38)];
    for (who, want) in [(&w.w, true), (&w.f, false)] {
        let st = Statement { stater_key: xk(who), ..*st };
        assert_eq!(pos.s.c_end_judged(st.kind, s, &st.stater_key, &st.outs, st.held, st.t0), Some(want), "{what}: the model");
        assert_eq!(pos_state_taken(w, pos, &st, &s.said()), want, "{what}: stated by {}", if want { "the user" } else { "a stranger: refused" });
        let q = OLive { s: Pointed { st, disputer: xk(&w.c), point: 0 }, value: pos.value + 2 * st.bond as u64, id: pos.id, op: op(88), daa: 6_520 };
        let (b, right) = backed_answer_withdraw_close(&w.lib, &q, &pos.s, s, &w.script(name), xk(&w.c), w.payer(&w.c, &f), None).unwrap();
        assert_eq!(right, want, "{what}: {name}'s verdict");
        signed(&format!("T31-6: {what} by {}, {name} answers its end {}", if want { "the user" } else { "a stranger" }, if right { "right" } else { "wrong" }), &b, &w.keys);
        let (b, _) = backed_answer_withdraw_close(&w.lib, &q, &pos.s, s, &w.script(name), xk(&w.c), w.payer(&w.c, &f), Some(!want)).unwrap();
        assert!(!accepted(&b, &w.keys), "{what}: the other verdict");
    }
}

/// T31-6, `KpfBackedAnswerWithdrawClose`: a withdrawal (7) and a leaving (8), the user's alone.
#[test]
fn t31_6_kpftcend_answers_a_strangers_take_and_leaving_wrong_at_its_end() {
    let w = world();
    let legs = two_legs(&w);
    let base = bare(&w);
    let reserve = OLive { s: base.s.booked(&legs[0]).unwrap().booked(&legs[1]).unwrap(), ..base.clone() };
    let pos = cov(&w, &reserve, &legs, 100 * KAS1);
    let a = [P10 * 12 / 10, P10 * 11 / 10];
    for (what, kind, amount, skip) in [("a withdrawal", KIND_C_WITHDRAW, KAS1, 0), ("a leaving", KIND_C_LEG_CLOSE, 0, 1)] {
        let (st, s, _) = pos.s.c_state(kind, amount, skip, &a, T0, pos.value as i64, xk(&w.w)).unwrap();
        ends_who_stated(&w, what, &pos, &st, &s, "KpfBackedAnswerWithdrawClose");
    }
}

/// T31-6, `KpfBackedAnswerSplit`: a split (12), the user's alone.
#[test]
fn t31_6_kpftcsplit_answers_a_strangers_split_wrong_at_its_end() {
    let w = world();
    let legs = two_legs(&w);
    let base = seeded(&w);
    let reserve = OLive { s: base.s.booked(&legs[0]).unwrap().booked(&legs[1]).unwrap(), ..base.clone() };
    let pos = cov(&w, &reserve, &legs, 40 * KAS1);
    let (st, s, _) = pos.s.c_state(kpf_protocol::backed::KIND_C_SPLIT, 10 * KAS1, 2, &[P10, P10], T0, pos.value as i64, xk(&w.w)).unwrap();
    ends_who_stated(&w, "a split", &pos, &st, &s, "KpfBackedAnswerSplit");
}

/// T31-6, `KpfBackedAnswerMark`: a mark (13), the user's alone.
#[test]
fn t31_6_kpftcmark_answers_a_strangers_mark_wrong_at_its_end() {
    let w = world();
    let legs = two_legs(&w);
    let base = seeded(&w);
    let reserve = OLive { s: base.s.booked(&legs[0]).unwrap().booked(&legs[1]).unwrap(), ..base.clone() };
    let pos = cov(&w, &reserve, &legs, 40 * KAS1);
    let (st, s, _) = pos.s.c_state(KIND_C_MARK, 0, 1, &[P10 * 12 / 10, P10], T0, pos.value as i64, xk(&w.w)).unwrap();
    ends_who_stated(&w, "a mark", &pos, &st, &s, "KpfBackedAnswerMark");
}

/// T31-6, `KpfBackedAnswerTokenOut`: tokens out (14), the user's alone.
#[test]
fn t31_6_kpftctok_answers_a_strangers_tokens_out_wrong_at_its_end() {
    let w = world();
    let base = seeded(&w);
    let long = fleg(&w, 0, 1_000, LONG, P10);
    let tok = tleg(&w, 1, 100);
    let reserve = OLive { s: base.s.booked(&long).unwrap(), ..base.clone() };
    let t = w.terms();
    let need = (10_000 * KAS1 * (t.mmr_bps + t.g_bps) + 9_999) / 10_000;
    let rich = cov(&w, &reserve, &[long, tok], NOTE_MIN + need);
    let (st, s, _) = rich.s.c_state(KIND_C_TOK_OUT, 0, 2, &[P10, P10], T0, rich.value as i64, xk(&w.w)).unwrap();
    ends_who_stated(&w, "tokens out", &rich, &st, &s, "KpfBackedAnswerTokenOut");
}

/// T31-6, `KpfResAnswerWithdraw`: a withdrawal (5), the reserve's holder's alone. The owner's withdrawal made by hand as a stranger's
/// (`w.w`), disputed at its end: refused when stated, and answered wrong at its end; the owner's, answered right.
#[test]
fn t31_6_kpftshardend_answers_a_strangers_draw_wrong_at_its_end() {
    let w = world();
    let reserve = w.reserve();
    let s = &reserve.s;
    let max = s.draw_max(&PRICES);
    let (st, d) = s.draw(max, PRICES, T0, reserve.value as i64).unwrap();
    let f = [fund(xk(&w.f), 39)];
    for (who, want) in [(&w.c, true), (&w.w, false)] {
        let outs = Outs::of(&[Out { key: false, to: s.drawn(max, T0).hash(), value: reserve.value as i64 - max }, Out { key: true, to: xk(who), value: max }]).unwrap();
        let st = Statement { stater_key: xk(who), outs, ..st };
        assert_eq!(s.draw_end_right(&d, &st.stater_key, &st.outs, st.held, T0), want, "the model");
        let fw = [fund(xk(who), 30)];
        let stated = state_raw(&w.lib, &reserve, &s.fixed_hash(), &s.moving(), &st, &said(s, &d), s.form(), &w.script("KpfStmtState"), w.payer(who, &fw)).unwrap();
        assert_eq!(accepted(&stated, &w.keys), want, "stated by {}", if want { "the owner" } else { "a stranger: refused" });
        let q = OLive { s: Pointed { st, disputer: xk(&w.f), point: 0 }, value: reserve.value + 2 * st.bond as u64, id: reserve.id, op: op(89), daa: 6_520 };
        let (b, right) = reserve_answer_withdraw(&w.lib, &q, s, &d, &w.script("KpfResAnswerWithdraw"), xk(&w.f), w.payer(&w.f, &f), None).unwrap();
        assert_eq!(right, want, "KpfResAnswerWithdraw's verdict");
        signed(&format!("T31-6: a withdrawal by {}, KpfResAnswerWithdraw answers its end {}", if want { "the owner" } else { "a stranger" }, if right { "right" } else { "wrong" }), &b, &w.keys);
        let other = reserve_answer_withdraw(&w.lib, &q, s, &d, &w.script("KpfResAnswerWithdraw"), xk(&w.f), w.payer(&w.f, &f), Some(!want));
        assert!(other.is_err() || !accepted(&other.unwrap().0, &w.keys), "the other verdict");
    }
}

/// T31-6, `KpfBackedAnswerOpenLeg`: an entry (10), the user's alone. `KpfBackedOpenLeg` writes the user as the stater whoever sends
/// it, so a stranger's entry is a statement no script writes: made by hand, disputed at its end, `KpfBackedAnswerOpenLeg` answers
/// it wrong by its own check; the user's, answered right.
#[test]
fn t31_6_kpftcenter_answers_a_strangers_entry_wrong_at_its_end() {
    let w = world();
    let reserve = seeded(&w);
    let pos = cov(&w, &reserve, &[], 20 * KAS1);
    let f = [fund(xk(&w.w), 33)];
    let (_, st, said, marked, _, _) = open_leg_state(&w.lib, &pos, &reserve, &w.script("KpfBackedOpenLeg"), SEED, raw(w.markets[0].committee_id, fleg(&w, 0, 10, LONG, P10)), 5 * KAS1, &[], T0, w.payer(&w.w, &f)).unwrap();
    let fc = [fund(xk(&w.c), 39)];
    for (who, want) in [(&w.w, true), (&w.f, false)] {
        let st = Statement { stater_key: xk(who), ..st };
        assert_eq!(Position::c_enter_end(&marked, &said, &st.stater_key, st.held, st.t0).map(|o| o.is_some_and(|(_, outs)| outs == st.outs)), Some(want), "the model");
        let q = OLive { s: Pointed { st, disputer: xk(&w.c), point: 0 }, value: (st.held + 2 * st.bond) as u64, id: pos.id, op: op(90), daa: 6_520 };
        let (b, right) = answer_open_leg(&w.lib, &q, &marked, &said, &w.script("KpfBackedAnswerOpenLeg"), xk(&w.c), w.payer(&w.c, &fc), None).unwrap();
        assert_eq!(right, want, "KpfBackedAnswerOpenLeg's verdict");
        signed(&format!("T31-6: an entry by {}, KpfBackedAnswerOpenLeg answers its end {}", if want { "the user" } else { "a stranger" }, if right { "right" } else { "wrong" }), &b, &w.keys);
        let (b, _) = answer_open_leg(&w.lib, &q, &marked, &said, &w.script("KpfBackedAnswerOpenLeg"), xk(&w.c), w.payer(&w.c, &fc), Some(!want)).unwrap();
        assert!(!accepted(&b, &w.keys), "the other verdict");
    }
}

/// T31-7. `KpfStmtState` takes a reserve-backed position's statement of 80 bytes and rows of 256, so a trace of fewer rows than
/// the position's legs: tokens out (14) and a sale (15) of no row on a position of a leg, their leg named or not. The
/// model's first wrong point (`c_wrong_point`, which `show --prices`, `statement dispute` and the loop run) is the
/// end where the end is wrong, else the first row the trace does not have (nobody shows it: its point lapses at the
/// stater's cost); it panicked there. Of a plain position (`Position::wrong_point`, the same walk), the same.
#[test]
fn t31_7_a_trace_of_fewer_rows_than_legs_is_wrong_at_its_end_or_its_first_missing_row_and_nothing_panics() {
    let w = world();
    let long = fleg(&w, 0, 10, LONG, P10);
    let pos = cov(&w, &bare(&w), &[long], 20 * KAS1);
    let outs = Outs::of(&[Out { key: false, to: pos.s.hash(), value: pos.value as i64 }]).unwrap();
    let mut points = vec![];
    for kind in [KIND_C_TOK_OUT, KIND_C_TOK_SOLD] {
        for lc in [[0u8; 32], kpf_protocol::backed::chain_of_one(&long)] {
            let s = CSaid { amount: 0, skip: 1, lc, head: pos.s.c_head(), rows: vec![] };
            assert_eq!(s.said().len(), 80, "what `KpfStmtState` takes of a reserve-backed position's kinds, of no row");
            let p = pos.s.c_wrong_point(kind, &s, &pos.s.a_key, &outs, pos.value as i64, T0, &[P10]);
            let end = pos.s.c_end_judged(kind, &s, &pos.s.a_key, &outs, pos.value as i64, T0);
            assert_eq!(p, Some(if end == Some(false) { 0 } else { 1 }), "kind {kind}, its end judged {end:?}");
            points.push(p.unwrap());
        }
    }
    assert!(points.contains(&1), "a trace whose end takes no verdict is wrong at its first row: {points:?}");
    // A plain position's walk (`Position::rows_wrong_point_by`): a trace of no row, of a position of a leg.
    let plain = Position { reserve: None, ..pos.s.clone() };
    assert_eq!(plain.rows_wrong_point_by(&[], &[P10], &|_, _, _, _| Some(true)), Some(1), "the first row it does not have");
}
