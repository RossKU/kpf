//! The loop's duties of the committee's silence (docs/DESIGN-SILENCE.md 5.1, "As built" and decisions 181 to 184): a
//! statement of no price of the folder, the other side's or its own (review S7), answered at once by a price of the
//! leg's committee and market (D's day note where it asks one; a day note of a day at or after t0; a citation of a price
//! note of a time from t0 on, at a node); where the folder holds no note of a time from t0, the note written from the
//! members' prices of the earliest time from t0 at which they reach the quorum (their posts read from t0 at the node, or
//! `--signed-prices`), cited a round later; D's day note looked for on chain and written from the members' day posts
//! (`bwatch_option::notes_found`); else said with the time it applies from, and applied from Q. With the job `no-price`
//! (on by default), a statement of the participant's own side where an exit waits on a silent committee: an option of
//! the folder ended `--no-price-after` DAA ago (36,000, an hour, by default) with no day note of its day in the folder,
//! its close at the day waiting (the holder's alone); or a close or a liquidation of its own key whose price was
//! disputed and not answered, `--no-price-after` DAA after its time with no price of that market seen since. Never to
//! hold off a liquidation of its own side: none where its side stands below its line at the feed's newest reading, or
//! where that reading is not judged; none on a market for a day after its own there was answered by a note of its time
//! that landed late (review S1).

use super::*;
use kpf_protocol::bilateral::KIND_POSITION_CLOSE;
use kpf_protocol::either::EitherObj;
use kpf_protocol::no_price::{self as np, Ending, NoPriceObj, NoPriceSource};
use kpf_protocol::thin::P_PRICE;

use crate::nprice_cmds::FamPos;

/// What `--no-price-after` says, or an hour.
pub(super) fn after(w: &Watch) -> i64 {
    w.a.get("no-price-after").and_then(|s| s.parse::<i64>().ok()).unwrap_or(36_000)
}

/// A day: how long the loop states nothing by itself on a market after an aimed silence there (decision 184).
const REST_DAA: i64 = 864_000;

/// The day notes of the folder (as `day write` and the members' loops write them): (path, the note).
fn day_notes(w: &Watch) -> Vec<(String, kpf_protocol::committee::DayNote)> {
    let Ok(rd) = std::fs::read_dir(&w.dir) else { return vec![] };
    let mut v = vec![];
    for p in rd.flatten().map(|f| f.path().display().to_string()) {
        if !p.ends_with(".json") {
            continue;
        }
        if let Ok((_, n)) = crate::ccmds::day_note_fields(&p) {
            v.push((p, n));
        }
    }
    v.sort_by(|a, b| a.0.cmp(&b.0));
    v
}

/// The statements of no price of the folder that ask no day and that no price note of the folder answers: each its leg's
/// committee and market (as a leg) and its t0, whose members' posts `posts_pass` reads from t0 (decision 181).
pub(super) fn posts_wanted(w: &Watch, all: &[Entry]) -> Vec<(kpf_protocol::cross::XLeg, i64)> {
    let mut v: Vec<(kpf_protocol::cross::XLeg, i64)> = vec![];
    for en in all {
        let BilateralObj::NoPrice(o) = &en.l.obj else { continue };
        let Some((_, _, asked, market, committee, _)) = np::said_read(&o.said) else { continue };
        if asked > 0 || !super::notes_from(w, &en.l.lib, &market, &committee, o.st.t0).is_empty() {
            continue;
        }
        if !v.iter().any(|(l, t)| l.market == market && l.committee == committee && *t == o.st.t0) {
            v.push((super::leg_of(&committee, &market), o.st.t0));
        }
    }
    v
}

/// The option legs whose day note a statement of no price of the folder asks ("no day note of D"), each once, with
/// whether one side of its position is a watched key's: the loop then writes that note where the members' day posts
/// reach the quorum, with job days or without (decision 182).
pub(super) fn days_asked(w: &Watch) -> Vec<(kpf_protocol::options::Leg, bool)> {
    let mut v: Vec<(kpf_protocol::options::Leg, bool)> = vec![];
    for en in super::folder(w).0 {
        let BilateralObj::NoPrice(o) = &en.l.obj else { continue };
        let Some((_, _, asked, ..)) = np::said_read(&o.said) else { continue };
        if asked <= 0 {
            continue;
        }
        let Ok(FamPos::Opt(op)) = FamPos::of_bytes(o.field, &o.family) else { continue };
        let mine = w.me.contains(&o.on.key_of(1)) || w.me.contains(&o.on.key_of(2));
        for l in op.legs.iter().filter(|l| l.is_option() && l.day == asked) {
            match v.iter_mut().find(|(x, _)| (x.committee, x.market, x.day) == (l.committee, l.market, l.day)) {
                Some(x) => x.1 |= mine,
                None => v.push((*l, mine)),
            }
        }
    }
    v
}

/// The DAA until which the loop states nothing by itself on `market` (decision 184), where it rests.
fn resting(state: &State, market: &[u8; 32], now: i64) -> Option<i64> {
    state.np_rest.iter().find(|(m, u)| *m == to_hex(market) && *u > now).map(|(_, u)| *u)
}

/// The duties of this round over the folder's statements of no price, the participant's option positions and its exits
/// that wait on a silent committee.
pub(super) fn duties(w: &Watch, node: &mut N, state: &mut State, pool: &mut Vec<KeyUtxo>, all: &[Entry], now: i64, alarms: &mut Vec<String>) {
    state.np_rest.retain(|(_, u)| *u > now);
    for en in all {
        let BilateralObj::NoPrice(o) = &en.l.obj else { continue };
        if let Err(x) = one(w, node, state, pool, en, o, now, alarms) {
            alarms.push(format!("the statement of no price {}: {x}", en.path));
        }
    }
    if w.jobs.contains(&"no-price") && !w.delegate {
        if let Err(x) = state_own(w, node, state, pool, all, now, alarms) {
            alarms.push(format!("a statement of no price of the participant's own was not sent: {x}"));
        }
        exits_seen(w, state, all);
        if let Err(x) = state_exits(w, node, state, pool, all, now, alarms) {
            alarms.push(format!("a statement of no price for an exit that waits was not sent: {x}"));
        }
    }
}

/// One statement of no price: answered by a price the folder holds; else, where it asks no day, the note that answers it
/// written from the members' prices (decision 181); else applied from Q, or said.
#[allow(clippy::too_many_arguments)]
fn one(w: &Watch, node: &mut N, state: &mut State, pool: &mut Vec<KeyUtxo>, en: &Entry, o: &NoPriceObj, now: i64, alarms: &mut Vec<String>) -> R<()> {
    let lib = en.l.lib;
    let Some(landed) = en.l.f.daa else {
        alarms.push(format!("the statement of no price {} has not landed (its DAA is not known): it is answered or applied once it has", en.path));
        return Ok(());
    };
    let obj = OLive { daa: landed, ..crate::bilateral_cmds::live(&en.l, o.st) };
    if !o.st.in_time(landed) {
        alarms.push(format!("the statement of no price {} landed past its max delay: `statement void` ends it, most of its bond back", en.path));
        return Ok(());
    }
    let (_, _, asked, market, committee, _) = np::said_read(&o.said).ok_or("what it says is not a statement of no price's 122 bytes")?;
    // (A day note of the folder that answers it: D's where it asks one, else of a day at or after t0.)
    let day = day_notes(w).into_iter().find(|(_, n)| n.committee == committee && n.market == market && if asked > 0 { n.day == asked } else { n.day >= o.st.t0 });
    if let Some((path, _)) = day {
        let note = crate::ccmds::day_note_of(&path, node, w.net)?;
        let how = np::answer_refusal(&o.st, &o.said, &NoPriceSource::Day(&note)).map_err(|x| x.to_string())?;
        let s = script(w, &lib, "KpfBiAnswerNoPrice", node)?;
        let coin = coin_of(w, pool)?;
        let b = np::no_price_answer_as(&lib, &obj, &o.said, &s, NoPriceSource::Day(&note), w.funder, how, payer(w, &coin)).map_err(e)?;
        return answered(w, node, state, &lib, b, o, how, None, now, alarms);
    }
    let mut unwritten = None;
    // (A price note of the folder of the leg's market and committee under the library, of a time from t0 on, the earliest
    // first: decision 181, any later time, however long the members took.)
    let noted = if asked == 0 { super::notes_from(w, &lib, &market, &committee, o.st.t0).into_iter().next() } else { None };
    if let Some((path, t)) = &noted {
        match node.as_mut() {
            Some(n) => {
                let (cited, at) = crate::ncmds::cited_of(path, n)?;
                kpf_protocol::verify::set_chain_view(vec![(cited.witness.block, at)]);
                let copy = crate::ncmds::copy_at(&lib, "KpfPriceCite", node, w.net, &[])?;
                let how = np::answer_refusal(&o.st, &o.said, &NoPriceSource::Cite(&copy, &cited)).map_err(|x| x.to_string())?;
                let s = script(w, &lib, "KpfBiAnswerNoPrice", node)?;
                let coin = coin_of(w, pool)?;
                let b = np::no_price_answer_as(&lib, &obj, &o.said, &s, NoPriceSource::Cite(&copy, &cited), w.funder, how, payer(w, &coin)).map_err(e)?;
                return answered(w, node, state, &lib, b, o, how, Some(path), now, alarms);
            }
            None => alarms.push(format!("the statement of no price {}: the committee's price note {path} of DAA {t} answers it; its citation reads the chain block that accepted it (give --node)", en.path)),
        }
    } else if asked == 0 {
        // (Decision 181: no note of the folder answers it: the note written from the members' prices of the earliest time
        // from t0 at which they reach the quorum, any window (no band is read), cited in a round once in a block; nothing
        // else is done of it this round, its fallback close neither.)
        match super::quorum_from(w, &super::leg_of(&committee, &market), o.st.t0, node) {
            Ok((t, table, windows)) => {
                let (p, said) = super::note_sent(w, node, pool, &lib, &table, &windows[0])?;
                alarms.push(format!("{said}; its note {} answers the statement of no price {} (t0 {}) by a price of DAA {t}{}: it is cited in a round once it is in a block (docs/DESIGN-SILENCE.md, decision 181)", p.display(), en.path, o.st.t0, if t - o.st.t0 <= P_PRICE { ", of its time: the statement false, half its bond to the funder" } else { ", later than its time: the silence ended, 0.1 KAS to the funder" }));
                return Ok(());
            }
            Err(why) => unwritten = Some(why),
        }
    }
    let from = o.applies_from(landed);
    if now >= from {
        return applied(w, node, pool, en, o, &obj, alarms);
    }
    if noted.is_some() {
        return Ok(());
    }
    alarms.push(format!(
        "the statement of no price {} (t0 {}{}): no price that answers it is in the folder; {}; its fallback close applies from DAA {from} ({} DAA from now)",
        en.path,
        o.st.t0,
        if asked > 0 { format!(", no day note of D {asked}") } else { String::new() },
        if asked > 0 {
            format!("D's day note answers it ({} back to its stater less 0.1 KAS): the loop looks for it on chain with --node and writes it where the members' day posts reach the quorum (decision 182)", fmt_kas(o.st.bond as i128))
        } else {
            format!("a price note of the leg's market from t0 on answers it, which the loop writes from the members' prices where they reach the quorum (decision 181; not this round: {})", unwritten.unwrap_or_default())
        },
        from - now
    ));
    Ok(())
}

/// The answer sent, the position's file written again; where the loop's own statement was answered by a price of its
/// time whose note landed more than `P_PRICE` after it (an aimed silence, review S1), the loop rests on that market for
/// a day (decision 184).
#[allow(clippy::too_many_arguments)]
fn answered(w: &Watch, node: &mut N, state: &mut State, lib: &[u8; 32], b: OBuilt, o: &NoPriceObj, how: Ending, cited: Option<&str>, now: i64, alarms: &mut Vec<String>) -> R<()> {
    let fp = FamPos::of_bytes(o.field, &o.family)?;
    let mut made = vec![fp.made(0, lib), Made2::Script(1, "KpfBiAnswerNoPrice")];
    if cited.is_some() {
        made.push(Made2::Script(2, "KpfPriceCite"));
    }
    send(w, node, "statement answer (a statement of no price)", b, None, lib, &made)?;
    alarms.push(match how {
        Ending::False => format!("a statement of no price at t0 {} answered by a price of its time, or a day note that stood a minute before it: false, half its bond ({} KAS) to the loop's funder, the rest to the other side", o.st.t0, fmt_kas((o.st.bond / 2) as i128)),
        Ending::Ended => format!("a statement of no price at t0 {} answered by a later price: the silence ended, its bond back to its stater less 0.1 KAS", o.st.t0),
    });
    let own = w.me.contains(&o.st.stater_key) || super::loop_key(w, &o.st.stater_key);
    if let (Ending::False, true, Some(path), Some(n)) = (how, own, cited, node.as_mut()) {
        match crate::ncmds::note_landed(path, n) {
            Ok(d) if d as i64 > o.st.t0 + P_PRICE => {
                let market: [u8; 32] = o.said[25..57].try_into().expect("32 bytes");
                state.np_rest.retain(|(m, _)| *m != to_hex(&market));
                state.np_rest.push((to_hex(&market), now + REST_DAA));
                alarms.push(format!("an aimed silence (review S1): the participant's own statement of no price at t0 {} was answered by a price of its time whose note landed at DAA {d}, more than {P_PRICE} DAA after it: the loop states no more by itself on the market {} for a day, until DAA {} (decision 184)", o.st.t0, &to_hex(&market)[..16], now + REST_DAA));
            }
            Ok(_) => {}
            Err(x) => println!("the landing of the note that answered the participant's own statement of no price was not read ({x}): no rest is kept of it"),
        }
    }
    Ok(())
}

/// The fallback close applied from Q, the notes' files written.
fn applied(w: &Watch, node: &mut N, pool: &mut Vec<KeyUtxo>, en: &Entry, o: &NoPriceObj, obj: &OLive<Statement>, alarms: &mut Vec<String>) -> R<()> {
    let lib = en.l.lib;
    let coin = coin_of(w, pool)?;
    let s = script(w, &lib, kpf_protocol::split::apply_part(&obj.s.outs.bytes()), node)?;
    let b = kpf_protocol::bilateral_build::bilateral_apply(&lib, obj, &s, payer(w, &coin)).map_err(e)?;
    let made = crate::nprice_cmds::apply_made(o, &b, &lib)?;
    send(w, node, "statement apply (the fallback close)", b, None, &lib, &made)?;
    alarms.push(format!("the fallback close of the statement of no price {} applied (t0 {}, Q {})", en.path, o.st.t0, o.st.dispute_period));
    Ok(())
}

/// The participant's own statement of no price where its close at an option's day waits: an option position of the
/// folder where the participant's key is the holder's, its option ended `after` ago with no day note of its day in the
/// folder, no statement of no price of it in the folder, and its market not resting (decision 184).
fn state_own(w: &Watch, node: &mut N, state: &State, pool: &mut Vec<KeyUtxo>, all: &[Entry], now: i64, alarms: &mut Vec<String>) -> R<()> {
    let wait = after(w);
    let pending: Vec<[u8; 32]> = all.iter().filter_map(|en| match &en.l.obj {
        BilateralObj::NoPrice(o) => Some(o.st.position),
        _ => None,
    }).collect();
    let notes = day_notes(w);
    let Ok(rd) = std::fs::read_dir(&w.dir) else { return Ok(()) };
    let mut paths: Vec<String> = rd.flatten().map(|f| f.path().display().to_string()).filter(|p| p.ends_with("-option-position.json")).collect();
    paths.sort();
    for path in paths {
        let Ok(v) = read_json(&path) else { continue };
        let Ok(Some(fp)) = FamPos::of_file(&v) else { continue };
        let FamPos::Opt(op) = &fp else { continue };
        let s = fp.silent();
        let Some(l) = op.legs.iter().find(|l| l.is_option()) else { continue };
        let holder = l.holder();
        if !w.me.contains(&s.key_of(holder)) {
            continue;
        }
        if !w.keys.has(&s.key_of(holder)) {
            alarms.push(format!("{path}: the holder's key is watched and not held by the loop: it states no statement of no price for it"));
            continue;
        }
        if now < l.day + wait || notes.iter().any(|(_, n)| n.market == l.market && n.committee == l.committee && n.day == l.day) {
            continue;
        }
        if let Some(u) = resting(state, &l.market, now) {
            println!("{path}: no day note of D {}, and the loop rests on its market until DAA {u} after an aimed silence (decision 184): no statement of no price by itself", l.day);
            continue;
        }
        let t0 = (now - 10).div_euclid(100) * 100;
        let k = op.legs.iter().position(|x| x.is_option()).map(|i| i + 1).unwrap_or(1);
        let f = crate::files::ObjFile::from_json(&v).map_err(|x| format!("{path}: {x}"))?;
        let lib = kpf_protocol::error::hex32(v.get("library").and_then(Value::as_str).ok_or("no library")?).map_err(e)?;
        if pending.iter().any(|p| *p == s.bound(holder, t0).hash()) {
            continue;
        }
        if let Some(why) = s.refusal(holder, k, t0, f.amount as i64, &s.key_of(holder)) {
            alarms.push(format!("{path}: no day note of D {} {wait} DAA after it, and no statement of no price is stated: {why}", l.day));
            continue;
        }
        let (st, said) = s.statement(holder, k, t0, f.amount as i64).map_err(e)?;
        let pos = OLive { s: s.clone(), value: f.amount, id: (f.covenant_id != kaspa_consensus_core::Hash::default()).then_some(f.covenant_id), op: f.op, daa: f.daa.unwrap_or(0) };
        let sc = script(w, &lib, s.part(), node)?;
        let coin = coin_of(w, pool)?;
        let b = np::no_price_state_as(&lib, &pos, &sc, &st, &said, payer(w, &coin)).map_err(e)?;
        let (field, family) = crate::nprice_cmds::bound_family(&fp, holder, t0);
        let obj = NoPriceObj { on: s.bound(holder, t0), st, said, field, family };
        send(w, node, "position no-price (no day note of D)", b, Some(Bound::Land(t0 + i64::from_le_bytes(s.moving[94..102].try_into().expect("8")))), &lib, &[Made2::Obj(0, BilateralObj::NoPrice(obj), None), Made2::Script(1, s.script())])?;
        alarms.push(format!("{path}: no day note of D {} {wait} DAA after it: the holder's statement of no price sent (docs/DESIGN-SILENCE.md 5.1); its fallback close a day after it lands, the premium back to the holder less what its marks took", l.day));
    }
    Ok(())
}

/// The futures position of the folder's object `o` (both margins in the position, or of 249 bytes) whose id is `id`
/// (`position_id`), standing or bound by a statement, a disputed point or a statement of no price.
fn of_id(o: &BilateralObj, id: &str) -> bool {
    let x = match o {
        BilateralObj::Position(x) | BilateralObj::Statement { on: x, .. } | BilateralObj::Pointed { on: x, .. } => x.clone(),
        BilateralObj::Either(EitherObj::Position(e)) | BilateralObj::Either(EitherObj::Statement { on: e, .. }) | BilateralObj::Either(EitherObj::Pointed { on: e, .. }) => e.x.clone(),
        BilateralObj::NoPrice(n) => match FamPos::of_bytes(n.field, &n.family) {
            Ok(FamPos::Bi(x)) => x,
            Ok(FamPos::Ei(e)) => e.x,
            _ => return false,
        },
        _ => return false,
    };
    super::position_id(&x) == id
}

/// Decision 183: the exits of the participant's own keys that wait on a silent committee, kept in the loop's state: a
/// close or a liquidation its key stated on a futures position (183 bytes or 249) whose price point is disputed, which
/// lapses where nobody can answer it. A withdrawal or a mark is no exit: none is kept of it.
fn exits_seen(w: &Watch, state: &mut State, all: &[Entry]) {
    for en in all {
        let (x, q) = match &en.l.obj {
            BilateralObj::Pointed { on, q, .. } => (on, q),
            BilateralObj::Either(EitherObj::Pointed { on, q, .. }) => (&on.x, q),
            _ => continue,
        };
        let st = &q.st;
        if ![KIND_POSITION_CLOSE, KIND_POSITION_LIQUIDATE].contains(&st.kind) || !kpf_protocol::post::price_point(st.kind, q.point) {
            continue;
        }
        let Some(side) = [SIDE_A, SIDE_B].into_iter().find(|s| x.key_of(*s) == Some(st.stater_key)) else { continue };
        if !w.me.contains(&st.stater_key) || !w.keys.has(&st.stater_key) {
            continue;
        }
        let id = super::position_id(x);
        if !state.np_waits.iter().any(|(p, ..)| *p == id) {
            println!("an exit waits on the committee: the {} of {} stated at DAA {} is disputed at its price (point {}); where nobody answers it and no price of its market comes, the loop states that no price came since a time {} DAA after it (docs/DESIGN-SILENCE.md 5.1, decision 183)", if st.kind == KIND_POSITION_CLOSE { "close" } else { "liquidation" }, en.path, st.t0, q.point, after(w));
            state.np_waits.push((id, q.point / 2, side, st.t0));
        }
    }
}

/// Whether `side` of the futures position `fp` (holding `held`) stands below its line at the newest grid reading of its
/// markets (decision 183: never to hold off a liquidation of its own side), each row moved against it as the other side
/// would state its liquidation; a side behind its reserve is never liquidated by the other's loop. `Err`: why it is not
/// judged (no reading of each market at one grid time, or one older than the max delay).
fn below_line(w: &Watch, fp: &FamPos, side: i64, held: i64, now: i64) -> Result<bool, String> {
    let x = match fp {
        FamPos::Bi(x) => x,
        FamPos::Ei(e) => &e.x,
        _ => return Err("not a futures position".into()),
    };
    let (tr, read) = super::readings_at(w, &x.legs, 0)?.ok_or_else(|| "no reading of its markets' feeds at one grid time (--feed-log MARKET=FILE)".to_string())?;
    if now - tr > x.t.late_daa {
        return Err(format!("the newest reading of its feeds, of DAA {tr}, is older than the max delay"));
    }
    let prices: Vec<i64> = x.legs.iter().zip(&read).map(|(l, p)| super::shade(*p, KIND_POSITION_LIQUIDATE, side, l, x.t.g_bps)).collect();
    Ok(match fp {
        FamPos::Bi(x) => matches!(x.liq_or_step(side, &prices, tr, held), Ok(Some(_))),
        FamPos::Ei(e) if e.behind(side) => false,
        FamPos::Ei(e) if e.x.legs.len() == 1 => matches!(e.liq_or_step(side, prices[0], tr, held, None), Ok(Some(_))),
        FamPos::Ei(e) => matches!(e.legs_liq_or_step(side, &prices, tr, held, None), Ok(Some(_))),
        _ => true,
    })
}

/// Decision 183: the participant's own statement of no price for an exit that waits (`exits_seen`), once its position
/// stands again (its disputed price lapsed), `--no-price-after` DAA after the exit's time with no price of the leg's
/// market seen at or after it, its market not resting, and its side not below its line. The wait ends where the
/// position is gone from the folder, where a price of the market is seen (the committee spoke: the exit is the
/// participant's to state again), or once the statement is sent.
fn state_exits(w: &Watch, node: &mut N, state: &mut State, pool: &mut Vec<KeyUtxo>, all: &[Entry], now: i64, alarms: &mut Vec<String>) -> R<()> {
    let wait = after(w);
    for (id, k, side, t0) in state.np_waits.clone() {
        let standing = all.iter().find_map(|en| match &en.l.obj {
            BilateralObj::Position(x) if super::position_id(x) == id => Some((en, FamPos::Bi(x.clone()), x.clone())),
            BilateralObj::Either(EitherObj::Position(p)) if super::position_id(&p.x) == id => Some((en, FamPos::Ei(p.clone()), p.x.clone())),
            _ => None,
        });
        let Some((en, fp, x)) = standing else {
            if !all.iter().any(|en| of_id(&en.l.obj, &id)) {
                state.np_waits.retain(|(p, ..)| *p != id);
                println!("the exit of the position {id} that waited on the committee: the position is no longer in the folder, and is no more waited on");
            }
            continue;
        };
        let Some(leg) = x.legs.get((k as usize).wrapping_sub(1)).copied() else {
            state.np_waits.retain(|(p, ..)| *p != id);
            continue;
        };
        if let Some(t) = super::price_seen(w, &leg.market, &leg.committee).filter(|t| *t >= t0) {
            state.np_waits.retain(|(p, ..)| *p != id);
            println!("{}: the exit that waited on the committee since DAA {t0}: a price of its market of DAA {t} is seen, so the committee speaks; it is its participant's to state again (decision 183)", en.path);
            continue;
        }
        if let Some(u) = resting(state, &leg.market, now) {
            println!("{}: an exit waits on the committee since DAA {t0}, and the loop rests on its market until DAA {u} after an aimed silence (decision 184): no statement of no price by itself", en.path);
            continue;
        }
        if now < t0 + wait {
            println!("{}: an exit waits on the committee since DAA {t0}: with no price of its market seen, the loop states that no price came since a time from DAA {}", en.path, t0 + wait);
            continue;
        }
        let held = en.l.f.amount as i64;
        match below_line(w, &fp, side, held, now) {
            Ok(false) => {}
            Ok(true) => {
                alarms.push(format!("{}: an exit waits on the committee since DAA {t0}, and side {} stands below its line at its feed's newest reading: no statement of no price, never to hold off a liquidation of its own side (docs/DESIGN-SILENCE.md 5.1)", en.path, side_word(side)));
                continue;
            }
            Err(why) => {
                alarms.push(format!("{}: an exit waits on the committee since DAA {t0}, and side {}'s standing is not judged ({why}): no statement of no price, never to hold off a liquidation of its own side", en.path, side_word(side)));
                continue;
            }
        }
        let s = fp.silent();
        let key = s.key_of(side);
        if !w.keys.has(&key) {
            alarms.push(format!("{}: an exit waits on the committee, and side {}'s key is not held by the loop: no statement of no price", en.path, side_word(side)));
            continue;
        }
        let nt0 = (now - 10).div_euclid(100) * 100;
        if let Some(why) = s.refusal(side, k as usize, nt0, held, &key) {
            alarms.push(format!("{}: an exit waits on the committee since DAA {t0}, and no statement of no price is stated: {why}", en.path));
            continue;
        }
        let (st, said) = s.statement(side, k as usize, nt0, held).map_err(e)?;
        let lib = en.l.lib;
        let pos = OLive { s: s.clone(), value: en.l.f.amount, id: (en.l.f.covenant_id != kaspa_consensus_core::Hash::default()).then_some(en.l.f.covenant_id), op: en.l.f.op, daa: en.l.f.daa.unwrap_or(0) };
        let sc = script(w, &lib, s.part(), node)?;
        let coin = coin_of(w, pool)?;
        let b = np::no_price_state_as(&lib, &pos, &sc, &st, &said, payer(w, &coin)).map_err(e)?;
        let (field, family) = crate::nprice_cmds::bound_family(&fp, side, nt0);
        let late = i64::from_le_bytes(s.moving[94..102].try_into().expect("8"));
        let bond = st.bond;
        let obj = NoPriceObj { on: s.bound(side, nt0), st, said, field, family };
        send(w, node, "position no-price (an exit waits)", b, Some(Bound::Land(nt0 + late)), &lib, &[Made2::Obj(0, BilateralObj::NoPrice(obj), None), Made2::Script(1, s.script())])?;
        state.np_waits.retain(|(p, ..)| *p != id);
        alarms.push(format!("{}: an exit waited on the committee since DAA {t0} with no price of its market seen: side {}'s statement of no price sent at t0 {nt0}, naming leg {k}, its bond {} KAS (docs/DESIGN-SILENCE.md 5.1, decision 183); its fallback close a day after it lands, each side paid as its last strike left it", en.path, side_word(side), fmt_kas(bond as i128)));
    }
    Ok(())
}
