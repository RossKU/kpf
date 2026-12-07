//! A reader that follows the committee on chain (review IR13, IR13-2; docs/RESEARCH-COMMITTEE-ONCHAIN.md, "As built, the
//! corrections of review IR13"): the committee's newest output and the epoch tables its rolls wrote, found from the
//! chain, whatever files the reader was given. A top-up by anyone, a join, a leave, a forfeit, a charge or a roll by
//! another changes the committee's script and so its address; the files a member or a writer began with then name an
//! output that no longer stands. The reader follows the committee's id instead.
//!
//! Each round: the newest output known (kept in the reader's folder, `committee-ID16.json`; else the newest of the files
//! given: a committee's, or the roll an epoch table's file names) is listed at its address. Standing, nothing more is
//! read. Spent: the rolls of it are looked for at their addresses (one listing; a roll is the step of every epoch), the
//! roll found read from its transaction for the key its tables name; where none stands, the reader's log of the chain is
//! read for the committee's transactions (`committee_read::step`: the committee each spent, shown in its signature
//! script, and the one it wrote, replayed and held to its output's script), the newest taken. Every roll read gives its
//! epoch tables. What the node is asked, stated and bounded: one listing a round while nothing changes; after a change,
//! one listing of at most `ROLLS_MAX` addresses, and the blocks of the transactions read; where those find nothing, the
//! bodies of the blocks of the log not read before (at most `KEEP_DAA` of the chain, once).

use std::path::{Path, PathBuf};

use kaspa_consensus_core::tx::{Transaction, TransactionOutpoint};
use kpf_protocol::committee::{Committee, EpochTable};
use kpf_protocol::committee_build::CObj;
use kpf_protocol::committee_read::{step, Step};
use kpf_protocol::error::{from_hex, to_hex};
use kpf_protocol::network::{p2sh_address, Network};
use kpf_protocol::oracle_build::OLive;
use serde_json::{json, Value};

use crate::cmds::R;
use crate::files::{read_json, write_json};
use crate::node::{Node, Transport};
use crate::posts::{body_at, Bodies, ChainLog};

/// The most rolls of the newest output looked for at their addresses in one listing.
const ROLLS_MAX: i64 = 64;
/// The most steps of the lineage followed in one round.
const STEPS_MAX: usize = 32;

/// What the reader knows of a committee.
#[derive(Clone, Debug, Default)]
pub(crate) struct Followed {
    /// The newest output of the committee known, standing when last read.
    pub c: Option<OLive<Committee>>,
    /// The epoch tables of the rolls read (one output each), but those retired long since.
    pub tables: Vec<OLive<EpochTable>>,
    /// What the round says of it.
    pub said: Vec<String>,
}

fn path_of(dir: &Path, id: &[u8; 32]) -> PathBuf {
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

fn load(dir: &Path, id: &[u8; 32]) -> (Followed, Option<String>) {
    let mut f = Followed::default();
    let Ok(v) = read_json(&path_of(dir, id).display().to_string()) else { return (f, None) };
    let h = kaspa_consensus_core::Hash::from_bytes(*id);
    if let Some((CObj::Committee(c), op, value, daa)) = v.get("committee").and_then(live_from) {
        f.c = Some(OLive { s: c, value, id: Some(h), op, daa });
    }
    for t in v.get("tables").and_then(Value::as_array).into_iter().flatten() {
        if let Some((CObj::EpochTable(s), op, value, daa)) = live_from(t) {
            f.tables.push(OLive { s, value, id: Some(h), op, daa });
        }
    }
    (f, v.get("scanned").and_then(Value::as_str).map(str::to_owned))
}

fn save(dir: &Path, id: &[u8; 32], f: &Followed, scanned: Option<&str>) {
    let v = json!({
        "format": "kpf-committee-follow/1",
        "committeeId": to_hex(id),
        "committee": f.c.as_ref().map(|c| live_json(c, CObj::Committee(c.s).redeem())),
        "tables": f.tables.iter().map(|t| live_json(t, CObj::EpochTable(t.s).redeem())).collect::<Vec<_>>(),
        "scanned": scanned,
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

fn learn(f: &mut Followed, more: Vec<OLive<EpochTable>>) {
    for t in more {
        if !f.tables.iter().any(|x| x.s == t.s) {
            f.tables.push(t);
        }
    }
}

/// The committee of id `id` followed on chain to its newest output, from the reader's own record in `dir`, the committee
/// files `anchors` and the epoch tables `given` (an epoch table's file names its roll, which shows the committee it
/// spent), as `now` stands. Never an error: what it could not read is said in `said`, and what it knows is returned.
#[allow(clippy::too_many_arguments)]
pub(crate) fn follow<T: Transport>(n: &mut Node<T>, log: &ChainLog, net: Network, dir: &Path, id: &[u8; 32], anchors: &[OLive<Committee>], given: &[OLive<EpochTable>], now: u64) -> Followed {
    let (mut f, mut scanned) = load(dir, id);
    let mut c = Bodies::default();
    // (The newest output known: the record's, a file's, or the committee a given table's roll wrote.)
    let mut known: Vec<OLive<Committee>> = f.c.iter().cloned().chain(anchors.iter().filter(|a| a.id.map(|h| h.as_bytes()) == Some(*id)).cloned()).collect();
    for t in given.iter().filter(|t| t.id.map(|h| h.as_bytes()) == Some(*id)) {
        if let Ok(Some((tx, daa))) = body_at(n, log, &t.op.transaction_id.to_string(), Some(t.daa), &mut c) {
            if let Some(s) = step(&tx, id) {
                learn(&mut f, tables_of(&s, &tx, id, daa));
                known.push(OLive { s: s.after, value: s.value, id: t.id, op: TransactionOutpoint { transaction_id: tx.id(), index: s.index }, daa });
            }
        }
    }
    known.sort_by_key(|k| (k.s.from, k.daa));
    let mut cur = known.pop();
    let mut steps = 0;
    while steps < STEPS_MAX {
        steps += 1;
        let Some(k) = cur.clone() else { break };
        match stands(n, &k, net) {
            Ok(true) => break,
            Ok(false) => {}
            Err(x) => {
                f.said.push(format!("the committee's output was not listed: {x}"));
                break;
            }
        }
        // (Spent. The rolls of it, at their addresses: the step of every epoch.)
        let most = k.s.roll_steps(now as i64).unwrap_or(0).min(ROLLS_MAX);
        let rolled: Vec<(i64, Committee)> = (1..=most).filter_map(|m| k.s.roll(m, k.s.from + m * k.s.p.epoch, i64::MAX).ok().map(|(r, _)| (m, r))).collect();
        let addrs: Vec<String> = rolled.iter().map(|(_, r)| p2sh_address(&CObj::Committee(*r).redeem(), net)).collect();
        let found = if addrs.is_empty() { vec![] } else { n.utxos(&addrs).unwrap_or_default() };
        if let Some(u) = found.iter().filter(|u| u.covenant_id.map(|h| h.as_bytes()) == Some(*id)).max_by_key(|u| u.daa) {
            let Some(&(_, r)) = rolled.iter().find(|(_, r)| u.spk.as_ref() == Some(&CObj::Committee(*r).spk())) else { break };
            // (Its tables name the key the roller chose: read from the roll's own transaction.)
            match body_at(n, log, &u.op.transaction_id.to_string(), Some(u.daa), &mut c) {
                Ok(Some((tx, daa))) => {
                    if let Some(s) = step(&tx, id) {
                        learn(&mut f, tables_of(&s, &tx, id, daa));
                    }
                }
                _ => f.said.push(format!("the roll of the committee to DAA {} was not read (its transaction {} is older than this reader's log): its tables are not known here", r.from, &u.op.transaction_id.to_string()[..16])),
            }
            cur = Some(OLive { s: r, value: u.amount, id: k.id, op: u.op, daa: u.daa });
            continue;
        }
        // (Another step: the newest transaction of the committee in the blocks of the log not read before.)
        let (next, last) = scan(n, log, id, scanned.as_deref(), &mut f, &mut c);
        scanned = last.or(scanned);
        match next {
            Some(next) if next.op != k.op => {
                f.said.push(format!("the committee's output {}:{} was spent; followed on chain by its id to {}:{} (the step `{}` read from the chain)", &k.op.transaction_id.to_string()[..16], k.op.index, &next.op.transaction_id.to_string()[..16], next.op.index, next.entry));
                cur = Some(OLive { s: next.s, value: next.value, id: k.id, op: next.op, daa: next.daa });
            }
            _ => {
                f.said.push(format!("the committee's output {}:{} was spent, and the transaction that spent it is not in this reader's log of the chain yet: it is not followed this round", &k.op.transaction_id.to_string()[..16], k.op.index));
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
    f.c = cur;
    // (A table long retired is forgotten.)
    f.tables.retain(|t| t.s.retire_from() + t.s.until - t.s.from > now as i64);
    save(dir, id, &f, scanned.as_deref());
    f
}

/// The newest step of the committee read from the chain.
struct Newest {
    s: Committee,
    op: TransactionOutpoint,
    value: u64,
    daa: u64,
    entry: String,
}

/// The newest step of the committee among the transactions of the log's blocks after `after` (all of them where it is
/// not among them), and the newest block read (none: none to read). Every roll read gives its tables to `f`.
fn scan<T: Transport>(n: &mut Node<T>, log: &ChainLog, id: &[u8; 32], after: Option<&str>, f: &mut Followed, c: &mut Bodies) -> (Option<Newest>, Option<String>) {
    let blocks = log.blocks_after(after);
    let last = blocks.last().cloned();
    let mut newest: Option<Newest> = None;
    let map = log.map();
    for h in &blocks {
        let Ok(txs) = crate::posts::block_txs(n, h, c) else { continue };
        for (tx, daa) in txs {
            // (A transaction this chain block accepted, of the committee's id.)
            if map.get(&tx.id().to_string()) != Some(h) || !tx.outputs.iter().any(|o| o.covenant.is_some_and(|b| b.covenant_id.as_bytes() == *id)) {
                continue;
            }
            let Some(s) = step(&tx, id) else { continue };
            learn(f, tables_of(&s, &tx, id, daa));
            newest = Some(Newest { s: s.after, op: TransactionOutpoint { transaction_id: tx.id(), index: s.index }, value: s.value, daa, entry: s.entry.clone() });
        }
    }
    (newest, last)
}
