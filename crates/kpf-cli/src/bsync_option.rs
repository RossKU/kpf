//! Options in the Indexer of a bilateral registry (docs/DESIGN-OPTIONS.md, "As built, O1", decisions 49 to 55): the
//! registry's folder (`registry sync`, a loop's `--sync-dir`) keeps the option objects under the registry as it keeps
//! the futures ones, by the same reading of the chain (`follow.rs`: what a reorganization takes out undone, `spent/`,
//! `gone/`), each rebuilt with the loop's own code (`bwatch::option_candidates`, `option_match_made`,
//! `option_note_read`) and held to its output's script:
//!
//! - an order of a series' book, placed (its series the order's payload, `kpf-series-1`) or what rests of one after a
//!   match, written as `order place --series` writes it (`series`); each series learnt kept in `DIR/series/` as
//!   `series create` writes its file, and listed;
//! - the option position a match of two of them writes (`KpfOrderMatchOption`, at the orders' landings), and the
//!   match a line of `DIR/options.jsonl` (the series, the units, the premium a unit, the DAA);
//! - step O3c (decision 115): a series' order naming a reserve, placed (its payload the series) or what rests of one,
//!   written as `order place --series --reserve` writes it (`series-order-behind`); a match of
//!   `KpfOrderMatchBehindOption`, its `match` (the holder behind, O3a) and its `write` (the writer behind, O3b: the
//!   reserve as its take shows it, written again after the take), rebuilt from its copy's arguments at its orders'
//!   landings (`bwatch::option_behind_made`), a line of `DIR/options.jsonl` too; a writer's order's firm end, its reserve
//!   written again as it was;
//! - every option object after it, as the loop reads it (`option_cmds`' files): a statement, its dispute, an answer, a
//!   lapse, a dismiss, an apply and a void; a close at the day applied a line of `DIR/options.jsonl` (each option leg at
//!   the price it was closed at, the day note's);
//! - the day note an answer of an ended price read, rebuilt from the answer's arguments and held to the output it was
//!   written again at (`day write`'s file), and with `--epoch-table` or `--committee` the notes of the days passed found
//!   on chain as the loop finds them (`bwatch::notes_found_in`); the folder's notes listed by market and day.

use kpf_protocol::committee::DayNote;
use kpf_protocol::option_stmt::{OptionObj, KIND_CLOSE};
use kpf_protocol::options::{Leg, OptionBilateral, Series};
use kpf_protocol::oracle_build::OLive;
use kpf_protocol::thin::PosWithdraw;

use super::*;
use crate::option_cmds::{oload, OLoaded};

/// The folder's own place for the series it learnt (not undone by a reorganization: a series is a fact of its bytes, as
/// the terms of `terms/` are).
pub(super) const SERIES_DIR: &str = "series";

/// The option objects of the folder `dir` of the library `lib` under the registry `rid` (the files with `option`).
pub(super) fn load(dir: &Path, lib: &[u8; 32], rid: &[u8; 32], net: Network) -> Vec<(PathBuf, OLoaded)> {
    let mut paths: Vec<PathBuf> = std::fs::read_dir(dir).map(|rd| rd.flatten().map(|x| x.path()).filter(|p| p.is_file() && p.extension().is_some_and(|x| x == "json")).collect()).unwrap_or_default();
    paths.sort();
    let mut out = vec![];
    for p in paths {
        let s = p.display().to_string();
        if read_json(&s).ok().and_then(|v| v.get("option").cloned()).is_none() {
            continue;
        }
        if let Ok(l) = oload(&s, &mut None, net) {
            if l.lib == *lib && l.f.covenant_id.as_bytes() == *rid {
                out.push((p, l));
            }
        }
    }
    out
}

/// The option objects of this library that `tx` spent and that are in `DIR/spent/` already, not among the folder's (a
/// loop that keeps the same folder read the spender first: live run 37, as `bsync::spent_aside` reads the bilateral
/// ones), each with its name there.
pub(super) fn aside(f: &Folder, tx: &kaspa_consensus_core::tx::Transaction) -> Vec<(String, OLoaded)> {
    let rid = Hash::from_bytes(f.id);
    let dir = f.dir.join("spent");
    let mut names: Vec<String> = std::fs::read_dir(&dir).map(|rd| rd.flatten().filter_map(|x| x.file_name().to_str().map(String::from)).filter(|n| n.ends_with(".json")).collect()).unwrap_or_default();
    names.sort();
    let mut out = vec![];
    for i in tx.inputs.iter().filter(|i| !f.opts.iter().any(|(_, l)| l.f.op == i.previous_outpoint)) {
        let ours = pushes(&i.signature_script).and_then(|p| p.last().cloned()).is_some_and(|r| pinned::kit().read(&r).is_some_and(|(lib, _)| lib == f.lib));
        if !ours {
            continue;
        }
        let op = i.previous_outpoint;
        let prefix = format!("{}-out{}-", &op.transaction_id.to_string()[..8], op.index);
        for n in names.iter().filter(|n| n.starts_with(&prefix)) {
            let Ok(l) = oload(&dir.join(n).display().to_string(), &mut None, f.net) else { continue };
            if l.f.op == op && l.lib == f.lib && l.f.covenant_id == rid {
                out.push((n.clone(), l));
                break;
            }
        }
    }
    out
}

/// The series the folder learnt (`DIR/series/`), each held to its bytes (`series_cmds::series_from`).
pub(super) fn series_kept(dir: &Path) -> Vec<Series> {
    let mut paths: Vec<PathBuf> = std::fs::read_dir(dir.join(SERIES_DIR)).map(|rd| rd.flatten().map(|x| x.path()).filter(|p| p.extension().is_some_and(|x| x == "json")).collect()).unwrap_or_default();
    paths.sort();
    paths.iter().filter_map(|p| crate::series_cmds::series_from(&p.display().to_string()).ok()).collect()
}

/// A series learnt kept in `DIR/series/`, named by its hash, as `series create` writes its file.
pub(super) fn keep_series(dir: &Path, s: &Series) -> R<()> {
    let p = dir.join(SERIES_DIR).join(format!("{}.json", to_hex(&s.hash())));
    if !p.exists() {
        std::fs::create_dir_all(dir.join(SERIES_DIR)).map_err(e)?;
        write_json(&p, &crate::series_cmds::series_json(s))?;
    }
    Ok(())
}

/// A line added to `DIR/options.jsonl` (kept under the act of the transaction that added it: a reorganization takes it
/// out).
pub(super) fn line(dir: &Path, v: &Value) -> R<()> {
    use std::io::Write;
    let mut file = std::fs::OpenOptions::new().create(true).append(true).open(dir.join(follow::OPTIONS)).map_err(e)?;
    writeln!(file, "{v}").map_err(e)
}

fn kind_of(code: i64) -> &'static str {
    if code == kpf_protocol::options::CALL {
        "call"
    } else {
        "put"
    }
}

/// A match of a series' book (an option trade): its series, its units and its premium a unit, at the chain's landing.
pub(super) fn match_line(t: &ChainTx, s: &Series, units: i64, premium: i64) -> Value {
    json!({ "daa": t.daa, "txid": t.tx.id().to_string(), "kind": "option match", "market": to_hex(&s.terms.market), "series": to_hex(&s.hash()), "type": kind_of(s.code), "strike": s.strike.to_string(), "day": s.day, "price": premium.to_string(), "units": units, "scale": s.terms.scale })
}

/// The series of the option leg `l` of the position `on`: the position's terms and the leg's market, call or put, strike
/// and day (a match writes them so: `options::option_match`).
pub(super) fn series_of(on: &OptionBilateral, l: &Leg) -> Series {
    let terms = kpf_protocol::bilateral::BilateralTerms { t: on.x.t, market: l.market, committee: l.committee, scale: l.scale, price_max: l.price_max, dispute_period: on.x.dispute_period, bond_bps: on.x.bond_bps };
    Series { terms, code: if l.is_call() { kpf_protocol::options::CALL } else { kpf_protocol::options::PUT }, strike: l.strike(), day: l.day }
}

/// What an option statement applied ended (`KpfStmtApply` spent it and wrote nothing under the registry): of a close
/// stated at or after its options' day, a line of each option leg ended at its time, at the price the close stated it
/// at (the day note's, or it would have been disputed); nothing of any other end (decision 52).
pub(super) fn close_lines(t: &ChainTx, obj: &OptionObj) -> Vec<Value> {
    let OptionObj::Statement { on, st, said } = obj else { return vec![] };
    if st.kind != KIND_CLOSE {
        return vec![];
    }
    let Some(tk) = PosWithdraw::read(said) else { return vec![] };
    on.legs
        .iter()
        .enumerate()
        .filter(|(_, l)| l.ended(st.t0))
        .filter_map(|(i, l)| {
            let price = tk.rows.get(i)?.a;
            let s = series_of(on, l);
            Some(json!({ "daa": t.daa, "txid": t.tx.id().to_string(), "kind": "option close", "market": to_hex(&l.market), "series": to_hex(&s.hash()), "type": kind_of(s.code), "strike": s.strike.to_string(), "day": l.day, "price": price.to_string(), "units": l.size, "scale": l.scale, "t0": st.t0 }))
        })
        .collect()
}

/// The day files of the folder (those with `dayNote`, in its top), each with its path, its object and its note.
fn notes_here(dir: &Path) -> Vec<(PathBuf, crate::files::ObjFile, DayNote)> {
    let mut paths: Vec<PathBuf> = std::fs::read_dir(dir).map(|rd| rd.flatten().map(|x| x.path()).filter(|p| p.is_file() && p.extension().is_some_and(|x| x == "json")).collect()).unwrap_or_default();
    paths.sort();
    paths
        .into_iter()
        .filter(|p| read_json(&p.display().to_string()).is_ok_and(|v| v.get("dayNote").is_some()))
        .filter_map(|p| {
            let (f, n) = crate::ccmds::day_note_fields(&p.display().to_string()).ok()?;
            Some((p, f, n))
        })
        .collect()
}

/// The day note `note` an answer read and wrote again at the output `at` of `t` (`bwatch::option_note_read`), its file
/// written as `day write` writes one, with the chain's landing; the file of the output it spent, where the folder holds
/// one, moved to `spent/` (a note moves at every reading). Its path.
pub(super) fn note_kept(f: &Folder, t: &ChainTx, at: usize, note: &DayNote) -> R<String> {
    let ins: Vec<TransactionOutpoint> = t.tx.inputs.iter().map(|i| i.previous_outpoint).collect();
    for (p, of, n) in notes_here(&f.dir) {
        if n == *note && ins.contains(&of.op) {
            if let Some(name) = p.file_name() {
                let _ = std::fs::rename(&p, f.dir.join("spent").join(name));
            }
        }
    }
    let o = &t.tx.outputs[at];
    let live = OLive { s: *note, value: o.value, id: o.covenant.map(|c| c.covenant_id), op: TransactionOutpoint { transaction_id: t.tx.id(), index: at as u32 }, daa: t.daa };
    let (p, v) = crate::ccmds::day_note_file(&live, &f.dir, f.net);
    write_json(&p, &v)?;
    Ok(p.display().to_string())
}

/// The day notes of the folder, by market and day (listed in `DIR/listing.json`): each its file, its committee, market
/// and day, its price and band, and its landing where it is known.
pub(super) fn notes_listed(dir: &Path) -> Vec<Value> {
    let mut v: Vec<(DayNote, Value)> = notes_here(dir)
        .into_iter()
        .map(|(p, f, n)| (n, json!({ "file": p.file_name().map(|x| x.to_string_lossy().into_owned()), "market": to_hex(&n.market), "committee": to_hex(&n.committee), "day": n.day, "price": n.price.to_string(), "spread": n.spread, "lo": n.lo.to_string(), "hi": n.hi.to_string(), "daa": f.daa })))
        .collect();
    v.sort_by(|(x, _), (y, _)| (x.market, x.day).cmp(&(y.market, y.day)));
    v.into_iter().map(|(_, j)| j).collect()
}

/// The series the folder learnt, listed (`series_cmds::series_json`, each).
pub(super) fn series_listed(dir: &Path) -> Vec<Value> {
    series_kept(dir).iter().map(crate::series_cmds::series_json).collect()
}

/// The option legs of the folder's option objects (those that stand, and those of `spent/`: a position closed at its
/// day is there) whose day has come at `now` and is not older than a day table's life, each committee, market and day
/// once: the notes the folder may lack (decision 53).
pub(super) fn legs_due(f: &Folder, now: i64) -> Vec<Leg> {
    let rid = f.id;
    let mut objs: Vec<OptionObj> = f.opts.iter().map(|(_, l)| l.obj.clone()).collect();
    objs.extend(load(&f.dir.join("spent"), &f.lib, &rid, f.net).into_iter().map(|(_, l)| l.obj));
    let mut want: Vec<Leg> = vec![];
    for o in &objs {
        let on = match o {
            OptionObj::Position(p) => p,
            OptionObj::Statement { on, .. } | OptionObj::Pointed { on, .. } => on,
        };
        for l in on.legs.iter().filter(|l| l.is_option() && l.day <= now && now - l.day <= kpf_protocol::options::DAY_TABLE_LIFE) {
            if !want.iter().any(|x| (x.committee, x.market, x.day) == (l.committee, l.market, l.day)) {
                want.push(*l);
            }
        }
    }
    want
}

/// The registry's folder as the loop's code that finds day notes takes it (`bwatch::NoteHome`): it writes no note.
pub(super) struct Home<'a> {
    pub(super) dir: &'a Path,
    pub(super) net: Network,
    pub(super) a: &'a Args,
}

impl crate::bwatch::NoteHome for Home<'_> {
    fn home(&self) -> &Path {
        self.dir
    }
    fn home_net(&self) -> Network {
        self.net
    }
    fn home_args(&self) -> &Args {
        self.a
    }
    fn home_funder(&self) -> [u8; 32] {
        [0; 32]
    }
}

/// The counts of the folder's option objects, for its line: option positions, statements, disputed statements, series'
/// orders, series and day notes.
pub(super) fn counts(f: &Folder) -> (usize, usize, usize, usize, usize, usize) {
    let k = |want: &str| f.opts.iter().filter(|(_, l)| l.obj.kind() == want).count();
    let orders = f.items.iter().filter(|(_, l)| is_series_order(l)).count();
    (k("option position"), k("option statement"), k("disputed option statement"), orders, series_kept(&f.dir).len(), notes_here(&f.dir).len())
}

/// Whether a bilateral object of the folder is an order of a series' book (its file keeps the series): of a side in the
/// position, or naming a reserve (step O3c, decision 115).
pub(super) fn is_series_order(l: &Loaded) -> bool {
    matches!(l.obj, BilateralObj::Order(_) | BilateralObj::Either(kpf_protocol::either::EitherObj::Order(_))) && l.v.get("series").is_some()
}
