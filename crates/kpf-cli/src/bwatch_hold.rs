//! The loop's duties of the hold (docs/DESIGN-STAKE-CAP.md 8, decision 208; "As built", decisions 227 to 235), on the
//! positions of either live form (183 bytes, or 249 with a side behind its reserve):
//!
//! - job freeze: a statement that stands again on a position the loop holds, stated by the other side and judged WRONG
//!   at the feed (beyond the tolerance and `--margin-bps`, where the feed's venues agree: the loop's judging), frozen
//!   at once with F of its bond back to the funder, before its stater may apply it; its committee and market marked
//!   "lie seen" (a file of the folder) for a day or until a charge of it is decided, so that the loop states no priced
//!   statement of its own there (its liquidations).
//! - job charge: the members whose signed price of a lie seen (read in the members' posts and the notes' attests,
//!   `posts_pass`) lies beyond the feed by more than the tolerance, the heaviest first, each charged once where a free
//!   judge stake of the loop's (of `--judge-stake FILE`, or one its pools paid back into its folder) of at least that
//!   member's stake, aged, is left to contest it, the stake held for that charge (decision 252: a charge nobody contests
//!   lapses and burns its bond); each contested with its stake a minute after it lands.
//! - job decide: a contested charge of the loop's decided at its round's end, and a decided one settled (the slash of
//!   a committee that writes the record of an emptied member writes it into the folder), a charge of the loop's nobody
//!   contested settled lapsed once its window passed; each a minute after the charge's landing (decisions 237, 245);
//!   after a verdict, the pool pays the loop's receipts that won back as free judge stakes, and a pool all of whose
//!   receipts are paid is closed, its base back to the funder (decision 251).
//! - job void: a frozen statement voided beside a record of the folder of a leg's committee and market whose window
//!   holds its time; job thaw: a frozen statement thawed `W_MAX` after its freeze (its landing read at the node where
//!   its file says none: decision 236).
//!
//! The jobs freeze, void and thaw take an option's statements and a token's too (decision 265 of
//! docs/DESIGN-STAKE-CAP.md), each by its own loop (`bwatch_option.rs`, `bwatch_token.rs`) through `freeze_one` and
//! `held_voids_and_thaws`.
//!
//! A send of the committee family the node refuses as spending what a send of the loop's own spends, waiting a minute
//! or more, goes as that one's replacement (decision 238, `sent_c`). The sends of one round that spend one committee or
//! one record go each on the output the one before wrote, waiting at the node; an object a waiting transaction spends is
//! left to it, said in a plain line (decision 253).

use super::*;
use kpf_protocol::committee::{Charge, Committee, CHARGE_CONTESTED, CHARGE_PENDING, CHARGE_LAPSED, CHARGE_REFUTED, CHARGE_UPHELD, NO_HOLD, NO_LATER};
use kpf_protocol::committee_build::{self as cb, CObj, Staked};
use kpf_protocol::hold::W_MAX;
use kpf_protocol::judge::{JudgeMarket, Js, STATUS_RECEIPT, STATUS_RESOLVED};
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

/// A lie seen of the committee `committee` on the market `market` at `t0` marked (a file of the folder), of a leg of any
/// family (decision 265: an option's or a token's leg too).
pub(super) fn mark_lie_at(w: &Watch, committee: &[u8; 32], market: &[u8; 32], t0: i64, g_bps: i64, now: i64, why: &str) {
    let p = lie_path(w, committee, market, t0);
    if p.exists() {
        return;
    }
    let _ = write_json(&p, &json!({ "kind": "lie seen", "committee": to_hex(committee), "market": to_hex(market), "t0": t0, "gBps": g_bps, "until": now + LIE_DAA, "why": why }));
    println!("LIE SEEN: the committee {} on the market {} at DAA {t0}: {why}; the loop states no priced statement there for a day or until a charge of it is decided", &to_hex(committee)[..16], &to_hex(market)[..16]);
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
        // (Decision 250, live run 58: the one file given was a contest's receipt, and the loop said only that no file was
        // free, round after round. The loop's first round says each file given that it cannot open a contest with.)
        if w.jobs.contains(&"charge") && w.rt.round.get() <= 1 && w.a.has("judge-stake") {
            let (free, said) = openers(w, node, &objs);
            println!("judge stakes the loop contests with: {}", if free.is_empty() { "none".to_string() } else { free.iter().map(|o| format!("{} ({} KAS, landed at DAA {})", o.path, fmt_kas(o.s.value as i128), o.s.daa)).collect::<Vec<_>>().join(", ") });
            for s in said {
                alarms.push(format!("--judge-stake {s}: the loop contests no charge with it"));
            }
        }
        if w.jobs.contains(&"charge") {
            contests(w, node, pool, &objs, now, alarms, retry);
        }
        if w.jobs.contains(&"decide") {
            decides(w, node, pool, &objs, now, alarms, retry);
            pools(w, node, pool, &objs, now, alarms, retry);
        }
    }
}

/// What waits at the node spending the object of the file `f` (decision 253 of docs/DESIGN-STAKE-CAP.md, live runs 57
/// and 58, finding 4: the loop built its void again while its own waited, and alarmed "no copy of the script KpfStmtHold
/// ... is at the node" for the rounds it waited; decision 256, live run 59, finding 3 (b): the same of a lapse): a send of
/// the loop's own (its record of them, one that landed and is not read yet among them), else a transaction the node says
/// waits; `None` where nothing does, or without a node.
pub(super) fn waits_on(w: &Watch, node: &mut N, f: &crate::files::ObjFile) -> Option<&'static str> {
    if w.rt.spent.borrow().contains(&f.op) || w.rt.landed_in.borrow().contains(&f.op) {
        return Some("the loop's own transaction");
    }
    let n = node.as_mut()?;
    let taken = n.waiting_spends(&[p2sh_address(&f.redeem, w.net)]).ok()?;
    taken.contains(&format!("{}:{}", f.op.transaction_id, f.op.index)).then_some("a transaction")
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
        let legs: Vec<([u8; 32], [u8; 32])> = x.legs.iter().map(|l| (l.committee, l.market)).collect();
        let freeze = |node: &mut N, s: &LibScript, landed: u64, coin: &KeyUtxo| -> R<()> {
            let (b, made) = crate::hold_cmds::freeze_built(&en.l, s, w.funder, st.bond, landed, payer(w, coin))?;
            send(w, node, "statement freeze", b, Some(Bound::Before(st.applies_from(landed as i64))), &en.l.lib, &[Made2::Obj(0, made, None), Made2::Script(1, "KpfStmtHold")]).map(|_| ())
        };
        freeze_one(w, node, pool, &en.path, &en.l.f, en.l.lib, &st, &why, &legs, x.t.g_bps, now, alarms, unfinished, &freeze);
    }
}

/// The folder's records that stand: at the node, each still unspent (a void writes it again), else every one.
pub(super) fn records(w: &Watch, node: &mut N) -> Vec<(String, OLive<kpf_protocol::hold::Struck>)> {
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

/// What a void of a frozen statement shows beside a record (`hold_cmds::Shown`).
pub(super) type Shown = crate::hold_cmds::Shown;

/// A frozen statement the jobs void and thaw take, of any family (decision 265 of docs/DESIGN-STAKE-CAP.md: the futures'
/// of either live form, an option's, a token's): its file's path and facts, its library, its hold, the record of the
/// round's that voids it with what the void shows, and the sends of its void and its thaw, each built on the copy and
/// the coin given and sent by its family's loop.
pub(super) struct Held<'a> {
    pub(super) path: &'a str,
    pub(super) f: &'a crate::files::ObjFile,
    pub(super) lib: [u8; 32],
    pub(super) fr: kpf_protocol::hold::Frozen,
    #[allow(clippy::type_complexity)]
    pub(super) record: Box<dyn Fn(&[(String, OLive<kpf_protocol::hold::Struck>)]) -> Option<(String, OLive<kpf_protocol::hold::Struck>, Shown)> + 'a>,
    #[allow(clippy::type_complexity)]
    pub(super) void: Box<dyn Fn(&mut N, &LibScript, &OLive<kpf_protocol::hold::Struck>, &Shown, u64, &KeyUtxo) -> R<OSigned> + 'a>,
    #[allow(clippy::type_complexity)]
    pub(super) thaw: Box<dyn Fn(&mut N, &LibScript, u64, &KeyUtxo) -> R<()> + 'a>,
}

#[allow(clippy::too_many_arguments)]
fn voids_and_thaws(w: &Watch, node: &mut N, pool: &mut Vec<KeyUtxo>, all: &[Entry], now: i64, alarms: &mut Vec<String>, unfinished: &mut Vec<String>, retry: &mut Vec<u64>) {
    let held: Vec<Held> = all
        .iter()
        .filter(|en| matches!(en.l.obj, BilateralObj::Frozen { .. }))
        .filter_map(|en| {
            Some(Held {
                path: &en.path,
                f: &en.l.f,
                lib: en.l.lib,
                fr: en.l.obj.frozen()?,
                record: Box::new(move |recs| crate::hold_cmds::record_for(&en.l.obj, recs).map(|(p, r, s)| (p.to_string(), r.clone(), s))),
                void: Box::new(move |node, s, rec, shown, landed, coin| {
                    let (b, made) = crate::hold_cmds::void_built(&en.l, s, rec, shown, landed, payer(w, coin))?;
                    send(w, node, "statement void-struck", b, None, &en.l.lib, &[Made2::Obj(0, made, None), Made2::Script(1, "KpfStmtHold")])
                }),
                thaw: Box::new(move |node, s, landed, coin| {
                    let (b, made) = crate::hold_cmds::thaw_built(&en.l, s, landed, payer(w, coin))?;
                    send(w, node, "statement thaw", b, None, &en.l.lib, &[Made2::Obj(0, made, None), Made2::Script(1, "KpfStmtHold")]).map(|_| ())
                }),
            })
        })
        .collect();
    held_voids_and_thaws(w, node, pool, held, now, alarms, unfinished, retry);
}

/// The jobs void and thaw of the frozen statements `held`, of any family (decision 265): each voided beside a record of
/// the folder (or of `--sync-dir`) that voids it, else thawed `W_MAX` after its freeze landed.
#[allow(clippy::too_many_arguments)]
pub(super) fn held_voids_and_thaws(w: &Watch, node: &mut N, pool: &mut Vec<KeyUtxo>, held: Vec<Held>, now: i64, alarms: &mut Vec<String>, unfinished: &mut Vec<String>, retry: &mut Vec<u64>) {
    if held.is_empty() || !(w.jobs.contains(&"void") || w.jobs.contains(&"thaw")) {
        return;
    }
    let mut recs = records(w, node);
    for h in held {
        let fr = h.fr;
        // (Decision 236 of docs/DESIGN-STAKE-CAP.md, live run 56: the loop's own freeze is written at its send, of no
        // landing; it was passed over without a word every round. Its landing is read at the node and written.)
        let Some(landed) = h.f.daa.or_else(|| landed_at_node(w, node, h.path)) else {
            println!("the frozen statement {} says no landing and the node does not list it (its freeze waits to land, or it was spent): neither voided nor thawed this round", h.path);
            continue;
        };
        let lib = h.lib;
        if w.jobs.contains(&"void") {
            if let Some((rp, rec, shown)) = (h.record)(&recs) {
                // (Decision 253, live runs 57 and 58, finding 4: the loop's own void waiting at the node, built again
                // each round it waited, alarmed "no copy of the script KpfStmtHold ... is at the node". It is left to
                // land, said in a plain line.)
                if let Some(who) = waits_on(w, node, h.f) {
                    println!("void: {} is spent by {who} waiting at the node (a void, or a thaw): looked at again once it lands or leaves", h.path);
                    continue;
                }
                let r = (|| -> R<OSigned> {
                    let s = script(w, &lib, "KpfStmtHold", node)?;
                    let coin = coin_of(w, pool)?;
                    println!("void: {} beside the record {rp} (the market {}, DAA {} to {}): the position back, the stater's bond to the stater, the kept bond to the side the statement was against, F back", h.path, &to_hex(&rec.s.market)[..16], rec.s.first, rec.s.end);
                    (h.void)(node, &s, &rec, &shown, landed, &coin)
                })();
                match r {
                    // (Decision 253, live run 57, finding 4: the round's second void beside the same record spent the
                    // output the first spent, and was refused. The record the void wrote again, waiting at the node, is
                    // the one the round's next void reads.)
                    Ok(sg) => {
                        if let Some(k) = sg.tx.outputs.iter().position(|o| o.covenant.map(|c| c.covenant_id) == rec.id && o.script_public_key == kpf_protocol::tx::p2sh_spk(&rec.s.script())) {
                            let tag: String = sg.tx.id().to_string().chars().take(8).collect();
                            let again = OLive { op: TransactionOutpoint { transaction_id: sg.tx.id(), index: k as u32 }, value: sg.tx.outputs[k].value, ..rec.clone() };
                            recs.retain(|(_, r)| r.op != rec.op);
                            recs.insert(0, (w.dir.join(format!("{tag}-out{k}-struck-record.json")).display().to_string(), again));
                        }
                    }
                    Err(x) => {
                        alarms.push(format!("the void of {} beside the record {rp} was not sent: {x}", h.path));
                        unfinished.push(format!("the void of {}", h.path));
                    }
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
            if let Some(who) = waits_on(w, node, h.f) {
                println!("thaw: {} is spent by {who} waiting at the node (a thaw, or a void): looked at again once it lands or leaves", h.path);
                continue;
            }
            let r = (|| -> R<()> {
                let s = script(w, &lib, "KpfStmtHold", node)?;
                let coin = coin_of(w, pool)?;
                println!("thaw: {} waited {W_MAX} DAA with no record: it stands again as it stood, F {} KAS to its stater", h.path, fmt_kas(fr.f as i128));
                (h.thaw)(node, &s, landed, &coin)
            })();
            if let Err(x) = r {
                alarms.push(format!("the thaw of {} was not sent: {x}", h.path));
                unfinished.push(format!("the thaw of {}", h.path));
            }
        }
    }
}

/// A statement that stands again on a position of the loop's keys, the other side's, judged WRONG (`why`) by its family's
/// judging at the feed alone (decision 254), of any family (decision 265): frozen before its stater may apply it, F of
/// its bond back to the funder, its legs' committees and markets (`legs`) marked "lie seen" with the tolerance `g_bps`;
/// `freeze` builds and sends it on the copy and the coin given. Too late is said.
#[allow(clippy::too_many_arguments)]
pub(super) fn freeze_one(w: &Watch, node: &mut N, pool: &mut Vec<KeyUtxo>, path: &str, f: &crate::files::ObjFile, lib: [u8; 32], st: &Statement, why: &str, legs: &[([u8; 32], [u8; 32])], g_bps: i64, now: i64, alarms: &mut Vec<String>, unfinished: &mut Vec<String>, freeze: &dyn Fn(&mut N, &LibScript, u64, &KeyUtxo) -> R<()>) {
    let Some(landed) = f.daa else { return };
    let from = st.applies_from(landed as i64);
    if now >= from {
        alarms.push(format!("a statement that stands again on your position ({path}) is judged WRONG ({why}) and may be applied from DAA {from}: too late to freeze it before its stater may apply it"));
        return;
    }
    for (committee, market) in legs {
        mark_lie_at(w, committee, market, st.t0, g_bps, now, why);
    }
    // (Decision 253: a freeze of the loop's, or another's, waiting at the node holds it: left to it, said.)
    if let Some(who) = waits_on(w, node, f) {
        println!("freeze: {path} is spent by {who} waiting at the node (a freeze): looked at again once it lands or leaves");
        return;
    }
    let r = (|| -> R<()> {
        let s = script(w, &lib, "KpfStmtHold", node).map_err(|x| format!("{x} (a library of 90 names or fewer holds no hold: decision 225)"))?;
        let coin = coin_for(w, pool, st.bond + 2 * kpf_protocol::thin::ORACLE_FEE)?;
        println!("freeze: {path} stood again WRONG ({why}): frozen with F {} KAS back to the funder before its stater may apply it (DAA {from}); a record of an emptied member voids it, else it thaws in thirty days", fmt_kas(st.bond as i128));
        freeze(node, &s, landed, &coin)
    })();
    if let Err(x) = r {
        alarms.push(format!("the freeze of {path} was not sent: {x}; its stater may apply it from DAA {from}"));
        unfinished.push(format!("the freeze of {path}"));
    }
}

/// The landing of the object of the file `path` as the node lists it, written into the file; `None` where there is no
/// node or it does not list the object.
pub(super) fn landed_at_node(w: &Watch, node: &mut N, path: &str) -> Option<u64> {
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
    // (Decision 257: a send of the committee family whose lock is not passed at the round's present is not sent, said,
    // and sent in the round at that score.)
    if let Some((from, why)) = crate::ocmds::usable_from(&sg.tx, &sg.entries).filter(|(from, _)| node.is_some() && now < *from as i64) {
        retry.push(from);
        return Err(format!("{title}: usable from DAA {from} (now {now}; {why}): sent in the round at that score {}", super::NOT_ALARM));
    }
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

/// Job charge (with `posts_pass`): the members whose signed price of a lie seen of `committee` (`records`: its posts and
/// the notes' attests read this round) lies beyond the feed by more than the tolerance, each charged once, the charge's
/// bond the funder's and its author the funder (a refuted charge pays it the bond and a tenth). The committee is the one
/// followed on chain, or as the round's own sends left it (decision 253).
///
/// Decision 252 of docs/DESIGN-STAKE-CAP.md (live run 58: three charges and one judge stake, live run 57's receipt, so
/// none contested; 3 KAS of bonds burned): a member is charged only where a free judge stake of the loop's, aged, of at
/// least its stake and held for no other charge of the loop's, is left to contest it, and that stake is held for it until
/// its contest. The heaviest liars first, the members whose emptying ends the lie (5.8), each with the least stake that
/// fits it; a member left uncharged is said, with what ends the lie.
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
        // (The members whose signed price of the lie lies beyond the feed and that are not charged yet.)
        let mut liars: Vec<(&kpf_protocol::post::Record, usize, i64, PathBuf)> = vec![];
        for r in records.iter().filter(|r| r.market == l.market && r.sp.t0 == l.t0) {
            let off = feed.iter().all(|f| *f > 0 && ((r.sp.price - f).abs() as i128) * 10_000 > (l.g_bps + w.margin_bps) as i128 * *f as i128);
            if !off {
                continue;
            }
            let mark = marker(w, format!("charge-{}-{}.sent", &to_hex(&r.sp.key)[..8], l.t0));
            if mark.exists() || liars.iter().any(|(x, ..)| x.sp.key == r.sp.key) {
                continue;
            }
            let Some(c) = followed else {
                alarms.push(format!("the member {} signed {} KAS of the market {} at DAA {}, beyond the feed: it is not charged, the committee is not followed (give --committee FILE)", &to_hex(&r.sp.key)[..16], fmt_kas(r.sp.price as i128), &to_hex(&l.market)[..16], l.t0));
                continue;
            };
            let Some(i) = c.s.members.iter().position(|m| m.taken() && m.key == r.sp.key) else {
                gone_member(w, node, &r.sp.key, &l, alarms);
                continue;
            };
            liars.push((r, i, c.s.members[i].weight, mark));
        }
        let Some(c) = followed else { continue };
        if liars.is_empty() {
            continue;
        }
        liars.sort_by_key(|(_, i, wt, _)| (std::cmp::Reverse(*wt), *i));
        let weights: Vec<i64> = liars.iter().map(|(_, _, wt, _)| *wt).collect();
        let (to_empty, _) = crate::risk_cmds::to_empty_of(&c.s, &weights);
        let jm = c.s.p.charge.judge;
        let objs = cobjs(w, node);
        let (mut free, said) = openers(w, node, &objs);
        free.retain(|o| held_for(w, &o.s.op, now).is_none());
        let mut cur = chained(w, c);
        let (mut charged, mut short) = (0usize, vec![]);
        for (r, i, wt, mark) in liars {
            let Some(k) = fitting(&free, &jm, wt, now) else {
                short.push((i, wt));
                continue;
            };
            let opener = free.remove(k);
            let res = (|| -> R<OSigned> {
                let coin = coin_for(w, pool, c.s.p.charge.bond + KAS_MARGIN)?;
                let (b, ch, cid) = cb::charge(&Staked::Member(&cur, i), &l.market, &r.sp, w.funder, &[coin], &w.funder, crate::ocmds::rate(&w.a)?).map_err(e)?;
                println!("charge: member {i} ({}) signed {} KAS of the market {} at DAA {}, beyond the feed: charged with a bond of {} KAS (the charge {}); its contest, a minute after it lands, takes the judge stake {} ({} KAS), held for it (decision 252)", &to_hex(&r.sp.key)[..16], fmt_kas(r.sp.price as i128), &to_hex(&l.market)[..16], l.t0, fmt_kas(ch.p.bond as i128), &to_hex(&cid.as_bytes())[..16], opener.path, fmt_kas(opener.s.value as i128));
                let sg = sent_c(w, node, "charge create (the loop's job charge)", &b, now, &mut vec![], false)?;
                let _ = std::fs::write(&mark, format!("{}\n", to_hex(&cid.as_bytes())));
                let _ = std::fs::write(held_mark(w, &opener.s.op), format!("{} {}\n", to_hex(&cid.as_bytes()), now + ch.p.daa + 2 * LANDED_DEPTH));
                Ok(sg)
            })();
            match res {
                Ok(sg) => {
                    charged += 1;
                    if let Some(next) = chain_kept(w, &sg, &cur) {
                        cur = next;
                    }
                }
                // (Decision 253: the committee's output spent by a send of the loop's own still waiting, of an earlier
                // round: charged once that one has landed, said in a plain line.)
                Err(x) if own_waits(&x) => {
                    println!("charge: member {i} is charged once the loop's own transaction that spends the committee's output lands: {x}");
                    free.push(opener);
                }
                Err(x) => {
                    alarms.push(format!("the charge of the member {} (a lie of DAA {}) was not sent: {x}", &to_hex(&r.sp.key)[..16], l.t0));
                    free.push(opener);
                }
            }
        }
        if short.is_empty() {
            continue;
        }
        let who: Vec<String> = short.iter().map(|(i, wt)| format!("member {i} ({} KAS)", fmt_kas(*wt as i128))).collect();
        let line = format!("the lie of DAA {} on the market {}: {} not charged: no free judge stake of the loop's, aged {} DAA and at least the member's stake, is left to contest it, and a charge nobody contests lapses and burns its bond of {} KAS (decision 252 of docs/DESIGN-STAKE-CAP.md). {to_empty} member(s) emptied end the lie (5.8), {charged} charged this round. Give --judge-stake FILE (`charge stake`, aged before the charge), or charge and contest by hand (`charge create`, `charge contest`){}", l.t0, &to_hex(&l.market)[..16], who.join(", "), jm.p.age, fmt_kas(c.s.p.charge.bond as i128), if said.is_empty() { String::new() } else { format!("; of the files given: {}", said.join("; ")) });
        let key = format!("{}-{}-{}", to_hex(&l.market), l.t0, who.join(","));
        if w.rt.charges_told.borrow_mut().insert(key) {
            alarms.push(line);
        } else {
            println!("charge: {line}");
        }
    }
}

/// Decision 258 of docs/DESIGN-STAKE-CAP.md (live run 59, finding 8: member 1, emptied in lie 1 and still in its epoch's
/// table, signed lie 4, and the loop alarmed each round "charge its exit by hand", which an emptied member has not): the
/// key `key` signed the lie `l` and holds no member of the committee followed. Said once a process: where a record of the
/// folder (or of `--sync-dir`) of the lie's committee and market, standing, holds its time, that record voids the lie's
/// frozen statements and there is nothing more to take from the key (a plain line); else an alarm that says both cases
/// (an emptied member: nothing to take, a record of another charge of the lie is had by charging its other signers; a
/// member that left: its exit charged by hand).
fn gone_member(w: &Watch, node: &mut N, key: &[u8; 32], l: &Lie, alarms: &mut Vec<String>) {
    if !w.rt.charges_told.borrow_mut().insert(format!("gone-{}-{}-{}", to_hex(key), to_hex(&l.market), l.t0)) {
        return;
    }
    let who = &to_hex(key)[..16];
    let covered = records(w, node).into_iter().find(|(_, r)| r.s.committee == l.committee && r.s.market == l.market && r.s.first <= l.t0 && l.t0 <= r.s.end);
    match covered {
        Some((p, r)) => println!("charge: the key {who} signed the lie of DAA {} and holds no member now: the record {p} (DAA {} to {}) holds that time, so every frozen statement of the lie on the market {} is voided beside it (the job void), and an emptied member has nothing more to take: no charge (decision 258)", l.t0, r.s.first, r.s.end, &to_hex(&l.market)[..16]),
        None => alarms.push(format!("the key {who} signed the lie of DAA {} and holds no member now, and no record of the folder holds that time: emptied, it has nothing to take, and a record of this lie is had by charging its other signers that still hold a member; left, its exit is charged by hand (`charge create --exit FILE --signed-price FILE`). Said once (decision 258 of docs/DESIGN-STAKE-CAP.md)", l.t0)),
    }
}

/// Whether a send's refusal is a send of the loop's own committee family still waiting at the node that spends what it
/// spends (`sent_c`'s words): said in a plain line and tried again (decision 253).
fn own_waits(x: &str) -> bool {
    x.contains("the loop's own transaction") && x.contains("waiting at the node")
}

/// The committee `c` as the loop's own sends of this round left it (decision 253: the next send of the committee family
/// goes on the output the last wrote, waiting at the node), else `c` as the chain lists it.
fn chained(w: &Watch, c: &OLive<Committee>) -> OLive<Committee> {
    let Some(id) = c.id else { return c.clone() };
    w.rt.committees.borrow().get(&id.as_bytes()).filter(|(r, _)| *r == w.rt.round.get()).map(|(_, x)| x.clone()).unwrap_or_else(|| c.clone())
}

/// The committee the signed send `sg` wrote, spending `before`: kept as the round's (`chained`), and given back.
fn chain_kept(w: &Watch, sg: &OSigned, before: &OLive<Committee>) -> Option<OLive<Committee>> {
    let id = before.id?;
    let (k, s) = sg.created.iter().find_map(|(k, o, h)| match o {
        OObj::C(CObj::Committee(s)) if *h == id => Some((*k, *s)),
        _ => None,
    })?;
    let next = OLive { s, value: sg.tx.outputs[k].value, id: Some(id), op: TransactionOutpoint { transaction_id: sg.tx.id(), index: k as u32 }, daa: before.daa };
    w.rt.committees.borrow_mut().insert(id.as_bytes(), (w.rt.round.get(), next.clone()));
    Some(next)
}

/// A judge stake the loop may open a contest with (decisions 251 and 252): its file and the stake as the node lists it.
#[derive(Clone)]
struct Opener {
    path: String,
    s: OLive<Js>,
}

/// The mark of a judge stake a contest of the loop's took, by its file's name.
fn used_mark(w: &Watch, path: &str) -> PathBuf {
    marker(w, format!("judge-stake-used-{}.sent", Path::new(path).file_name().and_then(|n| n.to_str()).unwrap_or("stake")))
}

/// The mark of a judge stake held for a charge of the loop's until its contest (decision 252), by the stake's output:
/// the charge's id and the DAA it holds to (the charge's window and two minutes after its send).
fn held_mark(w: &Watch, op: &TransactionOutpoint) -> PathBuf {
    marker(w, format!("judge-stake-held-{}-{}.sent", &op.transaction_id.to_string()[..16], op.index))
}

/// The charge (its id in hex) the stake of the output `op` is held for at `now`, where one is.
fn held_for(w: &Watch, op: &TransactionOutpoint, now: i64) -> Option<String> {
    let t = std::fs::read_to_string(held_mark(w, op)).ok()?;
    let mut it = t.split_whitespace();
    let cid = it.next()?.to_string();
    let until: i64 = it.next()?.parse().ok()?;
    (now < until).then_some(cid)
}

/// The judge stakes the loop holds free: each `--judge-stake FILE` and each free stake of its folder (`objs`: a receipt
/// its pools paid back, decision 251), as the node lists them, of a key the loop signs with (the owner signs a contest),
/// none a contest of the loop's took; and why each file given is none of them (decision 250).
fn openers(w: &Watch, node: &mut N, objs: &[(String, crate::files::ObjFile, OObj)]) -> (Vec<Opener>, Vec<String>) {
    let mut v: Vec<Opener> = vec![];
    let mut said = vec![];
    let take = |p: String, s: OLive<Js>, given: bool, v: &mut Vec<Opener>, said: &mut Vec<String>| {
        if v.iter().any(|o| o.s.op == s.op) {
            return;
        }
        let why = if let Some(x) = crate::ccmds::not_free_said(&s.s) {
            Some(x)
        } else if !w.keys.has(&s.s.owner) {
            Some(format!("a stake of {}, a key the loop does not sign with (its owner signs a contest)", p2pk_address(&s.s.owner, w.net)))
        } else if used_mark(w, &p).exists() {
            Some("taken by a contest of the loop's".to_string())
        } else {
            None
        };
        match why {
            Some(x) if given => said.push(format!("{p} is {x}")),
            Some(_) => {}
            None => v.push(Opener { path: p, s }),
        }
    };
    for p in w.a.all("judge-stake") {
        match crate::ocmds::stake_at(p, node, w.net) {
            Ok(s) => take(p.to_string(), s, true, &mut v, &mut said),
            Err(x) => said.push(format!("{p}: {x}")),
        }
    }
    for (p, f, o) in objs {
        if let OObj::Stake(s) = o {
            take(p.clone(), live_c(f, s.clone()), false, &mut v, &mut said);
        }
    }
    (v, said)
}

/// Of `free`, the stake a contest of a charge of `at_stake` under the judge `jm`, landing at `born` or after, takes: of
/// that judge, aged by `born`, at least `at_stake`; the least of them, so that the larger are left to heavier members.
fn fitting(free: &[Opener], jm: &JudgeMarket, at_stake: i64, born: i64) -> Option<usize> {
    free.iter().enumerate().filter(|(_, o)| o.s.s.m == *jm && o.s.daa as i64 + jm.p.age <= born && o.s.value as i64 >= at_stake).min_by_key(|(_, o)| (o.s.value, o.path.clone())).map(|(k, _)| k)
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

/// Job charge: each pending charge of the loop's (its author the funder) contested once with a judge stake the loop
/// holds free (`openers`: of `--judge-stake FILE`, or of its folder, decision 251), of the charge's judge block, aged
/// before the charge and at least the member's stake: the one held for that charge where there is one, else the least
/// that fits of those held for none (decision 252).
#[allow(clippy::too_many_arguments)]
fn contests(w: &Watch, node: &mut N, pool: &mut Vec<KeyUtxo>, objs: &[(String, crate::files::ObjFile, OObj)], now: i64, alarms: &mut Vec<String>, retry: &mut Vec<u64>) {
    let mut free: Option<(Vec<Opener>, Vec<String>)> = None;
    for (p, f, o) in objs {
        let OObj::C(CObj::Charge(ch)) = o else { continue };
        if ch.status != CHARGE_PENDING || ch.pay_key != w.funder {
            continue;
        }
        let cid = to_hex(&f.covenant_id.as_bytes());
        let mark = marker(w, format!("contest-{}.sent", &cid[..8]));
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
        let (stakes, said) = free.get_or_insert_with(|| openers(w, node, objs));
        let jm = ch.s.p.judge;
        let fits = |o: &Opener| o.s.s.m == jm && o.s.daa as i64 + jm.p.age <= ch.daa as i64 && o.s.value as i64 >= ch.s.at_stake;
        let k = stakes.iter().position(|o| fits(o) && held_for(w, &o.s.op, now).as_deref() == Some(cid.as_str())).or_else(|| {
            let none: Vec<Opener> = stakes.iter().filter(|o| held_for(w, &o.s.op, now).is_none()).cloned().collect();
            fitting(&none, &jm, ch.s.at_stake, ch.daa as i64).and_then(|j| stakes.iter().position(|o| o.s.op == none[j].s.op))
        });
        let Some(k) = k else {
            alarms.push(format!("the charge {p} is not contested: no judge stake the loop holds is free, of its judge block, aged {} DAA before it, at least the member's stake {} KAS and held for no other charge; it lapses uncontested at DAA {}, its bond burned{}", jm.p.age, fmt_kas(ch.s.at_stake as i128), ch.daa as i64 + ch.s.p.daa, if said.is_empty() { String::new() } else { format!(" (of the files given: {})", said.join("; ")) }));
            continue;
        };
        let opener = stakes.remove(k);
        let r = (|| -> R<()> {
            let coin = coin_for(w, pool, KAS_MARGIN)?;
            let (b, _, _) = cb::charge_contest(&ch, &opener.s, 50_000_000, &[coin], &w.funder, crate::ocmds::rate(&w.a)?).map_err(e)?;
            println!("contest: the charge {p} contested with the judge stake {} of {} KAS on NO (the signed price is false); its verdict a round after ({} DAA) where nobody retakes it, and the pool pays the stake back after it (decision 251)", opener.path, fmt_kas(opener.s.value as i128), jm.p.round);
            sent_c(w, node, "charge contest (the loop's job charge)", &b, now, retry, true)?;
            let _ = std::fs::write(&mark, "contested\n");
            let _ = std::fs::write(used_mark(w, &opener.path), format!("{cid}\n"));
            let _ = std::fs::remove_file(held_mark(w, &opener.s.op));
            Ok(())
        })();
        match r {
            Ok(()) => {}
            Err(x) if own_waits(&x) => println!("contest: {p} waits for the loop's own transaction: {x}"),
            Err(x) => {
                alarms.push(format!("the contest of {p} was not sent: {x}"));
                stakes.push(opener);
            }
        }
    }
}

/// The loop's own send of the committee family (`CSENT`) that spends the object `op` and that `now` may not replace yet
/// (sent less than `REPLACE_DAA` before): its id and the DAA it was sent at (decision 253: a decide or a settle built
/// again each round while its own waited, and refused).
fn own_spending(w: &Watch, op: &TransactionOutpoint, now: i64) -> Option<(String, i64)> {
    let rd = std::fs::read_dir(w.dir.join(CSENT)).ok()?;
    rd.flatten()
        .filter_map(|e| {
            let v = read_json(&e.path().display().to_string()).ok()?;
            let at = v.get("daa")?.as_i64()?;
            let spends = v.get("objects").and_then(Value::as_array).into_iter().flatten().filter_map(|o| crate::files::outpoint_from(o).ok()).any(|o| o == *op);
            (spends && now < at + REPLACE_DAA).then(|| (v.get("txid").and_then(Value::as_str).unwrap_or("").to_string(), at))
        })
        .max_by_key(|(_, at)| *at)
}

/// Job decide, after a verdict (decision 251 of docs/DESIGN-STAKE-CAP.md, live run 58: a contest's stake stayed a
/// receipt, which only `legacy settle-pool` by hand paid back, so the next lie's charges had no stake): each pool of the
/// folder (a charge's dispute resolved) pays the receipts that won of keys the loop signs with, up to seven a
/// transaction, each a free judge stake again, aged from its landing, that the job charge contests with; a pool of a
/// charge the loop contested, or of one of its own, whose receipts are all paid is closed, its base back to the funder.
#[allow(clippy::too_many_arguments)]
fn pools(w: &Watch, node: &mut N, pool: &mut Vec<KeyUtxo>, objs: &[(String, crate::files::ObjFile, OObj)], now: i64, alarms: &mut Vec<String>, retry: &mut Vec<u64>) {
    for (pp, pf, o) in objs {
        let OObj::Stake(ps) = o else { continue };
        if ps.status != STATUS_RESOLVED || pf.daa.is_none() || pf.covenant_id == kaspa_consensus_core::Hash::default() {
            continue;
        }
        if let Some((id, at)) = own_spending(w, &pf.op, now) {
            println!("pool: {pp} is spent by the loop's own transaction {} sent at DAA {at}, waiting at the node: looked at again once it lands", &id[..id.len().min(16)]);
            retry.push((at + REPLACE_DAA) as u64);
            continue;
        }
        let pl = live_c(pf, ps.clone());
        let mine: Vec<OLive<Js>> = objs
            .iter()
            .filter_map(|(_, f, o)| match o {
                OObj::Stake(s) if s.status == STATUS_RECEIPT && f.covenant_id == pf.covenant_id && s.anchor == ps.anchor && s.side == ps.side && w.keys.has(&s.owner) => Some(live_c(f, s.clone())),
                _ => None,
            })
            .take(kpf_protocol::judge::BATCH as usize)
            .collect();
        // (The loop's own pool: of a charge it contested, or of a charge of its own the folder holds; it closes it.)
        let contested = marker(w, format!("contest-{}.sent", &to_hex(&pf.covenant_id.as_bytes())[..8])).exists() || objs.iter().any(|(_, cf, o)| matches!(o, OObj::C(CObj::Charge(c)) if c.pay_key == w.funder) && cf.covenant_id == pf.covenant_id);
        let r = (|| -> R<bool> {
            let rate = crate::ocmds::rate(&w.a)?;
            let (mut b, title) = if !mine.is_empty() {
                let coin = coin_for(w, pool, KAS_MARGIN)?;
                let (b, after) = kpf_protocol::oracle_build::pool_settle(&pl, &mine, &[coin], &w.funder, rate).map_err(e)?;
                println!("pool: {pp}, the verdict's, pays the loop's receipt(s) that won ({} KAS): each a free judge stake again, aged {} DAA from its landing, the job charge's to contest with (decision 251){}", mine.iter().map(|r| fmt_kas(r.value as i128)).collect::<Vec<_>>().join(", "), ps.m.p.age, if after.w_left == 0 && after.l_left == 0 { "; every receipt paid, the pool is closed next" } else { "" });
                (b, "charge settle-pool (the loop's job decide)")
            } else if contested && ps.w_left == 0 && ps.l_left == 0 {
                let b = kpf_protocol::oracle_build::pool_close(&pl, &w.funder, rate).map_err(e)?;
                println!("pool: {pp} paid every receipt: closed, its base {} KAS back to the funder (decision 251)", fmt_kas(ps.base as i128));
                (b, "charge settle-pool: the pool closed (the loop's job decide)")
            } else {
                return Ok(false);
            };
            // (Decision 239: on the mass a block counts, its storage mass the larger.)
            crate::fees::on_block_mass(&mut b);
            sent_c(w, node, title, &b, now, retry, true)?;
            Ok(true)
        })();
        match r {
            Ok(_) => {}
            Err(x) if own_waits(&x) => println!("pool: {pp} waits for the loop's own transaction: {x}"),
            Err(x) => alarms.push(format!("the pool {pp} did not pay the loop's receipts, or was not closed: {x}")),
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
        // (Decision 253: a decide or a settle of the loop's own waiting at the node is not built again before it may be
        // replaced (decision 238); said in a plain line.)
        let waits = |retry: &mut Vec<u64>| -> bool {
            let Some((id, at)) = own_spending(w, &f.op, now) else { return false };
            println!("decide: the charge {p} is spent by the loop's own transaction {} sent at DAA {at}, waiting at the node: looked at again once it lands, or replaced from DAA {} (decision 238)", &id[..id.len().min(16)], at + REPLACE_DAA);
            retry.push((at + REPLACE_DAA) as u64);
            true
        };
        if ch.status == CHARGE_CONTESTED {
            let Some((dp, df, ds)) = objs.iter().find_map(|(dp, df, o)| match o {
                OObj::Stake(s) if s.status == kpf_protocol::judge::STATUS_DISPUTE && df.covenant_id == f.covenant_id => Some((dp, df, s.clone())),
                _ => None,
            }) else { continue };
            let dispute: OLive<Js> = live_c(df, ds);
            // (Decision 257 of docs/DESIGN-STAKE-CAP.md, live run 59, finding 3 (c): the verdict's lock time is the
            // round's close, and a lock time passes once the DAA score is above it: built at that score, the node refused
            // it, "usable from DAA 654460280 (now 654460279)". Built once the score is past it.)
            let at = kpf_protocol::oracle_build::resolve_from(&dispute) as i64 + 1;
            if now < at {
                retry.push(at as u64);
                continue;
            }
            if waits(retry) {
                continue;
            }
            let r = (|| -> R<()> {
                let coin = coin_for(w, pool, KAS_MARGIN)?;
                let (b, c2, _) = cb::charge_decide(&dispute, &chl, &[coin], &w.funder, crate::ocmds::rate(&w.a)?).map_err(e)?;
                println!("decide: the charge {p} after its round ({dp}): {}", match c2.status { CHARGE_REFUTED => "refuted (NO led): the member is slashed at its settle", CHARGE_UPHELD => "upheld (YES led): the hold ends, the bond to the charged key", _ => "lapsed" });
                sent_c(w, node, "charge decide (the loop's job decide)", &b, now, retry, true).map(|_| ())
            })();
            match r {
                Ok(()) => {}
                Err(x) if own_waits(&x) => println!("decide: {p} waits for the loop's own transaction: {x}"),
                Err(x) => alarms.push(format!("the verdict of {p} was not delivered: {x}")),
            }
            continue;
        }
        // (Decision 245, live run 56: two of the loop's three charges stayed uncontested, one judge stake, and held their
        // members until someone settled them; nobody did.)
        // (Decision 257: a lapsed charge's settle is locked to its window's end, passed once the score is above it.)
        let lapsed = ch.status == CHARGE_PENDING && now > chl.daa as i64 + ch.p.daa;
        if !lapsed && ![CHARGE_REFUTED, CHARGE_UPHELD, CHARGE_LAPSED].contains(&ch.status) {
            if ch.status == CHARGE_PENDING {
                retry.push((chl.daa as i64 + ch.p.daa + 1).max(0) as u64);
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
        if waits(retry) {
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
            Err(x) if own_waits(&x) => println!("settle: {p} waits for the loop's own transaction: {x}"),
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
    // (Decision 253, live runs 57 and 58: the second settle of a round spent the committee's output the first spent;
    // it goes on the committee the first wrote, waiting at the node.)
    let c = chained(w, &c);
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
    let sg = sent_c(w, node, "charge settle (the loop's job decide)", &b, now, retry, true)?;
    chain_kept(w, &sg, &c);
    Ok(true)
}
