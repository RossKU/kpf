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
//!    after it. A point nobody answered lapsed in the round it may be (decision 260 of
//!    docs/DESIGN-STAKE-CAP.md), a late dispute dismissed.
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
//!    them (live run 44: a member keeps its note's file in its own folder).
//! 7. With job keep, the side's own key, before the day (8.1, 1; decisions 36 to 38): coins added within T before
//!    D - T where a held option's exercised line lapses there and would leave the side below its line; the holder's
//!    line written by a withdrawal of no amount where the side stands below its line at the line's rate and the other
//!    line asks less; with `--withdraw-surplus`, a writer's margin above its floor withdrawn.
//! 8. With job days (8.1, 2 to 4; decisions 35, 39 and 40): the series' orders of the folder ended at their expiry; the
//!    committee rolled in a day's epoch where nobody has written that day's table by its middle; a day note not found
//!    on chain written by the loop where the members' posts reach the quorum.
//! 9. With a node, before 1 to 3 (decision 43, live run 45): an option file of no landing confirmed at the node (its
//!    landing written), else said, or moved to `gone/` where the node shows neither it nor its transaction nor a
//!    spender. What a file of the folder spent goes to `spent/` (decision 41: `bound_spends` for a statement's file that
//!    does not say it), and a series' order is followed on the chain (decision 44): `bwatch.rs`.
//! 10. With a node, before 6 and 8, each round (decisions 45 to 48, live run 46): the committee of each watched option
//!    leg whose note the folder lacks followed on chain to the present (`committees`, `cfollow::follow_at`: one listing
//!    while its newest output stands), every roll since read from the chain and kept in the folder's record; a day table
//!    looked for by every roller known and every member's key; the roll of 8 built only on the committee followed to the
//!    present, and "passed unrolled" said only of an epoch the committee so followed did not reach.
//!
//! 11. Step O3c (`bwatch_option_take.rs`; decisions 107 to 114): with job take, a writer's order behind a reserve that
//!    backs the other side of a position of the keys, below its value (Black's at three quarters of `--vol-log`'s
//!    volatility) by more than 0.1 KAS, taken by a holder's order facing it and its match at the rest's end; with job
//!    keep, a written option's note applied to its reserve and the keys' own writer's order a taker would take ended
//!    firm; with job days, a writer's order naming a reserve ended firm at its expiry (8, above).
//!
//! 12. The hold (decision 265 of docs/DESIGN-STAKE-CAP.md, `hold_duties`): with job freeze, the other side's statement
//!    that stands again judged WRONG at the feed alone, frozen; with jobs void and thaw, a frozen one voided beside a
//!    record of a leg's committee and market, or thawed thirty days after its freeze.
//!
//! What the loop reads of an option object on the chain is `read_chain`'s, as of any object (`made_of`): a statement,
//! an addition and a hand-over of a position; a dispute, an apply and a void of a statement; an answer, a lapse and a
//! dismiss of a disputed one; a freeze, a void and a thaw of the hold, each rebuilt from what its transaction shows and
//! held to its output's script.

use kpf_protocol::committee::DayNote;
use kpf_protocol::cross::XLeg;
use kpf_protocol::option_build as ob;
use kpf_protocol::option_stmt::{self as os, OptionObj, KIND_CLOSE, KIND_LIQUIDATE, KIND_WITHDRAW};
use kpf_protocol::bilateral::BilateralOrder;
use kpf_protocol::options::{Leg, OptionBilateral, Series};

use crate::option_cmds::{olive, OLoaded, OMade};

use super::*;

// (Step O3c: the taker that values a writer's order behind a reserve, and the reserve owner's duties on its written
// options. docs/DESIGN-OPTIONS.md, "As built, O3c".)
#[path = "bwatch_option_take.rs"]
mod take;
pub(super) use take::{owner_duties, takes as option_takes};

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
    folder_at(&w.dir, w.net)
}

/// `folder` of the folder `dir` (decision 124).
pub(super) fn folder_at(dir: &std::path::Path, net: Network) -> (Vec<OEntry>, Vec<String>) {
    let mut out = vec![];
    let mut unread = vec![];
    let Ok(rd) = std::fs::read_dir(dir) else { return (out, unread) };
    let mut paths: Vec<PathBuf> = rd.flatten().map(|f| f.path()).filter(|p| p.is_file() && p.extension().and_then(|x| x.to_str()) == Some("json")).collect();
    paths.sort();
    for p in paths {
        let path = p.display().to_string();
        let Ok(v) = read_json(&path) else { continue };
        if v.get("option").is_none() {
            continue;
        }
        match crate::option_cmds::oload(&path, &mut None, net) {
            Ok(l) => out.push(OEntry { path, l }),
            Err(x) => unread.push(format!("{path}: {x}")),
        }
    }
    (out, unread)
}

/// The option position an object is of (a statement's: the position as it binds it).
pub(super) fn position_of(o: &OptionObj) -> &OptionBilateral {
    o.position()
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
/// the base, the lesser margin and the ask at the bond rate (2.4, 5). With the writer behind its reserve (step O3b),
/// the holder's statement stakes what its note asks of that reserve too, no more than the reserve holds: at what its file
/// in the folder holds, else the position's coins (decision 99).
pub(super) fn bonds(w: &Watch) -> Vec<(String, i64)> {
    folder(w).0.iter().filter(|en| watched(w, &en.l.obj)).map(|en| {
        let p = position_of(&en.l.obj);
        let mut b = p.bond_of(SIDE_A).max(p.bond_of(SIDE_B));
        if p.writer_behind() {
            let rh = writer_reserve(w, &mut None, &p.sid_b).map(|(r, _)| r.s.held).unwrap_or(en.l.f.amount as i64);
            b = b.max(kpf_protocol::option_behind::bond_written(p, SIDE_A, &[0; 32], rh, rh, Some(rh)).unwrap_or(0));
        }
        (en.path.clone(), b)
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
        OptionObj::Frozen { .. } => en.l.obj.frozen().map(|f| f.st.dispute_period).unwrap_or(i64::MAX),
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
    // (Job days: a series' order's expiry, and the middle of an option's day's epoch, of the committee of --committee.)
    if w.jobs.contains(&"days") {
        for en in super::folder(w).0.iter().filter(|en| en.l.v.get("series").is_some()) {
            if let BilateralObj::Order(o) = &en.l.obj {
                at(o.expiry);
            }
        }
        let anchors: Vec<_> = w.a.all("committee").iter().filter_map(|f| crate::posts::committee_file(f, w.net)).collect();
        for en in folder(w).0.iter().filter(|en| watched(w, &en.l.obj)) {
            for l in position_of(&en.l.obj).legs.iter().filter(|l| l.is_option()) {
                if let Some(a) = anchors.iter().find(|c| c.id.map(|h| h.as_bytes()) == Some(l.committee)) {
                    at(roll_window(&a.s, l.day).0);
                }
            }
        }
    }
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
            // (Decision 265 of docs/DESIGN-STAKE-CAP.md: a frozen option statement's thaw.)
            OptionObj::Frozen { .. } => {
                if let (Some(l), Some(fr)) = (landed, en.l.obj.frozen()) {
                    at(fr.thaws_from(l));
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
                // (Before the day, job keep, the side's own key: the held option's credit at D - 2T and D - T, and each
                // next grid time a reading comes where the holder's line or the writer's surplus is looked at.)
                if let (true, Some(mine)) = (w.jobs.contains(&"keep"), own_side(w, p)) {
                    let life = p.position().t.life();
                    for l in p.legs.iter().filter(|l| l.is_option() && l.holder() == mine) {
                        at(l.day - life - add_lead(p));
                        at(l.day - life);
                    }
                    // (A held option's line matters only beside another leg or on the exercised line (decision 37): a
                    // holder of one option on the worthless line is not woken each grid time for it.)
                    let holds = p.legs.iter().any(|l| l.is_option() && l.holder() == mine && (l.line == kpf_protocol::options::EXERCISED || p.legs.len() > 1));
                    let surplus = w.a.has("withdraw-surplus") && p.legs.iter().any(|l| l.is_option() && l.holder() != mine);
                    if let Some(now) = daa.map(|x| x as i64).filter(|now| last_day(p).is_some_and(|d| *now < d)) {
                        if holds || surplus {
                            at(next_grid(now) + FEED_LAG as i64);
                        }
                    }
                }
                // (Job days: the day note the loop writes, `NOTE_LATE` after the day.)
                if w.jobs.contains(&"days") {
                    for l in p.legs.iter().filter(|l| l.is_option()) {
                        at(l.day + NOTE_LATE + 1);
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
        if !kpf_protocol::post::asks_prices(q.st.kind) || landed as i64 + q.lapse_age() <= now {
            continue;
        }
        // (Decision 357 of docs/DESIGN-STAKE-CAP.md: every price, whichever point is disputed.)
        let Some(tk) = PosWithdraw::read(said) else { continue };
        out.extend(on.legs.iter().zip(&tk.rows).filter(|(l, _)| !l.ended(q.st.t0)).map(|(l, row)| (q.st.t0, os::as_xleg(l), row.a, os::favours_up(on, l, &q.st.stater_key), on.x.t.g_bps)));
    }
    out
}

/// An option position's identity for the stop (3.3): its two keys and its marked fixed part.
fn pid(on: &OptionBilateral) -> String {
    to_hex(&blake2b(&[&on.x.a_key[..], &on.x.b_key[..], &on.fixed_hash()[..]].concat()))[..16].to_string()
}

// ---------------------------------------------------------------- the day notes the loop holds

/// A folder whose day notes are kept and looked for on chain: the loop's (`Watch`), or a bilateral registry's (`registry
/// sync`, docs/DESIGN-OPTIONS.md decision 53), with its arguments (`--epoch-table`, `--committee`), its network and the
/// key that pays a note it writes (a registry's folder writes none).
pub(crate) trait NoteHome {
    fn home(&self) -> &Path;
    fn home_net(&self) -> Network;
    fn home_args(&self) -> &Args;
    fn home_funder(&self) -> [u8; 32];
}

impl NoteHome for Watch {
    fn home(&self) -> &Path {
        &self.dir
    }
    fn home_net(&self) -> Network {
        self.net
    }
    fn home_args(&self) -> &Args {
        &self.a
    }
    fn home_funder(&self) -> [u8; 32] {
        self.funder
    }
}

/// The paths of the folder's day note files (those with `dayNote`), in order.
fn note_paths(w: &impl NoteHome) -> Vec<String> {
    let Ok(rd) = std::fs::read_dir(w.home()) else { return vec![] };
    let mut paths: Vec<String> = rd.flatten().map(|f| f.path()).filter(|p| p.is_file() && p.extension().and_then(|x| x.to_str()) == Some("json")).map(|p| p.display().to_string()).collect();
    paths.sort();
    paths.into_iter().filter(|p| read_json(p).is_ok_and(|v| v.get("dayNote").is_some())).collect()
}

/// The folder's day note files as objects (decision 67: one a file of the folder read and wrote again goes to `spent/`).
pub(super) fn note_objs(w: &Watch) -> Vec<Obj> {
    note_paths(w).into_iter().filter_map(|p| crate::ccmds::day_note_fields(&p).ok().map(|(f, _)| Obj { path: p, op: f.op, redeem: f.redeem, daa: f.daa })).collect()
}

/// The day notes of the folder (a day note's file, `day write`'s or a member's loop's, its fields held to its script)
/// of the leg's committee, market and day, under the committee's id. A file that says no DAA (written before its
/// transaction landed) is read once the loop's node has confirmed it and written its facts into it (`notes_found`).
fn day_notes(w: &impl NoteHome, l: &Leg) -> Vec<(String, OLive<DayNote>)> {
    note_paths(w).into_iter().filter_map(|p| {
        let n = crate::ccmds::day_note_of(&p, &mut None, w.home_net()).ok()?;
        (n.s.committee == l.committee && n.s.market == l.market && n.s.day == l.day && n.id.map(|h| h.as_bytes()) == Some(l.committee)).then_some((p, n))
    }).collect()
}

/// The folder's day note files that say no DAA (written before their transaction landed, as `day write` and a member's
/// loop write them) of a leg of `want`: each path, and the note its fields hold to its script.
fn notes_unlanded(w: &impl NoteHome, want: &[Leg]) -> Vec<(String, DayNote)> {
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
/// market and day the folder holds no day note, each once; and those whose day note a statement of no price of the
/// folder asks ("no day note of D": docs/DESIGN-SILENCE.md, decision 182).
fn notes_wanted(w: &Watch, now: i64) -> Vec<Leg> {
    let mut want: Vec<Leg> = vec![];
    let asked = super::noprice::days_asked(w).into_iter().map(|(l, _)| l);
    for l in folder(w).0.iter().filter(|en| watched(w, &en.l.obj)).flat_map(|en| position_of(&en.l.obj).legs.clone()).filter(|l| l.is_option() && l.day <= now).chain(asked) {
        if !want.iter().any(|x| (x.committee, x.market, x.day) == (l.committee, l.market, l.day)) && day_notes(w, &l).is_empty() {
            want.push(l);
        }
    }
    want
}

/// The day note `n` found on chain written into the folder, as `day write` writes its file (and names it, by the output
/// it stands at), where the folder holds no file of that output that `day_note_of` reads as this note: a file `day
/// write` wrote before its transaction landed says no DAA, and is not read until the node's facts are written into it;
/// its path.
fn note_written(w: &impl NoteHome, n: &OLive<DayNote>) -> R<String> {
    let (p, v) = crate::ccmds::day_note_file(n, w.home(), w.home_net());
    let path = p.display().to_string();
    if !crate::ccmds::day_note_of(&path, &mut None, w.home_net()).is_ok_and(|x| x.s == n.s && x.op == n.op) {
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
/// The finding writes no note (job days writes one, below). What is not found is said, an alarm `NOTE_LATE` DAA after the
/// day; each round looks again while the folder holds none. First, a note's file of such a leg given to the folder that
/// says no DAA (a member's loop writes its file before its transaction lands, and `day_note_of` reads none such without
/// a node) is confirmed at the node, standing under the committee's id (`ccmds::day_note_standing`), and the node's
/// facts written into it.
///
/// With job `days` (8.1, 4; decision 40), from `NOTE_LATE` after the day (the members' loops write it first: live run 42,
/// 84 to 92 s after the day), a note not found on chain is written by the loop where the members' posts of the day reach
/// the quorum (`posts::day_note_due`, as a member's `--day-notes` writes it: the day table's writings read back, a note
/// of the market among them not written again, one of another market of the hour alone leaving this one to write), paid
/// by the funder (1 KAS kept under the committee's id for good), once (`State::done`); its file written to the folder
/// before it lands (no DAA), which the next round confirms at the node.
#[allow(clippy::too_many_arguments)]
pub(super) fn notes_found(w: &Watch, node: &mut N, state: &mut State, pool: &mut Vec<KeyUtxo>, now: i64, alarms: &mut Vec<String>, retry: &mut Vec<u64>) {
    let want = notes_wanted(w, now);
    if want.is_empty() {
        return;
    }
    let days = w.jobs.contains(&"days");
    // (Decision 182: the day note a statement of no price on a watched key's position asks ("no day note of D") is
    // written by the loop where the members' day posts reach the quorum, with job days or without: an honest answer then
    // needs no hand. The loop pays the note's 1 KAS, as job days does.)
    let silence: Vec<Leg> = super::noprice::days_asked(w).into_iter().filter(|(_, mine)| *mine).map(|(l, _)| l).collect();
    let asked = |l: &Leg| silence.iter().any(|x| (x.committee, x.market, x.day) == (l.committee, l.market, l.day));
    if days {
        for l in want.iter().filter(|l| now < l.day + NOTE_LATE) {
            retry.push((l.day + NOTE_LATE + 1) as u64);
        }
    }
    let may: Vec<Leg> = want.iter().filter(|l| (days || asked(l)) && now >= l.day + NOTE_LATE && !done_lately(state, &note_what(l), now, true)).copied().collect();
    let writes = match node.as_mut() {
        Some(n) => {
            let mut coins = |_: &mut crate::node::Node<crate::node::WsTransport>| -> R<Vec<KeyUtxo>> { coin_for(w, pool, kpf_protocol::committee::DAY_NOTE_VALUE.saturating_add(DISPUTE_FEES)).map(|c| vec![c]) };
            notes_found_at(w, n, want, now, alarms, &may, &mut coins)
        }
        None => {
            for (p, _) in notes_unlanded(w, &want) {
                println!("the day note file {p} says no DAA (written before its transaction landed): the loop reads it with --node, where the node shows it standing under its committee's id");
            }
            for l in want.iter().filter(|l| asked(l)) {
                println!("the day note of the market {} at its day DAA {}, which a statement of no price asks: the loop looks for it on chain with --node, and writes it where the members' day posts reach the quorum (decision 182)", &to_hex(&l.market)[..16], l.day);
            }
            vec![]
        }
    };
    for (l, b, note) in writes {
        match note_sent(w, node, &l, b, &note) {
            Ok(()) => mark_done(state, note_what(&l), now),
            Err(x) => alarms.push(format!("the day note of the market {} at DAA {} was built and not sent: {x}", &to_hex(&l.market)[..16], l.day)),
        }
    }
}

/// What `State::done` keeps of a day note the loop wrote: its committee, market and day.
fn note_what(l: &Leg) -> String {
    format!("note:{}:{}:{}", &to_hex(&l.committee)[..16], &to_hex(&l.market)[..16], l.day)
}

/// The day note `note` of the leg `l`'s market and day, its writing `b` signed by the funder and sent (job `days`); with
/// `--submit` and a node its file written to the folder as `day write` writes it, saying no DAA until the next round
/// confirms it at the node.
fn note_sent(w: &Watch, node: &mut N, l: &Leg, b: OBuilt, note: &DayNote) -> R<()> {
    let sa = send_args(w);
    let sg = crate::fees::sign_due(&sa, node, &b, &w.keys)?;
    println!("day note written by the loop (job days): no note of the market {} at the day DAA {} stands and the members' posts reach the quorum: {} KAS, the band {} to {} KAS (spread {} bp), 1 KAS under the committee's id for good (docs/DESIGN-OPTIONS.md 2.8, 6; 8.1, 4)", &to_hex(&l.market)[..16], l.day, fmt_kas(note.price as i128), fmt_kas(note.lo as i128), fmt_kas(note.hi as i128), note.spread);
    crate::ocmds::finish_signed(&sa, "day write (the loop's)", &sg, w.net, node, sa.has("submit"))?;
    sent_kept(w, &sg, &[0; 32], &[]);
    if sa.has("submit") && node.is_some() {
        let o = &sg.tx.outputs[1];
        let f = crate::files::ObjFile { op: TransactionOutpoint { transaction_id: sg.tx.id(), index: 1 }, amount: o.value, daa: None, covenant_id: o.covenant.map(|c| c.covenant_id).unwrap_or_default(), redeem: kpf_protocol::committee_build::CObj::DayNote(*note).redeem() };
        let (p, v) = crate::ccmds::day_note_file_of(&f, note, &w.dir, w.net);
        write_json(&p, &v)?;
        println!("written: {}", p.display());
    }
    Ok(())
}

/// `notes_found` at the node `n`, of the legs `want`; of those of `may` whose note is not found on chain, the note's
/// writing built where it is due (`posts::day_note_due`, paid by the coins `coins` gives): each with its leg and note.
#[allow(clippy::type_complexity)]
fn notes_found_at<T: crate::node::Transport>(w: &impl NoteHome, n: &mut crate::node::Node<T>, want: Vec<Leg>, now: i64, alarms: &mut Vec<String>, may: &[Leg], coins: &mut dyn FnMut(&mut crate::node::Node<T>) -> R<Vec<KeyUtxo>>) -> Vec<(Leg, OBuilt, DayNote)> {
    let mut writes = vec![];
    // (A note's file given to the folder that says no DAA, as a member's loop writes it before its transaction lands:
    // confirmed at the node, standing under the committee's id, and the node's facts written into it.)
    for (p, note) in &notes_unlanded(w, &want) {
        let op = crate::ccmds::day_note_fields(p).ok().map(|(f, _)| f.op);
        match crate::ccmds::day_note_standing(n, note, w.home_net()) {
            // (Decision 67: its own output, not another writing of the same note.)
            Ok(Some(l)) if Some(l.op) == op => {
                let (_, v) = crate::ccmds::day_note_file(&l, w.home(), w.home_net());
                match write_json(Path::new(p), &v) {
                    Ok(()) => println!("the day note file {p} said no DAA: the node shows the note standing at {}:{} under its committee's id since DAA {}, written into the file", l.op.transaction_id, l.op.index, l.daa),
                    Err(x) => alarms.push(format!("the day note file {p} says no DAA and the node's facts were not written into it: {x}")),
                }
            }
            Ok(_) => println!("the day note file {p} says no DAA and its output is not listed at the node (its transaction not landed, or never sent): not read yet"),
            Err(x) => println!("the day note file {p} says no DAA and was not looked for at the node: {x}"),
        }
    }
    let want: Vec<Leg> = want.into_iter().filter(|l| day_notes(w, l).is_empty()).collect();
    if want.is_empty() {
        return writes;
    }
    let given = tables_given(w);
    let anchors: Vec<_> = w.home_args().all("committee").iter().filter_map(|f| crate::posts::committee_file(f, w.home_net())).collect();
    let said = |l: &Leg, x: String, alarms: &mut Vec<String>| {
        let line = format!("the day note of the market {} at its day DAA {} is not found on chain: {x}", &to_hex(&l.market)[..16], l.day);
        if now > l.day + NOTE_LATE {
            alarms.push(line);
        } else {
            println!("{line}");
        }
    };
    let mut followed: Vec<([u8; 32], Vec<OLive<kpf_protocol::committee::EpochTable>>)> = vec![];
    for l in want {
        if !followed.iter().any(|(c, _)| *c == l.committee) {
            let f = crate::cfollow::follow(n, w.home_net(), w.home(), &l.committee, &anchors, &given, now.max(0) as u64);
            for s in &f.said {
                println!("{s}");
            }
            // (The committee's member table as it stands, for the day table of a roll not read: live run 46.)
            followed.push((l.committee, f.tables.iter().cloned().chain(f.seed()).collect()));
        }
        let mut tables = given.clone();
        tables.extend(followed.iter().filter(|(c, _)| *c == l.committee).flat_map(|(_, t)| t.iter().cloned()));
        match crate::ccmds::day_notes_found(n, &tables, &l.committee, &l.market, l.day, w.home_net()) {
            Ok(f) => {
                for note in &f.notes {
                    match note_written(w, note) {
                        Ok(p) => println!("day note found on chain: the committee's price of the market {} at the day DAA {} is {} KAS, its band {} to {} KAS (spread {} bp), standing at {}:{} under the committee's id; written to {p}", &to_hex(&l.market)[..16], l.day, fmt_kas(note.s.price as i128), fmt_kas(note.s.lo as i128), fmt_kas(note.s.hi as i128), note.s.spread, note.op.transaction_id, note.op.index),
                        Err(x) => alarms.push(format!("the day note of the market {} at DAA {} found on chain was not written to the folder: {x}", &to_hex(&l.market)[..16], l.day)),
                    }
                }
                if let Some(x) = f.said {
                    if !f.notes.is_empty() {
                        println!("{x}");
                    } else if may.contains(&l) {
                        // (Job days, 8.1, 4: the loop writes it where the members' posts reach the quorum.)
                        let rate = crate::ocmds::rate(w.home_args()).unwrap_or(kpf_protocol::tx::MIN_FEE_RATE);
                        match crate::posts::day_note_due(n, &tables, &l.committee, &l.market, l.day, w.home_net(), coins, &w.home_funder(), rate) {
                            Ok(crate::posts::DayNoteDue::Built(b, note)) => writes.push((l, b, note)),
                            Ok(crate::posts::DayNoteDue::Written) => println!("the day note of the market {} at DAA {} is written already (its day table was spent for one of this market): the next round reads it", &to_hex(&l.market)[..16], l.day),
                            Ok(crate::posts::DayNoteDue::Wait(y)) => said(&l, format!("{x}; the loop writes none this round: {}", y.unwrap_or_else(|| "the members' posts of the day reach no quorum yet, or another writing of its day table waits at the node".into())), alarms),
                            Err(y) => said(&l, format!("{x}; the loop does not write it: {y}"), alarms),
                        }
                    } else {
                        said(&l, x, alarms);
                    }
                }
            }
            Err(x) => said(&l, format!("the node: {x}"), alarms),
        }
    }
    writes
}

/// The day notes a folder that writes none lacks (a bilateral registry's, docs/DESIGN-OPTIONS.md decision 53), as the
/// loop finds them (`notes_found_at`): for each leg of `want` whose committee, market and day the folder holds no note
/// of, the notes of that day found on chain from its day table, by the epoch tables of `--epoch-table` and of the
/// committees of `--committee` followed, and written into the folder; what is not found said (an alarm `NOTE_LATE` after
/// the day).
pub(crate) fn notes_found_in<T: crate::node::Transport>(home: &impl NoteHome, n: &mut crate::node::Node<T>, want: Vec<Leg>, now: i64, alarms: &mut Vec<String>) {
    notes_followed(home, n, None, alarms);
    let writes = notes_found_at(home, n, want, now, alarms, &[], &mut |_| Err("this folder writes no day note".to_string()));
    debug_assert!(writes.is_empty(), "nothing of `may`: no note is built");
}

// ---------------------------------------------------------------- a day note spent and written again (live run 49)

/// Decision 67 (live run 49): the folder's day note files followed to where each note stands now. Every reading of a
/// note (a drop, `KpfBiMergeOption.drop`, decision 59; an answer by the note) spends it and writes it again, of the same
/// fields, at the same address under the same id; a folder's file of it then names an output spent, and a transaction
/// built on it is refused as an orphan (the run: 84 refusals). With a node, each round (and where a send of the loop was
/// refused for one of `only`'s outputs): the folder's note files (of `only`'s outputs alone where given) listed at their
/// addresses, one listing. A file whose output is listed has the node's landing written into it where it said none. A
/// file whose output is not listed, and whose transaction does not wait at the node: the note of its fields standing at
/// another output (`ccmds::day_note_standing`, its newest writing) is written into the folder as `day write` writes it
/// (`note_written`), and the old file moved to `spent/`; none standing, the file is kept and said (its fields still the
/// day's price; a drop or an answer that would spend the note finds none at the node and is not built). The count
/// moved.
pub(crate) fn notes_followed<T: crate::node::Transport>(home: &impl NoteHome, n: &mut crate::node::Node<T>, only: Option<&HashSet<TransactionOutpoint>>, alarms: &mut Vec<String>) -> usize {
    let net = home.home_net();
    let files: Vec<(String, crate::files::ObjFile, DayNote)> = note_paths(home).into_iter().filter_map(|p| crate::ccmds::day_note_fields(&p).ok().map(|(f, note)| (p, f, note))).filter(|(_, f, _)| only.is_none_or(|o| o.contains(&f.op))).collect();
    if files.is_empty() {
        return 0;
    }
    let mut addrs: Vec<String> = files.iter().map(|(_, f, _)| p2sh_address(&f.redeem, net)).collect();
    addrs.sort();
    addrs.dedup();
    let listed: HashMap<TransactionOutpoint, u64> = match n.utxos(&addrs) {
        Ok(l) => l.into_iter().map(|u| (u.op, u.daa)).collect(),
        Err(x) => {
            println!("the folder's day notes were not looked for at the node: {x}");
            return 0;
        }
    };
    let mut moved = 0;
    for (p, f, note) in files {
        let at = format!("{}:{}", f.op.transaction_id, f.op.index);
        if let Some(d) = listed.get(&f.op) {
            if f.daa.is_none() {
                let written = read_json(&p).and_then(|mut v| {
                    v["daa"] = json!(d);
                    write_json(Path::new(&p), &v)
                });
                match written {
                    Ok(()) => println!("the day note file {p} said no DAA: the node lists its output {at} landed at DAA {d}, written into the file"),
                    Err(x) => alarms.push(format!("the day note file {p} says no DAA and the node's ({d}) was not written into it: {x}")),
                }
            }
            continue;
        }
        if f.daa.is_none() && n.waiting(&f.op.transaction_id.to_string()).unwrap_or(true) {
            continue;
        }
        match crate::ccmds::day_note_standing(n, &note, net) {
            Ok(Some(l)) if l.op != f.op => match note_written(home, &l) {
                Ok(np) => {
                    if super::moved_into(home.home(), &p, "spent") {
                        moved += 1;
                        println!("the day note file {p} names {at}, which stands no more: a reading of the note (a drop or an answer) spent it and wrote it again, and the note of the same fields stands at {}:{} since DAA {}; followed, written to {np}, the old file moved to spent/ (docs/DESIGN-OPTIONS.md decision 67)", l.op.transaction_id, l.op.index, l.daa);
                    }
                }
                Err(x) => alarms.push(format!("the day note file {p} names {at}, which stands no more, and the note standing at {}:{} was not written to the folder: {x}", l.op.transaction_id, l.op.index)),
            },
            Ok(Some(_)) => {}
            // (None stands: the file is kept, its fields still the day's price; a transaction that would spend the note
            // finds none at the node and is not built.)
            Ok(None) if f.daa.is_some() => println!("the day note file {p} names {at}, which the node does not list, and no output of the note stands at its address under the committee's id: kept for its price, and no transaction reads it (docs/DESIGN-OPTIONS.md decision 67)"),
            Ok(None) => {}
            Err(x) => println!("the day note file {p} names {at}, which the node does not list, and the note was not looked for there: {x}"),
        }
    }
    moved
}

/// Decision 68: the file of the day note `note` that a transaction `tx` of the loop's (or of `position drop --dir`) read
/// and wrote again, into `dir`, as `day write` writes it: of no landing (read once the node lists it,
/// `notes_followed`), saying what `tx` spent. Its path, where `tx` writes the note.
pub(crate) fn note_again(tx: &kaspa_consensus_core::tx::Transaction, note: &DayNote, dir: &Path, net: Network) -> R<Option<String>> {
    let redeem = kpf_protocol::committee_build::CObj::DayNote(*note).redeem();
    let spk = kpf_protocol::tx::p2sh_spk(&redeem);
    let Some(i) = tx.outputs.iter().position(|o| o.script_public_key == spk && o.covenant.is_some_and(|c| c.covenant_id.as_bytes() == note.committee)) else { return Ok(None) };
    let o = &tx.outputs[i];
    let f = crate::files::ObjFile { op: TransactionOutpoint { transaction_id: tx.id(), index: i as u32 }, amount: o.value, daa: None, covenant_id: o.covenant.map(|c| c.covenant_id).unwrap_or_default(), redeem };
    let (p, mut v) = crate::ccmds::day_note_file_of(&f, note, dir, net);
    v["spends"] = json!(tx.inputs.iter().map(|x| crate::files::outpoint_json(&x.previous_outpoint)).collect::<Vec<_>>());
    write_json(&p, &v)?;
    println!("written: {} (the day note written again)", p.display());
    Ok(Some(p.display().to_string()))
}

// ---------------------------------------------------------------- what stands no more (live run 45)

/// Decision 43 (live run 45): each round with a node, the watched option files of no landing (a statement given by
/// hand, written before its transaction landed) confirmed at the node, as decision 31 confirms a day note's: listed,
/// its landing written into the file and read this round; its transaction waiting there, or a waiting transaction
/// spending it, said; neither (spent before it was given, or never landed), moved to `gone/` and said once (the run's
/// statement given by hand alarmed "no landing" 473 times). The loop's own sends not yet seen landed are not looked at:
/// their landing is the reading's.
fn landings(w: &Watch, node: &mut N, alarms: &mut Vec<String>) {
    let Some(n) = node.as_mut() else { return };
    let mine: HashSet<kaspa_consensus_core::tx::TransactionId> = w.rt.sent.borrow().iter().map(|t| t.id()).collect();
    for en in folder(w).0.iter().filter(|en| watched(w, &en.l.obj) && en.l.f.daa.is_none() && !mine.contains(&en.l.f.op.transaction_id)) {
        match super::stands_at(n, &p2sh_address(&en.l.f.redeem, w.net), &en.l.f.op) {
            Ok(Stands::Listed(d)) => {
                let written = read_json(&en.path).and_then(|mut v| {
                    v["daa"] = json!(d);
                    write_json(Path::new(&en.path), &v)
                });
                match written {
                    Ok(()) => println!("{} said no landing: the node lists its output {}:{} landed at DAA {d}, written into the file", en.path, en.l.f.op.transaction_id, en.l.f.op.index),
                    Err(x) => alarms.push(format!("{} says no landing and the node's ({d}) was not written into it: {x}", en.path)),
                }
            }
            Ok(Stands::Comes) => println!("{} says no landing: its transaction waits at the node, and it is read once it lands", en.path),
            Ok(Stands::Spending) => println!("{} says no landing and a transaction waiting at the node spends it: read once that lands", en.path),
            Ok(Stands::No) => {
                if super::moved_to(w, &en.path, "gone") {
                    alarms.push(super::gone_said(&en.path, &en.l.f.op, "says no landing and is not at the node: its output is not listed, its transaction does not wait there and nothing waiting spends it (spent before its file was given to the folder, or never landed)"));
                }
            }
            Err(x) => alarms.push(format!("{} says no landing and was not looked for at the node: {x}", en.path)),
        }
    }
}

/// Decision 41: what the option statements and the disputed ones of the folder spent, known by what they bind where
/// their files do not say it (`spends`: a file written before live run 45, as the run's statement given by hand). A
/// statement spent the option position of its covenant id whose amount it holds and which, bound by the statement's
/// kind, side, time and stater, is the position it binds; a disputed statement spent the statement of its id it
/// disputes. Only a spender whose landing is known (its DAA, or the node lists it: `live`), or one in `spent/` (it
/// stood). Each output so spent, with the spender's path.
pub(super) fn bound_spends(w: &Watch, live: Option<&HashMap<TransactionOutpoint, u64>>) -> Vec<(TransactionOutpoint, String)> {
    let (here, _) = folder(w);
    let mut by: Vec<(String, OLoaded)> = vec![];
    for en in folder(w).0 {
        if en.l.v.get("spends").is_none() && (en.l.f.daa.is_some() || live.is_some_and(|l| l.contains_key(&en.l.f.op))) {
            by.push((en.path, en.l));
        }
    }
    if let Ok(rd) = std::fs::read_dir(w.dir.join("spent")) {
        let mut paths: Vec<String> = rd.flatten().map(|f| f.path()).filter(|p| p.is_file() && p.extension().and_then(|x| x.to_str()) == Some("json")).map(|p| p.display().to_string()).collect();
        paths.sort();
        for p in paths {
            if read_json(&p).is_ok_and(|v| v.get("option").is_some() && v.get("spends").is_none()) {
                if let Ok(l) = crate::option_cmds::oload(&p, &mut None, w.net) {
                    by.push((p, l));
                }
            }
        }
    }
    let mut out = vec![];
    for (path, s) in &by {
        match &s.obj {
            OptionObj::Statement { on, st, said } => {
                let Some(tk) = PosWithdraw::read(said) else { continue };
                for en in &here {
                    let OptionObj::Position(p) = &en.l.obj else { continue };
                    if en.l.f.covenant_id == s.f.covenant_id && en.l.f.amount as i64 == st.held && p.bound_by(st.kind, tk.side, st.t0, &st.stater_key).hash() == on.hash() {
                        out.push((en.l.f.op, path.clone()));
                    }
                }
            }
            OptionObj::Pointed { on, q, .. } => {
                for en in &here {
                    let OptionObj::Statement { on: o2, st, .. } = &en.l.obj else { continue };
                    if en.l.f.covenant_id == s.f.covenant_id && st.hash() == q.st.hash() && o2.hash() == on.hash() {
                        out.push((en.l.f.op, path.clone()));
                    }
                }
            }
            // (Decision 265: a frozen statement spent the statement it holds.)
            OptionObj::Frozen { of, .. } => {
                for en in &here {
                    if en.l.f.covenant_id == s.f.covenant_id && matches!(en.l.obj, OptionObj::Statement { .. }) && en.l.obj.hash() == of.hash() {
                        out.push((en.l.f.op, path.clone()));
                    }
                }
            }
            OptionObj::Position(_) => {}
        }
    }
    out
}

// ---------------------------------------------------------------- judging (1)

/// The exact verdict of the point `at` of `st` saying `tk` on `on` (the position as it binds it): an end by its script
/// and the companion's (`option_stmt::end_judged`), a row by its answer's, opened by its own chain whatever its place
/// (`option_stmt::row_by_chain`; reviews IR24-1 to IR26-4, joined to the options: decisions 70 to 75). `None`: of the
/// end, where it or its companion fails whatever verdict it is given; of a row, where no chain of the position opens it
/// or its script fails on it; and of a price, always. A row beyond the trace is right.
fn exact(on: &OptionBilateral, st: &Statement, tk: &PosWithdraw, at: i64) -> Option<bool> {
    if at == 0 {
        return os::end_judged(on, st.kind, st.t0, tk, &st.stater_key, &st.outs, st.held);
    }
    if at % 2 == 1 {
        let i = ((at + 1) / 2) as usize;
        if i > tk.rows.len() {
            return Some(true);
        }
        return os::row_by_chain(on, st.kind, st.t0, tk, &st.stater_key, i);
    }
    None
}

/// Whether the point `at` is a price (2i), answered by a citation or a day note, not exactly.
fn priced(at: i64) -> bool {
    at != 0 && at % 2 == 0
}

/// Why row `i` (from 0) of `st` is wrong, in words: the day's rules first (2.7).
fn row_why(on: &OptionBilateral, st: &Statement, tk: &PosWithdraw, i: usize) -> String {
    let l = &on.legs[i];
    let cut = tk.skip == 0 && tk.cut_k() == i as i64 + 1 && tk.cut() != 0;
    if l.is_option() && !l.ended(st.t0) && st.kind == KIND_CLOSE && tk.skip / os::CALLED == 0 {
        format!("its row {} closes the option before its day DAA {}: an exercise before the day (docs/DESIGN-OPTIONS.md 2.7, S3)", i + 1, l.day)
    } else if l.is_option() && !l.ended(st.t0) && st.kind == KIND_WITHDRAW && cut {
        format!("its row {} cuts the option before its day DAA {}: a part of it is an exercise before the day (docs/DESIGN-OPTIONS.md 2.7)", i + 1, l.day)
    } else if l.is_option() && st.kind == KIND_WITHDRAW && cut {
        format!("its row {} cuts an option that ended: it counts in no notional, and the cut would scale the asks and the base by it (decision 279 of docs/DESIGN-SPLIT.md)", i + 1)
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
/// a price is not judged, where nothing exact is wrong; or, `failed`, a panic of the model caught (a number of the
/// stater's it does not count: reviews IR26-1 and IR26-2, joined to O1): never disputed, never applied by the loop.
fn judged(w: &Watch, on: &OptionBilateral, st: &Statement, tk: &PosWithdraw) -> Result<Option<(i64, String)>, super::Unjudged> {
    super::unjudged(super::unpanicked(|| judged_at(w, on, st, tk)))
}

/// `judged`, a panic of it caught by the caller. The end first: its verdict, or none where its script or the companion
/// fails whatever verdict it is given, which is wrong at its first wrong row the position's own chains open (point 0,
/// which lapses, where none is: review IR24-1, joined to the options). Then the chain check (review IR26-3: the row
/// after the last row of another chain), then each row and its price in order.
fn judged_at(w: &Watch, on: &OptionBilateral, st: &Statement, tk: &PosWithdraw) -> Result<Option<(i64, String)>, String> {
    match exact(on, st, tk, 0) {
        Some(true) => {}
        Some(false) => return Ok(Some((0, "its end is not the rule's at its own prices: the companion's R, W and the ask (docs/DESIGN-OPTIONS.md 2.6, 2.7)".into()))),
        None => {
            let pt = os::wrong_row(on, st.kind, st.t0, tk, &st.stater_key).unwrap_or(0);
            return Ok(Some((pt, super::wrong_said(pt, true, " (the companion's R, W and the ask)"))));
        }
    }
    if let Some(pt) = os::chain_wrong(on, &tk.rows) {
        return Ok(Some((pt, format!("its row {} follows a row of a chain none of the position's (answered by the position's own chain)", (pt + 1) / 2))));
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
    // (Decision 256 of docs/DESIGN-STAKE-CAP.md: not built again on what the loop's own send waiting at the node spends.)
    if let Some(x) = super::own_held(w, &b.tx) {
        return Err(x);
    }
    let sg = match bound {
        Some(bd) => sign_bound(&sa, node, b, &w.keys, bd)?,
        None => crate::fees::sign_due(&sa, node, &b, &w.keys)?,
    };
    // (Decision 120: the folder's files of it in its record, written before it is sent.)
    if sa.has("submit") && node.is_some() {
        crate::sending::plan(&sg.tx, &w.dir, crate::option_cmds::made_files(&sg.tx, made, lib, w.net)?);
    }
    if let Err(x) = crate::option_cmds::sent(&sa, title, &sg, w.net, node, lib, made) {
        return Err(super::refused_aside(w, node, &sg.tx, x));
    }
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
    kept_send(w, node, state, sg, lib, &st.hash(), en, coin, deadline)
}

/// The loop's own send `sg` that spends the position of `en` and writes the object of the hash `made` (a statement, or
/// the position an addition leaves), kept as not waited for: the position is not spent again while it waits, and it is
/// killed past `deadline`. Only where it was submitted to a node.
#[allow(clippy::too_many_arguments)]
fn kept_send(w: &Watch, node: &N, state: &mut State, sg: &OSigned, lib: &[u8; 32], made: &[u8; 32], en: &OEntry, coin: &KeyUtxo, deadline: i64) {
    if !send_args(w).has("submit") || node.is_none() {
        return;
    }
    let u = crate::ocmds::Unwaited {
        tx: sg.tx.clone(),
        landed_at: p2sh_address(&kpf_protocol::thin_artifacts::kit().object(lib, made), w.net),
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
    let obj = OLive { daa: landed, ..olive(&en.l, *st) };
    // (Reviews IR25-1, IR26-3 and IR26-5, joined to the options: the answer of an end or a row built first.)
    let dead = exact(on, st, tk, 0).is_none();
    let s = script(w, &lib, "KpfStmtDisputeOpen", node)?;
    let pt = answer_first(w, node, en, on, st, tk, &obj, &s, pt, now, dead, &coin)?;
    let named = st.named(pt, tk.rows.len() as i64).ok_or("the statement stands again, and is disputed no more for this point (decision 364 of docs/DESIGN-STAKE-CAP.md)")?;
    let by = st.dispute_by(landed as i64);
    let (b, q) = tb::bilateral_point_asking(&lib, &obj, said, &s, w.funder, named, &hint(on, st, named), payer(w, &coin)).map_err(e)?;
    println!("dispute: the point {named} of the option statement, a bond of {} KAS, by DAA {by}", fmt_kas(st.bond as i128));
    let made = OptionObj::Pointed { on: on.clone(), q, said: said.to_vec() };
    let sg = send(w, node, "statement dispute", b, Some(Bound::Land(by)), &lib, &[OMade::Obj(0, made), OMade::Script(1, "KpfStmtDisputePoint")])?;
    kept_dispute(w, node, state, &sg, &lib, &q, (en.l.f.redeem.as_slice(), en.l.f.op), &coin, by);
    state.disputed.push((super::dispute_key(st), pid(on), named));
    state.pending.push((to_hex(&q.hash()), now));
    if pt == 0 && dead {
        println!("its end is answered by neither verdict (its numbers pass 64 bits) and no row of it is wrong at its own prices: not answered; the dispute lapses a dispute period after it lands, both bonds back");
        return Ok(None);
    }
    if priced(pt) {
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
    Ok(answer(w, node, &mut change, &lib, obj, on, said, tk, pt, true).err())
}

/// The answer of the point `at` of `obj` (an end beside the companion, or a row), which may be another than the one
/// disputed where it is WRONG, on the coin `coin`, by its exact verdict: the transaction, the verdict and the copies it
/// writes after its object.
#[allow(clippy::too_many_arguments)]
fn answer_built_at(w: &Watch, node: &mut N, lib: &[u8; 32], obj: &OLive<Pointed>, on: &OptionBilateral, tk: &PosWithdraw, at: i64, coin: &KeyUtxo) -> R<(OBuilt, bool, Vec<OMade>)> {
    let q = obj.s;
    if at == 0 {
        // (Of a position of two legs or more, the ends of several legs beside their companion: step O2, decision 72.)
        let (name, _) = ob::end_names(q.st.kind, tk, on);
        let risk_name = ob::risk_script(on, q.st.kind, q.st.t0, &tk.said());
        let s = script(w, lib, name, node)?;
        let risk = script(w, lib, risk_name, node)?;
        let (b, r) = ob::option_answer_end(lib, obj, on, tk, &s, &risk, w.funder, payer(w, coin), None, None).map_err(e)?;
        return Ok((b, r, vec![OMade::Script(1, name), OMade::Script(2, risk_name)]));
    }
    if at % 2 == 1 {
        // (A row opened by the position's chain that hashes to it, whatever its place: reviews IR26-3 and IR26-4.)
        let name = ob::row_answer_name(on, tk, at).ok_or("the row carries a chain none of the position's: answer the row after it, or the end")?;
        let s = script(w, lib, name, node)?;
        let (b, r) = ob::option_answer_row_at(lib, obj, on, tk, at, &s, w.funder, payer(w, coin), None).map_err(e)?;
        return Ok((b, r, vec![OMade::Script(1, name)]));
    }
    Err("a price is answered by the committee's price note or by a day note, not exactly".into())
}

/// The answer of the point `at` of `obj` (an end or a row) on a coin of the pool, by its exact verdict; `chained`: on
/// the dispute just sent.
#[allow(clippy::too_many_arguments)]
fn answer(w: &Watch, node: &mut N, pool: &mut Vec<KeyUtxo>, lib: &[u8; 32], obj: OLive<Pointed>, on: &OptionBilateral, said: &[u8], tk: &PosWithdraw, at: i64, chained: bool) -> R<()> {
    let coin = coin_of(w, pool)?;
    let q = obj.s;
    let (b, right, scripts) = answer_built_at(w, node, lib, &obj, on, tk, at, &coin)?;
    println!("answer{}: the point {at} of the option statement is {}", if chained { ", chained on the dispute" } else { "" }, if right { "RIGHT: the statement stands again" } else { "WRONG: the option position again; half the stater's bond to the funder" });
    let made = if right { OptionObj::Statement { on: on.clone(), st: q.stood(), said: said.to_vec() } } else { OptionObj::Position(on.clone()) };
    let mut m = vec![OMade::Obj(0, made)];
    m.extend(scripts);
    send(w, node, "statement answer", b, Some(Bound::Before(obj.daa as i64 + q.lapse_age())), lib, &m).map(|_| ())
}

/// Reviews IR25-1, IR26-3 and IR26-5, joined to the options (decision 75), as `super::answer_first`: the point the loop
/// disputes of `st`, its answer built first against the dispute as it will stand (built on `obj` with `s`, not sent).
/// `pt` where it is a price, the end no verdict answers (it lapses), or an end or a row whose answer is built WRONG
/// within a node's standard compute and storage masses; an end's answer past them has its first wrong row disputed
/// instead, where that
/// row's answer is WRONG within them; point 0 where the answer is not built or is RIGHT and the end is `dead` (it
/// lapses); `Err` otherwise, the dispute not sent.
#[allow(clippy::too_many_arguments)]
fn answer_first(w: &Watch, node: &mut N, en: &OEntry, on: &OptionBilateral, st: &Statement, tk: &PosWithdraw, obj: &OLive<Statement>, s: &LibScript, pt: i64, now: i64, dead: bool, coin: &KeyUtxo) -> R<i64> {
    if priced(pt) || (pt == 0 && dead) {
        return Ok(pt);
    }
    let lib = en.l.lib;
    let asked = |p: i64| -> R<OLive<Pointed>> {
        let named = st.named(p, tk.rows.len() as i64).unwrap_or(p);
        let (b, q) = tb::bilateral_point_asking(&lib, obj, &tk.said(), s, w.funder, named, &hint(on, st, named), payer(w, coin)).map_err(e)?;
        let o = &b.tx.outputs[0];
        Ok(OLive { s: q, value: o.value, id: o.covenant.map(|c| c.covenant_id), op: TransactionOutpoint { transaction_id: b.tx.id(), index: 0 }, daa: now.max(0) as u64 })
    };
    // (An option end's answer carries its companion: about 28,000 bytes of one leg, 79,000 of several, a transient mass
    // past 100,000 that the node relays (live runs 44 and 49: 157,822 of two legs, accepted). Its compute and storage
    // masses are held to the standard: decision 75.)
    let heavy = |b: &OBuilt| -> Option<String> {
        let sg = b.sign(&w.keys).ok()?;
        let max = kpf_protocol::tx::STANDARD_MASS_MAX;
        (sg.mass.compute > max || sg.mass.storage > max).then(|| format!("passes a node's standard masses (compute {}, storage {} grams, of {max} each)", sg.mass.compute, sg.mass.storage))
    };
    let why = match answer_built_at(w, node, &lib, &asked(pt)?, on, tk, pt, coin) {
        Ok((b, false, _)) => match heavy(&b) {
            None => return Ok(pt),
            Some(x) if pt == 0 => {
                if let Some(r) = os::wrong_row(on, st.kind, st.t0, tk, &st.stater_key) {
                    if matches!(answer_built_at(w, node, &lib, &asked(r)?, on, tk, r, coin), Ok((b, false, _)) if heavy(&b).is_none()) {
                        println!("its end's answer {x}: its row {} is disputed instead, answered WRONG within them", (r + 1) / 2);
                        return Ok(r);
                    }
                }
                return Err(format!("its end is judged wrong and its answer {x}, and no row of it is answered WRONG within them: not disputed (the loop sends no dispute it cannot answer); a human reads the statement and disputes by hand by DAA {}", st.last_dispute()));
            }
            Some(x) => format!("its answer {x}"),
        },
        Ok(_) => "its answer is RIGHT".to_string(),
        Err(x) => format!("its answer is not built: {x}"),
    };
    if dead {
        println!("the point {pt} is not disputed ({why}): its end is answered by neither verdict, so its point 0 is, which nobody answers either way: it lapses a dispute period after it lands, both bonds back, and the position comes back");
        return Ok(0);
    }
    Err(format!("its point {pt} is judged wrong and not disputed ({why}): the loop sends no dispute it cannot answer WRONG; a human reads the statement and disputes by hand by DAA {}", st.last_dispute()))
}

/// Duty 2 (Z7, as `bwatch::shield`): a point of a wrong option statement disputed that is not the one it is wrong at: its
/// wrong point `pt` (an end, a row, or a price by the note that proves it: decision 357 of docs/DESIGN-STAKE-CAP.md)
/// answered WRONG within that dispute.
#[allow(clippy::too_many_arguments)]
fn shield(w: &Watch, node: &mut N, pool: &mut Vec<KeyUtxo>, en: &OEntry, on: &OptionBilateral, q: &Pointed, said: &[u8], tk: &PosWithdraw, pt: i64) -> R<()> {
    if priced(pt) {
        let i = (pt / 2) as usize;
        let (Some(l), Some(row)) = (on.legs.get(i.wrapping_sub(1)), tk.rows.get(i.wrapping_sub(1))) else { return Err(format!("the wrong point {pt} is no leg's price")) };
        let want = Want { a: row.a, up: os::favours_up(on, l, &q.st.stater_key), g_bps: on.x.t.g_bps, right: false };
        println!("{}", price_answer(w, node, pool, en, on, q, said, tk, pt, &|right| !right, want, &mut || false)?);
        return Ok(());
    }
    let coin = coin_of(w, pool)?;
    let lib = en.l.lib;
    let obj = olive(&en.l, *q);
    let (b, right, scripts) = answer_built_at(w, node, &lib, &obj, on, tk, pt, &coin)?;
    if right {
        return Err(format!("the point {pt} is not wrong after all"));
    }
    println!("answer: the shield's wrong point {pt} of the option statement is WRONG: the option position again; half the stater's bond to the funder");
    let mut m = vec![OMade::Obj(0, OptionObj::Position(on.clone()))];
    m.extend(scripts);
    send(w, node, "statement answer", b, Some(Bound::Before(obj.daa as i64 + q.lapse_age())), &lib, &m).map(|_| ())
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
/// only where `allow` takes the verdict, and RIGHT where `due` says it may land. `at`: the point disputed, or another
/// price that is wrong.
#[allow(clippy::too_many_arguments)]
fn price_answer(w: &Watch, node: &mut N, pool: &mut Vec<KeyUtxo>, en: &OEntry, on: &OptionBilateral, q: &Pointed, said: &[u8], tk: &PosWithdraw, at: i64, allow: &dyn Fn(bool) -> bool, want: Want, due: &mut dyn FnMut() -> bool) -> R<String> {
    let st = q.st;
    let i = (at / 2) as usize;
    let l = *on.legs.get(i.wrapping_sub(1)).ok_or("the point is no leg's price")?;
    let lib = en.l.lib;
    let obj = olive(&en.l, *q);
    let verdict = |right: bool| if right { "RIGHT: the statement stands again; a quarter of the disputer's bond to the funder" } else { "WRONG: the option position again; half the stater's bond to the funder" };
    let made = |right: bool| if right { OptionObj::Statement { on: on.clone(), st: q.stood(), said: said.to_vec() } } else { OptionObj::Position(on.clone()) };
    let by = Some(Bound::Before(en.l.f.daa.unwrap_or(0) as i64 + q.lapse_age()));
    if os::priced_by_day(on, i - 1, st.t0) {
        let (path, note) = day_notes(w, &l).into_iter().find(|(_, n)| os::price_verdict(on, tk, &st.stater_key, i - 1, n.s.lo, n.s.hi, n.s.spread) == Some(want.right)).ok_or_else(|| format!("no day note of DAA {} in the folder proves it {}", l.day, if want.right { "RIGHT" } else { "WRONG" }))?;
        let note = day_note_at(w, node, &path, note)?;
        let s = script(w, &lib, "KpfBiAnswerPriceOption", node)?;
        let coin = coin_of(w, pool)?;
        let (b, right) = ob::option_answer_price_at(&lib, &obj, on, tk, &s, ob::OptionPriceSource::Day(&note), at, w.funder, payer(w, &coin), None).map_err(e)?;
        if !allow(right) {
            return Err(format!("the day note answers it {}, which is not the loop's to send", if right { "RIGHT" } else { "WRONG" }));
        }
        if right && !due() {
            return Ok(format!("the day note {path} of DAA {} proves the day's price of {} RIGHT", l.day, en.path));
        }
        let sg = send(w, node, "statement answer", b, by, &lib, &[OMade::Obj(0, made(right)), OMade::Script(1, "KpfBiAnswerPriceOption")])?;
        if send_args(w).has("submit") && node.is_some() {
            note_again(&sg.tx, &note.s, &w.dir, w.net)?;
        }
        return Ok(format!("answer: the day's price of {} (point {}) by the day note {path} of DAA {} (read and written again): {}", en.path, at, l.day, verdict(right)));
    }
    let xl = os::as_xleg(&l);
    let (copy, cited) = match cited_for(w, node, pool, &lib, &xl, st.t0, &en.path, want)? {
        Ok(c) => c,
        Err(said) => return Ok(said),
    };
    let s = script(w, &lib, "KpfBiAnswerPriceOption", node)?;
    let coin = coin_of(w, pool)?;
    let (b, right) = ob::option_answer_price_at(&lib, &obj, on, tk, &s, ob::OptionPriceSource::Cite(&copy, &cited), at, w.funder, payer(w, &coin), None).map_err(e)?;
    if !allow(right) {
        return Err(format!("the committee's price note answers it {}, which is not the loop's to send", if right { "RIGHT" } else { "WRONG" }));
    }
    if right && !due() {
        return Ok(format!("the committee's price note of DAA {} proves the price of {} RIGHT", st.t0, en.path));
    }
    send(w, node, "statement answer", b, by, &lib, &[OMade::Obj(0, made(right)), OMade::Script(1, "KpfBiAnswerPriceOption"), OMade::Script(2, "KpfPriceCite")])?;
    Ok(format!("answer: the price of {} (point {}) by the committee's price note of DAA {}: {}", en.path, at, st.t0, verdict(right)))
}

/// Duty 2: a disputed point nobody answered lapses (both bonds back, the position again), a dispute that landed late is
/// dismissed (the statement again).
#[allow(clippy::too_many_arguments)]
fn lapse_or_dismiss(w: &Watch, node: &mut N, pool: &mut Vec<KeyUtxo>, en: &OEntry, on: &OptionBilateral, q: &Pointed, said: &[u8], landed: u64, dismiss: bool) -> R<()> {
    let coin = coin_of(w, pool)?;
    let lib = en.l.lib;
    let obj = OLive { daa: landed, ..olive(&en.l, *q) };
    if dismiss {
        let s = script(w, &lib, "KpfStmtDisputeDismiss", node)?;
        let b = tb::bilateral_dismiss(&lib, &obj, &s, w.funder, payer(w, &coin)).map_err(e)?;
        println!("dismiss: the dispute of the option statement landed after the last time to dispute");
        send(w, node, "statement dismiss", b, None, &lib, &[OMade::Obj(0, OptionObj::Statement { on: on.clone(), st: q.dismissed(), said: said.to_vec() }), OMade::Script(1, "KpfStmtDisputePoint")]).map(|_| ())
    } else {
        let s = script(w, &lib, "KpfStmtDisputeLapse", node)?;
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
    if on.writer_behind() && st.kind == KIND_WITHDRAW {
        return apply_mark_written(w, node, pool, en, on, st, &tk, landed);
    }
    let coin = coin_of(w, pool)?;
    let lib = en.l.lib;
    let s = script(w, &lib, kpf_protocol::split::apply_part(&st.outs.bytes()), node)?;
    let b = tb::bilateral_apply(&lib, &OLive { daa: landed, ..olive(&en.l, *st) }, &s, payer(w, &coin)).map_err(e)?;
    let whose = if w.me.contains(&st.stater_key) { "your own" } else { "the counterparty's: a statement left unapplied freezes the position" };
    let mut made = vec![OMade::Script(1, "KpfStmtApply")];
    if st.kind == KIND_WITHDRAW || os::is_step(st.kind, &tk) {
        let after = left_by(on, st, said, &tk).ok_or("the statement's end would answer it wrong: not applied by the loop")?;
        println!("apply: {} stood its dispute period ({whose}): the option position goes on, A {} KAS, B {} KAS", en.path, fmt_kas(after.x.a_margin as i128), fmt_kas(after.x.b_margin as i128));
        made.insert(0, OMade::Obj(0, OptionObj::Position(after)));
    } else {
        let whose = if on.writer_behind() { "writer's" } else { "holder's" };
        let pays: Vec<String> = st.outs.list().iter().map(|o| if o.key { format!("{} KAS to {}", fmt_kas(o.value as i128), p2pk_address(&o.to, w.net)) } else { format!("{} KAS in a note to the {whose} reserve", fmt_kas(o.value as i128)) }).collect();
        println!("apply: {} stood its dispute period ({whose}): the option position ends: {}", en.path, pays.join(", "));
        // (Step O3a: the note of no legs an end writes to the holder's reserve, its file of the 249 form's family, which
        // the reserve's loop applies as it applies any note of its reserve: `reserve apply-note` by hand.)
        if on.writer_behind() && st.outs.list().first().is_some_and(|o| !o.key) {
            // (Step O3b: the note of the writer's reserve, its file keeping the leg, which the reserve's owner applies:
            // `reserve apply-note`, KpfResApplyLeftOptionBilateral.)
            if let Some((_, _, asked)) = os::risk_head(on, st.kind, st.t0, said).and_then(|hd| os::close_end(on, st.kind, &tk, &st.stater_key, st.held, &hd)) {
                let n = ob::written_note_of(on, asked);
                if let Some(at) = b.tx.outputs.iter().position(|x| x.script_public_key == kpf_protocol::thin_build::hash_spk(&lib, &n.hash())) {
                    made.push(OMade::WrittenNote(at, n, on.legs[0]));
                }
            }
        } else if on.holder_behind() && st.outs.list().first().is_some_and(|o| !o.key) {
            let n = ob::holder_note_of(on);
            if let Some(at) = b.tx.outputs.iter().position(|x| x.script_public_key == kpf_protocol::thin_build::hash_spk(&lib, &n.hash())) {
                made.push(OMade::Either(at, kpf_protocol::either::EitherObj::Note { n, legs: vec![], fees: vec![] }, None));
            }
        }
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
pub(super) fn duties(w: &Watch, node: &mut N, state: &mut State, pool: &mut Vec<KeyUtxo>, _others: &[Entry], now: i64, alarms: &mut Vec<String>, unfinished: &mut Vec<String>, retry: &mut Vec<u64>, wrong: &mut HashMap<String, (String, String)>) {
    landings(w, node, alarms);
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
    // (An option statement the loop disputed stands again by a right answer: marked by that statement, and nothing is
    // stopped, decision 246 of docs/DESIGN-STAKE-CAP.md.)
    for en in &watched_all {
        let OptionObj::Statement { on, st, .. } = &en.l.obj else { continue };
        let (h, stood) = (super::dispute_key(st), to_hex(&st.hash()));
        let Some((_, p, k)) = state.disputed.iter().find(|(a, _, _)| *a == h).cloned() else { continue };
        let by: Vec<String> = en.l.v.get("by").and_then(Value::as_array).map(|v| v.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default();
        if by.iter().any(|n| n == "KpfStmtDisputeDismiss") {
            alarms.push(format!("your dispute of point {k} of the option statement that stands again in {} landed after the last time to dispute and was dismissed: its bond is lost (review IR3-3)", en.path));
        } else if by.iter().any(|n| n.contains("Answer")) {
            super::mark_answered(state, super::Answered { again: stood, form: "option".into(), position: p.clone(), point: k, t0: st.t0, market: super::point_market(&on.x.legs, k), until: now + super::hold::LIE_DAA, alarmed: false, quiet: 0 });
        } else {
            alarms.push(format!("the option statement you disputed (point {k}) stands again in {}: answered right or dismissed; the folder does not say which", en.path));
        }
        state.disputed.retain(|(a, _, _)| *a != h);
    }
    let stands: HashSet<String> = all.iter().filter_map(|en| match &en.l.obj {
        OptionObj::Statement { st, .. } => Some(to_hex(&st.hash())),
        OptionObj::Frozen { .. } => en.l.obj.frozen().map(|f| to_hex(&f.st.hash())),
        _ => None,
    }).collect();
    super::answered_kept(w, state, "option", now, &stands, alarms);
    hold_duties(w, node, pool, &all, now, alarms, unfinished, retry);
    let disputing = spending(state);
    // ---- 1: the other side's wrong option statements disputed.
    if watch {
        for en in &watched_all {
            let OptionObj::Statement { on, st, said } = &en.l.obj else { continue };
            if w.me.contains(&st.stater_key) && !guards_other(&w.me, w.funder, &on.x.a_key, &on.x.b_key, &st.stater_key) {
                continue;
            }
            let Some(tk) = PosWithdraw::read(said) else { continue };
            // (With a node, `landings` has confirmed it or said why not: decision 43.)
            let Some(landed) = en.l.f.daa else {
                if node.is_none() {
                    alarms.push(format!("an option statement on your position has no landing in its file ({}): give --node, or its DAA", en.path));
                }
                continue;
            };
            if !st.in_time(landed) || disputing.contains(&en.l.f.op) {
                continue;
            }
            let (pt, why) = match judged(w, on, st, &tk) {
                Ok(Some(v)) => v,
                Ok(None) => continue,
                // (Review IR26-1, joined to O1: a statement whose judging failed is never applied by the loop.)
                Err(x) if x.failed => {
                    super::failed_kept(&x, &en.path, st, to_hex(&st.hash()), wrong, alarms);
                    later(st, retry);
                    continue;
                }
                Err(x) => {
                    alarms.push(format!("{} on your option position ({}): {x}", kind_word(st.kind), en.path));
                    later(st, retry);
                    continue;
                }
            };
            println!("WRONG: {} of an option position by side {} of DAA {}: {why} (point {pt})", kind_word(st.kind), side_word(stater_of(st.kind, tk.side)), st.t0);
            let judged = format!("{why} (point {pt})");
            let key = to_hex(&st.hash());
            // (Decision 215: not disputed again where it stands again; decision 246: nothing else held back.)
            if let Some(why) = super::stands_again_said(st, pt, tk.rows.len()) {
                println!("{}: {why}", en.path);
                wrong.insert(key, (judged, format!("not disputed: {why}")));
                continue;
            }
            if let Some(x) = over_bond_max(w, pt, st.bond) {
                alarms.push(format!("not disputed: {x}: the lie takes the option position's margin unless somebody disputes it by DAA {}", st.dispute_by(landed as i64)));
                wrong.insert(key, (judged, format!("not disputed: {x}")));
                continue;
            }
            let by = st.dispute_by(landed as i64);
            if now >= by || landed as i64 >= by {
                alarms.push(format!("not disputed: the last time to dispute it, DAA {by}, is past: a dispute is dismissed"));
                wrong.insert(key, (judged, format!("not disputed: the last time to dispute it, DAA {by}, is past")));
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
            // (Decision 256 of docs/DESIGN-STAKE-CAP.md: a disputed statement a transaction waiting at the node spends is
            // left to it.)
            let late = q.late(landed);
            if keep && (late || lapse_from(q, landed as i64) <= now) {
                if let Some(who) = super::hold::waits_on(w, node, &en.l.f) {
                    println!("{}: {} is spent by {who} waiting at the node: looked at again once it lands or leaves", if late { "dismiss" } else { "lapse" }, en.path);
                    continue;
                }
            }
            if late {
                if keep {
                    if let Err(x) = lapse_or_dismiss(w, node, pool, en, on, q, said, landed, true) {
                        alarms.push(format!("the dismiss of {} was not sent: {x}", en.path));
                        unfinished.push(format!("the dismiss of {}", en.path));
                    }
                }
                continue;
            }
            // (Decision 260: lapsed in the round it may be.)
            if lapse_from(q, landed as i64) <= now {
                if keep {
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
            // (Review IR26-1, joined to O1: a statement whose judging failed has no verdict: none of its ends or rows is
            // answered by the loop, and a panic of the point's own verdict is caught.)
            if let Err(x) = verdict.as_ref() {
                if x.failed && !ours_stated && (q.point == 0 || q.point % 2 == 1) {
                    alarms.push(format!("a disputed option statement on your position ({}): {x}; its point {} is not answered by the loop, and lapses unanswered by DAA {}", en.path, q.point, landed as i64 + q.lapse_age()));
                    continue;
                }
            }
            let point = match super::unpanicked(|| exact(on, st, &tk, q.point)) {
                Ok(v) => v,
                Err(x) => {
                    alarms.push(format!("a disputed option statement on your position ({}): its point {} is not answered: {}", en.path, q.point, super::judging_failed(&x)));
                    continue;
                }
            };
            // (Decision 357 of docs/DESIGN-STAKE-CAP.md: whoever disputed it and whichever point it named, a wrong statement
            // is answered WRONG at the point it is wrong at, but where the point disputed is itself answered WRONG below.)
            if let Some(pt) = wrong_at.filter(|p| !ours_stated && *p != q.point) {
                let named_wrong = if priced(q.point) { (q.point / 2) as usize <= on.legs.len() && proved(w, on, st, &tk, (q.point / 2 - 1) as usize) == Ok(Some(false)) } else { point == Some(false) };
                if !named_wrong {
                    println!("a SHIELD: the point {} of a wrong option statement is disputed ({}): its wrong point {pt} is answered WRONG within that dispute (Z7)", q.point, if q.disputer == st.stater_key { "by its own stater" } else { "by another key" });
                    if let Err(x) = shield(w, node, pool, en, on, q, said, &tk, pt) {
                        alarms.push(format!("the shield of {} was not countered: {x}", en.path));
                        unfinished.push(format!("the shield of {}", en.path));
                        retry.extend(super::answer_retry(now, landed as i64 + kpf_protocol::thin::RIGHT_AGE));
                    }
                    continue;
                }
            }
            match point {
                // An end or a row: its verdict known here.
                Some(true) if allow(true) && !super::right_due(&en.path, q, landed as i64, now, retry) => {
                    if ours_stated {
                        let prices: Vec<_> = on.legs.iter().zip(&tk.rows).filter(|(l, _)| !l.ended(st.t0)).map(|(l, r)| (os::as_xleg(l), r.a, os::favours_up(on, l, &st.stater_key))).collect();
                        super::notes_ready(w, node, pool, &en.l.lib, st.t0, &en.path, on.x.t.g_bps, &prices);
                    }
                }
                Some(v) if allow(v) => {
                    if v && !ours_stated {
                        println!("a right point {} of the other side's option statement is disputed by {} ({}): answered RIGHT (item 9)", q.point, if q.disputer == st.stater_key { "its own key, which holds the position off" } else { "another key" }, en.path);
                    }
                    if let Err(x) = answer(w, node, pool, &en.l.lib, olive(&en.l, *q), on, said, &tk, q.point, false) {
                        alarms.push(format!("the answer of {} was not sent: {x}", en.path));
                        unfinished.push(format!("the answer of {}", en.path));
                    }
                }
                // (A right point of a statement the loop could not judge whole.)
                Some(true) if !ours_stated => {
                    if let Err(x) = &verdict {
                        alarms.push(format!("a disputed option statement on your position ({}): {x}", en.path));
                        later(st, retry);
                    }
                }
                Some(_) => {}
                // (An end or a row no verdict answers: its dispute lapses unanswered. Review IR24-1, joined to the
                // options.)
                None if !priced(q.point) => alarms.push(format!("a disputed option statement on your position ({}): its point {} is answered by neither verdict (its numbers fail the script, or no chain of the position opens the row): it lapses unanswered by DAA {}, both bonds back", en.path, q.point, landed as i64 + q.lapse_age())),
                // A price: the day note, or the committee's price note the loop holds or writes.
                None => {
                    let i = (q.point / 2) as usize;
                    let (Some(l), Some(row)) = (on.legs.get(i.wrapping_sub(1)), tk.rows.get(i.wrapping_sub(1))) else { continue };
                    let up = os::favours_up(on, l, &st.stater_key);
                    let by_day = l.ended(st.t0);
                    match proved(w, on, st, &tk, i - 1) {
                        Ok(Some(v)) if allow(v) => match price_answer(w, node, pool, en, on, q, said, &tk, q.point, &allow, Want { a: row.a, up, g_bps: on.x.t.g_bps, right: v }, &mut || super::right_due(&en.path, q, landed as i64, now, retry)) {
                            Ok(s) => println!("{s}"),
                            Err(x) => {
                                alarms.push(format!("the {} of {} (point {}) is disputed and not answered: {x}. Unanswered by DAA {} it lapses, both bonds back", if by_day { "day's price" } else { "price" }, en.path, q.point, landed as i64 + q.lapse_age()));
                                // (Decision 248: paced to the answer's deadline; a member's post wakes a round at once.)
                                retry.extend(super::answer_retry(now, landed as i64 + q.lapse_age()));
                            }
                        },
                        Ok(Some(_)) => {}
                        Ok(None) => println!("the {} of {} (point {}) is proved neither way by the {}: not answered; it lapses at DAA {}, both bonds back", if by_day { "day's price" } else { "price" }, en.path, q.point, if by_day { "day notes' bands" } else { "committee's band" }, landed as i64 + q.lapse_age()),
                        Err(why) => {
                            let would = (ours_stated && !ours_disputed) || (!ours_stated && wrong_at == Some(q.point)) || (!ours_stated && !ours_disputed && whole_right && q.disputer == st.stater_key);
                            if would {
                                alarms.push(format!("the {} of {} (point {}) is disputed and not answered: {why}. Unanswered by DAA {} it lapses, both bonds back", if by_day { "day's price" } else { "price" }, en.path, q.point, landed as i64 + q.lapse_age()));
                                // (Decision 248: paced to the answer's deadline; a member's post wakes a round at once.)
                                retry.extend(super::answer_retry(now, landed as i64 + q.lapse_age()));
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
        if now < st.applies_from(landed as i64) {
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

// ---------------------------------------------------------------- the hold

/// Decision 265 of docs/DESIGN-STAKE-CAP.md (decision 231: "options and tokens are not frozen by the tool yet"; their
/// scripts are the same, `KpfStmtHold` of the library of 91): the hold's jobs on the folder's option objects, as
/// `bwatch_hold`'s on the futures, of either form (183 bytes, or 249 with a side behind its reserve). Job freeze: a
/// statement that stands again on a position of the keys, the other side's, judged WRONG at the feed alone (decision
/// 254), frozen before its stater may apply it, F of its bond back to the funder, its legs' committees and markets marked
/// "lie seen". Jobs void and thaw: a frozen one voided beside a record of the folder (or of `--sync-dir`) of a leg's
/// committee and market whose window holds its time (an option leg's day at or after it), else thawed `W_MAX` after its
/// freeze; the option position written again as the statement binds it, or the statement again.
#[allow(clippy::too_many_arguments)]
fn hold_duties(w: &Watch, node: &mut N, pool: &mut Vec<KeyUtxo>, all: &[OEntry], now: i64, alarms: &mut Vec<String>, unfinished: &mut Vec<String>, retry: &mut Vec<u64>) {
    if w.jobs.contains(&"freeze") {
        for en in all.iter().filter(|en| watched(w, &en.l.obj)) {
            let OptionObj::Statement { on, st, said } = &en.l.obj else { continue };
            if !st.may_freeze() || w.me.contains(&st.stater_key) || super::loop_key(w, &st.stater_key) {
                continue;
            }
            let Some(tk) = PosWithdraw::read(said) else { continue };
            let Ok(Some((pt, why))) = super::feed_alone(st, || judged(w, on, st, &tk)) else { continue };
            if super::hold::disputable(w, st, pt, &tk) {
                continue;
            }
            let why = format!("{why} (point {pt}, of an option position)");
            let legs: Vec<([u8; 32], [u8; 32])> = on.legs.iter().map(|l| (l.committee, l.market)).collect();
            let freeze = |node: &mut N, s: &LibScript, landed: u64, coin: &KeyUtxo| -> R<()> {
                let (b, made) = crate::hold_cmds::option_freeze_built(&en.l, s, w.funder, st.bond, landed, payer(w, coin))?;
                send(w, node, "statement freeze", b, Some(Bound::Before(st.applies_from(landed as i64))), &en.l.lib, &[OMade::Obj(0, made), OMade::Script(1, "KpfStmtHold")]).map(|_| ())
            };
            super::hold::freeze_one(w, node, pool, &en.path, &en.l.f, en.l.lib, st, &why, &legs, on.x.t.g_bps, now, alarms, unfinished, retry, &freeze);
        }
    }
    let held: Vec<super::hold::Held> = all
        .iter()
        .filter(|en| matches!(en.l.obj, OptionObj::Frozen { .. }))
        .filter_map(|en| {
            Some(super::hold::Held {
                path: &en.path,
                f: &en.l.f,
                lib: en.l.lib,
                fr: en.l.obj.frozen()?,
                legs: match &en.l.obj {
                    OptionObj::Frozen { of, .. } => match of.as_ref() {
                        OptionObj::Statement { on, .. } => on.legs.iter().map(|l| (l.committee, l.market)).collect(),
                        _ => vec![],
                    },
                    _ => vec![],
                },
                record: Box::new(move |recs| crate::hold_cmds::option_record_for(&en.l.obj, recs).map(|(p, r, s)| (p.to_string(), r.clone(), s))),
                void: Box::new(move |node, s, rec, shown, landed, coin| {
                    let (b, made) = crate::hold_cmds::option_void_built(&en.l, s, rec, shown, landed, payer(w, coin))?;
                    send(w, node, "statement void-struck", b, None, &en.l.lib, &[OMade::Obj(0, made), OMade::Script(1, "KpfStmtHold")])
                }),
                thaw: Box::new(move |node, s, landed, coin| {
                    let (b, made) = crate::hold_cmds::option_thaw_built(&en.l, s, landed, payer(w, coin))?;
                    send(w, node, "statement thaw", b, None, &en.l.lib, &[OMade::Obj(0, made), OMade::Script(1, "KpfStmtHold")]).map(|_| ())
                }),
            })
        })
        .collect();
    super::hold::held_voids_and_thaws(w, node, pool, held, now, alarms, unfinished, retry);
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
    stated_shown(w, node, state, pool, en, p, s, on, deadline, title, None)
}

/// `stated` showing the writer's reserve (step O3b) where given: its file written again with the statement.
#[allow(clippy::too_many_arguments)]
fn stated_shown(w: &Watch, node: &mut N, state: &mut State, pool: &mut Vec<KeyUtxo>, en: &OEntry, p: &OptionBilateral, s: &os::Stated, on: OptionBilateral, deadline: i64, title: &str, shown: Option<&(OLive<kpf_protocol::reserve::Reserve>, [u8; 32])>) -> R<()> {
    let lib = en.l.lib;
    let coin = coin_for(w, pool, s.st.bond.saturating_add(DISPUTE_FEES))?;
    let name = crate::option_cmds::state_script(p, s);
    let script = script(w, &lib, name, node)?;
    let b = ob::option_state_shown(&lib, &olive(&en.l, p.clone()), &script, &s.st, &s.tk.said(), shown.map(|(r, _)| r), payer(w, &coin)).map_err(e)?;
    let mut made = vec![OMade::Obj(0, OptionObj::Statement { on, st: s.st, said: s.tk.said() }), OMade::Script(1, name)];
    if let Some((r, seed)) = shown {
        made.push(OMade::Either(2, kpf_protocol::either::EitherObj::Reserve { r: r.s, seed: *seed }, None));
    }
    let sg = send(w, node, title, b, Some(Bound::Land(deadline)), &lib, &made)?;
    kept_statement(w, node, state, &sg, &lib, &s.st, en, &coin, deadline);
    Ok(())
}

/// The writer's reserve `sid` of a position of the cell b (step O3b) as the loop's folder keeps it: the first file of a
/// reserve of that id that loads (its output unspent where a node is read). `None`: none in the folder.
fn writer_reserve(w: &Watch, node: &mut N, sid: &[u8; 32]) -> Option<(OLive<kpf_protocol::reserve::Reserve>, [u8; 32])> {
    let rd = std::fs::read_dir(&w.dir).ok()?;
    let want = to_hex(sid);
    for f in rd.flatten().map(|x| x.path()).filter(|x| x.extension().and_then(|e| e.to_str()) == Some("json")) {
        let Ok(v) = crate::files::read_json(&f.display().to_string()) else { continue };
        if v.get("either").and_then(Value::as_str) != Some("reserve") || v.get("sid").and_then(Value::as_str) != Some(want.as_str()) {
            continue;
        }
        if let Ok((g, r, seed)) = crate::either_cmds::reserve_at(&f.display().to_string(), node, w.net) {
            return Some((OLive { daa: g.f.daa.unwrap_or(0), ..g.live(r) }, seed));
        }
    }
    None
}

// ---------------------------------------------------------------- the exit's tickets (decision 282 of docs/DESIGN-SPLIT.md)

/// What duty 9 did of the tickets on option positions of both margins (`bwatch::exits`).
#[derive(Default)]
pub(super) struct TicketExits {
    /// The tickets that fit an option position, or the position a standing or disputed option statement binds: not dead.
    pub(super) live: HashSet<String>,
    /// The tickets executed this round.
    pub(super) spent: Vec<String>,
    /// The tickets wanted: of each side of the loop's keys, a futures leg of a market and direction with none, at the
    /// folder's levels; the renewal's name, whether the leg had one, and the position's file.
    pub(super) wanted: Vec<(kpf_protocol::exit::ExitNote, i64, String, String)>,
    /// The renewal names of the legs a ticket stands on.
    pub(super) stand: Vec<String>,
    pub(super) failed: Vec<String>,
}

/// The bonds the loop stakes on option statements through other keys' tickets, not yet applied (as `staked_on_exits`).
pub(super) fn staked_on_exits(w: &Watch) -> i64 {
    folder(w).0.iter().filter_map(|en| match &en.l.obj {
        OptionObj::Statement { on, st, .. } => Some((on, st)),
        OptionObj::Pointed { on, q, .. } => Some((on, &q.st)),
        _ => None,
    }).filter(|(on, st)| super::loop_key(w, &st.stater_key) && on.key_of(SIDE_A) != Some(st.stater_key) && on.key_of(SIDE_B) != Some(st.stater_key)).map(|(_, st)| st.bond).sum()
}

/// Duty 9 on the option positions of both margins: `tickets` are the folder's exit notes, by path. Each that fits one and
/// whose trigger holds is executed through it: its leg out, a part of it, or the close of a position of one leg. Every
/// leg is stated at its market's reading of one grid time, the ticket's market at the ticket's line where the reading is
/// within the spread of it, and an option that ended at its day note's price. Another key's within `budget` KAS of bonds,
/// by a key of no side; the loop's own by a key of no side, else by the funder's though a side's: no other statement
/// takes one leg out of such a position. Then the legs of the loop's keys with no ticket, at the folder's levels.
#[allow(clippy::too_many_arguments)]
pub(super) fn ticket_exits(w: &Watch, tickets: &[(String, kpf_protocol::exit::ExitNote)], levels: &[crate::exit_cmds::Levels], base: &[&str], bonds: &mut i64, budget: i64, now: i64) -> TicketExits {
    use crate::exit_cmds as xc;
    let mut r = TicketExits::default();
    let (all, _) = folder(w);
    let mine = |k: &[u8; 32]| w.me.contains(k) && w.keys.has(k);
    let positions: Vec<(&OEntry, &OptionBilateral)> = all.iter().filter_map(|en| if let OptionObj::Position(p) = &en.l.obj { (!p.behind()).then_some((en, p)) } else { None }).collect();
    let bound: Vec<&OptionBilateral> = all.iter().filter_map(|en| match &en.l.obj { OptionObj::Statement { on, .. } | OptionObj::Pointed { on, .. } => Some(on), _ => None }).collect();
    let mut closing: Vec<String> = vec![];
    for (path, t) in tickets {
        if bound.iter().any(|p| t.on_option(p).is_some()) {
            r.live.insert(path.clone());
        }
        for (en, p) in &positions {
            let Some(n) = t.on_option(p) else { continue };
            r.live.insert(path.clone());
            if closing.contains(&en.path) || r.spent.contains(path) || w.rt.spent.borrow().contains(&en.l.f.op) {
                continue;
            }
            let k = n.k as usize - 1;
            let legs: Vec<XLeg> = p.legs.iter().map(os::as_xleg).collect();
            let (t0, mut read) = match super::readings_at(w, &legs, n.k as usize) {
                Ok(Some(x)) => x,
                Ok(None) => continue,
                Err(why) => {
                    println!("exits: the ticket {path} waits: {why}");
                    continue;
                }
            };
            if now - t0 > p.x.t.late_daa || t0 < p.x.time_of(n.side).unwrap_or(0) {
                continue;
            }
            // (An option that ended is stated at its day note's price.)
            let mut without = None;
            for (l, a) in p.legs.iter().zip(read.iter_mut()).filter(|(l, _)| l.is_option() && l.ended(t0)) {
                match day_notes(w, l).first() {
                    Some((_, note)) => *a = note.s.price,
                    None => without = Some(l.day),
                }
            }
            let g = p.x.t.g_bps;
            let room = super::spread_known(w, &legs[k], g).0 - super::band_width_bps(w, &legs[k], t0);
            let Some(at) = xc::executed_at(&n, read[k], t0, g, room) else { continue };
            if let Some(day) = without {
                println!("exits: the ticket {path} on {} waits: no day note of DAA {day} is in the folder, at whose price its ended option is stated", en.path);
                continue;
            }
            let ended = |l: &Leg| l.is_option() && l.ended(t0);
            let prices: Vec<i64> = p.legs.iter().zip(&read).map(|(l, a)| if l.market == p.legs[k].market && ended(l) == ended(&p.legs[k]) { at } else { *a }).collect();
            let side_key = p.key_of(SIDE_A) == Some(w.funder) || p.key_of(SIDE_B) == Some(w.funder);
            let (by, file) = match (&w.executor, side_key) {
                (_, false) => (w.funder, None),
                (Some((key, f)), true) => (*key, Some(f.clone())),
                (None, true) if mine(&n.key) => (w.funder, None),
                (None, true) => {
                    println!("exits: another key's ticket {path} is past its level: not executed by the funder, a side's key of {}, and the loop has no key of its own (review IR22-3)", en.path);
                    continue;
                }
            };
            let s = match super::unpanicked(|| p.by_ticket(n.side, &prices, t0, en.l.f.amount as i64, by, &n)) {
                Ok(Ok(s)) => s,
                Ok(Err(why)) => {
                    println!("exits: the ticket {path} on {} is past its level and is not executed: {why}", en.path);
                    continue;
                }
                Err(x) => {
                    r.failed.push(format!("the ticket {path} on {}: {x}", en.path));
                    continue;
                }
            };
            if !mine(&n.key) && *bonds + s.st.bond > budget {
                println!("exits: another key's ticket {path} is past its level: not executed this round, its bond {} KAS beyond what is left of --exit-bonds {} KAS", fmt_kas(s.st.bond as i128), fmt_kas(budget as i128));
                continue;
            }
            if !mine(&n.key) && !super::registry_known(w, &super::folder(w).0, &en.l.lib, &en.l.f.covenant_id, path) {
                continue;
            }
            println!("exits: {} ticket {path} of side {} of the option position {} is past its level or its time (grid time {t0}): executed at {} KAS on leg {}", if mine(&n.key) { "your" } else { "another key's" }, side_word(n.side), en.path, fmt_kas(at as i128), n.k);
            let script = super::script_file(w, "KpfBiStateOption");
            match xc::execute_other(&w.a.with_only(base), path, &en.path, &prices, t0, script, file.as_deref()) {
                Ok(()) => {
                    if !mine(&n.key) {
                        *bonds += s.st.bond;
                    }
                    closing.push(en.path.clone());
                    r.spent.push(path.clone());
                    if file.is_some() {
                        w.rt.executed.set(w.rt.executed.get().max(t0 + p.x.t.late_daa + 4 * p.x.dispute_period));
                    }
                }
                Err(x) => r.failed.push(format!("the ticket {path} on {} was not executed: {x}", en.path)),
            }
        }
    }
    for (en, p) in positions.iter().filter(|(en, _)| !closing.contains(&en.path) && !w.rt.spent.borrow().contains(&en.l.f.op)) {
        for side in [SIDE_A, SIDE_B] {
            let Some(key) = p.key_of(side).filter(|k| mine(k)) else { continue };
            let mut seen: Vec<Vec<u8>> = vec![];
            for (i, l) in p.legs.iter().enumerate().filter(|(_, l)| !l.is_option()) {
                let b = l.bytes();
                let id = [&b[..84], &b[93..102]].concat();
                if seen.contains(&id) {
                    continue;
                }
                seen.push(id.clone());
                let name = super::renewal_id(&p.x, side, &key, Some(&id));
                let on_it = |t: &kpf_protocol::exit::ExitNote| t.side == side && t.on_option(p).is_some_and(|n| { let b = p.legs[n.k as usize - 1].bytes(); [&b[..84], &b[93..102]].concat() == id });
                if tickets.iter().any(|(path, t)| !r.spent.contains(path) && on_it(t)) {
                    r.stand.push(name);
                    continue;
                }
                let long = (l.dir == kpf_protocol::state::LONG) == (side == SIDE_A);
                let Some(lv) = levels.iter().find(|x| x.market == l.market && x.long == long) else { continue };
                let (lo, hi) = kpf_protocol::exit::levels(long, (lv.stop > 0).then_some(lv.stop), (lv.take > 0).then_some(lv.take));
                let (klo, khi) = if long { (lv.stop_keep, lv.take_keep) } else { (lv.take_keep, lv.stop_keep) };
                let kept = |lv: i64, keep: i64| if keep < l.size { (lv, if lv > 0 { keep } else { 0 }) } else { (0, 0) };
                let ((lo, keep_lo), (hi, keep_hi)) = (kept(lo, klo), kept(hi, khi));
                let k = i as i64 + 1;
                if lo == 0 && hi == 0 {
                    continue;
                }
                let Ok(hu) = kpf_protocol::exit::ticket_h_option(p, side, k, keep_lo, keep_hi) else { continue };
                let n = kpf_protocol::exit::ExitNote { hu, key, side, lo, hi, after: 0, expiry: 0, fee: lv.fee.min(kpf_protocol::exit::fee_cap(p.bond_of(side))), k, keep_lo, keep_hi };
                if n.check(lv.coins).is_err() {
                    r.failed.push(format!("the folder's levels of side {} of {} make no ticket", side_word(side), en.path));
                    continue;
                }
                xc::ticket_known(&n);
                r.wanted.push((n, lv.coins, name, en.path.clone()));
            }
        }
    }
    r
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
        // (Step O2, decision 59: a position that holds a futures leg beside its options is not closed at their day: the
        // futures leg goes on. Its ended options are settled at their day note's price by a withdrawal of no amount.)
        if p.legs.iter().any(|l| !l.is_option()) {
            settle(w, node, state, pool, en, p, mine, d, now, alarms, unfinished, retry);
            continue;
        }
        let mut prices = vec![];
        let mut missing: Option<String> = None;
        for l in &p.legs {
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
        // (Step O3b: the close of a position whose writer is behind its reserve shows that reserve where the folder
        // keeps its file: its note asks it the holder's gain, which the bond counts as far as it holds.)
        let shown = if p.writer_behind() { writer_reserve(w, node, &p.sid_b) } else { None };
        let closed = if p.writer_behind() { p.key_of(mine).ok_or_else(|| kpf_protocol::Error::Invalid("a side".into())).and_then(|k| kpf_protocol::option_behind::close_by(p, mine, prices[0], t0, en.l.f.amount as i64, k, shown.as_ref().map(|(r, _)| &r.s))) } else { p.close(mine, &prices, t0, en.l.f.amount as i64) };
        let s = match closed {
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
        let whose = if p.writer_behind() { "writer's" } else { "holder's" };
        let pays: Vec<String> = s.st.outs.list().iter().map(|o| if o.key { format!("{} KAS to {}", fmt_kas(o.value as i128), p2pk_address(&o.to, w.net)) } else { format!("{} KAS in a note to the {whose} reserve", fmt_kas(o.value as i128)) }).collect();
        println!("close at the day: the option position {} by side {} at DAA {t0}, its options at their day note's price {} KAS: {}", en.path, side_word(mine), fmt_kas(prices[0] as i128), pays.join(", "));
        let on = p.bound_by(KIND_CLOSE, mine, t0, &key);
        if let Err(x) = stated_shown(w, node, state, pool, en, p, &s, on, t0 + p.x.t.late_daa, "position close (the loop's, at the day)", shown.as_ref()) {
            alarms.push(format!("the close at the day of {} was not sent: {x}", en.path));
            unfinished.push(format!("the close at the day of {}", en.path));
        }
    }
}


/// Decision 59 (8.1, 5; step O2): a position of options that holds a futures leg, at or after the day `d` of its last
/// option, by the side's own key. Where an ended option was entered again at its day (its line `ENTERED`, decision 216 of
/// docs/DESIGN-STAKE-CAP.md) at its day note's price, it is dropped (`dropped`). Else
/// a withdrawal of no amount at the newest grid reading of the market (moved against the side, as the loop's own
/// withdrawals): every ended option at its day note's price, so that its payoff moves between the margins and it adds
/// nothing after; the futures legs entered again at the reading. Where the side's own withdrawal would be answered wrong
/// (below its line), said.
#[allow(clippy::too_many_arguments)]
fn settle(w: &Watch, node: &mut N, state: &mut State, pool: &mut Vec<KeyUtxo>, en: &OEntry, p: &OptionBilateral, mine: i64, d: i64, now: i64, alarms: &mut Vec<String>, unfinished: &mut Vec<String>, retry: &mut Vec<u64>) {
    let mut notes = vec![];
    for l in p.legs.iter().filter(|l| l.is_option()) {
        match day_notes(w, l).first() {
            Some((_, n)) => notes.push((l.day, n.s.price)),
            None => {
                let line = format!("the ended options of {} are not settled at their day DAA {d}: {}", en.path, no_note_said(l));
                if now > d + NOTE_LATE {
                    alarms.push(line);
                } else {
                    println!("{line}");
                }
                retry.push((next_grid(now) + 1) as u64);
                return;
            }
        }
    }
    let price_of = |l: &Leg| notes.iter().find(|(day, _)| *day == l.day).map(|(_, x)| *x).unwrap_or(0);
    if let Some(k) = p.legs.iter().position(|l| l.is_option() && l.line == kpf_protocol::options::ENTERED && l.entry == price_of(l)) {
        // (Settled: the option leaves the position, `KpfBiMergeOption.drop` beside its day note.)
        if let Err(x) = dropped(w, node, state, pool, en, p, k, now, retry) {
            alarms.push(format!("the ended option {} of {} was not dropped: {x}", k + 1, en.path));
            unfinished.push(format!("the drop of an ended option of {}", en.path));
        }
        return;
    }
    let Some(first) = p.legs.iter().find(|l| !l.is_option()).copied() else { return };
    let (t0, px) = match reading_for(w, p, &first, mine, now) {
        Ok(v) => v,
        Err((why, at)) => {
            if let Some(at) = at {
                retry.push(at as u64);
            }
            println!("the ended options of {} are not settled this round: {why}", en.path);
            return;
        }
    };
    let prices: Vec<i64> = p.legs.iter().map(|l| if l.is_option() && l.ended(t0) { price_of(l) } else { px }).collect();
    let s = match p.take(mine, 0, &prices, t0, en.l.f.amount as i64, (0, 0), None) {
        Ok(s) => s,
        Err(x) => {
            alarms.push(format!("the ended options of {} are not settled by side {}'s withdrawal of no amount: {x}", en.path, side_word(mine)));
            return;
        }
    };
    if s.st.bond > w.bond_max.get() {
        alarms.push(format!("the ended options of {} are not settled: the bond is {} KAS, above --bond-max", en.path, fmt_kas(s.st.bond as i128)));
        return;
    }
    let key = p.key_of(mine).expect("a side");
    println!("settled at the day: the ended options of {} at their day note's price, by side {}'s withdrawal of no amount at DAA {t0}, the futures at {} KAS; the position goes on (docs/DESIGN-OPTIONS.md, decision 59)", en.path, side_word(mine), fmt_kas(px as i128));
    let on = p.bound_by(KIND_WITHDRAW, mine, t0, &key);
    if let Err(x) = stated(w, node, state, pool, en, p, &s, on, t0 + p.x.t.late_daa, "position withdraw (the loop's, settling ended options)") {
        alarms.push(format!("the settlement at the day of {} was not sent: {x}", en.path));
        unfinished.push(format!("the settlement at the day of {}", en.path));
    }
}

/// Decision 59: the settled option at leg `k` (from 0) of `p` dropped beside the day note of its day in the folder, on
/// a coin of the funder. Sent and not waited for, as an addition.
#[allow(clippy::too_many_arguments)]
fn dropped(w: &Watch, node: &mut N, state: &mut State, pool: &mut Vec<KeyUtxo>, en: &OEntry, p: &OptionBilateral, k: usize, now: i64, retry: &mut Vec<u64>) -> R<()> {
    let l = p.legs[k];
    let (path, note) = day_notes(w, &l).into_iter().find(|(_, n)| n.s.price == l.entry).ok_or("no day note of the leg's price in the folder")?;
    // (Decision 69: the note where it stands now, which another drop or an answer may have spent and written again since
    // the folder's file was written; one a waiting transaction spends is read once that lands, never by two at once.)
    let note = match node.as_mut() {
        None => note,
        Some(n) => match crate::ccmds::day_note_free(n, &note.s, w.net)? {
            crate::ccmds::NoteAt::Free(x) => {
                if x.op != note.op {
                    println!("the day note {path} names {}:{}, spent and written again since: the drop reads it where it stands now, {}:{} (docs/DESIGN-OPTIONS.md decision 69)", note.op.transaction_id, note.op.index, x.op.transaction_id, x.op.index);
                }
                x
            }
            crate::ccmds::NoteAt::Busy(x) => {
                println!("the ended option {} of {} is not dropped this round: its day note at {}:{} is spent by a transaction waiting at the node (another drop, or an answer that reads it); the drop reads the note written again once that lands (docs/DESIGN-OPTIONS.md decision 69)", k + 1, en.path, x.op.transaction_id, x.op.index);
                retry.push((now + RETRY_DAA) as u64);
                return Ok(());
            }
            crate::ccmds::NoteAt::None => return Err(format!("the day note {path} stands at no output under its committee's id at the node")),
        },
    };
    let _ = coin_of(w, pool);
    let need = DISPUTE_FEES.saturating_add(COIN_SLACK);
    let coin = {
        let spent = w.rt.spent.borrow();
        pool.iter().filter(|c| !spent.contains(&c.outpoint) && c.amount as i64 >= need).min_by_key(|c| c.amount).cloned()
    }
    .ok_or_else(|| format!("no coin of the funder holds {} KAS", fmt_kas(need as i128)))?;
    let lib = en.l.lib;
    let s = script(w, &lib, "KpfBiMergeOptionDrop", node)?;
    let (b, next) = ob::option_drop_tx(&lib, &olive(&en.l, p.clone()), &s, k + 1, &note, payer(w, &coin)).map_err(e)?;
    println!("dropped: the ended option {} of {} (entered again at its day note's price {} KAS) leaves it, {} leg(s) left (docs/DESIGN-OPTIONS.md, decision 59)", k + 1, en.path, fmt_kas(l.entry as i128), next.legs.len());
    let sg = send(w, node, "position drop (the loop's, an ended option)", b, None, &lib, &[OMade::Obj(0, OptionObj::Position(next.clone())), OMade::Script(2, "KpfBiMergeOption")])?;
    kept_send(w, node, state, &sg, &lib, &next.hash(), en, &coin, now + p.x.t.late_daa * 6);
    if send_args(w).has("submit") && node.is_some() {
        note_again(&sg.tx, &note.s, &w.dir, w.net)?;
    }
    Ok(())
}

// ---------------------------------------------------------------- before the day (8.1, 1; job keep)

/// The least surplus the loop withdraws of a writer's margin (`--withdraw-surplus`, decision 36): 1 KAS, about fifty
/// times what a withdrawal and its apply pay (0.0175 KAS), so that the loop does not pay a fee at every move of the price.
const SURPLUS_LEAST: i64 = 100_000_000;
/// How long before D - T the loop looks at a held option's credit that lapses there (decision 38): T again, so that the
/// coins land with a statement's life to spare.
fn add_lead(p: &OptionBilateral) -> i64 {
    p.position().t.life()
}

/// The grid time and price of the loop's own withdrawal on `p` (decision 33's room, as the close at the day takes it):
/// the newest grid reading of the leg's market, where it leaves `CLOSE_ROOM` DAA or more of the max delay and is no
/// earlier than the side's own time, moved against the side's key by the most spread a citation carries (E5: so that
/// the other side's loop judges it right). `Err`: why not now, and the DAA to look again.
fn reading_for(w: &Watch, p: &OptionBilateral, first: &Leg, mine: i64, now: i64) -> Result<(i64, i64), (String, Option<i64>)> {
    let Some((t0, x, _)) = newest(w, &first.market) else {
        return Err((format!("the market {} has no grid reading in the loop's feed (--feed-log MARKET=FILE)", &to_hex(&first.market)[..16]), None));
    };
    let own = p.x.time_of(mine).unwrap_or(0);
    if t0 < own {
        return Err((format!("its newest reading, of DAA {t0}, is before side {}'s own time, DAA {own}", side_word(mine)), Some(own + FEED_LAG as i64)));
    }
    if t0 + p.x.t.late_daa - now < CLOSE_ROOM {
        return Err((format!("its newest reading, of DAA {t0}, leaves less than {CLOSE_ROOM} DAA of the max delay"), Some(next_grid(now) + FEED_LAG as i64)));
    }
    let key = p.key_of(mine).ok_or((String::from("a side"), None))?;
    Ok((t0, shade_up(x, os::favours_up(p, first, &key), &os::as_xleg(first), p.x.t.g_bps)))
}

/// Decision 37 (8.1, 1; 2.6): where the watched side holds an unended option of `p` more than T before its day, stands
/// below its line at the line's rate on the line its leg says and not at the liquidation's (the end reads R of the line
/// as it stands, so a side already below that is not let write another: it is said), and the other line asks less
/// there: that option's leg and the line to write (0 worthless, 1 exercised), with R on each at the line's rate.
/// `Err`: the side is below its line at the liquidation's rate, where the other line would ask less.
fn line_due(p: &OptionBilateral, mine: i64, prices: &[i64], t0: i64) -> Result<Option<(usize, i64, i64, i64)>, String> {
    let m = p.position();
    let rate = m.t.line_rate();
    let life = m.t.life();
    let due = m.due(mine, prices);
    let Ok(r_now) = m.line(mine, prices, t0, rate) else { return Ok(None) };
    if due >= r_now {
        return Ok(None);
    }
    let below = m.line(mine, prices, t0, m.t.liq_rate()).is_ok_and(|r| due < r);
    for (k, l) in p.legs.iter().enumerate().filter(|(_, l)| l.is_option() && l.holder() == mine && !l.ended(t0) && t0 + life < l.day) {
        let other = if l.line == kpf_protocol::options::EXERCISED { kpf_protocol::options::WORTHLESS } else { kpf_protocol::options::EXERCISED };
        let mut q = p.clone();
        q.legs[k] = l.on_line(other);
        let Ok(r_other) = q.position().line(mine, prices, t0, rate) else { continue };
        if r_other < r_now {
            if below {
                return Err(format!("its due {} KAS is below its line at the liquidation's rate on the line its leg says, where the other line would ask {} KAS: the end reads R of the line as it stands, so the line is not written now (the side is liquidated unless coins come in or the price comes back)", fmt_kas(due as i128), fmt_kas(r_other as i128)));
            }
            return Ok(Some((k, other, r_now, r_other)));
        }
    }
    Ok(None)
}

/// Decision 38 (8.1, 1; review R1, L6): where the watched side holds an unended option on the exercised line whose
/// credit lapses at D - T (`options::counted_line`) within `add_lead` of `now`, and its due at `prices` would stand below
/// its line at the line's rate counted at D - T: that day, what to add (the shortfall, a note's least at the least), the
/// line counted at D - T and the due.
fn coins_due(p: &OptionBilateral, mine: i64, prices: &[i64], now: i64) -> Option<(i64, i64, i64, i64)> {
    let m = p.position();
    let life = m.t.life();
    let lead = add_lead(p);
    let d = p.legs.iter().filter(|l| l.is_option() && l.holder() == mine && l.line == kpf_protocol::options::EXERCISED && !l.ended(now) && now + life < l.day && now + life + lead >= l.day).map(|l| l.day).min()?;
    let due = m.due(mine, prices);
    let at = m.line(mine, prices, d - life, m.t.line_rate()).ok()?;
    (due < at).then(|| (d, (at - due).max(kpf_protocol::reserve::NOTE_MIN), at, due))
}

/// Job keep on the watched option positions before their day (8.1, 1), each by the side's own key, in this order and
/// one a position a round: coins added before D - T where a held option's credit lapses there and would leave the side
/// below its line (decision 38); the holder's line set by a withdrawal of no amount where the other line asks less and
/// the side stands below its line (decision 37); with `--withdraw-surplus`, a writer's margin above its floor withdrawn
/// (decision 36). A statement is sent and not waited for, as the loop's liquidation; an addition too.
#[allow(clippy::too_many_arguments)]
pub(super) fn keeps(w: &Watch, node: &mut N, state: &mut State, pool: &mut Vec<KeyUtxo>, now: i64, alarms: &mut Vec<String>, unfinished: &mut Vec<String>, retry: &mut Vec<u64>) {
    let (all, _) = folder(w);
    let busy = spending(state);
    for en in all.iter().filter(|en| watched(w, &en.l.obj)) {
        let OptionObj::Position(p) = &en.l.obj else { continue };
        let Some(mine) = own_side(w, p) else { continue };
        let Some(first) = p.legs.first().copied() else { continue };
        if busy.contains(&en.l.f.op) || p.legs.iter().any(|l| l.market != first.market || l.committee != first.committee) || !p.legs.iter().any(|l| l.is_option() && !l.ended(now)) {
            continue;
        }
        let held = en.l.f.amount as i64;
        // (Step O3b: the holder in the position marks its gain out of the writer's reserve near the option's floor.)
        if p.writer_behind() && mine == SIDE_A {
            mark_written_duty(w, node, state, pool, en, p, &first, held, now, alarms, unfinished, retry);
            continue;
        }
        // (Step O3a: a holder behind its reserve is never measured, adds no coins and writes no line.)
        let holds = !p.behind() && p.legs.iter().any(|l| l.is_option() && l.holder() == mine && !l.ended(now));
        let writes = p.legs.iter().any(|l| l.is_option() && l.holder() != mine && !l.ended(now));
        // ---- coins before D - T (decision 38), at the newest reading moved against the side.
        if holds {
            if let Some((_, x, _)) = newest(w, &first.market) {
                let key = p.key_of(mine).expect("a side");
                let px = shade_up(x, os::favours_up(p, &first, &key), &os::as_xleg(&first), p.x.t.g_bps);
                if let Some((d, amount, at, due)) = coins_due(p, mine, &vec![px; p.legs.len()], now) {
                    let life = p.position().t.life();
                    println!("coins before the day: side {} of {} holds an option on the exercised line whose credit lapses at DAA {} (its day {d} less T, {life} DAA: a held option counts on the worthless line then); at {} KAS its due {} KAS would stand below its line {} KAS at the line's rate: {} KAS added to its margin (docs/DESIGN-OPTIONS.md 2.6, 5; review R1, L6)", side_word(mine), en.path, d - life, fmt_kas(px as i128), fmt_kas(due as i128), fmt_kas(at as i128), fmt_kas(amount as i128));
                    if let Err(x) = coins_added(w, node, state, pool, en, p, mine, amount, d - life) {
                        alarms.push(format!("the coins before the day of {} were not added: {x}; by hand `position deposit` is refused of an option position in O1: close or sell the side before DAA {}", en.path, d - life));
                        unfinished.push(format!("the coins before the day of {}", en.path));
                    }
                    continue;
                }
            }
        }
        let want_line = holds;
        // (Step O3b: the writer behind its reserve takes nothing out of the position, decision 98: its reserve's owner
        // withdraws from the reserve. Not looked at, so that no round says it again.)
        let want_surplus = writes && !p.writer_behind() && w.a.has("withdraw-surplus");
        if !want_line && !want_surplus {
            continue;
        }
        let (t0, px) = match reading_for(w, p, &first, mine, now) {
            Ok(v) => v,
            Err((why, at)) => {
                if let Some(at) = at {
                    retry.push(at as u64);
                }
                if want_surplus {
                    println!("the writer's surplus of {} is not looked at this round: {why}", en.path);
                }
                continue;
            }
        };
        let prices = vec![px; p.legs.len()];
        let key = p.key_of(mine).expect("a side");
        // ---- the holder's line (decision 37).
        if want_line {
            let due = match line_due(p, mine, &prices, t0) {
                Ok(v) => v,
                Err(x) => {
                    alarms.push(format!("the holder's line of {}: {x}", en.path));
                    None
                }
            };
            if let Some((k, line, r_now, r_other)) = due {
                let word = |l: i64| if l == kpf_protocol::options::EXERCISED { "exercised" } else { "worthless" };
                println!("the holder's line: side {} of {} stands below its line at {} KAS (grid time {t0}): R {} KAS on the {} line its leg {} says, {} KAS on the {}: the line written {} by a withdrawal of no amount (docs/DESIGN-OPTIONS.md 2.6)", side_word(mine), en.path, fmt_kas(px as i128), fmt_kas(r_now as i128), word(p.legs[k].line), k + 1, fmt_kas(r_other as i128), word(line), word(line));
                match p.take(mine, 0, &prices, t0, held, (0, 0), Some(line)) {
                    Ok(s) if s.st.bond > w.bond_max.get() => alarms.push(format!("the holder's line of {} is not written: its bond is {} KAS, above --bond-max", en.path, fmt_kas(s.st.bond as i128))),
                    Ok(s) => {
                        let on = p.bound_by(KIND_WITHDRAW, mine, t0, &key);
                        if let Err(x) = stated(w, node, state, pool, en, p, &s, on, t0 + p.x.t.late_daa, "position withdraw (the loop's, the holder's line)") {
                            alarms.push(format!("the holder's line of {} was not written: {x}", en.path));
                            unfinished.push(format!("the holder's line of {}", en.path));
                        }
                    }
                    Err(x) => alarms.push(format!("the holder's line of {} is not written: the tool refuses it ({x})", en.path)),
                }
                continue;
            }
        }
        // ---- the writer's surplus (decision 36).
        if want_surplus {
            let amount = p.take_max(mine, &prices, t0);
            if amount < SURPLUS_LEAST {
                continue;
            }
            match p.take(mine, amount, &prices, t0, held, (0, 0), None) {
                Ok(s) if s.st.bond > w.bond_max.get() => alarms.push(format!("the writer's surplus of {} is not withdrawn: its bond is {} KAS, above --bond-max", en.path, fmt_kas(s.st.bond as i128))),
                Ok(s) => {
                    println!("the writer's surplus: side {} of {} withdraws {} KAS at {} KAS (grid time {t0}), all above its floor (the greatest of R at the line's rate, what it wrote at the maintenance and the ask; --withdraw-surplus)", side_word(mine), en.path, fmt_kas(amount as i128), fmt_kas(px as i128));
                    let on = p.bound_by(KIND_WITHDRAW, mine, t0, &key);
                    if let Err(x) = stated(w, node, state, pool, en, p, &s, on, t0 + p.x.t.late_daa, "position withdraw (the loop's, the writer's surplus)") {
                        alarms.push(format!("the writer's surplus of {} was not withdrawn: {x}", en.path));
                        unfinished.push(format!("the writer's surplus of {}", en.path));
                    }
                }
                Err(x) => println!("the writer's surplus of {} is not withdrawn: the tool refuses it ({x})", en.path),
            }
        }
    }
}

/// Step O3b (8.1, 6; decision 105), job keep, the holder's own key: on a position whose writer is behind its reserve, the
/// holder marks its gain out of that reserve where it reaches half the option's floor in it (what a close is paid at
/// once, called or not: `option_behind::written_floor_out` at the leg's entry) and a mark's least, at the newest grid
/// reading moved against it: a mark of no amount, the reserve shown where the folder keeps its file (its statement asks
/// it there where the gain is above the bond's other parts). Sent and not waited for; applied with the reserve after its
/// dispute period (`apply_mark_written`).
///
/// Decision 125 (live run 55: 84 marks stated in 90 minutes, 75 given back, each a statement and an apply paid): a mark
/// is stated only where the writer's reserve, as the folder's file of it stands at the node, pays it
/// (`option_behind::mark_written_applied`, the apply's own test, run on the statement before it is sent). Where it
/// would give it back, nothing is sent and the loop says so once, a plain line, again only where the position or the
/// reserve changed; each round tests it again at the newest reading, so a deposit into the reserve, its other rows
/// leaving or a price at which the mark is smaller states it. With no file of the reserve the loop cannot test it: a
/// mark stated so and given back (the position back at the leg's entry it was stated from) is not stated again until
/// its gain is half the option's floor above the one given back, or the folder holds the reserve's file. Decision 126:
/// where that reserve is called, the writer's side is closed instead (`called_close`).
#[allow(clippy::too_many_arguments)]
fn mark_written_duty(w: &Watch, node: &mut N, state: &mut State, pool: &mut Vec<KeyUtxo>, en: &OEntry, p: &OptionBilateral, first: &Leg, held: i64, now: i64, alarms: &mut Vec<String>, unfinished: &mut Vec<String>, retry: &mut Vec<u64>) {
    let (t0, px) = match reading_for(w, p, first, SIDE_A, now) {
        Ok(v) => v,
        Err((_, at)) => {
            if let Some(at) = at {
                retry.push(at as u64);
            }
            return;
        }
    };
    let shown = writer_reserve(w, node, &p.sid_b);
    if let Some(sh) = shown.as_ref().filter(|(r, _)| r.s.called != 0) {
        return called_close(w, node, state, pool, en, p, held, t0, px, sh, alarms, unfinished);
    }
    let gain = p.trace(&[px], t0, 0, (0, 0), None).first().map(|r| r.gain).unwrap_or(0);
    let floor = kpf_protocol::option_behind::written_floor_out(&p.x.t, first, first.entry).unwrap_or(i64::MAX);
    if gain < (floor / 2).max(kpf_protocol::either::SETTLE_LEAST) {
        return;
    }
    let pid = position_id(&p.x);
    // (Said once: a line of `what`, again only where `what` changed.)
    let held_once = |what: String| -> bool {
        let mut m = w.rt.marks_held.borrow_mut();
        if m.get(&pid) == Some(&what) {
            return false;
        }
        m.insert(pid.clone(), what);
        true
    };
    let s = match kpf_protocol::option_behind::mark_by(p, 0, px, t0, held, shown.as_ref().map(|(r, _)| r.s.held)) {
        Ok(s) => s,
        Err(x) => {
            if held_once(format!("refused:{}:{}", en.l.f.op.transaction_id, en.l.f.op.index)) {
                alarms.push(format!("the holder's mark of {} is not stated: the tool refuses it ({x}); the writer's reserve's file in the folder lets it show the reserve. Said once; again where the position changes", en.path));
            }
            return;
        }
    };
    if s.st.bond > w.bond_max.get() {
        if held_once(format!("bond:{}:{}", en.l.f.op.transaction_id, en.l.f.op.index)) {
            alarms.push(format!("the holder's mark of {} is not stated: its bond is {} KAS, above --bond-max. Said once; again where the position changes", en.path, fmt_kas(s.st.bond as i128)));
        }
        return;
    }
    let key = p.x.a_key;
    let on = p.bound_by(KIND_WITHDRAW, SIDE_A, t0, &key);
    let kept = |r: &kpf_protocol::reserve::Reserve| format!("Meanwhile the option's floor in that reserve, {} KAS, is kept for you whatever its owner does and paid at once at your close at the day; beyond it your close is paid as far as the reserve pays then (whole, or a claim sharing with its other claims), and its owner's withdrawal keeps what the option can still owe from its entry of {} KAS (docs/DESIGN-OPTIONS.md decisions 94, 102 and 125)", fmt_kas(kpf_protocol::option_behind::written_floor_out(&r.t, first, first.entry).unwrap_or(0) as i128), fmt_kas(first.entry as i128));
    match shown.as_ref() {
        Some((r, _)) => match kpf_protocol::option_behind::mark_written_applied(&on, &s.tk, &s.st, &r.s) {
            Ok(ma) if ma.whole => {}
            Ok(_) => {
                if held_once(format!("{}:{}:{}:{}", en.l.f.op.transaction_id, en.l.f.op.index, r.op.transaction_id, r.op.index)) {
                    println!("the holder's mark of {} is not stated: at {} KAS (grid time {t0}) it gains {} KAS, half the option's floor of {} KAS or more, and the writer's reserve {} would give it back ({}). Stated when the reserve pays it (a deposit into it, its other rows leaving, or a price at which the mark is smaller), tested each round; said again where the reserve or the position changes. {}", en.path, fmt_kas(px as i128), fmt_kas(gain as i128), fmt_kas(floor as i128), &to_hex(&p.sid_b)[..16], unpaid_why(&r.s, first, &s.tk), kept(&r.s));
                }
                return;
            }
            Err(x) => {
                if held_once(format!("apply:{}:{}:{}:{}", en.l.f.op.transaction_id, en.l.f.op.index, r.op.transaction_id, r.op.index)) {
                    alarms.push(format!("the holder's mark of {} is not stated: the writer's reserve's file in the folder does not take it ({x}). Said once; again where the reserve or the position changes", en.path));
                }
                return;
            }
        },
        None => {
            let back = w.rt.marks_blind.borrow().get(&pid).copied();
            if let Some((e, g)) = back.filter(|(e, g)| *e == first.entry && gain < g.saturating_add(floor / 2)) {
                if held_once(format!("blind:{}:{}", en.l.f.op.transaction_id, en.l.f.op.index)) {
                    println!("the holder's mark of {} is not stated: its last, at a gain of {} KAS from the leg's entry of {} KAS, was given back, and the folder holds no file of the writer's reserve {} to tell whether it pays the next. Stated again at a gain of {} KAS (half the option's floor above that) or once the folder holds the reserve's file; said again where the position changes. The option's floor in that reserve is kept for you whatever its owner does and paid at once at your close at the day (docs/DESIGN-OPTIONS.md decision 125)", en.path, fmt_kas(g as i128), fmt_kas(e as i128), &to_hex(&p.sid_b)[..16], fmt_kas(g.saturating_add(floor / 2) as i128));
                }
                return;
            }
            w.rt.marks_blind.borrow_mut().insert(pid.clone(), (first.entry, gain));
        }
    }
    w.rt.marks_held.borrow_mut().remove(&pid);
    println!("the holder's mark: {} gains {} KAS at {} KAS (grid time {t0}), half the option's floor of {} KAS in the writer's reserve or more: marked out of the reserve, the leg entered again there (docs/DESIGN-OPTIONS.md 4.3{})", en.path, fmt_kas(gain as i128), fmt_kas(px as i128), fmt_kas(floor as i128), if shown.is_some() { "; the reserve's file in the folder pays it" } else { "; no file of the reserve in the folder to test it" });
    if let Err(x) = stated_shown(w, node, state, pool, en, p, &s, on, t0 + p.x.t.late_daa, "position withdraw (the loop's, the holder's mark)", shown.as_ref()) {
        alarms.push(format!("the holder's mark of {} was not sent: {x}", en.path));
        unfinished.push(format!("the holder's mark of {}", en.path));
    }
}

/// Why the writer's reserve `r` gives back the holder's mark `tk` of the option `l` (decision 125), in the apply's terms
/// (`option_behind::mark_written_applied`, decision 101): what it holds against the gain, what it owes and its floors
/// after the mark; or, where it holds those, the test of its other rows (docs/DESIGN-MARK-LIVE.md 4.3, R2).
fn unpaid_why(r: &kpf_protocol::reserve::Reserve, l: &Leg, tk: &PosWithdraw) -> String {
    use kpf_protocol::option_behind::{written_floor_in, written_floor_out};
    if r.called != 0 {
        return "it is called: a mark is given back while it is".into();
    }
    let row = tk.rows.first().copied().unwrap_or(kpf_protocol::thin::Row::ZERO);
    let (Some(out), Some(inn)) = (written_floor_out(&r.t, l, l.entry), written_floor_in(&r.t, l, row.a)) else { return "its numbers are beyond what is counted".into() };
    let fl = (r.floors() - out).max(0) + inn;
    let free = r.held - row.gain - r.owed - fl;
    if free < 0 {
        return format!("it holds {} KAS; the mark asks {} KAS, its claims {} KAS and its floors after the mark {} KAS: {} KAS short", fmt_kas(r.held as i128), fmt_kas(row.gain as i128), fmt_kas(r.owed as i128), fmt_kas(fl as i128), fmt_kas(-free as i128));
    }
    format!("after the mark it would hold {} KAS free, less than the same move kept free for its other rows asks: a reserve pays a mark only where it still holds that, one market's move taken for each of its rows (docs/DESIGN-MARK-LIVE.md 4.3)", fmt_kas(free as i128))
}

/// Decision 126 (docs/DESIGN-OPTIONS.md 4.3; decisions 98 and 104): the holder's loop (job keep), where the writer's
/// reserve its folder keeps is called, closes the writer's side before the day by the called mark, the funder stating
/// it and the reserve shown, as `position close --called --side b --reserve R.json` and as the futures loop closes a
/// called reserve's positions (`bwatch_either`'s call duties): its note asks the reserve the option's worth exercised,
/// whose floor is paid at once and the rest a claim sharing with the reserve's other claims; its worth beyond that is
/// lost to the holder (N48). A mark is given back while the reserve is called, so none is stated.
#[allow(clippy::too_many_arguments)]
fn called_close(w: &Watch, node: &mut N, state: &mut State, pool: &mut Vec<KeyUtxo>, en: &OEntry, p: &OptionBilateral, held: i64, t0: i64, px: i64, sh: &(OLive<kpf_protocol::reserve::Reserve>, [u8; 32]), alarms: &mut Vec<String>, unfinished: &mut Vec<String>) {
    // (Said once a state of the position and of the reserve, as decision 125's lines.)
    let once = || {
        let what = format!("called:{}:{}:{}:{}", en.l.f.op.transaction_id, en.l.f.op.index, sh.0.op.transaction_id, sh.0.op.index);
        let mut m = w.rt.marks_held.borrow_mut();
        m.insert(position_id(&p.x), what.clone()) != Some(what)
    };
    let s = match kpf_protocol::option_behind::close_by(p, SIDE_B, px, t0, held, w.funder, Some(&sh.0.s)) {
        Ok(s) => s,
        Err(x) => {
            if once() {
                alarms.push(format!("the writer's reserve {} of {} is called and its side is not closed: the tool refuses it ({x}). Said once; again where the position or the reserve changes", &to_hex(&p.sid_b)[..16], en.path));
            }
            return;
        }
    };
    if s.st.bond > w.bond_max.get() {
        if once() {
            alarms.push(format!("the writer's reserve {} of {} is called and its side is not closed: its bond is {} KAS, above --bond-max. Said once; again where the position or the reserve changes", &to_hex(&p.sid_b)[..16], en.path, fmt_kas(s.st.bond as i128)));
        }
        return;
    }
    let asked = s.tk.rows.first().map(|r| r.gain.max(0)).unwrap_or(0);
    println!("the writer's reserve {} is called: the writer's side of {} closed before the day by the called mark at {} KAS (grid time {t0}), the funder stating it, the reserve shown: its note asks the reserve {} KAS for the holder, the option's floor paid at once and the rest a claim sharing with its other claims; the option's worth beyond its worth exercised is lost (docs/DESIGN-OPTIONS.md 4.3, N48; decision 126)", &to_hex(&p.sid_b)[..16], en.path, fmt_kas(px as i128), fmt_kas(asked as i128));
    if let Err(x) = stated_shown(w, node, state, pool, en, p, &s, p.clone(), t0 + p.x.t.late_daa, "position close (the loop's, the writer's side behind a called reserve)", Some(sh)) {
        alarms.push(format!("the close of the writer's side of {} behind its called reserve was not sent: {x}", en.path));
        unfinished.push(format!("the close of the writer's side of {}", en.path));
    }
}

/// Duty 3 of the holder's mark on a position whose writer is behind its reserve (step O3b): applied with the reserve the
/// folder keeps (`KpfBiApplyWithdrawOptionBehind`), or given back where the reserve does not pay. Where the folder keeps
/// no file of the reserve, said: anyone gives the mark back one grid step after it could first be applied.
#[allow(clippy::too_many_arguments)]
fn apply_mark_written(w: &Watch, node: &mut N, pool: &mut Vec<KeyUtxo>, en: &OEntry, on: &OptionBilateral, st: &Statement, tk: &PosWithdraw, landed: u64) -> R<()> {
    let (r, seed) = writer_reserve(w, node, &on.sid_b).ok_or("the writer's reserve's file is not in the folder: the holder's mark is applied with it (`statement apply --reserve R.json`), or given back by anyone a grid step after its first time")?;
    let coin = coin_of(w, pool)?;
    let lib = en.l.lib;
    let s = script(w, &lib, "KpfBiApplyWithdrawOptionBehind", node)?;
    let (b, ma) = ob::option_mark_apply_tx(&lib, &OLive { daa: landed, ..olive(&en.l, *st) }, on, tk, &r, &s, payer(w, &coin)).map_err(e)?;
    let after = if ma.whole {
        let hd = os::risk_head(on, st.kind, st.t0, &tk.said()).ok_or("the companion fails on the statement's numbers")?;
        os::withdraw_end(on, st.kind, st.t0, tk, &st.stater_key, st.held, &hd, None).ok_or("the mark's end would answer it wrong: not applied by the loop")?.1
    } else {
        kpf_protocol::option_behind::given_back(on, &st.stater_key, st.t0)
    };
    println!("apply: {} stood its dispute period: the holder's mark {} with the writer's reserve", en.path, if ma.whole { "applied" } else { "given back (the reserve does not pay it)" });
    // (Decision 125: the reserve's owner told why, once a mark, where its loop gives it back.)
    if !ma.whole && w.me.contains(&r.s.owner) {
        if let Some(l) = on.legs.first() {
            println!("your reserve {} does not pay the holder's mark of {} ({}): the holder's loop states no other while that holds; a deposit into the reserve (`reserve deposit`) lets it be paid. Until then what the holder gains beyond the option's floor is asked of the reserve at its close at the day", &to_hex(&on.sid_b)[..16], en.path, unpaid_why(&r.s, l, tk));
        }
    }
    send(w, node, "statement apply (the holder's mark)", b, None, &lib, &[OMade::Obj(0, OptionObj::Position(after)), OMade::Script(1, "KpfBiApplyWithdrawOptionBehind"), OMade::Either(2, kpf_protocol::either::EitherObj::Reserve { r: ma.reserve, seed }, None)]).map(|_| ())
}
/// Decision 38: `amount` added to side `mine`'s margin of the option position of `en` (`option_build::option_deposit`,
/// `KpfBiDeposit` taking its marked fixed part unopened), on a coin of the funder that landed at or after the position's
/// cooldown and holds the amount and the fee; sent and not waited for, killed past `deadline` (D - T).
#[allow(clippy::too_many_arguments)]
fn coins_added(w: &Watch, node: &mut N, state: &mut State, pool: &mut Vec<KeyUtxo>, en: &OEntry, p: &OptionBilateral, mine: i64, amount: i64, deadline: i64) -> R<()> {
    let _ = coin_of(w, pool);
    let need = amount.saturating_add(DISPUTE_FEES).saturating_add(COIN_SLACK);
    let coin = {
        let spent = w.rt.spent.borrow();
        pool.iter().filter(|c| !spent.contains(&c.outpoint) && c.daa as i64 >= p.x.cooldown && c.amount as i64 >= need).min_by_key(|c| c.amount).cloned()
    }
    .ok_or_else(|| format!("no coin of the funder holds {} KAS and landed at or after the position's cooldown, DAA {} (an addition shows one)", fmt_kas(need as i128), p.x.cooldown))?;
    let lib = en.l.lib;
    let s = script(w, &lib, "KpfBiDeposit", node)?;
    let (b, next) = ob::option_deposit(&lib, &olive(&en.l, p.clone()), &s, mine, amount, payer(w, &coin)).map_err(e)?;
    let sg = send(w, node, "position deposit (the loop's, before the day less T)", b, None, &lib, &[OMade::Obj(0, OptionObj::Position(next.clone())), OMade::Script(1, "KpfBiDeposit")])?;
    kept_send(w, node, state, &sg, &lib, &next.hash(), en, &coin, deadline);
    Ok(())
}

// ---------------------------------------------------------------- the days (8.1, 2 to 4; job days)

/// A duty of the days the loop sent (`State::done`) is not sent again for this many DAA while it may still land, with a
/// node; offline, never again.
pub(super) const DONE_WAIT: i64 = 600;
/// How long `State::done` keeps what was sent: two days.
const DONE_KEPT: i64 = 2 * kpf_protocol::options::DAY_DAA;

/// Whether `what` was sent lately (`DONE_WAIT`, or ever offline).
fn done_lately(state: &State, what: &str, now: i64, node: bool) -> bool {
    state.done.iter().any(|(x, s)| x == what && (!node || now < s + DONE_WAIT))
}

fn mark_done(state: &mut State, what: String, now: i64) {
    state.done.retain(|(x, _)| *x != what);
    state.done.push((what, now));
}

/// Job days (8.1, 2 and 3): the series' orders ended at their expiry, the committee rolled in a day's epoch where nobody
/// has.
#[allow(clippy::too_many_arguments)]
pub(super) fn days_duties(w: &Watch, node: &mut N, state: &mut State, pool: &mut Vec<KeyUtxo>, now: i64, alarms: &mut Vec<String>, retry: &mut Vec<u64>) {
    state.done.retain(|(_, s)| now - s < DONE_KEPT);
    series_orders(w, node, state, pool, now, alarms, retry);
    rolls(w, node, state, pool, now, alarms, retry);
}

/// Decision 35 (8.1, 2; 2.2; job days): each order of a series' book in the folder (its file keeps the series) whose
/// expiry has come, ended by `KpfOrderCancel` as `order cancel` and `order refund` end it (decision 34): the loop's own
/// (its owner's key held) cancelled, all it holds back to it; another's refunded, its owner paid all but one min fill's
/// share of its tip, which is the funder's, on a coin of the funder that landed at or after the expiry (the script reads
/// one). With a node, looked at there first (decision 44): one a waiting transaction spends is left to it, one no longer
/// at its address (matched, cancelled or refunded) goes to `spent/` where it landed, else to `gone/`.
#[allow(clippy::too_many_arguments)]
fn series_orders(w: &Watch, node: &mut N, state: &mut State, pool: &mut Vec<KeyUtxo>, now: i64, alarms: &mut Vec<String>, retry: &mut Vec<u64>) {
    let (all, _) = super::folder(w);
    for en in all.iter().filter(|en| en.l.v.get("series").is_some()) {
        // (Step O3a: a holder's order naming its reserve is ended at its expiry by KpfOrderMatchBehindOption.end, its
        // owner's key, or anyone's from the expiry; `KpfOrderCancel` takes it only after ninety days.)
        let eo = match &en.l.obj {
            BilateralObj::Either(kpf_protocol::either::EitherObj::Order(x)) if x.behind() => Some(*x),
            _ => None,
        };
        let plain = match &en.l.obj {
            BilateralObj::Order(o) => Some(*o),
            _ => None,
        };
        let Some(o) = plain.or_else(|| eo.and_then(|x| x.in_position().or(Some(kpf_protocol::bilateral::BilateralOrder { tpl: x.tpl, owner: x.owner, direction: x.direction, left: x.left, price: x.price, margin: x.margin, tip: x.tip, counter_margin: x.counter_margin, margin_cap: x.margin_cap, min_fill: x.min_fill, expiry: x.expiry, fee: x.fee, first: x.first, seed: x.seed })))) else { continue };
        let o = &o;
        if o.expiry <= 0 {
            continue;
        }
        if now < o.expiry {
            retry.push(o.expiry as u64);
            continue;
        }
        let what = format!("order:{}", to_hex(&o.hash()));
        // (Decision 44, live run 45: the node first, whatever was sent lately. An order a waiting transaction spends (its
        // owner's cancel, another loop's refund, a match) is ended by it: nothing is sent, nothing said as failed (the
        // run's other loop alarmed that it could not refund an order its owner's cancel was ending). One that stands no
        // more goes to `spent/` where it landed, else to `gone/`; the reading of the chain reads its cancel or refund
        // first where it can.)
        if let Some(n) = node.as_mut() {
            let at = p2sh_address(&en.l.f.redeem, w.net);
            let busy = |n: &mut crate::node::Node<crate::node::WsTransport>| n.waiting_spends(std::slice::from_ref(&at)).map(|s| s.contains(&format!("{}:{}", en.l.f.op.transaction_id, en.l.f.op.index)));
            match super::stands_at(n, &at, &en.l.f.op) {
                Ok(Stands::Listed(_)) if matches!(busy(n), Ok(true)) => {
                    println!("the series' order {} expired at DAA {}: a transaction waiting at the node spends it (a cancel, a refund or a match): ended by it, nothing sent", en.path, o.expiry);
                    continue;
                }
                Ok(Stands::Listed(_)) => {}
                Ok(Stands::Spending) => {
                    println!("the series' order {} expired at DAA {}: a transaction waiting at the node spends it (a cancel, a refund or a match): ended by it, nothing sent", en.path, o.expiry);
                    continue;
                }
                Ok(Stands::Comes) => {
                    println!("the series' order {} expired at DAA {}: its own transaction waits at the node: ended once it lands", en.path, o.expiry);
                    continue;
                }
                Ok(Stands::No) => {
                    let to = if en.l.f.daa.is_some() { "spent" } else { "gone" };
                    if super::moved_to(w, &en.path, to) {
                        println!("the series' order {} stands at its address no more (matched, cancelled or refunded{}): moved to {to}/", en.path, if to == "gone" { "; its file said no landing, and its transaction does not wait at the node" } else { "" });
                    }
                    continue;
                }
                Err(x) => {
                    println!("the series' order {} expired at DAA {} and was not looked for at the node: {x}", en.path, o.expiry);
                    continue;
                }
            }
        }
        if done_lately(state, &what, now, node.is_some()) {
            continue;
        }
        let own = w.keys.has(&o.owner);
        let lib = en.l.lib;
        // (Step O3c, decision 114: a writer's order naming its reserve ends firm, its reserve's file the folder's and a
        // copy of the take beside, by its owner's key or anyone's from its expiry: decision 103.)
        if let Some(x) = eo.filter(|x| x.side_way() == kpf_protocol::state::SHORT) {
            let r = (|| -> R<()> {
                let series = en.l.v.get("series").and_then(Value::as_str).and_then(|h| kpf_protocol::error::from_hex(h).ok()).ok_or("its file keeps no series")?;
                let (reserve, seed) = writer_reserve(w, node, &x.sid).ok_or_else(|| format!("its end is firm, its reserve shown, and the folder holds no file of the reserve {}", &to_hex(&x.sid)[..16]))?;
                let ts = script(w, &lib, "KpfResTakeOption", node)?;
                let c = coin_of(w, pool)?;
                let s = script(w, &lib, "KpfOrderMatchWrittenOption", node)?;
                let end = script(w, &lib, "KpfOrderEndFirmOption", node)?;
                let (b, k) = ob::option_order_end_firm_tx(&lib, &series, &OLive { daa: en.l.f.daa.unwrap_or(0), ..live(&en.l, x) }, &s, &reserve, &ts, &end, own, payer(w, &c)).map_err(e)?;
                println!("the writer's order {} naming the reserve {} expired at DAA {}: ended firm by {} (KpfOrderEndFirmOption, its reserve shown), {} KAS back to its owner (docs/DESIGN-OPTIONS.md, decisions 103 and 114)", en.path, &to_hex(&x.sid)[..16], o.expiry, if own { "its owner's key" } else { "the loop, anyone's from its expiry" }, fmt_kas((en.l.f.amount as i64 - k) as i128));
                super::send(w, node, "order end (the loop's, a writer's order naming its reserve at its expiry)", b, None, &lib, &[Made2::Script(1, "KpfOrderEndFirmOption"), Made2::Obj(2, BilateralObj::Either(kpf_protocol::either::EitherObj::Reserve { r: reserve.s, seed }), None), Made2::Script(3, "KpfResTakeOption"), Made2::Script(4, "KpfOrderMatchWrittenOption")]).map(|_| ())
            })();
            match r {
                Ok(()) => mark_done(state, what, now),
                Err(x) => alarms.push(format!("the writer's order {} naming a reserve expired at DAA {} and was not ended: {x}", en.path, o.expiry)),
            }
            continue;
        }
        if let Some(x) = eo {
            let r = (|| -> R<()> {
                let series = en.l.v.get("series").and_then(Value::as_str).and_then(|h| kpf_protocol::error::from_hex(h).ok()).ok_or("its file keeps no series")?;
                let c = coin_of(w, pool)?;
                let s = script(w, &lib, "KpfOrderEndHeldOption", node)?;
                let (b, k) = ob::option_order_end_tx(&lib, &series, &live(&en.l, x), &s, own, payer(w, &c)).map_err(e)?;
                println!("the series' order {} naming a reserve expired at DAA {}: ended by {} (KpfOrderEndHeldOption), {} KAS back to its owner (docs/DESIGN-OPTIONS.md 2.2, 4.2)", en.path, o.expiry, if own { "its owner's key" } else { "the loop, anyone's from its expiry" }, fmt_kas((en.l.f.amount as i64 - k) as i128));
                super::send(w, node, "order end (the loop's, a series' order naming a reserve at its expiry)", b, None, &lib, &[Made2::Script(1, "KpfOrderEndHeldOption")]).map(|_| ())
            })();
            match r {
                Ok(()) => mark_done(state, what, now),
                Err(x) => alarms.push(format!("the series' order {} naming a reserve expired at DAA {} and was not ended: {x}", en.path, o.expiry)),
            }
            continue;
        }
        let r = (|| -> R<()> {
            let b = if own {
                let c = coin_of(w, pool)?;
                let s = script(w, &lib, "KpfOrderCancelOwner", node)?;
                let b = tb::bilateral_cancel(&lib, &live(&en.l, *o), &s, payer(w, &c)).map_err(e)?;
                println!("the series' order {} expired at DAA {}: cancelled by its owner's key, all it holds, {} KAS, back to it (docs/DESIGN-OPTIONS.md 2.2)", en.path, o.expiry, fmt_kas(en.l.f.amount as i128));
                b
            } else {
                let c = {
                    let spent = w.rt.spent.borrow();
                    pool.iter().filter(|c| !spent.contains(&c.outpoint) && c.daa as i64 >= o.expiry).max_by_key(|c| c.amount).cloned()
                }
                .ok_or_else(|| format!("no coin of the funder landed at or after its expiry, DAA {} (a refund shows one): it is refunded once the funder holds one", o.expiry))?;
                let s = script(w, &lib, "KpfOrderCancelRefund", node)?;
                let (b, to_owner, k) = tb::bilateral_refund(&lib, &live(&en.l, *o), &s, payer(w, &c)).map_err(e)?;
                println!("the series' order {} expired at DAA {} and is not this loop's: refunded (anyone may from its expiry), its owner paid {} KAS, the funder keeps {} KAS of its tip (docs/DESIGN-OPTIONS.md 2.2)", en.path, o.expiry, fmt_kas(to_owner as i128), fmt_kas(k as i128));
                b
            };
            super::send(w, node, if own { "order cancel (the loop's, a series' order at its expiry)" } else { "order refund (the loop's, a series' order expired)" }, b, None, &lib, &[Made2::Script(1, "KpfOrderCancel")]).map(|_| ())
        })();
        match r {
            Ok(()) => mark_done(state, what, now),
            Err(x) => alarms.push(format!("the series' order {} expired at DAA {} and was not {}: {x}", en.path, o.expiry, if own { "cancelled" } else { "refunded" })),
        }
    }
}

/// The epochs of `c` around the day `d`: where the roll that writes `d`'s day table may be made, from the middle of the
/// epoch holding `d` to the end of the epoch after it (whose roll writes it one epoch back: `Committee::roll_days`).
fn roll_window(c: &kpf_protocol::committee::Committee, d: i64) -> (i64, i64) {
    let e = c.p.epoch.max(1);
    let e0 = d - (d - c.from).rem_euclid(e);
    (e0 + e / 2, e0 + 2 * e)
}

/// Decision 39 (8.1, 3; 2.8, 2; job days): for each watched option leg of a day D, from the middle of the epoch holding
/// D to the end of the epoch after it (`roll_window`, read from the committee's file of `--committee`, needed), where
/// no day table of D stands at the node for the epoch tables the loop holds, the committee followed on chain rolled to
/// the present's epoch, where that roll writes D's table (`roll_built`); paid by the funder, the key its tables name
/// (their retires pay it back; `DIR/rolled.jsonl` keeps them, as a member's `.rolled.jsonl`). Once (`State::done`).
#[allow(clippy::too_many_arguments)]
fn rolls(w: &Watch, node: &mut N, state: &mut State, pool: &mut Vec<KeyUtxo>, now: i64, alarms: &mut Vec<String>, retry: &mut Vec<u64>) {
    let anchors: Vec<_> = w.a.all("committee").iter().filter_map(|f| crate::posts::committee_file(f, w.net)).collect();
    let mut legs: Vec<Leg> = vec![];
    for en in folder(w).0.iter().filter(|en| watched(w, &en.l.obj)) {
        for l in position_of(&en.l.obj).legs.iter().filter(|l| l.is_option()) {
            if !legs.iter().any(|x| (x.committee, x.day) == (l.committee, l.day)) {
                legs.push(*l);
            }
        }
    }
    for l in legs {
        let Some(a) = anchors.iter().find(|c| c.id.map(|h| h.as_bytes()) == Some(l.committee)) else {
            if (l.day - kpf_protocol::options::HOUR_DAA..l.day + kpf_protocol::options::HOUR_DAA).contains(&now) {
                println!("the day DAA {} of an option of the committee {}: its epoch's roll is not looked at by the loop (give --committee FILE, the committee's file: its epochs are read from it)", l.day, &to_hex(&l.committee)[..16]);
            }
            continue;
        };
        let (from, until) = roll_window(&a.s, l.day);
        if now < from {
            retry.push(from as u64);
            continue;
        }
        if now >= until {
            continue;
        }
        let what = format!("roll:{}:{}", &to_hex(&l.committee)[..16], l.day);
        if done_lately(state, &what, now, node.is_some()) {
            continue;
        }
        let Some(n) = node.as_mut() else {
            println!("the day DAA {}'s epoch is half gone: whether its day table stands is read at the node (--node URL); no roll offline", l.day);
            continue;
        };
        let given = tables_given(w);
        let rate = crate::ocmds::rate(&w.a).unwrap_or(kpf_protocol::tx::MIN_FEE_RATE);
        let mut coins = |need: i64| -> R<Vec<KeyUtxo>> { coins_for(w, pool, need) };
        match roll_built(w, n, &l, &anchors, &given, now, &mut coins, rate) {
            Ok(Rolled::Stands) => {}
            Ok(Rolled::Wait(x)) => {
                println!("the day DAA {}'s table: {x}", l.day);
                retry.push(now.max(0) as u64 + 1);
            }
            Ok(Rolled::Built(b, m, days)) => {
                println!("roll: no day table of DAA {} stands at the node and its epoch is half gone: the committee rolled by {m} epoch(s), writing the day table(s) of DAA {}, paid by the funder, whose key they name (their retire pays it back) (docs/DESIGN-OPTIONS.md 2.8, 2; 8.1, 3)", l.day, days.iter().map(|d| d.day.to_string()).collect::<Vec<_>>().join(", "));
                match roll_sent(w, node, b, &days) {
                    Ok(()) => mark_done(state, what, now),
                    Err(x) => alarms.push(format!("the roll of the day DAA {}'s epoch was not sent: {x}", l.day)),
                }
            }
            Err(x) => alarms.push(format!("no day table of DAA {} is known to stand and the loop does not roll: {x}", l.day)),
        }
    }
}

/// The epoch tables of `--epoch-table`.
fn tables_given(w: &impl NoteHome) -> Vec<OLive<kpf_protocol::committee::EpochTable>> {
    let mut given = vec![];
    for f in w.home_args().all("epoch-table") {
        let mut b = w.home_args().with_only(&["network"]);
        b.set("epoch-table", f);
        if let Ok(t) = crate::ccmds::epoch_table_of(&b, "epoch-table", &mut None, w.home_net()) {
            given.push(t);
        }
    }
    given
}

/// Coins of the funder that hold `need` together, largest first (sixteen at the most): none a send of the loop spends.
fn coins_for(w: &Watch, pool: &mut Vec<KeyUtxo>, need: i64) -> R<Vec<KeyUtxo>> {
    let _ = coin_of(w, pool);
    let spent = w.rt.spent.borrow();
    let mut v: Vec<KeyUtxo> = pool.iter().filter(|c| !spent.contains(&c.outpoint)).cloned().collect();
    v.sort_by_key(|c| std::cmp::Reverse(c.amount));
    let mut out = vec![];
    for c in v {
        if out.iter().map(|x: &KeyUtxo| x.amount as i64).sum::<i64>() >= need || out.len() >= 16 {
            break;
        }
        out.push(c);
    }
    let have: i64 = out.iter().map(|x| x.amount as i64).sum();
    if have < need {
        return Err(format!("the funder's coins free this moment hold {} KAS, and {} KAS is needed", fmt_kas(have as i128), fmt_kas(need as i128)));
    }
    Ok(out)
}

/// What decision 39's look at a day's epoch comes to (`roll_built`).
enum Rolled {
    /// A day table of the day stands for a roller the loop knows: no roll.
    Stands,
    /// The roll to the present's epoch, which writes the day's table: its transaction, the epochs rolled, its day tables.
    Built(OBuilt, i64, Vec<kpf_protocol::committee::DayTable>),
    /// The committee is not followed to the present this round: nothing is concluded and nothing built (said, looked at
    /// again next round).
    Wait(String),
}

/// Decision 39's roll at the node `n`: the committee of `l` followed on chain from the files of `--committee` and the
/// loop's record (`cfollow::follow`, every roll since read: live run 46); where a day table of `l`'s day stands for the
/// rollers known (those of the tables given and of the rolls read, and every member's key: `ccmds::day_table_found`),
/// `Stands`; where the committee's newest output known was not seen standing this round, `Wait`: no roll is built on an
/// output that may be spent, and nothing is said of the day's epoch (live run 46: "passed unrolled" of an epoch a member
/// had rolled); else the roll to the present's epoch where it writes that day's table, paid by the coins `coins` gives
/// for the tables it writes and a fee. `Err`: why there is none, the committee followed to the present: rolled at or past
/// the day's epoch and its table not found for any roller known (no roll now writes it), or a roll now writes another.
#[allow(clippy::too_many_arguments)]
fn roll_built<T: crate::node::Transport>(w: &Watch, n: &mut crate::node::Node<T>, l: &Leg, anchors: &[OLive<kpf_protocol::committee::Committee>], given: &[OLive<kpf_protocol::committee::EpochTable>], now: i64, coins: &mut dyn FnMut(i64) -> R<Vec<KeyUtxo>>, rate: u64) -> R<Rolled> {
    let f = crate::cfollow::follow(n, w.net, &w.dir, &l.committee, anchors, given, now.max(0) as u64);
    for s in &f.said {
        println!("{s}");
    }
    let mut tables = given.to_vec();
    tables.extend(f.tables.iter().cloned().chain(f.seed()));
    if crate::ccmds::day_table_found(n, &tables, &l.committee, l.day, w.net)?.is_some() {
        return Ok(Rolled::Stands);
    }
    let Some(c) = f.c.clone().filter(|_| f.standing) else {
        let known = match &f.c {
            Some(c) => format!("its newest output known, of the epoch from DAA {}, was not seen standing", c.s.from),
            None => "no output of it is known from --committee, the tables given or the loop's record".to_string(),
        };
        return Ok(Rolled::Wait(format!("the committee is not followed to the present this round ({known}): whether the day's epoch was rolled is not known, and no roll is built on an output that may be spent (the node would refuse it); looked at again next round")));
    };
    let ep = c.s.p.epoch.max(1);
    let e0 = l.day - (l.day - c.s.from).rem_euclid(ep);
    let rolled_past = |x: String| format!("the committee stands rolled to the epoch from DAA {}, at or past the day's epoch [{e0}, {}) ({x}): the roll into that epoch, or one past it, wrote the day table of DAA {} where the committee writes any, and no such table stands at the node for any roller the loop knows (those of the rolls it read, and every member's key), or none was written (a committee whose exit is shorter than a day table's life writes none); no roll now writes it", c.s.from, e0 + ep, l.day);
    let Some(m) = c.s.roll_steps(now) else {
        return Err(rolled_past(format!("it stands in the present's epoch [{}, {}) already", c.s.from, c.s.from + ep)));
    };
    let days = c.s.roll_days(m);
    if !days.contains(&l.day) {
        if c.s.from >= e0 {
            return Err(rolled_past(format!("nobody has rolled it since; a roll now, to the epoch from DAA {}, writes day tables of {:?}", c.s.from + m * ep, days)));
        }
        return Err(format!("a roll now, to the epoch from DAA {}, writes day tables of {:?}, not of DAA {}: the committee, followed to the present, stands at the epoch from DAA {}, so the day's epoch and the one after it passed unrolled, or its member table changed since its last roll (a roll then writes its new epoch alone)", c.s.from + m * ep, days, l.day, c.s.from));
    }
    let need = (c.s.p.epoch_tables + days.len() as i64) * c.s.p.epoch_table_value + 10_000_000;
    let funds = coins(need)?;
    let (b, _, _, dt) = kpf_protocol::committee_build::roll_days(&c, m, &funds, &w.funder, rate).map_err(e)?;
    Ok(Rolled::Built(b, m, dt))
}

/// The committees of the watched option legs whose day note the folder lacks, followed on chain each round with a node
/// (live run 46: the loop followed its committee from the day on alone, from a file of a roll ten rolls back, and never
/// learned the tables of the roll that wrote the day's table): one listing a round while the committee's newest output
/// stands (`cfollow::follow_at`), the rolls since read as they come, kept in the folder (`committee-ID16.json`), where a
/// restart begins. One with nothing to follow it from (no `--committee`, no `--epoch-table` of it, no record) is left
/// to the duties that say so.
pub(super) fn committees(w: &Watch, node: &mut N, now: i64) {
    let Some(n) = node.as_mut() else { return };
    let mut ids: Vec<[u8; 32]> = vec![];
    for en in folder(w).0.iter().filter(|en| watched(w, &en.l.obj)) {
        for l in position_of(&en.l.obj).legs.iter().filter(|l| l.is_option()) {
            if !ids.contains(&l.committee) && day_notes(w, l).is_empty() {
                ids.push(l.committee);
            }
        }
    }
    if ids.is_empty() {
        return;
    }
    let given = tables_given(w);
    let anchors: Vec<_> = w.a.all("committee").iter().filter_map(|f| crate::posts::committee_file(f, w.net)).collect();
    for id in ids {
        let ours = |x: &Option<kaspa_consensus_core::Hash>| x.map(|h| h.as_bytes()) == Some(id);
        if !anchors.iter().any(|a| ours(&a.id)) && !given.iter().any(|t| ours(&t.id)) && !crate::cfollow::path_of(&w.dir, &id).exists() {
            continue;
        }
        let f = crate::cfollow::follow_at(n, w.net, &w.dir, &id, &anchors, &given, now.max(0) as u64);
        for s in &f.said {
            println!("{s}");
        }
    }
}

/// The roll `b` signed by the funder and sent; with `--submit` its day tables kept in `DIR/rolled.jsonl` (what their
/// retire, thirty days after their day, pays back to the funder's key: `day retire`).
fn roll_sent(w: &Watch, node: &mut N, b: OBuilt, days: &[kpf_protocol::committee::DayTable]) -> R<()> {
    let sa = send_args(w);
    let sg = crate::fees::sign_due(&sa, node, &b, &w.keys)?;
    crate::ocmds::finish_signed(&sa, "committee roll (the loop's, a day's epoch)", &sg, w.net, node, sa.has("submit"))?;
    sent_kept(w, &sg, &[0; 32], &[]);
    if sa.has("submit") && node.is_some() {
        for d in days {
            crate::posts::seen_line(&w.dir, "rolled.jsonl", json!({ "txid": sg.tx.id().to_string(), "table": to_hex(&kpf_protocol::committee_build::CObj::DayTable(*d).redeem()), "day": d.day, "retireFrom": d.retire_from() }));
        }
    }
    Ok(())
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
    let (name, cands) = candidates(tx, &en.l)?;
    let fits = |i: usize, o: &OptionObj| tx.outputs[i].script_public_key == hash_spk(&lib, &o.hash());
    // (Decision 121: beside the option objects, an object of the 249 form's family it wrote under the id. The writer's
    // reserve a statement of the cell b shows, written again as it was at the script of the input it spent; the writer's
    // reserve after the holder's mark applied (`KpfBiApplyWithdrawOptionBehind`, beside the position): each a reserve's file's
    // own reading writes (`bwatch::made_of`), and nothing an option file follows. The note an end wrote to a reserve:
    // `beside_of`.)
    let shown_again = |i: usize| tx.inputs.iter().any(|x| kpf_protocol::thin_read::pushes(&x.signature_script).and_then(|p| p.last().cloned()).is_some_and(|r| kpf_protocol::tx::p2sh_spk(&r) == tx.outputs[i].script_public_key));
    let beside: Vec<usize> = beside_of(tx, &en.l).iter().map(|(i, _)| *i).collect();
    let mut out = vec![];
    let mut reserve = vec![];
    for i in under {
        match cands.iter().find(|c| fits(i, c)) {
            Some(c) => out.push((i, c.clone())),
            None if beside.contains(&i) => {}
            None if name == "KpfBiStateOptionBehind" && shown_again(i) => {}
            None if name == "KpfBiApplyWithdrawOptionBehind" => reserve.push(i),
            None => return Err(format!("{name} made an object under the id at output {i} that is not rebuilt from what the transaction shows")),
        }
    }
    // (One output beside the position is the writer's reserve, wherever the transaction writes it; more, or no position,
    // is not read.)
    if reserve.len() > 1 || (!reserve.is_empty() && out.is_empty()) {
        return Err(format!("{name} made objects under the id at the outputs {reserve:?} that are not rebuilt from what the transaction shows"));
    }
    Ok(out)
}

/// Decision 121: what a transaction that spent the option object `l` wrote under its id beside the option objects, as
/// the loop writes it when it sends it (`apply`): the note an end of the cell b wrote to the writer's reserve (a written
/// option's note, its leg kept), and the note of no legs an end of the cell a wrote to the holder's reserve; each held
/// to an output's script. Its index and what is written of it.
///
/// Of a position of both margins stated on through a side's ticket (`KpfBiStateTicketOption`): the ticket written again,
/// its leg and keeps read from the words shown of it (decision 282 of docs/DESIGN-SPLIT.md).
pub(crate) fn beside_of(tx: &Transaction, l: &OLoaded) -> Vec<(usize, OMade)> {
    if let OptionObj::Position(p) = &l.obj {
        // (A close by both on the 249 form: the note of the side behind, asking nothing, docs/DESIGN-H3-H4.md 2.3.)
        if super::spender_of(tx, &l.f.op).is_some_and(|(n, _)| n == "KpfBiCloseBothBehind") {
            let Ok(n) = kpf_protocol::side::both_note(p) else { return vec![] };
            let Some(i) = tx.outputs.iter().position(|x| x.script_public_key == hash_spk(&l.lib, &n.hash())) else { return vec![] };
            return vec![(i, crate::side_cmds::both_made(p, i, n))];
        }
        return ticket_again(tx, l, p).into_iter().collect();
    }
    let OptionObj::Statement { on, st, said } = &l.obj else { return vec![] };
    if !on.behind() || st.outs.list().first().is_none_or(|o| o.key) {
        return vec![];
    }
    let at = |h: [u8; 32]| tx.outputs.iter().position(|x| x.script_public_key == hash_spk(&l.lib, &h));
    let mut v = vec![];
    if on.writer_behind() {
        let Some(tk) = PosWithdraw::read(said) else { return vec![] };
        if let Some((_, _, asked)) = os::risk_head(on, st.kind, st.t0, said).and_then(|hd| os::close_end(on, st.kind, &tk, &st.stater_key, st.held, &hd)) {
            let n = ob::written_note_of(on, asked);
            if let (Some(i), Some(leg)) = (at(n.hash()), on.legs.first()) {
                v.push((i, OMade::WrittenNote(i, n, *leg)));
            }
        }
    } else if on.holder_behind() {
        let n = ob::holder_note_of(on);
        if let Some(i) = at(n.hash()) {
            v.push((i, OMade::Either(i, kpf_protocol::either::EitherObj::Note { n, legs: vec![], fees: vec![] }, None)));
        }
    }
    v
}

/// The ticket a statement on the option position `p` was stated through, written again at an output of `tx`.
fn ticket_again(tx: &Transaction, l: &OLoaded, p: &OptionBilateral) -> Option<(usize, OMade)> {
    let (name, a) = super::spender_of(tx, &l.f.op)?;
    if name != "KpfBiStateOption" || a.len() != 13 || a[0].len() != 24 || a[0][8..16] == a[0][..8] {
        return None;
    }
    let side = PosWithdraw::read(&a[6])?.side;
    let n = kpf_protocol::exit::ExitNote::from_xn([0; 32], p.key_of(side)?, side, &a[11])?;
    let n = kpf_protocol::exit::ExitNote { hu: kpf_protocol::exit::ticket_h_option(p, side, n.k, n.keep_lo, n.keep_hi).ok()?, ..n };
    let i = tx.outputs.iter().position(|x| x.script_public_key == hash_spk(&l.lib, &n.hash()))?;
    crate::exit_cmds::ticket_known(&n);
    Some((i, OMade::Note(i, n.offer())))
}

/// What `KpfStmtHold` may have made of the option object `obj` it spent (its copy's arguments `args`), as
/// `bwatch::hold_candidates` of the futures (decision 265 of docs/DESIGN-STAKE-CAP.md): of a statement that stands again,
/// the frozen statement its freeze writes; of a frozen one, the statement its thaw writes and the position its void
/// writes (as the statement binds it).
pub(crate) fn hold_candidates(obj: &OptionObj, args: Option<&[Vec<u8>]>) -> Vec<OptionObj> {
    match obj {
        OptionObj::Frozen { of, .. } => vec![crate::hold_cmds::thawed_option(of), OptionObj::Position(of.position().clone())],
        o if o.stated().is_some_and(|st| st.stands_again()) => {
            let Some(p) = args.filter(|p| p.len() == 15) else { return vec![] };
            let (Ok(back), Some(f)) = (<[u8; 32]>::try_from(&p[13][..]), num(&p[14])) else { return vec![] };
            vec![OptionObj::Frozen { of: Box::new(o.clone()), back, f }]
        }
        _ => vec![],
    }
}

/// What a transaction that spent the option object `l` may have made under its id (`made_of`), each to be held to an
/// output's script by whoever takes it (`made_of`, and a bilateral registry's folder: `bsync`), and the script whose copy
/// named `l`'s input.
pub(crate) fn candidates(tx: &Transaction, l: &OLoaded) -> Result<(&'static str, Vec<OptionObj>), String> {
    let (name, args) = match spender_of(tx, &l.f.op) {
        Some((n, a)) => (n, Some(a)),
        None => ("an unknown script", None),
    };
    let args_of = |want: &str| args.clone().filter(|_| name == want);
    let landed = l.f.daa.unwrap_or(0) as i64;
    let mut cands: Vec<OptionObj> = vec![];
    // (Decision 265 of docs/DESIGN-STAKE-CAP.md: the hold of an option statement, as `bwatch::hold_candidates` reads one
    // of the futures: a statement that stands again frozen, F and the key it goes back to read from the freeze's
    // arguments; a frozen one voided (the position as the statement binds it) or thawed (the statement again).)
    if name == "KpfStmtHold" {
        return Ok((name, hold_candidates(&l.obj, args.as_deref())));
    }
    match &l.obj {
        OptionObj::Frozen { .. } => {}
        OptionObj::Position(p) => match name {
            // (Its arguments: who, ageb, slotLen, moving, kind, t0, said, outs, stater, base, form, xn and the signature; on
            // the 249 form (`KpfBiStateOptionBehind`, steps O3a and O3b) the writer's reserve's fixed part's hash and its
            // moving part before the signature, fifteen: decision 121. As built the reading took thirteen alone, and no
            // statement of the 249 form was read from the chain: live run 54's lost mark.)
            "KpfBiStateOption" | "KpfBiStateOptionBehind" => {
                let a = args_of(name).ok_or("its arguments are not read")?;
                if a.len() == 13 || (name == "KpfBiStateOptionBehind" && a.len() == 15) {
                    let (kind, t0) = (num(&a[4]).unwrap_or(-1), num(&a[5]).unwrap_or(-1));
                    let said = a[6].clone();
                    let outs = if p.behind() { Outs::read_249(&a[7]) } else { Outs::read(&a[7]) };
                    if let (Some(tk), Some(outs), Ok(stater_key)) = (PosWithdraw::read(&said), outs, <[u8; 32]>::try_from(&a[8][..])) {
                        let held = l.f.amount as i64;
                        // (The bond: O1's, or, on the 249 form, what the statement's output holds beyond the position's
                        // coins (decision 99's counts the ask and the reserve shown): held to the output's script as all.)
                        let mut bonds = vec![p.bond_of(stater_of(kind, tk.side))];
                        bonds.extend(under_id(tx, &l.f.covenant_id).iter().map(|i| tx.outputs[*i].value as i64 - held).filter(|b| *b > 0));
                        bonds.dedup();
                        // (As it binds it: its stater's time written where the stater is the side's key; anyone's close of
                        // the writer's side behind a called reserve writes none.)
                        let mut ons = vec![p.bound_by(kind, tk.side, t0, &stater_key)];
                        if p.behind() && !ons.contains(p) {
                            ons.push(p.clone());
                        }
                        for on in ons {
                            for bond in &bonds {
                                let st = Statement { position: on.hash(), dispute_period: p.x.dispute_period, max_delay: p.x.t.late_daa, kind, t0, arg: blake2b(&said), outs, bond: *bond, stater_key, held };
                                cands.push(OptionObj::Statement { on: on.clone(), st, said: said.clone() });
                            }
                        }
                    }
                }
            }
            "KpfBiDeposit" => {
                let under = under_id(tx, &l.f.covenant_id);
                let Some(first) = under.first() else { return Ok((name, cands)) };
                let delta = tx.outputs[*first].value as i64 - l.f.amount as i64;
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
            // (A side taken from a note, docs/GOAL-COVERAGE.md, H1: as a futures position's is read.)
            "KpfOfferTakeBilateral" => {
                let a = args_of(name).ok_or("its arguments are not read")?;
                if let Some(y) = super::side_taken(&p.x, &a, landed) {
                    cands.push(OptionObj::Position(OptionBilateral { x: y, ..p.clone() }));
                }
            }
            _ => {}
        },
        OptionObj::Statement { on, st, said } => {
            if let Some(tk) = PosWithdraw::read(said) {
                if let Some(after) = left_by(on, st, said, &tk) {
                    cands.push(OptionObj::Position(after));
                }
                // (Decision 121: the holder's mark of the cell b applied with the writer's reserve
                // (`KpfBiApplyWithdrawOptionBehind.apply`: the position its end leaves, the line worthless), or given back
                // (`KpfBiGiveBackBehind`, or the apply where the reserve does not pay): as `apply_mark_written` writes it.)
                if matches!(name, "KpfBiApplyWithdrawOptionBehind" | "KpfBiGiveBackBehind") {
                    if let Some(after) = os::risk_head(on, st.kind, st.t0, said).and_then(|hd| os::withdraw_end(on, st.kind, st.t0, &tk, &st.stater_key, st.held, &hd, None)).map(|(_, a)| a) {
                        cands.push(OptionObj::Position(after));
                    }
                    cands.push(OptionObj::Position(kpf_protocol::option_behind::given_back(on, &st.stater_key, st.t0)));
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
            cands.extend([q.stood(), q.dismissed()].map(|st| OptionObj::Statement { on: on.clone(), st, said: said.clone() }));
        }
    }
    Ok((name, cands))
}

/// What `KpfOrderMatchOption` made in `tx` (its arguments `p`, as `option_build::option_match_as` writes them: the
/// series' 228 bytes, each order's owner and twelve numbers, the units, the premium a unit), at its two orders' landings
/// `known` (`bwatch::order_landings`: which order rests, each side's birth and the position's stamp are theirs): the
/// series, the option position and what rests of each order, each held to an output of `tx` under the library `lib`.
/// Where one landing is known alone, the other is tried at it, a DAA before it and a DAA after it, and no further
/// (docs/DESIGN-OPTIONS.md, decision 50). `None` where no position fits an output.
pub(crate) fn match_made(tx: &Transaction, p: &[Vec<u8>], lib: &[u8; 32], known: [Option<i64>; 2]) -> Option<(Series, OptionBilateral, Vec<BilateralOrder>)> {
    use kpf_protocol::bilateral::BilateralRest;
    use kpf_protocol::either::EitherOrder;
    if p.len() < 10 {
        return None;
    }
    let s = Series::from_bytes(&p[3]).ok()?;
    let order = |k: usize| -> Option<BilateralOrder> { EitherOrder::from_parts(s.hash(), <[u8; 32]>::try_from(&p[k][..]).ok()?, [0; 32], &p[k + 1]).ok()?.in_position() };
    let (long, short) = (order(4)?, order(6)?);
    let (n, x) = (num(&p[8])?, num(&p[9])?);
    // (What each order holds is not shown, and changes neither the position nor what rests of it but the rest's value.)
    let plenty = i64::MAX / 4;
    let tries: Vec<[i64; 2]> = match known {
        [Some(a), Some(b)] => vec![[a, b]],
        [Some(a), None] => vec![[a, a], [a, a - 1], [a, a + 1]],
        [None, Some(b)] => vec![[b, b], [b - 1, b], [b + 1, b]],
        _ => vec![],
    };
    let fits = |h: &[u8; 32]| tx.outputs.iter().any(|o| o.script_public_key == hash_spk(lib, h));
    for at in tries {
        let Ok(m) = kpf_protocol::options::option_match(&s, &long, plenty, &short, plenty, n, x, at) else { continue };
        if !fits(&m.position.hash()) {
            continue;
        }
        let rests = [m.long, m.short]
            .into_iter()
            .filter_map(|r| match r {
                BilateralRest::Order(o, _) if fits(&BilateralObj::Order(o).hash()) => Some(o),
                _ => None,
            })
            .collect();
        return Some((s, m.position, rests));
    }
    None
}

/// What a match of `KpfOrderMatchBehindOption` made (step O3c, decision 115; the Indexer's reading of O3a and O3b): its
/// series, its units and premium, the option position of 249 bytes, and the other objects it wrote under the id.
pub(crate) struct BehindMade {
    pub(crate) series: Series,
    pub(crate) n: i64,
    pub(crate) x: i64,
    pub(crate) position: OptionBilateral,
    /// What rests of each order (a holder's facing a reserve as a series' order of the position's form, `BilateralObj::Order`;
    /// one naming a reserve of the 249 form's family), and the writer's reserve after its take.
    pub(crate) objs: Vec<BilateralObj>,
}

/// What a match of `KpfOrderMatchBehindOption` made in `tx` (its copy's arguments `p`), with each copy of
/// `KpfResTakeOption` beside it (of a `write`; a transaction may hold several matches, each with a take of its own),
/// the one at which its position fits an output, or with none (`behind_made_by`).
pub(crate) fn behind_made(tx: &Transaction, p: &[Vec<u8>], lib: &[u8; 32], known: [Option<i64>; 2]) -> Option<BehindMade> {
    let mut takes: Vec<Vec<Vec<u8>>> = vec![];
    for i in &tx.inputs {
        takes.extend(super::spender_of(tx, &i.previous_outpoint).filter(|(n, q)| *n == "KpfResTakeOption" && !takes.contains(q)).map(|(_, q)| q));
    }
    let made = takes.iter().find_map(|q| behind_made_by(tx, p, Some(q), lib, known));
    made.or_else(|| behind_made_by(tx, p, None, lib, known))
}

/// What a match of `KpfOrderMatchBehindOption` made in `tx` (its copy's arguments `p`; `take` the arguments of a copy of
/// `KpfResTakeOption` beside it, of a `write`), at its two orders' landings `known` (`bwatch::order_landings`), each
/// order taken as holding plenty (what it held decides only what a rest holds), held to the outputs of `tx` under the
/// library `lib`. `match` (eleven arguments, O3a): the holder's order naming its reserve and the writer's in the
/// position (`option_behind::option_match_behind`). `write` (twelve, O3b): the holder's facing a reserve and the
/// writer's naming its reserve, the reserve as its take shows it (its rows, books and moving part, the series' first 90
/// bytes its terms; its seed and row), taking the option (`option_behind::option_match_written`). Where a landing is not
/// known, the other's is tried for it and a DAA either side, as `match_made` tries them. `None` where no position fits.
fn behind_made_by(tx: &Transaction, p: &[Vec<u8>], take: Option<&[Vec<u8>]>, lib: &[u8; 32], known: [Option<i64>; 2]) -> Option<BehindMade> {
    use kpf_protocol::either::{EitherOrder, EitherRest, NONE};
    let write = match p.len() {
        11 => false,
        12 => true,
        _ => return None,
    };
    let s = Series::from_bytes(&p[3]).ok()?;
    let h = s.hash();
    let b32 = |b: &Vec<u8>| <[u8; 32]>::try_from(&b[..]).ok();
    let (long, short) = if write {
        (EitherOrder::from_parts(h, b32(&p[4])?, NONE, &p[5]).ok()?, EitherOrder::from_parts(h, b32(&p[6])?, b32(&p[7])?, &p[8]).ok()?)
    } else {
        (EitherOrder::from_parts(h, b32(&p[4])?, b32(&p[5])?, &p[6]).ok()?, EitherOrder::from_parts(h, b32(&p[7])?, NONE, &p[8]).ok()?)
    };
    let (n, x) = (num(&p[9])?, num(&p[10])?);
    // (The writer's reserve as the take shows it, and its seed and row.)
    let shown = if write {
        let q = take?;
        let rs = kpf_protocol::either::reserve_of_parts(q.get(3)?.get(..90)?, q.get(4)?, q.get(5)?, q.get(6)?)?;
        Some((rs, b32(q.get(7)?)?, usize::try_from(num(q.get(10)?)?).ok()?))
    } else {
        None
    };
    let plenty = i64::MAX / 4;
    let tries: Vec<[i64; 2]> = match known {
        [Some(a), Some(b)] => vec![[a, b]],
        [Some(a), None] => vec![[a, a], [a, a - 1], [a, a + 1]],
        [None, Some(b)] => vec![[b, b], [b - 1, b], [b + 1, b]],
        _ => vec![],
    };
    let fits = |h: &[u8; 32]| tx.outputs.iter().any(|o| o.script_public_key == hash_spk(lib, h));
    let rest_of = |r: EitherRest| -> Option<BilateralObj> {
        let EitherRest::Order(o, _) = r else { return None };
        let ob = match o.in_position() {
            Some(bo) => BilateralObj::Order(bo),
            None => BilateralObj::Either(kpf_protocol::either::EitherObj::Order(o)),
        };
        fits(&ob.hash()).then_some(ob)
    };
    for at in tries {
        if let Some((rs, seed, row)) = shown {
            let Ok(m) = kpf_protocol::option_behind::option_match_written(&s, &long, plenty, &short, plenty, n, x, at, &rs, row) else { continue };
            if !fits(&m.position.hash()) {
                continue;
            }
            let mut objs = vec![BilateralObj::Either(kpf_protocol::either::EitherObj::Reserve { r: m.reserve, seed })];
            objs.extend([m.long, m.short].into_iter().filter_map(rest_of));
            return Some(BehindMade { series: s, n, x, position: m.position, objs });
        }
        let Some(short) = short.in_position() else { return None };
        let Ok(m) = kpf_protocol::option_behind::option_match_behind(&s, &long, plenty, &short, plenty, n, x, at) else { continue };
        if !fits(&m.position.hash()) {
            continue;
        }
        let mut objs: Vec<BilateralObj> = rest_of(m.long).into_iter().collect();
        if let kpf_protocol::bilateral::BilateralRest::Order(o, _) = m.short {
            if fits(&BilateralObj::Order(o).hash()) {
                objs.push(BilateralObj::Order(o));
            }
        }
        return Some(BehindMade { series: s, n, x, position: m.position, objs });
    }
    None
}

/// The day note an answer of an ended option's price read (`KpfBiAnswerPriceOption`, its arguments `p`: the band of the
/// note the last four, `option_build::option_answer_price`), the disputed option statement `obj` being what it answered:
/// the note of the leg's committee, market and day at the band shown, held to the output of `tx` it was written again at
/// (its script, under the committee's id). `None` where the point is not an ended option's price, or no output holds it
/// (a citation answered an unended one).
pub(crate) fn note_read(tx: &Transaction, p: &[Vec<u8>], obj: &OptionObj) -> Option<(usize, DayNote)> {
    let OptionObj::Pointed { on, q, .. } = obj else { return None };
    if q.point < 2 || q.point % 2 != 0 {
        return None;
    }
    let i = (q.point / 2) as usize;
    let l = on.legs.get(i - 1)?;
    if !os::priced_by_day(on, i - 1, q.st.t0) {
        return None;
    }
    let k = p.len().checked_sub(4)?;
    let note = DayNote { committee: l.committee, market: l.market, day: l.day, price: num(&p[k])?, spread: num(&p[k + 1])?, lo: num(&p[k + 2])?, hi: num(&p[k + 3])? };
    let spk = kpf_protocol::tx::p2sh_spk(&kpf_protocol::committee_build::CObj::DayNote(note).redeem());
    let at = tx.outputs.iter().position(|o| o.script_public_key == spk && o.covenant.map(|c| c.covenant_id.as_bytes()) == Some(l.committee))?;
    Some((at, note))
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
        let (g, lib) = kpf_protocol::either_build::either_lib_genesis(1, 13 * KAS as u64, None, pay(0)).expect("a genesis");
        let gs = g.sign(&keys).expect("signed");
        let scripts = kpf_protocol::either_build::either_lib_scripts(&gs.tx, 6_000);
        let script = |n: &str| kpf_protocol::split::any(&scripts, n).unwrap_or_else(|| panic!("{n} is not in the library"));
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

    /// H3 (docs/DESIGN-H3-H4.md, 2): in both cells of the 249 form the side in the position handed to C, and offered and taken
    /// by C, read back as the position with C at its place; and the option closed by both, whose note `beside_of` finds, in
    /// the form of the reserve it goes to.
    #[test]
    fn a_side_sold_and_a_close_by_both_facing_a_reserve_are_read() {
        let (a, b, c, f) = (kp(1), kp(2), kp(3), kp(9));
        let mut keys = KeySet::new();
        for k in [&a, &b, &c, &f] {
            keys.add_keypair(*k);
        }
        let funds: Vec<Vec<KeyUtxo>> = (0..16).map(|n| vec![coin(xk(&f), 70 + n)]).collect();
        let pay = |n: usize| Payer { funds: &funds[n], change_to: xk(&f), rate: kpf_protocol::tx::MIN_FEE_RATE };
        let (g, lib) = kpf_protocol::either_build::either_lib_genesis(1, 13 * KAS as u64, None, pay(0)).expect("a genesis");
        let gs = g.sign(&keys).expect("signed");
        let scripts = kpf_protocol::either_build::either_lib_scripts(&gs.tx, 6_000);
        let script = |n: &str| kpf_protocol::split::any(&scripts, n).unwrap_or_else(|| panic!("{n} is not in the library"));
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

        let _ = (&pe, t0);
        use kpf_protocol::side;
        let both = |k: [u8; 32], n: usize| Payer { funds: &funds[n], change_to: k, rate: kpf_protocol::tx::MIN_FEE_RATE };
        for (i, behind) in [1i64, 2].into_iter().enumerate() {
            let mut q = p.clone();
            if behind == 1 {
                (q.sid_a, q.x.a_margin, q.x.count) = ([0x42; 32], 0, q.x.count + kpf_protocol::either::K_A);
            } else {
                (q.sid_b, q.x.b_margin, q.x.count) = ([0x42; 32], 0, q.x.count + kpf_protocol::either::K_B);
            }
            let inside = 3 - behind;
            let pos = OLive { s: q.clone(), value: (q.pot() + KAS) as u64, ..pos.clone() };
            let pe = entry(&pos, &lib, OptionObj::Position(q.clone()));
            let (bh, next) = side::hand_over(&lib, &pos, &script("KpfBiHandOver"), inside, xk(&c), KAS, both(xk(&f), 1 + 5 * i)).expect("a hand-over");
            let sh = bh.sign(&keys).expect("signed");
            ran(&sh, "the hand-over");
            assert_eq!(made_of(&sh.tx, &pe), Ok(vec![(0, OptionObj::Position(next))]), "side {inside} handed over");
            let o = side::offered(&q, inside, 2 * KAS, 0, [0; 32], 9_000).expect("offered");
            let note = OLive { s: o, value: KAS as u64, id: pos.id, op: coin(xk(&f), 90 + i as u32).outpoint, daa: 6_100 };
            let (bt, next) = side::offer_take(&lib, &pos, &note, &script("KpfOfferTakeBilateral"), xk(&c), KAS, both(xk(&f), 2 + 5 * i)).expect("a taking");
            let st = bt.sign(&keys).expect("signed");
            ran(&st, "the taking");
            assert_eq!(made_of(&st.tx, &pe), Ok(vec![(0, OptionObj::Position(next))]), "side {inside} taken");
            let held = pos.value as i64;
            let to = KAS / 5;
            let (to_a, to_b) = if inside == 1 { (to, 0) } else { (0, to) };
            let (bb, n) = side::close_both_behind(&lib, &pos, &script("KpfBiCloseBothBehind"), held - to, to_a, to_b, both(xk(&f), 3 + 5 * i)).expect("a close by both");
            let sb = bb.sign(&keys).expect("signed");
            ran(&sb, "the close by both");
            assert_eq!(made_of(&sb.tx, &pe), Ok(vec![]), "no option object");
            let made = beside_of(&sb.tx, &pe.l);
            assert_eq!(made.len(), 1);
            match &made[0].1 {
                OMade::WrittenNote(0, m, l) => assert!(behind == 2 && *m == n && *l == q.legs[0]),
                OMade::Either(0, kpf_protocol::either::EitherObj::Note { n: m, legs, .. }, _) => assert!(behind == 1 && *m == n && legs.is_empty()),
                _ => panic!("the note of the side behind"),
            }
        }
    }

    /// Decision 50: a match of a series' book rebuilt from its copy's arguments (`match_made`, what a bilateral registry's
    /// folder reads): at its two orders' landings, the position and what rests of the holder's order (12 units against
    /// 10); with one landing alone, the other found a DAA from it; with neither, or a landing that is not the one the match
    /// was built at, nothing.
    #[test]
    fn a_series_match_is_rebuilt_from_its_arguments() {
        let (a, b, f) = (kp(1), kp(2), kp(9));
        let mut keys = KeySet::new();
        for k in [&a, &b, &f] {
            keys.add_keypair(*k);
        }
        let funds: Vec<Vec<KeyUtxo>> = (0..2).map(|n| vec![coin(xk(&f), 90 + n)]).collect();
        let pay = |n: usize| Payer { funds: &funds[n], change_to: xk(&f), rate: kpf_protocol::tx::MIN_FEE_RATE };
        let (g, lib) = kpf_protocol::either_build::either_lib_genesis(1, 13 * KAS as u64, None, pay(0)).expect("a genesis");
        let gs = g.sign(&keys).expect("signed");
        let scripts = kpf_protocol::either_build::either_lib_scripts(&gs.tx, 6_000);
        let script = scripts.iter().find(|s| s.s == "KpfOrderMatchOption").cloned().expect("the match's script");
        let market = CMarket::testnet([0x63; 32], [0xc0; 32]);
        let t = kpf_protocol::cross::XTerms { term: 6_048_000, mmr_bps: 500, g_bps: 50, liq_fee_bps: 50, keeper_fee_min: 10_000_000, carrier: 20_000_000, idle_daa: 864_000, grace_daa: 100, late_daa: 100, quiet_daa: 20 };
        let terms = kpf_protocol::bilateral::BilateralTerms { t, market: market.id(), committee: market.committee_id, scale: 100_000_000, price_max: market.p.price_max, dispute_period: 600, bond_bps: 1_000 };
        let s = Series { terms, code: CALL, strike: 10 * KAS, day: next_day_of(&market.id(), 10_000, DAY_DAA) };
        let (n, x) = (10 * 100_000_000, KAS / 2);
        let l = BilateralOrder { tpl: s.hash(), owner: xk(&a), direction: 1, left: 12 * 100_000_000, price: x, margin: 624_000_000, tip: 0, counter_margin: 0, margin_cap: 1_500, min_fill: 0, expiry: 0, fee: 0, first: 0, seed: [1; 8] };
        let r = BilateralOrder { tpl: s.hash(), owner: xk(&b), direction: 2, left: n, price: x, margin: 10 * KAS, tip: 0, counter_margin: 0, margin_cap: 0, min_fill: 0, expiry: 0, fee: 0, first: 0, seed: [2; 8] };
        let id = Some(kaspa_consensus_core::Hash::from_bytes([0x62; 32]));
        let long = OLive { s: l, value: l.value() as u64, id, op: coin(xk(&f), 60).outpoint, daa: 6_000 };
        let short = OLive { s: r, value: r.value() as u64, id, op: coin(xk(&f), 61).outpoint, daa: 6_001 };
        let (built, m) = ob::option_match_tx(&lib, &s, &long, &short, &script, n, x, pay(1)).expect("the match");
        let sg = built.sign(&keys).expect("signed");
        assert!(kpf_protocol::verify::verify(&sg.tx, &sg.entries).is_ok(), "the match runs");
        let (name, p) = spender_of(&sg.tx, &long.op).expect("its copy names the holder's order");
        assert_eq!(name, "KpfOrderMatchOption");
        let rest = match m.long {
            kpf_protocol::bilateral::BilateralRest::Order(o, _) => o,
            _ => panic!("two units of the holder's order rest"),
        };
        let want = Some((s, m.position.clone(), vec![rest]));
        assert_eq!(match_made(&sg.tx, &p, &lib, [Some(6_000), Some(6_001)]), want);
        assert_eq!(match_made(&sg.tx, &p, &lib, [Some(6_000), None]), want, "the writer's a DAA after the holder's");
        assert_eq!(match_made(&sg.tx, &p, &lib, [None, Some(6_001)]), want, "the holder's a DAA before the writer's");
        assert_eq!(match_made(&sg.tx, &p, &lib, [None, None]), None);
        assert_eq!(match_made(&sg.tx, &p, &lib, [Some(5_990), Some(6_001)]), None, "not the landing it was built at");
    }

    /// A node that lists outputs by their address and under their covenant ids, and gives the transactions of its chain
    /// by their landings (`node::fake`; `day_notes_found`).
    struct DayNode {
        listed: HashMap<String, Vec<Value>>,
        daa: u64,
        txs: Vec<(u64, Transaction)>,
    }
    impl crate::node::Transport for DayNode {
        fn call(&mut self, method: &str, params: Value) -> Result<Value, String> {
            let all: Vec<Value> = self.listed.values().flatten().cloned().collect();
            match method {
                "getUtxosByAddresses" => Ok(json!({ "entries": params["addresses"].as_array().into_iter().flatten().filter_map(Value::as_str).flat_map(|a| self.listed.get(a).cloned().unwrap_or_default()).collect::<Vec<_>>() })),
                "getUtxosByCovenantIds" => Ok(crate::node::fake::under(&all, &params)),
                "getMempoolEntriesByAddresses" => Ok(json!({ "entries": [] })),
                "getBlockDagInfo" => Ok(json!({ "network": "testnet-10", "virtualDaaScore": self.daa, "sink": "c1" })),
                "getTransactionsByAcceptingBlock" => {
                    let txs: Vec<(u64, &Transaction)> = self.txs.iter().map(|(d, t)| (*d, t)).collect();
                    crate::node::fake::accepted(&txs, &all, &params)
                }
                m => Err(format!("no answer for {m}")),
            }
        }
    }

    /// The node of `day_notes_found`'s test: its outputs listed, at DAA `daa`, giving `txs` (each at its landing).
    fn day_node(listed: &[(String, TransactionOutpoint, u64, u64, kaspa_consensus_core::Hash)], daa: u64, txs: &[(u64, &Transaction)]) -> crate::node::Node<DayNode> {
        day_node_plain(listed, &[], daa, txs)
    }

    /// `day_node` with outputs of no covenant id listed too (`plain`: a member's coin a post wrote).
    fn day_node_plain(listed: &[(String, TransactionOutpoint, u64, u64, kaspa_consensus_core::Hash)], plain: &[(String, TransactionOutpoint, u64, u64)], daa: u64, txs: &[(u64, &Transaction)]) -> crate::node::Node<DayNode> {
        let mut by: HashMap<String, Vec<Value>> = HashMap::new();
        for (at, op, amount, landed, id) in listed {
            by.entry(at.clone()).or_default().push(json!({ "outpoint": { "transactionId": op.transaction_id.to_string(), "index": op.index }, "utxoEntry": { "amount": amount, "blockDaaScore": landed, "covenantId": to_hex(&id.as_bytes()) } }));
        }
        for (at, op, amount, landed) in plain {
            by.entry(at.clone()).or_default().push(json!({ "outpoint": { "transactionId": op.transaction_id.to_string(), "index": op.index }, "utxoEntry": { "amount": amount, "blockDaaScore": landed } }));
        }
        crate::node::Node::new(DayNode { listed: by, daa, txs: txs.iter().map(|(d, t)| (*d, (*t).clone())).collect() })
    }

    /// Live run 44: the day notes of a market at a day found on chain from its day table (`ccmds::day_notes_found`) and
    /// written into the folder as `day write` writes them. A committee that writes day tables rolled over the hour D; the
    /// table's attest writes the note of the market M (W1), then of another market M2 of the hour (W2), the table standing
    /// at W2's first output. With the node giving W2 alone, M2's note is found and M's is not (W1 older than it keeps:
    /// said); with both, M's is found by the walk back along the table's spends, at the output it stands at under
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
        // The node gives W2 alone: M2's note found, M's not (W1 is older than it keeps).
        let mut n = day_node(&listed, present, &[(d as u64 + 20, &w2.tx)]);
        let got = crate::ccmds::day_notes_found(&mut n, &tables, &cid.as_bytes(), &m2, d, net).expect("read");
        assert_eq!(got.notes.iter().map(|x| (x.s, x.op)).collect::<Vec<_>>(), vec![(note2, op_of(&w2, 1))]);
        let got = crate::ccmds::day_notes_found(&mut n, &tables, &cid.as_bytes(), &m, d, net).expect("read");
        assert!(got.notes.is_empty());
        assert!(got.said.as_deref().is_some_and(|s| s.contains("older than it keeps")), "{:?}", got.said);
        // The node gives both: M's note found by the walk back, by the landing W2's input shows, at W1's second output.
        let mut n = day_node(&listed, present, &[(d as u64 + 10, &w1.tx), (d as u64 + 20, &w2.tx)]);
        let got = crate::ccmds::day_notes_found(&mut n, &tables, &cid.as_bytes(), &m, d, net).expect("read");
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
        let got = crate::ccmds::day_notes_found(&mut n, &tables, &cid.as_bytes(), &m, d, net).expect("read");
        assert!(got.notes.is_empty() && got.said.as_deref().is_some_and(|s| s.contains("no note of its day is written yet")), "{:?}", got.said);
        let other: Vec<OLive<EpochTable>> = vec![OLive { id: Some(Hash::from_bytes([0x5e; 32])), ..tables[0].clone() }];
        let got = crate::ccmds::day_notes_found(&mut n, &other, &cid.as_bytes(), &m, d, net).expect("read");
        assert!(got.notes.is_empty() && got.said.as_deref().is_some_and(|s| s.contains("no epoch table of the committee")), "{:?}", got.said);
        let mut n = day_node(&listed[..1], present, &[(d as u64 + 10, &w1.tx), (d as u64 + 20, &w2.tx)]);
        let got = crate::ccmds::day_notes_found(&mut n, &tables, &cid.as_bytes(), &m, d, net).expect("read");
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
        let mut n = day_node(&listed, present, &[(d as u64 + 10, &w1.tx), (d as u64 + 20, &w2.tx)]);
        let mut alarms = vec![];
        notes_found_at(&w3, &mut n, vec![leg], present as i64, &mut alarms, &[], &mut |_| Ok(vec![]));
        assert_eq!(day_notes(&w3, &leg).iter().map(|(p, x)| (p.clone(), x.s, x.op, x.daa)).collect::<Vec<_>>(), vec![(mp.display().to_string(), note1, op_of(&w1, 1), d as u64 + 10)]);
        assert!(alarms.is_empty(), "{alarms:?}");
        // A folder with no note: found on chain from the day table, and its file written.
        let w4 = folder_of("none");
        notes_found_at(&w4, &mut n, vec![leg], present as i64, &mut alarms, &[], &mut |_| Ok(vec![]));
        assert_eq!(day_notes(&w4, &leg).iter().map(|(_, x)| (x.s, x.op, x.daa)).collect::<Vec<_>>(), vec![(note1, op_of(&w1, 1), d as u64 + 10)]);
        assert!(alarms.is_empty(), "{alarms:?}");
        // A market of no note at D: said, an alarm once NOTE_LATE has passed.
        let other = Leg { market: [0x4f; 32], ..leg };
        notes_found_at(&w4, &mut n, vec![other], d + NOTE_LATE + 1, &mut alarms, &[], &mut |_| Ok(vec![]));
        assert!(day_notes(&w4, &other).is_empty());
        assert!(alarms.len() == 1 && alarms[0].contains("is not found on chain"), "{alarms:?}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// What the tests of the days build on: a committee that writes day tables, of three members (30, 22 and 15 KAS),
    /// rolled into the epoch that begins at the hour D; its epoch table and day table of D; the funder and the members'
    /// keys.
    struct Days {
        keys: KeySet,
        f: Keypair,
        members: [Keypair; 3],
        cid: kaspa_consensus_core::Hash,
        c: OLive<kpf_protocol::committee::Committee>,
        sr: OSigned,
        et: kpf_protocol::committee::EpochTable,
        dt: kpf_protocol::committee::DayTable,
        k: usize,
        d: i64,
    }

    fn days_world() -> Days {
        use kpf_protocol::committee::{ChargeParams, Committee, CommitteeParams, Member, EMPTY_TABLE, NO_HOLDS};
        use kpf_protocol::committee_build::{self as cb, COMMITTEE_CARRIER};
        use kpf_protocol::options::{exit_daa, HOUR_DAA};
        let (f, members) = (kp(9), [kp(101), kp(102), kp(103)]);
        let mut keys = KeySet::new();
        for k in [&f, &members[0], &members[1], &members[2]] {
            keys.add_keypair(*k);
        }
        let cid = kaspa_consensus_core::Hash::from_bytes([0x5d; 32]);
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
        Days { keys, f, members, cid, c, sr, et, dt: days[0], k, d }
    }

    /// Decision 39 (8.1, 3; job days): the roll of a day's epoch. The window is from the middle of D's epoch (D begins it)
    /// to the end of the one after it. Half through D's epoch, the committee standing one epoch back and no day table of D
    /// known: the loop's roll is to D's epoch and writes D's table, paid by the funder, whose key the table names. With the
    /// roll's epoch table held and D's table standing at the node: none. The committee already in the present's epoch: said.
    #[test]
    fn the_roll_of_a_days_epoch() {
        use kpf_protocol::committee_build::CObj;
        let z = days_world();
        let net = Network::Testnet10;
        let (d, e) = (z.d, z.c.s.p.epoch);
        assert_eq!(roll_window(&z.c.s, d), (d + e / 2, d + 2 * e));
        let at_of = |o: CObj| p2sh_address(&o.redeem(), net);
        let op_of = |sg: &OSigned, i: u32| TransactionOutpoint { transaction_id: sg.tx.id(), index: i };
        let dir = std::env::temp_dir().join(format!("kpf-day-roll-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("a folder");
        let mut w = Watch::bare(&Args::parse(&["executor".to_string()]).expect("args"), net, &dir, true);
        w.funder = xk(&z.f);
        let now = d + e / 2 + 10;
        let leg = Leg::option([0x4d; 32], z.cid.as_bytes(), 100_000_000, 10 * 100_000_000, true, true, 10 * KAS, d, KAS / 2);
        let standing = vec![(at_of(CObj::Committee(z.c.s)), z.c.op, z.c.value, z.c.daa, z.cid)];
        let mut n = day_node(&standing, now as u64, &[]);
        let mut coins = |_: i64| -> R<Vec<KeyUtxo>> { Ok(vec![coin(xk(&z.f), 20)]) };
        let anchors = vec![z.c.clone()];
        let Rolled::Built(b, m, days) = roll_built(&w, &mut n, &leg, &anchors, &[], now, &mut coins, kpf_protocol::tx::MIN_FEE_RATE).expect("read") else { panic!("a roll") };
        assert_eq!((m, days.iter().map(|t| (t.day, t.pay)).collect::<Vec<_>>()), (1, vec![(d, xk(&z.f))]));
        b.sign(&z.keys).expect("signed");
        // D's table stands for the tables held: no roll.
        let tables = vec![nth(&z.sr, 1, z.et, d as u64)];
        let mut listed = standing.clone();
        listed.push((at_of(CObj::DayTable(z.dt)), op_of(&z.sr, z.k as u32), KAS as u64, d as u64, z.cid));
        let mut n = day_node(&listed, now as u64, &[]);
        assert!(matches!(roll_built(&w, &mut n, &leg, &anchors, &tables, now, &mut coins, kpf_protocol::tx::MIN_FEE_RATE).expect("read"), Rolled::Stands));
        // The committee in the present's epoch already (rolled with other members or another roller than the tables held).
        let rolled = OLive { s: kpf_protocol::committee::Committee { from: d, ..z.c.s }, ..z.c.clone() };
        let mut n = day_node(&[(at_of(CObj::Committee(rolled.s)), rolled.op, rolled.value, rolled.daa, z.cid)], now as u64, &[]);
        let got = roll_built(&w, &mut n, &leg, &[rolled], &[], now, &mut coins, kpf_protocol::tx::MIN_FEE_RATE);
        assert!(got.as_ref().is_err_and(|x| x.contains("stands in the present's epoch")), "{:?}", got.map(|x| matches!(x, Rolled::Built(..))));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Decision 40 (8.1, 4; job days): the day note written by the loop. The members' posts of D at 11 KAS read from the
    /// chain (`posts::day_note_due`, as a member's `--day-notes` reads them), D's table where its roll wrote it: the note's
    /// writing built, paid by the funder; with one member's post alone (30 of 67 KAS) none; where the table was spent for
    /// a note of the market, written already. The loop's step (`notes_found_at`) builds it only for a leg it may write.
    #[test]
    fn the_loop_writes_the_day_note_where_none_stands() {
        use kpf_protocol::committee::sign_price;
        use kpf_protocol::committee_build::{self as cb, CObj};
        use kpf_protocol::post::{Post, Record};
        let z = days_world();
        let net = Network::Testnet10;
        let d = z.d;
        let cid = z.cid.as_bytes();
        let m = [0x4d; 32];
        let at_of = |o: CObj| p2sh_address(&o.redeem(), net);
        let op_of = |sg: &OSigned, i: u32| TransactionOutpoint { transaction_id: sg.tx.id(), index: i };
        let posts: Vec<OSigned> = z.members.iter().enumerate().map(|(i, mk)| {
            let post = Post { committee: cid, records: vec![Record { market: m, sp: sign_price(mk, &cid, &m, d, 11 * KAS) }] };
            kpf_protocol::post::post_tx(&coin(xk(mk), 40 + i as u32), &post, kpf_protocol::tx::MIN_FEE_RATE).expect("a post").sign(&z.keys).expect("signed")
        }).collect();
        let plain: Vec<(String, TransactionOutpoint, u64, u64)> = posts.iter().zip(&z.members).map(|(sg, mk)| (p2pk_address(&xk(mk), net), op_of(sg, 0), sg.tx.outputs[0].value, d as u64 + 5)).collect();
        let tables = vec![nth(&z.sr, 1, z.et, d as u64)];
        let listed = vec![(at_of(CObj::EpochTable(z.et)), op_of(&z.sr, 1), KAS as u64, d as u64, z.cid), (at_of(CObj::DayTable(z.dt)), op_of(&z.sr, z.k as u32), KAS as u64, d as u64, z.cid)];
        let dir = std::env::temp_dir().join(format!("kpf-day-write-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("a folder");
        let present = d as u64 + NOTE_LATE as u64 + 10;
        let txs: Vec<(u64, &Transaction)> = posts.iter().map(|s| (d as u64 + 5, &s.tx)).collect();
        let mut n = day_node_plain(&listed, &plain, present, &txs);
        let fund = |_: &mut crate::node::Node<DayNode>| -> R<Vec<KeyUtxo>> { Ok(vec![coin(xk(&z.f), 9)]) };
        let got = crate::posts::day_note_due(&mut n, &tables, &cid, &m, d, net, &mut { fund }, &xk(&z.f), kpf_protocol::tx::MIN_FEE_RATE).expect("read");
        let crate::posts::DayNoteDue::Built(b, note) = got else { panic!("the note's writing built") };
        assert_eq!((note.market, note.day, note.price, note.committee), (m, d, 11 * KAS, cid));
        b.sign(&z.keys).expect("signed");
        // One member's post alone: no quorum.
        let mut n = day_node_plain(&listed, &plain[..1], present, &txs[..1]);
        assert!(matches!(crate::posts::day_note_due(&mut n, &tables, &cid, &m, d, net, &mut { fund }, &xk(&z.f), kpf_protocol::tx::MIN_FEE_RATE), Ok(crate::posts::DayNoteDue::Wait(None))));
        // The table spent for a note of the market: written already.
        let att = kpf_protocol::committee::Attestation::collect(&z.dt.as_epoch_table(), &cid, &m, d, &posts.iter().zip(&z.members).map(|(_, mk)| sign_price(mk, &cid, &m, d, 11 * KAS)).collect::<Vec<_>>()).expect("a quorum");
        let (bw, note1) = cb::day_write(&nth(&z.sr, z.k, z.dt, d as u64), &att, &[coin(xk(&z.f), 3)], &xk(&z.f), kpf_protocol::tx::MIN_FEE_RATE).expect("a note");
        let w1 = bw.sign(&z.keys).expect("signed");
        let spent = vec![listed[0].clone(), (at_of(CObj::DayTable(z.dt)), op_of(&w1, 0), KAS as u64, d as u64 + 10, z.cid), (at_of(CObj::DayNote(note1)), op_of(&w1, 1), KAS as u64, d as u64 + 10, z.cid)];
        let mut all: Vec<(u64, &Transaction)> = txs.clone();
        all.push((d as u64 + 10, &w1.tx));
        let mut n = day_node_plain(&spent, &plain, present, &all);
        assert!(matches!(crate::posts::day_note_due(&mut n, &tables, &cid, &m, d, net, &mut { fund }, &xk(&z.f), kpf_protocol::tx::MIN_FEE_RATE), Ok(crate::posts::DayNoteDue::Written)));
        // The loop's step: the epoch table given, an option leg of M at D, the note not found on chain.
        let et_path = dir.join("epoch-table.json");
        let ef = crate::files::ObjFile { op: op_of(&z.sr, 1), amount: z.sr.tx.outputs[1].value, daa: Some(d as u64), covenant_id: z.cid, redeem: CObj::EpochTable(z.et).redeem() };
        write_json(&et_path, &ef.to_json(net)).expect("written");
        let mut a = Args::parse(&["executor".to_string()]).expect("args");
        a.set("epoch-table", &et_path.display().to_string());
        let wd = dir.join("loop");
        std::fs::create_dir_all(&wd).expect("a folder");
        let mut w = Watch::bare(&a, net, &wd, true);
        w.funder = xk(&z.f);
        let leg = Leg::option(m, cid, 100_000_000, 10 * 100_000_000, true, true, 10 * KAS, d, KAS / 2);
        let mut n = day_node_plain(&listed, &plain, present, &txs);
        let mut alarms = vec![];
        let writes = notes_found_at(&w, &mut n, vec![leg], present as i64, &mut alarms, &[leg], &mut { fund });
        assert!(alarms.is_empty(), "{alarms:?}");
        assert_eq!(writes.iter().map(|(l, _, x)| (l.day, x.price)).collect::<Vec<_>>(), vec![(d, 11 * KAS)]);
        let writes = notes_found_at(&w, &mut n, vec![leg], present as i64, &mut alarms, &[], &mut { fund });
        assert!(writes.is_empty() && alarms.len() == 1 && alarms[0].contains("is not found on chain"), "{alarms:?}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    // ------------------------------------------------------------ live run 46: the committee as it stands

    /// A node of a chain (live run 46): the transactions of its chain, each at its landing, given by their landings up to
    /// the score `chain` alone (a later one the virtual block accepted, which no chain block gives yet), and the outputs
    /// listed by address and under their ids as given, so that a test makes its listing run ahead of its chain blocks, as
    /// the node's listing runs ahead of what a chain block gives.
    struct ChainNode {
        txs: Vec<(u64, Transaction)>,
        chain: u64,
        listed: HashMap<String, Vec<Value>>,
    }
    impl ChainNode {
        fn reach(&mut self, daa: u64) {
            self.chain = daa;
        }
    }
    impl crate::node::Transport for ChainNode {
        fn call(&mut self, method: &str, params: Value) -> Result<Value, String> {
            let all: Vec<Value> = self.listed.values().flatten().cloned().collect();
            match method {
                "getUtxosByAddresses" => Ok(json!({ "entries": params["addresses"].as_array().into_iter().flatten().filter_map(Value::as_str).flat_map(|a| self.listed.get(a).cloned().unwrap_or_default()).collect::<Vec<_>>() })),
                "getUtxosByCovenantIds" => Ok(crate::node::fake::under(&all, &params)),
                "getMempoolEntriesByAddresses" => Ok(json!({ "entries": [] })),
                "getBlockDagInfo" => Ok(json!({ "network": "testnet-10", "virtualDaaScore": self.chain, "sink": "c" })),
                "getTransactionsByAcceptingBlock" => {
                    let txs: Vec<(u64, &Transaction)> = self.txs.iter().filter(|(d, _)| *d <= self.chain).map(|(d, t)| (*d, t)).collect();
                    crate::node::fake::accepted(&txs, &all, &params)
                }
                m => Err(format!("no answer for {m}")),
            }
        }
    }

    /// Live run 46's committee: of three members (30, 22 and 15 KAS), writing day tables, its file `c[0]` of the epoch
    /// from D - 10 E; rolled once an epoch by eleven rollers none of whose keys a table the loop holds or a member's key
    /// is (another participant's loop rolls with its funder's), each roll landing 200 DAA into its epoch: the roll into
    /// D's epoch (`r[9]`, landing at D + 200) writes D's day table, the next (`r[10]`) none. The note of the market M at
    /// D (11 KAS) written on D's table at D + 1500 (`w1`), and the members' posts of D at D + 100.
    struct Rolls {
        keys: KeySet,
        f: Keypair,
        cid: kaspa_consensus_core::Hash,
        c: Vec<OLive<kpf_protocol::committee::Committee>>,
        r: Vec<OSigned>,
        rollers: Vec<[u8; 32]>,
        et10: kpf_protocol::committee::EpochTable,
        dt: kpf_protocol::committee::DayTable,
        w1: OSigned,
        note: DayNote,
        posts: Vec<(OSigned, [u8; 32])>,
        k: usize,
        d: i64,
        e: i64,
        m: [u8; 32],
    }

    fn rolls_world() -> Rolls {
        use kpf_protocol::committee::{sign_price, Attestation, ChargeParams, Committee, CommitteeParams, Member, EMPTY_TABLE, NO_HOLDS};
        use kpf_protocol::committee_build::{self as cb, COMMITTEE_CARRIER};
        use kpf_protocol::options::{exit_daa, HOUR_DAA};
        use kpf_protocol::post::{Post, Record};
        let (f, members) = (kp(9), [kp(101), kp(102), kp(103)]);
        let mut keys = KeySet::new();
        for k in [&f, &members[0], &members[1], &members[2]] {
            keys.add_keypair(*k);
        }
        let cid = kaspa_consensus_core::Hash::from_bytes([0x5d; 32]);
        let t = CommitteeParams::testnet();
        let p = CommitteeParams { exit: exit_daa(t.epoch), charge: ChargeParams { days: true, ..t.charge }, ..t };
        let (d, e) = (HOUR_DAA, p.epoch);
        let mut table = EMPTY_TABLE;
        for (i, wt) in [30i64, 22, 15].iter().enumerate() {
            table[i] = Member { key: xk(&members[i]), weight: wt * KAS };
        }
        let c0 = OLive { s: Committee { p, from: d - 10 * e, members: table, holds: NO_HOLDS, last: [0; 32] }, value: (67 * KAS) as u64 + COMMITTEE_CARRIER, id: Some(cid), op: coin(xk(&f), 1).outpoint, daa: (d - 10 * e) as u64 };
        let (mut c, mut r, mut rollers) = (vec![c0], vec![], vec![]);
        let (mut et10, mut dt) = (None, None);
        for i in 1..=11u8 {
            let roller = xk(&kp(60 + i));
            let prev = c.last().expect("a committee").clone();
            let (b, after, et, days) = cb::roll_days(&prev, 1, &[coin(xk(&f), 100 + i as u32)], &roller, kpf_protocol::tx::MIN_FEE_RATE).expect("a roll");
            let sg = b.sign(&keys).expect("signed");
            if after.from == d {
                assert_eq!(days.iter().map(|x| (x.day, x.pay)).collect::<Vec<_>>(), vec![(d, roller)], "the roll into D's epoch writes D's table");
                et10 = Some(et);
                dt = Some(days[0]);
            } else {
                assert!(days.is_empty(), "no other roll writes a day table");
            }
            c.push(OLive { s: after, value: sg.tx.outputs[0].value, id: Some(cid), op: TransactionOutpoint { transaction_id: sg.tx.id(), index: 0 }, daa: (after.from + 200) as u64 });
            r.push(sg);
            rollers.push(roller);
        }
        let (et10, dt) = (et10.expect("D's roll"), dt.expect("D's table"));
        let k = p.epoch_tables as usize + 1;
        let m = [0x4d; 32];
        let sp: Vec<_> = members.iter().map(|x| sign_price(x, &cid.as_bytes(), &m, d, 11 * KAS)).collect();
        let att = Attestation::collect(&dt.as_epoch_table(), &cid.as_bytes(), &m, d, &sp).expect("a quorum at D");
        let (b, note) = cb::day_write(&nth(&r[9], k, dt, d as u64 + 200), &att, &[coin(xk(&f), 300)], &xk(&f), kpf_protocol::tx::MIN_FEE_RATE).expect("a note");
        let w1 = b.sign(&keys).expect("signed");
        let posts = members.iter().enumerate().map(|(i, mk)| {
            let post = Post { committee: cid.as_bytes(), records: vec![Record { market: m, sp: sign_price(mk, &cid.as_bytes(), &m, d, 11 * KAS) }] };
            (kpf_protocol::post::post_tx(&coin(xk(mk), 40 + i as u32), &post, kpf_protocol::tx::MIN_FEE_RATE).expect("a post").sign(&keys).expect("signed"), xk(mk))
        }).collect();
        Rolls { keys, f, cid, c, r, rollers, et10, dt, w1, note, posts, k, d, e, m }
    }

    impl Rolls {
        /// The node at `now`: what landed by then in its chain and listed (the committee's newest output, the epoch table
        /// and the day table of the roll into D's epoch, the note where `note` and the members' posts' change where
        /// `posts`), every transaction given by its landing to `now`.
        fn node(&self, now: i64, note: bool, posts: bool) -> crate::node::Node<ChainNode> {
            use kpf_protocol::committee_build::CObj;
            let net = Network::Testnet10;
            let mut txs: Vec<(u64, Transaction)> = vec![];
            let mut put = |daa: i64, tx: &Transaction| txs.push((daa as u64, tx.clone()));
            for (i, sg) in self.r.iter().enumerate() {
                put(self.c[i + 1].daa as i64, &sg.tx);
            }
            if note {
                put(self.d + 1500, &self.w1.tx);
            }
            if posts {
                for (sg, _) in &self.posts {
                    put(self.d + 100, &sg.tx);
                }
            }
            let mut listed: HashMap<String, Vec<Value>> = HashMap::new();
            let mut list = |o: CObj, op: TransactionOutpoint, amount: u64, landed: i64, id: Option<kaspa_consensus_core::Hash>| {
                if landed <= now {
                    let spk = o.spk();
                    let mut entry = json!({ "amount": amount, "blockDaaScore": landed, "scriptPublicKey": { "version": spk.version(), "script": to_hex(spk.script()) } });
                    if let Some(id) = id {
                        entry["covenantId"] = json!(to_hex(&id.as_bytes()));
                    }
                    listed.entry(p2sh_address(&o.redeem(), net)).or_default().push(json!({ "outpoint": { "transactionId": op.transaction_id.to_string(), "index": op.index }, "utxoEntry": entry }));
                }
            };
            let newest = self.c.iter().rev().find(|c| c.daa as i64 <= now).expect("a committee");
            list(CObj::Committee(newest.s), newest.op, newest.value, newest.daa as i64, Some(self.cid));
            let op = |sg: &OSigned, i: u32| TransactionOutpoint { transaction_id: sg.tx.id(), index: i };
            let landed10 = self.c[10].daa as i64;
            list(CObj::EpochTable(self.et10), op(&self.r[9], 1), KAS as u64, landed10, Some(self.cid));
            if note && self.d + 1500 <= now {
                list(CObj::DayTable(self.dt), op(&self.w1, 0), KAS as u64, self.d + 1500, Some(self.cid));
                list(CObj::DayNote(self.note), op(&self.w1, 1), KAS as u64, self.d + 1500, Some(self.cid));
            } else {
                list(CObj::DayTable(self.dt), op(&self.r[9], self.k as u32), KAS as u64, landed10, Some(self.cid));
            }
            if posts && self.d + 100 <= now {
                for (sg, key) in &self.posts {
                    let at = p2pk_address(key, net);
                    listed.entry(at).or_default().push(json!({ "outpoint": { "transactionId": sg.tx.id().to_string(), "index": 0 }, "utxoEntry": { "amount": sg.tx.outputs[0].value, "blockDaaScore": self.d + 100 } }));
                }
            }
            crate::node::Node::new(ChainNode { txs, chain: now as u64, listed })
        }

        /// A loop's folder `name` under `dir`, given the committee's file of the epoch from D - 10 E (`--committee`), the
        /// funder's key the world's; and an option leg of M at D.
        fn folder(&self, dir: &Path, name: &str) -> (Watch, Leg) {
            use kpf_protocol::committee_build::CObj;
            let net = Network::Testnet10;
            let p = dir.join(name);
            std::fs::create_dir_all(&p).expect("a folder");
            let cf = p.join("committee-file.json");
            let c0 = &self.c[0];
            let of = crate::files::ObjFile { op: c0.op, amount: c0.value, daa: Some(c0.daa), covenant_id: self.cid, redeem: CObj::Committee(c0.s).redeem() };
            write_json(&cf, &of.to_json(net)).expect("written");
            let mut a = Args::parse(&["executor".to_string()]).expect("args");
            a.set("committee", &cf.display().to_string());
            let mut w = Watch::bare(&a, net, &p, true);
            w.funder = xk(&self.f);
            (w, Leg::option(self.m, self.cid.as_bytes(), 100_000_000, 10 * 100_000_000, true, true, 10 * KAS, self.d, KAS / 2))
        }
    }

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("kpf-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("a folder");
        dir
    }

    /// Live run 46, decisions 45 and 46: the roll into D's epoch listed before a chain block gives it (here: the node lists
    /// its output at D + 200 and gives nothing past D + 199). Before, the roll was said not read, the output stood the
    /// next round and nothing more was read of it: its tables (D's day table named by its roller) were never known, and
    /// at D + 1,900 the note a member wrote was "not found on chain" every round. Now the roll not given is read the next
    /// round (decision 135), and the note is found and written into the folder; the record is the committee as it
    /// stands, where a restart begins.
    #[test]
    fn a_roll_not_read_is_read_the_next_round_and_the_day_note_found() {
        let z = rolls_world();
        let net = Network::Testnet10;
        let d = z.d;
        let dir = scratch("roll-unread");
        let (w, leg) = z.folder(&dir, "loop");
        let mut alarms = vec![];
        let mut n = z.node(d + 250, true, false);
        n.t.reach(d as u64 + 199);
        notes_found_at(&w, &mut n, vec![leg], d + 250, &mut alarms, &[], &mut |_| Ok(vec![]));
        assert!(day_notes(&w, &leg).is_empty() && alarms.is_empty(), "{alarms:?}");
        let mut n = z.node(d + 1900, true, false);
        notes_found_at(&w, &mut n, vec![leg], d + 1900, &mut alarms, &[], &mut |_| Ok(vec![]));
        assert!(alarms.is_empty(), "{alarms:?}");
        let w1 = TransactionOutpoint { transaction_id: z.w1.tx.id(), index: 1 };
        assert_eq!(day_notes(&w, &leg).iter().map(|(_, x)| (x.s, x.op)).collect::<Vec<_>>(), vec![(z.note, w1)]);
        // A restart with no committee file: the record is the committee as it stands, the tables of D's roll known.
        let f = crate::cfollow::follow_at(&mut n, net, &w.dir, &z.cid.as_bytes(), &[], &[], (d + 1900) as u64);
        assert!(f.standing && f.c.as_ref().map(|c| c.op) == Some(z.c[10].op), "{:?}", f.said);
        assert!(f.tables.iter().any(|t| t.s.pay == z.rollers[9] && t.s.covers(d)), "the tables of the roll into D's epoch");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Live run 46, decision 46: the same race, no note on chain, the members' posts of D at the quorum: from D + 1,800
    /// the loop writes the note (decision 40) on D's table, found by the roll it read the round after.
    #[test]
    fn a_roll_not_read_is_read_the_next_round_and_the_day_note_written() {
        let z = rolls_world();
        let d = z.d;
        let dir = scratch("roll-unread-write");
        let (w, leg) = z.folder(&dir, "loop");
        let mut alarms = vec![];
        let fund = |_: &mut crate::node::Node<ChainNode>| -> R<Vec<KeyUtxo>> { Ok(vec![coin(xk(&z.f), 9)]) };
        let mut n = z.node(d + 250, false, true);
        n.t.reach(d as u64 + 199);
        assert!(notes_found_at(&w, &mut n, vec![leg], d + 250, &mut alarms, &[], &mut { fund }).is_empty());
        let mut n = z.node(d + 1900, false, true);
        let writes = notes_found_at(&w, &mut n, vec![leg], d + 1900, &mut alarms, &[leg], &mut { fund });
        assert!(alarms.is_empty(), "{alarms:?}");
        assert_eq!(writes.iter().map(|(l, _, x)| (l.day, x.price, x.market)).collect::<Vec<_>>(), vec![(d, 11 * KAS, z.m)]);
        writes[0].1.clone().sign(&z.keys).expect("signed");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Decision 134: a transaction is asked by its landing, and the one before it by the landing its input shows: the roll
    /// into D's epoch by the landing the node lists its output with, and the roll it spent by the landing its committee's
    /// input shows; one past what a chain block gives is not given.
    #[test]
    fn a_transaction_is_read_by_its_landing_and_the_one_before_by_its_input() {
        let z = rolls_world();
        let d = z.d;
        let mut n = z.node(d + 1206, true, false);
        let (tx, daa, landed) = crate::posts::tx_at(&mut n, &z.r[9].tx.id().to_string(), z.c[10].daa).expect("read").expect("given");
        assert_eq!((tx.id(), daa), (z.r[9].tx.id(), z.c[10].daa));
        let j = tx.inputs.iter().position(|i| i.previous_outpoint == z.c[9].op).expect("the committee's input");
        assert_eq!(landed[j], Some(z.c[9].daa), "where the committee it spent landed");
        n.t.reach(d as u64 + 199);
        assert!(crate::posts::tx_at(&mut n, &z.r[10].tx.id().to_string(), z.c[11].daa).expect("asked").is_none(), "not given past the chain");
    }

    /// Live run 46, decision 47: a loop that follows from a committee file ten rolls back after the roll past D's epoch
    /// landed jumps to that newest roll; the roll into D's epoch between, of another roller, was never read, and its day
    /// table never found: the loop said every round that "the committee stands in the present's epoch already" and no
    /// note was found. Now the rolls between are read back along the committee's inputs, from the chain: D's table
    /// stands (no roll) and the note is found. So too where the node lists no output's script (the outputs under the id
    /// read whatever their scripts).
    #[test]
    fn the_rolls_jumped_are_read_back() {
        let z = rolls_world();
        let d = z.d;
        let now = d + z.e + 1600;
        let dir = scratch("rolls-back");
        for (k, scripts) in [true, false].into_iter().enumerate() {
            let (w, leg) = z.folder(&dir, &format!("roll-{k}"));
            let mut n = z.node(now, true, false);
            if !scripts {
                for e in n.t.listed.values_mut().flatten() {
                    e["utxoEntry"].as_object_mut().expect("an entry").remove("scriptPublicKey");
                }
            }
            let anchors: Vec<_> = w.a.all("committee").iter().filter_map(|f| crate::posts::committee_file(f, w.net)).collect();
            let mut coins = |_: i64| -> R<Vec<KeyUtxo>> { Ok(vec![coin(xk(&z.f), 20)]) };
            let got = roll_built(&w, &mut n, &leg, &anchors, &[], now, &mut coins, kpf_protocol::tx::MIN_FEE_RATE);
            assert!(matches!(got, Ok(Rolled::Stands)), "{:?}", got.map(|x| matches!(x, Rolled::Built(..))));
            let (w2, _) = z.folder(&dir, &format!("notes-{k}"));
            let mut alarms = vec![];
            notes_found_at(&w2, &mut n, vec![leg], now, &mut alarms, &[], &mut |_| Ok(vec![]));
            assert!(alarms.is_empty(), "{alarms:?}");
            assert_eq!(day_notes(&w2, &leg).iter().map(|(_, x)| x.s).collect::<Vec<_>>(), vec![z.note]);
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Live run 46, decision 48: after the race of decision 46, in the epoch after D's (no roll of it yet), the loop's
    /// look at D's epoch (decision 39) said "a roll now ... writes day tables of [] ...: the day's epoch and the one after
    /// it passed unrolled" of an epoch a member had rolled. Now the roll is read and D's table stands: no roll, nothing
    /// said.
    #[test]
    fn a_days_epoch_rolled_by_another_is_not_said_unrolled() {
        let z = rolls_world();
        let d = z.d;
        let dir = scratch("roll-after-race");
        let (w, leg) = z.folder(&dir, "loop");
        let mut alarms = vec![];
        let mut n = z.node(d + 250, true, false);
        n.t.reach(d as u64 + 199);
        notes_found_at(&w, &mut n, vec![leg], d + 250, &mut alarms, &[], &mut |_| Ok(vec![]));
        let now = d + z.e + 100;
        let mut n = z.node(now, true, false);
        let anchors: Vec<_> = w.a.all("committee").iter().filter_map(|f| crate::posts::committee_file(f, w.net)).collect();
        let mut coins = |_: i64| -> R<Vec<KeyUtxo>> { Ok(vec![coin(xk(&z.f), 20)]) };
        let got = roll_built(&w, &mut n, &leg, &anchors, &[], now, &mut coins, kpf_protocol::tx::MIN_FEE_RATE);
        assert!(matches!(got, Ok(Rolled::Stands)), "{:?}", got.map(|x| matches!(x, Rolled::Built(..))));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Decision 48: the committee not followed to the present (its newest output known spent, nothing under its id that
    /// writes one): no roll is built on it (before: a roll of the spent output, which the node refuses) and
    /// nothing is concluded of the day's epoch; said, looked at again next round.
    #[test]
    fn no_roll_on_a_committee_not_followed_to_the_present() {
        let z = days_world();
        let net = Network::Testnet10;
        let (d, e) = (z.d, z.c.s.p.epoch);
        let dir = scratch("roll-stale");
        let mut w = Watch::bare(&Args::parse(&["executor".to_string()]).expect("args"), net, &dir, true);
        w.funder = xk(&z.f);
        let now = d + e / 2 + 10;
        let leg = Leg::option([0x4d; 32], z.cid.as_bytes(), 100_000_000, 10 * 100_000_000, true, true, 10 * KAS, d, KAS / 2);
        let mut n = day_node(&[], now as u64, &[]);
        let mut coins = |_: i64| -> R<Vec<KeyUtxo>> { Ok(vec![coin(xk(&z.f), 20)]) };
        let got = roll_built(&w, &mut n, &leg, &[z.c.clone()], &[], now, &mut coins, kpf_protocol::tx::MIN_FEE_RATE);
        assert!(matches!(&got, Ok(Rolled::Wait(x)) if x.contains("not followed to the present")), "{:?}", got.map(|x| matches!(x, Rolled::Built(..))));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Decision 47: a day table a member's roll wrote (its key the payee, as a member's loop rolls) is found by the
    /// members of a table known, whatever roller that table names (before: by that roller alone).
    #[test]
    fn a_day_table_rolled_by_a_member_is_found() {
        use kpf_protocol::committee_build::{self as cb, CObj};
        let z = days_world();
        let net = Network::Testnet10;
        let member = xk(&z.members[1]);
        let (b, _, _, days) = cb::roll_days(&z.c, 1, &[coin(xk(&z.f), 3)], &member, kpf_protocol::tx::MIN_FEE_RATE).expect("a roll");
        let sg = b.sign(&z.keys).expect("signed");
        assert_eq!(days[0].pay, member);
        let tables = vec![nth(&z.sr, 1, z.et, z.d as u64)];
        let at = p2sh_address(&CObj::DayTable(days[0]).redeem(), net);
        let mut n = day_node(&[(at, TransactionOutpoint { transaction_id: sg.tx.id(), index: z.k as u32 }, KAS as u64, z.d as u64, z.cid)], z.d as u64 + 10, &[]);
        let got = crate::ccmds::day_table_found(&mut n, &tables, &z.cid.as_bytes(), z.d, net).expect("read");
        assert_eq!(got.map(|t| t.s), Some(days[0]));
    }

    /// Reviews IR26-1 and IR26-2, joined to O1 when the review line met main: the option loop's judging of a peer's
    /// statement runs under `unpanicked`. B's withdrawal of 9.75 at 9 on P183-O, its last row written with every value at
    /// the edges of 64 bits at each field a stater writes (its gain, notionals, extras, price, the amount): `judged` and
    /// each point's `exact` return, never a panic out of the loop's round; a judging that failed is `failed` (never
    /// applied, never disputed or answered by the loop); the statement as stated is judged RIGHT.
    #[test]
    fn ir26_joined_an_option_statement_is_judged_without_a_panic() {
        const EDGES: [i64; 8] = [0, 1, -1, 1_000_000_000, i64::MAX / 2, i64::MAX, -i64::MAX, i64::MAX / 10_000 + 1];
        let (a, b) = (kp(1), kp(2));
        let market = CMarket::testnet([0x63; 32], [0xc0; 32]);
        let t = kpf_protocol::cross::XTerms { term: 6_048_000, mmr_bps: 500, g_bps: 50, liq_fee_bps: 50, keeper_fee_min: 10_000_000, carrier: 20_000_000, idle_daa: 864_000, grace_daa: 100, late_daa: 100, quiet_daa: 20 };
        let terms = kpf_protocol::bilateral::BilateralTerms { t, market: market.id(), committee: market.committee_id, scale: 100_000_000, price_max: market.p.price_max, dispute_period: 600, bond_bps: 1_000 };
        let s = Series { terms, code: CALL, strike: 10 * KAS, day: next_day_of(&market.id(), 10_000, DAY_DAA) };
        let (n, x) = (10 * 100_000_000, KAS / 2);
        let order = |owner: &Keypair, way: i64, margin: i64, cap: i64, seed: u8| BilateralOrder { tpl: s.hash(), owner: xk(owner), direction: way, left: n, price: x, margin, tip: 0, counter_margin: 0, margin_cap: cap, min_fill: 0, expiry: 0, fee: 0, first: 0, seed: [seed; 8] };
        let (l, r) = (order(&a, 1, 520_000_000, 1_500, 1), order(&b, 2, 10 * KAS, 0, 2));
        let p = option_match(&s, &l, l.value(), &r, r.value(), n, x, [6_000; 2]).expect("the match").position;
        let t0 = 8_000;
        let w9 = p.take(2, 975_000_000, &[9 * KAS], t0, p.pot(), (0, 0), None).expect("B's 9.75");
        let on = p.bound_by(KIND_WITHDRAW, 2, t0, &xk(&b));
        let dir = std::env::temp_dir().join(format!("kpf-bwatch-option-ir26-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("a folder");
        let w = Watch { me: vec![xk(&a)], jobs: vec!["keep", "watch"], ..Watch::bare(&Args::parse(&["executor".to_string()]).expect("args"), Network::Testnet10, &dir, true) };
        assert_eq!(exact(&on, &w9.st, &w9.tk, 0), Some(true), "the withdrawal as stated is RIGHT at its end");
        let (mut failed, mut n) = (0, 0);
        for v in EDGES {
            for place in 0..7 {
                let mut tk = w9.tk.clone();
                let last = tk.rows.len() - 1;
                match place {
                    0 => tk.rows[last].gain = v,
                    1 => tk.rows[last].wa = v,
                    2 => tk.rows[last].wb = v,
                    3 => tk.rows[last].ea = v,
                    4 => tk.rows[last].eb = v,
                    5 => tk.rows[last].a = v,
                    _ => tk.amount = v,
                }
                let st = Statement { arg: tk.arg(), ..w9.st };
                let caught = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    let r = judged(&w, &on, &st, &tk);
                    for pt in 0..=2 {
                        let _ = super::super::unpanicked(|| exact(&on, &st, &tk, pt));
                    }
                    r
                }));
                let r = caught.unwrap_or_else(|_| panic!("{v} at {place}: a panic out of the option loop's judging"));
                failed += matches!(&r, Err(x) if x.failed) as usize;
                n += 1;
            }
        }
        println!("{n} option statements judged without a panic out of the round, {failed} of them with a judging that failed");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Reviews IR25-1, IR26-3 and IR26-5, joined to the options (decisions 71 and 75): the loop on A's whole liquidation
    /// of B on P183-O whose one row is made of a leg of A's own (price 2^62), its one entry the pot to A, watched for B.
    /// Before, the end and its companion failed on that row's numbers (the loop's model judged it by plain arithmetic),
    /// and the loop disputed and chained its answer without building it first. Now `judged` names point 0, the end WRONG
    /// (it reads no number of a trace not the position's); the answer is built before the dispute (`answer_first`): point
    /// 0 is disputed, and its answer, as the loop builds it on the dispute, is taken by the engine. Row 1, which no chain
    /// of the position opens, is never disputed; of an end no verdict answers, point 0 is disputed instead, which lapses.
    #[test]
    fn ir25_1_joined_an_option_trace_not_the_positions_is_disputed_where_it_is_answered() {
        let (a, b, f) = (kp(1), kp(2), kp(9));
        let mut keys = KeySet::new();
        for k in [&a, &b, &f] {
            keys.add_keypair(*k);
        }
        let funds = vec![coin(xk(&f), 90)];
        let (g, lib) = kpf_protocol::either_build::either_lib_genesis(1, 13 * KAS as u64, None, Payer { funds: &funds, change_to: xk(&f), rate: kpf_protocol::tx::MIN_FEE_RATE }).expect("a genesis");
        let gs = g.sign(&keys).expect("signed");
        let scripts = kpf_protocol::either_build::either_lib_scripts(&gs.tx, 6_000);
        let market = CMarket::testnet([0x63; 32], [0xc0; 32]);
        let t = kpf_protocol::cross::XTerms { term: 6_048_000, mmr_bps: 500, g_bps: 50, liq_fee_bps: 50, keeper_fee_min: 10_000_000, carrier: 20_000_000, idle_daa: 864_000, grace_daa: 100, late_daa: 100, quiet_daa: 20 };
        let terms = kpf_protocol::bilateral::BilateralTerms { t, market: market.id(), committee: market.committee_id, scale: 100_000_000, price_max: market.p.price_max, dispute_period: 600, bond_bps: 1_000 };
        let s = Series { terms, code: CALL, strike: 10 * KAS, day: next_day_of(&market.id(), 10_000, DAY_DAA) };
        let (n, x) = (10 * 100_000_000, KAS / 2);
        let order = |owner: &Keypair, way: i64, margin: i64, cap: i64, seed: u8| BilateralOrder { tpl: s.hash(), owner: xk(owner), direction: way, left: n, price: x, margin, tip: 0, counter_margin: 0, margin_cap: cap, min_fill: 0, expiry: 0, fee: 0, first: 0, seed: [seed; 8] };
        let (l, r) = (order(&a, 1, 520_000_000, 1_500, 1), order(&b, 2, 10 * KAS, 0, 2));
        let p = option_match(&s, &l, l.value(), &r, r.value(), n, x, [6_000; 2]).expect("the match").position;
        let t0 = 8_000;
        let held = p.pot();
        let made_up = Leg::futures([0x77; 32], [0x7b; 32], 1_000_000_000, 1_000_000_000, false, 1 << 62).with_limit(i64::MAX);
        let row = os::row_after(&kpf_protocol::thin::Row::ZERO, &made_up, 1 << 62, t0, true, 0, 0);
        let tk = PosWithdraw { side: SIDE_B, amount: 0, rows: vec![row], skip: 1, leave: Some(os::leave_of(&p.legs[0])) };
        let on = p.bound_by(KIND_LIQUIDATE, SIDE_B, t0, &xk(&a));
        let outs = Outs::of(&[kpf_protocol::thin::Out { key: true, to: xk(&a), value: held }]).expect("the pot to A");
        let st = Statement { position: on.hash(), dispute_period: p.x.dispute_period, max_delay: p.x.t.late_daa, kind: KIND_LIQUIDATE, t0, arg: tk.arg(), outs, bond: p.bond_of(SIDE_A), stater_key: xk(&a), held };
        let dir = std::env::temp_dir().join(format!("kpf-bwatch-option-ir25-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("a folder");
        let w = Watch { me: vec![xk(&b)], jobs: vec!["keep", "watch"], funder: xk(&f), ..Watch::bare(&Args::parse(&["executor".to_string()]).expect("args"), Network::Testnet10, &dir, true) };
        let (pt, why) = judged(&w, &on, &st, &tk).expect("judged, no panic").expect("WRONG");
        assert_eq!(pt, 0, "named at point 0, its end WRONG: {why}");
        assert!(!why.contains("neither verdict"), "{why}");
        for n in ["KpfStmtDisputeOpen", "KpfBiAnswerCloseOption", "KpfBiRiskOptionPlain", "KpfBiRiskOptionSearch", "KpfBiRiskOptionAll", "KpfStmtAnswerRow", "KpfBiAnswerRowOption"] {
            let c = kpf_protocol::split::any(&scripts, n).expect("a copy");
            w.rt.copies.borrow_mut().insert((lib, n), (w.rt.round.get(), c));
        }
        let sd = kpf_protocol::split::any(&scripts, "KpfStmtDisputePoint").expect("a copy");
        let mut ob = [0u8; 32];
        ob[0] = 0x81;
        let obj = OLive { s: st, value: (held + st.bond) as u64, id: Some(kaspa_consensus_core::Hash::from_bytes([0x81; 32])), op: TransactionOutpoint { transaction_id: TransactionId::from_bytes(ob), index: 0 }, daa: 8_010 };
        let en = entry(&obj, &lib, OptionObj::Statement { on: on.clone(), st, said: tk.said() });
        let c = coin(xk(&f), 1);
        let mut node: N = None;
        assert_eq!(answer_first(&w, &mut node, &en, &on, &st, &tk, &obj, &sd, 0, 8_020, false, &c), Ok(0), "point 0, its answer built WRONG first");
        let e = answer_first(&w, &mut node, &en, &on, &st, &tk, &obj, &sd, 1, 8_020, false, &c).expect_err("row 1 is not disputed");
        assert!(e.contains("not disputed") && e.contains("a chain none of the position's"), "{e}");
        assert_eq!(answer_first(&w, &mut node, &en, &on, &st, &tk, &obj, &sd, 1, 8_020, true, &c), Ok(0), "of an end no verdict answers, point 0 instead");
        // The dispute of point 0 and its answer as the loop chains it, each taken by the engine.
        let (db, q) = tb::bilateral_point_asking(&lib, &obj, &[], &sd, w.funder, 0, &hint(&on, &st, 0), payer(&w, &c)).expect("the dispute");
        let ds = db.sign(&keys).expect("signed");
        assert!(kpf_protocol::verify::verify(&ds.tx, &ds.entries).is_ok(), "the dispute of point 0 taken");
        let o = &ds.tx.outputs[0];
        let qo = OLive { s: q, value: o.value, id: o.covenant.map(|c| c.covenant_id), op: TransactionOutpoint { transaction_id: ds.tx.id(), index: 0 }, daa: 8_020 };
        let (ab, right, _) = answer_built_at(&w, &mut node, &lib, &qo, &on, &tk, qo.s.point, &coin(xk(&f), 2)).expect("its answer built");
        assert!(!right, "point 0 WRONG");
        let asg = ab.sign(&keys).expect("signed");
        assert!(kpf_protocol::verify::verify(&asg.tx, &asg.entries).is_ok(), "point 0 answered WRONG, taken");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
