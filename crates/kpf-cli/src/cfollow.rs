//! A reader that follows the committee on chain (review IR13, IR13-2; docs/RESEARCH-COMMITTEE-ONCHAIN.md, "As built, the
//! corrections of review IR13"): the committee's newest output and the epoch tables its rolls wrote, found from the
//! chain, whatever files the reader was given. A top-up by anyone, a join, a leave, a forfeit, a charge or a roll by
//! another changes the committee's script and so its address; the files a member or a writer began with then name an
//! output that no longer stands. The reader follows the committee's id instead.
//!
//! Each round: the newest output known (kept in the reader's folder, `committee-ID16.json`; else the newest of the files
//! given: a committee's, or the roll an epoch table's file names) is listed at its address. Standing, nothing more is
//! read. Spent: the rolls of it are looked for at their addresses (a roll is the step of every epoch: its rolls by every
//! number of epochs up to the present's, the newest first), the roll found read from its transaction for the key its
//! tables name, where those tables may still serve; where none stands, the reader's log of the chain is read for the
//! committee's transactions (`committee_read::step`: the committee each spent, shown in its signature script, and the one
//! it wrote, replayed and held to its output's script), the newest taken. Every roll read gives its epoch tables. What
//! the node is asked, stated and bounded: one listing a round while nothing changes; after a change, listings of at most
//! `ROLLS_MAX` addresses each for at most `ROLLS_LOOKED` epochs, and the blocks of the transactions read; where those find
//! nothing, the bodies of the newest `SCAN_MAX` chain blocks of the log not read before (those after the last round the
//! output stood, where the log still holds that round).
//!
//! Live run W3: members were given a committee file 182 epochs older than the committee's newest roll. Its rolls were
//! looked for in the first 64 epochs alone, and every block of the log (1,766 chain blocks) was read for it instead: 27
//! minutes a round over a remote link, longer than the log keeps, so every round read them all again; a price disputed
//! meanwhile was never seen by any member, and no table was rolled.
//!
//! Live run 46: a loop followed the committee to its roll into a day's epoch, which landed after the loop's log was read
//! that round; its transaction was not read, the output then stood, and nothing more was read of it, so the tables it
//! wrote (the day table among them, named by the member that rolled) were never known, and the rolls the follow jumped
//! past were never read at all. Now a roll's transaction not read is kept in the record (`unread`) and read again each
//! round until it is, and from the newest roll found the steps between it and the output followed from are read back
//! along the committee's own inputs, each from the chain whatever the log holds (`posts::tx_since`: the chain read on
//! from the epoch of the committee it spent), `UNREAD_MAX` a round, `WALK_BACK_MAX` back at the most, while their tables
//! may serve. `follow_at` reads the log only where the newest output known no longer stands or something is unread: a
//! loop follows each round for one listing.

use std::path::{Path, PathBuf};

use kaspa_consensus_core::tx::{Transaction, TransactionOutpoint};
use kpf_protocol::committee::{Committee, EpochTable};
use kpf_protocol::committee_build::CObj;
use kpf_protocol::committee_read::{call, step, Step};
use kpf_protocol::error::{from_hex, to_hex};
use kpf_protocol::network::{p2sh_address, Network};
use kpf_protocol::oracle_build::OLive;
use serde_json::{json, Value};

use crate::cmds::R;
use crate::files::{read_json, write_json};
use crate::node::{Node, Transport};
use crate::posts::{body_at, Bodies, ChainLog};

/// The most rolls of the newest output looked for at their addresses in one listing.
const ROLLS_MAX: i64 = 256;
/// The most epochs back from the present's whose rolls of the newest output are looked for (a week of the testnet's
/// five-minute epochs): eight listings at the most.
const ROLLS_LOOKED: i64 = 2_048;
/// The most chain blocks of the log read for the committee in one round, the newest (at the testnet's ten blocks a
/// second, about fifteen seconds of its chain; a minute and a half over the slowest link live run W3 measured).
pub(crate) const SCAN_MAX: usize = 100;
/// How many chain blocks before the log's newest the reader marks read where the output stands (a transaction of those
/// last blocks may not be in the node's listing yet).
const STAND_MARGIN: usize = 8;
/// The most steps of the lineage followed in one round.
const STEPS_MAX: usize = 32;
/// The most transactions of the committee not read before that one round reads (live run 46).
const UNREAD_MAX: usize = 8;
/// The most steps back from the newest roll found that are read (live run 46: about ten rolls between a loop's
/// committee file and the committee's newest).
const WALK_BACK_MAX: usize = 64;
/// The most rounds a transaction of the committee is looked for before it is given up, said.
const UNREAD_TRIES: u64 = 32;

/// What the reader knows of a committee.
#[derive(Clone, Debug, Default)]
pub(crate) struct Followed {
    /// The newest output of the committee known, standing when last read.
    pub c: Option<OLive<Committee>>,
    /// The epoch tables of the rolls read (one output each), but those retired long since.
    pub tables: Vec<OLive<EpochTable>>,
    /// What the round says of it.
    pub said: Vec<String>,
    /// The newest output known was seen standing at the node this round: the committee is followed to the present. Not
    /// so, what is known may be stale (a roll, a join or a leave since, not followed), and nothing is built on it.
    pub standing: bool,
}

impl Followed {
    /// The member table of the committee followed, as a table of its present epoch that names no payee: no table that
    /// stands, but what a day table or an epoch table of the same members is looked for by where no roll of them was
    /// read (`ccmds::day_table_found` and `posts::table_for` try every member's key as the payee: live run 46).
    pub(crate) fn seed(&self) -> Option<OLive<EpochTable>> {
        let c = self.c.as_ref()?;
        let s = EpochTable { members: c.s.members, total: c.s.total(), from: c.s.from, until: c.s.from + c.s.p.epoch, quorum_bps: c.s.p.quorum_bps, spread_bps: c.s.p.spread_bps, pay: kpf_protocol::committee::NO_PAY };
        Some(OLive { s, value: 0, id: c.id, op: c.op, daa: c.daa })
    }
}

/// A step of the committee whose transaction was not read yet (live run 46), read again each round until it is, or until
/// its tables would serve no more.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Unread {
    txid: String,
    /// The DAA score its output was listed with; 0: not known, and the chain is read on from `from`.
    daa: u64,
    /// The DAA score it landed at or after: the epoch of the committee it spent, or of the roll it is.
    from: u64,
    /// Where a walk back along the committee's inputs ends: the transaction of the output it began at, and its epoch.
    stop: String,
    floor: i64,
    /// How many steps back from the newest roll found it is.
    depth: usize,
    /// Until when the tables it wrote may serve; dropped after.
    until: u64,
    /// The rounds it was looked for.
    tries: u64,
}

impl Unread {
    fn json(&self) -> Value {
        json!({ "txid": self.txid, "daa": self.daa, "from": self.from, "stop": self.stop, "floor": self.floor, "depth": self.depth, "until": self.until, "tries": self.tries })
    }
    fn of(v: &Value) -> Option<Unread> {
        let n = |k: &str| v.get(k).and_then(Value::as_u64);
        Some(Unread { txid: v.get("txid")?.as_str()?.to_string(), daa: n("daa")?, from: n("from")?, stop: v.get("stop")?.as_str()?.to_string(), floor: v.get("floor")?.as_i64()?, depth: n("depth")? as usize, until: n("until")?, tries: n("tries").unwrap_or(0) })
    }
}

/// Until when the tables a step that wrote the committee `c` may serve a reader: its epoch tables' window and their
/// retire; a day table's life past its epoch for a committee that writes them.
fn serves_until(c: &Committee) -> u64 {
    let e = c.p.epoch;
    let life = if c.p.writes_days() { kpf_protocol::options::DAY_TABLE_LIFE + e } else { 2 * e };
    (c.from + e + life).max(0) as u64
}

pub(crate) fn path_of(dir: &Path, id: &[u8; 32]) -> PathBuf {
    dir.join(format!("committee-{}.json", &to_hex(id)[..16]))
}

fn live_json<T>(o: &OLive<T>, redeem: Vec<u8>) -> Value {
    json!({ "redeem": to_hex(&redeem), "txid": o.op.transaction_id.to_string(), "index": o.op.index, "value": o.value, "daa": o.daa })
}

fn live_from(v: &Value) -> Option<(CObj, TransactionOutpoint, u64, u64)> {
    let o = CObj::decode(&from_hex(v.get("redeem")?.as_str()?).ok()?).ok()?;
    let txid = kpf_protocol::error::hex32(v.get("txid")?.as_str()?).ok()?;
    Some((o, TransactionOutpoint { transaction_id: kaspa_consensus_core::tx::TransactionId::from_bytes(txid), index: v.get("index")?.as_u64()? as u32 }, v.get("value")?.as_u64()?, v.get("daa")?.as_u64()?))
}

fn load(dir: &Path, id: &[u8; 32]) -> (Followed, Option<String>, Vec<Unread>) {
    let mut f = Followed::default();
    let Ok(v) = read_json(&path_of(dir, id).display().to_string()) else { return (f, None, vec![]) };
    let h = kaspa_consensus_core::Hash::from_bytes(*id);
    if let Some((CObj::Committee(c), op, value, daa)) = v.get("committee").and_then(live_from) {
        f.c = Some(OLive { s: c, value, id: Some(h), op, daa });
    }
    for t in v.get("tables").and_then(Value::as_array).into_iter().flatten() {
        if let Some((CObj::EpochTable(s), op, value, daa)) = live_from(t) {
            f.tables.push(OLive { s, value, id: Some(h), op, daa });
        }
    }
    let unread = v.get("unread").and_then(Value::as_array).into_iter().flatten().filter_map(Unread::of).collect();
    (f, v.get("scanned").and_then(Value::as_str).map(str::to_owned), unread)
}

fn save(dir: &Path, id: &[u8; 32], f: &Followed, scanned: Option<&str>, unread: &[Unread]) {
    let v = json!({
        "format": "kpf-committee-follow/1",
        "committeeId": to_hex(id),
        "committee": f.c.as_ref().map(|c| live_json(c, CObj::Committee(c.s).redeem())),
        "tables": f.tables.iter().map(|t| live_json(t, CObj::EpochTable(t.s).redeem())).collect::<Vec<_>>(),
        "scanned": scanned,
        "unread": unread.iter().map(Unread::json).collect::<Vec<_>>(),
    });
    let _ = write_json(&path_of(dir, id), &v);
}

/// Whether `c` stands at the node (its address lists its outpoint).
fn stands<T: Transport>(n: &mut Node<T>, c: &OLive<Committee>, net: Network) -> R<bool> {
    let at = p2sh_address(&CObj::Committee(c.s).redeem(), net);
    Ok(n.utxos(&[at])?.iter().any(|u| u.op == c.op))
}

/// The tables a roll step wrote, as outputs of its transaction landed at `daa`.
fn tables_of(s: &Step, tx: &Transaction, id: &[u8; 32], daa: u64) -> Vec<OLive<EpochTable>> {
    let h = kaspa_consensus_core::Hash::from_bytes(*id);
    s.table.iter().flat_map(|(t, outs)| outs.first().map(|&k| OLive { s: *t, value: tx.outputs[k as usize].value, id: Some(h), op: TransactionOutpoint { transaction_id: tx.id(), index: k }, daa })).collect()
}

/// Whether the tables of the window of `t` are still kept at `now` (those retired long since are forgotten, and the
/// transaction that wrote them is not looked for).
fn kept(t: &EpochTable, now: u64) -> bool {
    t.retire_from() + t.until - t.from > now as i64
}

/// The newest roll of the committee `k` that stands at the node, with the table it wrote (no payee named) and its output:
/// its rolls by every number of epochs up to the present's looked for at their addresses (a roll is the step of every
/// epoch, and a roller of each epoch spends the roll before: only the newest stands, at the address of `k` rolled by all
/// those epochs at once), the newest epochs first, `ROLLS_MAX` addresses a listing, at most `ROLLS_LOOKED` epochs. `None`:
/// none stands.
pub(crate) fn roll_standing<T: Transport>(n: &mut Node<T>, k: &Committee, id: &[u8; 32], now: u64, net: Network) -> R<Option<(Committee, EpochTable, crate::files::ListedUtxo)>> {
    let most = k.roll_steps(now as i64).unwrap_or(0);
    let least = (most - ROLLS_LOOKED + 1).max(1);
    let mut hi = most;
    while hi >= least {
        let lo = (hi - ROLLS_MAX + 1).max(least);
        let rolled: Vec<(Committee, EpochTable, String, kaspa_consensus_core::tx::ScriptPublicKey)> = (lo..=hi)
            .rev()
            .filter_map(|m| k.roll(m, k.from + m * k.p.epoch, i64::MAX).ok())
            .map(|(r, t)| {
                let o = CObj::Committee(r);
                (r, t, p2sh_address(&o.redeem(), net), o.spk())
            })
            .collect();
        if !rolled.is_empty() {
            let addrs: Vec<String> = rolled.iter().map(|(_, _, a, _)| a.clone()).collect();
            let found = n.utxos(&addrs)?;
            let best = found.iter().filter(|u| u.covenant_id.map(|h| h.as_bytes()) == Some(*id)).filter_map(|u| rolled.iter().find(|(_, _, _, s)| u.spk.as_ref() == Some(s)).map(|(r, t, _, _)| (*r, *t, u.clone()))).max_by_key(|(r, _, u)| (r.from, u.daa));
            if best.is_some() {
                return Ok(best);
            }
        }
        hi = lo - 1;
    }
    Ok(None)
}

fn learn(f: &mut Followed, more: Vec<OLive<EpochTable>>) {
    for t in more {
        if !f.tables.iter().any(|x| x.s == t.s) {
            f.tables.push(t);
        }
    }
}

/// What the committee's transaction `tx`, landed at `daa`, teaches (live run 46): the tables it wrote, learned; and the
/// step before it, where it is not the one a walk back ends at (`stop`, of the epoch `floor`), `WALK_BACK_MAX` back at the
/// most, and its tables may still serve, put to be read (its transaction is the one the committee's input of `tx`
/// spends, and it landed at or after the epoch of the committee `tx` spent).
#[allow(clippy::too_many_arguments)]
fn read_step(f: &mut Followed, unread: &mut Vec<Unread>, tx: &Transaction, daa: u64, id: &[u8; 32], stop: &str, floor: i64, depth: usize, now: u64) {
    let Some(s) = step(tx, id) else { return };
    learn(f, tables_of(&s, tx, id, daa));
    let Some(prev) = tx.inputs.iter().find(|i| call(&i.signature_script).is_some()).map(|i| i.previous_outpoint) else { return };
    let txid = prev.transaction_id.to_string();
    let until = serves_until(&s.before);
    if txid == stop || s.before.from < floor || depth >= WALK_BACK_MAX || until <= now || unread.iter().any(|u| u.txid == txid) {
        return;
    }
    unread.push(Unread { txid, daa: 0, from: s.before.from.max(0) as u64, stop: stop.to_string(), floor, depth: depth + 1, until, tries: 0 });
}

/// The committee's transactions not read before (`unread`), read from the chain, `UNREAD_MAX` this round; what each
/// teaches learned (`read_step`, which may put the step before it to be read, read in the same round where the bound
/// allows). One not found is looked for again next round, `UNREAD_TRIES` rounds at the most, then given up, said.
fn read_unread<T: Transport>(n: &mut Node<T>, log: &ChainLog, id: &[u8; 32], f: &mut Followed, unread: &mut Vec<Unread>, now: u64, c: &mut Bodies) {
    unread.retain(|u| u.until > now);
    let (mut i, mut read) = (0, 0);
    while i < unread.len() && read < UNREAD_MAX {
        read += 1;
        let u = unread[i].clone();
        // (By the DAA score it was listed with where known; else, or not found there, the chain read on from its epoch.)
        let got = match if u.daa > 0 { body_at(n, log, &u.txid, Some(u.daa), c) } else { Ok(None) } {
            Ok(None) => crate::posts::tx_since(n, &u.txid, u.from, c),
            got => got,
        };
        match got {
            Ok(Some((tx, daa))) => {
                unread.remove(i);
                read_step(f, unread, &tx, daa, id, &u.stop, u.floor, u.depth, now);
            }
            other => {
                let why = match other {
                    Err(x) => x,
                    _ => format!("not found on the chain the node answers from DAA {}", u.from),
                };
                let short = &u.txid[..16.min(u.txid.len())];
                unread[i].tries += 1;
                if unread[i].tries >= UNREAD_TRIES {
                    f.said.push(format!("the committee's transaction {short} was looked for {UNREAD_TRIES} rounds and not read ({why}): given up; the tables it wrote are not known here"));
                    unread.remove(i);
                } else {
                    f.said.push(format!("the committee's transaction {short} was not read this round ({why}): its tables are not known yet; read again next round"));
                    i += 1;
                }
            }
        }
    }
}

/// The committee of id `id` followed on chain to its newest output, from the reader's own record in `dir`, the committee
/// files `anchors` and the epoch tables `given` (an epoch table's file names its roll, which shows the committee it
/// spent), as `now` stands. Never an error: what it could not read is said in `said`, and what it knows is returned.
#[allow(clippy::too_many_arguments)]
pub(crate) fn follow<T: Transport>(n: &mut Node<T>, log: &ChainLog, net: Network, dir: &Path, id: &[u8; 32], anchors: &[OLive<Committee>], given: &[OLive<EpochTable>], now: u64) -> Followed {
    let (mut f, mut scanned, mut unread) = load(dir, id);
    let kept_op = f.c.as_ref().map(|c| c.op);
    let mut c = Bodies::default();
    // (The newest output known: the record's, a file's, or the committee a given table's roll wrote. A table long
    // retired is not looked for, and one whose file holds no DAA only in the log: a walk back to an unknown DAA reads
    // the chain from its start.)
    let mut known: Vec<OLive<Committee>> = f.c.iter().cloned().chain(anchors.iter().filter(|a| a.id.map(|h| h.as_bytes()) == Some(*id)).cloned()).collect();
    for t in given.iter().filter(|t| t.id.map(|h| h.as_bytes()) == Some(*id) && kept(&t.s, now)) {
        if let Ok(Some((tx, daa))) = body_at(n, log, &t.op.transaction_id.to_string(), (t.daa > 0).then_some(t.daa), &mut c) {
            if let Some(s) = step(&tx, id) {
                learn(&mut f, tables_of(&s, &tx, id, daa));
                known.push(OLive { s: s.after, value: s.value, id: t.id, op: TransactionOutpoint { transaction_id: tx.id(), index: s.index }, daa });
            }
        }
    }
    known.sort_by_key(|k| (k.s.from, k.daa));
    let mut cur = known.pop();
    let first = cur.as_ref().map(|c| c.op);
    let mut steps = 0;
    while steps < STEPS_MAX {
        steps += 1;
        let Some(k) = cur.clone() else { break };
        match stands(n, &k, net) {
            Ok(true) => {
                // (Standing: a change of it is newer than the log's last blocks, which a later round need not read for it.)
                scanned = log.behind(STAND_MARGIN).or(scanned);
                f.standing = true;
                break;
            }
            Ok(false) => {}
            Err(x) => {
                f.said.push(format!("the committee's output was not listed: {x}"));
                break;
            }
        }
        // (Spent. The rolls of it, at their addresses: the step of every epoch.)
        match roll_standing(n, &k.s, id, now, net) {
            Ok(Some((r, t, u))) => {
                // (Its tables name the key the roller chose: read from the roll's own transaction, where they may still
                // serve, and the steps between it and the output followed from read back along the committee's inputs.
                // Live run 46: a roll not read, its output then standing, was never read again; it is kept to read.)
                let stop = k.op.transaction_id.to_string();
                let until = serves_until(&r);
                if kept(&t, now) || until > now {
                    let txid = u.op.transaction_id.to_string();
                    match body_at(n, log, &txid, (u.daa > 0).then_some(u.daa), &mut c) {
                        Ok(Some((tx, daa))) => read_step(&mut f, &mut unread, &tx, daa, id, &stop, k.s.from, 0, now),
                        got => {
                            let why = match got {
                                Err(x) => x,
                                _ => format!("not at the chain block of its DAA score {}, nor in this reader's log", u.daa),
                            };
                            f.said.push(format!("the roll of the committee to DAA {} was not read this round (its transaction {}: {why}): its tables are not known yet; read again next round", r.from, &txid[..16]));
                            if !unread.iter().any(|x| x.txid == txid) {
                                unread.push(Unread { txid, daa: u.daa, from: r.from.max(0) as u64, stop, floor: k.s.from, depth: 0, until, tries: 0 });
                            }
                        }
                    }
                }
                if r.from - k.s.from > k.s.p.epoch {
                    f.said.push(format!("the committee's output {}:{} was spent; followed on chain by its id to its roll to DAA {} ({}:{}), found at that roll's address", &k.op.transaction_id.to_string()[..16], k.op.index, r.from, &u.op.transaction_id.to_string()[..16], u.op.index));
                }
                cur = Some(OLive { s: r, value: u.amount, id: k.id, op: u.op, daa: u.daa });
                continue;
            }
            Ok(None) => {}
            Err(x) => {
                f.said.push(format!("the rolls of the committee were not listed: {x}"));
                break;
            }
        }
        // (Another step: the newest transaction of the committee in the blocks of the log not read before.)
        let (next, last) = scan(n, log, id, scanned.as_deref(), &mut f, &mut c);
        scanned = last.or(scanned);
        match next {
            Some(next) if next.op != k.op => {
                f.said.push(format!("the committee's output {}:{} was spent; followed on chain by its id to {}:{} (the step `{}` read from the chain)", &k.op.transaction_id.to_string()[..16], k.op.index, &next.op.transaction_id.to_string()[..16], next.op.index, next.entry));
                // (The steps between, older than the log's blocks read, read back along the committee's inputs.)
                read_step(&mut f, &mut unread, &next.tx, next.daa, id, &k.op.transaction_id.to_string(), k.s.from, 0, now);
                cur =Some(OLive { s: next.s, value: next.value, id: k.id, op: next.op, daa: next.daa });
            }
            _ => {
                f.said.push(format!("the committee's output {}:{} was spent, no roll of it stands, and the blocks of this reader's log read show no transaction that spent it: it is not followed this round (a change older than the log is followed from the committee's newest file, --committee FILE)", &k.op.transaction_id.to_string()[..16], k.op.index));
                break;
            }
        }
    }
    if cur.is_none() {
        // (Nothing given and nothing kept: the blocks of the log not read before are read for the committee, once each.)
        let (next, last) = scan(n, log, id, scanned.as_deref(), &mut f, &mut c);
        scanned = last.or(scanned);
        cur = next.map(|next| OLive { s: next.s, value: next.value, id: Some(kaspa_consensus_core::Hash::from_bytes(*id)), op: next.op, daa: next.daa });
    }
    // (An output taken from a file and standing, whose own transaction this reader never read: its tables, where it was
    // a roll, are read from it; nothing back of it.)
    if let Some(k) = cur.as_ref().filter(|k| f.standing && Some(k.op) == first && kept_op != Some(k.op)) {
        let txid = k.op.transaction_id.to_string();
        let until = serves_until(&k.s);
        if until > now && !unread.iter().any(|x| x.txid == txid) {
            unread.push(Unread { txid: txid.clone(), daa: k.daa, from: k.s.from.max(0) as u64, stop: txid, floor: k.s.from, depth: WALK_BACK_MAX, until, tries: 0 });
        }
    }
    read_unread(n, log, id, &mut f, &mut unread, now, &mut c);
    f.c = cur;
    // (A table long retired is forgotten.)
    f.tables.retain(|t| kept(&t.s, now));
    save(dir, id, &f, scanned.as_deref(), &unread);
    f
}

/// `follow` for a reader that follows each round (a loop: live run 46): where the newest output the record keeps is the
/// newest known (no file given names a later one), nothing of the committee is left unread and it stands at the node,
/// the record is the committee as it stands, at one listing and no reading of the chain; else the log of `log_path` read
/// (`ChainLog::at`) and the committee followed. Never an error.
#[allow(clippy::too_many_arguments)]
pub(crate) fn follow_at<T: Transport>(n: &mut Node<T>, log_path: &Path, net: Network, dir: &Path, id: &[u8; 32], anchors: &[OLive<Committee>], given: &[OLive<EpochTable>], now: u64) -> Followed {
    let (mut f, _, unread) = load(dir, id);
    if let Some(k) = f.c.clone() {
        let ours = |x: &Option<kaspa_consensus_core::Hash>| x.map(|h| h.as_bytes()) == Some(*id);
        let later = anchors.iter().any(|a| ours(&a.id) && (a.s.from, a.daa) > (k.s.from, k.daa)) || given.iter().any(|t| ours(&t.id) && t.s.until > k.s.from + k.s.p.epoch);
        if !later && unread.is_empty() {
            match stands(n, &k, net) {
                Ok(true) => {
                    f.standing = true;
                    f.tables.retain(|t| kept(&t.s, now));
                    return f;
                }
                Ok(false) => {}
                Err(x) => {
                    f.said.push(format!("the committee's output was not listed: {x}"));
                    return f;
                }
            }
        }
    }
    match ChainLog::at(log_path, n, now) {
        Ok(log) => follow(n, &log, net, dir, id, anchors, given, now),
        Err(x) => {
            f.said.push(format!("the committee is not followed this round: the chain's ids from the log were not read: {x}"));
            f.standing = false;
            f
        }
    }
}

/// The newest step of the committee read from the chain.
struct Newest {
    s: Committee,
    op: TransactionOutpoint,
    value: u64,
    daa: u64,
    entry: String,
    /// Its transaction, read back along the committee's inputs to what was followed (live run 46).
    tx: Transaction,
}

/// The newest step of the committee among the transactions of the newest `SCAN_MAX` chain blocks of the log after
/// `after` (of all of them where it is not among them), and the newest block read (none: none to read); those older
/// left unread are said in `f`. Every roll read gives its tables to `f`.
fn scan<T: Transport>(n: &mut Node<T>, log: &ChainLog, id: &[u8; 32], after: Option<&str>, f: &mut Followed, c: &mut Bodies) -> (Option<Newest>, Option<String>) {
    let all = log.blocks_after(after);
    let last = all.last().cloned();
    // (Live run W3: every block of the log was read, 27 minutes a round over a remote link.)
    let skipped = all.len().saturating_sub(SCAN_MAX);
    if skipped > 0 {
        f.said.push(format!("{skipped} chain block(s) of this reader's log, older than the newest {SCAN_MAX} not read before, were not read for the committee (at most {SCAN_MAX} a round)"));
    }
    let mut newest: Option<Newest> = None;
    let map = log.map();
    for h in &all[skipped..] {
        let Ok(txs) = crate::posts::block_txs(n, h, c) else { continue };
        for (tx, daa) in txs {
            // (A transaction this chain block accepted, of the committee's id.)
            if map.get(&tx.id().to_string()) != Some(h) || !tx.outputs.iter().any(|o| o.covenant.is_some_and(|b| b.covenant_id.as_bytes() == *id)) {
                continue;
            }
            let Some(s) = step(&tx, id) else { continue };
            learn(f, tables_of(&s, &tx, id, daa));
            newest = Some(Newest { s: s.after, op: TransactionOutpoint { transaction_id: tx.id(), index: s.index }, value: s.value, daa, entry: s.entry.clone(), tx: tx.clone() });
        }
    }
    (newest, last)
}
