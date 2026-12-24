//! Review A24G of H3 and H4 (docs/audit/REVIEW-A24G-h3-h4.md), at the engine. No script is changed: a test named for a finding
//! shows it as it is.
//!
//! - `auditA24G_1_*`: the root a step or a withdrawal writes names another position's vault, and its close takes that vault.
//! - `auditA24G_2_a_step_can_leave_a_pot_no_end_pays`.
//! - `auditA24G_no_gap_exhaustive`: the rules of the whole and of the step, written again from the scripts, over small positions.
//! - `auditA24G_walk`: random positions through steps, part notes, additions, withdrawals, hand-overs and ends, coins and units
//!   counted apart from the builders' model.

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

/// The end `st` (saying `tk`, its vault note of `u` units) stated by its stater through `KpfBiStateToken`.
fn state(w: &W, pos: &OLive<TokenPosition>, st: &Statement, tk: &PosWithdraw, u: i64) -> OBuilt {
    let who = [&w.a, &w.b, &w.c].into_iter().find(|k| xk(k) == st.stater_key).expect("a key of the world");
    let f = w.coin(who);
    tkb::token_state(&w.lib, pos, &w.script("KpfBiStateToken"), st, &tk.said(), u, w.payer(who, &f)).expect("built")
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

/// The withdrawal `st` (saying `tk`) stated by its stater through `KpfBiStateTokenWithdraw`.
fn take_state(w: &W, pos: &OLive<TokenPosition>, st: &Statement, tk: &PosWithdraw) -> OBuilt {
    let who = [&w.a, &w.b, &w.c].into_iter().find(|k| xk(k) == st.stater_key).expect("a key of the world");
    // (A drawn position's bond may be of 100,000 KAS.)
    let f = vec![KeyUtxo { amount: 10_000_000 * KAS as u64, ..w.coin(who)[0].clone() }];
    tkb::token_take_state(&w.lib, pos, &w.script("KpfBiStateTokenWithdraw"), st, &tk.said(), w.payer(who, &f)).expect("built")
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

/// The point `point` of `st` on the position `pos` of the world, disputed, as an object nobody wrote on chain.
fn held_point(w: &W, id: Option<Hash>, st: &Statement, point: i64) -> OLive<Pointed> {
    OLive { s: Pointed { st: *st, disputer: xk(&w.c), point }, value: (st.held + 2 * st.bond) as u64, id, op: op(w.k()), daa: LANDED + 10 }
}

/// Whether point 0 of `st` is taken as (WRONG, RIGHT) by the answer of a close and a whole liquidation.
fn whole_end(w: &W, id: Option<Hash>, on: &TokenPosition, st: &Statement, tk: &PosWithdraw) -> [bool; 2] {
    [false, true].map(|v| {
        let f = w.coin(&w.f);
        w.takes(&tkb::token_answer_close(&w.lib, &held_point(w, id, st, 0), on, tk, &w.script("KpfBiAnswerCloseToken"), xk(&w.f), w.payer(&w.f, &f), Some(v)).expect("built").0)
    })
}

// ------------------------------------------------------------------ finding 1

/// The attackers' own position: C (side A) against F (side B), 10 KAS a side, A's token in a vault of its own, as any
/// position of C's and F's. From it the attackers state a true-looking statement whose root is forged.
fn attackers(w: &W) -> Dep {
    let mut pos = pos183(w, 10 * KAS, 10 * KAS);
    (pos.s.a_key, pos.s.b_key) = (xk(&w.c), xk(&w.f));
    let mine = tokens_of(xk(&w.c), KEEP + 50, w.k());
    let fw = w.coin(&w.f);
    let (b, d) = tkb::token_deposit(&w.lib, &pos, &w.script("KpfBiDepositToken"), &mine, SIDE_A, KEEP, TSC, CAP, H, None, w.payer(&w.f, &fw)).expect("a deposit");
    let sg = w.ok("the attackers' own deposit", &b);
    Dep { pos: nth(&sg, 0, d.position, 6_100), vault: nth(&sg, 2, d.vault, 6_100), custody: nth(&sg, 3, d.custody, 6_100), sg }
}

fn who_states(w: &W, key: &[u8; 32]) -> Keypair {
    [w.a, w.b, w.c, w.f].into_iter().find(|k| xk(k) == *key).expect("a key of the world")
}

/// `st`, saying `tk`, stated, undisputed and applied.
fn runs(w: &W, pos: &OLive<TokenPosition>, st: &Statement, tk: &PosWithdraw) -> OSigned {
    let who = who_states(w, &st.stater_key);
    let f = w.coin(&who);
    let sg = w.ok("stated", &tkb::token_take_state(&w.lib, pos, &w.script("KpfBiStateTokenWithdraw"), st, &tk.said(), w.payer(&who, &f)).expect("built"));
    applied_at(w, &sg, st, st.t0 as u64 + 10)
}

/// A statement on the attackers' own position (a step of F's, or a withdrawal of C's) whose last row's second chain is
/// forged to end with `leg`: the built transaction, for the test to show the engine refuses it. A24G-1's fix pins that
/// chain to the position's own token leg, so a stater cannot write there a chain that carries another position's leg.
fn forged_built(w: &W, own: &Dep, leg: &TokenLeg, by_step: bool) -> OBuilt {
    let held = own.pos.value as i64;
    let (mut st, mut tk) = if by_step {
        own.pos.s.step_stated(SIDE_A, 1, SC, &[P10], CAP, T0, held, None, None).expect("a step: no line is read where it is stated")
    } else {
        let mut x = own.pos.s.clone();
        (x.x.a_margin, x.x.b_margin) = (x.x.a_margin + 100 * KAS, x.x.b_margin + 100 * KAS);
        // (The model refuses a withdrawal below the floor, the script does not: the numbers are stated of a richer twin.)
        x.take(SIDE_A, KAS / 10, &[P10], CAP, T0, held + 200 * KAS, 0, 0, false).expect("a withdrawal")
    };
    // The lie, in 32 bytes nobody's position but the attackers' own has: the last row's second chain ends with `leg`.
    let n = tk.rows.len();
    tk.rows[n - 1].h = blake2b(&[&tk.rows[n - 2].h[..], &leg.bytes()].concat());
    st.arg = tk.arg();
    st.held = held;
    st.outs = if by_step { own.pos.s.step_outs(&tk, T0, held) } else { own.pos.s.take_outs(&tk, T0, held) }.expect("outputs");
    st.position = own.pos.s.bound_by(st.kind, SIDE_A, T0, &st.stater_key).hash();
    st.bond = own.pos.s.bond_of(if by_step { SIDE_B } else { SIDE_A });
    let who = who_states(w, &st.stater_key);
    let f = vec![KeyUtxo { amount: 10_000_000 * KAS as u64, ..w.coin(&who)[0].clone() }];
    tkb::token_take_state(&w.lib, &own.pos, &w.script("KpfBiStateTokenWithdraw"), &st, &tk.said(), w.payer(&who, &f)).expect("built")
}

/// A24G-1 closed: a step of F's or a withdrawal of C's whose last row's second chain, the root the position goes on with,
/// ends with another position's token leg, so a later close of theirs would pay that vault to them, is refused at the
/// engine. The control: a genuine statement ending in the position's own token leg is taken.
#[test]
#[allow(non_snake_case)]
fn auditA24G_1_another_positions_vault_is_closed() {
    let w = world();
    for by_step in [true, false] {
        let victim = deposit_of(&w, SIDE_A, 10 * KAS, 10 * KAS, KEEP);
        let own = attackers(&w);
        assert!(!w.takes(&forged_built(&w, &own, &victim.pos.s.tl, by_step)), "the forged root is refused (by_step {by_step})");
        println!("by_step {by_step}: a root carrying the victim's leg is refused");
    }
    // The control: a genuine step whose last row carries the position's own token leg is taken, applied, and its position
    // after and part note carry that same leg; the vault paid is the position's own.
    let g = deposit_of(&w, SIDE_A, 10 * KAS, 10 * KAS, KEEP);
    let (next, note, ..) = stepped(&w, &g.pos, SIDE_A, 900_000_000, 5_000_000, T0);
    assert_eq!(next.s.tl.vault, g.pos.s.tl.vault, "the position after carries its own token leg");
    let n = note.expect("units go");
    assert_eq!(n.s.leg.vault, g.pos.s.tl.vault, "the part note is of its own vault");
    part_paid(&w, &g.vault, &g.custody, &n, 9_000);
    println!("the control: a genuine step ending in its own token leg is taken and its part note paid");
}

/// A24G-1 closed for the part note too: a step of F's whose root carries the victim's token leg, which would write the
/// note of a part of the victim's vault, is refused. The control: a genuine step writes and pays the note of a part of
/// its own vault.
#[test]
#[allow(non_snake_case)]
fn auditA24G_1_a_part_of_it_is_refused() {
    let w = world();
    let victim = deposit_of(&w, SIDE_A, 10 * KAS, 10 * KAS, KEEP);
    let own = attackers(&w);
    // The attackers step their own underwater side, but forge the root to carry the victim's leg: refused.
    let mut built = {
        let held = own.pos.value as i64;
        let (mut st, mut tk) = own.pos.s.step(SIDE_A, 1, &[900_000_000], 5_000_000, T0, held).expect("a step in tokens");
        let v = TokenPosition::step_units(st.kind, &tk);
        assert!(v > 0, "the forged step pays tokens");
        let n = tk.rows.len();
        tk.rows[n - 1].h = blake2b(&[&tk.rows[n - 2].h[..], &victim.pos.s.tl.bytes()].concat());
        st.arg = tk.arg();
        st.outs = own.pos.s.step_outs(&tk, T0, held).expect("outputs");
        st.position = own.pos.s.bound_by(st.kind, SIDE_A, T0, &st.stater_key).hash();
        st.bond = own.pos.s.bond_of(SIDE_B);
        let fund = vec![KeyUtxo { amount: 10_000_000 * KAS as u64, ..w.coin(&w.f)[0].clone() }];
        tkb::token_take_state(&w.lib, &own.pos, &w.script("KpfBiStateTokenWithdraw"), &st, &tk.said(), w.payer(&w.f, &fund)).expect("built")
    };
    assert!(!w.takes(&built), "a step whose root carries the victim's leg is refused: no part note of the victim's vault");
    // The control: a genuine step writes and pays the note of a part of its own vault.
    let g = deposit_of(&w, SIDE_A, 10 * KAS, 10 * KAS, KEEP);
    let (_, note, ..) = stepped(&w, &g.pos, SIDE_A, 900_000_000, 5_000_000, T0);
    let note = note.expect("units go");
    assert_eq!(note.s.leg.vault, g.pos.s.tl.vault);
    part_paid(&w, &g.vault, &g.custody, &note, 9_100);
    built.tx.outputs.clear();
    println!("a part note carrying the victim's vault is refused; a genuine part note of its own vault is paid");
}

/// A24G-1, the token-leg-leaving path: the token row's second chain is pinned the same way, so a withdrawal that takes
/// the token leg out cannot carry another position's leg in that row either; and the new root (the chain before the token
/// row) belongs to a plain position, which holds no token leg and names no vault, so a chain forged there reaches no
/// vault. The genuine out-withdrawal's vault note pays every unit of the position's own leg back to its own key.
#[test]
#[allow(non_snake_case)]
fn auditA24G_1_the_out_path_reaches_no_vault() {
    let w = world();
    let own = deposit_of(&w, SIDE_A, 10 * KAS, 10 * KAS, KEEP);
    let victim = deposit_of(&w, SIDE_B, 10 * KAS, 10 * KAS, KEEP);
    // A genuine out-withdrawal of A's: the token leg leaves, its vault note is of A's own leg, every unit back to A.
    let (st, tk) = own.pos.s.take(SIDE_A, 0, &[P10], CAP, T0, own.pos.value as i64, 0, 0, true).expect("the token leg leaving");
    let sg = w.ok("the token leg leaving", &take_state(&w, &own.pos, &st, &tk));
    let sa = applied_at(&w, &sg, &st, T0 as u64 + 10);
    let on = own.pos.s.bound_by(st.kind, SIDE_A, T0, &st.stater_key);
    let n = on.vault_note(0);
    assert_eq!(n.leg.vault, own.pos.s.tl.vault, "the vault note is of the position's own leg");
    let live = find(&w, &sa, &n.hash(), n, 9_000);
    let f = w.coin(&w.a);
    let (_, states) = tkb::token_pay_vault(&w.lib, &own.vault, &live, &own.custody, &w.script("KpfBiPayVaultNote"), w.payer(&w.a, &f)).expect("paid");
    assert_eq!(states.iter().map(|s| (s.amount, s.owner)).collect::<Vec<_>>(), vec![(KEEP, xk(&w.a))], "every unit back to A's own key");
    // Forging the token row's chain in an out-withdrawal to carry the victim's leg is refused by the same pin.
    let mut tk2 = tk.clone();
    let m = tk2.rows.len();
    tk2.rows[m - 1].h = blake2b(&[&tk2.rows[m - 2].h[..], &victim.pos.s.tl.bytes()].concat());
    let mut st2 = st;
    st2.arg = tk2.arg();
    st2.outs = own.pos.s.take_outs(&tk2, T0, own.pos.value as i64).expect("outputs");
    st2.position = own.pos.s.bound_by(st2.kind, SIDE_A, T0, &st2.stater_key).hash();
    let fund = w.coin(&w.a);
    let forged = tkb::token_take_state(&w.lib, &own.pos, &w.script("KpfBiStateTokenWithdraw"), &st2, &tk2.said(), w.payer(&w.a, &fund)).expect("built");
    assert!(!w.takes(&forged), "a forged token-row chain in an out-withdrawal is refused");
    let _ = victim;
    println!("the out path: the vault note is the position's own leg, and a forged token row is refused");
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

// ------------------------------------------------------------------ the rules again, from the scripts, in 128 bits

const NM: i128 = 20_000_000;
const PM: i128 = 10_000_000;
const FM: i128 = 1_960_000;

/// One futures leg of `n` units at the scale 1 and the price `x`; `raw` the side's coins after its gain, `pot` both
/// margins; `tu` units of its tokens of which `cnt(i)` count; the rates.
#[derive(Clone, Copy, Debug)]
struct Small {
    n: i128,
    x: i128,
    sc: i128,
    raw: i128,
    pot: i128,
    tu: i128,
    tp: i128,
    tsc: i128,
    hc: i128,
    mmr: i128,
    g: i128,
    liq: i128,
}

fn up(w: i128, r: i128) -> i128 {
    (w * r + 9_999).div_euclid(10_000)
}

impl Small {
    fn w(&self, u: i128) -> i128 {
        u * self.x / self.sc
    }
    fn all(&self) -> i128 {
        self.w(self.n)
    }
    fn cnt(&self, i: i128) -> i128 {
        i * self.tp / self.tsc * self.hc / 10_000
    }
    fn mine(&self) -> i128 {
        self.raw.clamp(0, self.pot)
    }
    fn stands(&self) -> i128 {
        self.mine() + self.cnt(self.tu) + self.raw.min(0)
    }
    fn below(&self) -> bool {
        self.stands() < up(self.all(), self.mmr - self.g)
    }
    fn whole_fee(&self) -> i128 {
        self.all() * self.liq / 10_000
    }
    fn fee(&self, w: i128) -> i128 {
        (w * self.liq / 10_000).max(FM).min(self.whole_fee())
    }
    fn restores(&self, u: i128) -> bool {
        self.stands() - self.fee(self.w(u)) >= up(self.all() - self.w(u), self.mmr + self.g)
    }
    /// The least units that count `need`, 0 where nothing is needed.
    fn units(&self, need: i128) -> i128 {
        if need <= 0 {
            return 0;
        }
        let (mut lo, mut hi) = (0, self.tu + 1);
        while hi - lo > 1 {
            let m = (lo + hi) / 2;
            if self.cnt(m) >= need { hi = m } else { lo = m }
        }
        hi
    }
    fn unit_small(&self) -> bool {
        self.cnt(1) <= self.all() * self.g / 10_000
    }
    /// KpfBiAnswerCloseToken's refusal of a whole.
    fn refused(&self) -> bool {
        let wd = self.w(self.n - 1);
        if wd <= 0 || self.whole_fee() <= FM || self.raw > self.pot {
            return false;
        }
        let need = self.fee(wd) - self.raw;
        let pays = need <= 0 || (self.cnt(self.tu - 1) >= need && self.unit_small() && self.pot - self.mine() - NM >= up(self.all(), self.mmr - self.g));
        pays && self.restores(self.n - 1)
    }
    /// Whether the end of a whole has an entry to pay: KpfBiAnswerCloseToken's `ne`.
    fn pays_one(&self) -> bool {
        let has = self.mine() + self.cnt(self.tu);
        let fc = self.whole_fee().min(has).min(self.mine());
        let (mut a, mut b) = (self.mine() - fc, self.pot - self.mine());
        if a < PM { b += a; a = 0 }
        if b < PM { a += b; b = 0 }
        a >= PM || b >= PM || fc >= PM
    }
    /// Whether the step of `u` is taken where it is stated and RIGHT at its end.
    fn step(&self, u: i128) -> bool {
        if u < 1 || u >= self.n || !self.below() || !self.restores(u) || self.restores(u - 1) {
            return false;
        }
        let f1 = self.fee(self.w(u));
        let v = self.units(f1 - self.raw);
        let ok = if v == 0 { self.pot - self.raw >= 0 } else { v < self.tu && self.unit_small() && self.pot - self.raw.max(0) - NM >= 0 };
        // A24G-2 (decision 425): the two margins after the step are a payment's least together, else the step is refused.
        let (a, b, _, _) = self.after(u);
        ok && a + b >= PM
    }
    /// The coins after a step: the side's, the other's, and what the other's key is paid.
    fn after(&self, u: i128) -> (i128, i128, i128, i128) {
        let (n, w) = (self.all(), self.w(u));
        let f1 = self.fee(w);
        let v = self.units(f1 - self.raw);
        let (s, o, fc) = if v > 0 { (0, self.pot - self.raw.max(0) - NM, self.raw.max(0)) } else { (self.raw - f1, self.pot - self.raw, f1) };
        let k = n / 2_147_483_648 + 1;
        let nk = n / k;
        let mk = ((n - w + k - 1) / k).min(nk);
        let mut f = (o - (o * mk + nk - 1) / nk).min(s + o - NM);
        if f + fc < PM { f = -fc }
        (s, o - f, f + fc, v)
    }
}

/// Every small position of the grid that is below its line: a whole or a step is RIGHT; a refused whole has a step; the
/// builders' model says the same of the whole and of the least cut.
#[test]
#[allow(non_snake_case)]
fn auditA24G_no_gap_exhaustive() {
    let w = world();
    let base = deposit_of(&w, SIDE_A, 10 * KAS, 10 * KAS, KEEP).pos.s;
    let (mut seen, mut steps, mut refused, mut dead, mut dust, mut dust_pos) = (0u64, 0u64, 0u64, 0u64, 0u64, 0u64);
    for (mmr, g, liq) in [(500i128, 50i128, 50i128), (300, 100, 399), (300, 100, 400), (300, 100, 401), (100, 10, 300)] {
        for n in 2..=6i128 {
            for x in [40_000_000i128, 98_000_001, 1_000_000_007] {
                let q = Small { n, x, sc: 1, raw: 0, pot: 0, tu: 1, tp: 0, tsc: 1, hc: 10_000 - (liq + 2 * g).max(3_000), mmr, g, liq };
                let (nn, line) = (q.all(), up(q.all(), mmr - g));
                let small = nn * g / 10_000;
                for tu in [1i128, 2, 3, 40] {
                    // (The count of a unit about its largest, and about what makes the line.)
                    for unit in [0, 1, small - 1, small, small + 1, line / tu, (line + FM) / tu + 1, 2 * line / tu] {
                        let tp = (unit * 10_000 + q.hc - 1) / q.hc;
                        let t = Small { tu, tp, ..q };
                        let c = t.cnt(tu);
                        for st in [line - 1, line - 2, line / 2, up(n * x - (n - 1) * x, mmr + g) + t.fee((n - 1) * x), up(x, mmr + g) + t.fee((n - 1) * x) - 1, 0, -1] {
                            let raw = st - c;
                            let d = if raw < 0 { (-raw + n - 1) / n } else { 0 };
                            let am = raw + n * d;
                            for o in [0i128, 1, NM - 1, NM, NM + 1, NM + PM - 1, line + NM - 1, line + NM, line + NM + 1, 5 * line] {
                                let pot = o + raw.max(0);
                                if pot < am { continue }
                                let s = Small { raw, pot, ..t };
                                if !s.below() { continue }
                                seen += 1;
                                let us: Vec<i128> = (1..n).filter(|u| s.step(*u)).collect();
                                steps += u64::from(!us.is_empty());
                                refused += u64::from(s.refused());
                                // A refused whole must leave a floor-valid step, else the side can be ended by nobody. A
                                // position of a pot below a payment's least is dust no valid op reaches (a match and a
                                // step both leave at least that): it is counted apart and never asserted a gap.
                                if s.refused() && us.is_empty() {
                                    assert!(s.pot < PM, "a reachable whole refused and no step (a gap): {s:?}");
                                    dust_pos += 1;
                                }
                                if us.is_empty() && !s.pays_one() { dead += 1; assert!(s.pot < PM + NM, "{s:?}") }
                                if let Some(u) = us.first() {
                                    let (a, b, _, v) = s.after(*u);
                                    assert!(a >= 0 && b >= 0, "{s:?}");
                                    dust += u64::from(v > 0 && a + b < PM);
                                }
                                // The builders' model, of the same numbers.
                                if seen % 7 != 0 { continue }
                                let t2 = kpf_protocol::cross::XTerms { mmr_bps: mmr as i64, g_bps: g as i64, liq_fee_bps: liq as i64, ..base.x.t };
                                let leg = XLeg { scale: 1, price_max: 100_000_000_000_000, size: n as i64, dir: 1, entry: (x + d) as i64, ..base.x.legs[0] };
                                let bx = Bilateral { t: t2, legs: vec![leg], a_margin: am as i64, b_margin: (pot - am) as i64, ..base.x.clone() };
                                let tl = TokenLeg { scale: 1, cap: tp.max(1) as i64, amount: tu as i64, h: (10_000 - s.hc) as i64, ..base.tl };
                                let Ok(m) = TokenPosition::of(bx, tl) else { continue };
                                let rows = m.trace_at(&[x as i64], tp as i64, T0);
                                assert_eq!(m.whole_refused(SIDE_A, &rows), Some(s.refused()), "{s:?}");
                                let least = (1..n).find(|u| s.restores(*u)).map(|u| u as i64);
                                assert_eq!(m.least_step(SIDE_A, 1, &rows), least, "{s:?}");
                                assert_eq!(m.step(SIDE_A, 1, &[x as i64], tp as i64, T0, pot as i64 + VAULT_VALUE).is_ok(), least.is_some_and(|u| s.step(u as i128)), "{s:?}");
                            }
                        }
                    }
                }
            }
        }
    }
    println!("{seen} below their line: {steps} with a step, {refused} wholes refused, {dead} with no step and a whole that pays no entry, {dust} steps that leave a pot below 0.1 KAS, {dust_pos} refused-whole dust positions below a payment (unreachable)");
}

// ------------------------------------------------------------------ finding 2

/// A24G-2 closed: a step that would thin the pot below a payment's least is refused, so the side it would strand is not
/// left unendable. The under-line side is liquidated whole instead (no gap), and a healthy step still passes.
#[test]
#[allow(non_snake_case)]
fn auditA24G_2_a_step_that_thins_the_pot_is_refused() {
    let w = world();
    // The thin position of the hole: A below its line on a pot of 0.26 KAS. A step that pays tokens would leave 0.06 KAS,
    // which no end can pay. The builder refuses it, naming the floor; step_outs returns none.
    let d = deposit_of(&w, SIDE_A, KAS / 100, KAS / 4, KEEP);
    let held = d.pos.value as i64;
    let e = d.pos.s.step(SIDE_A, 1, &[999_000_000], 4_300_000, T0, held).expect_err("the thinning step is refused");
    println!("the builder refuses the thinning step: {e}");
    // No gap: the same under-line side is liquidated whole instead, which pays the pot (0.26 KAS) as one entry. The
    // whole's end is RIGHT and taken.
    let (st2, tk2, e2) = d.pos.s.liq(SIDE_A, &[999_000_000], 4_300_000, T0, held).expect("the whole liquidation");
    w.ok("the whole of the thin position", &state(&w, &d.pos, &st2, &tk2, e2.u));
    assert!(whole_end(&w, d.pos.id, &d.pos.s.bound_by(st2.kind, SIDE_A, T0, &st2.stater_key), &st2, &tk2)[1], "the whole's end is RIGHT");
    // The control: a step on a healthy pot still passes and leaves the margins at a payment's least together.
    let h = deposit_of(&w, SIDE_A, 10 * KAS, 10 * KAS, KEEP);
    let (after, ..) = stepped(&w, &h.pos, SIDE_A, 900_000_000, 5_000_000, T0);
    assert!((after.s.pot() as i128) >= PM, "a healthy step leaves the pot at a payment's least");
    println!("the whole liquidates the thin side; a healthy step keeps the pot >= 0.1 KAS");
}

// ------------------------------------------------------------------ the walk

struct Rng(u64);
impl Rng {
    fn below(&mut self, n: u64) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0 % n
    }
    fn range(&mut self, a: i64, b: i64) -> i64 {
        a + self.below((b - a + 1) as u64) as i64
    }
}

/// The side `side` of the position in the numbers of the rules above, at `x` and `p`.
fn small_of(q: &TokenPosition, side: i64, x: i64, p: i64) -> Small {
    let (l, t) = (&q.x.legs[0], &q.x.t);
    let (n, sc) = (l.size as i128, l.scale as i128);
    let gain = n * x as i128 / sc - n * l.entry as i128 / sc;
    let raw = if side == SIDE_A { q.x.a_margin as i128 + gain } else { q.x.b_margin as i128 - gain };
    let own = side == q.tl.side;
    Small { n, x: x as i128, sc, raw, pot: (q.x.a_margin + q.x.b_margin) as i128, tu: if own { q.tl.amount as i128 } else { 0 }, tp: p.min(q.tl.cap) as i128, tsc: q.tl.scale as i128, hc: 10_000 - q.tl.h as i128, mmr: t.mmr_bps as i128, g: t.g_bps as i128, liq: t.liq_fee_bps as i128 }
}

/// Random lives of a token position. `A24G_WALKS` of them (24).
#[test]
#[allow(non_snake_case)]
fn auditA24G_walk() {
    let mut w = world();
    let people: Vec<Keypair> = (30..36).map(kp).collect();
    for k in &people {
        w.keys.add_keypair(*k);
    }
    let walks = std::env::var("A24G_WALKS").ok().and_then(|v| v.parse().ok()).unwrap_or(24u64);
    let mut did: BTreeMap<&str, u32> = BTreeMap::new();
    for walk in 0..walks {
        let mut r = Rng(0x9e37_79b9_7f4a_7c15 ^ (walk + 1).wrapping_mul(0x1234_5678_9abc_def1));
        let side0 = r.range(1, 2);
        let (m1, m2) = (r.range(5, 12) * KAS, r.range(5, 12) * KAS);
        let d = deposit_of(&w, side0, m1, m2, KEEP);
        let (mut pos, mut vault, mut custody) = (d.pos.clone(), d.vault.clone(), d.custody.clone());
        // What the walk counts by itself: the margins, the units of the leg, the notes of parts that wait, what each key had.
        let mut coins = [m1 as i128, m2 as i128];
        let mut leg = KEEP as i128;
        let mut waits: Vec<OLive<PartNoteLive>> = vec![];
        let mut had: BTreeMap<[u8; 32], i128> = BTreeMap::new();
        let mut owed: BTreeMap<[u8; 32], i128> = BTreeMap::new();
        let mut fx = P10;
        let mut n_key = 0;
        let mut round = 0;
        let now = |q: &OLive<TokenPosition>| q.s.x.a_cooldown.max(q.s.x.b_cooldown).max(q.s.x.cooldown).max(q.daa as i64 - 100) / 100 * 100 + 100;
        let end = loop {
            round += 1;
            fx = (fx as i128 * r.range(930, 1_070) as i128 / 1_000) as i64 + r.range(0, 9);
            let p = r.range(1_000_000, CAP);
            let t = now(&pos);
            let last = round > 14;
            // Whoever is below its line is stepped or ended.
            let mut ended = None;
            for side in [SIDE_A, SIDE_B] {
                let s = small_of(&pos.s, side, fx, p);
                if !s.below() || s.raw > s.pot { continue }
                let u = (1..=62).fold((0i128, s.n), |(lo, hi), _| { let m = (lo + hi) / 2; if hi - lo <= 1 { (lo, hi) } else if s.restores(m) { (lo, m) } else { (m, hi) } }).1;
                let mine = u < s.n && s.step(u);
                assert!(mine || !s.refused() || s.pot < PM, "a whole refused and no step: {s:?}");
                let theirs = pos.s.step(side, 1, &[fx], p, t, pos.value as i64);
                assert_eq!(mine, theirs.is_ok(), "{s:?} {:?}", theirs.err());
                if !mine { ended = Some((KIND_POSITION_LIQUIDATE, side)); break }
                let (_, _, _, v) = s.after(u);
                let (next, note, st, _, _, sa) = {
                    // (`stepped` states by a key of the world: here by whoever holds the side.)
                    let (st, tk) = theirs.unwrap();
                    let who = *people.iter().chain([&w.a, &w.b]).find(|k| xk(k) == st.stater_key).expect("a key");
                    let f = vec![KeyUtxo { daa: t as u64, ..w.coin(&who)[0].clone() }];
                    let sg = w.ok("a step", &tkb::token_take_state(&w.lib, &pos, &w.script("KpfBiStateTokenWithdraw"), &st, &tk.said(), w.payer(&who, &f)).expect("built"));
                    let sa = applied_at(&w, &sg, &st, t as u64 + 10);
                    let (after, note) = pos.s.step_after(&tk, t).expect("after");
                    let note = note.map(|n| find(&w, &sa, &n.hash(), n, t as u64 + 700));
                    (nth(&sa, 0, after, t as u64 + 700), note, st, tk, sg, sa)
                };
                assert_eq!(sa.tx.outputs[0].script_public_key, hash_spk(&w.lib, &next.s.hash()));
                // (The margins are the builder's; the walk checks that no coin is made or lost against the chain. The hand
                // model's own `after` differs by the rounding of `f` up to a sompi, so the split alone is not asserted here.)
                let paid = paid_to(&sa, &st.stater_key) as i128 - st.bond as i128;
                coins = [next.s.x.a_margin as i128, next.s.x.b_margin as i128];
                assert_eq!(s.pot, coins[0] + coins[1] + paid + if v > 0 { NM } else { 0 }, "no coin made or lost: {s:?}");
                assert_eq!(note.is_some(), v > 0);
                leg -= v;
                if let Some(n) = note {
                    assert_eq!((n.s.v as i128, n.s.to, n.value as i128), (v, st.stater_key, NM));
                    *owed.entry(n.s.to).or_default() += v;
                    waits.push(n);
                    *did.entry("steps in tokens").or_default() += 1;
                } else {
                    *did.entry("steps in coins").or_default() += 1;
                }
                pos = next;
                break;
            }
            if ended.is_some() { break ended.unwrap() }
            assert_eq!([pos.s.x.a_margin as i128, pos.s.x.b_margin as i128, pos.s.tl.amount as i128], [coins[0], coins[1], leg]);
            assert_eq!(pos.value as i128, coins[0] + coins[1] + VAULT_VALUE as i128);
            assert_eq!(vault.s.amount as i128, leg + waits.iter().map(|n| n.s.v as i128).sum::<i128>(), "the vault holds the leg's units and those its notes ask");
            if last { break (KIND_POSITION_CLOSE, r.range(1, 2)) }
            let t = now(&pos);
            match r.below(5) {
                0 if !waits.is_empty() => {
                    let n = waits.remove(0);
                    let (v2, c2, sg) = part_paid(&w, &vault, &custody, &n, t as u64);
                    assert_eq!(sg.tx.outputs.iter().filter(|o| o.covenant.is_some_and(|c| c.covenant_id == Hash::from_bytes(TOKEN_ID))).count(), 2);
                    *had.entry(n.s.to).or_default() += n.s.v as i128;
                    (vault, custody) = (v2, c2);
                    *did.entry("parts paid").or_default() += 1;
                }
                1 => {
                    let (side, x) = (r.range(1, 2), r.range(2, 40) * KAS / 10);
                    let f = vec![KeyUtxo { daa: t as u64, ..w.coin(&w.f)[0].clone() }];
                    let (b, y) = tkb::token_add(&w.lib, &pos, &w.script("KpfBiDeposit"), side, x, w.payer(&w.f, &f)).expect("coins added");
                    let sg = w.ok("coins added", &b);
                    pos = nth(&sg, 0, y, t as u64 + 10);
                    coins[side as usize - 1] += x as i128;
                    *did.entry("additions").or_default() += 1;
                }
                2 => {
                    let side = r.range(1, 2);
                    let most = pos.s.take_max(side, &[fx], p, t, 0, 0, false);
                    if (most as i128) < PM { continue }
                    let x = r.range(PM as i64, most);
                    let Ok((st, tk)) = pos.s.take(side, x, &[fx], p, t, pos.value as i64, 0, 0, false) else { continue };
                    let s = small_of(&pos.s, side, fx, p);
                    assert!(s.mine() - x as i128 >= 0, "coins of its own alone");
                    let who = *people.iter().chain([&w.a, &w.b]).find(|k| xk(k) == st.stater_key).expect("a key");
                    let f = w.coin(&who);
                    let sg = w.ok("a withdrawal", &tkb::token_take_state(&w.lib, &pos, &w.script("KpfBiStateTokenWithdraw"), &st, &tk.said(), w.payer(&who, &f)).expect("built"));
                    let sa = applied_at(&w, &sg, &st, t as u64 + 10);
                    let Some(TakeAfter::Token(next)) = pos.s.bound_by(st.kind, side, t, &st.stater_key).take_after(&tk, t) else { panic!("goes on") };
                    assert_eq!(sa.tx.outputs[0].script_public_key, hash_spk(&w.lib, &next.hash()));
                    assert_eq!(paid_to(&sa, &st.stater_key) - st.bond, x);
                    let mine = s.raw - x as i128;
                    let other = s.pot - s.raw;
                    coins = if side == SIDE_A { [mine, other] } else { [other, mine] };
                    pos = nth(&sa, 0, next, t as u64 + 700);
                    *did.entry("withdrawals").or_default() += 1;
                }
                3 => {
                    let side = r.range(1, 2);
                    let to = xk(&people[n_key % people.len()]);
                    n_key += 1;
                    if to == pos.s.x.a_key || to == pos.s.x.b_key { continue }
                    let f = vec![KeyUtxo { daa: t as u64, ..w.coin(&w.f)[0].clone() }];
                    let (b, y) = tkb::token_hand_over(&w.lib, &pos, &w.script("KpfBiHandOver"), side, to, 0, w.payer(&w.f, &f)).expect("a hand-over");
                    let sg = w.ok("a hand-over", &b);
                    pos = nth(&sg, 0, y, t as u64 + 10);
                    *did.entry("hand-overs").or_default() += 1;
                }
                _ => {}
            }
        };
        // The end, its price the walk's last; then every note paid in order.
        let t = now(&pos);
        let (kind, side) = end;
        let mut p = r.range(1_000_000, CAP);
        let mut got = None;
        for _ in 0..40 {
            let x = if kind == KIND_POSITION_LIQUIDATE { pos.s.liq(side, &[fx], p, t, pos.value as i64) } else { pos.s.close(side, &[fx], p, t, pos.value as i64).or_else(|_| pos.s.close(3 - side, &[fx], p, t, pos.value as i64)) };
            if let Ok(x) = x { got = Some(x); break }
            p = r.range(1_000_000, CAP);
        }
        let Some((st, tk, e)) = got else { *did.entry("no end at the last price").or_default() += 1; continue };
        let who = *people.iter().chain([&w.a, &w.b]).find(|k| xk(k) == st.stater_key).expect("a key");
        let f = w.coin(&who);
        let sg = w.ok("the end", &tkb::token_state(&w.lib, &pos, &w.script("KpfBiStateToken"), &st, &tk.said(), e.u, w.payer(&who, &f)).expect("built"));
        let sa = applied_at(&w, &sg, &st, t as u64 + 10);
        let on = pos.s.bound_by(st.kind, tk.side, t, &st.stater_key);
        let (ka, kb) = (pos.s.x.a_key, pos.s.x.b_key);
        // The units by the rule: the least that count what the token side owes beyond its coins.
        let s = small_of(&pos.s, pos.s.tl.side, fx, p);
        let fee = if kind == KIND_POSITION_LIQUIDATE { s_fee(&small_of(&pos.s, side, fx, p)) } else { 0 };
        let fee_due = if side == pos.s.tl.side { fee } else { 0 };
        let need = (-s.raw).max(0) + (fee_due - s.mine()).max(0);
        assert_eq!(e.u as i128, s.units(need).min(leg), "the units owed: {s:?}");
        // (What is below 0.1 KAS, the coins of a fee, is paid to no output: it is the apply's sender's, as the script says.)
        let lost = coins[0] + coins[1] - ((paid_to(&sa, &ka) + paid_to(&sa, &kb)) as i128 - st.bond as i128);
        assert!((0..PM).contains(&lost) && (lost == 0 || lost == fee.min(small_of(&pos.s, side, fx, p).mine())), "every coin of the pot to the two keys but a fee below 0.1 KAS: {lost}");
        while !waits.is_empty() {
            let n = waits.remove(0);
            let (v2, c2, _) = part_paid(&w, &vault, &custody, &n, t as u64);
            *had.entry(n.s.to).or_default() += n.s.v as i128;
            (vault, custody) = (v2, c2);
        }
        let d2 = Dep { pos: pos.clone(), vault, custody, sg: sa.clone() };
        let (states, _) = vault_paid(&w, &d2, &sa, &on, e.u);
        for x in &states {
            *had.entry(x.owner).or_default() += x.amount as i128;
        }
        let (own, oth) = if pos.s.tl.side == SIDE_A { (ka, kb) } else { (kb, ka) };
        *owed.entry(oth).or_default() += e.u as i128;
        *owed.entry(own).or_default() += leg - e.u as i128;
        owed.retain(|_, v| *v != 0);
        assert_eq!(had, owed, "each key has the units it was owed");
        assert_eq!(had.values().sum::<i128>(), KEEP as i128);
        *did.entry(if kind == KIND_POSITION_LIQUIDATE { "wholes" } else { "closes" }).or_default() += 1;
    }
    println!("{walks} walks: {did:?}");
}

/// The fee of a whole: the rate, or what the side has.
fn s_fee(s: &Small) -> i128 {
    s.whole_fee().min(s.mine() + s.cnt(s.tu))
}
