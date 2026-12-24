//! Review A24B (24 December 2026): the positions of 183 bytes with both margins in them, at the script engine
//! (`kpf_protocol::verify`). Findings: docs/audit/REVIEW-A24B-positions.md. A test named `a24b_N_...` shows finding N as
//! the scripts are today: when it is closed the test's transaction is refused.

#![allow(dead_code)]


#![allow(dead_code)]

use std::cell::RefCell;
use std::collections::BTreeMap;

use kaspa_consensus_core::tx::{CovenantBinding, TransactionId, TransactionInput, TransactionOutpoint, TransactionOutput, UtxoEntry};
use kaspa_consensus_core::Hash;
use kpf_protocol::backed::TokenOf;
use kpf_protocol::bilateral::*;
use kpf_protocol::bilateral_build::{self as tb};
use kpf_protocol::cite;
use kpf_protocol::cmarket::CMarket;
use kpf_protocol::committee::{blake2b, sign_price, Attestation, CommitteeParams, EpochTable, Member, SignedPrice, EMPTY_TABLE};
use kpf_protocol::cross::{XLeg, SIDE_A};
use kpf_protocol::either_build as eb;
use kpf_protocol::kob::TokenState;
use kpf_protocol::oracle_build::{OBuilt, OLive, OPlan, OSigned, OWhich};
use kpf_protocol::state::sm8;
use kpf_protocol::thin::{Pointed, PosWithdraw, Statement, KIND_POSITION_WITHDRAW};
use kpf_protocol::thin_build::{self as thb, hash_spk, Cited, LibScript, Payer};
use kpf_protocol::token::*;
use kpf_protocol::token_build::{self as tkb};
use kpf_protocol::tx::{bv, iv, p2pk_spk, Arg, KeySet, KeyUtxo, MIN_FEE_RATE};
use silverscript_abi::ArtifactValue;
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

// ============================================================================ A24B-1: one output, two payments of tokens

/// A second registry of the same library.
const OID2: [u8; 32] = [0x5f; 32];

/// A's 100 tokens in a position under the registry `oid`, closed by A at the entry (no unit owed) and applied: the vault,
/// its tokens and the vault note that gives all 100 back to A, all standing for anyone to pay.
fn closed_with_note(w: &W, oid: Hash) -> (Dep, OLive<VaultNoteLive>) {
    let mut pos = pos183(w, 10 * KAS, 10 * KAS);
    pos.id = Some(oid);
    let mine = tokens_of(xk(&w.a), 150, w.k());
    let fw = w.coin(&w.f);
    let (b, d) = tkb::token_deposit(&w.lib, &pos, &w.script("KpfBiDepositToken"), &mine, SIDE_A, 100, TSC, CAP, H, None, w.payer(&w.f, &fw)).expect("a deposit");
    let sg = w.ok("a deposit of tokens", &b);
    let d = Dep { pos: nth(&sg, 0, d.position, 6_100), vault: nth(&sg, 2, d.vault, 6_100), custody: nth(&sg, 3, d.custody, 6_100), sg };
    let fa = w.coin(&w.a);
    let (b, st, _, e) = tkb::token_close(&w.lib, &d.pos, &w.script("KpfBiStateToken"), SIDE_A, &[P10], CAP, T0, w.payer(&w.a, &fa)).expect("A's close");
    assert_eq!(e.u, 0, "A owes no unit: every token goes back to it");
    let sg = w.ok("A's close", &b);
    let sa = applied(w, &sg, &st);
    let note = d.pos.s.bound_by(st.kind, SIDE_A, T0, &st.stater_key).vault_note(0);
    let live = find(w, &sa, &note.hash(), note, 7_200);
    (d, live)
}

fn args_of(b: &mut OBuilt, i: usize) -> &mut Vec<Arg> {
    match &mut b.plans[i] {
        OPlan::Contract { args, .. } => args,
        _ => panic!("input {i} runs no script"),
    }
}
fn who3(a: i64, b: i64) -> Arg {
    bv(&[a, b, b].iter().flat_map(|x| sm8(*x)).collect::<Vec<u8>>())
}
fn plain(value: i64, key: &[u8; 32]) -> TransactionOutput {
    TransactionOutput { value: value as u64, script_public_key: p2pk_spk(key), covenant: None }
}
fn tokens_out(s: &TokenState, by: u16) -> TransactionOutput {
    TransactionOutput { value: KAS as u64, script_public_key: s.spk(), covenant: Some(CovenantBinding { authorizing_input: by, covenant_id: Hash::from_bytes(TOKEN_ID) }) }
}
/// The units of the token's outputs in `sg` that are `key`'s.
fn units_to(sg: &OSigned, key: [u8; 32]) -> i64 {
    (1..=300).map(|n| n * sg.tx.outputs.iter().filter(|o| o.script_public_key == TokenState::p2pk(n, key, ext()).spk()).count() as i64).sum()
}

/// The inputs of `b` the engine refuses.
fn refused(w: &W, b: &OBuilt) -> Vec<usize> {
    let sg = b.sign(&w.keys).expect("signed");
    let r = kpf_protocol::verify::verify(&sg.tx, &sg.entries);
    (0..sg.tx.inputs.len()).filter(|i| !r.input_ok(*i)).collect()
}

/// **A24B-1, closed (decision A24C-F3).** A's 100 tokens are owed back to it by two vault notes, one a registry. C pays
/// both in one transaction, two copies of `KpfBiPayVaultNote` beside each other, by one output. Each copy pays at its own
/// vault's place and stands alone with a coin: both refuse.
#[test]
fn a24b_1_two_vault_notes_paid_by_one_output_refused() {
    let w = world();
    let (d1, n1) = closed_with_note(&w, w.oid);
    let (d2, n2) = closed_with_note(&w, Hash::from_bytes(OID2));
    // A second copy of the script, which anybody writes with KpfLibCopy.
    let one = w.script("KpfBiPayVaultNote");
    let f = w.coin(&w.c);
    let sg = w.ok("one more copy", &tb::bilateral_lib_copy(&w.lib, &w.script("KpfLibCopy"), &one, 1, w.payer(&w.c, &f)).expect("a copy"));
    let at = |i: usize| LibScript { s: one.s, value: sg.tx.outputs[i].value, id: one.id, op: TransactionOutpoint { transaction_id: sg.tx.id(), index: i as u32 }, daa: 7_000 };
    let copies = [at(1), at(2)];
    let c = xk(&w.c);
    let (f1, f2) = (w.coin(&w.c), w.coin(&w.c));
    let (b1, _) = tkb::token_pay_vault(&w.lib, &d1.vault, &n1, &d1.custody, &copies[0], w.payer(&w.c, &f1)).expect("the first payment");
    let (b2, _) = tkb::token_pay_vault(&w.lib, &d2.vault, &n2, &d2.custody, &copies[1], w.payer(&w.c, &f2)).expect("the second payment");
    // Each alone is right, and gives A its 100.
    assert_eq!(units_to(&w.ok("the first alone", &b1), xk(&w.a)), 100);
    assert_eq!(units_to(&w.ok("the second alone", &b2), xk(&w.a)), 100);
    // Together: inputs 0 to 3 the first's vault, copy, note and tokens, 4 C's coin, 5 to 8 the second's.
    let mut b = b1.clone();
    for i in 0..4 {
        b.tx.inputs.push(b2.tx.inputs[i].clone());
        b.entries.push(b2.entries[i].clone());
        b.plans.push(b2.plans[i].clone());
        b.input_labels.push(b2.input_labels[i].clone());
    }
    let (to_a, to_c) = (TokenState::p2pk(100, xk(&w.a), ext()), TokenState::p2pk(100, c, ext()));
    let mut keep = b2.tx.outputs[1].clone();
    keep.covenant.as_mut().unwrap().authorizing_input = 6;
    b.tx.outputs = vec![tokens_out(&to_a, 3), b1.tx.outputs[1].clone(), tokens_out(&to_c, 3), plain(KAS, &c), plain(KAS, &c), plain(KAS, &c), keep];
    b.output_labels = ["A's tokens", "copy", "C's tokens", "C", "C", "change", "copy"].iter().map(|s| s.to_string()).collect();
    b.change = Some(5);
    b.created.clear();
    // The second set's places: its objects name the copy at 6, and the copy its vault at 5, note at 7, tokens at 8.
    args_of(&mut b, 5)[0] = iv(6);
    args_of(&mut b, 7)[0] = iv(6);
    let a = args_of(&mut b, 6);
    a[0] = who3(5, 7);
    a[13] = iv(8);
    // The token's program: input 3 leads and says the outputs, input 8 follows.
    args_of(&mut b, 3)[0] = Arg::V(ArtifactValue::Array(vec![to_a.value(), to_c.value()]));
    if let OPlan::Contract { entry, args, .. } = &mut b.plans[8] {
        *entry = "transfer_delegator";
        *args = vec![bv(&[])];
    }
    assert_eq!(refused(&w, &b), vec![1, 6], "both copies refuse it, and nothing else does");
}

/// A resting KOB bid of `maker` for the token: `n` units at `price` a unit, the least fill `min`, the escrow `value`.
fn bid_of(w: &W, maker: [u8; 32], price: i64, min: i64, value: i64) -> (kpf_protocol::kob::BidState, TransactionInput, UtxoEntry) {
    let t = token();
    let s = kpf_protocol::kob::BidState { maker, token_cov_id: Hash::from_bytes(t.id), token_tpl_hash: Hash::from_bytes(t.tpl), pre: t.pre, suf: t.suf, ext: ext(), scale: 1, min_fill: min, price, tip: 0, tif: 0, active_from: 0, expiry_daa: 1_000_000_000_000, refund_tip: 0, reserve: 0, delivery_carrier: 20_000_000, interval: 0, max_fill: 0, slope: 0, price_end: 0, decay_step: 1 };
    let e = UtxoEntry::new(value as u64, s.spk(), 6_000, false, Some(Hash::from_bytes([0x6b; 32])));
    (s, TransactionInput::new_with_compute_budget(op(w.k()), vec![], 0, 0), e)
}
fn bid_fill(s: &kpf_protocol::kob::BidState, n: i64, tpl_in: i64) -> OPlan {
    let base = kpf_protocol::artifacts::bid_base();
    let mut sig = silverscript_abi::encode_contract_entry_sig_script(base, "KobBid", "fill", &[ArtifactValue::Bytes(sm8(n).to_vec()), ArtifactValue::Int(tpl_in), ArtifactValue::Int(0)]).expect("a fill");
    sig.extend(kpf_protocol::tx::push_data(&s.redeem()));
    OPlan::Raw { sig }
}

/// **A24B-1, one note, closed (decision A24C-F3).** The other payment is another protocol's: A has a KOB bid resting for
/// the same token. C pays A's vault note and fills A's bid in one transaction with the 100 tokens A was owed. The bid
/// takes it; the vault note's script does not, wherever the tokens go: the bid is no plain coin.
#[test]
fn a24b_1_a_vault_note_fills_no_bid_of_its_owner() {
    let w = world();
    let (d, note) = closed_with_note(&w, w.oid);
    let c = xk(&w.c);
    let f = w.coin(&w.c);
    let (b1, _) = tkb::token_pay_vault(&w.lib, &d.vault, &note, &d.custody, &w.script("KpfBiPayVaultNote"), w.payer(&w.c, &f)).expect("the payment");
    let escrow = 100 * 40_000_000 + 20_000_000;
    let (bid, input, entry) = bid_of(&w, xk(&w.a), 40_000_000, 1, escrow);
    let mut b = b1.clone();
    b.tx.inputs.insert(4, input);
    b.entries.insert(4, entry);
    b.plans.insert(4, bid_fill(&bid, 100, 3));
    b.input_labels.insert(4, "A's bid".into());
    let to_a = TokenState::p2pk(100, xk(&w.a), ext());
    b.tx.outputs = vec![plain(KAS, &c), b1.tx.outputs[1].clone(), plain(KAS, &c), plain(KAS, &c), tokens_out(&to_a, 3)];
    b.output_labels = ["change", "copy", "C", "C", "A's tokens"].iter().map(|s| s.to_string()).collect();
    b.change = Some(0);
    b.created.clear();
    assert_eq!(refused(&w, &b), vec![1], "the vault note's copy refuses it, and the bid takes it");
    // The payment at the vault's place refuses it too, without the rule of the inputs: with the tokens there, the bid's
    // place has none and the bid refuses.
    b.tx.outputs.swap(0, 4);
    b.change = Some(4);
    assert_eq!(refused(&w, &b), vec![1, 4]);
}

// ============================================================================ A24B-2: a ticket and a token position

/// **A24B-2.** A has two legs against B and a ticket on the first (a stop at 9.6, nothing kept). On futures the ticket
/// takes that leg out and no other. A and B then add A's tokens: the side's time and birth do not move, so the ticket
/// lives. `KpfBiStateToken` takes a ticket on a position of one futures leg and the token leg alone (decision
/// A24C-F6), so C, firing it at 9.5, closes nothing; on a position of one futures leg the same ticket closes it.
#[test]
fn a24b_2_a_ticket_closes_a_token_position_of_its_one_leg_alone() {
    use kpf_protocol::exit::{self, ExitNote};
    let w = world();
    // Two legs, as a merge writes them: 10 long at 10 and 5 long at 10 in another market.
    let mut p = pos183(&w, 20 * KAS, 20 * KAS);
    let other = CMarket::testnet(w.cid.as_bytes(), [0xc7; 32]);
    let l2 = XLeg { market: other.id(), size: 5 * SC, ..p.s.legs[0] };
    p.s.legs.push(l2);
    p.s.fees = vec![None; 2];
    p.s.count = 1_002;
    p.s.check().expect("a position of two legs");
    let fee = 20_000_000;
    let note = ExitNote { hu: exit::hu_183(&p.s, SIDE_A).unwrap(), key: xk(&w.a), side: SIDE_A, lo: 960_000_000, hi: 0, after: 0, expiry: 0, fee, k: 1, keep_lo: 0, keep_hi: 0 };
    let anchor: thb::Anchor = OLive { s: (), value: KAS as u64, id: Some(w.oid), op: op(w.k()), daa: 6_000 };
    let fa = w.coin(&w.a);
    let b = tb::bilateral_offer_place_as(&w.lib, &anchor, &w.script("KpfOfferPlaceBilateral"), &note.offer(), exit::TICKET_VALUE_DEFAULT as u64, w.payer(&w.a, &fa)).expect("a placement");
    let ticket = find(&w, &w.ok("A's ticket placed before the tokens", &b), &note.hash(), note, 6_050);
    // Before the tokens: C fires it, and the leg alone leaves.
    let fc = w.coin(&w.c);
    let (b, _, tk) = tb::bilateral_ticket_out(&w.lib, &p, &ticket, &w.script("KpfBiState"), SIDE_A, &[950_000_000, P10], T0, xk(&w.c), w.payer(&w.c, &fc)).expect("the leg out");
    w.ok("on futures the ticket takes its leg out", &b);
    assert_eq!(tk.leg_out(), 1);
    // The tokens enter, both keys signing.
    let mine = tokens_of(xk(&w.a), 150, w.k());
    let fw = w.coin(&w.f);
    let (b, d) = tkb::token_deposit(&w.lib, &p, &w.script("KpfBiDepositToken"), &mine, SIDE_A, 100, TSC, CAP, H, None, w.payer(&w.f, &fw)).expect("a deposit");
    let pos = nth(&w.ok("the tokens enter", &b), 0, d.position, 6_100);
    // The same ticket: the model refuses C's close of both legs, and so does the script. The side's own close of the
    // same position, shown to be C's through the ticket, is what the script was given before.
    let fc = w.coin(&w.c);
    let why = tkb::token_exit(&w.lib, &pos, &ticket, &w.script("KpfBiStateToken"), SIDE_A, &[950_000_000, P10], CAP, T0, xk(&w.c), w.payer(&w.c, &fc)).expect_err("no exit").to_string();
    assert!(why.contains("A24B-2"), "{why}");
    let on = pos.s.bound_by(KIND_POSITION_CLOSE, SIDE_A, T0, &xk(&w.c));
    let (own, tk, _) = pos.s.close(SIDE_A, &[950_000_000, P10], CAP, T0, pos.value as i64).unwrap();
    let mut list: Vec<(Out, bool)> = own.outs.list().iter().enumerate().map(|(i, o)| (*o, own.outs.is_note(i))).collect();
    list[0].0.value -= fee;
    list.push((Out { key: true, to: xk(&w.c), value: fee }, false));
    let u = 0;
    let st = Statement { position: on.hash(), outs: Outs::with_notes(&list).unwrap(), stater_key: xk(&w.c), ..own };
    let b = tkb::token_state_exit(&w.lib, &pos, &ticket, &w.script("KpfBiStateToken"), &st, &tk.said(), u, w.payer(&w.c, &fc)).expect("built");
    assert_eq!(refused(&w, &b), vec![1], "the script refuses it");
    // One futures leg: the ticket closes it, and its end is RIGHT.
    let p = pos183(&w, 20 * KAS, 20 * KAS);
    let note = ExitNote { hu: exit::hu_183(&p.s, SIDE_A).unwrap(), ..note };
    let fa = w.coin(&w.a);
    let b = tb::bilateral_offer_place_as(&w.lib, &anchor, &w.script("KpfOfferPlaceBilateral"), &note.offer(), exit::TICKET_VALUE_DEFAULT as u64, w.payer(&w.a, &fa)).expect("a placement");
    let ticket = find(&w, &w.ok("A's ticket", &b), &note.hash(), note, 6_050);
    let mine = tokens_of(xk(&w.a), 150, w.k());
    let fw = w.coin(&w.f);
    let (b, d) = tkb::token_deposit(&w.lib, &p, &w.script("KpfBiDepositToken"), &mine, SIDE_A, 100, TSC, CAP, H, None, w.payer(&w.f, &fw)).expect("a deposit");
    let pos = nth(&w.ok("the tokens enter", &b), 0, d.position, 6_100);
    let fc = w.coin(&w.c);
    let (b, st, tk, _) = tkb::token_exit(&w.lib, &pos, &ticket, &w.script("KpfBiStateToken"), SIDE_A, &[950_000_000], CAP, T0, xk(&w.c), w.payer(&w.c, &fc)).expect("an exit");
    let sg = w.ok("the ticket closes its one leg and the tokens", &b);
    assert!(end_answered(&w, &pos, &sg, &st, &tk));
    applied(&w, &sg, &st);
}

// ============================================================================ A24B-3: a KOB bid's refund and a payment

/// **A24B-3.** KPF pays from the end of the outputs, at `outputs - 1 - 4j - i` for the object at input j; KOB's bid pays
/// its refund there too, at `outputs - 1 - self`. B is owed 10 KAS by A's close, and its KOB bid ends with a refund of
/// more. C applies the close (its object at input 1) and fills the bid (at input 4): one output of B's would answer both.
/// The apply takes no input but objects of its id, copies of the library and plain coins (decision A24C-F5): it refuses.
#[test]
fn a24b_3_a_close_and_a_bids_refund_share_no_output() {
    let w = world();
    let pos = pos183(&w, 10 * KAS, 10 * KAS);
    let fa = w.coin(&w.a);
    let (b, st, _, e) = tb::bilateral_close(&w.lib, &pos, &w.script("KpfBiState"), SIDE_A, &[P10], T0, w.payer(&w.a, &fa)).expect("A's close");
    assert_eq!((e.pay_a, e.pay_b), (10 * KAS, 10 * KAS));
    let live = nth(&w.ok("A's close", &b), 0, st, LANDED);
    let c = xk(&w.c);
    let f = w.coin(&w.c);
    let ba = tb::bilateral_apply(&w.lib, &live, &w.script("KpfStmtApply"), w.payer(&w.c, &f)).expect("an apply");
    // (An apply's inputs: the statement at 0, the copy at 1, C's coin at 2.)
    assert_eq!(ba.tx.inputs.len(), 3);
    // B's bid: 100 tokens at 0.4 KAS, 60 at the least. C sells it 60, and what is left cannot buy 60 more: 16 KAS go back.
    let (bid, input, entry) = bid_of(&w, xk(&w.b), 40_000_000, 60, 40 * KAS + 20_000_000);
    let sold = tokens_of(c, 60, w.k());
    let to_b = TokenState::p2pk(60, xk(&w.b), ext());
    let tok_in = TransactionInput::new_with_compute_budget(sold.op, vec![], 0, 0);
    let tok_entry = UtxoEntry::new(sold.value, sold.s.spk(), sold.daa, false, sold.id);
    // Inputs: 0 C's coin, 1 the statement, 2 the copy, 3 C's tokens, 4 the bid.
    let mut b = ba.clone();
    b.tx.inputs = vec![ba.tx.inputs[2].clone(), ba.tx.inputs[0].clone(), ba.tx.inputs[1].clone(), tok_in, input];
    b.entries = vec![ba.entries[2].clone(), ba.entries[0].clone(), ba.entries[1].clone(), tok_entry, entry];
    b.plans = vec![ba.plans[2].clone(), ba.plans[0].clone(), ba.plans[1].clone(), OPlan::Contract { which: OWhich::Token, redeem: sold.s.redeem(), entry: "transfer", args: vec![Arg::V(ArtifactValue::Array(vec![to_b.value()])), Arg::LeaderSig(c)] }, bid_fill(&bid, 60, 3)];
    b.input_labels = ["C", "statement", "copy", "C's tokens", "B's bid"].iter().map(|s| s.to_string()).collect();
    args_of(&mut b, 1)[0] = iv(2);
    args_of(&mut b, 2)[0] = who3(1, 1);
    let mut keep = ba.tx.outputs[1].clone();
    keep.covenant.as_mut().unwrap().authorizing_input = 2;
    // Of 12 outputs, the statement at input 1 pays at 1, 7 (B's due) and 6 (A's bond); the bid at 4 refunds at 7.
    let mut outs: Vec<TransactionOutput> = (0..12).map(|_| plain(KAS, &c)).collect();
    outs[1] = plain(10 * KAS, &xk(&w.a));
    outs[2] = keep;
    outs[4] = tokens_out(&to_b, 3);
    outs[6] = plain(st.bond, &xk(&w.a));
    outs[7] = plain(16 * KAS, &xk(&w.b));
    b.output_labels = (0..12).map(|i| format!("output {i}")).collect();
    b.tx.outputs = outs;
    b.change = Some(0);
    b.created.clear();
    assert_eq!(refused(&w, &b), vec![2], "the apply's copy refuses it; the bid and the tokens take it");
    // The apply alone, with one to four coins of C last; not with five, nor with a script it does not know among them.
    w.ok("the apply alone", &ba);
    let with = |n: usize| {
        let mut b = ba.clone();
        for _ in 1..n {
            let u = w.coin(&w.c)[0].clone();
            b.tx.inputs.push(TransactionInput::new_with_compute_budget(u.outpoint, vec![], 0, 0));
            b.entries.push(u.entry());
            b.plans.push(OPlan::Key { key: u.key });
            b.input_labels.push("a coin".into());
            // (The payments are counted from the last output and past the inputs' places: an output more before them.)
            b.tx.outputs.insert(2, plain(KAS, &c));
            b.output_labels.insert(2, "C".into());
            b.change = b.change.map(|x| if x >= 2 { x + 1 } else { x });
        }
        b
    };
    for n in 1..=4 {
        assert_eq!(refused(&w, &with(n)), Vec::<usize>::new(), "{n} coins");
        assert_eq!(with(n).refused_beside_a_stranger(&w.keys).unwrap(), 1);
    }
    assert_eq!(refused(&w, &with(5)), vec![1], "five coins");
}

/// Every source of the library that pays at an output counted from the last is of `split::ALONE`, but the one whose
/// payee signs the whole transaction and those only the frozen families' objects reach; and each of them asks it.
#[test]
fn a24b_3_every_payment_counted_from_the_last_stands_alone() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../contracts");
    let mut asked = vec![];
    for f in std::fs::read_dir(dir).unwrap().flatten().map(|f| f.path()).filter(|p| p.extension().is_some_and(|e| e == "sil")) {
        let name = f.file_stem().unwrap().to_str().unwrap().to_string();
        let s = std::fs::read_to_string(&f).unwrap();
        let counted = s.lines().filter(|l| !l.trim_start().starts_with("//") && l.contains("tx.outputs.length - 1 - 4 * j")).count();
        let alone = s.lines().filter(|l| l.trim_start().starts_with("alone(")).count();
        if ["KpfResWithdrawBilateral", "KpfStmtAnswerClose", "KpfStmtAnswerPrice", "KpfStmtAnswerWithdraw", "KpfStmtAnswerWithdrawTwoLegs", "KpfStmtDispute", "KpfStmtVoidWrongKind"].contains(&&name[..]) {
            continue;
        }
        assert_eq!(counted, alone, "{name}: {counted} counted places, {alone} asks to stand alone");
        if counted > 0 {
            asked.push(name);
        }
    }
    asked.push("KpfBiPayVaultNote".into());
    asked.sort();
    let mut want: Vec<String> = kpf_protocol::split::ALONE.iter().map(|s| s.to_string()).collect();
    want.sort();
    assert_eq!(asked, want);
}

// ============================================================================ the walk

/// A small generator (xorshift), so that a failing case is found again.
struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn range(&mut self, lo: i64, hi: i64) -> i64 {
        lo + (self.next() % ((hi - lo + 1) as u64)) as i64
    }
    fn pick(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }
    fn one_in(&mut self, n: u64) -> bool {
        self.next() % n == 0
    }
}

/// The prices every side is counted at, KAS a unit times 10^8.
const GRID: [i64; 7] = [600_000_000, 850_000_000, 970_000_000, 1_000_000_000, 1_030_000_000, 1_200_000_000, 1_500_000_000];

/// What a side is due at `p` and `t`, not held to the pot: its margin and its gain.
fn raw(x: &Bilateral, side: i64, p: i64, t: i64) -> i64 {
    let g: i64 = x.legs.iter().enumerate().map(|(i, l)| kpf_protocol::thin::leg_gain_at(l, p) + x.fee_of(i).map(|f| f.a_gain(l, t)).unwrap_or(0)).sum();
    if side == SIDE_A {
        x.a_margin + g
    } else {
        x.b_margin - g
    }
}

/// The live objects of one market among three participants, their order's coins and what has been paid to each.
struct Walk<'a> {
    w: &'a W,
    r: Rng,
    now: i64,
    ps: Vec<OLive<Bilateral>>,
    os: Vec<OLive<BilateralOrder>>,
    ns: Vec<OLive<BilateralOffer>>,
    cash: BTreeMap<[u8; 32], i64>,
    done: BTreeMap<&'static str, u32>,
    forged: u32,
    /// Whether its orders say a holding fee.
    fees: bool,
}

impl<'a> Walk<'a> {
    fn new(w: &'a W, seed: u64) -> Walk<'a> {
        Walk { w, r: Rng(seed), now: 7_000, ps: vec![], os: vec![], ns: vec![], cash: BTreeMap::new(), done: BTreeMap::new(), forged: 0, fees: false }
    }
    fn keys(&self) -> [&'a Keypair; 3] {
        [&self.w.a, &self.w.b, &self.w.c]
    }
    fn coin(&self) -> Vec<KeyUtxo> {
        vec![fund_at(xk(&self.w.f), self.w.k(), self.now as u64)]
    }
    fn anchor(&self) -> thb::Anchor {
        OLive { s: (), value: KAS as u64, id: Some(self.w.oid), op: op(self.w.k()), daa: 6_000 }
    }
    /// What `u` has: the coins paid to it, its orders and notes, and its sides at `p` (raw, and held to the pot).
    fn has(&self, u: &[u8; 32], p: i64) -> (i64, i64) {
        let mut c = self.cash.get(u).copied().unwrap_or(0);
        c += self.os.iter().filter(|o| o.s.owner == *u).map(|o| o.value as i64).sum::<i64>();
        c += self.ns.iter().filter(|o| o.s.key == *u).map(|o| o.value as i64).sum::<i64>();
        let (mut a, mut b) = (c, c);
        for x in &self.ps {
            for side in [1, 2] {
                if x.s.key_of(side) == Some(*u) {
                    let v = raw(&x.s, side, p, self.now);
                    a += v;
                    b += v.clamp(0, x.s.pot());
                }
            }
        }
        (a, b)
    }
    fn book(&self, p: i64) -> Vec<(i64, i64)> {
        self.keys().iter().map(|k| self.has(&xk(k), p)).collect()
    }
    /// Runs `b`, and a copy of it with one output that is not the sender's a sompi less, which is refused where `held`.
    fn run(&mut self, what: &'static str, b: &OBuilt, held: bool) -> OSigned {
        let sg = self.w.ok(what, b);
        if held {
            let f = p2pk_spk(&xk(&self.w.f));
            let c: Vec<usize> = (0..b.tx.outputs.len()).filter(|i| b.tx.outputs[*i].script_public_key != f).collect();
            let i = c[self.r.pick(c.len())];
            let mut less = b.clone();
            less.tx.outputs[i].value -= 1;
            assert!(!self.w.takes(&less), "{what}: output {i} ({}) a sompi less is TAKEN", b.output_labels[i]);
            self.forged += 1;
        }
        for k in self.keys() {
            *self.cash.entry(xk(k)).or_insert(0) += paid_to(&sg, &xk(k));
        }
        *self.done.entry(what).or_insert(0) += 1;
        self.now += self.r.range(1, 400);
        sg
    }
    fn live<T>(&self, sg: &OSigned, h: &[u8; 32], s: T) -> OLive<T> {
        find(self.w, sg, h, s, self.now as u64)
    }
    fn add_position(&mut self, sg: &OSigned, x: Bilateral) {
        let p = self.live(sg, &x.hash(), x);
        assert!(p.value as i64 >= p.s.pot(), "a position holds its two margins");
        p.s.check().expect("a position the model reads");
        self.ps.push(p);
    }

    /// One act at random. Each act checks what nobody who did not sign it loses.
    fn step(&mut self) {
        let w = self.w;
        let who = self.r.pick(3);
        let f = self.coin();
        let pay = || w.payer(&w.f, &f);
        let px = self.r.range(980, 1_020) * 1_000_000;
        let before: Vec<Vec<(i64, i64)>> = GRID.iter().map(|p| self.book(*p)).collect();
        let at_px = self.book(px);
        // What the act is owed to change: `free` the keys that signed it, `moved` the coins its sender took by the rules.
        let mut free: Vec<[u8; 32]> = vec![];
        // 0: raw and held dues at every price of the grid; 1: raw alone; 2: raw at the statement's price alone.
        let mut mode = 0;
        let mut least = 5_000i64;
        // (Merges and nets twice as often.)
        let act = [0, 1, 2, 3, 4, 5, 6, 7, 7, 8, 8, 9, 10, 11, 12, 13, 14][self.r.pick(17)];
        match act {
            // An order, placed.
            0 | 1 => {
                if self.os.len() > 8 {
                    return;
                }
                let long = self.r.one_in(2);
                let left = self.r.range(1, 40) * SC / 4;
                let lim = if long { px + 30_000_000 } else { px - 30_000_000 };
                let fee = if self.fees && self.r.one_in(2) { self.r.range(-100, 300) } else { 0 };
                let margin = worth(left, px, SC) * self.r.range(12, 40) / 100;
                let o = BilateralOrder { tpl: w.tpl().hash(), owner: xk(self.keys()[who]), direction: BilateralOrder::way_of(if long { 1 } else { 2 }, true), left, price: lim, margin: margin.max(KAS), tip: self.r.range(0, 5) * 10_000_000, counter_margin: self.r.range(0, 8) * 100, margin_cap: 2_000, min_fill: 0, expiry: 0, fee, first: 0, seed: self.r.next().to_le_bytes() };
                let Ok(b) = tb::bilateral_place(&w.lib, &self.anchor(), &w.script("KpfOrderPlace"), &o, pay()) else { return };
                let sg = self.run("place", &b, true);
                let l = self.live(&sg, &o.hash(), o);
                assert!(l.value as i64 >= o.value());
                self.os.push(l);
                return;
            }
            // A match, of any two orders that cross.
            2..=4 => {
                let (ls, ss): (Vec<usize>, Vec<usize>) = (0..self.os.len()).partition(|i| self.os[*i].s.side_way() == 1);
                if ls.is_empty() || ss.is_empty() {
                    return;
                }
                let of = |i: usize| &self.os[i].s;
                let c: Vec<(usize, usize)> = ls.iter().flat_map(|i| ss.iter().map(move |j| (*i, *j))).filter(|(i, j)| of(*i).owner != of(*j).owner && of(*i).price >= of(*j).price && of(*i).fee + of(*j).fee >= 0).collect();
                if c.is_empty() {
                    return;
                }
                let (i, j) = c[self.r.pick(c.len())];
                let (l, s) = (self.os[i].clone(), self.os[j].clone());
                let most = l.s.left.min(s.s.left);
                let n = if self.r.one_in(2) { most } else { self.r.range(1, most) };
                let x = match_price(l.s.price, s.s.price, [first_landing(l.s.first, l.daa as i64), first_landing(s.s.first, s.daa as i64)]);
                let Ok((b, m)) = tb::bilateral_match(&w.lib, &w.tpl(), &l, &s, &w.script("KpfOrderMatch"), n, x, pay()) else { return };
                let sg = self.run("match", &b, true);
                self.os.retain(|o| o.op != l.op && o.op != s.op);
                self.add_position(&sg, m.position.clone());
                for r in [&m.long, &m.short] {
                    if let BilateralRest::Order(o, _) = r {
                        let live = self.live(&sg, &o.hash(), *o);
                        self.os.push(live);
                    }
                }
                // At the match's price each owner has what it had less its tip's share (and a fee's first ticks).
                let after = self.book(x);
                for (k, key) in self.keys().iter().enumerate() {
                    let key = xk(key);
                    let tips = if key == l.s.owner { l.s.share(l.s.tip, n) } else if key == s.s.owner { s.s.share(s.s.tip, n) } else { 0 };
                    let was = {
                        let mut t = Walk { w, r: Rng(1), now: self.now, ps: self.ps[..self.ps.len() - 1].to_vec(), os: self.os.clone(), ns: self.ns.clone(), cash: self.cash.clone(), done: BTreeMap::new(), forged: 0, fees: false };
                        for o in [&l, &s] {
                            t.os.push(o.clone());
                        }
                        for r in [&m.long, &m.short] {
                            if let BilateralRest::Order(o, _) = r {
                                t.os.retain(|q| q.s.hash() != o.hash());
                            }
                        }
                        *t.cash.entry(key).or_insert(0) -= paid_to(&sg, &key);
                        t.has(&key, x)
                    };
                    assert!(after[k].0 >= was.0 - tips - PAY_MIN - 2_000_000, "a match took {} of {k} beyond its tip", was.0 - tips - after[k].0);
                }
                return;
            }
            // An order cancelled.
            5 => {
                if self.os.len() < 4 {
                    return;
                }
                let o = self.os.remove(self.r.pick(self.os.len()));
                let b = tb::bilateral_cancel(&w.lib, &o, &w.script("KpfOrderCancel"), pay()).expect("a cancel");
                self.run("cancel", &b, true);
            }
            // Coins added by anyone.
            6 => {
                if self.ps.is_empty() {
                    return;
                }
                let i = self.r.pick(self.ps.len());
                let (side, delta) = (self.r.range(1, 2), self.r.range(2, 30) * 10_000_000);
                let Ok((b, x)) = tb::bilateral_deposit(&w.lib, &self.ps[i], &w.script("KpfBiDeposit"), side, delta, pay()) else { return };
                let sg = self.run("deposit", &b, true);
                self.ps.remove(i);
                self.add_position(&sg, x);
            }
            // Two of the same two made one.
            7 => {
                let c: Vec<(usize, usize)> = (0..self.ps.len()).flat_map(|i| (0..self.ps.len()).map(move |j| (i, j))).filter(|(i, j)| i != j && { let (a, b) = (&self.ps[*i].s, &self.ps[*j].s); [a.a_key, a.b_key].contains(&b.a_key) && [a.a_key, a.b_key].contains(&b.b_key) }).collect();
                if c.is_empty() {
                    return;
                }
                let (i, j) = c[self.r.pick(c.len())];
                let (x, y) = (self.ps[i].clone(), self.ps[j].clone());
                self.now = self.now.max(tb::merge_coin_time(&x, &y, By::Both));
                let f = vec![fund_at(xk(&w.f), w.k(), self.now as u64)];
                let pay = || w.payer(&w.f, &f);
                let (what, r) = if x.s.flagged() || y.s.flagged() {
                    free = vec![x.s.a_key, x.s.b_key];
                    ("merge with a fee", tb::bilateral_merge_fee(&w.lib, &x, &y, &w.script("KpfBiMergeHoldingFee"), pay()))
                } else {
                    let by = [By::Nobody, By::A, By::B, By::Both][self.r.pick(4)];
                    ("merge", tb::bilateral_merge(&w.lib, &x, &y, &w.script("KpfBiMerge"), by, pay()))
                };
                let Ok((b, out)) = r else { return };
                let sg = self.run(what, &b, true);
                self.ps.retain(|p| p.op != x.op && p.op != y.op);
                self.add_position(&sg, out);
                mode = 1;
            }
            // Two legs of one position set off or combined.
            8 => {
                let Some(i) = (0..self.ps.len()).find(|i| self.ps[*i].s.legs.len() >= 2) else { return };
                let x = self.ps[i].clone();
                let k = if self.r.one_in(2) { x.s.a_key } else { x.s.b_key };
                self.now = self.now.max(tb::net_coin_time(&x, By::Nobody));
                let f = vec![fund_at(xk(&w.f), w.k(), self.now as u64)];
                let pay = || w.payer(&w.f, &f);
                let (what, r) = if x.s.flagged() {
                    let Some((ia, ib, ep, by)) = tb::nets_fee_of(&x, &k) else { return };
                    let t = x.s.net_fee_time(ia, ib, self.now);
                    ("net with a fee", tb::bilateral_net_fee(&w.lib, &x, &w.script("KpfBiNetHoldingFee"), ia, ib, ep, t, by, pay()))
                } else {
                    let Some((ia, ib, ep, by)) = tb::nets_of(&x, &k) else { return };
                    ("net", tb::bilateral_net(&w.lib, &x, &w.script("KpfBiNet"), ia, ib, ep, by, pay()))
                };
                let Ok((b, n)) = r else { return };
                let sg = self.run(what, &b, true);
                self.ps.remove(i);
                match n {
                    BilateralNet::Goes(x) => self.add_position(&sg, x),
                    BilateralNet::Ends { .. } => least = PAY_MIN,
                }
                mode = 1;
                // (Units over a scale of 10^8, a sompi a unit a day of a fee.)
                least = least.max(200_000);
            }
            // A side handed over, or offered and taken.
            9 | 10 => {
                if self.ps.is_empty() {
                    return;
                }
                let i = self.r.pick(self.ps.len());
                let side = self.r.range(1, 2);
                let x = self.ps[i].clone();
                let Some(n) = self.keys().into_iter().map(xk).find(|k| *k != x.s.a_key && *k != x.s.b_key) else { return };
                let leaver = x.s.key_of(side).unwrap();
                let price = self.r.range(0, 40) * 25_000_000;
                if act == 9 {
                    let Ok((b, next)) = tb::bilateral_hand_over(&w.lib, &x, &w.script("KpfBiHandOver"), side, n, price, pay()) else { return };
                    let sg = self.run("hand over", &b, false);
                    self.ps.remove(i);
                    self.add_position(&sg, next);
                    free = vec![leaver, n];
                } else {
                    let o = x.s.offered(side, price, 10_000_000, [0; 32], 0).expect("an offer");
                    let Ok(b) = tb::bilateral_offer_place(&w.lib, &self.anchor(), &w.script("KpfOfferPlaceBilateral"), &o, 60_000_000, pay()) else { return };
                    // (The note holds more than its least, by its signer: no script holds the rest.)
                    let sg = self.run("offer", &b, false);
                    let note = self.live(&sg, &o.hash(), o);
                    // Coins added by anyone after the offer go back to the leaver.
                    let mut x = x;
                    let mut added = 0;
                    if self.r.one_in(2) {
                        let f = self.coin();
                        if let Ok((b, y)) = tb::bilateral_deposit(&w.lib, &x, &w.script("KpfBiDeposit"), side, 30_000_000, w.payer(&w.f, &f)) {
                            let sg = self.run("deposit", &b, true);
                            x = find(w, &sg, &y.hash(), y, self.now as u64);
                            self.ps[i] = x.clone();
                            added = 30_000_000;
                        }
                    }
                    if self.r.one_in(4) {
                        let f = self.coin();
                        let b = tb::bilateral_offer_cancel(&w.lib, &note, &w.script("KpfOfferPlaceBilateral"), w.payer(&w.f, &f)).expect("a cancel");
                        self.run("offer cancelled", &b, true);
                        return;
                    }
                    let f = self.coin();
                    match tb::bilateral_offer_take(&w.lib, &x, &note, &w.script("KpfOfferTakeBilateral"), n, KAS, w.payer(&w.f, &f)) {
                        Ok((b, next)) => {
                            let sg = self.run("offer taken", &b, true);
                            assert_eq!(paid_to(&sg, &leaver), price + added + 50_000_000, "the leaver's price, what was added since and its note's coins less the gift");
                            self.ps.remove(i);
                            self.add_position(&sg, next);
                        }
                        Err(_) => self.ns.push(note),
                    }
                    return;
                }
            }
            // The middle of two positions leaves.
            11 | 12 => {
                let k = xk(self.keys()[who]);
                let later = self.now + 2_000;
                let outs = kpf_protocol::sort::outs_of(&self.ps, &k, later);
                let Some((i, j, lock, _)) = outs.first().cloned() else { return };
                let (p, q) = (self.ps[i].clone(), self.ps[j].clone());
                self.now = self.now.max(lock);
                let f = vec![fund_at(xk(&w.f), w.k(), self.now as u64)];
                let pot = p.s.pot() + q.s.pot();
                let (b, o) = kpf_protocol::sort::bilateral_out(&w.lib, &p, &q, &w.script("KpfBiOut"), Default::default(), lock, w.payer(&w.f, &f)).expect("an out");
                let sg = self.run("out", &b, false);
                self.ps.retain(|x| x.op != p.op && x.op != q.op);
                self.add_position(&sg, o.r.clone());
                if let Some(x) = o.rest.clone() {
                    self.add_position(&sg, x);
                }
                assert_eq!(o.r_value + o.rest_value + o.pay, pot + (p.value as i64 - p.s.pot()) + (q.value as i64 - q.s.pot()), "every coin of the two accounted");
                *self.cash.entry(k).or_insert(0) += o.pay;
                free = vec![k];
            }
            // A withdrawal, a part or a leg out, stated and applied.
            _ => {
                if self.ps.is_empty() {
                    return;
                }
                let i = self.r.pick(self.ps.len());
                let x = self.ps[i].clone();
                let side = self.r.range(1, 2);
                let t0 = (self.now.max(x.s.time_of(side).unwrap()) + 99) / 100 * 100;
                self.now = t0;
                let a = vec![px; x.s.legs.len()];
                let f = vec![fund_at(xk(&w.f), w.k(), self.now as u64)];
                let pay = || w.payer(&w.f, &f);
                let sc = w.script("KpfBiState");
                let k = self.r.range(1, x.s.legs.len() as i64);
                let (what, r) = match self.r.pick(3) {
                    0 => {
                        let most = x.s.take_max_at(side, &a, t0);
                        if most < PAY_MIN {
                            return;
                        }
                        mode = 1;
                        ("withdrawal", tb::bilateral_withdraw(&w.lib, &x, &sc, side, self.r.range(PAY_MIN, most), &a, t0, pay()))
                    }
                    1 => {
                        let l = x.s.legs[k as usize - 1].size;
                        if l < 2 {
                            return;
                        }
                        mode = 2;
                        ("part", tb::bilateral_part_leg(&w.lib, &x, &sc, side, 0, k, self.r.range(1, l - 1), &a, t0, pay()))
                    }
                    _ => {
                        mode = 2;
                        ("leg out", tb::bilateral_leg_out(&w.lib, &x, &sc, side, 0, k, &a, t0, pay()))
                    }
                };
                let Ok((b, st, tk)) = r else { return };
                let key = x.s.key_of(side).unwrap();
                let sg = self.run(what, &b, true);
                let landed = t0 as u64 + 10;
                let st_live = nth(&sg, 0, st, landed);
                let on = x.s.bound_by(st.kind, side, t0, &key);
                let answer = if is_step(st.kind, &tk) || st.kind == KIND_POSITION_WITHDRAW { "KpfBiAnswerWithdraw" } else { "KpfBiAnswerClose" };
                self.judged(&st_live, &on, &tk, answer);
                let next = on.after_of_kind(st.kind, &tk, t0).expect("the position after");
                self.now = landed as i64 + 1_300;
                let f = self.coin();
                let b = tb::bilateral_apply(&w.lib, &st_live, &w.script("KpfStmtApply"), w.payer(&w.f, &f)).expect("an apply");
                let sg = self.run("applied", &b, true);
                *self.cash.get_mut(&key).unwrap() -= st.bond;
                self.ps.remove(i);
                self.add_position(&sg, next);
                // (A fee runs on while the statement stands: what it moves is not the act's.)
                if x.s.has_fee() {
                    return;
                }
                free = vec![];
                least = PAY_MIN;
            }
        }
        for (g, p) in GRID.iter().enumerate() {
            if mode == 2 {
                break;
            }
            let after = self.book(*p);
            for (k, key) in self.keys().iter().enumerate() {
                if free.contains(&xk(key)) || self.ps.iter().any(|x| x.s.has_fee()) {
                    continue;
                }
                assert!(after[k].0 >= before[g][k].0 - least, "act {act}: participant {k} lost {} at {p}", before[g][k].0 - after[k].0);
                if mode == 0 {
                    assert!(after[k].1 >= before[g][k].1 - least, "act {act}: participant {k} is due {} less at {p}", before[g][k].1 - after[k].1);
                }
            }
        }
        if mode == 2 && !self.ps.iter().any(|x| x.s.has_fee()) {
            let after = self.book(px);
            for k in 0..3 {
                assert!(after[k].0 >= at_px[k].0 - least, "act {act}: participant {k} lost {} at the statement's price", at_px[k].0 - after[k].0);
            }
        }
    }

    /// Point 0 of the statement `st` disputed and answered RIGHT; the other verdict refused.
    fn judged(&self, st: &OLive<Statement>, on: &Bilateral, tk: &PosWithdraw, answer: &str) {
        let w = self.w;
        let f = vec![fund_at(xk(&w.f), w.k(), st.daa)];
        let (b, q) = tb::bilateral_point(&w.lib, st, &w.script("KpfStmtDisputePoint"), xk(&w.c), 0, w.payer(&w.f, &f)).expect("a dispute");
        let q = nth(&w.ok("a point disputed", &b), 0, q, st.daa + 10);
        for (force, taken) in [(None, true), (Some(false), false)] {
            let f = vec![fund_at(xk(&w.f), w.k(), st.daa)];
            let (b, right) = tb::bilateral_answer_withdraw(&w.lib, &q, on, tk, &w.script(answer), xk(&w.f), w.payer(&w.f, &f), force).expect("an answer");
            assert_eq!(right, taken, "the tool's own statement is right");
            assert_eq!(w.takes(&b), taken, "point 0 of a statement of kind {}", st.s.kind);
        }
    }

    /// Every side of every position leaves at `px`: it closes, or where it is below its line the other side ends it.
    fn everyone_leaves(&mut self, px: i64) -> (u32, u32) {
        let w = self.w;
        let (mut closes, mut liqs) = (0, 0);
        for x in self.ps.clone() {
            for side in [1, 2] {
                let t0 = (self.now.max(x.s.a_cooldown).max(x.s.b_cooldown) + 99) / 100 * 100;
                let a = vec![px; x.s.legs.len()];
                let f = vec![fund_at(xk(&w.f), w.k(), t0 as u64)];
                let sc = w.script("KpfBiState");
                let (b, st, tk) = match tb::bilateral_close(&w.lib, &x, &sc, side, &a, t0, w.payer(&w.f, &f)) {
                    Ok((b, st, tk, _)) => {
                        closes += 1;
                        (b, st, tk)
                    }
                    Err(e) => match tb::bilateral_liq_or_step(&w.lib, &x, &sc, side, &a, t0, w.payer(&w.f, &f)).unwrap_or_else(|l| panic!("a side leaves by no door: {e}; {l}")) {
                        Some((b, st, tk, _)) => {
                            liqs += 1;
                            (b, st, tk)
                        }
                        None => {
                            // Between the two lines the side adds coins, and closes.
                            let f = vec![fund_at(xk(&w.f), w.k(), t0.max(x.s.cooldown) as u64)];
                            let (b, y) = tb::bilateral_deposit(&w.lib, &x, &w.script("KpfBiDeposit"), side, x.s.pot().max(KAS), w.payer(&w.f, &f)).expect("an addition");
                            let y = find(w, &w.ok("deposit", &b), &y.hash(), y, x.s.cooldown.max(t0) as u64);
                            let t1 = (y.daa as i64 + 99) / 100 * 100;
                            let f = vec![fund_at(xk(&w.f), w.k(), t1 as u64)];
                            let (b, ..) = tb::bilateral_close(&w.lib, &y, &sc, side, &a, t1, w.payer(&w.f, &f)).expect("a close after an addition");
                            w.ok("a close after an addition", &b);
                            closes += 1;
                            continue;
                        }
                    },
                };
                let live = nth(&w.ok("an end", &b), 0, st, t0 as u64 + 10);
                let on = x.s.bound_by(st.kind, side, t0, &st.stater_key);
                self.judged(&live, &on, &tk, if is_step(st.kind, &tk) { "KpfBiAnswerWithdraw" } else { "KpfBiAnswerClose" });
                let f = vec![fund_at(xk(&w.f), w.k(), t0 as u64 + 1_300)];
                let sg = w.ok("applied", &tb::bilateral_apply(&w.lib, &live, &w.script("KpfStmtApply"), w.payer(&w.f, &f)).expect("an apply"));
                if !is_step(st.kind, &tk) {
                    let paid: i64 = [&x.s.a_key, &x.s.b_key].iter().map(|k| paid_to(&sg, k)).sum();
                    // (A liquidation's fee below a payment is no entry: whoever applies it has it.)
                    let small = if tk.amount < PAY_MIN { tk.amount } else { 0 };
                    assert_eq!(paid + small, x.s.pot() + st.bond, "every coin of the pot, and the stater's bond");
                }
            }
        }
        (closes, liqs)
    }
}

/// The walk over every act on a futures position of both margins, with a holding fee and without: place, match (parts
/// among it), cancel, deposit, merge, net, their fee twins, hand-over, offer, cancel, take, out, withdrawal, part, leg
/// out, and the apply. After each act nobody who did not sign it is worth less at any price of the grid (nor due less,
/// but by a merge, whose sums a side bust in one of the two meets), a sompi less in any output a script holds is refused, and
/// at the end every side of every position leaves.
#[test]
fn a24b_walk_of_futures() {
    let w = world();
    let mut total: BTreeMap<&'static str, u32> = BTreeMap::new();
    let (mut closes, mut liqs, mut forged) = (0, 0, 0);
    let seeds: u64 = std::env::var("A24B_WALKS").ok().and_then(|s| s.parse().ok()).unwrap_or(8);
    for s in 0..seeds {
        let mut k = Walk::new(&w, 0xa24b_0001 + 7_919 * s);
        k.fees = s % 4 == 3;
        for _ in 0..160 {
            k.step();
        }
        let px = k.r.range(700, 1_300) * 1_000_000;
        let (c, l) = k.everyone_leaves(px);
        closes += c;
        liqs += l;
        forged += k.forged;
        for (a, n) in &k.done {
            *total.entry(a).or_insert(0) += n;
        }
    }
    println!("acts: {total:?}; {closes} closes and {liqs} liquidations or steps at the end; {forged} forged outputs refused");
    for a in ["place", "match", "cancel", "deposit", "merge", "net", "merge with a fee", "net with a fee", "hand over", "offer", "offer taken", "out", "withdrawal", "part", "leg out", "applied"] {
        assert!(total.contains_key(a), "the walk took no {a}");
    }
}

// ============================================================================ the walk of options

use kpf_protocol::option_build::{self as ob, Merged};
use kpf_protocol::option_stmt::{self as os};
use kpf_protocol::options::{next_day_of, OptionBilateral, Series, CALL, DAY_DAA, PUT};

/// An option position (`marked`) or a futures one read as such, live.
type Opt = (OLive<OptionBilateral>, bool);

/// What a side has at the final price `p`: its margin and its gain, not held to the pot.
fn raw_opt(x: &OptionBilateral, side: i64, p: i64) -> i64 {
    let g = x.position().gain(&vec![p; x.legs.len()]) as i64;
    if side == SIDE_A {
        x.x.a_margin + g
    } else {
        x.x.b_margin - g
    }
}

/// Statement `s` of `pos` stated, its point 0 answered RIGHT (the other verdict refused), and applied: the transaction.
fn option_run(w: &W, pos: &OLive<OptionBilateral>, s: &os::Stated) -> OSigned {
    let t = s.st.t0 as u64;
    let coin = || vec![fund_at(xk(&w.f), w.k(), t)];
    let f = coin();
    let b = ob::option_stated(&w.lib, pos, &w.script("KpfBiStateOption"), s, w.payer(&w.f, &f)).expect("a statement");
    let sg = w.ok("an option statement", &b);
    let live = nth(&sg, 0, s.st, t + 10);
    let f = coin();
    let (b, q) = tb::bilateral_point(&w.lib, &live, &w.script("KpfStmtDisputePoint"), xk(&w.c), 0, w.payer(&w.f, &f)).expect("a dispute");
    let q = nth(&w.ok("a point disputed", &b), 0, q, t + 20);
    let on = pos.s.bound_by(s.st.kind, s.tk.side, s.st.t0, &s.st.stater_key);
    let (end, risk) = ob::end_names(s.st.kind, &s.tk, &on);
    for (force, taken) in [(None, true), (Some(false), false)] {
        let f = coin();
        let (b, v) = ob::option_answer_end(&w.lib, &q, &on, &s.tk, &w.script(end), &w.script(risk), xk(&w.f), w.payer(&w.f, &f), force, None).expect("an answer");
        assert_eq!((v, w.takes(&b)), (taken, taken), "point 0 of the tool's own statement");
    }
    let f = vec![fund_at(xk(&w.f), w.k(), t + 1_300)];
    w.ok("applied", &tb::bilateral_apply(&w.lib, &live, &w.script("KpfStmtApply"), w.payer(&w.f, &f)).expect("an apply"))
}

/// The walk of options: series' matches (calls and puts, parts of orders among them), futures matches, merges (options with
/// options and with futures, by nobody, one or both), additions, withdrawals before the day, and at the day every side's close, liquidation or addition and close, the
/// ended legs settled and dropped. At every final price nobody who signed nothing has less.
#[test]
fn a24b_walk_of_options() {
    let w = world();
    let day = next_day_of(&w.market.id(), 60_000, DAY_DAA);
    let grid = [500_000_000i64, 900_000_000, 1_000_000_000, 1_100_000_000, 1_600_000_000];
    let mut done: BTreeMap<&'static str, u32> = BTreeMap::new();
    let seeds: u64 = std::env::var("A24B_WALKS").ok().and_then(|s| s.parse().ok()).unwrap_or(4);
    for seed in 0..seeds {
        let mut r = Rng(0xa24b_0f01 + 104_729 * seed);
        let mut now = 7_000i64;
        let mut ps: Vec<Opt> = vec![];
        for _ in 0..40 {
            now += r.range(1, 600);
            let f = vec![fund_at(xk(&w.f), w.k(), now as u64)];
            match r.pick(6) {
                0 | 1 => {
                    // A match: an option of a series, or futures, between A and B either way round.
                    let two = if r.one_in(2) { [&w.a, &w.b] } else { [&w.b, &w.a] };
                    let n = r.range(4, 40) * SC / 4;
                    let option = r.one_in(2);
                    let code = if r.one_in(2) { CALL } else { PUT };
                    let s = Series { terms: w.tpl(), code, strike: r.range(9, 11) * KAS, day };
                    let x = if option { r.range(1, 12) * 10_000_000 } else { r.range(960, 1_040) * 1_000_000 };
                    let tpl = if option { s.hash() } else { w.tpl().hash() };
                    let left = n + r.range(0, 1) * SC;
                    let hm = if option { worth(left, x, SC) + r.range(0, 3) * KAS } else { left / SC * 3 * KAS };
                    let mk = |k: &Keypair, d: i64, m: i64, r: &mut Rng| BilateralOrder { tpl, owner: xk(k), direction: BilateralOrder::way_of(d, true), left, price: x, margin: m, tip: 10_000_000, counter_margin: 0, margin_cap: 2_000, min_fill: 0, expiry: 0, fee: 0, first: 0, seed: r.next().to_le_bytes() };
                    let (l, sh) = (mk(two[0], 1, hm.max(KAS), &mut r), mk(two[1], 2, (left / SC + 1) * 3 * KAS, &mut r));
                    let live = |o: &BilateralOrder| OLive { s: *o, value: (o.value() + 50_000_000) as u64, id: Some(w.oid), op: op(w.k()), daa: now as u64 };
                    let (l, sh) = (live(&l), live(&sh));
                    now += 10;
                    if option {
                        let Ok((b, m)) = ob::option_match_tx(&w.lib, &s, &l, &sh, &w.script("KpfOrderMatchOption"), n, x, w.payer(&w.f, &f)) else { continue };
                        let sg = w.ok("an option matched", &b);
                        let out = l.value + sh.value;
                        let rest: i64 = [&m.long, &m.short].iter().map(|r| match r { BilateralRest::Order(_, v) | BilateralRest::Back(v) => *v, _ => 0 }).sum();
                        assert_eq!(m.position.pot() + rest + m.tips, out as i64, "every coin of the two orders");
                        ps.push((find(&w, &sg, &m.position.hash(), m.position, now as u64), true));
                        *done.entry("option match").or_insert(0) += 1;
                    } else {
                        let Ok((b, m)) = tb::bilateral_match(&w.lib, &w.tpl(), &l, &sh, &w.script("KpfOrderMatch"), n, x, w.payer(&w.f, &f)) else { continue };
                        let sg = w.ok("futures matched", &b);
                        let o = OptionBilateral::of_futures(&m.position).expect("read as one");
                        ps.push((find(&w, &sg, &o.plain_hash(), o, now as u64), false));
                        *done.entry("futures match").or_insert(0) += 1;
                    }
                }
                2 | 3 => {
                    if ps.len() < 2 {
                        continue;
                    }
                    let i = r.pick(ps.len());
                    let j = (i + 1 + r.pick(ps.len() - 1)) % ps.len();
                    let by = [By::Nobody, By::A, By::B, By::Both][r.pick(4)];
                    let (x, y) = (ps[i].clone(), ps[j].clone());
                    now = now.max(ob::option_merge_coin_time(&x.0, &y.0, By::Nobody));
                    let f = vec![fund_at(xk(&w.f), w.k(), now as u64)];
                    let Ok((b, out)) = ob::option_merge_tx(&w.lib, &Merged { live: &x.0, marked: x.1 }, &Merged { live: &y.0, marked: y.1 }, &w.script("KpfBiMergeOption"), by, w.payer(&w.f, &f)) else { continue };
                    let sg = w.ok("options merged", &b);
                    let mut less = b.clone();
                    less.tx.outputs[0].value -= 1;
                    assert!(!w.takes(&less), "a merged position a sompi short");
                    for p in grid {
                        for k in [xk(&w.a), xk(&w.b)] {
                            let of = |o: &OptionBilateral| raw_opt(o, if o.x.a_key == k { 1 } else { 2 }, p);
                            assert_eq!(of(&out), of(&x.0.s) + of(&y.0.s), "a merge moves nothing at {p}");
                        }
                    }
                    ps.retain(|q| q.0.op != x.0.op && q.0.op != y.0.op);
                    ps.push((nth(&sg, 0, out, now as u64), true));
                    *done.entry("option merge").or_insert(0) += 1;
                }
                4 => {
                    let Some(i) = (0..ps.len()).find(|i| ps[*i].1) else { continue };
                    let (side, delta) = (r.range(1, 2), r.range(2, 40) * 10_000_000);
                    let Ok((b, out)) = ob::option_deposit(&w.lib, &ps[i].0, &w.script("KpfBiDeposit"), side, delta, w.payer(&w.f, &f)) else { continue };
                    let sg = w.ok("coins added to options", &b);
                    ps[i].0 = nth(&sg, 0, out, now as u64);
                    *done.entry("option deposit").or_insert(0) += 1;
                }
                _ => {
                    let marked: Vec<usize> = (0..ps.len()).filter(|i| ps[*i].1).collect();
                    if marked.is_empty() {
                        continue;
                    }
                    let i = marked[r.pick(marked.len())];
                    let pos = ps[i].0.clone();
                    let side = r.range(1, 2);
                    let t0 = (now.max(pos.s.x.time_of(side).unwrap()) + 99) / 100 * 100;
                    if t0 + 5_000 > day {
                        continue;
                    }
                    let a = vec![r.range(940, 1_060) * 1_000_000; pos.s.legs.len()];
                    let most = pos.s.take_max(side, &a, t0);
                    if most < PAY_MIN {
                        continue;
                    }
                    let amount = r.range(PAY_MIN, most);
                    let Ok(s) = pos.s.take(side, amount, &a, t0, pos.value as i64, (0, 0), None) else { continue };
                    let sg = option_run(&w, &pos, &s);
                    let after = s.after.clone().expect("the position after");
                    for p in grid {
                        for k in [1, 2] {
                            let out = if k == side { amount } else { 0 };
                            let lost = raw_opt(&pos.s, k, p) - out - raw_opt(&after, k, p);
                            assert!(lost.abs() <= 100, "side {k} moves {lost} at {p} by a withdrawal of {side}");
                        }
                    }
                    now = t0 + 1_310;
                    ps[i].0 = find(&w, &sg, &after.hash(), after, now as u64);
                    *done.entry("option withdrawal").or_insert(0) += 1;
                }
            }
        }
        // The day: everyone leaves at the day note's price.
        let pd = r.range(850, 1_150) * 1_000_000;
        let note = OLive { s: kpf_protocol::committee::DayNote { committee: w.market.committee_id, market: w.market.id(), day, price: pd, spread: 10, lo: pd, hi: pd }, value: KAS as u64, id: Some(Hash::from_bytes(w.market.committee_id)), op: op(w.k()), daa: day as u64 };
        for (pos, _) in ps.iter().filter(|p| p.1) {
            let a = vec![pd; pos.s.legs.len()];
            for side in [1, 2] {
                let s = match pos.s.close(side, &a, day, pos.value as i64) {
                    Ok(s) => s,
                    Err(e) => match pos.s.liq_or_step(side, &a, day, pos.value as i64).unwrap_or_else(|l| panic!("a side leaves by no door: {e}; {l}")) {
                        Some(s) => s,
                        None => {
                            let f = vec![fund_at(xk(&w.f), w.k(), day as u64)];
                            let (b, y) = ob::option_deposit(&w.lib, pos, &w.script("KpfBiDeposit"), side, pos.s.pot().max(KAS), w.payer(&w.f, &f)).expect("an addition");
                            let y = nth(&w.ok("coins added to options", &b), 0, y, day as u64);
                            y.s.close(side, &a, day, y.value as i64).expect("a close after an addition")
                        }
                    },
                };
                let ends = !os::is_step(s.st.kind, &s.tk);
                if s.st.held == pos.value as i64 {
                    let sg = option_run(&w, pos, &s);
                    if ends {
                        let paid = paid_to(&sg, &pos.s.x.a_key) + paid_to(&sg, &pos.s.x.b_key);
                        assert_eq!(paid, pos.s.pot() + s.st.bond, "every coin of the pot, and the bond");
                    }
                }
                *done.entry(if s.st.kind == os::KIND_CLOSE { "option close" } else { "option liquidation or step" }).or_insert(0) += 1;
            }
            // Its ended legs settled and dropped.
            if pos.s.legs.len() < 2 {
                continue;
            }
            let Ok(s) = pos.s.take(1, 0, &a, day, pos.value as i64, (0, 0), None) else { continue };
            let sg = option_run(&w, pos, &s);
            let after = s.after.clone().expect("the position after");
            let k = after.legs.iter().position(|l| l.is_option()).expect("an option") + 1;
            let live = find(&w, &sg, &after.hash(), after.clone(), day as u64 + 1_310);
            let f = vec![fund_at(xk(&w.f), w.k(), day as u64 + 1_310)];
            let (b, one) = ob::option_drop_tx(&w.lib, &live, &w.script("KpfBiMergeOption"), k, &note, w.payer(&w.f, &f)).expect("a drop");
            w.ok("an ended option dropped", &b);
            for side in [1, 2] {
                // (An option that ended is entered at its day's price: what it moves at another price is nobody's.)
                assert_eq!(raw_opt(&one, side, pd), raw_opt(&after, side, pd), "a drop moves nothing");
            }
            *done.entry("option drop").or_insert(0) += 1;
        }
    }
    println!("acts: {done:?}");
    for a in ["option match", "futures match", "option merge", "option deposit", "option withdrawal", "option close", "option drop"] {
        assert!(done.contains_key(a), "the walk took no {a}");
    }
}

/// The walk of token positions: tokens of either side enter, coins are added, a side is handed over, withdrawals, steps
/// (docs/DESIGN-H3-H4.md, 3), the note of each part paid out of the vault before the end's, then an end by either side at a random price, applied, and its vault note paid. Every unit and every coin is accounted.
#[test]
fn a24b_walk_of_tokens() {
    let w = world();
    let mut r = Rng(0xa24b_70c5);
    let mut done: BTreeMap<&'static str, u32> = BTreeMap::new();
    for _ in 0..60 {
        let (am, bm) = (r.range(6, 25) * KAS, r.range(6, 25) * KAS);
        let ts = r.range(1, 2);
        let amount = r.range(1, 150);
        let p = pos183(&w, am, bm);
        let mine = tokens_of(p.s.key_of(ts).unwrap(), 150, w.k());
        let f = w.coin(&w.f);
        let (b, d) = tkb::token_deposit(&w.lib, &p, &w.script("KpfBiDepositToken"), &mine, ts, amount, TSC, CAP, H, None, w.payer(&w.f, &f)).expect("a deposit");
        let sg = w.ok("a deposit of tokens", &b);
        let (vault, custody) = (nth(&sg, 2, d.vault, 6_100), nth(&sg, 3, d.custody, 6_100));
        let mut pos = nth(&sg, 0, d.position, 6_100);
        let mut now = 6_500i64;
        let mut parts: Vec<OLive<kpf_protocol::token::PartNoteLive>> = vec![];
        for _ in 0..4 {
            now += r.range(100, 900);
            let f = vec![fund_at(xk(&w.f), w.k(), now as u64)];
            let side = r.range(1, 2);
            match r.pick(5) {
                0 => {
                    let Ok((b, x)) = tkb::token_add(&w.lib, &pos, &w.script("KpfBiDeposit"), side, r.range(2, 50) * 10_000_000, w.payer(&w.f, &f)) else { continue };
                    pos = nth(&w.ok("coins added", &b), 0, x, now as u64);
                    *done.entry("add").or_insert(0) += 1;
                }
                1 => {
                    let Some(n) = [xk(&w.a), xk(&w.b), xk(&w.c)].into_iter().find(|k| *k != pos.s.x.a_key && *k != pos.s.x.b_key) else { continue };
                    let Ok((b, x)) = tkb::token_hand_over(&w.lib, &pos, &w.script("KpfBiHandOver"), side, n, 0, w.payer(&w.f, &f)) else { continue };
                    pos = nth(&w.ok("a side handed over", &b), 0, x, now as u64);
                    *done.entry("hand over").or_insert(0) += 1;
                }
                2 | 3 => {
                    // A step of the side `side`, at the first price of a scan that asks for one.
                    let t0 = (now.max(pos.s.x.time_of(3 - side).unwrap()) + 99) / 100 * 100;
                    let pt = r.range(20, 60) * 1_000_000;
                    let toward = if pos.s.x.legs[0].a_long == (side == 1) { -1 } else { 1 };
                    let from = pos.s.x.legs[0].entry / 1_000_000;
                    let found = (1..500).find_map(|d| {
                        let fx = (from + toward * d) * 1_000_000;
                        if fx <= 0 { return None; }
                        pos.s.step(side, 1, &[fx], pt, t0, pos.value as i64).ok()
                    });
                    let Some((st, tk)) = found else { continue };
                    let f = vec![fund_at(xk(&w.f), w.k(), t0 as u64)];
                    let sg = w.ok("a step", &tkb::token_take_state(&w.lib, &pos, &w.script("KpfBiStateTokenWithdraw"), &st, &tk.said(), w.payer(&w.f, &f)).expect("built"));
                    let live = nth(&sg, 0, st, t0 as u64 + 10);
                    now = t0 + 1_310;
                    let f = vec![fund_at(xk(&w.f), w.k(), now as u64)];
                    let sg = w.ok("applied", &tb::bilateral_apply(&w.lib, &live, &w.script("KpfStmtApply"), w.payer(&w.f, &f)).expect("an apply"));
                    let on = pos.s.bound_by(st.kind, side, t0, &st.stater_key);
                    let Some(TakeAfter::Stepped(next, note)) = on.take_after(&tk, t0) else { panic!("a step goes on") };
                    let coins = paid_to(&sg, &pos.s.key_of(3 - side).unwrap());
                    let part = if note.is_some() { 20_000_000 } else { 0 };
                    assert_eq!(pos.s.x.pot() + st.bond, next.x.pot() + coins + part, "every coin of a step");
                    assert_eq!(pos.s.tl.amount, next.tl.amount + note.as_ref().map_or(0, |n| n.v), "every unit of a step");
                    pos = find(&w, &sg, &next.hash(), next, now as u64);
                    if let Some(n) = note {
                        parts.push(find(&w, &sg, &n.hash(), n, now as u64));
                        *done.entry("step paid in tokens").or_insert(0) += 1;
                    } else {
                        *done.entry("step paid in coins").or_insert(0) += 1;
                    }
                }
                _ => {
                    let t0 = (now.max(pos.s.x.time_of(side).unwrap()) + 99) / 100 * 100;
                    let (fx, pt) = (r.range(930, 1_070) * 1_000_000, r.range(20, 50) * 1_000_000);
                    let most = pos.s.take_max(side, &[fx], pt, t0, 0, 0, false);
                    if most < PAY_MIN {
                        continue;
                    }
                    let Ok((st, tk)) = pos.s.take(side, r.range(PAY_MIN, most), &[fx], pt, t0, pos.value as i64, 0, 0, false) else { continue };
                    let f = vec![fund_at(xk(&w.f), w.k(), t0 as u64)];
                    let sg = w.ok("a withdrawal", &tkb::token_take_state(&w.lib, &pos, &w.script("KpfBiStateTokenWithdraw"), &st, &tk.said(), w.payer(&w.f, &f)).expect("built"));
                    let live = nth(&sg, 0, st, t0 as u64 + 10);
                    now = t0 + 1_310;
                    let f = vec![fund_at(xk(&w.f), w.k(), now as u64)];
                    let sg = w.ok("applied", &tb::bilateral_apply(&w.lib, &live, &w.script("KpfStmtApply"), w.payer(&w.f, &f)).expect("an apply"));
                    let Some(TakeAfter::Token(next)) = pos.s.bound_by(st.kind, side, t0, &st.stater_key).take_after(&tk, t0) else { panic!("the token stays") };
                    pos = find(&w, &sg, &next.hash(), next, now as u64);
                    *done.entry("withdrawal").or_insert(0) += 1;
                }
            }
        }
        // The notes of the parts, oldest first, whoever pays them: the vault goes on with the rest.
        let (mut vault, mut custody) = (vault, custody);
        for n in &parts {
            let f = vec![fund_at(xk(&w.c), w.k(), now as u64 + 50)];
            let (b, p) = tkb::token_pay_part(&w.lib, &vault, n, &custody, &w.script("KpfBiPayVaultNote"), tkb::part_coins(&n.s, &xk(&w.c)), w.payer(&w.c, &f)).expect("a part's payment");
            let sg = w.ok("the note of a part paid", &b);
            assert_eq!(units_to(&sg, n.s.to), n.s.v);
            (vault, custody) = (nth(&sg, 3, p.vault, now as u64 + 50), nth(&sg, 2, p.custody, now as u64 + 50));
        }
        let amount = pos.s.tl.amount;
        // The end, by whichever side may.
        let (fx, pt) = (r.range(880, 1_120) * 1_000_000, r.range(20, 60) * 1_000_000);
        let t0 = (now.max(pos.s.x.a_cooldown).max(pos.s.x.b_cooldown) + 99) / 100 * 100;
        let mut left = 0;
        for side in [1, 2] {
            let held = pos.value as i64;
            let Ok((st, tk, e)) = pos.s.close(side, &[fx], pt, t0, held).or_else(|_| pos.s.liq(side, &[fx], pt, t0, held)) else { continue };
            let f = vec![fund_at(xk(&w.f), w.k(), t0 as u64)];
            let sg = w.ok("a token position's end", &tkb::token_state(&w.lib, &pos, &w.script("KpfBiStateToken"), &st, &tk.said(), e.u, w.payer(&w.f, &f)).expect("built"));
            let live = nth(&sg, 0, st, t0 as u64 + 10);
            let f = vec![fund_at(xk(&w.f), w.k(), t0 as u64 + 1_310)];
            let sa = w.ok("applied", &tb::bilateral_apply(&w.lib, &live, &w.script("KpfStmtApply"), w.payer(&w.f, &f)).expect("an apply"));
            let coins = paid_to(&sa, &pos.s.x.a_key) + paid_to(&sa, &pos.s.x.b_key);
            assert_eq!(coins, pos.s.x.pot() + st.bond, "every coin of the pot, and the bond");
            let note = pos.s.bound_by(st.kind, side, t0, &st.stater_key).vault_note(e.u);
            let n = find(&w, &sa, &note.hash(), note, t0 as u64 + 1_310);
            let f = vec![fund_at(xk(&w.c), w.k(), t0 as u64 + 1_400)];
            let (b, _) = tkb::token_pay_vault(&w.lib, &vault, &n, &custody, &w.script("KpfBiPayVaultNote"), w.payer(&w.c, &f)).expect("a payment");
            let sp = w.ok("the vault note paid", &b);
            assert_eq!((units_to(&sp, note.to), units_to(&sp, note.owner)), (e.u, amount - e.u), "every unit, each to its side");
            left += 1;
            *done.entry("end").or_insert(0) += 1;
        }
        *done.entry(["no side ends at once", "one side ends", "either side ends"][left]).or_insert(0) += 1;
    }
    println!("acts: {done:?}");
    for a in ["step paid in tokens", "step paid in coins", "withdrawal", "hand over", "end"] {
        assert!(done.contains_key(a), "the walk took no {a}");
    }
}
