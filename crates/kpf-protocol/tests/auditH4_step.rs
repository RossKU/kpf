//! A step of a token position of both margins, its part note and the vault that goes on (docs/DESIGN-H3-H4.md, 3), at the
//! engine. Every transaction is the tool's builders', or the model's arithmetic where a test forges what no builder writes.
//!
//! P183-S, the paper's example: A long 10 at 10 against B, margins of 10 KAS, and 100 of A's tokens (100,000 units) at a cap
//! of 0.5 KAS a token with a haircut of 30 %. (The rates here are 5 %, 0.5 % and 0.5 %.)
//!
//! - `h4_a_step_in_coins`, `h4_a_step_in_tokens`, `h4_a_step_of_the_other_side`: stated, each point answered RIGHT (the other
//!   verdict refused; a DAA before its age refused), applied, the part note paid, the vault and its tokens going on.
//! - `h4_a_step_lies`: the cut, the units, the fee, the stater, a side on its line, a leg named, the token row cut, all the units,
//!   a unit too large: refused where stated, else WRONG at a point.
//! - `h4_ends_do_not_cross`: neither end's script answers the other's statement; a kind 3 with a cut and a leg named and a close
//!   with a cut have one end that calls them WRONG.
//! - `h4_no_gap`: the reviewer's adversarial draw at the engine: the model's verdict of the whole, of each leg's least step and of
//!   the cuts and units beside it taken, the other refused; a side below its line has a right whole or a right step; a
//!   refused whole always a step the statement takes; no second step at one price.
//! - `h4_the_vault_pays_parts`: the notes of three steps in their order; out of it, twice, by the end's script, beside another input,
//!   the rest to a key, the vault ended: refused.
//! - `h4_after_steps`: a close, a withdrawal, the token leg leaving, a hand-over and a fallback close, after a step whose note is
//!   paid and one whose is not; the end's note waits for the part's.
//! - `h4_the_edges`: every value at the edges of 64 bits at each field a stater writes.
//! - `h4_sizes_and_masses`.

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

use kpf_protocol::thin::{Pointed, PosWithdraw, Statement, KIND_POSITION_CLOSE, KIND_POSITION_LIQUIDATE};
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
/// The token: a thousand units are one token; its cap 0.5 KAS a token; a haircut of 30 %.
const TSC: i64 = 1_000;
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
    // (A drawn position's bond may be of 100,000 KAS.)
    let f = vec![KeyUtxo { amount: 10_000_000 * KAS as u64, ..w.coin(who)[0].clone() }];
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

const KEEP: i64 = 100_000;

/// `amount` units of `side`'s tokens entered in P183 (margins `am`, `bm`) as its margin.
fn deposit_of(w: &W, side: i64, am: i64, bm: i64, amount: i64) -> Dep {
    let pos = pos183(w, am, bm);
    let mine = tokens_of(xk(side_key(w, side)), amount + 50, w.k());
    let fw = w.coin(&w.f);
    let (b, d) = tkb::token_deposit(&w.lib, &pos, &w.script("KpfBiDepositToken"), &mine, side, amount, TSC, CAP, H, None, w.payer(&w.f, &fw)).expect("a deposit");
    let sg = w.ok("a deposit of tokens", &b);
    Dep { pos: nth(&sg, 0, d.position, 6_100), vault: nth(&sg, 2, d.vault, 6_100), custody: nth(&sg, 3, d.custody, 6_100), sg }
}

fn side_key(w: &W, side: i64) -> &Keypair {
    if side == SIDE_A {
        &w.a
    } else {
        &w.b
    }
}

/// The point `point` of `st` on the position `pos` of the world, disputed, as an object nobody wrote on chain.
fn held_point(w: &W, id: Option<Hash>, st: &Statement, point: i64) -> OLive<Pointed> {
    OLive { s: Pointed { st: *st, disputer: xk(&w.c), point }, value: (st.held + 2 * st.bond) as u64, id, op: op(w.k()), daa: LANDED + 10 }
}

/// Whether point 0 of `st` is taken as (WRONG, RIGHT) by the answer of a withdrawal and a step.
fn cut_end(w: &W, id: Option<Hash>, on: &TokenPosition, st: &Statement, tk: &PosWithdraw) -> [bool; 2] {
    [false, true].map(|v| {
        let f = w.coin(&w.f);
        w.takes(&tkb::token_answer_take(&w.lib, &held_point(w, id, st, 0), on, tk, &w.script("KpfBiAnswerWithdrawToken"), xk(&w.f), w.payer(&w.f, &f), Some(v)).expect("built").0)
    })
}

/// The same by the answer of a close and a whole liquidation.
fn whole_end(w: &W, id: Option<Hash>, on: &TokenPosition, st: &Statement, tk: &PosWithdraw) -> [bool; 2] {
    [false, true].map(|v| {
        let f = w.coin(&w.f);
        w.takes(&tkb::token_answer_close(&w.lib, &held_point(w, id, st, 0), on, tk, &w.script("KpfBiAnswerCloseToken"), xk(&w.f), w.payer(&w.f, &f), Some(v)).expect("built").0)
    })
}

/// The futures row's point 1 and the token row's point 3 of `st`, each as (WRONG, RIGHT).
fn rows_end(w: &W, id: Option<Hash>, on: &TokenPosition, st: &Statement, tk: &PosWithdraw) -> [[bool; 2]; 2] {
    let row = [false, true].map(|v| {
        let f = w.coin(&w.f);
        w.takes(&tb::bilateral_answer_row(&w.lib, &held_point(w, id, st, 1), tk, 1, &[0; 32], &on.x.legs[0], &w.script("KpfStmtAnswerRow"), xk(&w.f), w.payer(&w.f, &f), Some(v)).expect("built").0)
    });
    let token = [false, true].map(|v| {
        let f = w.coin(&w.f);
        w.takes(&tkb::token_answer_point(&w.lib, &held_point(w, id, st, 3), on, tk, &w.script("KpfBiAnswerPriceToken"), None, xk(&w.f), w.payer(&w.f, &f), Some(v)).expect("built").0)
    });
    [row, token]
}

/// `b`, an answer RIGHT, told and spent a DAA below its age (decision 352 of docs/DESIGN-STAKE-CAP.md).
fn younger(b: &OBuilt) -> OBuilt {
    let mut c = b.clone();
    c.tx.inputs[0].sequence -= 1;
    if let kpf_protocol::oracle_build::OPlan::Contract { args, .. } = &mut c.plans[1] {
        args[1] = kpf_protocol::tx::Arg::V(silverscript_abi::ArtifactValue::Bytes(kpf_protocol::state::sm8(c.tx.inputs[0].sequence as i64).to_vec()));
    }
    c
}

/// Every point of the step `st` stated in `sg` answered RIGHT: the end, the futures row and its price, the token row and
/// its price; the other verdict refused at each, and the right one a DAA early.
fn all_right(w: &W, pos: &OLive<TokenPosition>, sg: &OSigned, st: &Statement, tk: &PosWithdraw) {
    let on = pos.s.bound_by(st.kind, tk.side, st.t0, &st.stater_key);
    for point in 0..=4 {
        let q = disputed(w, sg, st, point);
        let cite = match point {
            2 => Some(w.cited_of(on.x.legs[0].market, tk.rows[0].a)),
            4 => Some(w.cited_of(on.tl.market, tk.rows[1].a)),
            _ => None,
        };
        let copy = w.script("KpfPriceCite");
        let answer = |force: Option<bool>| -> OBuilt {
            let f = w.coin(&w.f);
            let p = w.payer(&w.f, &f);
            match point {
                0 => tkb::token_answer_take(&w.lib, &q, &on, tk, &w.script("KpfBiAnswerWithdrawToken"), xk(&w.f), p, force).expect("the end").0,
                1 => tb::bilateral_answer_row(&w.lib, &q, tk, 1, &[0; 32], &on.x.legs[0], &w.script("KpfStmtAnswerRow"), xk(&w.f), p, force).expect("the row").0,
                _ => tkb::token_answer_point(&w.lib, &q, &on, tk, &w.script("KpfBiAnswerPriceToken"), cite.as_ref().map(|c| (&copy, c)), xk(&w.f), p, force).expect("the token's").0,
            }
        };
        let b = answer(None);
        w.ok(&format!("point {point} of the step RIGHT"), &b);
        assert!(!w.takes(&younger(&b)), "point {point}: RIGHT a DAA before its age");
        assert!(!w.takes(&answer(Some(false))), "point {point}: the other verdict");
    }
}

/// `sg`'s statement `st` applied at `daa`.
fn applied_at(w: &W, sg: &OSigned, st: &Statement, landed: u64) -> OSigned {
    let live = nth(sg, 0, *st, landed);
    let f = w.coin(&w.f);
    w.ok("applied", &tb::bilateral_apply(&w.lib, &live, &w.script("KpfStmtApply"), w.payer(&w.f, &f)).expect("an apply"))
}

/// The least step of `side` stated at the prices `fx` and `p` of `t0`, applied undisputed: the position after, the note of
/// a part where units go, and what was said.
fn stepped(w: &W, pos: &OLive<TokenPosition>, side: i64, fx: i64, p: i64, t0: i64) -> (OLive<TokenPosition>, Option<OLive<PartNoteLive>>, Statement, PosWithdraw, OSigned, OSigned) {
    let (st, tk) = pos.s.step(side, 1, &[fx], p, t0, pos.value as i64).expect("a step");
    let sg = w.ok("a step stated", &take_state(w, pos, &st, &tk));
    let sa = applied_at(w, &sg, &st, t0 as u64 + 10);
    let on = pos.s.bound_by(st.kind, side, t0, &st.stater_key);
    let (after, note) = on.step_after(&tk, t0).expect("after");
    assert_eq!(Some(after.clone()), pos.s.step_after(&tk, t0).map(|x| x.0), "the same from the position before it");
    assert_eq!(sa.tx.outputs[0].script_public_key, hash_spk(&w.lib, &after.hash()), "the position the model writes");
    assert_eq!(sa.tx.outputs[0].value as i64, after.x.pot() + VAULT_VALUE, "it holds its margins and its vault note's coins");
    let next = nth(&sa, 0, after, t0 as u64 + 700);
    let note = note.map(|n| find(w, &sa, &n.hash(), n, t0 as u64 + 700));
    (next, note, st, tk, sg, sa)
}

/// The note of a part paid by C out of the vault and its tokens as they stand; what goes on.
fn part_paid(w: &W, vault: &OLive<VaultLive>, custody: &OLive<TokenState>, note: &OLive<PartNoteLive>, daa: u64) -> (OLive<VaultLive>, OLive<TokenState>, OSigned) {
    let f = w.coin(&w.c);
    let (b, p) = tkb::token_pay_part(&w.lib, vault, note, custody, &w.script("KpfBiPayVaultNote"), tkb::part_coins(&note.s, &xk(&w.c)), w.payer(&w.c, &f)).expect("a payment");
    let sg = w.ok("the note of a part paid", &b);
    assert_eq!((p.paid.amount, p.paid.owner), (note.s.v, note.s.to));
    assert_eq!((p.vault.amount, p.custody.amount), (vault.s.amount - note.s.v, custody.s.amount - note.s.v));
    (nth(&sg, 3, p.vault, daa), nth(&sg, 2, p.custody, daa), sg)
}

/// A step the side's coins pay: at 9.2 with a token at 0.02 A stands below its line with coins left; no token moves and the
/// vault is not touched.
#[test]
fn h4_a_step_in_coins() {
    let w = world();
    let d = deposit_of(&w, SIDE_A, 10 * KAS, 10 * KAS, KEEP);
    let (fx, p) = (920_000_000, 2_000_000);
    let (st, tk) = d.pos.s.step(SIDE_A, 1, &[fx], p, T0, d.pos.value as i64).expect("a step");
    let sg = w.ok("a step in coins", &take_state(&w, &d.pos, &st, &tk));
    assert_eq!(st.outs.list().len(), 2, "the position and the stater's payment");
    // A member reads whose prices it asks from the statement's own transaction, as of a withdrawal.
    let shown = kpf_protocol::post::states_shown(&sg.tx).pop().expect("the step's own transaction is read");
    assert_eq!((shown.script, shown.fixed, shown.root), ("KpfBiStateTokenWithdraw", d.pos.s.fixed_hash(), d.pos.s.legs_root()));
    let legs = kpf_protocol::post::legs_in(&sg.tx.payload).expect("the step carries the legs");
    assert!(shown.holds(&legs) && legs.market_of(1).map(|m| m.1) == Some(d.pos.s.tl.market));
    all_right(&w, &d.pos, &sg, &st, &tk);
    let (after, note, st, tk, _, sa) = stepped(&w, &d.pos, SIDE_A, fx, p, T0);
    assert!(note.is_none() && after.s.tl == d.pos.s.tl, "no token moves");
    assert!(after.s.x.a_margin > 0 && after.s.x.legs[0].size == 10 * SC - tk.cut() && after.s.x.legs[0].entry == fx);
    let paid = d.pos.s.x.pot() - after.s.x.pot();
    assert_eq!(paid_to(&sa, &xk(&w.b)), paid + st.bond, "the fee, B's margin on the cut and its bond to B");
    let last = *after.s.trace_at(&[fx], p, T0).last().unwrap();
    let s = after.s.stands(SIDE_A, &last).unwrap();
    assert!(s.at >= rate_up(s.worth, 550), "A stands at its floor: {} of {}", s.at, rate_up(s.worth, 550));
    println!("a step in coins: cut {} of {}, the fee {}, A's margin {} KAS", tk.cut(), 10 * SC, tk.amount, k4(after.s.x.a_margin));
}

/// A step the side's coins do not pay: at 9.0 A's coins are gone; units go to B by the note of a part, whoever pays it, and
/// the vault goes on. Then a second step at a lower price, its note, and A's close, each paid in its order.
#[test]
fn h4_a_step_in_tokens() {
    let w = world();
    let d = deposit_of(&w, SIDE_A, 10 * KAS, 10 * KAS, KEEP);
    let (fx, p) = (900_000_000, 5_000_000);
    let (st, tk) = d.pos.s.step(SIDE_A, 1, &[fx], p, T0, d.pos.value as i64).expect("a step");
    let sg = w.ok("a step in tokens", &take_state(&w, &d.pos, &st, &tk));
    assert_eq!(st.outs.list().len(), 3, "the position, the stater's payment and the part's note");
    all_right(&w, &d.pos, &sg, &st, &tk);
    let (p1, n1, st, tk, _, sa) = stepped(&w, &d.pos, SIDE_A, fx, p, T0);
    let n1 = n1.expect("units go");
    let v = n1.s.v;
    assert_eq!((n1.s.to, n1.value as i64, n1.id), (xk(&w.b), 20_000_000, d.pos.id));
    assert_eq!((p1.s.x.a_margin, p1.s.tl.amount), (0, KEEP - v));
    assert!(d.pos.s.tl.counts(v, p) >= tk.amount && d.pos.s.tl.counts(v - 1, p) < tk.amount, "the least units that pay the fee, A's coins being nothing");
    assert_eq!(paid_to(&sa, &xk(&w.b)), d.pos.s.x.pot() - p1.s.x.pot() - 20_000_000 + st.bond);
    println!("a step in tokens: cut {}, the fee {} sompi, {v} units; the apply {} bytes, compute {}, storage {}", tk.cut(), tk.amount, sa.mass.size, sa.mass.compute, sa.mass.storage);
    // The second step, 0.3 lower, A owing beyond its coins; its note is of the smaller leg.
    let t1 = p1.s.x.b_cooldown / 100 * 100 + 100;
    let (p2, n2, _, _, _, _) = stepped(&w, &p1, SIDE_A, 870_000_000, p, t1);
    let n2 = n2.expect("units go");
    assert_eq!(n2.s.leg.amount, KEEP - v);
    let f = w.coin(&w.c);
    assert!(tkb::token_pay_part(&w.lib, &d.vault, &n2, &d.custody, &w.script("KpfBiPayVaultNote"), 20_000_000, w.payer(&w.c, &f)).is_err(), "the second note waits for the first");
    let (v1, c1, sp) = part_paid(&w, &d.vault, &d.custody, &n1, 8_000);
    println!("the note of a part paid: {} bytes, compute {}, storage {}", sp.mass.size, sp.mass.compute, sp.mass.storage);
    let (v2, c2, _) = part_paid(&w, &v1, &c1, &n2, 8_100);
    assert_eq!(v2.s.amount, p2.s.tl.amount, "the vault holds what the leg says");
    // A's close: the end's note out of the vault that is left.
    let t2 = p2.s.x.a_cooldown.max(p2.s.x.b_cooldown) / 100 * 100 + 100;
    let (st, tk, e) = p2.s.close(SIDE_A, &[860_000_000], CAP, t2, p2.value as i64).expect("A's close");
    assert!(e.u > 0);
    let sg = w.ok("A's close after two steps", &state(&w, &p2, &st, &tk, e.u));
    let sa = applied_at(&w, &sg, &st, t2 as u64 + 10);
    let on = p2.s.bound_by(st.kind, SIDE_A, t2, &st.stater_key);
    let (states, _) = vault_paid(&w, &Dep { pos: p2.clone(), vault: v2, custody: c2, sg }, &sa, &on, e.u);
    assert_eq!(states.iter().map(|s| s.amount).sum::<i64>() + v + n2.s.v, KEEP, "every unit counted");
}

/// The side in trouble is not the token's: B's tokens stay, A pays in coins; and the other way round, side B stepped.
#[test]
fn h4_a_step_of_the_other_side() {
    let w = world();
    // A at 9.42 with 10 KAS in, B's tokens its margin.
    let d = deposit_of(&w, SIDE_B, 10 * KAS, 10 * KAS, KEEP);
    let (fx, p) = (940_000_000, 20_000_000);
    let (st, tk) = d.pos.s.step(SIDE_A, 1, &[fx], p, T0, d.pos.value as i64).expect("a step of A");
    let sg = w.ok("a step of the side with no tokens", &take_state(&w, &d.pos, &st, &tk));
    all_right(&w, &d.pos, &sg, &st, &tk);
    let (after, note, ..) = stepped(&w, &d.pos, SIDE_A, fx, p, T0);
    assert!(note.is_none() && after.s.tl == d.pos.s.tl);
    // B short, its tokens its margin, the price up: units go to A.
    let (fx, p) = (1_100_000_000, 5_000_000);
    let (st, tk) = d.pos.s.step(SIDE_B, 1, &[fx], p, T0, d.pos.value as i64).expect("a step of B");
    let sg = w.ok("a step of B in tokens", &take_state(&w, &d.pos, &st, &tk));
    all_right(&w, &d.pos, &sg, &st, &tk);
    let (after, note, ..) = stepped(&w, &d.pos, SIDE_B, fx, p, T0);
    let n = note.expect("units go");
    assert_eq!((n.s.to, after.s.x.b_margin), (xk(&w.a), 0));
    part_paid(&w, &d.vault, &d.custody, &n, 8_000);
}

/// Each a step with one thing false: refused where it is stated, or WRONG at its end.
#[test]
fn h4_a_step_lies() {
    let w = world();
    let d = deposit_of(&w, SIDE_A, 10 * KAS, 10 * KAS, KEEP);
    let pos = &d.pos;
    let held = pos.value as i64;
    let (fx, p) = (900_000_000, 5_000_000);
    let (st, tk) = pos.s.step(SIDE_A, 1, &[fx], p, T0, held).expect("a step");
    let (u, v) = (tk.cut(), TokenPosition::step_units(KIND_POSITION_LIQUIDATE, &tk));
    let on = pos.s.bound_by(st.kind, SIDE_A, T0, &st.stater_key);
    assert_eq!(cut_end(&w, pos.id, &on, &st, &tk), [false, true], "the honest one");
    // Stated (the outputs are its own numbers'), its end WRONG.
    let lie = |what: &str, u: i64, amount: Option<i64>, v: Option<i64>| {
        let (st, tk) = pos.s.step_stated(SIDE_A, 1, u, &[fx], p, T0, held, amount, v).unwrap_or_else(|x| panic!("{what}: {x}"));
        w.ok(what, &take_state(&w, pos, &st, &tk));
        assert_eq!(on.end_judged(st.kind, &tk, &st.stater_key, &st.outs, held), Some(false), "{what}: the model");
        assert_eq!(cut_end(&w, pos.id, &on, &st, &tk), [true, false], "{what}: WRONG");
    };
    lie("a unit cut more", u + 1, None, None);
    lie("a unit cut less", u - 1, None, None);
    lie("twice the cut", 2 * u, None, None);
    lie("a unit of the token more", u, None, Some(v + 1));
    lie("a unit of the token less", u, None, Some(v - 1));
    lie("all the units but one", u, None, Some(KEEP - 1));
    lie("a sompi of fee more", u, Some(tk.amount + 1), None);
    lie("a sompi of fee less", u, Some(tk.amount - 1), None);
    // A side on its line: stated by B at 9.2 with the token at its cap, WRONG.
    let (s2, t2) = pos.s.step_stated(SIDE_A, 1, u, &[920_000_000], CAP, T0, held, None, None).expect("built");
    w.ok("a step of a side above its line", &take_state(&w, pos, &s2, &t2));
    assert_eq!(cut_end(&w, pos.id, &on, &s2, &t2), [true, false]);
    // Refused where it is stated: what is said changed, the outputs left as they were.
    let said = |f: &dyn Fn(&mut Vec<u8>)| {
        let mut x = tk.said();
        f(&mut x);
        let s = Statement { arg: blake2b(&x), ..st };
        let f = w.coin(&w.b);
        w.takes(&tkb::token_take_state(&w.lib, pos, &w.script("KpfBiStateTokenWithdraw"), &s, &x, w.payer(&w.b, &f)).expect("built"))
    };
    let put = |x: &mut Vec<u8>, at: usize, v: i64| x[at..at + 8].copy_from_slice(&kpf_protocol::state::sm8(v));
    assert!(said(&|_| ()), "nothing changed");
    for (what, at, n) in [("a leg named", 16usize, 1i64), ("the token row named", 16, 2), ("the token row cut", 100, 2), ("no leg cut", 100, 0), ("a cut below nothing", 108, -u), ("a scale of nothing", 91, 0), ("a scale past 10^9", 91, 1_000_000_001), ("all the units", 25, KEEP), ("units below nothing", 25, -1), ("no unit where some are owed", 25, 0), ("the other side", 0, 2)] {
        assert!(!said(&|x| put(x, at, n)), "{what}: refused");
    }
    // The stater: A of itself, and a stranger.
    for k in [&w.a, &w.c] {
        let s = Statement { stater_key: xk(k), ..st };
        let f = w.coin(k);
        assert!(!w.takes(&tkb::token_take_state(&w.lib, pos, &w.script("KpfBiStateTokenWithdraw"), &s, &tk.said(), w.payer(k, &f)).expect("built")), "another stater refused");
        assert_eq!(cut_end(&w, pos.id, &on, &s, &tk), [true, false], "and WRONG had it been stated");
    }
    // The outputs a sompi off.
    let o = st.outs.list();
    for i in 0..o.len() {
        let mut b = st.outs.bytes();
        let x = o[i].value - 1;
        b[41 * i + 33..41 * i + 41].copy_from_slice(&kpf_protocol::state::sm8(x));
        let s = Statement { outs: kpf_protocol::thin::Outs::read(&b).expect("read"), ..st };
        assert!(!w.takes(&take_state(&w, pos, &s, &tk)), "output {i} a sompi less");
    }
    // A unit that counts more than the tolerance of the notional pays no step: the whole is right there.
    for (what, tokens, p, step) in [("3 units that count 1.05 KAS each", 3, 150_000_000, false), ("900 that count 0.0035", 900, CAP / 100, true)] {
        let mut y = pos.s.clone();
        (y.tl.scale, y.tl.amount, y.tl.cap) = (1, tokens, 150_000_000);
        let live = OLive { s: y.clone(), op: op(w.k()), ..pos.clone() };
        let got = y.liq_or_step(SIDE_A, &[900_000_000], p, T0, held).expect("one of the two").expect("below its line");
        assert_eq!(got.2.is_none(), step, "{what}");
        let on = y.bound_by(KIND_POSITION_LIQUIDATE, SIDE_A, T0, &got.0.stater_key);
        let end = if step { cut_end(&w, live.id, &on, &got.0, &got.1) } else { whole_end(&w, live.id, &on, &got.0, &got.1) };
        assert_eq!(end, [false, true], "{what}: RIGHT");
        if !step {
            let u = y.least_step(SIDE_A, 1, &y.trace_at(&[900_000_000], p, T0)).expect("a cut that restores by standing");
            let (s, t) = y.step_stated(SIDE_A, 1, u, &[900_000_000], p, T0, held, None, None).expect("stated");
            assert_eq!(cut_end(&w, live.id, &on, &s, &t), [true, false], "a step paid by a unit too large is WRONG");
        }
    }
}

/// Each end's script answers its own statements alone; none has two, and none has neither.
#[test]
fn h4_ends_do_not_cross() {
    let w = world();
    let d = deposit_of(&w, SIDE_A, 10 * KAS, 10 * KAS, KEEP);
    let pos = &d.pos;
    let held = pos.value as i64;
    let (fx, p) = (900_000_000, 5_000_000);
    let (st, tk) = pos.s.step(SIDE_A, 1, &[fx], p, T0, held).expect("a step");
    let on = pos.s.bound_by(st.kind, SIDE_A, T0, &st.stater_key);
    assert_eq!((cut_end(&w, pos.id, &on, &st, &tk), whole_end(&w, pos.id, &on, &st, &tk)), ([false, true], [false, false]), "a step");
    // A whole where no step restores: A bust.
    let (st, tk, _) = pos.s.liq(SIDE_A, &[800_000_000], p, T0, held).expect("the whole");
    assert_eq!((cut_end(&w, pos.id, &on, &st, &tk), whole_end(&w, pos.id, &on, &st, &tk)), ([false, false], [false, true]), "a whole");
    // The whole where a step is there to state: WRONG at its own end.
    let rows = pos.s.trace_at(&[fx], p, T0);
    let (e, ok) = on.core(KIND_POSITION_LIQUIDATE, SIDE_A, 0, &rows, &xk(&w.b)).expect("counted");
    assert!(!ok && pos.s.whole_refused(SIDE_A, &rows) == Some(true) && pos.s.liq(SIDE_A, &[fx], p, T0, held).is_err());
    let tk = PosWithdraw { side: SIDE_A, amount: e.fee, rows, skip: 0, leave: None };
    let st = Statement { arg: tk.arg(), outs: on.end_outs(&e, &xk(&w.b)).expect("outs"), ..st };
    w.ok("a whole where a step would do is stated", &state(&w, pos, &st, &tk, e.u));
    assert_eq!((cut_end(&w, pos.id, &on, &st, &tk), whole_end(&w, pos.id, &on, &st, &tk)), ([false, false], [true, false]), "and is WRONG");
    // A kind 3 with a cut and a leg named, a close with a cut: no script states them; each has one end.
    let (st, tk) = pos.s.step(SIDE_A, 1, &[fx], p, T0, held).expect("a step");
    let named = PosWithdraw { skip: 1, ..tk.clone() };
    let s = Statement { arg: named.arg(), ..st };
    assert_eq!((cut_end(&w, pos.id, &on, &s, &named), whole_end(&w, pos.id, &on, &s, &named)), ([true, false], [false, false]));
    let s = Statement { kind: KIND_POSITION_CLOSE, stater_key: xk(&w.a), ..st };
    let on = pos.s.bound_by(s.kind, SIDE_A, T0, &s.stater_key);
    let s = Statement { position: on.hash(), ..s };
    assert_eq!((cut_end(&w, pos.id, &on, &s, &tk), whole_end(&w, pos.id, &on, &s, &tk)), ([false, false], [true, false]));
    // The answers of a futures position open the marked fixed part by neither verdict.
    for v in [false, true] {
        let f = w.coin(&w.f);
        let b = tb::bilateral_answer_by(&w.lib, &held_point(&w, pos.id, &st, 0), &pos.s.x, &tk, &w.script("KpfBiAnswerWithdraw"), false, xk(&w.f), w.payer(&w.f, &f), v).expect("built");
        assert!(!w.takes(&b));
    }
}

struct Draw(u64);
impl Draw {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn below(&mut self, n: u64) -> u64 {
        self.next() % n.max(1)
    }
    fn of<T: Copy>(&mut self, v: &[T]) -> T {
        v[self.below(v.len() as u64) as usize]
    }
    /// Even in the logarithm, `a` to `b`.
    fn log(&mut self, a: f64, b: f64) -> i64 {
        let r = self.below(1 << 30) as f64 / (1u64 << 30) as f64;
        (a.ln() + (b.ln() - a.ln()) * r).exp() as i64
    }
}

/// A position of the reviewer's adversarial draw (docs/audit/REVIEW-H3H4-paper.md): a side on its line or a sompi or two
/// under it, liquidation rates one point about the maintenance and the tolerance, legs of 2 units, tokens of 1 to 5, coins of
/// 0.2 KAS and a sompi less. `None`: no position the deposit takes.
fn drawn(d: &mut Draw, base: &TokenPosition) -> Option<(TokenPosition, i64, Vec<i64>, i64)> {
    let mmr = d.of(&[50i64, 100, 300, 500, 1_000, 2_000]);
    let g = d.of(&[10i64, 30, 50, 100, 200]).min(mmr - 1);
    let liq = d.of(&[10i64, 50, 100, 300, mmr + g - 1, mmr + g, mmr + g + 1, mmr + g + 50]);
    let t = kpf_protocol::cross::XTerms { mmr_bps: mmr, g_bps: g, liq_fee_bps: liq, ..base.x.t };
    let (mut legs, mut a) = (vec![], vec![]);
    let mut gain_a: i64 = 0;
    for _ in 0..d.of(&[1usize, 1, 1, 2, 3, 5]) {
        let sc = d.of(&[1i64, 2, 3, 7, 10, 97, 1_000, 1_000_000, 100_000_000, 1_000_000_000]);
        let most = [5u64, 100, 1_000_000, 1_000_000_000_000][d.below(4) as usize];
        let units = {
            let n = 2 + d.below(most) as i64;
            d.of(&[2i64, 3, 5, n])
        };
        let n = d.log(1e6, 3e13);
        let x = ((n as i128 * sc as i128 / units as i128).clamp(1, 100_000_000_000_000)) as i64;
        let e = (x as i128 * (900 + d.below(200) as i128) / 1_000).clamp(1, 100_000_000_000_000) as i64;
        let dir = d.of(&[1i64, 1, 2]);
        let l = XLeg { scale: sc, price_max: 100_000_000_000_000, size: units, dir, entry: e, ..base.x.legs[0] };
        gain_a += (worth_checked(units, x, sc)? - worth_checked(units, e, sc)?) * if dir == 1 { 1 } else { -1 };
        legs.push(l);
        a.push(x);
    }
    let n: i64 = legs.iter().zip(&a).map(|(l, x)| worth_checked(l.size, *x, l.scale).unwrap_or(0)).sum();
    let side = d.of(&[SIDE_A, SIDE_B]);
    let gain = if side == SIDE_A { gain_a } else { -gain_a };
    let own = d.below(4) != 0;
    let line = rate_up(n, mmr - g);
    let half = (line as i128 * d.below(1_000) as i128 / 1_000) as i64;
    let target = d.of(&[line - 1, line, line - 2, line / 2, half, (line as i128 * 98 / 100) as i64]).max(0);
    let share = d.of(&[0i64, 0, 1, 300, 900, 1_000]);
    let third = (line as i128 * d.below(3_000) as i128 / 1_000) as i64;
    let slack = d.of(&[0i64, 0, 0, 1, third]);
    let coins = (target as i128 * share as i128 / 1_000) as i64;
    let h = d.of(&[liq + 2 * g, 1_000, 3_000, 6_000, 9_000]).max(liq + 2 * g).min(9_999);
    let (raw, count) = if own { (coins - slack, target - coins + slack) } else { (target - slack, 0) };
    let (some, many, small) = (1 + d.below(1_000_000) as i64, 1 + d.below(1_000_000_000_000) as i64, 1 + d.below(100_000_000) as i64);
    let units = d.of(&[1i64, 2, 3, 5, 10, 100, some, many]);
    let tsc = d.of(&[1i64, 10, 1_000, 100_000_000]);
    let p = (count as i128 * 10_000 / (10_000 - h) as i128 * tsc as i128 / units as i128).clamp(0, 100_000_000_000_000) as i64;
    let om = d.of(&[small, rate_up(n, mmr), 20_000_000, 19_999_999, n / 20, rate_up(n, mmr - g) + 20_000_000, rate_up(n, mmr - g) + 19_999_999]);
    let sm = raw - gain;
    if sm < 0 {
        return None;
    }
    // (The other side's coins where the side wins more than it brought.)
    let om = om.max(0);
    let (am, bm) = if side == SIDE_A { (sm, om) } else { (om, sm) };
    let ask = d.of(&[0i64, n / 20, n / 5]);
    let x = Bilateral { t, legs: legs.clone(), a_margin: am, b_margin: bm, a_counter_margin: ask, b_counter_margin: ask, count: legs.len() as i64, ..base.x.clone() };
    let tl = TokenLeg { scale: tsc, cap: p.max(1), amount: units, side: if own { side } else { 3 - side }, h, ..base.tl };
    x.check().ok()?;
    Some((TokenPosition::of(x, tl).ok()?, side, a, p))
}

/// The draw at the engine. `H4_CASES` positions (400 by default) are held to the scripts, twenty times as many to the model
/// alone; `H4_DUMP` a file each is written to, for the Python model of the paper.
#[test]
fn h4_no_gap() {
    let w = world();
    let d0 = deposit_of(&w, SIDE_A, 10 * KAS, 10 * KAS, KEEP);
    let cases: usize = std::env::var("H4_CASES").ok().and_then(|v| v.parse().ok()).unwrap_or(400);
    let mut dump = std::env::var("H4_DUMP").ok().map(|p| std::io::BufWriter::new(std::fs::File::create(p).expect("a file")));
    let mut d = Draw(0x9e37_79b9_7f4a_7c15);
    let (mut below, mut refused, mut steps, mut paying, mut engine, mut wrongs, mut both, mut again, mut raws) = (0, 0, 0, 0, 0, 0, 0, 0, 0);
    let mut tries = 0;
    while engine < cases || below < 20 * cases {
        tries += 1;
        let Some((x, side, a, p)) = drawn(&mut d, &d0.pos.s) else { continue };
        let rows = x.trace_at(&a, p, T0);
        let last = *rows.last().unwrap();
        let Some(s) = x.stands(side, &last) else { continue };
        if s.at >= s.line {
            continue;
        }
        below += 1;
        let held = x.pot() + VAULT_VALUE;
        let no = x.whole_refused(side, &rows).expect("counted");
        refused += no as usize;
        let key = x.x.key_of(3 - side).unwrap();
        let on = x.bound_by(KIND_POSITION_LIQUIDATE, side, T0, &key);
        // (A side drawn with a step is held to the scripts, and one in fifty of the rest.)
        let mut found = vec![];
        for k in 1..=a.len() as i64 {
            let Some(u) = x.least_step(side, k, &rows) else { continue };
            let Ok((st, tk)) = x.step_stated(side, k, u, &a, p, T0, held, None, None) else { continue };
            if on.end_judged(st.kind, &tk, &key, &st.outs, held) == Some(true) {
                found.push((st, tk));
            }
        }
        let whole = on.core(KIND_POSITION_LIQUIDATE, side, 0, &rows, &key).expect("counted");
        // (A whole with nothing to pay in coins, a pot below 0.1 KAS, is stated by nobody: known.)
        let outs = on.end_outs(&whole.0, &key);
        assert_eq!(whole.1, !no, "a side below its line is liquidated whole, or refused so");
        assert!(!no || !found.is_empty(), "a refused whole with no step: {x:?} at {a:?}, {p}");
        both += (!no && !found.is_empty()) as usize;
        steps += found.len();
        for (_, tk) in &found {
            let v = TokenPosition::step_units(KIND_POSITION_LIQUIDATE, tk);
            paying += (v > 0) as usize;
            let (next, note) = x.step_after(tk, T0).expect("after");
            // Every coin counted, and no token but the part's.
            let paid = x.x.pot() - next.x.pot() - if note.is_some() { 20_000_000 } else { 0 };
            assert!(paid >= 0 && next.tl.amount + v == x.tl.amount);
            // No second step pays tokens at the same price; a forced one leaves its stater on its line.
            if !next.on_its_line(side, &a, p, T0) {
                again += 1;
                let r2 = next.trace_at(&a, p, T0);
                assert_ne!(next.whole_refused(side, &r2), Some(true), "the whole is right after a step that did not hold");
                if v > 0 {
                    for k in 1..=a.len() as i64 {
                        assert!(next.step(side, k, &a, p, T0 + 800, next.x.pot() + VAULT_VALUE).is_err(), "a second step at one price");
                    }
                }
            }
            if no && v > 0 {
                assert!(next.on_its_line(3 - side, &a, p, T0), "a forced step leaves its stater on its line");
            }
        }
        if let Some(f) = &mut dump {
            use std::io::Write;
            let legs: Vec<String> = x.x.legs.iter().zip(&a).map(|(l, p)| format!("[{},{},{}]", l.size, l.scale, p)).collect();
            let said: Vec<String> = found.iter().map(|(st, tk)| {
                let (n, _) = x.step_after(tk, T0).unwrap();
                let m = |s: i64| if s == SIDE_A { n.x.a_margin } else { n.x.b_margin };
                let v = TokenPosition::step_units(KIND_POSITION_LIQUIDATE, tk);
                let fp = st.outs.list().iter().filter(|o| o.key).map(|o| o.value).sum::<i64>();
                format!("[{},{},{},{},{},{},{}]", tk.cut_k(), tk.cut(), tk.amount, v, m(side), m(3 - side), fp)
            }).collect();
            let (cs, co, gain) = if side == SIDE_A { (x.x.a_margin, x.x.b_margin, last.gain) } else { (x.x.b_margin, x.x.a_margin, -last.gain) };
            writeln!(f, "{{\"legs\":[{}],\"cs\":{cs},\"co\":{co},\"gain\":{gain},\"own\":{},\"tok\":[{},{},{},{}],\"r\":[{},{},{}],\"refused\":{no},\"steps\":[{}]}}", legs.join(","), x.tl.side == side, x.tl.amount, x.tl.scale, x.tl.p_star(p), x.tl.h, x.x.t.mmr_bps, x.x.t.g_bps, x.x.t.liq_fee_bps, said.join(",")).expect("written");
        }
        if engine >= cases || (found.is_empty() && below % 50 != 0) {
            continue;
        }
        engine += 1;
        let live = OLive { s: x.clone(), value: held as u64, id: d0.pos.id, op: op(w.k()), daa: 6_100 };
        if let Some(outs) = outs {
            let tk = PosWithdraw { side, amount: whole.0.fee, rows: rows.clone(), skip: 0, leave: None };
            let st = Statement { position: on.hash(), dispute_period: 600, max_delay: 100, kind: KIND_POSITION_LIQUIDATE, t0: T0, arg: tk.arg(), outs, bond: x.bond_of(3 - side), stater_key: key, held };
            assert_eq!(whole_end(&w, live.id, &on, &st, &tk), [no, !no], "the whole at the engine: {x:?} at {a:?}, {p}");
            raws += 1;
        }
        for (st, tk) in &found {
            assert!(w.takes(&take_state(&w, &live, st, tk)), "the step is stated: {x:?} at {a:?}, {p}");
            assert_eq!(cut_end(&w, live.id, &on, st, tk), [false, true], "the step at the engine: {x:?} at {a:?}, {p}");
            let v = TokenPosition::step_units(KIND_POSITION_LIQUIDATE, tk);
            for (u2, v2) in [(tk.cut() + 1, None), (tk.cut() - 1, None), (tk.cut(), Some(v + 1)), (tk.cut(), Some(v - 1))] {
                let Ok((s2, t2)) = x.step_stated(side, tk.cut_k(), u2, &a, p, T0, held, None, v2) else { continue };
                let want = on.end_judged(s2.kind, &t2, &key, &s2.outs, held).expect("counted");
                assert!(w.takes(&take_state(&w, &live, &s2, &t2)));
                assert_eq!(cut_end(&w, live.id, &on, &s2, &t2), [!want, want], "beside it, {u2} and {v2:?}: {x:?} at {a:?}, {p}");
                wrongs += (!want) as usize;
            }
        }
    }
    println!("{tries} drawn, {below} below their line: {refused} wholes refused, {both} with both right, {steps} steps ({paying} paying tokens), {again} below the line again at one price; {engine} at the engine: {raws} wholes, {wrongs} steps beside a right one WRONG");
    assert!(refused > 0 && paying > 0 && both > 0 && wrongs > 0);
}

/// Three steps' notes and the vault: paid in the order they were written, whoever sends it, each once; every way round it
/// refused.
#[test]
fn h4_the_vault_pays_parts() {
    let w = world();
    let d = deposit_of(&w, SIDE_A, 10 * KAS, 10 * KAS, KEEP);
    let p = 5_000_000;
    let mut pos = d.pos.clone();
    let (mut notes, mut t) = (vec![], T0);
    for fx in [900_000_000, 880_000_000, 865_000_000] {
        let (next, n, ..) = stepped(&w, &pos, SIDE_A, fx, p, t);
        notes.push(n.expect("units go"));
        t = next.s.x.b_cooldown / 100 * 100 + 100;
        pos = next;
    }
    let script = w.script("KpfBiPayVaultNote");
    let forge = |vault: &OLive<VaultLive>, custody: &OLive<TokenState>, n: &OLive<PartNoteLive>, f: &dyn Fn(&mut tkb::PartPaid)| -> OBuilt {
        let mut out = tkb::PartPaid {
            vault: VaultLive { amount: vault.s.amount - n.s.v, ..vault.s },
            custody: TokenState::covid(custody.s.amount - n.s.v, vault.id.unwrap(), ext()),
            paid: TokenState::p2pk(n.s.v, n.s.to, ext()),
        };
        f(&mut out);
        let c = w.coin(&w.c);
        tkb::token_pay_part_as(&w.lib, vault, n, custody, &script, &out, KAS as u64, w.payer(&w.c, &c)).expect("built")
    };
    let honest = forge(&d.vault, &d.custody, &notes[0], &|_| ());
    w.ok("the first note", &honest);
    for n in &notes[1..] {
        assert!(!w.takes(&forge(&d.vault, &d.custody, n, &|_| ())), "a later note before the first");
    }
    for (what, f) in [
        ("the rest to B", &(|o: &mut tkb::PartPaid| o.custody = TokenState::p2pk(o.custody.amount, xk(&w.b), ext())) as &dyn Fn(&mut tkb::PartPaid)),
        ("a unit more paid", &|o: &mut tkb::PartPaid| (o.paid.amount, o.custody.amount) = (o.paid.amount + 1, o.custody.amount - 1)),
        ("a unit less paid", &|o: &mut tkb::PartPaid| (o.paid.amount, o.custody.amount) = (o.paid.amount - 1, o.custody.amount + 1)),
        ("paid to another", &|o: &mut tkb::PartPaid| o.paid.owner = xk(&w.c)),
        ("the vault as it was", &|o: &mut tkb::PartPaid| o.vault.amount += notes[0].s.v),
        ("the vault a unit less", &|o: &mut tkb::PartPaid| o.vault.amount -= 1),
    ] {
        assert!(!w.takes(&forge(&d.vault, &d.custody, &notes[0], &|o| f(o))), "{what}: refused");
    }
    // The vault left out, its coins or its tokens' coins a sompi less.
    for (what, i, less) in [("the vault", 3usize, 1u64), ("its tokens", 2, 1)] {
        let mut b = honest.clone();
        b.tx.outputs[i].value -= less;
        assert!(!w.takes(&b), "{what} a sompi less");
    }
    let mut b = honest.clone();
    (b.tx.outputs[3].covenant, b.tx.outputs[3].script_public_key) = (None, p2pk_spk(&xk(&w.c)));
    assert!(!w.takes(&b), "the vault ended by a part's payment");
    // The end's script: a vault note of the same leg, key and units is another state, and the part's note is none.
    let as_end = OLive { s: VaultNoteLive { leg: notes[0].s.leg, to: notes[0].s.to, u: notes[0].s.v, owner: xk(&w.a) }, value: notes[0].value, id: notes[0].id, op: notes[0].op, daa: notes[0].daa };
    let c = w.coin(&w.c);
    let (b, _) = tkb::token_pay_vault(&w.lib, &d.vault, &as_end, &d.custody, &script, w.payer(&w.c, &c)).expect("built");
    w.ok("(an end's note of these numbers is paid, and ends the vault)", &b);
    assert!(!w.takes(&set_object(&w, &b, 2, &notes[0].s.hash())), "the note of a part paid as an end's");
    let part = forge(&d.vault, &d.custody, &notes[0], &|_| ());
    assert!(!w.takes(&set_object(&w, &part, 2, &as_end.s.hash())), "an end's note paid as a part's");
    // In their order, the vault going on; then the first again.
    let (mut v, mut c) = (d.vault.clone(), d.custody.clone());
    for (i, n) in notes.iter().enumerate() {
        let (v2, c2, _) = part_paid(&w, &v, &c, n, 9_000 + i as u64);
        (v, c) = (v2, c2);
    }
    assert_eq!(v.s.amount, pos.s.tl.amount);
    assert!(!w.takes(&forge(&v, &c, &notes[0], &|_| ())), "the first note again");
}

/// `b` with input `i` an object of the state `h`.
fn set_object(w: &W, b: &OBuilt, i: usize, h: &[u8; 32]) -> OBuilt {
    let mut c = b.clone();
    let redeem = kpf_protocol::thin_artifacts::kit().object(&w.lib, h);
    c.entries[i] = kaspa_consensus_core::tx::UtxoEntry::new(c.entries[i].amount, kaspa_txscript::pay_to_script_hash_script(&redeem), c.entries[i].block_daa_score, false, c.entries[i].covenant_id);
    match &mut c.plans[i] {
        kpf_protocol::oracle_build::OPlan::Contract { redeem: r, .. } => *r = redeem,
        _ => panic!("input {i} is not an object"),
    }
    c
}

/// What a position does after a step, its part note paid or not.
#[test]
fn h4_after_steps() {
    let w = world();
    for paid in [true, false] {
        let d = deposit_of(&w, SIDE_A, 10 * KAS, 10 * KAS, KEEP);
        let (pos, note, ..) = stepped(&w, &d.pos, SIDE_A, 900_000_000, 5_000_000, T0);
        let note = note.expect("units go");
        let (mut vault, mut custody) = (d.vault.clone(), d.custody.clone());
        if paid {
            (vault, custody, _) = part_paid(&w, &vault, &custody, &note, 7_900);
        }
        let t = pos.s.x.b_cooldown / 100 * 100 + 100;
        // Coins added, then: A's tokens leaving, a withdrawal, a hand-over, a close, a whole, a fallback close.
        let f = vec![fund_at(xk(&w.a), w.k(), 8_000)];
        let (b, y) = tkb::token_add(&w.lib, &pos, &w.script("KpfBiDeposit"), SIDE_A, 20 * KAS, w.payer(&w.a, &f)).expect("coins added");
        let sg = w.ok("coins added after a step", &b);
        let rich = nth(&sg, 0, y, 8_000);
        let (st, tk) = rich.s.take(SIDE_A, 5 * KAS, &[900_000_000], CAP, t, rich.value as i64, 0, 0, false).expect("a withdrawal");
        let sg = w.ok("a withdrawal after a step", &take_state(&w, &rich, &st, &tk));
        let _ = applied_at(&w, &sg, &st, t as u64 + 10);
        let f = vec![fund_at(xk(&w.c), w.k(), 8_000)];
        let (b, y) = tkb::token_hand_over(&w.lib, &rich, &w.script("KpfBiHandOver"), SIDE_A, xk(&w.c), 0, w.payer(&w.c, &f)).expect("a hand-over");
        w.ok("a hand-over after a step", &b);
        assert_eq!(y.tl.amount, KEEP - note.s.v);
        let (st, tk) = rich.s.take(SIDE_A, 0, &[900_000_000], CAP, t, rich.value as i64, 0, 0, true).expect("the tokens leaving");
        let sg = w.ok("the token leg leaving after a step", &take_state(&w, &rich, &st, &tk));
        let sa = applied_at(&w, &sg, &st, t as u64 + 10);
        let on = rich.s.bound_by(st.kind, SIDE_A, t, &st.stater_key);
        let n = on.vault_note(0);
        assert_eq!(n.leg.amount, KEEP - note.s.v);
        let live = find(&w, &sa, &n.hash(), n, 9_000);
        let f = w.coin(&w.a);
        let end = |v: &OLive<VaultLive>, c: &OLive<TokenState>| tkb::token_pay_vault(&w.lib, v, &live, c, &w.script("KpfBiPayVaultNote"), w.payer(&w.a, &f));
        if !paid {
            // The end's note waits: refused by the tool, and at the script were it asked. A's own loop pays B's note first.
            assert!(end(&vault, &custody).is_err());
            (vault, custody, _) = part_paid(&w, &vault, &custody, &note, 9_100);
        }
        let (b, states) = end(&vault, &custody).expect("paid");
        w.ok("the end's note after the part's", &b);
        assert_eq!(states.iter().map(|s| (s.amount, s.owner)).collect::<Vec<_>>(), vec![(KEEP - note.s.v, xk(&w.a))]);
        // The whole, where A is bust: its units out of what is left.
        let (st, tk, e) = pos.s.liq(SIDE_A, &[700_000_000], 5_000_000, t, pos.value as i64).expect("the whole");
        assert_eq!(e.u, KEEP - note.s.v);
        w.ok("the whole after a step", &state(&w, &pos, &st, &tk, e.u));
    }
}

/// Every value at the edges of 64 bits, at every field of what a stater writes of a step in tokens: the model's verdict of
/// the end taken, the other refused, neither only where the model has none, and then a row that is WRONG; no panic.
#[test]
fn h4_the_edges() {
    const EDGES: [i64; 10] = [0, 1, -1, 2, 1_000_000_000, i64::MAX / 2, i64::MAX, -i64::MAX, i64::MAX / 10_000 + 1, -(1 << 61)];
    let w = world();
    let d = deposit_of(&w, SIDE_A, 10 * KAS, 10 * KAS, KEEP);
    let pos = &d.pos;
    let held = pos.value as i64;
    let (st, tk) = pos.s.step(SIDE_A, 1, &[900_000_000], 5_000_000, T0, held).expect("a step");
    let on = pos.s.bound_by(st.kind, SIDE_A, T0, &st.stater_key);
    let whole = tk.said();
    let (mut n, mut dead, mut taken) = (0, 0, 0);
    // The side, the amount, the leg out, the units, the scale, k, the cut; each number of both rows.
    let fields: Vec<usize> = [0usize, 8, 16, 25, 91, 100, 108].into_iter().chain((0..2).flat_map(|r| (0..6).map(move |c| 116 + 112 * r + 8 * c))).collect();
    for at in fields {
        for v in EDGES {
            let mut said = whole.clone();
            said[at..at + 8].copy_from_slice(&kpf_protocol::state::sm8(v));
            let t = PosWithdraw::read(&said).expect("read");
            let s = Statement { arg: blake2b(&said), ..st };
            let what = format!("{v} at {at}");
            let f = w.coin(&w.b);
            let stated = w.takes(&tkb::token_take_state(&w.lib, pos, &w.script("KpfBiStateTokenWithdraw"), &s, &said, w.payer(&w.b, &f)).expect("built"));
            let calm = |g: &mut dyn FnMut() -> Option<bool>| std::panic::catch_unwind(std::panic::AssertUnwindSafe(g)).unwrap_or_else(|_| panic!("{what}: the model panicked"));
            assert_eq!(calm(&mut || Some(on.x.legs.len() == 1 && pos.s.step_refusal(T0, &said, &s.outs, &s.stater_key, held).is_none())), Some(stated), "{what}: stated");
            taken += stated as usize;
            if t.leave.is_none_or(|(_, u)| u == 0) {
                continue;
            }
            // (Where the state script holds a number, the end is not held to answer it: a scale, a cut.)
            let end = cut_end(&w, pos.id, &on, &s, &t);
            let want = calm(&mut || on.end_judged(s.kind, &t, &s.stater_key, &s.outs, held));
            if at != 91 && at != 108 {
                assert_eq!(end, want.map_or([false, false], |v| [!v, v]), "{what}: the end, the model's {want:?}");
            }
            let rows = rows_end(&w, pos.id, &on, &s, &t);
            if want.is_none() {
                dead += 1;
            }
            if stated && said != whole {
                // (Some point of what is stated and is not the step answers WRONG.)
                assert!(end[0] || rows.iter().any(|r| r[0]) || [116usize, 228].contains(&at), "{what}: stated, and WRONG nowhere: {end:?} {rows:?}");
            }
            n += 1;
        }
    }
    println!("{n} ends judged, {dead} by neither verdict; {taken} stated");
}

#[test]
fn h4_sizes_and_masses() {
    let len = |n: &str| kpf_protocol::bilateral_build::code_of(n).expect("a script").len();
    let sizes: Vec<(&str, usize)> = ["KpfBiStateTokenTake", "KpfBiStateTokenCut", "KpfBiAnswerWithdrawToken", "KpfBiAnswerCloseToken", "KpfBiAnswerPriceToken", "KpfBiPayVaultWhole", "KpfBiPayVaultPart"].into_iter().map(|n| (n, len(n))).collect();
    println!("the scripts' bytes: {sizes:?}");
    let w = world();
    let d = deposit_of(&w, SIDE_A, 10 * KAS, 10 * KAS, KEEP);
    let (st, tk) = d.pos.s.step(SIDE_A, 1, &[900_000_000], 5_000_000, T0, d.pos.value as i64).expect("a step");
    let sg = w.ok("a step", &take_state(&w, &d.pos, &st, &tk));
    println!("a step stated: {} bytes, compute {}, storage {}", sg.mass.size, sg.mass.compute, sg.mass.storage);
    let q = disputed(&w, &sg, &st, 0);
    let on = d.pos.s.bound_by(st.kind, SIDE_A, T0, &st.stater_key);
    let f = w.coin(&w.f);
    let s = w.ok("its end answered", &tkb::token_answer_take(&w.lib, &q, &on, &tk, &w.script("KpfBiAnswerWithdrawToken"), xk(&w.f), w.payer(&w.f, &f), None).expect("an answer").0);
    println!("its end answered: {} bytes, compute {}, storage {}", s.mass.size, s.mass.compute, s.mass.storage);
    let sa = applied_at(&w, &sg, &st, LANDED);
    println!("applied: {} bytes, compute {}, storage {}", sa.mass.size, sa.mass.compute, sa.mass.storage);
    let n = on.step_after(&tk, T0).unwrap().1.expect("units go");
    let n = find(&w, &sa, &n.hash(), n, 7_200);
    for coins in [KAS as u64, 20_000_000] {
        let f = w.coin(&w.c);
        let (b, _) = tkb::token_pay_part(&w.lib, &d.vault, &n, &d.custody, &w.script("KpfBiPayVaultNote"), coins, w.payer(&w.c, &f)).expect("a payment");
        let s = w.ok("a part paid", &b);
        println!("a part paid, {coins} sompi under its units: {} bytes, compute {}, storage {}", s.mass.size, s.mass.compute, s.mass.storage);
        assert!(s.mass.compute <= 100_000 && s.mass.storage <= 500_000, "within what a node and a block take");
    }
    assert!([&sg, &s, &sa].iter().all(|x| x.mass.compute <= 100_000 && x.mass.storage <= 500_000));
}
