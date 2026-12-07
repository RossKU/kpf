//! Review IR13 (docs/audit/REVIEW-IR13-posts-and-price-lapse.md): the roll one epoch back at the engine.
//!
//! Each test PASSES BY SHOWING WHAT THE SCRIPTS TAKE TODAY, which is the finding. Every transaction is built by the
//! library's builders, signed and run in the rusty-kaspa engine (`verify::verify`).
//!
//! IR13-5: a quorum bought after a dispute prices the epoch before it. A roll to `nf` writes tables of
//! `[nf - E, nf + E)`, so stake that joins after a time was stated, and before the roll that begins the next epoch,
//! makes a quorum of that time's price. Chargeable by anyone with the bond, judged by the judge's stake.
//! IR13-6: anyone retires the tables a member's roll paid for, and takes what they hold.

use kaspa_consensus_core::tx::{TransactionId, TransactionOutpoint};
use kaspa_consensus_core::Hash;
use kpf_protocol::bilateral_build::{bilateral_lib_genesis, bilateral_lib_scripts};
use kpf_protocol::cmarket::CMarket;
use kpf_protocol::committee::{sign_price, Attestation, Committee, CommitteeParams, EpochTable, Member, SignedPrice, EMPTY_TABLE, NO_HOLDS};
use kpf_protocol::committee_build::{self as cb, CObj, Staked, COMMITTEE_CARRIER};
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
    OLive { s: Committee { p, from: 6_000, members: table, holds: NO_HOLDS }, value: (67 * KAS) as u64 + COMMITTEE_CARRIER, id: Some(w.cid), op: op(400), daa: 6_000 }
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

/// IR13-5 (medium). A lie of 11,800 (the last 200 DAA of the epoch [9,000, 12,000)) is disputed; the three members'
/// note of 11,800 at 10 KAS is taken beside the roll to 9,000's table. D joins after it (at 11,900) with 140 KAS, more
/// than twice the 67 KAS standing, and the committee is rolled to 12,000: its tables serve [9,000, 15,000) and D alone is
/// their quorum (139 KAS of 207). D alone signs 11,800 at 20 KAS and its note is taken beside the new table: two notes
/// of one time, 10 and 20 KAS, and no member signed twice. Before the roll reached back, the roll to 12,000 served
/// [12,000, 15,000) and D could price no time before it joined. D's price is chargeable by anyone with the bond
/// (`KpfCommittee.charge` checks D's signature, not the table of the time); what a slash takes is the judge's NO total
/// at the most (`takeOf`).
#[test]
fn ir13_5_a_quorum_bought_after_a_dispute_prices_the_epoch_before() {
    let w = world();
    let c = committee(&w);
    let (c1, t1, _) = rolled(&w, &c, 1, 1);
    assert_eq!((t1.s.from, t1.s.until), (6_000, 12_000));
    let t0 = 11_800;
    let all: Vec<&Keypair> = w.members.iter().collect();
    assert!(note(&w, &t1, t0, &signed_by(&all, &w, t0, P10), 2).is_ok(), "the members' note of 11,800 at 10 KAS, beside the old table");
    // D buys the quorum after the lie and its dispute.
    let c1 = OLive { daa: 9_000, ..c1 };
    let (bj, c2, _) = cb::join(&c1, 3, xk(&w.d), 140 * KAS, &[fund_at(xk(&w.d), 3, 6_000)], &xk(&w.d), MIN_FEE_RATE).expect("D joins");
    let c2 = nth(&ok("D joins", &bj, &w.keys), 0, c2, 11_900);
    let (c3, t2, _) = rolled(&w, &c2, 1, 4);
    assert_eq!((t2.s.from, t2.s.until), (9_000, 15_000));
    assert!(t2.s.covers(t0));
    assert!(t2.s.quorum() <= 140 * KAS && t2.s.quorum() > 67 * KAS, "D alone is the quorum, the three members are not: {}", t2.s.quorum());
    // THE DEFECT (accepted by the builder, 10.5): D alone prices a time of the epoch before it joined.
    let lie = 2 * P10;
    assert!(note(&w, &t2, t0, &signed_by(&[&w.d], &w, t0, lie), 5).is_ok(), "THE DEFECT: D's note of 11,800 at 20 KAS beside the new table");
    assert!(note(&w, &t2, t0, &signed_by(&all, &w, t0, P10), 6).is_err(), "the three members make no quorum of the new table");
    // Before the roll reached back, the table of the roll to 12,000 did not serve 11,800.
    assert!(!EpochTable { from: 12_000, ..t2.s }.covers(t0));
    // Chargeable by anyone with the bond: S charges D's price.
    let sp = sign_price(&w.d, &w.cid.as_bytes(), &w.market.id(), t0, lie);
    let (bc, _, _) = cb::charge(&Staked::Member(&c3, 3), &w.market.id(), &sp, xk(&w.s), &[fund_at(xk(&w.s), 7, 6_000)], &xk(&w.s), MIN_FEE_RATE).expect("a charge");
    ok("anyone charges D's price of 11,800", &bc, &w.keys);
}

/// IR13-6 (medium). The member's loop rolls each epoch (recommendation 4, `roll_duty`) and pays the four tables' 4 KAS;
/// it means to take them back by retiring the tables at `nf + 3E` (`retire_duty`). `KpfEpochTable.retire` asks no key:
/// S, anyone, retires the table at that DAA and takes the KAS it held.
#[test]
fn ir13_6_anyone_retires_a_members_roll_and_takes_its_tables() {
    let w = world();
    let c = committee(&w);
    let (_, t, roll) = rolled(&w, &c, 1, 10);
    let paid: u64 = roll.tx.outputs[1..=4].iter().map(|o| o.value).sum();
    assert_eq!(paid, 4 * KAS as u64, "the roller paid the four tables 4 KAS");
    // THE DEFECT: S retires the roller's table at nf + 3E and takes its KAS.
    let b = cb::retire(&t, &[fund_at(xk(&w.s), 11, 6_000)], &xk(&w.s), MIN_FEE_RATE).expect("a retire by anyone");
    assert_eq!(b.tx.lock_time, (9_000 + 3 * E) as u64);
    let sg = ok("S retires the table the member's roll paid", &b, &w.keys);
    let to_s: u64 = sg.tx.outputs.iter().filter(|o| o.script_public_key == p2pk_spk(&xk(&w.s))).map(|o| o.value).sum();
    assert_eq!(to_s, 1_000 * KAS as u64 + t.value - sg.fee, "the table's KAS are S's");
    assert!(t.value >= KAS as u64);
}
