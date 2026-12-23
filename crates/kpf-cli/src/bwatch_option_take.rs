//! The taker of options and the reserve owner's duties on its written options, step O3c (docs/DESIGN-OPTIONS.md 4.3,
//! 8.1 6; "As built, O3c", decisions 107 to 115).
//!
//! 1. Job take (`takes`, the participant's own loop): every writer's order of a series' book behind a reserve that backs
//!    the other side of a position of the keys (of the 249 form, futures or options), not the keys' own, valued at the
//!    present (`valued`: the market's newest reading or the committee's note of it, the volatility of `--vol-log
//!    MARKET=FILE`) and taken where its premium is below the value a taker reads (`Series::value_taken`, Black's at three
//!    quarters of the log's volatility) by more than `VALUE_LEAST` for all its units, and its day is beyond a statement's
//!    life: a holder's order facing it placed `TAKE_LEAD` before its rest's end, of the most units within `--take-budget`
//!    (one budget with the futures taker's) that its reserve takes, and matched at the rest's end beside a copy of the take
//!    (`KpfOrderMatchBehindOption.write`). A holder's order whose aim is gone or no longer below its value is cancelled.
//!    The position the match makes is the holder's in the position: the loop's option duties mark its gain and close it
//!    at its day; it is counted in the budget until then.
//! 2. Job keep (`owner_duties`): a written option's note of the folder (`written-note`) applied to its reserve
//!    (`KpfResApplyLeftOptionBilateral`) where the reserve is of the keys or the note pays one of them, the reserve's file
//!    in the folder; and the keys' own writer's order behind their reserve that a taker would take at the present
//!    (placed below its value, or the market moved since) ended firm (decision 103) from its firm time.

use std::collections::HashMap;

use kpf_protocol::either::{EitherObj, EitherOrder, EitherRest};
use kpf_protocol::options::{DAY_DAA, VALUE_HAIRCUT_BPS};
use kpf_protocol::reserve::Reserve;
use kpf_protocol::state::{LONG, SHORT};

use super::*;

// (The least a taker gains below the value it reads, all the units of a take: decision 108.)
use crate::option_cmds::VALUE_LEAST;

/// The volatility log of `market` the loop holds (`--vol-log MARKET=FILE`, MARKET a market's file or its id).
pub(crate) fn vol_log_of(w: &Watch, market: &[u8; 32]) -> Option<String> {
    w.a.all("vol-log").into_iter().find_map(|f| {
        let (m, file) = f.split_once('=')?;
        let id = if m.len() == 64 && m.bytes().all(|b| b.is_ascii_hexdigit()) { kpf_protocol::error::hex32(m).ok()? } else { crate::ccmds::market_parts(m).ok()?.1 };
        (id == *market).then(|| file.to_string())
    })
}

/// The market's present a writer's order is valued at (decision 109): its price and what it is, and the volatility a
/// year of its log.
pub(crate) struct Valued {
    pub(crate) p: i64,
    pub(crate) from: String,
    pub(crate) sigma: f64,
}

/// `Valued` of the series `s` at `now`: the price as the futures taker reads the market's present (`present_price`: the
/// feed's newest reading no older than a grid interval and a half, the committee's note of it where the folder holds
/// one), the volatility as `option_cmds::vol_read` reads the market's log. Err: why it is not valued.
pub(crate) fn valued(w: &Watch, s: &Series, now: i64) -> Result<Valued, String> {
    let (p, from) = super::super::either::present_price(w, &s.terms, now)?;
    let f = vol_log_of(w, &s.terms.market).ok_or_else(|| format!("your loop holds no volatility log of its market {} (--vol-log MARKET=FILE, `tools/feed/volatility.py --sample 300`): no value is read", &to_hex(&s.terms.market)[..16]))?;
    let v = crate::option_cmds::vol_read(&f, Some(now))?;
    Ok(Valued { p, from, sigma: v.sigma })
}

/// The value said: a unit's as a taker reads it and at the log's volatility, the market, the days to the day.
fn value_said(s: &Series, v: &Valued, now: i64) -> String {
    format!("its value a unit {} KAS at {:.1} % a year ({} KAS at the log's {:.1} %), the market {} KAS ({}), {:.1} days to its day", fmt_kas(s.value_taken(v.p, v.sigma, now) as i128), v.sigma * (10_000 - VALUE_HAIRCUT_BPS) as f64 / 100.0, fmt_kas(s.value(v.p, v.sigma, now) as i128), v.sigma * 100.0, fmt_kas(v.p as i128), v.from, (s.day - now) as f64 / DAY_DAA as f64)
}

/// The series an order's file keeps, held to the order's template.
fn series_kept(l: &Loaded, tpl: &[u8; 32]) -> Option<Series> {
    let s = l.v.get("series").and_then(Value::as_str).and_then(|h| kpf_protocol::error::from_hex(h).ok()).and_then(|b| Series::from_bytes(&b).ok())?;
    (s.hash() == *tpl).then_some(s)
}

/// What a take of `n` units at `x` asks (decision 110): the holder's order's margin (the premium, and a note's least the
/// position keeps for the holder) and, with the bond of one statement on the position (twice its base, the maintenance's
/// rate of N_s, at the bond rate), what it asks of the take budget.
fn take_cost(s: &Series, n: i64, x: i64) -> Option<(i64, i64)> {
    let premium = i64::try_from(s.premium(n, x)).ok()?;
    let margin = premium.checked_add(kpf_protocol::reserve::NOTE_MIN)?;
    let base = kpf_protocol::bilateral::rate_up(i64::try_from(s.notional(n, x)).ok()?, s.terms.t.mmr_bps);
    let bond = kpf_protocol::bilateral::rate_up(base.checked_mul(2)?, s.terms.bond_bps);
    Some((margin, margin.checked_add(bond)?))
}

/// The most units of the writer's order `o` (holding `value`) a take is made of within `left` of the budget (decision
/// 110): its cost within it and the reserve `rs` taking the option in its row `row` (both fall with fewer units, so the
/// most is found by halving), then a match taking that many (`EitherOrder::filled`) and its gain below the value read
/// above `VALUE_LEAST`. None where no such count is.
#[allow(clippy::too_many_arguments)]
fn sized(s: &Series, o: &EitherOrder, value: i64, rs: &Reserve, row: usize, v: &Valued, now: i64, left: i64) -> Option<i64> {
    let fits = |n: i64| take_cost(s, n, o.price).is_some_and(|(_, c)| c <= left) && i64::try_from(s.premium(n, o.price)).ok().is_some_and(|p| kpf_protocol::option_behind::take_written(rs, &s.leg(n, o.price), row, p).is_ok());
    let n = if fits(o.left) {
        o.left
    } else {
        let (mut lo, mut hi) = (0i64, o.left);
        while lo < hi {
            let mid = lo + (hi - lo + 1) / 2;
            if fits(mid) {
                lo = mid;
            } else {
                hi = mid - 1;
            }
        }
        lo
    };
    (n > 0 && (n >= o.min_fill || n == o.left) && o.filled(value, n).is_ok() && s.below_value(n, o.price, v.p, v.sigma, now) > VALUE_LEAST as i128).then_some(n)
}

/// The loop's holder's order `m` (its file `men`) cancelled by its key (`KpfOrderCancel`), all it holds back to it.
fn cancel_own(w: &Watch, node: &mut N, pool: &mut Vec<KeyUtxo>, men: &Entry, m: &BilateralOrder, why: &str) -> R<()> {
    let c = coin_of(w, pool)?;
    let s = script(w, &men.l.lib, "KpfOrderCancelOwner", node)?;
    let b = tb::bilateral_cancel(&men.l.lib, &live(&men.l, *m), &s, payer(w, &c)).map_err(e)?;
    println!("take: your holder's order {} is cancelled, all it holds back to its key: {why}", men.path);
    super::send(w, node, "order cancel (the option taker's)", b, None, &men.l.lib, &[OMade::Script(1, "KpfOrderCancel")]).map(|_| ())
}

/// Duty 1 (job take): the option taker, as the module's head says.
#[allow(clippy::too_many_arguments)]
pub(crate) fn takes(w: &Watch, node: &mut N, state: &mut State, pool: &mut Vec<KeyUtxo>, all: &[Entry], now: i64, alarms: &mut Vec<String>, unfinished: &mut Vec<String>, retry: &mut Vec<u64>) {
    use super::super::either as fx;
    let held: Vec<[u8; 32]> = w.me.iter().copied().filter(|k| w.keys.has(k)).collect();
    let budget = if w.a.has("take-budget") { crate::cmds::price(&w.a, "take-budget").unwrap_or(fx::TAKE_BUDGET) } else { fx::TAKE_BUDGET };
    if held.is_empty() || budget <= 0 {
        return;
    }
    // ---- The reserves the keys face: behind the other side of a position of a key of theirs, of this form's futures or
    // of options, and not theirs.
    let owns = |sid: &[u8; 32]| fx::reserve_in(all, sid).is_some_and(|(_, r, _)| w.me.contains(&r.owner));
    let mut faced: HashMap<[u8; 32], [u8; 32]> = HashMap::new();
    for en in all {
        let BilateralObj::Either(EitherObj::Position(p)) = &en.l.obj else { continue };
        for side in [SIDE_A, SIDE_B] {
            if let Some(k) = p.x.key_of(side).filter(|k| held.contains(k)) {
                if p.behind(3 - side) && !owns(&p.sid_of(3 - side)) {
                    faced.entry(p.sid_of(3 - side)).or_insert(k);
                }
            }
        }
    }
    for en in super::folder(w).0 {
        let p = super::position_of(&en.l.obj);
        if p.writer_behind() && held.contains(&p.x.a_key) && !owns(&p.sid_b) {
            faced.entry(p.sid_b).or_insert(p.x.a_key);
        }
        if p.holder_behind() && held.contains(&p.x.b_key) && !owns(&p.sid_a) {
            faced.entry(p.sid_a).or_insert(p.x.b_key);
        }
    }
    let writers: Vec<(&Entry, EitherOrder, Series)> = all
        .iter()
        .filter_map(|en| match &en.l.obj {
            BilateralObj::Either(EitherObj::Order(o)) if o.behind() && o.side_way() == SHORT => series_kept(&en.l, &o.tpl).map(|s| (en, *o, s)),
            _ => None,
        })
        .collect();
    // (The loop's own holder's orders facing a reserve: series' orders of a held key.)
    let mine: Vec<(&Entry, BilateralOrder)> = all
        .iter()
        .filter_map(|en| match &en.l.obj {
            BilateralObj::Order(o) if en.l.v.get("series").is_some() && held.contains(&o.owner) => Some((en, *o)),
            _ => None,
        })
        .collect();
    let ohex = |o: &EitherOrder| to_hex(&o.hash());
    let mhex = |en: &Entry| to_hex(&en.l.obj.hash());
    // ---- The budget (one with the futures taker's): what is left once every take of either kind standing is counted,
    // and never the coins the watched positions' disputes may ask.
    state.otook.retain(|(_, _, day)| now < *day);
    let committed: i64 = state.otaking.iter().map(|r| r.4).chain(state.otook.iter().map(|r| r.1)).chain(state.taking.iter().map(|r| r.4)).chain(state.took.iter().map(|r| r.1)).fold(0i64, |s, c| s.saturating_add(c));
    let holds: i64 = pool.iter().chain(w.rt.change.borrow().iter()).filter(|c| !w.rt.spent.borrow().contains(&c.outpoint)).map(|c| c.amount as i64).sum();
    let kept: i64 = bonds_of(w, all).iter().map(|(_, b)| b.saturating_add(DISPUTE_FEES)).fold(0i64, |s, b| s.saturating_add(b)).max(w.bond_max.get().saturating_add(DISPUTE_FEES));
    let mut left = (budget - committed).min(holds - kept).max(0);
    // ---- A holder's order of the loop's whose aim is gone is cancelled; a record whose order never came is let go.
    let mut used: HashSet<String> = HashSet::new();
    let mut keep = vec![];
    for r in std::mem::take(&mut state.otaking) {
        let aimed = writers.iter().any(|(_, o, _)| ohex(o) == r.0);
        let ours = mine.iter().find(|(en, _)| mhex(en) == r.1);
        match ours {
            Some(_) if aimed => keep.push(r),
            Some((en, m)) => match cancel_own(w, node, pool, en, m, &format!("the writer's order {}… it aimed at is gone", &r.0[..16])) {
                Ok(()) => {
                    used.insert(r.1.clone());
                }
                Err(x) => {
                    alarms.push(format!("the holder's order {} was not cancelled: {x}", en.path));
                    keep.push(r);
                }
            },
            None if now < r.2.max(r.3) + 2 * kpf_protocol::either::REST_DAA => keep.push(r),
            None => {}
        }
    }
    state.otaking = keep;
    for (en, o, s) in &writers {
        if held.contains(&o.owner) {
            continue;
        }
        let Some(me) = faced.get(&o.sid).copied() else { continue };
        let Some(landed) = en.l.f.daa else { continue };
        let aim = ohex(o);
        let rec = state.otaking.iter().find(|r| r.0 == aim).cloned();
        let ours = rec.as_ref().and_then(|r| mine.iter().find(|(men, m)| mhex(men) == r.1 && m.owner == me && !used.contains(&r.1))).copied();
        let what = format!("the reserve {}'s writer's order {} of the {} at K {} KAS (day DAA {}), {} at {} KAS a unit", &to_hex(&o.sid)[..16], en.path, if s.is_call() { "call" } else { "put" }, fmt_kas(s.strike as i128), s.day, crate::args::fmt_units(o.left as i128, s.terms.scale as i128), fmt_kas(o.price as i128));
        let life = kpf_protocol::options::statement_life(s.terms.t.late_daa, s.terms.dispute_period);
        // ---- Valued each round at the present: below the value a taker reads by more than its least, or passed over
        // (and the loop's holder's order taken off).
        let judged = valued(w, s, now).and_then(|v| {
            if now >= s.day - life {
                return Err(format!("its day is within a statement's life ({life} DAA): a position taken now could not be stated on before it"));
            }
            let gain = s.below_value(o.left, o.price, v.p, v.sigma, now);
            if gain <= VALUE_LEAST as i128 {
                return Err(format!("{}: its premium is not below it by more than {} KAS for all its units", value_said(s, &v, now), fmt_kas(VALUE_LEAST as i128)));
            }
            Ok((v, gain))
        });
        let (v, gain) = match judged {
            Ok(x) => x,
            Err(why) => {
                if rec.is_none() {
                    println!("take: passed over: {what}: {why}");
                }
                if let Some((men, m)) = ours {
                    match cancel_own(w, node, pool, men, &m, &format!("the writer's order it aimed at is no longer taken: {why}")) {
                        Ok(()) => {
                            used.insert(mhex(men));
                            if let Some(r) = state.otaking.iter_mut().find(|r| r.0 == aim) {
                                r.2 = i64::MIN / 4;
                                r.3 = 0;
                                r.4 = 0;
                            }
                        }
                        Err(x) => alarms.push(format!("the holder's order {} was not cancelled: {x}", men.path)),
                    }
                }
                continue;
            }
        };
        let said = format!("{what}: {}: below it by {} KAS for all its units", value_said(s, &v, now), fmt_kas(gain));
        let Some((ren, rs, seed)) = fx::reserve_in(all, &o.sid) else {
            alarms.push(format!("{said}: the reserve's file is not in the folder (`--sync-dir`): it is not taken"));
            continue;
        };
        let lock = kpf_protocol::either::takeable_from(landed as i64, ren.l.f.daa.unwrap_or(0) as i64);
        let Some(row) = kpf_protocol::option_behind::written_row(&rs, &s.leg(o.left, o.price)) else {
            alarms.push(format!("{said}: the reserve has no row for the series (four rows of markets and series at the most): it takes none"));
            continue;
        };
        if let Some((men, m)) = ours {
            // ---- The match, at the rest's end: at the writer's limit, the price every match of it writes (it rests).
            let Some(ml) = men.l.f.daa else { continue };
            if now < lock {
                println!("take: {said}; your holder's order {} waits for its rest's end: takeable from DAA {lock}", men.path);
                retry.push((lock + 1) as u64);
                continue;
            }
            if let Some(t) = rec.as_ref().filter(|r| r.3 > 0 && now < r.3 + fx::TAKE_WAIT).map(|r| r.3) {
                println!("take: {said}; the match sent at DAA {t} waits to land");
                retry.push((t + fx::TAKE_WAIT) as u64);
                continue;
            }
            let (n, x) = (m.left.min(o.left), o.price);
            let r = coin_of(w, pool).and_then(|c| {
                let lib = en.l.lib;
                let mut tried: Vec<TransactionOutpoint> = vec![];
                let mut last = String::new();
                for _ in 0..fx::TAKE_TRIES {
                    let (Some(ms), Some(ts)) = (quiet_copy(w, &lib, "KpfOrderMatchWrittenOption", node, now, &tried), quiet_copy(w, &lib, "KpfResTakeOption", node, now, &tried)) else {
                        return Err(format!("no copy of KpfOrderMatchBehindOption and of KpfResTakeOption that stood {} DAA unspent is free this moment{}: the match waits for one (`library copy` writes more)", kpf_protocol::either::QUIET_DAA, if last.is_empty() { String::new() } else { format!("; the node refused the last: {last}") }));
                    };
                    tried.extend([ms.op, ts.op]);
                    let long = OLive { daa: ml, ..live(&men.l, EitherOrder::of_side(&m)) };
                    let short = OLive { daa: landed, ..live(&en.l, *o) };
                    let reserve = OLive { daa: ren.l.f.daa.unwrap_or(0), ..live(&ren.l, rs) };
                    let wr = ob::Writer { reserve: &reserve, seed, row, take: &ts };
                    let (b, mm) = ob::option_match_written_tx(&lib, s, &long, &short, &ms, &wr, n, x, payer(w, &c)).map_err(e)?;
                    let at = |h: &[u8; 32]| b.tx.outputs.iter().position(|q| q.script_public_key == hash_spk(&lib, h));
                    let p = mm.position.clone();
                    let mut made = vec![OMade::Either(at(&mm.reserve.hash()).unwrap_or(0), EitherObj::Reserve { r: mm.reserve, seed }, None), OMade::Obj(at(&p.hash()).unwrap_or(1), OptionObj::Position(p.clone()))];
                    if let EitherRest::Order(lo, _) = mm.long {
                        match lo.in_position() {
                            Some(bo) => made.push(OMade::Order(at(&lo.hash()).unwrap_or(3), bo, *s)),
                            None => made.push(OMade::Either(at(&lo.hash()).unwrap_or(3), EitherObj::Order(lo), Some(*s))),
                        }
                    }
                    if let EitherRest::Order(so, _) = mm.short {
                        made.push(OMade::Either(at(&so.hash()).unwrap_or(5), EitherObj::Order(so), Some(*s)));
                    }
                    made.push(OMade::Script(2, "KpfOrderMatchBehindOption"));
                    made.push(OMade::Script(4, "KpfResTakeOption"));
                    match super::send(w, node, "order match (the option taker's)", b, None, &lib, &made) {
                        Ok(_) => {
                            println!("took: {said}: your key holds {} at {} KAS a unit in the position, the writer behind its reserve, from DAA {lock}: {} KAS of premium into the reserve, your margin {} KAS in the position; your loop marks its gain and closes it at its day",crate::args::fmt_units(n as i128, s.terms.scale as i128), fmt_kas(x as i128), fmt_kas(mm.premium as i128), fmt_kas(p.x.a_margin as i128));
                            return Ok(to_hex(&p.hash()));
                        }
                        Err(x) if refused_input(&x) => {
                            println!("take: {said}: the node refused the match ({x}): built again at once on other copies");
                            last = x;
                        }
                        Err(x) => return Err(x),
                    }
                }
                Err(format!("the match was refused {} times for copies others spent: {last}", fx::TAKE_TRIES))
            });
            match r {
                Ok(pos) => {
                    let cost = rec.as_ref().map(|r| r.4).unwrap_or(0);
                    if let Some(r) = state.otaking.iter_mut().find(|r| r.0 == aim) {
                        r.3 = now;
                        r.4 = 0;
                    }
                    if !state.otook.iter().any(|t| t.0 == pos) {
                        state.otook.push((pos, cost, s.day));
                    }
                }
                Err(x) => {
                    alarms.push(format!("{said}: the match was not sent: {x}"));
                    unfinished.push(format!("the take of {}", en.path));
                }
            }
            continue;
        }
        if rec.is_some() {
            continue;
        }
        // ---- The holder's order facing it, placed `TAKE_LEAD` before the rest's end.
        if now < lock - fx::TAKE_LEAD {
            println!("take: {said}: your holder's order facing it is placed from DAA {}, {} DAA before the rest's end at {lock}, if it is still below its value then", lock - fx::TAKE_LEAD, fx::TAKE_LEAD);
            retry.push((lock - fx::TAKE_LEAD) as u64);
            continue;
        }
        let Some(n) = sized(s, o, en.l.f.amount as i64, &rs, row, &v, now, left) else {
            // (Live run 54, its first finding: no failure, an order the budget cannot take; said once, a plain line, and
            // again only where the order, its reserve's output or what is left of the budget changed.)
            if super::super::either::told_once(w, &aim, &ren.l.f.op, left) {
                println!("take: {said}: not taken: what is left of --take-budget, {} KAS (of {} KAS, beyond the coins the watched positions' disputes may ask), covers no take of it that its reserve takes and that gains more than {} KAS (said again where the order, its reserve or what is left of the budget changes)", fmt_kas(left as i128), fmt_kas(budget as i128), fmt_kas(VALUE_LEAST as i128));
            }
            continue;
        };
        let (margin, cost) = take_cost(s, n, o.price).unwrap_or((0, i64::MAX));
        let expiry = (lock + 2 * kpf_protocol::either::REST_DAA).min(s.day - life);
        let mo = BilateralOrder { tpl: s.hash(), owner: me, direction: BilateralOrder::way_facing(LONG, true, true), left: n, price: o.price, margin, tip: 0, counter_margin: 0, margin_cap: 0, min_fill: 0, expiry, fee: 0, first: 0, seed: crate::bilateral_cmds::fresh_seed() };
        if let Err(x) = mo.check() {
            alarms.push(format!("{said}: your holder's order is not placed: {x}"));
            continue;
        }
        let r = coin_for(w, pool, margin + 2 * kpf_protocol::reserve::NOTE_MIN).and_then(|c| {
            let lib = en.l.lib;
            let anchor = crate::bilateral_cmds::anchor_bilateral_of(&w.a, &lib, node, w.net)?;
            let sc = script(w, &lib, "KpfOrderPlace", node)?;
            let mut b = tb::bilateral_place(&lib, &anchor, &sc, &mo, payer(w, &c)).map_err(e)?;
            b.tx.payload = s.payload();
            println!("take: {said}: your holder's order facing it is placed, {} at {} KAS a unit with {} KAS of margin (the premium and a note's least the position keeps for you), expiring at DAA {expiry}; the match follows at the rest's end, DAA {lock}; it asks {} KAS of --take-budget, {} KAS left of it", crate::args::fmt_units(n as i128, s.terms.scale as i128), fmt_kas(o.price as i128), fmt_kas(margin as i128), fmt_kas(cost as i128), fmt_kas((left - cost) as i128));
            super::send(w, node, "order place (the option taker's)", b, None, &lib, &[OMade::Order(0, mo, *s), OMade::Script(1, "KpfOrderPlace")]).map(|_| ())
        });
        match r {
            Ok(()) => {
                state.otaking.push((aim, to_hex(&BilateralObj::Order(mo).hash()), now, 0, cost));
                left -= cost;
                retry.push((lock + 1) as u64);
            }
            Err(x) => {
                alarms.push(format!("{said}: your holder's order facing it was not placed: {x}"));
                unfinished.push(format!("the take of {}", en.path));
            }
        }
    }
}

/// Duty 2 (job keep): the written options' notes applied, the keys' writer's orders a taker would take ended firm.
#[allow(clippy::too_many_arguments)]
pub(crate) fn owner_duties(w: &Watch, node: &mut N, state: &mut State, pool: &mut Vec<KeyUtxo>, all: &[Entry], now: i64, alarms: &mut Vec<String>, unfinished: &mut Vec<String>, retry: &mut Vec<u64>) {
    written_notes(w, node, state, pool, now, alarms, unfinished);
    own_orders(w, node, state, pool, all, now, alarms, retry);
}

/// Decision 112: each written option's note of the folder (`written-note`, `option_cmds::written_note_at`) whose reserve
/// is of the keys, or which pays one of them, applied to that reserve (`option_build::apply_written_tx`, as `reserve
/// apply-note` applies it): the option out of its row, its floor paid at once, the rest whole or a claim. The reserve's
/// file is the folder's (one that pays a key of the loop's and whose reserve's file it lacks is said); with a node, a note
/// that stands no more goes to `spent/`. Sent once while it may land (`DONE_WAIT`).
fn written_notes(w: &Watch, node: &mut N, state: &mut State, pool: &mut Vec<KeyUtxo>, now: i64, alarms: &mut Vec<String>, unfinished: &mut Vec<String>) {
    let Ok(rd) = std::fs::read_dir(&w.dir) else { return };
    let mut paths: Vec<String> = rd.flatten().map(|f| f.path()).filter(|p| p.is_file() && p.extension().and_then(|x| x.to_str()) == Some("json")).map(|p| p.display().to_string()).collect();
    paths.sort();
    for path in paths {
        if read_json(&path).ok().and_then(|v| v.get("option-note").cloned()).is_none() {
            continue;
        }
        let (f, lib, n, leg) = match crate::option_cmds::written_note_at(&path, &mut None, w.net) {
            Ok(x) => x,
            Err(x) => {
                alarms.push(format!("the written option's note {path} is not read: {x}"));
                continue;
            }
        };
        let Some((reserve, seed)) = super::writer_reserve(w, node, &n.sid) else {
            if w.me.contains(&n.key) {
                alarms.push(format!("the written option's note {path} pays your key out of the reserve {}, whose file the folder does not hold: it is applied once the reserve is learnt (`--sync-dir`) or its file given", &to_hex(&n.sid)[..16]));
            }
            continue;
        };
        if !(w.me.contains(&reserve.s.owner) || w.me.contains(&n.key)) {
            continue;
        }
        let what = format!("note:{}", to_hex(&n.hash()));
        if super::done_lately(state, &what, now, node.is_some()) {
            continue;
        }
        if let Some(nd) = node.as_mut() {
            match stands_at(nd, &p2sh_address(&f.redeem, w.net), &f.op) {
                Ok(Stands::Listed(_)) => {}
                Ok(Stands::No) => {
                    if moved_to(w, &path, "spent") {
                        println!("the written option's note {path} stands no more (applied): moved to spent/");
                    }
                    continue;
                }
                Ok(_) => continue,
                Err(x) => {
                    alarms.push(format!("the written option's note {path} was not looked for at the node: {x}"));
                    continue;
                }
            }
        }
        let r = coin_of(w, pool).and_then(|c| {
            let s = script(w, &lib, "KpfResApplyLeftOptionBilateral", node)?;
            let note = OLive { s: n, value: f.amount, id: (f.covenant_id != Default::default()).then_some(f.covenant_id), op: f.op, daa: f.daa.unwrap_or(0) };
            let (b, ap) = ob::apply_written_tx(&lib, &reserve, &note, &leg, &s, payer(w, &c)).map_err(e)?;
            println!("apply-note: the written {} of {path} leaves the reserve {}: {} KAS paid to the holder's key{}; the reserve holds {} KAS, its floors {} KAS", if leg.is_call() { "call" } else { "put" }, &to_hex(&n.sid)[..16], fmt_kas(ap.paid as i128), ap.claim.map(|(c, _)| format!(", {} KAS a claim (the reserve CALLED)", fmt_kas(c.asked as i128))).unwrap_or_default(), fmt_kas(ap.reserve.held as i128), fmt_kas(ap.reserve.floors() as i128));
            let at = |h: &[u8; 32]| b.tx.outputs.iter().position(|q| q.script_public_key == hash_spk(&lib, h));
            let mut made = vec![OMade::Either(at(&ap.reserve.hash()).unwrap_or(0), EitherObj::Reserve { r: ap.reserve, seed }, None), OMade::Script(1, "KpfResApplyLeftOptionBilateral")];
            if let Some((cl, _)) = ap.claim {
                if let Some(i) = at(&cl.hash()) {
                    made.push(OMade::Either(i, EitherObj::Note { n: cl, legs: vec![], fees: vec![] }, None));
                }
            }
            super::send(w, node, "reserve apply-note (the loop's, a written option's note)", b, None, &lib, &made).map(|_| ())
        });
        match r {
            Ok(()) => super::mark_done(state, what, now),
            Err(x) => {
                alarms.push(format!("the written option's note {path} was not applied: {x}"));
                unfinished.push(format!("the note {path}"));
            }
        }
    }
}

/// Decision 113: each writer's order of the keys' behind their reserve (a series' order of the folder, before its
/// expiry: job days ends it then) that a taker would take at the present (`valued`, `Series::below_value` above
/// `VALUE_LEAST` for all its units: placed below its value, or the market moved since) ended by its owner's key, firm
/// (decision 103: its reserve shown, a copy of the take beside), from its firm time; before it, said and looked at again
/// then. Nothing where no volatility log of its market is held.
#[allow(clippy::too_many_arguments)]
fn own_orders(w: &Watch, node: &mut N, state: &mut State, pool: &mut Vec<KeyUtxo>, all: &[Entry], now: i64, alarms: &mut Vec<String>, retry: &mut Vec<u64>) {
    for en in all {
        let BilateralObj::Either(EitherObj::Order(o)) = &en.l.obj else { continue };
        if !o.behind() || o.side_way() != SHORT || !w.keys.has(&o.owner) || (o.expiry > 0 && now >= o.expiry) {
            continue;
        }
        let (Some(s), Some(landed)) = (series_kept(&en.l, &o.tpl), en.l.f.daa) else { continue };
        let what = format!("end:{}", to_hex(&o.hash()));
        if super::done_lately(state, &what, now, node.is_some()) {
            continue;
        }
        let Ok(v) = valued(w, &s, now) else { continue };
        let gain = s.below_value(o.left, o.price, v.p, v.sigma, now);
        if gain <= VALUE_LEAST as i128 {
            continue;
        }
        // (Live run 54, its fourth finding: the order may have been below its value when placed; nothing here knows the
        // market of then, so the line says what is so now.)
        let said = format!("your writer's order {} behind your reserve {}: {}: its premium is below that value now by {} KAS for all its units, so a taker takes it", en.path, &to_hex(&o.sid)[..16], value_said(&s, &v, now), fmt_kas(gain));
        let Some((reserve, seed)) = super::writer_reserve(w, node, &o.sid) else {
            alarms.push(format!("{said}; its end is firm, its reserve shown, and the reserve's file is not in the folder: end it by hand (`order cancel --order FILE --reserve R.json --node URL`: the copies of the match and the take are found at the node)"));
            continue;
        };
        let lib = en.l.lib;
        let r = (|| -> R<bool> {
            let ts = script(w, &lib, "KpfResTakeOption", node)?;
            let ms = script(w, &lib, "KpfOrderMatchWrittenOption", node)?;
            let firm = kpf_protocol::either::firm_from(landed as i64, reserve.daa as i64, &[ms.daa as i64, ts.daa as i64]);
            if now + crate::option_cmds::LOCK_WAIT_DAA as i64 / 2 < firm {
                println!("end: {said}; it is firm until DAA {firm} (the exposure rule): ended then");
                retry.push(firm as u64);
                return Ok(false);
            }
            let c = coin_of(w, pool)?;
            let end = script(w, &lib, "KpfOrderEndFirmOption", node)?;
            let (b, _) = ob::option_order_end_firm_tx(&lib, &s.bytes(), &OLive { daa: landed, ..live(&en.l, *o) }, &ms, &reserve, &ts, &end, true, payer(w, &c)).map_err(e)?;
            println!("end: {said}: ended by your key, firm (its reserve shown, from DAA {firm}), all it holds back to you");
            super::send(w, node, "order cancel (the loop's, a writer's order a taker would take)", b, None, &lib, &[OMade::Script(1, "KpfOrderEndFirmOption"), OMade::Either(2, EitherObj::Reserve { r: reserve.s, seed }, None), OMade::Script(3, "KpfResTakeOption"), OMade::Script(4, "KpfOrderMatchWrittenOption")]).map(|_| true)
        })();
        match r {
            Ok(true) => super::mark_done(state, what, now),
            Ok(false) => {}
            Err(x) => alarms.push(format!("{said}; it was not ended: {x}")),
        }
    }
}
