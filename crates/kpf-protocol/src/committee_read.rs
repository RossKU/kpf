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
//!
//! Of the struck family (docs/DESIGN-PQ.md 3.7, decision 339) the exits and the records are read too: the exit a leave,
//! an outbid, a forfeit or a slash writes, what a later charge, forfeit or settle makes of an exit ([`exit_step`]), and
//! the committee's record of a refuted price, whoever sent the slash that wrote it. So are the charge a `charge` of the
//! committee or of an exit writes and its seal ([`Filed`]), and the day tables of a roll, whoever sent either (decisions
//! 345 and 347 of docs/DESIGN-STAKE-CAP.md).

use kaspa_consensus_core::tx::Transaction;

use crate::committee::*;
use crate::committee_artifacts as pinned;
use crate::committee_build::CObj;
use crate::oracle_build::OObj;

/// One step of a committee's lineage, as the transaction that took it shows it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Step {
    /// The committee the transaction spent, and its input.
    pub before: Committee,
    pub input: usize,
    /// The entry it ran.
    pub entry: String,
    /// The committee it wrote, held to the script of output `index`.
    pub after: Committee,
    pub index: u32,
    pub value: u64,
    /// For a roll: the epoch table it wrote (with the key its roller named) and the outputs that hold it.
    pub table: Option<(EpochTable, Vec<u32>)>,
    /// The exit it wrote, and its output.
    pub exit: Option<(Exit, u32)>,
    /// The committee's record it wrote (a slash of the struck family), and its output.
    pub record: Option<(crate::hold::Struck, u32)>,
    /// For a roll: the day tables it wrote (with the key its roller named), each with its output.
    pub days: Vec<(DayTable, u32)>,
    /// The charge it wrote (a charge of the struck family).
    pub filed: Option<Filed>,
}

/// A charge of the struck family as the transaction that filed it shows it, with its seal and their outputs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Filed {
    pub charge: Charge,
    pub at: u32,
    pub seal: Seal,
    pub seal_at: u32,
}

/// One step of an exit of the struck family, as the transaction that took it shows it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExitStep {
    pub before: Exit,
    pub entry: String,
    /// The exit after it and its output; `None` for a withdrawal.
    pub after: Option<(Exit, u32)>,
    pub record: Option<(crate::hold::Struck, u32)>,
    pub filed: Option<Filed>,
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

/// The outputs of `tx` under the id `id`.
fn under(tx: &Transaction, id: &[u8; 32]) -> Vec<u32> {
    (0..tx.outputs.len() as u32).filter(|&k| tx.outputs[k as usize].covenant.is_some_and(|c| c.covenant_id.as_bytes() == *id)).collect()
}

/// The output of `tx` among `ours` whose script is `o`'s.
fn at(tx: &Transaction, ours: &[u32], o: &CObj) -> Option<u32> {
    let spk = o.spk();
    ours.iter().copied().find(|&k| tx.outputs[k as usize].script_public_key == spk)
}

/// The charge that `tx`, a `charge` with the arguments `arg` of a stake of the struck family of the committee `id` (its
/// key, its terms, its charge's parameters), wrote at its output `k`, with the seal beside it: each held to its output.
fn filed(tx: &Transaction, id: &[u8; 32], ours: &[u32], k: usize, arg: &dyn Fn(&str) -> Option<Vec<u8>>, key: [u8; 32], t: StakeTerms, p: ChargeParams) -> Option<Filed> {
    let b32 = |n: &str| arg(n).and_then(|b| <[u8; 32]>::try_from(b).ok());
    let b8 = |n: &str| arg(n).and_then(|b| b.get(..8).map(crate::state::int8));
    let charge = Charge::new(*id, key, b32("payKey")?, b32("market")?, b8("t0b")?, b8("pb")?, t.base, p);
    let o = tx.outputs.get(k)?;
    if o.script_public_key != CObj::Charge(charge).spk() {
        return None;
    }
    let seal = Seal { charge: o.covenant?.covenant_id.as_bytes(), born: t.born };
    Some(Filed { charge, at: k as u32, seal, seal_at: at(tx, ours, &CObj::Seal(seal))? })
}

/// The charge the input `c` of `tx` shows.
fn charge_at(tx: &Transaction, c: usize) -> Option<Charge> {
    match CObj::decode(crate::thin_read::pushes(&tx.inputs.get(c)?.signature_script)?.last()?).ok()? {
        CObj::Charge(ch) => Some(ch),
        _ => None,
    }
}

/// The step that `tx` takes of an exit of the struck family of the committee of id `id`, if it spends one and the exit it
/// writes is one the model replays to the script of an output of the id.
pub fn exit_step(tx: &Transaction, id: &[u8; 32]) -> Option<ExitStep> {
    let ours = under(tx, id);
    tx.inputs.iter().find_map(|inp| {
        let mut p = crate::thin_read::pushes(&inp.signature_script)?;
        let redeem = p.pop()?;
        let tag = p.pop()?;
        let CObj::Exit(before) = CObj::decode(&redeem).ok()? else { return None };
        if !before.charge.struck {
            return None;
        }
        let (entry, _) = pinned::struck_exit_base().contracts.values().next()?.entries.iter().find(|(_, e)| e.dispatch_tag.as_bytes()[..] == tag[..])?;
        let mut record = None;
        let mut charge = None;
        let after = match entry.as_str() {
            // (A withdrawal writes no output under the id: beside another step of the id it is of another committee, and it
            // is passed over, never read in place of the step behind it.)
            "withdraw" if ours.is_empty() => None,
            "forfeit" => Some(before.forfeit_rest().ok()??),
            "charge" => {
                let (_, e) = pinned::struck_exit_base().contracts.values().next()?.entries.iter().find(|(n, _)| n.as_str() == "charge")?;
                let arg = |n: &str| e.params.iter().position(|q| q.name == n).and_then(|j| p.get(j).cloned());
                charge = filed(tx, id, &ours, arg("k").as_deref().and_then(num)? as usize, &arg, before.key, before.terms(), before.charge);
                Some(before.charged(&NO_HOLD).ok()?)
            }
            "clear" => Some(before.clear_struck().ok()?),
            "slash" => {
                let ch = charge_at(tx, crate::state::int8(p.first()?.get(..8)?) as usize)?;
                record = Some(crate::hold::Struck { committee: *id, market: ch.market, first: ch.t0, end: before.until });
                Some(before.slash_struck(&ch).ok()?.0)
            }
            _ => return None,
        };
        let after = match after {
            Some(x) => Some((x, at(tx, &ours, &CObj::Exit(x))?)),
            None => None,
        };
        Some(ExitStep { before, entry: entry.to_string(), after, record: record.and_then(|r| at(tx, &ours, &CObj::Struck(r)).map(|k| (r, k))), filed: charge })
    })
}

/// The step that `tx` takes of the committee of id `id`, if it spends it and the committee it writes is one the model
/// replays to the script of an output of the id; `landed`: where each input's output landed, as the node gives it (a join
/// of the struck family names the landing of the committee's output it spends: `None` or empty, and it is not read).
/// `None`: no such step (another transaction, or one the model cannot replay, which a reader then says it could not
/// follow).
pub fn step(tx: &Transaction, id: &[u8; 32], landed: &[Option<u64>]) -> Option<Step> {
    let ours = under(tx, id);
    if ours.is_empty() {
        return None;
    }
    tx.inputs.iter().enumerate().find_map(|(n, inp)| {
        let (before, entry, args) = call(&inp.signature_script)?;
        let arg = |n: &str| args.iter().find(|(k, _)| k == n).map(|(_, v)| v.as_slice());
        let int = |n: &str| arg(n).and_then(num);
        let key = |n: &str| arg(n).and_then(|b| <[u8; 32]>::try_from(b).ok());
        let struck = before.p.struck();
        let (mut exit, mut record, mut charge, mut days) = (None, None, None, vec![]);
        let (after, table) = match entry.as_str() {
            "join" => {
                let at = if struck { landed.get(n).copied().flatten()? as i64 } else { 0 };
                let (r, x, _) = before.join_at(int("i")? as usize, key("key")?, int("amount")?, at).ok()?;
                exit = x;
                (r, None)
            }
            "topUp" => (before.top_up(int("i")? as usize, int("amount")?).ok()?, None),
            "leave" => {
                let (r, x) = before.leave(int("i")? as usize).ok()?;
                exit = Some(x);
                (r, None)
            }
            "forfeit" => {
                let i = int("i")? as usize;
                exit = if struck { Some(before.forfeit_exit(i).ok()?) } else { None };
                (before.forfeit(i).ok()?.0, None)
            }
            "charge" => {
                let k = int("k")? as usize;
                let cid = tx.outputs.get(k)?.covenant?.covenant_id.as_bytes();
                let i = int("i")? as usize;
                let after = before.charged(i, &cid).ok()?;
                if struck {
                    charge = filed(tx, id, &ours, k, &|n| arg(n).map(<[u8]>::to_vec), before.members[i].key, before.terms(i), before.p.charge);
                }
                (after, None)
            }
            "slash" if struck => {
                let i = crate::state::int8(arg("ib")?.get(..8)?) as usize;
                let ch = charge_at(tx, crate::state::int8(arg("cb")?.get(..8)?) as usize)?;
                let (r, x, _) = before.slash_struck(i, &ch).ok()?;
                exit = Some(x);
                record = Some(crate::hold::Struck { committee: *id, market: ch.market, first: ch.t0, end: before.until() });
                (r, None)
            }
            "clear" if struck => (before.clear_struck(crate::state::int8(arg("ib")?.get(..8)?) as usize).ok()?, None),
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
                    let ch = charge_at(tx, crate::state::int8(arg("cb")?.get(..8)?) as usize)?;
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
                let pay = key("payKey")?;
                days = before.day_tables(m).into_iter().map(|d| DayTable { pay, ..d }).filter_map(|d| at(tx, &ours, &CObj::DayTable(d)).map(|k| (d, k))).collect();
                (r, Some(EpochTable { pay, ..t }))
            }
            _ => return None,
        };
        let index = at(tx, &ours, &CObj::Committee(after))?;
        let table = table.map(|t| {
            let tspk = CObj::EpochTable(t).spk();
            (t, ours.iter().copied().filter(|&k| tx.outputs[k as usize].script_public_key == tspk).collect::<Vec<u32>>())
        });
        let exit = exit.and_then(|x| at(tx, &ours, &CObj::Exit(x)).map(|k| (x, k)));
        let record = record.and_then(|r| at(tx, &ours, &CObj::Struck(r)).map(|k| (r, k)));
        Some(Step { before, input: n, entry, after, index, value: tx.outputs[index as usize].value, table, exit, record, days, filed: charge })
    })
}

/// What a transaction made of a charge and of its dispute, whoever sent it (decision 339 of docs/DESIGN-PQ.md): a contest
/// (the contested charge, the opener's receipt, the dispute), a deposit (the dispute, the receipts) or a verdict (the
/// decided charge, the pool), each with its output, held to that output's script. `landed` and `amounts`: where each
/// input's output landed and what it held, as the node gives them. Empty where it made none, or the node does not say.
pub fn charge_step(tx: &Transaction, landed: &[Option<u64>], amounts: &[Option<u64>]) -> Vec<(u32, OObj)> {
    use crate::judge::{Js, NO, STATUS_DISPUTE, STATUS_FREE, STATUS_RESOLVED, UNIT, YES};
    let shown: Vec<(Vec<Vec<u8>>, Option<OObj>)> = tx
        .inputs
        .iter()
        .map(|i| {
            let p = crate::thin_read::pushes(&i.signature_script).unwrap_or_default();
            let o = p.last().and_then(|r| OObj::decode(r).ok());
            (p, o)
        })
        .collect();
    let at = |v: &[Option<u64>], k: usize| v.get(k).copied().flatten().map(|x| x as i64);
    let arg = |k: usize, n: usize| shown.get(k).and_then(|(p, _)| p.get(n)).and_then(|b| b.get(..8)).map(crate::state::int8).filter(|v| *v >= 0).map(|v| v as usize);
    let stake = |k: usize| match shown.get(k) {
        Some((_, Some(OObj::Stake(s)))) => Some(s.clone()),
        _ => None,
    };
    let made = |j: usize, o: &OObj| -> Option<Vec<(usize, OObj)>> {
        match o {
            OObj::C(CObj::Charge(ch)) if ch.status == CHARGE_PENDING => {
                let (u, d, born) = (arg(j, 0)?, arg(j, 1)?, at(landed, j)?);
                let (s, v) = (stake(u).filter(|s| s.status == STATUS_FREE)?, at(amounts, u)?);
                let c = CObj::Charge(ch.contested(born).ok()?);
                let spk = c.spk();
                let h = [&spk.version().to_be_bytes()[..], spk.script()].concat();
                Some(vec![(j, OObj::C(c)), (u, OObj::Stake(Js::receipt(s.owner, s.m, NO, v, 0, born))), (d, OObj::Stake(Js::opened(s.m, *blake3::hash(&h).as_bytes(), born, v)))])
            }
            OObj::C(CObj::Charge(ch)) if ch.status == CHARGE_CONTESTED => {
                let d = arg(j, 0)?;
                let d0 = stake(d).filter(|s| s.status == STATUS_DISPUTE)?;
                let start = if d0.start == -1 { at(landed, d)? } else { d0.start };
                let (wl, ll) = if d0.side == YES { (d0.yes_u, d0.no) } else { (d0.no_u, d0.yes) };
                let c = ch.decided(d0.side == YES, at(landed, j)?, d0.no).ok()?;
                Some(vec![(j, OObj::C(CObj::Charge(c))), (d, OObj::Stake(Js { status: STATUS_RESOLVED, start, w_left: wl, l_left: ll, base: at(amounts, d)?, ..d0 }))])
            }
            OObj::Stake(d0) if d0.status == STATUS_DISPUTE => {
                let (side, first, k) = (arg(j, 0)? as i64, arg(j, 1)?, arg(j, 2)?);
                let (mut sum, mut units, mut v) = (0, 0, vec![]);
                for i in first..first.checked_add(k)?.min(tx.inputs.len()) {
                    let a = at(amounts, i)?;
                    sum += a;
                    units += a / UNIT;
                    v.push((i, OObj::Stake(Js::receipt(stake(i)?.owner, d0.m, side, a, d0.round, d0.anchor))));
                }
                v.push((j, OObj::Stake(d0.deposited(side, sum, units, at(landed, j)?).ok()?)));
                Some(v)
            }
            _ => None,
        }
    };
    let mut v: Vec<(u32, OObj)> = shown.iter().enumerate().filter_map(|(j, (_, o))| made(j, o.as_ref()?)).flatten().map(|(k, o)| (k as u32, o)).collect();
    v.retain(|(k, o)| tx.outputs.get(*k as usize).is_some_and(|x| x.script_public_key == crate::tx::p2sh_spk(&o.redeem())));
    v
}

/// The records of the committee of id `id` that `tx` wrote again (a void beside one, or its copy: `KpfStruck.read` and
/// `copy`), each with its output.
pub fn records_again(tx: &Transaction, id: &[u8; 32]) -> Vec<(crate::hold::Struck, u32)> {
    let ours = under(tx, id);
    let mut v = vec![];
    for i in &tx.inputs {
        let Some(r) = crate::thin_read::pushes(&i.signature_script).and_then(|p| crate::hold::Struck::of_script(p.last()?)) else { continue };
        let spk = r.spk();
        for k in ours.iter().copied().filter(|k| tx.outputs[*k as usize].script_public_key == spk) {
            if !v.iter().any(|(_, x)| *x == k) {
                v.push((crate::hold::Struck { committee: *id, ..r }, k));
            }
        }
    }
    v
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
        let s = step(&b.sign(&ks).unwrap().tx, &id.as_bytes(), &[]).expect("a roll is read");
        assert_eq!((s.entry.as_str(), s.before, s.after, s.index), ("roll", c.s, r, 0));
        let (st, outs) = s.table.expect("its table");
        assert_eq!((st, outs.len()), (t, 4));
        assert_eq!(st.pay, payer);
        // A top-up by anyone: the weight it adds.
        let c2 = OLive { s: r, daa: 9_000, ..c };
        let (b, r2) = cb::top_up(&c2, 2, KAS, &[coin(2, payer)], &payer, crate::tx::MIN_FEE_RATE).unwrap();
        let tx = b.sign(&ks).unwrap().tx;
        let s = step(&tx, &id.as_bytes(), &[]).expect("a top-up is read");
        assert_eq!((s.entry.as_str(), s.after, s.after.members[2].weight), ("topUp", r2, 16 * KAS));
        assert!(s.after.changed() && s.table.is_none());
        // Another committee's id, or no committee spent: none.
        assert!(step(&tx, &[1; 32], &[]).is_none());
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
        let s = step(&b.sign(&ks).unwrap().tx, &id.as_bytes(), &[]).expect("the day committee's roll is read");
        assert_eq!((s.entry.as_str(), s.after, s.index), ("roll", r, 0));
        assert!(s.after.p.days());
        assert_eq!(s.table.expect("its table").0, t);
        assert_eq!(s.days, vec![(days[0], 5)], "its day table, naming the roller, after four epoch tables");
        let c2 = OLive { s: r, daa: 36_100, ..c };
        let (b, r2, _) = cb::join(&c2, 3, [9; 32], 10 * KAS, &[coin(2, payer)], &payer, crate::tx::MIN_FEE_RATE).unwrap();
        let s = step(&b.sign(&ks).unwrap().tx, &id.as_bytes(), &[]).expect("a join is read");
        assert_eq!((s.entry.as_str(), s.after), ("join", r2));
    }
}
