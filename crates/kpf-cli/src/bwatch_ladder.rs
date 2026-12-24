//! How a send of the loop that has a deadline meets what a waiting transaction holds (review A24E-1 and A24E-2; decisions
//! 370 to 373 of docs/DESIGN-STAKE-CAP.md): one ladder for every family's disputes, answers, price notes, citations,
//! freezes and lapses.
//!
//! - A copy it spends (a script of the library, an epoch table, a day note) held by a transaction waiting at the node:
//!   the copy the loop's own transaction writes, where it is the loop's; else another copy nothing waiting spends; else
//!   the send as the replacement of the transaction that holds it, over its rate, at the node's estimate or more.
//! - The object it spends (a statement, a disputed point) held by a stranger's transaction that pays less than what lands
//!   in time: the same replacement. One that pays as much is left to land, as before (decision 256).
//! - Its own send that waits while the node's estimate rises above what it paid (`raise_pass`): signed again at the
//!   estimate, everything but the change the same, and sent as its own replacement.
//!
//! No wait inside the round. A node replaces one waiting transaction at a time for whoever sends to it (rusty-kaspa
//! `RbfPolicy::Mandatory`). Where two of a send's copies are held by two strangers, all but one are first let go
//! (`let_go`, decision 378): a `library copy` of the held copy replaces the holder, and a payment of its coin to the
//! funder's own key replaces that at once. The copy is then spent by nothing, and nothing was put into the library.

use kaspa_consensus_core::tx::UtxoEntry;
use kpf_protocol::oracle_build::{OPlan, OWhich, Raise};

use super::*;
use crate::node::Transport;

/// The refusal of a transaction that spends what a waiting one spends.
const TAKEN: &str = "already spent by transaction";
/// How many times one send is tried in a round.
const RUNGS: usize = 8;
/// The sends whose object may be taken from a stranger's slow transaction.
const RACED: [&str; 4] = ["statement dispute", "statement answer", "statement freeze", "statement lapse"];
/// The sends kept to be raised while they wait. (A dispute is raised where the loop looks at it, `Unwaited`.)
const RAISED: [&str; 4] = ["statement dispute", "statement answer", "statement freeze", "price write"];
/// The time within half of which a price note is to land: its answer waits for it.
pub(super) const NOTE_SOON: i64 = 600;

/// A send of the loop's kept to be raised while it waits.
#[derive(Clone)]
pub(super) struct Kept {
    title: String,
    lib: [u8; 32],
    raise: Raise,
    /// Sompi a gram of the mass a block counts, as it paid.
    rate: u64,
    /// After it another may come first.
    before: i64,
    /// The chain blocks a citation of it reads.
    view: Vec<(kaspa_consensus_core::Hash, kaspa_consensus_core::Hash)>,
}

impl Kept {
    pub(super) fn id(&self) -> TransactionId {
        self.raise.tx.id()
    }

    pub(super) fn to_json(&self) -> Value {
        let r = &self.raise;
        json!({
            "title": self.title, "library": to_hex(&self.lib), "rate": self.rate, "before": self.before,
            "tx": kpf_protocol::tx::rpc_json(&r.tx), "change": r.change,
            "entries": r.entries.iter().map(|x| json!({ "amount": x.amount, "spk": kpf_protocol::tx::spk_hex(&x.script_public_key), "daa": x.block_daa_score, "id": x.covenant_id.map(|c| c.to_string()) })).collect::<Vec<_>>(),
            "scripts": r.scripts.iter().map(|(s, k)| json!({ "script": to_hex(s), "key": k.map(|k| to_hex(&k)) })).collect::<Vec<_>>(),
            "view": self.view.iter().map(|(b, c)| json!([b.to_string(), c.to_string()])).collect::<Vec<_>>(),
        })
    }

    pub(super) fn from_json(v: &Value) -> Option<Kept> {
        use kpf_protocol::error::{from_hex, hex32};
        let hash = |v: &Value| Some(kaspa_consensus_core::Hash::from_bytes(hex32(v.as_str()?).ok()?));
        let entry = |x: &Value| {
            let id = match &x["id"] {
                Value::Null => None,
                h => Some(hash(h)?),
            };
            Some(UtxoEntry::new(x["amount"].as_u64()?, kpf_protocol::tx::spk_from_hex(x["spk"].as_str()?).ok()?, x["daa"].as_u64()?, false, id))
        };
        let script = |x: &Value| {
            let key = match &x["key"] {
                Value::Null => None,
                h => Some(hex32(h.as_str()?).ok()?),
            };
            Some((from_hex(x["script"].as_str()?).ok()?, key))
        };
        Some(Kept {
            title: v["title"].as_str()?.to_string(),
            lib: hex32(v["library"].as_str()?).ok()?,
            raise: Raise {
                tx: kpf_protocol::tx::tx_from_rpc_json(v.get("tx")?).ok()?,
                entries: v["entries"].as_array()?.iter().map(entry).collect::<Option<_>>()?,
                change: v["change"].as_u64()? as usize,
                scripts: v["scripts"].as_array()?.iter().map(script).collect::<Option<_>>()?,
            },
            rate: v["rate"].as_u64()?,
            before: v["before"].as_i64()?,
            view: v["view"].as_array()?.iter().map(|p| Some((hash(&p[0])?, hash(&p[1])?))).collect::<Option<_>>()?,
        })
    }
}

/// `b` signed (bound to a time where it has one) and sent by `go`, its family's sending; bound to a time, by the ladder
/// of this module, and kept to be raised.
#[allow(clippy::type_complexity)]
pub(super) fn sent(w: &Watch, node: &mut N, title: &str, mut b: OBuilt, bound: Option<Bound>, lib: &[u8; 32], go: &mut dyn FnMut(&Args, &mut N, &OSigned) -> R<()>) -> R<OSigned> {
    let mut sa = send_args(w);
    let (mut least, mut tried, mut blind) = (0, HashSet::new(), false);
    // (Decision 379: what another transaction took the place of is sent again at twice what it paid.)
    let want = {
        let lost = w.rt.lost.borrow();
        b.tx.inputs.iter().filter_map(|i| lost.get(&i.previous_outpoint)).max().map_or(0, |r| r.saturating_mul(2))
    };
    for _ in 0..RUNGS {
        // (Decision 256 of docs/DESIGN-STAKE-CAP.md: not built again on what the loop's own send waiting at the node spends.)
        if let Some(x) = own_held(w, &b.tx) {
            return Err(x);
        }
        let sg = match bound {
            Some(bd) => crate::fees::sign_over(&sa, node, b.clone(), &w.keys, bd, least, want)?,
            None => crate::fees::sign_due(&sa, node, &b, &w.keys)?,
        };
        took(w);
        let x = match go(&sa, node, &sg) {
            Ok(()) => {
                keep(w, node, title, &b, &sg, bound, lib);
                return Ok(sg);
            }
            Err(x) => x,
        };
        if sa.has("replace") {
            return Err(refused_aside(w, node, &sg.tx, format!("{x}: the transaction that holds what it spends was not replaced; tried again in a round soon")));
        }
        let Some(bd) = bound.filter(|_| x.contains(TAKEN)) else { return Err(refused_aside(w, node, &sg.tx, x)) };
        match rung(w, node, title, &mut b, bd, lib, &x, &mut tried, &mut blind) {
            Ok(None) => {}
            Ok(Some(over)) => {
                least = over;
                sa.set("replace", "");
            }
            Err(Some(said)) => return Err(said),
            Err(None) => return Err(refused_aside(w, node, &sg.tx, x)),
        }
    }
    Err(format!("{title}: each copy it was tried on was taken by another transaction; tried again in a round soon"))
}

/// The next rung for `b`, refused with `x` for what a waiting transaction spends: `None`, on another copy, `b` changed;
/// `Some(rate)`, as the replacement of that transaction, at `rate` or more. `Err`: neither, and what is said where it is
/// not the refusal's own.
#[allow(clippy::too_many_arguments)]
fn rung(w: &Watch, node: &mut N, title: &str, b: &mut OBuilt, bound: Bound, lib: &[u8; 32], x: &str, tried: &mut HashSet<TransactionOutpoint>, blind: &mut bool) -> Result<Option<u64>, Option<String>> {
    let what = title.strip_prefix("statement ").unwrap_or(title);
    let short = |id: &str| id[..id.len().min(16)].to_string();
    let named = crate::node::spender_named(x).unwrap_or_default();
    let mut held: Vec<(usize, Option<Transaction>)> = vec![];
    if let Some(n) = node.as_mut() {
        for i in (0..b.tx.inputs.len()).filter(|i| matches!(b.plans[*i], OPlan::Contract { .. })) {
            let Some(at) = kpf_protocol::network::spk_address(&b.entries[i].script_public_key, w.net) else { continue };
            if let Ok(Some(t)) = n.waiting_spender(&at, &b.tx.inputs[i].previous_outpoint) {
                held.push((i, Some(t)));
            }
        }
    }
    // (A node that does not show who spends it: what the refusal names, else what the loop's own transaction it names
    // spends, else the copy of the send's script. One other copy is tried, then the replacement.)
    let shown = !held.is_empty();
    if !shown {
        let own = w.rt.sent.borrow().iter().find(|t| t.id().to_string() == named).cloned();
        let of = |op: &TransactionOutpoint| b.tx.inputs.iter().position(|i| i.previous_outpoint == *op);
        let i = named_output(x).and_then(|op| of(&op)).or_else(|| own.as_ref().and_then(|t| t.inputs.iter().find_map(|i| of(&i.previous_outpoint)))).or_else(|| (0..b.tx.inputs.len()).find(|i| b.copy_at(*i).is_some())).ok_or(None)?;
        held.push((i, own));
    }
    // (What stays held: the input, the holder, its rate.)
    let mut left: Vec<(usize, String, Option<u64>)> = vec![];
    for (i, by) in held {
        let id = by.as_ref().map(|t| t.id().to_string()).unwrap_or_else(|| named.clone());
        let own = by.as_ref().is_some_and(|t| is_own(w, &t.id()));
        if b.copy_at(i).is_none() {
            // (An object. The loop's own transaction on it, or one that lands in time, is left to it.)
            let t = by.filter(|_| shown && !own && RACED.contains(&title)).ok_or(None)?;
            let rate = slow(w, node, &t, bound).ok_or(None)?;
            println!("{} is spent by a transaction waiting at the node ({}) that pays {rate} sompi a gram, less than what lands in time", b.input_labels[i], short(&id));
            left.push((i, id, Some(rate)));
            continue;
        }
        let at = b.tx.inputs[i].previous_outpoint;
        tried.insert(at);
        let label = b.input_labels[i].clone();
        if let Some(t) = by.as_ref().filter(|_| own) {
            let (op, value) = followed(w, t, &b.entries[i]).ok_or(None)?;
            println!("the copy of {label} is taken by the loop's own transaction {}: the {what} goes on the copy it wrote", short(&id));
            b.swap_copy(i, op, value, 0).map_err(|y| Some(y.to_string()))?;
            continue;
        }
        let free = if !shown && *blind { None } else { free_copy(w, node, lib, b, i, tried) };
        if let Some((op, value, daa)) = free {
            println!("the copy of {label} is taken by a transaction waiting at the node ({}): the {what} goes on another copy, {}:{}", short(&id), op.transaction_id, op.index);
            b.swap_copy(i, op, value, daa).map_err(|y| Some(y.to_string()))?;
            *blind |= !shown;
            continue;
        }
        let rate = by.as_ref().and_then(|t| rate_of(node, t));
        left.push((i, id, rate));
    }
    if left.is_empty() {
        return Ok(None);
    }
    let holders: BTreeSet<&String> = left.iter().map(|(_, id, _)| id).collect();
    if holders.len() > 1 {
        let said = format!("what the {what} spends is held by {} transactions waiting at the node ({}), and a node replaces one at a time", holders.len(), holders.iter().map(|h| short(h)).collect::<Vec<_>>().join(", "));
        // (One let go, and the send tried again: with one holder left it is that one's replacement.)
        let (i, id, rate) = left.iter().find(|(i, _, _)| script_at(b, *i, lib).is_some()).ok_or_else(|| Some(format!("{said}, and none of it is a script of the library, which the loop could take from its holder first: tried again in a round soon")))?;
        println!("{said}: the copy of {} is taken from its holder first and let go (decision 378 of docs/DESIGN-STAKE-CAP.md)", b.input_labels[*i]);
        let copy = script_at(b, *i, lib).ok_or(None)?;
        let_go(w, node, lib, b, &copy, id, *rate).map_err(|y| Some(format!("{said}; the first was not let go: {y}. Tried again in a round soon")))?;
        return Ok(None);
    }
    for (i, id, _) in &left {
        println!("the copy of {} is held by a transaction waiting at the node ({}): the {what} is sent as its replacement, at the node's estimate (review IR3-4); no wait inside the round", b.input_labels[*i], short(id));
    }
    Ok(Some(left.iter().filter_map(|(_, _, r)| r.map(|r| r + 1)).max().unwrap_or(0)))
}

/// The copy of a script of the library `lib` that input `i` of `b` spends.
fn script_at(b: &OBuilt, i: usize, lib: &[u8; 32]) -> Option<LibScript> {
    let (e, OPlan::Contract { which: OWhich::T(name), .. }) = (&b.entries[i], &b.plans[i]) else { return None };
    let ours = e.covenant_id.map(|c| c.as_bytes()) == Some(*lib) && tb::code_of(name).is_ok();
    (ours && b.copy_at(i).is_some()).then(|| LibScript { s: name, value: e.amount, id: e.covenant_id, op: b.tx.inputs[i].previous_outpoint, daa: e.block_daa_score })
}

/// The coin of the funder's that `sg` spent, where it is one alone.
pub(super) fn coin_of_sent(w: &Watch, sg: &OSigned) -> Option<KeyUtxo> {
    let spk = kpf_protocol::tx::p2pk_spk(&w.funder);
    let mut own = sg.tx.inputs.iter().zip(&sg.entries).filter(|(_, e)| e.script_public_key == spk);
    let (i, e) = own.next()?;
    own.next().is_none().then_some(KeyUtxo { outpoint: i.previous_outpoint, amount: e.amount, daa: e.block_daa_score, key: w.funder })
}

/// A copy of `KpfLibCopy` for a transaction that is to replace `holder` alone: one nothing waiting spends, or one `holder`
/// itself spends; else one let go first.
fn copier(w: &Watch, node: &mut N, lib: &[u8; 32], b: &mut OBuilt, holder: &str) -> R<LibScript> {
    const NAME: &str = "KpfLibCopy";
    let at = p2sh_address(tb::code_of(NAME).map_err(e)?, w.net);
    let n = node.as_mut().ok_or("no node")?;
    let all: Vec<LibScript> = n.utxos(std::slice::from_ref(&at))?.into_iter().filter(|u| u.covenant_id.map(|c| c.as_bytes()) == Some(*lib)).map(|u| LibScript { s: NAME, value: u.amount, id: u.covenant_id, op: u.op, daa: u.daa }).collect();
    let mut held = None;
    for c in all {
        match n.waiting_spender(&at, &c.op)? {
            None => return Ok(c),
            Some(t) if t.id().to_string() == holder => return Ok(c),
            Some(t) => held = Some((c, t)),
        }
    }
    let (c, t) = held.ok_or("no copy of KpfLibCopy is at the node")?;
    let rate = rate_of(node, &t);
    let_go(w, node, lib, b, &c, &t.id().to_string(), rate)?;
    Ok(c)
}

/// Decision 378: the copy `copy`, spent by the waiting transaction `holder` alone, taken from it and let go: a `library
/// copy` of it (one copy more) as `holder`'s replacement, a sompi a gram over it; then, at once, a payment of that one's
/// coin to the funder's own key as its replacement, at the node's fastest. What it costs is the payment's fee; should the
/// first get into a block before the second replaces it, a copy more stands in the library, for good, at what a copy
/// holds. Paid by coins of the funder's other than `b`'s where they do, else by `b`'s, `b` then going on their change.
fn let_go(w: &Watch, node: &mut N, lib: &[u8; 32], b: &mut OBuilt, copy: &LibScript, holder: &str, rate: Option<u64>) -> R<()> {
    let with = if copy.s == "KpfLibCopy" { copy.clone() } else { copier(w, node, lib, b, holder)? };
    let own: Vec<TransactionOutpoint> = b.tx.inputs.iter().map(|i| i.previous_outpoint).collect();
    // (What it asks: the copy more, the fees of both, and a change an output may hold.)
    let need = copy.value + COIN_SLACK.max(0) as u64 + kpf_protocol::thin::ORACLE_FEE as u64 + 50_000_000;
    let mut free: Vec<KeyUtxo> = coins(w, node)?;
    free.extend(w.rt.change.borrow().iter().cloned());
    free.retain(|c| !w.rt.spent.borrow().contains(&c.outpoint));
    free.sort_by_key(|c| (own.contains(&c.outpoint), std::cmp::Reverse(c.amount)));
    let mut funds: Vec<KeyUtxo> = vec![];
    for c in free {
        if funds.iter().map(|c| c.amount).sum::<u64>() < need && !funds.iter().any(|f| f.outpoint == c.outpoint) {
            funds.push(c);
        }
    }
    if funds.iter().map(|c| c.amount).sum::<u64>() < need {
        return Err(format!("it takes {} KAS in free coins of the funder's for a moment, which come back at once: give the funder more", fmt_kas(need as i128)));
    }
    let pay = Payer { funds: &funds, change_to: w.funder, rate: kpf_protocol::tx::MIN_FEE_RATE };
    let mut q = if copy.op == with.op { kpf_protocol::thin_build::lib_copy(lib, &with, copy, 1, pay) } else { tb::bilateral_lib_copy(lib, &with, copy, 1, pay) }.map_err(e)?;
    let mut sa = send_args(w);
    sa.set("replace", "");
    let fast = crate::fees::priced(&send_args(w), node.as_mut().ok_or("no node")?, Bound::Race)?;
    q.mode = kpf_protocol::tx::FeeMode::Priority;
    q.rate = rate.map_or(fast.rate, |r| r + 1).max(kpf_protocol::tx::MIN_FEE_RATE);
    let taken = q.sign(&w.keys).map_err(e)?;
    crate::fees::held_to_cap(&sa, &crate::fees::Priced { rate: q.rate, why: format!("over the {} that holds the copy", &holder[..holder.len().min(16)]) }, taken.fee)?;
    // (Both signed before either is sent, so that nothing but the node's answer is between them.)
    let coin = funds.iter().find(|c| !own.contains(&c.outpoint)).unwrap_or(&funds[0]).clone();
    let mut l = kpf_protocol::thin_build::kill(&coin, Payer { funds: std::slice::from_ref(&coin), change_to: w.funder, rate: q.rate }).map_err(e)?;
    l.mode = kpf_protocol::tx::FeeMode::Priority;
    l.rate = fast.rate.max(crate::ocmds::rate_paid(taken.fee, taken.mass.priority_mass) + 1);
    let back = l.sign(&w.keys).map_err(e)?;
    crate::fees::held_to_cap(&sa, &fast, back.fee)?;
    crate::ocmds::finish_signed(&sa, "a held copy taken from its holder", &taken, w.net, node, w.a.has("submit"))?;
    crate::ocmds::ledger_own(&taken.tx.id());
    let kept = match crate::ocmds::finish_signed(&sa, "and let go", &back, w.net, node, w.a.has("submit")) {
        Ok(()) => &back,
        // (It landed first, or the node took no replacement: what it wrote stands, or will.)
        Err(x) => {
            println!("the copy of {} was not let go ({x}): the transaction that took it, {}, stays: a copy more in the library, {} KAS", copy.s, taken.tx.id(), fmt_kas(copy.value as i128));
            &taken
        }
    };
    crate::ocmds::ledger_own(&kept.tx.id());
    sent_kept(w, kept, lib, &[]);
    // (`b` on the change of what spent its coin.)
    let gone: HashSet<TransactionOutpoint> = kept.tx.inputs.iter().map(|i| i.previous_outpoint).collect();
    if let Some(i) = b.tx.inputs.iter().position(|i| gone.contains(&i.previous_outpoint)) {
        let c = change_of(w, kept).into_iter().max_by_key(|c| c.amount).ok_or("no change")?;
        b.swap_coin(i, c.outpoint, c.amount).map_err(e)?;
    }
    println!("let go: the copy of {} at {}:{} is spent by nothing", copy.s, copy.op.transaction_id, copy.op.index);
    Ok(())
}

/// Whether the loop sent the transaction `id`, in this process or one before it.
fn is_own(w: &Watch, id: &TransactionId) -> bool {
    w.rt.sent.borrow().iter().any(|t| t.id() == *id) || w.rt.kept.borrow().iter().any(|k| k.id() == *id) || w.rt.mine.borrow().contains(id)
}

/// The copy of the entry `e` that the loop's own transaction `t`, or the last one chained on it, wrote.
fn followed(w: &Watch, t: &Transaction, e: &UtxoEntry) -> Option<(TransactionOutpoint, u64)> {
    let mut t = t.clone();
    for _ in 0..64 {
        let k = t.outputs.iter().position(|o| o.script_public_key == e.script_public_key && o.covenant.map(|c| c.covenant_id) == e.covenant_id)?;
        let op = TransactionOutpoint { transaction_id: t.id(), index: k as u32 };
        let next = w.rt.sent.borrow().iter().find(|x| x.inputs.iter().any(|i| i.previous_outpoint == op)).cloned();
        match next {
            Some(x) => t = x,
            None => return Some((op, t.outputs[k].value)),
        }
    }
    None
}

/// Another output of the script and id of the copy at input `i`, that no send of the loop's and nothing waiting spends:
/// of those the node lists, at random; where it lists none at all, a script's of the files of `--scripts DIR`.
fn free_copy(w: &Watch, node: &mut N, lib: &[u8; 32], b: &OBuilt, i: usize, tried: &HashSet<TransactionOutpoint>) -> Option<(TransactionOutpoint, u64, u64)> {
    let e = &b.entries[i];
    let at = kpf_protocol::network::spk_address(&e.script_public_key, w.net)?;
    let list: Vec<_> = node.as_mut()?.utxos(std::slice::from_ref(&at)).unwrap_or_default().into_iter().filter(|u| u.covenant_id == e.covenant_id).collect();
    if list.is_empty() {
        let OPlan::Contract { which: OWhich::T(name), .. } = &b.plans[i] else { return None };
        return other_copy(w, lib, name, node, &b.tx.inputs[i].previous_outpoint).filter(|c| !tried.contains(&c.op)).map(|c| (c.op, c.value, c.daa));
    }
    let taken = node.as_mut()?.waiting_spends(&[at]).unwrap_or_default();
    let free: Vec<_> = list.into_iter().filter(|u| !tried.contains(&u.op) && !w.rt.spent.borrow().contains(&u.op) && !taken.contains(&format!("{}:{}", u.op.transaction_id, u.op.index))).collect();
    let u = free.get(crate::node::pick(free.len().max(1)) % free.len().max(1))?;
    Some((u.op, u.amount, u.daa))
}

/// Sompi a gram of the mass a block counts that the waiting transaction `t` pays, rounded down, where the node says its
/// fee.
fn rate_of(node: &mut N, t: &Transaction) -> Option<u64> {
    let v = node.as_mut()?.t.call("getMempoolEntry", json!({ "transactionId": t.id().to_string(), "includeOrphanPool": false, "filterTransactionPool": false })).ok()?;
    let fee = v.pointer("/mempoolEntry/fee").or_else(|| v.pointer("/entry/fee")).and_then(Value::as_u64).filter(|f| *f > 0)?;
    let mass = kpf_protocol::tx::masses(t, &[]).fee_mass.max(t.storage_mass()).max(1);
    Some(fee / mass)
}

/// The rate of the waiting transaction `t` where it is less than what the node's estimate asks for landing by `bound`.
fn slow(w: &Watch, node: &mut N, t: &Transaction, bound: Bound) -> Option<u64> {
    let rate = rate_of(node, t)?;
    let need = crate::fees::priced(&send_args(w), node.as_mut()?, bound).ok()?.rate;
    (rate < need).then_some(rate)
}

/// Who a duty leaves the object of the file `f` to: `hold::waits_on`, but a stranger's transaction that pays less than what
/// lands by `bound`, which the send replaces.
pub(super) fn left_to(w: &Watch, node: &mut N, f: &crate::files::ObjFile, bound: Bound) -> Option<&'static str> {
    let who = hold::waits_on(w, node, f)?;
    let at = p2sh_address(&f.redeem, w.net);
    let by = node.as_mut().and_then(|n| n.waiting_spender(&at, &f.op).ok().flatten()).filter(|t| !is_own(w, &t.id()));
    match by.and_then(|t| slow(w, node, &t, bound)) {
        Some(_) => None,
        None => Some(who),
    }
}

/// `sg`, sent from `b`, kept to be raised while it waits.
fn keep(w: &Watch, node: &N, title: &str, b: &OBuilt, sg: &OSigned, bound: Option<Bound>, lib: &[u8; 32]) {
    if !RAISED.contains(&title) || !w.a.has("submit") || node.is_none() || w.a.has("fee-rate") {
        return;
    }
    let before = match bound {
        Some(Bound::Before(d) | Bound::Land(d) | Bound::LandFirst { before: d, .. }) => d,
        _ => return,
    };
    let Some(raise) = b.raise(sg) else { return };
    let view = if b.plans.iter().any(|p| matches!(p, OPlan::Contract { which: OWhich::T("KpfPriceCite"), .. })) { kpf_protocol::verify::chain_view() } else { vec![] };
    w.rt.kept.borrow_mut().push(Kept { title: title.to_string(), lib: *lib, raise, rate: crate::ocmds::rate_paid(sg.fee, sg.mass.priority_mass), before, view });
}

/// The loop's own sends kept, looked at as a round begins: one that waits at the node no more is let go (it landed, or
/// its duty builds it anew); an answer, a freeze or a price note that waits at less than the node's estimate asks for its
/// time is raised to it. What still waits is the loop's own in this round, of a loop started again too.
pub(super) fn raise_pass(w: &Watch, node: &mut N, unwaited: &HashSet<TransactionId>, now: i64, alarms: &mut Vec<String>, retry: &mut Vec<u64>) {
    *w.rt.mine.borrow_mut() = unwaited.clone();
    let all = std::mem::take(&mut *w.rt.kept.borrow_mut());
    for k in all {
        let id = k.id();
        let Some(n) = node.as_mut() else {
            w.rt.kept.borrow_mut().push(k);
            continue;
        };
        if k.title == "statement dispute" {
            if unwaited.contains(&id) {
                w.rt.kept.borrow_mut().push(k);
            } else {
                lose(w, &k);
            }
            continue;
        }
        match n.waiting(&id.to_string()) {
            // (Landed, what it spent is no more; else another transaction took its place, or the node dropped it.)
            Ok(false) => {
                lose(w, &k);
                continue;
            }
            Ok(true) => {
                if !w.rt.sent.borrow().iter().any(|t| t.id() == id) {
                    w.rt.spent.borrow_mut().extend(k.raise.tx.inputs.iter().map(|i| i.previous_outpoint));
                    w.rt.sent.borrow_mut().push(k.raise.tx.clone());
                }
                retry.push((now + RETRY_DAA) as u64);
                let need = crate::fees::priced(&send_args(w), n, Bound::Before(k.before));
                if need.as_ref().is_ok_and(|p| p.rate > k.rate) {
                    match raised(w, node, &k, &need.expect("a rate")) {
                        Ok(None) => println!("the loop's {} {id} waits at {} sompi a gram, the most --fee-max lets it pay", k.title, k.rate),
                        Ok(Some(next)) => {
                            println!("replaced: the loop's {} {id} waited at {} sompi a gram, less than the node's estimate asks for landing in time; sent again at {} as its replacement (decision 373 of docs/DESIGN-STAKE-CAP.md)", k.title, k.rate, next.rate);
                            w.rt.kept.borrow_mut().push(next);
                            continue;
                        }
                        Err(x) => alarms.push(format!("the loop's {} {id} waits at {} sompi a gram, less than the node's estimate asks for landing in time, and was not raised: {x}", k.title, k.rate)),
                    }
                }
            }
            Err(x) => alarms.push(format!("the node did not say whether it holds the loop's {} {id}: {x}", k.title)),
        }
        w.rt.kept.borrow_mut().push(k);
    }
}

/// `k` waits no more: what it paid, by the objects and copies it spent (`Runtime::lost`).
fn lose(w: &Watch, k: &Kept) {
    let mut lost = w.rt.lost.borrow_mut();
    for (i, _) in k.raise.tx.inputs.iter().zip(&k.raise.scripts).filter(|(_, (_, key))| key.is_none()) {
        lost.insert(i.previous_outpoint, k.rate);
    }
}

/// The loop's dispute `id`, kept, raised to the node's estimate for `bound`: what replaces it, and its rate.
pub(super) fn dispute_raised(w: &Watch, node: &mut N, id: &TransactionId, bound: Bound) -> R<(Transaction, u64)> {
    let k = w.rt.kept.borrow().iter().find(|k| k.id() == *id).cloned().ok_or("what it was signed from is not kept (sent by a tool before this one)")?;
    let p = crate::fees::priced(&send_args(w), node.as_mut().ok_or("no node")?, bound)?;
    let next = raised(w, node, &k, &p)?.ok_or("--fee-max lets it pay no more")?;
    let out = (next.raise.tx.clone(), next.rate);
    w.rt.mine.borrow_mut().insert(next.id());
    let mut all = w.rt.kept.borrow_mut();
    all.retain(|x| x.id() != *id);
    all.push(next);
    Ok(out)
}

/// `k` signed again at the rate `p` and sent as its own replacement, the folder's files of what it wrote made those of the
/// new transaction. Where `--fee-max` does not let it pay `p`, at the most it does; `None` where it pays that already.
fn raised(w: &Watch, node: &mut N, k: &Kept, p: &crate::fees::Priced) -> R<Option<Kept>> {
    let old = k.id();
    if !k.view.is_empty() {
        kpf_protocol::verify::set_chain_view(k.view.clone());
    }
    let mut sg = k.raise.at(p.rate, &w.keys).map_err(e)?;
    let mut sa = send_args(w);
    if let Some(q) = crate::fees::within_cap(&sa, p, sg.fee, sg.mass.priority_mass)? {
        if q.rate <= k.rate {
            return Ok(None);
        }
        sg = k.raise.at(q.rate, &w.keys).map_err(e)?;
    }
    crate::fees::held_to_cap(&sa, p, sg.fee)?;
    sa.set("replace", "");
    let files = renamed(w, &old, &sg.tx.id());
    crate::sending::plan(&sg.tx, &w.dir, files.iter().map(|(_, name, v)| (name.clone(), v.clone())).collect());
    crate::ocmds::finish_signed(&sa, &format!("{} (a replacement)", k.title), &sg, w.net, node, true)?;
    crate::ocmds::ledger_own(&sg.tx.id());
    for (was, name, _) in &files {
        if w.dir.join(name) != *was {
            let _ = std::fs::remove_file(was);
        }
    }
    forget(w, &[old]);
    sent_kept(w, &sg, &k.lib, &[]);
    Ok(Some(Kept { raise: Raise { tx: sg.tx.clone(), ..k.raise.clone() }, rate: crate::ocmds::rate_paid(sg.fee, sg.mass.priority_mass), ..k.clone() }))
}

/// The files of the folder that name an output of `old`, or the price note it wrote, as `new` writes them: the file as it
/// is, the name and the contents.
fn renamed(w: &Watch, old: &TransactionId, new: &TransactionId) -> Vec<(PathBuf, String, Value)> {
    let (old, new) = (old.to_string(), new.to_string());
    let Ok(rd) = std::fs::read_dir(&w.dir) else { return vec![] };
    let mut out = vec![];
    for p in rd.flatten().map(|f| f.path()).filter(|p| p.is_file() && p.extension().is_some_and(|x| x == "json")) {
        let (Ok(mut v), Some(name)) = (read_json(&p.display().to_string()), p.file_name().and_then(|n| n.to_str()).map(String::from)) else { continue };
        if v.pointer("/outpoint/txid").and_then(Value::as_str) == Some(&old) {
            v["outpoint"]["txid"] = json!(new);
        } else if v["kind"] == "price note" && v["txid"].as_str() == Some(&old) {
            v["txid"] = json!(new);
        } else {
            continue;
        }
        let name = name.strip_prefix(&old[..8]).map(|rest| format!("{}{rest}", &new[..8])).unwrap_or(name);
        out.push((p, name, v));
    }
    out
}
