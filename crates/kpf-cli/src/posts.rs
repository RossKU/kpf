//! Form P at the command line (docs/RESEARCH-COMMITTEE-ONCHAIN.md, section 9): what reads the members' posts and the
//! disputes that ask for them, from the node alone; a member's own posts, its journal and its budget; the epoch table of
//! a time.
//!
//! No message passes off chain and nothing here is trusted by a script. A post is the member's own transaction, read
//! back from the node's waiting transactions or from the chain; the attest of whatever note is written from it checks its
//! signature. A dispute is read from its own transaction (`post::disputes_in`); the hint in its payload is believed only
//! where that transaction disputes a price point at the hint's time.
//!
//! What the node is asked, stated and bounded: `getMempoolEntriesByAddresses` and `getUtxosByAddresses` of the addresses
//! read (the keys of one epoch table, fifteen at the most, or the two dispute scripts' addresses), each output with its
//! landing; and each transaction read, asked by its landing (`getTransactionsByAcceptingBlock`: rusty-kaspa v2.3.0,
//! decision 134), whole with where each of its inputs landed, so that the one before it is asked the same way; each
//! transaction read once a process (IR13-8). No log of the chain is kept: a reader begun at any time reads every post and
//! dispute that stands or that a walk back from what stands passes, `KEEP_DAA` back (review IR13, IR13-1). A round asks
//! the node for a bounded number of transactions, and what it leaves the next one reads (review A24D-5): of the disputes
//! and the statements of no price from a place kept in the member's folder (`reading.rs`), of the posts and the notes
//! past those this process read before.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use kaspa_consensus_core::tx::{Transaction, TransactionOutpoint};
use kpf_protocol::bilateral_build as tb;
use kpf_protocol::committee::{Attestation, EpochTable, SignedPrice};
use kpf_protocol::committee_build::CObj;
use kpf_protocol::error::to_hex;
use kpf_protocol::network::{p2pk_address, p2sh_address, Network};
use kpf_protocol::oracle_build::OLive;
use kpf_protocol::no_price::Stated;
use kpf_protocol::post::{disputes_in, post_of, Ask, Disputed, Post, Record};
use serde_json::{json, Value};

use crate::cmds::R;
use crate::files::{read_json, write_json};
use crate::node::{Node, Transport};
use crate::reading::Place;

/// How far back a reader reads the disputes and the posts it answers: one epoch of the testnet's committee (five
/// minutes), past the answer of any dispute (its period, 600 DAA at the tool's default).
pub(crate) const KEEP_DAA: u64 = 3_000;
/// How far back a member's answer round reads the statements of no price: Q, a day, and an hour, so that one stated while
/// the member was away is answered when it comes back within its Q (docs/DESIGN-SILENCE.md 5.2).
pub(crate) const NO_PRICE_BACK: u64 = 900_000;
/// The most transactions a walk back along the coins of one key, or along the copies of an epoch table, asks the node for
/// in a round. Those this process read before are not counted, so the next round reads on (review A24D-5).
pub(crate) const WALK_MAX: usize = 48;
/// A day of DAA: the window of a member's budget (`--post-max`).
pub(crate) const DAY_DAA: u64 = 864_000;
/// The most coins of its own key a member's roll spends (`roll_duty`).
const ROLL_COINS_MAX: usize = 16;
/// The most transactions read and kept in a process (IR13-8: a transaction read once is read for good).
const READ_KEPT: usize = 16_384;

/// A transaction read from the chain: itself, its landing, and where each of its inputs landed (`ChainTx::landed`).
pub(crate) type Got = (Transaction, u64, Vec<Option<u64>>);

thread_local! {
    /// The transactions read in this process, by id, with their landing (review IR13, IR13-8: a member's loop read every
    /// walk again each round).
    static READ: std::cell::RefCell<HashMap<String, Got>> = std::cell::RefCell::new(HashMap::new());
}

fn kept_read(id: &str) -> Option<Got> {
    READ.with(|r| r.borrow().get(id).cloned())
}

/// Whether this process read the transaction `id` before (it is not asked of the node again).
pub(crate) fn known_read(id: &str) -> bool {
    READ.with(|r| r.borrow().contains_key(id))
}

fn keep_read(id: &str, t: &Got) {
    READ.with(|r| {
        let mut r = r.borrow_mut();
        // (Full: the older half by landing is let go, never all, so that a walk longer than a round still ends.)
        if r.len() >= READ_KEPT {
            let mut d: Vec<u64> = r.values().map(|t| t.1).collect();
            d.sort_unstable();
            let least = d[d.len() / 2];
            r.retain(|_, t| t.1 > least);
        }
        r.insert(id.to_string(), t.clone());
    });
}

/// The transaction `id` as the chain block of the DAA score `daa` accepted it (`Node::accepted_at`, rusty-kaspa v2.3.0:
/// decision 134), with its landing and where each of its inputs landed, so that the one before it is asked the same
/// way; read once a process. `None` where the node does not give it there.
pub(crate) fn tx_at<T: Transport>(n: &mut Node<T>, id: &str, daa: u64) -> R<Option<Got>> {
    if let Some(t) = kept_read(id) {
        return Ok(Some(t));
    }
    let Ok(tid) = kpf_protocol::error::hex32(id).map(kaspa_consensus_core::tx::TransactionId::from_bytes) else { return Ok(None) };
    let Some(t) = n.accepted_at(daa, &tid)? else { return Ok(None) };
    let got = (t.tx, t.daa, t.landed);
    // (Kept where the node said where each input landed: one it did not is asked again.)
    if got.2.iter().all(Option::is_some) {
        keep_read(id, &got);
    }
    Ok(Some(got))
}

/// Where the output `op` that the input `j` of `tx` spends landed: the node's populated input where it gave one
/// (`landed`), else the output as the node lists it at the address of the script the input shows (its signature
/// script's last push: an object's or a copy's), standing while `tx` waits at the node.
pub(crate) fn landed_of<T: Transport>(n: &mut Node<T>, tx: &Transaction, landed: &[Option<u64>], j: usize, net: Network) -> R<Option<u64>> {
    if let Some(d) = landed.get(j).copied().flatten() {
        return Ok(Some(d));
    }
    let Some(i) = tx.inputs.get(j) else { return Ok(None) };
    let Some(redeem) = kpf_protocol::thin_read::pushes(&i.signature_script).and_then(|p| p.last().cloned()) else { return Ok(None) };
    Ok(n.utxos(&[p2sh_address(&redeem, net)])?.into_iter().find(|u| u.op == i.previous_outpoint).map(|u| u.daa))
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

/// The transactions of the keys `keys` that wait at the node or that the chain accepted at `since` or later: the coins
/// the node lists at the keys' addresses, each asked by its landing, and back along the coins of those keys each spent
/// (an earlier post of a member is spent by its next one), each by the landing its input shows. Each once: its id, its
/// landing (none while it waits), the transaction.
pub(crate) fn txs_at<T: Transport>(n: &mut Node<T>, net: Network, keys: &[[u8; 32]], since: u64) -> R<Vec<(String, Option<u64>, Transaction)>> {
    let addrs: Vec<String> = keys.iter().map(|k| p2pk_address(k, net)).collect();
    let spks: Vec<_> = keys.iter().map(kpf_protocol::tx::p2pk_spk).collect();
    let mut out: Vec<(String, Option<u64>, Transaction)> = waiting(n, &addrs)?.into_iter().map(|t| (t.id().to_string(), None, t)).collect();
    let mut queue: Vec<(String, u32, u64)> = n.utxos(&addrs)?.iter().filter(|u| u.covenant_id.is_none() && u.daa >= since).map(|u| (u.op.transaction_id.to_string(), u.op.index, u.daa)).collect();
    queue.sort();
    queue.dedup();
    let mut done: HashSet<String> = HashSet::new();
    let (mut steps, mut left) = (0, 0);
    while let Some((id, at, landing)) = queue.pop() {
        if done.contains(&id) {
            continue;
        }
        // (Anybody pays coins to a member's address: what a round leaves, the next one reads, past those read before.)
        if !known_read(&id) {
            if steps >= WALK_MAX * keys.len().max(1) {
                left += 1;
                continue;
            }
            steps += 1;
        }
        let Some((tx, daa, landed)) = tx_at(n, &id, landing)? else { continue };
        // (A coin of one of the keys, or the walk leaves them.)
        if tx.outputs.get(at as usize).is_none_or(|o| !spks.contains(&o.script_public_key)) || daa < since {
            continue;
        }
        done.insert(id.clone());
        for (j, i) in tx.inputs.iter().enumerate() {
            let prev = i.previous_outpoint.transaction_id.to_string();
            if let Some(d) = landed.get(j).copied().flatten().filter(|d| *d >= since) {
                if !done.contains(&prev) {
                    queue.push((prev, i.previous_outpoint.index, d));
                }
            }
        }
        if !out.iter().any(|(x, _, _)| *x == id) {
            out.push((id, Some(daa), tx));
        }
    }
    if left > 0 {
        println!("BEHIND: {left} transaction(s) paying {} key(s) of the committee's are left to read, {steps} read this round: read on next round (somebody pays many coins to the members' addresses)", keys.len());
    }
    Ok(out)
}

/// The posts of the keys `keys` (`txs_at`).
pub(crate) fn posts_of<T: Transport>(n: &mut Node<T>, net: Network, keys: &[[u8; 32]], since: u64) -> R<Vec<Seen>> {
    Ok(txs_at(n, net, keys, since)?.into_iter().filter_map(|(id, daa, t)| post_of(&t).map(|post| Seen { id, daa, post })).collect())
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
/// copy's spends: those waiting at the node, and, from each copy the node lists at the table's address (by its landing),
/// back along the copies each note spent, each by the landing its input shows (one of a waiting transaction by the
/// copy's listing: `landed_of`). Each signed price once, each held to verify for `committee` (what it says of its
/// market and time is the caller's to take). The node is asked a listing and a list of waiting transactions for each
/// table, and each transaction once a process (`tx_at`); at most `WALK_MAX` a table asked for in a round, the rest in the next.
pub(crate) fn note_records<T: Transport>(n: &mut Node<T>, net: Network, tables: &[EpochTable], committee: &[u8; 32]) -> R<Vec<Record>> {
    let mut out: Vec<Record> = vec![];
    let mut done: HashSet<String> = HashSet::new();
    let mut steps = 0;
    // (What a transaction's attests carry, and the transactions that wrote the copies they spent, with their landings.)
    let mut take = |n: &mut Node<T>, tx: &Transaction, landed: &[Option<u64>], queue: &mut Vec<(String, u64)>| -> R<()> {
        for (j, i) in tx.inputs.iter().enumerate() {
            let Some(rs) = attest_in(i) else { continue };
            for r in rs {
                if kpf_protocol::committee::price_verifies(&r.sp, committee, &r.market) && !out.contains(&r) {
                    out.push(r);
                }
            }
            if let Some(d) = landed_of(n, tx, landed, j, net)? {
                queue.push((i.previous_outpoint.transaction_id.to_string(), d));
            }
        }
        Ok(())
    };
    for t in tables {
        let at = p2sh_address(&CObj::EpochTable(*t).redeem(), net);
        let mut queue: Vec<(String, u64)> = n.utxos(std::slice::from_ref(&at))?.iter().filter(|u| u.covenant_id.map(|h| h.as_bytes()) == Some(*committee)).map(|u| (u.op.transaction_id.to_string(), u.daa)).collect();
        for tx in waiting(n, std::slice::from_ref(&at))? {
            if done.insert(tx.id().to_string()) {
                take(n, &tx, &[], &mut queue)?;
            }
        }
        while let Some((id, landing)) = queue.pop() {
            if done.contains(&id) {
                continue;
            }
            if !known_read(&id) {
                if steps >= WALK_MAX * tables.len().max(1) {
                    println!("BEHIND: the notes written against the epoch table [{}, {}) are not all read ({steps} transactions this round): read on next round", t.from, t.until);
                    break;
                }
                steps += 1;
            }
            done.insert(id.clone());
            if let Some((tx, _, landed)) = tx_at(n, &id, landing)? {
                take(n, &tx, &landed, &mut queue)?;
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
    /// Where each of its inputs landed, where the node gave it (empty while it waits).
    pub landed: Vec<Option<u64>>,
}

/// The script every dispute spends a copy of (docs/RESEARCH-COMMITTEE-ONCHAIN.md 2.1): every copy keeps its script, so
/// all copies of it share one address.
pub(crate) const DISPUTE_SCRIPTS: [&str; 1] = ["KpfStmtDisputeOpen"];

/// The addresses of the dispute scripts' copies.
pub(crate) fn dispute_addresses(net: Network) -> Vec<String> {
    DISPUTE_SCRIPTS.iter().filter_map(|s| tb::code_of(s).ok()).map(|c| p2sh_address(c, net)).collect()
}

/// The disputes of the libraries `libs` that wait at the node or that the chain accepted at `since` or later: the copies
/// of the dispute script the node lists under those libraries' ids, walked back as far as a round reads and from where
/// the one before stopped (`reading::Place`: `place`), and every dispute of each transaction so read (review A24D-3,
/// A24D-5).
pub(crate) fn disputes_of<T: Transport>(n: &mut Node<T>, net: Network, libs: &[[u8; 32]], since: u64, now: u64, place: &mut Place) -> R<Vec<DisputeSeen>> {
    let of = |t: &Transaction| disputes_in(t).into_iter().filter(|d| libs.contains(&d.lib)).collect::<Vec<_>>();
    let seen = place.walk(n, net, libs, since, now, &DISPUTE_SCRIPTS, &|t| !of(t).is_empty())?;
    Ok(seen.into_iter().flat_map(|s| of(&s.tx).into_iter().map(move |d| DisputeSeen { id: s.id.clone(), daa: s.daa, ask: kpf_protocol::post::ask_of(&s.tx), lib: d.lib, d, tx: s.tx.clone(), landed: s.landed.clone() })).collect())
}

/// A statement of no price read: its transaction's id and landing, and what it says.
#[derive(Clone, Debug)]
pub(crate) struct Silence {
    pub id: String,
    pub daa: u64,
    pub s: Stated,
    /// The day it asks (0: none).
    pub day: i64,
}

/// The statements of no price of the libraries `libs` that name `market` of `committee`, landed at `since` or later and
/// standing at the node (docs/DESIGN-SILENCE.md 5.2, decision 158; review A24D-2, A24D-4, A24D-5): the copies of the three
/// state scripts walked back as `disputes_of` walks the dispute's, every statement of each transaction read, and of
/// those the ones whose output the node lists at its address; one answered, applied or voided is let go. The oldest
/// first.
#[allow(clippy::too_many_arguments)]
pub(crate) fn no_prices_of<T: Transport>(n: &mut Node<T>, net: Network, libs: &[[u8; 32]], since: u64, now: u64, committee: &[u8; 32], market: &[u8; 32], place: &mut Place) -> R<Vec<Silence>> {
    let of = |t: &Transaction| -> Vec<(Stated, i64)> {
        let mine = |s: Stated| {
            let (_, _, day, m, c, _) = kpf_protocol::no_price::said_read(&s.said)?;
            (libs.contains(&s.lib) && m == *market && c == *committee).then_some((s, day))
        };
        kpf_protocol::no_price::stated_in(t).into_iter().filter_map(mine).collect()
    };
    let seen = place.walk(n, net, libs, since, now, &kpf_protocol::no_price::STATE_SCRIPTS, &|t| !of(t).is_empty())?;
    // (One that waits is read once it lands: Q is a day.)
    let mut all: Vec<(Silence, TransactionOutpoint, Option<String>)> = vec![];
    for x in &seen {
        let Some(daa) = x.daa else { continue };
        for (s, day) in of(&x.tx) {
            let k = s.output.unwrap_or(0);
            let at = x.tx.outputs.get(k).and_then(|o| kpf_protocol::network::spk_address(&o.script_public_key, net));
            all.push((Silence { id: x.id.clone(), daa, s, day }, TransactionOutpoint { transaction_id: x.tx.id(), index: k as u32 }, at));
        }
    }
    let mut stand: HashSet<TransactionOutpoint> = HashSet::new();
    let addrs: Vec<String> = all.iter().filter_map(|(_, _, a)| a.clone()).collect::<std::collections::BTreeSet<_>>().into_iter().collect();
    for some in addrs.chunks(500) {
        stand.extend(n.utxos(some)?.into_iter().map(|u| u.op));
    }
    let standing: HashSet<String> = all.iter().filter(|(_, op, _)| stand.contains(op)).map(|(x, _, _)| x.id.clone()).collect();
    place.forget(&all.iter().map(|(x, _, _)| x.id.clone()).filter(|id| !standing.contains(id)).collect(), now);
    let mut v: Vec<Silence> = all.into_iter().filter(|(_, op, _)| stand.contains(op)).map(|(x, _, _)| x).collect();
    v.sort_by(|a, b| (a.daa, &a.id).cmp(&(b.daa, &b.id)));
    Ok(v)
}

/// An answer of a statement of no price read at the node, with its library.
pub(crate) type Answered = kpf_protocol::no_price::Answer;

/// The answers of statements of no price of the libraries `libs` that wait at the node or that the chain accepted at
/// `since` or later (docs/DESIGN-SILENCE.md 5.3, review S5; decision 185): every answer of each transaction read on the
/// walk of `KpfBiAnswerNoPrice`'s copies, of this call alone; and how many transactions it left unread (one call reads
/// `reading::READS_MAX`: a count, which nothing is decided by).
pub(crate) fn no_price_answers_of<T: Transport>(n: &mut Node<T>, net: Network, libs: &[[u8; 32]], since: u64) -> R<(Vec<Answered>, usize)> {
    let of = |t: &Transaction| kpf_protocol::no_price::answered_in(t).into_iter().filter(|x| libs.contains(&x.lib)).collect::<Vec<_>>();
    let mut place = Place::open(None, libs);
    let seen = place.walk(n, net, libs, since, u64::MAX, &["KpfBiAnswerNoPrice"], &|t| !of(t).is_empty())?;
    Ok((seen.iter().flat_map(|s| of(&s.tx)).collect(), place.left()))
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
/// objects each transaction spent, while each landed at the statement's time or later, each asked by the landing its
/// spender's input shows (`landed_of`: the dispute's own, where it waits, by the statement's listing). `Err`: why not.
///
/// Each step is of the object the disputed statement goes on from, by the output that wrote it (review A24D-3): what
/// other operations the same transaction holds is not read in its place. Several positions only where the output is bound
/// to no input.
pub(crate) fn statement_of<T: Transport>(n: &mut Node<T>, d: &DisputeSeen, net: Network) -> Result<(Vec<kpf_protocol::post::Shown>, Transaction), String> {
    let mut op = d.d.statement;
    let j = d.tx.inputs.iter().position(|i| i.previous_outpoint == op).ok_or("the dispute spends no statement")?;
    let mut landing = landed_of(n, &d.tx, &d.landed, j, net)?;
    for _ in 0..STATEMENT_STEPS {
        let id = op.transaction_id.to_string();
        let got = match landing {
            Some(at) => tx_at(n, &id, at)?,
            None => None,
        };
        let Some((tx, daa, landed)) = got else {
            return Err(format!("the transaction {} that wrote the statement (or a step back to it) is not given by the node at its landing ({})", &id[..16], landing.map_or("not known".to_string(), |d| format!("DAA {d}"))));
        };
        if (daa as i64) < d.d.t0 {
            return Err(format!("a step back from the statement landed at DAA {daa}, before the statement's time {}: no statement's own transaction on the way", d.d.t0));
        }
        let shown = kpf_protocol::post::state_written(&tx, op.index as usize);
        if !shown.is_empty() {
            return Ok((shown, tx));
        }
        op = kpf_protocol::post::object_before(&tx, op.index as usize, &d.lib).ok_or("a step back from the statement goes on from no object of the library")?;
        let k = tx.inputs.iter().position(|i| i.previous_outpoint == op).unwrap_or(0);
        landing = landed_of(n, &tx, &landed, k, net)?;
    }
    Err(format!("no statement's own transaction within {STATEMENT_STEPS} steps back"))
}

/// The committee and the market of each leg of the statement a dispute disputes, read without trusting anyone: the position's
/// legs, from the dispute's own payload or from the statement's own transaction's payload (every statement the tool
/// writes carries them), held to the statement's own transaction (`statement_of`, `Shown::holds`). No address a side
/// writes to is read (review IR13, IR13-3: a side filled the walk of its own address with its own transactions, and the
/// legs a loop wrote there were never read): the statement's own transaction is found from the dispute, and nobody but
/// its stater wrote it. `Err`: why not (and then the member does not post: a hint alone is not believed).
#[allow(clippy::type_complexity)]
pub(crate) fn markets_read<T: Transport>(n: &mut Node<T>, d: &DisputeSeen, net: Network) -> Result<(Vec<([u8; 32], [u8; 32])>, &'static str), String> {
    let (shown, stx) = statement_of(n, d, net)?;
    let all = |l: &kpf_protocol::post::Legs| -> Option<Vec<_>> { (0..l.legs.len()).map(|i| l.market_of(i)).collect::<Option<Vec<_>>>().filter(|v| !v.is_empty()) };
    for (payload, from) in [(&d.tx.payload, "the dispute's own payload"), (&stx.payload, "the statement's own transaction")] {
        if let Some(l) = kpf_protocol::post::legs_in(payload).filter(|l| shown.iter().any(|s| s.holds(l))) {
            return all(&l).map(|v| (v, from)).ok_or_else(|| "the legs hold a leg of no market".to_string());
        }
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

/// The prices the key already published for `market` at `t0` of `committee`: in its journal, and in the posts read, each
/// held to the key's signature.
pub(crate) fn published(key_path: &str, seen: &[Seen], key: &[u8; 32], committee: &[u8; 32], market: &[u8; 32], t0: i64) -> Vec<i64> {
    let (jc, jm) = (to_hex(committee), to_hex(market));
    let mut v: Vec<i64> = journal(key_path).iter().filter(|l| l["committee"].as_str() == Some(jc.as_str()) && l["market"].as_str() == Some(jm.as_str()) && l["t0"].as_i64() == Some(t0)).filter_map(|l| l["price"].as_i64()).collect();
    for s in seen.iter().filter(|s| s.post.committee == *committee) {
        // (Signed by the key alone: anybody pays the member a coin with a payload that says a price of its key, and a member
        // that believed it would hold its own price back as a second one.)
        v.extend(s.post.verified().iter().filter(|r| r.market == *market && r.sp.t0 == t0 && r.sp.key == *key).map(|r| r.sp.price));
    }
    v.sort();
    v.dedup();
    v
}

/// What a member's posts pay a day a market at the most where `--post-max` is not said, in sompi (review A24E-5, decision
/// 377 of docs/DESIGN-STAKE-CAP.md): a day has 8,640 times a dispute can ask, one post each, so three quarters of it are
/// not used up at the rates of live run 61, whatever is spent against it. A bound and not a cost.
pub(crate) const POST_MAX: i64 = 3_000_000_000;

/// The three purses of `--post-max`, a day a market (review A24D-4, decision 442; review A24E-5, decision 377 of
/// docs/DESIGN-STAKE-CAP.md): three quarters for the disputes, a sixtieth for the days of its options, the rest of the
/// last quarter for the statements of no price. None pays for another, so a flood of one leaves the others their posts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Purse {
    Disputes,
    Silence,
    Days,
}

impl Purse {
    /// What it holds a day of `post_max`.
    pub(crate) fn of(self, post_max: u64) -> u64 {
        match self {
            Purse::Silence => post_max / 4 - post_max / 60,
            Purse::Days => post_max / 60,
            Purse::Disputes => post_max - post_max / 4,
        }
    }
    fn word(self) -> &'static str {
        match self {
            Purse::Silence => "silence",
            Purse::Disputes => "dispute",
            Purse::Days => "day",
        }
    }
    /// The purse of a journal's line: one of no purse, written before the purses, is of the disputes'.
    fn of_line(l: &Value) -> Purse {
        [Purse::Silence, Purse::Days].into_iter().find(|p| l["for"].as_str() == Some(p.word())).unwrap_or(Purse::Disputes)
    }
    /// What it is for, in the loop's lines.
    fn said(self) -> &'static str {
        match self {
            Purse::Silence => "the statements of no price",
            Purse::Disputes => "the disputes",
            Purse::Days => "the days of its options",
        }
    }
}

/// What the member's posts of `market` paid out of `purse` from `from` on, by its journal (a post's fee is on its first
/// record's line, with its purse; a line of no purse, written before the two, is of the disputes'): a budget a market
/// (review IR13, IR13-4).
pub(crate) fn spent_since(key_path: &str, market: &[u8; 32], from: u64, purse: Purse) -> u64 {
    let m = to_hex(market);
    journal(key_path).iter().filter(|l| l["daa"].as_u64().is_some_and(|d| d >= from) && l["market"].as_str() == Some(m.as_str()) && Purse::of_line(l) == purse).filter_map(|l| l["fee"].as_u64()).sum()
}

/// Writes the post's records into the member's journal, before the transaction leaves the tool (a post nobody recorded is
/// the risk: after a restart the member reads it first).
pub(crate) fn journal_post(key_path: &str, post: &Post, txid: &str, fee: u64, daa: u64, purse: Purse) -> R<()> {
    use std::io::Write as _;
    let p = journal_path(key_path);
    let mut f = std::fs::OpenOptions::new().create(true).append(true).open(&p).map_err(|x| format!("{}: {x} (the member's journal of posts must be writable: nothing is posted without it)", p.display()))?;
    for (k, r) in post.records.iter().enumerate() {
        // (The post's fee is written on its first record alone.)
        writeln!(f, "{}", json!({ "committee": to_hex(&post.committee), "market": to_hex(&r.market), "t0": r.sp.t0, "price": r.sp.price, "txid": txid, "fee": if k == 0 { fee } else { 0 }, "daa": daa, "for": purse.word() })).map_err(|x| x.to_string())?;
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
/// an unbonding stake of that key, followed on chain (of the struck family) or of `--exit`; paid by `coin`. `None`: no
/// committee or file of either holds that key.
#[allow(clippy::too_many_arguments)]
pub(crate) fn forfeit_built(a: &crate::args::Args, node: &mut crate::tcmds::N, net: Network, committee: &[u8; 32], ra: &Record, rb: &Record, coin: &kpf_protocol::tx::KeyUtxo, funder: [u8; 32], rate: u64, now: i64, followed: Option<&crate::cfollow::Followed>) -> R<Option<kpf_protocol::oracle_build::OBuilt>> {
    let files: Vec<R<OLive<kpf_protocol::committee::Committee>>> = followed.and_then(|f| f.c.clone()).map(Ok).into_iter().chain(a.all("committee").into_iter().map(|f| committee_live(f, node, net, now))).collect();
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
    let known = followed.into_iter().flat_map(|f| f.exits.iter().filter(|x| x.s.forfeit().is_ok()).map(|x| (format!("{}:{}", x.op.transaction_id, x.op.index), x.clone())));
    let files: Vec<(String, OLive<kpf_protocol::committee::Exit>)> = known
        .chain(a.all("exit").into_iter().filter_map(|f| {
            let mut b = crate::args::Args::default();
            b.set("exit", f);
            Some((f.to_string(), crate::ccmds::exit_of(&b, "exit", node, net).ok()?))
        }))
        .collect();
    for (f, x) in files {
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
    /// Where its signed prices are kept (`--dir`), with its record of the committee and its journals of what it saw.
    pub dir: PathBuf,
    pub libs: Vec<[u8; 32]>,
    /// What its posts may pay a day, in sompi (`--post-max`), in three purses (`Purse`).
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
    /// Decision 349 of docs/DESIGN-STAKE-CAP.md: what defends the member's key where a charge of it is contested.
    pub defender: crate::bwatch::Defender,
    /// When the epoch rolled last ends, at ten DAA a second: the next round is no later (decision 351 of
    /// docs/DESIGN-STAKE-CAP.md, review SC2-7: between an epoch's begin and its roll a stranger's join is of the time
    /// before it, so the loop rolls at the boundary).
    pub epoch_ends: std::cell::Cell<Option<std::time::Instant>>,
    /// Whether the last round left something of the disputes or the statements unread: the next begins at once
    /// (review A24D-5, decision 444).
    pub behind: std::cell::Cell<bool>,
}

/// How far back a member's loop with `--post-days` posts a day of its market it has not posted (ten minutes; it keeps
/// 200 grid times).
pub(crate) const DAY_POST_BACK: i64 = 6_000;
/// What a day of the market asks in a member's round, where a dispute names itself.
const DAY_ASKED: &str = "the day of its market (unasked)";
/// How long after a day a member's loop says it holds no kept signature of it (thirty seconds: it signs a time 20 DAA
/// after it, `--lag`).
const DAY_QUIET: i64 = 300;
/// The time a roll, a post or a day note is given to land, at whose half the node's estimate is asked (`rate_soon`).
const SOON_DAA: i64 = 300;
/// The most `rate_soon` pays, sompi a gram (a roll of 200,000 grams: 1 KAS); `--fee-rate` pays another.
const SOON_RATE_MOST: u64 = 500;
/// How long after its post of a day a member's loop sends it again where the post is neither waiting at the node nor in
/// the chain (a minute: dropped, or lost with its process; decision 138).
const DAY_REPOST: u64 = 600;

/// The mark a member's loop writes once its post of the day `d` of `market` is read in the chain (decision 138): the
/// day is done, and its kept signature may leave the folder.
pub(crate) fn day_seen_mark(dir: &Path, d: i64, market: &[u8; 32]) -> PathBuf {
    dir.join(format!("day-post-{d}-{}.seen", &to_hex(market)[..8]))
}

/// The days of `market` (of `len` DAA) whose signature by `key` is kept in `dir` and whose post is not seen in the chain
/// (no mark), within the day table's life at `now` (decision 138): a day missed by a round that failed, or by a process
/// that stopped, is posted by the next round, of this process or the next.
fn kept_days(dir: &Path, key: &[u8; 32], market: &[u8; 32], len: i64, now: i64) -> Vec<i64> {
    let end = format!("-{}-{}.json", &to_hex(key)[..8], &to_hex(market)[..8]);
    let Ok(rd) = std::fs::read_dir(dir) else { return vec![] };
    rd.flatten()
        .filter_map(|f| f.file_name().to_string_lossy().strip_prefix("price-").and_then(|r| r.strip_suffix(&end)).and_then(|n| n.parse::<i64>().ok()))
        .filter(|d| kpf_protocol::options::is_day_of(market, *d, len) && *d <= now && *d + kpf_protocol::options::DAY_TABLE_LIFE > now && !day_seen_mark(dir, *d, market).exists())
        .collect()
}

/// When the member's journal says it last sent a post of `market` at `t0` (its DAA then).
fn journal_sent_at(key_path: &str, committee: &[u8; 32], market: &[u8; 32], t0: i64) -> Option<u64> {
    let (jc, jm) = (to_hex(committee), to_hex(market));
    journal(key_path).iter().filter(|l| l["committee"].as_str() == Some(jc.as_str()) && l["market"].as_str() == Some(jm.as_str()) && l["t0"].as_i64() == Some(t0)).filter_map(|l| l["daa"].as_u64()).max()
}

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

    /// The rate of what others wait for (a roll, a post, a day note): `--fee-rate`, or the node's estimate for landing
    /// within half a minute (docs/LIVE-61.md, finding 5: at the relay floor a roll waited 76 s on a busy node, and no
    /// price could be posted meanwhile).
    fn rate_soon<T: crate::node::Transport>(&self, n: &mut Node<T>, now: u64) -> u64 {
        if self.a.has("fee-rate") {
            return self.rate();
        }
        crate::fees::priced(self.a, n, crate::fees::Bound::Before(now as i64 + SOON_DAA)).map_or(self.rate(), |p| p.rate.min(SOON_RATE_MOST))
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

    /// The member's place in its reading of the disputes or of the statements of no price (`what`), of its folder: by its
    /// market, since one folder may serve two.
    fn place(&self, what: &str) -> Place {
        Place::open(Some(&self.dir.join(format!("reading-{what}-{}.json", &to_hex(&self.market)[..8]))), &self.libs)
    }

    /// A walk's place put away: written where the walk was read whole or to its bound, and what it says said (an alarm).
    fn placed(&self, mut p: Place, what: &str, read: bool) {
        if read {
            p.save();
            self.behind.set(self.behind.get() || p.behind);
        }
        for l in &p.said {
            println!("ALARM: the {what}: {l}");
        }
    }

    fn rolled_path(&self) -> PathBuf {
        PathBuf::from(format!("{}.rolled.jsonl", self.key_path))
    }

    /// The committee followed on chain from the member's folder, its `--committee` file and its tables (review IR13,
    /// IR13-2); what it says of a change, said.
    pub(crate) fn follow(&self, node: &mut crate::tcmds::N, now: u64) -> crate::cfollow::Followed {
        if node.is_none() {
            return Default::default();
        }
        // (Live run 37: a file written before its transaction was accepted holds no DAA; it is read with the node, and
        // one that cannot be read is said: without it the committee is followed from the outputs under its id alone.)
        let mut anchors: Vec<OLive<kpf_protocol::committee::Committee>> = vec![];
        let file = self.committee.borrow().clone();
        for p in file.iter() {
            match committee_file_at(p, node, self.net) {
                Ok(c) => anchors.push(c),
                Err(x) => println!("the committee's file {p} is not read ({x}): the committee is followed from the outputs under its id alone"),
            }
        }
        let Some(n) = node.as_mut() else { return Default::default() };
        let f = crate::cfollow::follow(n, self.net, &self.dir, &self.m.committee_id, &anchors, &self.tables.borrow(), now);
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
/// read (waiting, and in the chain `KEEP_DAA` back), and for each that disputes a price of its market (its own transaction
/// says a price point; its hint names the committee, the market and the time) within the dispute's period: its kept
/// signature of that time, where it holds one and its key is in that time's epoch table, posted once a market and a
/// time (several records in one post), within its share of `--post-max` a day (`Purse`); then the statements of no price
/// that stand (`silences_asked`), out of the share of their own. Its own posts are read first, waiting and in the
/// chain, and its journal: a time it posted is never posted again, and a price it did not sign at the time is never
/// signed.
pub(crate) fn answer_round(mb: &Member, node: &mut crate::tcmds::N, now: u64) -> R<Round> {
    let committee = mb.m.committee_id;
    let market = mb.market;
    let mut out = Round::default();
    if node.is_none() {
        return Err("--answer reads the chain: give --node URL".into());
    }
    // (The committee followed on chain, whatever files the member began with: review IR13, IR13-2.)
    let followed = mb.follow(node, now);
    roll_duty(mb, node, now, &followed);
    mb.epoch_ends.set(followed.c.as_ref().map(|c| c.s.from + c.s.p.epoch - now as i64).filter(|left| *left > 0).map(|left| std::time::Instant::now() + std::time::Duration::from_millis(left as u64 * 100)));
    if followed.standing {
        // (The charges on this member's key and market: answered, decided and settled, paid by its coins.)
        let coins = mb.coins(node.as_mut().ok_or("no node")?, &HashSet::new())?;
        let (left, orphan) = mb.defender.round(node, coins, &followed, now as i64);
        if orphan {
            // (A kept change the node no longer has: `Member::orphaned`.)
            mb.change.borrow_mut().clear();
        }
        if mb.submit() {
            mb.change.borrow_mut().extend(left);
        }
    }
    let tables = mb.tables_with(&followed);
    let n = node.as_mut().ok_or("--answer reads the chain: give --node URL")?;
    let since = now.saturating_sub(KEEP_DAA);
    mb.behind.set(false);
    let mut place = mb.place("disputes");
    // (Decision 137: disputes not read this round leave the days to post; the round's error is said after them.)
    let read = disputes_of(n, mb.net, &mb.libs, since, now, &mut place);
    mb.placed(place, "disputes", read.is_ok());
    let (disputes, unread) = match read {
        Ok(d) => (d, None),
        Err(x) => (vec![], Some(format!("the disputes were not read this round: {x}"))),
    };
    // (The times asked, each with what asks it and the purse that pays its post.)
    let mut asked: Vec<(i64, String, Purse)> = vec![];
    for s in &disputes {
        let what = format!("the dispute {} ({} of the library {}, kind {} of DAA {})", &s.id[..16.min(s.id.len())], s.d.script, &to_hex(&s.lib)[..16], s.d.kind, s.d.t0);
        if !s.d.asks_price() {
            println!("passed over: {what} disputes {}: it asks no post", match s.d.point { Some(p) => format!("the point {p} of a statement on no position"), None => "a whole statement".to_string() });
            continue;
        }
        // (A point is answered until it may lapse: its period, or P_PRICE where that is longer.)
        if s.daa.is_some_and(|d| d as i64 + s.d.dispute_period.max(kpf_protocol::thin::P_PRICE) <= now as i64) {
            continue;
        }
        // (Decision 357 of docs/DESIGN-STAKE-CAP.md: whichever point is disputed, a wrong price is answered WRONG within
        // that dispute, so the price of every leg is posted.)
        // (The markets of the statement's legs, held to its own transaction, whatever the hint says.
        // Where those are not read, nothing is posted: a hint alone is the disputer's word, and a post on it spends a
        // member's budget for any market a griefer names (review IR13, IR13-4).)
        let markets = match markets_read(n, s, mb.net) {
            Ok((v, from)) => {
                let named = v[s.d.point.map(|p| ((p + 1) / 2 - 1).max(0) as usize).filter(|i| *i < v.len()).unwrap_or(0)];
                match s.ask {
                    Some(a) if !v.contains(&(a.committee, a.market)) || a.t0 != s.d.t0 => println!("{what}: its hint names the market {} of DAA {}; the statement's legs (read from {from}, held to its own transaction) say the market {}: the statement's is taken", &to_hex(&a.market)[..16], a.t0, &to_hex(&named.1)[..16]),
                    _ => println!("{what}: its market {} read from the statement's legs ({from}), held to its own transaction", &to_hex(&named.1)[..16]),
                }
                v
            }
            Err(why) => {
                let hint = s.ask.map(|a| format!(" (its hint names the market {} of DAA {})", &to_hex(&a.market)[..16], a.t0)).unwrap_or_default();
                println!("passed over: {what} is of a statement whose market is not read{hint}: {why}; a hint alone is not believed, and no post is paid on it");
                continue;
            }
        };
        if !markets.contains(&(committee, market)) {
            continue;
        }
        if !asked.iter().any(|(t, ..)| *t == s.d.t0) {
            asked.push((s.d.t0, s.id.clone(), Purse::Disputes));
            seen_line(&mb.dir, "disputed.jsonl", json!({ "committee": to_hex(&committee), "market": to_hex(&market), "t0": s.d.t0, "daa": s.d.t0 }));
        }
    }
    // (Options, step O0: docs/DESIGN-OPTIONS.md 2.8, 1 and 8.2, 2. With --post-days, each grid time of the last ten
    // minutes that is a day of its market, and each day whose signature it keeps (decision 138: kept until its post is
    // seen in the chain, within the day table's life), is asked of the member unasked, as a dispute asks it: its kept
    // signature of it posted once, and again where that post is lost. A day it cannot post is said once.)
    if let Some(len) = mb.days {
        let mut days = kpf_protocol::options::days_between(&market, now as i64 - DAY_POST_BACK, now as i64, len);
        days.extend(kept_days(&mb.dir, &mb.key, &market, len, now as i64));
        for d in days {
            if !asked.iter().any(|(t, ..)| *t == d) && !day_seen_mark(&mb.dir, d, &market).exists() {
                asked.push((d, DAY_ASKED.to_string(), Purse::Days));
            }
        }
    }
    // (The disputes and the days in the order of their times; the silences after them, the oldest unanswered first.)
    asked.sort_by(|a, b| (a.0, &a.1).cmp(&(b.0, &b.1)));
    match silences_asked(mb, n, &tables, now) {
        Ok(v) => {
            for (t, id) in v {
                if !asked.iter().any(|(x, ..)| *x == t) {
                    asked.push((t, id, Purse::Silence));
                }
            }
        }
        Err(x) => println!("the statements of no price were not read this round: {x}"),
    }
    if asked.is_empty() {
        if mb.notes {
            day_notes_duty(mb, node, &tables, now);
        }
        return unread.map_or(Ok(out), Err);
    }
    let first = asked.iter().map(|(t, ..)| *t).min().unwrap_or(0).max(0) as u64;
    let mine = posts_of(n, mb.net, &[mb.key], first)?;
    let mut records = vec![];
    for (t0, did, purse) in &asked {
        let day = did == DAY_ASKED;
        // (A day's line is said once; a day just passed whose signature is not kept yet says nothing.)
        let say = |line: String| {
            if !day || mb.told.borrow_mut().insert(*t0) {
                println!("{line}");
            }
        };
        let Some(sp) = kept(&mb.dir, &mb.key, &committee, &market, *t0) else {
            if !day || now as i64 - t0 > DAY_QUIET {
                say(format!("not posted for DAA {t0} ({}): no kept signature of that time in {} (a member that was not signing then has none, and never signs a past time anew)", if day { DAY_ASKED.to_string() } else { format!("{} {}", if *purse == Purse::Silence { "asked by the statement of no price" } else { "disputed by" }, &did[..16.min(did.len())]) }, mb.dir.display()));
            }
            continue;
        };
        let before = published(mb.key_path, &mine, &mb.key, &committee, &market, *t0);
        // (Decision 138: a day's post read in the chain is done, its mark written; one waiting at the node is waited for;
        // one its journal says was sent and that is neither, DAY_REPOST after it, is sent again, the same signature (two
        // identical signatures are never proof).)
        let mut lost = false;
        if day {
            let ours = |s: &Seen| s.post.committee == committee && s.post.verified().iter().any(|r| r.market == market && r.sp.t0 == *t0 && r.sp.key == mb.key && r.sp.price == sp.price);
            if mine.iter().any(|s| s.daa.is_some() && ours(s)) {
                let _ = std::fs::write(day_seen_mark(&mb.dir, *t0, &market), format!("{now}\n"));
                continue;
            }
            if mine.iter().any(|s| s.daa.is_none() && ours(s)) {
                continue;
            }
            lost = before == [sp.price] && journal_sent_at(mb.key_path, &committee, &market, *t0).is_none_or(|at| at + DAY_REPOST <= now);
            if lost {
                println!("the day of its market at DAA {t0}: its post (its journal) is neither waiting at the node nor in the chain: sent again");
            }
        }
        if before == [sp.price] && !lost {
            if !day {
                println!("posted already: its price {} KAS of DAA {t0} (read from its journal and the chain): not posted again", crate::args::fmt_kas(sp.price as i128));
            }
            continue;
        }
        if !before.is_empty() && !lost {
            say(format!("NOT POSTED: this key published {:?} for DAA {t0} and keeps {}: a second price for one time is proof against the member", before, sp.price));
            continue;
        }
        match table_for(&tables, &committee, *t0, Some(&mut *n), mb.net) {
            Ok(t) if t.s.members.iter().any(|x| x.taken() && x.key == mb.key) => {
                if day {
                    println!("the day of its market at DAA {t0}: its kept signature posted unasked (docs/DESIGN-OPTIONS.md 2.8, 1)");
                }
                records.push((*purse, Record { market, sp }))
            }
            Ok(t) => say(format!("not posted for DAA {t0}: this key is not in the epoch table of its epoch [{}, {}): a signature of it adds no weight", t.s.from, t.s.until)),
            Err(x) => say(format!("not posted for DAA {t0}: {x}")),
        }
    }
    let spent: HashSet<TransactionOutpoint> = HashSet::new();
    let of = |p: Purse| records.iter().filter(|(x, _)| *x == p).map(|(_, r)| *r).collect::<Vec<Record>>();
    let mut chunks: Vec<(Purse, Vec<Record>)> = vec![];
    for p in [Purse::Disputes, Purse::Days, Purse::Silence] {
        chunks.extend(of(p).chunks(kpf_protocol::post::RECORDS_MAX).map(|c| (p, c.to_vec())));
    }
    let mut empty: Vec<Purse> = vec![];
    for (purse, chunk) in chunks {
        if empty.contains(&purse) {
            continue;
        }
        let post = Post { committee, records: chunk.clone() };
        let coin = {
            let n = node.as_mut().expect("a node");
            mb.coins(n, &spent)?.into_iter().next().ok_or_else(|| format!("no coin of the member's key {} at the node: a post spends one of its own", p2pk_address(&mb.key, mb.net)))?
        };
        let rate = mb.rate_soon(node.as_mut().expect("a node"), now);
        let b = kpf_protocol::post::post_tx(&coin, &post, rate).map_err(crate::cmds::e)?;
        let sg = b.sign(&mb.keys).map_err(crate::cmds::e)?;
        // (A budget a market: a stream of disputes in one market spends nothing of another's, review IR13, IR13-4; and in a
        // market a purse for the disputes, one for the days and one for the silence, reviews A24D-4 and A24E-5.)
        let paid = spent_since(mb.key_path, &market, now.saturating_sub(DAY_DAA), purse);
        if paid + sg.fee > purse.of(mb.post_max) {
            println!("ALARM: NOT POSTED: the posts of the last day of the market {} for {} paid {} KAS, and this one {} KAS more is beyond --post-max {} KAS a day a market ({} KAS of it for them)", &to_hex(&market)[..16], purse.said(), crate::args::fmt_kas(paid as i128), crate::args::fmt_kas(sg.fee as i128), crate::args::fmt_kas(mb.post_max as i128), crate::args::fmt_kas(purse.of(mb.post_max) as i128));
            empty.push(purse);
            continue;
        }
        let id = sg.tx.id().to_string();
        if mb.submit() {
            journal_post(mb.key_path, &post, &id, sg.fee, now, purse)?;
        }
        let times: Vec<String> = chunk.iter().map(|r| r.sp.t0.to_string()).collect();
        if let Err(x) = crate::ocmds::finish_signed(mb.a, &format!("price post: {} record(s), DAA {}", chunk.len(), times.join(", ")), &sg, mb.net, node, mb.submit()) {
            if mb.submit() {
                journal_failed(mb.key_path, &id);
            }
            return Err(mb.orphaned(x));
        }
        mb.kept_change(&sg.tx);
        // (Review A24E-5: said while there is time to raise it.)
        let left = purse.of(mb.post_max).saturating_sub(paid + sg.fee);
        if left <= purse.of(mb.post_max) / 10 {
            println!("ALARM: a tenth or less is left of what the member posts for {} on the market {} in a day: {} of {} KAS (--post-max {} KAS a day a market). Once it is used up they are not posted until the first post is a day old: run the member with a larger --post-max", purse.said(), &to_hex(&market)[..16], crate::args::fmt_kas(left as i128), crate::args::fmt_kas(purse.of(mb.post_max) as i128), crate::args::fmt_kas(mb.post_max as i128));
        }
        let _ = coin;
        out.posts += 1;
        out.records += chunk.len();
    }
    // (What every member posted of the times asked, as read: `committee show` reads it.)
    let n = node.as_mut().expect("a node");
    if let Ok(t) = table_for(&tables, &committee, asked[0].0, Some(&mut *n), mb.net) {
        let keys: Vec<[u8; 32]> = t.s.members.iter().filter(|x| x.taken()).map(|x| x.key).collect();
        if let Ok(all) = posts_of(n, mb.net, &keys, first) {
            let records = records_of(&all, &committee);
            for r in &records {
                if asked.iter().any(|(t, ..)| *t == r.sp.t0) && r.market == market {
                    seen_line(&mb.dir, "posts-seen.jsonl", json!({ "committee": to_hex(&committee), "market": to_hex(&market), "t0": r.sp.t0, "key": to_hex(&r.sp.key), "price": r.sp.price }));
                }
            }
            // (Item 4: two prices of one key read here too: their proof written, and the forfeit sent where the loop
            // holds the committee's file.)
            for (x, y) in kpf_protocol::post::twice(&committee, &records) {
                if let Err(e) = member_forfeit(mb, node, &x, &y, now, Some(&followed)) {
                    println!("the forfeit of the key {} (two prices for DAA {}) was not sent: {e}", &to_hex(&x.sp.key)[..16], x.sp.t0);
                }
            }
        }
    }
    if mb.notes {
        day_notes_duty(mb, node, &tables, now);
    }
    unread.map_or(Ok(out), Err)
}

/// The times the standing statements of no price ask the member's kept signature of, each with the statement's id, the
/// oldest statement first (docs/DESIGN-SILENCE.md 5.2, decision 158; review A24D-4, decisions 441 and 443). A statement
/// is asked for while its output stands, and where the members' posts of one time at or after its `t0` reach the quorum
/// under an epoch table that still stands, no more: whoever answers it writes the note from those. Else the time
/// `no_price::post_time` gives, the same for every member; a time the member posted is not posted again, so it posts
/// for a statement once, and again at the next such time only where the quorum's posts did not come.
fn silences_asked(mb: &Member, n: &mut Node<crate::node::WsTransport>, tables: &[OLive<EpochTable>], now: u64) -> R<Vec<(i64, String)>> {
    let (committee, market) = (mb.m.committee_id, mb.market);
    let mut place = mb.place("silence");
    let read = no_prices_of(n, mb.net, &mb.libs, now.saturating_sub(NO_PRICE_BACK), now, &committee, &market, &mut place);
    mb.placed(place, "statements of no price", read.is_ok());
    let found = read?;
    if found.is_empty() {
        return Ok(vec![]);
    }
    let times = kept_times(&mb.dir, &mb.key, &market);
    let sparing = 2 * spent_since(mb.key_path, &market, now.saturating_sub(DAY_DAA), Purse::Silence) > Purse::Silence.of(mb.post_max);
    let spoken = found.iter().filter(|x| x.day <= 0).map(|x| x.s.t0).min().and_then(|t| quorum_newest(n, mb.net, tables, &committee, &market, t));
    let mut v: Vec<(i64, String)> = vec![];
    for x in &found {
        let (id, t0) = (&x.id[..16.min(x.id.len())], x.s.t0);
        if let Some(t) = spoken.filter(|t| x.day <= 0 && *t >= t0) {
            println!("the statement of no price {id} (t0 {t0}): the members' posts of DAA {t} reach the quorum and answer it: no post more for it");
            continue;
        }
        match kpf_protocol::no_price::post_time(t0, x.day, now as i64, sparing, &|t| times.contains(&t)) {
            Some(t) => {
                println!("the statement of no price {id} (t0 {t0}{}): its post is of DAA {t}", if x.day > 0 { format!(", no day note of D {}", x.day) } else { String::new() });
                if !v.iter().any(|(y, _)| *y == t) {
                    v.push((t, x.id.clone()));
                }
            }
            None if sparing && now as i64 - t0 <= kpf_protocol::thin::P_PRICE && x.day <= 0 => println!("the statement of no price {id} (t0 {t0}): more than half of what the posts for the silence may pay a day is spent: one post at the next multiple of {} DAA answers every statement before it", kpf_protocol::no_price::LATE_STEP),
            None => println!("the statement of no price {id} (t0 {t0}): no kept signature of {} in {}: not posted", if x.day > 0 { format!("D {}", x.day) } else { format!("a grid time from {t0} on") }, mb.dir.display()),
        }
    }
    Ok(v)
}

/// The times of the prices of `market` signed by `key` that `dir` keeps, by the names of their files (`kept_name`, and
/// the name of before, which says no market: `kept` holds it to one).
fn kept_times(dir: &Path, key: &[u8; 32], market: &[u8; 32]) -> HashSet<i64> {
    let ends = [format!("-{}-{}.json", &to_hex(key)[..8], &to_hex(market)[..8]), format!("-{}.json", &to_hex(key)[..8])];
    let Ok(rd) = std::fs::read_dir(dir) else { return HashSet::new() };
    rd.flatten().filter_map(|f| { let n = f.file_name().to_string_lossy().into_owned(); ends.iter().find_map(|e| n.strip_prefix("price-")?.strip_suffix(e.as_str())?.parse::<i64>().ok()) }).collect()
}

/// The newest time from `t0` on at which the members' posts of `market` in the chain make a price under an epoch table that stands at
/// the node, so that a note of it can still be written. `None`: there is none, or it could not be read.
fn quorum_newest<T: Transport>(n: &mut Node<T>, net: Network, tables: &[OLive<EpochTable>], committee: &[u8; 32], market: &[u8; 32], t0: i64) -> Option<i64> {
    let mut keys: Vec<[u8; 32]> = tables.iter().filter(|t| t.id.map(|h| h.as_bytes()) == Some(*committee)).flat_map(|t| t.s.members.iter().filter(|m| m.taken()).map(|m| m.key)).collect();
    keys.sort_unstable();
    keys.dedup();
    // (Those in a block: one that waits may be dropped.)
    let landed: Vec<Seen> = posts_of(n, net, &keys, t0.max(0) as u64).ok()?.into_iter().filter(|s| s.daa.is_some()).collect();
    let records = records_of(&landed, committee);
    let mut times: Vec<i64> = records.iter().filter(|r| r.market == *market && r.sp.t0 >= t0).map(|r| r.sp.t0).collect();
    times.sort_unstable();
    times.dedup();
    times.into_iter().rev().find(|t| {
        let Ok(table) = table_for(tables, committee, *t, Some(&mut *n), net) else { return false };
        Attestation::collect(&table.s, committee, market, *t, &kpf_protocol::post::of_table(&table.s, committee, market, *t, &records)).is_ok()
    })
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
pub(crate) fn day_note_due<T: Transport>(n: &mut Node<T>, tables: &[OLive<EpochTable>], committee: &[u8; 32], market: &[u8; 32], d: i64, net: Network, coins: &mut dyn FnMut(&mut Node<T>) -> R<Vec<kpf_protocol::tx::KeyUtxo>>, change_to: &[u8; 32], rate: u64) -> R<DayNoteDue> {
    let table = table_for(tables, committee, d, Some(&mut *n), net)?;
    let keys: Vec<[u8; 32]> = table.s.members.iter().filter(|x| x.taken()).map(|x| x.key).collect();
    let seen = posts_of(n, net, &keys, d.max(0) as u64)?;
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
    // (Read whatever output it stands at: a writing behind another operation of its transaction leaves it at another than
    // the first. Review A24D-2's pattern.)
    let found = crate::ccmds::day_notes_found(n, &known, committee, market, d, net)?;
    if found.writings > 0 || day.op.index == 0 {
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
fn day_notes_duty(mb: &Member, node: &mut crate::tcmds::N, tables: &[OLive<EpochTable>], now: u64) {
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
            let rate = mb.rate_soon(n, now);
            let (b, note) = match day_note_due(n, tables, &committee, &market, d, mb.net, &mut coins_of, &mb.key, rate)? {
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
fn member_forfeit(mb: &Member, node: &mut crate::tcmds::N, x: &Record, y: &Record, now: u64, followed: Option<&crate::cfollow::Followed>) -> R<()> {
    let committee = mb.m.committee_id;
    let (pa, pb) = proof_files(&mb.dir, &committee, x, y)?;
    let mark = mb.dir.join(format!("forfeit-{}-{}.sent", &to_hex(&x.sp.key)[..8], x.sp.t0));
    if forfeit_marked(&mark, node, now as i64, &x.sp.key, followed, &mut |l| println!("ALARM: {l}")) {
        return Ok(());
    }
    println!("TWO PRICES: the key {} posted {} and {} KAS for DAA {}: proof against it ({}, {})", to_hex(&x.sp.key), crate::args::fmt_kas(x.sp.price as i128), crate::args::fmt_kas(y.sp.price as i128), x.sp.t0, pa.display(), pb.display());
    let path = mb.committee.borrow().clone();
    if path.is_none() && !followed.is_some_and(|f| f.c.is_some()) {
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
    let sg = mb.send(node, "member forfeit: a key that posted two prices for one time", &b)?;
    mark_sent(&mark, mb.submit().then(|| sg.tx.id().to_string()), now as i64, json!({}));
    Ok(())
}

/// How long after a send the loop asks whether the node still holds it waiting (five seconds): a transaction just
/// accepted is no longer waiting, and is listed a moment later.
pub(crate) const DROP_GRACE: i64 = 50;

/// What a mark of an act sent once (a charge, a contest, a forfeit: a file of the loop's folder) says of it now
/// (decision 343 of docs/DESIGN-STAKE-CAP.md, review SC2-2: a mark was written at the send and never ended, so an act
/// that any other spend of its input dropped from the node was never sent again).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Mark {
    /// Not sent, or dropped and marked so.
    None,
    /// Sent: it waits at the node, or whether it does is not known, or it is known to have landed.
    Sent,
    /// Sent, and the node holds it waiting no more: it landed, or it was dropped. What it wrote says which.
    Left,
}

/// The mark `p` at `now`.
pub(crate) fn mark_at(p: &Path, node: &mut crate::tcmds::N, now: i64) -> Mark {
    if !p.exists() {
        return Mark::None;
    }
    // (A mark with no transaction named: written by hand, by a dry run, or for an act there is no need of.)
    let Ok(v) = read_json(&p.display().to_string()) else { return Mark::Sent };
    if v["dropped"].as_bool() == Some(true) {
        return Mark::None;
    }
    let (Some(txid), Some(at)) = (v["txid"].as_str(), v["daa"].as_i64()) else { return Mark::Sent };
    if v["landed"].as_bool() == Some(true) || now < at + DROP_GRACE {
        return Mark::Sent;
    }
    match node.as_mut().map(|n| n.waiting(txid)) {
        Some(Ok(false)) => Mark::Left,
        _ => Mark::Sent,
    }
}

/// The mark `p` written for the act sent in the transaction `txid` at `now` (none for a dry run, whose mark is not asked
/// of the node), with `more` of its own; the times it was dropped before kept.
pub(crate) fn mark_sent(p: &Path, txid: Option<String>, now: i64, more: Value) {
    let drops = read_json(&p.display().to_string()).ok().and_then(|v| v["drops"].as_i64()).unwrap_or(0);
    let mut v = json!({ "daa": now, "drops": drops });
    if let Some(t) = txid {
        v["txid"] = json!(t);
    }
    for (k, x) in more.as_object().into_iter().flatten() {
        v[k] = x.clone();
    }
    let _ = write_json(p, &v);
}

/// The act of the mark `p` was dropped: it is sent again. How often it was by now.
pub(crate) fn mark_dropped(p: &Path) -> i64 {
    let Ok(mut v) = read_json(&p.display().to_string()) else { return 0 };
    let drops = v["drops"].as_i64().unwrap_or(0) + 1;
    v["drops"] = json!(drops);
    v["dropped"] = json!(true);
    let _ = write_json(p, &v);
    drops
}

/// Whether the forfeit of the key `key` marked in `p` is not to be sent (again): it was sent and waits or landed, or the
/// committee is not followed. A forfeit the node dropped while the key still holds what a forfeit takes is sent again,
/// said; `alarm` where it was dropped before.
pub(crate) fn forfeit_marked(p: &Path, node: &mut crate::tcmds::N, now: i64, key: &[u8; 32], followed: Option<&crate::cfollow::Followed>, alarm: &mut dyn FnMut(String)) -> bool {
    match mark_at(p, node, now) {
        Mark::None => return false,
        Mark::Sent => return true,
        Mark::Left => {}
    }
    let Some(f) = followed.filter(|f| f.standing) else { return true };
    let holds = f.c.as_ref().is_some_and(|c| c.s.members.iter().any(|m| m.taken() && m.key == *key)) || f.exits.iter().any(|x| x.s.key == *key && !x.s.held() && x.s.forfeit().is_ok());
    if !holds {
        return true;
    }
    let drops = mark_dropped(p);
    let line = format!("the forfeit of the key {} left the node and took nothing (another spend of the committee's output landed first): dropped {drops} time(s), sent again (decision 343 of docs/DESIGN-STAKE-CAP.md)", &to_hex(key)[..16]);
    if drops > 1 {
        alarm(line);
    } else {
        println!("{line}");
    }
    false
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
    rolled_landings(mb, node, now);
    let Some(n) = node.as_mut() else { return };
    if table_for(&mb.tables_with(f), &committee, now as i64, Some(&mut *n), mb.net).is_ok() {
        return;
    }
    let path = mb.committee.borrow().clone();
    let r = (|| -> R<()> {
        let live = match (&f.c, path) {
            (Some(c), _) => c.clone(),
            (None, Some(p)) => committee_live(&p, node, mb.net, now as i64)?,
            (None, None) => return Err(format!("no epoch table of the committee covers the present DAA {now}, and the committee is not known to this member (none of it under its id at the node): give --committee FILE, or an epoch table of it, and the member's loop rolls it")),
        };
        let Some(m) = live.s.roll_steps(now as i64) else {
            return Err(format!("the committee was rolled to [{}, {}) and no table of that roll is known to this member: its roll's transaction was not read", live.s.from, live.s.from + live.s.p.epoch));
        };
        let n = node.as_mut().expect("a node");
        // (Decision 240 of docs/DESIGN-STAKE-CAP.md, live run 56: a roll waiting at the node spends the committee's
        // output; the member's loop followed the committee back to that output and sent the same roll again every round,
        // 25 times, each refused. While a transaction waiting at the node spends it, nothing is rolled.)
        let at = p2sh_address(&CObj::Committee(live.s).redeem(), mb.net);
        if n.waiting_spends(std::slice::from_ref(&at))?.contains(&format!("{}:{}", live.op.transaction_id, live.op.index)) {
            if mb.told.borrow_mut().insert(i64::MIN + live.daa as i64) {
                println!("roll: a transaction waiting at the node spends the committee's output {}:{} (a roll sent before, this member's or another's): not rolled again while it waits", live.op.transaction_id, live.op.index);
            }
            return Ok(());
        }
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
        let rate = mb.rate_soon(n, now);
        let (b, r2, t, days) = kpf_protocol::committee_build::roll_days(&live, m, &coins, &mb.key, rate).map_err(crate::cmds::e)?;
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

/// Decision 244 of docs/DESIGN-STAKE-CAP.md (live run 56): the files of the tables the member's rolls wrote (in the out
/// dir, written before the roll landed, so of no DAA) get the landing the node lists, once it lists them, so that
/// `price write --from-chain --epoch-table FILE` takes them as they are, with no `node status --update`. Tables whose
/// retire is due are not looked for.
fn rolled_landings(mb: &Member, node: &mut crate::tcmds::N, now: u64) {
    let Some(n) = node.as_mut() else { return };
    let dir = crate::ocmds::out_dir(mb.a, false);
    let Ok(rd) = std::fs::read_dir(&dir) else { return };
    let names: Vec<String> = rd.flatten().filter_map(|x| x.file_name().to_str().map(String::from)).filter(|f| f.ends_with("-epoch-table.json") || f.ends_with("-day-table.json")).collect();
    let committee = to_hex(&mb.m.committee_id);
    let tags: HashSet<String> = std::fs::read_to_string(mb.rolled_path())
        .unwrap_or_default()
        .lines()
        .filter_map(|l| serde_json::from_str::<Value>(l).ok())
        .filter(|l| l["committee"].as_str() == Some(committee.as_str()) && l["retireFrom"].as_i64().is_some_and(|r| r > now as i64))
        .filter_map(|l| l["txid"].as_str().map(|t| t.chars().take(8).collect()))
        .collect();
    for name in names.iter().filter(|f| tags.iter().any(|t| f.starts_with(&format!("{t}-")))) {
        let p = dir.join(name);
        let Ok(mut v) = crate::files::read_json(&p.display().to_string()) else { continue };
        if v.get("daa").and_then(Value::as_u64).is_some() {
            continue;
        }
        let Ok(mut f) = crate::files::ObjFile::from_json(&v) else { continue };
        if let Ok(true) = crate::cmds::at_node(n, &mut f, mb.net) {
            v["daa"] = json!(f.daa);
            if write_json(&p, &v).is_ok() {
                println!("the table of this member's roll landed at DAA {}: its file {} says so", f.daa.unwrap_or(0), p.display());
            }
        }
    }
}

/// The tables the member's rolls wrote, retired once their time came (`KpfEpochTable.retire`: anyone, a whole window after
/// its end; what a table holds goes to the key its roll named, this member's: review IR13, IR13-6); and every day table
/// of the committee the loop knows, whoever rolled it, once its thirty days are over (decision 345 of
/// docs/DESIGN-STAKE-CAP.md: `retire_days`).
fn retire_duty(mb: &Member, node: &mut crate::tcmds::N, now: u64) {
    let lines: Vec<Value> = std::fs::read_to_string(mb.rolled_path()).unwrap_or_default().lines().filter_map(|l| serde_json::from_str(l).ok()).collect();
    let committee = mb.m.committee_id;
    let mut mine: Vec<kpf_protocol::committee::DayTable> = vec![];
    for l in lines {
        if l["retireFrom"].as_i64().is_none_or(|r| r > now as i64) {
            continue;
        }
        let decoded = l["table"].as_str().and_then(|h| kpf_protocol::error::from_hex(h).ok()).and_then(|r| CObj::decode(&r).ok());
        // (A day table of its roll: retired with every other the loop knows, below.)
        if let Some(CObj::DayTable(dt)) = decoded {
            mine.push(dt);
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
    let Some(n) = node.as_mut() else { return };
    let due = match crate::cfollow::days_due(n, mb.net, &mb.dir, &committee, &mine, now) {
        Ok(v) => v,
        Err(x) => return println!("NOT RETIRED: the day tables whose thirty days are over were not looked for: {x}"),
    };
    for d in due {
        let r = (|| -> R<()> {
            let n = node.as_mut().ok_or("no node")?;
            let coin = mb.coins(n, &HashSet::new())?.into_iter().next().ok_or("no coin of the member's key")?;
            let b = kpf_protocol::committee_build::day_retire(&d, std::slice::from_ref(&coin), &mb.key, mb.rate()).map_err(crate::cmds::e)?;
            println!("{}", day_retired_said(&d, mb.net));
            mb.send(node, "day retire (a member's loop)", &b).map(|_| ())
        })();
        if let Err(x) = r {
            println!("NOT RETIRED: {x}");
        }
    }
}

/// What a loop says of the day table `d` it retires (decision 345 of docs/DESIGN-STAKE-CAP.md).
pub(crate) fn day_retired_said(d: &OLive<kpf_protocol::committee::DayTable>, net: Network) -> String {
    format!("retire: the day table of DAA {}, its thirty days over: its {} KAS to the key its roll named, {}; its members' word on that day ends with it (decision 345 of docs/DESIGN-STAKE-CAP.md)", d.s.day, crate::args::fmt_kas(d.value as i128), p2pk_address(&d.s.pay, net))
}

// ---------------------------------------------------------------- the commands

/// `price post` (item 2 of docs/RESEARCH-COMMITTEE-ONCHAIN.md 7.2): a member posts its own signed prices by hand: each
/// `--signed-price FILE` (as `price sign` and `member run` write them; of one committee, each signed by `--key`), in one
/// post (at most six), on a coin of the member key's own address (the node's list, or `--funding FILE`), its change
/// back to that address. With a node, what the key already published is read first (its journal of posts, beside its key
/// file, and its posts waiting and in the chain, `KEEP_DAA` back): a time posted is refused, a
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
            let first = records.iter().map(|r| r.sp.t0).min().unwrap_or(0).max(0) as u64;
            posts_of(n, net, &[key], first)?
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
        journal_post(key_path, &post, &id, sg.fee, now, Purse::Disputes)?;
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
/// (`table_for`), every post of its members read (waiting at the node, and in the chain from the time on), the
/// signed prices the table takes. Says each record of that market and time, and two prices of one key (their proof
/// written into `dir`).
pub(crate) fn read_market<T: Transport>(n: &mut Node<T>, net: Network, dir: &Path, given: &[OLive<EpochTable>], committee: &[u8; 32], market: &[u8; 32], t0: i64, said: bool) -> R<(OLive<EpochTable>, Vec<SignedPrice>)> {
    let present = n.check_network()?;
    std::fs::create_dir_all(dir).map_err(|x| format!("{}: {x}", dir.display()))?;
    // (The committee followed on chain from the tables given: review IR13, IR13-2.)
    let f = crate::cfollow::follow(n, net, dir, committee, &[], given, present);
    if said {
        for s in &f.said {
            println!("{s}");
        }
    }
    let mut tables = given.to_vec();
    tables.extend(f.tables);
    let table = table_for(&tables, committee, t0, Some(&mut *n), net)?;
    let keys: Vec<[u8; 32]> = table.s.members.iter().filter(|m| m.taken()).map(|m| m.key).collect();
    let seen = posts_of(n, net, &keys, t0.max(0) as u64)?;
    if said {
        println!("posts of the market {} at DAA {t0}: the epoch table [{}, {}) of {} member(s); {} post(s) of them read (waiting at the node, and in the chain from DAA {t0})", &to_hex(market)[..16], table.s.from, table.s.until, keys.len(), seen.len());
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

#[cfg(test)]
mod purse_tests {
    use super::*;

    /// Review A24E-5 (decision 377 of docs/DESIGN-STAKE-CAP.md): the three purses are the whole of `--post-max` and no more;
    /// the default's pays a dispute at every time of the grid of a day at live run 61's 0.00256 KAS a post; the days' one
    /// is its own, and pays its day's post several times over at twice the members' highest rate of that run.
    #[test]
    fn the_purses_share_the_most_and_the_disputes_one_is_not_used_up() {
        let all = [Purse::Disputes, Purse::Silence, Purse::Days];
        for max in [1u64, 59, 100_000_000, POST_MAX as u64] {
            assert_eq!(all.iter().map(|p| p.of(max)).sum::<u64>(), max);
        }
        assert!(Purse::Disputes.of(POST_MAX as u64) >= 8_640 * 256_000);
        assert!(Purse::Days.of(POST_MAX as u64) >= 20 * 1_813 * 1_000);
        for p in all {
            assert_eq!(Purse::of_line(&json!({ "for": p.word() })), p);
        }
        assert_eq!(Purse::of_line(&json!({})), Purse::Disputes, "a line written before the purses");
    }
}
