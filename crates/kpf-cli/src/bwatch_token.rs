//! Token collateral in the watch's loop (docs/DESIGN-TOKEN-LIVE.md, steps T1 and T2, "As built, the loop's token
//! duties" and "As built, T2"). A token position of the 249 form (the token the margin of the side in the position, the
//! other behind its reserve) is watched, judged, disputed, answered, applied, voided and liquidated as one of the 183
//! form, by its own twins (`KpfBiStateTokenBehind`, `KpfBiAnswerCloseTokenBehind`); its end's apply writes, beside the
//! vault note, the note of the side behind as a file of that form, which the reserve's owner's loop applies to its
//! reserve.
//!
//! The folder's token files (`token_cmds`' files: a token position, a statement on one, that statement disputed, a
//! vault, a vault note) and its token holdings (a token output's file of KOB's reference program) are read beside the
//! bilateral ones. The loop's duties on them, after the bilateral positions' (`duties`), as on any statement of the 183
//! form:
//!
//! 1. A statement of the other side's (or of a key no side's) on a watched token position judged: its end exactly
//!    (`TokenPosition::end_right`), each futures row exactly (`thin::row_judged_cut`), the token row exactly
//!    (`token_row_right`: the leg appended as it is, the price 0 to the cap), each futures price as any (the
//!    committee's price the loop holds, else its feed), and the token's price: right with no citation where it is 0 in a
//!    close by either side's key (2.3), else judged at the committee's price of the token's market the loop holds (a
//!    note, the members' signed prices or posts: `TokenPosition::token_price_verdict`), else at the token's log
//!    (`--feed-log TOKEN-MARKET=FILE`, `tools/feed/kob_token.py`), held to the cap: a higher price favours the token's
//!    side, so a key of that side is held to the spread above and the tolerance below, the other side's the reverse.
//!    A wrong point is disputed (the hint and the legs, the token leg last, in the dispute's payload: a member reads its
//!    market there), and an end or a row answered at once, chained on the dispute.
//! 2. A disputed statement on a watched token position: an end, a row or the token row answered exactly (WRONG where
//!    the statement is another's and the point wrong; RIGHT where the dispute is none of the loop's own and the
//!    statement is its own or right whole); a price answered with the committee's price note it cites or writes, by the
//!    same rule (`KpfBiAnswerPriceToken`); a point nobody answered lapsed in the round it may be (decision 260 of
//!    docs/DESIGN-STAKE-CAP.md), a late dispute dismissed. A right point (exactly judged) of the other
//!    side's statement wrong at another point, disputed (a shield, Z7), is answered RIGHT at once and the wrong point
//!    disputed after it, chained, while the statement can still be disputed; a right price of it is not answered, and
//!    lapses.
//! 3. A statement that stood applied (never one judged wrong; another's at a time of the loop's own drawing): its vault
//!    note is written under the registry's id. One that landed beyond its max delay voided (`KpfStmtVoid` shown the
//!    token position: `token_build::token_void`): the token position again.
//! 4. A vault note of a watched key paid (anyone's: `KpfBiPayVaultNote`), its vault and the vault's tokens found in the
//!    folder: the units owed to the other side's key, the rest back to the token side's.
//! 6. With job liquidate, the other side of a watched token position of one market liquidated whole, at the newest grid
//!    reading of its market, its token counted at its log's reading of that grid time held to the cap, both moved
//!    against the liquidator (`liquidations`, through `position liquidate`).
//!
//! 7. The hold (decision 265 of docs/DESIGN-STAKE-CAP.md, `hold_duties`): with job freeze, the other side's end that
//!    stands again judged WRONG at the feed alone (the token's log among it), frozen; with jobs void and thaw, a frozen
//!    one voided beside a record of a leg's committee and market (the token leg's too), or thawed thirty days after.
//!
//! What the loop reads of a token object on the chain is `read_chain`'s, as of any object (`made_of`), the hold's
//! freeze, void and thaw among it.

use kpf_protocol::kob::TokenState;
use kpf_protocol::token::{TokenObj, TokenPosition};
use kpf_protocol::token_build as tkb;

use crate::token_cmds::{Made as TMade, TLoaded};

use super::*;

/// A token file of the folder.
pub(super) struct TEntry {
    pub(super) path: String,
    pub(super) l: TLoaded,
}

/// The token objects of the folder, read with no node, and the files that look like token objects and are not read.
pub(super) fn folder(w: &Watch) -> (Vec<TEntry>, Vec<String>) {
    folder_at(&w.dir, w.net)
}

/// `folder` of the folder `dir` (decision 124).
pub(super) fn folder_at(dir: &std::path::Path, net: Network) -> (Vec<TEntry>, Vec<String>) {
    let mut out = vec![];
    let mut unread = vec![];
    let Ok(rd) = std::fs::read_dir(dir) else { return (out, unread) };
    let mut paths: Vec<PathBuf> = rd.flatten().map(|f| f.path()).filter(|p| p.is_file() && p.extension().and_then(|x| x.to_str()) == Some("json")).collect();
    paths.sort();
    for p in paths {
        let path = p.display().to_string();
        let Ok(v) = read_json(&path) else { continue };
        if v.get("token").is_none() {
            continue;
        }
        match crate::token_cmds::tload(&path, &mut None, net) {
            Ok(l) => out.push(TEntry { path, l }),
            Err(x) => unread.push(format!("{path}: {x}")),
        }
    }
    (out, unread)
}

/// The notes of parts of the vault `vault` in the folder `dir`.
pub(crate) fn parts_of(dir: &std::path::Path, vault: &[u8; 32]) -> Vec<kpf_protocol::token::PartNoteLive> {
    let Ok(rd) = std::fs::read_dir(dir) else { return vec![] };
    rd.flatten()
        .filter_map(|f| read_json(&f.path().display().to_string()).ok())
        .filter_map(|v| v.get("token").and_then(Value::as_str).and_then(|t| kpf_protocol::error::from_hex(t).ok()))
        .filter_map(|b| match TokenObj::decode(&b) {
            Ok(TokenObj::Part(n)) if n.leg.vault == *vault => Some(n),
            _ => None,
        })
        .collect()
}

/// The token holdings of the folder (a token output's file of KOB's reference program), each with its file.
fn holdings(w: &Watch) -> Vec<(String, OLive<TokenState>)> {
    let Ok(rd) = std::fs::read_dir(&w.dir) else { return vec![] };
    let mut paths: Vec<PathBuf> = rd.flatten().map(|f| f.path()).filter(|p| p.is_file() && p.extension().and_then(|x| x.to_str()) == Some("json")).collect();
    paths.sort();
    paths
        .into_iter()
        .filter_map(|p| {
            let path = p.display().to_string();
            let v = read_json(&path).ok()?;
            if v.get("token").is_some() || v.get("bilateral").is_some() {
                return None;
            }
            let f = crate::files::ObjFile::from_json(&v).ok()?;
            let s = TokenState::decode_redeem(&f.redeem).ok()?;
            Some((path, OLive { s, value: f.amount, id: (f.covenant_id != Default::default()).then_some(f.covenant_id), op: f.op, daa: f.daa.unwrap_or(0) }))
        })
        .collect()
}

/// The token position an object is of.
pub(super) fn position_of(o: &TokenObj) -> Option<&TokenPosition> {
    match o {
        TokenObj::Position(t) | TokenObj::Statement { on: t, .. } | TokenObj::Pointed { on: t, .. } => Some(t),
        // (Decision 265 of docs/DESIGN-STAKE-CAP.md: a frozen end is of the position its statement binds.)
        TokenObj::Frozen { of, .. } => position_of(of),
        _ => None,
    }
}

/// Whether a token object is the watched keys': a position of theirs, a statement on one, a vault note that pays one of
/// them (a vault is read with its note).
pub(super) fn watched(w: &Watch, o: &TokenObj) -> bool {
    match o {
        TokenObj::Note(n) => w.me.contains(&n.to) || w.me.contains(&n.owner),
        TokenObj::Part(n) => w.me.contains(&n.to),
        o => position_of(o).is_some_and(|t| ours(w, &t.x)),
    }
}

/// The markets of the folder's token positions: their futures legs' and the token's own (review T35-4: a log of no
/// market said never judges a token's price).
pub(super) fn markets(w: &Watch) -> Vec<[u8; 32]> {
    let (all, _) = folder(w);
    let mut ms: Vec<[u8; 32]> = vec![];
    for t in all.iter().filter_map(|en| position_of(&en.l.obj)) {
        for m in t.x.legs.iter().map(|l| l.market).chain(std::iter::once(t.tl.market)) {
            if !ms.contains(&m) {
                ms.push(m);
            }
        }
    }
    ms
}

/// The bond a lie on each watched token position could carry (`bwatch::bonds_of`): either side's, a fifth of what the
/// token counts at its cap among it. On the 249 form, as `bonds_of` counts a position of that form: an end whose note
/// asks the reserve behind all it holds (its file in the folder; the position's pot where it is not), stated by a key
/// that is no side's.
pub(super) fn bonds(w: &Watch) -> Vec<(String, i64)> {
    let (all, _) = folder(w);
    let reserves: Vec<kpf_protocol::reserve::Reserve> = if all.iter().any(|en| position_of(&en.l.obj).is_some_and(|t| t.on_249())) {
        crate::bilateral_cmds::loaded_in(&w.dir.display().to_string(), &mut None, w.net).unwrap_or_default().into_iter().filter_map(|(_, l)| match l.obj {
            BilateralObj::Either(kpf_protocol::either::EitherObj::Reserve { r, .. }) => Some(r),
            _ => None,
        }).collect()
    } else {
        vec![]
    };
    let stranger = [0xffu8; 32];
    let bound = |t: &TokenPosition| -> i64 {
        if !t.on_249() {
            return t.bond_of(SIDE_A).max(t.bond_of(SIDE_B));
        }
        let ns = 3 - t.tl.side;
        let asked = reserves.iter().find(|r| r.sid == t.sid_of(ns)).map(|r| r.held).unwrap_or(t.pot());
        [SIDE_A, SIDE_B].into_iter().map(|side| t.bond_of_end(kpf_protocol::thin::KIND_POSITION_CLOSE, side, ns, asked, &stranger, None)).filter(|b| *b != i64::MAX).max().unwrap_or(0)
    };
    all.iter().filter(|en| watched(w, &en.l.obj)).filter_map(|en| position_of(&en.l.obj).map(|t| (en.path.clone(), bound(t)))).collect()
}

/// The statements of the folder's token files, by hash (what the loop's verdicts are kept for).
pub(super) fn statements_here(w: &Watch) -> Vec<String> {
    folder(w).0.iter().filter_map(|en| match &en.l.obj {
        TokenObj::Statement { st, .. } => Some(to_hex(&st.hash())),
        _ => None,
    }).collect()
}

/// The shortest dispute period of the watched token objects.
pub(super) fn shortest_period(w: &Watch) -> Option<i64> {
    folder(w).0.iter().filter(|en| watched(w, &en.l.obj)).filter_map(|en| match &en.l.obj {
        TokenObj::Position(t) => Some(t.x.dispute_period),
        TokenObj::Statement { st, .. } => Some(st.dispute_period),
        TokenObj::Pointed { q, .. } => Some(q.st.dispute_period),
        TokenObj::Frozen { .. } => en.l.obj.frozen().map(|f| f.st.dispute_period),
        _ => None,
    }).min()
}

/// What wakes a loop that listens, of the token objects (`plan_of`): their addresses, and the times they wait for.
/// Whether a watched token position is among them (with job liquidate, the price grid's next time wakes the loop).
pub(super) fn plan(w: &Watch, at: &mut dyn FnMut(i64), watch: &mut BTreeSet<String>) -> bool {
    let mut positions = false;
    for en in folder(w).0.iter().filter(|en| watched(w, &en.l.obj)) {
        watch.insert(p2sh_address(&en.l.f.redeem, w.net));
        let landed = en.l.f.daa.map(|d| d as i64);
        match &en.l.obj {
            TokenObj::Statement { st, .. } => {
                if let Some(l) = landed {
                    at(l + st.dispute_period);
                    at(st.last_dispute());
                }
            }
            TokenObj::Pointed { q, .. } => {
                if let Some(l) = landed {
                    at(l + q.lapse_age());
                }
            }
            // (Decision 265: a frozen end's thaw.)
            TokenObj::Frozen { .. } => {
                if let (Some(l), Some(fr)) = (landed, en.l.obj.frozen()) {
                    at(fr.thaws_from(l));
                }
            }
            TokenObj::Position(t) => {
                positions = true;
                for s in [SIDE_A, SIDE_B] {
                    if let Some(x) = t.x.time_of(s) {
                        at(x);
                    }
                }
            }
            _ => {}
        }
    }
    positions
}

/// The disputed prices of the folder's token statements whose members' posts the loop reads (`bwatch::posts_pass`, as of
/// the bilateral forms' `point_price`): each price point within its period, a futures leg's or the token's own (the
/// members sign the token's market under the position's committee: "As built, T0"), with its time, its leg, the price
/// stated, the favour it is judged in and the tolerance. (Live run W3: the posts were read of the bilateral forms' alone,
/// so a token statement's disputed price was never answered.)
pub(super) fn disputed_prices(w: &Watch, now: i64) -> Vec<(i64, kpf_protocol::cross::XLeg, i64, Option<bool>, i64)> {
    let mut out = vec![];
    for en in folder(w).0 {
        let TokenObj::Pointed { on, q, said, .. } = &en.l.obj else { continue };
        let Some(landed) = en.l.f.daa else { continue };
        if !kpf_protocol::post::asks_prices(q.st.kind) || landed as i64 + q.lapse_age() <= now {
            continue;
        }
        // (Decision 357 of docs/DESIGN-STAKE-CAP.md: every price, whichever point is disputed.)
        let Some(tk) = PosWithdraw::read(said) else { continue };
        out.extend(prices_of(on, &q.st, &tk).into_iter().map(|(leg, a, up)| (q.st.t0, leg, a, up, on.x.t.g_bps)));
    }
    out
}

/// A token position's identity for the stop (3.3): its two keys and its marked fixed part.
fn pid(on: &TokenPosition) -> String {
    to_hex(&blake2b(&[&on.x.a_key[..], &on.x.b_key[..], &on.fixed_hash()[..]].concat()))[..16].to_string()
}

/// Whose favour a stated token price is judged in (`TokenPosition::token_price_verdict`): a higher price favours the
/// token's side, so `Some(true)` for a key of that side, `Some(false)` for the other side's, `None` for a key of neither.
fn up_of(on: &TokenPosition, stater: &[u8; 32]) -> Option<bool> {
    if *stater == on.x.a_key {
        Some(on.tl.side == SIDE_A)
    } else if *stater == on.x.b_key {
        Some(on.tl.side == SIDE_B)
    } else {
        None
    }
}

/// The leg of row `i` (from 1) as a price is judged and cited of: a futures leg, or the token leg (its cap the limit).
fn leg_of(on: &TokenPosition, i: usize) -> Option<kpf_protocol::cross::XLeg> {
    let n = on.x.legs.len();
    if i >= 1 && i <= n {
        Some(on.x.legs[i - 1])
    } else if i == n + 1 {
        Some(on.tl.as_xleg())
    } else {
        None
    }
}

/// The prices of `st` a citation answers: each leg, the price stated and the favour it is judged in.
fn prices_of(on: &TokenPosition, st: &Statement, tk: &PosWithdraw) -> Vec<(kpf_protocol::cross::XLeg, i64, Option<bool>)> {
    (1..=tk.rows.len()).filter(|i| cited(on, st, tk, 2 * *i as i64)).filter_map(|i| Some((leg_of(on, i)?, tk.rows[i - 1].a, up_at(on, st, i)))).collect()
}

/// The favour a price of row `i` of `st` is judged in.
fn up_at(on: &TokenPosition, st: &Statement, i: usize) -> Option<bool> {
    if i == on.x.legs.len() + 1 {
        up_of(on, &st.stater_key)
    } else {
        kpf_protocol::thin::stater_favours_up(&st.stater_key, &on.x.a_key, &on.x.b_key, &on.x.legs[i - 1])
    }
}

/// The verdict the committee's price the loop holds proves of the price `a` of row `i` (`Held`'s bands): the token's
/// by `token_price_verdict`, a futures leg's by `Held::verdict`.
fn held_verdict(h: &Held, on: &TokenPosition, st: &Statement, i: usize, a: i64) -> Option<bool> {
    let g = on.x.t.g_bps;
    if i == on.x.legs.len() + 1 {
        let bands: Vec<(i64, i64)> = h.notes.iter().copied().chain(h.windows.iter().filter_map(|x| x.band())).collect();
        return [true, false].into_iter().find(|v| bands.iter().any(|(lo, hi)| on.token_price_verdict(a, *lo, *hi, g, h.spread, &st.stater_key) == Some(*v)));
    }
    h.verdict(&on.x.legs[i - 1], a, g, up_at(on, st, i))
}

/// Whether the point `at` of `st` saying `tk` on `on` is a price a citation answers (not the end, a row, nor a token
/// price of 0 by a side's key in a close, which are answered exactly).
fn cited(on: &TokenPosition, st: &Statement, tk: &PosWithdraw, at: i64) -> bool {
    let i = (at / 2) as usize;
    at != 0 && at % 2 == 0 && !(i == on.x.legs.len() + 1 && tk.rows.get(i - 1).is_some_and(|r| on.zero_free(st.kind, r.a, &st.stater_key)))
}

/// The exact verdict of the point `at` of `st` saying `tk` on `on` (an end, a row, the token row, a token price of 0 by
/// a side's key in a close; `cited` is not). `None`: of the end, where its script fails whatever verdict it is given
/// (review IR26-2, `TokenPosition::end_judged`); of a row, where no chain of the position opens it or its script fails on
/// it. A row is opened by its own chain, whatever its place (review IR26-3, `TokenPosition::row_by_chain`).
fn exact(on: &TokenPosition, st: &Statement, tk: &PosWithdraw, at: i64) -> Option<bool> {
    if at == 0 {
        return on.end_judged(st.kind, tk, &st.stater_key, &st.outs, st.held);
    }
    let i = ((at + 1) / 2) as usize;
    if at % 2 == 1 {
        return on.row_by_chain(st.kind, tk, i);
    }
    let row = *tk.rows.get(i.checked_sub(1)?)?;
    (i == on.x.legs.len() + 1 && on.zero_free(st.kind, row.a, &st.stater_key)).then_some(true)
}

/// The readings the token's log gives its market at the grid time `t0` (`bwatch::lines`: its reading of `t0`, else those
/// of the two grid times either side once the log has passed `t0`), each held to the cap; a reading of 0 among them
/// (nothing sells at its depth: 2.3, S4). `None`: no log of that market, or no reading.
fn token_lines(w: &Watch, market: &[u8; 32], cap: i64, t0: i64) -> Option<Vec<i64>> {
    let text = std::fs::read_to_string(log_of(w, market)?).ok()?;
    let ticks: Vec<(i64, i64)> = text.lines().rev().take(200).filter_map(crate::next_grid::reading_any).collect();
    let at: Vec<i64> = ticks.iter().filter(|(t, _)| *t == t0).map(|(_, p)| *p).collect();
    if at.is_empty() && !ticks.iter().any(|(t, _)| *t > t0) {
        return None;
    }
    let grid = crate::reserve_cmds::GRID_DAA;
    let v: Vec<i64> = if at.is_empty() { ticks.iter().filter(|(t, _)| (*t - t0).abs() == grid).map(|(_, p)| *p).collect() } else { at };
    (!v.is_empty()).then(|| v.into_iter().map(|p| p.clamp(0, cap)).collect())
}

/// The first point of `st` on `on` the loop judges wrong (1): the end, then each row and its price in order, the token's
/// last. `Err`: why a price is not judged (no log, no reading), where nothing exact is wrong before it.
fn judged(w: &Watch, on: &TokenPosition, st: &Statement, tk: &PosWithdraw) -> Result<Option<(i64, String)>, Unjudged> {
    super::unjudged(super::unpanicked(|| judged_at(w, on, st, tk)))
}

/// `judged`, a panic of it caught by the caller (review IR26-2). The end first: its verdict, or none where
/// `KpfBiAnswerCloseToken` fails whatever verdict it is given, which is wrong at its first wrong row the position's own
/// chains open (point 0, which lapses, where none is). Then the chain check (review IR26-3: the row after the last row of
/// another chain), then each row and its price in order.
fn judged_at(w: &Watch, on: &TokenPosition, st: &Statement, tk: &PosWithdraw) -> Result<Option<(i64, String)>, String> {
    match exact(on, st, tk, 0) {
        Some(true) => {}
        Some(false) => return Ok(Some((0, "its end is not the rule's at its own prices (the token counted, its units)".into()))),
        None => {
            let pt = on.wrong_row(st.kind, tk).unwrap_or(0);
            return Ok(Some((pt, super::wrong_said(pt, true, " (the token counted, its units)"))));
        }
    }
    if let Some(pt) = on.chain_wrong(&tk.rows) {
        return Ok(Some((pt, format!("its row {} follows a row of a chain none of the position's (answered by the position's own chain)", (pt + 1) / 2))));
    }
    let n = on.x.legs.len();
    let g = on.x.t.g_bps;
    let mut unjudged: Option<String> = None;
    for i in 1..=tk.rows.len().min(n + 1) {
        let at = 2 * i as i64 - 1;
        if exact(on, st, tk, at) == Some(false) {
            return Ok(Some((at, if i == n + 1 { "its token row is not the rule's (the leg appended as it is, the price 0 to the cap)".into() } else { format!("its row {i} is not the rule's") })));
        }
        let pt = 2 * i as i64;
        if exact(on, st, tk, pt) == Some(true) {
            continue;
        }
        let a = tk.rows[i - 1].a;
        let leg = leg_of(on, i).expect("a leg of the rows");
        let up = up_at(on, st, i);
        let what = if i == n + 1 { "the token's price" } else { "its price" };
        if let Ok(h) = committee_price(w, &leg, st.t0) {
            if held_verdict(&h, on, st, i, a) != Some(true) {
                return Ok(Some((pt, format!("{what}: {}", held_said(a, &h, g, st.t0)))));
            }
            continue;
        }
        if log_of(w, &leg.market).is_none() {
            unjudged.get_or_insert(format!("the market {} has no log of its own (--feed-log {}=FILE{}): its price is not judged (no blind dispute)", &to_hex(&leg.market)[..16], to_hex(&leg.market), if i == n + 1 { ", the token's log of `tools/feed/kob_token.py`" } else { "" }));
            continue;
        }
        let read = if i == n + 1 { token_lines(w, &leg.market, leg.price_max, st.t0) } else { lines(w, &leg.market, leg.price_max, st.t0) };
        let Some(ls) = read else {
            unjudged.get_or_insert(format!("the log of the market {} has no reading at the grid time {} (not written yet, or none either side of it once passed): its price is judged again {RETRY_DAA} DAA later (no blind dispute)", &to_hex(&leg.market)[..16], st.t0));
            continue;
        };
        if ls.iter().all(|l| beyond_favour(a, *l, g, w.margin_bps, up, kpf_protocol::thin::spread_most(g))) {
            let said = price_said(a, &ls, g, w.margin_bps, up.unwrap_or(ls.first().is_some_and(|l| a > *l)), st.t0);
            return Ok(Some((pt, if i == n + 1 { format!("the token's price: {said} (held to its cap of {} KAS)", fmt_kas(on.tl.cap as i128)) } else { said })));
        }
    }
    match unjudged {
        Some(x) => Err(x),
        None => Ok(None),
    }
}

/// What a dispute of the point `pt` of `st` writes in its payload where that point is a price (`bwatch::hint_of`): the
/// hint of its leg's committee, market and time, and the position's legs, the token leg last (`tkb::legs_token`).
fn hint(on: &TokenPosition, st: &Statement, pt: i64) -> Vec<u8> {
    if !kpf_protocol::post::price_point(st.kind, pt) {
        return vec![];
    }
    let Some(leg) = leg_of(on, (pt / 2) as usize) else { return vec![] };
    kpf_protocol::post::dispute_payload(&Ask { committee: leg.committee, market: leg.market, t0: st.t0 }, &tkb::legs_token(on))
}

/// A transaction of the loop on a token object signed (bound to a time where it has one) and sent (`bwatch::send`): its
/// files written as `token_cmds` writes them, and with `--submit` into the folder as well; what it spent and wrote kept
/// for the round's next sends.
fn send(w: &Watch, node: &mut N, title: &str, b: OBuilt, bound: Option<Bound>, lib: &[u8; 32], made: &[TMade]) -> R<OSigned> {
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
        crate::sending::plan(&sg.tx, &w.dir, crate::token_cmds::made_files(&sg.tx, made, lib, w.net)?);
    }
    if let Err(x) = crate::token_cmds::sent(&sa, title, &sg, w.net, node, lib, made) {
        return Err(super::refused_aside(w, node, &sg.tx, x));
    }
    if sa.has("submit") && node.is_some() {
        crate::token_cmds::write_made(&sg.tx, made, lib, w.net, &w.dir)?;
    }
    let scripts: Vec<(usize, &'static str)> = made.iter().filter_map(|m| match m {
        TMade::Script(i, n) => Some((*i, *n)),
        _ => None,
    }).collect();
    sent_kept(w, &sg, lib, &scripts);
    Ok(sg)
}

fn tlive<T>(en: &TEntry, s: T) -> OLive<T> {
    crate::token_cmds::tlive(&en.l, s)
}

/// Decision 265 of docs/DESIGN-STAKE-CAP.md (decision 231: "options and tokens are not frozen by the tool yet"; their
/// scripts are the same, `KpfStmtHold` of the library of 91): the hold's jobs on the folder's token objects, as
/// `bwatch_hold`'s on the futures, of either form (183 bytes, or 249 with the other side behind its reserve). Job freeze:
/// an end that stands again on a position of the keys, the other side's, judged WRONG at the feed alone (decision 254: a
/// futures leg's feed and the token's log), frozen before its stater may apply it, F of its bond back to the funder, its
/// legs' committees and markets marked "lie seen" (the token's own among them). Jobs void and thaw: a frozen end voided
/// beside a record of a leg's committee and market whose window holds its time (a futures leg's, or the token leg's, the
/// last row), else thawed `W_MAX` after its freeze; the token position written again as the end binds it, its token leg
/// kept, or the end again.
#[allow(clippy::too_many_arguments)]
fn hold_duties(w: &Watch, node: &mut N, pool: &mut Vec<KeyUtxo>, all: &[TEntry], now: i64, alarms: &mut Vec<String>, unfinished: &mut Vec<String>, retry: &mut Vec<u64>) {
    if w.jobs.contains(&"freeze") {
        for en in all.iter().filter(|en| watched(w, &en.l.obj)) {
            let TokenObj::Statement { on, st, said, .. } = &en.l.obj else { continue };
            if !st.may_freeze() || w.me.contains(&st.stater_key) || super::loop_key(w, &st.stater_key) {
                continue;
            }
            let Some(tk) = PosWithdraw::read(said) else { continue };
            let Ok(Some((pt, why))) = super::feed_alone(st, || judged(w, on, st, &tk)) else { continue };
            if super::hold::disputable(w, st, pt, &tk) {
                continue;
            }
            let why = format!("{why} (point {pt}, of a token position)");
            let mut legs: Vec<([u8; 32], [u8; 32])> = on.x.legs.iter().map(|l| (l.committee, l.market)).collect();
            legs.push((on.tl.committee, on.tl.market));
            let freeze = |node: &mut N, s: &LibScript, landed: u64, coin: &KeyUtxo| -> R<()> {
                let (b, made) = crate::hold_cmds::token_freeze_built(&en.l, s, w.funder, st.bond, landed, payer(w, coin))?;
                send(w, node, "statement freeze", b, Some(Bound::Before(st.applies_from(landed as i64))), &en.l.lib, &[TMade::Obj(0, made), TMade::Script(1, "KpfStmtHold")]).map(|_| ())
            };
            super::hold::freeze_one(w, node, pool, &en.path, &en.l.f, en.l.lib, st, &why, &legs, on.x.t.g_bps, now, alarms, unfinished, retry, &freeze);
        }
    }
    let held: Vec<super::hold::Held> = all
        .iter()
        .filter(|en| matches!(en.l.obj, TokenObj::Frozen { .. }))
        .filter_map(|en| {
            Some(super::hold::Held {
                path: &en.path,
                f: &en.l.f,
                lib: en.l.lib,
                fr: en.l.obj.frozen()?,
                legs: match &en.l.obj {
                    TokenObj::Frozen { of, .. } => match of.as_ref() {
                        TokenObj::Statement { on, .. } => on.x.legs.iter().map(|l| (l.committee, l.market)).chain([(on.tl.committee, on.tl.market)]).collect(),
                        _ => vec![],
                    },
                    _ => vec![],
                },
                record: Box::new(move |recs| crate::hold_cmds::token_record_for(&en.l.obj, recs).map(|(p, r, s)| (p.to_string(), r.clone(), s))),
                void: Box::new(move |node, s, rec, shown, landed, coin| {
                    let (b, made) = crate::hold_cmds::token_void_built(&en.l, s, rec, shown, landed, payer(w, coin))?;
                    send(w, node, "statement void-struck", b, None, &en.l.lib, &[TMade::Obj(0, made), TMade::Script(1, "KpfStmtHold")])
                }),
                thaw: Box::new(move |node, s, landed, coin| {
                    let (b, made) = crate::hold_cmds::token_thaw_built(&en.l, s, landed, payer(w, coin))?;
                    send(w, node, "statement thaw", b, None, &en.l.lib, &[TMade::Obj(0, made), TMade::Script(1, "KpfStmtHold")]).map(|_| ())
                }),
            })
        })
        .collect();
    super::hold::held_voids_and_thaws(w, node, pool, held, now, alarms, unfinished, retry);
}

/// Duty 1: the dispute of the point `pt` of `st`, then, where it is an end or a row, its answer chained on it.
#[allow(clippy::too_many_arguments)]
fn dispute(w: &Watch, node: &mut N, state: &mut State, pool: &mut Vec<KeyUtxo>, en: &TEntry, on: &TokenPosition, st: &Statement, said: &[u8], u: i64, tk: &PosWithdraw, landed: u64, pt: i64, now: i64) -> R<Option<String>> {
    let coin = coin_for(w, pool, st.bond.saturating_add(DISPUTE_FEES))?;
    let lib = en.l.lib;
    let obj = OLive { daa: landed, ..tlive(en, *st) };
    // (Review IR26-3: the answer of an end or a row built first, as `super::answer_first`.)
    let dead = on.end_judged(st.kind, tk, &st.stater_key, &st.outs, st.held).is_none();
    let s = script(w, &lib, "KpfStmtDisputeOpen", node)?;
    let pt = answer_first(w, node, en, on, st, tk, &obj, &s, pt, now, dead, &coin)?;
    let named = st.named(pt, tk.rows.len() as i64).ok_or("the statement stands again, and is disputed no more for this point (decision 364 of docs/DESIGN-STAKE-CAP.md)")?;
    let by = st.dispute_by(landed as i64);
    let (b, q) = tb::bilateral_point_asking(&lib, &obj, said, &s, w.funder, named, &hint(on, st, named), payer(w, &coin)).map_err(e)?;
    println!("dispute: the point {named} of the token statement, a bond of {} KAS, by DAA {by}", fmt_kas(st.bond as i128));
    let made = TokenObj::Pointed { on: on.clone(), q, said: said.to_vec(), u };
    let sg = send(w, node, "statement dispute", b, Some(Bound::Land(by)), &lib, &[TMade::Obj(0, made), TMade::Script(1, "KpfStmtDisputePoint")])?;
    kept_dispute(w, node, state, &sg, &lib, &q, (en.l.f.redeem.as_slice(), en.l.f.op), &coin, by);
    state.disputed.push((super::dispute_key(st), pid(on), named));
    state.pending.push((to_hex(&q.hash()), now));
    if cited(on, st, tk, pt) {
        println!("its price is answered with the committee's citation: by the price note of DAA {} of its market (`statement answer --price-note`; the loop's own once it holds one)", st.t0);
        return Ok(None);
    }
    if pt == 0 && dead {
        println!("its end is answered by neither verdict (its numbers pass 64 bits) and no row of it is wrong at its own prices: not answered; the dispute lapses a dispute period after it lands, both bonds back");
        return Ok(None);
    }
    let o = &sg.tx.outputs[0];
    let obj = OLive { s: q, value: o.value, id: o.covenant.map(|c| c.covenant_id), op: TransactionOutpoint { transaction_id: sg.tx.id(), index: 0 }, daa: now.max(0) as u64 };
    let mut change = change_of(w, &sg);
    Ok(answer(w, node, &mut change, &lib, obj, on, said, u, tk, pt, true).err())
}

/// The answer of the point `at` of `obj` on `on`, the one disputed or another that is WRONG (an end, a row, the token row, a token price of 0 by a side's key),
/// built on `coin`: the transaction, its verdict (true: RIGHT), its script. An end by its own script (a withdrawal's,
/// step T3.1, `KpfBiAnswerWithdrawToken`; a close's or a liquidation's by its form's, `tkb::close_answer_of`). A row is
/// opened by the position's chain that hashes to it, whatever its place (review IR26-3): a futures leg's by
/// `KpfStmtAnswerRow`, the root's (the token row) by `KpfBiAnswerPriceToken`, the seed's with no leg. `Err` where no
/// chain of the position opens it.
#[allow(clippy::too_many_arguments)]
fn answer_built_at(w: &Watch, node: &mut N, lib: &[u8; 32], obj: &OLive<Pointed>, on: &TokenPosition, tk: &PosWithdraw, at: i64, coin: &KeyUtxo) -> R<(OBuilt, bool, &'static str)> {
    if at == 0 && tkb::end_answer_of(on, obj.s.st.kind, tk) == "KpfBiAnswerWithdrawToken" {
        // (A withdrawal's end, step T3.1, and a step's: `KpfBiAnswerWithdrawToken`.)
        let s = script(w, lib, "KpfBiAnswerWithdrawToken", node)?;
        let (b, r) = tkb::token_answer_take(lib, obj, on, tk, &s, w.funder, payer(w, coin), None).map_err(e)?;
        return Ok((b, r, "KpfBiAnswerWithdrawToken"));
    }
    if at == 0 {
        let name = tkb::close_answer_of(on);
        let s = script(w, lib, name, node)?;
        let (b, r) = tkb::token_answer_close(lib, obj, on, tk, &s, w.funder, payer(w, coin), None).map_err(e)?;
        return Ok((b, r, name));
    }
    let i = ((at + 1) / 2) as usize;
    let opened = if at % 2 == 1 { on.opening(&tk.rows.get(i - 1).ok_or("the point is beyond the trace")?.g).ok_or("the row carries a chain none of the position's: answer the row after it, or the end")? } else { None };
    match opened {
        Some((prev, k)) if k <= on.x.legs.len() => {
            let s = script(w, lib, "KpfStmtAnswerRow", node)?;
            let (b, r) = tb::bilateral_answer_row(lib, obj, tk, at, &prev, &on.x.legs[k - 1], &s, w.funder, payer(w, coin), None).map_err(e)?;
            Ok((b, r, "KpfStmtAnswerRow"))
        }
        None if at % 2 == 1 => {
            let s = script(w, lib, "KpfStmtAnswerRow", node)?;
            let (b, r) = tb::bilateral_answer_row(lib, obj, tk, at, &[0; 32], &on.x.legs[0], &s, w.funder, payer(w, coin), None).map_err(e)?;
            Ok((b, r, "KpfStmtAnswerRow"))
        }
        _ => {
            let s = script(w, lib, "KpfBiAnswerPriceToken", node)?;
            let (b, r) = tkb::token_answer_point_at(lib, obj, on, tk, &s, None, at, w.funder, payer(w, coin), None).map_err(e)?;
            Ok((b, r, "KpfBiAnswerPriceToken"))
        }
    }
}

/// The answer of the point `at` of `obj` (an end, a row, the token row, a token price of 0 by a side's key) on a
/// coin of the pool, by its exact verdict; `chained`: on the dispute just sent.
#[allow(clippy::too_many_arguments)]
fn answer(w: &Watch, node: &mut N, pool: &mut Vec<KeyUtxo>, lib: &[u8; 32], obj: OLive<Pointed>, on: &TokenPosition, said: &[u8], u: i64, tk: &PosWithdraw, at: i64, chained: bool) -> R<()> {
    let coin = coin_of(w, pool)?;
    let q = obj.s;
    let (b, right, name) = answer_built_at(w, node, lib, &obj, on, tk, at, &coin)?;
    println!("answer{}: the point {at} of the token statement is {}", if chained { ", chained on the dispute" } else { "" }, if right { "RIGHT: the statement stands again" } else { "WRONG: the token position again; half the stater's bond to the funder" });
    let made = if right { TokenObj::Statement { on: on.clone(), st: q.stood(), said: said.to_vec(), u } } else { TokenObj::Position(on.clone()) };
    send(w, node, "statement answer", b, Some(Bound::Before(obj.daa as i64 + q.lapse_age())), lib, &[TMade::Obj(0, made), TMade::Script(1, name)]).map(|_| ())
}

/// Duty 2 (Z7, as `bwatch::shield`): a point of a wrong token statement disputed that is not the one it is wrong at: its
/// wrong point `pt` (an end, a row, or a price by the note that proves it: decision 357 of docs/DESIGN-STAKE-CAP.md)
/// answered WRONG within that dispute.
#[allow(clippy::too_many_arguments)]
fn shield(w: &Watch, node: &mut N, pool: &mut Vec<KeyUtxo>, en: &TEntry, on: &TokenPosition, q: &Pointed, said: &[u8], u: i64, tk: &PosWithdraw, pt: i64) -> R<()> {
    if cited(on, &q.st, tk, pt) {
        let i = (pt / 2) as usize;
        let row = tk.rows.get(i.wrapping_sub(1)).ok_or_else(|| format!("the wrong point {pt} is no leg's price"))?;
        let want = Want { a: row.a, up: up_at(on, &q.st, i), g_bps: on.x.t.g_bps, right: false };
        println!("{}", price_answer(w, node, pool, en, on, q, said, u, tk, pt, &|right| !right, want, &mut || false)?);
        return Ok(());
    }
    let coin = coin_of(w, pool)?;
    let lib = en.l.lib;
    let obj = tlive(en, *q);
    let (b, right, name) = answer_built_at(w, node, &lib, &obj, on, tk, pt, &coin)?;
    if right {
        return Err(format!("the point {pt} is not wrong after all"));
    }
    println!("answer: the shield's wrong point {pt} of the token statement is WRONG: the token position again; half the stater's bond to the funder");
    send(w, node, "statement answer", b, Some(Bound::Before(obj.daa as i64 + q.lapse_age())), &lib, &[TMade::Obj(0, TokenObj::Position(on.clone())), TMade::Script(1, name)]).map(|_| ())
}

/// Reviews IR26-3 and IR26-5, as `super::answer_first`: the point the loop disputes of `st`, its answer built first
/// against the dispute as it will stand (built on `obj` with `s`, not sent). `pt` where it is a price a citation
/// answers, the end no verdict answers (it lapses), or an end or a row whose answer is built WRONG within a node's
/// standard masses; an end's answer past them has its first wrong row disputed instead, where that row's answer is WRONG
/// within them; point 0 where the answer is not built or is RIGHT and the end is `dead` (it lapses); `Err` otherwise,
/// the dispute not sent.
#[allow(clippy::too_many_arguments)]
fn answer_first(w: &Watch, node: &mut N, en: &TEntry, on: &TokenPosition, st: &Statement, tk: &PosWithdraw, obj: &OLive<Statement>, s: &LibScript, pt: i64, now: i64, dead: bool, coin: &KeyUtxo) -> R<i64> {
    if cited(on, st, tk, pt) || (pt == 0 && dead) {
        return Ok(pt);
    }
    let lib = en.l.lib;
    let asked = |p: i64| -> R<OLive<Pointed>> {
        let named = st.named(p, tk.rows.len() as i64).unwrap_or(p);
        let (b, q) = tb::bilateral_point_asking(&lib, obj, &tk.said(), s, w.funder, named, &hint(on, st, named), payer(w, coin)).map_err(e)?;
        let o = &b.tx.outputs[0];
        Ok(OLive { s: q, value: o.value, id: o.covenant.map(|c| c.covenant_id), op: TransactionOutpoint { transaction_id: b.tx.id(), index: 0 }, daa: now.max(0) as u64 })
    };
    let heavy = |b: &kpf_protocol::oracle_build::OBuilt| super::over_standard(w, b);
    let why = match answer_built_at(w, node, &lib, &asked(pt)?, on, tk, pt, coin) {
        Ok((b, false, _)) => match heavy(&b) {
            None => return Ok(pt),
            Some(x) if pt == 0 => {
                if let Some(r) = on.wrong_row(st.kind, tk) {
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

/// Duty 2: a disputed price (a futures leg's or the token's) answered with the committee's price note of its market at
/// the statement's time (`cited_for`: cited, or written first from the members' signed prices or posts), by
/// `KpfBiAnswerPriceToken`; sent only where `allow` takes the citation's verdict, and RIGHT where `due` says it may
/// land. `at`: the point disputed, or another price that is wrong.
#[allow(clippy::too_many_arguments)]
fn price_answer(w: &Watch, node: &mut N, pool: &mut Vec<KeyUtxo>, en: &TEntry, on: &TokenPosition, q: &Pointed, said: &[u8], u: i64, tk: &PosWithdraw, at: i64, allow: &dyn Fn(bool) -> bool, want: Want, due: &mut dyn FnMut() -> bool) -> R<String> {
    let st = q.st;
    let i = (at / 2) as usize;
    let leg = leg_of(on, i).ok_or("the point is no leg's price")?;
    let lib = en.l.lib;
    let (copy, cited) = match cited_for(w, node, pool, &lib, &leg, st.t0, &en.path, want)? {
        Ok(c) => c,
        Err(said) => return Ok(said),
    };
    let s = script(w, &lib, "KpfBiAnswerPriceToken", node)?;
    let coin = coin_of(w, pool)?;
    let (b, right) = tkb::token_answer_point_at(&lib, &tlive(en, *q), on, tk, &s, Some((&copy, &cited)), at, w.funder, payer(w, &coin), None).map_err(e)?;
    if !allow(right) {
        return Err(format!("the committee's price note answers it {}, which is not the loop's to send", if right { "RIGHT" } else { "WRONG" }));
    }
    if right && !due() {
        return Ok(format!("the committee's price note of DAA {} proves the price of {} RIGHT", st.t0, en.path));
    }
    let made = if right { TokenObj::Statement { on: on.clone(), st: q.stood(), said: said.to_vec(), u } } else { TokenObj::Position(on.clone()) };
    send(w, node, "statement answer", b, Some(Bound::Before(en.l.f.daa.unwrap_or(0) as i64 + q.lapse_age())), &lib, &[TMade::Obj(0, made), TMade::Script(1, "KpfBiAnswerPriceToken"), TMade::Script(2, "KpfPriceCite")])?;
    Ok(format!("answer: the {} of {} (point {}) by the committee's price note of DAA {}: {}", if i == on.x.legs.len() + 1 { "token's price" } else { "price" }, en.path, at, st.t0, if right { "RIGHT: the statement stands again" } else { "WRONG: the token position again; half the stater's bond to the funder" }))
}

/// Duty 2: a disputed point nobody answered lapses (both bonds back, the position again), a dispute that landed late is
/// dismissed (the statement again).
#[allow(clippy::too_many_arguments)]
fn lapse_or_dismiss(w: &Watch, node: &mut N, pool: &mut Vec<KeyUtxo>, en: &TEntry, on: &TokenPosition, q: &Pointed, said: &[u8], u: i64, landed: u64, dismiss: bool) -> R<()> {
    let coin = coin_of(w, pool)?;
    let lib = en.l.lib;
    let obj = OLive { daa: landed, ..tlive(en, *q) };
    if dismiss {
        let s = script(w, &lib, "KpfStmtDisputeDismiss", node)?;
        let b = tb::bilateral_dismiss(&lib, &obj, &s, w.funder, payer(w, &coin)).map_err(e)?;
        println!("dismiss: the dispute of the token statement landed after the last time to dispute");
        send(w, node, "statement dismiss", b, None, &lib, &[TMade::Obj(0, TokenObj::Statement { on: on.clone(), st: q.dismissed(), said: said.to_vec(), u }), TMade::Script(1, "KpfStmtDisputePoint")]).map(|_| ())
    } else {
        let s = script(w, &lib, "KpfStmtDisputeLapse", node)?;
        let b = tb::bilateral_lapse(&lib, &obj, &s, payer(w, &coin)).map_err(e)?;
        println!("lapse: nobody answered the point {} of the token statement within the period: the token position again, both bonds back", q.point);
        send(w, node, "statement lapse", b, Some(Bound::Race), &lib, &[TMade::Obj(0, TokenObj::Position(on.clone())), TMade::Script(1, "KpfStmtDisputePoint")]).map(|_| ())
    }
}

/// Duty 3: a token statement that stood applied: its payments, and its vault note under the registry's id; on the 249
/// form the note of the side behind at the statement's place, its file written as a file of that form (the reserve's
/// owner's loop applies it to its reserve).
#[allow(clippy::too_many_arguments)]
fn apply(w: &Watch, node: &mut N, pool: &mut Vec<KeyUtxo>, en: &TEntry, on: &TokenPosition, st: &Statement, said: &[u8], u: i64, landed: u64) -> R<()> {
    let coin = coin_of(w, pool)?;
    let lib = en.l.lib;
    let s = script(w, &lib, kpf_protocol::split::apply_part(&st.outs.bytes()), node)?;
    let b = tb::bilateral_apply(&lib, &OLive { daa: landed, ..tlive(en, *st) }, &s, payer(w, &coin)).map_err(e)?;
    if on.goes_on(st.kind, said) {
        // (A withdrawal, step T3.1, or a step: the token position as it goes on, or the plain one and the vault note where
        // the token leg left; of a step the note of a part of the vault where units went.)
        println!("apply: {} stood its dispute period ({})", en.path, if w.me.contains(&st.stater_key) { "your own" } else { "the counterparty's: a statement left unapplied freezes the position" });
        let made = crate::token_cmds::take_made(on, st, said, &b.tx, &lib, w.net)?;
        return send(w, node, "statement apply", b, None, &lib, &made).map(|_| ());
    }
    let note = on.vault_note(u);
    let spk = hash_spk(&lib, &note.hash());
    let at = b.tx.outputs.iter().position(|o| o.script_public_key == spk).ok_or("the apply writes no vault note: not a token statement's")?;
    println!("apply: {} stood its dispute period ({}); its vault note pays {u} units to {} and {} back to {}", en.path, if w.me.contains(&st.stater_key) { "your own" } else { "the counterparty's: a statement left unapplied freezes the position" }, p2pk_address(&note.to, w.net), on.tl.amount - u, p2pk_address(&note.owner, w.net));
    let mut made = vec![TMade::Obj(at, TokenObj::Note(note)), TMade::Script(1, "KpfStmtApply")];
    if on.on_249() {
        let n = crate::token_cmds::stated_note(on, st, said).ok_or("the statement's first entry is not the note of its end")?;
        println!("its note of side {}'s reserve asks {} KAS and brings it {} KAS: the reserve's owner applies it (`reserve apply-note`)", side_word(n.side), fmt_kas(n.asked as i128), fmt_kas(st.outs.list()[0].value as i128));
        made.push(TMade::Bil(0, BilateralObj::Either(kpf_protocol::either::EitherObj::Note { n, legs: on.x.legs.clone(), fees: vec![] })));
    }
    send(w, node, "statement apply", b, None, &lib, &made).map(|_| ())
}

/// Duty 3: a token statement on a watched position that landed beyond its max delay voided (`KpfStmtVoid`, shown the
/// token position it binds: `token_build::token_void`): nobody disputes or applies it, and while it stands the position
/// is held. Late before its stater may state again, the funder has 0.1 KAS, a quarter of the rest of the stake goes to
/// the other side's margin and the stater has the rest; later, half the stake to the funder and half burned; the token
/// position again, its token leg kept. Sent again each round; said after `VOID_ROUNDS` rounds.
#[allow(clippy::too_many_arguments)]
fn void_late(w: &Watch, node: &mut N, state: &mut State, pool: &mut Vec<KeyUtxo>, en: &TEntry, on: &TokenPosition, st: &Statement, landed: u64, now: i64, alarms: &mut Vec<String>) -> R<()> {
    let h = to_hex(&st.hash());
    match state.voided.iter_mut().find(|(x, _, _)| *x == h) {
        Some(v) => {
            v.2 += 1;
            if v.2 >= VOID_ROUNDS {
                alarms.push(format!("the void of {} was first sent at DAA {} and has not landed in {} rounds: the late token statement holds the position; the loop sends it again each round. A node that holds the first void refuses another of the same coin: wait for it, or `statement void --statement FILE --fee-rate N` from another funder", en.path, v.1, v.2));
            }
        }
        None => state.voided.push((h, now, 0)),
    }
    let coin = coin_of(w, pool)?;
    let lib = en.l.lib;
    let s = script(w, &lib, "KpfStmtVoid", node)?;
    let (b, after) = tkb::token_void(&lib, &OLive { daa: landed, ..tlive(en, *st) }, on, &s, w.funder, payer(w, &coin)).map_err(e)?;
    println!("void: {} landed at DAA {landed}, beyond its max delay (its time {} and {} DAA): nobody disputes or applies it; {}; the token position again, its token leg kept", en.path, st.t0, st.max_delay, crate::reserve_cmds::void_told(st, landed, &on.shown()));
    // (Where the loop's own key or its funder stated it, a void races nothing a late landing loses: at the relay floor
    // (T35-1). Another's holds the position: its void pays the node's estimate, to land soon (review T36-2).)
    let bound = (!w.me.contains(&st.stater_key) && st.stater_key != w.funder).then_some(Bound::Before(now + VOID_SOON));
    send(w, node, "statement void", b, bound, &lib, &[TMade::Obj(0, TokenObj::Position(after)), TMade::Script(1, "KpfStmtVoid")]).map(|_| ())
}

/// The leg a note of a vault is of: a vault note's, or the note of a part's.
fn noted(o: &TokenObj) -> Option<&kpf_protocol::token::TokenLeg> {
    match o {
        TokenObj::Note(n) => Some(&n.leg),
        TokenObj::Part(n) => Some(&n.leg),
        _ => None,
    }
}

/// Of the folder's notes of the vault that `en` is a note of, the one the vault pays next: the one of its own amount
/// (docs/DESIGN-H3-H4.md, 3.4: a vault pays its notes in the order they were written, whoever they pay). `en` itself where
/// the vault is not in the folder. `None`: the vault stands at another amount and the note of it is not in the folder.
fn next_of<'a>(all: &'a [TEntry], en: &'a TEntry) -> Option<&'a TEntry> {
    let leg = noted(&en.l.obj)?;
    let at: Vec<i64> = all.iter().filter(|v| v.l.f.covenant_id.as_bytes() == leg.vault).filter_map(|v| if let TokenObj::Vault(x) = &v.l.obj { Some(x.amount) } else { None }).collect();
    if at.is_empty() || at.contains(&leg.amount) {
        return Some(en);
    }
    all.iter().find(|o| noted(&o.l.obj).is_some_and(|l| l.vault == leg.vault && at.contains(&l.amount)))
}

/// Duty 4: the note `en` of a vault paid (its end's, or a part's of a step), the vault and the vault's tokens found in the
/// folder. `Ok(false)`: one of them is not there (said).
fn pay(w: &Watch, node: &mut N, pool: &mut Vec<KeyUtxo>, all: &[TEntry], en: &TEntry, alarms: &mut Vec<String>) -> R<bool> {
    let Some(leg) = noted(&en.l.obj) else { return Ok(false) };
    let vault = all.iter().find(|v| matches!(&v.l.obj, TokenObj::Vault(x) if x.amount == leg.amount) && v.l.f.covenant_id.as_bytes() == leg.vault);
    let Some(vault) = vault else {
        alarms.push(format!("the vault note {} is not paid: its vault (the id {}...) is not in the folder (the file `position deposit-token` wrote, `-out2-vault.json`)", en.path, &to_hex(&leg.vault)[..16]));
        return Ok(false);
    };
    let TokenObj::Vault(v) = &vault.l.obj else { return Ok(false) };
    // (The vault's tokens: the holding owned by its id, of its token and amount; never the token side's change, which a
    // deposit writes beside it: docs/LIVE-39.md, its third note.)
    let held = holdings(w).into_iter().find(|(_, t)| t.s.scheme == kpf_protocol::kob::SCHEME_COVID && t.s.owner == leg.vault && t.s.amount == v.amount && t.id.map(|h| h.as_bytes()) == Some(v.token.id));
    let Some((tpath, tokens)) = held else {
        alarms.push(format!("the vault note {} is not paid: the vault's tokens (a holding owned by the vault's id {}..., {} units) are not in the folder (the file `position deposit-token` wrote, `-out3-tokens.json`)", en.path, &to_hex(&leg.vault)[..16], v.amount));
        return Ok(false);
    };
    let lib = en.l.lib;
    let coin = coin_of(w, pool)?;
    if let TokenObj::Part(n) = &en.l.obj {
        let s = script(w, &lib, "KpfBiPayVaultPart", node)?;
        let (b, p) = tkb::token_pay_part(&lib, &tlive(vault, *v), &tlive(en, *n), &tokens, &s, tkb::part_coins(n, &w.funder), payer(w, &coin)).map_err(e)?;
        println!("vault pay: {} ({} of {tpath}): {} units to {} for a step; the vault goes on with {}", en.path, vault.path, n.v, p2pk_address(&n.to, w.net), p.vault.amount);
        let made = vec![TMade::Tokens(0, p.paid), TMade::Script(1, "KpfBiPayVaultNote"), TMade::Tokens(2, p.custody), TMade::Obj(3, TokenObj::Vault(p.vault))];
        send(w, node, "vault pay", b, None, &lib, &made)?;
        return Ok(true);
    }
    let TokenObj::Note(n) = &en.l.obj else { return Ok(false) };
    let s = script(w, &lib, "KpfBiPayVaultWhole", node)?;
    let (b, states) = tkb::token_pay_vault(&lib, &tlive(vault, *v), &tlive(en, *n), &tokens, &s, payer(w, &coin)).map_err(e)?;
    println!("vault pay: {} ({} of {tpath}): {} units to {}, {} back to {}; the vault ends", en.path, vault.path, n.u, p2pk_address(&n.to, w.net), n.leg.amount - n.u, p2pk_address(&n.owner, w.net));
    let made: Vec<TMade> = states.into_iter().enumerate().map(|(k, s)| TMade::Tokens(if k == 0 { 0 } else { 2 }, s)).chain(std::iter::once(TMade::Script(1, "KpfBiPayVaultNote"))).collect();
    send(w, node, "vault pay", b, None, &lib, &made)?;
    Ok(true)
}

/// The loop's duties on the folder's token objects (the module's 1 to 4), after the bilateral positions'.
#[allow(clippy::too_many_arguments)]
pub(super) fn duties(w: &Watch, node: &mut N, state: &mut State, pool: &mut Vec<KeyUtxo>, _others: &[Entry], now: i64, alarms: &mut Vec<String>, unfinished: &mut Vec<String>, retry: &mut Vec<u64>, wrong: &mut HashMap<String, (String, String)>) {
    let (all, unread) = folder(w);
    for u in &unread {
        alarms.push(format!("a token file of the folder is not read: {u}. A position the loop cannot read is not disputed blind (3.1)"));
    }
    let watch = w.jobs.contains(&"watch");
    let keep = w.jobs.contains(&"keep");
    let salt = state.salt();
    let watched_all: Vec<&TEntry> = all.iter().filter(|en| watched(w, &en.l.obj)).collect();
    if !watched_all.is_empty() {
        println!("{} token object(s) of the watched keys", watched_all.len());
    }
    let later = |st: &Statement, retry: &mut Vec<u64>| {
        if now + RETRY_DAA < st.last_dispute() {
            retry.push((now + RETRY_DAA) as u64);
        }
    };
    // (A token statement the loop disputed stands again by a right answer: marked by that statement, and nothing is
    // stopped, decision 246 of docs/DESIGN-STAKE-CAP.md.)
    for en in &watched_all {
        let TokenObj::Statement { on, st, .. } = &en.l.obj else { continue };
        let (h, stood) = (super::dispute_key(st), to_hex(&st.hash()));
        let Some((_, p, k)) = state.disputed.iter().find(|(a, _, _)| *a == h).cloned() else { continue };
        let by: Vec<String> = en.l.v.get("by").and_then(Value::as_array).map(|v| v.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default();
        if by.iter().any(|n| n == "KpfStmtDisputeDismiss") {
            alarms.push(format!("your dispute of point {k} of the token statement that stands again in {} landed after the last time to dispute and was dismissed: its bond is lost (review IR3-3)", en.path));
        } else if by.iter().any(|n| n.contains("Answer")) {
            super::mark_answered(state, super::Answered { again: stood, form: "token".into(), position: p.clone(), point: k, t0: st.t0, market: super::point_market(&on.x.legs, k), until: now + super::hold::LIE_DAA, alarmed: false, quiet: 0 });
        } else {
            alarms.push(format!("the token statement you disputed (point {k}) stands again in {}: answered right or dismissed; the folder does not say which", en.path));
        }
        state.disputed.retain(|(a, _, _)| *a != h);
    }
    let stands: HashSet<String> = all.iter().filter_map(|en| match &en.l.obj {
        TokenObj::Statement { st, .. } => Some(to_hex(&st.hash())),
        TokenObj::Frozen { .. } => en.l.obj.frozen().map(|f| to_hex(&f.st.hash())),
        _ => None,
    }).collect();
    super::answered_kept(w, state, "token", now, &stands, alarms);
    hold_duties(w, node, pool, &all, now, alarms, unfinished, retry);
    let disputing: HashSet<TransactionOutpoint> = state.unwaited.iter().filter_map(crate::ocmds::Unwaited::from_json).filter_map(|u| u.on.map(|(_, o)| o)).collect();
    // ---- 1: the other side's wrong token statements disputed.
    if watch {
        for en in &watched_all {
            let TokenObj::Statement { on, st, said, u } = &en.l.obj else { continue };
            if w.me.contains(&st.stater_key) && !guards_other(&w.me, w.funder, &on.x.a_key, &on.x.b_key, &st.stater_key) {
                continue;
            }
            let Some(tk) = PosWithdraw::read(said) else { continue };
            let Some(landed) = en.l.f.daa else {
                alarms.push(format!("a token statement on your position has no landing in its file ({}): give --node, or its DAA", en.path));
                continue;
            };
            if !st.in_time(landed) || disputing.contains(&en.l.f.op) {
                continue;
            }
            let (pt, why) = match judged(w, on, st, &tk) {
                Ok(Some(v)) => v,
                Ok(None) => continue,
                // (Review IR26-1: a statement whose judging failed is never applied by the loop.)
                Err(x) if x.failed => {
                    super::failed_kept(&x, &en.path, st, to_hex(&st.hash()), wrong, alarms);
                    later(st, retry);
                    continue;
                }
                Err(x) => {
                    alarms.push(format!("{} on your token position ({}): {x}", kind_word(st.kind), en.path));
                    later(st, retry);
                    continue;
                }
            };
            println!("WRONG: {} of a token position by side {} of DAA {}: {why} (point {pt})", kind_word(st.kind), side_word(stater_of(st.kind, tk.side)), st.t0);
            let judged = format!("{why} (point {pt})");
            let key = to_hex(&st.hash());
            // (Decision 215: not disputed again where it stands again; decision 246: nothing else held back.)
            if let Some(why) = super::stands_again_said(st, pt, tk.rows.len()) {
                println!("{}: {why}", en.path);
                wrong.insert(key, (judged, format!("not disputed: {why}")));
                continue;
            }
            if let Some(x) = over_bond_max(w, pt, st.bond) {
                alarms.push(format!("not disputed: {x}: the lie takes the token position's margin unless somebody disputes it by DAA {}", st.dispute_by(landed as i64)));
                wrong.insert(key, (judged, format!("not disputed: {x}")));
                continue;
            }
            let by = st.dispute_by(landed as i64);
            if now >= by || landed as i64 >= by {
                alarms.push(format!("not disputed: the last time to dispute it, DAA {by}, is past: a dispute is dismissed"));
                wrong.insert(key, (judged, format!("not disputed: the last time to dispute it, DAA {by}, is past")));
                continue;
            }
            let done = match dispute(w, node, state, pool, en, on, st, said, *u, &tk, landed, pt, now) {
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
    // ---- 2: disputed token statements on the watched positions.
    if watch || keep {
        for en in &watched_all {
            let TokenObj::Pointed { on, q, said, u } = &en.l.obj else { continue };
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
                    if let Err(x) = lapse_or_dismiss(w, node, pool, en, on, q, said, *u, landed, true) {
                        alarms.push(format!("the dismiss of {} was not sent: {x}", en.path));
                        unfinished.push(format!("the dismiss of {}", en.path));
                    }
                }
                continue;
            }
            // (Decision 260: lapsed in the round it may be.)
            if lapse_from(q, landed as i64) <= now {
                if keep {
                    if let Err(x) = lapse_or_dismiss(w, node, pool, en, on, q, said, *u, landed, false) {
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
            // (Review IR26-1: a statement whose judging failed has no verdict: none of its ends or rows is answered.)
            if let Err(x) = verdict.as_ref() {
                if x.failed && !ours_stated && !cited(on, st, &tk, q.point) {
                    alarms.push(format!("a disputed token statement on your position ({}): {x}; its point {} is not answered by the loop, and lapses unanswered by DAA {}", en.path, q.point, landed as i64 + q.lapse_age()));
                    continue;
                }
            }
            let point: Option<Result<bool, ()>> = (!cited(on, st, &tk, q.point)).then(|| super::unpanicked(|| exact(on, st, &tk, q.point)).ok().flatten().ok_or(()));
            // (Decision 357 of docs/DESIGN-STAKE-CAP.md: whoever disputed it and whichever point it named, a wrong statement
            // is answered WRONG at the point it is wrong at, but where the point disputed is itself answered WRONG below.)
            if let Some(pt) = wrong_at.filter(|p| !ours_stated && *p != q.point) {
                let named_wrong = match &point {
                    Some(v) => *v == Ok(false),
                    None => {
                        let i = (q.point / 2) as usize;
                        leg_of(on, i).zip(tk.rows.get(i.wrapping_sub(1))).is_some_and(|(leg, row)| committee_price(w, &leg, st.t0).is_ok_and(|h| held_verdict(&h, on, st, i, row.a) == Some(false)))
                    }
                };
                if !named_wrong {
                    println!("a SHIELD: the point {} of a wrong token statement is disputed ({}): its wrong point {pt} is answered WRONG within that dispute (Z7)", q.point, if q.disputer == st.stater_key { "by its own stater" } else { "by another key" });
                    if let Err(x) = shield(w, node, pool, en, on, q, said, *u, &tk, pt) {
                        alarms.push(format!("the shield of {} was not countered: {x}", en.path));
                        unfinished.push(format!("the shield of {}", en.path));
                        retry.extend(super::answer_retry(now, landed as i64 + kpf_protocol::thin::RIGHT_AGE));
                    }
                    continue;
                }
            }
            match point {
                // An end, a row, the token row or a token price of 0 by a side's key: its verdict known here.
                Some(Ok(true)) if allow(true) && !super::right_due(&en.path, q, landed as i64, now, retry) => {
                    if ours_stated {
                        super::notes_ready(w, node, pool, &en.l.lib, st.t0, &en.path, on.x.t.g_bps, &prices_of(on, st, &tk));
                    }
                }
                Some(Ok(v)) if allow(v) => {
                    if v && !ours_stated {
                        println!("a right point {} of the other side's token statement is disputed by {} ({}): answered RIGHT (item 9)", q.point, if q.disputer == st.stater_key { "its own key, which holds the position off" } else { "another key" }, en.path);
                    }
                    if let Err(x) = answer(w, node, pool, &en.l.lib, tlive(en, *q), on, said, *u, &tk, q.point, false) {
                        alarms.push(format!("the answer of {} was not sent: {x}", en.path));
                        unfinished.push(format!("the answer of {}", en.path));
                    }
                }
                // (A right point of a statement the loop could not judge whole.)
                Some(Ok(true)) if !ours_stated => {
                    if let Err(x) = &verdict {
                        alarms.push(format!("a disputed token statement on your position ({}): {x}", en.path));
                        later(st, retry);
                    }
                }
                Some(Ok(_)) => {}
                // (An end or a row no verdict answers, or a panic caught: not answered; it lapses.)
                Some(Err(())) => println!("the point {} of {} is answered by neither verdict (its numbers pass 64 bits, or a chain none of the position's): not answered; it lapses at DAA {}, both bonds back", q.point, en.path, landed as i64 + q.lapse_age()),
                // A price: the committee's price note the loop holds or writes.
                None => {
                    let i = (q.point / 2) as usize;
                    let (Some(leg), Some(row)) = (leg_of(on, i), tk.rows.get(i.wrapping_sub(1))) else { continue };
                    let up = up_at(on, st, i);
                    match committee_price(w, &leg, st.t0).map(|h| held_verdict(&h, on, st, i, row.a)) {
                        Ok(Some(v)) if allow(v) => match price_answer(w, node, pool, en, on, q, said, *u, &tk, q.point, &allow, Want { a: row.a, up, g_bps: on.x.t.g_bps, right: v }, &mut || super::right_due(&en.path, q, landed as i64, now, retry)) {
                            Ok(s) => println!("{s}"),
                            Err(x) => {
                                alarms.push(format!("the price of {} (point {}) is disputed and not answered: {x}. Unanswered by DAA {} it lapses, both bonds back", en.path, q.point, landed as i64 + q.lapse_age()));
                                // (Decision 248: paced to the answer's deadline; a member's post wakes a round at once.)
                                retry.extend(super::answer_retry(now, landed as i64 + q.lapse_age()));
                            }
                        },
                        Ok(Some(_)) => {}
                        Ok(None) => println!("the price of {} (point {}) is proved neither way by the committee's band: not answered; it lapses at DAA {}, both bonds back", en.path, q.point, landed as i64 + q.lapse_age()),
                        Err(why) => {
                            let wrong_at = verdict.as_ref().ok().and_then(|v| v.as_ref().map(|(p, _)| *p));
                            let would = (ours_stated && !ours_disputed) || (!ours_stated && wrong_at == Some(q.point)) || (!ours_stated && !ours_disputed && whole_right && q.disputer == st.stater_key);
                            if would {
                                alarms.push(format!("the {} of {} (point {}) is disputed and not answered: {why}. Unanswered by DAA {} it lapses, both bonds back", if i == on.x.legs.len() + 1 { "token's price" } else { "price" }, en.path, q.point, landed as i64 + q.lapse_age()));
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
    // ---- 3: token statements that stood applied (never one judged wrong), late ones voided.
    for en in &watched_all {
        let TokenObj::Statement { on, st, u, said } = &en.l.obj else { continue };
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
        if let Err(x) = apply(w, node, pool, en, on, st, said, *u, landed) {
            alarms.push(format!("{} was not applied: {x}", en.path));
            unfinished.push(format!("the application of {}", en.path));
        }
    }
    // ---- 4: the vault notes of the watched keys paid, and first each note of a part that stands before one of them in
    // its vault, whoever it pays (docs/DESIGN-H3-H4.md, decision 421); one note a vault a round.
    let mut paid: HashSet<[u8; 32]> = HashSet::new();
    for own in &watched_all {
        let Some(leg) = noted(&own.l.obj) else { continue };
        let Some(en) = next_of(&all, own) else {
            alarms.push(format!("the vault note {} waits: its vault stands at another amount, and the note of a part that amount is of is not in the folder (`registry sync`, or the other side's file)", own.path));
            continue;
        };
        if !paid.insert(leg.vault) {
            continue;
        }
        if let Err(x) = pay(w, node, pool, &all, en, alarms) {
            alarms.push(format!("the vault note {} was not paid: {x}", en.path));
            unfinished.push(format!("the payment of {}", en.path));
        }
    }
}

/// What duty 6 states of a token position (`liquidation_due`): the side liquidated, the grid time, the market's price
/// and the token's, each moved against the liquidator, and the market's log.
struct Due {
    other: i64,
    t0: i64,
    p: i64,
    pt: i64,
    log: String,
}

/// Duty 6's test on a token position (as `bwatch::liquidation_due`): where the participant's own loop liquidates the
/// other side of `t` (holding `held`), a step of it or the whole (`TokenPosition::liq_or_step`), at the newest grid reading
/// of its one market moved against the liquidator (E5), the token counted at its log's reading of the same grid time
/// held to the cap and moved against the liquidator likewise, its own time come. `Ok(None)`: not due, or not this
/// loop's. `Err((why, at))`: the token's price is not read, said; `at`, when it is looked at again.
fn liquidation_due(w: &Watch, t: &TokenPosition, held: i64, now: i64) -> Result<Option<Due>, (String, Option<u64>)> {
    let x = &t.x;
    let Some(mine) = [SIDE_A, SIDE_B].into_iter().find(|s| x.key_of(*s).is_some_and(|k| w.me.contains(&k) && w.keys.has(&k))) else { return Ok(None) };
    let other = 3 - mine;
    if x.legs.iter().any(|l| l.market != x.legs[0].market) {
        return Err(("a token position of several markets is liquidated by hand (`position liquidate`, one --price a market), not by the loop".into(), None));
    }
    let Some((t0, p, log)) = newest(w, &x.legs[0].market) else { return Ok(None) };
    // (A reading older than the max delay states nothing; the liquidator's own time must have come.)
    if now - t0 > x.t.late_daa || t0 < x.time_of(mine).unwrap_or(0) {
        return Ok(None);
    }
    let key = x.key_of(mine).expect("a side");
    let p = shade(p, KIND_POSITION_LIQUIDATE, other, &x.legs[0], x.t.g_bps);
    let prices = vec![p; x.legs.len()];
    let due_at = |pt: i64| {
        if t.on_249() {
            return t.bound_by(KIND_POSITION_LIQUIDATE, other, t0, &key).ended(KIND_POSITION_LIQUIDATE, other, 0, &t.trace_at(&prices, pt, t0), &key).is_some();
        }
        !t.on_its_line(other, &prices, pt, t0)
    };
    // (At a token price of 0 the token counts nothing: a side that stands so stands at any price of it, and no log of the
    // token is asked.)
    if held < t.pot() + kpf_protocol::token::VAULT_VALUE || !due_at(0) {
        return Ok(None);
    }
    let Some(tlog) = log_of(w, &t.tl.market) else {
        return Err((format!("the token's market {} has no log (--feed-log {}=FILE, the token's log of `tools/feed/kob_token.py`): the position is not looked at for a liquidation, its token counting in side {}'s standing", &to_hex(&t.tl.market)[..16], to_hex(&t.tl.market), side_word(t.tl.side)), None));
    };
    let read = match crate::token_cmds::token_feed_at(tlog, t0) {
        Ok(r) => r,
        Err(_) => {
            let text = std::fs::read_to_string(tlog).unwrap_or_default();
            let passed = text.lines().rev().take(200).filter_map(crate::next_grid::reading_any).any(|(k, _)| k > t0);
            let again = (now + RETRY_DAA <= t0 + x.t.late_daa && !passed).then_some((now + RETRY_DAA) as u64);
            return Err((format!("the token's log {tlog} has no reading of the grid time {t0}{}: the token position is not liquidated at it", if passed { ", and has passed it" } else { " yet (looked at again soon)" }), again));
        }
    };
    let pt = shade_up(t.tl.p_star(read), up_of(t, &key), &t.tl.as_xleg(), x.t.g_bps);
    Ok(due_at(pt).then_some(Due { other, t0, p, pt, log }))
}

/// Duty 6 on the watched token positions (job liquidate): the other side stepped or liquidated where `liquidation_due`
/// finds it below its maintenance less the tolerance, its token counted (`position liquidate` of the token position, the
/// side's key, `--token-price` the token's reading). Not waited for: the next round looks at it (review T36-3).
pub(super) fn liquidations(w: &Watch, now: i64, alarms: &mut Vec<String>, retry: &mut Vec<u64>) {
    let (all, _) = folder(w);
    for en in all.iter().filter(|en| watched(w, &en.l.obj)) {
        let TokenObj::Position(t) = &en.l.obj else { continue };
        match liquidation_due(w, t, en.l.f.amount as i64, now) {
            Ok(None) => {}
            Ok(Some(d)) => {
                if let Err(x) = liquidate(w, en, t, &d, now) {
                    alarms.push(format!("the liquidation of {} was not sent: {x}", en.path));
                }
            }
            Err((why, Some(at))) => {
                println!("{why} ({})", en.path);
                retry.push(at);
            }
            Err((why, None)) => alarms.push(format!("{why} ({})", en.path)),
        }
    }
}

/// The bonds the loop stakes on token statements through other keys' tickets, not yet applied (as `staked_on_exits`).
pub(super) fn staked_on_exits(w: &Watch) -> i64 {
    folder(w).0.iter().filter_map(|en| match &en.l.obj {
        TokenObj::Statement { on, st, .. } => Some((on, *st)),
        TokenObj::Pointed { on, q, .. } => Some((on, q.st)),
        _ => None,
    }).filter(|(on, st)| super::loop_key(w, &st.stater_key) && on.x.key_of(SIDE_A) != Some(st.stater_key) && on.x.key_of(SIDE_B) != Some(st.stater_key)).map(|(_, st)| st.bond).sum()
}

/// Duty 9 on the token positions of both margins (docs/GOAL-COVERAGE.md, H1; as `opt::ticket_exits`): each ticket of the
/// folder that fits one and whose trigger holds is executed through it, closing the whole at the ticket's line and the
/// token at its log's reading of the same grid time; by a key of no side, another key's within `budget` KAS of bonds; the
/// loop's own, where it has no key of no side, by the side's own close. Then the sides of the loop's keys with none, at
/// the folder's levels that keep nothing (a ticket parts no token position).
#[allow(clippy::too_many_arguments)]
pub(super) fn ticket_exits(w: &Watch, tickets: &[(String, kpf_protocol::exit::ExitNote)], levels: &[crate::exit_cmds::Levels], base: &[&str], bonds: &mut i64, budget: i64, now: i64) -> super::opt::TicketExits {
    use crate::exit_cmds as xc;
    use kpf_protocol::thin::KIND_POSITION_CLOSE;
    let mut r = super::opt::TicketExits::default();
    let (all, _) = folder(w);
    let mine = |k: &[u8; 32]| w.me.contains(k) && w.keys.has(k);
    let mut closing: Vec<String> = vec![];
    for (path, tk) in tickets {
        for en in &all {
            let (t, stands) = match &en.l.obj {
                TokenObj::Position(t) => (t, true),
                TokenObj::Statement { on, .. } | TokenObj::Pointed { on, .. } => (on, false),
                _ => continue,
            };
            let Some(n) = (if t.on_249() { None } else { tk.on_183(&t.x) }) else { continue };
            r.live.insert(path.clone());
            // (Audit A24B-2: one placed before the tokens entered lives on, and closes legs it does not name. The loop
            // executes none of these, and says to its owner that any other key may.)
            if t.x.legs.len() > 1 {
                if stands && mine(&n.key) {
                    r.failed.push(format!("your ticket {path} on {}: {}: cancel it (`position exit --cancel --ticket FILE --position FILE`)", en.path, crate::token_exit::ONE_LEG));
                }
                continue;
            }
            if !stands || closing.contains(&en.path) || r.spent.contains(path) || w.rt.spent.borrow().contains(&en.l.f.op) {
                continue;
            }
            let k = n.k as usize - 1;
            let (t0, read) = match super::readings_at(w, &t.x.legs, n.k as usize) {
                Ok(Some(x)) => x,
                Ok(None) => continue,
                Err(why) => {
                    println!("exits: the ticket {path} waits: {why}");
                    continue;
                }
            };
            if now - t0 > t.x.t.late_daa || t0 < t.x.time_of(n.side).unwrap_or(0) {
                continue;
            }
            let g = t.x.t.g_bps;
            let room = super::spread_known(w, &t.x.legs[k], g).0 - super::band_width_bps(w, &t.x.legs[k], t0);
            let line = xc::executed_at(&n, read[k], t0, g, room);
            if line.is_none() && !(mine(&n.key) && xc::own_crossed(&n, read[k], t0)) {
                continue;
            }
            let pt = match log_of(w, &t.tl.market).map(|f| crate::token_cmds::token_feed_at(f, t0)) {
                Some(Ok(p)) => t.tl.p_star(p),
                Some(Err(x)) => {
                    println!("exits: the ticket {path} on {} waits for its token's price: {x}", en.path);
                    continue;
                }
                None => {
                    r.failed.push(format!("the ticket {path} on {} is past its level and is not executed: the token's market {} has no log (--feed-log {}=FILE)", en.path, &to_hex(&t.tl.market)[..16], to_hex(&t.tl.market)));
                    continue;
                }
            };
            let side_key = t.x.key_of(SIDE_A) == Some(w.funder) || t.x.key_of(SIDE_B) == Some(w.funder);
            let by = if side_key { w.executor.as_ref().map(|(k, f)| (*k, Some(f.clone()))) } else { Some((w.funder, None)) };
            if let (Some(at), Some((by, file))) = (line, by) {
                let prices: Vec<i64> = t.x.legs.iter().zip(&read).map(|(l, a)| if l.market == t.x.legs[k].market { at } else { *a }).collect();
                let bond = t.bond_of(stater_of(KIND_POSITION_CLOSE, n.side));
                // (Judged as `position exit --execute` builds it: a side whose coins cannot pay the ticket's fee is closed
                // by its own key alone.)
                match super::unpanicked(|| t.end_by(KIND_POSITION_CLOSE, n.side, &prices, pt, t0, en.l.f.amount as i64, by, Some(n.fee))) {
                    Ok(Ok(_)) => {
                        if !mine(&n.key) && *bonds + bond > budget {
                            println!("exits: another key's ticket {path} is past its level: not executed this round, its bond {} KAS beyond what is left of --exit-bonds {} KAS", fmt_kas(bond as i128), fmt_kas(budget as i128));
                            continue;
                        }
                        if !mine(&n.key) && !super::registry_known(w, &super::folder(w).0, &en.l.lib, &en.l.f.covenant_id, path) {
                            continue;
                        }
                        println!("exits: {} ticket {path} of side {} of the token position {} is past its level or its time (grid time {t0}): closed through it at {} KAS, the token at {} KAS", if mine(&n.key) { "your" } else { "another key's" }, side_word(n.side), en.path, fmt_kas(at as i128), fmt_kas(pt as i128));
                        let mut b = w.a.with_only(base);
                        b.set("token-price", &format!("{pt}s"));
                        match xc::execute_other(&b, path, &en.path, &prices, t0, super::script_file(w, "KpfBiStateToken"), file.as_deref()) {
                            Ok(()) => {
                                if !mine(&n.key) {
                                    *bonds += bond;
                                }
                                closing.push(en.path.clone());
                                r.spent.push(path.clone());
                                if file.is_some() {
                                    w.rt.executed.set(w.rt.executed.get().max(t0 + t.x.t.late_daa + 4 * t.x.dispute_period));
                                }
                            }
                            Err(x) => r.failed.push(format!("the ticket {path} on {} was not executed: {x}", en.path)),
                        }
                        continue;
                    }
                    Ok(Err(why)) => println!("exits: the ticket {path} on {} is past its level and is not executed through it: {why}", en.path),
                    Err(x) => {
                        r.failed.push(format!("the ticket {path} on {}: {x}", en.path));
                        continue;
                    }
                }
            }
            if !(mine(&n.key) && xc::own_crossed(&n, read[k], t0)) || t.x.legs.iter().any(|l| l.market != t.x.legs[0].market) {
                continue;
            }
            println!("exits: your ticket {path} of side {} of the token position {} is crossed at {} KAS (grid time {t0}): your own close, at once", side_word(n.side), en.path, fmt_kas(read[k] as i128));
            let mut b = w.a.with_only(base);
            b.command = "position close".into();
            b.set("position", &en.path);
            b.set("side", if n.side == SIDE_A { "a" } else { "b" });
            b.set("price", &format!("{}s", shade(read[k], KIND_POSITION_CLOSE, n.side, &t.x.legs[k], g)));
            b.set("token-price", &format!("{pt}s"));
            b.set("t0", &t0.to_string());
            b.set("no-wait", "");
            if let Some(s) = super::script_file(w, "KpfBiStateToken") {
                b.set("script", &s);
            }
            crate::reserve_cmds::picks_anew();
            match crate::token_cmds::state_cmd(&b, KIND_POSITION_CLOSE) {
                Ok(()) => closing.push(en.path.clone()),
                Err(x) => r.failed.push(format!("the close of {} at its ticket {path} was not sent: {x}", en.path)),
            }
        }
    }
    for en in all.iter().filter(|en| !closing.contains(&en.path) && !w.rt.spent.borrow().contains(&en.l.f.op)) {
        let TokenObj::Position(t) = &en.l.obj else { continue };
        if t.on_249() || t.x.legs.len() > 1 {
            continue;
        }
        for side in [SIDE_A, SIDE_B] {
            let Some(key) = t.x.key_of(side).filter(|k| mine(k)) else { continue };
            for (k, id) in xc::ticket_legs(&t.x) {
                let l = t.x.legs[k as usize - 1];
                let name = super::renewal_id(&t.x, side, &key, Some(&id));
                if tickets.iter().any(|(p, x)| !r.spent.contains(p) && x.side == side && x.on_183(&t.x).is_some_and(|n| kpf_protocol::exit::leg_identity(&t.x, n.k).as_deref() == Some(&id[..]))) {
                    r.stand.push(name);
                    continue;
                }
                let long = (l.dir == kpf_protocol::state::LONG) == (side == SIDE_A);
                let Some(lv) = levels.iter().find(|x| x.market == l.market && x.long == long) else { continue };
                let (stop, take) = (if lv.stop_keep == 0 { lv.stop } else { 0 }, if lv.take_keep == 0 { lv.take } else { 0 });
                let (lo, hi) = kpf_protocol::exit::levels(long, (stop > 0).then_some(stop), (take > 0).then_some(take));
                let Ok(hu) = kpf_protocol::exit::ticket_h_183(&t.x, side, k, 0, 0) else { continue };
                if lo == 0 && hi == 0 {
                    continue;
                }
                let n = kpf_protocol::exit::ExitNote { hu, key, side, lo, hi, after: 0, expiry: 0, fee: lv.fee.min(kpf_protocol::exit::fee_cap(t.bond_of(stater_of(KIND_POSITION_CLOSE, side)))), k, keep_lo: 0, keep_hi: 0 };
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

/// Duty 6: the liquidation `d` of the token position of `en`, sent as `position liquidate` sends it.
fn liquidate(w: &Watch, en: &TEntry, t: &TokenPosition, d: &Due, now: i64) -> R<()> {
    let mine = 3 - d.other;
    if t.bond_of(mine) > w.bond_max.get() {
        return Err(format!("its bond is {} KAS, above --bond-max", fmt_kas(t.bond_of(mine) as i128)));
    }
    println!("liquidate: side {} of the token position {} stands below its maintenance less the tolerance at {} KAS, its token counted at {} KAS (grid time {}; now {now})", side_word(d.other), en.path, fmt_kas(d.p as i128), fmt_kas(d.pt as i128), d.t0);
    let mut b = w.a.with_only(&["funder", "funding", "node", "network", "submit", "out-dir", "no-save", "key", "fee-rate", "fee-max"]);
    b.command = "position liquidate".into();
    b.set("position", &en.path);
    b.set("side", if d.other == SIDE_A { "a" } else { "b" });
    b.set("feed-log", &d.log);
    b.set("price", &format!("{}s", d.p));
    b.set("token-price", &format!("{}s", d.pt));
    b.set("t0", &d.t0.to_string());
    // (Not waited for: the round goes on, and the next looks at it. Review T36-3.)
    b.set("no-wait", "");
    if let Some(dir) = w.a.get("scripts") {
        // (A copy of the end's script and one of the cut's: the command takes the one its statement runs.)
        let of = |name: &str| -> Option<String> {
            let want = format!("script-{name}.json");
            std::fs::read_dir(dir).ok()?.flatten().map(|f| f.path().display().to_string()).filter(|p| p.ends_with(&want)).max()
        };
        let both: Vec<String> = [of(tkb::state_of(t)), of("KpfBiStateTokenCut").filter(|_| !t.on_249())].into_iter().flatten().collect();
        if !both.is_empty() {
            b.set("script", &both.join(","));
        }
    }
    crate::reserve_cmds::picks_anew();
    crate::token_cmds::state_cmd(&b, KIND_POSITION_LIQUIDATE)
}

/// The files just written of what a transaction landed at `daa` made: their landing, the chain's.
pub(super) fn landed_at(paths: &[String], daa: u64) -> R<()> {
    for p in paths {
        if let Ok(mut v) = read_json(p) {
            v["daa"] = json!(daa);
            write_json(Path::new(p), &v)?;
        }
    }
    Ok(())
}

/// What `KpfBiDepositToken` made of the bilateral position `l` it spent (the output under the position's id that holds it): the
/// position with the token leg its arguments show, its cooldown written from the position's landing
/// (`token::deposited`), held to the output's script; or `KpfBiDepositTokenBehind` of a position of the 249 form
/// (`token::deposited_behind`). `None` where `tx` is no such deposit of `l`.
pub(crate) fn deposited_of(tx: &Transaction, l: &Loaded) -> Option<(usize, TokenObj)> {
    let (name, p) = spender_of(tx, &l.f.op)?;
    if p.len() < 7 {
        return None;
    }
    let tl = kpf_protocol::token::TokenLeg::read(&p[6])?;
    let landed = l.f.daa.unwrap_or(0) as i64;
    let t = match (&l.obj, name) {
        (BilateralObj::Position(x), "KpfBiDepositToken") => kpf_protocol::token::deposited(x, tl, landed, i64::MAX).ok()?,
        (BilateralObj::Either(kpf_protocol::either::EitherObj::Position(e)), "KpfBiDepositTokenBehind") => kpf_protocol::token::deposited_behind(e, tl, landed, i64::MAX).ok()?,
        _ => return None,
    };
    let o = TokenObj::Position(t);
    let spk = hash_spk(&l.lib, &o.hash());
    let i = under_id(tx, &l.f.covenant_id).into_iter().find(|i| tx.outputs[*i].script_public_key == spk)?;
    Some((i, o))
}

/// What a transaction that spent the token object of `en` made under its id (`bwatch::made_of`), rebuilt from the
/// arguments its copy showed and held to its outputs' scripts: a statement or an addition of a position; a dispute or the
/// vault note of an application of a statement; the statement again or the position of an answer, a lapse or a dismiss
/// of a disputed one. Nothing of a vault note paid or a vault ended (their tokens are under the token's id). `Err` where
/// it made something not rebuilt.
pub(super) fn made_of(tx: &Transaction, en: &TEntry) -> Result<Vec<(usize, TokenObj)>, String> {
    made_by(tx, &en.l)
}

/// The tokens a vault that paid the note of a part keeps, at the output `tx` wrote them (none of any other spend): the
/// holding the vault's next payment spends.
pub(crate) fn kept_tokens(tx: &Transaction, l: &TLoaded) -> Vec<(usize, TokenState)> {
    let TokenObj::Vault(v) = &l.obj else { return vec![] };
    let Ok(made) = made_by(tx, l) else { return vec![] };
    made.iter()
        .filter_map(|(_, o)| if let TokenObj::Vault(n) = o { Some(n.amount) } else { None })
        .filter_map(|amount| {
            let s = TokenState::covid(amount, l.f.covenant_id, kaspa_consensus_core::Hash::from_bytes(v.token.ext));
            tx.outputs.iter().position(|o| o.script_public_key == s.spk()).map(|i| (i, s))
        })
        .collect()
}

/// `made_of` of a token object read from any folder (the Indexer's: `bsync`).
pub(crate) fn made_by(tx: &Transaction, l: &TLoaded) -> Result<Vec<(usize, TokenObj)>, String> {
    let lib = l.lib;
    let under = under_id(tx, &l.f.covenant_id);
    if under.is_empty() {
        return Ok(vec![]);
    }
    let (name, args) = match spender_of(tx, &l.f.op) {
        Some((n, a)) => (n, Some(a)),
        None => ("an unknown script", None),
    };
    let args_of = |want: &str| args.clone().filter(|_| name == want);
    let mut cands: Vec<TokenObj> = vec![];
    // (What is under the id and no token object: the note of the side behind an apply of the 249 form writes
    // (`made_beside`), and a reserve shown written again as it was, at the script of an input the transaction spent.)
    let beside: Vec<usize> = beside_by(tx, l).into_iter().map(|(i, _)| i).collect();
    let again = |i: usize| beside.contains(&i) || tx.inputs.iter().any(|x| crate::bwatch::pushes(&x.signature_script).and_then(|p| p.last().cloned()).is_some_and(|r| kpf_protocol::tx::p2sh_spk(&r) == tx.outputs[i].script_public_key));
    // (Decision 265 of docs/DESIGN-STAKE-CAP.md: the hold of an end, as of the futures.)
    if name == "KpfStmtHold" {
        cands.extend(hold_candidates(&l.obj, args.as_deref()));
    }
    match &l.obj {
        TokenObj::Frozen { .. } => {}
        TokenObj::Position(t) => match name {
            // (The 249 form's statement: its note's side and ask, and the reserve it showed, whose `held` bounds the ask
            // its bond counts.)
            "KpfBiStateTokenBehind" => {
                let p = args_of("KpfBiStateTokenBehind").ok_or("its arguments are not read")?;
                if p.len() == 17 {
                    let (kind, t0, ns, asked, u) = (num(&p[5]).unwrap_or(-1), num(&p[6]).unwrap_or(-1), num(&p[11]).unwrap_or(-1), num(&p[12]).unwrap_or(-1), num(&p[15]).unwrap_or(-1));
                    let said = p[7].clone();
                    let rh = (p[14].len() == 171 && p[14].iter().any(|b| *b != 0)).then(|| kpf_protocol::state::int8(&p[14][67..75]));
                    if let (Some(tk), Some(outs), Ok(stater_key)) = (PosWithdraw::read(&said), kpf_protocol::thin::Outs::read(&p[8]), <[u8; 32]>::try_from(&p[9][..])) {
                        let on = t.bound_by(kind, tk.side, t0, &stater_key);
                        let st = Statement { position: on.hash(), dispute_period: t.x.dispute_period, max_delay: t.x.t.late_daa, kind, t0, arg: blake2b(&said), outs, bond: t.bond_of_end(kind, tk.side, ns, asked, &stater_key, rh), stater_key, held: l.f.amount as i64 };
                        cands.push(TokenObj::Statement { on, st, said, u });
                    }
                }
            }
            "KpfBiDepositBehind" => {
                let delta = tx.outputs[under[0]].value as i64 - l.f.amount as i64;
                for side in [SIDE_A, SIDE_B] {
                    if let Ok(y) = t.either().deposited(side, delta, l.f.daa.unwrap_or(0) as i64, i64::MAX) {
                        cands.push(TokenObj::Position(TokenPosition { x: y.x, ..t.clone() }));
                    }
                }
            }
            // (A withdrawal, step T3.1, a part or a step: `KpfBiStateTokenWithdraw` is shown no `u`, and its bond is the
            // token statement's.)
            "KpfBiStateTokenWithdraw" => {
                let p = args_of("KpfBiStateTokenWithdraw").ok_or("its arguments are not read")?;
                if p.len() == 12 {
                    let (kind, t0) = (num(&p[5]).unwrap_or(-1), num(&p[6]).unwrap_or(-1));
                    let said = p[7].clone();
                    if let (Some(tk), Some(outs), Ok(stater_key)) = (PosWithdraw::read(&said), kpf_protocol::thin::Outs::read(&p[8]), <[u8; 32]>::try_from(&p[9][..])) {
                        let on = t.bound_by(kind, tk.side, t0, &stater_key);
                        let st = Statement { position: on.hash(), dispute_period: t.x.dispute_period, max_delay: t.x.t.late_daa, kind, t0, arg: blake2b(&said), outs, bond: t.bond_of(stater_of(kind, tk.side)), stater_key, held: l.f.amount as i64 };
                        cands.push(TokenObj::Statement { on, st, said, u: 0 });
                    }
                }
            }
            "KpfBiStateToken" => {
                let p = args_of("KpfBiStateToken").ok_or("its arguments are not read")?;
                if p.len() == 14 {
                    let (kind, t0, u) = (num(&p[5]).unwrap_or(-1), num(&p[6]).unwrap_or(-1), num(&p[12]).unwrap_or(-1));
                    let said = p[7].clone();
                    if let (Some(tk), Some(outs), Ok(stater_key)) = (PosWithdraw::read(&said), kpf_protocol::thin::Outs::read(&p[8]), <[u8; 32]>::try_from(&p[9][..])) {
                        let on = t.bound_by(kind, tk.side, t0, &stater_key);
                        let st = Statement { position: on.hash(), dispute_period: t.x.dispute_period, max_delay: t.x.t.late_daa, kind, t0, arg: blake2b(&said), outs, bond: t.bond_of(stater_of(kind, tk.side)), stater_key, held: l.f.amount as i64 };
                        cands.push(TokenObj::Statement { on, st, said, u });
                    }
                }
            }
            // (A hand-over, step T3.3: the side and the newcomer the copy was shown.)
            "KpfBiHandOver" => {
                let p = args_of(name).ok_or("its arguments are not read")?;
                if p.len() == 10 {
                    if let (Some(side), Ok(to)) = (num(&p[5]), <[u8; 32]>::try_from(&p[6][..])) {
                        if let Ok(y) = t.handed(side, to, l.f.daa.unwrap_or(0) as i64, i64::MAX, l.f.amount as i64) {
                            cands.push(TokenObj::Position(y));
                        }
                    }
                }
            }
            // (A side taken from a note, docs/GOAL-COVERAGE.md, H1.)
            "KpfOfferTakeBilateral" => {
                let p = args_of(name).ok_or("its arguments are not read")?;
                if let Some(y) = super::side_taken(&t.x, &p, l.f.daa.unwrap_or(0) as i64) {
                    cands.push(TokenObj::Position(TokenPosition { x: y, ..t.clone() }));
                }
            }
            "KpfBiDeposit" => {
                let delta = tx.outputs[under[0]].value as i64 - l.f.amount as i64;
                for side in [SIDE_A, SIDE_B] {
                    if let Ok(y) = t.x.added(side, delta, l.f.daa.unwrap_or(0) as i64, i64::MAX) {
                        cands.push(TokenObj::Position(TokenPosition { x: y, ..t.clone() }));
                    }
                }
            }
            _ => {}
        },
        TokenObj::Statement { on, st, said, u } => {
            cands.push(TokenObj::Position(on.clone()));
            // (A late void writes it again with the other side's quarter in its margin: `TokenPosition::voided`.)
            if let Some(d) = l.f.daa {
                cands.push(TokenObj::Position(on.voided(st, d)));
            }
            cands.push(TokenObj::Note(on.vault_note(*u)));
            // (A withdrawal applied, step T3.1: the token position as it goes on; where the token leg left, the plain
            // position beside (`made_beside`) and the vault note of no unit, among the candidates above.)
            // (Of a step the position with a leg cut, and the note of a part of the vault where units went.)
            match PosWithdraw::read(said).and_then(|tk| on.change_after(st.kind, &tk, st.t0)) {
                Some(kpf_protocol::token::TakeAfter::Token(a)) => cands.push(TokenObj::Position(a)),
                Some(kpf_protocol::token::TakeAfter::Stepped(a, n)) => {
                    cands.push(TokenObj::Position(a));
                    cands.extend(n.map(TokenObj::Part));
                }
                _ => {}
            }
            if let Some(p) = args_of("KpfStmtDisputePoint") {
                if p.len() >= 2 {
                    if let (Ok(disputer), Some(point)) = (<[u8; 32]>::try_from(&p[p.len() - 2][..]), num(&p[p.len() - 1])) {
                        cands.push(TokenObj::Pointed { on: on.clone(), q: Pointed { st: *st, disputer, point }, said: said.clone(), u: *u });
                    }
                }
            }
        }
        TokenObj::Pointed { on, q, said, u } => {
            cands.push(TokenObj::Position(on.clone()));
            cands.extend([q.stood(), q.dismissed()].map(|st| TokenObj::Statement { on: on.clone(), st, said: said.clone(), u: *u }));
        }
        // (A vault that paid the note of a part goes on with the rest: its leg and the units its copy was shown.)
        TokenObj::Vault(v) => {
            if let Some(u) = args_of("KpfBiPayVaultNote").filter(|p| p.len() == 14).and_then(|p| num(&p[11])) {
                if (1..v.amount).contains(&u) {
                    cands.push(TokenObj::Vault(kpf_protocol::token::VaultLive { amount: v.amount - u, ..*v }));
                }
            }
        }
        TokenObj::Note(_) | TokenObj::Part(_) => {}
    }
    let fits = |i: usize, o: &TokenObj| tx.outputs[i].script_public_key == hash_spk(&lib, &o.hash());
    let mut out = vec![];
    for i in under {
        match cands.iter().find(|c| fits(i, c)) {
            Some(c) => out.push((i, c.clone())),
            None if again(i) => {}
            None => return Err(format!("{name} made an object under the id at output {i} that is not rebuilt from what the transaction shows")),
        }
    }
    Ok(out)
}

/// What `KpfStmtHold` may have made of the token object `obj` it spent (its copy's arguments `args`), as
/// `bwatch::hold_candidates` of the futures (decision 265 of docs/DESIGN-STAKE-CAP.md): of an end that stands again, the
/// frozen end its freeze writes; of a frozen one, the end its thaw writes and the position its void writes (as the end
/// binds it, its token leg kept).
pub(crate) fn hold_candidates(obj: &TokenObj, args: Option<&[Vec<u8>]>) -> Vec<TokenObj> {
    match obj {
        TokenObj::Frozen { of, .. } => [Some(crate::hold_cmds::thawed_token(of)), position_of(of).map(|t| TokenObj::Position(t.clone()))].into_iter().flatten().collect(),
        o if o.stated().is_some_and(|st| st.stands_again()) => {
            let Some(p) = args.filter(|p| p.len() == 15) else { return vec![] };
            let (Ok(back), Some(f)) = (<[u8; 32]>::try_from(&p[13][..]), num(&p[14])) else { return vec![] };
            vec![TokenObj::Frozen { of: Box::new(o.clone()), back, f }]
        }
        _ => vec![],
    }
}

/// What an apply of a token statement of the 249 form (`en`'s, spent by `KpfStmtApply`) made under the id beside its
/// vault note: the note of the side behind at the statement's place, its end's (`token_cmds::stated_note`), with the
/// futures legs, which the reserve's payer is shown. Written as a file of that form. Nothing else.
pub(super) fn made_beside(tx: &Transaction, en: &TEntry) -> Vec<(usize, BilateralObj)> {
    beside_by(tx, &en.l)
}

/// `made_beside` of a token object read from any folder.
pub(crate) fn beside_by(tx: &Transaction, l: &TLoaded) -> Vec<(usize, BilateralObj)> {
    let TokenObj::Statement { on, st, said, .. } = &l.obj else { return vec![] };
    if spender_of(tx, &l.f.op).map(|(n, _)| n) != Some("KpfStmtApply") {
        return vec![];
    }
    // (A withdrawal applied where the token leg left, step T3.1: the plain position at the statement's place.)
    if on.goes_on(st.kind, said) {
        let Some(kpf_protocol::token::TakeAfter::Plain(x, _)) = PosWithdraw::read(said).and_then(|tk| on.change_after(st.kind, &tk, st.t0)) else { return vec![] };
        let o = BilateralObj::Position(x);
        return under_id(tx, &l.f.covenant_id).into_iter().filter(|i| tx.outputs[*i].script_public_key == hash_spk(&l.lib, &o.hash())).map(|i| (i, o.clone())).collect();
    }
    if !on.on_249() {
        return vec![];
    }
    let Some(n) = crate::token_cmds::stated_note(on, st, said) else { return vec![] };
    let o = BilateralObj::Either(kpf_protocol::either::EitherObj::Note { n, legs: on.x.legs.clone(), fees: vec![] });
    under_id(tx, &l.f.covenant_id).into_iter().filter(|i| tx.outputs[*i].script_public_key == hash_spk(&l.lib, &o.hash())).map(|i| (i, o.clone())).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use kpf_protocol::bilateral::{bilateral_match, match_stamp, BilateralOrder, BilateralTerms};
    use kpf_protocol::cmarket::CMarket;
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
        b[31] = 0x7d;
        KeyUtxo { outpoint: TransactionOutpoint { transaction_id: kaspa_consensus_core::tx::TransactionId::from_bytes(b), index: 0 }, amount: 2_000 * KAS as u64, daa: 6_000, key }
    }
    fn nth<T>(sg: &OSigned, i: usize, s: T, daa: u64) -> OLive<T> {
        let o = &sg.tx.outputs[i];
        OLive { s, value: o.value, id: o.covenant.map(|c| c.covenant_id), op: TransactionOutpoint { transaction_id: sg.tx.id(), index: i as u32 }, daa }
    }
    fn file_of<T>(o: &OLive<T>, lib: &[u8; 32], h: &[u8; 32]) -> crate::files::ObjFile {
        crate::files::ObjFile { op: o.op, amount: o.value, daa: Some(o.daa), covenant_id: o.id.unwrap_or_default(), redeem: kpf_protocol::thin_artifacts::kit().object(lib, h) }
    }
    fn entry<T>(o: &OLive<T>, lib: &[u8; 32], obj: TokenObj) -> TEntry {
        TEntry { path: "a file".into(), l: TLoaded { f: file_of(o, lib, &obj.hash()), lib: *lib, obj, v: Value::Null } }
    }

    /// Steps T3.1 and T3.3: what the loop reads of a withdrawal of a token position on the chain: its statement
    /// (`KpfBiStateTokenWithdraw` shown no units), its apply (the token position as it goes on), and where the token leg
    /// leaves the apply's plain position beside (`made_beside`) and its vault note of no unit; and of a hand-over, the
    /// token position with the newcomer at the side's place.
    #[test]
    fn token_withdrawals_are_rebuilt_from_their_spenders() {
        let (a, b, c, f) = (kp(1), kp(2), kp(3), kp(9));
        let mut keys = KeySet::new();
        for k in [&a, &b, &c, &f] {
            keys.add_keypair(*k);
        }
        let funds: Vec<Vec<KeyUtxo>> = (0..10).map(|n| vec![coin(xk(&f), 40 + n)]).collect();
        let pay = |n: usize| Payer { funds: &funds[n], change_to: xk(&f), rate: kpf_protocol::tx::MIN_FEE_RATE };
        let (g, lib) = kpf_protocol::either_build::either_lib_genesis(1, 13 * KAS as u64, None, pay(1)).expect("a genesis");
        let gs = g.sign(&keys).expect("signed");
        let scripts = kpf_protocol::either_build::either_lib_scripts(&gs.tx, 6_000);
        let script = |n: &str| kpf_protocol::split::any(&scripts, n).expect("a script of the library");
        let market = CMarket::testnet([0x53; 32], [0xc0; 32]);
        let t = kpf_protocol::cross::XTerms { term: 6_048_000, mmr_bps: 500, g_bps: 50, liq_fee_bps: 50, keeper_fee_min: 10_000_000, carrier: 20_000_000, idle_daa: 864_000, grace_daa: 100, late_daa: 100, quiet_daa: 20 };
        let tpl = BilateralTerms { t, market: market.id(), committee: market.committee_id, scale: 100_000_000, price_max: market.p.price_max, dispute_period: 600, bond_bps: 1_000 };
        let long = BilateralOrder { tpl: tpl.hash(), owner: xk(&a), direction: 1, left: 10 * 100_000_000, price: 10 * KAS, margin: 10 * KAS, tip: 0, counter_margin: 0, margin_cap: 0, min_fill: 0, expiry: 0, fee: 0, first: 0, seed: [0; 8] };
        let short = BilateralOrder { owner: xk(&b), direction: 2, ..long };
        let m = bilateral_match(&tpl, &long, long.value(), &short, short.value(), 10 * 100_000_000, 10 * KAS).expect("a match");
        let x = m.position.stamped(match_stamp(6_000, 6_000));
        let pos = OLive { s: x.clone(), value: x.pot() as u64, id: Some(kaspa_consensus_core::Hash::from_bytes([0x5e; 32])), op: coin(xk(&f), 60).outpoint, daa: 6_000 };
        let tokens = OLive { s: TokenState::p2pk(150, xk(&a), kaspa_consensus_core::Hash::from_bytes([0; 32])), value: KAS as u64, id: Some(kaspa_consensus_core::Hash::from_bytes([0x7c; 32])), op: coin(xk(&a), 61).outpoint, daa: 6_000 };
        let (bd, d) = tkb::token_deposit(&lib, &pos, &script("KpfBiDepositToken"), &tokens, SIDE_A, 100, 1, 50_000_000, 3_000, None, pay(2)).expect("a deposit");
        let sd = bd.sign(&keys).expect("signed");
        let tp = nth(&sd, 0, d.position.clone(), 6_100);
        for (side, amount, fx, out) in [(SIDE_B, 15 * KAS, 900_000_000, false), (SIDE_A, 922_500_000, 1_050_000_000, true)] {
            let (bw, st, tk) = tkb::token_withdraw(&lib, &tp, &script("KpfBiStateTokenWithdraw"), side, amount, &[fx], 50_000_000, 6_500, 0, 0, out, pay(3 + side as usize)).expect("a withdrawal");
            let sw = bw.sign(&keys).expect("signed");
            assert!(kpf_protocol::verify::verify(&sw.tx, &sw.entries).is_ok(), "the withdrawal runs");
            let on = d.position.bound_by(st.kind, side, 6_500, &st.stater_key);
            let stated = TokenObj::Statement { on: on.clone(), st, said: tk.said(), u: 0 };
            assert_eq!(made_of(&sw.tx, &entry(&tp, &lib, TokenObj::Position(d.position.clone()))), Ok(vec![(0, stated.clone())]));
            let sl = nth(&sw, 0, st, 6_510);
            let sp = tb::bilateral_apply(&lib, &sl, &script("KpfStmtApply"), pay(7 + side as usize)).expect("an apply").sign(&keys).expect("signed");
            assert!(kpf_protocol::verify::verify(&sp.tx, &sp.entries).is_ok(), "the apply runs");
            let en = entry(&sl, &lib, stated);
            let made = made_of(&sp.tx, &en).expect("the apply read");
            match on.take_after(&tk, 6_500).expect("after") {
                kpf_protocol::token::TakeAfter::Stepped(..) => panic!("a withdrawal is no step"),
                kpf_protocol::token::TakeAfter::Token(t) => {
                    assert!(!out);
                    assert_eq!(made, vec![(0, TokenObj::Position(t))]);
                    assert!(made_beside(&sp.tx, &en).is_empty());
                }
                kpf_protocol::token::TakeAfter::Plain(y, note) => {
                    assert!(out);
                    assert_eq!(made.iter().map(|(_, o)| o.clone()).collect::<Vec<_>>(), vec![TokenObj::Note(note)]);
                    assert_eq!(made_beside(&sp.tx, &en), vec![(0, BilateralObj::Position(y))]);
                }
            }
        }
        // A hand-over (step T3.3): A's side to C, read back from the side and the newcomer its copy was shown.
        let (bh, next) = tkb::token_hand_over(&lib, &tp, &script("KpfBiHandOver"), SIDE_A, xk(&c), 0, pay(0)).expect("a hand-over");
        let sh = bh.sign(&keys).expect("signed");
        assert!(kpf_protocol::verify::verify(&sh.tx, &sh.entries).is_ok(), "the hand-over runs");
        assert_eq!(made_of(&sh.tx, &entry(&tp, &lib, TokenObj::Position(d.position.clone()))), Ok(vec![(0, TokenObj::Position(next))]));
    }

    /// What the loop reads of token objects on the chain (`made_of`, `deposited_of`), from the transactions the builders
    /// write and with no node: a deposit makes the token position of the bilateral one it spent; a close the statement;
    /// a dispute the disputed statement; an answer RIGHT the statement again; an apply the vault note; a payment nothing.
    #[test]
    fn token_objects_are_rebuilt_from_their_spenders() {
        let (a, b, c, f) = (kp(1), kp(2), kp(3), kp(9));
        let mut keys = KeySet::new();
        for k in [&a, &b, &c, &f] {
            keys.add_keypair(*k);
        }
        let funds: Vec<Vec<KeyUtxo>> = (0..10).map(|n| vec![coin(xk(&f), n)]).collect();
        let pay = |n: usize| Payer { funds: &funds[n], change_to: xk(&f), rate: kpf_protocol::tx::MIN_FEE_RATE };
        let (g, lib) = kpf_protocol::either_build::either_lib_genesis(1, 13 * KAS as u64, None, pay(1)).expect("a genesis");
        let gs = g.sign(&keys).expect("signed");
        let scripts = kpf_protocol::either_build::either_lib_scripts(&gs.tx, 6_000);
        let script = |n: &str| kpf_protocol::split::any(&scripts, n).expect("a script of the library");
        let market = CMarket::testnet([0x53; 32], [0xc0; 32]);
        let t = kpf_protocol::cross::XTerms { term: 6_048_000, mmr_bps: 500, g_bps: 50, liq_fee_bps: 50, keeper_fee_min: 10_000_000, carrier: 20_000_000, idle_daa: 864_000, grace_daa: 100, late_daa: 100, quiet_daa: 20 };
        let tpl = BilateralTerms { t, market: market.id(), committee: market.committee_id, scale: 100_000_000, price_max: market.p.price_max, dispute_period: 600, bond_bps: 1_000 };
        let long = BilateralOrder { tpl: tpl.hash(), owner: xk(&a), direction: 1, left: 10 * 100_000_000, price: 10 * KAS, margin: 10 * KAS, tip: 0, counter_margin: 0, margin_cap: 0, min_fill: 0, expiry: 0, fee: 0, first: 0, seed: [0; 8] };
        let short = BilateralOrder { owner: xk(&b), direction: 2, ..long };
        let m = bilateral_match(&tpl, &long, long.value(), &short, short.value(), 10 * 100_000_000, 10 * KAS).expect("a match");
        let x = m.position.stamped(match_stamp(6_000, 6_000));
        let oid = kaspa_consensus_core::Hash::from_bytes([0x5e; 32]);
        let pos = OLive { s: x.clone(), value: x.pot() as u64, id: Some(oid), op: coin(xk(&f), 20).outpoint, daa: 6_000 };
        let tokens = OLive { s: TokenState::p2pk(150, xk(&a), kaspa_consensus_core::Hash::from_bytes([0; 32])), value: KAS as u64, id: Some(kaspa_consensus_core::Hash::from_bytes([0x7c; 32])), op: coin(xk(&a), 21).outpoint, daa: 6_000 };
        // The deposit, read as `deposited_of` reads it from the bilateral position it spent.
        let (bd, d) = tkb::token_deposit(&lib, &pos, &script("KpfBiDepositToken"), &tokens, SIDE_A, 100, 1, 50_000_000, 3_000, None, pay(2)).expect("a deposit");
        let sd = bd.sign(&keys).expect("signed");
        let lp = Loaded { f: file_of(&pos, &lib, &x.hash()), lib, obj: BilateralObj::Position(x.clone()), v: Value::Null };
        assert_eq!(deposited_of(&sd.tx, &lp), Some((0, TokenObj::Position(d.position.clone()))));
        // A's close at 7.5, the token at 0.5 (margins of 10 KAS: 15 KAS owed beyond its coins, 43 units to B).
        let tp = nth(&sd, 0, d.position.clone(), 6_100);
        let (bc, st, tk, e) = tkb::token_close(&lib, &tp, &script("KpfBiStateToken"), SIDE_A, &[750_000_000], 50_000_000, 6_500, pay(3)).expect("a close");
        let sc = bc.sign(&keys).expect("signed");
        assert_eq!(e.u, 43);
        let on = d.position.bound_by(st.kind, SIDE_A, 6_500, &st.stater_key);
        let stated = TokenObj::Statement { on: on.clone(), st, said: tk.said(), u: e.u };
        assert_eq!(made_of(&sc.tx, &entry(&tp, &lib, TokenObj::Position(d.position.clone()))), Ok(vec![(0, stated.clone())]));
        // Landed late (6,700: its time 6,500 and the max delay of 100 passed) and voided: the position again, B's margin
        // raised by a quarter of the rest of A's stake, the token leg kept.
        let late = nth(&sc, 0, st, 6_700);
        let (b0, after) = tkb::token_void(&lib, &late, &on, &script("KpfStmtVoid"), xk(&f), pay(8)).expect("a void");
        assert!(after.x.b_margin > on.x.b_margin && after.x.a_margin == on.x.a_margin && after.tl == on.tl);
        let s0 = b0.sign(&keys).expect("signed");
        assert!(kpf_protocol::verify::verify(&s0.tx, &s0.entries).is_ok(), "the void runs");
        assert_eq!(made_of(&s0.tx, &entry(&late, &lib, stated.clone())), Ok(vec![(0, TokenObj::Position(after))]));
        assert!(tkb::token_void(&lib, &nth(&sc, 0, st, 6_550), &on, &script("KpfStmtVoid"), xk(&f), pay(8)).is_err(), "landed in time: no void");
        // Its dispute (point 0, by C), then its answer RIGHT.
        let sl = nth(&sc, 0, st, 6_510);
        let (bq, q) = tb::bilateral_point(&lib, &sl, &script("KpfStmtDisputePoint"), xk(&c), 0, pay(4)).expect("a dispute");
        let sq = bq.sign(&keys).expect("signed");
        let pointed = TokenObj::Pointed { on: on.clone(), q, said: tk.said(), u: e.u };
        assert_eq!(made_of(&sq.tx, &entry(&sl, &lib, stated.clone())), Ok(vec![(0, pointed.clone())]));
        let ql = nth(&sq, 0, q, 6_520);
        let (ba, right) = tkb::token_answer_close(&lib, &ql, &on, &tk, &script("KpfBiAnswerCloseToken"), xk(&f), pay(5), None).expect("an answer");
        assert!(right);
        let sa = ba.sign(&keys).expect("signed");
        let again = TokenObj::Statement { on: on.clone(), st: st.again(), said: tk.said(), u: e.u };
        assert_eq!(made_of(&sa.tx, &entry(&ql, &lib, pointed)), Ok(vec![(0, again)]));
        // The statement applied: its vault note, under the registry's id.
        let sp = tb::bilateral_apply(&lib, &sl, &script("KpfStmtApply"), pay(6)).expect("an apply").sign(&keys).expect("signed");
        let made = made_of(&sp.tx, &entry(&sl, &lib, stated)).expect("the apply read");
        assert_eq!(made.iter().map(|(_, o)| o.clone()).collect::<Vec<_>>(), vec![TokenObj::Note(on.vault_note(e.u))]);
        // The vault note paid: nothing under the registry's id.
        let note = nth(&sp, made[0].0, on.vault_note(e.u), 7_200);
        let vault = nth(&sd, 2, d.vault, 6_100);
        let custody = nth(&sd, 3, d.custody.clone(), 6_100);
        let (bv, _) = tkb::token_pay_vault(&lib, &vault, &note, &custody, &script("KpfBiPayVaultNote"), pay(7)).expect("a payment");
        let sv = bv.sign(&keys).expect("signed");
        assert_eq!(made_of(&sv.tx, &entry(&note, &lib, TokenObj::Note(on.vault_note(e.u)))), Ok(vec![]));
        assert_eq!(made_of(&sv.tx, &entry(&vault, &lib, TokenObj::Vault(d.vault))), Ok(vec![]));
    }

    /// H4 (docs/DESIGN-H3-H4.md, 3): a step that pays tokens read back from its statement and its apply, the position as it goes
    /// on and the note of a part; the note paid, the vault goes on with the rest, and its tokens (`kept_tokens`); and a
    /// position's sale by an offer.
    #[test]
    fn a_step_and_its_part_note_are_read() {
        let (a, b, c, f) = (kp(1), kp(2), kp(3), kp(9));
        let mut keys = KeySet::new();
        for k in [&a, &b, &c, &f] {
            keys.add_keypair(*k);
        }
        let funds: Vec<Vec<KeyUtxo>> = (0..10).map(|n| vec![coin(xk(&f), n)]).collect();
        let pay = |n: usize| Payer { funds: &funds[n], change_to: xk(&f), rate: kpf_protocol::tx::MIN_FEE_RATE };
        let (g, lib) = kpf_protocol::either_build::either_lib_genesis(1, 13 * KAS as u64, None, pay(1)).expect("a genesis");
        let gs = g.sign(&keys).expect("signed");
        let scripts = kpf_protocol::either_build::either_lib_scripts(&gs.tx, 6_000);
        let script = |n: &str| kpf_protocol::split::any(&scripts, n).expect("a script of the library");
        let market = CMarket::testnet([0x53; 32], [0xc0; 32]);
        let t = kpf_protocol::cross::XTerms { term: 6_048_000, mmr_bps: 500, g_bps: 50, liq_fee_bps: 50, keeper_fee_min: 10_000_000, carrier: 20_000_000, idle_daa: 864_000, grace_daa: 100, late_daa: 100, quiet_daa: 20 };
        let tpl = BilateralTerms { t, market: market.id(), committee: market.committee_id, scale: 100_000_000, price_max: market.p.price_max, dispute_period: 600, bond_bps: 1_000 };
        let long = BilateralOrder { tpl: tpl.hash(), owner: xk(&a), direction: 1, left: 10 * 100_000_000, price: 10 * KAS, margin: 10 * KAS, tip: 0, counter_margin: 0, margin_cap: 0, min_fill: 0, expiry: 0, fee: 0, first: 0, seed: [0; 8] };
        let short = BilateralOrder { owner: xk(&b), direction: 2, ..long };
        let m = bilateral_match(&tpl, &long, long.value(), &short, short.value(), 10 * 100_000_000, 10 * KAS).expect("a match");
        let x = m.position.stamped(match_stamp(6_000, 6_000));
        let oid = kaspa_consensus_core::Hash::from_bytes([0x5e; 32]);
        let pos = OLive { s: x.clone(), value: x.pot() as u64, id: Some(oid), op: coin(xk(&f), 20).outpoint, daa: 6_000 };
        let tokens = OLive { s: TokenState::p2pk(15_000, xk(&a), kaspa_consensus_core::Hash::from_bytes([0; 32])), value: KAS as u64, id: Some(kaspa_consensus_core::Hash::from_bytes([0x7c; 32])), op: coin(xk(&a), 21).outpoint, daa: 6_000 };
        let (bd, d) = tkb::token_deposit(&lib, &pos, &script("KpfBiDepositToken"), &tokens, SIDE_A, 10_000, 1, 500_000, 3_000, None, pay(2)).expect("a deposit");
        let sd = bd.sign(&keys).expect("signed");
        let tp = nth(&sd, 0, d.position.clone(), 6_100);
        let pe = entry(&tp, &lib, TokenObj::Position(d.position.clone()));
        // At 9 A's 10 KAS are gone and its tokens count 3.5 KAS, below its line of 4.05.
        let (st, tk) = d.position.step(SIDE_A, 1, &[900_000_000], 50_000, 6_500, tp.value as i64).expect("a step");
        let ss = tkb::token_take_state(&lib, &tp, &script("KpfBiStateTokenWithdraw"), &st, &tk.said(), pay(3)).expect("stated").sign(&keys).expect("signed");
        assert!(kpf_protocol::verify::verify(&ss.tx, &ss.entries).is_ok(), "the step runs");
        let on = d.position.bound_by(st.kind, SIDE_A, 6_500, &st.stater_key);
        let stated = TokenObj::Statement { on: on.clone(), st, said: tk.said(), u: 0 };
        assert_eq!(made_of(&ss.tx, &pe), Ok(vec![(0, stated.clone())]));
        let sl = nth(&ss, 0, st, 6_510);
        let sp = tb::bilateral_apply(&lib, &sl, &script("KpfStmtApply"), pay(4)).expect("an apply").sign(&keys).expect("signed");
        assert!(kpf_protocol::verify::verify(&sp.tx, &sp.entries).is_ok(), "the apply runs");
        let (after, note) = on.step_after(&tk, 6_500).expect("after");
        let note = note.expect("units go");
        let made = made_of(&sp.tx, &entry(&sl, &lib, stated)).expect("the apply read");
        assert_eq!(made.iter().map(|(_, o)| o.clone()).collect::<Vec<_>>(), vec![TokenObj::Position(after.clone()), TokenObj::Part(note)]);
        let nl = nth(&sp, made[1].0, note, 7_200);
        let (vault, custody) = (nth(&sd, 2, d.vault, 6_100), nth(&sd, 3, d.custody.clone(), 6_100));
        let (bv, paid) = tkb::token_pay_part(&lib, &vault, &nl, &custody, &script("KpfBiPayVaultNote"), tkb::part_coins(&note, &xk(&f)), pay(5)).expect("a payment");
        let sv = bv.sign(&keys).expect("signed");
        assert!(kpf_protocol::verify::verify(&sv.tx, &sv.entries).is_ok(), "the payment runs");
        assert_eq!(made_of(&sv.tx, &entry(&nl, &lib, TokenObj::Part(note))), Ok(vec![]));
        let ve = entry(&vault, &lib, TokenObj::Vault(d.vault));
        assert_eq!(made_of(&sv.tx, &ve), Ok(vec![(3, TokenObj::Vault(paid.vault))]));
        assert_eq!(kept_tokens(&sv.tx, &ve.l), vec![(2, paid.custody)]);
        // A's side offered and taken by C.
        let o = kpf_protocol::side::offered(&d.position, SIDE_A, KAS, 0, [0; 32], 9_000).expect("offered");
        let ol = OLive { s: o, value: KAS as u64, id: tp.id, op: coin(xk(&f), 22).outpoint, daa: 6_100 };
        let (bt, next) = kpf_protocol::side::offer_take(&lib, &tp, &ol, &script("KpfOfferTakeBilateral"), xk(&c), 0, pay(6)).expect("a taking");
        let so = bt.sign(&keys).expect("signed");
        assert_eq!(made_of(&so.tx, &pe), Ok(vec![(0, TokenObj::Position(next))]));
    }

    /// The same of the 249 form (T2): a deposit on a position of B behind its reserve makes the token position; A's close
    /// the statement, and A's win showing B's reserve the statement alone (the reserve written again is not a token
    /// object); the apply the vault note, and beside it B's note (`made_beside`), a file of that form; an addition by
    /// `KpfBiDepositBehind` the position with A's margin raised.
    #[test]
    fn token_objects_of_the_249_form_are_rebuilt_from_their_spenders() {
        use kpf_protocol::either::{Either, EitherObj};
        let (a, b, f) = (kp(1), kp(2), kp(9));
        let mut keys = KeySet::new();
        for k in [&a, &b, &f] {
            keys.add_keypair(*k);
        }
        let funds: Vec<Vec<KeyUtxo>> = (0..10).map(|n| vec![coin(xk(&f), 40 + n)]).collect();
        let pay = |n: usize| Payer { funds: &funds[n], change_to: xk(&f), rate: kpf_protocol::tx::MIN_FEE_RATE };
        let (g, lib) = kpf_protocol::either_build::either_lib_genesis(1, 13 * KAS as u64, None, pay(1)).expect("a genesis");
        let gs = g.sign(&keys).expect("signed");
        let scripts = kpf_protocol::either_build::either_lib_scripts(&gs.tx, 6_000);
        let script = |n: &str| kpf_protocol::split::any(&scripts, n).expect("a script of the library");
        let market = CMarket::testnet([0x53; 32], [0xc0; 32]);
        let t = kpf_protocol::cross::XTerms { term: 6_048_000, mmr_bps: 500, g_bps: 50, liq_fee_bps: 50, keeper_fee_min: 10_000_000, carrier: 20_000_000, idle_daa: 864_000, grace_daa: 100, late_daa: 100, quiet_daa: 20 };
        let tpl = BilateralTerms { t, market: market.id(), committee: market.committee_id, scale: 100_000_000, price_max: market.p.price_max, dispute_period: 600, bond_bps: 1_000 };
        let long = BilateralOrder { tpl: tpl.hash(), owner: xk(&a), direction: 1, left: 10 * 100_000_000, price: 10 * KAS, margin: 10 * KAS, tip: 0, counter_margin: 0, margin_cap: 0, min_fill: 0, expiry: 0, fee: 0, first: 0, seed: [0; 8] };
        let short = BilateralOrder { owner: xk(&b), direction: 2, ..long };
        let m = bilateral_match(&tpl, &long, long.value(), &short, short.value(), 10 * 100_000_000, 10 * KAS).expect("a match");
        let mut x = m.position.stamped(match_stamp(6_000, 6_000));
        (x.b_margin, x.count) = (0, x.count + kpf_protocol::either::K_B);
        let sid = [0x42; 32];
        let e = Either { x, sid_a: kpf_protocol::either::NONE, sid_b: sid };
        e.check().expect("a position of B behind its reserve");
        let oid = kaspa_consensus_core::Hash::from_bytes([0x5e; 32]);
        let pos = OLive { s: e.clone(), value: e.pot() as u64, id: Some(oid), op: coin(xk(&f), 20).outpoint, daa: 6_000 };
        let tokens = OLive { s: TokenState::p2pk(150, xk(&a), kaspa_consensus_core::Hash::from_bytes([0; 32])), value: KAS as u64, id: Some(kaspa_consensus_core::Hash::from_bytes([0x7c; 32])), op: coin(xk(&a), 21).outpoint, daa: 6_000 };
        let (bd, d) = tkb::token_deposit_behind(&lib, &pos, &script("KpfBiDepositTokenBehind"), &tokens, 100, 1, 50_000_000, 3_000, None, pay(2)).expect("a deposit");
        let sd = bd.sign(&keys).expect("signed");
        let lp = Loaded { f: file_of(&pos, &lib, &e.hash()), lib, obj: BilateralObj::Either(EitherObj::Position(e.clone())), v: Value::Null };
        assert_eq!(deposited_of(&sd.tx, &lp), Some((0, TokenObj::Position(d.position.clone()))));
        assert!(d.position.on_249());
        // A's close at 7.5, the token at 0.5: A's 10 KAS into B's note, 43 units to B's key.
        let tp = nth(&sd, 0, d.position.clone(), 6_100);
        let (bc, st, tk, en) = tkb::token_close(&lib, &tp, &script("KpfBiStateTokenBehind"), SIDE_A, &[750_000_000], 50_000_000, 6_500, pay(3)).expect("a close");
        let sc = bc.sign(&keys).expect("signed");
        assert_eq!(en.u, 43);
        let on = d.position.bound_by(st.kind, SIDE_A, 6_500, &st.stater_key);
        let stated = TokenObj::Statement { on: on.clone(), st, said: tk.said(), u: en.u };
        assert_eq!(made_of(&sc.tx, &entry(&tp, &lib, TokenObj::Position(d.position.clone()))), Ok(vec![(0, stated.clone())]));
        // A's win at 20 showing B's reserve: the statement alone is a token object.
        let r = kpf_protocol::reserve::Reserve { sid, ..kpf_protocol::either::reserve_opened(t, xk(&b), 30 * KAS, 1_000) };
        let rl = OLive { s: r, value: 31 * KAS as u64, id: Some(oid), op: coin(xk(&b), 22).outpoint, daa: 6_000 };
        let (bw, sw, tkw, ew) = tkb::token_end_shown(&lib, &tp, &rl, &script("KpfBiStateTokenBehind"), kpf_protocol::thin::KIND_POSITION_CLOSE, SIDE_A, &[2_000_000_000], 50_000_000, 6_500, pay(4)).expect("a win shown");
        let sw2 = bw.sign(&keys).expect("signed");
        let won = TokenObj::Statement { on: d.position.bound_by(sw.kind, SIDE_A, 6_500, &sw.stater_key), st: sw, said: tkw.said(), u: ew.u };
        assert_eq!(made_of(&sw2.tx, &entry(&tp, &lib, TokenObj::Position(d.position.clone()))), Ok(vec![(0, won)]));
        // The reserve shown, as the bilateral objects are followed: written again as it was, the statement beside it not
        // one of them.
        let lr = Loaded { f: file_of(&rl, &lib, &r.hash()), lib, obj: BilateralObj::Either(EitherObj::Reserve { r, seed: [7; 32] }), v: Value::Null };
        assert_eq!(crate::bwatch::made_of(&sw2.tx, &lr, &[], &[]), Ok(vec![(2, BilateralObj::Either(EitherObj::Reserve { r, seed: [7; 32] }))]));
        // The apply: the vault note a token object; B's note beside it.
        let sl = nth(&sc, 0, st, 6_510);
        let sp = tb::bilateral_apply(&lib, &sl, &script("KpfStmtApply"), pay(5)).expect("an apply").sign(&keys).expect("signed");
        let made = made_of(&sp.tx, &entry(&sl, &lib, stated.clone())).expect("the apply read");
        assert_eq!(made.iter().map(|(_, o)| o.clone()).collect::<Vec<_>>(), vec![TokenObj::Note(on.vault_note(en.u))]);
        let (n, _) = en.note.unwrap();
        assert_eq!(made_beside(&sp.tx, &entry(&sl, &lib, stated)), vec![(0, BilateralObj::Either(EitherObj::Note { n, legs: on.x.legs.clone(), fees: vec![] }))]);
        // An addition to A's margin by KpfBiDepositBehind.
        let (ba, next) = tkb::token_add(&lib, &tp, &script("KpfBiDepositBehind"), SIDE_A, 5 * KAS, pay(6)).expect("an addition");
        let sa = ba.sign(&keys).expect("signed");
        assert_eq!(next.x.a_margin, 15 * KAS);
        assert_eq!(made_of(&sa.tx, &entry(&tp, &lib, TokenObj::Position(d.position.clone()))), Ok(vec![(0, TokenObj::Position(next))]));
    }

    /// Reviews IR26-2 and IR26-3: the token loop's judging of a peer's statement on P183-T (A long 10 at 10 against B,
    /// margins of 10 KAS, 100 of A's tokens at a cap of 0.5 KAS a token and a haircut of 30 %), watched for A, with no
    /// node. B's close of B whose token row says a gain of -(2^63 - 1): before, the end model panicked, outside
    /// `unpanicked`, and ended the loop's process at every round; now it is judged at point 0 (its outputs are not of that
    /// gain). With 2^63 - 1, the end is answered by neither verdict: named at the token row. B's close whose row 1 is made
    /// of a leg of B's own, the token row on the root: before, the loop named row 1 by its place, could not answer it, and
    /// B answered it RIGHT; now the chain check names the token row, its answer is built first (`answer_first`) by the
    /// position's own chain, WRONG, and taken by the engine.
    #[test]
    fn ir26_2_and_3_a_token_statement_is_judged_without_a_panic_and_by_its_chain() {
        let (a, b, f) = (kp(1), kp(2), kp(9));
        let mut keys = KeySet::new();
        for k in [&a, &b, &f] {
            keys.add_keypair(*k);
        }
        let funds: Vec<Vec<KeyUtxo>> = (0..12).map(|n| vec![coin(xk(&f), n)]).collect();
        let pay = |n: usize| Payer { funds: &funds[n], change_to: xk(&f), rate: kpf_protocol::tx::MIN_FEE_RATE };
        let (g, lib) = kpf_protocol::either_build::either_lib_genesis(1, 13 * KAS as u64, None, pay(1)).expect("a genesis");
        let gs = g.sign(&keys).expect("signed");
        let scripts = kpf_protocol::either_build::either_lib_scripts(&gs.tx, 6_000);
        let script = |n: &str| kpf_protocol::split::any(&scripts, n).expect("a script of the library");
        let market = CMarket::testnet([0x53; 32], [0xc0; 32]);
        let t = kpf_protocol::cross::XTerms { term: 6_048_000, mmr_bps: 500, g_bps: 50, liq_fee_bps: 50, keeper_fee_min: 10_000_000, carrier: 20_000_000, idle_daa: 864_000, grace_daa: 100, late_daa: 100, quiet_daa: 20 };
        let tpl = BilateralTerms { t, market: market.id(), committee: market.committee_id, scale: 100_000_000, price_max: market.p.price_max, dispute_period: 600, bond_bps: 1_000 };
        let long = BilateralOrder { tpl: tpl.hash(), owner: xk(&a), direction: 1, left: 10 * 100_000_000, price: 10 * KAS, margin: 10 * KAS, tip: 0, counter_margin: 0, margin_cap: 0, min_fill: 0, expiry: 0, fee: 0, first: 0, seed: [0; 8] };
        let short = BilateralOrder { owner: xk(&b), direction: 2, ..long };
        let m = bilateral_match(&tpl, &long, long.value(), &short, short.value(), 10 * 100_000_000, 10 * KAS).expect("a match");
        let x = m.position.stamped(match_stamp(6_000, 6_000));
        let oid = kaspa_consensus_core::Hash::from_bytes([0x5f; 32]);
        let pos = OLive { s: x.clone(), value: x.pot() as u64, id: Some(oid), op: coin(xk(&f), 20).outpoint, daa: 6_000 };
        let tokens = OLive { s: TokenState::p2pk(150, xk(&a), kaspa_consensus_core::Hash::from_bytes([0; 32])), value: KAS as u64, id: Some(kaspa_consensus_core::Hash::from_bytes([0x7c; 32])), op: coin(xk(&a), 21).outpoint, daa: 6_000 };
        let (_, d) = tkb::token_deposit(&lib, &pos, &script("KpfBiDepositToken"), &tokens, SIDE_A, 100, 1, 50_000_000, 3_000, None, pay(2)).expect("a deposit");
        let tp = d.position.clone();
        let held = tp.pot() + kpf_protocol::token::VAULT_VALUE;
        let dir = std::env::temp_dir().join(format!("kpf-bwatch-token-ir26-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("a folder");
        let w = Watch { me: vec![xk(&a)], jobs: vec!["keep", "watch"], funder: xk(&f), ..Watch::bare(&Args::parse(&["executor".to_string()]).expect("args"), Network::Testnet10, &dir, true) };
        // IR26-2.
        let (st, tk, _) = tp.close(SIDE_B, &[10 * KAS], 50_000_000, 6_500, held).expect("B's close at 10 and 0.5");
        let on = tp.bound_by(st.kind, SIDE_B, 6_500, &st.stater_key);
        for (gain, want) in [(-i64::MAX, 0), (i64::MAX, 3)] {
            let mut rows = tk.rows.clone();
            rows[1].gain = gain;
            let t2 = PosWithdraw { rows, ..tk.clone() };
            let s2 = Statement { arg: t2.arg(), ..st };
            let (pt, why) = judged(&w, &on, &s2, &t2).expect("judged, no panic").expect("WRONG");
            assert_eq!(pt, want, "the token row's gain {gain}: {why}");
        }
        // IR26-3.
        let own = kpf_protocol::cross::XLeg { market: [0x77; 32], committee: [0x7b; 32], ..tp.x.legs[0] };
        let row1 = kpf_protocol::thin::row_after(&kpf_protocol::thin::Row::ZERO, &own, KAS, false);
        let token = kpf_protocol::thin::Row { g: tp.legs_root(), ..tp.token_row(&row1, 50_000_000) };
        let rows = vec![row1, token];
        let e = on.ended(kpf_protocol::thin::KIND_POSITION_CLOSE, SIDE_B, 0, &rows, &xk(&b)).expect("an end of these rows");
        let outs = on.end_outs(&e, &xk(&b)).expect("outputs");
        let t3 = PosWithdraw { side: SIDE_B, amount: e.fee, rows, skip: 0, leave: None };
        let s3 = tp.statement(kpf_protocol::thin::KIND_POSITION_CLOSE, &t3, &outs, 6_500, held, xk(&b), e.u, false).expect("the statement");
        let (pt, why) = judged(&w, &on, &s3, &t3).expect("judged").expect("WRONG");
        assert_eq!(pt, 3, "the token row, the row after a row of another chain: {why}");
        for n in ["KpfStmtDisputeOpen", "KpfBiAnswerPriceToken", "KpfStmtAnswerRow", "KpfBiAnswerCloseToken"] {
            w.rt.copies.borrow_mut().insert((lib, n), (w.rt.round.get(), script(n)));
        }
        let live = OLive { s: s3, value: (held + s3.bond) as u64, id: Some(oid), op: coin(xk(&f), 30).outpoint, daa: 6_510 };
        let en = entry(&live, &lib, TokenObj::Statement { on: on.clone(), st: s3, said: t3.said(), u: e.u });
        let c = coin(xk(&f), 31);
        let mut node: N = None;
        assert_eq!(answer_first(&w, &mut node, &en, &on, &s3, &t3, &live, &script("KpfStmtDisputePoint"), 3, 6_520, false, &c), Ok(3), "the token row, its answer built WRONG first");
        let e1 = answer_first(&w, &mut node, &en, &on, &s3, &t3, &live, &script("KpfStmtDisputePoint"), 1, 6_520, false, &c).expect_err("row 1 is not disputed");
        assert!(e1.contains("not disputed") && e1.contains("a chain none of the position's"), "{e1}");
        // The dispute of the token row and its answer, as the loop builds them, taken by the engine.
        let (db, q) = tb::bilateral_point(&lib, &live, &script("KpfStmtDisputePoint"), xk(&f), 3, Payer { funds: &[coin(xk(&f), 32)], change_to: xk(&f), rate: kpf_protocol::tx::MIN_FEE_RATE }).expect("a dispute");
        let ds = db.sign(&keys).expect("signed");
        assert!(kpf_protocol::verify::verify(&ds.tx, &ds.entries).is_ok(), "the dispute taken");
        let o = &ds.tx.outputs[0];
        let obj = OLive { s: q, value: o.value, id: o.covenant.map(|c| c.covenant_id), op: TransactionOutpoint { transaction_id: ds.tx.id(), index: 0 }, daa: 6_520 };
        let (ab, right, name) = answer_built_at(&w, &mut node, &lib, &obj, &on, &t3, obj.s.point, &coin(xk(&f), 33)).expect("built by its chain");
        assert_eq!((right, name), (false, "KpfBiAnswerPriceToken"));
        let asg = ab.sign(&keys).expect("signed");
        assert!(kpf_protocol::verify::verify(&asg.tx, &asg.entries).is_ok(), "the token row answered WRONG, taken");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
