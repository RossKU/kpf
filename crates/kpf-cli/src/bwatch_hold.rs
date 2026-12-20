//! The loop's duties of the hold (docs/DESIGN-STAKE-CAP.md 8, decision 208; "As built", decisions 227 to 235), on the
//! positions of either live form (183 bytes, or 249 with a side behind its reserve):
//!
//! - job freeze: a statement that stands again on a position the loop holds, stated by the other side and judged WRONG
//!   at the feed (beyond the tolerance and `--margin-bps`, where the feed's venues agree: the loop's judging), frozen
//!   at once with F of its bond back to the funder, before its stater may apply it; its committee and market marked
//!   "lie seen" (a file of the folder) for a day or until a charge of it is decided, so that the loop states no priced
//!   statement of its own there (its liquidations).
//! - job charge: every member whose signed price of a lie seen (read in the members' posts and the notes' attests,
//!   `posts_pass`) lies beyond the feed by more than the tolerance, charged once (the committee followed on chain), each
//!   charge contested at once with a judge stake of `--judge-stake FILE` aged and at least the member's stake.
//! - job decide: a contested charge of the loop's decided at its round's end, and a decided one settled (the slash of
//!   a committee that writes the record of an emptied member writes it into the folder), a charge of the loop's nobody
//!   contested settled lapsed once its window passed; each a minute after the charge's landing (decisions 237, 245).
//! - job void: a frozen statement voided beside a record of the folder of a leg's committee and market whose window
//!   holds its time; job thaw: a frozen statement thawed `W_MAX` after its freeze (its landing read at the node where
//!   its file says none: decision 236).
//!
//! A send of the committee family the node refuses as spending what a send of the loop's own spends, waiting a minute
//! or more, goes as that one's replacement (decision 238, `sent_c`).

use super::*;
use kpf_protocol::committee::{Charge, Committee, CHARGE_CONTESTED, CHARGE_PENDING, CHARGE_LAPSED, CHARGE_REFUTED, CHARGE_UPHELD, NO_HOLD, NO_LATER};
use kpf_protocol::committee_build::{self as cb, CObj, Staked};
use kpf_protocol::hold::W_MAX;
use kpf_protocol::judge::Js;
use kpf_protocol::oracle_build::OObj;

/// How long a lie seen holds the loop's priced statements on its market: a day, or until a charge of it is decided.
pub(super) const LIE_DAA: i64 = 864_000;

/// A lie seen (a file of the folder, `lie-seen-*.json`): the committee, the market, the time of the lie, the tolerance
/// and until when.
#[derive(Clone, Debug)]
pub(super) struct Lie {
    pub committee: [u8; 32],
    pub market: [u8; 32],
    pub t0: i64,
    pub g_bps: i64,
    pub until: i64,
}

fn lie_path(w: &Watch, committee: &[u8; 32], market: &[u8; 32], t0: i64) -> PathBuf {
    w.dir.join(format!("lie-seen-{}-{}-{t0}.json", &to_hex(committee)[..8], &to_hex(market)[..8]))
}

/// The lies seen of the folder that still hold at `now`.
pub(super) fn lies(w: &Watch, now: i64) -> Vec<Lie> {
    let Ok(rd) = std::fs::read_dir(&w.dir) else { return vec![] };
    rd.flatten()
        .filter(|x| x.file_name().to_str().is_some_and(|n| n.starts_with("lie-seen-") && n.ends_with(".json")))
        .filter_map(|x| read_json(&x.path().display().to_string()).ok())
        .filter_map(|v| {
            let h = |k: &str| v.get(k).and_then(Value::as_str).and_then(|s| kpf_protocol::error::hex32(s).ok());
            let i = |k: &str| v.get(k).and_then(Value::as_i64);
            Some(Lie { committee: h("committee")?, market: h("market")?, t0: i("t0")?, g_bps: i("gBps")?, until: i("until")? })
        })
        .filter(|l| now < l.until)
        .collect()
}

/// Why the loop states no priced statement of its own on a position of `legs` (a lie seen of one of their committees
/// and markets: decision 208 as reviewed, R11), or `None`.
pub(super) fn lie_seen(w: &Watch, legs: &[kpf_protocol::cross::XLeg], now: i64) -> Option<String> {
    lies(w, now).into_iter().find(|l| legs.iter().any(|g| g.committee == l.committee && g.market == l.market)).map(|l| format!("a lie of the committee {} on the market {} was seen at DAA {} (a statement that stood again on it, beyond the feed): the loop states no priced statement there until DAA {} or a charge of it is decided (decision 208 of docs/DESIGN-STAKE-CAP.md)", &to_hex(&l.committee)[..16], &to_hex(&l.market)[..16], l.t0, l.until))
}

fn mark_lie(w: &Watch, leg: &kpf_protocol::cross::XLeg, t0: i64, g_bps: i64, now: i64, why: &str) {
    let p = lie_path(w, &leg.committee, &leg.market, t0);
    if p.exists() {
        return;
    }
    let _ = write_json(&p, &json!({ "kind": "lie seen", "committee": to_hex(&leg.committee), "market": to_hex(&leg.market), "t0": t0, "gBps": g_bps, "until": now + LIE_DAA, "why": why }));
    println!("LIE SEEN: the committee {} on the market {} at DAA {t0}: {why}; the loop states no priced statement there for a day or until a charge of it is decided", &to_hex(&leg.committee)[..16], &to_hex(&leg.market)[..16]);
}

/// A lie decided (a charge of it settled): its mark ends.
fn unmark_lie(w: &Watch, committee: &[u8; 32], market: &[u8; 32], t0: i64) {
    let _ = std::fs::remove_file(lie_path(w, committee, market, t0));
}

/// The (time, leg) of each lie seen: the members' posts and the notes' attests of its time are read by `posts_pass`.
pub(super) fn lie_points(w: &Watch, now: i64) -> Vec<(i64, kpf_protocol::cross::XLeg)> {
    lies(w, now).into_iter().map(|l| (l.t0, kpf_protocol::cross::XLeg { market: l.market, committee: l.committee, ..kpf_protocol::cross::XLeg::none() })).collect()
}

/// The statement of an entry that stands again on a position of either form: the position's legs and keys, the
/// statement, its words, and whether the loop judges it WRONG (with why).
fn stood_wrong(w: &Watch, obj: &BilateralObj) -> Option<(Bilateral, Statement, String)> {
    let (x, st, said) = match obj {
        BilateralObj::Statement { on, st, said } => (on.clone(), *st, said),
        BilateralObj::Either(EitherObj::Statement { on, st, said, .. }) => (on.x.clone(), *st, said),
        _ => return None,
    };
    if !st.stands_again() {
        return None;
    }
    let tk = PosWithdraw::read(said)?;
    let verdict = match obj {
        BilateralObj::Statement { on, .. } => judged(w, on, &st, &tk).ok()?,
        BilateralObj::Either(EitherObj::Statement { on, .. }) => either::judged(w, on, &st, &tk).ok()?,
        _ => None,
    };
    verdict.map(|(pt, why)| (x, st, format!("{why} (point {pt})")))
}

/// The duties of the hold, each round.
#[allow(clippy::too_many_arguments)]
pub(super) fn duties(w: &Watch, node: &mut N, pool: &mut Vec<KeyUtxo>, all: &[Entry], now: i64, alarms: &mut Vec<String>, unfinished: &mut Vec<String>, retry: &mut Vec<u64>) {
    if w.jobs.contains(&"freeze") {
        freezes(w, node, pool, all, now, alarms, unfinished);
    }
    if w.jobs.contains(&"void") || w.jobs.contains(&"thaw") {
        voids_and_thaws(w, node, pool, all, now, alarms, unfinished, retry);
    }
    // (Decision 249 of docs/DESIGN-STAKE-CAP.md, live run 57: the folder's charges and stakes listed at the node once a
    // round, in one request, where each file was asked alone, twice a round.)
    if w.jobs.contains(&"charge") || w.jobs.contains(&"decide") {
        let objs = cobjs(w, node);
        if w.jobs.contains(&"charge") {
            contests(w, node, pool, &objs, now, alarms, retry);
        }
        if w.jobs.contains(&"decide") {
            decides(w, node, pool, &objs, now, alarms, retry);
        }
    }
}

/// The files `files` (with what each holds) as the node lists them, in one request of all their addresses (decision
/// 249): each listed has its value, landing and covenant id read from the node into its facts, as `cmds::at_node` reads
/// one; one the node does not list, or all where the request fails, left out. Without a node, every file as it is.
fn listed<T>(w: &Watch, node: &mut N, files: Vec<(String, crate::files::ObjFile, T)>) -> Vec<(String, crate::files::ObjFile, T)> {
    let Some(n) = node.as_mut() else { return files };
    if files.is_empty() {
        return files;
    }
    let mut addrs: Vec<String> = files.iter().map(|(_, f, _)| p2sh_address(&f.redeem, w.net)).collect();
    addrs.sort();
    addrs.dedup();
    let Ok(list) = n.utxos(&addrs) else { return vec![] };
    files
        .into_iter()
        .filter_map(|(p, mut f, o)| {
            let u = list.iter().find(|u| u.op == f.op)?;
            f.amount = u.amount;
            f.daa = Some(u.daa);
            f.covenant_id = u.covenant_id.unwrap_or_default();
            Some((p, f, o))
        })
        .collect()
}

fn freezes(w: &Watch, node: &mut N, pool: &mut Vec<KeyUtxo>, all: &[Entry], now: i64, alarms: &mut Vec<String>, unfinished: &mut Vec<String>) {
    for en in all {
        let Some((x, st, why)) = stood_wrong(w, &en.l.obj) else { continue };
        // (The other side's: the loop's own keys' statements are not frozen by it; a position the loop holds.)
        if w.me.contains(&st.stater_key) || loop_key(w, &st.stater_key) || !(w.me.contains(&x.a_key) || w.me.contains(&x.b_key)) {
            continue;
        }
        let Some(landed) = en.l.f.daa else { continue };
        let from = st.applies_from(landed as i64);
        if now >= from {
            alarms.push(format!("a statement that stands again on your position ({}) is judged WRONG ({why}) and may be applied from DAA {from}: too late to freeze it before its stater may apply it", en.path));
            continue;
        }
        for leg in x.legs.iter() {
            mark_lie(w, leg, st.t0, x.t.g_bps, now, &why);
        }
        let lib = en.l.lib;
        let r = (|| -> R<()> {
            let s = script(w, &lib, "KpfStmtHold", node).map_err(|x| format!("{x} (a library of 90 names or fewer holds no hold: decision 225)"))?;
            let coin = coin_for(w, pool, st.bond + 2 * kpf_protocol::thin::ORACLE_FEE)?;
            let (b, made) = crate::hold_cmds::freeze_built(&en.l, &s, w.funder, st.bond, landed, payer(w, &coin))?;
            println!("freeze: {} stood again WRONG ({why}): frozen with F {} KAS back to the funder before its stater may apply it (DAA {from}); a record of an emptied member voids it, else it thaws in thirty days", en.path, fmt_kas(st.bond as i128));
            send(w, node, "statement freeze", b, Some(Bound::Before(from)), &lib, &[Made2::Obj(0, made, None), Made2::Script(1, "KpfStmtHold")]).map(|_| ())
        })();
        if let Err(x) = r {
            alarms.push(format!("the freeze of {} was not sent: {x}; its stater may apply it from DAA {from}", en.path));
            unfinished.push(format!("the freeze of {}", en.path));
        }
    }
}

/// The folder's records that stand: at the node, each still unspent (a void writes it again), else every one.
fn records(w: &Watch, node: &mut N) -> Vec<(String, OLive<kpf_protocol::hold::Struck>)> {
    let mut v = crate::hold_cmds::records_in(&w.dir);
    if let Some(dir) = w.a.get("sync-dir") {
        v.extend(crate::hold_cmds::records_in(Path::new(dir)));
    }
    if node.is_none() {
        return v;
    }
    // (Decision 249: one request a round for every record file.)
    let files: Vec<(String, crate::files::ObjFile, OLive<kpf_protocol::hold::Struck>)> = v.into_iter().filter_map(|(p, r)| Some((p.clone(), crate::files::ObjFile::load(&p).ok()?, r))).collect();
    listed(w, node, files)
        .into_iter()
        .map(|(p, f, mut r)| {
            r.daa = f.daa.unwrap_or(r.daa);
            (p, r)
        })
        .collect()
}

#[allow(clippy::too_many_arguments)]
fn voids_and_thaws(w: &Watch, node: &mut N, pool: &mut Vec<KeyUtxo>, all: &[Entry], now: i64, alarms: &mut Vec<String>, unfinished: &mut Vec<String>, retry: &mut Vec<u64>) {
    let frozen: Vec<&Entry> = all.iter().filter(|en| matches!(en.l.obj, BilateralObj::Frozen { .. })).collect();
    if frozen.is_empty() {
        return;
    }
    let recs = records(w, node);
    for en in frozen {
        let Some(fr) = en.l.obj.frozen() else { continue };
        // (Decision 236 of docs/DESIGN-STAKE-CAP.md, live run 56: the loop's own freeze is written at its send, of no
        // landing; it was passed over without a word every round. Its landing is read at the node and written.)
        let Some(landed) = en.l.f.daa.or_else(|| landed_at_node(w, node, &en.path)) else {
            println!("the frozen statement {} says no landing and the node does not list it (its freeze waits to land, or it was spent): neither voided nor thawed this round", en.path);
            continue;
        };
        let lib = en.l.lib;
        if w.jobs.contains(&"void") {
            if let Some((rp, rec, shown)) = crate::hold_cmds::record_for(&en.l.obj, &recs) {
                let r = (|| -> R<()> {
                    let s = script(w, &lib, "KpfStmtHold", node)?;
                    let coin = coin_of(w, pool)?;
                    let (b, made) = crate::hold_cmds::void_built(&en.l, &s, rec, &shown, landed, payer(w, &coin))?;
                    println!("void: {} beside the record {rp} (the market {}, DAA {} to {}): the position back, the stater's bond to the stater, the kept bond to the side the statement was against, F back", en.path, &to_hex(&rec.s.market)[..16], rec.s.first, rec.s.end);
                    send(w, node, "statement void-struck", b, None, &lib, &[Made2::Obj(0, made, None), Made2::Script(1, "KpfStmtHold")]).map(|_| ())
                })();
                if let Err(x) = r {
                    alarms.push(format!("the void of {} beside the record {rp} was not sent: {x}", en.path));
                    unfinished.push(format!("the void of {}", en.path));
                }
                continue;
            }
        }
        let from = fr.thaws_from(landed as i64);
        if w.jobs.contains(&"thaw") {
            if now < from {
                retry.push(from as u64);
                continue;
            }
            let r = (|| -> R<()> {
                let s = script(w, &lib, "KpfStmtHold", node)?;
                let coin = coin_of(w, pool)?;
                let (b, made) = crate::hold_cmds::thaw_built(&en.l, &s, landed, payer(w, &coin))?;
                println!("thaw: {} waited {W_MAX} DAA with no record: it stands again as it stood, F {} KAS to its stater", en.path, fmt_kas(fr.f as i128));
                send(w, node, "statement thaw", b, None, &lib, &[Made2::Obj(0, made, None), Made2::Script(1, "KpfStmtHold")]).map(|_| ())
            })();
            if let Err(x) = r {
                alarms.push(format!("the thaw of {} was not sent: {x}", en.path));
                unfinished.push(format!("the thaw of {}", en.path));
            }
        }
    }
}

/// The landing of the object of the file `path` as the node lists it, written into the file; `None` where there is no
/// node or it does not list the object.
fn landed_at_node(w: &Watch, node: &mut N, path: &str) -> Option<u64> {
    let n = node.as_mut()?;
    let mut f = crate::files::ObjFile::load(path).ok()?;
    if !crate::cmds::at_node(n, &mut f, w.net).ok()? {
        return None;
    }
    let mut v = read_json(path).ok()?;
    v["daa"] = json!(f.daa);
    let _ = write_json(Path::new(path), &v);
    f.daa
}

/// How deep the landing of an object a transaction of the committee family binds must be before the loop sends it
/// (decision 237 of docs/DESIGN-STAKE-CAP.md): a minute. The landing a node lists is the DAA score of the chain block that
/// accepted the transaction, which a reorganization of the chain's tip may move (live run 56: the loop's settle bound the
/// decided charge's landing one DAA late, the node took it, and no block took it).
pub(super) const LANDED_DEPTH: i64 = 600;

/// How long a transaction of the committee family the loop sent may wait at the node, holding what a send of the loop
/// spends, before that send replaces it (decision 238): a minute.
pub(super) const REPLACE_DAA: i64 = 600;

/// The folder of the loop's own sends of the committee family (decision 238): one file a transaction, its id, the DAA it
/// was sent at, the rate it paid of the mass a block counts, the funder's coins it spent and the objects it spent.
const CSENT: &str = "csent";

/// A send of the loop's own of the committee family, as kept in `CSENT`.
struct OwnC {
    at: i64,
    paid: u64,
    coins: Vec<KeyUtxo>,
    objects: Vec<TransactionOutpoint>,
}

/// The loop's own send of the committee family `id`, where it is one.
fn own_c(w: &Watch, id: &str) -> Option<OwnC> {
    let v = read_json(&w.dir.join(CSENT).join(format!("{id}.json")).display().to_string()).ok()?;
    let coins = v.get("coins").and_then(Value::as_array).into_iter().flatten().filter_map(|c| Some(KeyUtxo { outpoint: crate::files::outpoint_from(c.get("outpoint")?).ok()?, amount: c.get("amount")?.as_u64()?, daa: c.get("daa")?.as_u64()?, key: w.funder })).collect();
    let objects = v.get("objects").and_then(Value::as_array).into_iter().flatten().filter_map(|o| crate::files::outpoint_from(o).ok()).collect();
    Some(OwnC { at: v.get("daa")?.as_i64()?, paid: v.get("rate")?.as_u64()?, coins, objects })
}

/// A send of the committee family kept as the loop's own (with a node and `--submit`).
fn kept_c(w: &Watch, node: &N, sg: &OSigned, now: i64) {
    if node.is_none() || !w.a.has("submit") {
        return;
    }
    let spk = kpf_protocol::tx::p2pk_spk(&w.funder);
    let coins: Vec<Value> = sg.tx.inputs.iter().zip(&sg.entries).filter(|(_, en)| en.script_public_key == spk).map(|(i, en)| json!({ "outpoint": crate::files::outpoint_json(&i.previous_outpoint), "amount": en.amount, "daa": en.block_daa_score })).collect();
    let objects: Vec<Value> = sg.tx.inputs.iter().zip(&sg.entries).filter(|(_, en)| en.script_public_key != spk).map(|(i, _)| crate::files::outpoint_json(&i.previous_outpoint)).collect();
    let d = w.dir.join(CSENT);
    let _ = std::fs::create_dir_all(&d);
    let _ = write_json(&d.join(format!("{}.json", sg.tx.id())), &json!({ "txid": sg.tx.id().to_string(), "daa": now, "rate": crate::ocmds::rate_paid(sg.fee, sg.mass.priority_mass), "coins": coins, "objects": objects }));
}

/// `b`, its inputs that spend outputs of the transaction `id` it replaces (its change: the round's sends go on the change
/// of the one before) taken instead from the funder's coins that transaction spent, which its replacement frees. Refused
/// where such an input is no coin of the funder's.
fn off_replaced(mut b: OBuilt, id: &str, coins: &[KeyUtxo]) -> R<OBuilt> {
    let mut free: Vec<KeyUtxo> = coins.iter().filter(|c| !b.tx.inputs.iter().any(|i| i.previous_outpoint == c.outpoint)).cloned().collect();
    for k in 0..b.tx.inputs.len() {
        if b.tx.inputs[k].previous_outpoint.transaction_id.to_string() != id {
            continue;
        }
        let c = free.pop().ok_or("it spends an output of the transaction it replaces, and that one spent no other coin of the funder's")?;
        let kpf_protocol::oracle_build::OPlan::Key { key } = &mut b.plans[k] else { return Err("it spends an output of the transaction it replaces that is no coin of the funder's".into()) };
        *key = c.key;
        b.tx.inputs[k].previous_outpoint = c.outpoint;
        b.entries[k] = c.entry();
    }
    Ok(b)
}

/// A transaction of the committee family signed and sent as `forfeit_pass` sends one; the coins it spent and made kept.
/// Where the node refuses it because a transaction of the loop's own sent `REPLACE_DAA` before, still waiting, spends
/// what it spends (live run 56: the loop's settle bound to a landing that moved, which no block took), and it is the
/// same act built again (`again`: not a charge, whose id its first coin authors; and every object that one spent spent
/// by it too, so that the settle of another charge of the same committee replaces nothing), it is sent as that one's
/// replacement (the node's `submitTransactionReplacement`), at twice that one's rate and one more, held to
/// `--fee-max`, on the funder's coins that one spent where it went on that one's change (decision 238).
#[allow(clippy::too_many_arguments)]
fn sent_c(w: &Watch, node: &mut N, title: &str, b: &OBuilt, now: i64, retry: &mut Vec<u64>, again: bool) -> R<OSigned> {
    let sg = b.sign(&w.keys).map_err(e)?;
    let sg = match crate::ocmds::finish_signed(&send_args(w), title, &sg, w.net, node, w.a.has("submit")) {
        Ok(()) => sg,
        Err(x) => {
            let Some(id) = crate::node::spender_named(&x) else { return Err(x) };
            let Some(OwnC { at, paid, coins, objects }) = own_c(w, &id) else {
                return Err(format!("{x}: the transaction {} that spends it is not one of this loop's sends (`charge settle --replace --fee-rate N` replaces a waiting one by hand)", &id[..16]));
            };
            if !again || !objects.iter().all(|o| b.tx.inputs.iter().any(|i| i.previous_outpoint == *o)) {
                return Err(format!("{x}: the loop's own transaction {} sent at DAA {at} spends it, waiting at the node, and this one is not the same act built again: it is sent once that one has landed or left the node", &id[..16]));
            }
            if now < at + REPLACE_DAA {
                retry.push((at + REPLACE_DAA) as u64);
                return Err(format!("{x}: the loop's own transaction {} sent at DAA {at} spends it, waiting at the node: it is replaced from DAA {} where it has not landed (decision 238 of docs/DESIGN-STAKE-CAP.md)", &id[..16], at + REPLACE_DAA));
            }
            let mut b2 = off_replaced(b.clone(), &id, &coins).map_err(|y| format!("{x}: not sent as the replacement of the loop's own transaction {}: {y}", &id[..16]))?;
            b2.rate = b2.rate.max(paid.saturating_mul(2) + 1);
            b2.mode = kpf_protocol::tx::FeeMode::Priority;
            let sg2 = b2.sign(&w.keys).map_err(e)?;
            let sa = {
                let mut sa = send_args(w);
                sa.set("replace", "");
                sa
            };
            let p = crate::fees::Priced { rate: b2.rate, why: format!("the replacement of the loop's own transaction {}, waiting since DAA {at}: {} sompi a gram, twice its {paid} and one more", &id[..16], b2.rate) };
            crate::fees::held_to_cap(&sa, &p, sg2.fee)?;
            println!("replaced: the loop's own transaction {} sent at DAA {at} still waits at the node and holds what this one spends; this one is sent as its replacement, {} sompi a gram (decision 238)", &id[..16], b2.rate);
            crate::ocmds::finish_signed(&sa, &format!("{title} (a replacement)"), &sg2, w.net, node, w.a.has("submit"))?;
            // (The change of the one replaced is no more.)
            w.rt.change.borrow_mut().retain(|c| c.outpoint.transaction_id.to_string() != id);
            sg2
        }
    };
    kept_c(w, node, &sg, now);
    w.rt.spent.borrow_mut().extend(sg.tx.inputs.iter().map(|i| i.previous_outpoint));
    w.rt.change.borrow_mut().extend(change_of(w, &sg));
    Ok(sg)
}

fn marker(w: &Watch, name: String) -> PathBuf {
    w.dir.join(name)
}

/// Job charge (with `posts_pass`): every member's signed price of a lie seen of `committee` (`records`: its posts and
/// the notes' attests read this round) that lies beyond the feed by more than the tolerance, charged once, the
/// charge's bond the funder's and its author the funder (a refuted charge pays it the bond and a tenth). The
/// committee is the one followed on chain.
#[allow(clippy::too_many_arguments)]
pub(super) fn charge_pass(w: &Watch, node: &mut N, pool: &mut Vec<KeyUtxo>, committee: &[u8; 32], records: &[kpf_protocol::post::Record], now: i64, alarms: &mut Vec<String>, followed: Option<&OLive<Committee>>) {
    if !w.jobs.contains(&"charge") {
        return;
    }
    for l in lies(w, now).into_iter().filter(|l| l.committee == *committee) {
        let Some(feed) = lines(w, &l.market, i64::MAX, l.t0) else {
            alarms.push(format!("a lie seen on the market {} at DAA {}: no reading of that time in the feed log, so no member is charged", &to_hex(&l.market)[..16], l.t0));
            continue;
        };
        for r in records.iter().filter(|r| r.market == l.market && r.sp.t0 == l.t0) {
            let off = feed.iter().all(|f| *f > 0 && ((r.sp.price - f).abs() as i128) * 10_000 > (l.g_bps + w.margin_bps) as i128 * *f as i128);
            if !off {
                continue;
            }
            let mark = marker(w, format!("charge-{}-{}.sent", &to_hex(&r.sp.key)[..8], l.t0));
            if mark.exists() {
                continue;
            }
            let Some(c) = followed else {
                alarms.push(format!("the member {} signed {} KAS of the market {} at DAA {}, beyond the feed: it is not charged, the committee is not followed (give --committee FILE)", &to_hex(&r.sp.key)[..16], fmt_kas(r.sp.price as i128), &to_hex(&l.market)[..16], l.t0));
                continue;
            };
            let Some(i) = c.s.members.iter().position(|m| m.taken() && m.key == r.sp.key) else {
                alarms.push(format!("the key {} signed a lie of DAA {} and holds no member now: charge its exit by hand (`charge create --exit FILE --signed-price FILE`)", &to_hex(&r.sp.key)[..16], l.t0));
                continue;
            };
            let res = (|| -> R<()> {
                let coin = coin_for(w, pool, c.s.p.charge.bond + KAS_MARGIN)?;
                let (b, ch, cid) = cb::charge(&Staked::Member(c, i), &l.market, &r.sp, w.funder, &[coin], &w.funder, crate::ocmds::rate(&w.a)?).map_err(e)?;
                println!("charge: member {i} ({}) signed {} KAS of the market {} at DAA {}, beyond the feed: charged with a bond of {} KAS (the charge {}); contested at once with a judge stake of --judge-stake", &to_hex(&r.sp.key)[..16], fmt_kas(r.sp.price as i128), &to_hex(&l.market)[..16], l.t0, fmt_kas(ch.p.bond as i128), &to_hex(&cid.as_bytes())[..16]);
                sent_c(w, node, "charge create (the loop's job charge)", &b, now, &mut vec![], false)?;
                let _ = std::fs::write(&mark, format!("{}\n", to_hex(&cid.as_bytes())));
                Ok(())
            })();
            if let Err(x) = res {
                alarms.push(format!("the charge of the member {} (a lie of DAA {}) was not sent: {x}", &to_hex(&r.sp.key)[..16], l.t0));
            }
        }
    }
}

/// What a transaction of the committee family needs beyond its bond: its fee, at the most.
const KAS_MARGIN: i64 = 100_000_000;

/// The folder's charges and judge stakes, live (at the node where there is one, all in one request: decision 249):
/// their files.
fn cobjs(w: &Watch, node: &mut N) -> Vec<(String, crate::files::ObjFile, OObj)> {
    let Ok(rd) = std::fs::read_dir(&w.dir) else { return vec![] };
    let mut v = vec![];
    for p in rd.flatten().map(|x| x.path().display().to_string()).filter(|p| p.ends_with("-charge.json") || p.ends_with("-stake.json")) {
        let Ok(f) = crate::files::ObjFile::load(&p) else { continue };
        if let Ok(o) = OObj::decode(&f.redeem) {
            v.push((p, f, o));
        }
    }
    listed(w, node, v)
}

fn live_c<T>(f: &crate::files::ObjFile, s: T) -> OLive<T> {
    OLive { s, value: f.amount, id: (f.covenant_id != kaspa_consensus_core::Hash::default()).then_some(f.covenant_id), op: f.op, daa: f.daa.unwrap_or(0) }
}

/// Job charge: each pending charge of the loop's (its author the funder) contested once with a judge stake of
/// `--judge-stake FILE` that is free, of the charge's judge block, aged before the charge and at least the member's stake.
#[allow(clippy::too_many_arguments)]
fn contests(w: &Watch, node: &mut N, pool: &mut Vec<KeyUtxo>, objs: &[(String, crate::files::ObjFile, OObj)], now: i64, alarms: &mut Vec<String>, retry: &mut Vec<u64>) {
    for (p, f, o) in objs {
        let OObj::C(CObj::Charge(ch)) = o else { continue };
        if ch.status != CHARGE_PENDING || ch.pay_key != w.funder {
            continue;
        }
        let mark = marker(w, format!("contest-{}.sent", &to_hex(&f.covenant_id.as_bytes())[..8]));
        if mark.exists() || f.daa.is_none() {
            continue;
        }
        let ch = live_c(f, *ch);
        // (Its window passed: the job decide settles it, lapsed.)
        if now >= ch.daa as i64 + ch.s.p.daa {
            continue;
        }
        // (Decision 237: a contest binds the charge's landing; it waits until that is `LANDED_DEPTH` deep, where its
        // window leaves room.)
        let deep = ch.daa as i64 + LANDED_DEPTH;
        if now < deep && now + LANDED_DEPTH < ch.daa as i64 + ch.s.p.daa {
            retry.push(deep as u64);
            continue;
        }
        let mut stake = None;
        for sp in w.a.all("judge-stake") {
            let used = marker(w, format!("judge-stake-used-{}.sent", Path::new(&sp).file_name().and_then(|n| n.to_str()).unwrap_or("stake")));
            if used.exists() {
                continue;
            }
            let Ok(s) = crate::ocmds::stake_at(&sp, node, w.net) else { continue };
            if s.s.m == ch.s.p.judge && s.s.status == kpf_protocol::judge::STATUS_FREE && s.daa as i64 + ch.s.p.judge.p.age <= ch.daa as i64 && s.value as i64 >= ch.s.at_stake {
                stake = Some((s, used));
                break;
            }
        }
        let Some((opener, used)) = stake else {
            alarms.push(format!("the charge {p} is not contested: no --judge-stake FILE is free, of its judge block, aged {} DAA before it and at least the member's stake {} KAS; it lapses uncontested at DAA {}, its bond burned", ch.s.p.judge.p.age, fmt_kas(ch.s.at_stake as i128), ch.daa as i64 + ch.s.p.daa));
            continue;
        };
        let r = (|| -> R<()> {
            let coin = coin_for(w, pool, KAS_MARGIN)?;
            let (b, _, _) = cb::charge_contest(&ch, &opener, 50_000_000, &[coin], &w.funder, crate::ocmds::rate(&w.a)?).map_err(e)?;
            println!("contest: the charge {p} contested with the judge stake of {} KAS on NO (the signed price is false); its verdict a round after ({} DAA) where nobody retakes it", fmt_kas(opener.value as i128), ch.s.p.judge.p.round);
            sent_c(w, node, "charge contest (the loop's job charge)", &b, now, retry, true)?;
            let _ = std::fs::write(&mark, "contested\n");
            let _ = std::fs::write(&used, format!("{}\n", to_hex(&f.covenant_id.as_bytes())));
            Ok(())
        })();
        if let Err(x) = r {
            alarms.push(format!("the contest of {p} was not sent: {x}"));
        }
    }
}

/// Job decide: each contested charge of the loop's decided once its dispute's round has closed; each decided one
/// settled against the member of the committee followed on chain (the record written where its slash empties it), once
/// its landing is `LANDED_DEPTH` deep (decision 237); and each charge of the loop's that nobody contested settled once
/// its window has passed, lapsed (decision 245: its bond burned, the member's hold for it ended).
#[allow(clippy::too_many_arguments)]
fn decides(w: &Watch, node: &mut N, pool: &mut Vec<KeyUtxo>, objs: &[(String, crate::files::ObjFile, OObj)], now: i64, alarms: &mut Vec<String>, retry: &mut Vec<u64>) {
    for (p, f, o) in objs {
        let OObj::C(CObj::Charge(ch)) = o else { continue };
        if ch.pay_key != w.funder || f.daa.is_none() {
            continue;
        }
        let chl = live_c(f, *ch);
        if ch.status == CHARGE_CONTESTED {
            let Some((dp, df, ds)) = objs.iter().find_map(|(dp, df, o)| match o {
                OObj::Stake(s) if s.status == kpf_protocol::judge::STATUS_DISPUTE && df.covenant_id == f.covenant_id => Some((dp, df, s.clone())),
                _ => None,
            }) else { continue };
            let dispute: OLive<Js> = live_c(df, ds);
            let at = kpf_protocol::oracle_build::resolve_from(&dispute) as i64;
            if now < at {
                retry.push(at as u64);
                continue;
            }
            let r = (|| -> R<()> {
                let coin = coin_for(w, pool, KAS_MARGIN)?;
                let (b, c2, _) = cb::charge_decide(&dispute, &chl, &[coin], &w.funder, crate::ocmds::rate(&w.a)?).map_err(e)?;
                println!("decide: the charge {p} after its round ({dp}): {}", match c2.status { CHARGE_REFUTED => "refuted (NO led): the member is slashed at its settle", CHARGE_UPHELD => "upheld (YES led): the hold ends, the bond to the charged key", _ => "lapsed" });
                sent_c(w, node, "charge decide (the loop's job decide)", &b, now, retry, true).map(|_| ())
            })();
            if let Err(x) = r {
                alarms.push(format!("the verdict of {p} was not delivered: {x}"));
            }
            continue;
        }
        // (Decision 245, live run 56: two of the loop's three charges stayed uncontested, one judge stake, and held their
        // members until someone settled them; nobody did.)
        let lapsed = ch.status == CHARGE_PENDING && now >= chl.daa as i64 + ch.p.daa;
        if !lapsed && ![CHARGE_REFUTED, CHARGE_UPHELD, CHARGE_LAPSED].contains(&ch.status) {
            if ch.status == CHARGE_PENDING {
                retry.push((chl.daa as i64 + ch.p.daa).max(0) as u64);
            }
            continue;
        }
        // (Decision 237, live run 56: the slash binds the decided charge's landing, which the node's listing may move by a
        // reorganization of the chain's tip; the loop settles it once it is a minute deep, read at the node this round.)
        let deep = chl.daa as i64 + LANDED_DEPTH;
        if now < deep {
            retry.push(deep as u64);
            continue;
        }
        if lapsed {
            println!("settle: the charge {p} of the loop's was not contested by DAA {}: it lapses, its bond burned, the member's hold for it ended", chl.daa as i64 + ch.p.daa);
        }
        let r = settle(w, node, pool, p, &chl, now, retry);
        match r {
            // (The lie seen ends with its charge; so does the loop's mark of an answer right of a statement of that
            // market and time: decision 246.)
            Ok(true) => {
                unmark_lie(w, &ch.committee_id, &ch.market, ch.t0);
                w.rt.decided.borrow_mut().push((ch.market, ch.t0));
            }
            Ok(false) => {}
            Err(x) => alarms.push(format!("the settle of {p} was not sent: {x}")),
        }
    }
}

/// The settle of a decided charge of the loop's, against its member in the committee followed on chain (the anchors
/// of `--committee FILE`). `Ok(false)`: not now.
#[allow(clippy::too_many_arguments)]
fn settle(w: &Watch, node: &mut N, pool: &mut Vec<KeyUtxo>, p: &str, ch: &OLive<Charge>, now: i64, retry: &mut Vec<u64>) -> R<bool> {
    let Some(n) = node.as_mut() else { return Ok(false) };
    let anchors: Vec<_> = w.a.all("committee").iter().filter_map(|f| crate::posts::committee_file(f, w.net)).collect();
    let followed = crate::cfollow::follow(n, w.net, &w.dir, &ch.s.committee_id, &anchors, &[], now.max(0) as u64);
    let c = followed.c.ok_or("the charge's committee is not followed on chain (give --committee FILE)")?;
    let Some(i) = c.s.members.iter().position(|m| m.taken() && m.key == ch.s.stake_key) else {
        return Err("the charged key holds no member now: its exit is settled by hand (`charge settle --exit FILE`)".into());
    };
    let cid = ch.idb();
    let (a, later) = if c.s.holds[i] == kpf_protocol::committee::hold_add(&NO_HOLD, &cid) {
        (NO_HOLD, NO_LATER)
    } else {
        return Err(format!("the member is held for other charges too: give its witness by hand (`charge hold-witness`, then `charge settle --charge {p} --before HEX --later ID,ID`)"));
    };
    let coin = coin_for(w, pool, KAS_MARGIN)?;
    let (b, out, rec) = cb::charge_settle_record(&Staked::Member(&c, i), ch, &a, &later, now.max(0) as u64, &[coin], &w.funder, crate::ocmds::rate(&w.a)?).map_err(e)?;
    println!("settle: the charge {p}: {out:?}{}", rec.map(|r| format!("; the committee's record of the emptied member is written (the market {}, DAA {} to {}): every frozen statement of that market and span is voided by the job void", &to_hex(&r.market)[..16], r.first, r.end)).unwrap_or_default());
    sent_c(w, node, "charge settle (the loop's job decide)", &b, now, retry, true)?;
    Ok(true)
}
