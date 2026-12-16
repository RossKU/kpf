//! The chain followed as the reference project's Indexer follows it (`vendor/kob/crates/kobd/src/indexer/follower.rs`),
//! for the three readers of this tool: the watch's (`bwatch::read_chain`), the Indexer of a bilateral registry
//! (`bsync::sync_read`) and the reserve-backed registry's (`xcmds::sync_read`, and its executor's rounds).
//!
//! The store is the reader's cursor file. It holds the chain behind the cursor (`chain`, the oldest first): each chain
//! block read, and what the folder did of the transactions it accepted (`acts`: the files written, those moved to
//! `spent/`, the lines added to `trades.jsonl` and `options.jsonl`, and the outpoints the transaction spent). The cursor (`hash`) is the
//! newest block the folder applied. Blocks read after it wait, with their accepted ids, for the reader's walk, which
//! needs the chain read up to the node's present.
//!
//! Each answer is asked from the newest block read. Its removed chain blocks are taken first: what the folder did of
//! each is undone, the newest first. Then its added blocks are stored. Undone means:
//! - a file the transaction wrote goes to `undone/`: its object was never made, and nothing is deleted;
//! - a file it moved to `spent/` comes back: the object stands again; so does any file of `spent/` whose object's
//!   output it spent, named in its act or not (another process keeping the folder may have moved it first: live run 44);
//! - a line it added to `trades.jsonl` or `options.jsonl` is taken out: the trade (or the option's match or close) was
//!   not made;
//! - what it spent is the reader's place again (`stood`), and what it made is not.
//!
//! A transaction that the new chain accepts again is read again by the reader's walk, with its new landing.
//!
//! The present is an answer that adds and removes nothing, or one the node did not cut (`IdStep::uncut`, fewer than
//! nine chain blocks, with no window asked). It is never a snapshot of the sink.
//!
//! # Failure policy (the reference's)
//!
//! - A transport error, a timeout, or `consensus is currently in a transitional ibd state`: nothing moves. The reader
//!   says so and tries again (the loop's retry rounds). After a timeout each answer is asked within a window of blue
//!   score ahead of the place read (`minConfirmationCount`, the reference's `rpc::window`): split on a timeout, grown
//!   when fast, and given up once an answer asked whole reaches the present within its target.
//! - `cannot find header`: the stored chain is walked back to the newest block the node knows (by halves), and what
//!   the folder did above it is undone. The reading goes on from there.
//! - None known, or `retention root`: the reading stops (`gap`), and nothing more is asked until the folder is begun
//!   again (`--from-now`, or `--begin-from` another folder).
//! - A removed list that contradicts the stored chain: the reading stops (`gap`). The tool never guesses.
//! - The node removed chain blocks and added none: nothing moves, and it is asked again later.
//!
//! # What a round reads at most
//!
//! A `Budget`: so many answers, so many bytes of them, and so long by this machine's clock (checked between answers).
//! Each answer is bounded by the node (2,480 merged blocks), by `ANSWER_WITHIN`, and after a timeout by the window.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use kaspa_consensus_core::tx::{Transaction, TransactionOutpoint};
use serde_json::{json, Map, Value};

use crate::cmds::R;
use crate::files::{outpoint_from, read_json, write_json};
use crate::node::{IdStep, Node, Transport};

/// What the folder did is kept for chain blocks this many DAA deep: twelve hours at ten a second, the finality depth of
/// rusty-kaspa at 10 BPS (`finality_duration` of twelve hours) and the reference's reorg window (`reorg_window_hours`).
/// A block deeper is final: nothing of it can be undone.
pub const REORG_WINDOW_DAA: u64 = 432_000;
/// The newest chain blocks kept whatever the folder did of them: a removed list is held to them, and a rewind is found
/// among them. About two to three minutes of chain; the reorganizations measured on testnet-10 remove one or two.
pub const DENSE: usize = 1_000;
/// The newest chain blocks whose accepted ids are kept behind the cursor (review T37-4: the node's index can list a
/// spend after its block is read), and the most ids so kept.
pub const RECENT: usize = 300;
pub const RECENT_IDS: usize = 20_000;
/// An object is settled once its landing is this deep: the reference's settle depth (`settle_depth_daa`, about ten
/// seconds at ten a second). A listing says it; the watch does not wait for it.
pub const SETTLE_DAA: u64 = 100;
/// A copy or an anchor the node lists, written by a transaction that no chain block of the store accepted, landed after
/// the chain read while its landing is within this many DAA of the present: it is owed, and the next round reads on.
/// Older, it is older than the stored chain (a gap, said). The node's list is newer than the chain read: it is asked
/// after it, and it shows what the virtual block accepts before any chain block does (live run 36, second part).
pub const AHEAD_DAA: u64 = SETTLE_DAA;
/// An object the folder saw standing whose spender is not read is owed, and read on, until this many rounds read the
/// chain to the present and `AHEAD_DAA` passed with it owed and nothing ahead: its spender is then older than the stored
/// chain.
pub const OWED_ROUNDS: u32 = 3;
/// A chain answer is waited for this long (each doubling of the window's timeout scale doubles it).
pub const ANSWER_WITHIN: Duration = Duration::from_secs(10);
/// A windowed answer should come in about this long: the window halves above it and doubles below half of it.
const TARGET: Duration = Duration::from_secs(2);
/// An answer should be about this large at the most (decision 122): the window opens, or halves, above it, and doubles
/// only below half of it. The connection refuses a message above 16 MiB (`tungstenite`'s frame); live run 54's catch-up
/// was refused one answer of 16.9 MB (2,480 chain blocks of some 52 accepted ids each, about 70 bytes an id).
pub const BYTES_TARGET: usize = 4 << 20;

/// Whether the connection refused an answer for its size (`tungstenite`: "Space limit exceeded: Message too long").
pub fn too_large(x: &str) -> bool {
    x.contains("Message too long") || x.contains("Space limit exceeded")
}
/// Where the reader writes its trades.
pub const TRADES: &str = "trades.jsonl";
/// Where a bilateral registry's reader writes the matches of series' orders and the closes of option positions at their
/// day (docs/DESIGN-OPTIONS.md, decision 51).
pub const OPTIONS: &str = "options.jsonl";
/// The files of lines a reader adds to, each line kept under the act of the transaction that added it.
const LINE_FILES: [&str; 2] = [TRADES, OPTIONS];
/// Where the files of what was undone go.
pub const UNDONE: &str = "undone";

/// What a reading may take at most: answers, bytes, and time by this machine's clock (checked between answers).
#[derive(Clone, Copy, Debug)]
pub struct Budget {
    pub answers: usize,
    pub bytes: usize,
    pub time: Duration,
}

/// A round of a loop: the watch's own reading, and a registry's folder kept on the loop's connection.
pub const ROUND: Budget = Budget { answers: 16, bytes: 16 << 20, time: Duration::from_secs(3) };
/// The watch's reading while a watched object's spender is unread (review T36-1: a lie is read whatever it costs).
pub const MISSING: Budget = Budget { answers: 200, bytes: 256 << 20, time: Duration::from_secs(30) };
/// A command run once (`registry sync`).
pub const COMMAND: Budget = Budget { answers: 200, bytes: 256 << 20, time: Duration::from_secs(120) };

/// What the folder did of one transaction accepted by a chain block.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Act {
    pub tx: String,
    /// The landing it was given.
    pub daa: u64,
    /// Files it wrote, files it moved to `spent/` (names in the folder), lines it added (file, line).
    pub wrote: Vec<String>,
    pub spent: Vec<String>,
    pub lines: Vec<(String, String)>,
    /// What the transaction spent.
    pub ins: Vec<TransactionOutpoint>,
}

/// A chain block of the store.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Block {
    pub hash: String,
    /// The ids its answer said it accepted, kept while it is not walked and for the newest `RECENT` behind the cursor.
    pub ids: Option<Vec<String>>,
    pub acts: Vec<Act>,
    /// The node's DAA score when it was read: its own is no later.
    pub seen: u64,
    /// The stored block before it is its parent on the chain.
    pub linked: bool,
}

/// Why a reading stopped short.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Stop {
    /// Nothing moved: it is asked again later.
    Retry(String),
    /// The reading stops until the folder is begun again.
    Gap(String),
}

/// What one reading did.
#[derive(Clone, Debug, Default)]
pub struct Read {
    pub answers: usize,
    pub bytes: usize,
    /// An answer reached the node's present: every block up to it is read.
    pub reached: bool,
    pub added: usize,
    pub removed: usize,
    /// Removed chain blocks the store does not hold: none of the folder's acts were in them, or they are older than
    /// it keeps.
    pub unknown: usize,
    /// Stored blocks given up because the node did not know them (`cannot find header`).
    pub rewound: usize,
    /// What was undone, the newest first.
    pub undone: Vec<Act>,
    pub stop: Option<Stop>,
}

impl Read {
    /// What it read and undid, in a line.
    pub fn said(&self) -> String {
        let mut s = format!("{} chain answer(s), {} bytes: {} chain block(s) added, {} removed", self.answers, self.bytes, self.added, self.removed);
        if self.unknown > 0 {
            s.push_str(&format!(" ({} of them held nothing of the folder's)", self.unknown));
        }
        if self.rewound > 0 {
            s.push_str(&format!("; {} stored block(s) the node no longer knows given up", self.rewound));
        }
        if !self.undone.is_empty() {
            s.push_str(&format!("; {} transaction(s) undone", self.undone.len()));
        }
        s.push_str(if self.reached { "; at the node's present" } else { "; not at the node's present yet" });
        s
    }

    /// One line for each transaction undone.
    pub fn undone_lines(&self) -> Vec<String> {
        self.undone.iter().map(|a| format!("undone (a reorganization took it out of the chain): {} of DAA {}: {} file(s) to {UNDONE}/, {} back from spent/, {} trade line(s) taken out; read again where the chain accepts it again", &a.tx[..a.tx.len().min(8)], a.daa, a.wrote.len(), a.spent.len(), a.lines.len())).collect()
    }
}

/// The window of blue score an answer is asked within, once an answer timed out (the reference's `BatchWindow`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Window {
    pub cur: u64,
    empty_at: u64,
    timeout_at: u64,
    pub scale: u32,
}

impl Window {
    const MAX: u64 = 1 << 20;

    fn new() -> Window {
        Window { cur: 600, empty_at: 0, timeout_at: u64::MAX, scale: 1 }
    }

    /// The `minConfirmationCount` for a place at `blue` while the sink is at `sink`, and the blue score asked over.
    fn plan(&self, blue: u64, sink: u64) -> (Option<u64>, u64) {
        let until = blue.saturating_add(self.cur);
        if sink > until {
            (Some(sink - until), self.cur)
        } else {
            (None, sink.saturating_sub(blue))
        }
    }

    fn moved(&mut self) {
        self.scale = 1;
        self.empty_at = 0;
        self.timeout_at = u64::MAX;
    }

    /// An answer came in `took` of `bytes`: the window halves where it took longer than the target or was larger than
    /// `BYTES_TARGET`, and doubles, bounded, where it took less than half the target and was less than half that size.
    fn on_success(&mut self, took: Duration, bounded: bool, bytes: usize) {
        self.moved();
        if took > TARGET || bytes > BYTES_TARGET {
            self.cur = (self.cur / 2).max(1);
        } else if bounded && took < TARGET / 2 && bytes < BYTES_TARGET / 2 {
            self.cur = self.cur.saturating_mul(2).min(Self::MAX);
        }
    }

    fn on_empty(&mut self) {
        self.empty_at = self.empty_at.max(self.cur);
        let next = if self.timeout_at == u64::MAX { self.cur.saturating_mul(2).min(Self::MAX) } else { self.empty_at + (self.timeout_at - self.empty_at) / 2 };
        if next > self.empty_at {
            self.cur = next;
        } else {
            self.cur = self.timeout_at;
            self.scale = (self.scale * 2).min(8);
        }
    }

    fn on_timeout(&mut self, span: u64) {
        self.cur = self.cur.min(span.max(1));
        if self.empty_at >= self.cur {
            self.empty_at = 0;
        }
        self.timeout_at = self.timeout_at.min(self.cur);
        let next = if self.empty_at == 0 { self.cur / 4 } else { self.empty_at + (self.cur - self.empty_at.min(self.cur)) / 2 };
        let next = next.max(self.empty_at + 1).max(1);
        if next < self.cur {
            self.cur = next;
        } else {
            self.scale = (self.scale * 2).min(8);
        }
    }
}

/// A reader's store: its cursor file.
#[derive(Clone, Debug)]
pub struct Store {
    path: PathBuf,
    /// The reader's own fields of the file.
    pub rest: Map<String, Value>,
    pub blocks: Vec<Block>,
    /// `blocks[..walked]` the folder applied; the newest of them is the cursor.
    pub walked: usize,
    pub gap: Option<String>,
    pub window: Option<Window>,
    /// A block's blue score, asked of the node for the window.
    blue: Option<(String, u64)>,
}

fn ops_json(ops: &HashSet<TransactionOutpoint>) -> Value {
    let mut v: Vec<&TransactionOutpoint> = ops.iter().collect();
    v.sort_by_key(|o| (o.transaction_id.to_string(), o.index));
    Value::from(v.into_iter().map(|o| json!({ "txid": o.transaction_id.to_string(), "index": o.index })).collect::<Vec<_>>())
}

fn strs(v: Option<&Value>) -> Vec<String> {
    v.and_then(Value::as_array).map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default()
}

impl Act {
    fn to_json(&self) -> Value {
        json!({
            "tx": self.tx, "daa": self.daa, "wrote": self.wrote, "spent": self.spent,
            "lines": self.lines.iter().map(|(f, l)| json!([f, l])).collect::<Vec<_>>(),
            "ins": ops_json(&self.ins.iter().copied().collect()),
        })
    }

    fn from_json(v: &Value) -> Option<Act> {
        Some(Act {
            tx: v.get("tx")?.as_str()?.to_string(),
            daa: v.get("daa").and_then(Value::as_u64).unwrap_or(0),
            wrote: strs(v.get("wrote")),
            spent: strs(v.get("spent")),
            lines: v.get("lines").and_then(Value::as_array).map(|a| a.iter().filter_map(|x| Some((x.get(0)?.as_str()?.to_string(), x.get(1)?.as_str()?.to_string()))).collect()).unwrap_or_default(),
            ins: v.get("ins").and_then(Value::as_array).map(|a| a.iter().filter_map(|o| outpoint_from(o).ok()).collect()).unwrap_or_default(),
        })
    }
}

impl Store {
    /// The store of the file `path`; none where there is no file. A file of the forms before (`kpf-watch-cursor/1`,
    /// `kpf-cursor/2`) is read as a chain of one block: its place before (`prev`) where it kept one, so that the first
    /// map covers what the place after it read (review T37-4).
    pub fn open(path: &Path) -> Option<Store> {
        let v = read_json(&path.display().to_string()).ok()?;
        let mut rest = v.as_object()?.clone();
        let (blocks, walked) = match rest.remove("chain").and_then(|c| c.as_array().cloned()) {
            Some(list) => {
                let blocks: Vec<Block> = list
                    .iter()
                    .filter_map(|b| {
                        Some(Block {
                            hash: b.get("hash")?.as_str()?.to_string(),
                            ids: b.get("ids").and_then(Value::as_array).map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect()),
                            acts: b.get("acts").and_then(Value::as_array).map(|a| a.iter().filter_map(Act::from_json).collect()).unwrap_or_default(),
                            seen: b.get("seen").and_then(Value::as_u64).unwrap_or(0),
                            linked: b.get("linked").and_then(Value::as_bool).unwrap_or(false),
                        })
                    })
                    .collect();
                let walked = rest.get("walked").and_then(Value::as_u64).map(|w| w as usize).unwrap_or(blocks.len()).min(blocks.len());
                (blocks, walked)
            }
            None => {
                let at = rest.get("prev").or_else(|| rest.get("hash")).and_then(Value::as_str)?.to_string();
                let seen = rest.get("daa").and_then(Value::as_u64).unwrap_or(0);
                (vec![Block { hash: at, ids: None, acts: vec![], seen, linked: false }], 1)
            }
        };
        if blocks.is_empty() {
            return None;
        }
        let gap = rest.remove("gap").and_then(|g| g.as_str().map(String::from));
        let window = rest.remove("window").and_then(|w| {
            Some(Window { cur: w.get("cur")?.as_u64()?, empty_at: w.get("empty")?.as_u64()?, timeout_at: w.get("timeout")?.as_u64()?, scale: w.get("scale")?.as_u64()? as u32 })
        });
        for k in ["prev", "walked", "read", "format"] {
            rest.remove(k);
        }
        Some(Store { path: path.to_path_buf(), rest, blocks, walked, gap, window, blue: None })
    }

    /// A store that begins at the chain block `hash` (the node's sink when it began), read at the DAA score `seen`.
    pub fn begin(path: &Path, hash: &str, seen: u64) -> Store {
        Store { path: path.to_path_buf(), rest: Map::new(), blocks: vec![Block { hash: hash.to_string(), ids: None, acts: vec![], seen, linked: false }], walked: 1, gap: None, window: None, blue: None }
    }

    pub fn save(&self) -> R<()> {
        let mut v = self.rest.clone();
        v.insert("format".into(), json!("kpf-chain/1"));
        v.insert("hash".into(), json!(self.cursor()));
        if self.walked < self.blocks.len() {
            v.insert("read".into(), json!(self.read_to()));
        }
        v.insert("walked".into(), json!(self.walked));
        let chain: Vec<Value> = self
            .blocks
            .iter()
            .map(|b| {
                let mut o = json!({ "hash": b.hash, "seen": b.seen, "linked": b.linked });
                if let Some(ids) = &b.ids {
                    o["ids"] = json!(ids);
                }
                if !b.acts.is_empty() {
                    o["acts"] = Value::from(b.acts.iter().map(Act::to_json).collect::<Vec<_>>());
                }
                o
            })
            .collect();
        v.insert("chain".into(), Value::from(chain));
        if let Some(g) = &self.gap {
            v.insert("gap".into(), json!(g));
        }
        if let Some(w) = &self.window {
            v.insert("window".into(), json!({ "cur": w.cur, "empty": w.empty_at, "timeout": w.timeout_at, "scale": w.scale }));
        }
        write_json(&self.path, &Value::Object(v))
    }

    /// The cursor: the newest block the folder applied (the oldest stored where none is).
    pub fn cursor(&self) -> &str {
        let i = self.walked.max(1).min(self.blocks.len());
        &self.blocks[i - 1].hash
    }

    /// The newest block read: where the next answer is asked from.
    pub fn read_to(&self) -> &str {
        &self.blocks.last().expect("a store holds a block").hash
    }

    /// The node's DAA score when the newest block was read.
    pub fn seen(&self) -> u64 {
        self.blocks.last().map(|b| b.seen).unwrap_or(0)
    }

    /// Blocks read and not walked.
    pub fn unwalked(&self) -> usize {
        self.blocks.len() - self.walked
    }

    /// A set of outpoints of the reader's fields.
    pub fn ops(&self, k: &str) -> HashSet<TransactionOutpoint> {
        self.rest.get(k).and_then(Value::as_array).map(|a| a.iter().filter_map(|o| outpoint_from(o).ok()).collect()).unwrap_or_default()
    }

    /// Sets a field of outpoints; an empty set removes it.
    pub fn set_ops(&mut self, k: &str, ops: &HashSet<TransactionOutpoint>) {
        if ops.is_empty() {
            self.rest.remove(k);
        } else {
            self.rest.insert(k.into(), ops_json(ops));
        }
    }

    /// Which chain block accepted which transaction, in the chain's order, over the blocks whose ids are kept: its
    /// place (the later, the larger) and the block.
    pub fn map(&self) -> HashMap<String, (usize, String)> {
        let mut m = HashMap::new();
        let mut k = 0usize;
        for b in &self.blocks {
            for id in b.ids.iter().flatten() {
                m.entry(id.clone()).or_insert((k, b.hash.clone()));
                k += 1;
            }
        }
        m
    }

    /// Keeps what the folder did of a transaction, under the chain block that accepted it. A transaction walked that
    /// changed no file is kept too (a light act: what it spent), so that undoing it gives the reader's place back; a
    /// light act is kept for the newest `DENSE` blocks alone.
    pub fn record(&mut self, block: &str, act: Act) {
        if act.wrote.is_empty() && act.spent.is_empty() && act.lines.is_empty() && act.ins.is_empty() {
            return;
        }
        if let Some(b) = self.blocks.iter_mut().rev().find(|b| b.hash == block) {
            b.acts.push(act);
        }
    }

    /// Every block read is applied: the cursor is the newest. What is kept is pruned (`DENSE`, `RECENT`, the reorg
    /// window from the DAA score `present`).
    pub fn walked_all(&mut self, present: u64) {
        self.walked = self.blocks.len();
        self.prune(present);
    }

    fn prune(&mut self, present: u64) {
        let len = self.blocks.len();
        let mut kept = 0usize;
        for i in (0..len).rev() {
            if i >= self.walked {
                continue;
            }
            let n = self.blocks[i].ids.as_ref().map_or(0, Vec::len);
            if len - i <= RECENT && kept + n <= RECENT_IDS {
                kept += n;
            } else {
                self.blocks[i].ids = None;
            }
        }
        let floor = present.saturating_sub(REORG_WINDOW_DAA);
        let walked = self.walked;
        let mut out = Vec::with_capacity(len.min(DENSE + 64));
        let (mut dropped, mut new_walked) = (false, 0usize);
        for (i, mut b) in std::mem::take(&mut self.blocks).into_iter().enumerate() {
            // (A light act beyond the dense blocks: no reorganization reaches it.)
            if i + DENSE < len {
                b.acts.retain(|a| !(a.wrote.is_empty() && a.spent.is_empty() && a.lines.is_empty()));
            }
            let keep = i + DENSE >= len || i + 1 >= walked || (!b.acts.is_empty() && b.seen >= floor);
            if !keep {
                dropped = true;
                continue;
            }
            if dropped {
                b.linked = false;
                dropped = false;
            }
            if i < walked {
                new_walked += 1;
            }
            out.push(b);
        }
        self.blocks = out;
        self.walked = new_walked;
    }

    /// Takes the removed list `removed` (the newest first) off the stored chain: held to it first (a contradiction
    /// changes nothing), then what the folder did of each removed block undone, the newest first. Returns whether the
    /// block before what the answer adds is the newest left (the added blocks are linked to it).
    fn take_removed(&mut self, dir: &Path, removed: &[String], stood: &mut HashSet<TransactionOutpoint>, r: &mut Read) -> Result<bool, String> {
        let mut i = self.blocks.len();
        let mut skip = false;
        let mut linked = true;
        for (j, h) in removed.iter().enumerate() {
            if i > 0 && self.blocks[i - 1].hash == *h {
                i -= 1;
                skip = !self.blocks[i].linked;
                linked = self.blocks[i].linked;
                continue;
            }
            if j == 0 {
                return Err(format!("the node's first removed chain block {h} is not the block it was asked from ({})", self.read_to()));
            }
            if self.blocks[..i].iter().any(|b| b.hash == *h) {
                return Err(format!("the node removed the chain block {h}, which the store holds below a block it did not remove"));
            }
            if i > 0 && !skip {
                return Err(format!("the node removed the chain block {h} where the stored chain has {} next", self.blocks[i - 1].hash));
            }
            r.unknown += 1;
            linked = false;
        }
        let mut by_op = SpentFiles::default();
        for b in self.blocks.drain(i..).rev() {
            for a in b.acts.iter().rev() {
                r.undone.push(undo(dir, a, stood, &mut by_op));
            }
        }
        self.walked = self.walked.min(i);
        r.removed += removed.len();
        Ok(linked && i > 0)
    }

    /// The node does not know the newest block read: the newest stored block it knows is found by halves (a node that
    /// knows a block knows those before it), and what the folder did above it undone.
    fn rewind<T: Transport>(&mut self, n: &mut Node<T>, dir: &Path, stood: &mut HashSet<TransactionOutpoint>, r: &mut Read) -> Result<(), Stop> {
        let mut known = |h: &str| -> Result<bool, Stop> {
            match n.block(h, false) {
                Ok(_) => Ok(true),
                Err(x) if x.contains("node rejected the request") => Ok(false),
                Err(x) => Err(Stop::Retry(format!("getBlock: {x}"))),
            }
        };
        let hs: Vec<String> = self.blocks.iter().map(|b| b.hash.clone()).collect();
        if !known(&hs[0])? {
            return Err(Stop::Gap(format!("the node knows none of the {} stored chain block(s): it pruned them, or it is another network or a node begun again", hs.len())));
        }
        let (mut lo, mut hi) = (0usize, hs.len() - 1);
        while lo < hi {
            let mid = (lo + hi).div_ceil(2);
            if known(&hs[mid])? {
                lo = mid;
            } else {
                hi = mid - 1;
            }
        }
        let mut by_op = SpentFiles::default();
        for b in self.blocks.drain(lo + 1..).rev() {
            r.rewound += 1;
            for a in b.acts.iter().rev() {
                r.undone.push(undo(dir, a, stood, &mut by_op));
            }
        }
        self.walked = self.walked.min(lo + 1);
        self.blue = None;
        Ok(())
    }

    /// Pushes an answer's added blocks, with the ids each accepted.
    fn push(&mut self, step: &IdStep, linked: bool, seen: u64) -> Result<(), String> {
        let ids: HashMap<&str, &Vec<String>> = step.groups.iter().map(|(h, v)| (h.as_str(), v)).collect();
        // (One set of the stored hashes an answer, not a scan of the store a block: live run 54's store held 42,091.)
        let held: HashSet<String> = self.blocks.iter().map(|b| b.hash.clone()).collect();
        for (k, h) in step.hashes.iter().enumerate() {
            if held.contains(h) || step.hashes[..k].contains(h) {
                return Err(format!("the node added the chain block {h}, which the store holds already"));
            }
            self.blocks.push(Block { hash: h.clone(), ids: Some(ids.get(h.as_str()).map(|v| (*v).clone()).unwrap_or_default()), acts: vec![], seen, linked: k > 0 || linked });
        }
        Ok(())
    }
}

/// The files of a folder's `spent/` by the outpoint each holds (`outpoint`), listed once for the undos of one answer
/// and only where one is undone.
#[derive(Default)]
struct SpentFiles(Option<HashMap<TransactionOutpoint, Vec<String>>>);

impl SpentFiles {
    /// The names of `spent/` whose object's output is `o`, taken from the list (each is brought back once).
    fn take(&mut self, dir: &Path, o: &TransactionOutpoint) -> Vec<String> {
        let list = self.0.get_or_insert_with(|| {
            let mut m: HashMap<TransactionOutpoint, Vec<String>> = HashMap::new();
            for (name, _) in names_of(&dir.join("spent")) {
                let p = dir.join("spent").join(&name);
                if let Some(op) = read_json(&p.display().to_string()).ok().and_then(|v| v.get("outpoint").and_then(|x| outpoint_from(x).ok())) {
                    m.entry(op).or_default().push(name);
                }
            }
            m
        });
        list.remove(o).unwrap_or_default()
    }
}

/// Undoes what the folder did of one transaction (the module's documentation), and returns the act as undone: its
/// files of `spent/` with those brought back by the outpoints it spent.
fn undo(dir: &Path, a: &Act, stood: &mut HashSet<TransactionOutpoint>, by_op: &mut SpentFiles) -> Act {
    let mut done = a.clone();
    for name in &a.wrote {
        let p = dir.join(name);
        if p.is_file() {
            let to = free_name(&dir.join(UNDONE), name);
            if std::fs::create_dir_all(dir.join(UNDONE)).is_ok() {
                let _ = std::fs::rename(&p, to);
            }
        }
    }
    for name in &a.spent {
        let (from, to) = (dir.join("spent").join(name), dir.join(name));
        if from.is_file() && !to.exists() {
            let _ = std::fs::rename(from, to);
        }
    }
    // (An object whose output the transaction spent stands again, whether or not its act names its file: as the
    // reference sets the outputs a reverted block spent unspent by what spent them (`processor::revert_block`), not by
    // what its applier saw move. Live run 44: two loops kept one folder, and the other loop moved the option position
    // to `spent/` before this one's act looked, so the act named nothing there; the statement went to `undone/`, the
    // position stayed spent, and the statement the new chain accepted again, and the dispute of it, were never read.)
    for o in &a.ins {
        for name in by_op.take(dir, o) {
            let (from, to) = (dir.join("spent").join(&name), dir.join(&name));
            if !a.spent.contains(&name) && from.is_file() && !to.exists() && std::fs::rename(from, to).is_ok() {
                done.spent.push(name);
            }
        }
    }
    for (f, line) in &a.lines {
        let p = dir.join(f);
        let Ok(text) = std::fs::read_to_string(&p) else { continue };
        let mut gone = false;
        let kept: Vec<&str> = text
            .lines()
            .filter(|l| {
                if !gone && *l == line {
                    gone = true;
                    return false;
                }
                true
            })
            .collect();
        if gone {
            let mut out = kept.join("\n");
            if !kept.is_empty() {
                out.push('\n');
            }
            let _ = std::fs::write(&p, out);
        }
    }
    stood.retain(|o| o.transaction_id.to_string() != a.tx);
    stood.extend(a.ins.iter().copied());
    done
}

/// `dir/name`, or where that is taken, `dir/STEM-N.json` for the first N free: nothing in `undone/` is replaced.
pub(crate) fn free_name(dir: &Path, name: &str) -> PathBuf {
    let p = dir.join(name);
    if !p.exists() {
        return p;
    }
    let stem = name.strip_suffix(".json").unwrap_or(name);
    (2..).map(|k| dir.join(format!("{stem}-{k}.json"))).find(|q| !q.exists()).expect("a free name")
}

/// The files of a folder before a transaction is applied, each with when it was written and its length, and how far
/// this process's writes had gone (`files::write_mark`): what the transaction did is the difference after
/// (`act_since`). A file written again (the object a command of this machine wrote when it sent the transaction) is
/// written by it too, whatever the clock says of it and whether its bytes differ: a file's modified time moves in
/// steps, so a file written again at the same length within one step looks untouched, and one written again with the
/// very bytes it held shows no difference at all. The writes themselves are asked of `files::written_since`; a file
/// written by another tool is seen by its time and length, as before.
pub struct Shot {
    top: HashMap<String, (Option<std::time::SystemTime>, u64)>,
    spent: HashMap<String, (Option<std::time::SystemTime>, u64)>,
    /// How many lines each of `LINE_FILES` held.
    lines: [usize; 2],
    mark: u64,
}

/// The reader's own files, never an object's.
const OWN: [&str; 3] = ["watch-cursor.json", "watch-state.json", "cursor.json"];

fn names_of(d: &Path) -> HashMap<String, (Option<std::time::SystemTime>, u64)> {
    std::fs::read_dir(d)
        .map(|rd| {
            rd.flatten()
                .filter_map(|x| {
                    let m = x.metadata().ok().filter(|m| m.is_file())?;
                    let n = x.file_name().to_str().map(String::from).filter(|n| n.ends_with(".json") && !OWN.contains(&n.as_str()))?;
                    Some((n, (m.modified().ok(), m.len())))
                })
                .collect()
        })
        .unwrap_or_default()
}

fn lines_of(dir: &Path, file: &str) -> Vec<String> {
    std::fs::read_to_string(dir.join(file)).map(|t| t.lines().map(String::from).collect()).unwrap_or_default()
}

impl Shot {
    pub fn of(dir: &Path) -> Shot {
        // (The mark first: a write that lands while the files are listed is then in what is written since.)
        let mark = crate::files::write_mark();
        Shot { top: names_of(dir), spent: names_of(&dir.join("spent")), lines: LINE_FILES.map(|f| lines_of(dir, f).len()), mark }
    }
}

/// What applying `tx` did to the folder `dir` since `before`, its landing given as `daa`.
pub fn act_since(dir: &Path, before: &Shot, tx: &Transaction, daa: u64) -> Act {
    let now = Shot::of(dir);
    let mut wrote: Vec<String> = now.top.iter().filter(|(n, w)| before.top.get(*n) != Some(*w)).map(|(n, _)| n.clone()).collect();
    for n in crate::files::written_since(dir, before.mark) {
        if now.top.contains_key(&n) && !wrote.contains(&n) {
            wrote.push(n);
        }
    }
    wrote.sort();
    let mut spent: Vec<String> = now.spent.keys().filter(|n| !before.spent.contains_key(*n) && before.top.contains_key(*n)).cloned().collect();
    spent.sort();
    let lines = LINE_FILES.iter().zip(before.lines).flat_map(|(f, k)| lines_of(dir, f).into_iter().skip(k).map(|l| (f.to_string(), l))).collect();
    Act { tx: tx.id().to_string(), daa, wrote, spent, lines, ins: tx.inputs.iter().map(|i| i.previous_outpoint).collect() }
}

/// Whether an object that landed at `daa` is settled at the present `now` (`SETTLE_DAA` deep).
pub fn settled(daa: u64, now: u64) -> bool {
    now.saturating_sub(daa) >= SETTLE_DAA && now >= daa
}

/// How deep a landing is, said: "settled (N DAA deep)" or "N DAA deep, not settled".
pub fn depth_said(daa: Option<u64>, now: Option<u64>) -> String {
    match (daa, now) {
        (Some(d), Some(n)) if settled(d, n) => format!("settled ({} DAA deep)", n - d),
        (Some(d), Some(n)) => format!("{} DAA deep, not settled (a reorganization may still undo it; {SETTLE_DAA} settles)", n.saturating_sub(d)),
        (None, _) => "not landed".into(),
        (Some(_), None) => "depth unknown (no present: --now or --node)".into(),
    }
}

/// Where a reader's copies and anchors stood at the cursor, and what the node's list showed that the chain read does
/// not explain (live run 36, second part: the list is asked after the chain, and a transaction that landed between the
/// two was taken for read).
#[derive(Clone, Debug, Default)]
pub struct Place {
    pub stood: HashSet<TransactionOutpoint>,
    /// Listed, written by a transaction of no block read, landed within `AHEAD_DAA` of the present: it landed after the
    /// chain read. Owed: never in the place, and the next round reads on.
    pub ahead: Vec<(TransactionOutpoint, u64)>,
    /// Listed, written by a transaction of no block read, landed before that: older than the stored chain. Taken as
    /// standing, and said.
    pub older: Vec<(TransactionOutpoint, u64)>,
}

impl Place {
    /// The place at the cursor. `before`: the place before the reading, as an undo left it. `walked`: the transactions
    /// walked, in the chain's order, each with what it spent and the copies and anchors it wrote. `listed`: the copies
    /// and anchors the node lists, each with its landing. `map`: the store's map of the chain read (`Store::map`).
    /// `present`: the DAA score asked before the reading.
    ///
    /// The list is held to the chain read, never taken for it: a copy or an anchor that stood is kept; one written by a
    /// transaction of a block read stands (the watch walks only where a watched object went); one written by a
    /// transaction of no block read is ahead or older. What stood before and is listed no more stays, since its spender
    /// may lie beyond the reading; it goes only where nothing is ahead and no block read wrote it.
    pub fn at_cursor(before: &HashSet<TransactionOutpoint>, walked: &[(Vec<TransactionOutpoint>, Vec<TransactionOutpoint>)], listed: &[(TransactionOutpoint, u64)], map: &HashMap<String, (usize, String)>, present: u64) -> Place {
        let mut stood = before.clone();
        let mut wrote: HashSet<TransactionOutpoint> = HashSet::new();
        for (ins, outs) in walked {
            for i in ins {
                stood.remove(i);
                wrote.remove(i);
            }
            stood.extend(outs.iter().copied());
            wrote.extend(outs.iter().copied());
        }
        let shown: HashSet<TransactionOutpoint> = listed.iter().map(|(o, _)| *o).collect();
        let read = |o: &TransactionOutpoint| map.contains_key(&o.transaction_id.to_string());
        let (mut ahead, mut older) = (vec![], vec![]);
        for (o, d) in listed {
            if stood.contains(o) {
                continue;
            }
            if read(o) {
                stood.insert(*o);
            } else if d.saturating_add(AHEAD_DAA) > present {
                ahead.push((*o, *d));
            } else {
                older.push((*o, *d));
                stood.insert(*o);
            }
        }
        if ahead.is_empty() {
            stood.retain(|o| shown.contains(o) || wrote.contains(o) || read(o));
        }
        let key = |(o, d): &(TransactionOutpoint, u64)| (*d, o.transaction_id.to_string(), o.index);
        ahead.sort_by_key(key);
        older.sort_by_key(key);
        Place { stood, ahead, older }
    }

    /// The place where a reading begins, at the present `present` (the node's sink asked with it): what the list shows
    /// landed before it. One that landed at it or after is ahead: a chain block after the sink accepts it, and the
    /// next round reads it.
    pub fn at_begin(listed: &[(TransactionOutpoint, u64)], present: u64) -> Place {
        let (mut stood, mut ahead) = (HashSet::new(), vec![]);
        for (o, d) in listed {
            if *d < present {
                stood.insert(*o);
            } else {
                ahead.push((*o, *d));
            }
        }
        Place { stood, ahead, older: vec![] }
    }

    /// The landing of the newest copy or anchor ahead, said: "N copy or anchor output(s) ... (the newest landed at DAA d)".
    pub fn ahead_said(&self) -> Option<String> {
        let newest = self.ahead.iter().map(|(_, d)| *d).max()?;
        Some(format!("{} copy or anchor output(s) the node lists were written by transactions the chain read does not hold yet (they landed after it; the newest at DAA {newest}): owed, and read on in a round soon", self.ahead.len()))
    }
}

/// Reads the chain into the store from its newest block read, to the node's present or the budget `b`: each answer's
/// removed blocks undone first (their acts' outpoints given back to `stood`, the reader's place), then its added blocks
/// stored, read at the DAA score `seen`. The store is saved where something was undone, and at the end.
pub fn read<T: Transport>(n: &mut Node<T>, s: &mut Store, dir: &Path, b: &Budget, stood: &mut HashSet<TransactionOutpoint>, seen: u64) -> Read {
    let mut r = Read::default();
    if let Some(g) = &s.gap {
        r.stop = Some(Stop::Gap(g.clone()));
        return r;
    }
    let began = Instant::now();
    loop {
        if r.answers >= b.answers || r.bytes >= b.bytes || (r.answers > 0 && began.elapsed() >= b.time) {
            break;
        }
        let at = s.read_to().to_string();
        // The window, once an answer timed out: the place's blue score (asked once a place) and the sink's.
        let (min_conf, span) = match s.window.clone() {
            None => (None, u64::MAX),
            Some(w) => {
                let blue = match s.blue.clone().filter(|(h, _)| *h == at) {
                    Some((_, v)) => Some(v),
                    None => match n.block(&at, false).map(|(v, _)| v.get("header").and_then(|h| h.get("blueScore")).and_then(|x| x.as_u64().or_else(|| x.as_str().and_then(|t| t.parse().ok())))) {
                        Ok(Some(v)) => {
                            s.blue = Some((at.clone(), v));
                            Some(v)
                        }
                        // (A place the node does not show: asked whole, and the answer says what it knows of it.)
                        Ok(None) => None,
                        Err(x) if x.contains("node rejected the request") => None,
                        Err(x) => {
                            r.stop = Some(Stop::Retry(format!("the blue score of the place read: {x}")));
                            break;
                        }
                    },
                };
                match blue.map(|v| n.sink_blue().map(|sink| w.plan(v, sink))) {
                    None => (None, u64::MAX),
                    Some(Ok(p)) => p,
                    Some(Err(x)) => {
                        r.stop = Some(Stop::Retry(format!("getSinkBlueScore: {x}")));
                        break;
                    }
                }
            }
        };
        let within = ANSWER_WITHIN * s.window.as_ref().map_or(1, |w| w.scale);
        let t0 = Instant::now();
        let step = match n.chain_ids_at(&at, min_conf, within) {
            Ok(x) => x,
            Err(x) if x.contains("cannot find header") => {
                if let Err(stop) = s.rewind(n, dir, stood, &mut r) {
                    if let Stop::Gap(g) = &stop {
                        s.gap = Some(g.clone());
                    }
                    r.stop = Some(stop);
                    let _ = s.save();
                    return r;
                }
                let _ = s.save();
                r.answers += 1;
                continue;
            }
            Err(x) if x.contains("retention root") => {
                let g = format!("the node no longer keeps the chain from the block read ({x}): it pruned it");
                s.gap = Some(g.clone());
                r.stop = Some(Stop::Gap(g));
                let _ = s.save();
                return r;
            }
            // (Decision 122: an answer larger than the connection takes. The window opens, or narrows, as after a timeout,
            // and the reading goes on in pieces on a new connection: the refused frame's bytes are still on the old one.)
            Err(x) if too_large(&x) => {
                let w = s.window.get_or_insert_with(Window::new);
                w.on_timeout(span);
                let cur = w.cur;
                r.answers += 1;
                println!("the chain's answer from {at} was larger than the connection takes ({x}): asked again within a window of {cur} blue score, on a new connection");
                if let Err(y) = n.reopen() {
                    r.stop = Some(Stop::Retry(format!("{x}; the node was not connected again: {y}")));
                    let _ = s.save();
                    return r;
                }
                continue;
            }
            Err(x) => {
                if x.contains("did not answer") {
                    let w = s.window.get_or_insert_with(Window::new);
                    w.on_timeout(span);
                    r.stop = Some(Stop::Retry(format!("{x}: asked again within a window of {} blue score", w.cur)));
                } else {
                    r.stop = Some(Stop::Retry(x));
                }
                let _ = s.save();
                return r;
            }
        };
        r.answers += 1;
        r.bytes += step.bytes;
        if !step.removed.is_empty() && step.hashes.is_empty() {
            r.stop = Some(Stop::Retry("the node removed chain blocks and added none: nothing moves, asked again".into()));
            break;
        }
        let bounded = min_conf.is_some();
        if step.removed.is_empty() && step.hashes.is_empty() {
            if bounded {
                if let Some(w) = s.window.as_mut() {
                    w.on_empty();
                }
                continue;
            }
            if t0.elapsed() < TARGET {
                s.window = None;
            }
            r.reached = true;
            break;
        }
        let undone = r.undone.len();
        let linked = match s.take_removed(dir, &step.removed, stood, &mut r) {
            Ok(l) => l,
            Err(why) => {
                let g = format!("the node's removed list contradicts the stored chain: {why}. Another node, or a fault: nothing more is read");
                s.gap = Some(g.clone());
                r.stop = Some(Stop::Gap(g));
                let _ = s.save();
                return r;
            }
        };
        if let Err(why) = s.push(&step, linked, seen) {
            let g = format!("the node's answer contradicts the stored chain: {why}. Another node, or a fault: nothing more is read");
            s.gap = Some(g.clone());
            r.stop = Some(Stop::Gap(g));
            let _ = s.save();
            return r;
        }
        r.added += step.hashes.len();
        if r.undone.len() > undone {
            let _ = s.save();
        }
        if let Some(w) = s.window.as_mut() {
            w.on_success(t0.elapsed(), bounded, step.bytes);
        } else if step.bytes > BYTES_TARGET && !step.uncut() {
            // (Decision 122: an answer asked whole that came larger than the target, short of the present: the next ones
            // are asked within a window, so that none passes what the connection takes.)
            s.window = Some(Window::new());
        }
        if !bounded && step.uncut() {
            // (Asked whole and answered within the target at the present: the window is no longer needed, and its two
            // requests an answer are no longer asked.)
            if t0.elapsed() < TARGET {
                s.window = None;
            }
            r.reached = true;
            break;
        }
    }
    let _ = s.save();
    r
}

/// The message of a reading that stopped for good, and what the operator does.
pub fn gap_said(g: &str, what: &str) -> String {
    format!("the reading of the chain is stopped: {g}. Nothing more of the chain is read into {what} until it is begun again: with --from-now (it goes on from the present; what happened meanwhile is known from files only), or with --begin-from DIR (another folder's files and place)")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::node::Node;
    use std::collections::{BTreeMap, VecDeque};

    /// A node of a chain of named blocks: `chain` is its selected chain, `side` the blocks it knows off it, `ids` what each
    /// accepted, `forgotten` those it no longer knows. An answer from a block on the chain adds what follows it (at most
    /// `cap` blocks); from one off it, it removes back to the chain first. `script` answers in order before all that.
    #[derive(Default)]
    struct ChainNode {
        chain: Vec<String>,
        side: Vec<String>,
        ids: BTreeMap<String, Vec<String>>,
        forgotten: HashSet<String>,
        cap: usize,
        script: VecDeque<Result<Value, String>>,
        asked: Vec<String>,
        retention: bool,
        sink_blue: u64,
        /// The `minConfirmationCount` of each chain request.
        conf: Vec<Value>,
    }

    impl Transport for ChainNode {
        fn call(&mut self, method: &str, params: Value) -> Result<Value, String> {
            match method {
                "getVirtualChainFromBlock" => {
                    let start = params["startHash"].as_str().unwrap_or("").to_string();
                    self.asked.push(start.clone());
                    self.conf.push(params["minConfirmationCount"].clone());
                    if let Some(a) = self.script.pop_front() {
                        return a;
                    }
                    if self.retention {
                        return Err("node rejected the request: the queried hash does not have retention root on its chain".into());
                    }
                    if self.forgotten.contains(&start) || (!self.chain.contains(&start) && !self.side.contains(&start)) {
                        return Err(format!("node rejected the request: cannot find header {start}"));
                    }
                    // (A side block's removed list: it and the side blocks before it, back to the chain.)
                    let mut removed = vec![];
                    let mut from = start.clone();
                    if let Some(k) = self.side.iter().position(|h| *h == start) {
                        removed.extend(self.side[..=k].iter().rev().cloned());
                        from = self.chain[self.side_base()].clone();
                    }
                    let at = self.chain.iter().position(|h| *h == from).unwrap_or(0);
                    let added: Vec<String> = self.chain[at + 1..].iter().take(if self.cap == 0 { usize::MAX } else { self.cap }).cloned().collect();
                    let groups: Vec<Value> = added.iter().map(|h| json!({ "acceptingBlockHash": h, "acceptedTransactionIds": self.ids.get(h).cloned().unwrap_or_default() })).collect();
                    Ok(json!({ "removedChainBlockHashes": removed, "addedChainBlockHashes": added, "acceptedTransactionIds": groups }))
                }
                "getBlock" => {
                    let h = params["hash"].as_str().unwrap_or("");
                    if self.forgotten.contains(h) || (!self.chain.iter().any(|x| x == h) && !self.side.iter().any(|x| x == h)) {
                        return Err(format!("node rejected the request: block {h} not found"));
                    }
                    Ok(json!({ "block": { "header": { "blueScore": 7_000, "daaScore": 7_000 } } }))
                }
                "getSinkBlueScore" => Ok(json!({ "blueScore": self.sink_blue })),
                "getBlockDagInfo" => Ok(json!({ "network": "testnet-10", "virtualDaaScore": 7_000, "sink": self.chain.last() })),
                m => Err(format!("no answer for {m}")),
            }
        }
    }

    impl ChainNode {
        /// Where the side blocks leave the chain: the index of the chain block they follow (`side_base` in `reorg`).
        fn side_base(&self) -> usize {
            self.ids.get("#base").and_then(|v| v.first()).and_then(|x| x.parse().ok()).unwrap_or(0)
        }

        /// The newest `depth` chain blocks set aside (the side blocks, the oldest first) and `new` put in their place.
        fn reorg(&mut self, depth: usize, new: &[&str]) {
            let at = self.chain.len() - depth;
            self.side = self.chain.split_off(at);
            self.ids.insert("#base".into(), vec![(at - 1).to_string()]);
            self.chain.extend(new.iter().map(|s| s.to_string()));
        }
    }

    fn tmp(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("kpf-follow-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(d.join("spent")).expect("a folder");
        d
    }

    fn op(t: u8, i: u32) -> TransactionOutpoint {
        TransactionOutpoint { transaction_id: kaspa_consensus_core::tx::TransactionId::from_bytes([t; 32]), index: i }
    }

    /// A file written again is written by the transaction, whatever the clock and the length say (the flake of the two
    /// reorganization tests of `listen_cli`): the object a loop's own command wrote when it sent a transaction, stamped
    /// with the DAA score the node lists, is written again from the chain with the very bytes it held, within a step of
    /// the clock. Here the file's time is set back to what it was, so the rewrite shows nothing in time, length or bytes;
    /// a file `write_json` did not write is seen by its time and length only, as before.
    #[test]
    fn a_file_written_again_within_a_clock_step_with_the_same_bytes_is_written_by_the_transaction() {
        let dir = tmp("again");
        let at = std::time::SystemTime::now() - Duration::from_secs(60);
        let set = |name: &str| std::fs::OpenOptions::new().write(true).open(dir.join(name)).expect("opened").set_modified(at).expect("a time");
        let v = json!({ "kind": "disputed bilateral statement", "daa": 31_011 });
        for name in ["again.json", "same.json", "other-tool.json"] {
            write_json(&dir.join(name), &v).expect("written");
            set(name);
        }
        let tx = Transaction::new(0, vec![], vec![], 0, kaspa_consensus_core::subnets::SUBNETWORK_ID_NATIVE, 0, vec![]);
        let shot = Shot::of(&dir);
        // (Written again with the same bytes, its time put back: only the write itself shows. `same.json` is not touched.)
        write_json(&dir.join("again.json"), &v).expect("written again");
        set("again.json");
        let act = act_since(&dir, &shot, &tx, 7_000);
        assert_eq!(act.wrote, vec!["again.json".to_string()], "{act:?}");
        // (Another tool's write, with other bytes of another length, is seen by the length.)
        std::fs::write(dir.join("other-tool.json"), "{}").expect("another tool");
        set("other-tool.json");
        let act = act_since(&dir, &shot, &tx, 7_000);
        assert_eq!(act.wrote, vec!["again.json".to_string(), "other-tool.json".to_string()], "{act:?}");
        // (A write of an earlier window is not this one's.)
        let shot = Shot::of(&dir);
        assert!(act_since(&dir, &shot, &tx, 7_000).wrote.is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Decision 51 (docs/DESIGN-OPTIONS.md): a line a transaction added to `options.jsonl` is in its act beside its trade
    /// line, and both are taken out when it is undone; a line of another transaction stays.
    #[test]
    fn an_option_line_is_kept_under_its_act_and_taken_out_when_undone() {
        let dir = tmp("options");
        std::fs::write(dir.join(OPTIONS), "{\"kind\":\"option match\",\"txid\":\"before\"}\n").expect("a line before");
        let tx = Transaction::new(0, vec![], vec![], 0, kaspa_consensus_core::subnets::SUBNETWORK_ID_NATIVE, 0, vec![]);
        let shot = Shot::of(&dir);
        let (opt, trade) = ("{\"kind\":\"option close\"}", "{\"kind\":\"match\"}");
        std::fs::write(dir.join(OPTIONS), format!("{}{opt}\n", std::fs::read_to_string(dir.join(OPTIONS)).expect("read"))).expect("an option line");
        std::fs::write(dir.join(TRADES), format!("{trade}\n")).expect("a trade");
        let act = act_since(&dir, &shot, &tx, 7_000);
        assert_eq!(act.lines, vec![(TRADES.to_string(), trade.to_string()), (OPTIONS.to_string(), opt.to_string())]);
        let back = Act::from_json(&act.to_json()).expect("kept");
        assert_eq!(back, act);
        undo(&dir, &act, &mut HashSet::new(), &mut SpentFiles::default());
        assert_eq!(std::fs::read_to_string(dir.join(OPTIONS)).expect("read"), "{\"kind\":\"option match\",\"txid\":\"before\"}\n");
        assert_eq!(std::fs::read_to_string(dir.join(TRADES)).expect("read"), "");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// An act as a reader leaves it: the transaction `t` (its id, of the byte `t`) wrote `made.json` and moved
    /// `was.json` to `spent/`, added a trade line, and spent the outpoint `(was, 0)`.
    fn applied(dir: &Path, t: u8, made: &str, was: &str) -> Act {
        std::fs::write(dir.join(made), "{}").expect("written");
        if dir.join(was).exists() {
            std::fs::rename(dir.join(was), dir.join("spent").join(was)).expect("moved");
        }
        let line = format!("{{\"txid\":\"{t}\"}}");
        let old = std::fs::read_to_string(dir.join(TRADES)).unwrap_or_default();
        std::fs::write(dir.join(TRADES), format!("{old}{line}\n")).expect("a trade");
        Act { tx: op(t, 0).transaction_id.to_string(), daa: 7_000, wrote: vec![made.into()], spent: vec![was.into()], lines: vec![(TRADES.into(), line)], ins: vec![op(t.wrapping_sub(1), 0)] }
    }

    fn node(blocks: &[&str]) -> Node<ChainNode> {
        Node::new(ChainNode { chain: blocks.iter().map(|s| s.to_string()).collect(), ..Default::default() })
    }

    /// The store read to `c3` and walked, with the act of the transaction 0x31 under `c2` and of 0x32 under `c3`.
    fn walked(dir: &Path, n: &mut Node<ChainNode>) -> Store {
        let mut s = Store::begin(&dir.join("cursor.json"), "c0", 7_000);
        let mut stood = HashSet::new();
        let r = read(n, &mut s, dir, &ROUND, &mut stood, 7_000);
        assert!(r.reached && r.stop.is_none(), "{r:?}");
        std::fs::write(dir.join("p0.json"), "{}").expect("a position");
        let a = applied(dir, 0x31, "s1.json", "p0.json");
        s.record("c2", a);
        let b = applied(dir, 0x32, "s2.json", "s1.json");
        s.record("c3", b);
        s.walked_all(7_000);
        s.save().expect("saved");
        s
    }

    /// A reorganization of the newest block: `c3` set aside for `c3x`. Its act is undone (`s2.json` to `undone/`,
    /// `s1.json` back from `spent/`, its trade line out, what it spent the place again); `c2`'s stands. Of the one
    /// before too: `c2` and `c3` set aside, both undone, the newest first, and the position stands again.
    #[test]
    fn a_reorganization_of_the_newest_block_and_of_the_one_before_is_undone() {
        for depth in [1usize, 2] {
            let dir = tmp(&format!("reorg{depth}"));
            let mut n = node(&["c0", "c1", "c2", "c3"]);
            let mut s = walked(&dir, &mut n);
            let new: Vec<String> = (0..depth).map(|k| format!("x{k}")).collect();
            n.t.reorg(depth, &new.iter().map(String::as_str).collect::<Vec<_>>());
            let mut stood: HashSet<TransactionOutpoint> = [op(0x32, 0)].into_iter().collect();
            let r = read(&mut n, &mut s, &dir, &ROUND, &mut stood, 7_100);
            assert!(r.reached && r.stop.is_none(), "{r:?}");
            assert_eq!((r.removed, r.added, r.undone.len()), (depth, depth, depth), "{r:?}");
            assert!(dir.join(UNDONE).join("s2.json").is_file() && !dir.join("s2.json").exists(), "the newest made is undone");
            assert!(!stood.contains(&op(0x32, 0)), "the place: not what it made");
            assert!(stood.contains(&op(if depth == 1 { 0x31 } else { 0x30 }, 0)), "the place: what the oldest undone spent");
            let trades = std::fs::read_to_string(dir.join(TRADES)).expect("trades");
            if depth == 1 {
                assert!(dir.join("s1.json").is_file() && dir.join("spent").join("p0.json").is_file(), "s1 stands again; the position stays spent");
                assert_eq!(trades.lines().count(), 1, "{trades}");
            } else {
                assert!(dir.join(UNDONE).join("s1.json").is_file() && dir.join("p0.json").is_file(), "s1 undone; the position stands again");
                assert_eq!(trades.lines().count(), 0, "{trades}");
            }
            let back = Store::open(&dir.join("cursor.json")).expect("saved");
            assert_eq!(back.read_to(), new.last().expect("a block"), "read on to the new chain");
            let _ = std::fs::remove_dir_all(&dir);
        }
    }

    /// The chase of live run 36: the place read set aside within a second, the node adding a block or two each answer.
    /// The reading ends at the first answer the node did not cut: one answer, the removed block taken first.
    #[test]
    fn a_reading_ends_at_an_answer_the_node_did_not_cut() {
        let dir = tmp("chase");
        let mut n = node(&["c0", "c1", "c2"]);
        let mut s = Store::begin(&dir.join("cursor.json"), "c2", 7_000);
        s.blocks = vec![Block { hash: "c1".into(), ids: None, acts: vec![], seen: 7_000, linked: false }, Block { hash: "c2".into(), ids: Some(vec![]), acts: vec![], seen: 7_000, linked: true }];
        s.walked = 2;
        n.t.reorg(1, &["d2", "d3"]);
        let r = read(&mut n, &mut s, &dir, &ROUND, &mut HashSet::new(), 7_010);
        assert!(r.reached && r.answers == 1, "one answer: {r:?}");
        assert_eq!((r.removed, r.unknown, s.read_to()), (1, 0, "d3"));
        // (A cut answer is read on: nine blocks.)
        let mut n = node(&["c0", "b1", "b2", "b3", "b4", "b5", "b6", "b7", "b8", "b9", "c1"]);
        n.t.cap = 9;
        let mut s = Store::begin(&dir.join("cursor.json"), "c0", 7_000);
        let r = read(&mut n, &mut s, &dir, &ROUND, &mut HashSet::new(), 7_010);
        assert!(r.reached && r.answers == 2 && s.read_to() == "c1", "{r:?}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// `cannot find header`: the stored chain is walked back to the newest block the node knows and what the folder did
    /// above it undone. None known: a gap, and nothing more is asked. `retention root`: a gap.
    #[test]
    fn a_place_the_node_does_not_know_is_rewound_and_none_known_is_a_gap() {
        let dir = tmp("rewind");
        let mut n = node(&["c0", "c1", "c2", "c3"]);
        let mut s = walked(&dir, &mut n);
        n.t.forgotten = ["c3".to_string(), "c2".to_string()].into_iter().collect();
        n.t.chain.truncate(2);
        n.t.chain.extend(["y2".to_string()]);
        let mut stood = HashSet::new();
        let r = read(&mut n, &mut s, &dir, &ROUND, &mut stood, 7_100);
        assert_eq!((r.rewound, r.undone.len()), (2, 2), "{r:?}");
        assert!(r.reached && s.read_to() == "y2", "read on from c1: {r:?}");
        assert!(dir.join("p0.json").is_file(), "the position stands again");
        // None known.
        let mut n2 = node(&["z0"]);
        let r = read(&mut n2, &mut s, &dir, &ROUND, &mut stood, 7_200);
        assert!(matches!(&r.stop, Some(Stop::Gap(g)) if g.contains("knows none")), "{r:?}");
        let asked = n2.t.asked.len();
        let r = read(&mut n2, &mut s, &dir, &ROUND, &mut stood, 7_300);
        assert!(matches!(r.stop, Some(Stop::Gap(_))) && n2.t.asked.len() == asked, "a gap asks nothing more");
        assert!(Store::open(&dir.join("cursor.json")).expect("saved").gap.is_some(), "kept in the file");
        // Retention root.
        let mut s = Store::begin(&dir.join("r.json"), "c0", 7_000);
        let mut n3 = node(&["c0"]);
        n3.t.retention = true;
        let r = read(&mut n3, &mut s, &dir, &ROUND, &mut HashSet::new(), 7_000);
        assert!(matches!(&r.stop, Some(Stop::Gap(g)) if g.contains("pruned")), "{r:?}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A removed list that contradicts the stored chain stops the reading and changes nothing: a first removed block
    /// that is not the place asked from, and one that skips a stored block.
    #[test]
    fn a_removed_list_that_contradicts_the_stored_chain_stops_the_reading() {
        for (tag, removed) in [("first", vec!["c2"]), ("skip", vec!["c3", "c1"])] {
            let dir = tmp(&format!("contra-{tag}"));
            let mut n = node(&["c0", "c1", "c2", "c3"]);
            let mut s = walked(&dir, &mut n);
            n.t.script.push_back(Ok(json!({ "removedChainBlockHashes": removed, "addedChainBlockHashes": ["q1"], "acceptedTransactionIds": [] })));
            let mut stood = HashSet::new();
            let r = read(&mut n, &mut s, &dir, &ROUND, &mut stood, 7_100);
            assert!(matches!(&r.stop, Some(Stop::Gap(g)) if g.contains("contradicts")), "{tag}: {r:?}");
            assert!(r.undone.is_empty() && dir.join("s2.json").is_file() && s.read_to() == "c3", "{tag}: nothing changed");
            let _ = std::fs::remove_dir_all(&dir);
        }
    }

    /// A transport error, a timeout, the node's IBD and a reorganization with nothing added move nothing; a timeout asks
    /// the next answer within a window of blue score (`minConfirmationCount`).
    #[test]
    fn failures_move_nothing_and_a_timeout_asks_within_a_window() {
        let dir = tmp("fail");
        let mut n = node(&["c0", "c1"]);
        let mut s = Store::begin(&dir.join("cursor.json"), "c0", 7_000);
        for no in ["node 127.0.0.1 closed the connection", "node rejected the request: consensus is currently in a transitional ibd state"] {
            n.t.script.push_back(Err(no.into()));
            let r = read(&mut n, &mut s, &dir, &ROUND, &mut HashSet::new(), 7_000);
            assert!(matches!(r.stop, Some(Stop::Retry(_))) && s.read_to() == "c0", "{no}");
        }
        n.t.script.push_back(Ok(json!({ "removedChainBlockHashes": ["c0"], "addedChainBlockHashes": [], "acceptedTransactionIds": [] })));
        let r = read(&mut n, &mut s, &dir, &ROUND, &mut HashSet::new(), 7_000);
        assert!(matches!(&r.stop, Some(Stop::Retry(m)) if m.contains("added none")) && s.read_to() == "c0" && s.blocks.len() == 1);
        n.t.script.push_back(Err("node ws://x did not answer getVirtualChainFromBlock within 10 s".into()));
        let r = read(&mut n, &mut s, &dir, &ROUND, &mut HashSet::new(), 7_000);
        assert!(matches!(&r.stop, Some(Stop::Retry(m)) if m.contains("window of 150 blue score")), "{r:?}");
        assert_eq!(s.read_to(), "c0");
        // (The sink 2,000 blue score ahead of the place (7,000): asked within 150 of it.)
        n.t.sink_blue = 9_000;
        let one = Budget { answers: 1, ..ROUND };
        read(&mut n, &mut s, &dir, &one, &mut HashSet::new(), 7_000);
        assert_eq!(n.t.conf.last(), Some(&json!(9_000 - 7_150)), "a window asked through minConfirmationCount");
        n.t.sink_blue = 7_100;
        let r = read(&mut n, &mut s, &dir, &ROUND, &mut HashSet::new(), 7_000);
        assert!(r.reached && s.read_to() == "c1", "{r:?}");
        assert_eq!(n.t.conf.last(), Some(&Value::Null), "the sink within the window: asked whole");
        assert!(s.window.is_none(), "the window given up at the present");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Decision 122 (live run 54: `registry sync --catch-up` refused "Space limit exceeded: Message too long: 16928758 >
    /// 16777216" at the same answer every time, its store growing): an answer larger than the connection takes opens the
    /// window as a timeout does, the connection is taken again, and the same reading goes on in pieces to the present. An
    /// answer asked whole of more than `BYTES_TARGET`, short of the present, opens the window for the next ones; one of a
    /// window above it halves it.
    #[test]
    fn an_answer_too_large_for_the_connection_is_read_in_pieces() {
        let dir = tmp("large");
        let mut n = node(&["c0", "c1", "c2"]);
        n.t.sink_blue = 9_000;
        let mut s = Store::begin(&dir.join("cursor.json"), "c0", 7_000);
        n.t.script.push_back(Err("node ws://x: Space limit exceeded: Message too long: 16928758 > 16777216".into()));
        let r = read(&mut n, &mut s, &dir, &ROUND, &mut HashSet::new(), 7_000);
        assert!(r.reached && r.stop.is_none() && s.read_to() == "c2", "read on to the present in the same reading: {r:?}");
        assert_eq!(n.t.conf.get(1), Some(&json!(9_000 - 7_150)), "the next answer asked within a window of 150 blue score");
        // (A large answer asked whole, short of the present: the next ones within a window.)
        let ids: Vec<String> = (0..70_000).map(|k| format!("{k:064x}")).collect();
        let many: Vec<String> = (0..9).map(|k| format!("m{k}")).collect();
        let mut n = node(&["c0", "m0", "m1", "m2", "m3", "m4", "m5", "m6", "m7", "m8", "c9"]);
        n.t.sink_blue = 9_000;
        let groups: Vec<Value> = many.iter().enumerate().map(|(k, h)| json!({ "acceptingBlockHash": h, "acceptedTransactionIds": if k == 0 { ids.clone() } else { vec![] } })).collect();
        n.t.script.push_back(Ok(json!({ "removedChainBlockHashes": [], "addedChainBlockHashes": many, "acceptedTransactionIds": groups })));
        let mut s = Store::begin(&dir.join("cursor2.json"), "c0", 7_000);
        let one = Budget { answers: 1, ..ROUND };
        let r = read(&mut n, &mut s, &dir, &one, &mut HashSet::new(), 7_000);
        assert!(r.bytes > BYTES_TARGET && !r.reached && s.read_to() == "m8", "{r:?}");
        assert!(s.window.is_some(), "the next answers asked within a window");
        let mut w = Window::new();
        w.on_success(Duration::from_millis(10), true, BYTES_TARGET + 1);
        assert_eq!(w.cur, 300, "an answer of a window above the target halves it");
        w.on_success(Duration::from_millis(10), true, BYTES_TARGET / 2 + 1);
        assert_eq!(w.cur, 300, "nor grows while above half of it");
        w.on_success(Duration::from_millis(10), true, 1_000);
        assert_eq!(w.cur, 600, "and doubles below half of it, quick");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The budget: a reading of a long chain stops at its answers; the cursor (the newest walked) stays, the place read
    /// moves, and the next reading goes on from it. What is pruned after a walk keeps the newest `DENSE` blocks, and ids
    /// for `RECENT`.
    #[test]
    fn a_reading_stops_at_its_budget_and_goes_on_from_the_place_read() {
        let dir = tmp("budget");
        let blocks: Vec<String> = (0..200).map(|k| format!("b{k}")).collect();
        let mut n = node(&blocks.iter().map(String::as_str).collect::<Vec<_>>());
        n.t.cap = 10;
        let mut s = Store::begin(&dir.join("cursor.json"), "b0", 7_000);
        let small = Budget { answers: 4, bytes: 1 << 30, time: Duration::from_secs(60) };
        let r = read(&mut n, &mut s, &dir, &small, &mut HashSet::new(), 7_000);
        assert!(!r.reached && r.answers == 4 && s.read_to() == "b40" && s.cursor() == "b0", "{r:?}");
        let mut k = 0;
        while !read(&mut n, &mut s, &dir, &small, &mut HashSet::new(), 7_000).reached {
            k += 1;
        }
        assert_eq!((k, s.read_to(), s.unwalked()), (4, "b199", 199));
        assert_eq!(s.map().len(), 0, "no transaction accepted");
        s.walked_all(7_000);
        assert_eq!(s.cursor(), "b199");
        assert!(s.blocks.iter().filter(|b| b.ids.is_some()).count() <= RECENT);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Live run 36, second part: the place at the cursor is held to the chain read, never taken from the list. A copy
    /// written by a transaction of no block read and landed within `AHEAD_DAA` of the present is ahead: not in the place,
    /// and what stood before stays (its spender may be that transaction). One landed before that is older: taken as
    /// standing. A transaction walked moves the place from what it spent to what it wrote. With nothing ahead, what
    /// stood, is listed no more and was written by no block read goes.
    #[test]
    fn the_place_at_the_cursor_is_the_chain_reads_and_never_the_lists() {
        let map: HashMap<String, (usize, String)> = [(op(0x41, 0).transaction_id.to_string(), (0, "c1".to_string()))].into_iter().collect();
        let before: HashSet<TransactionOutpoint> = [op(0x30, 0), op(0x31, 0)].into_iter().collect();
        // A match that landed after the reading spent 0x30's copy and wrote 0x50's; 0x41 (read) moved 0x31's to its own.
        let walked = vec![(vec![op(0x31, 0)], vec![op(0x41, 0)])];
        let listed = [(op(0x41, 0), 7_000), (op(0x50, 0), 7_095), (op(0x20, 0), 6_000)];
        let p = Place::at_cursor(&before, &walked, &listed, &map, 7_100);
        assert_eq!(p.ahead, vec![(op(0x50, 0), 7_095)], "landed after the reading: owed");
        assert_eq!(p.older, vec![(op(0x20, 0), 6_000)], "older than the stored chain: said");
        assert!(!p.stood.contains(&op(0x50, 0)), "never taken from the list");
        assert!(p.stood.contains(&op(0x30, 0)), "what stood stays: its spender lies beyond the reading");
        assert!(p.stood.contains(&op(0x41, 0)) && !p.stood.contains(&op(0x31, 0)), "the walked transaction moved the place");
        assert!(p.stood.contains(&op(0x20, 0)), "older: taken as standing");
        // The next reading holds the match: it is walked, and 0x30's copy goes from the place.
        let map2: HashMap<String, (usize, String)> = [(op(0x50, 0).transaction_id.to_string(), (1, "c2".to_string()))].into_iter().collect();
        let q = Place::at_cursor(&p.stood, &[(vec![op(0x30, 0)], vec![op(0x50, 0)])], &listed, &map2, 7_110);
        assert!(q.ahead.is_empty() && q.stood.contains(&op(0x50, 0)) && !q.stood.contains(&op(0x30, 0)), "{q:?}");
        // Nothing ahead: what stood, is listed no more and no block read wrote, goes.
        let r = Place::at_cursor(&[op(0x30, 0), op(0x20, 0)].into_iter().collect(), &[], &[(op(0x20, 0), 6_000)], &HashMap::new(), 7_200);
        assert_eq!(r.stood, [op(0x20, 0)].into_iter().collect::<HashSet<_>>());
        // Where a reading begins, what landed at the present or after is ahead.
        let b = Place::at_begin(&[(op(0x20, 0), 6_999), (op(0x50, 0), 7_000)], 7_000);
        assert!(b.stood.contains(&op(0x20, 0)) && !b.stood.contains(&op(0x50, 0)) && b.ahead.len() == 1);
    }

    #[test]
    fn a_settled_landing_is_a_hundred_daa_deep() {
        assert!(settled(1_000, 1_100) && !settled(1_000, 1_099) && !settled(1_100, 1_000));
        assert!(depth_said(Some(1_000), Some(1_050)).contains("not settled"));
        assert!(depth_said(Some(1_000), Some(1_200)).starts_with("settled (200"));
    }
}
