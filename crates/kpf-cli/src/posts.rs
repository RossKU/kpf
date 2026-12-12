//! Form P at the command line (docs/RESEARCH-COMMITTEE-ONCHAIN.md, section 9): what reads the members' posts and the
//! disputes that ask for them, from the node alone; a member's own posts, its journal and its budget; the epoch table of
//! a time.
//!
//! No message passes off chain and nothing here is trusted by a script. A post is the member's own transaction, read
//! back from the node's waiting transactions or from the chain; the attest of whatever note is written from it checks its
//! signature. A dispute is read from its own transaction (`post::dispute_of`); the hint in its payload is believed only
//! where that transaction disputes a price point at the hint's time.
//!
//! What the node is asked, stated and bounded: `getMempoolEntriesByAddresses` and `getUtxosByAddresses` of the addresses
//! read (the keys of one epoch table, fifteen at the most, or the two dispute scripts' addresses); the chain's accepted ids
//! from the reader's log (`getVirtualChainFromBlock`, as the watch reads them), kept `KEEP_DAA` back, a new log begun
//! that far back by the selected parents' headers (review IR13, IR13-1: once, at most `BEGIN_STEPS_MAX` headers); and,
//! for each transaction read, the block that accepted it and its merge set's bodies (`getBlock`), each transaction read
//! once a process (IR13-8). A walk back along the spends of one coin reads at most `WALK_MAX` transactions.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use kaspa_consensus_core::tx::{Transaction, TransactionOutpoint};
use kpf_protocol::bilateral_build as tb;
use kpf_protocol::committee::{Attestation, EpochTable, SignedPrice};
use kpf_protocol::committee_build::CObj;
use kpf_protocol::error::to_hex;
use kpf_protocol::network::{p2pk_address, p2sh_address, Network};
use kpf_protocol::oracle_build::OLive;
use kpf_protocol::post::{dispute_of, post_of, Ask, Disputed, Post, Record};
use serde_json::{json, Value};

use crate::cmds::R;
use crate::files::{read_json, write_json};
use crate::node::{chain_tx, Node, Transport};

/// How far back the reader's log keeps the chain's accepted ids: one epoch of the testnet's committee (five minutes),
/// past the answer of any dispute (its period, 600 DAA at the tool's default).
pub(crate) const KEEP_DAA: u64 = 3_000;
/// The most transactions a walk back along one coin's spends reads.
pub(crate) const WALK_MAX: usize = 48;
/// A day of DAA: the window of a member's budget (`--post-max`).
pub(crate) const DAY_DAA: u64 = 864_000;
/// The most selected parents a new log walks back, to the chain block `KEEP_DAA` behind the present (review IR13,
/// IR13-1: it began thirty blocks back, and a reader begun after the posts landed read none of them).
pub(crate) const BEGIN_STEPS_MAX: usize = 20_000;
/// The most coins of its own key a member's roll spends (`roll_duty`).
const ROLL_COINS_MAX: usize = 16;
/// The most transactions read and kept in a process (IR13-8: a transaction read once is read for good).
const READ_KEPT: usize = 8_192;
/// The most chain answers one reading takes.
const ANSWERS_MAX: usize = 64;

fn num(v: Option<&Value>) -> Option<u64> {
    v.and_then(|x| x.as_u64().or_else(|| x.as_str().and_then(|s| s.parse().ok())))
}

/// The chain blocks a reader of posts and disputes keeps, each with the ids it accepted: from it, a transaction whose
/// output the node lists is found in the block that accepted it. Kept in a file of the reader's folder.
pub(crate) struct ChainLog {
    path: PathBuf,
    tip: String,
    /// The node's present when it was last read.
    at: u64,
    /// (chain block, the present when it was read, the ids it accepted), the oldest first.
    blocks: Vec<(String, u64, Vec<String>)>,
}

impl ChainLog {
    /// The log of `path`, read on to the node's present; begun `KEEP_DAA` behind the present where there is none, where
    /// it is older than `KEEP_DAA`, or where the node no longer knows its place. So a reader begun at any time reads every
    /// transaction of the last `KEEP_DAA` (review IR13, IR13-1): a dispute still answerable, its statement and every post
    /// of it landed within that.
    pub(crate) fn at<T: Transport>(path: &Path, n: &mut Node<T>, present: u64) -> R<ChainLog> {
        let kept = read_json(&path.display().to_string()).ok().and_then(|v| ChainLog::from_json(path, &v));
        let mut log = match kept {
            Some(l) if l.at + KEEP_DAA >= present => l,
            _ => ChainLog::begin(path, n, present)?,
        };
        if let Err(x) = log.read(n, present) {
            if !x.contains("cannot find header") {
                return Err(x);
            }
            log = ChainLog::begin(path, n, present)?;
            log.read(n, present)?;
        }
        log.save()?;
        Ok(log)
    }

    /// A new log, its place the chain block `KEEP_DAA` behind `present` (by the headers' DAA scores, walking back the
    /// selected parents from the sink: at most `BEGIN_STEPS_MAX`).
    fn begin<T: Transport>(path: &Path, n: &mut Node<T>, present: u64) -> R<ChainLog> {
        let (at, sink) = n.dag()?;
        let target = present.saturating_sub(KEEP_DAA);
        let h = back_to(n, &sink, target);
        Ok(ChainLog { path: path.to_path_buf(), tip: h, at, blocks: vec![] })
    }

    /// The chain block `k` blocks before the newest of the log; none where it holds `k` or fewer.
    pub(crate) fn behind(&self, k: usize) -> Option<String> {
        let i = self.blocks.len().checked_sub(k + 1)?;
        Some(self.blocks[i].0.clone())
    }

    /// The chain blocks of the log after `after` (all of them where it is none of them), the oldest first.
    pub(crate) fn blocks_after(&self, after: Option<&str>) -> Vec<String> {
        let from = after.and_then(|a| self.blocks.iter().position(|(h, _, _)| h == a)).map_or(0, |k| k + 1);
        self.blocks[from..].iter().map(|(h, _, _)| h.clone()).collect()
    }

    fn from_json(path: &Path, v: &Value) -> Option<ChainLog> {
        let blocks = v.get("blocks")?.as_array()?.iter().filter_map(|b| Some((b.get(0)?.as_str()?.to_string(), b.get(1)?.as_u64()?, b.get(2)?.as_array()?.iter().filter_map(|i| i.as_str().map(str::to_owned)).collect()))).collect();
        Some(ChainLog { path: path.to_path_buf(), tip: v.get("tip")?.as_str()?.to_string(), at: v.get("at")?.as_u64()?, blocks })
    }

    pub(crate) fn save(&self) -> R<()> {
        write_json(&self.path, &json!({ "format": "kpf-post-chain/1", "tip": self.tip, "at": self.at, "blocks": self.blocks.iter().map(|(h, d, ids)| json!([h, d, ids])).collect::<Vec<_>>() }))
    }

    fn read<T: Transport>(&mut self, n: &mut Node<T>, present: u64) -> R<()> {
        for _ in 0..ANSWERS_MAX {
            let step = n.chain_ids(&self.tip)?;
            for h in &step.removed {
                if let Some(k) = self.blocks.iter().rposition(|(b, _, _)| b == h) {
                    self.blocks.truncate(k);
                }
            }
            let ids: HashMap<&str, &Vec<String>> = step.groups.iter().map(|(b, v)| (b.as_str(), v)).collect();
            for h in &step.hashes {
                self.blocks.push((h.clone(), present, ids.get(h.as_str()).map(|v| (*v).clone()).unwrap_or_default()));
            }
            if let Some(t) = &step.tip {
                self.tip = t.clone();
            }
            if step.added == 0 || step.uncut() {
                break;
            }
        }
        self.at = present;
        self.blocks.retain(|(_, d, _)| d + KEEP_DAA >= present);
        Ok(())
    }

    /// Which chain block of the log accepted which transaction.
    pub(crate) fn map(&self) -> HashMap<String, String> {
        let mut m = HashMap::new();
        for (h, _, ids) in &self.blocks {
            for i in ids {
                m.insert(i.clone(), h.clone());
            }
        }
        m
    }
}

/// The blocks read for one reading (a block's merge set and bodies are read once).
#[derive(Default)]
pub(crate) struct Bodies {
    heads: HashMap<String, (u64, Vec<String>)>,
    bodies: HashMap<String, Vec<Value>>,
}

thread_local! {
    /// The transactions read in this process, by id, with their landing (review IR13, IR13-8: a member's loop read every
    /// walk again each round).
    static READ: std::cell::RefCell<HashMap<String, (Transaction, u64)>> = std::cell::RefCell::new(HashMap::new());
}

fn kept_read(id: &str) -> Option<(Transaction, u64)> {
    READ.with(|r| r.borrow().get(id).cloned())
}

fn keep_read(id: &str, t: &(Transaction, u64)) {
    READ.with(|r| {
        let mut r = r.borrow_mut();
        if r.len() >= READ_KEPT {
            r.clear();
        }
        r.insert(id.to_string(), t.clone());
    });
}

/// The chain block `acc`'s DAA score and merge set, read once.
fn head_of<T: Transport>(n: &mut Node<T>, acc: &str, c: &mut Bodies) -> R<(u64, Vec<String>)> {
    if !c.heads.contains_key(acc) {
        let (b, _) = n.block(acc, false)?;
        let daa = num(b.pointer("/header/daaScore")).ok_or("a chain block without its DAA score")?;
        let list = |k: &str| b.get("verboseData").and_then(|v| v.get(k)).and_then(Value::as_array).map(|a| a.iter().filter_map(|x| x.as_str().map(str::to_owned)).collect::<Vec<_>>()).unwrap_or_default();
        c.heads.insert(acc.to_string(), (daa, [list("mergeSetBluesHashes"), list("mergeSetRedsHashes")].concat()));
    }
    Ok(c.heads[acc].clone())
}

/// The bodies of the merged block `h`, read once.
fn bodies_of<'a, T: Transport>(n: &mut Node<T>, h: &str, c: &'a mut Bodies) -> R<&'a Vec<Value>> {
    if !c.bodies.contains_key(h) {
        let (b, _) = n.block(h, true)?;
        c.bodies.insert(h.to_string(), b.get("transactions").and_then(Value::as_array).cloned().unwrap_or_default());
    }
    Ok(&c.bodies[h])
}

/// The transaction `id` among the blocks the chain block `acc` merged, with `acc`'s DAA score.
fn tx_in_block<T: Transport>(n: &mut Node<T>, acc: &str, id: &str, c: &mut Bodies) -> R<Option<(Transaction, u64)>> {
    let (daa, merged) = head_of(n, acc, c)?;
    for h in &merged {
        if let Some(t) = bodies_of(n, h, c)?.iter().find(|t| t.pointer("/verboseData/transactionId").and_then(Value::as_str) == Some(id)) {
            let ct = chain_tx(t, daa)?;
            if ct.tx.id().to_string() == id {
                let got = (ct.tx, daa);
                keep_read(id, &got);
                return Ok(Some(got));
            }
        }
    }
    Ok(None)
}

/// The transaction `id` as the chain holds it, with the DAA score of the chain block that accepted it, where the log
/// knows that block (or this process read it before): the block's merge set read, and each merged block's bodies until
/// it is found.
pub(crate) fn body<T: Transport>(n: &mut Node<T>, map: &HashMap<String, String>, id: &str, c: &mut Bodies) -> R<Option<(Transaction, u64)>> {
    if let Some(t) = kept_read(id) {
        return Ok(Some(t));
    }
    let Some(acc) = map.get(id) else { return Ok(None) };
    tx_in_block(n, &acc.clone(), id, c)
}

/// How far above a transaction's DAA score `body_at` jumps before it steps back block by block.
const BODY_JUMP_ABOVE: u64 = 300;

/// An ancestor of the block `from` whose DAA score is `target` or below, found in few requests (live run 37: a walk of
/// one selected parent a request read 3,000 headers over a link of a quarter second each, minutes in which a member did
/// not sign): from the header's highest level of parents down (a block's level is set by its proof of work, so on a
/// network of low difficulty the lower levels' parents are the block's own parents), the parent of that level is taken
/// while its score stays above `target`, then the selected parents for the last steps. At most `BEGIN_STEPS_MAX` headers are read; where the node answers no
/// more, the last block reached.
pub(crate) fn back_to<T: Transport>(n: &mut Node<T>, from: &str, target: u64) -> String {
    let mut h = from.to_string();
    let mut level = usize::MAX;
    let mut asked = 0usize;
    while asked < BEGIN_STEPS_MAX {
        let Ok((b, _)) = n.block(&h, false) else { break };
        asked += 1;
        if num(b.pointer("/header/daaScore")).is_some_and(|d| d <= target) {
            break;
        }
        let levels = b.pointer("/header/parentsByLevel").and_then(Value::as_array).map_or(0, Vec::len);
        level = level.min(levels.saturating_sub(1));
        let mut moved = false;
        while level > 0 && asked < BEGIN_STEPS_MAX {
            if let Some(p) = b.pointer(&format!("/header/parentsByLevel/{level}/0")).and_then(Value::as_str).filter(|p| *p != h) {
                asked += 1;
                if let Ok((pb, _)) = n.block(p, false) {
                    if num(pb.pointer("/header/daaScore")).is_some_and(|d| d > target) {
                        h = p.to_string();
                        moved = true;
                        break;
                    }
                }
            }
            level -= 1;
        }
        if moved {
            continue;
        }
        match b.pointer("/verboseData/selectedParentHash").and_then(Value::as_str) {
            Some(p) if p != h => h = p.to_string(),
            _ => break,
        }
    }
    h
}

/// The transaction `id`, from the log, else (where it landed before the log began: review IR13, IR13-1) from the chain
/// block whose DAA score `daa` is, the score its output is listed with, found walking back the selected parents from the
/// log's oldest block (at most `BEGIN_STEPS_MAX`); where it landed after the log was read (live run 46), read on along
/// the chain from the log's newest block (`accepted_after`).
pub(crate) fn body_at<T: Transport>(n: &mut Node<T>, log: &ChainLog, id: &str, daa: Option<u64>, c: &mut Bodies) -> R<Option<(Transaction, u64)>> {
    if let Some(t) = body(n, &log.map(), id, c)? {
        return Ok(Some(t));
    }
    let Some(target) = daa else { return Ok(None) };
    // (Live run 46: a roll of the committee landed after the log was read this round, and the node listed its output; the
    // walk below, from the log's oldest block back, never reaches a block newer than the log, so its tables were never
    // read. A transaction no older than the log is read on along the chain from the log's newest block.)
    if target.saturating_add(KEEP_DAA) >= log.at {
        if let Some(t) = accepted_after(n, &log.tip, id, c)? {
            return Ok(Some(t));
        }
    }
    let first = log.blocks.first().map(|(h, _, _)| h.clone()).unwrap_or_else(|| log.tip.clone());
    // (Live run 37: a roll of the committee an hour old was looked for one selected parent a request, up to 20,000 of
    // them, and the loop that needed its tables answered nothing for an hour. The walk jumps to a little above the
    // target first, by the headers' parents of higher levels, then steps.)
    let mut h = back_to(n, &first, target.saturating_add(BODY_JUMP_ABOVE));
    for _ in 0..BEGIN_STEPS_MAX {
        let (d, _) = head_of(n, &h, c)?;
        if d == target {
            if let Some(t) = tx_in_block(n, &h, id, c)? {
                return Ok(Some(t));
            }
        }
        if d < target {
            return Ok(None);
        }
        let (b, _) = n.block(&h, false)?;
        match b.pointer("/verboseData/selectedParentHash").and_then(Value::as_str) {
            Some(p) if p != h => h = p.to_string(),
            _ => return Ok(None),
        }
    }
    Ok(None)
}

/// The most chain answers read forward for one transaction (`accepted_after`): about ten mergeset limits each (`IdStep::
/// uncut`), so some 20,000 DAA at the testnet's ten blocks a second.
const FORWARD_ANSWERS: usize = 8;

/// The transaction `id` read on along the chain from the block `start` (`getVirtualChainFromBlock` with the accepted
/// ids, `FORWARD_ANSWERS` answers at the most): the chain block that accepted it found, then its body there.
fn accepted_after<T: Transport>(n: &mut Node<T>, start: &str, id: &str, c: &mut Bodies) -> R<Option<(Transaction, u64)>> {
    let mut tip = start.to_string();
    for _ in 0..FORWARD_ANSWERS {
        let step = n.chain_ids(&tip)?;
        if let Some((acc, _)) = step.groups.iter().find(|(_, ids)| ids.iter().any(|x| x == id)) {
            return tx_in_block(n, &acc.clone(), id, c);
        }
        match &step.tip {
            Some(t) => tip = t.clone(),
            None => break,
        }
        if step.added == 0 || step.uncut() {
            break;
        }
    }
    Ok(None)
}

/// The transaction `id`, which the chain accepted at a DAA score of `from` or later (a step of the committee spends an
/// output of a roll to `from`, which a lock time of `from` at the least wrote), read from the chain whatever the reader's
/// log holds (live run 46: the rolls between a committee's file and its newest roll were never read): the chain read on
/// from a block at or below `from` (`back_to` from the sink: few headers), `FORWARD_ANSWERS` answers at the most.
pub(crate) fn tx_since<T: Transport>(n: &mut Node<T>, id: &str, from: u64, c: &mut Bodies) -> R<Option<(Transaction, u64)>> {
    if let Some(t) = kept_read(id) {
        return Ok(Some(t));
    }
    let (_, sink) = n.dag()?;
    let start = back_to(n, &sink, from.saturating_sub(1));
    accepted_after(n, &start, id, c)
}

/// Every transaction the chain block `h` accepted (the bodies of its merge set), with its DAA score.
pub(crate) fn block_txs<T: Transport>(n: &mut Node<T>, h: &str, c: &mut Bodies) -> R<Vec<(Transaction, u64)>> {
    let (daa, merged) = head_of(n, h, c)?;
    let mut out = vec![];
    for m in &merged {
        for t in bodies_of(n, m, c)?.clone() {
            if let Ok(ct) = chain_tx(&t, daa) {
                out.push((ct.tx, daa));
            }
        }
    }
    Ok(out)
}

/// The transactions waiting at the node that spend from or pay to `addrs`, each once.
pub(crate) fn waiting<T: Transport>(n: &mut Node<T>, addrs: &[String]) -> R<Vec<Transaction>> {
    if addrs.is_empty() {
        return Ok(vec![]);
    }
    let p = n.raw("getMempoolEntriesByAddresses", json!({ "addresses": addrs, "includeOrphanPool": true, "filterTransactionPool": false }))?;
    let mut out: Vec<Transaction> = vec![];
    for e in p.get("entries").and_then(Value::as_array).into_iter().flatten() {
        for k in ["sending", "receiving"] {
            for s in e.get(k).and_then(Value::as_array).into_iter().flatten() {
                if let Some(t) = s.get("transaction").and_then(|t| kpf_protocol::tx::tx_from_rpc_json(t).ok()) {
                    if !out.iter().any(|x| x.id() == t.id()) {
                        out.push(t);
                    }
                }
            }
        }
    }
    Ok(out)
}

/// A post read: its transaction's id, its landing (none while it waits at the node), what it says.
#[derive(Clone, Debug)]
pub(crate) struct Seen {
    pub id: String,
    pub daa: Option<u64>,
    pub post: Post,
}

/// The transactions of the keys `keys` that wait at the node or that the chain of the log accepted at `since` or later:
/// the coins the node lists at the keys' addresses, and back along the coins of those keys each spent (an earlier post
/// of a member is spent by its next one). Each once: its id, its landing (none while it waits), the transaction.
pub(crate) fn txs_at<T: Transport>(n: &mut Node<T>, log: &ChainLog, net: Network, keys: &[[u8; 32]], since: u64) -> R<Vec<(String, Option<u64>, Transaction)>> {
    let addrs: Vec<String> = keys.iter().map(|k| p2pk_address(k, net)).collect();
    let spks: Vec<_> = keys.iter().map(kpf_protocol::tx::p2pk_spk).collect();
    let mut out: Vec<(String, Option<u64>, Transaction)> = waiting(n, &addrs)?.into_iter().map(|t| (t.id().to_string(), None, t)).collect();
    let map = log.map();
    let mut c = Bodies::default();
    let mut queue: Vec<(String, u32)> = n.utxos(&addrs)?.iter().filter(|u| u.covenant_id.is_none() && u.daa >= since).map(|u| (u.op.transaction_id.to_string(), u.op.index)).collect();
    queue.sort();
    queue.dedup();
    let mut done: HashSet<String> = HashSet::new();
    let mut steps = 0;
    while let Some((id, at)) = queue.pop() {
        if done.contains(&id) || steps >= WALK_MAX * keys.len().max(1) {
            continue;
        }
        let Some((tx, daa)) = body(n, &map, &id, &mut c)? else { continue };
        steps += 1;
        // (A coin of one of the keys, or the walk leaves them.)
        if tx.outputs.get(at as usize).is_none_or(|o| !spks.contains(&o.script_public_key)) || daa < since {
            continue;
        }
        done.insert(id.clone());
        for i in &tx.inputs {
            let prev = i.previous_outpoint.transaction_id.to_string();
            if map.contains_key(&prev) && !done.contains(&prev) {
                queue.push((prev, i.previous_outpoint.index));
            }
        }
        if !out.iter().any(|(x, _, _)| *x == id) {
            out.push((id, Some(daa), tx));
        }
    }
    Ok(out)
}

/// The posts of the keys `keys` (`txs_at`).
pub(crate) fn posts_of<T: Transport>(n: &mut Node<T>, log: &ChainLog, net: Network, keys: &[[u8; 32]], since: u64) -> R<Vec<Seen>> {
    Ok(txs_at(n, log, net, keys, since)?.into_iter().filter_map(|(id, daa, t)| post_of(&t).map(|post| Seen { id, daa, post })).collect())
}

/// The signed prices an input's signature script carries as an attest of an epoch table (`post::attest_records`): the
/// table is read from the script's own last push, the epoch table it was spent as. `None`: not an attest's input.
fn attest_in(i: &kaspa_consensus_core::tx::TransactionInput) -> Option<Vec<Record>> {
    let redeem = kpf_protocol::thin_read::pushes(&i.signature_script)?.pop()?;
    let CObj::EpochTable(t) = CObj::decode(&redeem).ok()? else { return None };
    kpf_protocol::post::attest_records(&i.signature_script, &t)
}

/// The signed prices of the notes written against the epoch tables `tables` of `committee`, the loop's own and every
/// other writer's (docs/DESIGN-PRICE-BAND.md 5, "As built, small": two prices of one key for one time are proof against
/// it wherever they stand, in two posts, a post and a note, or two notes). A note's transaction spends one of the table's
/// copies by its attest and writes it again, so the notes against a table are the transactions along each standing
/// copy's spends: those waiting at the node, and, from each copy the node lists at the table's address, back along the
/// copies each note spent, in the chain of the log (what is older than the log is not read, as a post is not). Each
/// signed price once, each held to verify for `committee` (what it says of its market and time is the caller's to
/// take). The node is asked a listing and a list of waiting transactions for each table, and the blocks of each
/// transaction read once a process (`body`); at most `WALK_MAX` transactions in all.
pub(crate) fn note_records<T: Transport>(n: &mut Node<T>, log: &ChainLog, net: Network, tables: &[EpochTable], committee: &[u8; 32], c: &mut Bodies) -> R<Vec<Record>> {
    let map = log.map();
    let mut out: Vec<Record> = vec![];
    let mut done: HashSet<String> = HashSet::new();
    let mut steps = 0;
    // (What a transaction's attests carry, and the transactions that wrote the copies they spent.)
    let mut take = |tx: &Transaction, queue: &mut Vec<String>| {
        for i in &tx.inputs {
            let Some(rs) = attest_in(i) else { continue };
            for r in rs {
                if kpf_protocol::committee::price_verifies(&r.sp, committee, &r.market) && !out.contains(&r) {
                    out.push(r);
                }
            }
            queue.push(i.previous_outpoint.transaction_id.to_string());
        }
    };
    for t in tables {
        let at = p2sh_address(&CObj::EpochTable(*t).redeem(), net);
        let mut queue: Vec<String> = n.utxos(std::slice::from_ref(&at))?.iter().filter(|u| u.covenant_id.map(|h| h.as_bytes()) == Some(*committee)).map(|u| u.op.transaction_id.to_string()).collect();
        for tx in waiting(n, std::slice::from_ref(&at))? {
            if done.insert(tx.id().to_string()) {
                take(&tx, &mut queue);
            }
        }
        while let Some(id) = queue.pop() {
            if steps >= WALK_MAX {
                break;
            }
            if !done.insert(id.clone()) {
                continue;
            }
            steps += 1;
            if let Some((tx, _)) = body(n, &map, &id, c)? {
                take(&tx, &mut queue);
            }
        }
    }
    Ok(out)
}

/// A dispute read: its transaction's id, its landing (none while it waits), what it disputes, the hint of its payload,
/// and the library whose copy it spent.
#[derive(Clone, Debug)]
pub(crate) struct DisputeSeen {
    pub id: String,
    pub daa: Option<u64>,
    pub d: Disputed,
    pub ask: Option<Ask>,
    pub lib: [u8; 32],
    /// The dispute's transaction.
    pub tx: Transaction,
}

/// The two scripts every dispute spends a copy of (docs/RESEARCH-COMMITTEE-ONCHAIN.md 2.1): every copy keeps its script,
/// so all copies of one script share one address.
pub(crate) const DISPUTE_SCRIPTS: [&str; 2] = ["KpfStmtDisputePoint", "KpfStmtDispute"];

/// The addresses of the dispute scripts' copies.
pub(crate) fn dispute_addresses(net: Network) -> Vec<String> {
    DISPUTE_SCRIPTS.iter().filter_map(|s| tb::code_of(s).ok()).map(|c| p2sh_address(c, net)).collect()
}

/// The input of `tx` that spends a copy of a dispute script, and the copy it spent.
fn copy_spent(tx: &Transaction) -> Option<TransactionOutpoint> {
    let codes: Vec<&[u8]> = DISPUTE_SCRIPTS.iter().filter_map(|s| tb::code_of(s).ok()).collect();
    tx.inputs.iter().find(|i| kpf_protocol::thin_read::pushes(&i.signature_script).and_then(|p| p.last().cloned()).is_some_and(|l| codes.contains(&&l[..]))).map(|i| i.previous_outpoint)
}

/// The disputes of the libraries `libs` that wait at the node or that the chain of the log accepted at `since` or later:
/// the copies of the two dispute scripts the node lists under those libraries' ids, and back along each copy's spends
/// (a dispute, a lapse or a dismiss spends a copy and writes it again).
pub(crate) fn disputes_of<T: Transport>(n: &mut Node<T>, log: &ChainLog, net: Network, libs: &[[u8; 32]], since: u64) -> R<Vec<DisputeSeen>> {
    let addrs = dispute_addresses(net);
    let listed = n.utxos(&addrs)?;
    let of_lib: HashMap<TransactionOutpoint, [u8; 32]> = listed.iter().filter_map(|u| u.covenant_id.map(|c| (u.op, c.as_bytes()))).filter(|(_, c)| libs.contains(c)).collect();
    let mut out: Vec<DisputeSeen> = vec![];
    for t in waiting(n, &addrs)? {
        let (Some(d), Some(lib)) = (dispute_of(&t), copy_spent(&t).and_then(|o| of_lib.get(&o).copied())) else { continue };
        out.push(DisputeSeen { id: t.id().to_string(), daa: None, d, ask: kpf_protocol::post::ask_of(&t), lib, tx: t.clone() });
    }
    let map = log.map();
    let mut c = Bodies::default();
    let mut queue: Vec<(String, u32, [u8; 32])> = listed.iter().filter(|u| u.daa >= since).filter_map(|u| of_lib.get(&u.op).map(|l| (u.op.transaction_id.to_string(), u.op.index, *l))).collect();
    let mut done: HashSet<String> = HashSet::new();
    let mut steps = 0;
    while let Some((id, at, lib)) = queue.pop() {
        if done.contains(&id) || steps >= WALK_MAX * 2 {
            continue;
        }
        let Some((tx, daa)) = body(n, &map, &id, &mut c)? else { continue };
        steps += 1;
        if daa < since || tx.outputs.get(at as usize).and_then(|o| o.covenant).map(|b| b.covenant_id.as_bytes()) != Some(lib) {
            continue;
        }
        done.insert(id.clone());
        if let Some(d) = dispute_of(&tx) {
            if !out.iter().any(|s| s.id == id) {
                out.push(DisputeSeen { id: id.clone(), daa: Some(daa), d, ask: kpf_protocol::post::ask_of(&tx), lib, tx: tx.clone() });
            }
        }
        if let Some(prev) = copy_spent(&tx) {
            let p = prev.transaction_id.to_string();
            if map.contains_key(&p) && !done.contains(&p) {
                queue.push((p, prev.index, lib));
            }
        }
    }
    Ok(out)
}

/// The most transactions a reader walks back from the output a dispute spends to the statement's own `state`
/// transaction (a statement that stands again after a point was answered right, or a dispute was dismissed, was written
/// by that answer or that dismissal, which spent a disputed point, which a dispute wrote from the statement). The walk is
/// bounded by the statement's time (review IR13, IR13-7: eight steps were four cycles, and a griefer who disputed a
/// statement four times left the members no market): every step landed at its `t0` or later, since the statement's own
/// transaction did (its lock time is `t0`). This count is a guard only, sixty-four cycles of dispute and answer.
pub(crate) const STATEMENT_STEPS: usize = 128;

/// The position the statement a dispute spends was stated on, as its own `state` transaction shows it (`post::Shown`,
/// held to the position it spent), with that transaction: from the output the dispute spends, back along the library's
/// objects each transaction spent, while each landed at the statement's time or later, each found in the log. `Err`: why
/// not.
pub(crate) fn statement_of<T: Transport>(n: &mut Node<T>, log: &ChainLog, d: &DisputeSeen, c: &mut Bodies) -> Result<(kpf_protocol::post::Shown, Transaction), String> {
    let map = log.map();
    let mut op = d.d.statement;
    for _ in 0..STATEMENT_STEPS {
        let id = op.transaction_id.to_string();
        let Some((tx, daa)) = body(n, &map, &id, c)? else {
            return Err(format!("the transaction {} that wrote the statement (or a step back to it) is not in the log of the chain this reader keeps (it keeps {KEEP_DAA} DAA back from the present)", &id[..16]));
        };
        if (daa as i64) < d.d.t0 {
            return Err(format!("a step back from the statement landed at DAA {daa}, before the statement's time {}: no statement's own transaction on the way", d.d.t0));
        }
        if let Some(s) = kpf_protocol::post::state_shown(&tx) {
            return Ok((s, tx));
        }
        op = kpf_protocol::post::object_spent(&tx, &d.lib).ok_or("a step back from the statement spends no object of the library")?;
    }
    Err(format!("no statement's own transaction within {STATEMENT_STEPS} steps back"))
}

/// The committee and the market of the leg a dispute of a price disputes, read without trusting anyone: the position's
/// legs, from the dispute's own payload or from the statement's own transaction's payload (every statement the tool
/// writes carries them), held to the statement's own transaction (`statement_of`, `Shown::holds`). No address a side
/// writes to is read (review IR13, IR13-3: a side filled the walk of its own address with its own transactions, and the
/// legs a loop wrote there were never read): the statement's own transaction is found from the dispute, and nobody but
/// its stater wrote it. `Err`: why not (and then the member does not post: a hint alone is not believed).
pub(crate) fn market_read<T: Transport>(n: &mut Node<T>, log: &ChainLog, d: &DisputeSeen) -> Result<([u8; 32], [u8; 32], &'static str), String> {
    let i = d.d.point.map(|p| (p / 2 - 1).max(0) as usize).ok_or("not a dispute of a point")?;
    let mut c = Bodies::default();
    let (shown, stx) = statement_of(n, log, d, &mut c)?;
    let at = |l: &kpf_protocol::post::Legs| l.market_of(i);
    if let Some(l) = kpf_protocol::post::legs_in(&d.tx.payload).filter(|l| shown.holds(l)) {
        return at(&l).map(|(c, m)| (c, m, "the dispute's own payload")).ok_or_else(|| "the legs hold no leg of that point".to_string());
    }
    if let Some(l) = kpf_protocol::post::legs_in(&stx.payload).filter(|l| shown.holds(l)) {
        return at(&l).map(|(c, m)| (c, m, "the statement's own transaction")).ok_or_else(|| "the legs hold no leg of that point".to_string());
    }
    Err("neither the dispute nor the statement's own transaction carries the position's legs (a statement another tool wrote)".into())
}

/// An epoch table at the node: the standing outputs of its script under the committee's id, one of which no
/// transaction waiting at the node spends (four copies stand at one address).
pub(crate) fn table_at<T: Transport>(n: &mut Node<T>, t: &EpochTable, committee: &[u8; 32], net: Network) -> R<Option<OLive<EpochTable>>> {
    let at = p2sh_address(&CObj::EpochTable(*t).redeem(), net);
    let list = n.utxos(std::slice::from_ref(&at))?;
    let busy = n.waiting_spends(std::slice::from_ref(&at)).unwrap_or_default();
    let mut mine: Vec<_> = list.into_iter().filter(|u| u.covenant_id.map(|c| c.as_bytes()) == Some(*committee)).collect();
    mine.sort_by_key(|u| busy.contains(&format!("{}:{}", u.op.transaction_id, u.op.index)));
    Ok(mine.first().map(|u| OLive { s: *t, value: u.amount, id: u.covenant_id, op: u.op, daa: u.daa }))
}

/// The epoch table of `committee` whose window holds `t0`: one of `given` (the files given, and the tables of the
/// committee followed on chain: `cfollow`; held to the node's list where there is a node), else one of another epoch by
/// the same members and the same roller, found at the node: a roll copies the committee's member table into the tables
/// it writes, so a table of a later or earlier epoch of an unchanged committee rolled by the same key is the same table
/// from another `from`. `Err`: why there is none.
pub(crate) fn table_for<T: Transport>(given: &[OLive<EpochTable>], committee: &[u8; 32], t0: i64, mut node: Option<&mut Node<T>>, net: Network) -> Result<OLive<EpochTable>, String> {
    let ours: Vec<&OLive<EpochTable>> = given.iter().filter(|t| t.id.map(|h| h.as_bytes()) == Some(*committee)).collect();
    if ours.is_empty() {
        return Err("no epoch table of the committee is given (--epoch-table FILE): its member table says whose posts make a price".into());
    }
    for t in ours.iter().filter(|t| t.s.covers(t0)) {
        match node.as_deref_mut() {
            None => return Ok((*t).clone()),
            Some(n) => {
                if let Some(l) = table_at(n, &t.s, committee, net)? {
                    return Ok(l);
                }
            }
        }
    }
    let Some(n) = node else {
        return Err(format!("no epoch table given covers DAA {t0} (and without a node no other epoch's is looked for)"));
    };
    // (A roll to `nf` writes tables of the window [nf - E, nf + E), two epochs wide (docs/RESEARCH-COMMITTEE-ONCHAIN.md
    // 10.1): the rolls whose windows hold t0 are those to the epoch that holds it and to the one after. Each by any
    // roller the tables known name, or by a member: live run 46.)
    let more: Vec<[u8; 32]> = ours.iter().map(|t| t.s.pay).collect();
    let mut cands: Vec<EpochTable> = vec![];
    for t in &ours {
        let e = (t.s.until - t.s.from) / 2;
        if e <= 0 {
            continue;
        }
        let k = (t0 - t.s.from).div_euclid(e);
        for j in [k - 1, k] {
            let p = EpochTable { from: t.s.from + j * e, until: t.s.until + j * e, ..t.s };
            if !p.covers(t0) {
                continue;
            }
            for pay in pays_for(&p.members, p.pay, &more) {
                let x = EpochTable { pay, ..p };
                if !cands.contains(&x) {
                    cands.push(x);
                }
            }
        }
    }
    if let Some(l) = first_table_at(n, &cands, committee, net)? {
        return Ok(l);
    }
    Err(format!("no epoch table of the committee covers DAA {t0} at the node: its epoch was not rolled, it was rolled with other members than the tables given (or by a roller neither they nor a member's key name), or its tables retired"))
}

/// The keys a roll may have named as its tables' payee (`pay`), for a table of the members `members`: `first`, then
/// those of `more`, then each member's key (a member's loop rolls with its own key as the payee, `roll_duty`), each once.
/// Live run 46: the members took turns rolling, and a reader that had read no roll's transaction knew none of the keys
/// their tables name, so it found neither the epoch tables nor the day table of a time.
pub(crate) fn pays_for(members: &kpf_protocol::committee::Table, first: [u8; 32], more: &[[u8; 32]]) -> Vec<[u8; 32]> {
    let mut v = vec![first];
    for k in more.iter().copied().chain(members.iter().filter(|m| m.taken()).map(|m| m.key)) {
        if !v.contains(&k) {
            v.push(k);
        }
    }
    v
}

/// The first of the epoch tables `cands` that stands at the node under `committee`'s id: their addresses listed together
/// (one listing where none stands), then each that may be among what was listed read as `table_at` reads it, in order.
pub(crate) fn first_table_at<T: Transport>(n: &mut Node<T>, cands: &[EpochTable], committee: &[u8; 32], net: Network) -> R<Option<OLive<EpochTable>>> {
    let addrs: Vec<String> = cands.iter().map(|t| p2sh_address(&CObj::EpochTable(*t).redeem(), net)).collect();
    let hits: Vec<_> = n.utxos(&addrs)?.into_iter().filter(|u| u.covenant_id.map(|c| c.as_bytes()) == Some(*committee)).collect();
    if hits.is_empty() {
        return Ok(None);
    }
    for t in cands {
        let spk = CObj::EpochTable(*t).spk();
        if hits.iter().any(|u| u.spk.as_ref().is_none_or(|s| *s == spk)) {
            if let Some(l) = table_at(n, t, committee, net)? {
                return Ok(Some(l));
            }
        }
    }
    Ok(None)
}

// ---------------------------------------------------------------- a member's journal of posts

/// Where a member's posts are kept: beside its key file, as the journal of what it signed.
pub(crate) fn journal_path(key_path: &str) -> PathBuf {
    PathBuf::from(format!("{key_path}.posted.jsonl"))
}

/// The lines of a member's journal of posts, but those of a post the node refused.
pub(crate) fn journal(key_path: &str) -> Vec<Value> {
    let all: Vec<Value> = std::fs::read_to_string(journal_path(key_path)).unwrap_or_default().lines().filter_map(|l| serde_json::from_str(l).ok()).collect();
    let failed: HashSet<String> = all.iter().filter_map(|l| l["failed"].as_str().map(str::to_owned)).collect();
    all.into_iter().filter(|l| l["failed"].is_null() && l["txid"].as_str().is_none_or(|t| !failed.contains(t))).collect()
}

/// A post the node refused, said in the journal: its records were never published.
pub(crate) fn journal_failed(key_path: &str, txid: &str) {
    use std::io::Write as _;
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(journal_path(key_path)) {
        let _ = writeln!(f, "{}", json!({ "failed": txid }));
    }
}

/// The prices the key already published for `market` at `t0` of `committee`: in its journal, and in the posts read.
pub(crate) fn published(key_path: &str, seen: &[Seen], key: &[u8; 32], committee: &[u8; 32], market: &[u8; 32], t0: i64) -> Vec<i64> {
    let (jc, jm) = (to_hex(committee), to_hex(market));
    let mut v: Vec<i64> = journal(key_path).iter().filter(|l| l["committee"].as_str() == Some(jc.as_str()) && l["market"].as_str() == Some(jm.as_str()) && l["t0"].as_i64() == Some(t0)).filter_map(|l| l["price"].as_i64()).collect();
    for s in seen.iter().filter(|s| s.post.committee == *committee) {
        v.extend(s.post.records.iter().filter(|r| r.market == *market && r.sp.t0 == t0 && r.sp.key == *key).map(|r| r.sp.price));
    }
    v.sort();
    v.dedup();
    v
}

/// What the member's posts of `market` paid from `from` on, by its journal (a post's fee is on its first record's line):
/// a budget a market (review IR13, IR13-4).
pub(crate) fn spent_since(key_path: &str, market: &[u8; 32], from: u64) -> u64 {
    let m = to_hex(market);
    journal(key_path).iter().filter(|l| l["daa"].as_u64().is_some_and(|d| d >= from) && l["market"].as_str() == Some(m.as_str())).filter_map(|l| l["fee"].as_u64()).sum()
}

/// Writes the post's records into the member's journal, before the transaction leaves the tool (a post nobody recorded is
/// the risk: after a restart the member reads it first).
pub(crate) fn journal_post(key_path: &str, post: &Post, txid: &str, fee: u64, daa: u64) -> R<()> {
    use std::io::Write as _;
    let p = journal_path(key_path);
    let mut f = std::fs::OpenOptions::new().create(true).append(true).open(&p).map_err(|x| format!("{}: {x} (the member's journal of posts must be writable: nothing is posted without it)", p.display()))?;
    for (k, r) in post.records.iter().enumerate() {
        // (The post's fee is written on its first record alone.)
        writeln!(f, "{}", json!({ "committee": to_hex(&post.committee), "market": to_hex(&r.market), "t0": r.sp.t0, "price": r.sp.price, "txid": txid, "fee": if k == 0 { fee } else { 0 }, "daa": daa })).map_err(|x| x.to_string())?;
    }
    Ok(())
}

/// The records of `seen` of `committee`, each verifying, each once.
pub(crate) fn records_of(seen: &[Seen], committee: &[u8; 32]) -> Vec<Record> {
    let mut v: Vec<Record> = vec![];
    for s in seen.iter().filter(|s| s.post.committee == *committee) {
        for r in s.post.verified() {
            if !v.contains(&r) {
                v.push(r);
            }
        }
    }
    v
}

/// A signed price as `price sign` writes it, for a proof against a member read from posts (`member forfeit` takes two).
pub(crate) fn proof_files(dir: &Path, committee: &[u8; 32], a: &Record, b: &Record) -> R<(PathBuf, PathBuf)> {
    let k8 = &to_hex(&a.sp.key)[..8];
    let pa = dir.join(format!("proof-{k8}-{}-a.json", a.sp.t0));
    let pb = dir.join(format!("proof-{k8}-{}-b.json", a.sp.t0));
    write_json(&pa, &crate::ccmds::price_json(&a.sp, committee, &a.market))?;
    write_json(&pb, &crate::ccmds::price_json(&b.sp, committee, &b.market))?;
    Ok((pa, pb))
}

/// The file `member run` keeps the signed price of `t0` in: `price-T0-KEY8-MARKET8.json`, the market named (review IR13,
/// IR13-9: one key's two markets in one folder overwrote each other's `price-T0-KEY8.json`).
pub(crate) fn kept_name(t0: i64, key: &[u8; 32], market: &[u8; 32]) -> String {
    format!("price-{t0}-{}-{}.json", &to_hex(key)[..8], &to_hex(market)[..8])
}

/// The signed prices of a member's journal of signing kept in `dir` (what `member run` keeps: `kept_name`, or the
/// name of before, `price-T0-KEY8.json`, where its market is this one).
pub(crate) fn kept(dir: &Path, key: &[u8; 32], committee: &[u8; 32], market: &[u8; 32], t0: i64) -> Option<SignedPrice> {
    [kept_name(t0, key, market), format!("price-{t0}-{}.json", &to_hex(key)[..8])].iter().find_map(|name| crate::ccmds::price_from(&dir.join(name).display().to_string(), committee, market).ok().filter(|t| t.key == *key && t.t0 == t0))
}

/// The file of a reader's log, in its folder.
pub(crate) const LOG: &str = "posts-chain.json";

/// The committee of the file `path` as it stands at the node: the file's, or (it was rolled since, by this member's loop
/// or another's) the committee a roll of it by some epochs wrote, found at the node under the committee's id. `Err`
/// where neither stands: another changed its members, and its newest file is needed.
pub(crate) fn committee_live(path: &str, node: &mut crate::tcmds::N, net: Network, now: i64) -> R<OLive<kpf_protocol::committee::Committee>> {
    let mut b = crate::args::Args::default();
    b.set("committee", path);
    match crate::ccmds::committee_of(&b, "committee", node, net) {
        Ok(c) => return Ok(c),
        Err(x) if node.is_none() => return Err(x),
        Err(_) => {}
    }
    let c0 = crate::ccmds::committee_of(&b, "committee", &mut None, net)?;
    let id = c0.id.ok_or("the committee's file carries no covenant id")?;
    let n = node.as_mut().expect("a node");
    // (Its rolls by every number of epochs up to the present's, in few listings: live run W3, a file 182 epochs old.)
    if let Some((r, _, u)) = crate::cfollow::roll_standing(n, &c0.s, &id.as_bytes(), now.max(0) as u64, net)? {
        return Ok(OLive { s: r, value: u.amount, id: Some(id), op: u.op, daa: u.daa });
    }
    Err(format!("{path}: the committee is not at the node as this file says, nor as a roll of it wrote it: its members changed since; give its newest file"))
}

/// The forfeit of the key that signed the two records (one market, one time, two prices): of the member of the committee
/// followed on chain (`followed`, review IR13, IR13-2) or of a committee file of `--committee` that holds the key, else of
/// an unbonding stake of `--exit` of that key; paid by `coin`. `None`: no committee or file of either holds that key.
#[allow(clippy::too_many_arguments)]
pub(crate) fn forfeit_built(a: &crate::args::Args, node: &mut crate::tcmds::N, net: Network, committee: &[u8; 32], ra: &Record, rb: &Record, coin: &kpf_protocol::tx::KeyUtxo, funder: [u8; 32], rate: u64, now: i64, followed: Option<&OLive<kpf_protocol::committee::Committee>>) -> R<Option<kpf_protocol::oracle_build::OBuilt>> {
    let files: Vec<R<OLive<kpf_protocol::committee::Committee>>> = followed.cloned().map(Ok).into_iter().chain(a.all("committee").into_iter().map(|f| committee_live(f, node, net, now))).collect();
    for c in files {
        let Ok(c) = c else { continue };
        if c.id.map(|h| h.as_bytes()) != Some(*committee) {
            continue;
        }
        let Some(i) = c.s.members.iter().position(|m| m.taken() && m.key == ra.sp.key) else { continue };
        let (b, _) = kpf_protocol::committee_build::forfeit_member(&c, i, &ra.market, &ra.sp, &rb.sp, std::slice::from_ref(coin), &funder, rate).map_err(crate::cmds::e)?;
        println!("member {i} of the committee {} holds the key: its stake is forfeited, a tenth to the funder", &to_hex(committee)[..16]);
        return Ok(Some(b));
    }
    for f in a.all("exit") {
        let mut b = crate::args::Args::default();
        b.set("exit", f);
        let Ok(x) = crate::ccmds::exit_of(&b, "exit", node, net) else { continue };
        if x.s.key != ra.sp.key || x.id.map(|h| h.as_bytes()) != Some(*committee) {
            continue;
        }
        let bb = kpf_protocol::committee_build::forfeit_exit(&x, &ra.market, &ra.sp, &rb.sp, std::slice::from_ref(coin), &funder, rate).map_err(crate::cmds::e)?;
        println!("the unbonding stake {f} holds the key: it is forfeited, a tenth to the funder");
        return Ok(Some(bb));
    }
    Ok(None)
}

// ---------------------------------------------------------------- a member's loop: `member run --answer`

/// What a member's loop answers with (`member run --answer`).
pub(crate) struct Member<'a> {
    /// The command's arguments: `--submit`, `--out-dir`, `--fee-rate`, `--node`.
    pub a: &'a crate::args::Args,
    pub net: Network,
    pub key_path: &'a str,
    pub keys: kpf_protocol::tx::KeySet,
    pub key: [u8; 32],
    pub m: &'a kpf_protocol::cmarket::CMarket,
    /// The market it signs and answers: its market file's, or a token's (`member run --token-market`), of that file's
    /// committee.
    pub market: [u8; 32],
    /// Where its signed prices are kept (`--dir`), with its log and its journals of what it saw.
    pub dir: PathBuf,
    pub libs: Vec<[u8; 32]>,
    /// What its posts may pay a day, in sompi (`--post-max`).
    pub post_max: u64,
    /// The epoch tables given (`--epoch-table`) and those its own rolls wrote.
    pub tables: std::cell::RefCell<Vec<OLive<EpochTable>>>,
    /// The committee's newest file (`--committee`, then what its own roll wrote).
    pub committee: std::cell::RefCell<Option<String>>,
    /// The change of its own sends of this process, spent by its next ones before the node lists it.
    pub change: std::cell::RefCell<Vec<kpf_protocol::tx::KeyUtxo>>,
    /// `--post-days` (docs/DESIGN-OPTIONS.md 2.8, 1; step O0): the length of a day (864,000 DAA, or a shorter one of a
    /// measurement, `--day-daa`) at whose market's hour it posts its kept signature unasked.
    pub days: Option<i64>,
    /// The days of its market it said it could not post, once each.
    pub told: std::cell::RefCell<HashSet<i64>>,
    /// `--day-notes` (docs/DESIGN-OPTIONS.md 2.8, 6 and 8.2, 5; step O1): it writes the day note of its market's day by
    /// spending that day's table once the posts reach the quorum.
    pub notes: bool,
}

/// How far back a member's loop with `--post-days` posts a day of its market it has not posted (ten minutes; it keeps
/// 200 grid times).
pub(crate) const DAY_POST_BACK: i64 = 6_000;
/// What a day of the market asks in a member's round, where a dispute names itself.
const DAY_ASKED: &str = "the day of its market (unasked)";
/// How long after a day a member's loop says it holds no kept signature of it (thirty seconds: it signs a time 20 DAA
/// after it, `--lag`).
const DAY_QUIET: i64 = 300;

/// What a member's loop did in one round of answers.
#[derive(Default, Debug)]
pub(crate) struct Round {
    pub posts: usize,
    pub records: usize,
}

impl Member<'_> {
    fn submit(&self) -> bool {
        self.a.has("submit")
    }

    fn rate(&self) -> u64 {
        crate::ocmds::rate(self.a).unwrap_or(kpf_protocol::tx::MIN_FEE_RATE)
    }

    /// The member key's own coins at the node, but those a waiting transaction spends and those `spent`.
    fn coins(&self, n: &mut Node<crate::node::WsTransport>, spent: &HashSet<TransactionOutpoint>) -> R<Vec<kpf_protocol::tx::KeyUtxo>> {
        let me = p2pk_address(&self.key, self.net);
        let busy = n.waiting_spends(std::slice::from_ref(&me)).unwrap_or_default();
        let listed = crate::files::funding_utxos(&n.utxos(std::slice::from_ref(&me))?, &self.key);
        let mut v: Vec<_> = listed.iter().filter(|c| !spent.contains(&c.outpoint) && !busy.contains(&format!("{}:{}", c.outpoint.transaction_id, c.outpoint.index))).cloned().collect();
        // (The change of its own sends that wait: taken until the node lists it, and while nothing spends it.)
        self.change.borrow_mut().retain(|c| !listed.iter().any(|l| l.outpoint == c.outpoint) && !busy.contains(&format!("{}:{}", c.outpoint.transaction_id, c.outpoint.index)));
        v.extend(self.change.borrow().iter().filter(|c| !spent.contains(&c.outpoint)).cloned());
        v.sort_by_key(|c| std::cmp::Reverse(c.amount));
        Ok(v)
    }

    /// Signs, verifies, writes and (with `--submit`) sends a transaction of the member's own key.
    fn send(&self, node: &mut crate::tcmds::N, title: &str, b: &kpf_protocol::oracle_build::OBuilt) -> R<kpf_protocol::oracle_build::OSigned> {
        let sg = b.sign(&self.keys).map_err(crate::cmds::e)?;
        crate::ocmds::finish_signed(self.a, title, &sg, self.net, node, self.submit()).map_err(|x| self.orphaned(x))?;
        self.kept_change(&sg.tx);
        Ok(sg)
    }

    /// A send refused as an orphan spent a kept change the node no longer has (its transaction dropped from the node's
    /// waiting ones, live run 42): the kept change is let go, and the next round spends a coin the node lists.
    fn orphaned(&self, x: String) -> String {
        if x.contains("orphan") {
            self.change.borrow_mut().clear();
        }
        x
    }

    /// The outputs of `tx` that pay the member's key alone, kept as its change; what `tx` spent of it, gone.
    fn kept_change(&self, tx: &Transaction) {
        if !self.submit() {
            return;
        }
        let spk = kpf_protocol::tx::p2pk_spk(&self.key);
        let mut c = self.change.borrow_mut();
        c.retain(|x| !tx.inputs.iter().any(|i| i.previous_outpoint == x.outpoint));
        for (k, o) in tx.outputs.iter().enumerate() {
            if o.script_public_key == spk && o.covenant.is_none() {
                c.push(kpf_protocol::tx::KeyUtxo { outpoint: TransactionOutpoint { transaction_id: tx.id(), index: k as u32 }, amount: o.value, daa: 0, key: self.key });
            }
        }
    }

    fn rolled_path(&self) -> PathBuf {
        PathBuf::from(format!("{}.rolled.jsonl", self.key_path))
    }

    /// The committee followed on chain from the member's folder, its `--committee` file and its tables (review IR13,
    /// IR13-2); what it says of a change, said.
    pub(crate) fn follow(&self, node: &mut crate::tcmds::N, log: &ChainLog, now: u64) -> crate::cfollow::Followed {
        if node.is_none() {
            return Default::default();
        }
        // (Live run 37: a file written before its transaction was accepted holds no DAA; it is read with the node, and
        // one that cannot be read is said: without it the committee is looked for in every block of the log.)
        let mut anchors: Vec<OLive<kpf_protocol::committee::Committee>> = vec![];
        let file = self.committee.borrow().clone();
        for p in file.iter() {
            match committee_file_at(p, node, self.net) {
                Ok(c) => anchors.push(c),
                Err(x) => println!("the committee's file {p} is not read ({x}): the committee is looked for in the chain read instead, which takes longer"),
            }
        }
        let Some(n) = node.as_mut() else { return Default::default() };
        let f = crate::cfollow::follow(n, log, self.net, &self.dir, &self.m.committee_id, &anchors, &self.tables.borrow(), now);
        for s in &f.said {
            println!("{s}");
        }
        f
    }

    /// The epoch tables the member knows: those given and of its rolls, and those of the committee followed on chain.
    pub(crate) fn tables_with(&self, f: &crate::cfollow::Followed) -> Vec<OLive<EpochTable>> {
        let mut v = self.tables.borrow().clone();
        v.extend(f.tables.iter().cloned());
        v
    }
}

/// The committee of a committee file, as the file says it (no node asked).
pub(crate) fn committee_file(path: &str, net: Network) -> Option<OLive<kpf_protocol::committee::Committee>> {
    // (Live run 37: a file written before its transaction was accepted holds no DAA; it is read all the same.)
    committee_file_at(path, &mut None, net).ok()
}

/// The committee of a committee file, its DAA read from the node `node` where the file holds none. Where the node no
/// longer lists it (a roll spent it before its DAA was written in the file), the file alone, its DAA taken as unknown
/// (0): the follower looks for its rolls at their addresses, which needs no DAA (live run 37).
pub(crate) fn committee_file_at(path: &str, node: &mut crate::tcmds::N, net: Network) -> R<OLive<kpf_protocol::committee::Committee>> {
    let mut b = crate::args::Args::default();
    b.set("committee", path);
    if let Ok(c) = crate::ccmds::committee_of(&b, "committee", &mut None, net) {
        return Ok(c);
    }
    match crate::ccmds::committee_of(&b, "committee", node, net) {
        Ok(c) => Ok(c),
        Err(x) => {
            let v = read_json(path).map_err(|_| x.clone())?;
            let redeem = v.get("redeem").and_then(Value::as_str).ok_or_else(|| x.clone())?;
            let Ok(CObj::Committee(c)) = CObj::decode(&kpf_protocol::error::from_hex(redeem).map_err(|_| x.clone())?) else { return Err(x) };
            let op = v.get("outpoint").ok_or_else(|| x.clone())?;
            let txid = kpf_protocol::error::hex32(op.get("txid").and_then(Value::as_str).ok_or_else(|| x.clone())?).map_err(|_| x.clone())?;
            let index = op.get("index").and_then(Value::as_u64).ok_or_else(|| x.clone())? as u32;
            let id = v.get("covenantId").and_then(Value::as_str).and_then(|h| kpf_protocol::error::hex32(h).ok()).map(kaspa_consensus_core::Hash::from_bytes);
            let value = v.get("amount").and_then(Value::as_u64).unwrap_or(0);
            Ok(OLive { s: c, value, id, op: TransactionOutpoint { transaction_id: kaspa_consensus_core::tx::TransactionId::from_bytes(txid), index }, daa: 0 })
        }
    }
}

/// One round of a member's answers (items 1 and 2 of docs/RESEARCH-COMMITTEE-ONCHAIN.md 7.2): the epoch rolled where
/// no table covers the present, the tables its rolls wrote retired once they may be; then the disputes of its libraries
/// read (waiting, and in the chain of its log), and for each that disputes a price of its market (its own transaction
/// says a price point; its hint names the committee, the market and the time) within the dispute's period: its kept
/// signature of that time, where it holds one and its key is in that time's epoch table, posted once a market and a
/// time (several records in one post), within `--post-max` a day. Its own posts are read first, waiting and in the
/// chain, and its journal: a time it posted is never posted again, and a price it did not sign at the time is never
/// signed.
pub(crate) fn answer_round(mb: &Member, node: &mut crate::tcmds::N, now: u64) -> R<Round> {
    let committee = mb.m.committee_id;
    let market = mb.market;
    let mut out = Round::default();
    let log = {
        let n = node.as_mut().ok_or("--answer reads the chain: give --node URL")?;
        ChainLog::at(&mb.dir.join(LOG), n, now)?
    };
    // (The committee followed on chain, whatever files the member began with: review IR13, IR13-2.)
    let followed = mb.follow(node, &log, now);
    roll_duty(mb, node, now, &followed);
    let tables = mb.tables_with(&followed);
    let n = node.as_mut().ok_or("--answer reads the chain: give --node URL")?;
    let since = now.saturating_sub(KEEP_DAA);
    let disputes = disputes_of(n, &log, mb.net, &mb.libs, since)?;
    let mut asked: Vec<(i64, String)> = vec![];
    for s in &disputes {
        let what = format!("the dispute {} ({} of the library {}, kind {} of DAA {})", &s.id[..16.min(s.id.len())], s.d.script, &to_hex(&s.lib)[..16], s.d.kind, s.d.t0);
        if !s.d.asks_price() {
            println!("passed over: {what} disputes {}: it asks no post", match s.d.point { Some(0) => "an end".to_string(), Some(p) if p % 2 == 1 => format!("a row (point {p})"), Some(p) => format!("the point {p}, no price of a position"), None => "a whole statement".to_string() });
            continue;
        }
        // (A price point is answered until it may lapse: its period, or P_PRICE where that is longer.)
        if s.daa.is_some_and(|d| d as i64 + s.d.dispute_period.max(kpf_protocol::thin::P_PRICE) <= now as i64) {
            continue;
        }
        // (The market of the leg disputed: the statement's legs, held to its own transaction, whatever the hint says.
        // Where those are not read, nothing is posted: a hint alone is the disputer's word, and a post on it spends a
        // member's budget for any market a griefer names (review IR13, IR13-4).)
        let (c, m) = match market_read(n, &log, s) {
            Ok((c, m, from)) => {
                match s.ask {
                    Some(a) if a.committee != c || a.market != m || a.t0 != s.d.t0 => println!("{what}: its hint names the market {} of DAA {}; the statement's legs (read from {from}, held to its own transaction) say the market {}: the statement's is taken", &to_hex(&a.market)[..16], a.t0, &to_hex(&m)[..16]),
                    _ => println!("{what}: its market {} read from the statement's legs ({from}), held to its own transaction", &to_hex(&m)[..16]),
                }
                (c, m)
            }
            Err(why) => {
                let hint = s.ask.map(|a| format!(" (its hint names the market {} of DAA {})", &to_hex(&a.market)[..16], a.t0)).unwrap_or_default();
                println!("passed over: {what} disputes a price whose market is not read{hint}: {why}; a hint alone is not believed, and no post is paid on it");
                continue;
            }
        };
        if c != committee || m != market {
            continue;
        }
        if !asked.iter().any(|(t, _)| *t == s.d.t0) {
            asked.push((s.d.t0, s.id.clone()));
            seen_line(&mb.dir, "disputed.jsonl", json!({ "committee": to_hex(&committee), "market": to_hex(&market), "t0": s.d.t0, "daa": s.d.t0 }));
        }
    }
    // (Options, step O0: docs/DESIGN-OPTIONS.md 2.8, 1 and 8.2, 2. With --post-days, each grid time of the last ten
    // minutes that is a day of its market is asked of the member unasked, as a dispute asks it: its kept signature of it
    // posted once. A day it cannot post is said once.)
    if let Some(len) = mb.days {
        for d in kpf_protocol::options::days_between(&market, now as i64 - DAY_POST_BACK, now as i64, len) {
            // (A day its journal says it posted is not read at the node again.)
            if !asked.iter().any(|(t, _)| *t == d) && published(mb.key_path, &[], &mb.key, &committee, &market, d).is_empty() {
                asked.push((d, DAY_ASKED.to_string()));
            }
        }
    }
    if asked.is_empty() {
        if mb.notes {
            day_notes_duty(mb, node, &log, &tables, now);
        }
        return Ok(out);
    }
    asked.sort();
    let first = asked.iter().map(|(t, _)| *t).min().unwrap_or(0).max(0) as u64;
    let mine = posts_of(n, &log, mb.net, &[mb.key], first)?;
    let mut records = vec![];
    for (t0, did) in &asked {
        let day = did == DAY_ASKED;
        // (A day's line is said once; a day just passed whose signature is not kept yet says nothing.)
        let say = |line: String| {
            if !day || mb.told.borrow_mut().insert(*t0) {
                println!("{line}");
            }
        };
        let Some(sp) = kept(&mb.dir, &mb.key, &committee, &market, *t0) else {
            if !day || now as i64 - t0 > DAY_QUIET {
                say(format!("not posted for DAA {t0} ({}): no kept signature of that time in {} (a member that was not signing then has none, and never signs a past time anew)", if day { DAY_ASKED.to_string() } else { format!("disputed by {}", &did[..16.min(did.len())]) }, mb.dir.display()));
            }
            continue;
        };
        let before = published(mb.key_path, &mine, &mb.key, &committee, &market, *t0);
        if before == [sp.price] {
            if !day {
                println!("posted already: its price {} KAS of DAA {t0} (read from its journal and the chain): not posted again", crate::args::fmt_kas(sp.price as i128));
            }
            continue;
        }
        if !before.is_empty() {
            say(format!("NOT POSTED: this key published {:?} for DAA {t0} and keeps {}: a second price for one time is proof against the member", before, sp.price));
            continue;
        }
        match table_for(&tables, &committee, *t0, Some(&mut *n), mb.net) {
            Ok(t) if t.s.members.iter().any(|x| x.taken() && x.key == mb.key) => {
                if day {
                    println!("the day of its market at DAA {t0}: its kept signature posted unasked (docs/DESIGN-OPTIONS.md 2.8, 1)");
                }
                records.push(Record { market, sp })
            }
            Ok(t) => say(format!("not posted for DAA {t0}: this key is not in the epoch table of its epoch [{}, {}): a signature of it adds no weight", t.s.from, t.s.until)),
            Err(x) => say(format!("not posted for DAA {t0}: {x}")),
        }
    }
    let spent: HashSet<TransactionOutpoint> = HashSet::new();
    for chunk in records.chunks(kpf_protocol::post::RECORDS_MAX) {
        let post = Post { committee, records: chunk.to_vec() };
        let coin = {
            let n = node.as_mut().expect("a node");
            mb.coins(n, &spent)?.into_iter().next().ok_or_else(|| format!("no coin of the member's key {} at the node: a post spends one of its own", p2pk_address(&mb.key, mb.net)))?
        };
        let b = kpf_protocol::post::post_tx(&coin, &post, mb.rate()).map_err(crate::cmds::e)?;
        let sg = b.sign(&mb.keys).map_err(crate::cmds::e)?;
        // (A budget a market: a stream of disputes in one market spends nothing of another's, review IR13, IR13-4.)
        let paid = spent_since(mb.key_path, &market, now.saturating_sub(DAY_DAA));
        if paid + sg.fee > mb.post_max {
            println!("NOT POSTED: the posts of the last day of the market {} paid {} KAS, and this one {} KAS more is beyond --post-max {} KAS a day a market", &to_hex(&market)[..16], crate::args::fmt_kas(paid as i128), crate::args::fmt_kas(sg.fee as i128), crate::args::fmt_kas(mb.post_max as i128));
            break;
        }
        let id = sg.tx.id().to_string();
        if mb.submit() {
            journal_post(mb.key_path, &post, &id, sg.fee, now)?;
        }
        let times: Vec<String> = chunk.iter().map(|r| r.sp.t0.to_string()).collect();
        if let Err(x) = crate::ocmds::finish_signed(mb.a, &format!("price post: {} record(s), DAA {}", chunk.len(), times.join(", ")), &sg, mb.net, node, mb.submit()) {
            if mb.submit() {
                journal_failed(mb.key_path, &id);
            }
            return Err(mb.orphaned(x));
        }
        mb.kept_change(&sg.tx);
        let _ = coin;
        out.posts += 1;
        out.records += chunk.len();
    }
    // (What every member posted of the times asked, as read: `committee show` reads it.)
    let n = node.as_mut().expect("a node");
    if let Ok(t) = table_for(&tables, &committee, asked[0].0, Some(&mut *n), mb.net) {
        let keys: Vec<[u8; 32]> = t.s.members.iter().filter(|x| x.taken()).map(|x| x.key).collect();
        if let Ok(all) = posts_of(n, &log, mb.net, &keys, first) {
            let records = records_of(&all, &committee);
            for r in &records {
                if asked.iter().any(|(t, _)| *t == r.sp.t0) && r.market == market {
                    seen_line(&mb.dir, "posts-seen.jsonl", json!({ "committee": to_hex(&committee), "market": to_hex(&market), "t0": r.sp.t0, "key": to_hex(&r.sp.key), "price": r.sp.price }));
                }
            }
            // (Item 4: two prices of one key read here too: their proof written, and the forfeit sent where the loop
            // holds the committee's file.)
            for (x, y) in kpf_protocol::post::twice(&committee, &records) {
                if let Err(e) = member_forfeit(mb, node, &x, &y, now, followed.c.as_ref()) {
                    println!("the forfeit of the key {} (two prices for DAA {}) was not sent: {e}", &to_hex(&x.sp.key)[..16], x.sp.t0);
                }
            }
        }
    }
    if mb.notes {
        day_notes_duty(mb, node, &log, &tables, now);
    }
    Ok(out)
}

/// What `day_note_due` finds of the day note of a market at a day.
pub(crate) enum DayNoteDue {
    /// The note's writing, built: the members' posts of the day reach the quorum and no note of the market stands.
    Built(kpf_protocol::oracle_build::OBuilt, kpf_protocol::committee::DayNote),
    /// A note of the market is written already (the day table was spent for one of it).
    Written,
    /// Nothing to write this round: the posts reach no quorum yet, another writing of the table waits at the node, or the
    /// table's writings are not all read back (said).
    Wait(Option<String>),
}

/// The day note of `market` at `d` (docs/DESIGN-OPTIONS.md 2.8, 6), as a member's loop (`--day-notes`) and a
/// participant's loop (job `days`, 8.1, 4) write it: the members' posts of the day read (the members of the epoch table of
/// `d`); where they reach the quorum, the day table of that time found at the node by the members of the tables known,
/// and its writing built, paid by the coins `coins` gives (asked only then), its change to `change_to`. A day table at the
/// first output was written again by a note's writing (a roll writes it after the committee and its epoch tables), and
/// markets of one hour share the table, so the writings are read back (`ccmds::day_notes_found`): a note of this market
/// among them is `Written`; notes of other markets of the hour alone leave this one to write; writings not all read back
/// (the newest not yet at its chain block, live run 44: a second note of 1 KAS) wait for the next round. Another writing
/// that waits at the node spends the same table: `Wait`.
#[allow(clippy::too_many_arguments)]
pub(crate) fn day_note_due<T: Transport>(n: &mut Node<T>, log: &ChainLog, tables: &[OLive<EpochTable>], committee: &[u8; 32], market: &[u8; 32], d: i64, net: Network, coins: &mut dyn FnMut(&mut Node<T>) -> R<Vec<kpf_protocol::tx::KeyUtxo>>, change_to: &[u8; 32], rate: u64) -> R<DayNoteDue> {
    let table = table_for(tables, committee, d, Some(&mut *n), net)?;
    let keys: Vec<[u8; 32]> = table.s.members.iter().filter(|x| x.taken()).map(|x| x.key).collect();
    let seen = posts_of(n, log, net, &keys, d.max(0) as u64)?;
    let signed = kpf_protocol::post::of_table(&table.s, committee, market, d, &records_of(&seen, committee));
    if Attestation::collect(&table.s, committee, market, d, &signed).is_err() {
        return Ok(DayNoteDue::Wait(None));
    }
    let mut known = tables.to_vec();
    known.push(table);
    let day = crate::ccmds::day_table_found(n, &known, committee, d, net)?.ok_or(format!("the posts of the day DAA {d} reach the quorum and no day table of it is at the node: no roll wrote it (the committee was not rolled in that time's epoch, or its exit is shorter than a day table's life)"))?;
    // (A day table at the first output was written again by a day note's writing: a roll writes it after the committee
    // and its epoch tables. That day has its note; one more keeps 1 KAS more for good and adds nothing (live run 43: four
    // members wrote four notes of one day).)
    // (Markets of one hour share the day table: the writing read back must be of this market's note; notes of other
    // markets of the hour alone leave this one to write. Where the writings are not all read back (the newest not yet at
    // its chain block, live run 44: a second note of 1 KAS), the round waits and reads again.)
    if day.op.index == 0 {
        let found = crate::ccmds::day_notes_found(n, log, &known, committee, market, d, net)?;
        if !found.notes.is_empty() {
            return Ok(DayNoteDue::Written);
        }
        if !found.whole {
            return Ok(DayNoteDue::Wait(Some(format!("the day table was spent for a note, not all of its writings read back ({}): read again next round", found.said.unwrap_or_default()))));
        }
        println!("the day of the market {} at DAA {d}: the day table was spent for notes of other markets of its hour alone: this market's is written", &to_hex(market)[..16]);
    }
    // (Another writing that waits at the node spends the same day table.)
    if n.waiting_spends(&[p2sh_address(&CObj::DayTable(day.s).redeem(), net)]).unwrap_or_default().contains(&format!("{}:{}", day.op.transaction_id, day.op.index)) {
        return Ok(DayNoteDue::Wait(None));
    }
    let coins = coins(n)?;
    let (b, note) = crate::ccmds::day_note_built(&day, market, &signed, &coins, change_to, rate)?;
    Ok(DayNoteDue::Built(b, note))
}

/// The file a member's loop marks a day note it wrote with (`day-note-D-MARKET8.written`): one note a day a loop.
fn day_note_mark(dir: &Path, d: i64, market: &[u8; 32]) -> PathBuf {
    dir.join(format!("day-note-{d}-{}.written", &to_hex(market)[..8]))
}

/// `member run --post-days --day-notes` (docs/DESIGN-OPTIONS.md 2.8, 6; step O1): for each day of its market in the last
/// ten minutes it has not written a note of, the members' posts of that day read; where they reach the quorum, the day
/// note written by spending the day table of that time (found at the node by the members of its epoch's table), paid by
/// the member's key, once (a mark in its folder); the note's file written to its folder (`--dir`) as well as to the out
/// dir. Said, never an error of the round.
fn day_notes_duty(mb: &Member, node: &mut crate::tcmds::N, log: &ChainLog, tables: &[OLive<EpochTable>], now: u64) {
    let (committee, market) = (mb.m.committee_id, mb.market);
    if mb.days != Some(kpf_protocol::options::DAY_DAA) {
        return;
    }
    for d in kpf_protocol::options::days_between(&market, now as i64 - DAY_POST_BACK, now as i64, kpf_protocol::options::DAY_DAA) {
        let mark = day_note_mark(&mb.dir, d, &market);
        if mark.exists() {
            continue;
        }
        if node.is_none() {
            return;
        }
        let r = (|| -> R<Option<()>> {
            let n = node.as_mut().expect("a node");
            let mut coins_of = |n: &mut Node<crate::node::WsTransport>| -> R<Vec<kpf_protocol::tx::KeyUtxo>> {
                let mut coins = vec![];
                for c in mb.coins(n, &HashSet::new())? {
                    if coins.iter().map(|x: &kpf_protocol::tx::KeyUtxo| x.amount).sum::<u64>() >= (kpf_protocol::committee::DAY_NOTE_VALUE + 10_000_000) as u64 || coins.len() >= ROLL_COINS_MAX {
                        break;
                    }
                    coins.push(c);
                }
                Ok(coins)
            };
            let (b, note) = match day_note_due(n, log, tables, &committee, &market, d, mb.net, &mut coins_of, &mb.key, mb.rate())? {
                DayNoteDue::Built(b, note) => (b, note),
                DayNoteDue::Written => {
                    println!("the day of its market at DAA {d}: its day note is written already (the day table was spent for one of this market): not written again");
                    return Ok(Some(()));
                }
                DayNoteDue::Wait(said) => {
                    if let Some(x) = said {
                        println!("the day of its market at DAA {d}: {x}");
                    }
                    return Ok(None);
                }
            };
            println!("the day of its market at DAA {d}: the members' posts reach the quorum; its day note written ({} KAS, the band {} to {} KAS), 1 KAS under the committee's id for good (docs/DESIGN-OPTIONS.md 2.8, 6)", crate::args::fmt_kas(note.price as i128), crate::args::fmt_kas(note.lo as i128), crate::args::fmt_kas(note.hi as i128));
            let sg = mb.send(node, "day write (a member's loop)", &b)?;
            // (Its file in the member's own folder too, beside the out dir's (live run 44: it was written to `kpf-out`
            // alone). Written before the transaction lands, it says no DAA: a loop given it reads it with its node.)
            if mb.submit() {
                let o = &sg.tx.outputs[1];
                let f = crate::files::ObjFile { op: TransactionOutpoint { transaction_id: sg.tx.id(), index: 1 }, amount: o.value, daa: None, covenant_id: o.covenant.map(|c| c.covenant_id).unwrap_or_default(), redeem: CObj::DayNote(note).redeem() };
                let (p, v) = crate::ccmds::day_note_file_of(&f, &note, &mb.dir, mb.net);
                if !p.exists() {
                    match write_json(&p, &v) {
                        Ok(()) => println!("written: {}", p.display()),
                        Err(x) => println!("the note's file was not written to the member's folder: {x}"),
                    }
                }
            }
            Ok(Some(()))
        })();
        match r {
            Ok(Some(())) => {
                if mb.submit() {
                    let _ = std::fs::write(&mark, format!("{now}\n"));
                }
            }
            Ok(None) => {}
            Err(x) => {
                if mb.told.borrow_mut().insert(-d) {
                    println!("NO DAY NOTE of DAA {d}: {x}");
                }
            }
        }
    }
}

/// Two prices of one key read by a member's loop: their proof into its folder, and the forfeit sent where it holds the
/// committee's file, once (a mark in the folder), paid by its key.
fn member_forfeit(mb: &Member, node: &mut crate::tcmds::N, x: &Record, y: &Record, now: u64, followed: Option<&OLive<kpf_protocol::committee::Committee>>) -> R<()> {
    let committee = mb.m.committee_id;
    let (pa, pb) = proof_files(&mb.dir, &committee, x, y)?;
    let mark = mb.dir.join(format!("forfeit-{}-{}.sent", &to_hex(&x.sp.key)[..8], x.sp.t0));
    if mark.exists() {
        return Ok(());
    }
    println!("TWO PRICES: the key {} posted {} and {} KAS for DAA {}: proof against it ({}, {})", to_hex(&x.sp.key), crate::args::fmt_kas(x.sp.price as i128), crate::args::fmt_kas(y.sp.price as i128), x.sp.t0, pa.display(), pb.display());
    let path = mb.committee.borrow().clone();
    if path.is_none() && followed.is_none() {
        println!("the committee is not known to the member's loop (give it --committee FILE) and it sends the forfeit; by hand: `kpf member forfeit --committee R.json --signed-price {} --signed-price {} --funder KEY --node URL --submit`", pa.display(), pb.display());
        return Ok(());
    }
    let n = node.as_mut().ok_or("no node")?;
    let coin = mb.coins(n, &HashSet::new())?.into_iter().next().ok_or("no coin of the member's key")?;
    let mut a = mb.a.with_only(&[]);
    if let Some(p) = &path {
        a.set("committee", p);
    }
    let Some(b) = forfeit_built(&a, node, mb.net, &committee, x, y, &coin, mb.key, mb.rate(), now as i64, followed)? else {
        return Err("no member of the committee's file holds the key".into());
    };
    mb.send(node, "member forfeit: a key that posted two prices for one time", &b)?;
    let _ = std::fs::write(&mark, format!("{now}\n"));
    Ok(())
}

/// A line of a reader's journal of what it saw (`disputed.jsonl`, `posts-seen.jsonl`), once.
pub(crate) fn seen_line(dir: &Path, name: &str, v: Value) {
    use std::io::Write as _;
    let p = dir.join(name);
    let line = v.to_string();
    if std::fs::read_to_string(&p).unwrap_or_default().lines().any(|l| l == line) {
        return;
    }
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(&p) {
        let _ = writeln!(f, "{line}");
    }
}

/// Recommendation 4 of docs/RESEARCH-COMMITTEE-ONCHAIN.md: where no epoch table of the committee covers the present, the
/// member's loop rolls it (`KpfCommittee.roll`, to the epoch that holds the present: the least steps), paid by its own
/// key, the tables naming it (their retire pays it back: review IR13, IR13-6); the tables of its earlier rolls are retired
/// once they may be. The committee rolled is the one followed on chain (IR13-2), else its `--committee` file. Said, never
/// an error of the round.
fn roll_duty(mb: &Member, node: &mut crate::tcmds::N, now: u64, f: &crate::cfollow::Followed) {
    let committee = mb.m.committee_id;
    retire_duty(mb, node, now);
    let Some(n) = node.as_mut() else { return };
    if table_for(&mb.tables_with(f), &committee, now as i64, Some(&mut *n), mb.net).is_ok() {
        return;
    }
    let path = mb.committee.borrow().clone();
    let r = (|| -> R<()> {
        let live = match (&f.c, path) {
            (Some(c), _) => c.clone(),
            (None, Some(p)) => committee_live(&p, node, mb.net, now as i64)?,
            (None, None) => return Err(format!("no epoch table of the committee covers the present DAA {now}, and the committee is not known to this member (none of it in its log of the chain): give --committee FILE, or an epoch table of it, and the member's loop rolls it")),
        };
        let Some(m) = live.s.roll_steps(now as i64) else {
            return Err(format!("the committee was rolled to [{}, {}) and no table of that roll is known to this member: its roll's transaction was not read", live.s.from, live.s.from + live.s.p.epoch));
        };
        let n = node.as_mut().expect("a node");
        // (A committee that writes day tables: its roll writes them too, each of an epoch table's value.)
        let need = (live.s.p.epoch_tables + live.s.roll_days(m).len() as i64) * live.s.p.epoch_table_value + 10_000_000;
        // (Live run W3: four coins at the most, and members whose coins were of 1 KAS each could not pay four tables of
        // 1 KAS and the fee.)
        let mut coins = vec![];
        for c in mb.coins(n, &HashSet::new())? {
            if coins.iter().map(|x: &kpf_protocol::tx::KeyUtxo| x.amount as i64).sum::<i64>() >= need || coins.len() >= ROLL_COINS_MAX {
                break;
            }
            coins.push(c);
        }
        let have: i64 = coins.iter().map(|x| x.amount as i64).sum();
        if have < need {
            return Err(format!("the member's key holds {} KAS in its {} largest coins at the node, and the roll's {} epoch tables and fee need {} KAS: fund the key {}", crate::args::fmt_kas(have as i128), coins.len(), live.s.p.epoch_tables, crate::args::fmt_kas(need as i128), p2pk_address(&mb.key, mb.net)));
        }
        let (b, r2, t, days) = kpf_protocol::committee_build::roll_days(&live, m, &coins, &mb.key, mb.rate()).map_err(crate::cmds::e)?;
        println!("roll: no epoch table covers the present DAA {now}: the committee rolled by {m} epoch(s) to the epoch [{}, {}), its {} epoch tables (serving [{}, {})) paid by this member's key{}", r2.from, r2.from + r2.p.epoch, live.s.p.epoch_tables, t.from, t.until, days.iter().map(|d| format!(", a day table of DAA {}", d.day)).collect::<String>());
        let sg = mb.send(node, "committee roll (a member's loop)", &b)?;
        let id = sg.tx.id();
        let o = &sg.tx.outputs[1];
        mb.tables.borrow_mut().push(OLive { s: t, value: o.value, id: o.covenant.map(|c| c.covenant_id), op: TransactionOutpoint { transaction_id: id, index: 1 }, daa: now });
        let dir = crate::ocmds::out_dir(mb.a, !mb.submit());
        let tag: String = id.to_string().chars().take(8).collect();
        let cf = dir.join(format!("{tag}-out0-committee.json"));
        if cf.exists() {
            *mb.committee.borrow_mut() = Some(cf.display().to_string());
        }
        if mb.submit() {
            seen_line(mb.rolled_path().parent().unwrap_or(Path::new(".")), &mb.rolled_path().file_name().map(|f| f.to_string_lossy().into_owned()).unwrap_or_default(), json!({ "committee": to_hex(&committee), "txid": id.to_string(), "table": to_hex(&CObj::EpochTable(t).redeem()), "retireFrom": t.retire_from() }));
            for d in &days {
                seen_line(mb.rolled_path().parent().unwrap_or(Path::new(".")), &mb.rolled_path().file_name().map(|f| f.to_string_lossy().into_owned()).unwrap_or_default(), json!({ "committee": to_hex(&committee), "txid": id.to_string(), "table": to_hex(&CObj::DayTable(*d).redeem()), "retireFrom": d.retire_from() }));
            }
        }
        Ok(())
    })();
    if let Err(x) = r {
        println!("NOT ROLLED: {x}");
    }
}

/// The tables the member's rolls wrote, retired once their time came (`KpfEpochTable.retire`: anyone, a whole window after
/// its end; what a table holds goes to the key its roll named, this member's: review IR13, IR13-6).
fn retire_duty(mb: &Member, node: &mut crate::tcmds::N, now: u64) {
    let lines: Vec<Value> = std::fs::read_to_string(mb.rolled_path()).unwrap_or_default().lines().filter_map(|l| serde_json::from_str(l).ok()).collect();
    let committee = mb.m.committee_id;
    for l in lines {
        if l["retireFrom"].as_i64().is_none_or(|r| r > now as i64) {
            continue;
        }
        let decoded = l["table"].as_str().and_then(|h| kpf_protocol::error::from_hex(h).ok()).and_then(|r| CObj::decode(&r).ok());
        // (A day table of its roll: retired thirty days after its day, as an epoch table is after its window.)
        if let Some(CObj::DayTable(dt)) = decoded {
            let Some(n) = node.as_mut() else { return };
            let at = p2sh_address(&CObj::DayTable(dt).redeem(), mb.net);
            let Ok(list) = n.utxos(std::slice::from_ref(&at)) else { continue };
            let busy = n.waiting_spends(std::slice::from_ref(&at)).unwrap_or_default();
            let Some(u) = list.into_iter().find(|u| u.covenant_id.map(|c| c.as_bytes()) == Some(committee) && !busy.contains(&format!("{}:{}", u.op.transaction_id, u.op.index))) else { continue };
            let live = OLive { s: dt, value: u.amount, id: u.covenant_id, op: u.op, daa: u.daa };
            let r = mb.coins(n, &HashSet::new()).and_then(|c| {
                let coin = c.into_iter().next().ok_or("no coin of the member's key")?;
                let b = kpf_protocol::committee_build::day_retire(&live, std::slice::from_ref(&coin), &mb.key, mb.rate()).map_err(crate::cmds::e)?;
                println!("retire: the day table of DAA {} of this member's roll, thirty days after its day: its {} KAS back to the member's key", dt.day, crate::args::fmt_kas(live.value as i128));
                mb.send(node, "day retire (a member's loop)", &b).map(|_| ())
            });
            if let Err(x) = r {
                println!("NOT RETIRED: {x}");
            }
            continue;
        }
        let Some(t) = decoded.and_then(|c| match c {
            CObj::EpochTable(t) => Some(t),
            _ => None,
        }) else { continue };
        for _ in 0..8 {
            let Some(n) = node.as_mut() else { return };
            let Ok(Some(live)) = table_at(n, &t, &committee, mb.net) else { break };
            let busy = n.waiting_spends(&[p2sh_address(&CObj::EpochTable(t).redeem(), mb.net)]).unwrap_or_default();
            if busy.contains(&format!("{}:{}", live.op.transaction_id, live.op.index)) {
                break;
            }
            let r = mb.coins(n, &HashSet::new()).and_then(|c| {
                let coin = c.into_iter().next().ok_or("no coin of the member's key")?;
                let b = kpf_protocol::committee_build::retire(&live, std::slice::from_ref(&coin), &mb.key, mb.rate()).map_err(crate::cmds::e)?;
                println!("retire: the epoch table [{}, {}) of this member's roll, a whole epoch after its end: its {} KAS back to the member's key", t.from, t.until, crate::args::fmt_kas(live.value as i128));
                mb.send(node, "committee retire-table (a member's loop)", &b).map(|_| ())
            });
            if let Err(x) = r {
                println!("NOT RETIRED: {x}");
                break;
            }
            if !mb.submit() {
                break;
            }
        }
    }
}

// ---------------------------------------------------------------- the commands

/// `price post` (item 2 of docs/RESEARCH-COMMITTEE-ONCHAIN.md 7.2): a member posts its own signed prices by hand: each
/// `--signed-price FILE` (as `price sign` and `member run` write them; of one committee, each signed by `--key`), in one
/// post (at most six), on a coin of the member key's own address (the node's list, or `--funding FILE`), its change
/// back to that address. With a node, what the key already published is read first (its journal of posts, beside its key
/// file, and its posts waiting and in the chain of the log `--dir DIR`/posts-chain.json): a time posted is refused, a
/// second price for it above all (proof against the member).
pub fn price_post_cmd(a: &crate::args::Args) -> R<()> {
    crate::ocmds::only(a, &["signed-price", "dir"])?;
    let net = crate::cmds::network(a)?;
    let mut node = crate::cmds::connect(a)?;
    let key_path = a.need("key").map_err(|_| "--key MEMBER.key.json: the member whose signed prices are posted, and whose own coin pays".to_string())?;
    let k = crate::keys::load(Path::new(key_path))?;
    let mut ks = kpf_protocol::tx::KeySet::new();
    let key = ks.add_secret(&k.secret).map_err(crate::cmds::e)?;
    let files = a.all("signed-price");
    if files.is_empty() {
        return Err("give the signed prices: --signed-price FILE (one to six, of one committee, signed by --key)".into());
    }
    let mut committee = None;
    let mut records = vec![];
    for f in files {
        let (sp, c, m) = crate::ccmds::price_raw(f)?;
        if sp.key != key {
            return Err(format!("REFUSED: {f} is signed by another key than --key: a member posts its own signed prices"));
        }
        if committee.is_some_and(|x| x != c) {
            return Err("REFUSED: the signed prices are of two committees: a post is of one".into());
        }
        committee = Some(c);
        records.push(Record { market: m, sp });
    }
    let committee = committee.expect("a committee");
    let now = if a.has("daa") || node.is_some() { crate::ocmds::now(a, &mut node)? } else { 0 };
    let seen = match node.as_mut() {
        Some(n) => {
            let dir = PathBuf::from(a.get("dir").unwrap_or("kpf-out"));
            std::fs::create_dir_all(&dir).map_err(|x| format!("{}: {x}", dir.display()))?;
            let log = ChainLog::at(&dir.join(LOG), n, now)?;
            let first = records.iter().map(|r| r.sp.t0).min().unwrap_or(0).max(0) as u64;
            posts_of(n, &log, net, &[key], first)?
        }
        None => vec![],
    };
    for r in &records {
        let before = published(key_path, &seen, &key, &committee, &r.market, r.sp.t0);
        if before == [r.sp.price] {
            return Err(format!("REFUSED: this key posted its price {} KAS of DAA {} of the market {} already (its journal or the chain): not again", crate::args::fmt_kas(r.sp.price as i128), r.sp.t0, &to_hex(&r.market)[..16]));
        }
        if !before.is_empty() {
            return Err(format!("REFUSED: this key published {before:?} for DAA {} of the market {}, and the file says {}: a second price for one time is proof against the member and costs it its stake", r.sp.t0, &to_hex(&r.market)[..16], r.sp.price));
        }
    }
    let mut b = a.clone();
    if !b.has("funder") {
        b.set("funder", key_path);
    }
    let (fk, _, fu) = crate::ocmds::funding(&b, net, &mut node)?;
    if fk != key {
        return Err("REFUSED: a post spends a coin of the member's own key and pays its change back to it: --funder is --key".into());
    }
    let coin = fu.first().ok_or("no coin of the member's key")?;
    let post = Post { committee, records };
    let built = kpf_protocol::post::post_tx(coin, &post, crate::ocmds::rate(a)?).map_err(crate::cmds::e)?;
    let sg = built.sign(&ks).map_err(crate::cmds::e)?;
    let id = sg.tx.id().to_string();
    let submit = a.has("submit");
    println!("post: {} record(s) of the committee {}, a payload of {} bytes; anyone copies their signatures into a note's attest", post.records.len(), &to_hex(&committee)[..16], sg.tx.payload.len());
    if submit {
        journal_post(key_path, &post, &id, sg.fee, now)?;
    }
    let r = crate::ocmds::finish_signed(a, "price post", &sg, net, &mut node, submit);
    if r.is_err() && submit {
        journal_failed(key_path, &id);
    }
    r
}

/// The epoch tables of `--epoch-table FILE` (each as its file says it; held to the node where a table is looked for).
pub(crate) fn tables_given(a: &crate::args::Args, flag: &str, net: Network) -> R<Vec<OLive<EpochTable>>> {
    let mut v = vec![];
    for f in a.all(flag) {
        let mut b = crate::args::Args::default();
        b.set("epoch-table", f);
        v.push(crate::ccmds::epoch_table_of(&b, "epoch-table", &mut None, net)?);
    }
    Ok(v)
}

/// The members' posts of one market and time (`price posts`, `price write --from-chain`): the epoch table of the time
/// (`table_for`), every post of its members read (waiting at the node, and in the chain of the log in `dir`), the
/// signed prices the table takes. Says each record of that market and time, and two prices of one key (their proof
/// written into `dir`).
pub(crate) fn read_market<T: Transport>(n: &mut Node<T>, net: Network, dir: &Path, given: &[OLive<EpochTable>], committee: &[u8; 32], market: &[u8; 32], t0: i64, said: bool) -> R<(OLive<EpochTable>, Vec<SignedPrice>)> {
    let present = n.check_network()?;
    std::fs::create_dir_all(dir).map_err(|x| format!("{}: {x}", dir.display()))?;
    let log = ChainLog::at(&dir.join(LOG), n, present)?;
    // (The committee followed on chain from the tables given: review IR13, IR13-2.)
    let f = crate::cfollow::follow(n, &log, net, dir, committee, &[], given, present);
    if said {
        for s in &f.said {
            println!("{s}");
        }
    }
    let mut tables = given.to_vec();
    tables.extend(f.tables);
    let table = table_for(&tables, committee, t0, Some(&mut *n), net)?;
    let keys: Vec<[u8; 32]> = table.s.members.iter().filter(|m| m.taken()).map(|m| m.key).collect();
    let seen = posts_of(n, &log, net, &keys, t0.max(0) as u64)?;
    if said {
        println!("posts of the market {} at DAA {t0}: the epoch table [{}, {}) of {} member(s); {} post(s) of them read (waiting at the node, and in the chain of {})", &to_hex(market)[..16], table.s.from, table.s.until, keys.len(), seen.len(), dir.join(LOG).display());
        for s in &seen {
            for r in s.post.records.iter().filter(|r| s.post.committee == *committee && r.market == *market && r.sp.t0 == t0) {
                let member = table.s.members.iter().position(|x| x.taken() && x.key == r.sp.key);
                let ok = kpf_protocol::committee::price_verifies(&r.sp, committee, market);
                println!(
                    "  {}  {} KAS  {}  {}  {}  {}",
                    &to_hex(&r.sp.key)[..16],
                    crate::args::fmt_kas(r.sp.price as i128),
                    if ok { "the signature verifies" } else { "A BAD SIGNATURE: passed over" },
                    member.map(|i| format!("member {i} ({} KAS)", crate::args::fmt_kas(table.s.members[i].weight as i128))).unwrap_or_else(|| "NOT A MEMBER of the table: passed over".into()),
                    s.daa.map(|d| format!("landed at DAA {d}")).unwrap_or_else(|| "waiting at the node".into()),
                    s.id
                );
            }
        }
    }
    let records = records_of(&seen, committee);
    for (x, y) in kpf_protocol::post::twice(committee, &records) {
        let (pa, pb) = proof_files(dir, committee, &x, &y)?;
        println!("TWO PRICES: the key {} posted {} and {} KAS for DAA {}: proof against it, {} and {} (`member forfeit --committee R.json --signed-price {} --signed-price {}`)", to_hex(&x.sp.key), crate::args::fmt_kas(x.sp.price as i128), crate::args::fmt_kas(y.sp.price as i128), x.sp.t0, pa.display(), pb.display(), pa.display(), pb.display());
    }
    Ok((table.clone(), kpf_protocol::post::of_table(&table.s, committee, market, t0, &records)))
}

/// `price posts --market M.json --t0 T0 --epoch-table T.json --node URL [--dir DIR] [--price KAS --favour up|down|neither]`
/// (item 2): the posts of a market and a time on chain, each checked against the epoch table of that time's epoch, the
/// price they attest and its band (review IR13-11); given a stated price and its favour, the verdict a note of them
/// proves and the quorum window it is written from (`price write --from-chain --right-for` or `--wrong-for`).
pub fn price_posts_cmd(a: &crate::args::Args) -> R<()> {
    a.only(&["market", "t0", "epoch-table", "dir", "node", "price", "favour"])?;
    let net = crate::cmds::network(a)?;
    let mut node = crate::cmds::connect(a)?;
    let m = crate::ccmds::cmarket_from(a.need("market")?)?.0;
    let t0 = crate::cmds::int(a, "t0")?;
    let n = node.as_mut().ok_or("--node URL: the posts are read at the node")?;
    let given = tables_given(a, "epoch-table", net)?;
    let dir = PathBuf::from(a.get("dir").unwrap_or("kpf-out"));
    let (table, signed) = read_market(n, net, &dir, &given, &m.committee_id, &m.id(), t0, true)?;
    match kpf_protocol::committee::Attestation::collect(&table.s, &m.committee_id, &m.id(), t0, &signed) {
        Ok(att) => {
            let (lo, hi) = att.band().unwrap_or((att.p, att.p));
            println!("attested: {} KAS at DAA {t0}, from {} member(s)' posts within {} % of it, the band {} to {} KAS (`price write --from-chain` writes its note)", crate::args::fmt_kas(att.p as i128), att.bits.count_ones(), table.s.spread_bps as f64 / 100.0, crate::args::fmt_kas(lo as i128), crate::args::fmt_kas(hi as i128));
            if a.has("price") {
                let p = crate::cmds::price(a, "price")?;
                let up = crate::ncmds::favour_of(a)?;
                let leg = kpf_protocol::cross::XLeg { market: m.id(), committee: m.committee_id, scale: m.p.scale, price_max: m.p.price_max, size: 0, dir: kpf_protocol::state::LONG, entry: 0 };
                let windows = Attestation::windows(&table.s, &m.committee_id, &m.id(), t0, &signed);
                let said = |v: bool| if v { "RIGHT" } else { "WRONG" };
                match kpf_protocol::thin::windows_verdict(&windows, &leg, p, m.p.g_bps, table.s.spread_bps, up) {
                    Some(v) => {
                        let w = kpf_protocol::thin::window_proving(&windows, &leg, p, m.p.g_bps, table.s.spread_bps, up, v).expect("a window proves it");
                        let (wl, wh) = w.band().unwrap_or((w.p, w.p));
                        println!("the price {} KAS ({}) is proved {} by the window of {} member(s), its band {} to {} KAS (`price write --from-chain --{}-for {}`)", crate::args::fmt_kas(p as i128), a.get("favour").unwrap_or(""), said(v), w.bits.count_ones(), crate::args::fmt_kas(wl as i128), crate::args::fmt_kas(wh as i128), if v { "right" } else { "wrong" }, crate::args::fmt_kas(p as i128));
                    }
                    None => println!("the price {} KAS ({}) is proved neither way by any quorum window of these posts: a dispute of it lapses at P_PRICE, both bonds back", crate::args::fmt_kas(p as i128), a.get("favour").unwrap_or("")),
                }
            }
        }
        Err(x) => {
            let w: i64 = table.s.members.iter().filter(|x| signed.iter().any(|s| s.key == x.key)).map(|x| x.weight).sum();
            println!("no price: {x} (members holding {} KAS posted; a price needs {} KAS)", crate::args::fmt_kas(w as i128), crate::args::fmt_kas(table.s.quorum() as i128));
        }
    }
    Ok(())
}

/// Item 7 of docs/RESEARCH-COMMITTEE-ONCHAIN.md 7.2, for `committee show --seen DIR`: of the disputed prices a loop's
/// folder saw in the last day (`DIR/disputed.jsonl`), those each member posted for (`DIR/posts-seen.jsonl`: the posts
/// that loop read) and those it did not. Silence is not charged; it is shown.
pub(crate) fn silence_said(members: &[(usize, [u8; 32])], committee: &[u8; 32], dirs: &[&str], now: u64) {
    let read = |d: &str, name: &str| -> Vec<Value> { std::fs::read_to_string(Path::new(d).join(name)).unwrap_or_default().lines().filter_map(|l| serde_json::from_str(l).ok()).collect() };
    let c = to_hex(committee);
    let mut disputed: Vec<(String, i64)> = vec![];
    let mut posted: HashSet<(String, String, i64)> = HashSet::new();
    for d in dirs {
        for v in read(d, "disputed.jsonl") {
            if v["committee"].as_str() == Some(c.as_str()) && v["daa"].as_u64().is_some_and(|x| x + DAY_DAA >= now) {
                if let (Some(m), Some(t)) = (v["market"].as_str(), v["t0"].as_i64()) {
                    if !disputed.iter().any(|(a, b)| a == m && *b == t) {
                        disputed.push((m.to_string(), t));
                    }
                }
            }
        }
        for v in read(d, "posts-seen.jsonl") {
            if let (Some(k), Some(m), Some(t)) = (v["key"].as_str(), v["market"].as_str(), v["t0"].as_i64()) {
                posted.insert((k.to_string(), m.to_string(), t));
            }
        }
    }
    disputed.sort_by_key(|(_, t)| *t);
    println!("disputed prices of the last day, as the folders given read them: {}", disputed.len());
    for (i, k) in members {
        let hk = to_hex(k);
        let (yes, no): (Vec<&(String, i64)>, Vec<&(String, i64)>) = disputed.iter().partition(|(m, t)| posted.contains(&(hk.clone(), m.clone(), *t)));
        let list = |v: &[&(String, i64)]| v.iter().map(|(m, t)| format!("{}@{t}", &m[..8])).collect::<Vec<_>>().join(" ");
        println!("  member {i:>2}  posted for {} of {}: {}   not for: {}", yes.len(), disputed.len(), list(&yes), list(&no));
    }
}
