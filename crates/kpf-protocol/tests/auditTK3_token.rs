//! A withdrawal of a token position of both margins, step T3.1 (docs/DESIGN-TOKEN-LIVE.md, "T3 design" and "As built,
//! T3"), at the engine (`kpf_protocol::verify`), the reference KCC-20's own script running as in `auditTK1_token.rs`.
//! Every transaction is the tool's builders', or the model's arithmetic where a test forges what no builder writes.
//!
//! P183-T, the paper's example: A long 10 at 10 against B (100 KAS of notional), margins 10 and 10 KAS, and 100 of A's
//! tokens added at a cap of 0.5 KAS a token with a haircut of 30 % (TK 35 KAS).
//!
//! - `the_withdrawals_of_t3_1`: the paper's lines of T3.1 stated by the tool, point 0 answered RIGHT (the other verdict
//!   refused), applied: B's 15 KAS at 9 standing A on its tokens; A's 9.225 at 10.5; A's tokens leaving at 10.5 with 9.225
//!   KAS, the plain position after and the vault note paying every unit back; A's part of 5 units at 9.4 with nothing
//!   out, B paid 8 KAS.
//! - `the_wrong_ones`: forged and stated, each point 0 WRONG: B's 15 KAS at a token price of 0.057 (A below its line on
//!   its tokens: B liquidates it instead), A's 9.2251 at 10.5, A's 13.95 at 11 (B left below its line), A's tokens
//!   leaving at 9.5, A's part at 9.4 at a token price
//!   of 0; the tool refuses each.
//! - `the_statement_refuses`: a stranger's key, B stating the token leg's leave, a part of the token row, the outputs a
//!   sompi off, nothing taken out with nothing cut, a futures leg named as left out; the built `KpfBiAnswerWithdraw`
//!   refuses a token withdrawal either way.
//! - `the_points_of_a_withdrawal`: the futures row (a part's cut among it) by `KpfStmtAnswerRow`, the prices and the token
//!   row by `KpfBiAnswerPriceToken`, each RIGHT.
//! - `no_coin_leaves_on_the_token`: over random books the most a side takes out is the same at any token price, and each
//!   statement the tool makes is right and accounts every coin.
//! - `sizes_and_masses`: the two scripts' bytes and the deepest stack each asked; the masses.
//! - `a_hand_over_of_a_token_position` (step T3.3): `KpfBiHandOver` hands A's side to C, its tokens with it; C's close
//!   at 8.5 pays B 15 units and C the 85 left. B's side handed to C: C faces A's tokens.
//! - `h1_a_token_side_offered_and_taken` (docs/GOAL-COVERAGE.md, H1): either side of a token position offered and taken by
//!   `KpfOfferTakeBilateral`; the token leg changed on the way, or the leaver paid less, refused; the vault pays the taker.
//! - `ir26_2_joined_the_sweep_of_token_withdrawals` and `ir26_5_joined_a_token_withdrawal_said_capped` (review IR26 joined
//!   to T3.1): a withdrawal's end judged as its script counts it, held to the engine at the edges of 64 bits; `said`
//!   held to six rows.

#![allow(dead_code)]

use std::cell::RefCell;
use std::collections::BTreeMap;

use kaspa_consensus_core::tx::{TransactionId, TransactionOutpoint};
use kaspa_consensus_core::Hash;
use kpf_protocol::backed::TokenOf;
use kpf_protocol::bilateral::*;
use kpf_protocol::bilateral_build::{self as tb};
use kpf_protocol::cite;
use kpf_protocol::cmarket::CMarket;
use kpf_protocol::committee::{blake2b, sign_price, Attestation, CommitteeParams, EpochTable, Member, SignedPrice, EMPTY_TABLE};
use kpf_protocol::cross::{XLeg, SIDE_A, SIDE_B};
use kpf_protocol::either_build as eb;
use kpf_protocol::kob::TokenState;
use kpf_protocol::oracle_build::{OBuilt, OLive, OSigned};
use kpf_protocol::state::LONG;
use kpf_protocol::thin::{Out, Outs, Pointed, PosWithdraw, Statement, KIND_POSITION_WITHDRAW};
use kpf_protocol::thin_build::{self as thb, hash_spk, Cited, LibScript, Payer};
use kpf_protocol::token::*;
use kpf_protocol::token_build::{self as tkb};
use kpf_protocol::tx::{p2pk_spk, KeySet, KeyUtxo, MIN_FEE_RATE};
use secp256k1::{Keypair, Secp256k1, SecretKey};

mod stack;

const KAS: i64 = 100_000_000;
const SC: i64 = 100_000_000;
/// 10 KAS a unit.
const P10: i64 = 1_000_000_000;
const T0: i64 = 6_500;
const LANDED: u64 = 6_510;
const BUDGET: usize = 230;
const TOKEN_ID: [u8; 32] = [0x7c; 32];
/// The token: a unit of the scale is one token; its cap 0.5 KAS; a haircut of 30 %.
const TSC: i64 = 1;
const CAP: i64 = 50_000_000;
const H: i64 = 3_000;

fn kp(seed: u8) -> Keypair {
    Keypair::from_secret_key(&Secp256k1::new(), &SecretKey::from_slice(&[seed; 32]).expect("a secret key"))
}
fn xk(k: &Keypair) -> [u8; 32] {
    k.x_only_public_key().0.serialize()
}
fn op(n: u32) -> TransactionOutpoint {
    let mut b = [0u8; 32];
    b[..4].copy_from_slice(&n.to_le_bytes());
    b[31] = 0x7e;
    TransactionOutpoint { transaction_id: TransactionId::from_bytes(b), index: 0 }
}
fn fund_at(key: [u8; 32], n: u32, daa: u64) -> KeyUtxo {
    KeyUtxo { outpoint: op(10_000 + n), amount: 1_000 * KAS as u64, daa, key }
}
fn terms() -> kpf_protocol::cross::XTerms {
    kpf_protocol::cross::XTerms { term: 6_048_000, mmr_bps: 500, g_bps: 50, liq_fee_bps: 50, keeper_fee_min: 10_000_000, carrier: 20_000_000, idle_daa: 864_000, grace_daa: 100, late_daa: 100, quiet_daa: 20 }
}
fn ext() -> Hash {
    Hash::from_bytes([0; 32])
}
fn token() -> TokenOf {
    TokenOf::reference(TOKEN_ID, [0; 32])
}

struct W {
    a: Keypair,
    b: Keypair,
    c: Keypair,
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
    fn k(&self) -> u32 {
        let mut n = self.n.borrow_mut();
        *n += 7;
        *n
    }
    fn coin(&self, who: &Keypair) -> Vec<KeyUtxo> {
        vec![fund_at(xk(who), self.k(), 6_000)]
    }
    fn tpl(&self) -> BilateralTerms {
        BilateralTerms { t: terms(), market: self.market.id(), committee: self.market.committee_id, scale: SC, price_max: self.market.p.price_max, dispute_period: 600, bond_bps: 1_000 }
    }
    /// Signed and run: taken by every input, or the test fails. The deepest stack of each script input is kept.
    fn ok(&self, what: &str, b: &OBuilt) -> OSigned {
        // (A script that pays at an output counted from the last refuses it beside a script it does not know: A24C-F5.)
        b.refused_beside_a_stranger(&self.keys).unwrap_or_else(|e| panic!("{what}: {e}"));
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
        match b.sign(&self.keys) {
            Ok(sg) => kpf_protocol::verify::verify(&sg.tx, &sg.entries).is_ok(),
            Err(_) => false,
        }
    }
    /// The committee's price `price` of `market` for `T0`, written as a note and accepted by a chain block.
    fn cited_of(&self, market: [u8; 32], price: i64) -> Cited {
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
    let (a, b, c, f) = (kp(1), kp(2), kp(3), kp(9));
    let members = [kp(101), kp(102), kp(103)];
    let mut keys = KeySet::new();
    for k in [&a, &b, &c, &f] {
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
    W { a, b, c, f, members, keys, lib, scripts, oid: Hash::from_bytes([0x5e; 32]), cid, market, table, chain: RefCell::new(vec![]), most: RefCell::new(BTreeMap::new()), n: RefCell::new(100) }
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

/// A position of 183 bytes from the model's match: A long 10 at 10 against B, the margins `am` and `bm`.
fn pos183(w: &W, am: i64, bm: i64) -> OLive<Bilateral> {
    let t = w.tpl();
    let long = BilateralOrder { tpl: t.hash(), owner: xk(&w.a), direction: 1, left: 10 * SC, price: P10, margin: 10 * KAS, tip: 0, counter_margin: 0, margin_cap: 0, min_fill: 0, expiry: 0, fee: 0, first: 0, seed: [0; 8] };
    let short = BilateralOrder { owner: xk(&w.b), direction: 2, ..long };
    let m = bilateral_match(&t, &long, long.value(), &short, short.value(), 10 * SC, P10).expect("the model's match");
    let mut x = m.position.stamped(match_stamp(6_000, 6_000));
    (x.a_margin, x.b_margin) = (am, bm);
    x.check().expect("a position");
    OLive { s: x.clone(), value: x.pot() as u64, id: Some(w.oid), op: op(w.k()), daa: 6_000 }
}

fn tokens_of(key: [u8; 32], amount: i64, n: u32) -> OLive<TokenState> {
    OLive { s: TokenState::p2pk(amount, key, ext()), value: KAS as u64, id: Some(Hash::from_bytes(TOKEN_ID)), op: op(n), daa: 6_000 }
}

/// What a deposit wrote, live.
struct Dep {
    pos: OLive<TokenPosition>,
    vault: OLive<VaultLive>,
    custody: OLive<TokenState>,
    sg: OSigned,
}

/// P183-T: `amount` of A's tokens (A holds 150) enter P183 (margins `am`, `bm`) as A's margin, cap 0.5, haircut 30 %.
fn deposit(w: &W, am: i64, bm: i64, amount: i64) -> Dep {
    let pos = pos183(w, am, bm);
    let mine = tokens_of(xk(&w.a), 150, w.k());
    let fw = w.coin(&w.f);
    let (b, d) = tkb::token_deposit(&w.lib, &pos, &w.script("KpfBiDepositToken"), &mine, SIDE_A, amount, TSC, CAP, H, None, w.payer(&w.f, &fw)).expect("a deposit");
    let sg = w.ok("a deposit of tokens", &b);
    Dep { pos: nth(&sg, 0, d.position, 6_100), vault: nth(&sg, 2, d.vault, 6_100), custody: nth(&sg, 3, d.custody, 6_100), sg }
}

/// The end `st` (saying `tk`, its vault note of `u` units) stated by its stater through `KpfBiStateToken`.
fn state(w: &W, pos: &OLive<TokenPosition>, st: &Statement, tk: &PosWithdraw, u: i64) -> OBuilt {
    let who = [&w.a, &w.b, &w.c].into_iter().find(|k| xk(k) == st.stater_key).expect("a key of the world");
    let f = w.coin(who);
    tkb::token_state(&w.lib, pos, &w.script("KpfBiStateToken"), st, &tk.said(), u, w.payer(who, &f)).expect("built")
}

/// The point `point` of `st` (landed in `sg`) disputed by C.
fn disputed(w: &W, sg: &OSigned, st: &Statement, point: i64) -> OLive<Pointed> {
    let live = nth(sg, 0, *st, LANDED);
    let fd = w.coin(&w.c);
    let (bp, q) = tb::bilateral_point(&w.lib, &live, &w.script("KpfStmtDisputePoint"), xk(&w.c), point, w.payer(&w.c, &fd)).expect("a dispute");
    nth(&w.ok("a point disputed", &bp), 0, q, LANDED + 10)
}

/// Point 0 of `st` disputed and answered by `KpfBiAnswerCloseToken`: the verdict; the answer taken, the other refused.
fn end_answered(w: &W, pos: &OLive<TokenPosition>, sg: &OSigned, st: &Statement, tk: &PosWithdraw) -> bool {
    let q = disputed(w, sg, st, 0);
    let on = pos.s.bound_by(st.kind, tk.side, st.t0, &st.stater_key);
    let answer = |force: Option<bool>| {
        let fc = w.coin(&w.f);
        tkb::token_answer_close(&w.lib, &q, &on, tk, &w.script("KpfBiAnswerCloseToken"), xk(&w.f), w.payer(&w.f, &fc), force).expect("an answer")
    };
    let (ba, right) = answer(None);
    w.ok(if right { "the end answered RIGHT" } else { "the end answered WRONG" }, &ba);
    let (forced, _) = answer(Some(!right));
    assert!(!w.takes(&forced), "the other verdict is refused");
    right
}

/// The statement in `sg` applied by anyone, undisputed.
fn applied(w: &W, sg: &OSigned, st: &Statement) -> OSigned {
    let live = nth(sg, 0, *st, LANDED);
    let f = w.coin(&w.f);
    w.ok("applied", &tb::bilateral_apply(&w.lib, &live, &w.script("KpfStmtApply"), w.payer(&w.f, &f)).expect("an apply"))
}

/// The vault note an apply `sa` wrote of `on` paying `u`, paid by C: the tokens' states written, and the transaction.
fn vault_paid(w: &W, d: &Dep, sa: &OSigned, on: &TokenPosition, u: i64) -> (Vec<TokenState>, OSigned) {
    let note = on.vault_note(u);
    let live = find(w, sa, &note.hash(), note, 7_200);
    assert_eq!(live.id, d.pos.id, "the vault note is under the registry's id");
    assert_eq!(live.value as i64, VAULT_VALUE, "it holds VL");
    let f = w.coin(&w.c);
    let (b, states) = tkb::token_pay_vault(&w.lib, &d.vault, &live, &d.custody, &w.script("KpfBiPayVaultNote"), w.payer(&w.c, &f)).expect("a payment");
    let sg = w.ok("the vault note paid", &b);
    let vid = d.vault.id.unwrap();
    assert!(sg.tx.outputs.iter().all(|o| o.covenant.is_none_or(|c| c.covenant_id != vid)), "nothing goes on under the vault's id");
    (states, sg)
}

fn k4(v: i64) -> f64 {
    (v as f64 / 1e4).round() / 1e4
}

/// The withdrawal `st` (saying `tk`) stated by its stater through `KpfBiStateTokenWithdraw`.
fn take_state(w: &W, pos: &OLive<TokenPosition>, st: &Statement, tk: &PosWithdraw) -> OBuilt {
    let who = [&w.a, &w.b, &w.c].into_iter().find(|k| xk(k) == st.stater_key).expect("a key of the world");
    let f = w.coin(who);
    tkb::token_take_state(&w.lib, pos, &w.script("KpfBiStateTokenWithdraw"), st, &tk.said(), w.payer(who, &f)).expect("built")
}

/// Point 0 of the withdrawal `st` disputed by C and answered by `KpfBiAnswerWithdrawToken`: the verdict; the answer
/// taken, the other verdict refused.
fn take_answered(w: &W, pos: &OLive<TokenPosition>, sg: &OSigned, st: &Statement, tk: &PosWithdraw) -> bool {
    let q = disputed(w, sg, st, 0);
    let on = pos.s.bound_by(st.kind, tk.side, st.t0, &st.stater_key);
    let answer = |force: Option<bool>| {
        let fc = w.coin(&w.f);
        tkb::token_answer_take(&w.lib, &q, &on, tk, &w.script("KpfBiAnswerWithdrawToken"), xk(&w.f), w.payer(&w.f, &fc), force).expect("an answer")
    };
    let (ba, right) = answer(None);
    w.ok(if right { "the withdrawal answered RIGHT" } else { "the withdrawal answered WRONG" }, &ba);
    let (forced, _) = answer(Some(!right));
    assert!(!w.takes(&forced), "the other verdict is refused");
    right
}

/// A withdrawal of the model's arithmetic whose rule nobody asked (a forgery the tool does not make): `side` takes
/// `amount` at the prices `fx` and `p`, cutting leg `k` by `u` (0: none), or with the token leg leaving.
#[allow(clippy::too_many_arguments)]
fn forged(pos: &OLive<TokenPosition>, side: i64, amount: i64, fx: i64, p: i64, k: i64, u: i64, out: bool) -> (Statement, PosWithdraw) {
    let x = &pos.s;
    let held = pos.value as i64;
    let rows = x.trace_cut_at(&[fx], p, T0, k.min(1), if k == 1 { u } else { 0 });
    let tk = if out { PosWithdraw { side, amount, rows, skip: x.token_place(), leave: None } } else { PosWithdraw::of_cut(side, amount, rows, k, if u != 0 { SC } else { 0 }, u) };
    let outs = x.take_outs(&tk, T0, held).expect("the model's outputs");
    let key = x.x.key_of(side).expect("a side");
    let on = x.bound_by(KIND_POSITION_WITHDRAW, side, T0, &key);
    (Statement { position: on.hash(), dispute_period: x.x.dispute_period, max_delay: x.x.t.late_daa, kind: KIND_POSITION_WITHDRAW, t0: T0, arg: tk.arg(), outs, bond: x.bond_of(side), stater_key: key, held }, tk)
}

/// The keypair of `side` of the world's positions.
fn side_key(w: &W, side: i64) -> &Keypair {
    if side == SIDE_A {
        &w.a
    } else {
        &w.b
    }
}

/// The paper's lines of T3.1 on P183-T: each stated by the tool, its point 0 answered RIGHT (the other verdict refused);
/// stated again on a fresh deposit and applied, nobody disputing: the position as it goes on, the payments, and where the
/// token leg leaves the plain position and the vault note paying every unit back to A, a close of it taken after.
#[test]
fn the_withdrawals_of_t3_1() {
    let w = world();
    let script = w.script("KpfBiStateTokenWithdraw");
    let lines: [(&str, i64, i64, i64, i64, i64, i64, bool); 4] = [
        ("B's gain at 9, A standing on its tokens", SIDE_B, 15 * KAS, 900_000_000, CAP, 0, 0, false),
        ("A's gain at 10.5", SIDE_A, 922_500_000, 1_050_000_000, CAP, 0, 0, false),
        ("A's tokens leaving at 10.5", SIDE_A, 922_500_000, 1_050_000_000, CAP, 0, 0, true),
        ("A's part of 5 units at 9.4, nothing out", SIDE_A, 0, 940_000_000, CAP, 1, 5 * SC, false),
    ];
    for (what, side, amount, fx, p, k, u, out) in lines {
        // The most the side takes out (a part takes nothing here: its most is 1.415 KAS).
        let d0 = deposit(&w, 10 * KAS, 10 * KAS, 100);
        let most = d0.pos.s.take_max(side, &[fx], p, T0, k, u, out);
        assert_eq!(most, if u != 0 { 141_500_000 } else { amount }, "{what}: the most taken out");
        assert!(d0.pos.s.take(side, most + 1, &[fx], p, T0, d0.pos.value as i64, k, u, out).is_err(), "{what}: a sompi more refused by the tool");
        let who = side_key(&w, side);
        let fa = w.coin(who);
        let (b, st, tk) = tkb::token_withdraw(&w.lib, &d0.pos, &script, side, amount, &[fx], p, T0, k, u, out, w.payer(who, &fa)).unwrap_or_else(|x| panic!("{what}: {x}"));
        let sg = w.ok(what, &b);
        assert!(take_answered(&w, &d0.pos, &sg, &st, &tk), "{what}: point 0 RIGHT");

        let d = deposit(&w, 10 * KAS, 10 * KAS, 100);
        let fa = w.coin(who);
        let (b, st, tk) = tkb::token_withdraw(&w.lib, &d.pos, &script, side, amount, &[fx], p, T0, k, u, out, w.payer(who, &fa)).expect("stated again");
        let sg = w.ok(what, &b);
        let sa = applied(&w, &sg, &st);
        let on = d.pos.s.bound_by(KIND_POSITION_WITHDRAW, side, T0, &st.stater_key);
        let after = on.take_after(&tk, T0).expect("the position after");
        assert_eq!(sa.tx.outputs[0].script_public_key, hash_spk(&w.lib, &after.hash()), "{what}: the position as it goes on, at the statement's place");
        assert_eq!(sa.tx.outputs[0].value as i64, st.outs.list()[0].value, "{what}: what it holds");
        assert_eq!(paid_to(&sa, &st.stater_key), amount + st.bond, "{what}: the amount and the bond to the stater");
        println!("{what}: the statement {} bytes (storage {}), the apply {} bytes (storage {})", sg.mass.size, sg.mass.storage, sa.mass.size, sa.mass.storage);
        match after {
            TakeAfter::Stepped(..) => panic!("a withdrawal is no step"),
            TakeAfter::Token(t) => {
                assert_eq!(t.tl, d.pos.s.tl, "{what}: the token leg kept");
                assert_eq!(t.x.legs[0].entry, fx, "{what}: the leg entered again at its price (a mark)");
                assert_eq!(sa.tx.outputs[0].value as i64, t.pot() + VAULT_VALUE, "{what}: the pot and the vault note's coins");
                match side {
                    SIDE_B => assert_eq!((t.x.a_margin, t.x.b_margin), (0, 5 * KAS), "{what}: B's 5 KAS floor stays"),
                    _ if u == 0 => assert_eq!((t.x.a_margin, t.x.b_margin), (577_500_000, 5 * KAS), "{what}: A's 5.775 KAS floor stays, B's 5 KAS above its line"),
                    _ => {
                        assert_eq!((t.x.a_margin, t.x.b_margin, t.x.legs[0].size), (4 * KAS, 8 * KAS, 5 * SC), "{what}: A's 4 KAS, B's 8 of 16, 5 units");
                        assert_eq!((t.x.a_counter_margin, t.x.b_counter_margin), (250_000_000, 250_000_000), "{what}: the counter margins scaled");
                        assert_eq!(paid_to(&sa, &xk(&w.b)), 8 * KAS, "{what}: B paid its margin on the cut");
                    }
                }
            }
            TakeAfter::Plain(x, note) => {
                assert!(out, "{what}: the token leg leaves");
                assert_eq!((x.a_margin, x.b_margin, x.legs.len(), x.legs[0].entry), (577_500_000, 5 * KAS, 1, fx), "{what}: A keeps its floor of 5.775 KAS, one leg at 10.5");
                assert_eq!(x.legs_n(), 1, "{what}: a leg less counted");
                assert_eq!(sa.tx.outputs[0].value as i64, x.pot(), "{what}: the pot alone, the vault note's coins out");
                assert_eq!(note, on.vault_note(0));
                let (states, _) = vault_paid(&w, &d, &sa, &on, 0);
                assert_eq!(states, vec![TokenState::p2pk(100, xk(&w.a), ext())], "{what}: every unit back to A");
                // The plain position after is a position of the 183 form: A's close of it, after its time, is taken by
                // KpfBiState.
                let plain = nth(&sa, 0, x.clone(), 7_200);
                let (cst, ctk, _) = x.leave(SIDE_A, &[1_050_000_000], 9_200, plain.value as i64).expect("A's close of the plain position");
                let fa = w.coin(&w.a);
                w.ok("A's close of the position the token left", &tb::bilateral_state(&w.lib, &plain, &w.script("KpfBiState"), &cst, &ctk.said(), w.payer(&w.a, &fa)).expect("built"));
            }
        }
    }
}

/// Forged withdrawals stated (the statement holds its outputs alone), each point 0 WRONG, and the tool refuses each; at
/// the threshold, 0.058 a token, B's withdrawal RIGHT.
#[test]
fn the_wrong_ones() {
    let w = world();
    let lines: [(&str, i64, i64, i64, i64, i64, i64, bool); 5] = [
        ("B's 15 KAS at 9, a token at 0.057: A below its line on its tokens", SIDE_B, 15 * KAS, 900_000_000, 5_700_000, 0, 0, false),
        ("A's 9.2251 KAS at 10.5", SIDE_A, 922_510_000, 1_050_000_000, CAP, 0, 0, false),
        ("A's 13.95 KAS at 11, B left below its line (A liquidates it instead)", SIDE_A, 1_395_000_000, 1_100_000_000, CAP, 0, 0, false),
        ("A's tokens leaving at 9.5, its floor of 5.225 above its due of 5", SIDE_A, 0, 950_000_000, CAP, 0, 0, true),
        ("A's part at 9.4, a token at 0: A below its line", SIDE_A, 0, 940_000_000, 0, 1, 5 * SC, false),
    ];
    for (what, side, amount, fx, p, k, u, out) in lines {
        let d = deposit(&w, 10 * KAS, 10 * KAS, 100);
        assert!(d.pos.s.take(side, amount, &[fx], p, T0, d.pos.value as i64, k, u, out).is_err(), "{what}: the tool refuses it");
        let (st, tk) = forged(&d.pos, side, amount, fx, p, k, u, out);
        let sg = w.ok(what, &take_state(&w, &d.pos, &st, &tk));
        assert!(!take_answered(&w, &d.pos, &sg, &st, &tk), "{what}: point 0 WRONG");
    }
    // The threshold: A's tokens counting 4.06 KAS at 0.058 hold A at its line of 4.05 KAS: B's withdrawal RIGHT.
    let d = deposit(&w, 10 * KAS, 10 * KAS, 100);
    let fb = w.coin(&w.b);
    let (b, st, tk) = tkb::token_withdraw(&w.lib, &d.pos, &w.script("KpfBiStateTokenWithdraw"), SIDE_B, 15 * KAS, &[900_000_000], 5_800_000, T0, 0, 0, false, w.payer(&w.b, &fb)).expect("B's withdrawal at 0.058");
    let sg = w.ok("B's withdrawal at the threshold", &b);
    assert!(take_answered(&w, &d.pos, &sg, &st, &tk), "at 0.058 RIGHT");
    // Without the tokens counted B could neither withdraw nor liquidate: the built rule on the plain position.
    let plain = pos183(&w, 10 * KAS, 10 * KAS);
    assert!(plain.s.take(SIDE_B, 15 * KAS, &[900_000_000], T0, plain.value as i64).is_err(), "on the plain position B liquidates A instead");
}

/// What `KpfBiStateTokenWithdraw` refuses when stated, the honest statement taken; and the built `KpfBiAnswerWithdraw`
/// refuses a token withdrawal's end either way (it cannot open the marked fixed part).
#[test]
fn the_statement_refuses() {
    let w = world();
    let d = deposit(&w, 10 * KAS, 10 * KAS, 100);
    let pos = &d.pos;
    let (st, tk) = pos.s.take(SIDE_B, 15 * KAS, &[900_000_000], CAP, T0, pos.value as i64, 0, 0, false).expect("B's withdrawal");
    assert!(w.takes(&take_state(&w, pos, &st, &tk)), "the honest statement is taken");
    assert!(!w.takes(&take_state(&w, pos, &Statement { stater_key: xk(&w.c), ..st }, &tk)), "a stranger's key refused");
    let (s, t) = forged(pos, SIDE_B, 0, 900_000_000, CAP, 0, 0, true);
    assert!(!w.takes(&take_state(&w, pos, &s, &t)), "B stating A's token leg's leave refused");
    let (s, t) = forged(pos, SIDE_A, 0, 940_000_000, CAP, 2, 50, false);
    assert!(!w.takes(&take_state(&w, pos, &s, &t)), "a part of the token row refused");
    let (s, t) = forged(pos, SIDE_A, 0, 1_100_000_000, CAP, 0, 0, false);
    assert!(!w.takes(&take_state(&w, pos, &s, &t)), "nothing taken out with nothing cut refused");
    let mut l: Vec<(Out, bool)> = st.outs.list().iter().enumerate().map(|(i, o)| (*o, st.outs.is_note(i))).collect();
    l[0].0.value -= 1;
    assert!(!w.takes(&take_state(&w, pos, &Statement { outs: Outs::with_notes(&l).unwrap(), ..st }, &tk)), "the position as it goes on a sompi less refused");
    let t1 = PosWithdraw { skip: 1, ..tk.clone() };
    assert!(!w.takes(&take_state(&w, pos, &Statement { arg: t1.arg(), ..st }, &t1)), "a futures leg named as left out refused");
    assert!(pos.s.take_refusal(T0, &t1.said(), &st.outs, &st.stater_key, pos.value as i64).is_some(), "the model refuses it too");
    // KpfBiStateToken takes no withdrawal of a token position.
    assert!(pos.s.state_refusal(KIND_POSITION_WITHDRAW, T0, &tk.said(), &st.outs, &st.stater_key, pos.value as i64, 0, false).is_some());
    // The built answer of a withdrawal, shown the position as Bilateral has one (without the token leg, or with it as a
    // futures leg), either verdict: refused.
    let sg = w.ok("B's withdrawal stated", &take_state(&w, pos, &st, &tk));
    let q0 = disputed(&w, &sg, &st, 0);
    let on = pos.s.bound_by(st.kind, tk.side, st.t0, &st.stater_key);
    let mut with_leg = on.x.clone();
    with_leg.legs.push(XLeg { size: 100, dir: LONG, entry: CAP, ..pos.s.tl.as_xleg() });
    with_leg.count = 2;
    for b in [Bilateral { count: on.count(), ..on.x.clone() }, with_leg] {
        for right in [true, false] {
            let fc = w.coin(&w.f);
            let built = tb::bilateral_answer_by(&w.lib, &q0, &b, &tk, &w.script("KpfBiAnswerWithdraw"), false, xk(&w.f), w.payer(&w.f, &fc), right).expect("built");
            assert!(!w.takes(&built), "KpfBiAnswerWithdraw refuses a token withdrawal, verdict {right}");
        }
    }
}

/// The points of B's withdrawal at 9 (the token at 0.5): the futures row (1) by `KpfStmtAnswerRow`, the futures price (2)
/// and the token's (4) cited, the token row (3) with none, each RIGHT and the other verdict refused; of A's part at 9.4,
/// the futures row with its cut RIGHT.
#[test]
fn the_points_of_a_withdrawal() {
    let w = world();
    let tm = token().market();
    let d = deposit(&w, 10 * KAS, 10 * KAS, 100);
    let pos = &d.pos;
    let (st, tk) = pos.s.take(SIDE_B, 15 * KAS, &[900_000_000], CAP, T0, pos.value as i64, 0, 0, false).expect("B's withdrawal");
    let sg = w.ok("B's withdrawal", &take_state(&w, pos, &st, &tk));
    let on = pos.s.bound_by(st.kind, SIDE_B, T0, &st.stater_key);
    for (point, cite) in [(2, Some(w.cited_of(w.market.id(), 900_000_000))), (4, Some(w.cited_of(tm, CAP))), (3, None)] {
        let q = disputed(&w, &sg, &st, point);
        let fc = w.coin(&w.f);
        let cs = w.script("KpfPriceCite");
        let ans = |force: Option<bool>| tkb::token_answer_point(&w.lib, &q, &on, &tk, &w.script("KpfBiAnswerPriceToken"), cite.as_ref().map(|c| (&cs, c)), xk(&w.f), w.payer(&w.f, &fc), force).expect("an answer");
        let (b, right) = ans(None);
        assert!(right, "point {point} RIGHT");
        w.ok("a point answered", &b);
        let (b, _) = ans(Some(false));
        assert!(!w.takes(&b), "point {point}: WRONG refused");
    }
    // What a member reads of it: the statement's own transaction shows the position it spent, the token's mark and its
    // legs (`post::states_shown`), so that a disputed price of a withdrawal is posted for as any.
    let shown = kpf_protocol::post::states_shown(&sg.tx).pop().expect("the withdrawal's own transaction is read");
    assert_eq!((shown.script, shown.fixed, shown.root), ("KpfBiStateTokenWithdraw", pos.s.fixed_hash(), pos.s.legs_root()));
    let legs = kpf_protocol::post::legs_in(&sg.tx.payload).expect("the withdrawal carries the legs");
    assert!(shown.holds(&legs) && legs.market_of(1) == Some((pos.s.tl.committee, tm)), "the token row's price is the token's market's");
    let q1 = disputed(&w, &sg, &st, 1);
    let fc = w.coin(&w.f);
    let (b, right) = tb::bilateral_answer_row(&w.lib, &q1, &tk, 1, &[0; 32], &pos.s.x.legs[0], &w.script("KpfStmtAnswerRow"), xk(&w.f), w.payer(&w.f, &fc), None).expect("an answer");
    assert!(right, "the futures row RIGHT");
    w.ok("the futures row answered", &b);
    // A's part: its futures row holds the cut.
    let d = deposit(&w, 10 * KAS, 10 * KAS, 100);
    let (st, tk) = d.pos.s.take(SIDE_A, 0, &[940_000_000], CAP, T0, d.pos.value as i64, 1, 5 * SC, false).expect("A's part");
    let sg = w.ok("A's part", &take_state(&w, &d.pos, &st, &tk));
    let q1 = disputed(&w, &sg, &st, 1);
    let fc = w.coin(&w.f);
    let (b, right) = tb::bilateral_answer_row(&w.lib, &q1, &tk, 1, &[0; 32], &d.pos.s.x.legs[0], &w.script("KpfStmtAnswerRow"), xk(&w.f), w.payer(&w.f, &fc), None).expect("an answer");
    assert!(right, "the part's futures row RIGHT");
    w.ok("the part's row answered", &b);
}

/// Review A24A-3 on a token position (docs/DESIGN-H3-H4.md 4.1). A's part says the cut -(2^63 - 1) and the scale
/// -(2^63 - 1) / 7, whose piece is 7 units, and writes in its row's second chain a leg of its own: 3 units entered at 1.
/// As the scripts were, `KpfBiStateTokenWithdraw` took it and its row was answered by neither verdict: the position after
/// was of A's own writing. Now it is not stated, nor any part whose scale or cut is out of its bounds; and stated all the
/// same, the row of each is answered WRONG.
#[test]
fn a24a_3_a_part_whose_cut_passes_64_bits() {
    let w = world();
    let d = deposit(&w, 10 * KAS, 10 * KAS, 100);
    let pos = &d.pos;
    let held = pos.value as i64;
    let put = |said: &mut Vec<u8>, at: usize, v: i64| said[at..at + 8].copy_from_slice(&kpf_protocol::state::sm8(v));
    let (honest, tk) = forged(pos, SIDE_A, 0, 10 * KAS, CAP, 1, 7 * SC, false);
    let on = pos.s.bound_by(honest.kind, SIDE_A, T0, &honest.stater_key);
    // Whether it is stated; its row (WRONG, RIGHT); its end (WRONG, RIGHT).
    let run = |outs: Outs, said: &[u8]| {
        let st = Statement { arg: kpf_protocol::committee::blake2b(said), outs, ..honest };
        let tk = PosWithdraw::read(said).expect("read");
        let f = w.coin(&w.a);
        let stated = w.takes(&tkb::token_take_state(&w.lib, pos, &w.script("KpfBiStateTokenWithdraw"), &st, said, w.payer(&w.a, &f)).expect("built"));
        let at = |point: i64| OLive { s: Pointed { st, disputer: xk(&w.c), point }, value: (st.held + 2 * st.bond) as u64, id: pos.id, op: op(w.k()), daa: LANDED + 10 };
        let f = w.coin(&w.f);
        let row = [false, true].map(|v| w.takes(&tb::bilateral_answer_row(&w.lib, &at(1), &tk, 1, &[0; 32], &pos.s.x.legs[0], &w.script("KpfStmtAnswerRow"), xk(&w.f), w.payer(&w.f, &f), Some(v)).expect("built").0));
        let end = [false, true].map(|v| w.takes(&tkb::token_answer_take(&w.lib, &at(0), &on, &tk, &w.script("KpfBiAnswerWithdrawToken"), xk(&w.f), w.payer(&w.f, &f), Some(v)).expect("built").0));
        (stated, row, end)
    };
    let real = run(honest.outs, &tk.said());
    assert_eq!(real, (true, [false, true], [false, true]), "the honest part");
    // The leg of A's own writing, the outputs as the script asks them of it.
    let mut leg = pos.s.x.legs[0];
    (leg.size, leg.entry) = (3 * SC, KAS);
    let h1 = kpf_protocol::committee::blake2b(&[&[0u8; 32][..], &kpf_protocol::thin::leg_bytes(&leg)].concat());
    let h2 = kpf_protocol::committee::blake2b(&[&h1[..], &pos.s.tl.bytes()].concat());
    let mut said = tk.said();
    said[196..228].copy_from_slice(&h1);
    said[308..340].copy_from_slice(&h2);
    let outs = pos.s.take_outs(&PosWithdraw::read(&said).expect("read"), T0, held).expect("the outputs");
    put(&mut said, 91, -(i64::MAX / 7));
    put(&mut said, 108, -i64::MAX);
    let raid = run(outs, &said);
    println!("the raid: stated, its row (WRONG, RIGHT), its end: {raid:?}");
    let mut open = vec![];
    for (sc, u) in [(-SC, -7 * SC), (-1, -7), (-(i64::MAX / 7), -i64::MAX), (i64::MAX / 7, i64::MAX), (-(1 << 60), -7 * (1 << 60)), (SC * 10 + 1, 7 * (SC * 10 + 1)), (0, 7), (SC, 0), (SC, -7 * SC), (SC, i64::MAX), (SC, -i64::MAX)] {
        let mut x = tk.said();
        put(&mut x, 91, sc);
        put(&mut x, 108, u);
        let got = run(honest.outs, &x);
        println!("scale {sc}, cut {u}: {got:?}");
        if got.0 || (u != 0 && got.1 != [true, false]) {
            open.push((sc, u));
        }
    }
    assert_eq!((raid.0, raid.1), (false, [true, false]), "the raid is not stated, and its row is WRONG");
    assert!(open.is_empty(), "stated, or its row not WRONG: {open:?}");
}

/// Over random books (margins 1 to 30 KAS, a price of 5 to 15, a token of 0 to 1 KAS): the most a side takes out is the
/// same at any token price (no coin leaves on the token); each withdrawal the tool states is right where it is bound and
/// accounts every coin (the margins after, the amount and what a part pays the other side are the pot); the token leg
/// leaves only where the side keeps its whole floor in coins.
#[test]
fn no_coin_leaves_on_the_token() {
    let w = world();
    let d = deposit(&w, 10 * KAS, 10 * KAS, 100);
    let mut seed: u64 = 0x9e3779b97f4a7c15;
    let mut next = |m: i64| -> i64 {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        ((seed >> 33) as i64) % m
    };
    let (mut taken, mut refused, mut left) = (0, 0, 0);
    for _ in 0..3_000 {
        let (am, bm) = ((1 + next(30)) * KAS, (1 + next(30)) * KAS);
        let x = TokenPosition { x: Bilateral { a_margin: am, b_margin: bm, ..d.pos.s.x.clone() }, ..d.pos.s.clone() };
        let held = x.pot() + VAULT_VALUE;
        let fx = 500_000_000 + next(1_000) * 1_000_000;
        let p = next(100) * 1_000_000;
        let side = 1 + next(2);
        let most = x.take_max(side, &[fx], p, T0, 0, 0, false);
        for q in [0, CAP / 3, CAP, 4 * CAP] {
            assert_eq!(x.take_max(side, &[fx], q, T0, 0, 0, false), most, "no coin leaves on the token");
        }
        if most >= PAY_MIN {
            match x.take(side, most, &[fx], p, T0, held, 0, 0, false) {
                Ok((st, tk)) => {
                    taken += 1;
                    let key = x.x.key_of(side).unwrap();
                    let b = x.bound_by(KIND_POSITION_WITHDRAW, side, T0, &key);
                    assert!(b.take_end_right(&tk, &key, held));
                    let Some(TakeAfter::Token(t)) = b.take_after(&tk, T0) else { panic!("the token stays") };
                    assert_eq!(t.x.a_margin + t.x.b_margin + most, x.x.a_margin + x.x.b_margin, "every coin accounted");
                    assert_eq!(st.outs.list()[0].value, held - most);
                }
                Err(_) => refused += 1,
            }
        }
        if side == x.tl.side {
            let rows = x.trace_cut_at(&[fx], p, T0, 0, 0);
            let last = *rows.last().unwrap();
            let (due, _) = x.x.line_at(side, &last);
            let whole = x.x.floor_cut(side, &last, 0);
            let ok = x.take(side, 0, &[fx], p, T0, held, 0, 0, true).is_ok();
            if ok {
                left += 1;
                assert!(due >= whole, "the token leaves only where the side keeps its whole floor in coins");
            }
        }
    }
    println!("{taken} withdrawals taken at the most, {refused} refused by a line, {left} token legs left");
    assert!(taken > 100 && refused > 0 && left > 10, "each kind is met");
}

/// The two scripts' bytes, and the deepest stack each asked of the budget in a run of the paper's lines.
#[test]
fn sizes_and_masses() {
    let sizes: Vec<(&str, usize)> = ["KpfBiStateTokenTake", "KpfBiStateTokenCut", "KpfBiAnswerWithdrawToken"].into_iter().map(|n| (n, tb::code_of(n).expect("pinned").len())).collect();
    println!("the scripts' bytes: {sizes:?}");
    // KpfBiStateTokenTake and KpfBiStateTokenCut grew by the token-row chain pin of A24G-1 (and the pot floor of A24G-2
    // in the cut): docs/audit/REVIEW-A24G-h3-h4.md, "Fixed".
    assert_eq!(sizes, vec![("KpfBiStateTokenTake", 1_434), ("KpfBiStateTokenCut", 1_871), ("KpfBiAnswerWithdrawToken", 2_997)]);
    let w = world();
    let d = deposit(&w, 10 * KAS, 10 * KAS, 100);
    let fa = w.coin(&w.a);
    let (b, st, tk) = tkb::token_withdraw(&w.lib, &d.pos, &w.script("KpfBiStateTokenWithdraw"), SIDE_A, 922_500_000, &[1_050_000_000], CAP, T0, 0, 0, true, w.payer(&w.a, &fa)).expect("A's tokens leaving");
    let sg = w.ok("A's tokens leaving", &b);
    assert!(take_answered(&w, &d.pos, &sg, &st, &tk));
    println!("a withdrawal: {} bytes, compute {}, storage {}", sg.mass.size, sg.mass.compute, sg.mass.storage);
}

/// Step T3.3 on the form of both margins: `KpfBiHandOver` takes a token position as any (2.5): A's side to C, its tokens
/// with it (C's close at 8.5 owes 5 KAS beyond its coins: 15 units to B, the 85 left to C); B's side to C, C then facing
/// A's tokens (A's close at 8.5 pays C the 15 units).
#[test]
fn a_hand_over_of_a_token_position() {
    let w = world();
    for side in [SIDE_A, SIDE_B] {
        let d = deposit(&w, 10 * KAS, 10 * KAS, 100);
        let fc = w.coin(&w.c);
        let (b, next) = tkb::token_hand_over(&w.lib, &d.pos, &w.script("KpfBiHandOver"), side, xk(&w.c), 0, w.payer(&w.c, &fc)).expect("a hand-over");
        let sg = w.ok("a side handed to C", &b);
        assert_eq!(next.x.key_of(side), Some(xk(&w.c)));
        assert_eq!(next.tl, d.pos.s.tl, "the token leg kept");
        let after = nth(&sg, 0, next.clone(), 6_300);
        let (st, tk, e) = after.s.close(SIDE_A, &[850_000_000], CAP, T0, after.value as i64).expect("A's side closes");
        assert_eq!(e.u, 15);
        w.ok("A's side's close after the hand-over", &state(&w, &after, &st, &tk, e.u));
        let on = after.s.bound_by(st.kind, SIDE_A, T0, &st.stater_key);
        let n = on.vault_note(e.u);
        if side == SIDE_A {
            assert_eq!((n.owner, n.to), (xk(&w.c), xk(&w.b)), "C owns what is left of the tokens; B is paid its units");
        } else {
            assert_eq!((n.owner, n.to), (xk(&w.a), xk(&w.c)), "A owns its tokens; C is paid the units");
        }
    }
}


/// Review IR26-2, joined to T3.1 when the review line met main: the end of a withdrawal of a token position is judged by
/// `TokenPosition::end_judged` as `KpfBiAnswerWithdrawToken` computes it (`take_end_judged`), never by the ends of kinds 3
/// and 4 (`core`, which has no verdict of a withdrawal: every withdrawal judged so had no verdict, and the loop disputed
/// an honest one at point 0). The tool's withdrawals have their verdict, RIGHT; and every value at the edges of 64 bits
/// at every field of the last row a stater writes (its gain, notionals, extras and price, the futures row's price, the
/// amount), on the root's chain, of a plain withdrawal, a part and the token leg leaving, is judged without a panic, the
/// verdict the model gives taken at the engine and the other refused, neither where it has none.
#[test]
fn ir26_2_joined_the_sweep_of_token_withdrawals() {
    const EDGES: [i64; 8] = [0, 1, -1, 1_000_000_000, i64::MAX / 2, i64::MAX, -i64::MAX, i64::MAX / 10_000 + 1];
    let calm = |what: &str, f: &mut dyn FnMut() -> Option<bool>| std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)).unwrap_or_else(|_| panic!("{what}: the model panicked"));
    let w = world();
    let (mut n, mut dead, mut right) = (0, 0, 0);
    let lines: [(i64, i64, i64, i64, i64, bool); 3] = [(SIDE_B, 15 * KAS, 900_000_000, 0, 0, false), (SIDE_A, 922_500_000, 1_050_000_000, 0, 0, true), (SIDE_A, 0, 940_000_000, 1, 5 * SC, false)];
    for (side, amount, fx, k, u, out) in lines {
        let d = deposit(&w, 20 * KAS, 20 * KAS, 100);
        let held = d.pos.value as i64;
        let (st, tk) = forged(&d.pos, side, amount, fx, CAP, k, u, out);
        let on = d.pos.s.bound_by(st.kind, side, T0, &st.stater_key);
        assert_eq!(on.end_judged(st.kind, &tk, &st.stater_key, &st.outs, held), Some(on.take_end_right(&tk, &st.stater_key, held)), "the withdrawal's own verdict");
        for v in EDGES {
            for place in 0..8 {
                let mut t = tk.clone();
                let last = t.rows.len() - 1;
                match place {
                    0 => t.rows[last].gain = v,
                    1 => t.rows[last].wa = v,
                    2 => t.rows[last].wb = v,
                    3 => t.rows[last].ea = v,
                    4 => t.rows[last].eb = v,
                    5 => t.rows[last].a = v,
                    6 => t.rows[0].a = v,
                    _ => t.amount = v,
                }
                let what = format!("side {side}, out {out}, cut {u}: {v} at {place}");
                let s2 = Statement { arg: t.arg(), ..st };
                let verdict = calm(&what, &mut || on.end_judged(s2.kind, &t, &s2.stater_key, &s2.outs, held));
                let live = OLive { s: s2, value: (held + s2.bond) as u64, id: d.pos.id, op: op(w.k()), daa: LANDED };
                let fd = w.coin(&w.c);
                let (bp, q) = tb::bilateral_point(&w.lib, &live, &w.script("KpfStmtDisputePoint"), xk(&w.c), 0, w.payer(&w.c, &fd)).expect("a dispute");
                let q = nth(&w.ok("a point disputed", &bp), 0, q, LANDED + 10);
                let taken = |v: bool| {
                    let fc = w.coin(&w.f);
                    let (b, _) = tkb::token_answer_take(&w.lib, &q, &on, &t, &w.script("KpfBiAnswerWithdrawToken"), xk(&w.f), w.payer(&w.f, &fc), Some(v)).expect("an answer");
                    w.takes(&b)
                };
                let (yes, no) = (taken(true), taken(false));
                match verdict {
                    Some(r) => {
                        assert_eq!((yes, no), (r, !r), "{what}: the model's verdict {r} taken at the engine, the other refused");
                        right += r as usize;
                    }
                    None => {
                        assert!(!yes && !no, "{what}: no verdict in the model, neither taken at the engine");
                        dead += 1;
                    }
                }
                n += 1;
            }
        }
    }
    println!("{n} token withdrawals judged and held to the engine: {right} RIGHT, {dead} answered by neither verdict, the rest WRONG");
}

/// Review IR26-5, joined to T3.1: `KpfBiStateTokenWithdraw` holds `said` to six rows (`SAID_MAX`, 788 bytes), as the
/// review held the other state scripts: the model refuses a withdrawal's `said` padded to seven rows (900 bytes), and
/// takes the tool's.
#[test]
fn ir26_5_joined_a_token_withdrawal_said_capped() {
    let w = world();
    let d = deposit(&w, 20 * KAS, 20 * KAS, 100);
    let held = d.pos.value as i64;
    let (st, tk) = forged(&d.pos, SIDE_B, 15 * KAS, 900_000_000, CAP, 0, 0, false);
    assert_eq!(d.pos.s.take_refusal(T0, &tk.said(), &st.outs, &st.stater_key, held), None, "the tool's withdrawal is taken");
    let mut rows = tk.rows.clone();
    while rows.len() < 7 {
        rows.insert(0, rows[0]);
    }
    let padded = PosWithdraw { rows, ..tk.clone() }.said();
    assert_eq!(padded.len(), 900);
    let why = d.pos.s.take_refusal(T0, &padded, &st.outs, &st.stater_key, held).expect("refused");
    assert!(why.contains("six at the most"), "{why}");
}

/// H1: either side of a token position offered and taken by C alone. The token side's tokens go with it (C's close pays B
/// 15 units and C the 85 left, from the vault); a token leg of fewer tokens, another cap or another vault written in its
/// place, and the leaver paid a sompi less, are refused; a note of the plain position it was before the deposit is not of
/// it.
#[test]
fn h1_a_token_side_offered_and_taken() {
    use kpf_protocol::side;
    let w = world();
    for s in [SIDE_A, SIDE_B] {
        let before = pos183(&w, 10 * KAS, 10 * KAS);
        let stale = before.s.offered(s, KAS, 0, [0; 32], 90_000).expect("an offer before the deposit");
        let d = deposit(&w, 10 * KAS, 10 * KAS, 100);
        assert!(!side::is_offer_of(&d.pos.s, &stale), "a deposit of tokens ends the notes placed before it");
        let leaver = if s == SIDE_A { &w.a } else { &w.b };
        let o = side::offered(&d.pos.s, s, 4 * KAS, 0, xk(&w.c), 90_000).expect("offered");
        let anchor: kpf_protocol::thin_build::Anchor = OLive { s: (), value: KAS as u64, id: Some(w.oid), op: op(w.k()), daa: 6_000 };
        let f = w.coin(leaver);
        let sg = w.ok("a token's side offered", &tb::bilateral_offer_place(&w.lib, &anchor, &w.script("KpfOfferPlaceBilateral"), &o, KAS as u64, w.payer(leaver, &f)).expect("placed"));
        let note = nth(&sg, 0, o, 6_150);
        let f = vec![fund_at(xk(&w.c), w.k(), 6_300)];
        let p = w.payer(&w.c, &f);
        let (b, next) = side::offer_take(&w.lib, &d.pos, &note, &w.script("KpfOfferTakeBilateral"), xk(&w.c), 0, p).expect("a taking");
        let sg = w.ok("a token's side taken", &b);
        assert_eq!((next.tl, next.x.key_of(s)), (d.pos.s.tl, Some(xk(&w.c))));
        let as_ = |what: &str, y: &TokenPosition, paid: i64| {
            let b = side::offer_take_as(&w.lib, &d.pos, &note, &w.script("KpfOfferTakeBilateral"), xk(&w.c), 0, y, d.pos.value, paid, 3, p).expect("built");
            assert!(!w.takes(&b), "{what}: ACCEPTED");
        };
        as_("the leaver paid a sompi less", &next, 5 * KAS - 1);
        for (what, tl) in [("fewer tokens", TokenLeg { amount: 99, ..next.tl }), ("another cap", TokenLeg { cap: CAP * 2, ..next.tl }), ("another vault", TokenLeg { vault: [9; 32], ..next.tl })] {
            as_(what, &TokenPosition { tl, ..next.clone() }, 5 * KAS);
        }
        // (Another taker than the note names.)
        let f2 = vec![fund_at(xk(&w.f), w.k(), 6_300)];
        assert!(side::offer_take(&w.lib, &d.pos, &note, &w.script("KpfOfferTakeBilateral"), xk(&w.f), 0, w.payer(&w.f, &f2)).is_err());
        let after = nth(&sg, 0, next, 6_310);
        let (st, tk, e) = after.s.close(SIDE_A, &[850_000_000], CAP, T0, after.value as i64).expect("A's side closes");
        let ss = w.ok("the side's close after the taking", &state(&w, &after, &st, &tk, e.u));
        let sa = applied(&w, &ss, &st);
        let on = after.s.bound_by(st.kind, SIDE_A, T0, &st.stater_key);
        let (states, _) = vault_paid(&w, &d, &sa, &on, e.u);
        let owners: Vec<(i64, [u8; 32])> = states.iter().map(|t| (t.amount, t.owner)).collect();
        assert_eq!(owners, if s == SIDE_A { vec![(15, xk(&w.b)), (85, xk(&w.c))] } else { vec![(15, xk(&w.c)), (85, xk(&w.a))] });
    }
}
