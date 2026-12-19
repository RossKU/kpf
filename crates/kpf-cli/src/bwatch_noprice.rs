//! The loop's duties of the committee's silence (docs/DESIGN-SILENCE.md 5.1 and "As built"): a statement of no price of
//! the folder, the other side's or its own (review S7), answered at once by a price of the leg's committee and market
//! the folder holds (D's day note where it asks one; a day note of a day at or after t0; a citation of a price note of a
//! time from t0 on, at a node), else said with the time it applies from; applied from Q; and, with the job `no-price`, a
//! statement of the participant's own side where an exit waits on a silent committee: an option of the folder ended
//! `--no-price-after` DAA ago (36,000, an hour, by default) with no day note of its day in the folder, its close at the
//! day waiting. Never to hold off a liquidation of its own side: the loop states none where its side stands below its
//! line (an option's writer below its maintenance at the day's absent price is not known: the loop states only for the
//! holder, whose close at the day is what waits).

use super::*;
use kpf_protocol::no_price::{self as np, Ending, NoPriceObj, NoPriceSource};

/// What `--no-price-after` says, or an hour.
pub(super) fn after(w: &Watch) -> i64 {
    w.a.get("no-price-after").and_then(|s| s.parse::<i64>().ok()).unwrap_or(36_000)
}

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

/// The duties of this round over the folder's statements of no price and the participant's option positions.
pub(super) fn duties(w: &Watch, node: &mut N, pool: &mut Vec<KeyUtxo>, all: &[Entry], now: i64, alarms: &mut Vec<String>) {
    for en in all {
        let BilateralObj::NoPrice(o) = &en.l.obj else { continue };
        if let Err(x) = one(w, node, pool, en, o, now, alarms) {
            alarms.push(format!("the statement of no price {}: {x}", en.path));
        }
    }
    if w.jobs.contains(&"no-price") && !w.delegate {
        if let Err(x) = state_own(w, node, pool, all, now, alarms) {
            alarms.push(format!("a statement of no price of the participant's own was not sent: {x}"));
        }
    }
}

/// One statement of no price: applied from Q, else answered by a price the folder holds, else said.
fn one(w: &Watch, node: &mut N, pool: &mut Vec<KeyUtxo>, en: &Entry, o: &NoPriceObj, now: i64, alarms: &mut Vec<String>) -> R<()> {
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
    let asked = i64::from_le_bytes(o.said[16..24].try_into().expect("8 bytes"));
    let market: [u8; 32] = o.said[25..57].try_into().expect("32 bytes");
    let committee: [u8; 32] = o.said[58..90].try_into().expect("32 bytes");
    // (A day note of the folder that answers it: D's where it asks one, else of a day at or after t0.)
    let day = day_notes(w).into_iter().find(|(_, n)| n.committee == committee && n.market == market && if asked > 0 { n.day == asked } else { n.day >= o.st.t0 });
    if let Some((path, _)) = day {
        let note = crate::ccmds::day_note_of(&path, node, w.net)?;
        let how = np::answer_refusal(&o.st, &o.said, &NoPriceSource::Day(&note)).map_err(|x| x.to_string())?;
        let s = script(w, &lib, "KpfBiAnswerNoPrice", node)?;
        let coin = coin_of(w, pool)?;
        let b = np::no_price_answer_as(&lib, &obj, &o.said, &s, NoPriceSource::Day(&note), w.funder, how, payer(w, &coin)).map_err(e)?;
        return answered(w, node, &lib, b, o, how, false, alarms);
    }
    if asked == 0 {
        // (A price note of the folder of the leg's market at a grid time from t0 on, the earliest first.)
        let found = (0..=36).map(|k| o.st.t0 + 100 * k).find_map(|t| notes_of(w, Some(&lib), &market, Some(&committee), t).into_iter().next());
        if let (Some((path, _)), Some(n)) = (found, node.as_mut()) {
            let (cited, commit) = crate::ncmds::cited_of(&path, n)?;
            kpf_protocol::verify::set_chain_view(vec![(cited.witness.block, commit)]);
            let copy = crate::ncmds::copy_at(&lib, "KpfPriceCite", node, w.net, &[])?;
            let how = np::answer_refusal(&o.st, &o.said, &NoPriceSource::Cite(&copy, &cited)).map_err(|x| x.to_string())?;
            let s = script(w, &lib, "KpfBiAnswerNoPrice", node)?;
            let coin = coin_of(w, pool)?;
            let b = np::no_price_answer_as(&lib, &obj, &o.said, &s, NoPriceSource::Cite(&copy, &cited), w.funder, how, payer(w, &coin)).map_err(e)?;
            return answered(w, node, &lib, b, o, how, true, alarms);
        }
    }
    let from = o.applies_from(landed);
    if now >= from {
        return applied(w, node, pool, en, o, &obj, alarms);
    }
    alarms.push(format!(
        "the statement of no price {} (t0 {}{}): no price that answers it is in the folder; {}; its fallback close applies from DAA {from} ({} DAA from now)",
        en.path,
        o.st.t0,
        if asked > 0 { format!(", no day note of D {asked}") } else { String::new() },
        if asked > 0 { format!("D's day note answers it ({} back to its stater less 0.1 KAS)", fmt_kas(o.st.bond as i128)) } else { "a price note of the leg's market from t0 on answers it (members' posts of t0, written as a note, or a day note of a day from t0)".to_string() },
        from - now
    ));
    Ok(())
}

/// The answer sent, the position's file written again.
#[allow(clippy::too_many_arguments)]
fn answered(w: &Watch, node: &mut N, lib: &[u8; 32], b: OBuilt, o: &NoPriceObj, how: Ending, cited: bool, alarms: &mut Vec<String>) -> R<()> {
    let fp = crate::nprice_cmds::FamPos::of_bytes(o.field, &o.family)?;
    let mut made = vec![fp.made(0, lib), Made2::Script(1, "KpfBiAnswerNoPrice")];
    if cited {
        made.push(Made2::Script(2, "KpfPriceCite"));
    }
    send(w, node, "statement answer (a statement of no price)", b, None, lib, &made)?;
    alarms.push(match how {
        Ending::False => format!("a statement of no price at t0 {} answered by a price of its time: false, half its bond ({} KAS) to the loop's funder, the rest to the other side", o.st.t0, fmt_kas((o.st.bond / 2) as i128)),
        Ending::Ended => format!("a statement of no price at t0 {} answered by a later price: the silence ended, its bond back to its stater less 0.1 KAS", o.st.t0),
    });
    Ok(())
}

/// The fallback close applied from Q, the notes' files written.
fn applied(w: &Watch, node: &mut N, pool: &mut Vec<KeyUtxo>, en: &Entry, o: &NoPriceObj, obj: &OLive<Statement>, alarms: &mut Vec<String>) -> R<()> {
    let lib = en.l.lib;
    let s = script(w, &lib, "KpfStmtApply", node)?;
    let coin = coin_of(w, pool)?;
    let b = kpf_protocol::bilateral_build::bilateral_apply(&lib, obj, &s, payer(w, &coin)).map_err(e)?;
    let made = crate::nprice_cmds::apply_made(o, &b, &lib)?;
    send(w, node, "statement apply (the fallback close)", b, None, &lib, &made)?;
    alarms.push(format!("the fallback close of the statement of no price {} applied (t0 {}, Q {})", en.path, o.st.t0, o.st.dispute_period));
    Ok(())
}

/// The participant's own statement of no price where its close at an option's day waits: an option position of the
/// folder where the participant's key is the holder's, its option ended `after` ago with no day note of its day in the
/// folder, no statement of no price of it in the folder.
fn state_own(w: &Watch, node: &mut N, pool: &mut Vec<KeyUtxo>, all: &[Entry], now: i64, alarms: &mut Vec<String>) -> R<()> {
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
        let Ok(Some(fp)) = crate::nprice_cmds::FamPos::of_file(&v) else { continue };
        let crate::nprice_cmds::FamPos::Opt(op) = &fp else { continue };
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
        let sc = script(w, &lib, s.script(), node)?;
        let coin = coin_of(w, pool)?;
        let b = np::no_price_state_as(&lib, &pos, &sc, &st, &said, payer(w, &coin)).map_err(e)?;
        let (field, family) = crate::nprice_cmds::bound_family(&fp, holder, t0);
        let obj = NoPriceObj { on: s.bound(holder, t0), st, said, field, family };
        send(w, node, "position no-price (no day note of D)", b, Some(Bound::Land(t0 + i64::from_le_bytes(s.moving[94..102].try_into().expect("8")))), &lib, &[Made2::Obj(0, BilateralObj::NoPrice(obj), None), Made2::Script(1, s.script())])?;
        alarms.push(format!("{path}: no day note of D {} {wait} DAA after it: the holder's statement of no price sent (docs/DESIGN-SILENCE.md 5.1); its fallback close a day after it lands, the premium back to the holder less what its marks took", l.day));
    }
    Ok(())
}
