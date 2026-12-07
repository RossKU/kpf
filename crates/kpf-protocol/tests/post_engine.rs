//! Form P of docs/RESEARCH-COMMITTEE-ONCHAIN.md at the engine (section 7.3, the tests that need no script change): the
//! members' signed prices read from the payloads of their posts, and nothing else, make the attest of a price note that
//! the engine accepts; a post whose price was changed after its member signed it makes an attest the engine refuses,
//! whatever the reader made of it (the reader adds no trust).

use kaspa_consensus_core::tx::{TransactionId, TransactionOutpoint};
use kaspa_consensus_core::Hash;
use kpf_protocol::committee::{sign_price, Attestation, CommitteeParams, EpochTable, Member, SignedPrice, EMPTY_TABLE};
use kpf_protocol::oracle_build::{OBuilt, OLive, OPlan, OSigned};
use kpf_protocol::post::{of_table, post_of, post_tx, Post, Record, POST_HEAD};
use kpf_protocol::bilateral_build::{bilateral_lib_genesis, bilateral_lib_scripts};
use kpf_protocol::thin_build::{price_write, LibScript, Payer};
use kpf_protocol::tx::{Arg, KeySet, KeyUtxo, MIN_FEE_RATE};
use secp256k1::{Keypair, Secp256k1, SecretKey};

const KAS: i64 = 100_000_000;
const T0: i64 = 6_500;
const P10: i64 = 1_000_000_000;

fn kp(seed: u8) -> Keypair {
    Keypair::from_secret_key(&Secp256k1::new(), &SecretKey::from_slice(&[seed; 32]).expect("a secret key"))
}
fn xk(k: &Keypair) -> [u8; 32] {
    k.x_only_public_key().0.serialize()
}
fn op(n: u8) -> TransactionOutpoint {
    TransactionOutpoint { transaction_id: TransactionId::from_bytes([n; 32]), index: 0 }
}
fn coin(key: [u8; 32], n: u8) -> KeyUtxo {
    KeyUtxo { outpoint: op(n), amount: 2_000 * KAS as u64, daa: 6_000, key }
}
fn run(b: &OBuilt, keys: &KeySet) -> Result<OSigned, Vec<usize>> {
    let sg = b.sign(keys).expect("signed");
    let v = kpf_protocol::verify::verify(&sg.tx, &sg.entries);
    if v.is_ok() {
        Ok(sg)
    } else {
        Err((0..sg.tx.inputs.len()).filter(|i| !v.input_ok(*i)).collect())
    }
}

struct W {
    f: Keypair,
    members: [Keypair; 3],
    keys: KeySet,
    cid: Hash,
    market: [u8; 32],
    table: OLive<EpochTable>,
    lib: [u8; 32],
    scripts: Vec<LibScript>,
}

fn world() -> W {
    let f = kp(19);
    let members = [kp(111), kp(112), kp(113)];
    let mut keys = KeySet::new();
    for k in std::iter::once(&f).chain(members.iter()) {
        keys.add_keypair(*k);
    }
    let cid = Hash::from_bytes([0x63; 32]);
    let rp = CommitteeParams::testnet();
    let mut t = EMPTY_TABLE;
    for (i, w) in [30i64, 22, 15].iter().enumerate() {
        t[i] = Member { key: xk(&members[i]), weight: w * KAS };
    }
    let table = OLive { s: EpochTable { members: t, total: 67 * KAS, from: 6_000, until: 9_000, quorum_bps: rp.quorum_bps, spread_bps: rp.spread_bps, pay: [0; 32] }, value: KAS as u64, id: Some(cid), op: op(20), daa: 6_000 };
    let funds = vec![coin(xk(&f), 1)];
    let (g, lib) = bilateral_lib_genesis(1, 11 * KAS as u64, None, Payer { funds: &funds, change_to: xk(&f), rate: MIN_FEE_RATE }).expect("genesis");
    let gs = g.sign(&keys).expect("genesis signed");
    let scripts = bilateral_lib_scripts(&gs.tx, 6_000);
    W { f, members, keys, cid, market: [0xd0; 32], table, lib, scripts }
}

impl W {
    /// Each member's post of its signed price at `T0` (one record), signed and run: the transactions as the chain holds them.
    fn posts(&self, prices: [i64; 3]) -> Vec<OSigned> {
        self.members
            .iter()
            .enumerate()
            .map(|(i, k)| {
                let p = Post { committee: self.cid.as_bytes(), records: vec![Record { market: self.market, sp: sign_price(k, &self.cid.as_bytes(), &self.market, T0, prices[i]) }] };
                let b = post_tx(&coin(xk(k), 40 + i as u8), &p, MIN_FEE_RATE).expect("a post");
                run(&b, &self.keys).unwrap_or_else(|x| panic!("a post refused at {x:?}"))
            })
            .collect()
    }
    fn note(&self, att: &Attestation) -> OBuilt {
        let s = self.scripts.iter().find(|s| s.s == "KpfPriceWrite").cloned().expect("KpfPriceWrite");
        let funds = vec![coin(xk(&self.f), 90)];
        price_write(&self.lib, &s, (&self.table, att), xk(&self.f), Payer { funds: &funds, change_to: xk(&self.f), rate: MIN_FEE_RATE }).expect("a note").0
    }
}

/// What a reader takes of posts: the records of their payloads, read back from the transactions.
fn read(posts: &[kaspa_consensus_core::tx::Transaction]) -> Vec<Record> {
    posts.iter().filter_map(post_of).flat_map(|p| p.records).collect()
}

#[test]
fn a_note_from_the_posts_payloads_is_accepted() {
    let w = world();
    let posts = w.posts([P10, P10, P10 + 500_000]);
    let records = read(&posts.iter().map(|s| s.tx.clone()).collect::<Vec<_>>());
    let signed = of_table(&w.table.s, &w.cid.as_bytes(), &w.market, T0, &records);
    assert_eq!(signed.len(), 3, "every member's post read and held to the table");
    let att = Attestation::collect(&w.table.s, &w.cid.as_bytes(), &w.market, T0, &signed).expect("a quorum from the posts");
    assert_eq!(att.bits.count_ones(), 3);
    let sg = run(&w.note(&att), &w.keys).unwrap_or_else(|x| panic!("the note's transaction refused at {x:?}"));
    assert_eq!(sg.tx.inputs.len(), 3, "the payer's coin, the copy of KpfPriceWrite and the epoch table");
}

#[test]
fn a_posts_price_changed_is_refused_by_the_attest() {
    let w = world();
    let posts = w.posts([P10, P10, P10]);
    let mut txs: Vec<kaspa_consensus_core::tx::Transaction> = posts.iter().map(|s| s.tx.clone()).collect();
    // (The second member's post with its price changed by one sompi, its signature kept.)
    let at = POST_HEAD + 40;
    let mut payload = txs[1].payload.clone();
    payload[at] ^= 1;
    txs[1].payload = payload;
    let records = read(&txs);
    assert_eq!(records.len(), 3, "the payload still reads as a post");
    // The reader's own check passes it over.
    assert_eq!(of_table(&w.table.s, &w.cid.as_bytes(), &w.market, T0, &records).len(), 2);
    // A reader that took it as it reads: an attestation of every record, as the posts say them.
    let good = Attestation::collect(&w.table.s, &w.cid.as_bytes(), &w.market, T0, &of_table(&w.table.s, &w.cid.as_bytes(), &w.market, T0, &records)).expect("the two others hold the quorum");
    let as_read: Vec<(usize, SignedPrice)> = records.iter().map(|r| (w.members.iter().position(|k| xk(k) == r.sp.key).expect("a member"), r.sp)).collect();
    let forged = Attestation::of(&w.table.s, &w.market, T0, P10, &as_read);
    // (The builder checks an attestation before it builds: the forged arguments go in after it, into the epoch table's input.)
    let mut b = w.note(&good);
    match &mut b.plans[2] {
        OPlan::Contract { args, entry, .. } => {
            assert_eq!(*entry, "attest");
            *args = forged.args().into_iter().map(Arg::V).collect();
        }
        _ => panic!("input 2 is the epoch table"),
    }
    let refused = run(&b, &w.keys).err().expect("refused");
    assert!(refused.contains(&2), "the epoch table's attest refuses the changed price: {refused:?}");
    // The same three, as signed, are accepted.
    let honest = Attestation::of(&w.table.s, &w.market, T0, P10, &w.members.iter().enumerate().map(|(i, k)| (i, sign_price(k, &w.cid.as_bytes(), &w.market, T0, P10))).collect::<Vec<_>>());
    let mut b = w.note(&good);
    if let OPlan::Contract { args, .. } = &mut b.plans[2] {
        *args = honest.args().into_iter().map(Arg::V).collect();
    }
    assert!(run(&b, &w.keys).is_ok(), "the three as they were signed");
}
