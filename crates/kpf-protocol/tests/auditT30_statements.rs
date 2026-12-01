//! Review T30 (docs/DESIGN-STATEMENT-HARDENING.md): what a false statement that nobody disputes takes TODAY, at the
//! engine. Each test DOCUMENTS A DEFECT OF WHAT IS BUILT: it passes while asserting the defective behaviour. Every
//! transaction is built, signed and run through `verify::verify` (and, through `signed`, a sompi less at each output
//! is refused). Harness copied from `thin_draw.rs`.
//!
//! (i)   a lie on an account of one shard writes a note that ANOTHER shard of the registry pays (H1);
//! (ii)  any key states a draw, and undisputed it takes the shard (H2);
//! (iii) a lie that asks nothing writes legs; a later leaving that is right by the rule takes them out (H3);
//! (iv)  a stranger's step (kind 9) for 0.2 KAS takes the user's coins and, by a note, its shard (H4);
//! (v)   the paper's (b) shape is not enough: a mark (13) whose note asks below nothing (T = 0 by the paper's sum)
//!       moves a leg's entry, and a right leaving takes the difference.

use kaspa_consensus_core::tx::{TransactionId, TransactionOutpoint};
use kaspa_consensus_core::Hash;
use kpf_protocol::cmarket::CMarket;
use kpf_protocol::committee::*;
use kpf_protocol::covered::{leg_entered, ALL, KIND_C_LEAVE, KIND_C_MARK, KIND_C_STEP, KIND_C_TAKE};
use kpf_protocol::cross::{XLeg, XTerms};
use kpf_protocol::oracle_build::{OBuilt, OLive, OSigned};
use kpf_protocol::reserve::{shard_sid, Left, MarkNote, Rest, Shard, ShardRow, NOTE_BACK, NOTE_MIN, SHARD_CARRIER};
use kpf_protocol::state::LONG;
use kpf_protocol::thin::{Account, Out, Outs, Pointed, Stated};
use kpf_protocol::thin_build::*;
use kpf_protocol::tx::{p2pk_spk, KeySet, KeyUtxo, MIN_FEE_RATE};
use secp256k1::{Keypair, Secp256k1, SecretKey};

const KAS1: i64 = 100_000_000;
const T0: i64 = 6_500;
const P10: i64 = 1_000_000_000;
const SEED: [u8; 32] = [0x5e; 32];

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
fn out_of(sg: &OSigned, spk: &kaspa_consensus_core::tx::ScriptPublicKey) -> (usize, u64) {
    let k = sg.tx.outputs.iter().position(|o| &o.script_public_key == spk).expect("the output");
    (k, sg.tx.outputs[k].value)
}
fn pays(sg: &OSigned, key: &[u8; 32], value: i64) -> bool {
    sg.tx.outputs.iter().any(|o| o.script_public_key == p2pk_spk(key) && o.value == value as u64)
}

struct World {
    /// The shard's owner (side B of the covered accounts).
    c: Keypair,
    /// A user; in (ii) the stranger.
    w: Keypair,
    /// A third key: in (iv) the stranger.
    f: Keypair,
    /// The attacker of (i), (iii), (v).
    z: Keypair,
    keys: KeySet,
    markets: Vec<CMarket>,
    lib: [u8; 32],
    scripts: Vec<LibScript>,
    /// A registry's anchor: every account, shard and note below is under its id.
    anchor: Anchor,
}

impl World {
    fn script(&self, name: &str) -> LibScript {
        self.scripts.iter().find(|s| s.s == name).cloned().unwrap_or_else(|| panic!("{name}"))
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
    fn committee(&self) -> [u8; 32] {
        self.markets[0].committee_id
    }
    /// A shard of the registry: 100 KAS, the owner `c`, a dispute period of 50 DAA, a bond rate of 10 %, no leg,
    /// its id of the seed `seed`.
    fn shard(&self, seed: [u8; 32], n: u8) -> OLive<Shard> {
        let s = Shard {
            t: self.terms(),
            rows: [ShardRow::EMPTY; 4].into(),
            owner: xk(&self.c),
            held: 100 * KAS1,
            expiry: 0,
            dispute_daa: 50,
            bond_bps: 1_000,
            sid: [0; 32],
            basis: 0,
            called: 0,
            owed: 0,
            claims: Default::default(),
            root: Shard::root_opened(),
            dgross: 0,
        }
        .seeded(&seed, &self.committee());
        OLive { s, value: (s.held + SHARD_CARRIER) as u64, id: Some(self.rid()), op: op(n), daa: 6_100 }
    }
    /// A covered account of `user` under `shard` (made by hand, as the tests of `thin_draw` make theirs).
    fn cov(&self, shard: &OLive<Shard>, user: &Keypair, legs: &[XLeg], coins: i64, n: u8) -> OLive<Account> {
        let s = Account { t: self.terms(), legs: legs.to_vec(), a_key: xk(user), b_key: xk(&self.c), a_margin: coins, b_margin: 0, expiry: 0, dispute_daa: 50, bond_bps: 1_000, a_min_counter: legs.len() as i64, b_min_counter: 0, shard: Some(shard.s.sid) };
        OLive { s, value: coins as u64, id: shard.id, op: op(n), daa: 6_100 }
    }
    /// A futures leg of market `i` as it stands in a covered account (entered at time 0).
    fn leg(&self, i: usize, units: i64, entry: i64) -> XLeg {
        let m = &self.markets[i];
        let l = XLeg { market: m.id(), committee: m.committee_id, scale: m.p.scale, price_max: m.p.price_max, size: units * m.p.scale, dir: LONG, entry };
        leg_entered(&l, 0)
    }
    /// `KpfTChange.state` of `st` on the account, signed by its claimer, landed at `daa`.
    fn stated(&self, what: &str, acct: &OLive<Account>, st: &Stated, said: &[u8], who: &Keypair, daa: u64) -> OLive<Stated> {
        let f = [fund(xk(who), 34)];
        let b = account_state(&self.lib, acct, &self.script("KpfTChange"), st, said, self.payer(who, &f)).unwrap();
        let sg = signed(what, &b, &self.keys);
        nth(&sg, 0, *st, daa)
    }
    /// `KpfTChangeSettle`: nobody disputed it.
    fn settled(&self, what: &str, live: &OLive<Stated>, who: &Keypair) -> OSigned {
        let f = [fund(xk(who), 35)];
        let b = stated_settle(&self.lib, live, &self.script("KpfTChangeSettle"), self.payer(who, &f)).unwrap();
        signed(what, &b, &self.keys)
    }
    /// `KpfTLeft` / `KpfTLeftAll`: the note applied to the shard.
    fn left(&self, what: &str, shard: &OLive<Shard>, note: &OLive<Left>, who: &Keypair) -> (OSigned, Shard, Option<Rest>) {
        let f = [fund(xk(who), 36)];
        let (b, next, rest) = left_apply(&self.lib, shard, note, &self.script(left_script_on(&shard.s, note.s.legs.len())), self.payer(who, &f)).unwrap();
        (signed(what, &b, &self.keys), next, rest)
    }
}

fn world() -> World {
    let (c, w, f, z) = (kp(2), kp(3), kp(9), kp(7));
    let mut keys = KeySet::new();
    for k in [&c, &w, &f, &z] {
        keys.add_keypair(*k);
    }
    let rid = Hash::from_bytes([0x52; 32]);
    let mut markets: Vec<CMarket> = (0..4u8).map(|i| CMarket::testnet(rid.as_bytes(), [0xc0 + i; 32])).collect();
    markets.sort_by_key(|m| kpf_protocol::books::Key::futures(m.id()).numbers());
    let funds = if cfg!(feature = "legacy") { vec![fund(xk(&f), 200), fund(xk(&f), 251)] } else { vec![fund(xk(&f), 200)] };
    let (g, lib) = lib_genesis(1, 10 * KAS1 as u64, Payer { funds: &funds, change_to: xk(&f), rate: MIN_FEE_RATE }).unwrap();
    let gs = g.sign(&keys).expect("genesis");
    let scripts = lib_scripts(&gs.tx, 6_000);
    let rf = vec![fund(xk(&z), 0x77)];
    let (rg, _) = registry_genesis(&lib, 2, KAS1 as u64, Payer { funds: &rf, change_to: xk(&z), rate: MIN_FEE_RATE }).unwrap();
    let rs = rg.sign(&keys).expect("a registry's genesis");
    assert!(kpf_protocol::verify::verify(&rs.tx, &rs.entries).is_ok());
    let anchor = registry_anchors(&rs.tx, &lib, 6_000).remove(0);
    World { c, w, f, z, keys, markets, lib, scripts, anchor }
}

/// What a covered account's statement shows where nothing reads it unless it is disputed: two numbers, a chain, a
/// head, no row (80 bytes; `KpfTChange` 280-288 checks only the length).
fn blank_said() -> Vec<u8> {
    vec![0u8; 80]
}

/// A statement of `kind` by `claimer` on the account, with the outputs `outs` and the bytes `said`, at the account's
/// own bond, period and lateness (what `account_state` holds a statement to), at the time `t0`.
fn lie(acct: &OLive<Account>, kind: i64, said: &[u8], outs: Outs, claimer: &Keypair, t0: i64) -> Stated {
    let a = &acct.s;
    let amount = kpf_protocol::state::int8(&said[..8]);
    Stated { position: a.hash(), window: a.dispute_daa, late: a.t.late_daa, kind, t0, arg: blake2b(said), outs, bond: a.c_bond_for(kind, amount), claimer: xk(claimer), held: acct.value as i64 }
}

// ---------------------------------------------------------------- (i)

/// DEFECT (H1, Critical). An account of the attacker's own, opened under the registry with a shard id of a seed of
/// its own (it signs as user AND as "clearing party": `KpfTOpenC` 110-121 asks no shard to exist) and a dispute
/// period of NOTHING (`KpfTOpenC` checks no period; `KpfTShardOpen` neither). A take (kind 7) stated on it writes, at
/// entry 1, a note naming ANOTHER shard S2 of the registry (`KpfTChangeSettle` 163-177: any state under the
/// registry's id). It lands at its time and lateness, so no dispute is taken (`KpfTPoint` 138) and it is applied at
/// once (`KpfTChangeSettle` 115-117). S2 pays it (`KpfTLeft` 117 reads only the note's shard id; 141-158 the leg's
/// market and that the row's gross stays above nothing). S2's honest user's leg is gone from S2's books.
#[test]
fn i_a_lie_on_an_account_of_the_attackers_own_writes_a_note_that_another_shard_pays() {
    let w = world();
    // S2: an honest shard of the registry, 100 KAS; an honest user is long 10 units of market 0 in it.
    let honest = w.leg(0, 10, P10);
    let s2 = {
        let x = w.shard([0x22; 32], 12);
        OLive { s: x.s.booked(&honest).unwrap(), ..x }
    };
    // The attacker's account: 1 KAS, no leg, period 0, bond rate 0 (the bond is then a note's least, 0.2 KAS).
    let mut a = Account { t: w.terms(), legs: vec![], a_key: xk(&w.z), b_key: xk(&w.z), a_margin: KAS1, b_margin: 0, expiry: 0, dispute_daa: 0, bond_bps: 0, a_min_counter: 0, b_min_counter: 0, shard: None };
    let own_seed = [0xa5; 32];
    a.shard = Some(shard_sid(&own_seed, &w.committee(), &a.terms(), &a.periods()));
    assert_ne!(a.shard, Some(s2.s.sid));
    let f = [fund(xk(&w.z), 40)];
    let ob = account_open_c(&w.lib, &w.anchor, &w.script("KpfTOpenC"), &a, own_seed, w.committee(), w.payer(&w.z, &f)).unwrap();
    let opened = signed("(i) the attacker's account opened: period 0, its own sid, it signs as both keys", &ob, &w.keys);
    let (k, _) = out_of(&opened, &hash_spk(&w.lib, &a.hash()));
    let acct = nth(&opened, k, a.clone(), 6_200);
    assert_eq!(acct.id, s2.id, "the account is under the registry's id, as S2 is");

    // The lie: the account as it is, and a note to S2 of a leg of S2's market asking 150 KAS (S2 holds 100).
    let note = Left { sid: s2.s.sid, legs: vec![w.leg(0, 10, P10)], key: xk(&w.z), asked: 150 * KAS1 };
    let outs = Outs::with_notes(&[(Out { key: false, to: a.hash(), value: KAS1 }, false), (Out { key: false, to: note.hash(), value: NOTE_MIN }, true)]).unwrap();
    // (It lands at its time and its lateness: the last time to dispute it is the time it landed.)
    let st = lie(&acct, KIND_C_TAKE, &blank_said(), outs, &w.z, T0);
    assert_eq!((st.bond, st.window), (NOTE_MIN, 0), "bond 0.2 KAS, period 0");
    let live = w.stated("(i) the lie stated", &acct, &st, &blank_said(), &w.z, (T0 + st.late) as u64);
    let fd = [fund(xk(&w.f), 41)];
    assert!(point_dispute(&w.lib, &live, &w.script("KpfTPoint"), xk(&w.f), 0, w.payer(&w.f, &fd)).is_err(), "no dispute of it lands in time (KpfTPoint 138)");
    let sg = w.settled("(i) applied at once, nobody could dispute it", &live, &w.z);
    assert!(pays(&sg, &xk(&w.z), NOTE_MIN), "its bond back");
    let (k, v) = out_of(&sg, &hash_spk(&w.lib, &note.hash()));
    assert_eq!(v, NOTE_MIN as u64);
    let nlive = nth(&sg, k, note.clone(), 6_700);
    assert_eq!(nlive.id, s2.id, "the note is under the registry's id: S2 takes it");

    // S2 pays all it holds and owes the rest by a note of the rest.
    let (ap, next, rest) = w.left("(i) S2 pays a note an account of no shard of S2's wrote", &s2, &nlive, &w.z);
    assert!(pays(&ap, &xk(&w.z), 100 * KAS1), "S2's 100 KAS to the attacker");
    assert_eq!((next.held, next.owed, rest.map(|r| r.amount)), (0, 50 * KAS1, Some(50 * KAS1)));
    // The honest user's leg is out of S2's books: its own note is applied by nothing.
    let mine = Left { sid: s2.s.sid, legs: vec![honest], key: xk(&w.w), asked: 3 * KAS1 };
    assert!(next.left(&mine).is_err(), "the honest user's note no longer applies");
    println!("(i) taken: 100 KAS now and 50 owed, for a bond of 0.2 KAS given back; the victim had no time at all");
}

// ---------------------------------------------------------------- (ii)

/// DEFECT (H2, High). A draw (kind 5) stated by a stranger's key: `KpfTChange` checks no claimer for it (163-167
/// check only that the claimer signs). Undisputed, `KpfTChangeSettle` pays the stranger the shard's coins; or the
/// shard is written with the stranger as its owner. The owner must dispute within the shard's period (here 50 DAA,
/// by default 600) and have the end answered (`KpfTShardEnd` 188). Bond: the held at the shard's rate, 1 KAS at
/// the least (here 10 KAS on 100).
#[test]
fn ii_a_draw_by_any_key_undisputed_takes_the_shard() {
    let w = world();
    let s0 = w.shard(SEED, 12);
    let shard = OLive { s: s0.s.booked(&w.leg(0, 10, P10)).unwrap(), ..s0 };
    let s = shard.s;
    let prices = [P10, 0, 0, 0];
    // The owner's draw, for its bytes and its bond.
    let max = s.draw_max(&prices);
    let f = [fund(xk(&w.c), 30)];
    let (_, st, d) = shard_draw(&w.lib, &shard, &w.script("KpfTChange"), max, prices, T0, w.payer(&w.c, &f)).unwrap();
    let said = s.traced(&d, false).expect("a trace").said();
    assert_eq!(st.bond, 10 * KAS1);
    let state = |lie: &Stated| {
        let f = [fund(xk(&w.w), 31)];
        let b = state_raw(&w.lib, &shard, &s.fixed_hash(), &s.moving(), lie, &said, s.form(), &w.script("KpfTChange"), w.payer(&w.w, &f)).unwrap();
        nth(&signed("(ii) a stranger's draw stated", &b, &w.keys), 0, *lie, 6_510)
    };
    // All it holds, to the stranger.
    let all = Stated { claimer: xk(&w.w), outs: Outs::of(&[Out { key: false, to: s.drawn(s.held, T0).hash(), value: shard.value as i64 - s.held }, Out { key: true, to: xk(&w.w), value: s.held }]).unwrap(), ..st };
    let sg = w.settled("(ii) a stranger's draw of all the shard holds, applied", &state(&all), &w.w);
    assert!(pays(&sg, &xk(&w.w), 100 * KAS1) && pays(&sg, &xk(&w.w), 10 * KAS1), "the shard's 100 KAS and the bond back, to the stranger");
    // Or the shard is the stranger's.
    let mine = Shard { owner: xk(&w.w), ..s };
    let took = Stated { claimer: xk(&w.w), outs: Outs::of(&[Out { key: false, to: mine.hash(), value: shard.value as i64 }]).unwrap(), ..st };
    let sg = w.settled("(ii) a stranger's draw that writes the shard as its own, applied", &state(&took), &w.w);
    assert_eq!(sg.tx.outputs[0].script_public_key, hash_spk(&w.lib, &mine.hash()), "the shard goes on with the stranger as its owner");
    println!("(ii) taken: 100 KAS (or the shard), bond 10 KAS given back; the owner had the shard's period after t0 and the lateness");
}

// ---------------------------------------------------------------- (iii)

/// DEFECT (H3, Critical). Laundering. Statement 1 (the user's take, kind 7, asking nothing of the shard) writes the
/// account with a leg nobody entered: long 10 units of market 0 entered at 1 KAS. Statement 2 is the leaving of
/// that leg, right by the rule at the price of 10: the model and `KpfTCEnd` answer it right. The shard pays.
#[test]
fn iii_a_lie_that_asks_nothing_writes_a_leg_and_a_right_leaving_takes_it_out() {
    let w = world();
    let s0 = w.shard(SEED, 12);
    // Another user is long 10 units of market 0: the row has the gross the attacker's note needs.
    let shard = OLive { s: s0.s.booked(&w.leg(0, 10, P10)).unwrap(), ..s0 };
    let acct = w.cov(&shard, &w.z, &[], KAS1, 80);
    // Statement 1: the rule's bytes of a take of 0.8 KAS, and outputs of its own: the account with the leg.
    let fake = Account { legs: vec![w.leg(0, 10, P10 / 10)], a_min_counter: 1, ..acct.s.clone() };
    let (st0, s0said, _) = acct.s.c_state(KIND_C_TAKE, KAS1 - NOTE_MIN, 0, &[], T0, acct.value as i64, xk(&w.z)).unwrap();
    let st = Stated { outs: Outs::of(&[Out { key: false, to: fake.hash(), value: KAS1 }]).unwrap(), ..st0 };
    assert_eq!(st.bond, NOTE_MIN);
    assert_eq!(acct.s.c_wrong_point(KIND_C_TAKE, &s0said, &st.claimer, &st.outs, acct.value as i64, T0, &[]), Some(0), "statement 1 is wrong: disputed in time, it loses 0.2 KAS");
    let live = w.stated("(iii) statement 1: a take that writes a leg", &acct, &st, &s0said.said(), &w.z, 6_510);
    let sg = w.settled("(iii) statement 1 applied", &live, &w.z);
    let faked = nth(&sg, 0, fake.clone(), 6_600);
    // Statement 2: the leaving of every leg at 10, by the rule.
    let f = [fund(xk(&w.z), 42)];
    let (b, st2, s2said, o) = c_state(&w.lib, &faked, &w.script("KpfTChange"), KIND_C_LEAVE, 0, ALL, &[P10], T0 + 200, xk(&w.z), w.payer(&w.z, &f)).unwrap();
    assert_eq!(faked.s.c_wrong_point(KIND_C_LEAVE, &s2said, &st2.claimer, &st2.outs, faked.value as i64, T0 + 200, &[P10]), None, "statement 2 is the rule's");
    let live2 = nth(&signed("(iii) statement 2: the leaving, right by the rule", &b, &w.keys), 0, st2, 6_710);
    // (Disputed, its end is answered right: a watcher that disputes it loses its bond.)
    {
        let fw = [fund(xk(&w.w), 43)];
        let (pb, q) = point_dispute(&w.lib, &live2, &w.script("KpfTPoint"), xk(&w.w), 0, w.payer(&w.w, &fw)).unwrap();
        let ps = signed("(iii) statement 2 disputed", &pb, &w.keys);
        let ql: OLive<Pointed> = nth(&ps, 0, q, 6_720);
        let (eb, right) = c_end(&w.lib, &ql, &faked.s, &s2said, &w.script("KpfTCEnd"), xk(&w.w), w.payer(&w.w, &fw), None).unwrap();
        assert!(right, "statement 2's end is answered right");
        signed("(iii) statement 2's end answered right", &eb, &w.keys);
    }
    let sg2 = w.settled("(iii) statement 2 applied", &live2, &w.z);
    let note = o.note.clone().unwrap();
    assert_eq!(note.asked, 89 * KAS1, "a gain of 90 less 1 % of the 100 the leg is worth");
    let (k, _) = out_of(&sg2, &hash_spk(&w.lib, &note.hash()));
    let (ap, next, rest) = w.left("(iii) the shard pays the laundered leg", &shard, &nth(&sg2, k, note.clone(), 6_800), &w.z);
    assert!(pays(&ap, &xk(&w.z), 89 * KAS1 + NOTE_BACK), "89 KAS of the shard's, and the note's 5 of the attacker's own bond");
    assert_eq!((next.held, rest), (11 * KAS1, None));
    println!("(iii) taken: 89 KAS for bonds of 0.2 and 5.2 KAS, all given back; only statement 1 is wrong, and it asks nothing");
}

// ---------------------------------------------------------------- (iv)

/// DEFECT (H4, Critical as built). The cheapest lie: a step (kind 9, anyone's) by a stranger on a user's account of
/// 2 KAS (a bond of 0.2 KAS). Its first entry pays the account's coins to the stranger and ends the account; its
/// second is a note of the user's own leg to the account's shard asking all the shard holds.
#[test]
fn iv_a_strangers_step_takes_the_users_coins_and_its_shard() {
    let w = world();
    let s0 = w.shard(SEED, 12);
    let leg = w.leg(0, 1, P10);
    let shard = OLive { s: s0.s.booked(&leg).unwrap(), ..s0 };
    let acct = w.cov(&shard, &w.w, &[leg], 2 * KAS1, 81);
    let note = Left { sid: shard.s.sid, legs: vec![leg], key: xk(&w.f), asked: shard.s.held };
    let outs = Outs::with_notes(&[(Out { key: true, to: xk(&w.f), value: 2 * KAS1 }, false), (Out { key: false, to: note.hash(), value: NOTE_MIN }, true)]).unwrap();
    let st = lie(&acct, KIND_C_STEP, &blank_said(), outs, &w.f, T0);
    assert_eq!(st.bond, NOTE_MIN);
    let live = w.stated("(iv) a stranger's step stated", &acct, &st, &blank_said(), &w.f, 6_510);
    let sg = w.settled("(iv) the stranger's step applied", &live, &w.f);
    assert!(pays(&sg, &xk(&w.f), 2 * KAS1), "the user's coins to the stranger");
    let (k, _) = out_of(&sg, &hash_spk(&w.lib, &note.hash()));
    let (ap, next, _) = w.left("(iv) the shard pays the stranger's note of the user's leg", &shard, &nth(&sg, k, note.clone(), 6_600), &w.f);
    assert!(pays(&ap, &xk(&w.f), 100 * KAS1));
    assert_eq!((next.held, next.rows[0]), (0, ShardRow::EMPTY));
    println!("(iv) taken: 2 KAS of the user's and 100 of the shard's, for a bond of 0.2 KAS given back");
}

// ---------------------------------------------------------------- (v): the paper's (b) shape, at the engine

/// FINDING on the paper's (b) and (a). A mark (kind 13) whose outputs keep every line of the paper's table for a
/// covered account's kinds: keys, shard, terms, periods, rate, time, count; the legs the legs shown with the marked
/// one at the price said; the coins as before; no debt; the note of the account's own shard, kind 13 and user, with
/// what it asks in clear: below nothing (-90 KAS), so the paper's T is 0 and the bond is the rule's. The note asks
/// below nothing and `KpfTMarkNote` (131) applies none such, so the shard's books keep the old entry. A later
/// leaving, right by the rule, is asked from the price said. Run on today's scripts, which the paper does not change
/// for this path (`KpfTChangeSettle`, `KpfTCEnd`, `KpfTLeft`).
#[test]
fn v_a_mark_below_nothing_fits_the_papers_shape_and_a_right_leaving_launders_it() {
    let w = world();
    let s0 = w.shard(SEED, 12);
    let leg = w.leg(0, 10, P10);
    let shard = OLive { s: s0.s.booked(&leg).unwrap(), ..s0 };
    let acct = w.cov(&shard, &w.z, &[leg], 5 * KAS1, 82);
    let low = P10 / 10;
    let marked = Account { legs: vec![XLeg { entry: low, ..leg }], ..acct.s.clone() };
    let mark = MarkNote { sid: shard.s.sid, leg, entry: low, key: xk(&w.z), asked: -90 * KAS1 };
    // (b)'s lines, one by one.
    let (x, y) = (&acct.s, &marked);
    assert!(x.a_key == y.a_key && x.b_key == y.b_key && x.shard == y.shard && x.t == y.t && x.dispute_daa == y.dispute_daa && x.bond_bps == y.bond_bps && x.expiry == y.expiry);
    assert!(y.a_min_counter == x.a_min_counter && y.a_margin <= x.a_margin && y.b_margin >= 0 && y.legs.len() == x.legs.len());
    assert!(mark.sid == x.shard.unwrap() && mark.key == x.a_key && mark.asked == (low - leg.entry) * 10);
    let t_paper = mark.asked.max(0);
    assert_eq!(t_paper, 0, "the paper's T: the note's ask above nothing, no debt lowered, no take");
    let outs = Outs::with_notes(&[(Out { key: false, to: marked.hash(), value: 5 * KAS1 }, false), (Out { key: false, to: mark.hash(), value: NOTE_MIN }, true)]).unwrap();
    let st = lie(&acct, KIND_C_MARK, &blank_said(), outs, &w.z, T0);
    assert_eq!(st.bond, KAS1 / 2 + NOTE_BACK, "the rule's bond and NOTE_BACK: the paper's T/10 adds nothing");
    let live = w.stated("(v) a mark below nothing stated", &acct, &st, &blank_said(), &w.z, 6_510);
    let sg = w.settled("(v) the mark applied", &live, &w.z);
    let after = nth(&sg, 0, marked.clone(), 6_600);
    let (k, _) = out_of(&sg, &hash_spk(&w.lib, &mark.hash()));
    let f = [fund(xk(&w.z), 44)];
    assert!(mark_apply(&w.lib, &shard, &nth(&sg, k, mark, 6_600), &w.script("KpfTMarkNote"), w.payer(&w.z, &f)).is_err(), "no script applies a mark that asks below nothing");
    // The leaving at the true price, 10 (the leg's true gain: nothing).
    let (b, st2, s2said, o) = c_state(&w.lib, &after, &w.script("KpfTChange"), KIND_C_LEAVE, 0, ALL, &[P10], T0 + 200, xk(&w.z), w.payer(&w.z, &f)).unwrap();
    assert_eq!(after.s.c_wrong_point(KIND_C_LEAVE, &s2said, &st2.claimer, &st2.outs, after.value as i64, T0 + 200, &[P10]), None, "the leaving is the rule's");
    let live2 = nth(&signed("(v) the leaving stated", &b, &w.keys), 0, st2, 6_710);
    let sg2 = w.settled("(v) the leaving applied", &live2, &w.z);
    let note = o.note.clone().unwrap();
    let (k, _) = out_of(&sg2, &hash_spk(&w.lib, &note.hash()));
    let (ap, next, _) = w.left("(v) the shard pays the marked leg's false gain", &shard, &nth(&sg2, k, note.clone(), 6_800), &w.z);
    assert_eq!(note.asked, 89 * KAS1);
    assert!(pays(&ap, &xk(&w.z), 89 * KAS1 + NOTE_BACK));
    assert_eq!(next.held, 11 * KAS1);
    // The user kept its 5 KAS: the account ends paying them (the leaving of every leg).
    assert_eq!(o.paid, 5 * KAS1);
    println!("(v) taken: 89 KAS of a leg that gained nothing, for a mark whose T by the paper's sum is 0 (bond 0.5 + 5)");
}
