//! A member's place in what it reads of the chain (review A24D-5, decision 444 of docs/DESIGN-SILENCE.md): the
//! transactions that spent a copy of some of the library's scripts, walked back from the copies the node lists. A round
//! asks the node for a bounded number of them; what is left is kept, in a file of the member's folder, and read first in
//! the next round, of this process or the next, the oldest landing first. So no number of transactions hides one: it
//! delays one, by as many rounds as it fills, and the member says that it is behind.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use kaspa_consensus_core::tx::Transaction;
use kpf_protocol::bilateral_build as tb;
use kpf_protocol::error::to_hex;
use kpf_protocol::network::{p2sh_address, Network};
use serde_json::{json, Value};

use crate::cmds::R;
use crate::files::{read_json, write_json};
use crate::node::{Node, Transport};
use crate::posts::{known_read, tx_at, waiting};

/// The most transactions one round asks the node for in one walk (what this process read before costs none), and how
/// long it may take past `READS_LEAST` of them, so that a slow node stretches no round.
pub(crate) const READS_MAX: usize = 480;
const READS_LEAST: usize = 96;
const READS_TIME: std::time::Duration = std::time::Duration::from_secs(4);
/// How long a transaction the node does not give at its landing is asked for before it is given up, said: 150 seconds.
const ASKED_FOR: u64 = 1_500;
/// How long what a transaction made is seen gone before it is let go: a minute, past any reorganization measured.
const ENDED_DEPTH: u64 = 600;
/// The form of the file; one of another form, or of other libraries, is begun again.
const FORMAT: &str = "kpf-reading/1";

/// A transaction read: its id, its landing (none while it waits at the node), itself, and where its inputs landed.
pub(crate) struct Seen {
    pub id: String,
    pub daa: Option<u64>,
    pub tx: Transaction,
    pub landed: Vec<Option<u64>>,
}

/// One not read yet: the transaction that wrote a copy at its output `index` under `lib`, landed at `daa`.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Owed {
    id: String,
    index: u32,
    lib: [u8; 32],
    daa: u64,
    /// Since when the node was asked for it and did not give it (0: it was not).
    since: u64,
}

/// A walk's place.
#[derive(Default)]
pub(crate) struct Place {
    path: Option<PathBuf>,
    libs: Vec<String>,
    /// The transactions read, with their landings, and those the reader keeps (`found`).
    read: HashMap<String, u64>,
    found: HashMap<String, u64>,
    /// Those of `found` whose outputs were seen to stand no more, since when (`forget`).
    ended: HashMap<String, u64>,
    owed: Vec<Owed>,
    /// Whether the last walk stopped at its bound, with something left to read.
    pub behind: bool,
    /// What a round says of the walk: what it is behind by, what it gave up.
    pub said: Vec<String>,
}

impl Place {
    /// The place of the file `path`, or a new one (of no file: it is of this walk alone).
    pub fn open(path: Option<&Path>, libs: &[[u8; 32]]) -> Place {
        let mut p = Place { path: path.map(Path::to_path_buf), libs: libs.iter().map(|l| to_hex(l)).collect(), ..Default::default() };
        p.libs.sort();
        let Some(v) = path.and_then(|f| read_json(&f.display().to_string()).ok()) else { return p };
        let libs: Vec<&str> = v["libs"].as_array().into_iter().flatten().filter_map(Value::as_str).collect();
        if v["format"].as_str() != Some(FORMAT) || libs != p.libs {
            return p;
        }
        let map = |k: &str| -> HashMap<String, u64> { v[k].as_object().into_iter().flatten().filter_map(|(k, d)| Some((k.clone(), d.as_u64()?))).collect() };
        p.read = map("read");
        p.found = map("found");
        p.ended = map("ended");
        p.owed = v["owed"].as_array().into_iter().flatten().filter_map(|o| Some(Owed { id: o["txid"].as_str()?.to_string(), index: o["index"].as_u64()? as u32, lib: kpf_protocol::error::hex32(o["lib"].as_str()?).ok()?, daa: o["daa"].as_u64()?, since: o["since"].as_u64().unwrap_or(0) })).collect();
        p
    }

    /// The place written to its file. An error is said: the next process then reads the same again.
    pub fn save(&mut self) {
        let Some(p) = &self.path else { return };
        let owed: Vec<Value> = self.owed.iter().map(|o| json!({ "txid": o.id, "index": o.index, "lib": to_hex(&o.lib), "daa": o.daa, "since": o.since })).collect();
        if let Err(x) = write_json(p, &json!({ "format": FORMAT, "libs": self.libs, "read": self.read, "found": self.found, "ended": self.ended, "owed": owed })) {
            self.said.push(format!("the place of the reading is not saved ({x}): a new process reads the same again"));
        }
    }

    /// What the transactions `ids` made stands no more at `now`: they are not given again once that was so for a minute (a
    /// reorganization takes out what ended one, and it stands again).
    pub fn forget(&mut self, ids: &HashSet<String>, now: u64) {
        self.ended.retain(|id, _| ids.contains(id));
        for id in ids {
            self.ended.entry(id.clone()).or_insert(now);
        }
        let ended = &self.ended;
        self.found.retain(|id, _| ended.get(id).is_none_or(|since| since + ENDED_DEPTH > now));
        let found = &self.found;
        self.ended.retain(|id, _| found.contains_key(id));
    }

    /// How many transactions are left to read.
    pub fn left(&self) -> usize {
        self.owed.len()
    }

    /// The transactions that spent a copy of one of `scripts` under one of `libs`, that wait at the node or landed at
    /// `since` or later, and that `keep` takes: those waiting, then those of this walk and of the walks before, the
    /// oldest landing first. The copies the node lists name the transactions that wrote them, and every copy those spent
    /// the ones before, each by the landing its input shows. `now`: the node's present.
    #[allow(clippy::too_many_arguments)]
    pub fn walk<T: Transport>(&mut self, n: &mut Node<T>, net: Network, libs: &[[u8; 32]], since: u64, now: u64, scripts: &[&'static str], keep: &dyn Fn(&Transaction) -> bool) -> R<Vec<Seen>> {
        // (Of a source of several scripts, every part.)
        let codes: Vec<&[u8]> = scripts.iter().flat_map(|s| kpf_protocol::split::parts_of(s)).filter_map(|s| tb::code_of(s).ok()).collect();
        let addrs: Vec<String> = codes.iter().map(|c| p2sh_address(c, net)).collect();
        let is_copy = |sig: &[u8]| kpf_protocol::thin_read::pushes(sig).and_then(|p| p.last().cloned()).is_some_and(|l| codes.contains(&&l[..]));
        let listed = n.utxos(&addrs)?;
        self.read.retain(|_, d| *d >= since);
        self.found.retain(|_, d| *d >= since);
        self.owed.retain(|o| o.daa >= since);
        for u in listed.iter().filter(|u| u.daa >= since) {
            if let Some(lib) = u.covenant_id.map(|c| c.as_bytes()).filter(|c| libs.contains(c)) {
                self.owe(u.op.transaction_id.to_string(), u.op.index, lib, u.daa);
            }
        }
        let mut out: Vec<Seen> = waiting(n, &addrs)?.into_iter().filter(|t| keep(t)).map(|t| Seen { id: t.id().to_string(), daa: None, tx: t, landed: vec![] }).collect();
        let begun = std::time::Instant::now();
        let mut asked = 0;
        // (Those the node does not give this round: ahead of its chain blocks, or gone.)
        let mut later: Vec<Owed> = vec![];
        while let Some(k) = self.owed.iter().enumerate().min_by_key(|(_, o)| (o.daa, &o.id)).map(|(k, _)| k) {
            if asked >= READS_MAX || (asked >= READS_LEAST && begun.elapsed() > READS_TIME) {
                break;
            }
            let mut o = self.owed.swap_remove(k);
            if self.read.contains_key(&o.id) {
                continue;
            }
            asked += usize::from(!known_read(&o.id));
            let Some((tx, daa, landed)) = tx_at(n, &o.id, o.daa)? else {
                // (Within the depth a chain block takes it soon; past it, it was taken out by a reorganization, which
                // lists the copy again elsewhere, or the node keeps it no more.)
                if o.since == 0 && o.daa.saturating_add(crate::follow::AHEAD_DAA) <= now {
                    o.since = now;
                }
                if o.since > 0 && now.saturating_sub(o.since) >= ASKED_FOR {
                    self.said.push(format!("the transaction {} of DAA {} was asked for {ASKED_FOR} DAA and is not given by the node: given up; what it disputes or states, and what came before it on its copy, is not read here", &o.id[..16], o.daa));
                } else {
                    later.push(o);
                }
                continue;
            };
            // (An output of the script under another id is anybody's: not followed. The transaction may be read by another
            // of its outputs.)
            if daa < since || tx.outputs.get(o.index as usize).and_then(|x| x.covenant).map(|b| b.covenant_id.as_bytes()) != Some(o.lib) {
                continue;
            }
            self.read.insert(o.id.clone(), daa);
            if keep(&tx) {
                self.found.insert(o.id.clone(), daa);
            }
            for (j, i) in tx.inputs.iter().enumerate().filter(|(_, i)| is_copy(&i.signature_script)) {
                let prev = i.previous_outpoint;
                match landed.get(j).copied().flatten() {
                    Some(d) if d >= since => self.owe(prev.transaction_id.to_string(), prev.index, o.lib, d),
                    Some(_) => {}
                    None => self.said.push(format!("the node does not say where an input of the transaction {} landed: what came before it on that copy is not read", &o.id[..16])),
                }
            }
        }
        if let Some(first) = self.owed.iter().map(|o| o.daa).min() {
            self.behind = true;
            self.said.push(format!("BEHIND: {asked} transaction(s) read this round and {} known to be left, the oldest landed at DAA {first} ({} DAA ago), with whatever came before them: read on next round, the oldest first; what they hold is not answered yet", self.owed.len(), now.saturating_sub(first)));
        }
        self.owed.extend(later);
        // (Caught up: a walk to come stops at what stands now, and the rest of what was read is not kept.)
        if self.owed.is_empty() {
            let stand: HashSet<String> = listed.iter().map(|u| u.op.transaction_id.to_string()).collect();
            let found = &self.found;
            self.read.retain(|id, _| stand.contains(id) || found.contains_key(id));
        }
        let mut kept: Vec<(u64, String)> = self.found.iter().map(|(id, d)| (*d, id.clone())).collect();
        kept.sort();
        for (d, id) in kept {
            match tx_at(n, &id, d)? {
                Some((tx, daa, landed)) => out.push(Seen { id, daa: Some(daa), tx, landed }),
                // (Taken out by a reorganization: read again where it is accepted again.)
                None => {
                    self.found.remove(&id);
                    self.read.remove(&id);
                }
            }
        }
        Ok(out)
    }

    fn owe(&mut self, id: String, index: u32, lib: [u8; 32], daa: u64) {
        if !self.read.contains_key(&id) && !self.owed.iter().any(|o| o.id == id && o.index == index && o.lib == lib) {
            self.owed.push(Owed { id, index, lib, daa, since: 0 });
        }
    }
}
