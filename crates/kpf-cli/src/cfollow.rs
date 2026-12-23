//! A reader that follows the committee on chain (review IR13, IR13-2; docs/RESEARCH-COMMITTEE-ONCHAIN.md, "As built, the
//! corrections of review IR13"): the committee's newest output and the epoch tables its rolls wrote, found from the
//! chain, whatever files the reader was given. A top-up by anyone, a join, a leave, a forfeit, a charge or a roll by
//! another changes the committee's script and so its address; the files a member or a writer began with then name an
//! output that no longer stands. The reader follows the committee's id instead.
//!
//! Through the node's covenant index (rusty-kaspa v2.3.0; decision 135): every output of the committee stands under its
//! id, the committee itself, its tables and the notes written from them. Each round where the newest output known does
//! not stand at its address, or something is unread: one listing of the outputs under the id (`Node::under`), and each
//! transaction that wrote one of them and that the reader did not read before asked by the output's landing
//! (`Node::accepted_at`, `STEPS_MAX` a round, the newest first): a step of the committee (`committee_read::step`: the
//! committee it spent, shown in its signature script, and the one it wrote, replayed and held to its output's script)
//! gives the tables it wrote, and the committee it wrote is the newest where it stands. From a roll read the steps before
//! it are read back along the committee's own inputs, each by the landing its input shows, `UNREAD_MAX` a round,
//! `WALK_BACK_MAX` back at the most, while their tables may serve (live run 46: the rolls the follow jumped past were
//! never read). What the node is asked: one listing at the committee's address a round while the newest output known
//! stands (`follow_at`); after a change, one listing under the id and a transaction for each output not read before.
//!
//! Live run W3 (members given a committee file 182 epochs old read every block of their log for it, 27 minutes a round)
//! and live run 46 (a roll landed after the loop's log was read, and its tables were never known) read a log of the
//! chain; no log is kept now.
//!
//! Of a committee of the struck family (docs/DESIGN-PQ.md 3.7, decision 339) the exits and the records that stand under
//! the id are known the same way, whoever wrote them: a liar that left, was outbid, forfeited itself or was slashed is
//! charged and settled in its exit, and a statement is voided beside a record another's slash wrote. So are its charges,
//! told by the seal that stands under the id while one is open, whoever filed it (decision 347 of
//! docs/DESIGN-STAKE-CAP.md), and the day tables of every roll read, kept until each is retired (`days_due`, decision
//! 345).

use std::path::{Path, PathBuf};

use kaspa_consensus_core::tx::{Transaction, TransactionId, TransactionOutpoint};
use kpf_protocol::committee::{Charge, Committee, DayTable, EpochTable, Exit, Seal};
use kpf_protocol::committee_build::CObj;
use kpf_protocol::committee_read::{call, exit_step, records_again, step, Filed, Step};
use kpf_protocol::error::{from_hex, to_hex};
use kpf_protocol::hold::Struck;
use kpf_protocol::network::{p2sh_address, Network};
use kpf_protocol::oracle_build::OLive;
use serde_json::{json, Value};

use crate::cmds::R;
use crate::files::{read_json, write_json};
use crate::node::{Node, Transport};
use crate::posts::tx_at;

/// The most rolls of the newest output looked for at their addresses in one listing (`roll_standing`).
const ROLLS_MAX: i64 = 256;
/// The most epochs back from the present's whose rolls of the newest output are looked for (a week of the testnet's
/// five-minute epochs): eight listings at the most.
const ROLLS_LOOKED: i64 = 2_048;
/// The most transactions of outputs under the id read in one round.
const STEPS_MAX: usize = 32;
/// The most transactions of the committee not read before that one round reads (live run 46).
const UNREAD_MAX: usize = 8;
/// The most steps back from the newest roll found that are read (live run 46: about ten rolls between a loop's
/// committee file and the committee's newest).
const WALK_BACK_MAX: usize = 64;
/// The most rounds a transaction of the committee is looked for before it is given up, said.
const UNREAD_TRIES: u64 = 32;
/// The most transaction ids the record keeps as read.
const READ_KEPT: usize = 4_096;
/// The most ids of charges the record keeps as landed (`Followed::landed`).
const LANDED_KEPT: usize = 1_024;
/// The record's form. A record of another form is read, and every output that stands is read from the chain again.
const FORMAT: &str = "kpf-committee-follow/3";

/// A charge of the struck family that is open: as it was filed (its output then), and its seal, which stands under the
/// committee's id until the charge is settled.
#[derive(Clone, Debug)]
pub(crate) struct OpenCharge {
    pub ch: OLive<Charge>,
    pub seal: OLive<Seal>,
}

/// What the reader knows of a committee.
#[derive(Clone, Debug, Default)]
pub(crate) struct Followed {
    /// The newest output of the committee known, standing when last read.
    pub c: Option<OLive<Committee>>,
    /// The epoch tables of the rolls read (one output each), but those retired long since.
    pub tables: Vec<OLive<EpochTable>>,
    /// The exits and the records of the struck family that stood under its id at the last full follow (`follow`).
    pub exits: Vec<OLive<Exit>>,
    pub records: Vec<OLive<Struck>>,
    /// The charges of the struck family whose seal stood at the last full follow.
    pub charges: Vec<OpenCharge>,
    /// The ids of the charges read as landed, open or settled since.
    pub landed: Vec<String>,
    /// The day tables of the rolls read that are not known to be retired (`days_due`).
    pub days: Vec<DayTable>,
    /// What the round says of it.
    pub said: Vec<String>,
    /// The newest output known was seen standing at the node this round: the committee is followed to the present. Not
    /// so, what is known may be stale (a roll, a join or a leave since, not followed), and nothing is built on it.
    pub standing: bool,
}

impl Followed {
    /// Whether the key `key` holds no member and its exits known of the struck family hold what no forfeit takes (1 KAS
    /// each: decision 338 of docs/DESIGN-PQ.md).
    pub(crate) fn nothing_to_forfeit(&self, key: &[u8; 32]) -> bool {
        let mut mine = self.exits.iter().filter(|x| x.s.key == *key).peekable();
        self.c.as_ref().is_some_and(|c| !c.s.members.iter().any(|m| m.taken() && m.key == *key)) && mine.peek().is_some() && mine.all(|x| x.s.forfeit().is_err())
    }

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
    /// Its landing, as the input that spent its output shows it.
    daa: u64,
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
        json!({ "txid": self.txid, "daa": self.daa, "stop": self.stop, "floor": self.floor, "depth": self.depth, "until": self.until, "tries": self.tries })
    }
    fn of(v: &Value) -> Option<Unread> {
        let n = |k: &str| v.get(k).and_then(Value::as_u64);
        Some(Unread { txid: v.get("txid")?.as_str()?.to_string(), daa: n("daa")?, stop: v.get("stop")?.as_str()?.to_string(), floor: v.get("floor")?.as_i64()?, depth: n("depth")? as usize, until: n("until")?, tries: n("tries").unwrap_or(0) })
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
    Some((o, TransactionOutpoint { transaction_id: TransactionId::from_bytes(txid), index: v.get("index")?.as_u64()? as u32 }, v.get("value")?.as_u64()?, v.get("daa")?.as_u64()?))
}

/// The reader's record: what it knows, the transactions under the id it read, and those it has yet to read.
fn load(dir: &Path, id: &[u8; 32]) -> (Followed, Vec<String>, Vec<Unread>) {
    let mut f = Followed::default();
    let Ok(v) = read_json(&path_of(dir, id).display().to_string()) else { return (f, vec![], vec![]) };
    let h = kaspa_consensus_core::Hash::from_bytes(*id);
    if let Some((CObj::Committee(c), op, value, daa)) = v.get("committee").and_then(live_from) {
        f.c = Some(OLive { s: c, value, id: Some(h), op, daa });
    }
    for t in v.get("tables").and_then(Value::as_array).into_iter().flatten() {
        if let Some((CObj::EpochTable(s), op, value, daa)) = live_from(t) {
            f.tables.push(OLive { s, value, id: Some(h), op, daa });
        }
    }
    for x in v.get("exits").and_then(Value::as_array).into_iter().flatten() {
        if let Some((CObj::Exit(s), op, value, daa)) = live_from(x) {
            f.exits.push(OLive { s, value, id: Some(h), op, daa });
        }
    }
    for x in v.get("records").and_then(Value::as_array).into_iter().flatten() {
        if let Some((CObj::Struck(s), op, value, daa)) = live_from(x) {
            f.records.push(OLive { s: Struck { committee: *id, ..s }, value, id: Some(h), op, daa });
        }
    }
    for x in v.get("charges").and_then(Value::as_array).into_iter().flatten() {
        if let (Some((CObj::Charge(c), op, value, daa)), Some((CObj::Seal(s), sop, sv, sd))) = (x.get("charge").and_then(live_from), x.get("seal").and_then(live_from)) {
            f.charges.push(OpenCharge { ch: OLive { s: c, value, id: Some(kaspa_consensus_core::Hash::from_bytes(s.charge)), op, daa }, seal: OLive { s, value: sv, id: Some(h), op: sop, daa: sd } });
        }
    }
    let strings = |k: &str| -> Vec<String> { v.get(k).and_then(Value::as_array).into_iter().flatten().filter_map(|x| x.as_str().map(String::from)).collect() };
    f.landed = strings("landed");
    f.days = strings("days").iter().filter_map(|h| CObj::decode(&from_hex(h).ok()?).ok()).filter_map(|o| if let CObj::DayTable(d) = o { Some(d) } else { None }).collect();
    let read = if v.get("format").and_then(Value::as_str) == Some(FORMAT) { strings("read") } else { vec![] };
    let unread = v.get("unread").and_then(Value::as_array).into_iter().flatten().filter_map(Unread::of).collect();
    (f, read, unread)
}

fn save(dir: &Path, id: &[u8; 32], f: &Followed, read: &[String], unread: &[Unread]) {
    let keep = read.len().saturating_sub(READ_KEPT);
    let v = json!({
        "format": FORMAT,
        "committeeId": to_hex(id),
        "committee": f.c.as_ref().map(|c| live_json(c, CObj::Committee(c.s).redeem())),
        "tables": f.tables.iter().map(|t| live_json(t, CObj::EpochTable(t.s).redeem())).collect::<Vec<_>>(),
        "exits": f.exits.iter().map(|x| live_json(x, CObj::Exit(x.s).redeem())).collect::<Vec<_>>(),
        "records": f.records.iter().map(|x| live_json(x, x.s.script())).collect::<Vec<_>>(),
        "charges": f.charges.iter().map(|x| json!({ "charge": live_json(&x.ch, CObj::Charge(x.ch.s).redeem()), "seal": live_json(&x.seal, CObj::Seal(x.seal.s).redeem()) })).collect::<Vec<_>>(),
        "landed": f.landed[f.landed.len().saturating_sub(LANDED_KEPT)..],
        "days": f.days.iter().map(|d| to_hex(&CObj::DayTable(*d).redeem())).collect::<Vec<_>>(),
        "read": read[keep..],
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

/// The exits, the records and the charges of the id `id` that `tx`, landed at `daa`, wrote: the committee's step `s` where
/// it took one, an exit's, or a record written again. Whether each stands is the listing's to say.
fn learn_stakes(f: &mut Followed, s: Option<&Step>, tx: &Transaction, id: &[u8; 32], daa: u64) {
    let h = kaspa_consensus_core::Hash::from_bytes(*id);
    let at = |k: u32| (tx.outputs[k as usize].value, TransactionOutpoint { transaction_id: tx.id(), index: k });
    let x = if s.is_none() { exit_step(tx, id) } else { None };
    if let Some(Filed { charge, at: k, seal, seal_at }) = s.and_then(|s| s.filed).or(x.as_ref().and_then(|x| x.filed)) {
        let cid = to_hex(&seal.charge);
        if !f.landed.contains(&cid) {
            let ((value, op), (sv, sop)) = (at(k), at(seal_at));
            f.charges.push(OpenCharge { ch: OLive { s: charge, value, id: Some(kaspa_consensus_core::Hash::from_bytes(seal.charge)), op, daa }, seal: OLive { s: seal, value: sv, id: Some(h), op: sop, daa } });
            f.landed.push(cid);
        }
    }
    for (d, _) in s.map(|s| s.days.as_slice()).unwrap_or(&[]) {
        if !f.days.contains(d) {
            f.days.push(*d);
        }
    }
    for (e, k) in s.and_then(|s| s.exit).into_iter().chain(x.as_ref().and_then(|x| x.after)).filter(|(e, _)| e.charge.struck) {
        let (value, op) = at(k);
        if !f.exits.iter().any(|y| y.op == op) {
            f.exits.push(OLive { s: e, value, id: Some(h), op, daa });
        }
    }
    for (r, k) in s.and_then(|s| s.record).into_iter().chain(x.and_then(|x| x.record)).chain(records_again(tx, id)) {
        let (value, op) = at(k);
        if !f.records.iter().any(|y| y.op == op) {
            f.records.push(OLive { s: r, value, id: Some(h), op, daa });
        }
    }
}

/// What the committee's transaction `tx`, landed at `daa`, its inputs landed at `landed`, teaches (live run 46): the
/// tables it wrote, learned; and the step before it, where it is not the one a walk back ends at (`stop`, of the epoch
/// `floor`), `WALK_BACK_MAX` back at the most, and its tables may still serve, put to be read by the landing the
/// committee's input of `tx` shows. The step it read, where it is one.
#[allow(clippy::too_many_arguments)]
fn read_step(f: &mut Followed, unread: &mut Vec<Unread>, tx: &Transaction, daa: u64, landed: &[Option<u64>], id: &[u8; 32], stop: &str, floor: i64, depth: usize, now: u64) -> Option<Step> {
    let s = step(tx, id, landed);
    learn_stakes(f, s.as_ref(), tx, id, daa);
    let s = s?;
    learn(f, tables_of(&s, tx, id, daa));
    let Some((j, prev)) = tx.inputs.iter().enumerate().find(|(_, i)| call(&i.signature_script).is_some()).map(|(j, i)| (j, i.previous_outpoint)) else { return Some(s) };
    let txid = prev.transaction_id.to_string();
    let until = serves_until(&s.before);
    if txid == stop || s.before.from < floor || depth >= WALK_BACK_MAX || until <= now || unread.iter().any(|u| u.txid == txid) {
        return Some(s);
    }
    match landed.get(j).copied().flatten() {
        Some(at) => unread.push(Unread { txid, daa: at, stop: stop.to_string(), floor, depth: depth + 1, until, tries: 0 }),
        None => f.said.push(format!("the step of the committee before {} is not read: the node does not say where it landed", &tx.id().to_string()[..16])),
    }
    Some(s)
}

/// The committee's transactions not read before (`unread`), each asked by its landing, `UNREAD_MAX` this round; what
/// each teaches learned (`read_step`, which may put the step before it to be read, read in the same round where the
/// bound allows). One not given is looked for again next round, `UNREAD_TRIES` rounds at the most, then given up, said.
fn read_unread<T: Transport>(n: &mut Node<T>, id: &[u8; 32], f: &mut Followed, unread: &mut Vec<Unread>, now: u64) {
    unread.retain(|u| u.until > now);
    let (mut i, mut read) = (0, 0);
    while i < unread.len() && read < UNREAD_MAX {
        read += 1;
        let u = unread[i].clone();
        match tx_at(n, &u.txid, u.daa) {
            Ok(Some((tx, daa, landed))) => {
                unread.remove(i);
                read_step(f, unread, &tx, daa, &landed, id, &u.stop, u.floor, u.depth, now);
            }
            other => {
                let why = match other {
                    Err(x) => x,
                    _ => format!("not given by the node at its landing, DAA {}", u.daa),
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
/// spent), as `now` stands: the outputs under its id listed once, and the transactions that wrote them read (the
/// module's documentation). Never an error: what it could not read is said in `said`, and what it knows is returned.
#[allow(clippy::too_many_arguments)]
pub(crate) fn follow<T: Transport>(n: &mut Node<T>, _net: Network, dir: &Path, id: &[u8; 32], anchors: &[OLive<Committee>], given: &[OLive<EpochTable>], now: u64) -> Followed {
    let (mut f, mut read, mut unread) = load(dir, id);
    let listed = match n.under(&[*id], &[], None) {
        Ok(l) => l,
        Err(x) => {
            f.said.push(format!("the outputs under the committee's id were not listed: {x}"));
            f.standing = false;
            return f;
        }
    };
    let stands_now = |op: &TransactionOutpoint| listed.iter().any(|u| u.op == *op);
    let ours = |x: &Option<kaspa_consensus_core::Hash>| x.map(|h| h.as_bytes()) == Some(*id);
    // (The outputs known: the record's, a file's, or the committee a given table's roll wrote, read by its landing. A
    // table long retired is not looked for.)
    let mut known: Vec<OLive<Committee>> = f.c.iter().cloned().chain(anchors.iter().filter(|a| ours(&a.id)).cloned()).collect();
    let stop = f.c.as_ref().map(|c| c.op.transaction_id.to_string()).unwrap_or_default();
    let floor = f.c.as_ref().map_or(i64::MIN, |c| c.s.from);
    // (The entry of the step that wrote each output read: said where the committee was followed to it.)
    let mut entry_of: std::collections::HashMap<TransactionOutpoint, String> = std::collections::HashMap::new();
    for t in given.iter().filter(|t| ours(&t.id) && kept(&t.s, now) && t.daa > 0) {
        if let Ok(Some((tx, daa, landed))) = tx_at(n, &t.op.transaction_id.to_string(), t.daa) {
            if let Some(s) = read_step(&mut f, &mut unread, &tx, daa, &landed, id, &stop, floor, WALK_BACK_MAX, now) {
                let op = TransactionOutpoint { transaction_id: tx.id(), index: s.index };
                entry_of.insert(op, s.entry.clone());
                known.push(OLive { s: s.after, value: s.value, id: t.id, op, daa });
            }
        }
    }
    // (The newest output known before the listing: where the committee stands elsewhere now, it was followed from it.)
    let first: Option<OLive<Committee>> = known.iter().max_by_key(|k| (k.s.from, k.daa)).cloned();
    // (Each transaction that wrote an output under the id and was not read before, by its landing, the newest first: a
    // step's committee standing is known, and its tables learned; from a roll the steps before it read back.)
    let mut new: Vec<(u64, String)> = listed.iter().map(|u| (u.daa, u.op.transaction_id.to_string())).filter(|(_, x)| !read.contains(x)).collect();
    new.sort_by(|a, b| b.cmp(a));
    new.dedup_by(|a, b| a.1 == b.1);
    if new.len() > STEPS_MAX {
        f.said.push(format!("{} transaction(s) of outputs under the committee's id are read in the rounds after this one ({STEPS_MAX} a round)", new.len() - STEPS_MAX));
    }
    for (daa, txid) in new.into_iter().take(STEPS_MAX) {
        match tx_at(n, &txid, daa) {
            Ok(Some((tx, landed_at, landed))) => {
                read.push(txid.clone());
                if let Some(s) = read_step(&mut f, &mut unread, &tx, landed_at, &landed, id, &stop, floor, 0, now) {
                    let op = TransactionOutpoint { transaction_id: tx.id(), index: s.index };
                    entry_of.insert(op, s.entry.clone());
                    if stands_now(&op) {
                        known.push(OLive { s: s.after, value: s.value, id: Some(kaspa_consensus_core::Hash::from_bytes(*id)), op, daa: landed_at });
                    }
                }
            }
            Ok(None) if daa.saturating_add(crate::follow::AHEAD_DAA) > now => f.said.push(format!("the committee's transaction {} landed at DAA {daa}, which no chain block gives yet: read next round", &txid[..16])),
            Ok(None) => {
                read.push(txid.clone());
                f.said.push(format!("the committee's transaction {} (landed at DAA {daa}) is not given by the node (older than it keeps): what it wrote is known from files only", &txid[..16]));
            }
            Err(x) => {
                f.said.push(format!("the committee's transactions were not read this round: {x}"));
                break;
            }
        }
    }
    // (The committee: the newest output known that stands under its id.)
    known.retain(|k| stands_now(&k.op));
    known.sort_by_key(|k| (k.s.from, k.daa));
    let cur = known.pop();
    f.standing = cur.is_some();
    match (&cur, &first) {
        (Some(c), Some(k)) if c.op != k.op => {
            let to = match entry_of.get(&c.op) {
                Some(e) if e == "roll" => format!("its roll to DAA {} ({}:{}, the step `roll` read from the chain)", c.s.from, &c.op.transaction_id.to_string()[..16], c.op.index),
                Some(e) => format!("{}:{} (the step `{e}` read from the chain)", &c.op.transaction_id.to_string()[..16], c.op.index),
                None => format!("{}:{} (its epoch from DAA {})", &c.op.transaction_id.to_string()[..16], c.op.index, c.s.from),
            };
            f.said.push(format!("the committee's output {}:{} was spent; followed on chain by its id to {to}", &k.op.transaction_id.to_string()[..16], k.op.index));
        }
        (None, _) => f.said.push("no output of the committee known stands under its id at the node, and no step read writes one: it is not followed this round (a change the node no longer gives is followed from the committee's newest file, --committee FILE)".into()),
        _ => {}
    }
    read_unread(n, id, &mut f, &mut unread, now);
    if cur.is_some() {
        f.c = cur;
    }
    // (A table long retired is forgotten, and an exit, a record or a charge's seal that no longer stands.)
    f.tables.retain(|t| kept(&t.s, now));
    f.exits.retain(|x| stands_now(&x.op));
    f.records.retain(|x| stands_now(&x.op));
    f.charges.retain(|x| stands_now(&x.seal.op));
    save(dir, id, &f, &read, &unread);
    f
}

/// `follow` for a reader that follows each round (a loop: live run 46): where the newest output the record keeps is the
/// newest known (no file given names a later one), nothing of the committee is left unread and it stands at the node,
/// the record is the committee as it stands, at one listing of its address; else the committee followed under its id
/// (`follow`). Never an error.
#[allow(clippy::too_many_arguments)]
pub(crate) fn follow_at<T: Transport>(n: &mut Node<T>, net: Network, dir: &Path, id: &[u8; 32], anchors: &[OLive<Committee>], given: &[OLive<EpochTable>], now: u64) -> Followed {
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
    follow(n, net, dir, id, anchors, given, now)
}

/// The day tables the reader's record in `dir` knows (those of every roll of the committee it read, whoever sent it) and
/// those `also`, whose thirty days are over at `now` and that stand at the node with no waiting transaction spending
/// them: each is retired by whoever sends it, its value to the key its roll named (decision 345 of
/// docs/DESIGN-STAKE-CAP.md). A day table is no longer read as the committee's word once it is retired, and no script
/// retires one by itself: until somebody does, its members can write a day's note though their stakes were withdrawn. One
/// whose time is over and that stands no more is forgotten.
pub(crate) fn days_due<T: Transport>(n: &mut Node<T>, net: Network, dir: &Path, id: &[u8; 32], also: &[DayTable], now: u64) -> R<Vec<OLive<DayTable>>> {
    let (mut f, read, unread) = load(dir, id);
    let mut due: Vec<DayTable> = f.days.iter().chain(also).filter(|d| d.retire_from() <= now as i64).copied().collect();
    due.sort_by_key(|d| (d.day, d.pay));
    due.dedup();
    if due.is_empty() {
        return Ok(vec![]);
    }
    let addrs: Vec<String> = due.iter().map(|d| p2sh_address(&CObj::DayTable(*d).redeem(), net)).collect();
    let listed = n.utxos(&addrs)?;
    let stands: Vec<OLive<DayTable>> = due
        .iter()
        .flat_map(|d| {
            let spk = CObj::DayTable(*d).spk();
            listed.iter().filter(move |u| u.covenant_id.map(|h| h.as_bytes()) == Some(*id) && u.spk.as_ref() == Some(&spk)).map(|u| OLive { s: *d, value: u.amount, id: u.covenant_id, op: u.op, daa: u.daa })
        })
        .collect();
    let gone: Vec<DayTable> = f.days.iter().filter(|d| due.contains(d) && !stands.iter().any(|x| x.s == **d)).copied().collect();
    if !gone.is_empty() {
        f.days.retain(|d| !gone.contains(d));
        save(dir, id, &f, &read, &unread);
    }
    let busy = n.waiting_spends(&addrs)?;
    Ok(stands.into_iter().filter(|x| !busy.contains(&format!("{}:{}", x.op.transaction_id, x.op.index))).collect())
}

/// The committees the records of `dir` are of.
pub(crate) fn known_in(dir: &Path) -> Vec<[u8; 32]> {
    let Ok(rd) = std::fs::read_dir(dir) else { return vec![] };
    rd.flatten()
        .filter(|x| x.file_name().to_str().is_some_and(|n| n.starts_with("committee-") && n.ends_with(".json")))
        .filter_map(|x| read_json(&x.path().display().to_string()).ok())
        .filter(|v| v.get("format").and_then(Value::as_str).is_some_and(|f| f.starts_with("kpf-committee-follow/")))
        .filter_map(|v| kpf_protocol::error::hex32(v.get("committeeId")?.as_str()?).ok())
        .collect()
}
