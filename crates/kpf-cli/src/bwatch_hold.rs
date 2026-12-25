//! The loop's duties of the hold (docs/DESIGN-STAKE-CAP.md 8, decision 208; "As built", decisions 227 to 235), on the
//! positions of either live form (183 bytes, or 249 with a side behind its reserve):
//!
//! - job freeze: a statement that stands again on a position the loop holds, stated by the other side and judged WRONG
//!   at the feed (beyond the tolerance and `--margin-bps`, where the feed's venues agree: the loop's judging), frozen
//!   at once with F of its bond back to the funder, before its stater may apply it; its committee and market marked
//!   "lie seen" (a file of the folder) for a day or until a record of the committee's holds it (decision 346), so that
//!   the loop states no priced statement of its own there (its liquidations).
//! - job charge: the members whose signed price of a lie seen (read in the members' posts and the notes' attests,
//!   `posts_pass`) lies beyond the feed by more than the tolerance, the heaviest first, each in every place its key holds
//!   (decision 348), each place charged once a lie (a lie is of one committee, market and time) where a free judge stake
//!   of the loop's (of `--judge-stake FILE`, or one its pools paid back into its folder) of at least that
//!   member's stake, aged, is left to contest it, the stake held for that charge (decision 252: a charge nobody contests
//!   lapses and burns its bond); each contested with its stake a minute after it lands.
//!   A liar's exits are charged too, read from the chain (decision 339 of docs/DESIGN-PQ.md), where no record holds the
//!   lie yet. A charge or a contest the node dropped (another spend of the committee's output, or of the charge, landed
//!   first) is sent again (decision 343). A charge of the loop's answered on YES is raised on NO while the loop's own
//!   price still says that it was a lie (`bwatch_answer.rs`, decision 349).
//! - job decide: a contested charge of the loop's decided at its round's end, whoever contested it (`adopted`), and a
//!   decided one settled beside its seal, against the member or its exit (the record its slash writes has its file in
//!   the folder), a charge of the loop's nobody
//!   contested settled lapsed once its window passed; each a minute after the charge's landing (decisions 237, 245);
//!   after a verdict, the pool pays the loop's receipts that won back as free judge stakes, and a pool all of whose
//!   receipts are paid is closed, its base back to the funder (decision 251). And the day tables of the committees the
//!   loop follows, whoever rolled them, are retired once their thirty days are over (decision 345).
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
use crate::cfollow::Followed;
use kpf_protocol::committee::{Charge, Committee, Exit, Seal, CHARGE_CONTESTED, CHARGE_LAPSED, CHARGE_PENDING, CHARGE_REFUTED, CHARGE_UPHELD, NO_HOLD, NO_LATER};
use kpf_protocol::committee_build::{self as cb, CObj, Staked};
use kpf_protocol::hold::W_MAX;
use kpf_protocol::judge::{JudgeMarket, Js, STATUS_RECEIPT, STATUS_RESOLVED};
use kpf_protocol::oracle_build::OObj;

/// How long a lie seen holds the loop's priced statements on its market, and is charged: a day, or until a record of the
/// committee's holds it (decision 346 of docs/DESIGN-STAKE-CAP.md, review SC2-8: a charge upheld ended the lie, and its
/// other signers were charged no more).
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
    w.dir.join(format!("lie-seen-{}-{}-{t0}.json", &to_hex(committee)[..16], &to_hex(market)[..16]))
}

/// The lies seen of the folder that still hold at `now`, each once.
pub(super) fn lies(w: &Watch, now: i64) -> Vec<Lie> {
    let mut v: Vec<Lie> = vec![];
    for (_, l) in lie_files(w) {
        if now < l.until && !v.iter().any(|x| (x.committee, x.market, x.t0) == (l.committee, l.market, l.t0)) {
            v.push(l);
        }
    }
    v
}

/// The files of the lies seen, held to what each says.
fn lie_files(w: &Watch) -> Vec<(PathBuf, Lie)> {
    let Ok(rd) = std::fs::read_dir(&w.dir) else { return vec![] };
    rd.flatten()
        .filter(|x| x.file_name().to_str().is_some_and(|n| n.starts_with("lie-seen-") && n.ends_with(".json")))
        .filter_map(|x| Some((x.path(), read_json(&x.path().display().to_string()).ok()?)))
        .filter_map(|(p, v)| {
            let h = |k: &str| v.get(k).and_then(Value::as_str).and_then(|s| kpf_protocol::error::hex32(s).ok());
            let i = |k: &str| v.get(k).and_then(Value::as_i64);
            Some((p, Lie { committee: h("committee")?, market: h("market")?, t0: i("t0")?, g_bps: i("gBps")?, until: i("until")? }))
        })
        .collect()
}

/// Why the loop states no priced statement of its own on a position of `legs` (a lie seen of one of their committees
/// and markets: decision 208 as reviewed, R11), or `None`.
pub(super) fn lie_seen(w: &Watch, legs: &[kpf_protocol::cross::XLeg], now: i64) -> Option<String> {
    lies(w, now).into_iter().find(|l| legs.iter().any(|g| g.committee == l.committee && g.market == l.market)).map(|l| format!("a lie of the committee {} on the market {} was seen at DAA {} (a statement that stood again on it, beyond the feed): the loop states no priced statement there until DAA {} or a record of the committee's holds it (decisions 208 and 346 of docs/DESIGN-STAKE-CAP.md)", &to_hex(&l.committee)[..16], &to_hex(&l.market)[..16], l.t0, l.until))
}

/// A lie seen of the committee `committee` on the market `market` at `t0` marked (a file of the folder), of a leg of any
/// family (decision 265: an option's or a token's leg too).
pub(super) fn mark_lie_at(w: &Watch, committee: &[u8; 32], market: &[u8; 32], t0: i64, g_bps: i64, now: i64, why: &str) {
    let p = lie_path(w, committee, market, t0);
    if p.exists() {
        return;
    }
    let _ = write_json(&p, &json!({ "kind": "lie seen", "committee": to_hex(committee), "market": to_hex(market), "t0": t0, "gBps": g_bps, "until": now + LIE_DAA, "why": why }));
    println!("LIE SEEN: the committee {} on the market {} at DAA {t0}: {why}; the loop states no priced statement there for a day or until a record of the committee's holds it", &to_hex(committee)[..16], &to_hex(market)[..16]);
}

/// A lie that a record of the committee's holds, `LANDED_DEPTH` deep: every frozen statement of it is voided beside that
/// record, whoever sent it, so its mark ends (decision 346), and so does the loop's mark of an answer right of a
/// statement of that market and time (decision 246).
fn unmark_lie(w: &Watch, l: &Lie, r: &OLive<kpf_protocol::hold::Struck>) {
    for (p, x) in lie_files(w) {
        if (x.committee, x.market, x.t0) == (l.committee, l.market, l.t0) {
            let _ = std::fs::remove_file(p);
        }
    }
    w.rt.decided.borrow_mut().push((l.market, l.t0));
    println!("LIE RECORDED: the committee {} on the market {} at DAA {}: its record (DAA {} to {}) holds it, and every frozen statement of it is voided beside that record (decision 346 of docs/DESIGN-STAKE-CAP.md)", &to_hex(&l.committee)[..16], &to_hex(&l.market)[..16], l.t0, r.s.first, r.s.end);
}

/// The (time, leg) of each lie seen: the members' posts and the notes' attests of its time are read by `posts_pass`.
pub(super) fn lie_points(w: &Watch, now: i64) -> Vec<(i64, kpf_protocol::cross::XLeg)> {
    lies(w, now).into_iter().map(|l| (l.t0, kpf_protocol::cross::XLeg { market: l.market, committee: l.committee, ..kpf_protocol::cross::XLeg::none() })).collect()
}

/// Whether the loop's job watch disputes `st`, which stands again, for its wrong point `pt` (`Statement::named`).
pub(super) fn disputable(w: &Watch, st: &Statement, pt: i64, tk: &PosWithdraw) -> bool {
    w.jobs.contains(&"watch") && st.named(pt, tk.rows.len() as i64).is_some()
}

/// The statement of an entry that stands again on a position of either form: the position's legs and keys, the
/// statement, its words, and whether the loop judges it WRONG (with why).
fn stood_wrong(w: &Watch, obj: &BilateralObj) -> Option<(Bilateral, Statement, String)> {
    let (x, st, said) = match obj {
        BilateralObj::Statement { on, st, said } => (on.clone(), *st, said),
        BilateralObj::Either(EitherObj::Statement { on, st, said, .. }) => (on.x.clone(), *st, said),
        _ => return None,
    };
    if !st.may_freeze() {
        return None;
    }
    let tk = PosWithdraw::read(said)?;
    let verdict = match obj {
        BilateralObj::Statement { on, .. } => judged(w, on, &st, &tk).ok()?,
        BilateralObj::Either(EitherObj::Statement { on, .. }) => either::judged(w, on, &st, &tk).ok()?,
        _ => None,
    };
    // (Decision 364: a price of it that may still be disputed is, by the job watch, and not frozen.)
    verdict.filter(|(pt, _)| !disputable(w, &st, *pt, &tk)).map(|(pt, why)| (x, st, format!("{why} (point {pt})")))
}

/// The duties of the hold, each round.
#[allow(clippy::too_many_arguments)]
pub(super) fn duties(w: &Watch, node: &mut N, pool: &mut Vec<KeyUtxo>, all: &[Entry], now: i64, alarms: &mut Vec<String>, unfinished: &mut Vec<String>, retry: &mut Vec<u64>) {
    if w.jobs.contains(&"freeze") {
        freezes(w, node, pool, all, now, alarms, unfinished, retry);
    }
    if w.jobs.contains(&"void") || w.jobs.contains(&"thaw") {
        voids_and_thaws(w, node, pool, all, now, alarms, unfinished, retry);
    }
    // (Decision 249 of docs/DESIGN-STAKE-CAP.md, live run 57: the folder's charges and stakes listed at the node once a
    // round, in one request, where each file was asked alone, twice a round.)
    if w.jobs.contains(&"charge") || w.jobs.contains(&"decide") {
        let mut objs = cobjs(w, node);
        if adopted(w, node, &objs, now) {
            objs = cobjs(w, node);
        }
        if answer::came_back(w, node, now) {
            objs = cobjs(w, node);
        }
        // (Decision 250, live run 58: the one file given was a contest's receipt, and the loop said only that no file was
        // free, round after round. The loop's first round says each file given that it cannot open a contest with.)
        if w.jobs.contains(&"charge") && w.rt.round.get() <= 1 && w.a.has("judge-stake") {
            let (free, said) = openers(w, node, &objs, now);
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
    if (w.jobs.contains(&"decide") || w.jobs.contains(&"days")) && w.rt.round.get() % RECORDS_EVERY == 1 {
        day_tables(w, node, pool, now);
    }
}

/// Decision 345 of docs/DESIGN-STAKE-CAP.md (review SC2-4: a member's loop retired the tables of its own rolls alone, no
/// script retires one, and a table nobody retired let a quorum whose stakes were all withdrawn write a day's note): the
/// day tables of each committee the folder keeps a record of (`cfollow`), whoever rolled them, retired once their thirty
/// days are over; looked for in the loop's first round and every `RECORDS_EVERY` after.
fn day_tables(w: &Watch, node: &mut N, pool: &mut Vec<KeyUtxo>, now: i64) {
    for id in crate::cfollow::known_in(&w.dir) {
        let Some(n) = node.as_mut() else { return };
        let due = match crate::cfollow::days_due(n, w.net, &w.dir, &id, &[], now.max(0) as u64) {
            Ok(v) => v,
            Err(x) => {
                println!("the day tables of the committee {} whose thirty days are over were not looked for: {x}", &to_hex(&id)[..16]);
                continue;
            }
        };
        for d in due {
            let r = (|| -> R<OSigned> {
                let coin = coin_for(w, pool, 2 * kpf_protocol::thin::ORACLE_FEE)?;
                let b = cb::day_retire(&d, &[coin], &w.funder, crate::ocmds::rate(&w.a)?).map_err(e)?;
                println!("{}", crate::posts::day_retired_said(&d, w.net));
                sent_c(w, node, "day retire (the loop's)", &b, now, &mut vec![], true)
            })();
            if let Err(x) = r {
                println!("the day table of DAA {} was not retired this round: {x}", d.s.day);
            }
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

#[allow(clippy::too_many_arguments)]
fn freezes(w: &Watch, node: &mut N, pool: &mut Vec<KeyUtxo>, all: &[Entry], now: i64, alarms: &mut Vec<String>, unfinished: &mut Vec<String>, retry: &mut Vec<u64>) {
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
        freeze_one(w, node, pool, &en.path, &en.l.f, en.l.lib, &st, &why, &legs, x.t.g_bps, now, alarms, unfinished, retry, &freeze);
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
    /// The committees and markets of its legs: whose records void it (`records_read`).
    pub(super) legs: Vec<([u8; 32], [u8; 32])>,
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
                legs: match &en.l.obj {
                    BilateralObj::Frozen { of, .. } => match of.as_ref() {
                        BilateralObj::Statement { on, .. } => on.legs.iter().map(|l| (l.committee, l.market)).collect(),
                        BilateralObj::Either(EitherObj::Statement { on, .. }) => on.x.legs.iter().map(|l| (l.committee, l.market)).collect(),
                        _ => vec![],
                    },
                    _ => vec![],
                },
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
    if w.jobs.contains(&"void") && records_read(w, node, &held, &recs, now) {
        recs = records(w, node);
    }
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
                println!("thaw: {} waited {W_MAX} DAA with no record: it stands again, F {} KAS burned", h.path, fmt_kas(fr.f as i128));
                (h.thaw)(node, &s, landed, &coin)
            })();
            if let Err(x) = r {
                alarms.push(format!("the thaw of {} was not sent: {x}", h.path));
                unfinished.push(format!("the thaw of {}", h.path));
            }
        }
    }
}

/// How often the loop looks on chain for a record another key's slash wrote while a frozen statement waits for one.
const RECORDS_EVERY: u64 = 20;

/// The records of the committees of the frozen statements `held` that the folder holds none for (`recs`), read from the
/// chain, whoever sent the slashes that wrote them (decision 339 of docs/DESIGN-PQ.md, which closes decision 232's gap):
/// their files written into the folder, as `charge settle` writes one. The committees are followed in the loop's first
/// round and every `RECORDS_EVERY` after. Whether one was written.
fn records_read(w: &Watch, node: &mut N, held: &[Held], recs: &[(String, OLive<kpf_protocol::hold::Struck>)], now: i64) -> bool {
    if w.rt.round.get() % RECORDS_EVERY != 1 {
        return false;
    }
    let Some(n) = node.as_mut() else { return false };
    let mut ids: Vec<[u8; 32]> = held.iter().filter(|h| (h.record)(recs).is_none()).flat_map(|h| h.legs.iter().map(|(c, _)| *c)).collect();
    ids.sort_unstable();
    ids.dedup();
    let anchors: Vec<_> = w.a.all("committee").iter().filter_map(|f| crate::posts::committee_file(f, w.net)).collect();
    let mut wrote = false;
    for id in ids {
        let f = crate::cfollow::follow(n, w.net, &w.dir, &id, &anchors, &[], now.max(0) as u64);
        for r in f.records.iter().filter(|r| !recs.iter().any(|(_, x)| x.op == r.op)) {
            let o = OObj::C(CObj::Struck(r.s));
            let file = crate::files::ObjFile { op: r.op, amount: r.value, daa: Some(r.daa), covenant_id: r.id.unwrap_or_default(), redeem: o.redeem() };
            let p = object_path(w, &r.op, &o);
            if !p.exists() && write_json(&p, &crate::ocmds::obj_file_json(&file, &o, w.net)).is_ok() {
                println!("void: a record of the committee {} read from the chain (the market {}, DAA {} to {}): {}", &to_hex(&id)[..16], &to_hex(&r.s.market)[..16], r.s.first, r.s.end, p.display());
                wrote = true;
            }
        }
    }
    wrote
}

/// The file of the object `o` standing at `op` in the loop's folder, named as the commands name what they write; by its
/// transaction's whole id where that name is another output's (eight digits of an id can be ground by whoever makes the
/// transaction, and what the file hides the loop would not know).
pub(super) fn object_path(w: &Watch, op: &TransactionOutpoint, o: &OObj) -> PathBuf {
    let id = op.transaction_id.to_string();
    let named = |tag: &str| w.dir.join(format!("{tag}-out{}-{}.json", op.index, o.kind().replace(' ', "-")));
    let p = named(&id[..8]);
    match crate::files::ObjFile::load(&p.display().to_string()) {
        Ok(f) if f.op != *op => named(&id),
        _ => p,
    }
}

/// A statement that stands again on a position of the loop's keys, the other side's, judged WRONG (`why`) by its family's
/// judging at the feed alone (decision 254), of any family (decision 265): frozen before its stater may apply it, F of
/// its bond back to the funder, its legs' committees and markets (`legs`) marked "lie seen" with the tolerance `g_bps`;
/// `freeze` builds and sends it on the copy and the coin given. Too late is said.
#[allow(clippy::too_many_arguments)]
pub(super) fn freeze_one(w: &Watch, node: &mut N, pool: &mut Vec<KeyUtxo>, path: &str, f: &crate::files::ObjFile, lib: [u8; 32], st: &Statement, why: &str, legs: &[([u8; 32], [u8; 32])], g_bps: i64, now: i64, alarms: &mut Vec<String>, unfinished: &mut Vec<String>, retry: &mut Vec<u64>, freeze: &dyn Fn(&mut N, &LibScript, u64, &KeyUtxo) -> R<()>) {
    let Some(landed) = f.daa else { return };
    let from = st.applies_from(landed as i64);
    if now >= from {
        alarms.push(format!("a statement that stands again on your position ({path}) is judged WRONG ({why}) and may be applied from DAA {from}: too late to freeze it before its stater may apply it"));
        return;
    }
    for (committee, market) in legs {
        mark_lie_at(w, committee, market, st.t0, g_bps, now, why);
    }
    // (Decision 365: no freeze before half a dispute period of its standing again.)
    let due = landed as i64 + st.freeze_age();
    if now < due {
        println!("freeze: {path} stood again WRONG ({why}): it may be frozen from DAA {due}, and is then");
        retry.push(due as u64);
        return;
    }
    // (Decision 253: a freeze of the loop's, or another's, waiting at the node holds it: left to it, said.)
    if let Some(who) = super::ladder::left_to(w, node, f, Bound::Before(from)) {
        println!("freeze: {path} is spent by {who} waiting at the node (a freeze): looked at again once it lands or leaves");
        return;
    }
    let r = (|| -> R<()> {
        let s = script(w, &lib, "KpfStmtHold", node).map_err(|x| format!("{x} (a library of 90 names or fewer holds no hold: decision 225)"))?;
        let coin = coin_for(w, pool, st.bond + 2 * kpf_protocol::thin::ORACLE_FEE)?;
        println!("freeze: {path} stood again WRONG ({why}): frozen with F {} KAS back to the funder before its stater may apply it (DAA {from}); a record of a refuted price voids it, else it thaws in thirty days", fmt_kas(st.bond as i128));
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
pub(super) fn kept_c(w: &Watch, node: &N, sg: &OSigned, now: i64) {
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
pub(super) fn sent_c(w: &Watch, node: &mut N, title: &str, b: &OBuilt, now: i64, retry: &mut Vec<u64>, again: bool) -> R<OSigned> {
    let sg = crate::fees::sign_due(&send_args(w), node, b, &w.keys)?;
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
            let mut sg2 = b2.sign(&w.keys).map_err(e)?;
            // (Twice it or as much as --fee-max lets it, where that is more than it: decision 450.)
            let most = crate::fees::most_rate(&send_args(w), sg2.mass.priority_mass)?;
            if b2.rate > most && most > paid {
                b2.rate = most;
                sg2 = b2.sign(&w.keys).map_err(e)?;
            }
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
            w.rt.sent.borrow_mut().retain(|t| t.id().to_string() != id);
            sg2
        }
    };
    kept_c(w, node, &sg, now);
    w.rt.spent.borrow_mut().extend(sg.tx.inputs.iter().map(|i| i.previous_outpoint));
    w.rt.change.borrow_mut().extend(change_of(w, &sg));
    // (Kept as every send of the loop's is: one the node drops gives back its coin and takes back its change, which no
    // later send is built on: `reconcile`, decision 343 of docs/DESIGN-STAKE-CAP.md.)
    if node.is_some() && w.a.has("submit") {
        w.rt.sent.borrow_mut().push(sg.tx.clone());
    }
    Ok(sg)
}

pub(super) fn marker(w: &Watch, name: String) -> PathBuf {
    w.dir.join(name)
}

/// The id of the signed send `sg` for a mark of it (`posts::mark_sent`): none of a dry run.
pub(super) fn sent_id(w: &Watch, node: &N, sg: &OSigned) -> Option<String> {
    (node.is_some() && w.a.has("submit")).then(|| sg.tx.id().to_string())
}

/// The stake a charge of the loop's names (decision 339 of docs/DESIGN-PQ.md): a member's place, or an exit known of the
/// struck family.
enum At {
    Member(usize),
    Exit(OLive<Exit>),
}

/// Every stake of the key `key` that a signed price of the time `t0` charges (decision 348 of docs/DESIGN-STAKE-CAP.md:
/// a key may hold two places, and one was charged, that of the lowest bar, so a liar lost its least stake alone), with what
/// tells it from every other (`StakeTerms::born`) and what a contest of its charge must bring (`atStake`): each member's
/// place whose signature counts at that time, then each exit whose signature counted there.
fn stakes_of(c: &Committee, exits: &[OLive<Exit>], key: &[u8; 32], t0: i64) -> Vec<(At, i64, i64)> {
    let places = (0..c.members.len()).filter(|i| c.members[*i].taken() && c.members[*i].key == *key).filter_map(|i| Some((At::Member(i), if c.p.struck() { c.terms(i).born } else { i as i64 }, c.charged_at(i, t0).ok()?)));
    places.chain(exits.iter().filter(|x| x.s.key == *key).filter_map(|x| Some((At::Exit(x.clone()), x.s.terms().born, x.s.charged_at(t0).ok()?)))).collect()
}

/// The mark of the loop's charge of the lie `l` against the stake `born` of the key `key`: the committee and the market
/// are in its name (decision 344 of docs/DESIGN-STAKE-CAP.md, review SC2-3: a lie on two markets at one time was charged
/// on one), and the stake.
fn charge_mark(w: &Watch, l: &Lie, key: &[u8; 32], born: i64) -> PathBuf {
    marker(w, format!("charge-{}-{}-{}-{}-{born}.sent", &to_hex(&l.committee)[..16], &to_hex(&l.market)[..16], &to_hex(key)[..16], l.t0))
}

/// The marks of the loop's charges, each with what it says (`posts::mark_sent`: the charge's id, its tolerance).
pub(super) fn charge_marks(w: &Watch) -> Vec<(PathBuf, Value)> {
    let Ok(rd) = std::fs::read_dir(&w.dir) else { return vec![] };
    rd.flatten()
        .filter(|x| x.file_name().to_str().is_some_and(|n| n.starts_with("charge-") && !n.starts_with("charge-ended-") && n.ends_with(".sent")))
        .filter_map(|x| Some((x.path(), read_json(&x.path().display().to_string()).ok()?)))
        .collect()
}

/// Decision 343 of docs/DESIGN-STAKE-CAP.md (review SC2-2): the loop's charges against the committee `id` that the node
/// holds waiting no more. One whose id has an output, or whose filing the committee's own steps show (`Followed::landed`),
/// landed, and its mark stands for good; one with neither was dropped (whatever spent the committee's output first): its
/// mark ends, the judge stake held for it is free, and the job charge files it again. One dropped before is an alarm.
fn charges_dropped(w: &Watch, node: &mut N, id: &[u8; 32], known: &Followed, now: i64, alarms: &mut Vec<String>) {
    if !known.standing {
        return;
    }
    let head = format!("charge-{}-", &to_hex(id)[..16]);
    let mut left: Vec<(PathBuf, Value, [u8; 32])> = vec![];
    for (p, v) in charge_marks(w) {
        if !p.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.starts_with(&head)) || crate::posts::mark_at(&p, node, now) != crate::posts::Mark::Left {
            continue;
        }
        if let Some(cid) = v["charge"].as_str().and_then(|h| kpf_protocol::error::hex32(h).ok()) {
            left.push((p, v, cid));
        }
    }
    if left.is_empty() {
        return;
    }
    let Some(n) = node.as_mut() else { return };
    let ids: Vec<[u8; 32]> = left.iter().map(|(_, _, c)| *c).collect();
    let Ok(under) = n.under(&ids, &[], None) else { return };
    for (p, mut v, cid) in left {
        let hex = to_hex(&cid);
        if known.landed.contains(&hex) || under.iter().any(|u| u.covenant_id.map(|h| h.as_bytes()) == Some(cid)) {
            v["landed"] = json!(true);
            let _ = write_json(&p, &v);
            continue;
        }
        let drops = crate::posts::mark_dropped(&p);
        if let Some(h) = v["held"].as_str() {
            let _ = std::fs::remove_file(w.dir.join(h));
        }
        let line = format!("the charge {} of the loop's left the node and nothing stands under its id: another spend of the committee's output landed first; dropped {drops} time(s), sent again (decision 343 of docs/DESIGN-STAKE-CAP.md)", &hex[..16]);
        if drops > 1 {
            alarms.push(line);
        } else {
            println!("charge: {line}");
        }
    }
}

/// Whether the loop's own feed says that the price `price` of `market` at `t0` was false, beyond `g_bps` and the loop's
/// margin of every reading it has of that time; `None` where it has none.
pub(super) fn own_says_false(w: &Watch, market: &[u8; 32], t0: i64, price: i64, g_bps: i64) -> Option<bool> {
    let feed = lines(w, market, i64::MAX, t0)?;
    Some(feed.iter().all(|f| *f > 0 && ((price - f).abs() as i128) * 10_000 > (g_bps + w.margin_bps) as i128 * *f as i128))
}

/// Job charge (with `posts_pass`): the members whose signed price of a lie seen of `committee` (`records`: its posts and
/// the notes' attests read this round) lies beyond the feed by more than the tolerance, each charged once, the charge's
/// bond the funder's and its author the funder (a refuted charge pays it the bond and a tenth). The committee is the one
/// followed on chain, or as the round's own sends left it (decision 253).
///
/// Decision 252 of docs/DESIGN-STAKE-CAP.md (live run 58: three charges and one judge stake, live run 57's receipt, so
/// none contested; 3 KAS of bonds burned): a member is charged only where a free judge stake of the loop's, aged, of at
/// least what a contest of it must bring and held for no other charge of the loop's, is left to contest it, and that
/// stake is held for it until its contest. The heaviest liars first, the members whose emptying ends the lie (5.8), each
/// with the least stake that fits it; a member left uncharged is said, with what ends the lie.
///
/// Decision 339 of docs/DESIGN-PQ.md: a liar's exits (it left, was outbid, forfeited itself or was slashed on another
/// market) are charged where no record holds the lie yet: one record voids it. A lie a record holds ends here
/// (`unmark_lie`).
#[allow(clippy::too_many_arguments)]
pub(super) fn charge_pass(w: &Watch, node: &mut N, pool: &mut Vec<KeyUtxo>, committee: &[u8; 32], records: &[kpf_protocol::post::Record], now: i64, alarms: &mut Vec<String>, known: Option<&Followed>) {
    if !w.jobs.contains(&"charge") {
        return;
    }
    let followed = known.and_then(|f| f.c.as_ref());
    if let Some(f) = known {
        charges_dropped(w, node, committee, f, now, alarms);
    }
    for l in lies(w, now).into_iter().filter(|l| l.committee == *committee) {
        if let Some(r) = known.and_then(|f| f.records.iter().find(|r| holds_lie(&r.s, &l) && r.daa as i64 + LANDED_DEPTH <= now)) {
            unmark_lie(w, &l, r);
            continue;
        }
        if lines(w, &l.market, i64::MAX, l.t0).is_none() {
            alarms.push(format!("a lie seen on the market {} at DAA {}: no reading of that time in the feed log, so no member is charged", &to_hex(&l.market)[..16], l.t0));
            continue;
        }
        let exits: Vec<OLive<Exit>> = known.map(|f| f.exits.iter().map(|x| exit_now(w, x)).collect()).unwrap_or_default();
        let mut covered: Option<bool> = None;
        // (The stakes whose key's signed price of the lie lies beyond the feed and that are not charged yet: the
        // signature, the stake it charges, the bar of its contest, the member's weight (none of an exit), and the mark.)
        let mut liars: Vec<(&kpf_protocol::post::Record, At, i64, i64, PathBuf)> = vec![];
        let mut keys: Vec<[u8; 32]> = vec![];
        for r in records.iter().filter(|r| r.market == l.market && r.sp.t0 == l.t0) {
            if keys.contains(&r.sp.key) || own_says_false(w, &l.market, l.t0, r.sp.price, l.g_bps) != Some(true) {
                continue;
            }
            keys.push(r.sp.key);
            let Some(c) = followed else {
                alarms.push(format!("the member {} signed {} KAS of the market {} at DAA {}, beyond the feed: it is not charged, the committee is not followed (give --committee FILE)", &to_hex(&r.sp.key)[..16], fmt_kas(r.sp.price as i128), &to_hex(&l.market)[..16], l.t0));
                continue;
            };
            let stakes = stakes_of(&c.s, &exits, &r.sp.key, l.t0);
            let any = stakes.iter().any(|(at, _, _)| matches!(at, At::Member(_)));
            let mut exit = false;
            for (at, born, bar) in stakes {
                let mark = charge_mark(w, &l, &r.sp.key, born);
                let sent = crate::posts::mark_at(&mark, node, now) != crate::posts::Mark::None;
                match &at {
                    At::Member(_) if sent => {}
                    At::Member(i) => {
                        let wt = c.s.members[*i].weight;
                        liars.push((r, at, bar, wt, mark));
                    }
                    At::Exit(_) => {
                        exit |= sent;
                        if !sent && !*covered.get_or_insert_with(|| known.is_some_and(|f| f.records.iter().any(|r| holds_lie(&r.s, &l))) || record_of(w, node, &l).is_some()) {
                            exit = true;
                            liars.push((r, at, bar, 0, mark));
                        }
                    }
                }
            }
            if !any && !exit {
                gone_member(w, node, &r.sp.key, &l, alarms);
            }
        }
        let Some(c) = followed else { continue };
        if liars.is_empty() {
            continue;
        }
        // (The heaviest members first, of one weight by their places; the exits last.)
        liars.sort_by_key(|(r, at, bar, wt, _)| (std::cmp::Reverse(*wt), std::cmp::Reverse(*bar), if let At::Member(i) = at { *i } else { usize::MAX }, r.sp.key));
        let weights: Vec<i64> = liars.iter().map(|(_, _, _, wt, _)| *wt).filter(|wt| *wt > 0).collect();
        let (to_empty, _) = crate::risk_cmds::to_empty_of(&c.s, &weights);
        let p = c.s.p.charge;
        let jm = p.judge;
        let objs = cobjs(w, node);
        let (mut free, said) = openers(w, node, &objs, now);
        free.retain(|o| held_for(w, &o.s.op, now).is_none());
        let mut cur = chained(w, c);
        let (mut charged, mut short) = (0usize, vec![]);
        for (r, at, bar, _, mark) in liars {
            let who = match &at {
                At::Member(i) => format!("member {i}"),
                At::Exit(x) => format!("the exit {}:{}", &x.op.transaction_id.to_string()[..16], x.op.index),
            };
            let Some(k) = fitting(&free, &jm, bar, now) else {
                short.push(format!("{who} ({} KAS)", fmt_kas(bar as i128)));
                continue;
            };
            let opener = free.remove(k);
            let res = (|| -> R<OSigned> {
                let coin = coin_for(w, pool, p.bond + kpf_protocol::hold::RECORD_VALUE + KAS_MARGIN)?;
                let stake = match &at {
                    At::Member(i) => Staked::Member(&cur, *i),
                    At::Exit(x) => Staked::Exit(x),
                };
                let (b, ch, cid) = cb::charge(&stake, &l.market, &r.sp, w.funder, &[coin], &w.funder, crate::ocmds::rate(&w.a)?).map_err(e)?;
                println!("charge: {who} ({}) signed {} KAS of the market {} at DAA {}, beyond the feed: charged with a bond of {} KAS (the charge {}); its contest, a minute after it lands, takes the judge stake {} ({} KAS), held for it (decision 252)", &to_hex(&r.sp.key)[..16], fmt_kas(r.sp.price as i128), &to_hex(&l.market)[..16], l.t0, fmt_kas(ch.p.bond as i128), &to_hex(&cid.as_bytes())[..16], opener.path, fmt_kas(opener.s.value as i128));
                let sg = sent_c(w, node, "charge create (the loop's job charge)", &b, now, &mut vec![], false)?;
                let held = held_mark(w, &opener.s.op);
                crate::posts::mark_sent(&mark, sent_id(w, node, &sg), now, json!({ "charge": to_hex(&cid.as_bytes()), "gBps": l.g_bps, "held": held.file_name().and_then(|n| n.to_str()) }));
                let _ = std::fs::write(held, format!("{} {}\n", to_hex(&cid.as_bytes()), now + ch.p.daa + 2 * LANDED_DEPTH));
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
                    println!("charge: {who} is charged once the loop's own transaction that spends its stake's output lands: {x}");
                    free.push(opener);
                }
                Err(x) => {
                    alarms.push(format!("the charge of the key {} ({who}, a lie of DAA {}) was not sent: {x}", &to_hex(&r.sp.key)[..16], l.t0));
                    free.push(opener);
                }
            }
        }
        if short.is_empty() {
            continue;
        }
        let who = short.join(", ");
        let line = format!("the lie of DAA {} on the market {}: {who} not charged: no free judge stake of the loop's, aged {} DAA and at least what a contest must bring{}, is left to contest it, and a charge nobody contests lapses and burns its bond of {} KAS (decision 252 of docs/DESIGN-STAKE-CAP.md). {to_empty} member(s) emptied end the lie (5.8), {charged} charged this round{}. Give --judge-stake FILE (`charge stake`, aged before the charge), or charge and contest by hand (`charge create`, `charge contest`){}", l.t0, &to_hex(&l.market)[..16], jm.p.age, if p.struck { " (what the member joined with, in brackets)" } else { " (the member's stake, in brackets)" }, fmt_kas(p.bond as i128), if p.struck { "; one refuted charge writes the record that voids its frozen statements" } else { "" }, if said.is_empty() { String::new() } else { format!("; of the files given: {}", said.join("; ")) });
        let key = format!("{}-{}-{who}", to_hex(&l.market), l.t0);
        if w.rt.charges_told.borrow_mut().insert(key) {
            alarms.push(line);
        } else {
            println!("charge: {line}");
        }
    }
}

/// Whether the record `r` is of the lie's committee and market and holds its time.
pub(super) fn holds_lie(r: &kpf_protocol::hold::Struck, l: &Lie) -> bool {
    r.committee == l.committee && r.market == l.market && (r.first..=r.end).contains(&l.t0)
}

/// The record of the folder or of `--sync-dir` that stands and holds the lie `l`, with its file.
fn record_of(w: &Watch, node: &mut N, l: &Lie) -> Option<(String, OLive<kpf_protocol::hold::Struck>)> {
    records(w, node).into_iter().find(|(_, r)| holds_lie(&r.s, l))
}

/// Decision 258 of docs/DESIGN-STAKE-CAP.md (live run 59, finding 8): the key `key` signed the lie `l`, holds no member of
/// the committee followed, and no exit of it is charged (`stake_of`: none is known whose signature counted then, or a
/// record holds the lie already). Said once a process: where a record of the folder (or of `--sync-dir`) of the lie's
/// committee and market, standing, holds its time, a plain line, since that record voids the lie's frozen statements;
/// else an alarm that says what is left to do by hand.
fn gone_member(w: &Watch, node: &mut N, key: &[u8; 32], l: &Lie, alarms: &mut Vec<String>) {
    if !w.rt.charges_told.borrow_mut().insert(format!("gone-{}-{}-{}", to_hex(key), to_hex(&l.market), l.t0)) {
        return;
    }
    let who = &to_hex(key)[..16];
    match record_of(w, node, l) {
        Some((p, r)) => println!("charge: the key {who} signed the lie of DAA {} and holds no member now: the record {p} (DAA {} to {}) holds that time, so every frozen statement of the lie on the market {} is voided beside it (the job void), and what is left of its stake signs no more: no charge (decision 258)", l.t0, r.s.first, r.s.end, &to_hex(&l.market)[..16]),
        None => alarms.push(format!("the key {who} signed the lie of DAA {} and holds no member now, no record of the folder holds that time, and no exit of it whose signature counted then is known to the loop (it reads those the node still gives): its exit is charged by hand (`charge create --exit FILE --signed-price FILE`), or a record of this lie is had by charging its other signers. Said once (decision 258 of docs/DESIGN-STAKE-CAP.md)", l.t0)),
    }
}

/// Whether a send's refusal is a send of the loop's own committee family still waiting at the node that spends what it
/// spends (`sent_c`'s words): said in a plain line and tried again (decision 253).
pub(super) fn own_waits(x: &str) -> bool {
    x.contains("the loop's own transaction") && x.contains("waiting at the node")
}

/// The committee `c` as the loop's own sends of this round left it (decision 253: the next send of the committee family
/// goes on the output the last wrote, waiting at the node), else `c` as the chain lists it.
fn chained(w: &Watch, c: &OLive<Committee>) -> OLive<Committee> {
    let Some(id) = c.id else { return c.clone() };
    w.rt.committees.borrow().get(&id.as_bytes()).filter(|(r, _)| *r == w.rt.round.get()).map(|(_, x)| x.clone()).unwrap_or_else(|| c.clone())
}

/// The exit `x` as the loop's own sends of this round left it, else as the chain lists it.
fn exit_now(w: &Watch, x: &OLive<Exit>) -> OLive<Exit> {
    let Some(id) = x.id else { return x.clone() };
    w.rt.exits.borrow().get(&(id.as_bytes(), x.s.terms().born)).filter(|(r, _)| *r == w.rt.round.get()).map(|(_, y)| y.clone()).unwrap_or_else(|| x.clone())
}

/// The committee the signed send `sg` wrote, spending `before`: kept as the round's (`chained`), and given back; an exit
/// of the struck family it wrote is kept too (`exit_now`).
fn chain_kept(w: &Watch, sg: &OSigned, before: &OLive<Committee>) -> Option<OLive<Committee>> {
    let id = before.id?;
    for (k, o, h) in &sg.created {
        if let OObj::C(CObj::Exit(x)) = o {
            if x.charge.struck {
                let live = OLive { s: *x, value: sg.tx.outputs[*k].value, id: Some(*h), op: TransactionOutpoint { transaction_id: sg.tx.id(), index: *k as u32 }, daa: 0 };
                w.rt.exits.borrow_mut().insert((h.as_bytes(), x.terms().born), (w.rt.round.get(), live));
            }
        }
    }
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
pub(super) struct Opener {
    pub(super) path: String,
    pub(super) s: OLive<Js>,
}

/// The mark of a judge stake a contest or an answer of the loop's took, by its file's name.
pub(super) fn used_mark(w: &Watch, path: &str) -> PathBuf {
    marker(w, format!("judge-stake-used-{}.sent", Path::new(path).file_name().and_then(|n| n.to_str()).unwrap_or("stake")))
}

/// The mark of a judge stake held for a charge of the loop's until its contest (decision 252), by the stake's output:
/// the charge's id and the DAA it holds to (the charge's window and two minutes after its send).
pub(super) fn held_mark(w: &Watch, op: &TransactionOutpoint) -> PathBuf {
    marker(w, format!("judge-stake-held-{}-{}.sent", &op.transaction_id.to_string()[..16], op.index))
}

/// The charge (its id in hex) the stake of the output `op` is held for at `now`, where one is.
pub(super) fn held_for(w: &Watch, op: &TransactionOutpoint, now: i64) -> Option<String> {
    let t = std::fs::read_to_string(held_mark(w, op)).ok()?;
    let mut it = t.split_whitespace();
    let cid = it.next()?.to_string();
    let until: i64 = it.next()?.parse().ok()?;
    (now < until).then_some(cid)
}

/// The judge stakes the loop holds free: each `--judge-stake FILE` and each free stake of its folder (`objs`: a receipt
/// its pools paid back, decision 251), as the node lists them, of a key the loop signs with (the owner signs a contest),
/// none a contest or an answer of the loop's took; and why each file given is none of them (decision 250). One that a
/// contest or an answer took, that the node dropped, stands still and is free again (decision 343).
pub(super) fn openers(w: &Watch, node: &mut N, objs: &[(String, crate::files::ObjFile, OObj)], now: i64) -> (Vec<Opener>, Vec<String>) {
    let mut v: Vec<Opener> = vec![];
    let mut said = vec![];
    let take = |node: &mut N, p: String, s: OLive<Js>, given: bool, v: &mut Vec<Opener>, said: &mut Vec<String>| {
        if v.iter().any(|o| o.s.op == s.op) {
            return;
        }
        let why = if let Some(x) = crate::ccmds::not_free_said(&s.s) {
            Some(x)
        } else if !w.keys.has(&s.s.owner) {
            Some(format!("a stake of {}, a key the loop does not sign with (its owner signs a contest)", p2pk_address(&s.s.owner, w.net)))
        } else if used(w, node, &p, &s.op, now) {
            Some("taken by a contest or an answer of the loop's".to_string())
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
            Ok(s) => take(node, p.to_string(), s, true, &mut v, &mut said),
            Err(x) => said.push(format!("{p}: {x}")),
        }
    }
    for (p, f, o) in objs {
        if let OObj::Stake(s) = o {
            take(node, p.clone(), live_c(f, s.clone()), false, &mut v, &mut said);
        }
    }
    (v, said)
}

/// Whether a contest or an answer of the loop's took the judge stake of the file `path`, its output `op` standing at the
/// node: not one whose transaction the node dropped.
fn used(w: &Watch, node: &mut N, path: &str, op: &TransactionOutpoint, now: i64) -> bool {
    let m = used_mark(w, path);
    match crate::posts::mark_at(&m, node, now) {
        crate::posts::Mark::None => false,
        crate::posts::Mark::Sent => true,
        crate::posts::Mark::Left => {
            // (Listed after the node held the transaction no more: the stake it would have spent stands, so it was
            // dropped.)
            let stands = node.as_mut().zip(crate::files::ObjFile::load(path).ok()).and_then(|(n, f)| n.utxos(&[p2sh_address(&f.redeem, w.net)]).ok()).is_some_and(|l| l.iter().any(|u| u.op == *op));
            if stands {
                // (A contest's stake goes on being held for its charge while that can be contested: decision 252.)
                let v = read_json(&m.display().to_string()).unwrap_or(Value::Null);
                if let (Some(cid), Some(until)) = (v["charge"].as_str(), v["until"].as_i64().filter(|u| now < *u)) {
                    let _ = std::fs::write(held_mark(w, op), format!("{cid} {until}\n"));
                }
                crate::posts::mark_dropped(&m);
                answer::dropped(w, op);
            }
            !stands
        }
    }
}

/// Of `free`, the stake a contest of a charge of `at_stake` under the judge `jm`, landing at `born` or after, takes: of
/// that judge, aged by `born`, at least `at_stake`; the least of them, so that the larger are left to heavier members.
fn fitting(free: &[Opener], jm: &JudgeMarket, at_stake: i64, born: i64) -> Option<usize> {
    free.iter().enumerate().filter(|(_, o)| o.s.s.m == *jm && o.s.daa as i64 + jm.p.age <= born && o.s.value as i64 >= at_stake).min_by_key(|(_, o)| (o.s.value, o.path.clone())).map(|(k, _)| k)
}

/// What a transaction of the committee family needs beyond its bond: its fee, at the most.
pub(super) const KAS_MARGIN: i64 = 100_000_000;

/// The folder's charges and judge stakes, live (at the node where there is one, all in one request: decision 249):
/// their files.
pub(super) fn cobjs(w: &Watch, node: &mut N) -> Vec<(String, crate::files::ObjFile, OObj)> {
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

pub(super) fn live_c<T>(f: &crate::files::ObjFile, s: T) -> OLive<T> {
    OLive { s, value: f.amount, id: (f.covenant_id != kaspa_consensus_core::Hash::default()).then_some(f.covenant_id), op: f.op, daa: f.daa.unwrap_or(0) }
}

/// Job charge: each pending charge of the loop's (its author the funder) contested once with a judge stake the loop
/// holds free (`openers`: of `--judge-stake FILE`, or of its folder, decision 251), of the charge's judge block, aged
/// before the charge and at least the stake charged: the one held for that charge where there is one, else the least that
/// fits of those held for none (decision 252). A charge somebody else contested first is followed (`adopted`).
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
        if f.daa.is_none() {
            continue;
        }
        match crate::posts::mark_at(&mark, node, now) {
            crate::posts::Mark::None => {}
            crate::posts::Mark::Sent => continue,
            // (Decision 343: the contest waits at the node no more. Listed after that, the charge pending still stands:
            // the contest was dropped, and is sent again.)
            crate::posts::Mark::Left => {
                let stands = node.as_mut().and_then(|n| n.utxos(&[p2sh_address(&f.redeem, w.net)]).ok()).is_some_and(|l| l.iter().any(|u| u.op == f.op));
                if !stands {
                    continue;
                }
                let drops = crate::posts::mark_dropped(&mark);
                let line = format!("the contest of the charge {p} left the node and the charge stands uncontested: dropped {drops} time(s), sent again (decision 343 of docs/DESIGN-STAKE-CAP.md)");
                if drops > 1 {
                    alarms.push(line);
                } else {
                    println!("contest: {line}");
                }
            }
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
        let (stakes, said) = free.get_or_insert_with(|| openers(w, node, objs, now));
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
            let sg = sent_c(w, node, "charge contest (the loop's job charge)", &b, now, retry, true)?;
            crate::posts::mark_sent(&mark, sent_id(w, node, &sg), now, json!({}));
            crate::posts::mark_sent(&used_mark(w, &opener.path), sent_id(w, node, &sg), now, json!({ "charge": cid, "until": ch.daa as i64 + ch.s.p.daa }));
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
pub(super) fn own_spending(w: &Watch, op: &TransactionOutpoint, now: i64) -> Option<(String, i64)> {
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

/// `own_spending`, of a send the node still holds waiting, or may still have listed since (decision 343: a verdict, a
/// settle or an answer the node dropped was waited for a minute).
pub(super) fn own_waiting(w: &Watch, node: &mut N, op: &TransactionOutpoint, now: i64) -> Option<(String, i64)> {
    let (id, at) = own_spending(w, op, now)?;
    let left = now >= at + crate::posts::DROP_GRACE && node.as_mut().is_some_and(|n| n.waiting(&id) == Ok(false));
    (!left).then_some((id, at))
}

/// Whether the loop sees to the charge `ch`: one it brought (its author the funder), or, of a member's loop, one on its
/// member's key and market (decision 349 of docs/DESIGN-STAKE-CAP.md).
fn sees_to(w: &Watch, ch: &Charge) -> bool {
    ch.pay_key == w.funder || w.ans.defends(ch)
}

/// Decision 339 of docs/DESIGN-PQ.md: the loop's charges that somebody else moved (a liar contests its own charge first, a
/// staker answers it, anyone delivers a verdict) are followed by their covenant id, in one request for all of them: what
/// a transaction made of each (`committee_read::charge_step`: the contested charge, the dispute, the receipts, the
/// decided charge, the pool) is written into the folder as the commands write it, and the job decide goes on from there.
/// Before, the loop looked for the charge at the address it knew, did not find it, and delivered no verdict. `objs`: the
/// folder's charges and stakes that stand. Whether a file was written.
pub(super) fn adopted(w: &Watch, node: &mut N, objs: &[(String, crate::files::ObjFile, OObj)], now: i64) -> bool {
    if node.is_none() {
        return false;
    }
    let Ok(rd) = std::fs::read_dir(&w.dir) else { return false };
    let mut ids: Vec<[u8; 32]> = vec![];
    for p in rd.flatten().map(|x| x.path().display().to_string()).filter(|p| p.ends_with("-charge.json")) {
        let Ok(f) = crate::files::ObjFile::load(&p) else { continue };
        let Ok(OObj::C(CObj::Charge(ch))) = OObj::decode(&f.redeem) else { continue };
        let cid = f.covenant_id;
        if !sees_to(w, &ch) || cid == kaspa_consensus_core::Hash::default() || ids.contains(&cid.as_bytes()) || ended_mark(w, &cid.as_bytes()).exists() {
            continue;
        }
        // (It stands as the folder knows it, and with its dispute where it has one.)
        let stands = objs.iter().find_map(|(_, g, o)| match o {
            OObj::C(CObj::Charge(c)) if g.covenant_id == cid => Some(c.status),
            _ => None,
        });
        let disputed = objs.iter().any(|(_, g, o)| g.covenant_id == cid && matches!(o, OObj::Stake(s) if s.status == kpf_protocol::judge::STATUS_DISPUTE));
        if stands.is_some_and(|s| s != CHARGE_CONTESTED || disputed) || own_waiting(w, node, &f.op, now).is_some() {
            continue;
        }
        ids.push(cid.as_bytes());
    }
    if ids.is_empty() {
        return false;
    }
    let Some(n) = node.as_mut() else { return false };
    let Ok(listed) = n.under(&ids, &[], None) else { return false };
    let mut wrote = false;
    for id in ids {
        let under: Vec<_> = listed.iter().filter(|u| u.covenant_id.map(|h| h.as_bytes()) == Some(id)).collect();
        // (Nothing under its id: settled, or not landed yet; not asked again once an hour passed since the loop sent it.)
        if under.is_empty() {
            let sent = objs_sent(w, &id);
            if sent.is_none_or(|at| now > at + ENDED_AFTER) {
                let _ = std::fs::write(ended_mark(w, &id), "nothing under its id\n");
            }
            continue;
        }
        let mut txs: Vec<(u64, kaspa_consensus_core::tx::TransactionId)> = under.iter().map(|u| (u.daa, u.op.transaction_id)).collect();
        txs.sort_unstable_by_key(|(d, t)| (*d, t.to_string()));
        txs.dedup();
        for (daa, txid) in txs {
            let Ok(Some(t)) = n.accepted_at(daa, &txid) else { continue };
            for (k, o) in kpf_protocol::committee_read::charge_step(&t.tx, &t.landed, &t.amounts) {
                let op = TransactionOutpoint { transaction_id: txid, index: k };
                let Some(u) = under.iter().find(|u| u.op == op) else { continue };
                let p = object_path(w, &op, &o);
                if p.exists() {
                    continue;
                }
                let f = crate::files::ObjFile { op, amount: u.amount, daa: Some(u.daa), covenant_id: kaspa_consensus_core::Hash::from_bytes(id), redeem: o.redeem() };
                if write_json(&p, &crate::ocmds::obj_file_json(&f, &o, w.net)).is_ok() {
                    println!("charge: {} of the loop's charge {}, which another's transaction {} wrote, read from the chain: {}", match &o { OObj::C(_) => "the state", _ => "the judge's object" }, &to_hex(&id)[..16], &txid.to_string()[..16], p.display());
                    wrote = true;
                }
            }
        }
    }
    wrote
}

/// How long after the loop sent a charge nothing under its id says it ended: an hour.
const ENDED_AFTER: i64 = 36_000;

/// The mark of a charge of the loop's under whose id nothing stands any more.
fn ended_mark(w: &Watch, cid: &[u8; 32]) -> PathBuf {
    marker(w, format!("charge-ended-{}.sent", &to_hex(cid)[..16]))
}

/// The DAA the loop sent the charge of id `cid` at, where the folder's records of its sends say it (`CSENT`, by the
/// charge file's transaction).
fn objs_sent(w: &Watch, cid: &[u8; 32]) -> Option<i64> {
    let rd = std::fs::read_dir(&w.dir).ok()?;
    rd.flatten()
        .map(|x| x.path().display().to_string())
        .filter(|p| p.ends_with("-charge.json"))
        .filter_map(|p| crate::files::ObjFile::load(&p).ok())
        .filter(|f| f.covenant_id.as_bytes() == *cid)
        .filter_map(|f| own_c(w, &f.op.transaction_id.to_string()).map(|c| c.at))
        .max()
}

/// Job decide, after a verdict (decision 251 of docs/DESIGN-STAKE-CAP.md, live run 58: a contest's stake stayed a
/// receipt, which only `legacy settle-pool` by hand paid back, so the next lie's charges had no stake): each pool of the
/// folder (a charge's dispute resolved) pays the receipts that won of keys the loop signs with, up to seven a
/// transaction, each a free judge stake again, aged from its landing, that the job charge contests with; a pool of a
/// charge the loop contested, or of one of its own, whose receipts are all paid is closed, its base back to the funder.
/// Where the charge was answered, the receipts that lost are forfeited into the pool first: a winner's share comes out of
/// them, and a pool that holds none of them pays nobody (decision 350).
#[allow(clippy::too_many_arguments)]
pub(super) fn pools(w: &Watch, node: &mut N, pool: &mut Vec<KeyUtxo>, objs: &[(String, crate::files::ObjFile, OObj)], now: i64, alarms: &mut Vec<String>, retry: &mut Vec<u64>) {
    for (pp, pf, o) in objs {
        let OObj::Stake(ps) = o else { continue };
        if ps.status != STATUS_RESOLVED || pf.daa.is_none() || pf.covenant_id == kaspa_consensus_core::Hash::default() {
            continue;
        }
        if let Some((id, at)) = own_waiting(w, node, &pf.op, now) {
            println!("pool: {pp} is spent by the loop's own transaction {} sent at DAA {at}, waiting at the node: looked at again once it lands", &id[..id.len().min(16)]);
            retry.push((at + REPLACE_DAA) as u64);
            continue;
        }
        let pl = live_c(pf, ps.clone());
        let receipts = |won: bool| -> Vec<OLive<Js>> {
            objs.iter()
                .filter_map(|(_, f, o)| match o {
                    OObj::Stake(s) if s.status == STATUS_RECEIPT && f.covenant_id == pf.covenant_id && s.anchor == ps.anchor && (s.side == ps.side) == won && (!won || w.keys.has(&s.owner)) => Some(live_c(f, s.clone())),
                    _ => None,
                })
                .collect()
        };
        let mut mine = receipts(true);
        if !mine.is_empty() {
            let mut lost = receipts(false);
            lost.truncate(kpf_protocol::judge::BATCH as usize);
            mine.truncate(kpf_protocol::judge::BATCH as usize - lost.len());
            lost.append(&mut mine);
            mine = lost;
        }
        // (The loop's own pool: of a charge it contested, or of a charge of its own the folder holds; it closes it.)
        let contested = marker(w, format!("contest-{}.sent", &to_hex(&pf.covenant_id.as_bytes())[..8])).exists() || objs.iter().any(|(_, cf, o)| matches!(o, OObj::C(CObj::Charge(c)) if sees_to(w, c)) && cf.covenant_id == pf.covenant_id);
        let r = (|| -> R<bool> {
            let rate = crate::ocmds::rate(&w.a)?;
            let (mut b, title) = if !mine.is_empty() {
                // (Each receipt that lost but the first writes 1 KAS back to the funder at its index.)
                let coin = coin_for(w, pool, KAS_MARGIN * mine.len() as i64)?;
                let (b, after) = kpf_protocol::oracle_build::pool_settle(&pl, &mine, &[coin], &w.funder, rate).map_err(e)?;
                println!("pool: {pp}, the verdict's, pays the loop's receipt(s) that won ({} KAS): each a free judge stake again, aged {} DAA from its landing, the job charge's to contest with (decision 251){}", mine.iter().filter(|r| r.s.side == ps.side).map(|r| fmt_kas(r.value as i128)).collect::<Vec<_>>().join(", "), ps.m.p.age, if after.w_left == 0 && after.l_left == 0 { "; every receipt paid, the pool is closed next" } else { "" });
                (b, "charge settle-pool (the loop's job decide)")
            } else if contested && ps.w_left == 0 && ps.l_left == 0 {
                let coins: Vec<KeyUtxo> = if ps.base < kpf_protocol::judge::DISPUTE_LEAST as i64 { vec![coin_for(w, pool, 2 * KAS_MARGIN)?] } else { vec![] };
                let b = kpf_protocol::oracle_build::pool_close_funded(&pl, &coins, &w.funder, rate).map_err(e)?;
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
pub(super) fn decides(w: &Watch, node: &mut N, pool: &mut Vec<KeyUtxo>, objs: &[(String, crate::files::ObjFile, OObj)], now: i64, alarms: &mut Vec<String>, retry: &mut Vec<u64>) {
    for (p, f, o) in objs {
        let OObj::C(CObj::Charge(ch)) = o else { continue };
        if !sees_to(w, ch) || f.daa.is_none() {
            continue;
        }
        let brought = ch.pay_key == w.funder;
        let chl = live_c(f, *ch);
        // (Decision 253: a decide or a settle of the loop's own waiting at the node is not built again before it may be
        // replaced (decision 238); said in a plain line.)
        let waits = |node: &mut N, retry: &mut Vec<u64>| -> bool {
            let Some((id, at)) = own_waiting(w, node, &f.op, now) else { return false };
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
            // (Decision 349: the side the loop's own price is on, raised where the other leads, before the round's end
            // and after it while no verdict is delivered.)
            if answer::answer_due(w, node, pool, objs, p, &chl, dp, &dispute, now, alarms, retry) {
                continue;
            }
            // (No verdict against the loop's own member is the loop's to deliver.)
            if !brought && dispute.s.side == kpf_protocol::judge::NO {
                retry.push(at.max(now + 1) as u64);
                continue;
            }
            if now < at {
                retry.push(at as u64);
                continue;
            }
            if waits(node, retry) {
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
        // (Nor is a slash of it: whoever brought the charge settles it.)
        if !brought && ch.status == CHARGE_REFUTED {
            if w.rt.charges_told.borrow_mut().insert(format!("refuted-{}", f.covenant_id)) {
                alarms.push(format!("the charge {p} on your member's key was REFUTED: its stake is slashed at the charge's settle (`charge settle`, by anyone)"));
            }
            continue;
        }
        if waits(node, retry) {
            continue;
        }
        if lapsed {
            println!("settle: the charge {p} of the loop's was not contested by DAA {}: it lapses, its bond burned, the member's hold for it ended", chl.daa as i64 + ch.p.daa);
        }
        let r = settle(w, node, pool, p, &chl, now, retry);
        match r {
            // (The lie seen ends where a record holds it, not with a charge of it: decision 346, `charge_pass`.)
            Ok(_) => {}
            Err(x) if own_waits(&x) => println!("settle: {p} waits for the loop's own transaction: {x}"),
            Err(x) => alarms.push(format!("the settle of {p} was not sent: {x}")),
        }
    }
}

/// The settle of a decided charge of the loop's, against its stake in the committee followed on chain (the anchors
/// of `--committee FILE`): its member, or of the struck family its exit, whatever else is open on it (decisions 330 and
/// 339 of docs/DESIGN-PQ.md). `Ok(false)`: not now.
#[allow(clippy::too_many_arguments)]
fn settle(w: &Watch, node: &mut N, pool: &mut Vec<KeyUtxo>, p: &str, ch: &OLive<Charge>, now: i64, retry: &mut Vec<u64>) -> R<bool> {
    let Some(n) = node.as_mut() else { return Ok(false) };
    let anchors: Vec<_> = w.a.all("committee").iter().filter_map(|f| crate::posts::committee_file(f, w.net)).collect();
    let followed = crate::cfollow::follow(n, w.net, &w.dir, &ch.s.committee_id, &anchors, &[], now.max(0) as u64);
    let c = followed.c.ok_or("the charge's committee is not followed on chain (give --committee FILE)")?;
    // (Decision 253, live runs 57 and 58: the second settle of a round spent the committee's output the first spent;
    // it goes on the committee the first wrote, waiting at the node.)
    let c = chained(w, &c);
    let cid = ch.idb();
    if ch.s.p.struck {
        let mut exits: Vec<OLive<Exit>> = followed.exits.iter().map(|x| exit_now(w, x)).collect();
        // (An exit a slash of this round wrote, not on chain yet.)
        exits.extend(w.rt.exits.borrow().iter().filter(|((id, _), (r, _))| *id == ch.s.committee_id && *r == w.rt.round.get()).map(|(_, (_, x))| x.clone()).filter(|x| !exits.iter().any(|y| y.op == x.op)).collect::<Vec<_>>());
        let places = (0..c.s.members.len()).filter(|i| c.s.members[*i].taken() && c.s.members[*i].key == ch.s.stake_key).map(|i| (At::Member(i), Staked::Member(&c, i).seal(cid)));
        let left = exits.iter().filter(|x| x.s.key == ch.s.stake_key).map(|x| (At::Exit(x.clone()), Staked::Exit(x).seal(cid)));
        let cands: Vec<(At, Seal)> = places.chain(left).filter_map(|(at, s)| Some((at, s?))).collect();
        let mut found = None;
        for (at, s) in cands {
            if let Some(seal) = crate::ccmds::seal_standing(n, &ch.s.committee_id, s, w.net)? {
                found = Some((at, seal));
                break;
            }
        }
        let Some((at, seal)) = found else {
            return Err("no stake the loop knows of the charged key holds it (its seal is found by the member's place or by an exit the node still gives the transaction of): settled by hand (`charge settle --charge FILE --exit FILE --node URL`)".into());
        };
        let coin = coin_for(w, pool, KAS_MARGIN)?;
        let stake = match &at {
            At::Member(i) => Staked::Member(&c, *i),
            At::Exit(x) => Staked::Exit(x),
        };
        let (b, out) = cb::charge_end(&stake, ch, &seal, now.max(0) as u64, &[coin], &w.funder, crate::ocmds::rate(&w.a)?).map_err(e)?;
        println!("settle: the charge {p} {}: {}", match &at { At::Member(i) => format!("of member {i}"), At::Exit(_) => "in the member's exit".into() }, crate::ccmds::ended_said(&out, ch));
        let sg = sent_c(w, node, "charge settle (the loop's job decide)", &b, now, retry, true)?;
        chain_kept(w, &sg, &c);
        let _ = std::fs::write(ended_mark(w, &cid), "settled\n");
        return Ok(true);
    }
    let Some(i) = c.s.members.iter().position(|m| m.taken() && m.key == ch.s.stake_key) else {
        return Err("the charged key holds no member now: its exit is settled by hand (`charge settle --exit FILE`)".into());
    };
    let (a, later) = if c.s.holds[i] == kpf_protocol::committee::hold_add(&NO_HOLD, &cid) {
        (NO_HOLD, NO_LATER)
    } else {
        return Err(format!("the member is held for other charges too: give its witness by hand (`charge hold-witness`, then `charge settle --charge {p} --before HEX --later ID,ID`)"));
    };
    let coin = coin_for(w, pool, KAS_MARGIN)?;
    let (b, out) = cb::charge_settle(&Staked::Member(&c, i), ch, &a, &later, now.max(0) as u64, &[coin], &w.funder, crate::ocmds::rate(&w.a)?).map_err(e)?;
    println!("settle: the charge {p}: {out:?} (this committee's slash writes no record)");
    let sg = sent_c(w, node, "charge settle (the loop's job decide)", &b, now, retry, true)?;
    chain_kept(w, &sg, &c);
    Ok(true)
}
