//! Token collateral on the form of both margins in the position, step T1 (docs/DESIGN-TOKEN-LIVE.md, 3, 6, 8 and "As
//! built, T1"), at the engine (`kpf_protocol::verify`), the reference KCC-20's own script running as in
//! `auditT2_vault.rs`. Every transaction is the tool's builders', or the model's arithmetic where a test forges what no
//! builder writes.
//!
//! P183-T, the paper's example: A long 10 at 10 against B (100 KAS of notional), margins 10 and 10 KAS, and 100 of A's
//! tokens added at a cap of 0.5 KAS a token with a haircut of 30 % (TK 35 KAS).
//!
//! - `the_deposit_and_its_refusals`: V born, one output under it, the tokens owned by it, the leg last, the mark, VL; refused
//!   without either key, a cap of 0 or above a million KAS, a haircut below 150 bp or at 10,000, another program (a byte
//!   of the template), a second token leg, the flag of a holding fee, a second output under V; the model's thresholds.
//! - `built_scripts_refuse_a_token_position`: `KpfBiState` (every form it can be shown), `KpfBiAnswerClose`,
//!   `KpfBiAnswerWithdraw`, `KpfBiAnswerPrice` and `KpfStmtAnswerRow` (the token row) refuse it either way;
//!   `KpfBiDeposit` takes it (coins added), `KpfBiCloseBoth` takes it with both keys (the tool refuses it).
//! - `the_ends_of_3_2`: each row of the paper's table stated by the tool, point 0 answered RIGHT (the other verdict
//!   refused), applied, the vault note paid in one or two outputs: the fee, R, the units and what goes back, to the
//!   sompi and the unit; the thresholds of liquidation with and without the token.
//! - `a_sompi_or_a_unit_off`: the units one more and one less, A's and B's dues a sompi off: each answered WRONG.
//! - `price_points`: a futures price, the token's price and the token row answered by `KpfBiAnswerPriceToken`; the cap
//!   clamping a pumped price; a price above the cap WRONG.
//! - `a_member_reads_a_disputed_token_price`: the statement's own transaction read as a member reads it (its legs held to
//!   the position it spent, the token's mark), the token row's market the token's; the dispute's hint and legs.
//! - `a_price_of_zero`: right by construction in a close by either side's key (every unit to the other side where the
//!   token side states it, none where the other side does, all back where nothing is owed); in a liquidation judged by
//!   the citation, WRONG against a citation of more.
//! - `the_vault_note_paid`: one output and two, to another key or a unit off refused, the vault ended.
//! - `no_coin_leaves_on_the_token`: `KpfBiStateToken` takes no withdrawal (kind 2) and no end that cuts; the model's
//!   coins never more than the pot over random books.
//! - `random_books`: 4,000 random token positions: every coin and unit accounted, R paid where the token counts it.
//! - `an_exit_of_a_token_position`: a stranger's close through A's ticket, the vault note before the fee, RIGHT and
//!   applied; where A has no coin due to pay the fee, refused by the tool and WRONG forged.
//! - `sizes_and_masses`: the five scripts' bytes and the deepest stack each asked; the masses of each transaction.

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
use kpf_protocol::thin::{Out, Outs, Pointed, PosWithdraw, Statement, KIND_POSITION_CLOSE, KIND_POSITION_LIQUIDATE, KIND_POSITION_WITHDRAW};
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
        // (Every other part of its source refuses what this one takes: docs/DESIGN-SPLIT.md, decision 267.)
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

/// `b`, an answer RIGHT, told and spent a DAA below `RIGHT_AGE` (decision 352 of docs/DESIGN-STAKE-CAP.md).
fn younger(b: &OBuilt) -> OBuilt {
    let mut c = b.clone();
    let age = kpf_protocol::thin::RIGHT_AGE - 1;
    assert_eq!(c.tx.inputs[0].sequence, age as u64 + 1, "the builder sends the least age");
    let kpf_protocol::oracle_build::OPlan::Contract { args, .. } = &mut c.plans[1] else { panic!("input 1 is a script") };
    args[1] = kpf_protocol::tx::Arg::V(silverscript_abi::ArtifactValue::Bytes(kpf_protocol::state::sm8(age).to_vec()));
    c.tx.inputs[0].sequence = age as u64;
    c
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
    assert!(!right || !w.takes(&younger(&ba)), "RIGHT before RIGHT_AGE is refused");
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

/// The deposit: V born (output 2's id, the leg's), one output under it, the tokens owned by it at output 3, the leg last
/// in the root, the mark, the position holding VL more and counting a leg more; then each refusal.
#[test]
fn the_deposit_and_its_refusals() {
    let w = world();
    let d = deposit(&w, 10 * KAS, 10 * KAS, 100);
    let vid = d.sg.tx.outputs[2].covenant.expect("the vault is under an id").covenant_id;
    assert_eq!(d.pos.s.tl.vault, vid.as_bytes(), "the leg names the vault born");
    assert_eq!(d.sg.tx.outputs.iter().filter(|o| o.covenant.is_some_and(|c| c.covenant_id == vid)).count(), 1, "one output under V");
    assert_eq!(d.custody.s, TokenState::covid(100, vid, ext()), "the tokens owned by V");
    assert_eq!(d.sg.tx.outputs[3].script_public_key, d.custody.s.spk());
    assert_eq!(d.pos.value as i64, 20 * KAS + VAULT_VALUE, "the position holds VL more");
    assert_eq!(d.pos.s.count(), 2, "a leg more counted");
    assert_eq!(d.pos.s.legs_root(), blake2b(&[&d.pos.s.x.legs_root()[..], &d.pos.s.tl.bytes()].concat()), "the token leg last");
    assert_eq!(d.pos.s.fixed_hash(), blake2b(&[&[8u8][..], &35i64.to_le_bytes(), &d.pos.s.terms(), &[0x20], &d.pos.s.legs_root()].concat()), "the mark");
    assert_eq!(d.pos.s.tl.tk_at(CAP), 35 * KAS, "TK 35 KAS at the cap");
    assert_eq!(d.vault.s.hash(), VaultLive { rid: w.oid.as_bytes(), token: token(), amount: 100 }.hash());
    println!("a deposit: {} bytes, storage mass {}, compute {}", d.sg.mass.size, d.sg.mass.storage, d.sg.mass.compute);

    // The forgeries: each shown to the script as given.
    let pos = pos183(&w, 10 * KAS, 10 * KAS);
    let x = &pos.s;
    let mine = tokens_of(xk(&w.a), 150, w.k());
    let fw = w.coin(&w.f);
    let coin = fw[0].outpoint;
    let script = w.script("KpfBiDepositToken");
    let forge = |tl: TokenLeg, signers: [[u8; 32]; 2], tok: TokenOf, states: Option<Vec<TokenState>>, on: Option<(&OLive<TokenPosition>,)>| -> bool {
        let vault = VaultLive { rid: w.oid.as_bytes(), token: token(), amount: tl.amount };
        let born = kaspa_consensus_core::tx::TransactionOutput { value: VAULT_VALUE as u64, script_public_key: hash_spk(&w.lib, &vault.hash()), covenant: None };
        let vid = kaspa_consensus_core::hashing::covenant_id::covenant_id(coin, std::iter::once((2u32, &born)));
        let tl = TokenLeg { vault: vid.as_bytes(), ..tl };
        let states = states.unwrap_or_else(|| vec![TokenState::covid(tl.amount, vid, ext()), TokenState::p2pk(150 - tl.amount, xk(&w.a), ext())]);
        let b = match on {
            None => {
                let next = TokenPosition { x: Bilateral { cooldown: 6_100, ..x.clone() }, tl, sids: NO_SIDS };
                tkb::token_deposit_as(&w.lib, &pos, x.hash(), (x.terms(), x.legs_root(), x.moving()), &script, &mine, &tl, &tok, &vault, &states, next.hash(), pos.value + VAULT_VALUE as u64, 3, signers, w.payer(&w.f, &fw))
            }
            Some((t,)) => {
                let next = TokenPosition { x: t.s.x.clone(), tl, sids: NO_SIDS };
                tkb::token_deposit_as(&w.lib, t, t.s.hash(), (t.s.terms(), t.s.legs_root(), t.s.moving()), &script, &mine, &tl, &tok, &vault, &states, next.hash(), t.value + VAULT_VALUE as u64, 3, signers, w.payer(&w.f, &fw))
            }
        }
        .expect("built");
        w.takes(&b)
    };
    let good = token_leg(&token(), x.legs[0].committee, SIDE_A, 100, TSC, CAP, H, [0; 32]);
    let both = [xk(&w.a), xk(&w.b)];
    assert!(forge(good, both, token(), None, None), "the forger's honest deposit is taken");
    assert!(!forge(good, [xk(&w.a), xk(&w.c)], token(), None, None), "refused without B's key");
    assert!(!forge(good, [xk(&w.c), xk(&w.b)], token(), None, None), "refused without A's key");
    assert!(!forge(TokenLeg { cap: 0, ..good }, both, token(), None, None), "a cap of 0 refused");
    assert!(!forge(TokenLeg { cap: CAP_MAX + 1, ..good }, both, token(), None, None), "a cap above a million KAS refused");
    assert!(!forge(TokenLeg { h: 149, ..good }, both, token(), None, None), "a haircut below the liquidation rate and twice g (150 bp) refused");
    assert!(forge(TokenLeg { h: 150, ..good }, both, token(), None, None), "a haircut of 150 bp taken");
    assert!(!forge(TokenLeg { h: 10_000, ..good }, both, token(), None, None), "a haircut of the whole refused");
    let mut tpl = token().tpl;
    tpl[0] ^= 1;
    let other = TokenOf { tpl, ..token() };
    assert!(!forge(TokenLeg { market: other.market(), ..good }, both, other, None, None), "another program (a byte of the template) refused");
    assert!(!forge(TokenLeg { side: 3, ..good }, both, token(), None, None), "a direction of no side refused");
    // (A second output under V: the vault's tokens written under... the id the script recomputes is of one output.)
    let vault = VaultLive { rid: w.oid.as_bytes(), token: token(), amount: 100 };
    let born = kaspa_consensus_core::tx::TransactionOutput { value: VAULT_VALUE as u64, script_public_key: hash_spk(&w.lib, &vault.hash()), covenant: None };
    let vid = kaspa_consensus_core::hashing::covenant_id::covenant_id(coin, std::iter::once((2u32, &born)));
    assert!(!forge(good, both, token(), Some(vec![TokenState { borrow: 1, ..TokenState::covid(100, vid, ext()) }, TokenState::p2pk(50, xk(&w.a), ext())]), None), "the vault's tokens with borrowing on refused");
    // A second token leg: a token position's fixed part opens to no deposit.
    assert!(!forge(good, both, token(), None, Some((&d.pos,))), "a second token leg refused");
    // The flag of a holding fee: the model's refusal (a fee position's legs are 129 bytes, which the deposit's root
    // does not open as shown here).
    let flagged = Bilateral { count: x.count + 2 * MARK, ..x.clone() };
    assert!(TokenPosition::of(flagged, good).is_err(), "the model refuses the fee flag");
    // The model's thresholds of the leg.
    assert!(good.refusal(&terms()).is_none());
    assert!(TokenLeg { amount: 0, ..good }.refusal(&terms()).is_some(), "an amount of 0");
    assert!(TokenLeg { amount: i64::MAX, ..good }.refusal(&terms()).is_some(), "a worth past MARGIN_MAX");
}

/// The built scripts refuse a token position (2.5, S8): `KpfBiState` whatever form it is shown, the built answers of an
/// end and of a price on its hash, and `KpfStmtAnswerRow` on the token row. An addition (`KpfBiDeposit`) takes it, and
/// so does `KpfBiCloseBoth` with both keys, which the tool refuses.
#[test]
fn built_scripts_refuse_a_token_position() {
    let w = world();
    let d = deposit(&w, 10 * KAS, 10 * KAS, 100);
    let pos = &d.pos;
    let x = &pos.s;
    let held = pos.value as i64;
    // A close by A at 8.5, as the token script states it.
    let (st_tok, tk, e) = x.close(SIDE_A, &[850_000_000], CAP, T0, held).expect("the model's close");
    assert!(w.takes(&state(&w, pos, &st_tok, &tk, e.u)), "KpfBiStateToken takes it");
    // KpfBiState: the 122-byte form, the 266-byte form, the mark after the root (a suffix), the mark before the terms.
    // The statement shown it is one KpfBiState would take but for its form: a close by A paying B, no vault note, its
    // bond KpfBiState's, binding the token position. The same close of the plain position is taken.
    let on = x.bound_by(KIND_POSITION_CLOSE, SIDE_A, T0, &xk(&w.a));
    let plain_outs = Outs::of(&[Out { key: true, to: xk(&w.b), value: 20 * KAS }]).unwrap();
    let st_plain = Statement { position: on.hash(), outs: plain_outs, bond: two_bond(x.x.a_margin, x.x.b_margin, x.x.counter_margin_of(SIDE_A), x.x.bond_bps), ..st_tok };
    let plain = pos183(&w, 10 * KAS, 10 * KAS);
    let (pst, ptk, _) = plain.s.leave(SIDE_A, &[1_000_000_000], T0, plain.value as i64).expect("a close of the plain position");
    let fc = w.coin(&w.a);
    assert!(w.takes(&tb::bilateral_state(&w.lib, &plain, &w.script("KpfBiState"), &pst, &ptk.said(), w.payer(&w.a, &fc)).unwrap()), "KpfBiState takes a close of the plain position");
    let st = st_plain;
    let tl = x.tl.bytes();
    let forms: Vec<Vec<u8>> = vec![
        [x.terms(), x.legs_root().to_vec()].concat(),
        x.form(),
        [x.terms(), x.legs_root().to_vec(), vec![8], 35i64.to_le_bytes().to_vec()].concat(),
        [vec![8], 35i64.to_le_bytes().to_vec(), x.terms(), x.legs_root().to_vec()].concat(),
        [x.terms(), x.x.legs_root().to_vec()].concat(),
        [x.terms(), blake2b(&[&x.x.legs_root()[..], &tl].concat()).to_vec()].concat(),
    ];
    for f in forms {
        let fc = w.coin(&w.a);
        let b = tkb::built_state_on(&w.lib, pos, &w.script("KpfBiState"), &st, &tk.said(), f.clone(), w.payer(&w.a, &fc)).expect("built");
        assert!(!w.takes(&b), "KpfBiState refuses a token position shown a form of {} bytes", f.len());
    }
    let st = st_tok;
    // The built answers: shown the position as Bilateral has one (its legs without the token leg, or with it as a
    // futures leg's 111 bytes), their position hash is not the statement's, either verdict.
    let sg = w.ok("a close stated", &state(&w, pos, &st, &tk, e.u));
    let q0 = disputed(&w, &sg, &st, 0);
    let on = x.bound_by(st.kind, tk.side, st.t0, &st.stater_key);
    let mut as_bilateral = vec![Bilateral { count: on.count(), ..on.x.clone() }];
    let mut with_leg = on.x.clone();
    with_leg.legs.push(XLeg { size: 100, dir: LONG, entry: CAP, ..x.tl.as_xleg() });
    with_leg.count = 2;
    as_bilateral.push(with_leg);
    for b in &as_bilateral {
        for (name, close) in [("KpfBiAnswerClose", true), ("KpfBiAnswerWithdraw", false)] {
            for right in [true, false] {
                let fc = w.coin(&w.f);
                let built = tb::bilateral_answer_by(&w.lib, &q0, b, &tk, &w.script(name), close, xk(&w.f), w.payer(&w.f, &fc), right).expect("built");
                assert!(!w.takes(&built), "{name} refuses a token position's end, verdict {right}");
            }
        }
    }
    // KpfBiAnswerPrice of the futures price, and KpfStmtAnswerRow of the token row (its leg 144 bytes: no 111 opens it).
    let q2 = disputed(&w, &sg, &st, 2);
    let cited = w.cited_of(w.market.id(), 850_000_000);
    for b in &as_bilateral {
        for force in [Some(true), Some(false)] {
            let fc = w.coin(&w.f);
            if let Ok((built, _)) = tb::bilateral_answer_price(&w.lib, &q2, b, &tk, &w.script("KpfBiAnswerPrice"), (&w.script("KpfPriceCite"), &cited), xk(&w.f), w.payer(&w.f, &fc), force) {
                assert!(!w.takes(&built), "KpfBiAnswerPrice refuses a token position's price");
            }
        }
    }
    let q3 = disputed(&w, &sg, &st, 3);
    for right in [Some(true), Some(false)] {
        let fc = w.coin(&w.f);
        let (built, _) = tb::bilateral_answer_row(&w.lib, &q3, &tk, 3, &x.x.legs_root(), &x.tl.as_xleg(), &w.script("KpfStmtAnswerRow"), xk(&w.f), w.payer(&w.f, &fc), right).expect("built");
        assert!(!w.takes(&built), "KpfStmtAnswerRow cannot open the token row");
    }
    // An addition takes it: coins added to A's margin, the cheaper way for A to close (7).
    let fa = w.coin(&w.a);
    let (b, next) = tkb::token_add(&w.lib, pos, &w.script("KpfBiDeposit"), SIDE_A, 5 * KAS, w.payer(&w.a, &fa)).expect("an addition");
    let sa = w.ok("coins added to a token position", &b);
    assert_eq!(next.x.a_margin, 15 * KAS);
    assert_eq!(sa.tx.outputs[0].script_public_key, hash_spk(&w.lib, &next.hash()), "the position goes on, its token leg kept");
    // KpfBiCloseBoth takes it with both keys: the vault would be unpaid for good, so the tool refuses it.
    let fb = w.coin(&w.f);
    let b = tkb::built_close_both_on(&w.lib, pos, &w.script("KpfBiCloseBoth"), 10 * KAS, 10 * KAS + VAULT_VALUE, w.payer(&w.f, &fb)).expect("built");
    assert!(w.takes(&b), "KpfBiCloseBoth takes a token position with both keys (the tool refuses it)");
}

/// The paper's table (3.2): the futures price, the token's price, the kind (3 by B, 4 by A); then TK, the fee, R, the
/// units to B and back to A, as the paper writes them (KAS and units).
const TABLE: [(i64, i64, i64, f64, f64, f64, i64, i64); 5] = [
    (850_000_000, 50_000_000, KIND_POSITION_CLOSE, 35.0, 0.0, 5.0, 15, 85),
    (600_000_000, 50_000_000, KIND_POSITION_CLOSE, 35.0, 0.0, 30.0, 86, 14),
    (570_000_000, 50_000_000, KIND_POSITION_LIQUIDATE, 35.0, 0.285, 33.285, 96, 4),
    (565_000_000, 50_000_000, KIND_POSITION_LIQUIDATE, 35.0, 0.2825, 33.7825, 97, 3),
    (500_000_000, 50_000_000, KIND_POSITION_LIQUIDATE, 35.0, 0.25, 40.25, 100, 0),
];

/// Each row of 3.2 stated by the tool on P183-T, its point 0 RIGHT, applied, its vault note paid: B is paid the pot in
/// coins and the units in tokens, A has the rest of its tokens back.
#[test]
fn the_ends_of_3_2() {
    let w = world();
    // (The paper's row at 7.1 with the token at 0.3 is a step since docs/DESIGN-H3-H4.md, 3.3: the whole is refused there.)
    let d = deposit(&w, 10 * KAS, 10 * KAS, 100);
    assert!(d.pos.s.whole_refused(SIDE_A, &d.pos.s.trace_at(&[710_000_000], 30_000_000, T0)) == Some(true) && d.pos.s.step(SIDE_A, 1, &[710_000_000], 30_000_000, T0, d.pos.value as i64).is_ok());
    for (fx, p, kind, tk_kas, fee, r, u, back) in TABLE {
        let d = deposit(&w, 10 * KAS, 10 * KAS, 100);
        let pos = &d.pos;
        let held = pos.value as i64;
        let (st, tk, e) = if kind == KIND_POSITION_CLOSE { pos.s.close(SIDE_A, &[fx], p, T0, held) } else { pos.s.liq(SIDE_A, &[fx], p, T0, held) }.unwrap_or_else(|x| panic!("the row at {fx}: {x}"));
        assert_eq!((k4(e.tk), k4(e.fee), k4(e.r), e.u, 100 - e.u), (tk_kas, fee, r, u, back), "the paper's row at {fx}");
        assert_eq!((e.pay_a, e.pay_b, e.fee_coins), (0, 20 * KAS, 0), "B is paid the pot in coins; the fee is owed in tokens");
        let sg = w.ok("an end stated", &state(&w, pos, &st, &tk, e.u));
        assert!(end_answered(&w, pos, &sg, &st, &tk), "the end at {fx} is RIGHT");
        let sa = applied(&w, &sg, &st);
        assert_eq!(paid_to(&sa, &xk(&w.b)), 20 * KAS + if kind == KIND_POSITION_LIQUIDATE { st.bond } else { 0 }, "B is paid the pot (and its bond where it stated)");
        let on = pos.s.bound_by(kind, SIDE_A, T0, &st.stater_key);
        let (states, sp) = vault_paid(&w, &d, &sa, &on, e.u);
        let to_b: i64 = states.iter().filter(|s| s.owner == xk(&w.b)).map(|s| s.amount).sum();
        let to_a: i64 = states.iter().filter(|s| s.owner == xk(&w.a)).map(|s| s.amount).sum();
        assert_eq!((to_b, to_a), (u, back), "the units to B and back to A at {fx}");
        assert_eq!(sp.tx.outputs.iter().filter(|o| o.covenant.is_some_and(|c| c.covenant_id.as_bytes() == TOKEN_ID)).count(), if u == 0 || back == 0 { 1 } else { 2 }, "one output where either is nothing");
        println!("at {fx}, token {p}: TK {}, fee {}, R {}, {} units to B, {} back to A; the statement {} bytes, the apply {} bytes, storage {}", e.tk, e.fee, e.r, e.u, 100 - e.u, sg.mass.size, sa.mass.size, sa.mass.storage);
    }
    // The thresholds (3.2): A is liquidated below 9.4241 without its tokens, below 5.7592 with TK 35, below 7.2251 at a
    // token price of 0.3 (TK 21).
    let d = deposit(&w, 10 * KAS, 10 * KAS, 100);
    let held = d.pos.value as i64;
    for (fx, p, liq) in [(576_000_000, CAP, false), (575_000_000, CAP, true), (723_000_000, 30_000_000, false), (722_000_000, 30_000_000, true)] {
        // (By a step or whole: docs/DESIGN-H3-H4.md, 3.)
        assert_eq!(d.pos.s.liq_or_step(SIDE_A, &[fx], p, T0, held).is_ok_and(|x| x.is_some()), liq, "a liquidation at {fx}, token {p}");
    }
    let plain = pos183(&w, 10 * KAS, 10 * KAS);
    assert!(plain.s.liq(SIDE_A, &[942_000_000], T0, plain.value as i64).is_err() && plain.s.below_line(SIDE_A, plain.s.trace_at(&[942_000_000], T0).last().unwrap()), "without tokens A is below its line at 9.42 (a step, not built on a token position)");
}

/// The end at 5.7 forged: the units one more and one less, A's and B's dues a sompi off: each stated, its point 0 WRONG.
#[test]
fn a_sompi_or_a_unit_off() {
    let w = world();
    let d = deposit(&w, 10 * KAS, 10 * KAS, 100);
    let pos = &d.pos;
    let held = pos.value as i64;
    let (st, tk, e) = pos.s.close(SIDE_A, &[600_000_000], CAP, T0, held).unwrap();
    let on = pos.s.bound_by(st.kind, SIDE_A, T0, &st.stater_key);
    let forged = |u: i64, pay_b: i64| -> (Statement, i64) {
        let outs = Outs::with_notes(&[(Out { key: true, to: xk(&w.b), value: pay_b }, false), (Out { key: false, to: on.vault_note(u).hash(), value: VAULT_VALUE }, true)]).unwrap();
        (Statement { outs, ..st }, u)
    };
    for (what, (s, u)) in [("the units one more", forged(e.u + 1, e.pay_b)), ("the units one less", forged(e.u - 1, e.pay_b)), ("B's due a sompi less", forged(e.u, e.pay_b - 1))] {
        let sg = w.ok(what, &state(&w, pos, &s, &tk, u));
        assert!(!end_answered(&w, pos, &sg, &s, &tk), "{what}: WRONG");
    }
    // A's due a sompi: an entry for A where it has nothing (below a payment) is refused by the state script itself.
    let (s, u) = (Statement { outs: Outs::with_notes(&[(Out { key: true, to: xk(&w.a), value: 1 }, false), (Out { key: true, to: xk(&w.b), value: e.pay_b - 1 }, false), (Out { key: false, to: on.vault_note(e.u).hash(), value: VAULT_VALUE }, true)]).unwrap(), ..st }, e.u);
    assert!(!w.takes(&state(&w, pos, &s, &tk, u)), "an entry below 0.1 KAS is refused when stated");
}

/// The price points of a close at 8.5 (token 0.5): the futures price (point 2) and the token's (point 4) by a citation,
/// the token row (point 3) with none, each RIGHT; a token price above the cap WRONG at its row; a pumped market (1.0)
/// clamped to the cap: the statement of 0.5 RIGHT, and the end counts the cap.
#[test]
fn price_points() {
    let w = world();
    let d = deposit(&w, 10 * KAS, 10 * KAS, 100);
    let pos = &d.pos;
    let held = pos.value as i64;
    let tm = token().market();
    for (what, tok_market, tok_stated) in [("at 0.5", 50_000_000, 50_000_000), ("a pump to 1.0 clamped", 100_000_000, 50_000_000)] {
        let (st, tk, e) = pos.s.close(SIDE_A, &[850_000_000], tok_stated, T0, held).unwrap();
        assert_eq!(e.tk, 35 * KAS, "{what}: TK at the cap at most");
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
            assert!(!w.takes(&younger(&b)), "{what}: point {point} RIGHT before RIGHT_AGE is refused");
            let (b, _) = ans(Some(false));
            assert!(!w.takes(&b), "{what}: point {point}: WRONG refused");
        }
    }
    // A token price above the cap: its row WRONG (the model's statement refuses to make it; forged here).
    let (st, tk, e) = pos.s.close(SIDE_A, &[850_000_000], CAP, T0, held).unwrap();
    let mut rows = tk.rows.clone();
    let n = rows.len();
    rows[n - 1].a = CAP + 1;
    let tk2 = PosWithdraw { rows, ..tk.clone() };
    let st2 = Statement { arg: tk2.arg(), ..st };
    let sg = w.ok("a close stating a token price above the cap", &state(&w, pos, &st2, &tk2, e.u));
    let on = pos.s.bound_by(st.kind, SIDE_A, T0, &st.stater_key);
    let q = disputed(&w, &sg, &st2, 3);
    let fc = w.coin(&w.f);
    let (b, right) = tkb::token_answer_point(&w.lib, &q, &on, &tk2, &w.script("KpfBiAnswerPriceToken"), None, xk(&w.f), w.payer(&w.f, &fc), None).expect("an answer");
    assert!(!right, "a token row above the cap is WRONG");
    w.ok("the token row answered WRONG", &b);
}

/// What a member reads of a disputed token price (form P, docs/RESEARCH-COMMITTEE-ONCHAIN.md 9; docs/DESIGN-TOKEN-LIVE.md,
/// "As built, the loop's token duties"): the statement's own `KpfBiStateToken` transaction shows the position it spent
/// (`post::states_shown`), the legs its payload carries are that position's (`Shown::holds`, the token's mark), and the
/// token row's price (point 2n + 2) is of the token's own market and the position's committee; the dispute's hint and
/// legs name the same; legs forged (another token market) are not held.
#[test]
fn a_member_reads_a_disputed_token_price() {
    use kpf_protocol::post;
    let w = world();
    let d = deposit(&w, 10 * KAS, 10 * KAS, 100);
    let pos = &d.pos;
    let (st, tk, e) = pos.s.close(SIDE_A, &[850_000_000], 40_000_000, T0, pos.value as i64).unwrap();
    let sg = w.ok("a close", &state(&w, pos, &st, &tk, e.u));
    let shown = post::states_shown(&sg.tx).pop().expect("the statement's own transaction is read");
    assert_eq!((shown.script, shown.fixed, shown.root), ("KpfBiStateToken", pos.s.fixed_hash(), pos.s.legs_root()));
    let legs = post::legs_in(&sg.tx.payload).expect("the statement carries the legs");
    assert!(shown.holds(&legs), "the legs are the position's, the token leg last");
    let n = pos.s.x.legs.len();
    assert_eq!(legs.market_of(n), Some((pos.s.tl.committee, token().market())), "the token row's price is the token's market's");
    assert_eq!(legs.market_of(0), Some((w.market.committee_id, w.market.id())), "a futures row's, the leg's");
    // The dispute of the token's price, its hint and the legs in its payload.
    let point = 2 * (n as i64 + 1);
    let live = nth(&sg, 0, st, LANDED);
    let ask = post::Ask { committee: pos.s.tl.committee, market: token().market(), t0: T0 };
    let hint = post::dispute_payload(&ask, &tkb::legs_token(&pos.s));
    let fd = w.coin(&w.c);
    let (bp, _) = tb::bilateral_point_asking(&w.lib, &live, &[], &w.script("KpfStmtDisputePoint"), xk(&w.c), point, &hint, w.payer(&w.c, &fd)).expect("a dispute");
    let ds = w.ok("the token's price disputed", &bp);
    let dd = post::disputes_in(&ds.tx).pop().expect("a dispute is read");
    assert!(dd.asks_price() && dd.point == Some(point) && dd.t0 == T0, "{dd:?}");
    assert_eq!(post::ask_of(&ds.tx), Some(ask));
    let dl = post::legs_in(&ds.tx.payload).expect("the legs after the hint");
    assert!(shown.holds(&dl) && dl.market_of(n) == Some((pos.s.tl.committee, token().market())));
    // Legs forged: the token leg of another market is not the position's.
    let mut forged = legs.clone();
    forged.legs[n][1] ^= 1;
    assert!(!shown.holds(&forged), "another token market's legs are not held");
}

/// A price of 0 (2.3): in a close by either side's key, right with no citation; by the token side, every unit owed to
/// the other side; by the other side, none (it gives up its claim); nothing owed, all back. In a liquidation, judged by
/// the citation: WRONG against a citation of more.
#[test]
fn a_price_of_zero() {
    let w = world();
    let price0 = |d: &Dep, side_states: i64, fx: i64, want_u: i64, want_right_end: bool| {
        let pos = &d.pos;
        let held = pos.value as i64;
        let key = if side_states == SIDE_A { xk(&w.a) } else { xk(&w.b) };
        let (st, tk, e) = pos.s.end_by(KIND_POSITION_CLOSE, side_states, &[fx], 0, T0, held, key, None).expect("a close at 0");
        assert_eq!(e.u, want_u, "the units at a price of 0");
        let sg = w.ok("a close at 0", &state(&w, pos, &st, &tk, e.u));
        assert_eq!(end_answered(&w, pos, &sg, &st, &tk), want_right_end);
        let on = pos.s.bound_by(st.kind, side_states, T0, &st.stater_key);
        let q = disputed(&w, &sg, &st, 4);
        let fc = w.coin(&w.f);
        let (b, right) = tkb::token_answer_point(&w.lib, &q, &on, &tk, &w.script("KpfBiAnswerPriceToken"), None, xk(&w.f), w.payer(&w.f, &fc), None).expect("an answer");
        assert!(right, "a price of 0 in a close by a side's key is right with no citation");
        w.ok("price 0 answered RIGHT", &b);
        let (b, _) = tkb::token_answer_point(&w.lib, &q, &on, &tk, &w.script("KpfBiAnswerPriceToken"), None, xk(&w.f), w.payer(&w.f, &fc), Some(false)).expect("an answer");
        assert!(!w.takes(&b), "and never WRONG");
        e
    };
    // A, the token side, closes at 0 at 6.0, owing 30 KAS: every unit to B, though A stands only by its token.
    let e = price0(&deposit(&w, 10 * KAS, 10 * KAS, 100), SIDE_A, 600_000_000, 100, true);
    assert_eq!(k4(e.r), 30.0);
    // B closes at 0 at 6.0 (A below its line without its token): B gives up the units.
    let e = price0(&deposit(&w, 10 * KAS, 10 * KAS, 100), SIDE_B, 600_000_000, 0, true);
    assert_eq!(e.r, 0, "the other side's close at 0 asks no unit");
    // A closes at 0 owing nothing (at 10.5): all back.
    let e = price0(&deposit(&w, 10 * KAS, 10 * KAS, 100), SIDE_A, 1_050_000_000, 0, true);
    assert_eq!((e.r, e.u), (0, 0));
    // A liquidation at 0 by B: judged by the citation (0.5): WRONG.
    let d = deposit(&w, 10 * KAS, 10 * KAS, 100);
    let pos = &d.pos;
    let held = pos.value as i64;
    let (st, tk, e) = pos.s.liq(SIDE_A, &[600_000_000], 0, T0, held).expect("the model's liquidation at a token price of 0");
    assert_eq!(e.u, 100, "every unit to B");
    let sg = w.ok("a liquidation at 0", &state(&w, pos, &st, &tk, e.u));
    let on = pos.s.bound_by(st.kind, SIDE_A, T0, &st.stater_key);
    let q = disputed(&w, &sg, &st, 4);
    let cited = w.cited_of(token().market(), CAP);
    let fc = w.coin(&w.f);
    let (b, right) = tkb::token_answer_point(&w.lib, &q, &on, &tk, &w.script("KpfBiAnswerPriceToken"), Some((&w.script("KpfPriceCite"), &cited)), xk(&w.f), w.payer(&w.f, &fc), None).expect("an answer");
    assert!(!right, "a liquidation's token price of 0 against a citation of 0.5 is WRONG");
    w.ok("price 0 of a liquidation answered WRONG", &b);
    let (b, _) = tkb::token_answer_point(&w.lib, &q, &on, &tk, &w.script("KpfBiAnswerPriceToken"), None, xk(&w.f), w.payer(&w.f, &fc), Some(true)).expect("an answer");
    assert!(!w.takes(&b), "and not right without a citation");
}

/// The vault note paid: the row at 8.5 (two outputs: 15 to B, 85 to A) and at 5.0 (one: all to B); paid to another key,
/// or a unit off, refused; the vault ended.
#[test]
fn the_vault_note_paid() {
    let w = world();
    let d = deposit(&w, 10 * KAS, 10 * KAS, 100);
    let held = d.pos.value as i64;
    let (st, tk, e) = d.pos.s.close(SIDE_A, &[850_000_000], CAP, T0, held).unwrap();
    let sg = w.ok("a close", &state(&w, &d.pos, &st, &tk, e.u));
    let sa = applied(&w, &sg, &st);
    let on = d.pos.s.bound_by(st.kind, SIDE_A, T0, &st.stater_key);
    let note = on.vault_note(e.u);
    let live = find(&w, &sa, &note.hash(), note, 7_200);
    let f = w.coin(&w.c);
    let (honest, _) = tkb::token_pay_vault(&w.lib, &d.vault, &live, &d.custody, &w.script("KpfBiPayVaultNote"), w.payer(&w.c, &f)).expect("built");
    assert!(w.takes(&honest), "the honest payment");
    // Forgeries of what is shown: the note said as another (another key, a unit off), its object the honest one.
    for (what, n) in [("to C", VaultNoteLive { to: xk(&w.c), ..note }), ("a unit more", VaultNoteLive { u: note.u + 1, ..note }), ("the owner C", VaultNoteLive { owner: xk(&w.c), ..note })] {
        let shown = OLive { s: n, ..live.clone() };
        let (mut b, _) = tkb::token_pay_vault(&w.lib, &d.vault, &shown, &d.custody, &w.script("KpfBiPayVaultNote"), w.payer(&w.c, &f)).expect("built");
        b.entries[2] = honest.entries[2].clone();
        assert!(!w.takes(&b), "a vault note said {what} is refused");
    }
    // Forgeries of what is paid: the units to another key, a unit more or less, the rest to another key.
    for (what, at, s) in [
        ("the units to C", 0, TokenState::p2pk(15, xk(&w.c), ext())),
        ("a unit more to B", 0, TokenState::p2pk(16, xk(&w.b), ext())),
        ("a unit less to B", 0, TokenState::p2pk(14, xk(&w.b), ext())),
        ("the rest to C", 2, TokenState::p2pk(85, xk(&w.c), ext())),
    ] {
        let mut t = honest.clone();
        t.tx.outputs[at].script_public_key = s.spk();
        assert!(!w.takes(&t), "the tokens paid {what}: refused");
    }
    let (states, _) = vault_paid(&w, &d, &sa, &on, e.u);
    assert_eq!(states, vec![TokenState::p2pk(15, xk(&w.b), ext()), TokenState::p2pk(85, xk(&w.a), ext())]);
}

/// No coin leaves on the token's value (2.1, S1): `KpfBiStateToken` takes no withdrawal and no end that cuts; and over
/// random books the coins an end pays are the pot, never more, the token side's at most its own.
#[test]
fn no_coin_leaves_on_the_token() {
    let w = world();
    let d = deposit(&w, 10 * KAS, 10 * KAS, 100);
    let held = d.pos.value as i64;
    let (st, tk, e) = d.pos.s.close(SIDE_A, &[1_050_000_000], CAP, T0, held).unwrap();
    assert!(w.takes(&state(&w, &d.pos, &st, &tk, e.u)), "the close is taken");
    let st2 = Statement { kind: KIND_POSITION_WITHDRAW, ..st };
    assert!(!w.takes(&state(&w, &d.pos, &st2, &tk, e.u)), "a withdrawal (kind 2) is refused: no coin leaves against the token");
    let tk3 = PosWithdraw::of_cut(SIDE_A, 0, tk.rows.clone(), 1, SC, SC);
    let st3 = Statement { kind: KIND_POSITION_LIQUIDATE, arg: tk3.arg(), stater_key: xk(&w.b), ..st };
    assert!(!w.takes(&state(&w, &d.pos, &st3, &tk3, e.u)), "a step (an end that cuts) is refused");
}

/// 4,000 random token positions (the model, `token_model.rs`'s ask): every coin and every unit accounted, R paid in
/// units where the token counts it, and no coin to the token side beyond its own margin and gain.
#[test]
fn random_books() {
    let w = world();
    let mut s: u64 = 0x9e37_79b9_7f4a_7c15;
    let mut rnd = |m: u64| {
        s ^= s << 13;
        s ^= s >> 7;
        s ^= s << 17;
        s % m
    };
    let base = deposit(&w, 10 * KAS, 10 * KAS, 100).pos.s;
    let (mut ends, mut gaps) = (0, 0);
    for _ in 0..4_000 {
        let am = (1 + rnd(40)) as i64 * KAS / 2;
        let bm = (1 + rnd(40)) as i64 * KAS / 2;
        let amount = 1 + rnd(1_000) as i64;
        let cap = (1 + rnd(100)) as i64 * 1_000_000;
        let h = 150 + rnd(9_000) as i64;
        let side = 1 + rnd(2) as i64;
        let tl = TokenLeg { amount, cap, h, side, ..base.tl };
        let x = Bilateral { a_margin: am, b_margin: bm, ..base.x.clone() };
        let pos = TokenPosition { x, tl, sids: NO_SIDS };
        let held = pos.pot() + VAULT_VALUE;
        let fx = 400_000_000 + rnd(1_200_000_000) as i64;
        let p = rnd(cap as u64 + 1) as i64;
        for (kind, by) in [(KIND_POSITION_CLOSE, SIDE_A), (KIND_POSITION_CLOSE, SIDE_B), (KIND_POSITION_LIQUIDATE, SIDE_A), (KIND_POSITION_LIQUIDATE, SIDE_B)] {
            let r = if kind == KIND_POSITION_CLOSE { pos.close(by, &[fx], p, T0, held) } else { pos.liq(by, &[fx], p, T0, held) };
            let Ok((_, _, e)) = r else { continue };
            ends += 1;
            let pot = pos.pot();
            assert_eq!(e.pay_a + e.pay_b + if e.fee_coins >= PAY_MIN { e.fee_coins } else { 0 } + e.to_applier, pot, "every coin accounted");
            assert!(e.u >= 0 && e.u <= amount, "the units within the amount");
            assert!(e.u == amount || tl.counts(e.u, tl.p_star(p)) >= e.r, "R paid where the units count it");
            assert!(e.u == 0 || tl.counts(e.u - 1, tl.p_star(p)) < e.r, "the least units");
            gaps += (e.u == amount && tl.counts(amount, tl.p_star(p)) < e.r) as i32;
            let gain = worth(10 * SC, fx, SC) - worth(10 * SC, P10, SC);
            let token_due = if tl.side == SIDE_A { e.pay_a } else { e.pay_b };
            let own = if tl.side == SIDE_A { am + gain } else { bm - gain };
            assert!(token_due <= own.max(0) + PAY_MIN, "no coin to the token side beyond its margin and gain (a due below a payment moves to it)");
        }
    }
    println!("{ends} ends of 16,000 tried, {gaps} beyond all the units (the other side's gap)");
    assert!(ends > 2_000);
}

/// An exit (5; docs/DESIGN-EXIT-ONE.md): A's ticket, a stop at 9.6 on leg 1, placed on the token position, fires at 9.5:
/// C, a stranger, closes A's side through it, the vault note the entry before the note's fee; its end RIGHT (the other
/// verdict refused); applied, C is paid the fee out of A's coin due, and the ticket is written again. At 8.5 A has no coin
/// due to pay the fee from: the tool refuses the exit, and a forged one is answered WRONG.
#[test]
fn an_exit_of_a_token_position() {
    use kpf_protocol::exit::{self, ExitNote};
    let w = world();
    let d = deposit(&w, 10 * KAS, 10 * KAS, 100);
    let pos = &d.pos;
    let x = &pos.s.x;
    let fee = 20_000_000;
    let note = ExitNote { hu: exit::hu_183(x, SIDE_A).unwrap(), key: xk(&w.a), side: SIDE_A, lo: 960_000_000, hi: 0, after: 0, expiry: 0, fee, k: 1, keep_lo: 0, keep_hi: 0 };
    let value = exit::TICKET_VALUE_DEFAULT;
    note.check(value).expect("a ticket");
    let anchor: thb::Anchor = OLive { s: (), value: KAS as u64, id: Some(w.oid), op: op(w.k()), daa: 6_000 };
    let fa = w.coin(&w.a);
    let b = tb::bilateral_offer_place_as(&w.lib, &anchor, &w.script("KpfOfferPlaceBilateral"), &note.offer(), value as u64, w.payer(&w.a, &fa)).expect("a placement");
    let sp = w.ok("A's ticket placed", &b);
    let ticket = find(&w, &sp, &note.hash(), note, 6_200);
    let fc = w.coin(&w.c);
    let (b, st, tk, e) = tkb::token_exit(&w.lib, pos, &ticket, &w.script("KpfBiStateToken"), SIDE_A, &[950_000_000], CAP, T0, xk(&w.c), w.payer(&w.c, &fc)).expect("an exit");
    assert_eq!((e.pay_a, e.pay_b, e.u), (5 * KAS - fee, 15 * KAS, 0), "A's due less the fee, B's, no unit owed");
    let o = st.outs.list();
    assert!(st.outs.is_note(o.len() - 2) && o[o.len() - 1].to == xk(&w.c) && o[o.len() - 1].value == fee, "the vault note, then the fee to the stater");
    let sg = w.ok("C's exit of A's side", &b);
    assert_eq!(sg.tx.outputs[2].script_public_key, hash_spk(&w.lib, &note.hash()), "the ticket written again");
    assert!(end_answered(&w, pos, &sg, &st, &tk), "the exit's end is RIGHT");
    let sa = applied(&w, &sg, &st);
    assert_eq!(paid_to(&sa, &xk(&w.c)), fee + st.bond, "C is paid the fee and its bond");
    assert_eq!(paid_to(&sa, &xk(&w.a)), 5 * KAS - fee, "A its due less the fee");
    // At 8.5: A owes 5 KAS beyond its coins, so no coin due pays the fee.
    let fc = w.coin(&w.c);
    assert!(tkb::token_exit(&w.lib, pos, &ticket, &w.script("KpfBiStateToken"), SIDE_A, &[850_000_000], CAP, T0, xk(&w.c), w.payer(&w.c, &fc)).is_err(), "the tool refuses an exit whose fee A's due cannot pay");
    let rows = pos.s.trace_at(&[850_000_000], CAP, T0);
    let tk2 = PosWithdraw { side: SIDE_A, amount: 0, rows, skip: 0, leave: None };
    let outs = Outs::with_notes(&[(Out { key: true, to: xk(&w.b), value: 20 * KAS - fee }, false), (Out { key: false, to: pos.s.vault_note(15).hash(), value: VAULT_VALUE }, true), (Out { key: true, to: xk(&w.c), value: fee }, false)]).unwrap();
    let st2 = Statement { position: pos.s.hash(), dispute_period: x.dispute_period, max_delay: x.t.late_daa, kind: KIND_POSITION_CLOSE, t0: T0, arg: tk2.arg(), outs, bond: pos.s.bond_of(SIDE_A), stater_key: xk(&w.c), held: pos.value as i64 };
    let fc = w.coin(&w.c);
    let sg2 = w.ok("a forged exit at 8.5", &tkb::token_state_exit(&w.lib, pos, &ticket, &w.script("KpfBiStateToken"), &st2, &tk2.said(), 15, w.payer(&w.c, &fc)).unwrap());
    assert!(!end_answered(&w, pos, &sg2, &st2, &tk2), "its end is WRONG: the fee is paid out of no coin due");
}

/// The five scripts' bytes, the deepest stack each asked over a full cycle, and the masses: the deposit, the end's
/// statement, its apply, the answers, the payment.
#[test]
fn sizes_and_masses() {
    let w = world();
    let sizes = [("KpfBiDepositToken", 1_160), ("KpfBiStateToken", 1_828), ("KpfBiAnswerCloseToken", 3_329), ("KpfBiAnswerPriceToken", 1_610), ("KpfBiPayVaultWhole", 810)];
    assert_eq!(sizes.len(), kpf_protocol::token_artifacts::TOKEN.len() + 1);
    let total: usize = sizes.iter().map(|(n, len)| {
        assert_eq!(kpf_protocol::split::most_len(n), *len, "{n}'s size as pinned");
        *len
    }).sum();
    println!("the five: {total} bytes (the paper: 11,790 by its reading, 19,098 at four times)");
    let d = deposit(&w, 10 * KAS, 10 * KAS, 100);
    let held = d.pos.value as i64;
    let (st, tk, e) = d.pos.s.liq(SIDE_A, &[570_000_000], CAP, T0, held).unwrap();
    let sg = w.ok("a liquidation", &state(&w, &d.pos, &st, &tk, e.u));
    assert!(end_answered(&w, &d.pos, &sg, &st, &tk));
    let on = d.pos.s.bound_by(st.kind, SIDE_A, T0, &st.stater_key);
    for (point, cite) in [(2, Some(w.cited_of(w.market.id(), 570_000_000))), (4, Some(w.cited_of(token().market(), CAP))), (3, None)] {
        let q = disputed(&w, &sg, &st, point);
        let fc = w.coin(&w.f);
        let s = w.script("KpfPriceCite");
        let (b, right) = tkb::token_answer_point(&w.lib, &q, &on, &tk, &w.script("KpfBiAnswerPriceToken"), cite.as_ref().map(|c| (&s, c)), xk(&w.f), w.payer(&w.f, &fc), None).unwrap();
        assert!(right);
        let sp = w.ok("a point answered", &b);
        println!("point {point} answered: {} bytes", sp.mass.size);
    }
    let sa = applied(&w, &sg, &st);
    let (_, sp) = vault_paid(&w, &d, &sa, &on, e.u);
    for (what, s) in [("the deposit", &d.sg), ("the statement", &sg), ("the apply", &sa), ("the payment", &sp)] {
        println!("{what}: {} bytes, compute {}, storage {}, transient {}", s.mass.size, s.mass.compute, s.mass.storage, s.mass.transient);
        assert!(s.mass.storage < 500_000 && s.mass.compute < 500_000, "{what} fits a block");
    }
    let most = w.most.borrow();
    for n in kpf_protocol::token_artifacts::TOKEN {
        println!("{n}: the deepest stack {:?} of 244", most.get(n));
        assert!(most.get(n).is_some_and(|d| *d <= BUDGET), "{n} measured within the budget");
    }
}
