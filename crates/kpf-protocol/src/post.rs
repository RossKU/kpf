//! A member's price on chain, form P of docs/RESEARCH-COMMITTEE-ONCHAIN.md: no script reads any of this.
//!
//! A **post** is a version-1 transaction of a member: one input, a coin at its key's own P2PK address; one output, the
//! change back to that address; the payload `kpf-post-1` ‖ committee id (32) ‖ r (1) ‖ r records of market (32), t0
//! (8), price (8), the member's x-only key (32) and its data signature (64). The signature is the one `price sign` and
//! `member run` make (`committee::sign_price`): whoever reads a post copies it into an epoch table's `attest`, which checks
//! it as it checks every signature. Nothing here is trusted by a script: a post with a price changed is refused by the
//! attest, whatever the reader made of it.
//!
//! A **hint** is what a dispute's builder writes in the dispute's own payload: `kpf-ask-1` ‖ committee (32) ‖ market (32)
//! ‖ t0 (8). It spares a member the reading of the position a dispute is of; it is never trusted: a member posts only
//! where the dispute's own transaction disputes a price point at the hint's time ([`dispute_of`], [`price_point`]).

use kaspa_consensus_core::tx::Transaction;

use crate::committee::{price_verifies, EpochTable, SignedPrice, PRICE_LIMIT};
use crate::error::{Error, Result};
use crate::oracle_build::{ODraft, OBuilt};
use crate::state::{int8, sm8};
use crate::tx::{FeeMode, KeyUtxo};

/// What a post's payload begins with.
pub const POST_TAG: &[u8; 10] = b"kpf-post-1";
/// What a dispute's hint begins with.
pub const ASK_TAG: &[u8; 9] = b"kpf-ask-1";
/// The bytes of one record: market, t0, price, key, signature.
pub const RECORD_LEN: usize = 32 + 8 + 8 + 32 + 64;
/// The bytes before the records: the tag, the committee, their number.
pub const POST_HEAD: usize = POST_TAG.len() + 32 + 1;
/// The most records one post carries (a payload of 907 bytes: the tool's notes are kept under 1,000 bytes).
pub const RECORDS_MAX: usize = 6;
/// The bytes of a hint.
pub const ASK_LEN: usize = ASK_TAG.len() + 32 + 32 + 8;

/// One signed price a post publishes, with its market.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Record {
    pub market: [u8; 32],
    pub sp: SignedPrice,
}

/// What a post's payload says: the committee and its records.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Post {
    pub committee: [u8; 32],
    pub records: Vec<Record>,
}

impl Post {
    /// The payload: `kpf-post-1` ‖ committee ‖ r ‖ the records.
    pub fn payload(&self) -> Vec<u8> {
        let mut b = Vec::with_capacity(POST_HEAD + RECORD_LEN * self.records.len());
        b.extend_from_slice(POST_TAG);
        b.extend_from_slice(&self.committee);
        b.push(self.records.len() as u8);
        for r in &self.records {
            b.extend_from_slice(&r.market);
            b.extend_from_slice(&sm8(r.sp.t0));
            b.extend_from_slice(&sm8(r.sp.price));
            b.extend_from_slice(&r.sp.key);
            b.extend_from_slice(&r.sp.sig);
        }
        b
    }

    /// The post a payload is, if it is one: the tag, a committee, a count, and exactly that many records. Nothing is
    /// verified here (`verified` does).
    pub fn read(payload: &[u8]) -> Option<Post> {
        let rest = payload.strip_prefix(&POST_TAG[..])?;
        if rest.len() < 33 {
            return None;
        }
        let committee: [u8; 32] = rest[..32].try_into().ok()?;
        let r = rest[32] as usize;
        let body = &rest[33..];
        if r == 0 || body.len() != r * RECORD_LEN {
            return None;
        }
        let records = body
            .chunks(RECORD_LEN)
            .map(|c| Record {
                market: c[..32].try_into().expect("32 bytes"),
                sp: SignedPrice { t0: int8(&c[32..40]), price: int8(&c[40..48]), key: c[48..80].try_into().expect("32 bytes"), sig: c[80..144].try_into().expect("64 bytes") },
            })
            .collect();
        Some(Post { committee, records })
    }

    /// The records whose signature is their key's for this committee and their market.
    pub fn verified(&self) -> Vec<Record> {
        self.records.iter().filter(|r| r.sp.price >= 0 && r.sp.price <= PRICE_LIMIT && price_verifies(&r.sp, &self.committee, &r.market)).copied().collect()
    }
}

/// The hint a dispute's builder writes: the committee, the market and the time whose price the dispute asks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ask {
    pub committee: [u8; 32],
    pub market: [u8; 32],
    pub t0: i64,
}

impl Ask {
    pub fn payload(&self) -> Vec<u8> {
        [&ASK_TAG[..], &self.committee, &self.market, &sm8(self.t0)].concat()
    }
    pub fn read(payload: &[u8]) -> Option<Ask> {
        let rest = payload.strip_prefix(&ASK_TAG[..]).filter(|r| r.len() == ASK_LEN - ASK_TAG.len())?;
        Some(Ask { committee: rest[..32].try_into().ok()?, market: rest[32..64].try_into().ok()?, t0: int8(&rest[64..72]) })
    }
}

/// The post a transaction is, if its payload reads as one.
pub fn post_of(tx: &Transaction) -> Option<Post> {
    Post::read(&tx.payload)
}

/// The hint a transaction's payload carries, if it carries one.
pub fn ask_of(tx: &Transaction) -> Option<Ask> {
    Ask::read(&tx.payload)
}

/// A post of the member whose key holds `coin`: that coin in, its change back to the same key out, the records in the
/// payload. Refused where a record is not the coin key's own, does not verify, or is of a price an epoch table never
/// attests; one to [`RECORDS_MAX`] records.
pub fn post_tx(coin: &KeyUtxo, post: &Post, rate: u64) -> Result<OBuilt> {
    if post.records.is_empty() || post.records.len() > RECORDS_MAX {
        return Err(Error::Invalid(format!("a post carries 1 to {RECORDS_MAX} records")));
    }
    for r in &post.records {
        if r.sp.key != coin.key {
            return Err(Error::Invalid("a member posts its own signed prices: every record's key is the key of the coin it spends".into()));
        }
        if !(0..=PRICE_LIMIT).contains(&r.sp.price) || !price_verifies(&r.sp, &post.committee, &r.market) {
            return Err(Error::Invalid("a record's signature is not its key's for this committee and market".into()));
        }
    }
    let mut d = ODraft::new(rate, FeeMode::Relay);
    d.fund(std::slice::from_ref(coin), &coin.key);
    d.payload = post.payload();
    d.finish()
}

/// Whether a dispute of a statement of `kind` at `point` disputes a price: a point of kind 2, 3 or 4 at an even number
/// above 0 (`KpfStmtAnswerPrice`, `KpfBiAnswerPrice*`: the point 2i is the price of the row i).
pub fn price_point(kind: i64, point: i64) -> bool {
    (crate::thin::KIND_POSITION_WITHDRAW..=crate::thin::KIND_POSITION_CLOSE).contains(&kind) && point > 0 && point % 2 == 0
}

/// What a dispute's own transaction shows of what it disputes: its statement's kind, time, stater and dispute period,
/// the point (none for a whole statement, `KpfStmtDispute`), and the disputer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Disputed {
    pub script: &'static str,
    pub kind: i64,
    pub t0: i64,
    pub point: Option<i64>,
    pub disputer: [u8; 32],
    pub stater: [u8; 32],
    pub dispute_period: i64,
    /// The hash of the position the statement binds.
    pub position: [u8; 32],
}

impl Disputed {
    /// Whether it disputes a price (and so asks the members' posts).
    pub fn asks_price(&self) -> bool {
        self.point.is_some_and(|p| price_point(self.kind, p))
    }
}

/// The dispute a transaction is, if one of its inputs spends a copy of `KpfStmtDisputePoint` or `KpfStmtDispute` by
/// its entry `dispute` (read from that input's own signature script, as `thin_read::call_of` reads a call).
pub fn dispute_of(tx: &Transaction) -> Option<Disputed> {
    tx.inputs.iter().find_map(|i| {
        let c = crate::thin_read::call_of(&i.signature_script)?;
        if c.entry != "dispute" || !["KpfStmtDisputePoint", "KpfStmtDispute"].contains(&c.script) {
            return None;
        }
        let point = if c.script == "KpfStmtDisputePoint" { Some(c.int("point")?) } else { None };
        Some(Disputed { script: c.script, kind: c.int("kind")?, t0: c.int("t0")?, point, disputer: c.key("dkey")?, stater: c.key("stater")?, dispute_period: c.int("disputePeriod")?, position: c.key("position")? })
    })
}

/// The signed prices of `records` that an attest of `table` for `market` at `t0` takes: each of a member of the table,
/// of this committee, market and time, verifying; the first of each key.
pub fn of_table(table: &EpochTable, committee: &[u8; 32], market: &[u8; 32], t0: i64, records: &[Record]) -> Vec<SignedPrice> {
    let mut out: Vec<SignedPrice> = vec![];
    for r in records {
        if r.market != *market || r.sp.t0 != t0 || out.iter().any(|s| s.key == r.sp.key) {
            continue;
        }
        if !table.members.iter().any(|m| m.taken() && m.key == r.sp.key) {
            continue;
        }
        if (0..=PRICE_LIMIT).contains(&r.sp.price) && price_verifies(&r.sp, committee, market) {
            out.push(r.sp);
        }
    }
    out
}

/// Two different prices of one key for one market and time among `records` of `committee`, both verifying: proof against
/// the key (`KpfCommittee.forfeit`, `KpfExit.forfeit`). Each pair once.
pub fn twice(committee: &[u8; 32], records: &[Record]) -> Vec<(Record, Record)> {
    let mut out: Vec<(Record, Record)> = vec![];
    for (i, a) in records.iter().enumerate() {
        for b in &records[i + 1..] {
            if a.market == b.market && a.sp.key == b.sp.key && a.sp.t0 == b.sp.t0 && a.sp.price != b.sp.price && crate::committee::equivocation(&a.sp, &b.sp, committee, &a.market) && !out.iter().any(|(x, _)| x.sp.key == a.sp.key && x.market == a.market && x.sp.t0 == a.sp.t0) {
                out.push((*a, *b));
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::committee::sign_price;
    use kaspa_consensus_core::tx::{TransactionId, TransactionOutpoint};
    use secp256k1::{Keypair, Secp256k1, SecretKey};

    fn kp(seed: u8) -> Keypair {
        Keypair::from_secret_key(&Secp256k1::new(), &SecretKey::from_slice(&[seed; 32]).unwrap())
    }

    #[test]
    fn a_post_and_a_hint_read_back_as_written() {
        let k = kp(7);
        let (committee, m1, m2) = ([1u8; 32], [2u8; 32], [3u8; 32]);
        let p = Post { committee, records: vec![Record { market: m1, sp: sign_price(&k, &committee, &m1, 33_500, 1_000_000_000) }, Record { market: m2, sp: sign_price(&k, &committee, &m2, 33_600, 7) }] };
        let b = p.payload();
        assert_eq!(b.len(), POST_HEAD + 2 * RECORD_LEN);
        assert_eq!(Post::read(&b), Some(p.clone()));
        assert_eq!(p.verified().len(), 2);
        // (One byte more or less is no post; a price changed is a post whose record does not verify.)
        assert_eq!(Post::read(&b[..b.len() - 1]), None);
        let mut c = b.clone();
        c[POST_HEAD + 40] ^= 1;
        assert_eq!(Post::read(&c).map(|q| q.verified().len()), Some(1));
        let a = Ask { committee, market: m1, t0: 33_500 };
        assert_eq!(a.payload().len(), ASK_LEN);
        assert_eq!(Ask::read(&a.payload()), Some(a));
        assert_eq!(Ask::read(&b), None);
    }

    #[test]
    fn a_post_spends_one_coin_of_its_member_and_pays_it_back() {
        let k = kp(8);
        let key = k.x_only_public_key().0.serialize();
        let committee = [4u8; 32];
        let market = [5u8; 32];
        let coin = KeyUtxo { outpoint: TransactionOutpoint { transaction_id: TransactionId::from_bytes([9; 32]), index: 0 }, amount: 100_000_000, daa: 0, key };
        let p = Post { committee, records: vec![Record { market, sp: sign_price(&k, &committee, &market, 100, 5) }] };
        let b = post_tx(&coin, &p, crate::tx::MIN_FEE_RATE).unwrap();
        assert_eq!((b.tx.version, b.tx.inputs.len(), b.tx.outputs.len()), (1, 1, 1));
        assert_eq!(b.tx.outputs[0].script_public_key, crate::tx::p2pk_spk(&key));
        assert_eq!(post_of(&b.tx), Some(p.clone()));
        let other = kp(9);
        let q = Post { committee, records: vec![Record { market, sp: sign_price(&other, &committee, &market, 100, 5) }] };
        assert!(post_tx(&coin, &q, crate::tx::MIN_FEE_RATE).is_err(), "another key's record");
        let mut ks = crate::tx::KeySet::new();
        ks.add_keypair(k);
        let sg = b.sign(&ks).unwrap();
        assert!(crate::verify::verify(&sg.tx, &sg.entries).is_ok());
        assert!(sg.fee < 300_000, "a post of one record pays about 0.0018 KAS at the floor: {}", sg.fee);
    }

    #[test]
    fn two_prices_of_one_time_are_found_once() {
        let k = kp(10);
        let (committee, market) = ([6u8; 32], [7u8; 32]);
        let r = |p: i64, t0: i64| Record { market, sp: sign_price(&k, &committee, &market, t0, p) };
        let v = vec![r(10, 100), r(10, 100), r(11, 100), r(12, 100), r(10, 200)];
        let t = twice(&committee, &v);
        assert_eq!(t.len(), 1);
        assert_eq!((t[0].0.sp.price, t[0].1.sp.price), (10, 11));
        assert!(price_point(4, 2) && price_point(2, 4) && !price_point(4, 1) && !price_point(4, 0) && !price_point(5, 2) && !price_point(1, 2));
    }
}
