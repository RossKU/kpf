// The world of `auditA24G_h3h4.rs` and its helpers (review A24J).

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

/// `b`'s input `i` with its argument `k` replaced.
fn set_arg(b: &OBuilt, i: usize, k: usize, v: Vec<u8>) -> OBuilt {
    let mut c = b.clone();
    match &mut c.plans[i] {
        kpf_protocol::oracle_build::OPlan::Contract { args, .. } => args[k] = kpf_protocol::tx::Arg::V(silverscript_abi::ArtifactValue::Bytes(v)),
        _ => panic!("input {i} is no script's"),
    }
    c
}
