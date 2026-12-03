//! Review T35 (3 December 2026; one reviewer): `KpfStmtVoid` as `7186434` and `9ddee78` changed it (855 to 1,000 bytes:
//! a statement that landed late on a bilateral position, before its stater may state again, loses a tenth of its stake,
//! a twentieth to whoever ends it and a twentieth to the other side), read against the engine, and the T34 correction of
//! the merge's coin at the engine. Every engine verdict here is the rusty-kaspa engine's (`kpf_protocol::verify`).
//!
//! What runs: the model (`Statement::void_rule`, `void_split`) against the engine over random statements of every form
//! (bilateral, 138 bytes, other kinds, `NOTE_BACK` kinds), bonds from the least to 2,000 KAS with odd sompi, landings
//! ahead, in time, late, at the window's edge and beyond, enders of every party, each output a sompi short and each
//! key swapped; real `KpfBiState` statements of both sides and of kinds 2 to 4; two voids in one transaction and a void
//! beside a statement; the side cooldown's rounds; the lock time and the signature of a statement; the partition of a
//! statement's landing between `KpfStmtApply` and `KpfStmtVoid` at its edges and at the mark of a statement that stands
//! again; what a void weighs in the mass a block counts (the fee part B pays it at); and a bundled statement that the
//! watch's reader (`bwatch::made_of`) cannot rebuild.
//!
//! Tests whose name says `defect` assert what the code does today and say what would be right.

use kaspa_consensus_core::hashing::sighash_type::SIG_HASH_ALL;
use kaspa_consensus_core::tx::{CovenantBinding, TransactionId, TransactionOutpoint, TransactionOutput};
use kaspa_consensus_core::Hash;
use kpf_protocol::bilateral::*;
use kpf_protocol::bilateral_build::{self as tb, bilateral_lib_genesis, bilateral_lib_scripts};
use kpf_protocol::cmarket::CMarket;
use kpf_protocol::committee::blake2b;
use kpf_protocol::cross::{XTerms, SIDE_A, SIDE_B};
use kpf_protocol::oracle_build::{OBuilt, OLive, OPlan, OSigned};
use kpf_protocol::state::{LONG, SHORT};
use kpf_protocol::thin::{other_side, VoidRule, BILATERAL_SHOWN, LATE_AGAIN, LATE_CUT};
use kpf_protocol::thin_build::{self as thb, hash_spk, LibScript, Payer, VOID_OUTPUT_MIN};
use kpf_protocol::tx::{bv, iv, p2pk_spk, Arg, FeeMode, KeySet, KeyUtxo, MIN_FEE_RATE};
use secp256k1::{Keypair, Secp256k1, SecretKey};

const KAS: i64 = 100_000_000;
const SC: i64 = 100_000_000;
const P10: i64 = 1_000_000_000;
const T0: i64 = 6_500;
const MD: i64 = 100;
const DP: i64 = 600;
const WINDOW: i64 = 2 * (MD + 2 * DP);
const NOTE_BACK: i64 = kpf_protocol::reserve::NOTE_BACK;
const VIABLE: i64 = kpf_protocol::oracle::VIABLE_OUTPUT_MIN as i64;

fn kp(seed: u8) -> Keypair {
    Keypair::from_secret_key(&Secp256k1::new(), &SecretKey::from_slice(&[seed; 32]).expect("a secret key"))
}
fn xk(k: &Keypair) -> [u8; 32] {
    k.x_only_public_key().0.serialize()
}
fn op(n: u32) -> TransactionOutpoint {
    let mut b = [0u8; 32];
    b[..4].copy_from_slice(&n.to_le_bytes());
    b[31] = 0x35;
    TransactionOutpoint { transaction_id: TransactionId::from_bytes(b), index: 0 }
}
fn fund_at(key: [u8; 32], n: u32, daa: u64) -> KeyUtxo {
    KeyUtxo { outpoint: op(100_000 + n), amount: 1_000 * KAS as u64, daa, key }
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
}

impl W {
    fn script(&self, name: &str) -> LibScript {
        self.scripts.iter().find(|s| s.s == name).cloned().unwrap_or_else(|| panic!("{name}"))
    }
    fn payer<'a>(&self, who: &Keypair, funds: &'a [KeyUtxo]) -> Payer<'a> {
        Payer { funds, change_to: xk(who), rate: MIN_FEE_RATE }
    }
    fn who_of(&self, key: &[u8; 32]) -> &Keypair {
        [&self.a, &self.b, &self.c, &self.f].into_iter().find(|k| xk(k) == *key).expect("a key of the world")
    }
    fn tpl(&self) -> BilateralTerms {
        BilateralTerms { t: terms(), market: self.market.id(), committee: self.market.committee_id, scale: SC, price_max: self.market.p.price_max, dispute_period: DP, bond_bps: 1_000 }
    }
    /// `long` long `units` units at `x` against `short`, margins `lm` and `sm`, at the testnet's terms (max delay 100,
    /// dispute period 600, bond 10 % of twice the lesser margin).
    fn pos(&self, long: &Keypair, short: &Keypair, units: i64, x: i64, lm: i64, sm: i64) -> Bilateral {
        let t = self.tpl();
        let l = BilateralOrder { tpl: t.hash(), owner: xk(long), direction: LONG, left: units * SC, price: x, margin: lm, tip: 0, counter_margin: 0, margin_cap: 0, min_fill: 0, expiry: 0 };
        let s = BilateralOrder { owner: xk(short), direction: SHORT, margin: sm, ..l };
        bilateral_match(&t, &l, lm, &s, sm, units * SC, x).expect("the model's match").position
    }
    fn live(&self, x: &Bilateral, id: Hash, n: u32, daa: u64) -> OLive<Bilateral> {
        OLive { value: x.pot() as u64, s: x.clone(), id: Some(id), op: op(n), daa }
    }
    /// `st` stated on `on` by its stater's key (`KpfBiState`), signed and run; live as landed at `landed`.
    fn stated(&self, on: &OLive<Bilateral>, st: &Statement, said: &[u8], landed: u64, n: u32) -> (OSigned, OLive<Statement>) {
        let who = self.who_of(&st.stater_key);
        let f = [fund_at(xk(who), n, 6_000)];
        let b = tb::bilateral_state(&self.lib, on, &self.script("KpfBiState"), st, said, self.payer(who, &f)).expect("a statement");
        let sg = ok("stated", &b, &self.keys);
        let o = &sg.tx.outputs[0];
        let live = OLive { s: *st, value: o.value, id: o.covenant.map(|c| c.covenant_id), op: TransactionOutpoint { transaction_id: sg.tx.id(), index: 0 }, daa: landed };
        (sg, live)
    }
}

fn terms() -> XTerms {
    XTerms { term: 6_048_000, mmr_bps: 500, g_bps: 50, liq_fee_bps: 50, keeper_fee_min: 10_000_000, carrier: 20_000_000, idle_daa: 864_000, grace_daa: 100, late_daa: MD, quiet_daa: 20 }
}

fn world() -> W {
    let (a, b, c, f) = (kp(1), kp(2), kp(3), kp(9));
    let mut keys = KeySet::new();
    for k in [&a, &b, &c, &f] {
        keys.add_keypair(*k);
    }
    let cid = Hash::from_bytes([0x53; 32]);
    let market = CMarket::testnet(cid.as_bytes(), [0xc0; 32]);
    let funds = vec![fund_at(xk(&f), 1, 6_000)];
    let (g, lib) = bilateral_lib_genesis(1, 10 * KAS as u64, None, Payer { funds: &funds, change_to: xk(&f), rate: MIN_FEE_RATE }).expect("genesis");
    let gs = g.sign(&keys).expect("genesis signed");
    let scripts = bilateral_lib_scripts(&gs.tx, 6_000);
    W { a, b, c, f, keys, lib, scripts, oid: Hash::from_bytes([0x52; 32]), market }
}

fn run(b: &OBuilt, keys: &KeySet) -> Result<OSigned, String> {
    let sg = b.sign(keys).map_err(|e| format!("builder: {e}"))?;
    let v = kpf_protocol::verify::verify(&sg.tx, &sg.entries);
    if v.is_ok() {
        Ok(sg)
    } else {
        Err(format!("engine: {:?}", v.errors()))
    }
}
fn ok(what: &str, b: &OBuilt, keys: &KeySet) -> OSigned {
    run(b, keys).unwrap_or_else(|e| panic!("{what}: {e}"))
}
/// The verdict of input `i`'s script on the signed `sg` changed by `f` (the void's script inputs are signed by nobody).
fn takes(sg: &OSigned, i: usize, f: impl Fn(&mut kaspa_consensus_core::tx::Transaction)) -> bool {
    let mut t = sg.tx.clone();
    f(&mut t);
    kpf_protocol::verify::run_inputs(&t, &sg.entries, kpf_protocol::verify::Meter::Unlimited)[i].is_ok()
}
fn takes_landed(sg: &OSigned, i: usize, daa: u64, f: impl Fn(&mut kaspa_consensus_core::tx::Transaction)) -> bool {
    let mut t = sg.tx.clone();
    f(&mut t);
    let mut e = sg.entries.clone();
    e[0].block_daa_score = daa;
    kpf_protocol::verify::run_inputs(&t, &e, kpf_protocol::verify::Meter::Unlimited)[i].is_ok()
}
fn paid(sg: &OSigned, key: &[u8; 32]) -> i64 {
    sg.tx.outputs.iter().filter(|o| o.script_public_key == p2pk_spk(key)).map(|o| o.value as i64).sum()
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
        lo + (self.next() % ((hi - lo + 1) as u64)) as i64
    }
    fn pick<T: Copy>(&mut self, v: &[T]) -> T {
        v[(self.next() % v.len() as u64) as usize]
    }
}

/// A withdrawal of `amount` by `side` at `p` of the time `t0`, as given, whatever the model refuses of it.
fn raw_take(x: &Bilateral, side: i64, amount: i64, p: i64, t0: i64, held: i64) -> (Statement, PosWithdraw) {
    let tk = PosWithdraw { side, amount, rows: x.trace(&[p]), skip: 0, leave: None };
    let key = x.key_of(side).expect("a side");
    let b = x.bound(KIND_POSITION_WITHDRAW, side, t0);
    let after = b.took(side, amount, &tk.rows).expect("taken");
    let outs = Outs::of(&[Out { key: false, to: after.hash(), value: held - amount }, Out { key: true, to: key, value: amount }]).expect("outs");
    (Statement { position: b.hash(), dispute_period: x.dispute_period, max_delay: x.t.late_daa, kind: KIND_POSITION_WITHDRAW, t0, arg: tk.arg(), outs, bond: x.bond_of(side), stater_key: key, held }, tk)
}

/// The bytes a void is shown of a bilateral position made by hand: the fixed part's push, side A's key and side B's,
/// each pushed, then the rest of 183 bytes.
fn bilateral_bytes(a: [u8; 32], b: [u8; 32], seed: u8) -> Vec<u8> {
    [vec![0x20], vec![seed; 32], vec![0x20], a.to_vec(), vec![0x20], b.to_vec(), vec![seed; 183 - 66]].concat()
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Form {
    Bilateral,
    Plain,
    Other,
}

/// What `KpfStmtVoid` asks of each output it reads (value at the least, script), from the end: the stater's two before
/// the last, the rest's before it, the ender's last (as the script reads them, `m = outputs - 1 - 4 * j`).
fn asked(st: &Statement, landed: u64, bilateral: bool, sink: &kaspa_consensus_core::tx::ScriptPublicKey, ender: [u8; 32]) -> Vec<(usize, i64, kaspa_consensus_core::tx::ScriptPublicKey)> {
    let (back, half, rest) = st.void_split(landed, bilateral);
    let mut v = vec![];
    let lost = st.bond - back;
    if st.bond > lost {
        v.push((2, back, p2pk_spk(&st.stater_key)));
    }
    if half > 0 {
        v.push((1, rest, sink.clone()));
        v.push((0, half, p2pk_spk(&ender)));
    }
    v
}

// ================================================================================== 1. the money, at random

/// Part 1, the money to the sompi: 1,200 statements made by hand of every form, ended at the engine, against the model.
/// Each: the outputs the builder writes are the model's split (topped up to `VOID_OUTPUT_MIN` where a tenth is lost, to
/// `VIABLE_OUTPUT_MIN` where the stake is); the position restored at output 0 holding the bond less; the copy its fee;
/// the inputs' value the outputs' and the fee; each output the script asks at its value taken and a sompi short
/// refused; each asked output's key swapped with another party's (stater, other side, ender, the burn) refused where
/// the keys differ; a landing in time refused whatever the outputs. Bonds: the least, odd sompi above it, up to 2,000
/// KAS, `NOTE_BACK` and beyond of kinds 8 and 13; landings a block ahead to far ahead, in time, a block late, at the
/// window's edge, a block beyond, far beyond; enders a third key, the stater, the other side.
#[test]
fn t35_money_random() {
    let w = world();
    let void = w.script("KpfStmtVoid");
    let burn = kpf_protocol::lock::burn_spk();
    let mut r = Rng(0x7e35_0000_0000_0001);
    let (mut taken, mut refused_in_time, mut forged, mut by_rule, mut unminable) = (0usize, 0usize, 0usize, [0usize; 4], 0usize);
    for n in 0..3_000u32 {
        let form = r.pick(&[Form::Bilateral, Form::Bilateral, Form::Bilateral, Form::Plain, Form::Other]);
        let kind = match form {
            Form::Other => r.pick(&[5i64, 7, 8, 9, 10, 11, 12, 13, 14, 15]),
            _ => r.pick(&[2i64, 3, 4]),
        };
        let bond = match r.next() % 6 {
            0 => NOTE_MIN,
            1 => NOTE_MIN + r.range(1, 999),
            2 => r.range(NOTE_MIN, 20 * KAS),
            3 => r.range(20 * KAS, 2_000 * KAS),
            4 if kind == 8 || kind == 13 => NOTE_BACK + NOTE_MIN + r.range(0, 3) * NOTE_MIN + r.range(0, 99),
            _ => r.range(NOTE_MIN, 4 * KAS) | 1,
        };
        let t0 = 100 * r.range(60, 90);
        let landed = match r.next() % 8 {
            0 => t0 - 1,
            1 => t0 - r.range(2, 5_000).min(t0),
            2 => t0 + r.range(0, MD),
            3 => t0 + MD + 1,
            4 => t0 + WINDOW,
            5 => t0 + WINDOW + 1,
            6 => t0 + r.range(MD + 1, WINDOW),
            _ => t0 + r.range(WINDOW + 1, 50_000),
        };
        // The stater is A's key, side A or side B of the position shown; the other side B's key.
        let stater = xk(&w.a);
        let stater_is_b = r.next() % 2 == 1;
        let (ka, kb) = if stater_is_b { (xk(&w.b), stater) } else { (stater, xk(&w.b)) };
        let other = xk(&w.b);
        let shown: Vec<u8> = match form {
            Form::Bilateral => bilateral_bytes(ka, kb, (n % 251) as u8),
            Form::Plain => [vec![0x20], vec![(n % 251) as u8; 170]].concat(),
            Form::Other => vec![],
        };
        let position = if shown.is_empty() { [(n % 251) as u8; 32] } else { blake2b(&shown) };
        let held = r.range(NOTE_MIN, 50 * KAS);
        let st = Statement { position, dispute_period: DP, max_delay: MD, kind, t0, arg: [0x42; 32], outs: Outs::of(&[Out { key: true, to: stater, value: held }]).unwrap(), bond, stater_key: stater, held };
        let bilateral = form == Form::Bilateral;
        if bilateral {
            assert_eq!(other_side(&shown, &stater), Some(other));
        }
        // Whoever ends it: a third key, the stater, the other side.
        let ender_k = match r.next() % 3 {
            0 => w.f,
            1 => w.a,
            _ => w.b,
        };
        let ender = xk(&ender_k);
        let lv = OLive { s: st, value: (held + bond) as u64, id: Some(w.oid), op: op(n + 1), daa: landed as u64 };
        let f = [fund_at(ender, 5_000 + n, 6_000)];
        let built = thb::stated_void_shown(&w.lib, &lv, &shown, &void, ender, w.payer(&ender_k, &f));
        if st.in_time(landed as u64) {
            assert!(built.is_err(), "case {n}: in time, the builder refuses");
            // Whatever outputs: a void built for a landing ahead and shown landed in time is refused by the script.
            let ahead = thb::stated_void_shown(&w.lib, &OLive { daa: (t0 - 1) as u64, ..lv }, &shown, &void, ender, w.payer(&ender_k, &f)).expect("built ahead");
            let sg = ahead.sign(&w.keys).expect("signed");
            assert!(!takes_landed(&sg, 1, landed as u64, |_| {}), "case {n}: in time ({landed} of {t0}), the script refuses the void");
            refused_in_time += 1;
            continue;
        }
        let rule = st.void_rule(landed as u64, bilateral);
        let b = match built {
            Ok(b) => b,
            // (T35-1: three small outputs and a small position weigh past the block's storage limit.)
            Err(e) if e.to_string().contains("too small to be mined") => {
                assert!(rule == VoidRule::LateBilateral && held < 26 * KAS / 100, "case {n}: a void no block takes, {rule:?}, held {held}: {e}");
                unminable += 1;
                continue;
            }
            Err(e) => panic!("case {n}: {e}"),
        };
        let sg = ok(&format!("case {n}"), &b, &w.keys);
        taken += 1;
        by_rule[rule as usize] += 1;
        let (back, half, rest) = st.void_split(landed as u64, bilateral);
        let lost = bond - back;
        assert_eq!(lost, if rule == VoidRule::LateBilateral { (bond - kpf_protocol::reserve::note_back(kind, bond)) / LATE_CUT } else { bond - kpf_protocol::reserve::note_back(kind, bond) }, "case {n}");
        let m = sg.tx.outputs.len() - 1;
        let sink = if rule == VoidRule::LateBilateral { p2pk_spk(&other) } else { burn.clone() };
        let least = if rule == VoidRule::LateBilateral { VOID_OUTPUT_MIN as i64 } else { VIABLE };
        // The builder's outputs, the model's split.
        assert_eq!((sg.tx.outputs[0].script_public_key.clone(), sg.tx.outputs[0].value as i64), (hash_spk(&w.lib, &position), held), "case {n}: the position restored, the bond less");
        assert_eq!(sg.tx.outputs[1].value, void.value + 200_000, "case {n}: the copy its fee");
        if half > 0 {
            assert_eq!((sg.tx.outputs[m].script_public_key.clone(), sg.tx.outputs[m].value as i64), (p2pk_spk(&ender), half.max(least)), "case {n}: the ender's");
            assert_eq!((sg.tx.outputs[m - 1].script_public_key.clone(), sg.tx.outputs[m - 1].value as i64), (sink.clone(), rest.max(least)), "case {n}: the rest's");
        }
        if bond > lost {
            let k = m - 2;
            assert_eq!((sg.tx.outputs[k].script_public_key.clone(), sg.tx.outputs[k].value as i64), (p2pk_spk(&stater), back.max(VIABLE)), "case {n}: the stater's");
        }
        let ins: u64 = sg.entries.iter().map(|e| e.amount).sum();
        let outs: u64 = sg.tx.outputs.iter().map(|o| o.value).sum();
        assert_eq!(ins, outs + sg.fee, "case {n}: value conserved");
        // The script, output by output.
        let want = asked(&st, landed as u64, bilateral, &sink, ender);
        for (from_end, v, _) in &want {
            let k = m - from_end;
            let v = *v as u64;
            assert!(takes(&sg, 1, |t| t.outputs[k].value = v), "case {n}: output {k} at what the script asks");
            assert!(!takes(&sg, 1, |t| t.outputs[k].value = v - 1), "case {n}: output {k} a sompi short");
            forged += 2;
        }
        let parties = [p2pk_spk(&stater), p2pk_spk(&other), p2pk_spk(&ender), burn.clone(), p2pk_spk(&xk(&w.c))];
        for (from_end, _, spk) in &want {
            let k = m - from_end;
            for p in &parties {
                if p != spk {
                    assert!(!takes(&sg, 1, |t| t.outputs[k].script_public_key = p.clone()), "case {n}: output {k}'s key swapped");
                    forged += 1;
                }
            }
        }
        if want.len() >= 2 && sink != p2pk_spk(&ender) {
            assert!(!takes(&sg, 1, |t| t.outputs.swap(m, m - 1)), "case {n}: the ender's and the rest's swapped");
            forged += 1;
        }
    }
    println!("t35 money: {taken} voids taken (ahead {}, late bilateral {}, beyond {}, late other {}), {refused_in_time} in time refused, {unminable} late bilateral voids of a small position no block takes, {forged} forgeries refused or taken as asked", by_rule[0], by_rule[1], by_rule[2], by_rule[3]);
    assert!(taken >= 2_500 && by_rule.iter().all(|k| *k >= 150), "{by_rule:?}");
}

/// Part 1, real statements: `KpfBiState` of both sides and of kinds 2 to 4 (A's and B's withdrawals and closes, B's
/// liquidation of A and A's of B), each landed late within the window and ended by a third key: the stater has nine
/// tenths, the side that did not state a twentieth, whoever ends it a twentieth; a liquidation's twentieth goes to the
/// side liquidated. The keys read where the script reads them (`A_KEY_AT`, `B_KEY_AT`) are the position's.
#[test]
fn t35_real_statements_both_sides() {
    let w = world();
    let void = w.script("KpfStmtVoid");
    let x = w.pos(&w.a, &w.b, 10, P10, 20 * KAS, 20 * KAS);
    let on = w.live(&x, w.oid, 10, 6_000);
    let held = on.value as i64;
    let p = P10 * 11 / 10;
    let low = P10 * 8 / 10;
    let cases: Vec<(&str, Statement, Vec<u8>)> = vec![
        ("A withdraws", x.take(SIDE_A, KAS, &[p], T0, held).map(|(s, t)| (s, t.said())).unwrap()),
        ("B withdraws", x.take(SIDE_B, KAS, &[P10 * 95 / 100], T0, held).map(|(s, t)| (s, t.said())).unwrap()),
        ("A closes", x.leave(SIDE_A, &[p], T0, held).map(|(s, t, _)| (s, t.said())).unwrap()),
        ("B closes", x.leave(SIDE_B, &[p], T0, held).map(|(s, t, _)| (s, t.said())).unwrap()),
        ("B liquidates A", x.liq(SIDE_A, &[low], T0, held).map(|(s, t, _)| (s, t.said())).unwrap()),
        ("A liquidates B", x.liq(SIDE_B, &[P10 * 12 / 10], T0, held).map(|(s, t, _)| (s, t.said())).unwrap()),
    ]
    .into_iter()
    .map(|(w, (s, t))| (w, s, t))
    .collect();
    for (i, (what, st, said)) in cases.iter().enumerate() {
        let (_, s) = w.stated(&on, st, said, (T0 + MD + 1) as u64, 20 + i as u32);
        let side = PosWithdraw::read(said).unwrap().side;
        let bound = x.bound(st.kind, side, st.t0);
        assert_eq!(bound.hash(), st.position, "{what}: the position the statement binds");
        let shown = tb::bilateral_shown(&bound);
        assert_eq!(shown.len(), BILATERAL_SHOWN);
        let other = if st.stater_key == x.a_key { x.b_key } else { x.a_key };
        assert_eq!(other_side(&shown, &st.stater_key), Some(other), "{what}");
        let sg = ok(what, &tb::bilateral_void(&w.lib, &s, &bound, &void, xk(&w.c), w.payer(&w.c, &[fund_at(xk(&w.c), 40 + i as u32, 6_000)])).unwrap(), &w.keys);
        let m = sg.tx.outputs.len() - 1;
        let (back, half, rest) = st.void_split(s.daa, true);
        assert_eq!((back, half + rest), (st.bond - st.bond / 10, st.bond / 10), "{what}");
        assert_eq!((&sg.tx.outputs[m - 2].script_public_key, &sg.tx.outputs[m - 1].script_public_key, &sg.tx.outputs[m].script_public_key), (&p2pk_spk(&st.stater_key), &p2pk_spk(&other), &p2pk_spk(&xk(&w.c))), "{what}");
        assert!(!takes(&sg, 1, |t| t.outputs[m - 1].script_public_key = p2pk_spk(&st.stater_key)), "{what}: the other side's twentieth to the stater");
        println!("t35 real: {what}: bond {} KAS, stater {} back, other side {}, ender {}", st.bond as f64 / KAS as f64, back, rest, half);
    }
}

// ================================================================================== 2. places of the outputs

/// Two built transactions of the shape `[object, copy, funding...] -> [object, copy, change, tail...]` made one: the
/// objects at inputs 0 and 1, their copies at 2 and 3, the first's funding after; the first object's outputs read at
/// `m = n - 1` and the second's at `n - 5` (`4 * j`), a filler between.
fn merged(b1: &OBuilt, b2: &OBuilt, tail1: usize, tail2: usize) -> OBuilt {
    let mut m = b1.clone();
    let pick = |b: &OBuilt, i: usize| (b.tx.inputs[i].clone(), b.entries[i].clone(), b.plans[i].clone(), b.input_labels[i].clone());
    let mut ins = vec![pick(b1, 0), pick(b2, 0), pick(b1, 1), pick(b2, 1)];
    for i in 2..b1.tx.inputs.len() {
        ins.push(pick(b1, i));
    }
    // The objects name their copies; the copies name their objects.
    for (k, (l, who)) in [(0usize, (2i64, 0u8)), (1, (3, 1)), (2, (0, 0)), (3, (0, 1))] {
        if let OPlan::Contract { args, entry, .. } = &mut ins[k].2 {
            if *entry == "go" {
                args[0] = iv(l);
            } else {
                let mut b = vec![0u8; 24];
                for p in 0..3 {
                    b[8 * p] = who;
                }
                args[0] = bv(&b);
            }
        }
    }
    let bind = |o: &TransactionOutput, a: u16| TransactionOutput { covenant: o.covenant.map(|c| CovenantBinding { authorizing_input: a, covenant_id: c.covenant_id }), ..o.clone() };
    let change = b1.tx.outputs[b1.change.expect("a change")].clone();
    let mut outs = vec![(bind(&b1.tx.outputs[0], 0), b1.output_labels[0].clone()), (bind(&b2.tx.outputs[0], 1), b2.output_labels[0].clone()), (bind(&b1.tx.outputs[1], 2), b1.output_labels[1].clone()), (bind(&b2.tx.outputs[1], 3), b2.output_labels[1].clone()), (change.clone(), "change".to_string())];
    let n2 = b2.tx.outputs.len();
    for k in n2 - tail2..n2 {
        outs.push((b2.tx.outputs[k].clone(), b2.output_labels[k].clone()));
    }
    if tail2 > 0 {
        // (The second's last output is at n - 5, so n is four past it; the first's tail is the last `tail1`.)
        let n = outs.len() + 4;
        while outs.len() < n - tail1 {
            outs.push((TransactionOutput { value: 100_000_000, script_public_key: change.script_public_key.clone(), covenant: None }, "filler".to_string()));
        }
    }
    let n1 = b1.tx.outputs.len();
    for k in n1 - tail1..n1 {
        outs.push((b1.tx.outputs[k].clone(), b1.output_labels[k].clone()));
    }
    m.tx.inputs = ins.iter().map(|x| x.0.clone()).collect();
    m.entries = ins.iter().map(|x| x.1.clone()).collect();
    m.plans = ins.iter().map(|x| x.2.clone()).collect();
    m.input_labels = ins.iter().map(|x| x.3.clone()).collect();
    m.tx.outputs = outs.iter().map(|x| x.0.clone()).collect();
    m.output_labels = outs.iter().map(|x| x.1.clone()).collect();
    m.change = Some(4);
    m.created = vec![];
    m
}

/// Part 1, the places: two late bilateral statements (made by hand, of two registries' ids) voided in one transaction
/// by one sender, each copy reading its own outputs at `n - 1 - 4 * j`: taken, each stater, other side and ender paid
/// as alone. The two statements' outputs swapped between their places: refused. The two objects under one id: refused
/// (one object an id). The first's stater's output left out and the second's made to serve it (one key, both staters):
/// refused, so no output pays two scripts.
#[test]
fn t35_two_voids_one_transaction() {
    let w = world();
    let void = w.script("KpfStmtVoid");
    let void2 = LibScript { op: op(77_777), ..void.clone() };
    let mk = |seed: u8, bond: i64, id: Hash, n: u32, s: &LibScript| {
        let stater = xk(&w.a);
        let shown = bilateral_bytes(stater, [seed; 32], seed);
        let st = Statement { position: blake2b(&shown), dispute_period: DP, max_delay: MD, kind: 2, t0: T0, arg: [0x42; 32], outs: Outs::of(&[Out { key: true, to: stater, value: 5 * KAS }]).unwrap(), bond, stater_key: stater, held: 5 * KAS };
        let lv = OLive { s: st, value: (5 * KAS + bond) as u64, id: Some(id), op: op(n), daa: (T0 + 101) as u64 };
        let b = thb::stated_void_shown(&w.lib, &lv, &shown, s, xk(&w.f), w.payer(&w.f, &[fund_at(xk(&w.f), n, 6_000)])).unwrap();
        (st, b)
    };
    let (s1, b1) = mk(0x61, 4 * KAS, Hash::from_bytes([0x71; 32]), 300, &void);
    let (s2, b2) = mk(0x62, 2 * KAS + 7, Hash::from_bytes([0x72; 32]), 301, &void2);
    let both = merged(&b1, &b2, 3, 3);
    let sg = ok("two voids in one transaction", &both, &w.keys);
    let n = sg.tx.outputs.len();
    let at = |k: usize| (sg.tx.outputs[k].script_public_key.clone(), sg.tx.outputs[k].value as i64);
    assert_eq!(at(n - 3), (p2pk_spk(&xk(&w.a)), s1.bond - s1.bond / 10));
    assert_eq!(at(n - 7), (p2pk_spk(&xk(&w.a)), s2.bond - s2.bond / 10));
    assert_eq!(at(n - 2).0, p2pk_spk(&[0x61; 32]));
    assert_eq!(at(n - 6).0, p2pk_spk(&[0x62; 32]));
    // The two tails swapped: refused by both copies.
    let mut t = both.clone();
    for k in 0..3 {
        t.tx.outputs.swap(n - 1 - k, n - 5 - k);
    }
    assert!(run(&t, &w.keys).is_err(), "the tails swapped");
    // One output for both staters: the first's stater output removed, the second's raised to both: refused.
    let mut t = both.clone();
    t.tx.outputs[n - 7].value += t.tx.outputs[n - 3].value;
    t.tx.outputs[n - 3] = TransactionOutput { value: 100_000_000, script_public_key: p2pk_spk(&xk(&w.f)), covenant: None };
    assert!(run(&t, &w.keys).is_err(), "one output for two staters");
    // Both objects under one id: refused.
    let (_, b3) = mk(0x63, 4 * KAS, Hash::from_bytes([0x71; 32]), 302, &void2);
    assert!(run(&merged(&b1, &b3, 3, 3), &w.keys).is_err(), "two objects of one id");
    // A void beside a statement on another position (another id) in one transaction: taken.
    let x = w.pos(&w.a, &w.b, 10, P10, 20 * KAS, 20 * KAS);
    let on = w.live(&x, Hash::from_bytes([0x73; 32]), 303, 6_000);
    let (st, tk) = x.take(SIDE_A, KAS, &[P10], T0 + 1_000, on.value as i64).unwrap();
    let bs = tb::bilateral_state(&w.lib, &on, &w.script("KpfBiState"), &st, &tk.said(), w.payer(&w.a, &[fund_at(xk(&w.a), 304, 6_000)])).unwrap();
    let beside = merged(&b1, &bs, 3, 0);
    ok("a void beside a statement", &beside, &w.keys);
}

// ================================================================================== 3. the window and the cooldown

/// Part 1, the window and the side cooldown, at the engine with `KpfBiState`. A fresh position (both sides' times 0), the
/// chain at T = 100,000 (side A's time banked): A's withdrawal of T - 2,600 lands at T (late, at the window's edge:
/// nine tenths back), its time written T + 1; A's next of T + 100 lands at T + 201 (late: nine tenths back), 201 DAA
/// after the first; the next of T + 2,700 is refused (its time written T + 2,701) and of T + 2,800 taken, landing at
/// T + 2,901. So two in quick succession, then one in 2,700 DAA (the grid rounds 2,601 up). B's own times are B's: a
/// pair of sides doubles it, and the other side's statements do not move A's time. A merge takes each side's later
/// time and a hand-over writes the later of it and its landing and a max delay, so no step lowers a side's time. The
/// most refunded late rounds of one side in an hour (36,000 DAA) by the rule: 15.
#[test]
fn t35_window_rounds() {
    let w = world();
    let void = w.script("KpfStmtVoid");
    let x = w.pos(&w.a, &w.b, 10, P10, 20 * KAS, 20 * KAS);
    let t = 100_000i64;
    let mut on = w.live(&x, w.oid, 50, 6_000);
    let mut landings = vec![];
    for (k, (t0, land)) in [(t - WINDOW, t), (t + 100, t + 201)].into_iter().enumerate() {
        let (st, tk) = on.s.take(SIDE_A, KAS, &[P10], t0, on.value as i64).unwrap();
        let (_, s) = w.stated(&on, &st, &tk.said(), land as u64, 51 + 2 * k as u32);
        assert_eq!(st.void_rule(land as u64, true), VoidRule::LateBilateral, "round {k}");
        let bound = on.s.bound(st.kind, SIDE_A, t0);
        let sg = ok("void", &tb::bilateral_void(&w.lib, &s, &bound, &void, xk(&w.c), w.payer(&w.c, &[fund_at(xk(&w.c), 52 + 2 * k as u32, 6_000)])).unwrap(), &w.keys);
        assert_eq!(paid(&sg, &xk(&w.a)), st.bond - st.bond / 10, "round {k}: nine tenths back");
        landings.push(land);
        on = OLive { s: bound.clone(), value: sg.tx.outputs[0].value, id: on.id, op: TransactionOutpoint { transaction_id: sg.tx.id(), index: 0 }, daa: land as u64 + 1 };
        assert_eq!(on.s.a_cooldown, t0 + WINDOW + 1, "round {k}: A's time written");
    }
    // The third: of T + 2,700 refused by KpfBiState (before A's time T + 2,701), of T + 2,800 taken.
    let states = |t0: i64, n: u32| {
        let (st, tk) = raw_take(&on.s, SIDE_A, KAS, P10, t0, on.value as i64);
        let b = tb::bilateral_state(&w.lib, &on, &w.script("KpfBiState"), &st, &tk.said(), w.payer(&w.a, &[fund_at(xk(&w.a), n, 6_000)])).unwrap();
        run(&b, &w.keys).is_ok()
    };
    assert!(!states(t + 2_700, 60), "a statement before A's time written is refused");
    assert!(states(t + 2_800, 63), "at its time written, taken");
    let (st3, tk3) = on.s.take(SIDE_A, KAS, &[P10], t + 2_800, on.value as i64).unwrap();
    w.stated(&on, &st3, &tk3.said(), (t + 2_901) as u64, 61);
    landings.push(t + 2_901);
    assert_eq!((landings[1] - landings[0], landings[2] - landings[1]), (201, 2_700));
    // B's time is B's: B states at once, A's statement having moved nothing of B's.
    let (sb, tkb) = on.s.take(SIDE_B, KAS, &[P10], t + 300, on.value as i64).unwrap();
    w.stated(&on, &sb, &tkb.said(), (t + 401) as u64, 62);
    // No step lowers a side's time: a merge takes the later; a hand-over the later of it and its landing and a max delay.
    let fresh = w.pos(&w.a, &w.b, 1, P10, 2 * KAS, 2 * KAS);
    let merged = Bilateral::merge(&Shown { x: &on.s, held: on.value as i64, landed: on.daa as i64 }, &Shown { x: &fresh, held: fresh.pot(), landed: 6_000 }, i64::MAX, By::Both).unwrap();
    assert_eq!(merged.a_cooldown, on.s.a_cooldown);
    let handed = on.s.passed(SIDE_A, xk(&w.f), on.daa as i64, on.s.a_cooldown, on.value as i64).unwrap();
    assert!(handed.a_cooldown >= on.s.a_cooldown);
    // The most refunded late rounds of one side in 36,000 DAA, greedily: the first at its window's edge, each next of
    // the first grid time at or after the side's time, landing a max delay and a block after it.
    let (mut time, mut now, mut k) = (0i64, t, 0);
    let end = t + 36_000;
    loop {
        let t0 = ((time.max(now - WINDOW) + 99) / 100) * 100;
        let land = (t0 + MD + 1).max(now);
        if land > end || land - t0 > WINDOW {
            break;
        }
        k += 1;
        time = t0 + WINDOW + 1;
        now = land + 1;
    }
    println!("t35 window: refunded late rounds of one side in an hour, at most {k}; the first landings {landings:?}");
    assert_eq!(k, 15);
}

// ================================================================================== 4. an honest stater is never ahead

/// Part 1: a statement the tool builds (`bilateral_state`) carries a lock time of its `t0` and every input a sequence of
/// 0, and its stater's signature is of the whole (SIGHASH_ALL, which covers the lock time and every output). The lock
/// time changed after signing: the statement's script refuses it (its `checkSig`), and so does the funding's. So no
/// carrier makes it land before its time. The engine itself applies no lock time: the transaction's scripts run the
/// same whatever its landing (`verify` has no finality rule), so "never ahead" rests on the node's rule of a lock time
/// below 500,000,000,000 (a DAA score; a transaction is final in a block of a greater DAA score unless every input's
/// sequence is the most), not on anything the engine here checks.
#[test]
fn t35_never_ahead() {
    let w = world();
    let x = w.pos(&w.a, &w.b, 10, P10, 20 * KAS, 20 * KAS);
    let on = w.live(&x, w.oid, 70, 6_000);
    let (st, tk) = x.take(SIDE_A, KAS, &[P10], T0, on.value as i64).unwrap();
    let b = tb::bilateral_state(&w.lib, &on, &w.script("KpfBiState"), &st, &tk.said(), w.payer(&w.a, &[fund_at(xk(&w.a), 71, 6_000)])).unwrap();
    let sg = ok("stated", &b, &w.keys);
    assert_eq!(sg.tx.lock_time, T0 as u64, "the lock time is t0");
    assert!(sg.tx.inputs.iter().all(|i| i.sequence == 0), "every input of sequence 0");
    // The signature's last byte is SIGHASH_ALL (KpfBiState requires it).
    let pushes = kpf_protocol::thin_read::pushes(&sg.tx.inputs[1].signature_script).unwrap();
    assert!(pushes.iter().any(|p| p.len() == 65 && p[64] == SIG_HASH_ALL.to_u8()), "a signature of the whole");
    for lock in [0u64, (T0 - 100) as u64, (T0 + 100) as u64] {
        let mut t = sg.tx.clone();
        t.lock_time = lock;
        let v = kpf_protocol::verify::run_inputs(&t, &sg.entries, kpf_protocol::verify::Meter::Unlimited);
        assert!(v[1].is_err() && v[2].is_err(), "lock time {lock}: the stater's signature and the funding's refuse it");
    }
    // The engine runs the statement's scripts the same at any landing of its inputs: no finality here.
    for daa in [0u64, (T0 - 1) as u64, (T0 + 5_000) as u64] {
        let mut e = sg.entries.clone();
        for x in e.iter_mut() {
            x.block_daa_score = daa;
        }
        assert!(kpf_protocol::verify::verify(&sg.tx, &e).is_ok(), "inputs landed at {daa}");
    }
}

// ================================================================================== 5. apply or void, never both

/// Part 1: the partition of a statement's landing between `KpfStmtApply` (and a dispute) and `KpfStmtVoid`. Statements
/// made by hand of kind 7 (whose void reads no landing but ahead or late) and of kind 2 shown bilateral, with max delays
/// of 0, 100, 499,999,999,998, the mark 499,999,999,999 and the mark and 100 (a statement that stands again); landed a
/// block ahead, at its time, at its max delay, a block after it, at the window's edge and beyond. For each exactly one of
/// the apply and the void is taken. A statement that stands again is never voided late (its max delay is the mark and
/// more): applied at once from any landing at or after its time, voided only where it landed ahead.
#[test]
fn t35_apply_or_void_never_both() {
    let w = world();
    let void = w.script("KpfStmtVoid");
    let apply = w.script("KpfStmtApply");
    let stater = xk(&w.a);
    let mut rows = 0;
    for (k, kind) in [7i64, 2].into_iter().enumerate() {
        for (j, md) in [0i64, 100, LATE_AGAIN - 1, LATE_AGAIN, LATE_AGAIN + 100].into_iter().enumerate() {
            let shown = if kind == 2 { bilateral_bytes(stater, [0x55; 32], 9) } else { vec![] };
            let position = if shown.is_empty() { [0x44; 32] } else { blake2b(&shown) };
            let st = Statement { position, dispute_period: DP, max_delay: md, kind, t0: T0, arg: [0x42; 32], outs: Outs::of(&[Out { key: true, to: stater, value: 5 * KAS }]).unwrap(), bond: 4 * KAS, stater_key: stater, held: 5 * KAS };
            let lv = |daa: i64, n: u32| OLive { s: st, value: (9 * KAS) as u64, id: Some(w.oid), op: op(n), daa: daa as u64 };
            let n = 400 + 20 * (5 * k + j) as u32;
            let pay = |n: u32| [fund_at(xk(&w.f), n, 6_000)];
            // The apply built in time, the voids built ahead and late (each set of outputs), all moved to each landing.
            let fa = pay(n);
            let ap = thb::stated_apply(&w.lib, &lv(T0, n), &apply, w.payer(&w.f, &fa)).unwrap().sign(&w.keys).unwrap();
            let fb = pay(n + 1);
            let ahead = thb::stated_void_shown(&w.lib, &lv(T0 - 1, n + 1), &shown, &void, xk(&w.f), w.payer(&w.f, &fb)).unwrap().sign(&w.keys).unwrap();
            let late_daa = T0.saturating_add(md).saturating_add(1);
            let fc = pay(n + 2);
            let late = if md < LATE_AGAIN - 1 { Some(thb::stated_void_shown(&w.lib, &lv(late_daa, n + 2), &shown, &void, xk(&w.f), w.payer(&w.f, &fc)).unwrap().sign(&w.keys).unwrap()) } else { None };
            for landed in [T0 - 1, T0, T0 + md.min(5_000), T0 + 101, T0 + WINDOW, T0 + WINDOW + 1] {
                let a = takes_landed(&ap, 1, landed as u64, |_| {});
                let v = takes_landed(&ahead, 1, landed as u64, |_| {}) || late.as_ref().is_some_and(|l| takes_landed(l, 1, landed as u64, |_| {}));
                let in_time = st.in_time(landed as u64);
                assert_eq!((a, v), (in_time, !in_time), "kind {kind}, max delay {md}, landed {landed}");
                rows += 1;
            }
        }
    }
    println!("t35 partition: {rows} landings, each applied or voided, never both and never neither");
}

// ================================================================================== 6. what a void weighs

/// T35-1 (a defect: high), part B's fee with this change. A void with a node is signed by `fees::sign_bound` (`Bound::
/// Before`), which pays a rate of the mass a block counts (`FeeMode::Priority`): the largest of the compute mass and the
/// storage mass. A late bilateral void writes three small plain outputs (the stater's, the other side's twentieth and
/// the ender's, the two halves topped up to `VOID_OUTPUT_MIN`, 0.07 KAS), whose storage mass (10^12 / value each) is
/// the void's mass a block counts. Measured here at bonds of 0.2, 1, 2, 4 and 10 KAS, the void now and as `5b26ad3`
/// wrote it (half and half, the split of a time ahead): the mass a block counts, the fee at the relay floor of 100
/// sompi a gram and at 400, and what a third key that ends it nets. At the least bond the void now weighs 347,038
/// grams: 0.35 KAS at the floor and 1.39 KAS at 400 (above `--fee-max`'s 1 KAS, so the tool and the watch's loop
/// refuse it unless forced), against an ender's twentieth of 0.01 KAS and a tenth of 0.02 for the other side ending
/// it. At 4 KAS it weighs 108,546 grams where `5b26ad3`'s weighed 15,769. A third key that ends a late statement loses by
/// it below a bond of about 3 KAS at 100 sompi a gram and 6 at 400, the other side below about 2; at a busy node
/// nobody's tool sends it, and the statement holds the position. A position holding 0.25 KAS with a late statement of
/// the least bond: its void is no block's (T35-8). Right: a void is signed at the relay floor of its compute mass (no
/// dispute takes a late statement, so it races nothing), and no output of it is small (the other side's share
/// credited to its margin in the position, the ender's a fixed least).
#[test]
fn t35_1_defect_a_priced_void_costs_more_than_it_ends() {
    let w = world();
    let void = w.script("KpfStmtVoid");
    let stater = xk(&w.a);
    let other = [0x66u8; 32];
    let mut table = vec![];
    for (i, bond) in [NOTE_MIN, KAS, 2 * KAS, 4 * KAS, 10 * KAS].into_iter().enumerate() {
        let shown = bilateral_bytes(stater, other, 3);
        let st = Statement { position: blake2b(&shown), dispute_period: DP, max_delay: MD, kind: 2, t0: T0, arg: [0x42; 32], outs: Outs::of(&[Out { key: true, to: stater, value: 20 * KAS }]).unwrap(), bond, stater_key: stater, held: 20 * KAS };
        let mut row = vec![bond];
        for (landed, n) in [(T0 + 101, 500 + 4 * i as u32), (T0 - 1, 502 + 4 * i as u32)] {
            let lv = OLive { s: st, value: (20 * KAS + bond) as u64, id: Some(w.oid), op: op(n), daa: landed as u64 };
            let f = [fund_at(xk(&w.c), n, 6_000)];
            let b = thb::stated_void_shown(&w.lib, &lv, &shown, &void, xk(&w.c), w.payer(&w.c, &f)).unwrap();
            let relay = ok("relay", &b, &w.keys);
            let mut fees = vec![];
            for rate in [100u64, 400] {
                let mut bp = b.clone();
                bp.mode = FeeMode::Priority;
                bp.rate = rate;
                let sg = ok("priority", &bp, &w.keys);
                // What the third key nets: its outputs less its coin's 1,000 KAS.
                fees.push((sg.fee as i64, paid(&sg, &xk(&w.c)) - 1_000 * KAS));
            }
            row.extend([relay.mass.priority_mass as i64, relay.mass.compute as i64, relay.fee as i64, paid(&relay, &xk(&w.c)) - 1_000 * KAS, fees[0].0, fees[0].1, fees[1].0, fees[1].1]);
        }
        table.push(row);
    }
    println!("t35-1 (bond; now late: block mass, compute, relay fee, ender nets at relay, fee at 100, nets, fee at 400, nets; as 5b26ad3 (half and half): the same eight), sompi:");
    for r in &table {
        println!("  {r:?}");
    }
    let least = &table[0];
    // Now, at the least bond: the mass a block counts is the storage of three small outputs.
    assert!(least[1] > 330_000 && least[1] < 360_000, "{least:?}");
    assert!(least[5] > 30_000_000 && least[5] > 2 * 1_000_000, "the fee at 100 sompi a gram passes the ender's twentieth (1,000,000) thirty times");
    assert!(least[7] > 100_000_000, "at 400 sompi a gram the fee passes --fee-max's 1 KAS: the tool refuses it unless forced");
    assert!(least[6] < 0 && least[8] < 0, "the third key loses by it");
    // At 4 KAS: about seven times the weight of 5b26ad3's split.
    let four = &table[3];
    assert!(four[1] > 100_000 && four[9] < 20_000, "{four:?}");
    assert!(four[8] < 0, "at 400 sompi a gram a third key loses by ending a late statement of a 4 KAS bond");
    // A position that holds 0.25 KAS (a note's least is 0.2) with a late statement of the least bond: its void weighs
    // past the block's storage limit (three small outputs and the position's, an object's output weighing four times a
    // plain one), and the builder refuses it; at 5b26ad3 (halves of 0.1) it was a block's. Ended by hand, it is taken
    // where the sender gives the position 0.01 KAS of its own (the script bounds the position from below only).
    let shown = bilateral_bytes(stater, other, 4);
    let held = 25 * KAS / 100;
    let st = Statement { position: blake2b(&shown), dispute_period: DP, max_delay: MD, kind: 2, t0: T0, arg: [0x42; 32], outs: Outs::of(&[Out { key: true, to: stater, value: held }]).unwrap(), bond: NOTE_MIN, stater_key: stater, held };
    let lv = OLive { s: st, value: (held + NOTE_MIN) as u64, id: Some(w.oid), op: op(540), daa: (T0 + 101) as u64 };
    let e = thb::stated_void_shown(&w.lib, &lv, &shown, &void, xk(&w.c), w.payer(&w.c, &[fund_at(xk(&w.c), 541, 6_000)])).expect_err("no block takes it");
    assert!(e.to_string().contains("too small to be mined"), "{e}");
    let ahead = thb::stated_void_shown(&w.lib, &OLive { daa: (T0 - 1) as u64, ..lv }, &shown, &void, xk(&w.c), w.payer(&w.c, &[fund_at(xk(&w.c), 542, 6_000)]));
    assert!(ahead.is_ok(), "the half-and-half split of 5b26ad3 is a block's");
    let mut gift = thb::stated_void_shown(&w.lib, &OLive { value: (held + NOTE_MIN + KAS / 100) as u64, ..lv }, &shown, &void, xk(&w.c), w.payer(&w.c, &[fund_at(xk(&w.c), 543, 6_000)])).expect("built with 0.01 KAS more in the position");
    gift.entries[0].amount = (held + NOTE_MIN) as u64;
    ok("the late void with a gift of 0.01 KAS to the position", &gift, &w.keys);
}

// ================================================================================== 7. a statement the reader cannot read

/// T35-2 (a defect: high), the watch's reader. `bwatch::made_of` names the script that spent a watched position by
/// `script_run` (the first input of the transaction whose last push is the code of a script of the library) and reads
/// its arguments by `args_of` (the first input that runs that script). A side states a false close on the position P
/// it holds against the watched key B, in one transaction with a statement on another position Q (another registry's
/// id: one object an id), Q's object and copy first. Every script takes the transaction (here: the engine). The two
/// selections, as `bwatch.rs` 923-941 make them (mirrored here: they are `pub(crate)`), name Q's copy and read Q's
/// arguments: P's statement is rebuilt of Q's said and time and fits no output, so `made_of` returns "made an object
/// under the id ... that is not rebuilt" and `read_chain` alarms "Unread: no blind dispute" (bwatch.rs 1130); the loop
/// disputes nothing, and the lie is applied after its period by anyone. Right: read the copy whose `who` names the input
/// that spent the watched object (its signature script's first push), and its arguments; 0 script bytes.
#[test]
fn t35_2_defect_a_bundled_lie_is_not_read() {
    let w = world();
    let x = w.pos(&w.a, &w.b, 10, P10, 20 * KAS, 20 * KAS);
    let q = w.pos(&w.a, &w.c, 1, P10, 2 * KAS, 2 * KAS);
    let p_on = w.live(&x, Hash::from_bytes([0x81; 32]), 600, 6_000);
    let q_on = w.live(&q, Hash::from_bytes([0x82; 32]), 601, 6_000);
    // The lie on P: A closes at 13 KAS a unit where the market stands at 10 (a price no committee signs).
    let (lie, ltk, end) = x.leave(SIDE_A, &[P10 * 13 / 10], T0, p_on.value as i64).unwrap();
    let (qs, qtk) = q.take(SIDE_A, KAS / 2, &[P10], T0 + 1_000, q_on.value as i64).unwrap();
    let bp = tb::bilateral_state(&w.lib, &p_on, &w.script("KpfBiState"), &lie, &ltk.said(), w.payer(&w.a, &[fund_at(xk(&w.a), 602, 6_000)])).unwrap();
    let copy2 = LibScript { op: op(88_888), ..w.script("KpfBiState") };
    let bq = tb::bilateral_state(&w.lib, &q_on, &copy2, &qs, &qtk.said(), w.payer(&w.a, &[fund_at(xk(&w.a), 603, 6_000)])).unwrap();
    // Q first: Q's object at input 0, P's at 1, Q's copy at 2, P's at 3.
    let both = merged(&bq, &bp, 0, 0);
    let sg = ok("a lie on P bundled after a statement on Q", &both, &w.keys);
    assert_eq!(sg.tx.inputs[1].previous_outpoint, p_on.op, "P is spent");
    assert_eq!(sg.tx.outputs[1].script_public_key, hash_spk(&w.lib, &lie.hash()), "P's lie stands at output 1");
    println!("T35-2: the lie pays A {} KAS of the pot of {} where the market's price pays A 20", end.pay_a as f64 / KAS as f64, x.pot() as f64 / KAS as f64);
    // The reader's two selections (bwatch.rs 923-941), verbatim in effect.
    let script_run = |tx: &kaspa_consensus_core::tx::Transaction| -> Option<&'static str> {
        tx.inputs.iter().find_map(|i| {
            let p = kpf_protocol::thin_read::pushes(&i.signature_script)?;
            let last = p.last()?;
            tb::bilateral_lib_names().into_iter().find(|n| tb::code_of(n).ok() == Some(&last[..]))
        })
    };
    let args_of = |tx: &kaspa_consensus_core::tx::Transaction, name: &str| -> Option<Vec<Vec<u8>>> {
        let code = tb::code_of(name).ok()?;
        tx.inputs.iter().find_map(|i| {
            let mut p = kpf_protocol::thin_read::pushes(&i.signature_script)?;
            (p.last()? == code).then(|| {
                p.truncate(p.len().saturating_sub(2));
                p
            })
        })
    };
    assert_eq!(script_run(&sg.tx), Some("KpfBiState"));
    let args = args_of(&sg.tx, "KpfBiState").expect("arguments");
    assert_eq!(args.len(), 12);
    assert_eq!(args[7], qtk.said(), "the arguments read are Q's statement's, not P's");
    assert_ne!(args[7], ltk.said());
    // Rebuilt as `made_of` rebuilds a statement on P from them, it fits no output under P's id.
    let said = args[7].clone();
    let tk = PosWithdraw::read(&said).unwrap();
    let rebuilt = Statement { position: x.bound(KIND_POSITION_WITHDRAW, tk.side, T0 + 1_000).hash(), dispute_period: x.dispute_period, max_delay: x.t.late_daa, kind: KIND_POSITION_WITHDRAW, t0: T0 + 1_000, arg: blake2b(&said), outs: Outs::read(&args[8]).unwrap(), bond: x.bond_of(SIDE_A), stater_key: x.a_key, held: p_on.value as i64 };
    assert!(sg.tx.outputs.iter().all(|o| o.script_public_key != hash_spk(&w.lib, &rebuilt.hash())), "P's statement is not rebuilt: the reader alarms and disputes nothing");
    // A deposit, an apply or a dispute on any object of another id placed first does the same (`script_run` names it).
}

// ================================================================================== 8. T34-5 at the engine

/// Part 2, the T34 correction of `merge_coin_time`, at the engine: two positions fresh from their matches (no position
/// cooldown, both landed at 6,300) merged by nobody's signature shown a coin that landed at 6,000, before both: taken
/// (`KpfBiMerge` holds only a position that carries a position cooldown). One of them carrying a position cooldown (as a
/// merge or an addition writes it): shown the coin of 6,000, or one of 6,499, refused; one of 6,500 (its landing and two
/// max delays), taken. The builder asks the same (`merge_coin_time`: 0 and 6,500).
#[test]
fn t35_merge_fresh_with_an_older_coin() {
    let w = world();
    let s = w.script("KpfBiMerge");
    let x1 = w.pos(&w.a, &w.b, 2, P10, 4 * KAS, 4 * KAS);
    let x2 = w.pos(&w.a, &w.b, 3, P10 * 11 / 10, 5 * KAS, 5 * KAS);
    let l1 = w.live(&x1, w.oid, 700, 6_300);
    let l2 = w.live(&x2, w.oid, 701, 6_300);
    let try_with = |a: &OLive<Bilateral>, b: &OLive<Bilateral>, coin: u64, n: u32| -> bool {
        let out = match Bilateral::merge(&Shown { x: &a.s, held: a.value as i64, landed: a.daa as i64 }, &Shown { x: &b.s, held: b.value as i64, landed: b.daa as i64 }, coin as i64, By::Nobody) {
            Ok(o) => o,
            // (The model refuses it: build what the script is shown all the same, at the model's merge with no time held.)
            Err(_) => Bilateral::merge(&Shown { x: &a.s, held: a.value as i64, landed: a.daa as i64 }, &Shown { x: &b.s, held: b.value as i64, landed: b.daa as i64 }, i64::MAX, By::Nobody).unwrap(),
        };
        let g = tb::bilateral_merge_as(&w.lib, a, b, &s, &out, a.value + b.value, 3, By::Nobody, w.payer(&w.f, &[fund_at(xk(&w.f), n, coin)])).unwrap();
        run(&g, &w.keys).is_ok()
    };
    assert_eq!(tb::merge_coin_time(&l1, &l2, By::Nobody), tb::merge_time(&l1.s, &l2.s));
    assert!(try_with(&l1, &l2, 6_000, 702), "two fresh positions merged by nobody with a coin older than both");
    let held = OLive { s: Bilateral { cooldown: 6_300, ..x2.clone() }, ..l2.clone() };
    assert_eq!(tb::merge_coin_time(&l1, &held, By::Nobody), 6_500);
    assert!(!try_with(&l1, &held, 6_000, 703), "one carries a position cooldown: a coin of 6,000 refused");
    assert!(!try_with(&l1, &held, 6_499, 704), "a coin of 6,499 refused");
    assert!(try_with(&l1, &held, 6_500, 705), "a coin of 6,500 taken");
}

// ================================================================================== 9. what holding a position costs

/// Part 1, the table of review T35: what side A pays to hold a bilateral position busy, a round, at the relay floor, its
/// statements ended by B (who has both twentieths) or by A's own key; and B's net a round. Bonds of 0.2 and 4 KAS. A
/// late round within the window (one side: two in quick succession, then one in 2,700 DAA: 15 an hour at the most) and a
/// round of a time ahead (no limit but two transactions a round). As `5b26ad3` paid a late round as a round ahead is
/// paid now (the whole stake), the "before" column of a late round is the ahead round's.
#[test]
fn t35_holding_costs() {
    let w = world();
    let void = w.script("KpfStmtVoid");
    let mut rows = vec![];
    for (i, margin) in [KAS, 20 * KAS].into_iter().enumerate() {
        let x = w.pos(&w.a, &w.b, 1, P10, margin, margin);
        let on = w.live(&x, w.oid, 800 + 10 * i as u32, 6_000);
        for (j, (t0, land)) in [(T0, T0 + 101), (T0 + 1_000, T0 + 10)].into_iter().enumerate() {
            let (st, tk) = x.take(SIDE_A, KAS / 10, &[P10], t0, on.value as i64).unwrap();
            let (s1, s) = w.stated(&on, &st, &tk.said(), land as u64, 801 + 10 * i as u32 + 3 * j as u32);
            let bound = x.bound(st.kind, SIDE_A, t0);
            let a_states = 1_000 * KAS - paid(&s1, &xk(&w.a));
            for (ender, label) in [(&w.b, "B ends"), (&w.a, "A ends")] {
                let n = 802 + 10 * i as u32 + 3 * j as u32 + if label == "B ends" { 0 } else { 1 };
                let v = ok(label, &tb::bilateral_void(&w.lib, &s, &bound, &void, xk(ender), w.payer(ender, &[fund_at(xk(ender), n, 6_000)])).unwrap(), &w.keys);
                let a_cost = a_states - (paid(&v, &xk(&w.a)) - if label == "A ends" { 1_000 * KAS } else { 0 });
                let b_net = paid(&v, &xk(&w.b)) - if label == "B ends" { 1_000 * KAS } else { 0 };
                rows.push((st.bond, if j == 0 { "late" } else { "ahead" }, label, a_cost, b_net, v.fee));
            }
        }
    }
    println!("t35 holding (bond, round, who ends, A's cost, B's net, the void's relay fee), sompi:");
    for r in &rows {
        println!("  {r:?}");
    }
    // A late round at 0.2 KAS ended by B: A loses its twentieth twice (0.02) and its statement's fees.
    let late_least_b = rows.iter().find(|r| r.0 == NOTE_MIN && r.1 == "late" && r.2 == "B ends").unwrap();
    let ahead_least_b = rows.iter().find(|r| r.0 == NOTE_MIN && r.1 == "ahead" && r.2 == "B ends").unwrap();
    assert!(late_least_b.3 < 3_500_000 && ahead_least_b.3 > 20_000_000, "{rows:?}");
}

#[allow(dead_code)]
fn _unused(_: Arg) {}
