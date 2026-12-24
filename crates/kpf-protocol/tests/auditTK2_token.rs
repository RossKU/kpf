//! Token collateral on the 249 form, step T2 (docs/DESIGN-TOKEN-LIVE.md, 4, 8 and "As built, T2"), at the engine
//! (`kpf_protocol::verify`), the reference KCC-20's own script running as in `auditTK1_token.rs`. Every transaction is the
//! tool's builders', or the model's arithmetic where a test forges what no builder writes.
//!
//! P249-T, the paper's example on the 249 form: A long 10 at 10 against B (100 KAS of notional), A's margin 10 KAS in the
//! position, B behind its reserve (500 KAS), and 100 of A's tokens added at a cap of 0.5 KAS a token with a haircut of
//! 30 % (TK 35 KAS).
//!
//! - `the_deposit_on_the_249_form`: V born, the leg last, the mark, VL, no reserve spent; refused without either key,
//!   with a token leg of the side behind, on a position of both sides behind, with a reserve spent beside, with a second
//!   token leg; the model's refusals.
//! - `built_scripts_refuse_a_249_token_position`: `KpfBiStateBehind` and `KpfBiStateLegsBehind` (every form shown),
//!   `KpfBiAnswerCloseBehind`, `KpfBiCloseBothBehind` and `KpfBiHandOverBehind` refuse it; `KpfBiDepositBehind` takes it.
//! - `ends_249`: each row of 4.2 stated, point 0 answered RIGHT (the other verdict refused), applied, the note applied
//!   by the built payer, the vault note paid: the note's coins, A's due, the units to B's key and back, to the sompi and
//!   the unit; the thresholds of liquidation with the token and without.
//! - `a_sompi_or_a_unit_off_249`: the units one more and one less, the note's coins and A's due a sompi off: WRONG.
//! - `price_points_249`: the futures row by `KpfStmtAnswerRow`, the futures price, the token's price and the token row by
//!   `KpfBiAnswerPriceToken` of a 249-byte moving part; a member reads the statement.
//! - `a_price_of_zero_249`: by A's key every unit owed, by B's none, in a liquidation judged by the citation.
//! - `called_reserve`: a stranger closes B's side, behind its called reserve, the reserve shown; the note applied by the
//!   built payer (its floor at once, the rest a claim), the claim paid its share and the call ended; B's units to its key.
//! - `the_reserve_shown`: a side's own close whose note asks the reserve more than the position holds shows it (IR5-3).
//! - `nothing_else_249`: no mark, no step, no exit, no liquidation of the side behind; a late statement voided.
//! - `random_books_249`: random token positions of the 249 form, every coin and unit accounted.
//! - `sizes_and_masses_249`: the three scripts' bytes, the deepest stack each asked; the masses.
//! - `a_hand_over_on_the_249_form` (step T3.3, docs/DESIGN-TOKEN-LIVE.md, "As built, T3"): A's side, the token's, handed
//!   to C by `KpfBiHandOver`, its tokens with it: C's close pays C what is left of them; refused: B's side (behind),
//!   a newcomer that is B, without C's signature, a position written with another time; the model refuses B's side.
//! - `ir26_2_joined_the_sweep_of_token_ends_249` and `ir26_5_joined_a_249_token_end_said_capped` (review IR26 joined to
//!   T2): an end of the 249 form judged as its script counts it, held to the engine at the edges of 64 bits, a last row
//!   of another chain WRONG; `said` held to six rows.

#![allow(dead_code)]

use std::cell::RefCell;
use std::collections::BTreeMap;

use kaspa_consensus_core::tx::{TransactionId, TransactionOutpoint, UtxoEntry};
use kaspa_consensus_core::Hash;
use kpf_protocol::backed::TokenOf;
use kpf_protocol::bilateral::*;
use kpf_protocol::bilateral_build::{self as tb};
use kpf_protocol::cite;
use kpf_protocol::cmarket::CMarket;
use kpf_protocol::committee::{blake2b, sign_price, Attestation, CommitteeParams, EpochTable, Member, SignedPrice, EMPTY_TABLE};
use kpf_protocol::cross::{XTerms, SIDE_A, SIDE_B};
use kpf_protocol::either::{Either, EitherNote, EitherOrder, BEHIND_LEAST, CALLED, NONE, TAKES_BEHIND};
use kpf_protocol::either_build::{self as eb, Behind};
use kpf_protocol::kob::TokenState;
use kpf_protocol::oracle_build::{OBuilt, OLive, OPlan, OSigned};
use kpf_protocol::reserve::{Reserve, NOTE_MIN};
use kpf_protocol::thin::{Out, Outs, Pointed, PosWithdraw, Statement, KIND_POSITION_CLOSE, KIND_POSITION_LIQUIDATE, KIND_POSITION_WITHDRAW};
use kpf_protocol::thin_build::{self as thb, hash_spk, Anchor, Cited, LibScript, Payer};
use kpf_protocol::token::*;
use kpf_protocol::token_build::{self as tkb};
use kpf_protocol::tx::{iv, p2pk_spk, KeySet, KeyUtxo, MIN_FEE_RATE};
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
    b[31] = 0x7f;
    TransactionOutpoint { transaction_id: TransactionId::from_bytes(b), index: 0 }
}
fn fund_at(key: [u8; 32], n: u32, daa: u64) -> KeyUtxo {
    KeyUtxo { outpoint: op(10_000 + n), amount: 1_000 * KAS as u64, daa, key }
}
fn terms() -> XTerms {
    XTerms { term: 6_048_000, mmr_bps: 500, g_bps: 50, liq_fee_bps: 50, keeper_fee_min: 10_000_000, carrier: 20_000_000, idle_daa: 864_000, grace_daa: 100, late_daa: 100, quiet_daa: 20 }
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
    fn takes(&self) -> (LibScript, LibScript) {
        let v: Vec<&LibScript> = self.scripts.iter().filter(|s| s.s == "KpfResTakeLeg").collect();
        (v[0].clone(), v[1].clone())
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
    fn who_of(&self, key: &[u8; 32]) -> &Keypair {
        [&self.a, &self.b, &self.c, &self.f].into_iter().find(|k| xk(k) == *key).expect("a key of the world")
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
    fn takes_it(&self, b: &OBuilt) -> bool {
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
    W { a, b, c, f, members, keys, lib, scripts, oid: Hash::from_bytes([0x5d; 32]), cid, market, table, chain: RefCell::new(vec![]), most: RefCell::new(BTreeMap::new()), n: RefCell::new(100) }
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
fn writes(w: &W, sg: &OSigned, h: &[u8; 32]) -> bool {
    sg.tx.outputs.iter().any(|o| o.script_public_key == hash_spk(&w.lib, h))
}
fn paid_to(sg: &OSigned, key: &[u8; 32]) -> i64 {
    sg.tx.outputs.iter().filter(|o| o.script_public_key == p2pk_spk(key)).map(|o| o.value as i64).sum()
}
fn k4(v: i64) -> f64 {
    (v as f64 / 1e4).round() / 1e4
}
/// Input `i`, an object, made the object of the state `h` (a test's forgery).
fn set_object(w: &W, b: &OBuilt, i: usize, h: &[u8; 32]) -> OBuilt {
    let mut c = b.clone();
    let redeem = kpf_protocol::thin_artifacts::kit().object(&w.lib, h);
    c.entries[i] = UtxoEntry::new(c.entries[i].amount, kaspa_txscript::pay_to_script_hash_script(&redeem), c.entries[i].block_daa_score, false, c.entries[i].covenant_id);
    match &mut c.plans[i] {
        OPlan::Contract { redeem: r, .. } => *r = redeem,
        _ => panic!("input {i} is not an object"),
    }
    c
}
/// Whether input `i` of `b`, signed, fails at the engine.
fn fails_at(w: &W, b: &OBuilt, i: usize) -> bool {
    match b.sign(&w.keys) {
        Ok(sg) => !kpf_protocol::verify::verify(&sg.tx, &sg.entries).input_ok(i),
        Err(_) => false,
    }
}
/// An input more: an object of the state `h` under the registry's id, named by input `l` at place `k`.
fn push_in(w: &W, b: &OBuilt, h: &[u8; 32], value: u64, n: u32, l: i64, k: i64) -> OBuilt {
    let mut c = b.clone();
    let redeem = kpf_protocol::thin_artifacts::kit().object(&w.lib, h);
    let spk = kaspa_txscript::pay_to_script_hash_script(&redeem);
    c.tx.inputs.push(kaspa_consensus_core::tx::TransactionInput::new_with_compute_budget(op(n), vec![], 0, 0));
    c.entries.push(UtxoEntry::new(value, spk, 6_000, false, Some(w.oid)));
    c.plans.push(OPlan::Contract { which: kpf_protocol::oracle_build::OWhich::T("KpfObject"), redeem, entry: "go", args: vec![iv(l), iv(k)] });
    c.input_labels.push("an object more".into());
    c
}

// ---------------------------------------------------------------- a position of the 249 form

struct Opened {
    r: OLive<Reserve>,
    seed: [u8; 32],
}

fn open(w: &W, owner: &Keypair, held: i64) -> Opened {
    let anchor: Anchor = OLive { s: (), value: KAS as u64, id: Some(w.oid), op: op(w.k()), daa: 6_000 };
    let f = w.coin(owner);
    let (b, r) = eb::reserve_open_bilateral(&w.lib, &anchor, &w.script("KpfResOpenBilateral"), terms(), w.tpl().committee, xk(owner), held, 1_000, w.payer(owner, &f)).expect("an opening");
    let sg = w.ok("a reserve opened", &b);
    Opened { r: find(w, &sg, &r.hash(), r, 6_000), seed: thb::reserve_seed(&anchor) }
}

fn order(w: &W, owner: &Keypair, r: Option<&Opened>, way: i64, margin: i64) -> EitherOrder {
    EitherOrder {
        tpl: blake2b(&w.tpl().bytes()),
        owner: xk(owner),
        sid: r.map(|o| o.r.s.sid).unwrap_or(NONE),
        direction: way + TAKES_BEHIND,
        left: 10 * SC,
        price: P10,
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
    let anchor: Anchor = OLive { s: (), value: KAS as u64, id: Some(w.oid), op: op(w.k()), daa: 6_000 };
    let who = w.who_of(&o.owner);
    let f = w.coin(who);
    let b = eb::place_behind(&w.lib, &anchor, &w.script("KpfOrderPlace"), o, &w.tpl().bytes(), w.payer(who, &f)).expect("a placement");
    let sg = w.ok("an order placed", &b);
    find(w, &sg, &o.hash(), *o, 6_000)
}

/// A long 10 at 10 against B: A's margin `am` in the position (or behind `ra`), B behind `rb` (or in the position with
/// `bm`). The position and the reserves after the match.
fn enter(w: &W, am: i64, ra: Option<&Opened>, bm: i64, rb: Option<&Opened>) -> (OLive<Either>, Option<OLive<Reserve>>, Option<OLive<Reserve>>) {
    let long = place(w, &order(w, &w.a, ra, 1, am));
    let short = place(w, &order(w, &w.b, rb, 2, bm));
    let (t1, t2) = w.takes();
    let ba = ra.map(|o| Behind { reserve: &o.r, seed: o.seed, row: 0, take: &t1 });
    let bb = rb.map(|o| Behind { reserve: &o.r, seed: o.seed, row: 0, take: if ra.is_some() { &t2 } else { &t1 } });
    let f = w.coin(&w.f);
    let (b, mb) = eb::match_behind(&w.lib, &w.tpl(), &long, &short, ba.as_ref(), bb.as_ref(), &w.script("KpfOrderMatchBehind"), 10 * SC, P10, w.payer(&w.f, &f)).expect("a match");
    let sg = w.ok("a match", &b);
    let pos = find(w, &sg, &mb.m.position.hash(), mb.m.position.clone(), 6_000);
    let ra = mb.a.map(|r| find(w, &sg, &r.hash(), r, 6_000));
    let rb = mb.b.map(|r| find(w, &sg, &r.hash(), r, 6_000));
    (pos, ra, rb)
}

/// P249: A in the position with its margin `am`, B behind its reserve of `held`.
fn pos249(w: &W, am: i64, held: i64) -> (OLive<Either>, OLive<Reserve>) {
    let ob = open(w, &w.b, held);
    let (pos, _, rb) = enter(w, am, None, 0, Some(&ob));
    (pos, rb.expect("B's reserve"))
}

fn tokens_of(key: [u8; 32], amount: i64) -> OLive<TokenState> {
    OLive { s: TokenState::p2pk(amount, key, ext()), value: KAS as u64, id: Some(Hash::from_bytes(TOKEN_ID)), op: op(50_000 + amount as u32), daa: 6_000 }
}

/// What a deposit wrote, live, and B's reserve.
struct Dep {
    pos: OLive<TokenPosition>,
    vault: OLive<VaultLive>,
    custody: OLive<TokenState>,
    rb: OLive<Reserve>,
    sg: OSigned,
}

/// P249-T: `amount` of A's tokens (A holds 150) enter P249 (A's margin `am`, B's reserve `held`) as A's margin.
fn deposit_at(w: &W, am: i64, held: i64, amount: i64, h: i64) -> Dep {
    let (pos, rb) = pos249(w, am, held);
    let mine = OLive { op: op(w.k() + 60_000), ..tokens_of(xk(&w.a), 150) };
    let fw = w.coin(&w.f);
    let (b, d) = tkb::token_deposit_behind(&w.lib, &pos, &w.script("KpfBiDepositTokenBehind"), &mine, amount, TSC, CAP, h, None, w.payer(&w.f, &fw)).expect("a deposit");
    let sg = w.ok("a deposit of tokens on the 249 form", &b);
    Dep { pos: nth(&sg, 0, d.position, 6_100), vault: nth(&sg, 2, d.vault, 6_100), custody: nth(&sg, 3, d.custody, 6_100), rb, sg }
}

fn deposit(w: &W, am: i64, amount: i64) -> Dep {
    deposit_at(w, am, 500 * KAS, amount, H)
}

/// The end `st` (saying `tk`, its vault note of `u` units) stated by its stater through `KpfBiStateTokenBehind`.
fn state(w: &W, pos: &OLive<TokenPosition>, st: &Statement, tk: &PosWithdraw, u: i64) -> OBuilt {
    let who = w.who_of(&st.stater_key);
    let f = w.coin(who);
    tkb::token_state(&w.lib, pos, &w.script("KpfBiStateTokenBehind"), st, &tk.said(), u, w.payer(who, &f)).expect("built")
}

/// The same, its note's side and ask given (a forgery's).
#[allow(clippy::too_many_arguments)]
fn state_as(w: &W, pos: &OLive<TokenPosition>, st: &Statement, tk: &PosWithdraw, ns: i64, asked: i64, u: i64, shown: Option<&OLive<Reserve>>) -> OBuilt {
    let who = w.who_of(&st.stater_key);
    let f = w.coin(who);
    tkb::token_state_behind(&w.lib, pos, &w.script("KpfBiStateTokenBehind"), st, &tk.said(), ns, asked, u, shown, w.payer(who, &f)).expect("built")
}

/// The point `point` of `st` (landed in `sg`) disputed by C.
fn disputed(w: &W, sg: &OSigned, st: &Statement, point: i64) -> OLive<Pointed> {
    let live = nth(sg, 0, *st, LANDED);
    let fd = w.coin(&w.c);
    let (bp, q) = tb::bilateral_point(&w.lib, &live, &w.script("KpfStmtDisputePoint"), xk(&w.c), point, w.payer(&w.c, &fd)).expect("a dispute");
    nth(&w.ok("a point disputed", &bp), 0, q, LANDED + 10)
}

/// Point 0 of `st` disputed and answered by `KpfBiAnswerCloseTokenBehind`: the verdict; the answer taken, the other
/// refused.
fn end_answered(w: &W, on: &TokenPosition, sg: &OSigned, st: &Statement, tk: &PosWithdraw) -> bool {
    let q = disputed(w, sg, st, 0);
    let answer = |force: Option<bool>| {
        let fc = w.coin(&w.f);
        tkb::token_answer_close(&w.lib, &q, on, tk, &w.script("KpfBiAnswerCloseTokenBehind"), xk(&w.f), w.payer(&w.f, &fc), force).expect("an answer")
    };
    let (ba, right) = answer(None);
    w.ok(if right { "the end answered RIGHT" } else { "the end answered WRONG" }, &ba);
    let (forced, _) = answer(Some(!right));
    assert!(!w.takes_it(&forced), "the other verdict is refused");
    right
}

/// The statement in `sg` applied by anyone, undisputed.
fn applied(w: &W, sg: &OSigned, st: &Statement) -> OSigned {
    let live = nth(sg, 0, *st, LANDED);
    let f = w.coin(&w.f);
    w.ok("applied", &tb::bilateral_apply(&w.lib, &live, &w.script("KpfStmtApply"), w.payer(&w.f, &f)).expect("an apply"))
}

/// The note of B's reserve an apply `sa` wrote, applied by the built payer of the futures legs `on` has.
fn note_paid(w: &W, sa: &OSigned, on: &TokenPosition, e: &TokenEnd, r: &OLive<Reserve>) -> (OSigned, kpf_protocol::either::Applied) {
    let (n, nv) = e.note.expect("an end of the 249 form writes a note");
    let note = find(w, sa, &n.hash(), n, 6_700);
    assert_eq!(note.value as i64, nv, "the note holds what the end says");
    let f = w.coin(&w.f);
    let legs = on.x.legs.clone();
    let (b, a) = eb::apply_behind(&w.lib, r, &note, &legs, &w.script(eb::payer_of(legs.len())), w.payer(&w.f, &f)).expect("a note applied");
    let sg = w.ok("the note applied by the built payer", &b);
    (sg, a)
}

/// The vault note an apply `sa` wrote of `on` paying `u`, paid by C: the tokens' states written.
fn vault_paid(w: &W, d: &Dep, sa: &OSigned, on: &TokenPosition, u: i64) -> (Vec<TokenState>, OSigned) {
    let note = on.vault_note(u);
    let live = find(w, sa, &note.hash(), note, 7_200);
    assert_eq!(live.id, d.pos.id, "the vault note is under the registry's id");
    let f = w.coin(&w.c);
    let (b, states) = tkb::token_pay_vault(&w.lib, &d.vault, &live, &d.custody, &w.script("KpfBiPayVaultNote"), w.payer(&w.c, &f)).expect("a payment");
    let sg = w.ok("the vault note paid", &b);
    (states, sg)
}

// ---------------------------------------------------------------- the tests

/// The deposit (4.1): V born, one output under it, the tokens owned by it, the leg last, the mark, VL, a leg more; no
/// reserve among its inputs. Each refusal of one thing, at the script and in the model.
#[test]
fn the_deposit_on_the_249_form() {
    let w = world();
    let d = deposit(&w, 10 * KAS, 100);
    let vid = d.sg.tx.outputs[2].covenant.expect("the vault is under an id").covenant_id;
    assert_eq!(d.pos.s.tl.vault, vid.as_bytes(), "the leg names the vault born");
    assert_eq!(d.custody.s, TokenState::covid(100, vid, ext()), "the tokens owned by V");
    assert!(d.pos.s.on_249() && d.pos.s.behind(SIDE_B) && !d.pos.s.behind(SIDE_A), "A in the position, B behind");
    assert_eq!(d.pos.value as i64, 10 * KAS + BEHIND_LEAST + VAULT_VALUE, "A's margin, B's least and VL");
    assert_eq!(d.pos.s.pot(), 10 * KAS + BEHIND_LEAST);
    assert_eq!(d.pos.s.moving().len(), 249);
    assert_eq!(d.pos.s.count() % 1000, 2, "a leg more counted");
    assert_eq!(d.pos.s.fixed_hash(), blake2b(&[&[8u8][..], &35i64.to_le_bytes(), &d.pos.s.terms(), &[0x20], &d.pos.s.legs_root()].concat()), "the mark");
    assert!(d.sg.tx.inputs.iter().all(|i| i.previous_outpoint != d.rb.op) && !writes(&w, &d.sg, &d.rb.s.hash()), "no reserve spent or written");
    println!("a deposit on the 249 form: {} bytes, storage mass {}, compute {}", d.sg.mass.size, d.sg.mass.storage, d.sg.mass.compute);
    // The file's bytes read back.
    let o = TokenObj::Position(d.pos.s.clone());
    assert_eq!(TokenObj::decode(&o.encode()).expect("read back"), o, "a token position of 249 bytes in a file");

    // The forgeries, each shown to the script as given: B's tokens (behind) as B's margin; the keys; a reserve beside.
    let (pos, rb) = pos249(&w, 10 * KAS, 500 * KAS);
    let e = &pos.s;
    let fw = w.coin(&w.f);
    let coin = fw[0].outpoint;
    let forge = |side: i64, signers: [[u8; 32]; 2], with_reserve: bool| -> OBuilt {
        let owner = e.x.key_of(side).unwrap();
        let mine = OLive { op: op(w.k() + 60_000), ..tokens_of(owner, 150) };
        let tok = token();
        let vault = VaultLive { rid: w.oid.as_bytes(), token: tok, amount: 100 };
        let born = kaspa_consensus_core::tx::TransactionOutput { value: VAULT_VALUE as u64, script_public_key: hash_spk(&w.lib, &vault.hash()), covenant: None };
        let vid = kaspa_consensus_core::hashing::covenant_id::covenant_id(coin, std::iter::once((2u32, &born)));
        let tl = token_leg(&tok, e.x.legs[0].committee, side, 100, TSC, CAP, H, vid.as_bytes());
        let mut next = e.clone();
        next.x.cooldown = 6_100;
        let next = TokenPosition { x: next.x, tl, sids: [e.sid_a, e.sid_b] };
        let states = vec![TokenState::covid(100, vid, ext()), TokenState::p2pk(50, owner, ext())];
        let b = tkb::token_deposit_behind_as(&w.lib, &pos, e.hash(), (e.x.terms(), e.x.legs_root(), e.moving()), &w.script("KpfBiDepositTokenBehind"), &mine, &tl, &tok, &vault, &states, next.hash(), pos.value + VAULT_VALUE as u64, 3, signers, w.payer(&w.f, &fw)).expect("built");
        if with_reserve {
            push_in(&w, &b, &rb.s.hash(), rb.value, w.k(), 1, 0)
        } else {
            b
        }
    };
    let (ka, kb, kc) = (xk(&w.a), xk(&w.b), xk(&w.c));
    assert!(w.takes_it(&forge(SIDE_A, [ka, kb], false)), "the honest forgery is taken: each refusal below is of one thing");
    assert!(!w.takes_it(&forge(SIDE_B, [ka, kb], false)), "a token leg of the side behind: a reserve holds no token");
    assert!(!w.takes_it(&forge(SIDE_A, [kc, kb], false)), "without A's key");
    assert!(!w.takes_it(&forge(SIDE_A, [ka, kc], false)), "without B's key (its reserve owner's)");
    assert!(fails_at(&w, &forge(SIDE_A, [ka, kb], true), 1), "a reserve spent beside: the deposit refuses a second object of the id");
    // The model refuses the side behind and both behind.
    assert!(TokenPosition::of_behind(e.clone(), TokenLeg { side: SIDE_B, ..d.pos.s.tl }).is_err(), "the model refuses a token leg of the side behind");
    // Both behind (cell c): a position of no side in the position takes none.
    let (oa, ob) = (open(&w, &w.a, 500 * KAS), open(&w, &w.b, 500 * KAS));
    let (both, _, _) = enter(&w, 0, Some(&oa), 0, Some(&ob));
    assert!(TokenPosition::of_behind(both.s.clone(), d.pos.s.tl).is_err(), "the model refuses both behind");
    let mine = OLive { op: op(w.k() + 60_000), ..tokens_of(xk(&w.a), 150) };
    let fw2 = w.coin(&w.f);
    assert!(tkb::token_deposit_behind(&w.lib, &both, &w.script("KpfBiDepositTokenBehind"), &mine, 100, TSC, CAP, H, None, w.payer(&w.f, &fw2)).is_err(), "the tool refuses both behind");
    let tok = token();
    let vault = VaultLive { rid: w.oid.as_bytes(), token: tok, amount: 100 };
    let born = kaspa_consensus_core::tx::TransactionOutput { value: VAULT_VALUE as u64, script_public_key: hash_spk(&w.lib, &vault.hash()), covenant: None };
    let vid = kaspa_consensus_core::hashing::covenant_id::covenant_id(fw2[0].outpoint, std::iter::once((2u32, &born)));
    let tl = token_leg(&tok, both.s.x.legs[0].committee, SIDE_A, 100, TSC, CAP, H, vid.as_bytes());
    let next = TokenPosition { x: Bilateral { cooldown: 6_100, ..both.s.x.clone() }, tl, sids: [both.s.sid_a, both.s.sid_b] };
    let states = vec![TokenState::covid(100, vid, ext()), TokenState::p2pk(50, xk(&w.a), ext())];
    let b = tkb::token_deposit_behind_as(&w.lib, &both, both.s.hash(), (both.s.x.terms(), both.s.x.legs_root(), both.s.moving()), &w.script("KpfBiDepositTokenBehind"), &mine, &tl, &tok, &vault, &states, next.hash(), both.value + VAULT_VALUE as u64, 3, [ka, kb], w.payer(&w.f, &fw2)).expect("built");
    assert!(!w.takes_it(&b), "the script refuses a position of both sides behind");
    // A second token leg: the token position's fixed part opens to no unmarked form.
    let mine = OLive { op: op(w.k() + 60_000), ..tokens_of(xk(&w.a), 150) };
    let fw3 = w.coin(&w.f);
    let t = &d.pos.s;
    let tl2 = TokenLeg { vault: [9; 32], ..t.tl };
    let b = tkb::token_deposit_behind_as(&w.lib, &d.pos, t.hash(), (t.terms(), t.legs_root(), t.moving()), &w.script("KpfBiDepositTokenBehind"), &mine, &tl2, &tok, &vault, &states, t.hash(), d.pos.value + VAULT_VALUE as u64, 3, [ka, kb], w.payer(&w.f, &fw3)).expect("built");
    assert!(!w.takes_it(&b), "a second token leg is refused");
}

/// The built scripts of the 249 form refuse a token position of it (2.5, S8): the statements of one leg and several,
/// whatever form they are shown; the end's answers; the close by both; the hand-over. An addition takes it.
#[test]
fn built_scripts_refuse_a_249_token_position() {
    let w = world();
    let d = deposit(&w, 10 * KAS, 100);
    let pos = &d.pos;
    let x = &pos.s;
    let held = pos.value as i64;
    let (st, tk, e) = x.close(SIDE_A, &[850_000_000], CAP, T0, held).expect("A's close at 8.5");
    let (n, _) = e.note.unwrap();
    let tl = x.tl.bytes();
    let forms: Vec<Vec<u8>> = vec![
        [x.terms(), x.legs_root().to_vec()].concat(),
        x.form(),
        [x.terms(), x.x.legs_root().to_vec()].concat(),
        [vec![8], 35i64.to_le_bytes().to_vec(), x.terms(), x.legs_root().to_vec()].concat(),
        [x.terms(), blake2b(&[&x.x.legs_root()[..], &tl].concat()).to_vec()].concat(),
    ];
    for name in ["KpfBiStateBehind", "KpfBiStateLegsBehind"] {
        for f in &forms {
            let fc = w.coin(&w.a);
            let b = tkb::built_state_behind_on(&w.lib, pos, &w.script(name), name, &st, &tk.said(), f.clone(), n.side, n.asked, w.payer(&w.a, &fc)).expect("built");
            assert!(!w.takes_it(&b), "{name} refuses a token position shown a form of {} bytes", f.len());
        }
    }
    // The end's answers of the 249 form: shown the position as `Either` has it (with or without the token leg as a
    // futures leg), their position hash is not the statement's, either verdict.
    let sg = w.ok("a close stated", &state(&w, pos, &st, &tk, e.u));
    let q0 = disputed(&w, &sg, &st, 0);
    let on = x.bound_by(st.kind, SIDE_A, T0, &st.stater_key);
    let plain = Either { x: Bilateral { count: on.count(), ..on.x.clone() }, sid_a: on.sids[0], sid_b: on.sids[1] };
    for right in [true, false] {
        let fc = w.coin(&w.f);
        if let Ok((b, _)) = eb::answer_close_behind(&w.lib, &q0, &plain, &tk, &w.script("KpfBiAnswerCloseLegsBehind"), xk(&w.f), w.payer(&w.f, &fc), Some(right)) {
            assert!(!w.takes_it(&b), "KpfBiAnswerCloseLegsBehind refuses a token position's end, verdict {right}");
        }
    }
    // The close by both: its form opens no token position (both sign).
    let e2 = x.either();
    let lv = OLive { s: e2.clone(), value: pos.value, id: pos.id, op: pos.op, daa: pos.daa };
    let fb = w.coin(&w.f);
    let nv = BEHIND_LEAST + NOTE_MIN;
    let (b, _) = eb::close_both_behind(&w.lib, &lv, &w.script("KpfBiCloseBothBehind"), SIDE_B, 0, nv, pos.value as i64 - nv, 0, w.payer(&w.f, &fb)).expect("built");
    assert!(fails_at(&w, &set_object(&w, &b, 0, &x.hash()), 1), "KpfBiCloseBothBehind refuses a token position");
    // The hand-over: its form opens no token position.
    let fh = w.coin(&w.f);
    if let Ok((b, _)) = eb::hand_over_behind(&w.lib, &lv, &w.script(lv.s.hand_over_by(SIDE_A)), SIDE_A, xk(&w.c), None, 10 * KAS, 0, P10, w.payer(&w.f, &fh)) {
        assert!(fails_at(&w, &set_object(&w, &b, 0, &x.hash()), 1), "KpfBiHandOverBehind refuses a token position");
    }
    // An addition takes it (KpfBiDepositBehind, its fixed part unopened): coins to A's margin.
    let fa = w.coin(&w.a);
    let (b, next) = tkb::token_add(&w.lib, pos, &w.script("KpfBiDepositBehind"), SIDE_A, 5 * KAS, w.payer(&w.a, &fa)).expect("an addition");
    let sa = w.ok("coins added to a token position of the 249 form", &b);
    assert_eq!((next.x.a_margin, next.tl, next.sids), (15 * KAS, x.tl, x.sids), "the margin raised, the token leg and the reserves kept");
    assert!(writes(&w, &sa, &next.hash()));
    let fb2 = w.coin(&w.b);
    assert!(tkb::token_add(&w.lib, pos, &w.script("KpfBiDepositBehind"), SIDE_B, 5 * KAS, w.payer(&w.b, &fb2)).is_err(), "no margin of the side behind");
}

/// The rows of 4.2 on P249-T: the futures price, the token's, the kind and the side, its stater; then TK, the fee, R,
/// the units to B and back to A, the coins into B's note (its least aside) and A's due, and what the note asks.
#[allow(clippy::type_complexity)]
const ROWS: [(i64, i64, i64, i64, f64, f64, f64, i64, i64, f64, f64, f64); 9] = [
    // A loses: its coins into B's note, the rest in tokens.
    (850_000_000, CAP, KIND_POSITION_CLOSE, SIDE_A, 35.0, 0.0, 5.0, 15, 85, 10.0, 0.0, 0.0),
    (600_000_000, CAP, KIND_POSITION_CLOSE, SIDE_A, 35.0, 0.0, 30.0, 86, 14, 10.0, 0.0, 0.0),
    (570_000_000, CAP, KIND_POSITION_LIQUIDATE, SIDE_A, 35.0, 0.285, 33.285, 96, 4, 10.0, 0.0, 0.0),
    (710_000_000, 30_000_000, KIND_POSITION_LIQUIDATE, SIDE_A, 21.0, 0.355, 19.355, 93, 7, 10.0, 0.0, 0.0),
    (500_000_000, CAP, KIND_POSITION_LIQUIDATE, SIDE_A, 35.0, 0.25, 40.25, 100, 0, 10.0, 0.0, 0.0),
    // B, behind, closes: the same end, no fee.
    (850_000_000, CAP, KIND_POSITION_CLOSE, SIDE_B, 35.0, 0.0, 5.0, 15, 85, 10.0, 0.0, 0.0),
    // A loses less than its margin: its due, no unit.
    (950_000_000, CAP, KIND_POSITION_CLOSE, SIDE_A, 35.0, 0.0, 0.0, 0, 100, 5.0, 5.0, 0.0),
    // A wins: B's reserve asked, A's margin back, no unit.
    (1_100_000_000, CAP, KIND_POSITION_CLOSE, SIDE_A, 35.0, 0.0, 0.0, 0, 100, 0.0, 10.0, 10.0),
    (1_100_000_000, CAP, KIND_POSITION_CLOSE, SIDE_B, 35.0, 0.0, 0.0, 0, 100, 0.0, 10.0, 10.0),
];

/// Each row of 4.2 stated by the tool on P249-T, its point 0 RIGHT (the other verdict refused), applied: B's note at the
/// statement's place holding a least and A's coins, A's due to its key, the vault note; the note applied by the built
/// payer (B's reserve's row empty, A's coins in, A's gain paid to A's key where it won); the vault note paid.
#[test]
fn ends_249() {
    let w = world();
    for (fx, p, kind, side, tk_kas, fee, r, u, back, c, due, asked) in ROWS {
        let d = deposit(&w, 10 * KAS, 100);
        let pos = &d.pos;
        let held = pos.value as i64;
        let (st, tk, e) = if kind == KIND_POSITION_CLOSE { pos.s.close(side, &[fx], p, T0, held) } else { pos.s.liq(side, &[fx], p, T0, held) }.unwrap_or_else(|x| panic!("the row at {fx}: {x}"));
        let (n, nv) = e.note.unwrap();
        assert_eq!((k4(e.tk), k4(e.fee), k4(e.r), e.u, 100 - e.u), (tk_kas, fee, r, u, back), "the paper's row at {fx} by {side}");
        assert_eq!((k4(nv - BEHIND_LEAST), k4(e.pay_a), k4(n.asked), e.pay_b), (c, due, asked, 0), "the coins at {fx} by {side}");
        assert_eq!((n.sid, n.side, n.payee, n.key, n.root), (d.rb.s.sid, SIDE_B, NONE, xk(&w.a), pos.s.x.legs_root()), "B's note, its root the futures leg's");
        let sg = w.ok("an end stated", &state(&w, pos, &st, &tk, e.u));
        let on = pos.s.bound_by(kind, side, T0, &st.stater_key);
        assert!(end_answered(&w, &on, &sg, &st, &tk), "the end at {fx} by {side} is RIGHT");
        let sa = applied(&w, &sg, &st);
        assert_eq!(paid_to(&sa, &xk(&w.a)), e.pay_a + if st.stater_key == xk(&w.a) { st.bond } else { 0 }, "A is paid its due (and its bond where it stated)");
        let (sn, a) = note_paid(&w, &sa, &on, &e, &d.rb);
        assert!(a.reserve.rows.iter().all(|x| x.gross == 0), "B's reserve's row is empty");
        assert_eq!((a.came, a.paid, a.to_key), (nv - NOTE_MIN, n.asked, n.asked), "A's coins in, A's gain out to its key");
        if n.asked > 0 {
            assert_eq!(paid_to(&sn, &xk(&w.a)), n.asked, "A's gain from B's reserve, at A's key");
        }
        let (states, _) = vault_paid(&w, &d, &sa, &on, e.u);
        let to_b: i64 = states.iter().filter(|s| s.owner == xk(&w.b)).map(|s| s.amount).sum();
        let to_a: i64 = states.iter().filter(|s| s.owner == xk(&w.a)).map(|s| s.amount).sum();
        assert_eq!((to_b, to_a), (u, back), "the units to B's key (its reserve's owner) and back to A at {fx}");
        println!("at {fx} by {side}: TK {}, fee {}, R {}, {} units to B's key, {} back; B's note {} (asks {}), A's due {}; the statement {} bytes, the apply {} bytes", e.tk, e.fee, e.r, e.u, 100 - e.u, nv, n.asked, e.pay_a, sg.mass.size, sa.mass.size);
    }
    // The thresholds: A is liquidated below 5.76 with TK 35 (5.7592), below 7.23 at a token price of 0.3 (TK 21); without
    // its token below 9.42.
    let d = deposit(&w, 10 * KAS, 100);
    let held = d.pos.value as i64;
    for (fx, p, liq) in [(576_000_000, CAP, false), (575_000_000, CAP, true), (723_000_000, 30_000_000, false), (722_000_000, 30_000_000, true), (943_000_000, 0, false), (942_000_000, 0, true)] {
        let r = d.pos.s.liq(SIDE_A, &[fx], p, T0, held);
        assert_eq!(r.is_ok(), liq, "a liquidation at {fx}, token {p}: {:?}", r.err());
    }
    // B behind is never liquidated in the position.
    assert!(d.pos.s.liq(SIDE_B, &[1_500_000_000], CAP, T0, held).is_err());
}

/// The end at 6.0 forged: the units one more and one less, the note's coins and A's due a sompi off, the note's ask:
/// each stated, its point 0 WRONG.
#[test]
fn a_sompi_or_a_unit_off_249() {
    let w = world();
    let d = deposit(&w, 10 * KAS, 100);
    let pos = &d.pos;
    let held = pos.value as i64;
    let (st, tk, e) = pos.s.close(SIDE_A, &[950_000_000], CAP, T0, held).unwrap();
    let on = pos.s.bound_by(st.kind, SIDE_A, T0, &st.stater_key);
    let (n, nv) = e.note.unwrap();
    let forged = |u: i64, nv: i64, due: i64, asked: i64| -> (Statement, i64, i64) {
        let n2 = EitherNote { asked, ..n };
        let mut v = vec![(Out { key: false, to: n2.hash(), value: nv }, false)];
        if due > 0 {
            v.push((Out { key: true, to: xk(&w.a), value: due }, false));
        }
        v.push((Out { key: false, to: on.vault_note(u).hash(), value: VAULT_VALUE }, true));
        let outs = Outs::with_notes(&v).unwrap();
        (Statement { outs, bond: pos.s.bond_of_end(st.kind, SIDE_A, SIDE_B, asked, &xk(&w.a), None), ..st }, u, asked)
    };
    assert_eq!((e.u, nv, e.pay_a), (0, BEHIND_LEAST + 5 * KAS, 5 * KAS));
    for (what, (s, u, asked)) in [
        ("a unit to B where none is owed", forged(1, nv, e.pay_a, 0)),
        ("the note's coins a sompi more", forged(0, nv + 1, e.pay_a - 1, 0)),
        ("A's due a sompi more", forged(0, nv - 1, e.pay_a + 1, 0)),
        ("the note asking a sompi of B's reserve", forged(0, nv, e.pay_a, 1)),
    ] {
        let sg = w.ok(what, &state_as(&w, pos, &s, &tk, SIDE_B, asked, u, None));
        assert!(!end_answered(&w, &on, &sg, &s, &tk), "{what}: WRONG");
    }
    // At 6.0, 86 units owed: one more and one less.
    let (st, tk, e) = pos.s.close(SIDE_A, &[600_000_000], CAP, T0, held).unwrap();
    let on = pos.s.bound_by(st.kind, SIDE_A, T0, &st.stater_key);
    let (n, nv) = e.note.unwrap();
    for u in [e.u + 1, e.u - 1] {
        let outs = Outs::with_notes(&[(Out { key: false, to: n.hash(), value: nv }, false), (Out { key: false, to: on.vault_note(u).hash(), value: VAULT_VALUE }, true)]).unwrap();
        let s = Statement { outs, ..st };
        let sg = w.ok("the units off", &state_as(&w, pos, &s, &tk, SIDE_B, 0, u, None));
        assert!(!end_answered(&w, &on, &sg, &s, &tk), "{u} units: WRONG ({} owed)", e.u);
    }
}

/// The price points of A's close at 8.5 (token 0.5): the futures row (point 1) by `KpfStmtAnswerRow`, the futures price
/// (point 2) and the token's (point 4) by a citation, the token row (point 3), each RIGHT through
/// `KpfBiAnswerPriceToken` of a moving part of 249 bytes; a pump clamped to the cap; what a member reads of it.
#[test]
fn price_points_249() {
    use kpf_protocol::post;
    let w = world();
    let d = deposit(&w, 10 * KAS, 100);
    let pos = &d.pos;
    let held = pos.value as i64;
    let tm = token().market();
    for (what, tok_market) in [("at 0.5", CAP), ("a pump to 1.0 clamped", 100_000_000)] {
        let (st, tk, e) = pos.s.close(SIDE_A, &[850_000_000], CAP, T0, held).unwrap();
        let sg = w.ok("a close", &state(&w, pos, &st, &tk, e.u));
        let on = pos.s.bound_by(st.kind, SIDE_A, T0, &st.stater_key);
        for (point, cite) in [(2, Some(w.cited_of(w.market.id(), 850_000_000))), (4, Some(w.cited_of(tm, tok_market))), (3, None)] {
            let q = disputed(&w, &sg, &st, point);
            let fc = w.coin(&w.f);
            let cs = w.script("KpfPriceCite");
            let ans = |force: Option<bool>| tkb::token_answer_point(&w.lib, &q, &on, &tk, &w.script("KpfBiAnswerPriceToken"), cite.as_ref().map(|c| (&cs, c)), xk(&w.f), w.payer(&w.f, &fc), force).expect("an answer");
            let (b, right) = ans(None);
            assert!(right, "{what}: point {point} RIGHT");
            w.ok("a point answered", &b);
            let (b, _) = ans(Some(false));
            assert!(!w.takes_it(&b), "{what}: point {point}: WRONG refused");
        }
        let q1 = disputed(&w, &sg, &st, 1);
        let fc = w.coin(&w.f);
        let (b, right) = tb::bilateral_answer_row(&w.lib, &q1, &tk, 1, &[0; 32], &pos.s.x.legs[0], &w.script("KpfStmtAnswerRow"), xk(&w.f), w.payer(&w.f, &fc), None).expect("an answer");
        assert!(right, "the futures row RIGHT");
        w.ok("the futures row answered by KpfStmtAnswerRow", &b);
        // What a member reads: the statement's own transaction, its legs held, the token row's market the token's.
        let shown = post::states_shown(&sg.tx).pop().expect("the statement's own transaction is read");
        assert_eq!((shown.script, shown.fixed, shown.root), ("KpfBiStateTokenBehind", pos.s.fixed_hash(), pos.s.legs_root()));
        let legs = post::legs_in(&sg.tx.payload).expect("the statement carries the legs");
        assert!(shown.holds(&legs) && legs.market_of(1) == Some((pos.s.tl.committee, tm)), "the token row's market");
    }
}

/// A price of 0 (2.3) on the 249 form: in a close by A's key every unit owed goes to B's key; by B's key none; nothing
/// owed, all back; each right with no citation. In a liquidation judged by the citation: WRONG against one of more.
#[test]
fn a_price_of_zero_249() {
    let w = world();
    let price0 = |side: i64, fx: i64, want_u: i64| {
        let d = deposit(&w, 10 * KAS, 100);
        let pos = &d.pos;
        let held = pos.value as i64;
        let (st, tk, e) = pos.s.close(side, &[fx], 0, T0, held).expect("a close at 0");
        assert_eq!(e.u, want_u, "the units at a price of 0 by {side}");
        let sg = w.ok("a close at 0", &state(&w, pos, &st, &tk, e.u));
        let on = pos.s.bound_by(st.kind, side, T0, &st.stater_key);
        assert!(end_answered(&w, &on, &sg, &st, &tk));
        let q = disputed(&w, &sg, &st, 4);
        let fc = w.coin(&w.f);
        let (b, right) = tkb::token_answer_point(&w.lib, &q, &on, &tk, &w.script("KpfBiAnswerPriceToken"), None, xk(&w.f), w.payer(&w.f, &fc), None).expect("an answer");
        assert!(right, "a price of 0 in a close by a side's key is right with no citation");
        w.ok("price 0 answered RIGHT", &b);
        e
    };
    let e = price0(SIDE_A, 600_000_000, 100);
    assert_eq!(k4(e.r), 30.0, "A, owing 30 KAS beyond its coins, gives every unit");
    let e = price0(SIDE_B, 600_000_000, 0);
    assert_eq!(e.r, 0, "B's close at 0 asks no unit");
    let e = price0(SIDE_A, 1_050_000_000, 0);
    assert_eq!((e.r, e.u), (0, 0), "nothing owed, all back");
    // A liquidation at 0 by B: judged by the citation (0.5): WRONG.
    let d = deposit(&w, 10 * KAS, 100);
    let pos = &d.pos;
    let (st, tk, e) = pos.s.liq(SIDE_A, &[600_000_000], 0, T0, pos.value as i64).expect("the model's liquidation at 0");
    assert_eq!(e.u, 100);
    let sg = w.ok("a liquidation at 0", &state(&w, pos, &st, &tk, e.u));
    let on = pos.s.bound_by(st.kind, SIDE_A, T0, &st.stater_key);
    let q = disputed(&w, &sg, &st, 4);
    let cited = w.cited_of(token().market(), CAP);
    let fc = w.coin(&w.f);
    let (b, right) = tkb::token_answer_point(&w.lib, &q, &on, &tk, &w.script("KpfBiAnswerPriceToken"), Some((&w.script("KpfPriceCite"), &cited)), xk(&w.f), w.payer(&w.f, &fc), None).expect("an answer");
    assert!(!right, "a liquidation's token price of 0 against a citation of 0.5 is WRONG");
    w.ok("price 0 of a liquidation answered WRONG", &b);
}

/// Under a call (4.3): B's reserve called, a stranger (F) closes B's side of the token position, the reserve shown and
/// written again as it was; its end the rule's, its token row at the committee's price. A won: the note asks B's called
/// reserve A's gain, its leg's floor paid at once to A's key and the rest a claim; the claim paid its share by
/// `KpfResCallPayBilateral`, and the call ends. A lost: the note brings A's coins into the reserve, and B's units go to
/// B's key, not into the reserve.
#[test]
fn called_reserve() {
    let w = world();
    for (fx, won) in [(1_100_000_000, true), (850_000_000, false)] {
        let d = deposit(&w, 10 * KAS, 100);
        let pos = &d.pos;
        let held = pos.value as i64;
        let called = OLive { s: Reserve { called: CALLED, ..d.rb.s }, op: op(w.k() + 70_000), ..d.rb.clone() };
        // The stranger's close needs the reserve shown, called.
        assert!(pos.s.closed_by_anyone(&[fx], CAP, T0, held, xk(&w.f), &d.rb.s).is_err(), "an uncalled reserve: no stranger's close");
        let ff = w.coin(&w.f);
        let (b, st, tk, e) = tkb::token_close_by_anyone(&w.lib, pos, &called, &w.script("KpfBiStateTokenBehind"), &[fx], CAP, T0, xk(&w.f), w.payer(&w.f, &ff)).expect("anyone's close");
        let sg = w.ok("anyone's close of the called reserve's side", &b);
        assert!(writes(&w, &sg, &called.s.hash()), "the reserve shown is written again as it was");
        assert_eq!(st.position, pos.s.hash(), "a stranger's close writes no time");
        let on = pos.s.clone();
        // A forgery: the stranger's close shown the reserve uncalled: refused.
        let fz = w.coin(&w.f);
        let forged = tkb::token_state_behind(&w.lib, pos, &w.script("KpfBiStateTokenBehind"), &st, &tk.said(), SIDE_B, e.note.unwrap().0.asked, e.u, Some(&d.rb), w.payer(&w.f, &fz)).unwrap();
        assert!(!w.takes_it(&forged), "a stranger's close shown an uncalled reserve is refused");
        assert!(end_answered(&w, &on, &sg, &st, &tk), "its end RIGHT");
        let sa = applied(&w, &sg, &st);
        let (n, _) = e.note.unwrap();
        let (sn, a) = note_paid(&w, &sa, &on, &e, &called);
        let (states, _) = vault_paid(&w, &d, &sa, &on, e.u);
        if won {
            assert_eq!(n.asked, 10 * KAS);
            assert_eq!((a.paid, a.to_key), (5 * KAS, 5 * KAS), "the leg's floor paid at once to A's key");
            let (claim, cv) = a.claim.expect("the rest a claim");
            assert_eq!((claim.key, claim.asked), (xk(&w.a), 5 * KAS));
            let rl = find(&w, &sn, &a.reserve.hash(), a.reserve, 6_800);
            let cl = find(&w, &sn, &claim.hash(), claim, 6_800);
            assert_eq!(cl.value as i64, cv);
            let fp = w.coin(&w.f);
            let (bp, sp) = eb::call_pay_behind(&w.lib, &rl, &cl, &w.script("KpfResCallPayBilateral"), w.payer(&w.f, &fp)).expect("the claim's share");
            let spg = w.ok("the claim paid its share", &bp);
            assert_eq!((sp.paid, sp.again.is_none(), sp.reserve.called), (5 * KAS, true, 0), "the claim paid whole, the last: the call ends");
            assert_eq!((paid_to(&spg, &xk(&w.a)), sp.to_key), (5 * KAS + NOTE_MIN, 5 * KAS + NOTE_MIN), "A is paid its claim whole, and the least the claim held");
            assert_eq!(states, vec![TokenState::p2pk(100, xk(&w.a), ext())], "no unit owed");
        } else {
            assert_eq!((n.asked, a.paid, a.came), (0, 0, 10 * KAS + BEHIND_LEAST - NOTE_MIN), "A's coins into the called reserve");
            assert!(a.claim.is_none());
            assert_eq!(states, vec![TokenState::p2pk(15, xk(&w.b), ext()), TokenState::p2pk(85, xk(&w.a), ext())], "B's 15 units to its key, not into its reserve (the payee rule's departure, 4.3)");
        }
    }
}

/// IR5-3 on the 249 form: A's own close at 14 (A's margin 5 KAS, its gain 40 KAS, more than the position holds) asks B's
/// reserve beyond what the position holds: refused unless the reserve is shown, its bond then counting no more than the
/// reserve holds; shown, taken and RIGHT.
#[test]
fn the_reserve_shown() {
    let w = world();
    let d = deposit_at(&w, 5 * KAS, 30 * KAS, 100, H);
    let pos = &d.pos;
    let held = pos.value as i64;
    assert!(pos.s.end_shows(KIND_POSITION_CLOSE, SIDE_A, &[1_400_000_000], CAP, T0, held), "the reserve is shown");
    assert!(pos.s.close(SIDE_A, &[1_400_000_000], CAP, T0, held).is_err(), "refused without it");
    let fa = w.coin(&w.a);
    let (b, st, tk, e) = tkb::token_end_shown(&w.lib, pos, &d.rb, &w.script("KpfBiStateTokenBehind"), KIND_POSITION_CLOSE, SIDE_A, &[1_400_000_000], CAP, T0, w.payer(&w.a, &fa)).expect("shown");
    let (n, _) = e.note.unwrap();
    assert_eq!(n.asked, 40 * KAS);
    assert_eq!(st.bond, pos.s.bond_of_end(KIND_POSITION_CLOSE, SIDE_A, SIDE_B, n.asked, &xk(&w.a), Some(d.rb.s.held)), "the ask counted no further than the reserve holds");
    assert!(st.bond < pos.s.bond_of_end(KIND_POSITION_CLOSE, SIDE_A, SIDE_B, n.asked, &xk(&w.a), None));
    let sg = w.ok("A's close showing B's reserve", &b);
    let on = pos.s.bound_by(st.kind, SIDE_A, T0, &st.stater_key);
    assert!(end_answered(&w, &on, &sg, &st, &tk));
    // The same statement showing no reserve: refused by the script.
    let st0 = Statement { bond: pos.s.bond_of_end(KIND_POSITION_CLOSE, SIDE_A, SIDE_B, n.asked, &xk(&w.a), Some(d.rb.s.held)), ..st };
    assert!(!w.takes_it(&state_as(&w, pos, &st0, &tk, SIDE_B, n.asked, e.u, None)), "showing no reserve where its note asks it more than the position holds: refused");
}

/// Nothing else of a token position on the 249 form: `KpfBiStateTokenBehind` takes no mark (kind 2), no end that cuts
/// (a step), no liquidation of the side behind, no stranger's close of the side in the position; the model no exit. A
/// statement that landed late is voided by `KpfStmtVoid` shown its 282 bytes: B's late close of A's side writes the
/// position again with a quarter of the rest of B's stake in A's margin, the token leg kept.
#[test]
fn nothing_else_249() {
    let w = world();
    let d = deposit(&w, 10 * KAS, 100);
    let pos = &d.pos;
    let held = pos.value as i64;
    let (st, tk, e) = pos.s.close(SIDE_A, &[1_050_000_000], CAP, T0, held).unwrap();
    assert!(w.takes_it(&state(&w, pos, &st, &tk, e.u)), "the close is taken");
    let (n, _) = e.note.unwrap();
    let st2 = Statement { kind: KIND_POSITION_WITHDRAW, ..st };
    assert!(!w.takes_it(&state_as(&w, pos, &st2, &tk, SIDE_B, n.asked, e.u, None)), "a mark (kind 2) is refused: no coin leaves against the token");
    let tk3 = PosWithdraw::of_cut(SIDE_A, 0, tk.rows.clone(), 1, SC, SC);
    let st3 = Statement { kind: KIND_POSITION_LIQUIDATE, arg: tk3.arg(), stater_key: xk(&w.b), ..st };
    assert!(!w.takes_it(&state_as(&w, pos, &st3, &tk3, SIDE_B, n.asked, e.u, None)), "a step (an end that cuts) is refused");
    let tk4 = PosWithdraw { side: SIDE_B, ..tk.clone() };
    let st4 = Statement { kind: KIND_POSITION_LIQUIDATE, arg: tk4.arg(), stater_key: xk(&w.a), ..st };
    assert!(!w.takes_it(&state_as(&w, pos, &st4, &tk4, SIDE_B, n.asked, e.u, None)), "a liquidation of the side behind is refused");
    let st5 = Statement { stater_key: xk(&w.c), ..st };
    let called = OLive { s: Reserve { called: CALLED, ..d.rb.s }, op: op(w.k() + 70_000), ..d.rb.clone() };
    assert!(!w.takes_it(&state_as(&w, pos, &st5, &tk, SIDE_B, n.asked, e.u, Some(&called))), "a stranger's close of the side in the position is refused");
    assert!(pos.s.end_by(KIND_POSITION_CLOSE, SIDE_A, &[1_050_000_000], CAP, T0, held, xk(&w.c), Some(20_000_000)).is_err(), "no exit");
    // A late statement voided: B's close at 8.5, landed 150 DAA after its time.
    let (st, tk, e) = pos.s.close(SIDE_B, &[850_000_000], CAP, T0, held).unwrap();
    let sg = w.ok("B's close", &state(&w, pos, &st, &tk, e.u));
    let on = pos.s.bound_by(st.kind, SIDE_B, T0, &st.stater_key);
    let late = nth(&sg, 0, st, (T0 + 150) as u64);
    let fv = w.coin(&w.f);
    let (b, after) = tkb::token_void(&w.lib, &late, &on, &w.script("KpfStmtVoid"), xk(&w.f), w.payer(&w.f, &fv)).expect("a void");
    w.ok("the late statement voided", &b);
    assert!(after.x.a_margin > on.x.a_margin && after.tl == on.tl && after.sids == on.sids, "A's margin raised by B's stake's quarter, the token leg kept");
    assert_eq!(TokenObj::decode(&TokenObj::Statement { on: on.clone(), st, said: tk.said(), u: e.u }.encode()).unwrap(), TokenObj::Statement { on, st, said: tk.said(), u: e.u }, "a token statement of the 249 form in a file");
}

/// Random token positions of the 249 form (the model): every coin and unit accounted. B's note holds a least and A's
/// coins paid; A's due and those coins are A's margin; the units pay R where they count it, all where they do not; no
/// coin to A beyond its margin, its gain asked of B's reserve and paid by it. (The engine runs the rows of `ends_249`.)
#[test]
fn random_books_249() {
    let w = world();
    let base = deposit(&w, 10 * KAS, 100);
    let mut s: u64 = 0x5eed_7c02;
    let mut rnd = |n: u64| {
        s ^= s << 13;
        s ^= s >> 7;
        s ^= s << 17;
        s % n
    };
    let (mut tried, mut ended, mut beyond) = (0, 0, 0);
    for _ in 0..4_000 {
        let am = (1 + rnd(40) as i64) * KAS / 2;
        let amount = 1 + rnd(400) as i64;
        let cap = 1_000_000 + rnd(200_000_000) as i64;
        let h = 150 + rnd(9_000) as i64;
        let tl = TokenLeg { amount, cap, h, ..base.pos.s.tl };
        let pos = TokenPosition { x: Bilateral { a_margin: am, ..base.pos.s.x.clone() }, tl, sids: base.pos.s.sids };
        let held = pos.pot() + VAULT_VALUE;
        let fx = 400_000_000 + rnd(1_200_000_000) as i64;
        let p = rnd(2 * cap as u64) as i64;
        for (kind, side) in [(KIND_POSITION_CLOSE, SIDE_A), (KIND_POSITION_CLOSE, SIDE_B), (KIND_POSITION_LIQUIDATE, SIDE_A)] {
            tried += 1;
            let Ok((st, tk, e)) = pos.end_by(kind, side, &[fx], p, T0, held, pos.x.key_of(stater_of(kind, side)).unwrap(), None) else { continue };
            ended += 1;
            let (n, nv) = e.note.unwrap();
            let c = nv - BEHIND_LEAST;
            assert_eq!(c + e.pay_a, am, "A's margin is its coins into the note and its due");
            assert!(e.pay_a == 0 || e.pay_a >= 10_000_000);
            let g = tk.rows.last().unwrap().gain;
            assert_eq!(n.asked, g.max(0), "the note asks A's gain");
            let pr = tl.p_star(p);
            if e.u < amount {
                assert!(tl.counts(e.u, pr) >= e.r && (e.u == 0 || tl.counts(e.u - 1, pr) < e.r), "the least units");
            } else if tl.counts(amount, pr) < e.r {
                beyond += 1;
            }
            assert_eq!(st.outs.total(), nv + e.pay_a + VAULT_VALUE, "the entries");
            assert!(st.outs.total() <= held);
        }
    }
    println!("{tried} ends tried, {ended} taken, {beyond} beyond all the units (B's reserve's gap)");
    assert!(ended > 2_000 && beyond > 0);
}

/// The three scripts' bytes, the deepest stack each asked over a full cycle, and the masses.
#[test]
fn sizes_and_masses_249() {
    let w = world();
    let sizes = [("KpfBiDepositTokenBehind", 1_237), ("KpfBiStateTokenBehind", 1_656), ("KpfBiAnswerCloseTokenBehind", 2_212)];
    assert_eq!(sizes.len(), kpf_protocol::token_artifacts::TOKEN_BEHIND.len());
    let total: usize = sizes.iter().map(|(n, len)| {
        assert_eq!(kpf_protocol::split::most_len(n), *len, "{n}'s size as pinned");
        *len
    }).sum();
    println!("the three: {total} bytes (the paper: 8,190 by its reading, 12,930 at four times)");
    let d = deposit(&w, 10 * KAS, 100);
    let held = d.pos.value as i64;
    let (st, tk, e) = d.pos.s.liq(SIDE_A, &[570_000_000], CAP, T0, held).unwrap();
    let sg = w.ok("a liquidation", &state(&w, &d.pos, &st, &tk, e.u));
    let on = d.pos.s.bound_by(st.kind, SIDE_A, T0, &st.stater_key);
    assert!(end_answered(&w, &on, &sg, &st, &tk));
    let sa = applied(&w, &sg, &st);
    let (sn, _) = note_paid(&w, &sa, &on, &e, &d.rb);
    let (_, sp) = vault_paid(&w, &d, &sa, &on, e.u);
    for (what, s) in [("the deposit", &d.sg), ("the statement", &sg), ("the apply", &sa), ("the note applied", &sn), ("the payment", &sp)] {
        println!("{what}: {} bytes, compute {}, storage {}, transient {}", s.mass.size, s.mass.compute, s.mass.storage, s.mass.transient);
        assert!(s.mass.storage < 500_000 && s.mass.compute < 500_000, "{what} fits a block");
    }
    let most = w.most.borrow();
    for n in kpf_protocol::token_artifacts::TOKEN_BEHIND {
        println!("{n}: the deepest stack {:?} of 244", most.get(n));
        assert!(most.get(n).is_some_and(|d| *d <= BUDGET), "{n} measured within the budget");
    }
}

/// Step T3.3: A's side of P249-T handed to C (`KpfBiHandOver`, A's key and C's signing), the side going with
/// its tokens: C's own close at 8.5 pays B's key 15 units and C the 85 left. The forgeries refused, each of one thing.
#[test]
fn a_hand_over_on_the_249_form() {
    let w = world();
    let d = deposit(&w, 10 * KAS, 100);
    let pos = &d.pos;
    let script = w.script("KpfBiHandOver");
    let fc = w.coin(&w.c);
    let (b, next) = tkb::token_hand_over(&w.lib, pos, &script, SIDE_A, xk(&w.c), 2 * KAS, w.payer(&w.c, &fc)).expect("A's side to C");
    let sg = w.ok("A's side handed to C", &b);
    assert_eq!((next.x.a_key, next.x.b_key, next.tl, next.sids, next.x.a_margin), (xk(&w.c), xk(&w.b), pos.s.tl, pos.s.sids, pos.s.x.a_margin), "C at A's place, the token leg, the reserves and the margin kept");
    assert_eq!(sg.tx.outputs[0].script_public_key, hash_spk(&w.lib, &next.hash()));
    assert_eq!(paid_to(&sg, &xk(&w.a)), 2 * KAS, "C pays A in the same transaction");
    println!("a hand-over of the 249 form: {} bytes, storage {}", sg.mass.size, sg.mass.storage);
    // C's own close at 8.5: 5 KAS owed beyond its coins, 15 units to B's key, the 85 left to C.
    let after = nth(&sg, 0, next.clone(), 6_300);
    let (st, tk, e) = after.s.close(SIDE_A, &[850_000_000], CAP, T0, after.value as i64).expect("C's close");
    assert_eq!((e.u, st.stater_key), (15, xk(&w.c)));
    let sc = w.ok("C's close", &state(&w, &after, &st, &tk, e.u));
    let on = after.s.bound_by(st.kind, SIDE_A, T0, &st.stater_key);
    assert_eq!((on.vault_note(e.u).owner, on.vault_note(e.u).to), (xk(&w.c), xk(&w.b)), "the vault note pays the rest to the key at A's place, C's");
    let _ = sc;
    // The forgeries: B's side (behind), B as the newcomer, C's signature missing, another time written.
    let x = &pos.s;
    let forge = |side: i64, to: [u8; 32], h: [u8; 32], signers: [[u8; 32]; 2]| -> bool {
        let f = w.coin(&w.c);
        w.takes_it(&tkb::token_hand_over_as(&w.lib, pos, &script, side, to, h, signers, w.payer(&w.c, &f)).expect("built"))
    };
    assert!(forge(SIDE_A, xk(&w.c), next.hash(), [xk(&w.a), xk(&w.c)]), "the forger's honest hand-over is taken");
    let b_to_c = TokenPosition { x: Bilateral { b_key: xk(&w.c), ..x.x.clone() }, ..x.clone() };
    assert!(!forge(SIDE_B, xk(&w.c), b_to_c.hash(), [xk(&w.b), xk(&w.c)]), "the side behind is not handed over");
    let a_to_b = TokenPosition { x: Bilateral { a_key: xk(&w.b), ..next.x.clone() }, ..next.clone() };
    assert!(!forge(SIDE_A, xk(&w.b), a_to_b.hash(), [xk(&w.a), xk(&w.b)]), "a newcomer that is B refused");
    assert!(!forge(SIDE_A, xk(&w.c), next.hash(), [xk(&w.a), xk(&w.a)]), "without C's signature refused");
    let other_time = TokenPosition { x: Bilateral { a_cooldown: next.x.a_cooldown + 2, ..next.x.clone() }, ..next.clone() };
    assert!(!forge(SIDE_A, xk(&w.c), other_time.hash(), [xk(&w.a), xk(&w.c)]), "another time written refused");
    assert!(x.handed(SIDE_B, xk(&w.c), 6_100, 6_100, pos.value as i64).is_err(), "the model refuses B's side");
}


/// H3 (docs/DESIGN-H3-H4.md, 2.2 and 2.3): the token's side of a position of the 249 form offered and taken by C alone, its
/// tokens with it; the side behind not; and a close by both of it refused whatever is shown for its fixed part.
#[test]
fn h3_a_tokens_side_offered_facing_a_reserve() {
    use kpf_protocol::side;
    let w = world();
    let d = deposit(&w, 10 * KAS, 100);
    let pos = &d.pos;
    let o = side::offered(&pos.s, SIDE_A, 4 * KAS, 0, [0; 32], 90_000).expect("offered");
    assert!(side::offered(&pos.s, SIDE_B, 4 * KAS, 0, [0; 32], 90_000).is_err(), "the side behind is not offered");
    let note = OLive { s: o, value: KAS as u64, id: pos.id, op: op(w.k()), daa: 6_150 };
    let f = w.coin(&w.c);
    let script = w.script("KpfOfferTakeBilateral");
    let (b, next) = side::offer_take(&w.lib, pos, &note, &script, xk(&w.c), KAS, w.payer(&w.c, &f)).expect("a taking");
    let sg = w.ok("a token's side taken facing a reserve", &b);
    assert_eq!((next.x.a_key, next.tl, next.sids, next.x.a_margin), (xk(&w.c), pos.s.tl, pos.s.sids, pos.s.x.a_margin + KAS));
    assert_eq!(paid_to(&sg, &xk(&w.a)), 5 * KAS);
    for (what, x) in [("fewer tokens", TokenPosition { tl: kpf_protocol::token::TokenLeg { amount: 99, ..next.tl }, ..next.clone() }), ("another reserve", TokenPosition { sids: [next.sids[0], [7; 32]], ..next.clone() })] {
        let b = side::offer_take_as(&w.lib, pos, &note, &script, xk(&w.c), KAS, &x, pos.value + KAS as u64, 5 * KAS, 3, w.payer(&w.c, &f)).expect("built");
        assert!(!w.takes_it(&b), "{what}: refused");
    }
    let after = nth(&sg, 0, next, 6_300);
    let (st, tk, e) = after.s.close(SIDE_A, &[850_000_000], CAP, T0, after.value as i64).expect("C's close");
    assert_eq!((e.u, st.stater_key), (12, xk(&w.c)), "C added 1 KAS, so 4 are owed in tokens");
    w.ok("C's close", &state(&w, &after, &st, &tk, e.u));
    // The close by both, both signing: its fixed part's own preimage, the futures one, and each cut to another length.
    let e2 = pos.s.either();
    let lv = OLive { s: e2, value: pos.value, id: pos.id, op: pos.op, daa: pos.daa };
    let fb = w.coin(&w.f);
    let nv = BEHIND_LEAST + NOTE_MIN;
    let (b, _) = eb::close_both_behind(&w.lib, &lv, &w.script("KpfBiCloseBothBehind"), SIDE_B, 0, nv, pos.value as i64 - nv, 0, w.payer(&w.f, &fb)).expect("built");
    let pre = [vec![8], kpf_protocol::state::sm8(35).to_vec(), pos.s.terms(), vec![0x20], pos.s.legs_root().to_vec()].concat();
    assert_eq!(kpf_protocol::committee::blake2b(&pre), pos.s.fixed_hash());
    for shown in [pre.clone(), pre[9..].to_vec(), [&pre[..], &[0u8; 9]].concat()] {
        let mut c = set_object(&w, &b, 0, &pos.s.hash());
        if let kpf_protocol::oracle_build::OPlan::Contract { args, .. } = &mut c.plans[1] {
            args[3] = kpf_protocol::tx::Arg::V(silverscript_abi::ArtifactValue::Bytes(shown));
            args[4] = kpf_protocol::tx::Arg::V(silverscript_abi::ArtifactValue::Bytes(pos.s.moving()));
        }
        assert!(fails_at(&w, &c, 1), "a token position is closed by both by nobody");
    }
}

/// Review IR26-2, joined to T2 when the review line met main: an end of a token position of the 249 form is counted as
/// `KpfBiAnswerCloseTokenBehind` counts it, by the engine's arithmetic (`TokenPosition::core_behind`): every value at the
/// edges of 64 bits at every field of the token row a stater writes (its gain, notionals, extras and price, the futures
/// row's price, the amount), A's close, B's liquidation of A and B's close, judged without a panic, the verdict the model
/// gives taken at the engine and the other refused, neither where it has none. And, as review IR25-1 had the five ends
/// read it, the script reads no number of a last row whose chain is not the root: such an end is WRONG at point 0.
#[test]
fn ir26_2_joined_the_sweep_of_token_ends_249() {
    const EDGES: [i64; 8] = [0, 1, -1, 1_000_000_000, i64::MAX / 2, i64::MAX, -i64::MAX, i64::MAX / 10_000 + 1];
    let calm = |what: &str, f: &mut dyn FnMut() -> Option<bool>| std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)).unwrap_or_else(|_| panic!("{what}: the model panicked"));
    let w = world();
    let d = deposit(&w, 10 * KAS, 100);
    let pos = &d.pos;
    let held = pos.value as i64;
    let (mut n, mut dead, mut right) = (0, 0, 0);
    for (kind, side, fx) in [(KIND_POSITION_CLOSE, SIDE_A, 900_000_000), (KIND_POSITION_LIQUIDATE, SIDE_A, 500_000_000), (KIND_POSITION_CLOSE, SIDE_B, 1_100_000_000)] {
        let (st, tk, _) = if kind == KIND_POSITION_CLOSE { pos.s.close(side, &[fx], CAP, T0, held) } else { pos.s.liq(side, &[fx], CAP, T0, held) }.unwrap_or_else(|x| panic!("the end at {fx}: {x}"));
        let on = pos.s.bound_by(kind, side, T0, &st.stater_key);
        for v in EDGES {
            for place in 0..9 {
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
                    7 => t.amount = v,
                    _ => (t.rows[last].g, t.rows[last].gain) = ([0x6d; 32], v),
                }
                let what = format!("kind {kind}, side {side}: {v} at {place}");
                let s2 = Statement { arg: t.arg(), ..st };
                let verdict = calm(&what, &mut || on.end_judged(s2.kind, &t, &s2.stater_key, &s2.outs, held));
                if place == 8 {
                    assert_eq!(verdict, Some(false), "{what}: a last row not the root's is WRONG");
                }
                let live = OLive { s: s2, value: (held + s2.bond) as u64, id: pos.id, op: op(w.k() + 70_000), daa: LANDED };
                let fd = w.coin(&w.c);
                let (bp, q) = tb::bilateral_point(&w.lib, &live, &w.script("KpfStmtDisputePoint"), xk(&w.c), 0, w.payer(&w.c, &fd)).expect("a dispute");
                let q = nth(&w.ok("a point disputed", &bp), 0, q, LANDED + 10);
                let taken = |v: bool| {
                    let fc = w.coin(&w.f);
                    let (b, _) = tkb::token_answer_close(&w.lib, &q, &on, &t, &w.script("KpfBiAnswerCloseTokenBehind"), xk(&w.f), w.payer(&w.f, &fc), Some(v)).expect("an answer");
                    w.takes_it(&b)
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
    println!("{n} token ends of the 249 form judged and held to the engine: {right} RIGHT, {dead} answered by neither verdict, the rest WRONG");
}

/// Review IR26-5, joined to T2: `KpfBiStateTokenBehind` holds `said` to six rows (`SAID_MAX`, 788 bytes): the model
/// refuses an end's `said` padded to seven rows (900 bytes), and takes the tool's.
#[test]
fn ir26_5_joined_a_249_token_end_said_capped() {
    let w = world();
    let d = deposit(&w, 10 * KAS, 100);
    let held = d.pos.value as i64;
    let (st, tk, e) = d.pos.s.close(SIDE_A, &[900_000_000], CAP, T0, held).expect("A's close at 9");
    let (n, _) = e.note.expect("a note");
    let refusal = |said: &[u8]| d.pos.s.state_refusal_behind(st.kind, T0, said, &st.outs, n.side, n.asked, &st.stater_key, held, e.u, None);
    assert_eq!(refusal(&tk.said()), None, "the tool's end is taken");
    let mut rows = tk.rows.clone();
    while rows.len() < 7 {
        rows.insert(0, rows[0]);
    }
    let padded = PosWithdraw { rows, ..tk.clone() }.said();
    assert_eq!(padded.len(), 900);
    let why = refusal(&padded).expect("refused");
    assert!(why.contains("six at the most"), "{why}");
}
