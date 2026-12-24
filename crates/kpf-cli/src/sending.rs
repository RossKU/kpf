//! A send written down before it is sent (after live run 54: a loop stopped between its submit and its files lost the
//! statement it sent; docs/DESIGN-OPTIONS.md, "As built, after the lost statement", decision 120).
//!
//! Every submission goes through `ocmds::finish_signed`. With `--submit`, before the node is asked, it writes a record
//! of the send into `DIR/sending/` of each folder its files go to (the out dir, and the loop's folder): the transaction,
//! the addresses of what it spends and writes, and the files of what it made, as the command would write them. Once the
//! node took it, the files are written and the record deleted; refused, the record is deleted. A process stopped in
//! between leaves the record, and whoever reads that folder next with a node (the loop's next round, `registry
//! read-tx --dir DIR`, `registry sync` of a registry's folder) resolves it: the transaction waits at the node or landed (an
//! output of it listed, or the folder's reader read it: `follow::Store::landings`), and its files are written, with the
//! landing where it is known; it did not land and waits no more
//! (an input of it still stands), and the record goes, nothing written; neither is known, and the record stays, said.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

use kaspa_consensus_core::tx::{Transaction, TransactionId, TransactionOutpoint};
use kpf_protocol::network::{spk_address, Network};
use kpf_protocol::oracle_build::OSigned;
use serde_json::{json, Value};

use crate::cmds::R;
use crate::files::{outpoint_from, outpoint_json, read_json, write_json};

/// The folder of the records, in each folder a send writes files to.
pub const SENDING: &str = "sending";
/// The format of a record.
pub const FORMAT: &str = "kpf-sending/1";

thread_local! {
    /// The files the submission of a transaction writes once the node took it: each with the transaction and its folder.
    static PLAN: RefCell<Vec<(TransactionId, PathBuf, String, Value)>> = const { RefCell::new(Vec::new()) };
    /// A test's stop of the process right after the node took a send, before anything of it is written.
    static TEST_STOP: Cell<bool> = const { Cell::new(false) };
}

/// The files `files` (each its name and its contents) that the submission of `tx` writes into `dir` once the node took
/// it, kept in its record before it is sent.
pub(crate) fn plan(tx: &Transaction, dir: &Path, files: Vec<(String, Value)>) {
    let id = tx.id();
    PLAN.with(|p| p.borrow_mut().extend(files.into_iter().map(|(n, v)| (id, dir.to_path_buf(), n, v))));
}

/// The files planned for `tx`, taken; every call of `finish_signed` takes the plan, and what was planned for another
/// transaction (one whose sending stopped before it) is dropped.
pub(crate) fn take_plan(tx: &Transaction) -> Vec<(PathBuf, String, Value)> {
    let id = tx.id();
    PLAN.with(|p| std::mem::take(&mut *p.borrow_mut())).into_iter().filter(|(t, _, _, _)| *t == id).map(|(_, d, n, v)| (d, n, v)).collect()
}

/// A test stops the process (a panic) right after the node took its next sends, before their files are written.
pub fn set_test_stop(on: bool) {
    TEST_STOP.with(|c| c.set(on));
}

/// Where a test stops the process: right after the node took the send.
pub(crate) fn test_stop_point() {
    if TEST_STOP.with(|c| c.get()) {
        panic!("the process stopped after the node took the transaction and before its files were written (a test)");
    }
}

/// The addresses of a transaction's outputs, by index.
fn outputs_of(tx: &Transaction, net: Network) -> Vec<Value> {
    tx.outputs.iter().enumerate().filter_map(|(i, o)| spk_address(&o.script_public_key, net).map(|a| json!({ "index": i, "address": a }))).collect()
}

/// Writes the record of `sg` into `DIR/sending/` of each of `dirs`, with the files planned for that folder: the paths
/// written. Before the node is asked.
pub(crate) fn written(dirs: &[PathBuf], title: &str, sg: &OSigned, net: Network, plan: &[(PathBuf, String, Value)]) -> R<Vec<PathBuf>> {
    let id = sg.tx.id().to_string();
    let inputs: Vec<Value> = sg.tx.inputs.iter().zip(&sg.entries).map(|(i, e)| json!({ "outpoint": outpoint_json(&i.previous_outpoint), "address": spk_address(&e.script_public_key, net) })).collect();
    let mut out = vec![];
    for d in dirs {
        let files: Vec<Value> = plan.iter().filter(|(pd, _, _)| pd == d).map(|(_, n, v)| json!({ "name": n, "file": v })).collect();
        let v = json!({
            "format": FORMAT, "title": title, "network": net.name(), "txid": id,
            "transaction": kpf_protocol::tx::rpc_json(&sg.tx), "fee": sg.fee, "priorityMass": sg.mass.priority_mass,
            "inputs": inputs, "outputs": outputs_of(&sg.tx, net), "files": files,
            "written": std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|t| t.as_millis() as u64).unwrap_or(0),
        });
        let dir = d.join(SENDING);
        std::fs::create_dir_all(&dir).map_err(|x| format!("{}: {x}", dir.display()))?;
        let p = dir.join(format!("{id}.json"));
        write_json(&p, &v)?;
        out.push(p);
    }
    Ok(out)
}

/// Whether `tx` was sent before and waits at the node (docs/LIVE-61.md, finding 7: the same command given twice within a
/// block builds the same transaction, which the node takes again without a word). Asked before a send.
pub(crate) fn waits<T: crate::node::Transport>(n: &mut crate::node::Node<T>, tx: &Transaction) -> bool {
    n.waiting(&tx.id().to_string()).unwrap_or(false)
}

/// Where `tx` landed, where an output of it is listed at the node: asked once the node refused it, since one in a block
/// already is refused for the inputs it spent itself.
pub(crate) fn landed<T: crate::node::Transport>(n: &mut crate::node::Node<T>, tx: &Transaction, net: Network) -> Option<u64> {
    let mut at: Vec<String> = tx.outputs.iter().filter_map(|o| spk_address(&o.script_public_key, net)).collect();
    at.sort();
    at.dedup();
    n.utxos(&at).ok()?.into_iter().find(|u| u.op.transaction_id == tx.id()).map(|u| u.daa)
}

/// What a command says of a transaction it sent before (`waits`).
pub(crate) fn again_said(tx: &Transaction) -> String {
    format!("ALREADY SENT: the transaction {} waits at the node since an earlier command; nothing new was sent. The same command on the same coins builds the same transaction: for a second one, give another coin, time or amount, or wait until this one is in a block", tx.id())
}

/// The planned files written, once the node took the send (none printed: the command writes and says them after).
pub(crate) fn write_planned(plan: &[(PathBuf, String, Value)]) -> R<()> {
    for (d, n, v) in plan {
        std::fs::create_dir_all(d).map_err(|x| format!("{}: {x}", d.display()))?;
        write_json(&d.join(n), v)?;
    }
    Ok(())
}

/// The records `paths` deleted, and their `sending/` where it is left empty.
pub(crate) fn done(paths: &[PathBuf]) {
    for p in paths {
        let _ = std::fs::remove_file(p);
        if let Some(d) = p.parent() {
            let _ = std::fs::remove_dir(d);
        }
    }
}

/// The records of the folder `dir`, oldest name first.
pub fn records(dir: &Path) -> Vec<PathBuf> {
    let Ok(rd) = std::fs::read_dir(dir.join(SENDING)) else { return vec![] };
    let mut v: Vec<PathBuf> = rd.flatten().map(|f| f.path()).filter(|p| p.is_file() && p.extension().and_then(|x| x.to_str()) == Some("json")).collect();
    v.sort();
    v
}

/// What became of one record (`resolve`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Fate {
    /// It waits at the node: its files written, of no landing.
    Waits(Vec<String>),
    /// It landed at the DAA: its files written with that landing.
    Landed(u64, Vec<String>),
    /// It did not land and waits no more (an input of it stands): nothing written, the record deleted.
    Dropped,
    /// Not known here: the record kept.
    Unknown(String),
}

/// The record at `path` resolved at the node `n` (`landings`: the transactions the folder's reader read, each with its
/// landing, where it keeps them: `follow::Store::landings`). The files it planned for its own folder are written (with the
/// landing where it is known), and the record deleted, unless its fate is not known.
pub fn resolve<T: crate::node::Transport>(path: &Path, n: &mut crate::node::Node<T>, landings: Option<&HashMap<String, u64>>) -> R<Fate> {
    let v = read_json(&path.display().to_string())?;
    if v.get("format").and_then(Value::as_str) != Some(FORMAT) {
        return Err(format!("{}: not a record of a send ({FORMAT})", path.display()));
    }
    let dir = path.parent().and_then(Path::parent).ok_or("a record outside a folder's sending/")?.to_path_buf();
    let id = v.get("txid").and_then(Value::as_str).ok_or("a record with no txid")?.to_string();
    let files: Vec<(String, Value)> = v.get("files").and_then(Value::as_array).into_iter().flatten().filter_map(|f| Some((f.get("name")?.as_str()?.to_string(), f.get("file")?.clone()))).collect();
    let write = |daa: Option<u64>| -> R<Vec<String>> {
        let mut paths = vec![];
        for (name, mut f) in files.clone() {
            if let Some(d) = daa {
                f["daa"] = json!(d);
            }
            let p = dir.join(&name);
            write_json(&p, &f)?;
            paths.push(p.display().to_string());
        }
        Ok(paths)
    };
    if n.waiting(&id)? {
        let p = write(None)?;
        let _ = std::fs::remove_file(path);
        return Ok(Fate::Waits(p));
    }
    let addrs = |k: &str| -> Vec<(String, Option<TransactionOutpoint>, Option<usize>)> {
        v.get(k).and_then(Value::as_array).into_iter().flatten().filter_map(|x| Some((x.get("address")?.as_str()?.to_string(), x.get("outpoint").and_then(|o| outpoint_from(o).ok()), x.get("index").and_then(Value::as_u64).map(|i| i as usize)))).collect()
    };
    // (Its outputs at their addresses: one listed is its landing. The funder's change is listed with every coin of the
    // funder's: asked too, as the others, one listing.)
    let outs = addrs("outputs");
    let mut list: Vec<String> = outs.iter().map(|(a, _, _)| a.clone()).collect();
    list.sort();
    list.dedup();
    if !list.is_empty() {
        if let Some(u) = n.utxos(&list)?.into_iter().find(|u| u.op.transaction_id.to_string() == id) {
            let p = write(Some(u.daa))?;
            let _ = std::fs::remove_file(path);
            return Ok(Fate::Landed(u.daa, p));
        }
    }
    // (Its outputs all spent since: the reader read it, with its landing, where it keeps it.)
    if let Some(d) = landings.and_then(|m| m.get(&id)).copied() {
        let p = write(Some(d))?;
        let _ = std::fs::remove_file(path);
        return Ok(Fate::Landed(d, p));
    }
    // (An input of it still stands: it did not land, and waits no more.)
    let ins = addrs("inputs");
    let mut list: Vec<String> = ins.iter().map(|(a, _, _)| a.clone()).collect();
    list.sort();
    list.dedup();
    if !list.is_empty() {
        let listed: Vec<TransactionOutpoint> = n.utxos(&list)?.into_iter().map(|u| u.op).collect();
        if ins.iter().any(|(_, o, _)| o.is_some_and(|o| listed.contains(&o))) {
            let _ = std::fs::remove_file(path);
            return Ok(Fate::Dropped);
        }
    }
    Ok(Fate::Unknown(format!("the send {id} ({}) of the record {}: it does not wait at the node, no output of it is listed, its inputs are spent and the reader of this folder did not read it (it landed and its outputs were spent since, or another transaction spent its inputs): the record is kept. `kpf registry read-tx --dir {} --txid {id} (--daa DAA | --block HASH) --node URL` reads it from the chain block that accepted it", v.get("title").and_then(Value::as_str).unwrap_or("?"), path.display(), dir.display())))
}

/// Every record of the folder `dir` resolved (`resolve`), each said in a line; a record whose fate is not known, and one
/// not read, in an alarm.
pub fn resolve_all<T: crate::node::Transport>(dir: &Path, n: &mut crate::node::Node<T>, landings: Option<&HashMap<String, u64>>, alarms: &mut Vec<String>) -> usize {
    let mut k = 0;
    for p in records(dir) {
        match resolve(&p, n, landings) {
            Ok(Fate::Waits(f)) => {
                k += 1;
                println!("sent before and not written (the process stopped between its submit and its files): {} waits at the node; its {} file(s) written now", p.display(), f.len());
            }
            Ok(Fate::Landed(d, f)) => {
                k += 1;
                println!("sent before and not written (the process stopped between its submit and its files): {} landed at DAA {d}; its {} file(s) written now, landed there", p.display(), f.len());
            }
            Ok(Fate::Dropped) => {
                k += 1;
                println!("sent before and not written: {} did not land and waits no more (an input of it stands): nothing written, the record deleted", p.display());
            }
            Ok(Fate::Unknown(x)) => alarms.push(x),
            Err(x) => alarms.push(format!("the record {} of a send was not resolved: {x}", p.display())),
        }
    }
    k
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tx(lock: u64) -> Transaction {
        Transaction::new(0, vec![], vec![], lock, Default::default(), 0, vec![])
    }

    /// The files planned for a transaction are taken by its submission alone, once; another's are dropped.
    #[test]
    fn a_plan_is_taken_once_by_its_own_transaction() {
        let (t1, t2) = (tx(1), tx(2));
        plan(&t1, Path::new("x"), vec![("a.json".into(), json!({}))]);
        plan(&t1, Path::new("y"), vec![("b.json".into(), json!({}))]);
        assert_eq!(take_plan(&t1).len(), 2);
        assert!(take_plan(&t1).is_empty(), "taken once");
        plan(&t1, Path::new("x"), vec![("a.json".into(), json!({}))]);
        assert!(take_plan(&t2).is_empty(), "not another transaction's");
        assert!(take_plan(&t1).is_empty(), "dropped by the other's submission");
    }
}
