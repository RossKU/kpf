//! Options in the watch's loop (docs/DESIGN-OPTIONS.md 8.1, step O1; "As built, O1", the loop's duties). An option
//! position of the 183 form (`option_cmds`' files: the position, a statement on it, that statement disputed) is watched
//! by the participant's loop as a position of that form is, by its own scripts: `KpfBiStateOption`, the four answers
//! and the companion `KpfBiRiskOption` that computes R.
//!
//! 1. A statement of the other side's (or of a key no side's) on a watched option position judged: its end exactly with
//!    the companion's head (`option_stmt::end_right`: R, W and the ask), each row exactly (`option_stmt::row_right`: the
//!    day's rules, the called mark, the line written only in the holder's own withdrawal), and each price. An unended
//!    leg's price (a statement before the option's day) at the committee's price the loop holds of the statement's time,
//!    else at its feed's reading of that time, as any price; an ended option's (a statement at or after its day) at the
//!    day note of its committee, market and day in the folder, else at the committee's price of the day, else at the
//!    feed's reading of the day's grid time. A higher price favours the side long in the leg (`option_stmt::favours_up`:
//!    a call A holds, a put A wrote). A wrong point is disputed (a price's dispute carries the hint and the legs, so that
//!    the members read its market: `post::state_shown` reads an option statement), an end or a row answered at once,
//!    chained on the dispute.
//! 2. A disputed statement on a watched option position: an end (beside the companion) or a row answered exactly; a
//!    price before the day by the committee's price note of the statement's time the loop cites, or writes first from the
//!    members' posts (`KpfPriceCite`); an ended price by a day note of the folder that proves it (spent by `read` and
//!    written again at its place); each only by the rule of any statement (WRONG where the statement is another's, RIGHT
//!    where the dispute is none of the loop's own and the statement is its own or right whole). A right point of the
//!    other side's statement wrong at another point (a shield, Z7) answered RIGHT at once and the wrong point disputed
//!    after it. A point nobody answered lapsed at a time of the loop's own drawing (at once where the watched side's
//!    liquidation is due), a late dispute dismissed.
//! 3. A statement that stood applied (never one judged wrong; another's at a time of the loop's own drawing): an end's
//!    payments, or the position a withdrawal or a step leaves. One that landed beyond its max delay voided.
//! 4. With job liquidate, the other side of a watched option position of one market liquidated by R at the newest grid
//!    reading of its market, moved against the liquidator, before every option's day: the least step that restores it,
//!    else the whole where no step of any cut restores (`OptionBilateral::liq_or_step`). Sent and not waited for.
//! 5. With job keep, the participant's own key: at or after its options' day, the position closed by the side's key at
//!    the round's grid time, every ended option at the price of a day note of its day in the folder (the settlement:
//!    2.1, 8.1 4). Sent and not waited for.
//! 6. With a node, before 1 to 5: the day notes the folder lacks of the watched option legs whose day has come, found on
//!    chain from the day table of that day (the notes its attests wrote, each rebuilt from its attest and held to the
//!    hash its script carries, standing under the committee's id) and written into the folder as `day write` writes
//!    them (live run 44: a member keeps its note's file in its own folder). The loop writes no note.
//!
//! What the loop reads of an option object on the chain is `read_chain`'s, as of any object (`made_of`): a statement,
//! an addition and a hand-over of a position; a dispute, an apply and a void of a statement; an answer, a lapse and a
//! dismiss of a disputed one, each rebuilt from what its transaction shows and held to its output's script.

use kpf_protocol::committee::DayNote;
use kpf_protocol::cross::XLeg;
use kpf_protocol::option_build as ob;
use kpf_protocol::option_stmt::{self as os, OptionObj, KIND_CLOSE, KIND_LIQUIDATE, KIND_WITHDRAW};
use kpf_protocol::options::{Leg, OptionBilateral};

use crate::option_cmds::{olive, OLoaded, OMade};

use super::*;

/// A day note is looked for this long after its day before its absence is an alarm (live run 42: a note 84 to 92 s
/// after the day; three minutes here).
const NOTE_LATE: i64 = 1_800;
/// The loop's close at the day is stated at the round's grid time where at least this many DAA of its max delay are
/// left, else at the next grid time.
const CLOSE_ROOM: i64 = 50;

/// An option file of the folder.
pub(super) struct OEntry {
    pub(super) path: String,
    pub(super) l: OLoaded,
}

/// The option objects of the folder, read with no node, and the files that look like option objects and are not read.
pub(super) fn folder(w: &Watch) -> (Vec<OEntry>, Vec<String>) {
    let mut out = vec![];
    let mut unread = vec![];
    let Ok(rd) = std::fs::read_dir(&w.dir) else { return (out, unread) };
    let mut paths: Vec<PathBuf> = rd.flatten().map(|f| f.path()).filter(|p| p.is_file() && p.extension().and_then(|x| x.to_str()) == Some("json")).collect();
    paths.sort();
    for p in paths {
        let path = p.display().to_string();
        let Ok(v) = read_json(&path) else { continue };
        if v.get("option").is_none() {
            continue;
        }
        match crate::option_cmds::oload(&path, &mut None, w.net) {
            Ok(l) => out.push(OEntry { path, l }),
            Err(x) => unread.push(format!("{path}: {x}")),
        }
    }
    (out, unread)
}

/// The option position an object is of (a statement's: the position as it binds it).
pub(super) fn position_of(o: &OptionObj) -> &OptionBilateral {
    match o {
        OptionObj::Position(p) => p,
        OptionObj::Statement { on, .. } | OptionObj::Pointed { on, .. } => on,
    }
}

/// Whether an option object is of a position of the watched keys.
pub(super) fn watched(w: &Watch, o: &OptionObj) -> bool {
    let p = position_of(o);
    w.me.contains(&p.x.a_key) || w.me.contains(&p.x.b_key)
}

/// The markets of the folder's option positions (a log of no market said never judges another's).
pub(super) fn markets(w: &Watch) -> Vec<[u8; 32]> {
    let mut ms: Vec<[u8; 32]> = vec![];
    for en in folder(w).0 {
        for l in &position_of(&en.l.obj).legs {
            if !ms.contains(&l.market) {
                ms.push(l.market);
            }
        }
    }
    ms
}

/// The bond a lie on each watched option position could carry (`bwatch::bonds_of`): either side's, twice the greatest of
/// the base, the lesser margin and the ask at the bond rate (2.4, 5).
pub(super) fn bonds(w: &Watch) -> Vec<(String, i64)> {
    folder(w).0.iter().filter(|en| watched(w, &en.l.obj)).map(|en| {
        let p = position_of(&en.l.obj);
        (en.path.clone(), p.bond_of(SIDE_A).max(p.bond_of(SIDE_B)))
    }).collect()
}

/// The statements of the folder's option files, by hash (what the loop's verdicts are kept for).
pub(super) fn statements_here(w: &Watch) -> Vec<String> {
    folder(w).0.iter().filter_map(|en| match &en.l.obj {
        OptionObj::Statement { st, .. } => Some(to_hex(&st.hash())),
        _ => None,
    }).collect()
}

/// The shortest dispute period of the watched option objects.
pub(super) fn shortest_period(w: &Watch) -> Option<i64> {
    folder(w).0.iter().filter(|en| watched(w, &en.l.obj)).map(|en| match &en.l.obj {
        OptionObj::Position(p) => p.x.dispute_period,
        OptionObj::Statement { st, .. } => st.dispute_period,
        OptionObj::Pointed { q, .. } => q.st.dispute_period,
    }).min()
}

/// The last day of a position's options (`None`: no option leg).
fn last_day(p: &OptionBilateral) -> Option<i64> {
    p.legs.iter().filter(|l| l.is_option()).map(|l| l.day).max()
}

/// The side of `p` whose key the loop holds (a delegate holds none).
fn own_side(w: &Watch, p: &OptionBilateral) -> Option<i64> {
    [SIDE_A, SIDE_B].into_iter().find(|s| p.key_of(*s).is_some_and(|k| w.me.contains(&k) && w.keys.has(&k)))
}

/// The grid time after `now`.
fn next_grid(now: i64) -> i64 {
    let g = crate::reserve_cmds::GRID_DAA;
    (now.div_euclid(g) + 1) * g
}

/// What wakes a loop that listens, of the option objects (`plan_of`): their addresses, and the times they wait for: a
/// statement's period's end and its last time to dispute, a disputed point's lapse, a position's side times and its
/// options' day; past that day, where the loop holds a side's key and keeps (item 5), each next grid time, a day note
/// coming into the folder at any time. Whether a watched option position is among them (with job liquidate, the price
/// grid's next time wakes the loop).
pub(super) fn plan(w: &Watch, daa: Option<u64>, at: &mut dyn FnMut(i64), watch: &mut BTreeSet<String>) -> bool {
    let mut positions = false;
    for en in folder(w).0.iter().filter(|en| watched(w, &en.l.obj)) {
        watch.insert(p2sh_address(&en.l.f.redeem, w.net));
        let landed = en.l.f.daa.map(|d| d as i64);
        match &en.l.obj {
            OptionObj::Statement { st, .. } => {
                if let Some(l) = landed {
                    at(l + st.dispute_period);
                    at(st.last_dispute());
                }
            }
            OptionObj::Pointed { q, .. } => {
                if let Some(l) = landed {
                    at(l + q.lapse_age());
                }
            }
            OptionObj::Position(p) => {
                positions = true;
                for s in [SIDE_A, SIDE_B] {
                    if let Some(x) = p.x.time_of(s) {
                        at(x);
                    }
                }
                if let Some(d) = last_day(p) {
                    at(d);
                    if let Some(now) = daa.map(|x| x as i64).filter(|now| *now >= d) {
                        if w.jobs.contains(&"keep") && own_side(w, p).is_some() {
                            at(next_grid(now) + 1);
                        }
                    }
                }
            }
        }
    }
    positions
}

/// The disputed prices of the folder's option statements whose members' posts the loop reads (`bwatch::posts_pass`):
/// each price point within its period of a leg unended at the statement's time (an ended option's price is the day
/// note's), with its time, its leg, the price stated, the favour it is judged in and the tolerance.
pub(super) fn disputed_prices(w: &Watch, now: i64) -> Vec<(i64, XLeg, i64, Option<bool>, i64)> {
    let mut out = vec![];
    for en in folder(w).0 {
        let OptionObj::Pointed { on, q, said } = &en.l.obj else { continue };
        let Some(landed) = en.l.f.daa else { continue };
        if !kpf_protocol::post::price_point(q.st.kind, q.point) || landed as i64 + q.lapse_age() <= now {
            continue;
        }
        let i = (q.point / 2) as usize;
        let (Some(l), Some(row)) = (on.legs.get(i.wrapping_sub(1)), PosWithdraw::read(said).and_then(|tk| tk.rows.get(i.wrapping_sub(1)).copied())) else { continue };
        if l.ended(q.st.t0) {
            continue;
        }
        out.push((q.st.t0, os::as_xleg(l), row.a, os::favours_up(on, l, &q.st.stater_key), on.x.t.g_bps));
    }
    out
}

/// An option position's identity for the stop (3.3): its two keys and its marked fixed part.
fn pid(on: &OptionBilateral) -> String {
    to_hex(&blake2b(&[&on.x.a_key[..], &on.x.b_key[..], &on.fixed_hash()[..]].concat()))[..16].to_string()
}

// ---------------------------------------------------------------- the day notes the loop holds

/// The paths of the folder's day note files (those with `dayNote`), in order.
fn note_paths(w: &Watch) -> Vec<String> {
    let Ok(rd) = std::fs::read_dir(&w.dir) else { return vec![] };
    let mut paths: Vec<String> = rd.flatten().map(|f| f.path()).filter(|p| p.is_file() && p.extension().and_then(|x| x.to_str()) == Some("json")).map(|p| p.display().to_string()).collect();
    paths.sort();
    paths.into_iter().filter(|p| read_json(p).is_ok_and(|v| v.get("dayNote").is_some())).collect()
}

/// The day notes of the folder (a day note's file, `day write`'s or a member's loop's, its fields held to its script)
/// of the leg's committee, market and day, under the committee's id. A file that says no DAA (written before its
/// transaction landed) is read once the loop's node has confirmed it and written its facts into it (`notes_found`).
fn day_notes(w: &Watch, l: &Leg) -> Vec<(String, OLive<DayNote>)> {
    note_paths(w).into_iter().filter_map(|p| {
        let n = crate::ccmds::day_note_of(&p, &mut None, w.net).ok()?;
        (n.s.committee == l.committee && n.s.market == l.market && n.s.day == l.day && n.id.map(|h| h.as_bytes()) == Some(l.committee)).then_some((p, n))
    }).collect()
}

/// The folder's day note files that say no DAA (written before their transaction landed, as `day write` and a member's
/// loop write them) of a leg of `want`: each path, and the note its fields hold to its script.
fn notes_unlanded(w: &Watch, want: &[Leg]) -> Vec<(String, DayNote)> {
    note_paths(w).into_iter().filter_map(|p| {
        let (f, n) = crate::ccmds::day_note_fields(&p).ok()?;
        (f.daa.is_none() && want.iter().any(|l| (l.committee, l.market, l.day) == (n.committee, n.market, n.day))).then_some((p, n))
    }).collect()
}

/// The verdict the day notes of the folder prove of row `i`'s price of `st` (`option_stmt::price_verdict` by each
/// note's band; two honest notes never part: 2.8, 6). `Err`: no day note of that day is in the folder.
fn day_verdict(w: &Watch, on: &OptionBilateral, st: &Statement, tk: &PosWithdraw, i: usize) -> Result<Option<bool>, String> {
    let l = on.legs[i];
    let notes = day_notes(w, &l);
    if notes.is_empty() {
        return Err(no_note_said(&l));
    }
    Ok([true, false].into_iter().find(|v| notes.iter().any(|(_, n)| os::price_verdict(on, tk, &st.stater_key, i, n.s.lo, n.s.hi, n.s.spread) == Some(*v))))
}

fn no_note_said(l: &Leg) -> String {
    format!("no day note of the market {} at its day DAA {} is in the folder, nor found on chain by the loop (with --node it reads the notes of the day from its day table, found by the epoch tables it holds: --epoch-table FILE, or --committee FILE; else `day write --market M.json --day {} --from-chain --out-dir DIR`, or a member's `member run --post-days --day-notes`, its file given to the folder): an ended option's price is the day note's alone (docs/DESIGN-OPTIONS.md 2.8)", &to_hex(&l.market)[..16], l.day, l.day)
}

/// The day note of `path` as it stands at the node: a note is spent by every answer that reads it and written again as it
/// was, so its output moves; it is found at its address under the committee's id, one no waiting transaction spends
/// first (`ccmds::day_note_standing`). Without a node, as its file says.
fn day_note_at(w: &Watch, node: &mut N, path: &str, note: OLive<DayNote>) -> R<OLive<DayNote>> {
    let Some(n) = node.as_mut() else { return Ok(note) };
    crate::ccmds::day_note_standing(n, &note.s, w.net)?.ok_or_else(|| format!("the day note {path} stands at no output under its committee's id at the node"))
}

/// The option legs of the watched option objects of the folder whose day is at or before `now` and of whose committee,
/// market and day the folder holds no day note, each once.
fn notes_wanted(w: &Watch, now: i64) -> Vec<Leg> {
    let mut want: Vec<Leg> = vec![];
    for en in folder(w).0.iter().filter(|en| watched(w, &en.l.obj)) {
        for l in position_of(&en.l.obj).legs.iter().filter(|l| l.is_option() && l.day <= now) {
            if !want.iter().any(|x| (x.committee, x.market, x.day) == (l.committee, l.market, l.day)) && day_notes(w, l).is_empty() {
                want.push(*l);
            }
        }
    }
    want
}

/// The day note `n` found on chain written into the folder, as `day write` writes its file (and names it, by the output
/// it stands at), where the folder holds no file of that output that `day_note_of` reads as this note: a file `day
/// write` wrote before its transaction landed says no DAA, and is not read until the node's facts are written into it;
/// its path.
fn note_written(w: &Watch, n: &OLive<DayNote>) -> R<String> {
    let (p, v) = crate::ccmds::day_note_file(n, &w.dir, w.net);
    let path = p.display().to_string();
    if !crate::ccmds::day_note_of(&path, &mut None, w.net).is_ok_and(|x| x.s == n.s && x.op == n.op) {
        write_json(&p, &v)?;
    }
    Ok(path)
}

/// The day notes the folder lacks (8.1, 4 and 5; live run 44: a member writes the note on chain and keeps its file in
/// its own folder, so a loop of a holder or a writer saw none): with a node, for each watched option leg whose day has
/// come and of whose committee, market and day the folder holds no note (`notes_wanted`), the notes of that day found
/// on chain from its day table (`ccmds::day_notes_found`: each rebuilt from the attest that wrote it, held to the hash
/// its script carries, and found standing under the committee's id) and written into the folder as `day write` writes
/// them, where `day_note_of` reads them. The day table is found by the epoch tables the loop holds: those of
/// `--epoch-table`, and those of the committee followed on chain from `--committee` or the loop's record (`cfollow`).
/// The loop writes no note (1 KAS each, kept for good). What is not found is said, an alarm `NOTE_LATE` DAA after the
/// day; each round looks again while the folder holds none. First, a note's file of such a leg given to the folder that
/// says no DAA (a member's loop writes its file before its transaction lands, and `day_note_of` reads none such without
/// a node) is confirmed at the node, standing under the committee's id (`ccmds::day_note_standing`), and the node's
/// facts written into it.
pub(super) fn notes_found(w: &Watch, node: &mut N, now: i64, alarms: &mut Vec<String>) {
    let want = notes_wanted(w, now);
    if want.is_empty() {
        return;
    }
    match node.as_mut() {
        Some(n) => notes_found_at(w, n, want, now, alarms),
        None => {
            for (p, _) in notes_unlanded(w, &want) {
                println!("the day note file {p} says no DAA (written before its transaction landed): the loop reads it with --node, where the node shows it standing under its committee's id");
            }
        }
    }
}

/// `notes_found` at the node `n`, of the legs `want`.
fn notes_found_at<T: crate::node::Transport>(w: &Watch, n: &mut crate::node::Node<T>, want: Vec<Leg>, now: i64, alarms: &mut Vec<String>) {
    // (A note's file given to the folder that says no DAA, as a member's loop writes it before its transaction lands:
    // confirmed at the node, standing under the committee's id, and the node's facts written into it.)
    for (p, note) in &notes_unlanded(w, &want) {
        match crate::ccmds::day_note_standing(n, note, w.net) {
            Ok(Some(l)) => {
                let (_, v) = crate::ccmds::day_note_file(&l, &w.dir, w.net);
                match write_json(Path::new(p), &v) {
                    Ok(()) => println!("the day note file {p} said no DAA: the node shows the note standing at {}:{} under its committee's id since DAA {}, written into the file", l.op.transaction_id, l.op.index, l.daa),
                    Err(x) => alarms.push(format!("the day note file {p} says no DAA and the node's facts were not written into it: {x}")),
                }
            }
            Ok(None) => println!("the day note file {p} says no DAA and stands at no output under its committee's id at the node (its transaction not landed, or never sent): not read yet"),
            Err(x) => println!("the day note file {p} says no DAA and was not looked for at the node: {x}"),
        }
    }
    let want: Vec<Leg> = want.into_iter().filter(|l| day_notes(w, l).is_empty()).collect();
    if want.is_empty() {
        return;
    }
    let mut given = vec![];
    for f in w.a.all("epoch-table") {
        let mut b = w.a.with_only(&["network"]);
        b.set("epoch-table", f);
        if let Ok(t) = crate::ccmds::epoch_table_of(&b, "epoch-table", &mut None, w.net) {
            given.push(t);
        }
    }
    let anchors: Vec<_> = w.a.all("committee").iter().filter_map(|f| crate::posts::committee_file(f, w.net)).collect();
    let said = |l: &Leg, x: String, alarms: &mut Vec<String>| {
        let line = format!("the day note of the market {} at its day DAA {} is not found on chain: {x}", &to_hex(&l.market)[..16], l.day);
        if now > l.day + NOTE_LATE {
            alarms.push(line);
        } else {
            println!("{line}");
        }
    };
    let log = match crate::posts::ChainLog::at(&w.dir.join(crate::posts::LOG), n, now.max(0) as u64) {
        Ok(l) => l,
        Err(x) => {
            for l in &want {
                said(l, format!("the chain's ids from the loop's log were not read: {x}"), alarms);
            }
            return;
        }
    };
    let mut followed: Vec<([u8; 32], Vec<OLive<kpf_protocol::committee::EpochTable>>)> = vec![];
    for l in want {
        if !followed.iter().any(|(c, _)| *c == l.committee) {
            let f = crate::cfollow::follow(n, &log, w.net, &w.dir, &l.committee, &anchors, &given, now.max(0) as u64);
            for s in &f.said {
                println!("{s}");
            }
            followed.push((l.committee, f.tables));
        }
        let mut tables = given.clone();
        tables.extend(followed.iter().filter(|(c, _)| *c == l.committee).flat_map(|(_, t)| t.iter().cloned()));
        match crate::ccmds::day_notes_found(n, &log, &tables, &l.committee, &l.market, l.day, w.net) {
            Ok(f) => {
                for note in &f.notes {
                    match note_written(w, note) {
                        Ok(p) => println!("day note found on chain: the committee's price of the market {} at the day DAA {} is {} KAS, its band {} to {} KAS (spread {} bp), standing at {}:{} under the committee's id; written to {p}", &to_hex(&l.market)[..16], l.day, fmt_kas(note.s.price as i128), fmt_kas(note.s.lo as i128), fmt_kas(note.s.hi as i128), note.s.spread, note.op.transaction_id, note.op.index),
                        Err(x) => alarms.push(format!("the day note of the market {} at DAA {} found on chain was not written to the folder: {x}", &to_hex(&l.market)[..16], l.day)),
                    }
                }
                if let Some(x) = f.said {
                    if f.notes.is_empty() {
                        said(&l, x, alarms);
                    } else {
                        println!("{x}");
                    }
                }
            }
            Err(x) => said(&l, format!("the node: {x}"), alarms),
        }
    }
}

// ---------------------------------------------------------------- judging (1)

/// The exact verdict of the point `at` of `st` saying `tk` on `on` (the position as it binds it): an end by the
/// companion's head, a row by its answer's rules; `None` where the point is a price, or a row beyond the legs.
fn exact(on: &OptionBilateral, st: &Statement, tk: &PosWithdraw, at: i64) -> Option<bool> {
    if at == 0 {
        let line = os::line_written(on, st.kind, tk, &st.stater_key, st.t0);
        return Some(os::end_right(on, st.kind, st.t0, tk, &st.stater_key, &st.outs, st.held, line));
    }
    if at % 2 == 1 {
        let i = ((at + 1) / 2) as usize;
        if i > on.legs.len() || i > tk.rows.len() {
            return None;
        }
        return Some(os::row_right(on, st.kind, st.t0, tk, &st.stater_key, i - 1));
    }
    None
}

/// Why row `i` (from 0) of `st` is wrong, in words: the day's rules first (2.7).
fn row_why(on: &OptionBilateral, st: &Statement, tk: &PosWithdraw, i: usize) -> String {
    let l = &on.legs[i];
    let cut = tk.skip == 0 && tk.cut_k() == i as i64 + 1 && tk.cut() != 0;
    if l.is_option() && !l.ended(st.t0) && st.kind == KIND_CLOSE && tk.skip / os::CALLED == 0 {
        format!("its row {} closes the option before its day DAA {}: an exercise before the day (docs/DESIGN-OPTIONS.md 2.7, S3)", i + 1, l.day)
    } else if l.is_option() && !l.ended(st.t0) && st.kind == KIND_WITHDRAW && cut {
        format!("its row {} cuts the option before its day DAA {}: a part of it is an exercise before the day (docs/DESIGN-OPTIONS.md 2.7)", i + 1, l.day)
    } else if l.is_option() && l.ended(st.t0) && st.kind == KIND_LIQUIDATE && cut {
        format!("its row {} steps an option at or after its day DAA {}: futures legs alone are stepped then (docs/DESIGN-OPTIONS.md 2.7)", i + 1, l.day)
    } else {
        format!("its row {} is not the rule's (the option's arithmetic, its line written only in the holder's own withdrawal)", i + 1)
    }
}

/// The verdict of the price of row `i` (from 0) of `st`: `Ok(Some(why))` wrong, `Ok(None)` not disputed, `Err` why it
/// is not judged (no log, no reading), never a blind dispute.
fn price_judged(w: &Watch, on: &OptionBilateral, st: &Statement, tk: &PosWithdraw, i: usize) -> Result<Option<String>, String> {
    let l = on.legs[i];
    let a = tk.rows[i].a;
    let g = on.x.t.g_bps;
    let up = os::favours_up(on, &l, &st.stater_key);
    let xl = os::as_xleg(&l);
    let ended = os::priced_by_day(on, i, st.t0);
    // (An ended option's price is its day's: judged at the day note where the folder holds one, else at what the loop
    // holds of the day's grid time.)
    let time = if ended { l.day } else { st.t0 };
    if ended {
        if let Ok(v) = day_verdict(w, on, st, tk, i) {
            if v == Some(true) {
                return Ok(None);
            }
            let notes = day_notes(w, &l);
            let (p, n) = &notes[0];
            return Ok(Some(format!("the day's price: its price {} KAS is not the rule's at the day note {p} of DAA {} (its band {} to {} KAS, spread {} bp): an ended option is settled at its day's price (docs/DESIGN-OPTIONS.md 2.1, 2.8)", fmt_kas(a as i128), l.day, fmt_kas(n.s.lo as i128), fmt_kas(n.s.hi as i128), n.s.spread)));
        }
    }
    if let Ok(h) = committee_price(w, &xl, time) {
        return Ok((h.verdict(&xl, a, g, up) != Some(true)).then(|| held_said(a, &h, g, time)));
    }
    if log_of(w, &l.market).is_none() {
        return Err(format!("the market {} has no log of its own (--feed-log MARKET=FILE): its option's price is not judged (no blind dispute){}", &to_hex(&l.market)[..16], if ended { format!("; nor is a day note of its day DAA {} in the folder", l.day) } else { String::new() }));
    }
    let Some(ls) = lines(w, &l.market, l.price_max, time) else {
        return Err(format!("the log of the market {} has no reading at the grid time {time}{}: its price is judged again {RETRY_DAA} DAA later (no blind dispute)", &to_hex(&l.market)[..16], if ended { " (the option's day)" } else { "" }));
    };
    if ls.iter().all(|x| beyond_favour(a, *x, g, w.margin_bps, up, kpf_protocol::thin::spread_most(g))) {
        let said = price_said(a, &ls, g, w.margin_bps, up.unwrap_or(ls.first().is_some_and(|x| a > *x)), time);
        return Ok(Some(if ended { format!("the day's price (no day note of DAA {} in the folder, the feed's reading of the day): {said}", l.day) } else { said }));
    }
    Ok(None)
}

/// The first point of `st` on `on` the loop judges wrong (1): the end, then each row and its price in order. `Err`: why
/// a price is not judged, where nothing exact is wrong.
fn judged(w: &Watch, on: &OptionBilateral, st: &Statement, tk: &PosWithdraw) -> Result<Option<(i64, String)>, String> {
    if exact(on, st, tk, 0) == Some(false) {
        return Ok(Some((0, "its end is not the rule's at its own prices: the companion's R, W and the ask (docs/DESIGN-OPTIONS.md 2.6, 2.7)".into())));
    }
    let mut unjudged: Option<String> = None;
    for i in 0..tk.rows.len().min(on.legs.len()) {
        let at = 2 * i as i64 + 1;
        if exact(on, st, tk, at) == Some(false) {
            return Ok(Some((at, row_why(on, st, tk, i))));
        }
        match price_judged(w, on, st, tk, i) {
            Ok(None) => {}
            Ok(Some(why)) => return Ok(Some((at + 1, why))),
            Err(x) => {
                unjudged.get_or_insert(x);
            }
        }
    }
    match unjudged {
        Some(x) => Err(x),
        None => Ok(None),
    }
}

/// What a dispute of the point `pt` of `st` writes in its payload where that point is a price (`bwatch::hint_of`): the
/// hint of its leg's committee, market and the statement's time, and the position's legs, which a member holds to the
/// statement's own transaction.
fn hint(on: &OptionBilateral, st: &Statement, pt: i64) -> Vec<u8> {
    if !kpf_protocol::post::price_point(st.kind, pt) {
        return vec![];
    }
    let Some(l) = on.legs.get((pt / 2 - 1) as usize) else { return vec![] };
    kpf_protocol::post::dispute_payload(&Ask { committee: l.committee, market: l.market, t0: st.t0 }, &kpf_protocol::post::Legs { fixed: on.fixed_hash(), legs: on.legs.iter().map(|l| l.bytes()).collect() })
}

// ---------------------------------------------------------------- sends

/// A transaction of the loop on an option object signed (bound to a time where it has one) and sent (`bwatch::send`):
/// its files written as `option_cmds` writes them, and with `--submit` into the folder as well; what it spent and wrote
/// kept for the round's next sends.
fn send(w: &Watch, node: &mut N, title: &str, b: OBuilt, bound: Option<Bound>, lib: &[u8; 32], made: &[OMade]) -> R<OSigned> {
    let sa = send_args(w);
    let sg = match bound {
        Some(bd) => sign_bound(&sa, node, b, &w.keys, bd)?,
        None => b.sign(&w.keys).map_err(e)?,
    };
    crate::option_cmds::sent(&sa, title, &sg, w.net, node, lib, made)?;
    if sa.has("submit") && node.is_some() {
        crate::option_cmds::write_made(&sg.tx, made, lib, w.net, &w.dir)?;
    }
    let scripts: Vec<(usize, &'static str)> = made.iter().filter_map(|m| match m {
        OMade::Script(i, n) => Some((*i, *n)),
        _ => None,
    }).collect();
    sent_kept(w, &sg, lib, &scripts);
    Ok(sg)
}

/// The loop's own statement `st` on the position of `en`, sent and not waited for (review T36-3): kept in its state, so
/// that a later round sees it land or kills it past `deadline`. Only where it was submitted to a node.
#[allow(clippy::too_many_arguments)]
fn kept_statement(w: &Watch, node: &N, state: &mut State, sg: &OSigned, lib: &[u8; 32], st: &Statement, en: &OEntry, coin: &KeyUtxo, deadline: i64) {
    if !send_args(w).has("submit") || node.is_none() {
        return;
    }
    let u = crate::ocmds::Unwaited {
        tx: sg.tx.clone(),
        landed_at: p2sh_address(&kpf_protocol::thin_artifacts::kit().object(lib, &st.hash()), w.net),
        on: Some((p2sh_address(&en.l.f.redeem, w.net), en.l.f.op)),
        deadline,
        coin: coin.clone(),
        rate: crate::ocmds::rate_paid(sg.fee, sg.mass.priority_mass),
    };
    state.unwaited.push(u.to_json());
}

/// The outputs the loop's own sends not waited for spend (a statement or a dispute of its own, kept in its state).
fn spending(state: &State) -> HashSet<TransactionOutpoint> {
    state.unwaited.iter().filter_map(crate::ocmds::Unwaited::from_json).filter_map(|u| u.on.map(|(_, o)| o)).collect()
}

// ---------------------------------------------------------------- disputes and answers (1, 2)

/// Duty 1: the dispute of the point `pt` of `st`, then, where it is an end or a row, its answer chained on it.
#[allow(clippy::too_many_arguments)]
fn dispute(w: &Watch, node: &mut N, state: &mut State, pool: &mut Vec<KeyUtxo>, en: &OEntry, on: &OptionBilateral, st: &Statement, said: &[u8], tk: &PosWithdraw, landed: u64, pt: i64, now: i64) -> R<Option<String>> {
    let coin = coin_for(w, pool, st.bond.saturating_add(DISPUTE_FEES))?;
    let lib = en.l.lib;
    let s = script(w, &lib, "KpfStmtDisputePoint", node)?;
    let obj = OLive { daa: landed, ..olive(&en.l, *st) };
    let (b, q) = tb::bilateral_point_asking(&lib, &obj, &s, w.funder, pt, &hint(on, st, pt), payer(w, &coin)).map_err(e)?;
    println!("dispute: the point {pt} of the option statement, a bond of {} KAS, by DAA {}", fmt_kas(st.bond as i128), st.last_dispute());
    let made = OptionObj::Pointed { on: on.clone(), q, said: said.to_vec() };
    let sg = send(w, node, "statement dispute", b, Some(Bound::Land(st.last_dispute())), &lib, &[OMade::Obj(0, made), OMade::Script(1, "KpfStmtDisputePoint")])?;
    kept_dispute(w, node, state, &sg, &lib, &q, (en.l.f.redeem.as_slice(), en.l.f.op), &coin, st.last_dispute());
    state.disputed.push((to_hex(&st.again().hash()), pid(on), pt));
    state.pending.push((to_hex(&q.hash()), now));
    if exact(on, st, tk, pt).is_none() {
        let i = (pt / 2 - 1) as usize;
        if os::priced_by_day(on, i, st.t0) {
            println!("its price is the day's: answered by a day note of DAA {} that proves it (the loop's once the folder holds one)", on.legs[i].day);
        } else {
            println!("its price is answered with the committee's citation: by the price note of DAA {} of its market (the loop's own once it holds one)", st.t0);
        }
        return Ok(None);
    }
    let o = &sg.tx.outputs[0];
    let obj = OLive { s: q, value: o.value, id: o.covenant.map(|c| c.covenant_id), op: TransactionOutpoint { transaction_id: sg.tx.id(), index: 0 }, daa: now.max(0) as u64 };
    let mut change = change_of(w, &sg);
    Ok(answer(w, node, &mut change, &lib, obj, on, said, tk, true).err())
}

/// The answer of the disputed point of `obj` (an end beside the companion, or a row) on the coin `coin`, by its exact
/// verdict: the transaction, the verdict and the copies it writes after its object.
#[allow(clippy::too_many_arguments)]
fn answer_built(w: &Watch, node: &mut N, lib: &[u8; 32], obj: &OLive<Pointed>, on: &OptionBilateral, tk: &PosWithdraw, coin: &KeyUtxo) -> R<(OBuilt, bool, Vec<OMade>)> {
    let q = obj.s;
    let at = q.point;
    if at == 0 {
        let name = if q.st.kind == KIND_WITHDRAW || os::is_step(q.st.kind, tk) { "KpfBiAnswerWithdrawOption" } else { "KpfBiAnswerCloseOption" };
        let s = script(w, lib, name, node)?;
        let risk = script(w, lib, "KpfBiRiskOption", node)?;
        let (b, r) = ob::option_answer_end(lib, obj, on, tk, &s, &risk, w.funder, payer(w, coin), None, None).map_err(e)?;
        return Ok((b, r, vec![OMade::Script(1, name), OMade::Script(2, "KpfBiRiskOption")]));
    }
    if at % 2 == 1 {
        let i = ((at + 1) / 2) as usize;
        let l = on.legs.get(i - 1).ok_or("the row disputed is beyond the position's legs: not answered by the loop")?;
        let name = if l.is_option() { "KpfBiAnswerRowOption" } else { "KpfStmtAnswerRow" };
        let s = script(w, lib, name, node)?;
        let (b, r) = ob::option_answer_row(lib, obj, on, tk, &s, w.funder, payer(w, coin), None).map_err(e)?;
        return Ok((b, r, vec![OMade::Script(1, name)]));
    }
    Err("a price is answered by the committee's price note or by a day note, not exactly".into())
}

/// The answer of the disputed point of `obj` (an end or a row) on a coin of the pool, by its exact verdict; `chained`: on
/// the dispute just sent.
#[allow(clippy::too_many_arguments)]
fn answer(w: &Watch, node: &mut N, pool: &mut Vec<KeyUtxo>, lib: &[u8; 32], obj: OLive<Pointed>, on: &OptionBilateral, said: &[u8], tk: &PosWithdraw, chained: bool) -> R<()> {
    let coin = coin_of(w, pool)?;
    let q = obj.s;
    let (b, right, scripts) = answer_built(w, node, lib, &obj, on, tk, &coin)?;
    println!("answer{}: the point {} of the option statement is {}", if chained { ", chained on the dispute" } else { "" }, q.point, if right { "RIGHT: the statement stands again" } else { "WRONG: the option position again; half the stater's bond to the funder" });
    let made = if right { OptionObj::Statement { on: on.clone(), st: q.st.again(), said: said.to_vec() } } else { OptionObj::Position(on.clone()) };
    let mut m = vec![OMade::Obj(0, made)];
    m.extend(scripts);
    send(w, node, "statement answer", b, Some(Bound::Before(obj.daa as i64 + q.lapse_age())), lib, &m).map(|_| ())
}

/// Duty 2 (Z7, as `bwatch::shield`): a right point of a wrong option statement disputed (a shield) answered RIGHT at
/// once, and the wrong point `pt` disputed after it, chained on the statement that stands again (read as a statement of
/// the disputed point's landing).
#[allow(clippy::too_many_arguments)]
fn shield(w: &Watch, node: &mut N, state: &mut State, pool: &mut Vec<KeyUtxo>, en: &OEntry, on: &OptionBilateral, q: &Pointed, said: &[u8], tk: &PosWithdraw, pt: i64) -> R<()> {
    let coin = coin_of(w, pool)?;
    let lib = en.l.lib;
    let obj = olive(&en.l, *q);
    let (b, right, scripts) = answer_built(w, node, &lib, &obj, on, tk, &coin)?;
    if !right {
        return Err(format!("the point {} disputed is not right after all: it is answered wrong as it is", q.point));
    }
    let again = q.st.again();
    println!("answer: the point {} of the option statement is RIGHT: the statement stands again", q.point);
    let mut m = vec![OMade::Obj(0, OptionObj::Statement { on: on.clone(), st: again, said: said.to_vec() })];
    m.extend(scripts);
    let sg = send(w, node, "statement answer", b, Some(Bound::Before(obj.daa as i64 + q.lapse_age())), &lib, &m)?;
    let o = &sg.tx.outputs[0];
    let stmt = OLive { s: again, value: o.value, id: o.covenant.map(|c| c.covenant_id), op: TransactionOutpoint { transaction_id: sg.tx.id(), index: 0 }, daa: obj.daa };
    let mut change = change_of(w, &sg);
    let c2 = coin_of(w, &mut change)?;
    let s = script(w, &lib, "KpfStmtDisputePoint", node)?;
    let (b2, q2) = tb::bilateral_point_asking(&lib, &stmt, &s, w.funder, pt, &hint(on, &again, pt), payer(w, &c2)).map_err(e)?;
    println!("dispute: the point {pt} of the option statement standing again, a bond of {} KAS, by DAA {}", fmt_kas(again.bond as i128), again.last_dispute());
    let sg2 = send(w, node, "statement dispute", b2, Some(Bound::Land(again.last_dispute())), &lib, &[OMade::Obj(0, OptionObj::Pointed { on: on.clone(), q: q2, said: said.to_vec() }), OMade::Script(1, "KpfStmtDisputePoint")])?;
    let st_redeem = kpf_protocol::thin_artifacts::kit().object(&lib, &again.hash());
    kept_dispute(w, node, state, &sg2, &lib, &q2, (&st_redeem[..], stmt.op), &c2, again.last_dispute());
    state.disputed.push((to_hex(&again.again().hash()), pid(on), pt));
    Ok(())
}

/// What proves a disputed price of row `i` (from 0) of `st` either way: an ended option's by the day notes of the folder,
/// an unended leg's by the committee's price of the statement's time the loop holds (`Held::verdict`). `Err`: why the
/// loop holds nothing of it.
fn proved(w: &Watch, on: &OptionBilateral, st: &Statement, tk: &PosWithdraw, i: usize) -> Result<Option<bool>, String> {
    if os::priced_by_day(on, i, st.t0) {
        return day_verdict(w, on, st, tk, i);
    }
    let l = on.legs[i];
    let xl = os::as_xleg(&l);
    let row = tk.rows.get(i).ok_or("the point is beyond the trace")?;
    committee_price(w, &xl, st.t0).map(|h| h.verdict(&xl, row.a, on.x.t.g_bps, os::favours_up(on, &l, &st.stater_key)))
}

/// Duty 2: a disputed price answered: an ended option's by a day note of the folder whose band proves `want` (spent by
/// `read` and written again), an unended leg's by the committee's price note of its market at the statement's time
/// (`cited_for`: cited, or written first from the members' signed prices or posts), by `KpfBiAnswerPriceOption`; sent
/// only where `allow` takes the verdict.
#[allow(clippy::too_many_arguments)]
fn price_answer(w: &Watch, node: &mut N, pool: &mut Vec<KeyUtxo>, en: &OEntry, on: &OptionBilateral, q: &Pointed, said: &[u8], tk: &PosWithdraw, allow: &dyn Fn(bool) -> bool, want: Want) -> R<String> {
    let st = q.st;
    let i = (q.point / 2) as usize;
    let l = *on.legs.get(i.wrapping_sub(1)).ok_or("the point is no leg's price")?;
    let lib = en.l.lib;
    let obj = olive(&en.l, *q);
    let verdict = |right: bool| if right { "RIGHT: the statement stands again; a quarter of the disputer's bond to the funder" } else { "WRONG: the option position again; half the stater's bond to the funder" };
    let made = |right: bool| if right { OptionObj::Statement { on: on.clone(), st: st.again(), said: said.to_vec() } } else { OptionObj::Position(on.clone()) };
    let by = Some(Bound::Before(en.l.f.daa.unwrap_or(0) as i64 + q.lapse_age()));
    if os::priced_by_day(on, i - 1, st.t0) {
        let (path, note) = day_notes(w, &l).into_iter().find(|(_, n)| os::price_verdict(on, tk, &st.stater_key, i - 1, n.s.lo, n.s.hi, n.s.spread) == Some(want.right)).ok_or_else(|| format!("no day note of DAA {} in the folder proves it {}", l.day, if want.right { "RIGHT" } else { "WRONG" }))?;
        let note = day_note_at(w, node, &path, note)?;
        let s = script(w, &lib, "KpfBiAnswerPriceOption", node)?;
        let coin = coin_of(w, pool)?;
        let (b, right) = ob::option_answer_price(&lib, &obj, on, tk, &s, ob::OptionPriceSource::Day(&note), w.funder, payer(w, &coin), None).map_err(e)?;
        if !allow(right) {
            return Err(format!("the day note answers it {}, which is not the loop's to send", if right { "RIGHT" } else { "WRONG" }));
        }
        send(w, node, "statement answer", b, by, &lib, &[OMade::Obj(0, made(right)), OMade::Script(1, "KpfBiAnswerPriceOption")])?;
        return Ok(format!("answer: the day's price of {} (point {}) by the day note {path} of DAA {} (read and written again): {}", en.path, q.point, l.day, verdict(right)));
    }
    let xl = os::as_xleg(&l);
    let (copy, cited) = match cited_for(w, node, pool, &lib, &xl, st.t0, &en.path, want)? {
        Ok(c) => c,
        Err(said) => return Ok(said),
    };
    let s = script(w, &lib, "KpfBiAnswerPriceOption", node)?;
    let coin = coin_of(w, pool)?;
    let (b, right) = ob::option_answer_price(&lib, &obj, on, tk, &s, ob::OptionPriceSource::Cite(&copy, &cited), w.funder, payer(w, &coin), None).map_err(e)?;
    if !allow(right) {
        return Err(format!("the committee's price note answers it {}, which is not the loop's to send", if right { "RIGHT" } else { "WRONG" }));
    }
    send(w, node, "statement answer", b, by, &lib, &[OMade::Obj(0, made(right)), OMade::Script(1, "KpfBiAnswerPriceOption"), OMade::Script(2, "KpfPriceCite")])?;
    Ok(format!("answer: the price of {} (point {}) by the committee's price note of DAA {}: {}", en.path, q.point, st.t0, verdict(right)))
}

/// Duty 2: a disputed point nobody answered lapses (both bonds back, the position again), a dispute that landed late is
/// dismissed (the statement again).
#[allow(clippy::too_many_arguments)]
fn lapse_or_dismiss(w: &Watch, node: &mut N, pool: &mut Vec<KeyUtxo>, en: &OEntry, on: &OptionBilateral, q: &Pointed, said: &[u8], landed: u64, dismiss: bool) -> R<()> {
    let coin = coin_of(w, pool)?;
    let lib = en.l.lib;
    let s = script(w, &lib, "KpfStmtDisputePoint", node)?;
    let obj = OLive { daa: landed, ..olive(&en.l, *q) };
    if dismiss {
        let b = tb::bilateral_dismiss(&lib, &obj, &s, w.funder, payer(w, &coin)).map_err(e)?;
        println!("dismiss: the dispute of the option statement landed after the last time to dispute");
        send(w, node, "statement dismiss", b, None, &lib, &[OMade::Obj(0, OptionObj::Statement { on: on.clone(), st: q.st.again(), said: said.to_vec() }), OMade::Script(1, "KpfStmtDisputePoint")]).map(|_| ())
    } else {
        let b = tb::bilateral_lapse(&lib, &obj, &s, payer(w, &coin)).map_err(e)?;
        println!("lapse: nobody answered the point {} of the option statement within the period: the option position again, both bonds back", q.point);
        send(w, node, "statement lapse", b, Some(Bound::Race), &lib, &[OMade::Obj(0, OptionObj::Position(on.clone())), OMade::Script(1, "KpfStmtDisputePoint")]).map(|_| ())
    }
}

// ---------------------------------------------------------------- apply and void (3)

/// The position a withdrawal or a step leaves, as its end holds it (`option_stmt::withdraw_end` with the companion's
/// head); `None` where its end would answer it wrong or its outputs are not those the end holds.
fn left_by(on: &OptionBilateral, st: &Statement, said: &[u8], tk: &PosWithdraw) -> Option<OptionBilateral> {
    let hd = os::risk_head(on, st.kind, st.t0, said)?;
    let line = os::line_written(on, st.kind, tk, &st.stater_key, st.t0);
    let (outs, after) = os::withdraw_end(on, st.kind, st.t0, tk, &st.stater_key, st.held, &hd, line)?;
    (outs == st.outs).then_some(after)
}

/// Duty 3: an option statement that stood applied: an end's payments, or the position a withdrawal or a step leaves.
#[allow(clippy::too_many_arguments)]
fn apply(w: &Watch, node: &mut N, pool: &mut Vec<KeyUtxo>, en: &OEntry, on: &OptionBilateral, st: &Statement, said: &[u8], landed: u64) -> R<()> {
    let tk = PosWithdraw::read(said).ok_or("the statement's words are not a statement's")?;
    let coin = coin_of(w, pool)?;
    let lib = en.l.lib;
    let s = script(w, &lib, "KpfStmtApply", node)?;
    let b = tb::bilateral_apply(&lib, &OLive { daa: landed, ..olive(&en.l, *st) }, &s, payer(w, &coin)).map_err(e)?;
    let whose = if w.me.contains(&st.stater_key) { "your own" } else { "the counterparty's: a statement left unapplied freezes the position" };
    let mut made = vec![OMade::Script(1, "KpfStmtApply")];
    if st.kind == KIND_WITHDRAW || os::is_step(st.kind, &tk) {
        let after = left_by(on, st, said, &tk).ok_or("the statement's end would answer it wrong: not applied by the loop")?;
        println!("apply: {} stood its dispute period ({whose}): the option position goes on, A {} KAS, B {} KAS", en.path, fmt_kas(after.x.a_margin as i128), fmt_kas(after.x.b_margin as i128));
        made.insert(0, OMade::Obj(0, OptionObj::Position(after)));
    } else {
        let pays: Vec<String> = st.outs.list().iter().map(|o| format!("{} KAS to {}", fmt_kas(o.value as i128), p2pk_address(&o.to, w.net))).collect();
        println!("apply: {} stood its dispute period ({whose}): the option position ends: {}", en.path, pays.join(", "));
    }
    send(w, node, "statement apply", b, None, &lib, &made).map(|_| ())
}

/// Duty 3: an option statement on a watched position that landed beyond its max delay voided (`KpfStmtVoid` shown the
/// option position it binds: `option_build::option_void`): the option position again. Sent again each round; said after
/// `VOID_ROUNDS` rounds.
#[allow(clippy::too_many_arguments)]
fn void_late(w: &Watch, node: &mut N, state: &mut State, pool: &mut Vec<KeyUtxo>, en: &OEntry, on: &OptionBilateral, st: &Statement, landed: u64, now: i64, alarms: &mut Vec<String>) -> R<()> {
    let h = to_hex(&st.hash());
    match state.voided.iter_mut().find(|(x, _, _)| *x == h) {
        Some(v) => {
            v.2 += 1;
            if v.2 >= VOID_ROUNDS {
                alarms.push(format!("the void of {} was first sent at DAA {} and has not landed in {} rounds: the late option statement holds the position; the loop sends it again each round. A node that holds the first void refuses another of the same coin: wait for it, or `statement void --statement FILE --fee-rate N` from another funder", en.path, v.1, v.2));
            }
        }
        None => state.voided.push((h, now, 0)),
    }
    let coin = coin_of(w, pool)?;
    let lib = en.l.lib;
    let s = script(w, &lib, "KpfStmtVoid", node)?;
    let b = ob::option_void(&lib, &OLive { daa: landed, ..olive(&en.l, *st) }, on, &s, w.funder, payer(w, &coin)).map_err(e)?;
    let after = on.voided(st, landed);
    println!("void: {} landed at DAA {landed}, beyond its max delay (its time {} and {} DAA): nobody disputes or applies it; {}; the option position again", en.path, st.t0, st.max_delay, crate::reserve_cmds::void_told(st, landed, &on.shown()));
    // (At the relay floor where the loop's own key or its funder stated it; another's holds the position: the node's
    // estimate, to land soon, review T36-2.)
    let bound = (!w.me.contains(&st.stater_key) && st.stater_key != w.funder).then_some(Bound::Before(now + VOID_SOON));
    send(w, node, "statement void", b, bound, &lib, &[OMade::Obj(0, OptionObj::Position(after)), OMade::Script(1, "KpfStmtVoid")]).map(|_| ())
}

// ---------------------------------------------------------------- the round's duties 1 to 3

/// The loop's duties on the folder's option objects (the module's 1 to 3), after the bilateral positions'.
#[allow(clippy::too_many_arguments)]
pub(super) fn duties(w: &Watch, node: &mut N, state: &mut State, pool: &mut Vec<KeyUtxo>, others: &[Entry], now: i64, alarms: &mut Vec<String>, unfinished: &mut Vec<String>, retry: &mut Vec<u64>, wrong: &mut HashMap<String, (String, String)>) {
    let (all, unread) = folder(w);
    for u in &unread {
        alarms.push(format!("an option file of the folder is not read: {u}. A position the loop cannot read is not disputed blind (3.1)"));
    }
    let watch = w.jobs.contains(&"watch");
    let keep = w.jobs.contains(&"keep");
    let salt = state.salt();
    let watched_all: Vec<&OEntry> = all.iter().filter(|en| watched(w, &en.l.obj)).collect();
    if !watched_all.is_empty() {
        println!("{} option object(s) of the watched keys", watched_all.len());
    }
    let later = |st: &Statement, retry: &mut Vec<u64>| {
        if now + RETRY_DAA < st.last_dispute() {
            retry.push((now + RETRY_DAA) as u64);
        }
    };
    let stopped = |on: &OptionBilateral, state: &State| state.stopped.iter().find(|(p, _)| *p == pid(on)).map(|(_, why)| why.clone());
    // (A bond lost: an option statement the loop disputed stands again by a right answer: disputed no more, 3.3.)
    for en in &watched_all {
        let OptionObj::Statement { st, .. } = &en.l.obj else { continue };
        let h = to_hex(&st.hash());
        let Some((_, p, k)) = state.disputed.iter().find(|(a, _, _)| *a == h).cloned() else { continue };
        let by: Vec<String> = en.l.v.get("by").and_then(Value::as_array).map(|v| v.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default();
        if by.iter().any(|n| n == "KpfStmtDisputePoint") {
            alarms.push(format!("your dispute of point {k} of the option statement that stands again in {} landed after the last time to dispute and was dismissed: its bond is lost (review IR3-3)", en.path));
        } else if by.iter().any(|n| n.contains("Answer")) {
            if !state.stopped.iter().any(|(s, _)| *s == p) {
                state.stopped.push((p.clone(), format!("its dispute of point {k} of an option statement was answered right: a bond lost")));
            }
        } else {
            alarms.push(format!("the option statement you disputed (point {k}) stands again in {}: answered right or dismissed; the folder does not say which", en.path));
        }
        state.disputed.retain(|(a, _, _)| *a != h);
    }
    for en in &watched_all {
        if let Some(why) = stopped(position_of(&en.l.obj), state) {
            alarms.push(format!("the option position {} ({}) is disputed no more: {why}", pid(position_of(&en.l.obj)), en.path));
        }
    }
    let disputing = spending(state);
    // ---- 1: the other side's wrong option statements disputed.
    if watch {
        for en in &watched_all {
            let OptionObj::Statement { on, st, said } = &en.l.obj else { continue };
            if w.me.contains(&st.stater_key) && !guards_other(&w.me, w.funder, &on.x.a_key, &on.x.b_key, &st.stater_key) {
                continue;
            }
            let Some(tk) = PosWithdraw::read(said) else { continue };
            let Some(landed) = en.l.f.daa else {
                alarms.push(format!("an option statement on your position has no landing in its file ({}): give --node, or its DAA", en.path));
                continue;
            };
            if !st.in_time(landed) || disputing.contains(&en.l.f.op) {
                continue;
            }
            let (pt, why) = match judged(w, on, st, &tk) {
                Ok(Some(v)) => v,
                Ok(None) => continue,
                Err(x) => {
                    alarms.push(format!("{} on your option position ({}): {x}", kind_word(st.kind), en.path));
                    later(st, retry);
                    continue;
                }
            };
            println!("WRONG: {} of an option position by side {} of DAA {}: {why} (point {pt})", kind_word(st.kind), side_word(stater_of(st.kind, tk.side)), st.t0);
            let judged = format!("{why} (point {pt})");
            let key = to_hex(&st.hash());
            if let Some(s) = stopped(on, state) {
                alarms.push(format!("not disputed: the option position is stopped ({s})"));
                wrong.insert(key, (judged, format!("not disputed: the position is stopped ({s})")));
                continue;
            }
            if let Some(x) = over_bond_max(w, pt, st.bond) {
                alarms.push(format!("not disputed: {x}: the lie takes the option position's margin unless somebody disputes it by DAA {}", st.last_dispute()));
                wrong.insert(key, (judged, format!("not disputed: {x}")));
                continue;
            }
            if now >= st.last_dispute() || landed as i64 >= st.last_dispute() {
                alarms.push(format!("not disputed: the last time to dispute it, DAA {}, is past: a dispute is dismissed", st.last_dispute()));
                wrong.insert(key, (judged, format!("not disputed: the last time to dispute it, DAA {}, is past", st.last_dispute())));
                continue;
            }
            let done = match dispute(w, node, state, pool, en, on, st, said, &tk, landed, pt, now) {
                Ok(None) => "disputed this round".to_string(),
                Ok(Some(x)) => {
                    alarms.push(format!("the dispute of {} was sent; its answer chained on it was not: {x}", en.path));
                    unfinished.push(format!("the answer of {}", en.path));
                    "disputed this round (its answer not sent)".to_string()
                }
                Err(x) => {
                    alarms.push(format!("the dispute of {} was not sent: {x}", en.path));
                    unfinished.push(format!("the dispute of {}", en.path));
                    format!("its dispute was not sent ({x})")
                }
            };
            wrong.insert(key, (judged, done));
        }
    }
    for (k, (judged, _)) in wrong.iter() {
        if !state.wrong.iter().any(|(s, _)| s == k) {
            state.wrong.push((k.clone(), judged.clone()));
        }
    }
    // ---- 2: disputed option statements on the watched positions.
    if watch || keep {
        for en in &watched_all {
            let OptionObj::Pointed { on, q, said } = &en.l.obj else { continue };
            let Some(tk) = PosWithdraw::read(said) else { continue };
            let Some(landed) = en.l.f.daa else { continue };
            let st = &q.st;
            if landed as i64 > st.last_dispute() {
                if keep {
                    if let Err(x) = lapse_or_dismiss(w, node, pool, en, on, q, said, landed, true) {
                        alarms.push(format!("the dismiss of {} was not sent: {x}", en.path));
                        unfinished.push(format!("the dismiss of {}", en.path));
                    }
                }
                continue;
            }
            if landed as i64 + q.lapse_age() <= now {
                if keep {
                    let at = lapse_at(&salt, q, landed as i64);
                    let need = lapse_now(w, q, due_now(w, on, en.l.f.amount as i64 - 2 * st.bond, now), funder_short(w, pool, others));
                    if now < at && need.is_none() {
                        retry.push(at as u64);
                        continue;
                    }
                    if let Some(why) = need {
                        println!("lapse at once: {why} ({})", en.path);
                    }
                    if let Err(x) = lapse_or_dismiss(w, node, pool, en, on, q, said, landed, false) {
                        alarms.push(format!("the lapse of {} was not sent: {x}", en.path));
                        unfinished.push(format!("the lapse of {}", en.path));
                    }
                }
                continue;
            }
            if !watch {
                continue;
            }
            let ours_stated = w.me.contains(&st.stater_key) && !guards_other(&w.me, w.funder, &on.x.a_key, &on.x.b_key, &st.stater_key);
            let ours_disputed = w.me.contains(&q.disputer) || q.disputer == w.funder;
            let verdict = judged(w, on, st, &tk);
            let whole_right = matches!(verdict, Ok(None));
            let wrong_at = verdict.as_ref().ok().and_then(|v| v.as_ref().map(|(p, _)| *p));
            let allow = |right: bool| if right { !ours_disputed && (ours_stated || whole_right) } else { !ours_stated };
            match exact(on, st, &tk, q.point) {
                // An end or a row: its verdict known here.
                Some(v) if allow(v) => {
                    if v && !ours_stated {
                        println!("a right point {} of the other side's option statement is disputed by {} ({}): answered RIGHT (item 9)", q.point, if q.disputer == st.stater_key { "its own key, which holds the position off" } else { "another key" }, en.path);
                    }
                    if let Err(x) = answer(w, node, pool, &en.l.lib, olive(&en.l, *q), on, said, &tk, false) {
                        alarms.push(format!("the answer of {} was not sent: {x}", en.path));
                        unfinished.push(format!("the answer of {}", en.path));
                    }
                }
                // (Z7: a right point of the other side's statement, wrong at another point, disputed (a shield).)
                Some(true) if !ours_stated => match wrong_at {
                    Some(pt) if now < st.last_dispute() => {
                        println!("a SHIELD: the point {} of a wrong option statement is disputed ({}): it is answered right at once, and the wrong point {pt} disputed after it (Z7)", q.point, if q.disputer == st.stater_key { "by its own stater" } else { "by another key" });
                        if let Err(x) = shield(w, node, state, pool, en, on, q, said, &tk, pt) {
                            alarms.push(format!("the shield of {} was not countered: {x}", en.path));
                            unfinished.push(format!("the shield of {}", en.path));
                        }
                    }
                    Some(pt) => alarms.push(format!("a SHIELD: the right point {} of an option statement wrong at its point {pt} is disputed ({}) and its last time to dispute, DAA {}, is past: not answered, so that it lapses unless its stater answers it", q.point, en.path, st.last_dispute())),
                    None => {
                        if let Err(x) = &verdict {
                            alarms.push(format!("a disputed option statement on your position ({}): {x}", en.path));
                            later(st, retry);
                        }
                    }
                },
                Some(_) => {}
                // A price: the day note, or the committee's price note the loop holds or writes.
                None => {
                    let i = (q.point / 2) as usize;
                    let (Some(l), Some(row)) = (on.legs.get(i.wrapping_sub(1)), tk.rows.get(i.wrapping_sub(1))) else { continue };
                    let up = os::favours_up(on, l, &st.stater_key);
                    let by_day = l.ended(st.t0);
                    match proved(w, on, st, &tk, i - 1) {
                        Ok(Some(v)) if allow(v) => match price_answer(w, node, pool, en, on, q, said, &tk, &allow, Want { a: row.a, up, g_bps: on.x.t.g_bps, right: v }) {
                            Ok(s) => println!("{s}"),
                            Err(x) => {
                                alarms.push(format!("the {} of {} (point {}) is disputed and not answered: {x}. Unanswered by DAA {} it lapses, both bonds back", if by_day { "day's price" } else { "price" }, en.path, q.point, landed as i64 + q.lapse_age()));
                                if now + RETRY_DAA < landed as i64 + q.lapse_age() {
                                    retry.push((now + RETRY_DAA) as u64);
                                }
                            }
                        },
                        Ok(Some(_)) => {}
                        Ok(None) => println!("the {} of {} (point {}) is proved neither way by the {}: not answered; it lapses at DAA {}, both bonds back", if by_day { "day's price" } else { "price" }, en.path, q.point, if by_day { "day notes' bands" } else { "committee's band" }, landed as i64 + q.lapse_age()),
                        Err(why) => {
                            let would = (ours_stated && !ours_disputed) || (!ours_stated && wrong_at == Some(q.point)) || (!ours_stated && !ours_disputed && whole_right && q.disputer == st.stater_key);
                            if would {
                                alarms.push(format!("the {} of {} (point {}) is disputed and not answered: {why}. Unanswered by DAA {} it lapses, both bonds back", if by_day { "day's price" } else { "price" }, en.path, q.point, landed as i64 + q.lapse_age()));
                                if now + RETRY_DAA < landed as i64 + q.lapse_age() {
                                    retry.push((now + RETRY_DAA) as u64);
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    if !keep {
        return;
    }
    // ---- 3: option statements that stood applied (never one judged wrong), late ones voided.
    for en in &watched_all {
        let OptionObj::Statement { on, st, said } = &en.l.obj else { continue };
        let Some(landed) = en.l.f.daa else { continue };
        if !st.in_time(landed) && st.max_delay < LATE_AGAIN {
            if let Err(x) = void_late(w, node, state, pool, en, on, st, landed, now, alarms) {
                alarms.push(format!("{} was not voided: {x}", en.path));
                unfinished.push(format!("the void of {}", en.path));
            }
            continue;
        }
        if now < landed as i64 + st.dispute_period && (landed as i64) < st.last_dispute() {
            continue;
        }
        let kept = || state.wrong.iter().find(|(s, _)| *s == to_hex(&st.hash())).map(|(_, j)| (j.clone(), "judged so in an earlier round, and kept (review T36-6)".to_string()));
        if let Some((judged, done)) = wrong.get(&to_hex(&st.hash())).cloned().or_else(kept) {
            alarms.push(format!("not applied: {} was judged WRONG: {judged}; {done}. The loop applies no statement it judged wrong: dispute it by hand by DAA {} (`statement dispute`), or apply it by hand where you judge it right (`statement apply`)", en.path, st.last_dispute()));
            continue;
        }
        let at = landed as i64 + st.dispute_period + if w.me.contains(&st.stater_key) { 0 } else { apply_delay(&salt, st) };
        if now < at {
            retry.push(at as u64);
            continue;
        }
        if let Err(x) = apply(w, node, pool, en, on, st, said, landed) {
            alarms.push(format!("{} was not applied: {x}", en.path));
            unfinished.push(format!("the application of {}", en.path));
        }
    }
}

// ---------------------------------------------------------------- the liquidation by R (4)

/// What duty 4 states of an option position: the side liquidated, the grid time, the price stated (the reading moved
/// against the liquidator) and the statement (a step where one restores, else the whole).
struct Due {
    other: i64,
    t0: i64,
    p: i64,
    s: os::Stated,
}

/// Duty 4's test (as `bwatch::liquidation_due`): where the participant's own loop liquidates the other side of `p`
/// (holding `held`) by R at the newest grid reading of its one market, moved against the liquidator (E5, the favour
/// `option_stmt::favours_up` of the first leg), its own time come and no option of it ended at that time (an ended
/// option's price is its day's: item 5 closes it). `None`: not due, or not this loop's.
fn liquidation_due(w: &Watch, p: &OptionBilateral, held: i64, now: i64) -> Option<Due> {
    let mine = own_side(w, p)?;
    let other = 3 - mine;
    let first = *p.legs.first()?;
    if p.legs.iter().any(|l| l.market != first.market || l.committee != first.committee) {
        return None;
    }
    let (t0, x, _) = newest(w, &first.market)?;
    if now - t0 > p.x.t.late_daa || t0 < p.x.time_of(mine).unwrap_or(0) || p.legs.iter().any(|l| l.ended(t0)) {
        return None;
    }
    let key = p.key_of(mine)?;
    let px = shade_up(x, os::favours_up(p, &first, &key), &os::as_xleg(&first), p.x.t.g_bps);
    let s = p.liq_or_step(other, &vec![px; p.legs.len()], t0, held).ok().flatten()?;
    Some(Due { other, t0, p: px, s })
}

/// Items 6 and 14 on an option position: whether the watched side's liquidation of the other side is due (`lapse_now`'s
/// reason to lapse a dispute nobody answered at once).
fn due_now(w: &Watch, p: &OptionBilateral, held: i64, now: i64) -> Option<&'static str> {
    (w.jobs.contains(&"liquidate") && liquidation_due(w, p, held, now).is_some()).then_some(LIQUIDATION_DUE)
}

/// Duty 4 on the watched option positions (job liquidate): the other side stepped or liquidated where
/// `liquidation_due` finds it below its line by R. Sent and not waited for: the next round looks at it (review T36-3).
pub(super) fn liquidations(w: &Watch, node: &mut N, state: &mut State, pool: &mut Vec<KeyUtxo>, now: i64, alarms: &mut Vec<String>) {
    let (all, _) = folder(w);
    let busy = spending(state);
    for en in all.iter().filter(|en| watched(w, &en.l.obj)) {
        let OptionObj::Position(p) = &en.l.obj else { continue };
        if busy.contains(&en.l.f.op) {
            continue;
        }
        let Some(d) = liquidation_due(w, p, en.l.f.amount as i64, now) else { continue };
        if let Err(x) = liquidate(w, node, state, pool, en, p, &d, now) {
            alarms.push(format!("the liquidation of {} was not sent: {x}", en.path));
        }
    }
}

/// Duty 4: the statement `d` on the option position of `en`, by the watched side's key.
#[allow(clippy::too_many_arguments)]
fn liquidate(w: &Watch, node: &mut N, state: &mut State, pool: &mut Vec<KeyUtxo>, en: &OEntry, p: &OptionBilateral, d: &Due, now: i64) -> R<()> {
    let mine = 3 - d.other;
    if p.bond_of(mine) > w.bond_max.get() {
        return Err(format!("its bond is {} KAS, above --bond-max", fmt_kas(p.bond_of(mine) as i128)));
    }
    let key = p.key_of(mine).ok_or("a side")?;
    if os::is_step(KIND_LIQUIDATE, &d.s.tk) {
        println!("liquidate: side {} of the option position {} stands below its line by R at {} KAS (grid time {}; now {now}): the least step that restores it, {} units cut, the fee {} KAS", side_word(d.other), en.path, fmt_kas(d.p as i128), d.t0, d.s.tk.cut() as f64 / p.legs[0].scale as f64, fmt_kas(d.s.tk.amount as i128));
    } else {
        println!("liquidate: side {} of the option position {} stands below its line by R at {} KAS (grid time {}; now {now}) and no step of it restores it: the whole", side_word(d.other), en.path, fmt_kas(d.p as i128), d.t0);
    }
    let deadline = d.t0 + p.x.t.late_daa;
    let on = p.bound_by(KIND_LIQUIDATE, d.other, d.t0, &key);
    stated(w, node, state, pool, en, p, &d.s, on, deadline, "position liquidate (the loop's, by R)")
}

/// The loop's own statement `s` on the option position `p` of `en` (a liquidation or a close at the day), bound to land
/// by `deadline`, sent and kept (`kept_statement`).
#[allow(clippy::too_many_arguments)]
fn stated(w: &Watch, node: &mut N, state: &mut State, pool: &mut Vec<KeyUtxo>, en: &OEntry, p: &OptionBilateral, s: &os::Stated, on: OptionBilateral, deadline: i64, title: &str) -> R<()> {
    let lib = en.l.lib;
    let coin = coin_for(w, pool, s.st.bond.saturating_add(DISPUTE_FEES))?;
    let script = script(w, &lib, "KpfBiStateOption", node)?;
    let b = ob::option_stated(&lib, &olive(&en.l, p.clone()), &script, s, payer(w, &coin)).map_err(e)?;
    let sg = send(w, node, title, b, Some(Bound::Land(deadline)), &lib, &[OMade::Obj(0, OptionObj::Statement { on, st: s.st, said: s.tk.said() }), OMade::Script(1, "KpfBiStateOption")])?;
    kept_statement(w, node, state, &sg, &lib, &s.st, en, &coin, deadline);
    Ok(())
}

// ---------------------------------------------------------------- the close at the day (5)

/// Duty 5 (job keep, the participant's own key; 8.1, 4): at or after its options' day, the watched option position
/// closed by the side's key at the round's grid time, every ended option at the price of a day note of its day in the
/// folder. Where the grid time leaves less than `CLOSE_ROOM` DAA of the max delay, at the next one; where no day note
/// of the day is in the folder, said (an alarm `NOTE_LATE` DAA after the day). Sent and not waited for.
#[allow(clippy::too_many_arguments)]
pub(super) fn closes(w: &Watch, node: &mut N, state: &mut State, pool: &mut Vec<KeyUtxo>, now: i64, alarms: &mut Vec<String>, unfinished: &mut Vec<String>, retry: &mut Vec<u64>) {
    let (all, _) = folder(w);
    let busy = spending(state);
    let g = crate::reserve_cmds::GRID_DAA;
    for en in all.iter().filter(|en| watched(w, &en.l.obj)) {
        let OptionObj::Position(p) = &en.l.obj else { continue };
        let Some(d) = last_day(p) else { continue };
        if now < d {
            continue;
        }
        let Some(mine) = own_side(w, p) else { continue };
        if busy.contains(&en.l.f.op) {
            println!("{}: the loop's statement on it is sent and looked at each round until it lands or its time passes", en.path);
            continue;
        }
        let t0 = now - now.rem_euclid(g);
        let own = p.x.time_of(mine).unwrap_or(0);
        if t0 < own {
            println!("the option position {} is closed at its day from side {}'s own time, DAA {own}", en.path, side_word(mine));
            retry.push((own + (g - own.rem_euclid(g)) % g + 1) as u64);
            continue;
        }
        if t0 + p.x.t.late_daa - now < CLOSE_ROOM {
            println!("the option position {} is closed at its day at the next grid time, DAA {} (this one leaves less than {CLOSE_ROOM} DAA of its max delay)", en.path, t0 + g);
            retry.push((t0 + g + 1) as u64);
            continue;
        }
        let mut prices = vec![];
        let mut missing: Option<String> = None;
        for l in &p.legs {
            if !l.is_option() {
                missing = Some("a futures leg beside an option is not closed at the day by the loop (no position of O1 holds one): `position close --price` by hand".into());
                break;
            }
            match day_notes(w, l).first() {
                Some((_, n)) => prices.push(n.s.price),
                None => {
                    missing = Some(no_note_said(l));
                    break;
                }
            }
        }
        if let Some(x) = missing {
            let line = format!("the option position {} is not closed at its day DAA {d}: {x}", en.path);
            if now > d + NOTE_LATE {
                alarms.push(line);
            } else {
                println!("{line}");
            }
            retry.push((t0 + g + 1) as u64);
            continue;
        }
        let s = match p.close(mine, &prices, t0, en.l.f.amount as i64) {
            Ok(s) => s,
            Err(x) => {
                alarms.push(format!("the close at the day of {} is refused by the tool: {x}", en.path));
                continue;
            }
        };
        if s.st.bond > w.bond_max.get() {
            alarms.push(format!("the close at the day of {} is not sent: its bond is {} KAS, above --bond-max", en.path, fmt_kas(s.st.bond as i128)));
            continue;
        }
        let key = p.key_of(mine).expect("a side");
        let pays: Vec<String> = s.st.outs.list().iter().map(|o| format!("{} KAS to {}", fmt_kas(o.value as i128), p2pk_address(&o.to, w.net))).collect();
        println!("close at the day: the option position {} by side {} at DAA {t0}, its options at their day note's price {} KAS: {}", en.path, side_word(mine), fmt_kas(prices[0] as i128), pays.join(", "));
        let on = p.bound_by(KIND_CLOSE, mine, t0, &key);
        if let Err(x) = stated(w, node, state, pool, en, p, &s, on, t0 + p.x.t.late_daa, "position close (the loop's, at the day)") {
            alarms.push(format!("the close at the day of {} was not sent: {x}", en.path));
            unfinished.push(format!("the close at the day of {}", en.path));
        }
    }
}

// ---------------------------------------------------------------- the chain

/// What a transaction that spent the option object of `en` made under its id (`bwatch::made_of`), rebuilt from the
/// arguments its copy showed and held to its outputs' scripts: a statement (`KpfBiStateOption`), an addition
/// (`KpfBiDeposit`) and a hand-over (`KpfBiHandOver`) of a position; a dispute, the position a withdrawal's or a step's
/// apply leaves and a void of a statement; the statement again or the position of an answer, a lapse or a dismiss of a
/// disputed one. Nothing of an end applied, a close by both, or an answer's day note written again (it is under the
/// committee's id). `Err` where it made something not rebuilt.
pub(super) fn made_of(tx: &Transaction, en: &OEntry) -> Result<Vec<(usize, OptionObj)>, String> {
    let lib = en.l.lib;
    let under = under_id(tx, &en.l.f.covenant_id);
    if under.is_empty() {
        return Ok(vec![]);
    }
    let (name, args) = match spender_of(tx, &en.l.f.op) {
        Some((n, a)) => (n, Some(a)),
        None => ("an unknown script", None),
    };
    let args_of = |want: &str| args.clone().filter(|_| name == want);
    let landed = en.l.f.daa.unwrap_or(0) as i64;
    let mut cands: Vec<OptionObj> = vec![];
    match &en.l.obj {
        OptionObj::Position(p) => match name {
            // (Its arguments: who, ageb, slotLen, moving, kind, t0, said, outs, stater, base, form, xn and the signature.)
            "KpfBiStateOption" => {
                let a = args_of(name).ok_or("its arguments are not read")?;
                if a.len() == 13 {
                    let (kind, t0) = (num(&a[4]).unwrap_or(-1), num(&a[5]).unwrap_or(-1));
                    let said = a[6].clone();
                    if let (Some(tk), Some(outs), Ok(stater_key)) = (PosWithdraw::read(&said), Outs::read(&a[7]), <[u8; 32]>::try_from(&a[8][..])) {
                        let on = p.bound_by(kind, tk.side, t0, &stater_key);
                        let st = Statement { position: on.hash(), dispute_period: p.x.dispute_period, max_delay: p.x.t.late_daa, kind, t0, arg: blake2b(&said), outs, bond: p.bond_of(stater_of(kind, tk.side)), stater_key, held: en.l.f.amount as i64 };
                        cands.push(OptionObj::Statement { on, st, said });
                    }
                }
            }
            "KpfBiDeposit" => {
                let delta = tx.outputs[under[0]].value as i64 - en.l.f.amount as i64;
                for side in [SIDE_A, SIDE_B] {
                    if let Ok(y) = p.x.added(side, delta, landed, i64::MAX) {
                        cands.push(OptionObj::Position(OptionBilateral { x: y, ..p.clone() }));
                    }
                }
            }
            "KpfBiHandOver" => {
                let a = args_of(name).ok_or("its arguments are not read")?;
                if let (Some(side), Some(to)) = (a.get(5).and_then(|b| num(b)), a.get(6).and_then(|b| <[u8; 32]>::try_from(&b[..]).ok())) {
                    if let Ok(y) = p.x.passed(side, to, landed, i64::MAX, i64::MAX) {
                        cands.push(OptionObj::Position(OptionBilateral { x: y, ..p.clone() }));
                    }
                }
            }
            _ => {}
        },
        OptionObj::Statement { on, st, said } => {
            if let Some(tk) = PosWithdraw::read(said) {
                if let Some(after) = left_by(on, st, said, &tk) {
                    cands.push(OptionObj::Position(after));
                }
            }
            cands.push(OptionObj::Position(on.voided(st, landed as u64)));
            if let Some(a) = args_of("KpfStmtDisputePoint") {
                if a.len() >= 2 {
                    if let (Ok(disputer), Some(point)) = (<[u8; 32]>::try_from(&a[a.len() - 2][..]), num(&a[a.len() - 1])) {
                        cands.push(OptionObj::Pointed { on: on.clone(), q: Pointed { st: *st, disputer, point }, said: said.clone() });
                    }
                }
            }
        }
        OptionObj::Pointed { on, q, said } => {
            cands.push(OptionObj::Position(on.clone()));
            cands.push(OptionObj::Statement { on: on.clone(), st: q.st.again(), said: said.clone() });
        }
    }
    let fits = |i: usize, o: &OptionObj| tx.outputs[i].script_public_key == hash_spk(&lib, &o.hash());
    let mut out = vec![];
    for i in under {
        match cands.iter().find(|c| fits(i, c)) {
            Some(c) => out.push((i, c.clone())),
            None => return Err(format!("{name} made an object under the id at output {i} that is not rebuilt from what the transaction shows")),
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use kpf_protocol::bilateral::BilateralOrder;
    use kpf_protocol::cmarket::CMarket;
    use kpf_protocol::options::{next_day_of, option_match, Series, CALL, DAY_DAA};
    use secp256k1::{Keypair, Secp256k1, SecretKey};

    const KAS: i64 = 100_000_000;

    fn kp(seed: u8) -> Keypair {
        Keypair::from_secret_key(&Secp256k1::new(), &SecretKey::from_slice(&[seed; 32]).expect("a secret key"))
    }
    fn xk(k: &Keypair) -> [u8; 32] {
        k.x_only_public_key().0.serialize()
    }
    fn coin(key: [u8; 32], n: u32) -> KeyUtxo {
        let mut b = [0u8; 32];
        b[..4].copy_from_slice(&n.to_le_bytes());
        b[31] = 0x6e;
        KeyUtxo { outpoint: TransactionOutpoint { transaction_id: kaspa_consensus_core::tx::TransactionId::from_bytes(b), index: 0 }, amount: 2_000 * KAS as u64, daa: 6_000, key }
    }
    fn nth<T>(sg: &OSigned, i: usize, s: T, daa: u64) -> OLive<T> {
        let o = &sg.tx.outputs[i];
        OLive { s, value: o.value, id: o.covenant.map(|c| c.covenant_id), op: TransactionOutpoint { transaction_id: sg.tx.id(), index: i as u32 }, daa }
    }
    fn entry<T>(o: &OLive<T>, lib: &[u8; 32], obj: OptionObj) -> OEntry {
        let f = crate::files::ObjFile { op: o.op, amount: o.value, daa: Some(o.daa), covenant_id: o.id.unwrap_or_default(), redeem: kpf_protocol::thin_artifacts::kit().object(lib, &obj.hash()) };
        OEntry { path: "a file".into(), l: OLoaded { f, lib: *lib, obj, v: Value::Null } }
    }

    /// What the loop reads of option objects on the chain (`made_of`), from the transactions the builders write and with no
    /// node: P183-O's statement (B's withdrawal of 9.75 at 9); its dispute; the answer RIGHT (the statement again) and
    /// WRONG (the position again); a lapse; its apply (the position as it goes on, B at 5.25); a late one voided; a close at
    /// the day applied (nothing under the id). (An addition and a hand-over are read by the built arithmetic; no builder
    /// writes one of an option position in O1, so none is shown here.)
    #[test]
    fn option_objects_are_rebuilt_from_their_spenders() {
        let (a, b, c, f) = (kp(1), kp(2), kp(3), kp(9));
        let mut keys = KeySet::new();
        for k in [&a, &b, &c, &f] {
            keys.add_keypair(*k);
        }
        let funds: Vec<Vec<KeyUtxo>> = (0..16).map(|n| vec![coin(xk(&f), 70 + n)]).collect();
        let pay = |n: usize| Payer { funds: &funds[n], change_to: xk(&f), rate: kpf_protocol::tx::MIN_FEE_RATE };
        let (g, lib) = kpf_protocol::either_build::either_lib_genesis(1, 11 * KAS as u64, None, pay(0)).expect("a genesis");
        let gs = g.sign(&keys).expect("signed");
        let scripts = kpf_protocol::either_build::either_lib_scripts(&gs.tx, 6_000);
        let script = |n: &str| scripts.iter().find(|s| s.s == n).cloned().unwrap_or_else(|| panic!("{n} is not in the library"));
        let market = CMarket::testnet([0x63; 32], [0xc0; 32]);
        let t = kpf_protocol::cross::XTerms { term: 6_048_000, mmr_bps: 500, g_bps: 50, liq_fee_bps: 50, keeper_fee_min: 10_000_000, carrier: 20_000_000, idle_daa: 864_000, grace_daa: 100, late_daa: 100, quiet_daa: 20 };
        let terms = kpf_protocol::bilateral::BilateralTerms { t, market: market.id(), committee: market.committee_id, scale: 100_000_000, price_max: market.p.price_max, dispute_period: 600, bond_bps: 1_000 };
        let s = Series { terms, code: CALL, strike: 10 * KAS, day: next_day_of(&market.id(), 10_000, DAY_DAA) };
        let (n, x) = (10 * 100_000_000, KAS / 2);
        let order = |owner: &Keypair, way: i64, margin: i64, cap: i64, seed: u8| BilateralOrder { tpl: s.hash(), owner: xk(owner), direction: way, left: n, price: x, margin, tip: 0, counter_margin: 0, margin_cap: cap, min_fill: 0, expiry: 0, fee: 0, first: 0, seed: [seed; 8] };
        let (l, r) = (order(&a, 1, 520_000_000, 1_500, 1), order(&b, 2, 10 * KAS, 0, 2));
        let m = option_match(&s, &l, l.value(), &r, r.value(), n, x, [6_000; 2]).expect("the match");
        let p = m.position;
        let pos = OLive { s: p.clone(), value: p.pot() as u64, id: Some(kaspa_consensus_core::Hash::from_bytes([0x62; 32])), op: coin(xk(&f), 60).outpoint, daa: 6_000 };
        let pe = entry(&pos, &lib, OptionObj::Position(p.clone()));
        let t0 = 8_000;
        let ran = |sg: &OSigned, what: &str| assert!(kpf_protocol::verify::verify(&sg.tx, &sg.entries).is_ok(), "{what} runs");

        // B's withdrawal of 9.75 at 9: the statement.
        let w9 = p.take(2, 975_000_000, &[9 * KAS], t0, p.pot(), (0, 0), None).expect("B's 9.75");
        let sw = ob::option_stated(&lib, &pos, &script("KpfBiStateOption"), &w9, pay(1)).expect("stated").sign(&keys).expect("signed");
        ran(&sw, "the statement");
        let on = p.bound_by(KIND_WITHDRAW, 2, t0, &xk(&b));
        let stated = OptionObj::Statement { on: on.clone(), st: w9.st, said: w9.tk.said() };
        assert_eq!(made_of(&sw.tx, &pe), Ok(vec![(0, stated.clone())]));
        // Its dispute (point 0, by C), then the answer RIGHT and WRONG, and a lapse.
        let sl = nth(&sw, 0, w9.st, t0 as u64 + 10);
        let se = entry(&sl, &lib, stated.clone());
        let (bq, q) = tb::bilateral_point(&lib, &sl, &script("KpfStmtDisputePoint"), xk(&c), 0, pay(2)).expect("a dispute");
        let sq = bq.sign(&keys).expect("signed");
        ran(&sq, "the dispute");
        let pointed = OptionObj::Pointed { on: on.clone(), q, said: w9.tk.said() };
        assert_eq!(made_of(&sq.tx, &se), Ok(vec![(0, pointed.clone())]));
        let ql = nth(&sq, 0, q, t0 as u64 + 20);
        let qe = entry(&ql, &lib, pointed.clone());
        for (force, made) in [(true, OptionObj::Statement { on: on.clone(), st: w9.st.again(), said: w9.tk.said() }), (false, OptionObj::Position(on.clone()))] {
            let (ba, v) = ob::option_answer_end(&lib, &ql, &on, &w9.tk, &script("KpfBiAnswerWithdrawOption"), &script("KpfBiRiskOption"), xk(&f), pay(3 + force as usize), Some(force), None).expect("an answer");
            assert_eq!(v, force);
            let sa = ba.sign(&keys).expect("signed");
            assert_eq!(made_of(&sa.tx, &qe), Ok(vec![(0, made)]));
        }
        let bl = tb::bilateral_lapse(&lib, &ql, &script("KpfStmtDisputePoint"), pay(5)).expect("a lapse");
        let sl2 = bl.sign(&keys).expect("signed");
        assert_eq!(made_of(&sl2.tx, &qe), Ok(vec![(0, OptionObj::Position(on.clone()))]));
        // Its apply: the position as it goes on, B at 5.25.
        let sp = tb::bilateral_apply(&lib, &sl, &script("KpfStmtApply"), pay(6)).expect("an apply").sign(&keys).expect("signed");
        ran(&sp, "the apply");
        let after = w9.after.clone().expect("the position after");
        assert_eq!(after.x.b_margin, 525_000_000);
        assert_eq!(made_of(&sp.tx, &se), Ok(vec![(0, OptionObj::Position(after))]));
        // Landed late (its time and 150): voided, the position again.
        let late = nth(&sw, 0, w9.st, t0 as u64 + 150);
        let sv = ob::option_void(&lib, &late, &on, &script("KpfStmtVoid"), xk(&f), pay(7)).expect("a void").sign(&keys).expect("signed");
        ran(&sv, "the void");
        assert_eq!(made_of(&sv.tx, &entry(&late, &lib, stated.clone())), Ok(vec![(0, OptionObj::Position(on.voided(&w9.st, late.daa)))]));
        // A's close at the day at 11, applied: its payments alone, nothing under the id.
        let d = p.legs[0].day;
        let cl = p.close(1, &[11 * KAS], d, p.pot()).expect("A's close at the day");
        let sc = ob::option_stated(&lib, &pos, &script("KpfBiStateOption"), &cl, pay(8)).expect("stated").sign(&keys).expect("signed");
        let con = p.bound_by(KIND_CLOSE, 1, d, &xk(&a));
        let cstated = OptionObj::Statement { on: con, st: cl.st, said: cl.tk.said() };
        assert_eq!(made_of(&sc.tx, &pe), Ok(vec![(0, cstated.clone())]));
        let cs = nth(&sc, 0, cl.st, d as u64 + 10);
        let sca = tb::bilateral_apply(&lib, &cs, &script("KpfStmtApply"), pay(9)).expect("an apply").sign(&keys).expect("signed");
        ran(&sca, "the close's apply");
        assert_eq!(made_of(&sca.tx, &entry(&cs, &lib, cstated)), Ok(vec![]));
    }

    /// A node that lists outputs by their address, and answers the chain's reading from a table (`day_notes_found`).
    struct DayNode {
        listed: HashMap<String, Vec<Value>>,
        daa: u64,
        chain: HashMap<String, Value>,
        blocks: HashMap<String, Value>,
    }
    impl crate::node::Transport for DayNode {
        fn call(&mut self, method: &str, params: Value) -> Result<Value, String> {
            match method {
                "getUtxosByAddresses" => Ok(json!({ "entries": params["addresses"].as_array().into_iter().flatten().filter_map(Value::as_str).flat_map(|a| self.listed.get(a).cloned().unwrap_or_default()).collect::<Vec<_>>() })),
                "getMempoolEntriesByAddresses" => Ok(json!({ "entries": [] })),
                "getBlockDagInfo" => Ok(json!({ "network": "testnet-10", "virtualDaaScore": self.daa, "sink": "c1" })),
                "getVirtualChainFromBlock" => Ok(params.get("startHash").and_then(Value::as_str).and_then(|h| self.chain.get(h)).cloned().unwrap_or_else(|| json!({ "acceptedTransactionIds": [], "addedChainBlockHashes": [] }))),
                "getBlock" => params.get("hash").and_then(Value::as_str).and_then(|h| self.blocks.get(h)).cloned().ok_or_else(|| format!("no block {params}")),
                m => Err(format!("no answer for {m}")),
            }
        }
    }

    /// The node of `day_notes_found`'s test: its outputs listed, its log's chain one block `c2` after the sink `c1`, at
    /// DAA `daa`, accepting `txs` (each read through its merged block `m2`).
    fn day_node(listed: &[(String, TransactionOutpoint, u64, u64, kaspa_consensus_core::Hash)], daa: u64, txs: &[&Transaction]) -> crate::node::Node<DayNode> {
        let mut by: HashMap<String, Vec<Value>> = HashMap::new();
        for (at, op, amount, landed, id) in listed {
            by.entry(at.clone()).or_default().push(json!({ "outpoint": { "transactionId": op.transaction_id.to_string(), "index": op.index }, "utxoEntry": { "amount": amount, "blockDaaScore": landed, "covenantId": to_hex(&id.as_bytes()) } }));
        }
        let ids: Vec<String> = txs.iter().map(|t| t.id().to_string()).collect();
        let bodies: Vec<Value> = txs.iter().map(|t| {
            let mut v = kpf_protocol::tx::rpc_json(t);
            v["verboseData"] = json!({ "transactionId": t.id().to_string() });
            v
        }).collect();
        let chain = [("c1".to_string(), json!({ "removedChainBlockHashes": [], "addedChainBlockHashes": ["c2"], "acceptedTransactionIds": [{ "acceptingBlockHash": "c2", "acceptedTransactionIds": ids }] }))].into_iter().collect();
        let blocks = [
            ("c1".to_string(), json!({ "block": { "header": { "daaScore": daa }, "verboseData": {} } })),
            ("c2".to_string(), json!({ "block": { "header": { "daaScore": daa }, "verboseData": { "mergeSetBluesHashes": ["m2"], "mergeSetRedsHashes": [] } } })),
            ("m2".to_string(), json!({ "block": { "transactions": bodies } })),
        ].into_iter().collect();
        crate::node::Node::new(DayNode { listed: by, daa, chain, blocks })
    }

    /// Live run 44: the day notes of a market at a day found on chain from its day table (`ccmds::day_notes_found`) and
    /// written into the folder as `day write` writes them. A committee that writes day tables rolled over the hour D; the
    /// table's attest writes the note of the market M (W1), then of another market M2 of the hour (W2), the table standing
    /// at W2's first output. With the log of the chain holding W2 alone, M2's note is found and M's is not (W1 older than
    /// the log: said); with both, M's is found by the walk back along the table's spends, at the output it stands at under
    /// the committee's id, and its file is read back by `day_note_of` as the loop reads it. The table where its roll wrote
    /// it: no note yet. No epoch table of the committee: said. A note found at no output: said.
    #[test]
    fn day_notes_are_found_on_chain_from_the_day_table() {
        use kaspa_consensus_core::Hash;
        use kpf_protocol::committee::{sign_price, Attestation, ChargeParams, Committee, CommitteeParams, DayTable, EpochTable, Member, EMPTY_TABLE, NO_HOLDS};
        use kpf_protocol::committee_build::{self as cb, CObj, COMMITTEE_CARRIER};
        use kpf_protocol::options::{exit_daa, HOUR_DAA};
        let net = Network::Testnet10;
        let (f, members) = (kp(9), [kp(101), kp(102), kp(103)]);
        let mut keys = KeySet::new();
        for k in [&f, &members[0], &members[1], &members[2]] {
            keys.add_keypair(*k);
        }
        let cid = Hash::from_bytes([0x5d; 32]);
        let t = CommitteeParams::testnet();
        let p = CommitteeParams { exit: exit_daa(t.epoch), charge: ChargeParams { days: true, ..t.charge }, ..t };
        let d = HOUR_DAA;
        let mut table = EMPTY_TABLE;
        for (i, wt) in [30i64, 22, 15].iter().enumerate() {
            table[i] = Member { key: xk(&members[i]), weight: wt * KAS };
        }
        let c = OLive { s: Committee { p, from: d - p.epoch, members: table, holds: NO_HOLDS, last: [0; 32] }, value: (67 * KAS) as u64 + COMMITTEE_CARRIER, id: Some(cid), op: coin(xk(&f), 1).outpoint, daa: (d - p.epoch) as u64 };
        let (br, _, et, days) = cb::roll_days(&c, 1, &[coin(xk(&f), 2)], &xk(&f), kpf_protocol::tx::MIN_FEE_RATE).expect("a roll");
        let sr = br.sign(&keys).expect("signed");
        let k = p.epoch_tables as usize + 1;
        let tables = vec![nth(&sr, 1, et, d as u64)];
        assert_eq!(DayTable { members: et.members, total: et.total, day: d, pay: et.pay, quorum_bps: et.quorum_bps, spread_bps: et.spread_bps }, days[0], "the day table is the one the epoch table's members and roller make");
        let dt = nth(&sr, k, days[0], d as u64);
        let (m, m2) = ([0x4d; 32], [0x4e; 32]);
        let write = |t: &OLive<DayTable>, market: &[u8; 32], price: i64, n: u32| {
            let sp: Vec<_> = members.iter().map(|x| sign_price(x, &cid.as_bytes(), market, d, price)).collect();
            let att = Attestation::collect(&t.s.as_epoch_table(), &cid.as_bytes(), market, d, &sp).expect("a quorum at D");
            let (b, note) = cb::day_write(t, &att, &[coin(xk(&f), n)], &xk(&f), kpf_protocol::tx::MIN_FEE_RATE).expect("a note");
            (b.sign(&keys).expect("signed"), note)
        };
        let (w1, note1) = write(&dt, &m, 11 * KAS, 3);
        let (w2, note2) = write(&nth(&w1, 0, days[0], d as u64 + 10), &m2, 2 * KAS, 4);
        let at_of = |o: CObj| p2sh_address(&o.redeem(), net);
        let op_of = |sg: &OSigned, i: u32| TransactionOutpoint { transaction_id: sg.tx.id(), index: i };
        let listed = vec![(at_of(CObj::DayTable(days[0])), op_of(&w2, 0), KAS as u64, d as u64 + 20, cid), (at_of(CObj::DayNote(note1)), op_of(&w1, 1), KAS as u64, d as u64 + 10, cid), (at_of(CObj::DayNote(note2)), op_of(&w2, 1), KAS as u64, d as u64 + 20, cid)];
        let dir = std::env::temp_dir().join(format!("kpf-day-notes-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("a folder");
        let present = d as u64 + 100;
        // The log holds W2 alone: M2's note found, M's not (W1 is older than the log).
        let mut n = day_node(&listed, present, &[&w2.tx]);
        let log = crate::posts::ChainLog::at(&dir.join("log-a.json"), &mut n, present).expect("the log");
        let got = crate::ccmds::day_notes_found(&mut n, &log, &tables, &cid.as_bytes(), &m2, d, net).expect("read");
        assert_eq!(got.notes.iter().map(|x| (x.s, x.op)).collect::<Vec<_>>(), vec![(note2, op_of(&w2, 1))]);
        let got = crate::ccmds::day_notes_found(&mut n, &log, &tables, &cid.as_bytes(), &m, d, net).expect("read");
        assert!(got.notes.is_empty());
        assert!(got.said.as_deref().is_some_and(|s| s.contains("older than this reader's log")), "{:?}", got.said);
        // The log holds both: M's note found by the walk back, standing at W1's second output.
        let mut n = day_node(&listed, present, &[&w1.tx, &w2.tx]);
        let log = crate::posts::ChainLog::at(&dir.join("log-b.json"), &mut n, present).expect("the log");
        let got = crate::ccmds::day_notes_found(&mut n, &log, &tables, &cid.as_bytes(), &m, d, net).expect("read");
        assert_eq!(got.said, None, "the walk reaches the table where its roll wrote it");
        assert_eq!(got.notes.len(), 1);
        let found = got.notes[0].clone();
        assert_eq!((found.s, found.op, found.id, found.value, found.daa), (note1, op_of(&w1, 1), Some(cid), KAS as u64, d as u64 + 10));
        // Its file, as `day write` writes it, read back as the loop reads it.
        let (path, v) = crate::ccmds::day_note_file(&found, &dir, net);
        assert!(path.display().to_string().ends_with(&format!("{}-out1-day-note.json", &w1.tx.id().to_string()[..8])));
        write_json(&path, &v).expect("written");
        let back = crate::ccmds::day_note_of(&path.display().to_string(), &mut None, net).expect("read back");
        assert_eq!((back.s, back.op, back.id, back.value, back.daa), (note1, op_of(&w1, 1), Some(cid), KAS as u64, d as u64 + 10));
        // A file of that output `day write` wrote before its transaction landed says no DAA and is not read: the loop
        // writes the node's facts into it (`note_written`).
        let w = Watch::bare(&Args::parse(&["executor".to_string()]).expect("args"), net, &dir, true);
        let mut unlanded = v.clone();
        unlanded["daa"] = Value::Null;
        write_json(&path, &unlanded).expect("written");
        assert!(crate::ccmds::day_note_of(&path.display().to_string(), &mut None, net).is_err(), "no DAA: not read");
        assert_eq!(note_written(&w, &found).expect("written"), path.display().to_string());
        assert_eq!(crate::ccmds::day_note_of(&path.display().to_string(), &mut None, net).expect("read back").daa, d as u64 + 10);
        // Not found: the table where its roll wrote it (no note yet); no epoch table of the committee; a note at no output.
        let mut fresh = listed.clone();
        fresh[0].1 = op_of(&sr, k as u32);
        let mut n = day_node(&fresh, present, &[]);
        let log = crate::posts::ChainLog::at(&dir.join("log-c.json"), &mut n, present).expect("the log");
        let got = crate::ccmds::day_notes_found(&mut n, &log, &tables, &cid.as_bytes(), &m, d, net).expect("read");
        assert!(got.notes.is_empty() && got.said.as_deref().is_some_and(|s| s.contains("no note of its day is written yet")), "{:?}", got.said);
        let other: Vec<OLive<EpochTable>> = vec![OLive { id: Some(Hash::from_bytes([0x5e; 32])), ..tables[0].clone() }];
        let got = crate::ccmds::day_notes_found(&mut n, &log, &other, &cid.as_bytes(), &m, d, net).expect("read");
        assert!(got.notes.is_empty() && got.said.as_deref().is_some_and(|s| s.contains("no epoch table of the committee")), "{:?}", got.said);
        let mut n = day_node(&listed[..1], present, &[&w1.tx, &w2.tx]);
        let log = crate::posts::ChainLog::at(&dir.join("log-d.json"), &mut n, present).expect("the log");
        let got = crate::ccmds::day_notes_found(&mut n, &log, &tables, &cid.as_bytes(), &m, d, net).expect("read");
        assert!(got.notes.is_empty() && got.said.as_deref().is_some_and(|s| s.contains("stands at no output")), "{:?}", got.said);
        // The loop's step (`notes_found_at`), with the epoch table's file given (--epoch-table) and an option leg of M at D.
        let et_path = dir.join("epoch-table.json");
        let ef = crate::files::ObjFile { op: op_of(&sr, 1), amount: sr.tx.outputs[1].value, daa: Some(d as u64), covenant_id: cid, redeem: CObj::EpochTable(et).redeem() };
        write_json(&et_path, &ef.to_json(net)).expect("written");
        let mut a = Args::parse(&["executor".to_string()]).expect("args");
        a.set("epoch-table", &et_path.display().to_string());
        let leg = Leg::option(m, cid.as_bytes(), 100_000_000, 10 * 100_000_000, true, true, 10 * KAS, d, KAS / 2);
        let folder_of = |name: &str| {
            let p = dir.join(name);
            std::fs::create_dir_all(&p).expect("a folder");
            Watch::bare(&a, net, &p, true)
        };
        // A member's file of the note given to the folder (written before its transaction landed: no DAA) is not read
        // without the node; the loop confirms it at the node and writes the node's facts into it.
        let w3 = folder_of("given");
        let mf = crate::files::ObjFile { op: op_of(&w1, 1), amount: KAS as u64, daa: None, covenant_id: cid, redeem: CObj::DayNote(note1).redeem() };
        let (mp, mv) = crate::ccmds::day_note_file_of(&mf, &note1, &w3.dir, net);
        write_json(&mp, &mv).expect("written");
        assert!(day_notes(&w3, &leg).is_empty(), "no DAA: not read without the node");
        assert_eq!(notes_unlanded(&w3, &[leg]), vec![(mp.display().to_string(), note1)]);
        let mut n = day_node(&listed, present, &[&w1.tx, &w2.tx]);
        let mut alarms = vec![];
        notes_found_at(&w3, &mut n, vec![leg], present as i64, &mut alarms);
        assert_eq!(day_notes(&w3, &leg).iter().map(|(p, x)| (p.clone(), x.s, x.op, x.daa)).collect::<Vec<_>>(), vec![(mp.display().to_string(), note1, op_of(&w1, 1), d as u64 + 10)]);
        assert!(alarms.is_empty(), "{alarms:?}");
        // A folder with no note: found on chain from the day table, and its file written.
        let w4 = folder_of("none");
        notes_found_at(&w4, &mut n, vec![leg], present as i64, &mut alarms);
        assert_eq!(day_notes(&w4, &leg).iter().map(|(_, x)| (x.s, x.op, x.daa)).collect::<Vec<_>>(), vec![(note1, op_of(&w1, 1), d as u64 + 10)]);
        assert!(alarms.is_empty(), "{alarms:?}");
        // A market of no note at D: said, an alarm once NOTE_LATE has passed.
        let other = Leg { market: [0x4f; 32], ..leg };
        notes_found_at(&w4, &mut n, vec![other], d + NOTE_LATE + 1, &mut alarms);
        assert!(day_notes(&w4, &other).is_empty());
        assert!(alarms.len() == 1 && alarms[0].contains("is not found on chain"), "{alarms:?}");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
