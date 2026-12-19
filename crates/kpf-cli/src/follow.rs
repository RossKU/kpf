//! The chain followed through the node's covenant index (rusty-kaspa v2.3.0; docs/DESIGN-OPTIONS.md, "As built, the
//! covenant index", decisions 128 to 136), for the three readers of this tool: the watch's (`bwatch::read_chain`), the
//! Indexer of a bilateral registry (`bsync::sync_read`) and the reserve-backed registry's (`xcmds::sync_read`, and its
//! executor's rounds, of the feature `legacy`).
//!
//! Every operation of a library spends a copy of one of its scripts and writes it again under the library's id
//! (docs/ARCHITECTURE.md 15.20), and every object of a registry stands under the registry's id. So what happened in a
//! registry since a reader's last reading is the transactions walked back from where the copies and the anchors stand
//! now to where they stood (`walk`). The node lists them under their ids, each output with its landing (`Node::under`);
//! each transaction is asked of the node by its landing and its id (`Node::accepted_at`), whole, every input with what
//! it held and where it landed, so the one before it is asked the same way. Nothing of the chain's other traffic is read,
//! and no chain is kept: the reader keeps where the copies stood (`stood`, a field of its store) and what its folder did
//! of each transaction it read (`acts`: the files written, those moved to `spent/`, the lines added to `trades.jsonl`
//! and `options.jsonl`, and the outpoints the transaction spent), for `ACTS_KEEP_DAA` after its landing.
//!
//! # A reorganization
//!
//! A transaction the folder applied is no longer accepted where an output it spent stands again (the node lists it), or
//! where another transaction that a walk reads spends one of them too, and the node no longer gives it at its landing
//! (`Store::undo_reorganized`, `gone_from`: one request an act so shown). What the folder did of it is undone, and of
//! every transaction applied after it that spent what it wrote, the newest first:
//! - a file the transaction wrote goes to `undone/`: its object was never made, and nothing is deleted;
//! - a file it moved to `spent/` comes back: the object stands again; so does any file of `spent/` whose object's
//!   output it spent, named in its act or not (another process keeping the folder may have moved it first: live run 44);
//! - a line it added to `trades.jsonl` or `options.jsonl` is taken out: the trade (or the option's match or close) was
//!   not made;
//! - what it spent is the reader's place again (`stood`), and what it made is not.
//!
//! A transaction the new chain accepts again is read again by the walk, with its new landing. One accepted again at
//! another landing whose outputs stand as they stood is not undone: its outputs are listed with the new landing, which a
//! reader writes into the file of an object it lists.
//!
//! # What a reader does not see
//!
//! The index lists what stands. An object written and spent between two readings stands at neither; it is read all the
//! same where it went through a copy of the library (every operation does): the walk passes the transaction that wrote
//! it and the one that spent it. An output the virtual block's merge set wrote is listed with the virtual's DAA score
//! until a chain block accepts it, and no chain block of that score holds it yet: it is ahead (`AHEAD_DAA`), owed, and
//! read in a round soon. A transaction the node no longer keeps (older than its retention) is not given: what it made
//! is known from files only (said).
//!
//! # Failure policy
//!
//! A transport error, a timeout, or `consensus is currently in a transitional ibd state`: nothing moves, the reader says
//! so and tries again. The node's "no such transaction at that landing" is an answer: ahead or older, as above.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use kaspa_consensus_core::tx::{Transaction, TransactionInput, TransactionOutpoint};
use serde_json::{json, Map, Value};

use crate::cmds::R;
use crate::files::{outpoint_from, read_json, write_json};
use crate::node::{ChainTx, Node, Transport};

/// What the folder did of a transaction is kept this long after its landing: an hour at ten a second, far deeper than
/// the reorganizations measured on testnet-10 (one or two chain blocks), so a reorganization finds the acts it undoes.
pub const ACTS_KEEP_DAA: u64 = 36_000;
/// An object is settled once its landing is this deep: the reference's settle depth (`settle_depth_daa`, about ten
/// seconds at ten a second). A listing says it; the watch does not wait for it.
pub const SETTLE_DAA: u64 = 100;
/// A copy or an anchor the node lists whose transaction no chain block of its landing gives yet, landed within this
/// many DAA of the present, is ahead: the virtual block accepted it and a chain block takes it soon. It is owed, and the
/// next round reads on. Older, it is older than the node keeps, or the reading's first: taken as standing, said.
pub const AHEAD_DAA: u64 = SETTLE_DAA;
/// An object the folder saw standing whose spender is not read is owed, and read on, until this many readings to the
/// present and `AHEAD_DAA` passed with it owed and nothing ahead: its spender is then older than the reader's place.
pub const OWED_ROUNDS: u32 = 3;
/// Where the reader writes its trades.
pub const TRADES: &str = "trades.jsonl";
/// Where a bilateral registry's reader writes the matches of series' orders and the closes of option positions at their
/// day (docs/DESIGN-OPTIONS.md, decision 51).
pub const OPTIONS: &str = "options.jsonl";
/// The committee's silence of a registry's folder: a line a statement of no price, its answer, its void and its fallback
/// close (docs/DESIGN-SILENCE.md, decision 186).
pub const SILENCE: &str = crate::nprice_cmds::SILENCE_LINES;
/// The files of lines a reader adds to, each line kept under the act of the transaction that added it.
const LINE_FILES: [&str; 3] = [TRADES, OPTIONS, SILENCE];
/// Where the files of what was undone go.
pub const UNDONE: &str = "undone";
/// The form of a reader's store.
pub const FORMAT: &str = "kpf-place/1";

/// What the folder did of one transaction a reader read.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Act {
    pub tx: String,
    /// Its landing.
    pub daa: u64,
    /// Files it wrote, files it moved to `spent/` (names in the folder), lines it added (file, line).
    pub wrote: Vec<String>,
    pub spent: Vec<String>,
    pub lines: Vec<(String, String)>,
    /// What the transaction spent.
    pub ins: Vec<TransactionOutpoint>,
}

/// A reader's store: where its copies stood and what its folder did of each transaction it read (`acts`, the oldest
/// first); the reader's own fields in `rest`.
#[derive(Clone, Debug)]
pub struct Store {
    path: PathBuf,
    pub rest: Map<String, Value>,
    pub acts: Vec<Act>,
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

    /// Whether it changed nothing of the folder (a light act: what it spent alone, kept to find a reorganization).
    fn light(&self) -> bool {
        self.wrote.is_empty() && self.spent.is_empty() && self.lines.is_empty()
    }
}

impl Store {
    /// The store of the file `path`; none where there is no file, or one of another form (a cursor of the chain a reader
    /// kept before the covenant index: its reading begins again at the present).
    pub fn open(path: &Path) -> Option<Store> {
        let v = read_json(&path.display().to_string()).ok()?;
        let mut rest = v.as_object()?.clone();
        if rest.get("format").and_then(Value::as_str) != Some(FORMAT) {
            return None;
        }
        let acts = rest.remove("acts").and_then(|a| a.as_array().map(|a| a.iter().filter_map(Act::from_json).collect())).unwrap_or_default();
        rest.remove("format");
        Some(Store { path: path.to_path_buf(), rest, acts })
    }

    /// A store that begins at the DAA score `seen`, nothing read before it.
    pub fn begin(path: &Path, seen: u64) -> Store {
        let mut rest = Map::new();
        rest.insert("seen".into(), json!(seen));
        Store { path: path.to_path_buf(), rest, acts: vec![] }
    }

    pub fn save(&self) -> R<()> {
        let mut v = self.rest.clone();
        v.insert("format".into(), json!(FORMAT));
        v.insert("acts".into(), Value::from(self.acts.iter().map(Act::to_json).collect::<Vec<_>>()));
        write_json(&self.path, &Value::Object(v))
    }

    /// The node's DAA score at the last reading.
    pub fn seen(&self) -> u64 {
        self.rest.get("seen").and_then(Value::as_u64).unwrap_or(0)
    }

    /// A reading at the DAA score `present` is done: it is the store's, and what is kept is pruned.
    pub fn read_at(&mut self, present: u64) {
        self.rest.insert("seen".into(), json!(present));
        let floor = present.saturating_sub(ACTS_KEEP_DAA);
        self.acts.retain(|a| a.daa >= floor);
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

    /// Outpoints with their landings, of the reader's fields.
    pub fn ats(&self, k: &str) -> Vec<(TransactionOutpoint, u64)> {
        self.rest.get(k).and_then(Value::as_array).map(|a| a.iter().filter_map(|o| Some((outpoint_from(o).ok()?, o.get("daa")?.as_u64()?))).collect()).unwrap_or_default()
    }

    /// Sets a field of outpoints with their landings; an empty one removes it.
    pub fn set_ats(&mut self, k: &str, ats: &[(TransactionOutpoint, u64)]) {
        if ats.is_empty() {
            self.rest.remove(k);
        } else {
            let mut v: Vec<&(TransactionOutpoint, u64)> = ats.iter().collect();
            v.sort_by_key(|(o, d)| (o.transaction_id.to_string(), o.index, *d));
            v.dedup_by_key(|(o, _)| *o);
            self.rest.insert(k.into(), Value::from(v.into_iter().map(|(o, d)| json!({ "txid": o.transaction_id.to_string(), "index": o.index, "daa": d })).collect::<Vec<_>>()));
        }
    }

    /// Keeps what the folder did of a transaction it read. A transaction that changed no file is kept too (a light act:
    /// what it spent), so that a reorganization that takes it out is found and the reader's place given back.
    pub fn record(&mut self, act: Act) {
        if act.light() && act.ins.is_empty() {
            return;
        }
        self.acts.retain(|a| a.tx != act.tx);
        self.acts.push(act);
    }

    /// What the acts kept spent, each with the transaction that spent it.
    pub fn spent_by(&self) -> HashMap<TransactionOutpoint, String> {
        self.acts.iter().flat_map(|a| a.ins.iter().map(|o| (*o, a.tx.clone()))).collect()
    }

    /// The landing of each transaction read, by its id, while its act is kept.
    pub fn landings(&self) -> HashMap<String, u64> {
        self.acts.iter().map(|a| (a.tx.clone(), a.daa)).collect()
    }

    /// Undoes what the folder did of the transactions `hit` names, and of every transaction read after one of them that
    /// spent what it wrote (a reorganization: the module's documentation), the newest first; each removed from the
    /// store. `stood` is the reader's place, given back what each spent. Returns the acts as undone.
    pub fn undo_where(&mut self, dir: &Path, stood: &mut HashSet<TransactionOutpoint>, hit: &dyn Fn(&Act) -> bool) -> Vec<Act> {
        let mut gone: HashSet<String> = self.acts.iter().filter(|a| hit(a)).map(|a| a.tx.clone()).collect();
        if gone.is_empty() {
            return vec![];
        }
        // (What spent the output of an undone one was never accepted either.)
        loop {
            let more: Vec<String> = self.acts.iter().filter(|a| !gone.contains(&a.tx) && a.ins.iter().any(|o| gone.contains(&o.transaction_id.to_string()))).map(|a| a.tx.clone()).collect();
            if more.is_empty() {
                break;
            }
            gone.extend(more);
        }
        let mut by_op = SpentFiles::default();
        let mut undone = vec![];
        for a in self.acts.iter().rev().filter(|a| gone.contains(&a.tx)) {
            undone.push(undo(dir, a, stood, &mut by_op));
        }
        self.acts.retain(|a| !gone.contains(&a.tx));
        undone
    }

    /// Undoes the acts of a reorganization that `listed` (what the node lists standing now) and `conflicts` (outpoints a
    /// walk read spent by another transaction than the act's) show: an act whose input stands again, or whose input
    /// another transaction spends, and whose transaction the node no longer gives at its landing (`gone`, asked of each
    /// such act alone: an act the node still gives is not undone, whatever a listing of another moment shows).
    pub fn undo_reorganized(&mut self, dir: &Path, stood: &mut HashSet<TransactionOutpoint>, listed: &HashSet<TransactionOutpoint>, conflicts: &HashSet<TransactionOutpoint>, gone: &mut dyn FnMut(&Act) -> bool) -> Vec<Act> {
        if listed.is_empty() && conflicts.is_empty() {
            return vec![];
        }
        let hit: HashSet<String> = self.acts.iter().filter(|a| a.ins.iter().any(|o| listed.contains(o) || conflicts.contains(o))).filter(|a| gone(a)).map(|a| a.tx.clone()).collect();
        self.undo_where(dir, stood, &|a: &Act| hit.contains(&a.tx))
    }
}

/// Whether the node no longer gives the act's transaction at its landing (`Store::undo_reorganized`): a node that does not
/// answer leaves the act as it is.
pub fn gone_from<T: Transport>(n: &mut Node<T>, a: &Act) -> bool {
    let Ok(id) = kpf_protocol::error::hex32(&a.tx).map(kaspa_consensus_core::tx::TransactionId::from_bytes) else { return false };
    matches!(n.accepted_at(a.daa, &id), Ok(None))
}

/// One line for each transaction undone.
pub fn undone_lines(undone: &[Act]) -> Vec<String> {
    undone.iter().map(|a| format!("undone (a reorganization took it out of the chain): {} of DAA {}: {} file(s) to {UNDONE}/, {} back from spent/, {} trade line(s) taken out; read again where the chain accepts it again", &a.tx[..a.tx.len().min(8)], a.daa, a.wrote.len(), a.spent.len(), a.lines.len())).collect()
}

/// The files of a folder's `spent/` by the outpoint each holds (`outpoint`), listed once for the undos of one reading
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
    lines: [usize; 3],
    mark: u64,
}

/// The readers' own files, never an object's.
const OWN: [&str; 3] = ["watch-place.json", "watch-state.json", "place.json"];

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

/// Where a reader's copies and anchors stand after a reading, and what of the node's list it did not read.
#[derive(Clone, Debug, Default)]
pub struct Place {
    pub stood: HashSet<TransactionOutpoint>,
    /// Listed, its transaction not given at its landing, landed within `AHEAD_DAA` of the present: a chain block takes
    /// it soon. Owed: never in the place, and the next round reads on.
    pub ahead: Vec<(TransactionOutpoint, u64)>,
    /// Its transaction not given, landed before that: older than the node keeps, or than the reader's first reading.
    /// Taken as standing, and said.
    pub older: Vec<(TransactionOutpoint, u64)>,
}

impl Place {
    /// The place where a reading begins: every copy and anchor the node lists stands.
    pub fn at_begin(listed: &[(TransactionOutpoint, u64)]) -> Place {
        Place { stood: listed.iter().map(|(o, _)| *o).collect(), ..Place::default() }
    }

    /// The place after a reading. `before`: the place before it, as an undo left it. `walked`: the transactions read, in
    /// the chain's order, each with what it spent and the copies and anchors it wrote. `listed`: the copies and anchors
    /// the node lists, each with its landing. `ahead` and `older`: what the walk could not read (`Walk`).
    ///
    /// A transaction read moves the place from what it spent to what it wrote. With nothing ahead, the place is what the
    /// node lists. With something ahead, an outpoint ahead is not in the place, and what stood before it stays (its
    /// spender may be that transaction): the next reading walks from it to there.
    pub fn after(before: &HashSet<TransactionOutpoint>, walked: &[(Vec<TransactionOutpoint>, Vec<TransactionOutpoint>)], listed: &[(TransactionOutpoint, u64)], ahead: &[(TransactionOutpoint, u64)], older: &[(TransactionOutpoint, u64)]) -> Place {
        let key = |(o, d): &(TransactionOutpoint, u64)| (*d, o.transaction_id.to_string(), o.index);
        let mut ahead = ahead.to_vec();
        let mut older = older.to_vec();
        ahead.sort_by_key(key);
        ahead.dedup();
        older.sort_by_key(key);
        older.dedup();
        if ahead.is_empty() {
            return Place { stood: listed.iter().map(|(o, _)| *o).collect(), ahead, older };
        }
        let mut stood = before.clone();
        for (ins, outs) in walked {
            for i in ins {
                stood.remove(i);
            }
            stood.extend(outs.iter().copied());
        }
        let not: HashSet<TransactionOutpoint> = ahead.iter().map(|(o, _)| *o).collect();
        stood.extend(listed.iter().map(|(o, _)| *o).filter(|o| !not.contains(o)));
        Place { stood, ahead, older }
    }

    /// The landing of the newest copy or anchor ahead, said.
    pub fn ahead_said(&self) -> Option<String> {
        let newest = self.ahead.iter().map(|(_, d)| *d).max()?;
        Some(format!("{} copy or anchor output(s) the node lists were written by transactions no chain block gives at their landing yet (the virtual block accepted them; the newest at DAA {newest}): owed, and read on in a round soon", self.ahead.len()))
    }
}

/// What a walk read.
#[derive(Clone, Debug, Default)]
pub struct Walk {
    /// The transactions read, in the chain's order (`chain_order`).
    pub txs: Vec<ChainTx>,
    /// Listed outpoints whose transaction the node does not give at their landing, landed within `AHEAD_DAA` of the
    /// present (owed), and those older or not listed (said).
    pub ahead: Vec<(TransactionOutpoint, u64)>,
    pub older: Vec<(TransactionOutpoint, u64)>,
    /// Outpoints a transaction read spends that a transaction the folder applied spent too: that one was taken out of
    /// the chain (`Store::undo_reorganized`).
    pub conflicts: HashSet<TransactionOutpoint>,
    /// The transactions asked of the node.
    pub asked: usize,
}

/// The transactions that moved the copies and anchors from where they stood to where they stand: from each of `heads`
/// (an outpoint the node lists that is not in the place, with its landing) back to an outpoint of `stop` (the place),
/// each transaction asked by its landing and id (`Node::accepted_at`), and its inputs that `ours` takes followed by
/// their landings. `keep(t, index)` holds a transaction to having written one of ours at the outpoint walked: one that
/// only looks like it (the same script under another id, which anyone can make) is followed no further and not read.
/// `spent` is what the transactions the folder applied spent, each with its transaction: an input spent there by
/// another is a conflict, and the walk stops at it. `present`: the DAA score of the reading.
#[allow(clippy::too_many_arguments)]
pub fn walk<T: Transport>(n: &mut Node<T>, heads: &[(TransactionOutpoint, u64)], stop: &HashSet<TransactionOutpoint>, spent: &HashMap<TransactionOutpoint, String>, present: u64, ours: &dyn Fn(&TransactionInput) -> bool, keep: &dyn Fn(&ChainTx, u32) -> bool) -> R<Walk> {
    let mut w = Walk::default();
    let mut queue: Vec<(TransactionOutpoint, u64, bool)> = heads.iter().map(|(o, d)| (*o, *d, true)).collect();
    // (The oldest landing last: the newest is walked first, and each transaction's inputs after it.)
    queue.sort_by_key(|(o, d, _)| (*d, o.transaction_id.to_string(), o.index));
    let mut done: HashSet<TransactionOutpoint> = HashSet::new();
    let mut got: HashMap<kaspa_consensus_core::tx::TransactionId, ChainTx> = HashMap::new();
    let mut tried: HashSet<kaspa_consensus_core::tx::TransactionId> = HashSet::new();
    while let Some((op, daa, head)) = queue.pop() {
        if !done.insert(op) || stop.contains(&op) {
            continue;
        }
        let id = op.transaction_id;
        if got.contains_key(&id) || !tried.insert(id) {
            continue;
        }
        w.asked += 1;
        let Some(t) = n.accepted_at(daa, &id)? else {
            if head && daa.saturating_add(AHEAD_DAA) > present {
                w.ahead.push((op, daa));
            } else {
                w.older.push((op, daa));
            }
            continue;
        };
        if !keep(&t, op.index) {
            continue;
        }
        for (j, i) in t.tx.inputs.iter().enumerate() {
            let p = i.previous_outpoint;
            if !ours(i) || stop.contains(&p) || done.contains(&p) {
                continue;
            }
            if let Some(by) = spent.get(&p) {
                if *by != id.to_string() {
                    w.conflicts.insert(p);
                }
                continue;
            }
            match t.landed.get(j).copied().flatten() {
                Some(d) => queue.push((p, d, false)),
                None => w.older.push((p, 0)),
            }
        }
        got.insert(id, t);
    }
    w.txs = chain_order(got.into_values().collect());
    Ok(w)
}

/// Transactions in the chain's order: by landing, and of one landing each after those whose outputs it spends (one
/// chain block accepts a transaction and the one that spends it, in that order), else by id.
pub fn chain_order(mut txs: Vec<ChainTx>) -> Vec<ChainTx> {
    txs.sort_by_key(|t| (t.daa, t.id.to_string()));
    let mut out: Vec<ChainTx> = Vec::with_capacity(txs.len());
    let mut i = 0;
    while i < txs.len() {
        let mut j = i;
        while j < txs.len() && txs[j].daa == txs[i].daa {
            j += 1;
        }
        let mut group: Vec<ChainTx> = txs[i..j].to_vec();
        while !group.is_empty() {
            let ids: HashSet<kaspa_consensus_core::tx::TransactionId> = group.iter().map(|t| t.id).collect();
            let k = group.iter().position(|t| !t.tx.inputs.iter().any(|x| x.previous_outpoint.transaction_id != t.id && ids.contains(&x.previous_outpoint.transaction_id))).unwrap_or(0);
            out.push(group.remove(k));
        }
        i = j;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use kaspa_consensus_core::subnets::SUBNETWORK_ID_NATIVE;
    use kaspa_consensus_core::tx::{TransactionId, TransactionOutput};
    use std::collections::BTreeMap;
    use std::time::Duration;

    fn tmp(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("kpf-follow-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(d.join("spent")).expect("a folder");
        d
    }

    fn op(t: u8, i: u32) -> TransactionOutpoint {
        TransactionOutpoint { transaction_id: TransactionId::from_bytes([t; 32]), index: i }
    }

    /// A node that gives transactions by their landing: `at` holds each transaction with the DAA score of the chain
    /// block that accepted it; what it spent landed where `at` says of the transaction that wrote it.
    #[derive(Default)]
    struct Landings {
        at: BTreeMap<String, (u64, Transaction)>,
        asked: Vec<(u64, String)>,
    }

    impl Transport for Landings {
        fn call(&mut self, method: &str, params: Value) -> Result<Value, String> {
            assert_eq!(method, "getTransactionsByAcceptingBlock");
            let daa = params["acceptingBlock"]["daaScore"].as_u64().expect("a DAA score");
            let mut out = vec![];
            for id in params["transactionIds"].as_array().expect("ids") {
                let id = id.as_str().expect("an id").to_string();
                self.asked.push((daa, id.clone()));
                match self.at.get(&id) {
                    Some((d, t)) if *d == daa => {
                        let mut v = kpf_protocol::tx::rpc_json(t);
                        v["verboseData"] = json!({ "transactionId": id });
                        for (k, i) in t.inputs.iter().enumerate() {
                            let landed = self.at.get(&i.previous_outpoint.transaction_id.to_string()).map(|(d, _)| *d);
                            v["inputs"][k]["verboseData"] = json!({ "utxoEntry": { "amount": 1, "blockDaaScore": landed } });
                        }
                        out.push(v);
                    }
                    _ => return Err(format!("node rejected the request: the transaction {id} is not accepted at DAA {daa}")),
                }
            }
            Ok(json!({ "transactions": out }))
        }
    }

    /// A transaction that spends `ins` and writes `outs` outputs, told apart by its lock time.
    fn tx(lock: u64, ins: &[TransactionOutpoint], outs: usize) -> Transaction {
        let inputs = ins.iter().map(|o| TransactionInput::new_with_compute_budget(*o, vec![0x51], 0, 0)).collect();
        let outputs = (0..outs).map(|_| TransactionOutput { value: 1, script_public_key: Default::default(), covenant: None }).collect();
        Transaction::new(1, inputs, outputs, lock, SUBNETWORK_ID_NATIVE, 0, vec![])
    }

    fn at(t: &Transaction, i: u32) -> TransactionOutpoint {
        TransactionOutpoint { transaction_id: t.id(), index: i }
    }

    /// A copy walked back from where it stands to where it stood: three transactions on it, each asked by its landing,
    /// the one before by the landing its input shows; read in the chain's order. Nothing more is asked once the walk
    /// meets the place.
    #[test]
    fn a_copy_is_walked_back_by_its_landings_to_where_it_stood() {
        let c0 = op(0x10, 0);
        let (t1, t2) = (tx(1, &[c0], 1), tx(2, &[], 1));
        let t2 = tx(2, &[at(&t1, 0)], t2.outputs.len());
        let t3 = tx(3, &[at(&t2, 0)], 1);
        let mut l = Landings::default();
        for (d, t) in [(7_001, &t1), (7_005, &t2), (7_005, &t3)] {
            l.at.insert(t.id().to_string(), (d, t.clone()));
        }
        let mut n = Node::new(l);
        let stop: HashSet<TransactionOutpoint> = [c0].into_iter().collect();
        let w = walk(&mut n, &[(at(&t3, 0), 7_005)], &stop, &HashMap::new(), 7_100, &|_| true, &|_, _| true).expect("walked");
        assert_eq!(w.txs.iter().map(|t| t.tx.id()).collect::<Vec<_>>(), vec![t1.id(), t2.id(), t3.id()], "the chain's order: t2 before t3, which spends it, at one landing");
        assert_eq!(w.asked, 3);
        assert!(w.ahead.is_empty() && w.older.is_empty() && w.conflicts.is_empty());
        assert_eq!(n.t.asked.iter().map(|(d, _)| *d).collect::<Vec<_>>(), vec![7_005, 7_005, 7_001], "each by its landing");
    }

    /// A listed output whose transaction no chain block of its landing gives yet: ahead where it landed within
    /// `AHEAD_DAA` of the present, older before. An input the node does not say the landing of: older. A transaction
    /// that does not write one of ours at the outpoint walked is followed no further.
    #[test]
    fn what_the_node_does_not_give_is_ahead_or_older() {
        let t1 = tx(1, &[op(0x10, 0)], 1);
        let mut n = Node::new(Landings::default());
        let w = walk(&mut n, &[(at(&t1, 0), 7_050), (op(0x20, 0), 6_000)], &HashSet::new(), &HashMap::new(), 7_100, &|_| true, &|_, _| true).expect("walked");
        assert_eq!((w.ahead, w.older), (vec![(at(&t1, 0), 7_050)], vec![(op(0x20, 0), 6_000)]));
        let mut l = Landings::default();
        l.at.insert(t1.id().to_string(), (7_001, t1.clone()));
        let mut n = Node::new(l);
        let w = walk(&mut n, &[(at(&t1, 0), 7_001)], &HashSet::new(), &HashMap::new(), 7_100, &|_| true, &|_, _| true).expect("walked");
        assert_eq!(w.older, vec![(op(0x10, 0), 0)], "its input's landing not given");
        let w = walk(&mut n, &[(at(&t1, 0), 7_001)], &HashSet::new(), &HashMap::new(), 7_100, &|_| true, &|_, _| false).expect("walked");
        assert!(w.txs.is_empty() && w.older.is_empty(), "a look-alike: not read, not followed");
    }

    /// A walk that meets an output a transaction the folder applied spent, spent by another: a conflict (that one was
    /// taken out), and the walk stops there.
    #[test]
    fn a_walk_that_meets_what_an_applied_transaction_spent_is_a_conflict() {
        let c0 = op(0x10, 0);
        let t1 = tx(1, &[c0], 1);
        let mut l = Landings::default();
        l.at.insert(t1.id().to_string(), (7_001, t1.clone()));
        let mut n = Node::new(l);
        let spent: HashMap<TransactionOutpoint, String> = [(c0, op(0x77, 0).transaction_id.to_string())].into_iter().collect();
        let w = walk(&mut n, &[(at(&t1, 0), 7_001)], &HashSet::new(), &spent, 7_100, &|_| true, &|_, _| true).expect("walked");
        assert_eq!(w.conflicts, [c0].into_iter().collect());
        assert_eq!(w.txs.len(), 1);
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
        let tx = Transaction::new(0, vec![], vec![], 0, SUBNETWORK_ID_NATIVE, 0, vec![]);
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
        let tx = Transaction::new(0, vec![], vec![], 0, SUBNETWORK_ID_NATIVE, 0, vec![]);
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
    /// `was.json` to `spent/`, added a trade line, and spent the outpoint `(was, 0)` (`ins`).
    fn applied(dir: &Path, t: u8, made: &str, was: &str, ins: TransactionOutpoint) -> Act {
        std::fs::write(dir.join(made), "{}").expect("written");
        if dir.join(was).exists() {
            std::fs::rename(dir.join(was), dir.join("spent").join(was)).expect("moved");
        }
        let line = format!("{{\"txid\":\"{t}\"}}");
        let old = std::fs::read_to_string(dir.join(TRADES)).unwrap_or_default();
        std::fs::write(dir.join(TRADES), format!("{old}{line}\n")).expect("a trade");
        Act { tx: op(t, 0).transaction_id.to_string(), daa: 7_000, wrote: vec![made.into()], spent: vec![was.into()], lines: vec![(TRADES.into(), line)], ins: vec![ins] }
    }

    /// A reorganization found by the outputs: the transaction 0x31 spent the copy 0x30 and wrote 0x31's; 0x32 spent that
    /// and wrote 0x32's. The node lists 0x30's copy again (0x31 was taken out): both are undone, the newest first (what
    /// 0x32 wrote to `undone/`, what 0x31 spent back), the place given back 0x30's copy. A conflict (another transaction
    /// spends 0x31's output) undoes 0x32 alone. Kept in the store's file between.
    #[test]
    fn a_reorganization_is_found_by_the_outputs_and_undone() {
        for conflict in [false, true] {
            let dir = tmp(&format!("reorg{conflict}"));
            let path = dir.join("place.json");
            let mut s = Store::begin(&path, 7_000);
            std::fs::write(dir.join("p0.json"), "{}").expect("a position");
            s.record(applied(&dir, 0x31, "s1.json", "p0.json", op(0x30, 0)));
            s.record(applied(&dir, 0x32, "s2.json", "s1.json", op(0x31, 0)));
            s.save().expect("saved");
            let mut s = Store::open(&path).expect("kept");
            assert_eq!(s.acts.len(), 2);
            let mut stood: HashSet<TransactionOutpoint> = [op(0x32, 0)].into_iter().collect();
            let (listed, conflicts): (HashSet<_>, HashSet<_>) = if conflict { (HashSet::new(), [op(0x31, 0)].into_iter().collect()) } else { ([op(0x30, 0)].into_iter().collect(), HashSet::new()) };
            let undone = s.undo_reorganized(&dir, &mut stood, &listed, &conflicts, &mut |_| true);
            assert!(dir.join(UNDONE).join("s2.json").is_file() && !dir.join("s2.json").exists(), "the newest made is undone");
            assert!(!stood.contains(&op(0x32, 0)), "the place: not what it made");
            if conflict {
                assert_eq!(undone.len(), 1);
                assert!(dir.join("s1.json").is_file() && dir.join("spent").join("p0.json").is_file(), "s1 stands again; the position stays spent");
                assert!(stood.contains(&op(0x31, 0)));
            } else {
                assert_eq!(undone.iter().map(|a| a.tx.clone()).collect::<Vec<_>>(), vec![op(0x32, 0).transaction_id.to_string(), op(0x31, 0).transaction_id.to_string()], "the newest first");
                assert!(dir.join(UNDONE).join("s1.json").is_file() && dir.join("p0.json").is_file(), "s1 undone; the position stands again");
                assert!(stood.contains(&op(0x30, 0)));
                assert_eq!(std::fs::read_to_string(dir.join(TRADES)).expect("trades").lines().count(), 0);
            }
            assert!(s.undo_reorganized(&dir, &mut stood, &listed, &conflicts, &mut |_| true).is_empty(), "once");
            let _ = std::fs::remove_dir_all(&dir);
        }
    }

    /// The acts kept for `ACTS_KEEP_DAA` after their landing; a light act (no file) is kept for its inputs, one of nothing
    /// not at all; a store of the form before (a cursor of the chain) is none.
    #[test]
    fn acts_are_kept_for_an_hour_and_a_cursor_of_the_chain_is_no_store() {
        let dir = tmp("keep");
        let mut s = Store::begin(&dir.join("place.json"), 7_000);
        s.record(Act { tx: "a".into(), daa: 7_000, ins: vec![op(1, 0)], ..Act::default() });
        s.record(Act { tx: "b".into(), daa: 7_000, ..Act::default() });
        assert_eq!(s.acts.len(), 1, "a light act is kept, one of nothing is not");
        s.read_at(7_000 + ACTS_KEEP_DAA);
        assert_eq!(s.acts.len(), 1);
        s.read_at(7_001 + ACTS_KEEP_DAA);
        assert!(s.acts.is_empty() && s.seen() == 7_001 + ACTS_KEEP_DAA);
        write_json(&dir.join("cursor.json"), &json!({ "format": "kpf-chain/1", "hash": "c0", "chain": [] })).expect("written");
        assert!(Store::open(&dir.join("cursor.json")).is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The place after a reading. Nothing ahead: what the node lists. Something ahead: a transaction read moves the place
    /// from what it spent to what it wrote, the outpoint ahead is not in it, and what stood before it stays; older is
    /// taken as standing. At the beginning, everything listed.
    #[test]
    fn the_place_after_a_reading() {
        let before: HashSet<TransactionOutpoint> = [op(0x30, 0), op(0x31, 0)].into_iter().collect();
        let walked = vec![(vec![op(0x31, 0)], vec![op(0x41, 0)])];
        let listed = [(op(0x41, 0), 7_000), (op(0x50, 0), 7_095), (op(0x20, 0), 6_000)];
        let p = Place::after(&before, &walked, &listed, &[(op(0x50, 0), 7_095)], &[(op(0x20, 0), 6_000)]);
        assert!(!p.stood.contains(&op(0x50, 0)), "ahead: never in the place");
        assert!(p.stood.contains(&op(0x30, 0)), "what stood stays: its spender is ahead");
        assert!(p.stood.contains(&op(0x41, 0)) && !p.stood.contains(&op(0x31, 0)), "the transaction read moved the place");
        assert!(p.stood.contains(&op(0x20, 0)), "older: taken as standing");
        assert!(p.ahead_said().expect("said").contains("7095"));
        let q = Place::after(&p.stood, &[(vec![op(0x30, 0)], vec![op(0x50, 0)])], &listed, &[], &[]);
        assert_eq!(q.stood, listed.iter().map(|(o, _)| *o).collect::<HashSet<_>>(), "nothing ahead: what is listed");
        assert_eq!(Place::at_begin(&listed).stood.len(), 3);
    }

    #[test]
    fn a_settled_landing_is_a_hundred_daa_deep() {
        assert!(settled(1_000, 1_100) && !settled(1_000, 1_099) && !settled(1_100, 1_000));
        assert!(depth_said(Some(1_000), Some(1_050)).contains("not settled"));
        assert!(depth_said(Some(1_000), Some(1_200)).starts_with("settled (200"));
    }
}
