//! Options, step O1, the committee's part (docs/DESIGN-OPTIONS.md 2.8, 3.1 and 9, "The day table and note", "The
//! exit"): the committee that writes day tables (`KpfCommitteeDay`), its `KpfDayTable` and `KpfDayNote`, at the engine.
//! Every transaction is built by the library's builders, signed and run in the rusty-kaspa engine (`verify::verify`);
//! each refusal changes one thing of an accepted transaction.

use kaspa_consensus_core::tx::{TransactionId, TransactionOutpoint};
use kaspa_consensus_core::Hash;
use kpf_protocol::committee::{sign_price, Attestation, ChargeParams, Committee, CommitteeParams, DayNote, DayTable, Member, SignedPrice, EMPTY_TABLE, NO_HOLDS};
use kpf_protocol::committee_build::{self as cb, CObj, COMMITTEE_CARRIER};
use kpf_protocol::oracle_build::{OBuilt, OLive, OSigned};
use kpf_protocol::options::{exit_daa, DAY_TABLE_LIFE, HOUR_DAA};
use kpf_protocol::tx::{p2pk_spk, KeySet, KeyUtxo, MIN_FEE_RATE};
use secp256k1::{Keypair, Secp256k1, SecretKey};

const KAS: i64 = 100_000_000;
const P10: i64 = 1_000_000_000;
const E: i64 = 3_000;

fn kp(seed: u8) -> Keypair {
    Keypair::from_secret_key(&Secp256k1::new(), &SecretKey::from_slice(&[seed; 32]).expect("a secret key"))
}
fn xk(k: &Keypair) -> [u8; 32] {
    k.x_only_public_key().0.serialize()
}
fn op(n: u32) -> TransactionOutpoint {
    let mut b = [0u8; 32];
    b[..4].copy_from_slice(&n.to_le_bytes());
    b[31] = 0x0d;
    TransactionOutpoint { transaction_id: TransactionId::from_bytes(b), index: 0 }
}
fn fund(key: [u8; 32], n: u32) -> KeyUtxo {
    KeyUtxo { outpoint: op(10_000 + n), amount: 2_000 * KAS as u64, daa: 0, key }
}

struct W {
    members: [Keypair; 3],
    f: Keypair,
    keys: KeySet,
    cid: Hash,
    market: [u8; 32],
}

fn world() -> W {
    let f = kp(9);
    let members = [kp(101), kp(102), kp(103)];
    let mut keys = KeySet::new();
    keys.add_keypair(f);
    for k in &members {
        keys.add_keypair(*k);
    }
    W { members, f, keys, cid: Hash::from_bytes([0x5d; 32]), market: [0x4d; 32] }
}

/// The parameters of the committee that writes day tables: the testnet's, its exit thirty days and two epochs.
fn day_params() -> CommitteeParams {
    let t = CommitteeParams::testnet();
    CommitteeParams { exit: exit_daa(t.epoch), charge: ChargeParams { days: true, ..t.charge }, ..t }
}

/// A committee of the three members (30, 22 and 15 KAS), its epoch from `from`, never rolled.
fn committee(w: &W, p: CommitteeParams, from: i64) -> OLive<Committee> {
    let mut table = EMPTY_TABLE;
    for (i, wt) in [30i64, 22, 15].iter().enumerate() {
        table[i] = Member { key: xk(&w.members[i]), weight: wt * KAS };
    }
    OLive { s: Committee { p, from, members: table, holds: NO_HOLDS, last: [0; 32] }, value: (67 * KAS) as u64 + COMMITTEE_CARRIER, id: Some(w.cid), op: op(400), daa: from as u64 }
}

fn signed(b: &OBuilt, keys: &KeySet) -> OSigned {
    b.sign(keys).unwrap_or_else(|e| panic!("signed: {e}"))
}
fn runs(sg: &OSigned) -> bool {
    kpf_protocol::verify::verify(&sg.tx, &sg.entries).is_ok()
}
fn ok(what: &str, b: &OBuilt, keys: &KeySet) -> OSigned {
    let sg = signed(b, keys);
    let v = kpf_protocol::verify::verify(&sg.tx, &sg.entries);
    assert!(v.is_ok(), "{what}: refused by the engine: {:?}", v.tx_errors);
    sg
}
/// The transaction `b` with `f` applied to it, signed again: refused by the engine.
fn refused(what: &str, b: &OBuilt, keys: &KeySet, f: impl FnOnce(&mut OBuilt)) {
    let mut b = b.clone();
    f(&mut b);
    let sg = signed(&b, keys);
    assert!(!runs(&sg), "{what}: accepted");
}
/// Output `k` of `b` removed, the change's index and the labels kept in line.
fn remove_out(b: &mut OBuilt, k: usize) {
    b.tx.outputs.remove(k);
    b.output_labels.remove(k);
    b.change = b.change.map(|c| if c > k { c - 1 } else { c });
}
/// `o` inserted at `k`.
fn insert_out(b: &mut OBuilt, k: usize, o: kaspa_consensus_core::tx::TransactionOutput) {
    b.tx.outputs.insert(k, o);
    b.output_labels.insert(k, "inserted".into());
    b.change = b.change.map(|c| if c >= k { c + 1 } else { c });
}
fn nth<T>(sg: &OSigned, i: usize, s: T, daa: u64) -> OLive<T> {
    let o = &sg.tx.outputs[i];
    OLive { s, value: o.value, id: o.covenant.map(|c| c.covenant_id), op: TransactionOutpoint { transaction_id: sg.tx.id(), index: i as u32 }, daa }
}
fn prices(w: &W, keys: &[&Keypair], t0: i64, price: i64) -> Vec<SignedPrice> {
    keys.iter().map(|k| sign_price(k, &w.cid.as_bytes(), &w.market, t0, price)).collect()
}

/// A roll of the day committee whose days' window holds an hour writes one day table of it after the epoch tables: the
/// first roll reaches back (no roll before it). Refused: a roll that leaves it out, writes another day, adds a second,
/// or holds it below the epoch table's value. A roll of the next epoch, whose window holds no hour, writes none.
#[test]
fn day_table_the_roll_writes_one_an_hour() {
    let w = world();
    let c = committee(&w, day_params(), HOUR_DAA - E);
    assert_eq!(c.s.roll_days(1), vec![HOUR_DAA], "the first roll: [33,000, 39,000) holds the hour 36,000");
    let (b, r, t, days) = cb::roll_days(&c, 1, &[fund(xk(&w.f), 1)], &xk(&w.f), MIN_FEE_RATE).expect("a roll");
    assert_eq!(days.len(), 1);
    assert_eq!((days[0].day, days[0].pay, days[0].total, days[0].members), (HOUR_DAA, xk(&w.f), 67 * KAS, c.s.members));
    let sg = ok("a roll with its day table", &b, &w.keys);
    let n = c.s.p.epoch_tables as usize;
    assert_eq!(sg.tx.outputs[n + 1].script_public_key, CObj::DayTable(days[0]).spk(), "the day table after the epoch tables");
    assert_eq!(sg.tx.outputs[n + 1].covenant.map(|x| x.covenant_id), Some(w.cid), "under the committee's id");
    assert_eq!(sg.tx.outputs[n + 1].value, KAS as u64, "holding an epoch table's value");
    assert_eq!((t.from, t.until), (HOUR_DAA - E, HOUR_DAA + E));
    refused("a roll without its day table", &b, &w.keys, |b| remove_out(b, n + 1));
    refused("a day table of another day", &b, &w.keys, |b| b.tx.outputs[n + 1].script_public_key = CObj::DayTable(DayTable { day: 2 * HOUR_DAA, ..days[0] }).spk());
    refused("a day table naming another key", &b, &w.keys, |b| b.tx.outputs[n + 1].script_public_key = CObj::DayTable(DayTable { pay: [7; 32], ..days[0] }).spk());
    refused("a day table below an epoch table's value", &b, &w.keys, |b| b.tx.outputs[n + 1].value = KAS as u64 - 1);
    refused("a second day table", &b, &w.keys, |b| {
        let o = b.tx.outputs[n + 1].clone();
        insert_out(b, n + 2, o);
    });
    // The next roll: [39,000, 42,000), no hour, and the last roll's epoch is not reached back to (it wrote its days).
    let c1 = nth(&sg, 0, r, HOUR_DAA as u64);
    assert!(c1.s.roll_days(1).is_empty());
    let (b2, _, _, d2) = cb::roll_days(&c1, 1, &[fund(xk(&w.f), 2)], &xk(&w.f), MIN_FEE_RATE).expect("a roll");
    assert!(d2.is_empty());
    let sg2 = ok("a roll whose window holds no hour", &b2, &w.keys);
    refused("a roll that adds a day table where its window holds none", &b2, &w.keys, |b| {
        let o = sg.tx.outputs[n + 1].clone();
        insert_out(b, n + 1, kaspa_consensus_core::tx::TransactionOutput { covenant: Some(kaspa_consensus_core::tx::CovenantBinding { authorizing_input: 0, covenant_id: w.cid }), ..o });
    });
    let _ = sg2;
}

/// Each hour has one day table where every epoch is rolled: a roll of one epoch writes the hours of its own epoch
/// alone (the roll before it wrote the epoch before); a roll that jumps past an epoch writes that epoch's hour too,
/// where the table did not change.
#[test]
fn day_table_a_roll_that_jumps_writes_the_hour_it_passed() {
    let w = world();
    let c = committee(&w, day_params(), 2 * HOUR_DAA - 5 * E);
    let (b, r, _, d) = cb::roll_days(&c, 1, &[fund(xk(&w.f), 1)], &xk(&w.f), MIN_FEE_RATE).expect("a roll");
    assert!(d.is_empty(), "[57,000, 63,000) holds no hour");
    let sg = ok("the first roll", &b, &w.keys);
    let c1 = nth(&sg, 0, r, 0);
    // From 60,000: a roll of five epochs to 75,000 jumps past [72,000, 75,000), whose hour 72,000 it writes.
    assert_eq!(c1.s.roll_days(5), vec![2 * HOUR_DAA]);
    let (b5, _, _, d5) = cb::roll_days(&c1, 5, &[fund(xk(&w.f), 2)], &xk(&w.f), MIN_FEE_RATE).expect("a roll that jumps");
    assert_eq!(d5.len(), 1);
    ok("a roll that jumps past an hour's epoch writes it", &b5, &w.keys);
    // A roll of four epochs to 72,000 writes it as its own; a roll of one epoch after that would not write it again.
    assert_eq!(c1.s.roll_days(4), vec![2 * HOUR_DAA]);
}

/// Where the exit is shorter than a day table's life and two epochs, the roll writes no day table (a stake would leave
/// while a table that holds it still lives): a day committee of the testnet's exit of two hours rolls as the old one, and
/// a day table added to its roll is refused.
#[test]
fn day_table_none_where_the_exit_is_shorter_than_its_life() {
    let w = world();
    let p = CommitteeParams { exit: 72_000, ..day_params() };
    assert!(p.days() && !p.writes_days());
    let c = committee(&w, p, HOUR_DAA - E);
    assert!(c.s.roll_days(1).is_empty());
    let (b, r, _, d) = cb::roll_days(&c, 1, &[fund(xk(&w.f), 1)], &xk(&w.f), MIN_FEE_RATE).expect("a roll");
    assert!(d.is_empty());
    ok("a roll of a short exit, no day table", &b, &w.keys);
    let n = c.s.p.epoch_tables as usize;
    let table = DayTable { members: c.s.members, total: 67 * KAS, day: HOUR_DAA, pay: xk(&w.f), quorum_bps: c.s.p.quorum_bps, spread_bps: c.s.p.spread_bps };
    refused("a day table added to the roll of a short exit", &b, &w.keys, |b| {
        let mut o = b.tx.outputs[n].clone();
        o.script_public_key = CObj::DayTable(table).spk();
        insert_out(b, n + 1, o);
    });
    // (An exit a sompi short of thirty days and two epochs is short.)
    assert!(!CommitteeParams { exit: exit_daa(E) - 1, ..day_params() }.writes_days());
    let _ = r;
}

/// The day table's attest writes the day note of the market at its day, under the committee's id, holding 1 KAS, its
/// state the hash of the price and the band of the prices included. Refused: another time, the present before the day,
/// no note, a note of another price, band or market, below 1 KAS, under no id, a second output of the id. A chain of
/// spends each writes a note that stays.
#[test]
fn day_note_written_by_every_attest() {
    let w = world();
    let c = committee(&w, day_params(), HOUR_DAA - E);
    let (b, _, _, days) = cb::roll_days(&c, 1, &[fund(xk(&w.f), 1)], &xk(&w.f), MIN_FEE_RATE).expect("a roll");
    let sg = ok("a roll", &b, &w.keys);
    let n = c.s.p.epoch_tables as usize;
    let table = nth(&sg, n + 1, days[0], HOUR_DAA as u64);
    let d = HOUR_DAA;
    let all: Vec<&Keypair> = w.members.iter().collect();
    let mut sp = prices(&w, &all[..2], d, P10);
    sp.extend(prices(&w, &all[2..], d, P10 + 5_000));
    let att = Attestation::collect(&table.s.as_epoch_table(), &w.cid.as_bytes(), &w.market, d, &sp).expect("a quorum at D");
    let (bw, note) = cb::day_write(&table, &att, &[fund(xk(&w.f), 2)], &xk(&w.f), MIN_FEE_RATE).expect("the note");
    assert_eq!((note.day, note.market, note.committee, note.spread), (d, w.market, w.cid.as_bytes(), c.s.p.spread_bps));
    assert_eq!((note.lo, note.hi), att.band().expect("a band"));
    assert_eq!(bw.tx.lock_time, d as u64);
    let sw = ok("the day note written", &bw, &w.keys);
    assert_eq!(sw.tx.outputs[1].script_public_key, CObj::DayNote(note).spk());
    assert_eq!(sw.tx.outputs[1].covenant.map(|x| x.covenant_id), Some(w.cid));
    assert_eq!(sw.tx.outputs[1].value, KAS as u64);
    assert_eq!(CObj::day_note_hash(&CObj::DayNote(note).redeem()), Some(note.state_hash()));
    for (what, other) in [("another price", DayNote { price: P10 + 1, ..note }), ("another band", DayNote { hi: P10 + 6_000, ..note }), ("another market", DayNote { market: [0x4e; 32], ..note }), ("another day", DayNote { day: d + 100, ..note })] {
        refused(&format!("a note of {what}"), &bw, &w.keys, |b| b.tx.outputs[1].script_public_key = CObj::DayNote(other).spk());
    }
    refused("a note below 1 KAS", &bw, &w.keys, |b| b.tx.outputs[1].value = KAS as u64 - 1);
    refused("no note", &bw, &w.keys, |b| remove_out(b, 1));
    refused("a note under no id", &bw, &w.keys, |b| b.tx.outputs[1].covenant = None);
    refused("a third output of the id", &bw, &w.keys, |b| {
        let o = b.tx.outputs[1].clone();
        insert_out(b, 2, o);
    });
    refused("the present before the day", &bw, &w.keys, |b| b.tx.lock_time = d as u64 - 1);
    // Another time of the epoch: no day table serves it.
    let other = Attestation::collect(&kpf_protocol::committee::EpochTable { from: d - 100, until: d + 200, ..table.s.as_epoch_table() }, &w.cid.as_bytes(), &w.market, d + 100, &prices(&w, &all, d + 100, P10)).expect("a quorum");
    assert!(cb::day_write(&table, &other, &[fund(xk(&w.f), 3)], &xk(&w.f), MIN_FEE_RATE).is_err(), "the builder refuses another time");
    refused("an attest of another time", &bw, &w.keys, |b| {
        let (mut b2, _) = cb::day_write(&table, &att, &[fund(xk(&w.f), 3)], &xk(&w.f), MIN_FEE_RATE).expect("built");
        b2.tx.lock_time = (d + 100) as u64;
        if let kpf_protocol::oracle_build::OPlan::Contract { args, .. } = &mut b2.plans[0] {
            *args = other.args().into_iter().map(kpf_protocol::tx::Arg::V).collect();
        }
        *b = b2;
    });
    // A chain: the table spent again writes a second note of the same day (of another market of the hour), which stays.
    let t2 = nth(&sw, 0, table.s, d as u64 + 10);
    let m2 = [0x4e; 32];
    let att2 = Attestation::collect(&t2.s.as_epoch_table(), &w.cid.as_bytes(), &m2, d, &all.iter().map(|k| sign_price(k, &w.cid.as_bytes(), &m2, d, 2 * P10)).collect::<Vec<_>>()).expect("a quorum");
    let (b3, note2) = cb::day_write(&t2, &att2, &[fund(xk(&w.f), 4)], &xk(&w.f), MIN_FEE_RATE).expect("a second note");
    ok("a second spend writes a second note", &b3, &w.keys);
    assert_eq!((note2.market, note2.price), (m2, 2 * P10));
}

/// A day note's writing read back from its transaction (`day_notes_written`: what a loop reads of a note on chain, live
/// run 44): the day table it spent and where, and the note's fields rebuilt from the attest's arguments and held to its
/// output's script. A second writing of the table (of another market of the hour) reads back its own note and the
/// first writing's output as the one it spent. A roll reads back nothing, nor a writing whose note's script is not the
/// one rebuilt, or whose note is under another id than the table's.
#[test]
fn day_note_read_back_from_its_writing() {
    let w = world();
    let c = committee(&w, day_params(), HOUR_DAA - E);
    let (b, _, _, days) = cb::roll_days(&c, 1, &[fund(xk(&w.f), 1)], &xk(&w.f), MIN_FEE_RATE).expect("a roll");
    let sg = ok("a roll", &b, &w.keys);
    let n = c.s.p.epoch_tables as usize;
    let table = nth(&sg, n + 1, days[0], HOUR_DAA as u64);
    let d = HOUR_DAA;
    let all: Vec<&Keypair> = w.members.iter().collect();
    let mut sp = prices(&w, &all[..2], d, P10);
    sp.extend(prices(&w, &all[2..], d, P10 + 5_000));
    let att = Attestation::collect(&table.s.as_epoch_table(), &w.cid.as_bytes(), &w.market, d, &sp).expect("a quorum at D");
    let (bw, note) = cb::day_write(&table, &att, &[fund(xk(&w.f), 2)], &xk(&w.f), MIN_FEE_RATE).expect("the note");
    let sw = ok("the day note written", &bw, &w.keys);
    assert_eq!(cb::day_notes_written(&sw.tx), vec![cb::DayWritten { table: days[0], spent: table.op, at: 0, note }], "the note, the table and the roll's output it spent");
    // The table spent again, for another market of the hour.
    let t2 = nth(&sw, 0, table.s, d as u64 + 10);
    let m2 = [0x4e; 32];
    let att2 = Attestation::collect(&t2.s.as_epoch_table(), &w.cid.as_bytes(), &m2, d, &all.iter().map(|k| sign_price(k, &w.cid.as_bytes(), &m2, d, 2 * P10)).collect::<Vec<_>>()).expect("a quorum");
    let (b3, note2) = cb::day_write(&t2, &att2, &[fund(xk(&w.f), 3)], &xk(&w.f), MIN_FEE_RATE).expect("a second note");
    let s3 = ok("a second note", &b3, &w.keys);
    assert_eq!(cb::day_notes_written(&s3.tx), vec![cb::DayWritten { table: days[0], spent: TransactionOutpoint { transaction_id: sw.tx.id(), index: 0 }, at: 0, note: note2 }], "the second note, and the first writing's output it spent");
    assert_ne!(note2, note);
    // Nothing read back: a roll; a note whose script is not the one the attest makes; a note under no id.
    assert_eq!(cb::day_notes_written(&sg.tx), vec![], "a roll writes no note");
    let mut forged = sw.tx.clone();
    forged.outputs[1].script_public_key = CObj::DayNote(DayNote { price: P10 + 1, ..note }).spk();
    assert_eq!(cb::day_notes_written(&forged), vec![], "a note of another price than the attest's");
    let mut forged = sw.tx.clone();
    forged.outputs[1].script_public_key = CObj::DayNote(DayNote { lo: note.lo - 1, ..note }).spk();
    assert_eq!(cb::day_notes_written(&forged), vec![], "a note of another band than the attest's");
    let mut forged = sw.tx.clone();
    forged.outputs[1].covenant = None;
    assert_eq!(cb::day_notes_written(&forged), vec![], "a note under no id");
    // Behind the writing of another committee's note in one transaction: both read, each at the output its table goes on at.
    let (mut two, other) = (sw.tx.clone(), Hash::from_bytes([0x71; 32]));
    for o in two.outputs[..2].iter_mut() {
        o.covenant.as_mut().expect("under the id").covenant_id = other;
    }
    let theirs = DayNote { committee: other.as_bytes(), ..note };
    two.outputs[1].script_public_key = CObj::DayNote(theirs).spk();
    two.inputs.truncate(2);
    two.outputs.truncate(2);
    two.inputs.extend(sw.tx.inputs.clone());
    two.outputs.extend(sw.tx.outputs.clone());
    assert_eq!(cb::day_notes_written(&two).iter().map(|x| (x.at, x.note)).collect::<Vec<_>>(), vec![(0, theirs), (2, note)]);
}

/// A day note leaves its place only written again as it was (`read`) or beside a copy of the same state (`copy`, at the
/// next index, 1 KAS at the least). Refused: a read that writes another note or less value, a copy below 1 KAS or of
/// another state, a read beside an output of the id more.
#[test]
fn day_note_read_and_copy() {
    let w = world();
    let note = DayNote { committee: w.cid.as_bytes(), market: w.market, day: HOUR_DAA, price: P10, spread: 10, lo: P10, hi: P10 };
    let live = OLive { s: note, value: KAS as u64, id: Some(w.cid), op: op(500), daa: HOUR_DAA as u64 };
    let bc = cb::day_note_copy(&live, &[fund(xk(&w.f), 1)], &xk(&w.f), MIN_FEE_RATE).expect("a copy");
    ok("a copy of the note", &bc, &w.keys);
    refused("a copy below 1 KAS", &bc, &w.keys, |b| b.tx.outputs[1].value = KAS as u64 - 1);
    refused("a copy of another state", &bc, &w.keys, |b| b.tx.outputs[1].script_public_key = CObj::DayNote(DayNote { price: P10 + 1, ..note }).spk());
    refused("the note itself changed", &bc, &w.keys, |b| b.tx.outputs[0].script_public_key = CObj::DayNote(DayNote { price: P10 + 1, ..note }).spk());
    refused("the note less its value", &bc, &w.keys, |b| b.tx.outputs[0].value = KAS as u64 - 1);
    // A read: the note again at its own index (a copy's transaction with the copy dropped and the entry `read`).
    let mut br = bc.clone();
    remove_out(&mut br, 1);
    if let kpf_protocol::oracle_build::OPlan::Contract { entry, .. } = &mut br.plans[0] {
        *entry = "read";
    }
    ok("a read of the note", &br, &w.keys);
    refused("a read that writes another note", &br, &w.keys, |b| b.tx.outputs[0].script_public_key = CObj::DayNote(DayNote { lo: P10 - 1, ..note }).spk());
    refused("a read beside a second output of the id", &br, &w.keys, |b| {
        let o = b.tx.outputs[0].clone();
        insert_out(b, 1, o);
    });
}

/// The day table is retired by anyone thirty days after its day, its value to the key its roll named; not before, and
/// not to another key.
#[test]
fn day_table_retire_thirty_days_after() {
    let w = world();
    let table = DayTable { members: committee(&w, day_params(), 0).s.members, total: 67 * KAS, day: HOUR_DAA, pay: xk(&w.f), quorum_bps: 6_700, spread_bps: 10 };
    let live = OLive { s: table, value: KAS as u64, id: Some(w.cid), op: op(600), daa: HOUR_DAA as u64 };
    let s = kp(6);
    let mut keys = KeySet::new();
    keys.add_keypair(s);
    let b = cb::day_retire(&live, &[fund(xk(&s), 1)], &xk(&s), MIN_FEE_RATE).expect("a retire");
    assert_eq!(b.tx.lock_time, (HOUR_DAA + DAY_TABLE_LIFE) as u64);
    let sg = ok("anyone retires the day table thirty days after its day", &b, &keys);
    assert_eq!(sg.tx.outputs[0].script_public_key, p2pk_spk(&xk(&w.f)));
    refused("a day before", &b, &keys, |b| b.tx.lock_time -= 1);
    refused("paid to another key", &b, &keys, |b| b.tx.outputs[0].script_public_key = p2pk_spk(&xk(&s)));
}

/// The new committee's exit (docs/DESIGN-OPTIONS.md 2.8, 5): a member that leaves and one whose seat is taken are each
/// released thirty days and two epochs after their last epoch, not before; within the day table's life a member that
/// left signs two prices of D and its exit is forfeited.
#[test]
fn exit_thirty_days_and_two_epochs() {
    let w = world();
    let c = committee(&w, day_params(), 2 * HOUR_DAA);
    let c = OLive { daa: 0, ..c };
    let (bl, c2, x) = cb::leave(&c, 2, &[fund(xk(&w.f), 1)], &xk(&w.f), MIN_FEE_RATE).expect("member 2 leaves");
    assert_eq!(x.release, 2 * HOUR_DAA + E + exit_daa(E));
    assert_eq!(x.release - (2 * HOUR_DAA + E), 25_926_000);
    assert!(x.charge.days, "the day committee's exit");
    let sl = ok("a member of the day committee leaves", &bl, &w.keys);
    assert_eq!(sl.tx.outputs[1].script_public_key, CObj::Exit(x).spk());
    assert_ne!(CObj::Exit(x).spk(), CObj::Exit(kpf_protocol::committee::Exit { charge: ChargeParams { days: false, ..x.charge }, ..x }).spk(), "its exit is the day family's");
    let xl = nth(&sl, 1, x, 2 * HOUR_DAA as u64 + 100);
    let bw = cb::withdraw(&xl, &[fund(xk(&w.f), 2)], &xk(&w.f), MIN_FEE_RATE).expect("a withdrawal");
    assert_eq!(bw.tx.lock_time, x.release as u64);
    ok("released thirty days and two epochs after its last epoch", &bw, &w.keys);
    refused("a DAA before", &bw, &w.keys, |b| b.tx.lock_time -= 1);
    // A seat taken: the outbid holder's exit is released alike.
    let full = {
        let mut t = c2;
        for i in 3..15 {
            t.members[i] = Member { key: [i as u8; 32], weight: 20 * KAS };
        }
        t.members[2] = Member { key: xk(&kp(104)), weight: 15 * KAS };
        t
    };
    let cf = OLive { s: full, value: (full.total() + KAS) as u64, ..c.clone() };
    let (bj, _, xo) = cb::join(&cf, 2, [0x77; 32], 16 * KAS, &[fund(xk(&w.f), 3)], &xk(&w.f), MIN_FEE_RATE).expect("a seat taken");
    let xo = xo.expect("the outbid holder's exit");
    assert_eq!(xo.release, x.release);
    ok("a seat of the day committee taken", &bj, &w.keys);
    // Within a day table's life, the member that left signs two prices of D: its exit is forfeited.
    let d = 2 * HOUR_DAA;
    let (a, b) = (sign_price(&w.members[2], &w.cid.as_bytes(), &w.market, d, P10), sign_price(&w.members[2], &w.cid.as_bytes(), &w.market, d, P10 + 1));
    let bf = cb::forfeit_exit(&xl, &w.market, &a, &b, &[fund(xk(&w.f), 4)], &xk(&w.f), MIN_FEE_RATE).expect("a forfeit");
    ok("two prices of D from a member that left, within the day table's life, forfeit its exit", &bf, &w.keys);
    // And a member still seated is forfeited by the committee itself.
    let (bm, _) = cb::forfeit_member(&c, 0, &w.market, &sign_price(&w.members[0], &w.cid.as_bytes(), &w.market, d, P10), &sign_price(&w.members[0], &w.cid.as_bytes(), &w.market, d, P10 + 1), &[fund(xk(&w.f), 5)], &xk(&w.f), MIN_FEE_RATE).expect("a forfeit");
    ok("a seated member's two prices of D forfeited", &bm, &w.keys);
}

/// The old committee is unchanged: its roll writes no day table and its exit is its own; an object of either family
/// decodes to its own, the day committee's flag read from its template.
#[test]
fn the_old_committee_is_unchanged() {
    let w = world();
    let old = committee(&w, CommitteeParams::testnet(), HOUR_DAA - E);
    assert!(old.s.roll_days(1).is_empty());
    let (b, _, _, d) = cb::roll_days(&old, 1, &[fund(xk(&w.f), 1)], &xk(&w.f), MIN_FEE_RATE).expect("a roll");
    assert!(d.is_empty());
    ok("the old committee's roll", &b, &w.keys);
    let day = committee(&w, day_params(), 0);
    for c in [old.s, day.s] {
        match CObj::decode(&CObj::Committee(c).redeem()) {
            Ok(CObj::Committee(back)) => assert_eq!(back, c),
            x => panic!("{x:?}"),
        }
    }
    assert_ne!(CObj::Committee(old.s).spk(), CObj::Committee(Committee { p: CommitteeParams { charge: ChargeParams { days: true, ..old.s.p.charge }, ..old.s.p }, ..old.s }).spk());
    // An epoch over an hour is refused of the day committee alone.
    assert!(CommitteeParams { epoch: HOUR_DAA + 100, ..day_params() }.check().is_err());
    assert!(CommitteeParams { epoch: HOUR_DAA + 100, ..CommitteeParams::testnet() }.check().is_ok());
}

/// The pinned day family agrees with its manifest and `SHA256SUMS`: each artifact's digest, each source's, and the
/// day note's script parts the day table and the price answer read a note by.
#[test]
fn the_day_family_is_pinned() {
    use sha2::{Digest, Sha256};
    let sha = |b: &[u8]| Sha256::digest(b).iter().map(|x| format!("{x:02x}")).collect::<String>();
    let norm = |s: &str| s.replace("\r\n", "\n");
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../contracts");
    let m: serde_json::Value = serde_json::from_str(kpf_protocol::committee_artifacts::day_manifest_text()).expect("manifest");
    for (name, text) in kpf_protocol::committee_artifacts::day_artifact_texts() {
        assert_eq!(m["contracts"][name]["artifact_sha256"].as_str(), Some(sha(norm(text).as_bytes()).as_str()), "{name}");
    }
    let sums = std::fs::read_to_string(root.join("artifacts/committee-day/SHA256SUMS")).expect("SHA256SUMS");
    let mut seen = 0;
    for line in sums.lines() {
        let (h, path) = line.split_once("  ").expect("a sum's line");
        let text = norm(&std::fs::read_to_string(root.join(path)).unwrap_or_else(|e| panic!("{path}: {e}")));
        assert_eq!(h, sha(text.as_bytes()), "{path}");
        seen += 1;
    }
    assert_eq!(seen, 3 + 5 + 1, "three sources, five artifacts and the manifest");
    let k = kpf_protocol::committee_artifacts::day_kit();
    assert_eq!(m["note"]["pre"].as_str(), Some(kpf_protocol::error::to_hex(&k.note_pre).as_str()));
    assert_eq!(m["note"]["suf"].as_str(), Some(kpf_protocol::error::to_hex(&k.note_suf).as_str()));
    let n = DayNote { committee: [1; 32], market: [2; 32], day: 3, price: 4, spread: 5, lo: 4, hi: 4 };
    assert_eq!(CObj::DayNote(n).redeem(), [k.note_pre.clone(), n.state_hash().to_vec(), k.note_suf.clone()].concat());
}