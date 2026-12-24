//! A statement that lands late on a bilateral position gives most of its bond back (docs/DESIGN-STEP3-OFFERED.md, the
//! section of that title, as review T35 left it, 3 December 2026). `KpfStmtVoid`: a statement out of its time loses its
//! stake (its bond less what its ledger note would have held, `NOTE_BACK` of kinds 8 and 13), half to whoever ends it at
//! the last output and the rest burned at the output before, and the stater is paid the bond less the stake two before
//! the last where that is above nothing. A statement of kinds 2 to 4 is ended with the position it binds shown (bytes
//! that hash to it); shown in 216 bytes it is a bilateral position (`KpfBiState`'s 183 and its fixed part's push), and of
//! one that landed late, at its time or after and no more than twice its max delay and two dispute periods after it
//! (before its stater may state again), whoever ends it has 0.1 KAS at the last output (the stake where it is less), the
//! side that did not state a quarter of the rest in its margin in the position written again (A's at 100, B's at 109 of
//! the bytes shown, held to `MARGIN_MAX`), and the stater the rest of the bond at the output before the last. Nothing is
//! burned and no output of the other side's is written. Every other statement pays as it did, half burned: one of a
//! time ahead, one on a reserve-backed position, a reserve's withdrawal and call, an entry, a position of 138 bytes.
//!
//! The model (`Statement::void_rule`, `void_split`, `void_split_shown`, `void_position`) against the engine, on statements made by hand (the script reads a
//! statement's hash, and of kinds 2 to 4 the bytes shown, whatever its object) and on statements stated by
//! `KpfStmtState` on a reserve-backed position and on a reserve. The bilateral form's own statements (`KpfBiState`) are
//! in `bilateral_step2.rs` (`two2_void_late_ahead_and_beyond`, `two2_void_deliberate_rounds`).

use kaspa_consensus_core::tx::{TransactionId, TransactionOutpoint};
use kaspa_consensus_core::Hash;
use kpf_protocol::cmarket::CMarket;
use kpf_protocol::committee::blake2b;
use kpf_protocol::backed::{KIND_C_LEG_CLOSE, KIND_C_LIQUIDATE, KIND_C_MARK, KIND_C_WITHDRAW};
use kpf_protocol::cross::XTerms;
use kpf_protocol::oracle_build::{OBuilt, OLive, OPlan, OSigned};
use kpf_protocol::reserve::{Reserve, ReserveRow, DRAW_BOND_MIN, KIND_CALL, NOTE_BACK, NOTE_MIN, RESERVE_CARRIER};
use kpf_protocol::cross::MARGIN_MAX;
use kpf_protocol::state::sm8;
use kpf_protocol::thin::{other_margin_at, other_side, void_credit, Out, Outs, Position, Statement, VoidRule, BILATERAL_SHOWN, KIND_RESERVE_WITHDRAW, ORACLE_FEE, SHOWN_A_KEY_AT, SHOWN_A_MARGIN_AT, SHOWN_B_KEY_AT, SHOWN_B_MARGIN_AT, VOID_ENDER_PAY, VOID_SIDE_CUT};
use kpf_protocol::thin_build::*;
use kpf_protocol::tx::{bv, p2pk_spk, KeySet, KeyUtxo, MIN_FEE_RATE};
use secp256k1::{Keypair, Secp256k1, SecretKey};

const KAS1: i64 = 100_000_000;
const T0: i64 = 6_500;
const SEED: [u8; 32] = [0x5a; 32];
/// The testnet's max delay and dispute period: a statement's window, twice its max delay and two dispute periods.
const MAX_DELAY: i64 = 100;
const PERIOD: i64 = 600;
const WINDOW: i64 = 2 * (MAX_DELAY + 2 * PERIOD);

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
    sg
}
/// The verdict of input 1's script (`KpfStmtVoid`) on the signed `sg` changed by `f`, whatever a block would take of
/// an output so small: the void's inputs are signed by nobody, so no signature of theirs covers the outputs.
fn script_takes(sg: &OSigned, f: impl Fn(&mut kaspa_consensus_core::tx::Transaction)) -> bool {
    let mut t = sg.tx.clone();
    f(&mut t);
    kpf_protocol::verify::run_inputs(&t, &sg.entries, kpf_protocol::verify::Meter::Unlimited)[1].is_ok()
}
/// As `script_takes`, the statement's output shown as landed at `daa`.
fn script_takes_landed(sg: &OSigned, daa: u64, f: impl Fn(&mut kaspa_consensus_core::tx::Transaction)) -> bool {
    let mut t = sg.tx.clone();
    f(&mut t);
    let mut e = sg.entries.clone();
    e[0].block_daa_score = daa;
    kpf_protocol::verify::run_inputs(&t, &e, kpf_protocol::verify::Meter::Unlimited)[1].is_ok()
}
fn paid(sg: &OSigned, key: &[u8; 32]) -> i64 {
    sg.tx.outputs.iter().filter(|o| o.script_public_key == p2pk_spk(key)).map(|o| o.value as i64).sum()
}
fn nth<T>(sg: &OSigned, i: usize, s: T, daa: u64) -> OLive<T> {
    let o = &sg.tx.outputs[i];
    OLive { s, value: o.value, id: o.covenant.map(|c| c.covenant_id), op: TransactionOutpoint { transaction_id: sg.tx.id(), index: i as u32 }, daa }
}
/// `b` with argument `i` of input `input`'s script (the void's: 14 is `shown`) changed.
fn with_arg(b: &OBuilt, input: usize, i: usize, a: kpf_protocol::tx::Arg) -> OBuilt {
    let mut c = b.clone();
    match &mut c.plans[input] {
        OPlan::Contract { args, .. } => args[i] = a,
        _ => panic!("input {input} is not a script"),
    }
    c
}

struct World {
    /// A reserve's holder.
    c: Keypair,
    /// A user, and the staters.
    w: Keypair,
    /// A stranger.
    f: Keypair,
    /// Another stranger.
    z: Keypair,
    keys: KeySet,
    markets: Vec<CMarket>,
    lib: [u8; 32],
    scripts: Vec<LibScript>,
    anchor: Anchor,
}

impl World {
    fn script(&self, name: &str) -> LibScript {
        kpf_protocol::split::any(&self.scripts, name).unwrap_or_else(|| panic!("{name}"))
    }
    fn payer<'a>(&self, who: &Keypair, funds: &'a [KeyUtxo]) -> Payer<'a> {
        Payer { funds, change_to: xk(who), rate: MIN_FEE_RATE }
    }
    fn rid(&self) -> Hash {
        self.anchor.id.expect("the registry's id")
    }
    fn terms(&self) -> XTerms {
        let p = &self.markets[0].p;
        XTerms { term: p.term, mmr_bps: p.mmr_bps, g_bps: p.g_bps, liq_fee_bps: p.liq_fee_bps, keeper_fee_min: p.keeper_fee_min, carrier: p.carrier, idle_daa: p.idle_daa, grace_daa: p.grace_daa, late_daa: p.late_daa, quiet_daa: p.quiet_daa }
    }
    fn key_of(&self, x: &[u8; 32]) -> &Keypair {
        [&self.c, &self.w, &self.f, &self.z].into_iter().find(|k| xk(k) == *x).expect("a key of the world")
    }
    /// `KpfStmtState.state` of `st` on any object (nothing checked by the builder), paid by its stater.
    fn raw<T>(&self, obj: &OLive<T>, fixed: &[u8; 32], moving: &[u8], form: Vec<u8>, st: &Statement, said: &[u8], n: u8) -> OBuilt {
        let f = [fund(st.stater_key, n)];
        state_raw(&self.lib, obj, fixed, moving, st, said, form, &self.script("KpfStmtState"), self.payer(self.key_of(&st.stater_key), &f)).unwrap()
    }
    /// `KpfStmtVoid` of `obj` by `ender`, who funds it, with `shown`.
    fn void(&self, obj: &OLive<Statement>, shown: &[u8], ender: &Keypair, n: u8) -> kpf_protocol::error::Result<OBuilt> {
        stated_void_shown(&self.lib, obj, shown, &self.script("KpfStmtVoid"), xk(ender), self.payer(ender, &[fund(xk(ender), n)]))
    }
}

fn world() -> World {
    let (c, w, f, z) = (kp(2), kp(3), kp(9), kp(7));
    let mut keys = KeySet::new();
    for k in [&c, &w, &f, &z] {
        keys.add_keypair(*k);
    }
    let rid = Hash::from_bytes([0x53; 32]);
    let mut markets: Vec<CMarket> = (0..2u8).map(|i| CMarket::testnet(rid.as_bytes(), [0xd0 + i; 32])).collect();
    markets.sort_by_key(|m| kpf_protocol::ledger::Key::futures(m.id()).numbers());
    // (2,000 KAS: with the feature `legacy` the default library writes the thin family's twenty-six too. Review IR10-8.)
    let funds = vec![KeyUtxo { amount: 2_000 * KAS1 as u64, ..fund(xk(&f), 200) }];
    let (g, lib) = lib_genesis(1, 10 * KAS1 as u64, Payer { funds: &funds, change_to: xk(&f), rate: MIN_FEE_RATE }).unwrap();
    let gs = g.sign(&keys).expect("genesis");
    let scripts = lib_scripts(&gs.tx, 6_000);
    let rf = vec![fund(xk(&z), 0x77)];
    let (rg, _) = registry_genesis(&lib, 2, KAS1 as u64, Payer { funds: &rf, change_to: xk(&z), rate: MIN_FEE_RATE }).unwrap();
    let rs = rg.sign(&keys).expect("a registry's genesis");
    let anchor = registry_anchors(&rs.tx, &lib, 6_000).remove(0);
    World { c, w, f, z, keys, markets, lib, scripts, anchor }
}

/// The bytes a kind shows where `KpfStmtState` reads only their length (`auditT31_step1::said_for`).
fn said_for(kind: i64) -> Vec<u8> {
    match kind {
        5 | 11 => vec![0u8; 184 + 56],
        2..=4 => {
            let mut s = vec![0u8; 116];
            s[24] = 0x20;
            s[57] = 0x20;
            s[90] = 0x08;
            s[99] = 0x08;
            s
        }
        _ => vec![0u8; 80 + 256],
    }
}

/// The forms a statement made by hand is of, for what the void is shown.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Form {
    /// Kinds 2 to 4 on a bilateral position: shown in 216 bytes.
    Bilateral,
    /// Kinds 2 to 4 on a position of 138 bytes: shown in 171.
    Plain,
    /// Any other kind (a reserve-backed position, a reserve, an entry): nothing shown.
    Other,
}

/// The side that did not state, of the bilateral positions made by hand here (their stater is side A).
fn other() -> [u8; 32] {
    xk(&kp(13))
}

/// What a void is shown of a bilateral position made by hand: its fixed part's push, then side A's key and side B's,
/// each pushed, as its 183 bytes begin, then A's margin and B's (20 KAS each, each pushed), then the rest of them.
fn bilateral_bytes(a: [u8; 32], b: [u8; 32], seed: u8) -> Vec<u8> {
    let m = sm8(20 * KAS1);
    let v = [vec![0x20], vec![seed; 32], vec![0x20], a.to_vec(), vec![0x20], b.to_vec(), vec![0x08], m.to_vec(), vec![0x08], m.to_vec(), vec![seed; 183 - 84]].concat();
    assert_eq!((v.len(), &v[SHOWN_A_KEY_AT..SHOWN_A_KEY_AT + 32], &v[SHOWN_B_KEY_AT..SHOWN_B_KEY_AT + 32]), (BILATERAL_SHOWN, &a[..], &b[..]));
    assert_eq!((&v[SHOWN_A_MARGIN_AT..SHOWN_A_MARGIN_AT + 8], &v[SHOWN_B_MARGIN_AT..SHOWN_B_MARGIN_AT + 8]), (&m[..], &m[..]));
    v
}

/// `bytes` with the 8 bytes at `at` written as `v` is written by a script (the magnitude, the top bit its sign).
fn with_number(bytes: &[u8], at: usize, v: i64) -> Vec<u8> {
    let mut b = bytes.to_vec();
    b[at..at + 8].copy_from_slice(&sm8(v));
    b
}

/// A statement made by hand of kind `kind` and bond `bond` by `stater`, whose object held `held`, of the time `t0`, at the
/// testnet's max delay and dispute period; and what its void is shown (bytes that hash to its position, of the form's
/// length, `seed` making them its own; of a bilateral position, `stater` side A and `other()` side B).
fn by_hand(form: Form, kind: i64, bond: i64, held: i64, t0: i64, stater: [u8; 32], seed: u8) -> (Statement, Vec<u8>) {
    let shown: Vec<u8> = match form {
        Form::Bilateral => bilateral_bytes(stater, other(), seed),
        Form::Plain => [vec![0x20], vec![seed; 170]].concat(),
        Form::Other => vec![],
    };
    let position = if shown.is_empty() { [seed; 32] } else { blake2b(&shown) };
    let st = Statement { position, dispute_period: PERIOD, max_delay: MAX_DELAY, kind, t0, arg: [0x42; 32], outs: Outs::of(&[Out { key: true, to: stater, value: held }]).unwrap(), bond, stater_key: stater, held };
    (st, shown)
}

/// The model, to the sompi, in the three cases at the least bond (0.2 KAS), at 2.17 KAS (live run 35's) and at 4 KAS:
/// late on a bilateral position (whoever ends it 0.1 KAS, the other side a quarter of the rest in its margin, the stater
/// the rest; odd sompi: the stater has what the quarter rounds off); of a time ahead on a bilateral position (half and
/// half, nothing back); late on every other form (half and half, `NOTE_BACK` back of kinds 8 and 13). The window's edge; a
/// kind other than 2 to 4 said to be shown as bilateral (the script reads no shown position of it); a stake below 0.1
/// KAS (all of it to the ender, which no `KpfBiState` bond is). The parts sum to the bond for 30,000 statements late on a
/// bilateral position, and to the bond less what no output is asked of every other. The margin's cap (`void_credit`,
/// `void_split_shown`): a margin `MARGIN_MAX` less 5 sompi is credited 5 and the stater has the rest; one at it or past it
/// nothing; one below nothing (bytes no script writes) the whole quarter, written as a script writes a number. The bytes
/// written again differ from those shown at the other side's margin alone.
#[test]
fn v1_the_rule_and_the_split_to_the_sompi() {
    assert_eq!((VOID_ENDER_PAY, VOID_SIDE_CUT, BILATERAL_SHOWN, WINDOW), (10_000_000, 4, 216, 2_600));
    let st = |kind: i64, bond: i64| by_hand(Form::Other, kind, bond, KAS1, T0, [1; 32], 1).0;
    let late = (T0 + 101) as u64;
    let ahead = (T0 - 1) as u64;
    let cases: Vec<(&str, i64, i64, u64, bool, VoidRule, (i64, i64, i64))> = vec![
        ("late, bilateral, the least bond", 2, NOTE_MIN, late, true, VoidRule::LateBilateral, (7_500_000, 10_000_000, 2_500_000)),
        ("late, bilateral, 2.17 KAS", 4, 217_000_000, late, true, VoidRule::LateBilateral, (155_250_000, 10_000_000, 51_750_000)),
        ("late, bilateral, 4 KAS", 4, 4 * KAS1, late, true, VoidRule::LateBilateral, (292_500_000, 10_000_000, 97_500_000)),
        ("late, bilateral, odd sompi", 3, NOTE_MIN + 19, late, true, VoidRule::LateBilateral, (7_500_015, 10_000_000, 2_500_004)),
        ("late, bilateral, at the window's edge", 2, 4 * KAS1, (T0 + WINDOW) as u64, true, VoidRule::LateBilateral, (292_500_000, 10_000_000, 97_500_000)),
        ("late, bilateral, a DAA beyond the window", 2, 4 * KAS1, (T0 + WINDOW + 1) as u64, true, VoidRule::LateBeyond, (0, 200_000_000, 200_000_000)),
        ("ahead, bilateral, the least bond", 2, NOTE_MIN, ahead, true, VoidRule::Ahead, (0, 10_000_000, 10_000_000)),
        ("ahead, bilateral, 4 KAS", 4, 4 * KAS1, ahead, true, VoidRule::Ahead, (0, 200_000_000, 200_000_000)),
        ("late, a position of 138 bytes", 2, 4 * KAS1, late, false, VoidRule::Late, (0, 200_000_000, 200_000_000)),
        ("late, reserve-backed, the least bond", KIND_C_WITHDRAW, NOTE_MIN, late, false, VoidRule::Late, (0, 10_000_000, 10_000_000)),
        ("late, reserve-backed, 4 KAS", KIND_C_LIQUIDATE, 4 * KAS1, late, false, VoidRule::Late, (0, 200_000_000, 200_000_000)),
        ("late, reserve-backed, said to be shown as bilateral", KIND_C_WITHDRAW, 4 * KAS1, late, true, VoidRule::Late, (0, 200_000_000, 200_000_000)),
        ("late, a leaving, the note's coins", KIND_C_LEG_CLOSE, NOTE_BACK + NOTE_MIN, late, false, VoidRule::Late, (NOTE_BACK, 10_000_000, 10_000_000)),
        ("ahead, a mark, the note's coins", KIND_C_MARK, NOTE_BACK + 4 * KAS1, ahead, false, VoidRule::Ahead, (NOTE_BACK, 200_000_000, 200_000_000)),
        ("late, a reserve's withdrawal at its least", KIND_RESERVE_WITHDRAW, DRAW_BOND_MIN, late, false, VoidRule::Late, (0, 50_000_000, 50_000_000)),
        ("late, a call on a reserve of 1,000 KAS", KIND_CALL, 10 * KAS1, late, false, VoidRule::Late, (0, 5 * KAS1, 5 * KAS1)),
        ("late, bilateral, a stake below ten sompi", 2, 9, late, true, VoidRule::LateBilateral, (0, 9, 0)),
        ("late, bilateral, a stake of 0.1 KAS", 2, 10_000_000, late, true, VoidRule::LateBilateral, (0, 10_000_000, 0)),
        ("late, bilateral, 0.1 KAS and 5 sompi", 2, 10_000_005, late, true, VoidRule::LateBilateral, (4, 10_000_000, 1)),
    ];
    for (what, kind, bond, landed, bilateral, rule, want) in cases {
        let s = st(kind, bond);
        assert_eq!((s.void_rule(landed, bilateral), s.void_split(landed, bilateral)), (rule, want), "{what}");
    }
    assert_eq!(void_burned(&st(KIND_C_WITHDRAW, NOTE_MIN)), 10_000_000, "`void_burned` is the burn where the stake is lost");
    // The side that did not state, read where the script reads it, and its margin's place.
    let (a, b, c) = ([0xa1; 32], [0xb2; 32], [0xc3; 32]);
    let bytes = bilateral_bytes(a, b, 9);
    assert_eq!((other_side(&bytes, &a), other_side(&bytes, &b), other_side(&bytes, &c), other_side(&bytes[..98], &a)), (Some(b), Some(a), None, None));
    assert_eq!(other_side(&bilateral_bytes(a, a, 9), &a), Some(a), "one key both sides: itself");
    assert_eq!((other_margin_at(&bytes, &a), other_margin_at(&bytes, &b), other_margin_at(&bytes, &c), other_margin_at(&bytes[..215], &a)), (Some(SHOWN_B_MARGIN_AT), Some(SHOWN_A_MARGIN_AT), None, None));
    // 30,000 statements: late on a bilateral position the three parts are the bond; else the parts and what no output
    // is asked (a sompi, where half of the stake is nothing) are; none below nothing.
    let mut x: u64 = 0x5eed_0000_0000_0d1d;
    for _ in 0..30_000 {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        let kind = [1i64, 2, 3, 4, 5, 7, 8, 9, 10, 11, 12, 13, 14, 15][(x % 14) as usize];
        let bond = 1 + (x >> 8) as i64 % (2_000 * KAS1);
        let landed = (T0 - 50 + (x >> 40) as i64 % 3_000) as u64;
        let bilateral = (x >> 20) & 1 == 1;
        let s = st(kind, bond);
        let (back, to_ender, rest) = s.void_split(landed, bilateral);
        let stake = bond - kpf_protocol::reserve::note_back(kind, bond);
        assert!(back >= 0 && to_ender >= 0 && rest >= 0, "kind {kind}, a bond of {bond}");
        if s.void_rule(landed, bilateral) == VoidRule::LateBilateral {
            assert_eq!((to_ender, rest, back + to_ender + rest), (stake.min(VOID_ENDER_PAY), (stake - stake.min(VOID_ENDER_PAY)) / 4, bond), "kind {kind}, a bond of {bond}");
        } else {
            assert!(rest >= to_ender && rest <= to_ender + 1, "kind {kind}, a bond of {bond}");
            assert_eq!((back, to_ender + rest), (bond - stake, if stake / 2 > 0 { stake } else { 0 }), "kind {kind}, a bond of {bond}, landed at {landed}");
        }
        let is_refund = bilateral && (2..=4).contains(&kind) && landed as i64 >= T0 && landed as i64 - T0 <= WINDOW;
        assert_eq!(s.void_rule(landed, bilateral) == VoidRule::LateBilateral, is_refund);
    }
    // The margin's cap. A's statement of 4 KAS on bytes where B's margin is near `MARGIN_MAX`.
    let (sb, shown) = by_hand(Form::Bilateral, 2, 4 * KAS1, KAS1, T0, a, 3);
    assert_eq!(other_margin_at(&shown, &a), Some(SHOWN_B_MARGIN_AT));
    for (margin, credit) in [(20 * KAS1, 97_500_000), (MARGIN_MAX - 5, 5), (MARGIN_MAX, 0), (MARGIN_MAX + 1, 0), (-7, 97_500_000)] {
        let bytes = with_number(&shown, SHOWN_B_MARGIN_AT, margin);
        let st = Statement { position: blake2b(&bytes), ..sb };
        assert_eq!(void_credit(97_500_000, margin), credit, "a margin of {margin}");
        assert_eq!(st.void_split_shown(late, &bytes), Some((4 * KAS1 - 10_000_000 - credit, 10_000_000, credit)), "a margin of {margin}: what the margin cannot take is the stater's");
        let after = st.void_shown_after(late, &bytes).unwrap();
        assert_eq!(after, with_number(&bytes, SHOWN_B_MARGIN_AT, margin + credit), "a margin of {margin}: written again with the credit");
        assert_eq!(st.void_position(late, &bytes), Some(blake2b(&after)));
        let differ: Vec<usize> = (0..BILATERAL_SHOWN).filter(|i| after[*i] != bytes[*i]).collect();
        assert!(differ.iter().all(|i| (SHOWN_B_MARGIN_AT..SHOWN_B_MARGIN_AT + 8).contains(i)) && (credit == 0) == differ.is_empty(), "a margin of {margin}: only B's margin differs, {differ:?}");
        // Of a time ahead: the position as it is, half and half.
        assert_eq!((st.void_split_shown(ahead, &bytes), st.void_position(ahead, &bytes)), (Some((0, 2 * KAS1, 2 * KAS1)), Some(st.position)));
    }
    // The stater neither side (anyone's exit through a side's note since the exit's rebuild, docs/DESIGN-EXIT-ONE.md 2.3):
    // its whole stake counted, 0.1 KAS to the ender, the cut burned, the position as it was.
    let neither = Statement { stater_key: c, ..sb };
    assert_eq!((neither.void_split_shown(late, &shown), neither.void_position(late, &shown)), (Some((4 * KAS1 - 10_000_000 - 97_500_000, 10_000_000, 97_500_000)), Some(blake2b(&shown))));
}

/// The engine, on statements made by hand: each form (bilateral, a position of 138 bytes, reserve-backed, a reserve's
/// withdrawal and call, a leaving with `NOTE_BACK`), the least bond and above, landed ahead, late and beyond the window,
/// ended by a third key and by the stater's own. Every output to the sompi as the builder writes it (topped up to
/// `VIABLE_OUTPUT_MIN` where it is less, which no case here is), the copy its fee alone, the inputs' value the outputs'
/// and the fee. Late on a bilateral position: the position written again with B's margin raised by its quarter and
/// holding that much more, the stater's rest before the last, the ender's 0.1 KAS last, nothing burned and no output of
/// B's; the position's value a sompi short, the position as shown (B not credited), the stater's a sompi short or to
/// another key, the ender's a sompi short, the two swapped: refused. Every other: as before (the stater's two before
/// the last, the burned half before the last, the ender's half last; each a sompi short, the burn to the sender, the
/// burn and the ender's swapped: refused). In its time: refused. What the ender nets.
#[test]
fn v2_the_engine_pays_what_the_model_says() {
    let w = world();
    let burn = kpf_protocol::lock::burn_spk();
    let viable = kpf_protocol::oracle::VIABLE_OUTPUT_MIN as i64;
    let mut n = 0u8;
    let mut rows = vec![];
    for (form, kind, bond) in [
        (Form::Bilateral, 2, NOTE_MIN),
        (Form::Bilateral, 4, NOTE_MIN + 19),
        (Form::Bilateral, 2, 217_000_000),
        (Form::Bilateral, 3, 4 * KAS1),
        (Form::Plain, 2, 4 * KAS1),
        (Form::Other, KIND_C_WITHDRAW, NOTE_MIN),
        (Form::Other, KIND_C_LIQUIDATE, 4 * KAS1),
        (Form::Other, KIND_RESERVE_WITHDRAW, DRAW_BOND_MIN),
        (Form::Other, KIND_CALL, 10 * KAS1 + 3),
        (Form::Other, KIND_C_LEG_CLOSE, NOTE_BACK + NOTE_MIN),
    ] {
        for (landed, when) in [(T0 - 1, "a block before its time"), (T0 + 101, "a block past its max delay"), (T0 + WINDOW + 1, "past its window")] {
            for ender in [&w.f, &w.w] {
                n += 1;
                let held = 5 * KAS1;
                let (st, shown) = by_hand(form, kind, bond, held, T0, xk(&w.w), n);
                let live = OLive { s: st, value: (held + bond) as u64, id: Some(w.rid()), op: op(n), daa: landed as u64 };
                let own = ender.public_key() == w.w.public_key();
                let what = format!("{form:?}, kind {kind}, a bond of {bond}, {when}, ended by {}", if own { "its stater" } else { "a third key" });
                let b = w.void(&live, &shown, ender, 100 + n).unwrap_or_else(|e| panic!("{what}: {e}"));
                let sg = signed(&what, &b, &w.keys);
                let m = sg.tx.outputs.len() - 1;
                let rule = st.void_rule(landed as u64, st.shown_bilateral(&shown));
                let late = rule == VoidRule::LateBilateral;
                let (back, to_ender, rest) = st.void_split_shown(landed as u64, &shown).expect("the stater is a side");
                let credit = if late { rest } else { 0 };
                let after = st.void_position(landed as u64, &shown).unwrap();
                let pay = |k: usize| (sg.tx.outputs[k].script_public_key.clone(), sg.tx.outputs[k].value as i64);
                assert_eq!(pay(0), (hash_spk(&w.lib, &after), held + credit), "{what}: the object again, the bond less and the other side's quarter more");
                assert_eq!(late, (after != st.position), "{what}: written again with B's margin raised where it is late on a bilateral position alone");
                assert_eq!(sg.tx.outputs[1].value, w.script("KpfStmtVoid").value + ORACLE_FEE as u64, "{what}: the copy its fee alone");
                if late {
                    // (The ender funds it: its pay is its change, the last output, at least the pay; no output of 0.1 KAS.)
                    assert!(pay(m).0 == p2pk_spk(&xk(ender)) && pay(m).1 >= to_ender + VOID_FOLD_ROOM && b.output_labels[m].starts_with("change"), "{what}: the ender's pay in its change, last");
                    assert!(!sg.tx.outputs.iter().any(|o| o.value == to_ender as u64), "{what}: no output of the ender's pay alone");
                } else {
                    assert_eq!(pay(m), (p2pk_spk(&xk(ender)), to_ender.max(viable)), "{what}: the ender's, last");
                }
                assert!(script_takes(&sg, |t| t.outputs[m].value = to_ender as u64) && !script_takes(&sg, |t| t.outputs[m].value = to_ender as u64 - 1), "{what}: the ender's a sompi short");
                assert!(script_takes(&sg, |t| t.outputs[0].value = (held + credit) as u64) && !script_takes(&sg, |t| t.outputs[0].value = (held + credit) as u64 - 1), "{what}: the position a sompi short");
                assert!(!sg.tx.outputs.iter().any(|o| o.script_public_key == p2pk_spk(&other())), "{what}: no output of the other side's");
                assert_eq!(sg.tx.outputs.iter().any(|o| o.script_public_key == burn), !late, "{what}: burned where the stake is lost alone");
                let burned = if late { 0 } else { rest.max(viable) };
                if late {
                    assert_eq!((rest, to_ender), ((bond - bond.min(VOID_ENDER_PAY)) / 4, bond.min(VOID_ENDER_PAY)), "{what}: the quarter and the ender's pay");
                    assert!(!script_takes(&sg, |t| t.outputs[0].script_public_key = hash_spk(&w.lib, &st.position)), "{what}: the position written again as shown, B not credited");
                    let a_credited = with_number(&shown, SHOWN_A_MARGIN_AT, 20 * KAS1 + rest);
                    assert!(!script_takes(&sg, |t| t.outputs[0].script_public_key = hash_spk(&w.lib, &blake2b(&a_credited))), "{what}: the quarter in the stater's margin");
                    assert!(back > 0);
                    assert_eq!(pay(m - 1), (p2pk_spk(&st.stater_key), back), "{what}: the stater's, before the last");
                    assert!(script_takes(&sg, |t| t.outputs[m - 1].value = back as u64) && !script_takes(&sg, |t| t.outputs[m - 1].value = back as u64 - 1), "{what}: the stater's a sompi short");
                    assert!(!script_takes(&sg, |t| t.outputs[m - 1].script_public_key = p2pk_spk(&xk(&w.z))), "{what}: the stater's output to another key");
                    assert!(!script_takes(&sg, |t| t.outputs[m].script_public_key = p2pk_spk(&xk(&w.z))), "{what}: the ender's output to another key");
                    if !own {
                        assert!(!script_takes(&sg, |t| t.outputs.swap(m - 1, m)), "{what}: the stater's and the ender's swapped");
                    }
                } else {
                    if back > 0 {
                        assert_eq!(pay(m - 2), (p2pk_spk(&st.stater_key), back), "{what}: the stater's, two before the last");
                        assert!(script_takes(&sg, |t| t.outputs[m - 2].value = back as u64) && !script_takes(&sg, |t| t.outputs[m - 2].value = back as u64 - 1), "{what}: the stater's a sompi short");
                        assert!(!script_takes(&sg, |t| t.outputs[m - 2].script_public_key = p2pk_spk(&xk(&w.z))), "{what}: the stater's output to another key");
                    } else {
                        assert!(!sg.tx.outputs.iter().any(|o| o.script_public_key == p2pk_spk(&st.stater_key) && !own), "{what}: nothing back to the stater");
                    }
                    assert_eq!(pay(m - 1), (burn.clone(), burned), "{what}: the burned half, before the last");
                    assert!(script_takes(&sg, |t| t.outputs[m - 1].value = rest as u64) && !script_takes(&sg, |t| t.outputs[m - 1].value = rest as u64 - 1), "{what}: the burned half a sompi short");
                    assert!(!script_takes(&sg, |t| t.outputs[m - 1].script_public_key = p2pk_spk(&xk(ender))), "{what}: the burn to the sender");
                    assert!(!script_takes(&sg, |t| t.outputs.swap(m - 1, m)), "{what}: the burn and the ender's swapped");
                }
                let ins: u64 = sg.entries.iter().map(|e| e.amount).sum();
                let outs: u64 = sg.tx.outputs.iter().map(|o| o.value).sum();
                assert_eq!(ins, outs + sg.fee, "{what}: value conserved");
                for daa in [T0, T0 + 100] {
                    let mut t = b.clone();
                    t.entries[0].block_daa_score = daa as u64;
                    assert!(!accepted(&t, &w.keys), "{what}: landed at {daa}, in its time");
                }
                // What the ender nets of the void beside its funding: the bond less the other side's quarter, the burn,
                // the stater's (where it is not the stater), the copy's fee and the network's.
                let nets = paid(&sg, &xk(ender)) - 1_000 * KAS1;
                let want = bond - credit - burned - if own { 0 } else { back } - ORACLE_FEE - sg.fee as i64;
                assert_eq!(nets, want, "{what}: what the ender nets");
                rows.push((format!("{form:?} {kind} {when}"), bond, back, to_ender, rest, nets, sg.fee));
            }
        }
    }
    println!("v2 (what, bond, the stater's, the ender's, the burned half or the other side's quarter, what the ender nets of the void, its fee), a third key then the stater:");
    for r in &rows {
        println!("  {r:?}");
    }
}

/// A form cannot pass for another, and whoever ends a statement cannot hide its form:
///  - `KpfStmtState` refuses kinds 2 to 4 on a reserve-backed position (171 bytes: `require(mv.length == 138)` of kinds
///    up to 4), so no reserve-backed statement is of the kinds the script reads a shown position of;
///  - a reserve-backed statement (kind 7) landed late, ended with 216 bytes shown and the late bilateral split (0.1 KAS to
///    the ender, the stater's rest before it): refused; with the whole stake's split: taken (the script reads no shown
///    position of kind 7);
///  - a statement of kind 2 on a position of 138 bytes: shown as 216 bytes that are not its position, refused by the
///    builder and by the script; with its own 171 bytes and the late bilateral split, refused;
///  - a statement of kind 2 shown in 216 bytes (as a bilateral one) landed late: ended with nothing shown, or with other
///    bytes, refused; with the whole stake's split, refused (the script asks the position written again with the other
///    side's quarter, and the rest back).
#[test]
fn v3_a_form_cannot_pass_for_another() {
    let w = world();
    let held = 5 * KAS1;
    let late = (T0 + 101) as u64;
    // KpfStmtState: no kind 2 to 4 on a reserve-backed position.
    let pos = Position { t: w.terms(), legs: vec![], a_key: xk(&w.w), b_key: xk(&w.c), a_margin: 20 * KAS1, b_margin: 0, cooldown: 0, dispute_period: PERIOD, bond_bps: 100, a_counter_margin: 0, b_counter_margin: 0, reserve: Some([0x77; 32]) };
    let live = OLive { s: pos.clone(), value: 20 * KAS1 as u64, id: Some(w.rid()), op: op(40), daa: 6_100 };
    for kind in [2i64, 3, 4, KIND_C_WITHDRAW] {
        let said = said_for(kind);
        let st = Statement { position: pos.hash(), dispute_period: PERIOD, max_delay: pos.t.late_daa, kind, t0: T0, arg: blake2b(&said), outs: Outs::of(&[Out { key: true, to: xk(&w.w), value: KAS1 }]).unwrap(), bond: pos.c_bond_for(kind.max(KIND_C_WITHDRAW), 0), stater_key: xk(&w.w), held: 20 * KAS1 };
        let ok = accepted(&w.raw(&live, &pos.fixed_hash(), &pos.moving(), pos.form(), &st, &said, 41), &w.keys);
        assert_eq!(ok, kind == KIND_C_WITHDRAW, "kind {kind} stated on a reserve-backed position");
    }
    // A reserve-backed statement late, ended with 216 bytes shown and the late bilateral split.
    let (st, _) = by_hand(Form::Other, KIND_C_WITHDRAW, 4 * KAS1, held, T0, xk(&w.w), 42);
    let fake: Vec<u8> = vec![0x20; BILATERAL_SHOWN];
    let lv = OLive { s: st, value: (held + 4 * KAS1) as u64, id: Some(w.rid()), op: op(42), daa: late };
    let b = w.void(&lv, &fake, &w.f, 43).unwrap();
    let sg = signed("a reserve-backed statement ended with 216 bytes shown", &b, &w.keys);
    let m = sg.tx.outputs.len() - 1;
    assert_eq!(st.void_rule(late, true), VoidRule::Late, "the model reads no shown position of kind 7");
    assert!(!script_takes(&sg, |t| {
        t.outputs[m].value = 10_000_000;
        t.outputs[m - 1].script_public_key = p2pk_spk(&xk(&w.w));
        t.outputs[m - 1].value = 292_500_000;
    }), "the late bilateral split for a reserve-backed statement");
    // Kind 2 on a position of 138 bytes.
    let (sp, plain) = by_hand(Form::Plain, 2, 4 * KAS1, held, T0, xk(&w.w), 44);
    let lp = OLive { s: sp, value: (held + 4 * KAS1) as u64, id: Some(w.rid()), op: op(44), daa: late };
    assert!(w.void(&lp, &fake, &w.f, 45).is_err(), "the builder: 216 bytes that are not the position");
    let bp = w.void(&lp, &plain, &w.f, 46).unwrap();
    let sgp = signed("kind 2 on 138 bytes, its own 171 shown", &bp, &w.keys);
    assert!(!accepted(&with_arg(&bp, 1, 14, bv(&fake)), &w.keys), "the script: 216 bytes that are not the position");
    assert!(!accepted(&with_arg(&bp, 1, 14, bv(&[])), &w.keys), "the script: nothing shown");
    let mp = sgp.tx.outputs.len() - 1;
    assert!(!script_takes(&sgp, |t| {
        t.outputs[mp].value = 10_000_000;
        t.outputs[mp - 1].script_public_key = p2pk_spk(&xk(&w.w));
        t.outputs[mp - 1].value = 292_500_000;
    }), "the late bilateral split for a position of 138 bytes");
    // Kind 2 shown as a bilateral position: whoever ends it cannot hide it.
    let (sb, shown) = by_hand(Form::Bilateral, 2, 4 * KAS1, held, T0, xk(&w.w), 47);
    let lb = OLive { s: sb, value: (held + 4 * KAS1) as u64, id: Some(w.rid()), op: op(47), daa: late };
    let bb = w.void(&lb, &shown, &w.f, 48).unwrap();
    signed("a bilateral statement late, ended with it shown", &bb, &w.keys);
    assert!(w.void(&lb, &[], &w.f, 49).is_err(), "the builder: nothing shown");
    assert!(!accepted(&with_arg(&bb, 1, 14, bv(&[])), &w.keys), "the script: nothing shown");
    assert!(!accepted(&with_arg(&bb, 1, 14, bv(&plain)), &w.keys), "the script: other bytes shown");
    // The whole stake's split, sent for it by a third key with the position shown: refused.
    let whole = w.void(&OLive { daa: (T0 - 1) as u64, ..lb.clone() }, &shown, &w.f, 50).unwrap();
    let mut t = whole.clone();
    t.entries[0].block_daa_score = late;
    assert!(!accepted(&t, &w.keys), "the whole stake's split for a late bilateral statement");
    // The stater neither side of the position shown: the builder takes the late void (since the exit's rebuild a key of
    // neither side states on this form too, its cut burned: docs/DESIGN-EXIT-ONE.md 2.3); the script refuses the outputs it
    // takes where the stater is side A, and the same outputs where it is neither (its cut is burned, not credited) (the void built as of a time ahead, then shown landed late, its outputs the late
    // split's: the position written again with B's margin raised by 0.975 KAS, the stater 2.925 KAS, the ender 0.1).
    let (kz, kw) = (xk(&w.z), xk(&w.w));
    for (a, what) in [(kw, "the stater side A"), (xk(&w.c), "the stater neither side")] {
        let bytes = bilateral_bytes(a, kz, 51);
        let (base, _) = by_hand(Form::Other, 2, 4 * KAS1, held, T0, kw, 51);
        let sn = Statement { position: blake2b(&bytes), ..base };
        let ln = OLive { s: sn, value: (held + 4 * KAS1) as u64, id: Some(w.rid()), op: op(51), daa: late };
        assert!(w.void(&ln, &bytes, &w.f, 52).is_ok(), "the builder, {what}");
        let ahead = signed(&format!("{what}: as of a time ahead"), &w.void(&OLive { daa: (T0 - 1) as u64, ..ln }, &bytes, &w.f, 53).unwrap(), &w.keys);
        let credited = blake2b(&with_number(&bytes, SHOWN_B_MARGIN_AT, 20 * KAS1 + 97_500_000));
        let taken = script_takes_landed(&ahead, late, |t| {
            let k = t.outputs.len();
            t.outputs[0].script_public_key = hash_spk(&w.lib, &credited);
            t.outputs[0].value = (held + 97_500_000) as u64;
            t.outputs[k - 1].value = 10_000_000;
            t.outputs[k - 2].script_public_key = p2pk_spk(&kw);
            t.outputs[k - 2].value = 292_500_000;
        });
        assert_eq!(taken, a == kw, "the script, {what}");
    }
}

/// Stated by `KpfStmtState` on a reserve-backed position by its user, of a time ahead, and ended at once by the user's
/// own key: the position as it was (its hash, which no time of the user's is in), and the user states again at once, of
/// the same time. Each round costs the user half the bond (0.1 KAS at the least), two copies' fees and two network
/// fees, as it did: on this form nothing but the price of each round holds a user that does it again and again. The
/// same, late (a time past): as it did too.
#[test]
fn v4_a_reserve_backed_position_pays_as_it_did() {
    let w = world();
    let pos = Position { t: w.terms(), legs: vec![], a_key: xk(&w.w), b_key: xk(&w.c), a_margin: 20 * KAS1, b_margin: 0, cooldown: 0, dispute_period: PERIOD, bond_bps: 100, a_counter_margin: 0, b_counter_margin: 0, reserve: Some([0x77; 32]) };
    let said = said_for(KIND_C_WITHDRAW);
    let mut costs = vec![];
    for (t0, landed) in [(T0 + 1_000, T0 + 10), (T0, T0 + 101)] {
        let st = Statement { position: pos.hash(), dispute_period: PERIOD, max_delay: pos.t.late_daa, kind: KIND_C_WITHDRAW, t0, arg: blake2b(&said), outs: Outs::of(&[Out { key: false, to: pos.hash(), value: 20 * KAS1 }]).unwrap(), bond: pos.c_bond_for(KIND_C_WITHDRAW, 0), stater_key: xk(&w.w), held: 20 * KAS1 };
        assert_eq!(st.bond, NOTE_MIN, "the least bond");
        let mut live = OLive { s: pos.clone(), value: 20 * KAS1 as u64, id: Some(w.rid()), op: op(80), daa: 6_100 };
        for round in 0..2u8 {
            let s1 = signed(&format!("round {round}: stated"), &w.raw(&live, &pos.fixed_hash(), &pos.moving(), pos.form(), &st, &said, 81 + 2 * round), &w.keys);
            let stated = nth(&s1, 0, st, landed as u64 + round as u64);
            assert!(!st.in_time(stated.daa));
            let l1 = signed(&format!("round {round}: ended at once by the user"), &w.void(&stated, &[], &w.w, 82 + 2 * round).unwrap(), &w.keys);
            assert_eq!((l1.tx.outputs[0].value, &l1.tx.outputs[0].script_public_key), (live.value, &hash_spk(&w.lib, &pos.hash())), "round {round}: the position as it was");
            let spent = 2 * 1_000 * KAS1 - paid(&s1, &xk(&w.w)) - paid(&l1, &xk(&w.w));
            assert_eq!(spent, NOTE_MIN / 2 + 2 * ORACLE_FEE + s1.fee as i64 + l1.fee as i64, "round {round}: half the bond, two copies' fees and two network fees");
            costs.push((t0, spent, s1.fee, l1.fee));
            live = nth(&l1, 0, pos.clone(), landed as u64 + 1 + round as u64);
        }
    }
    println!("v4 a reserve-backed position at the least bond, each round by the user's own key (the time, sompi, the statement's fee, the void's): {costs:?}");
    // Pinned, at the relay floor: 0.116357 KAS a round, ahead or late (0.1 lost, 0.004 to the copies, the fees; the
    // price of `5b26ad3`, the void's fee 0.000145 KAS more than at `9ddee78` for the script's 145 more bytes, review T35's
    // rule of the quarter).
    // (Branch par/script: the void's script 498 bytes longer, 0.116955 KAS a round.)
    // (The live t0 fix: `KpfStmtState` 14 bytes longer, 0.116983 KAS a round.)
    // (The exit's rebuild, docs/DESIGN-EXIT-ONE.md: the void's script 8 bytes shorter, 0.116975 KAS a round.)
    // (The library compiled for size, docs/SIZE-V23.md: 0.115366 KAS a round.)
    // (The committee's silence, docs/DESIGN-SILENCE.md decision 156: the void's script 24 bytes longer, 0.11539 KAS.)
    // (The split's compiler, docs/DESIGN-SPLIT.md: the statement's and the void's scripts shorter, 0.114992 KAS.)
    // (Every script that pays at an output counted from the last stands alone, docs/audit/REVIEW-A24C-reserves.md, A24C-F5:
    // the void's script 76 bytes longer, 0.115068 KAS.)
    assert!(costs.iter().all(|c| c.1 == 11_506_800), "{costs:?}");
}

/// Stated by `KpfStmtState` on a reserve: a call (kind 11) by a stranger's key of a time ahead, and a withdrawal by its
/// holder landed late, each ended at once by its stater's key: the reserve as it was, and the stranger calls again at
/// once. A call's bond is a hundredth of what the reserve holds at the least (10 KAS on 1,000 KAS): each round costs the
/// stranger half of it (5 KAS) and the fees, as it did; the holder's late withdrawal half its bond.
#[test]
fn v5_a_reserve_pays_as_it_did() {
    let w = world();
    let s = Reserve { t: w.terms(), rows: [ReserveRow::EMPTY; 4].into(), owner: xk(&w.c), held: 1_000 * KAS1, cooldown: 0, dispute_period: PERIOD, bond_bps: 1_000, sid: [0; 32], basis: 0, called: 0, owed: 0, claims: Default::default(), root: Reserve::root_opened(), dgross: 0 }.seeded(&SEED, &w.markets[0].committee_id);
    let held = (s.held + RESERVE_CARRIER) as i64;
    for (kind, by, t0, landed, n) in [(KIND_CALL, &w.z, T0 + 1_000, T0 + 10, 90u8), (KIND_CALL, &w.z, T0, T0 + 101, 94), (KIND_RESERVE_WITHDRAW, &w.c, T0, T0 + 101, 98)] {
        let said = said_for(kind);
        let bond = if kind == KIND_CALL { s.call_bond() } else { s.bond() };
        let st = Statement { position: s.hash(), dispute_period: PERIOD, max_delay: s.t.late_daa, kind, t0, arg: blake2b(&said), outs: Outs::of(&[Out { key: false, to: s.hash(), value: held }]).unwrap(), bond, stater_key: xk(by), held };
        assert_eq!(st.void_split(landed as u64, false), (0, bond / 2, bond - bond / 2), "kind {kind}: half and half");
        let mut live = OLive { s: s.clone(), value: held as u64, id: Some(w.rid()), op: op(n), daa: 6_100 };
        for round in 0..2u8 {
            let s1 = signed(&format!("kind {kind}, round {round}, stated"), &w.raw(&live, &s.fixed_hash(), &s.moving(), s.form(), &st, &said, n + 1 + 2 * round), &w.keys);
            let l1 = signed(&format!("kind {kind}, round {round}, ended at once by its stater"), &w.void(&nth(&s1, 0, st, landed as u64 + round as u64), &[], by, n + 2 + 2 * round).unwrap(), &w.keys);
            assert_eq!((l1.tx.outputs[0].value as i64, &l1.tx.outputs[0].script_public_key), (held, &hash_spk(&w.lib, &s.hash())), "kind {kind}, round {round}: the reserve as it was");
            let spent = 2 * 1_000 * KAS1 - paid(&s1, &xk(by)) - paid(&l1, &xk(by));
            assert_eq!(spent, bond - bond / 2 + 2 * ORACLE_FEE + s1.fee as i64 + l1.fee as i64, "kind {kind}, round {round}: half the bond and the fees");
            live = nth(&l1, 0, s.clone(), landed as u64 + 1 + round as u64);
        }
        if kind == KIND_CALL {
            assert_eq!(bond, 10 * KAS1, "a hundredth of 1,000 KAS");
        }
    }
}
