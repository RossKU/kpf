//! Review IR13 (docs/audit/REVIEW-IR13-posts-and-price-lapse.md): the roll one epoch back at the engine.
//!
//! The review's tests showed the defects; corrected (docs/RESEARCH-COMMITTEE-ONCHAIN.md, "As built, the corrections of
//! review IR13"), each now holds the corrected behaviour. Every transaction is built by the library's builders, signed
//! and run in the rusty-kaspa engine (`verify::verify`).
//!
//! IR13-5: the committee keeps the hash of the table its last roll wrote (`last`); a roll reaches one epoch back only
//! where the table is still that one, so stake that joins (or tops up) after a time was stated prices no time of the
//! epoch before.
//! IR13-6: a roll names the key its tables' retire pays (the roller's); anyone may send the retire, the KAS go to it.

use kaspa_consensus_core::tx::{TransactionId, TransactionOutpoint};
use kaspa_consensus_core::Hash;
use kpf_protocol::bilateral_build::{bilateral_lib_genesis, bilateral_lib_scripts};
use kpf_protocol::cmarket::CMarket;
use kpf_protocol::committee::{sign_price, Attestation, Committee, CommitteeParams, EpochTable, Member, SignedPrice, EMPTY_TABLE, NO_HOLDS};
use kpf_protocol::committee_build::{self as cb, CObj, COMMITTEE_CARRIER};
use kpf_protocol::oracle_build::{OBuilt, OLive, OSigned};
use kpf_protocol::thin_build::{self as thb, LibScript, Payer};
use kpf_protocol::tx::{p2pk_spk, KeySet, KeyUtxo, MIN_FEE_RATE};
use secp256k1::{Keypair, Secp256k1, SecretKey};

const KAS: i64 = 100_000_000;
/// 10 KAS a unit.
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
    b[31] = 0x13;
    TransactionOutpoint { transaction_id: TransactionId::from_bytes(b), index: 0 }
}
fn fund_at(key: [u8; 32], n: u32, daa: u64) -> KeyUtxo {
    KeyUtxo { outpoint: op(10_000 + n), amount: 1_000 * KAS as u64, daa, key }
}

struct W {
    members: [Keypair; 3],
    /// A participant that buys a quorum.
    d: Keypair,
    /// The member's loop that rolls (its funder).
    f: Keypair,
    /// Anyone.
    s: Keypair,
    keys: KeySet,
    lib: [u8; 32],
    scripts: Vec<LibScript>,
    market: CMarket,
    cid: Hash,
}

impl W {
    fn script(&self, name: &str) -> LibScript {
        self.scripts.iter().find(|s| s.s == name).cloned().unwrap_or_else(|| panic!("{name}"))
    }
}

fn world() -> W {
    let (d, f, s) = (kp(4), kp(9), kp(6));
    let members = [kp(101), kp(102), kp(103)];
    let mut keys = KeySet::new();
    for k in [&d, &f, &s] {
        keys.add_keypair(*k);
    }
    for k in &members {
        keys.add_keypair(*k);
    }
    let cid = Hash::from_bytes([0x54; 32]);
    let market = CMarket::testnet(cid.as_bytes(), [0xc0; 32]);
    let funds = vec![KeyUtxo { amount: 2_000 * KAS as u64, ..fund_at(xk(&f), 1, 6_000) }];
    let (g, lib) = bilateral_lib_genesis(1, 11 * KAS as u64, None, Payer { funds: &funds, change_to: xk(&f), rate: MIN_FEE_RATE }).expect("genesis");
    let gs = g.sign(&keys).expect("genesis signed");
    let scripts = bilateral_lib_scripts(&gs.tx, 6_000);
    W { members, d, f, s, keys, lib, scripts, market, cid }
}

fn ok(what: &str, b: &OBuilt, keys: &KeySet) -> OSigned {
    let sg = b.sign(keys).unwrap_or_else(|e| panic!("{what}: the builder: {e}"));
    let v = kpf_protocol::verify::verify(&sg.tx, &sg.entries);
    assert!(v.is_ok(), "{what}: refused by the engine: {:?}", v.tx_errors);
    sg
}
fn nth<T>(sg: &OSigned, i: usize, s: T, daa: u64) -> OLive<T> {
    let o = &sg.tx.outputs[i];
    OLive { s, value: o.value, id: o.covenant.map(|c| c.covenant_id), op: TransactionOutpoint { transaction_id: sg.tx.id(), index: i as u32 }, daa }
}

/// The committee of the three members (30, 22 and 15 KAS) at the testnet's parameters, its epoch from 6,000.
fn committee(w: &W) -> OLive<Committee> {
    let p = CommitteeParams::testnet();
    assert_eq!(p.epoch, E);
    let mut table = EMPTY_TABLE;
    for (i, wt) in [30i64, 22, 15].iter().enumerate() {
        table[i] = Member { key: xk(&w.members[i]), weight: wt * KAS };
    }
    OLive { s: Committee { p, from: 6_000, members: table, holds: NO_HOLDS, last: [0; 32] }, value: (67 * KAS) as u64 + COMMITTEE_CARRIER, id: Some(w.cid), op: op(400), daa: 6_000 }
}

/// A roll of `m` epochs paid by F: the committee after it, its first epoch table, and the signed roll.
fn rolled(w: &W, c: &OLive<Committee>, m: i64, n: u32) -> (OLive<Committee>, OLive<EpochTable>, OSigned) {
    let (b, r, t) = cb::roll(c, m, &[fund_at(xk(&w.f), n, 6_000)], &xk(&w.f), MIN_FEE_RATE).expect("a roll");
    let sg = ok("a roll", &b, &w.keys);
    let nf = c.s.from + m * E;
    for k in 1..=c.s.p.epoch_tables as usize {
        assert_eq!(sg.tx.outputs[k].script_public_key, CObj::EpochTable(t).spk(), "every epoch table of the roll");
    }
    (nth(&sg, 0, r, nf as u64), nth(&sg, 1, t, nf as u64), sg)
}

/// A price note of `t0` beside `table` from `signed`: Ok where the engine takes it.
fn note(w: &W, table: &OLive<EpochTable>, t0: i64, signed: &[SignedPrice], n: u32) -> Result<OSigned, String> {
    let rid = table.id.expect("an id").as_bytes();
    let att = Attestation::collect(&table.s, &rid, &w.market.id(), t0, signed).map_err(|e| format!("{e:?}"))?;
    let funds = vec![fund_at(xk(&w.f), n, 6_000)];
    let (b, _) = thb::price_write(&w.lib, &w.script("KpfPriceWrite"), (table, &att), xk(&w.f), Payer { funds: &funds, change_to: xk(&w.f), rate: MIN_FEE_RATE }).map_err(|e| e.to_string())?;
    let sg = b.sign(&w.keys).map_err(|e| e.to_string())?;
    let v = kpf_protocol::verify::verify(&sg.tx, &sg.entries);
    if v.is_ok() {
        Ok(sg)
    } else {
        Err(format!("{:?}", v.tx_errors))
    }
}

fn signed_by(keys: &[&Keypair], w: &W, t0: i64, price: i64) -> Vec<SignedPrice> {
    keys.iter().map(|k| sign_price(k, &w.cid.as_bytes(), &w.market.id(), t0, price)).collect()
}

/// IR13-5 (medium), corrected. A lie of 11,800 (the last 200 DAA of the epoch [9,000, 12,000)) is disputed; the three
/// members' note of 11,800 at 10 KAS is taken beside the roll to 9,000's table ([6,000, 12,000)). D joins after it (at
/// 11,900) with 140 KAS, more than twice the 67 KAS standing, and the committee is rolled to 12,000: the table changed
/// since the last roll, so the roll's tables serve [12,000, 15,000) alone. D, alone their quorum, prices no time before
/// 12,000: its note of 11,800 beside them is refused by the epoch table's own window. The epoch before stays the last
/// roll's: the members' note of 11,800 is taken beside it still. A roll whose table did not change reaches back as
/// before, a jump past an epoch nobody rolled included; after a change, a jump leaves that epoch unserved (the cost, said
/// in the page), and anyone's 1 KAS top-up is such a change.
#[test]
fn ir13_5_a_quorum_bought_after_a_dispute_prices_no_time_of_the_epoch_before() {
    let w = world();
    let c = committee(&w);
    let (c1, t1, _) = rolled(&w, &c, 1, 1);
    assert_eq!((t1.s.from, t1.s.until), (6_000, 12_000), "the first roll reaches back (no roll before it)");
    assert_eq!(c1.s.last, kpf_protocol::committee::table_hash(&c.s.members), "the roll keeps the hash of the table it wrote");
    assert!(!c1.s.changed());
    let t0 = 11_800;
    let all: Vec<&Keypair> = w.members.iter().collect();
    assert!(note(&w, &t1, t0, &signed_by(&all, &w, t0, P10), 2).is_ok(), "the members' note of 11,800 at 10 KAS, beside the roll to 9,000's table");
    // D buys the quorum after the lie and its dispute.
    let c1 = OLive { daa: 9_000, ..c1 };
    let (bj, c2, _) = cb::join(&c1, 3, xk(&w.d), 140 * KAS, &[fund_at(xk(&w.d), 3, 6_000)], &xk(&w.d), MIN_FEE_RATE).expect("D joins");
    let c2 = nth(&ok("D joins", &bj, &w.keys), 0, c2, 11_900);
    assert!(c2.s.changed(), "the table is no longer the last roll's");
    let (c3, t2, _) = rolled(&w, &c2, 1, 4);
    assert_eq!((t2.s.from, t2.s.until), (12_000, 15_000), "THE CORRECTION: the table changed, the roll serves its new epoch alone");
    assert!(!t2.s.covers(t0));
    assert!(t2.s.quorum() <= 140 * KAS && t2.s.quorum() > 67 * KAS, "D alone is the quorum of the new table: {}", t2.s.quorum());
    // D's note of 11,800 at 20 KAS: no table of the roll serves it (the attest reads `from` from its own state, which
    // the committee's roll wrote). Its attestation made as if the window reached back is refused by the builder.
    let lie = 2 * P10;
    let rid = t2.id.expect("an id").as_bytes();
    assert!(note(&w, &t2, t0, &signed_by(&[&w.d], &w, t0, lie), 5).is_err(), "THE CORRECTION: D's note of 11,800 beside the new table");
    let att = Attestation::collect(&EpochTable { from: 9_000, ..t2.s }, &rid, &w.market.id(), t0, &signed_by(&[&w.d], &w, t0, lie)).expect("D's signature alone is a quorum of the new members");
    let funds = vec![fund_at(xk(&w.f), 5, 6_000)];
    let built = thb::price_write(&w.lib, &w.script("KpfPriceWrite"), (&t2, &att), xk(&w.f), Payer { funds: &funds, change_to: xk(&w.f), rate: MIN_FEE_RATE });
    assert!(built.is_err_and(|e| e.to_string().contains("outside the epoch table's")), "THE CORRECTION: refused");
    // The epoch before is the last roll's: the members' note of 11,800 is taken beside it still (it retires at 18,000).
    assert_eq!(t1.s.retire_from(), 18_000);
    assert!(note(&w, &t1, t0, &signed_by(&all, &w, t0, P10), 6).is_ok());
    // From the roll to 12,000 on, the new table is the last roll's: the next roll reaches back again ([12,000, 18,000)).
    assert!(!c3.s.changed());
    let (_, t3, _) = rolled(&w, &c3, 1, 7);
    assert_eq!((t3.s.from, t3.s.until), (12_000, 18_000));
    // A jump past an epoch nobody rolled serves it where the table did not change: from the roll to 9,000 straight to
    // 15,000, the epoch [12,000, 15,000) is served.
    let (_, tj, _) = rolled(&w, &c1, 2, 8);
    assert_eq!((tj.s.from, tj.s.until), (12_000, 18_000));
    // After a change it does not: the cost, said in the page. Anyone's top-up of 1 KAS is a change.
    let (bt, ct) = cb::top_up(&c1, 2, KAS, &[fund_at(xk(&w.s), 9, 6_000)], &xk(&w.s), MIN_FEE_RATE).expect("anyone tops member 2 up");
    let ct = nth(&ok("a top-up by anyone", &bt, &w.keys), 0, ct, 9_100);
    let (_, tt, _) = rolled(&w, &ct, 2, 10);
    assert_eq!((tt.s.from, tt.s.until), (15_000, 18_000), "a jump after a change leaves the epoch nobody rolled unserved");
    // (The engine takes every roll above with the window it wrote: the committee's script computes the same.)
}

/// IR13-6 (medium), corrected. The member's loop rolls each epoch and pays the four tables' 4 KAS; the roll names its
/// key (F's), and the tables' retire pays it. S, anyone, may send the retire at `nf + 3E` (paying the fee), and the KAS go
/// to F; a retire that pays S is refused by the epoch table's script.
#[test]
fn ir13_6_a_retire_pays_the_roller_whoever_sends_it() {
    let w = world();
    let c = committee(&w);
    let (_, t, roll) = rolled(&w, &c, 1, 10);
    let paid: u64 = roll.tx.outputs[1..=4].iter().map(|o| o.value).sum();
    assert_eq!(paid, 4 * KAS as u64, "the roller paid the four tables 4 KAS");
    assert_eq!(t.s.pay, xk(&w.f), "the tables name the roller's key");
    // S sends the retire: the table's KAS go to F, S pays the fee.
    let b = cb::retire(&t, &[fund_at(xk(&w.s), 11, 6_000)], &xk(&w.s), MIN_FEE_RATE).expect("a retire by anyone");
    assert_eq!(b.tx.lock_time, (9_000 + 3 * E) as u64);
    let sg = ok("S retires the table, paying F", &b, &w.keys);
    assert_eq!(sg.tx.outputs[0].script_public_key, p2pk_spk(&xk(&w.f)));
    assert!(sg.tx.outputs[0].value >= t.value, "THE CORRECTION: the table's KAS are F's");
    let to_s: u64 = sg.tx.outputs.iter().filter(|o| o.script_public_key == p2pk_spk(&xk(&w.s))).map(|o| o.value).sum();
    assert_eq!(to_s, 1_000 * KAS as u64 - sg.fee, "S has its coin back less the fee, and nothing of the table");
    // A retire that pays S is refused.
    let mut b = cb::retire(&t, &[fund_at(xk(&w.s), 12, 6_000)], &xk(&w.s), MIN_FEE_RATE).expect("built");
    b.tx.outputs[0].script_public_key = p2pk_spk(&xk(&w.s));
    let sg = b.sign(&w.keys).expect("signed");
    assert!(!kpf_protocol::verify::verify(&sg.tx, &sg.entries).is_ok(), "THE CORRECTION: a retire that pays another key is refused");
    // Nor before its time, whoever it pays.
    let mut b = cb::retire(&t, &[fund_at(xk(&w.f), 13, 6_000)], &xk(&w.f), MIN_FEE_RATE).expect("built");
    b.tx.lock_time -= 1;
    let sg = b.sign(&w.keys).expect("signed");
    assert!(!kpf_protocol::verify::verify(&sg.tx, &sg.entries).is_ok());
}
