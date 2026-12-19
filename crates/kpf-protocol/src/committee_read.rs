//! The committee's lineage read from its own transactions (review IR13, IR13-2; docs/RESEARCH-COMMITTEE-ONCHAIN.md, "As
//! built, the corrections of review IR13"). Nothing here is trusted by a script.
//!
//! A committee's output shows only the hash of its script, so its state is known to a reader only as a file or as the
//! signature script of the transaction that spends it, which ends with the committee's redeem script. A transaction that
//! spends the committee is read here: the committee it spent (decoded from that redeem), the entry and its arguments
//! (by the entry's dispatch tag), and the committee it writes, replayed with the model and held to the script of the
//! output that continues it under the committee's id. A roll gives the epoch table it writes too, with the key its
//! roller named. So a reader that follows the committee's id from any transaction of it (a roll, a top-up, a join, a
//! leave, a forfeit, a charge, a slash or a clear) knows its state and its tables, whatever files it was given.

use kaspa_consensus_core::tx::Transaction;

use crate::committee::*;
use crate::committee_artifacts as pinned;
use crate::committee_build::CObj;

/// One step of a committee's lineage, as the transaction that took it shows it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Step {
    /// The committee the transaction spent.
    pub before: Committee,
    /// The entry it ran.
    pub entry: String,
    /// The committee it wrote, held to the script of output `index`.
    pub after: Committee,
    pub index: u32,
    pub value: u64,
    /// For a roll: the epoch table it wrote (with the key its roller named) and the outputs that hold it.
    pub table: Option<(EpochTable, Vec<u32>)>,
}

/// A script number of at most 8 bytes (as `thin_read` reads one).
fn num(b: &[u8]) -> Option<i64> {
    if b.len() > 8 {
        return None;
    }
    let mut v: i64 = 0;
    for (i, x) in b.iter().enumerate() {
        let x = if i + 1 == b.len() { x & 0x7f } else { *x };
        v |= (x as i64) << (8 * i);
    }
    Some(if b.last().is_some_and(|x| x & 0x80 != 0) { -v } else { v })
}

/// The committee entry a signature script runs: the committee spent, the entry, its arguments by name.
pub fn call(sig: &[u8]) -> Option<(Committee, String, Vec<(String, Vec<u8>)>)> {
    let mut p = crate::thin_read::pushes(sig)?;
    let redeem = p.pop()?;
    let tag = p.pop()?;
    let CObj::Committee(c) = CObj::decode(&redeem).ok()? else { return None };
    // (A committee that writes day tables runs its own script, whose roll takes the day table's template too.)
    let abi = match c.p.charge.family() {
        Family::Struck => pinned::struck_committee_base(),
        Family::Day => pinned::day_committee_base(),
        Family::Plain => pinned::committee_base(),
    };
    let (entry, e) = abi.contracts.values().next()?.entries.iter().find(|(_, e)| e.dispatch_tag.as_bytes()[..] == tag[..])?;
    (e.params.len() == p.len()).then(|| (c, entry.to_string(), e.params.iter().map(|q| q.name.clone()).zip(p).collect()))
}

/// The step that `tx` takes of the committee of id `id`, if it spends it and the committee it writes is one the model
/// replays to the script of an output of the id. `None`: no such step (another transaction, or one the model cannot
/// replay, which a reader then says it could not follow).
pub fn step(tx: &Transaction, id: &[u8; 32]) -> Option<Step> {
    let ours: Vec<u32> = (0..tx.outputs.len() as u32).filter(|&k| tx.outputs[k as usize].covenant.is_some_and(|c| c.covenant_id.as_bytes() == *id)).collect();
    if ours.is_empty() {
        return None;
    }
    tx.inputs.iter().find_map(|inp| {
        let (before, entry, args) = call(&inp.signature_script)?;
        let arg = |n: &str| args.iter().find(|(k, _)| k == n).map(|(_, v)| v.as_slice());
        let int = |n: &str| arg(n).and_then(num);
        let key = |n: &str| arg(n).and_then(|b| <[u8; 32]>::try_from(b).ok());
        let (after, table) = match entry.as_str() {
            "join" => (before.join(int("i")? as usize, key("key")?, int("amount")?).ok()?.0, None),
            "topUp" => (before.top_up(int("i")? as usize, int("amount")?).ok()?, None),
            "leave" => (before.leave(int("i")? as usize).ok()?.0, None),
            "forfeit" => (before.forfeit(int("i")? as usize).ok()?.0, None),
            "charge" => {
                let k = int("k")? as usize;
                let cid = tx.outputs.get(k)?.covenant?.covenant_id.as_bytes();
                (before.charged(int("i")? as usize, &cid).ok()?, None)
            }
            "slash" | "clear" => {
                let i = crate::state::int8(arg("ib")?.get(..8)?) as usize;
                let a = key("a")?;
                let l = arg("later")?;
                if l.len() != 32 * HOLD_DEPTH || i >= MEMBERS {
                    return None;
                }
                let mut later = NO_LATER;
                for (j, x) in later.iter_mut().enumerate() {
                    x.copy_from_slice(&l[32 * j..32 * j + 32]);
                }
                let rest = hold_fold(&a, &later);
                let mut r = before;
                if entry == "clear" {
                    r.holds[i] = rest;
                } else {
                    let c = crate::state::int8(arg("cb")?.get(..8)?) as usize;
                    let ch = match CObj::decode(crate::thin_read::pushes(&tx.inputs.get(c)?.signature_script)?.last()?).ok()? {
                        CObj::Charge(ch) => ch,
                        _ => return None,
                    };
                    let w = before.members[i].weight;
                    let (s, _) = ch.takes(w, rest != NO_HOLD).ok()?;
                    if s == w {
                        r.members[i] = Member::EMPTY;
                        r.holds[i] = NO_HOLD;
                    } else {
                        r.members[i].weight = w - s;
                        r.holds[i] = rest;
                    }
                }
                (r, None)
            }
            "roll" => {
                let m = int("m")?;
                let (r, t) = before.roll(m, before.from + m * before.p.epoch, i64::MAX).ok()?;
                (r, Some(EpochTable { pay: key("payKey")?, ..t }))
            }
            _ => return None,
        };
        let spk = CObj::Committee(after).spk();
        let index = *ours.iter().find(|&&k| tx.outputs[k as usize].script_public_key == spk)?;
        let table = table.map(|t| {
            let tspk = CObj::EpochTable(t).spk();
            (t, ours.iter().copied().filter(|&k| tx.outputs[k as usize].script_public_key == tspk).collect::<Vec<u32>>())
        });
        Some(Step { before, entry, after, index, value: tx.outputs[index as usize].value, table })
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::committee_build as cb;
    use crate::oracle_build::OLive;
    use crate::tx::KeyUtxo;
    use kaspa_consensus_core::tx::{TransactionId, TransactionOutpoint};
    use kaspa_consensus_core::Hash;

    fn coin(n: u8, key: [u8; 32]) -> KeyUtxo {
        KeyUtxo { outpoint: TransactionOutpoint { transaction_id: TransactionId::from_bytes([n; 32]), index: 0 }, amount: 1_000 * KAS as u64, daa: 0, key }
    }

    #[test]
    fn a_top_up_and_a_roll_are_read_back_from_their_transactions() {
        let id = Hash::from_bytes([0x54; 32]);
        let mut table = EMPTY_TABLE;
        for (i, w) in [30i64, 22, 15].iter().enumerate() {
            table[i] = Member { key: [i as u8 + 1; 32], weight: w * KAS };
        }
        let c = OLive { s: Committee { p: CommitteeParams::testnet(), from: 6_000, members: table, holds: NO_HOLDS, last: [0; 32] }, value: 68 * KAS as u64, id: Some(id), op: TransactionOutpoint { transaction_id: TransactionId::from_bytes([9; 32]), index: 0 }, daa: 6_000 };
        let kp = secp256k1::Keypair::from_secret_key(&secp256k1::Secp256k1::new(), &secp256k1::SecretKey::from_slice(&[7; 32]).unwrap());
        let payer = kp.x_only_public_key().0.serialize();
        let mut ks = crate::tx::KeySet::new();
        ks.add_keypair(kp);
        // A roll: the committee it writes and its table, naming the roller.
        let (b, r, t) = cb::roll(&c, 1, &[coin(1, payer)], &payer, crate::tx::MIN_FEE_RATE).unwrap();
        let s = step(&b.sign(&ks).unwrap().tx, &id.as_bytes()).expect("a roll is read");
        assert_eq!((s.entry.as_str(), s.before, s.after, s.index), ("roll", c.s, r, 0));
        let (st, outs) = s.table.expect("its table");
        assert_eq!((st, outs.len()), (t, 4));
        assert_eq!(st.pay, payer);
        // A top-up by anyone: the weight it adds.
        let c2 = OLive { s: r, daa: 9_000, ..c };
        let (b, r2) = cb::top_up(&c2, 2, KAS, &[coin(2, payer)], &payer, crate::tx::MIN_FEE_RATE).unwrap();
        let tx = b.sign(&ks).unwrap().tx;
        let s = step(&tx, &id.as_bytes()).expect("a top-up is read");
        assert_eq!((s.entry.as_str(), s.after, s.after.members[2].weight), ("topUp", r2, 16 * KAS));
        assert!(s.after.changed() && s.table.is_none());
        // Another committee's id, or no committee spent: none.
        assert!(step(&tx, &[1; 32]).is_none());
    }

    /// A committee that writes day tables (docs/DESIGN-OPTIONS.md 2.8) is read back from its own script: its roll, which
    /// writes a day table beside its epoch tables, and a join.
    #[test]
    fn a_committee_that_writes_day_tables_is_read_back() {
        let id = Hash::from_bytes([0x55; 32]);
        let mut table = EMPTY_TABLE;
        for (i, w) in [30i64, 22, 15].iter().enumerate() {
            table[i] = Member { key: [i as u8 + 1; 32], weight: w * KAS };
        }
        let t = CommitteeParams::testnet();
        let p = CommitteeParams { exit: crate::options::exit_daa(t.epoch), charge: ChargeParams { days: true, ..t.charge }, ..t };
        let c = OLive { s: Committee { p, from: 33_000, members: table, holds: NO_HOLDS, last: [0; 32] }, value: 68 * KAS as u64, id: Some(id), op: TransactionOutpoint { transaction_id: TransactionId::from_bytes([9; 32]), index: 0 }, daa: 33_000 };
        let kp = secp256k1::Keypair::from_secret_key(&secp256k1::Secp256k1::new(), &secp256k1::SecretKey::from_slice(&[7; 32]).unwrap());
        let payer = kp.x_only_public_key().0.serialize();
        let mut ks = crate::tx::KeySet::new();
        ks.add_keypair(kp);
        let (b, r, t, days) = cb::roll_days(&c, 1, &[coin(1, payer)], &payer, crate::tx::MIN_FEE_RATE).unwrap();
        assert_eq!(days.len(), 1);
        let s = step(&b.sign(&ks).unwrap().tx, &id.as_bytes()).expect("the day committee's roll is read");
        assert_eq!((s.entry.as_str(), s.after, s.index), ("roll", r, 0));
        assert!(s.after.p.days());
        assert_eq!(s.table.expect("its table").0, t);
        let c2 = OLive { s: r, daa: 36_100, ..c };
        let (b, r2, _) = cb::join(&c2, 3, [9; 32], 10 * KAS, &[coin(2, payer)], &payer, crate::tx::MIN_FEE_RATE).unwrap();
        let s = step(&b.sign(&ks).unwrap().tx, &id.as_bytes()).expect("a join is read");
        assert_eq!((s.entry.as_str(), s.after), ("join", r2));
    }
}
