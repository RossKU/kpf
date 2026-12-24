//! Builders of options on the live forms, step O1 of docs/DESIGN-OPTIONS.md: so far the match of a series' book
//! (`KpfOrderMatchOption`, `option_artifacts`). Its model is `options::option_match`; its transaction is the futures
//! match's shape (`bilateral_build::bilateral_match_as`) with the series' 228 bytes in place of the market's terms.

use kaspa_consensus_core::tx::ScriptPublicKey;

use crate::bilateral::{BilateralOrder, BilateralRest};
use crate::bilateral_build::{copy_in, head, keep_out, keep_with, landed_at_or_after, point_args, point_ends, slot_in};
use crate::committee::blake2b;
use crate::error::{invalid, Error};
use crate::options::OptionBilateral;
use crate::thin::{Pointed, PosWithdraw, Statement};
use kaspa_consensus_core::Hash;
use crate::error::Result;
use crate::oracle_build::{OBuilt, ODraft, OLive};
use crate::options::{option_match, OptionMatched, Series};
use crate::state::sm8;
use crate::thin_artifacts as pinned;
use crate::thin_build::{hash_spk, LibScript, Payer};
use crate::tx::{Arg, FeeMode};

fn iv(v: i64) -> Arg {
    Arg::V(silverscript_abi::ArtifactValue::Int(v))
}
fn bv(b: Vec<u8>) -> Arg {
    Arg::V(silverscript_abi::ArtifactValue::Bytes(b))
}

/// `KpfOrderMatchOption.match`: whoever pays matches the holder's order (input 0) and the writer's (input 1) of the
/// series `s` for `n` units at the premium `x` a unit; the script is input 2. Under the orders' id: the position, then what
/// rests of the long order, then of the short one; a used-up order's owner is paid at its own index from `PAY_MIN`, as
/// the futures match pays it.
#[allow(clippy::too_many_arguments)]
pub fn option_match_tx(lib: &[u8; 32], s: &Series, long: &OLive<BilateralOrder>, short: &OLive<BilateralOrder>, script: &LibScript, n: i64, x: i64, p: Payer) -> Result<(OBuilt, OptionMatched)> {
    let m = option_match(s, &long.s, long.value as i64, &short.s, short.value as i64, n, x, [long.daa as i64, short.daa as i64])?;
    let b = option_match_as(lib, &s.bytes(), long, short, script, n, x, &m, p)?;
    Ok((b, m))
}

/// The same with the series' bytes and what is written as given (a test's forgeries): nothing is checked here; what
/// the script refuses is refused when the transaction is run.
#[allow(clippy::too_many_arguments)]
pub fn option_match_as(lib: &[u8; 32], series: &[u8], long: &OLive<BilateralOrder>, short: &OLive<BilateralOrder>, script: &LibScript, n: i64, x: i64, m: &OptionMatched, p: Payer) -> Result<OBuilt> {
    let mut d = ODraft::new(p.rate, FeeMode::Relay);
    let idl = slot_in(&mut d, lib, long, &long.s.hash(), 2, 0, "holder's order", 0)?;
    slot_in(&mut d, lib, short, &short.s.hash(), 2, 1, "writer's order", 0)?;
    let who: Vec<u8> = [0i64, 1, 1].iter().flat_map(|w| sm8(*w)).collect();
    let mut args = vec![bv(who), bv(sm8(0).to_vec()), iv(pinned::kit().object_len() as i64), bv(series.to_vec())];
    args.extend([bv(long.s.owner.to_vec()), bv(long.s.numbers()), bv(short.s.owner.to_vec()), bv(short.s.numbers())]);
    args.extend([iv(n), iv(x)]);
    let (at, lid) = copy_in(&mut d, lib, script, "KpfOrderMatchOption", "match", args)?;
    debug_assert_eq!(at, 2);
    let mut under: std::collections::VecDeque<(u64, ScriptPublicKey, &str)> = std::collections::VecDeque::new();
    under.push_back((m.position.x.pot() as u64, hash_spk(lib, &m.position.hash()), "option position"));
    for (r, label) in [(&m.long, "what rests of the holder's order"), (&m.short, "what rests of the writer's order")] {
        if let BilateralRest::Order(o, v) = r {
            under.push_back((*v as u64, hash_spk(lib, &o.hash()), label));
        }
    }
    let mut funded = false;
    for (i, (r, key)) in [(&m.long, &long.s.owner), (&m.short, &short.s.owner)].into_iter().enumerate() {
        if let BilateralRest::Back(v) = r {
            d.payout(*v, key, if i == 0 { "the holder's order's owner" } else { "the writer's order's owner" });
        } else if let Some((v, spk, label)) = under.pop_front() {
            d.out(v, spk, Some((0, idl)), label, None);
        } else {
            d.fund(p.funds, &p.change_to);
            funded = true;
        }
    }
    keep_out(&mut d, script, 2, lid)?;
    while let Some((v, spk, label)) = under.pop_front() {
        d.out(v, spk, Some((0, idl)), label, None);
    }
    if !funded {
        d.fund(p.funds, &p.change_to);
    }
    d.finish()
}

// ---------------------------------------------------------------- statements on an option position (O1)

/// The payload of a statement on an option position: its legs (`post::Legs`), where the members read the market of a
/// disputed price.
pub fn option_legs_payload(a: &OptionBilateral) -> Vec<u8> {
    crate::post::Legs { fixed: a.fixed_hash(), legs: a.legs.iter().map(|l| l.bytes()).collect() }.payload()
}

/// `KpfBiStateOption.state`: the statement `st` on the option position (input 0), as it is given; its stater signs.
/// Output 0 the statement, holding the position's coins and the bond; output 1 the copy. Locked to `t0`; its payload the
/// legs. Nothing is checked here: what the script refuses is refused when it is run.
pub fn option_state(lib: &[u8; 32], position: &OLive<OptionBilateral>, script: &LibScript, st: &Statement, said: &[u8], p: Payer) -> Result<OBuilt> {
    option_state_shown(lib, position, script, st, said, None, p)
}

/// `option_state` on the 249 form showing the writer's reserve `shown` (step O3b: input 2, named at places 1 and 2,
/// written again as it is at output 2), where the statement's bond counts what its note asks of that reserve, or a
/// stranger closes the side behind it, called.
pub fn option_state_shown(lib: &[u8; 32], position: &OLive<OptionBilateral>, script: &LibScript, st: &Statement, said: &[u8], shown: Option<&OLive<crate::reserve::Reserve>>, p: Payer) -> Result<OBuilt> {
    if blake2b(said) != st.arg {
        return invalid("what is shown as stated is not what the statement's argument is the hash of");
    }
    let a = &position.s;
    if shown.is_some() && !a.writer_behind() {
        return invalid("a reserve is shown beside a statement of an option position whose writer is behind it alone");
    }
    let mut d = ODraft::new(p.rate, FeeMode::Relay);
    let id = slot_in(&mut d, lib, position, &a.hash(), 1, 0, "option position", 0)?;
    let mut args = head(0);
    if shown.is_some() {
        args[0] = bv([0i64, 2, 2].iter().flat_map(|w| sm8(*w)).collect());
    }
    // (On the 249 form, steps O3a and O3b: `KpfBiStateOptionBehind`, shown the leg in place of an exit note's words,
    // which it reads of a step alone, and the writer's reserve where shown, else 32 and 171 zero bytes.)
    let behind = a.behind();
    let name = if behind { "KpfBiStateOptionBehind" } else { "KpfBiStateOption" };
    let last = if behind { a.legs.first().map(|l| l.bytes()).unwrap_or_default() } else { vec![] };
    args.extend([bv(a.moving()), iv(st.kind), iv(st.t0), bv(said.to_vec()), bv(st.outs.bytes()), bv(st.stater_key.to_vec()), iv(a.base), bv(a.form()), bv(last)]);
    if behind {
        let (rf, rm) = match shown {
            Some(r) => (r.s.fixed_hash().to_vec(), r.s.moving()),
            None => (vec![0; 32], vec![0; 171]),
        };
        args.extend([bv(rf), bv(rm)]);
    }
    args.push(Arg::Sig(st.stater_key));
    let (_, lid) = copy_in(&mut d, lib, script, name, "state", args)?;
    if let Some(r) = shown {
        slot_in(&mut d, lib, r, &r.s.hash(), 1, 1, "the writer's reserve", 0)?;
    }
    d.lock(st.t0 as u64);
    d.payload = option_legs_payload(a);
    d.out(position.value + st.bond as u64, hash_spk(lib, &st.hash()), Some((0, id)), "option statement", None);
    keep_out(&mut d, script, 1, lid)?;
    if let Some(r) = shown {
        d.out(r.value, hash_spk(lib, &r.s.hash()), Some((0, id)), "the writer's reserve, as it is", None);
    }
    d.fund(p.funds, &p.change_to);
    d.finish()
}

/// `KpfBiStateOption.state` through the side's exit note `note` (`KpfBiStateTicketOption`): `option_state` with the note
/// at input 2, named at places 1 and 2, shown by `xn` with the chain before its leg and the leg, and written again as it
/// was at output 2; the stater signs. Its fee pays every mass the mempool ranks it by (`FeeMode::Priority`), as
/// `bilateral_build::bilateral_state_exit`'s. Nothing is checked here.
pub fn option_state_exit(lib: &[u8; 32], position: &OLive<OptionBilateral>, note: &OLive<crate::exit::ExitNote>, script: &LibScript, st: &Statement, said: &[u8], p: Payer) -> Result<OBuilt> {
    if blake2b(said) != st.arg {
        return invalid("what is shown as stated is not what the statement's argument is the hash of");
    }
    let a = &position.s;
    let mut d = ODraft::new(p.rate, FeeMode::Priority);
    let id = slot_in(&mut d, lib, position, &a.hash(), 1, 0, "option position", 0)?;
    let mut args = head(0);
    args[0] = bv([0i64, 2, 2].iter().flat_map(|w| sm8(*w)).collect());
    args.extend([bv(a.moving()), iv(st.kind), iv(st.t0), bv(said.to_vec()), bv(st.outs.bytes()), bv(st.stater_key.to_vec()), iv(a.base), bv(a.form()), bv(note.s.xn_option(a)), Arg::Sig(st.stater_key)]);
    let (_, lid) = copy_in(&mut d, lib, script, "KpfBiStateOption", "state", args)?;
    slot_in(&mut d, lib, note, &note.s.hash(), 1, 1, "the side's exit note", 0)?;
    d.lock(st.t0 as u64);
    d.payload = option_legs_payload(a);
    d.out(position.value + st.bond as u64, hash_spk(lib, &st.hash()), Some((0, id)), "option statement", None);
    keep_out(&mut d, script, 1, lid)?;
    d.out(note.value, hash_spk(lib, &note.s.hash()), Some((0, id)), "the side's exit note, again", None);
    d.fund(p.funds, &p.change_to);
    d.finish()
}

/// A ticket of an option position executed (`OptionBilateral::by_ticket`): the close, the part or the leg out of the
/// note's side at the prices `a` of `t0`, stated by `stater` (any key).
#[allow(clippy::too_many_arguments)]
pub fn option_ticket(lib: &[u8; 32], position: &OLive<OptionBilateral>, note: &OLive<crate::exit::ExitNote>, script: &LibScript, a: &[i64], t0: i64, stater: [u8; 32], p: Payer) -> Result<(OBuilt, crate::option_stmt::Stated)> {
    let s = position.s.by_ticket(note.s.side, a, t0, position.value as i64, stater, &note.s)?;
    Ok((option_state_exit(lib, position, note, script, &s.st, &s.tk.said(), p)?, s))
}

/// A statement the tool made (`OptionBilateral::take`, `end`, `step`), stated.
pub fn option_stated(lib: &[u8; 32], position: &OLive<OptionBilateral>, script: &LibScript, s: &crate::option_stmt::Stated, p: Payer) -> Result<OBuilt> {
    option_state(lib, position, script, &s.st, &s.tk.said(), p)
}

fn point_of_option(obj: &OLive<Pointed>, on: &OptionBilateral, tk: &PosWithdraw) -> Result<()> {
    let c = &obj.s.st;
    if c.arg != tk.arg() || !(2..=4).contains(&c.kind) {
        return invalid("the statement is not the one given, or not of kind 2 to 4");
    }
    if on.hash() != c.position {
        return invalid("the position is not the one the statement binds (its stater's time written)");
    }
    Ok(())
}

fn position_args(on: &OptionBilateral, kind: i64) -> Vec<Arg> {
    vec![iv(on.base), bv(on.terms()), bv(on.legs_root().to_vec()), bv(on.moving()), iv(kind)]
}

/// The chain and the leg that open the row at the odd point `at` of a statement saying `tk` on `on`: the position's
/// chain that hashes to the row's, whatever its place (review IR26-3 and IR26-4, joined to the options); of a row of
/// the seed, or a point beyond the trace, the first leg (the seed opens to no leg: such a row is wrong whatever is
/// shown, and a point beyond the trace right). `None`: no chain of the position opens it (its stater's own leg).
pub fn row_opening(on: &OptionBilateral, tk: &PosWithdraw, at: i64) -> Option<([u8; 32], crate::options::Leg)> {
    let i = ((at + 1) / 2) as usize;
    let first = || Some(([0u8; 32], *on.legs.first()?));
    let Some(row) = tk.rows.get(i.checked_sub(1)?) else { return first() };
    match crate::option_stmt::opening(on, &row.g)? {
        None => first(),
        Some((k, prev)) => Some((prev, on.legs[k])),
    }
}

/// The name of the script that answers the row at the odd point `at` (`row_opening`): `KpfBiAnswerRowOption` where an
/// option leg opens it, `KpfStmtAnswerRow` where a futures leg does.
pub fn row_answer_name(on: &OptionBilateral, tk: &PosWithdraw, at: i64) -> Option<&'static str> {
    row_opening(on, tk, at).map(|(_, l)| if l.is_option() { "KpfBiAnswerRowOption" } else { "KpfStmtAnswerRow" })
}

/// The answer of a row (an odd point `at`) of a disputed statement on `on` (as it binds it), opened by its own chain
/// (`row_opening`): an option row by `KpfBiAnswerRowOption` (`script` a copy of it), a futures row by `KpfStmtAnswerRow`
/// (`script` a copy of that; `row_answer_name`). The verdict is the model's (`option_stmt::row_judged`), or `force`'s.
/// A point beyond the trace is right. Refused where no chain of the position opens the row, or the script fails on its
/// numbers whatever verdict it is given.
#[allow(clippy::too_many_arguments)]
pub fn option_answer_row(lib: &[u8; 32], obj: &OLive<Pointed>, on: &OptionBilateral, tk: &PosWithdraw, script: &LibScript, rkey: [u8; 32], p: Payer, force: Option<bool>) -> Result<(OBuilt, bool)> {
    option_answer_row_at(lib, obj, on, tk, obj.s.point, script, rkey, p, force)
}

/// `option_answer_row` of the row at the point `at`, which may be another than the one disputed where it is WRONG (a
/// shield's wrong point answered within its dispute: decision 215 of docs/DESIGN-STAKE-CAP.md).
#[allow(clippy::too_many_arguments)]
pub fn option_answer_row_at(lib: &[u8; 32], obj: &OLive<Pointed>, on: &OptionBilateral, tk: &PosWithdraw, at: i64, script: &LibScript, rkey: [u8; 32], p: Payer, force: Option<bool>) -> Result<(OBuilt, bool)> {
    point_of_option(obj, on, tk)?;
    let q = &obj.s;
    let c = &q.st;
    if at < 1 || at % 2 != 1 {
        return invalid("a row is an odd point, 2i - 1");
    }
    let i = ((at + 1) / 2) as usize;
    let Some((prev, l)) = row_opening(on, tk, at) else { return invalid("the row carries a chain none of the position's: answer the row after it, or the end") };
    if !l.is_option() {
        let x = crate::option_stmt::as_xleg(&l);
        return crate::thin_build::answer_row_at(lib, obj, tk, at, &prev, &x, script, rkey, p, force);
    }
    let right = match force {
        Some(v) => v,
        None if i > tk.rows.len() => true,
        None => crate::option_stmt::row_judged(on, c.kind, c.t0, tk, &c.stater_key, i, &prev, &l).ok_or_else(|| Error::Invalid("the row's numbers fail its answer whatever verdict it is given".into()))?,
    };
    if force.is_none() && at != q.point && right {
        return invalid("a point other than the one disputed is answered only where it is wrong");
    }
    let mut d = ODraft::new(p.rate, FeeMode::Relay);
    let id = slot_in(&mut d, lib, obj, &q.hash(), 1, 0, "disputed option statement", 0)?;
    let mut args = head(0);
    args.extend(position_args(on, c.kind));
    args.extend(point_args(q, tk.said(), at, rkey, right));
    args.extend([bv(prev.to_vec()), bv(l.bytes())]);
    let (_, lid) = copy_in(&mut d, lib, script, "KpfBiAnswerRowOption", "answer", args)?;
    point_ends(&mut d, lib, obj, script, id, lid, right, rkey, None, p)?;
    Ok((d.finish()?, right))
}

/// Where a disputed price of an option position is read: a citation of the statement's time (a futures leg's, an
/// unended option's), or the committee's day note of an option's day (an ended option's).
pub enum OptionPriceSource<'a> {
    Cite(&'a LibScript, &'a crate::thin_build::Cited),
    Day(&'a OLive<crate::committee::DayNote>),
}

/// `KpfBiAnswerPriceOption.answer`: the point 2i of a disputed statement on `on` (as it binds it), answered by a citation
/// (input 2, a copy of `KpfPriceCite` citing the note of the leg's market at `t0`) or by the day note of the leg's day
/// (input 2, spent by `read` and written again at output 2). The verdict is the band's (`option_stmt::price_verdict`):
/// refused where it proves neither, unless `force` asks one.
#[allow(clippy::too_many_arguments)]
pub fn option_answer_price(lib: &[u8; 32], obj: &OLive<Pointed>, on: &OptionBilateral, tk: &PosWithdraw, script: &LibScript, source: OptionPriceSource, rkey: [u8; 32], p: Payer, force: Option<bool>) -> Result<(OBuilt, bool)> {
    option_answer_price_at(lib, obj, on, tk, script, source, obj.s.point, rkey, p, force)
}

/// `option_answer_price` of the price point `at`, which may be another point than the one disputed: then answered WRONG
/// alone.
#[allow(clippy::too_many_arguments)]
pub fn option_answer_price_at(lib: &[u8; 32], obj: &OLive<Pointed>, on: &OptionBilateral, tk: &PosWithdraw, script: &LibScript, source: OptionPriceSource, at: i64, rkey: [u8; 32], p: Payer, force: Option<bool>) -> Result<(OBuilt, bool)> {
    point_of_option(obj, on, tk)?;
    let q = &obj.s;
    let c = &q.st;
    if at < 2 || at % 2 != 0 {
        return invalid("a price is the point 2i");
    }
    let i = (at / 2) as usize;
    let Some(l) = on.legs.get(i - 1) else { return invalid("the point is beyond the legs or the trace") };
    if i > tk.rows.len() {
        return invalid("the point is beyond the trace");
    }
    let by_day = crate::option_stmt::priced_by_day(on, i - 1, c.t0);
    let (lo, hi, spread, band) = match &source {
        OptionPriceSource::Cite(_, n) => {
            if by_day {
                return invalid("an option's price at or after its day is read from its day note, not a citation");
            }
            let n = &n.note;
            if n.committee != l.committee || n.market != l.market || n.t0 != c.t0 || n.spread_bps * 4 > on.x.t.g_bps {
                return invalid("the citation is not of the leg's committee and market and the statement's time, or its spread leaves the tolerance no margin");
            }
            (n.lo, n.hi, n.spread_bps, crate::option_stmt::DayBand { price: n.price, spread: n.spread_bps, lo: n.lo, hi: n.hi })
        }
        OptionPriceSource::Day(note) => {
            if !by_day {
                return invalid("a day note answers the price of an option at or after its day alone");
            }
            let n = &note.s;
            if n.committee != l.committee || n.market != l.market || n.day != l.day || n.spread * 4 > on.x.t.g_bps || note.id.map(|h| h.as_bytes()) != Some(l.committee) {
                return invalid("the day note is not of the leg's committee (under its id), market and day, or its spread leaves the tolerance no margin");
            }
            (n.lo, n.hi, n.spread, crate::option_stmt::DayBand { price: n.price, spread: n.spread, lo: n.lo, hi: n.hi })
        }
    };
    let right = match force {
        Some(v) => v,
        None => crate::option_stmt::price_verdict(on, tk, &c.stater_key, i - 1, lo, hi, spread).ok_or_else(|| Error::Invalid(crate::thin::NEITHER.into()))?,
    };
    if at != q.point && right && force.is_none() {
        return invalid("a point other than the one disputed is answered only where it is wrong");
    }
    let mut d = ODraft::new(p.rate, FeeMode::Relay);
    let id = slot_in(&mut d, lib, obj, &q.hash(), 1, 0, "disputed option statement", 0)?;
    let mut args = head(0);
    args[0] = bv([0i64, 2, 2].iter().flat_map(|w| sm8(*w)).collect());
    args.extend(position_args(on, c.kind));
    args.extend(point_args(q, tk.said(), at, rkey, right));
    args.extend([bv(on.chain_before(i - 1).to_vec()), bv(l.bytes()), iv(band.price), iv(band.spread), iv(band.lo), iv(band.hi)]);
    let (_, lid) = copy_in(&mut d, lib, script, "KpfBiAnswerPriceOption", "answer", args)?;
    match source {
        OptionPriceSource::Cite(cs, cited) => {
            let (cat, _) = crate::thin_build::cite_in(&mut d, lib, cs, cited)?;
            point_ends(&mut d, lib, obj, script, id, lid, right, rkey, Some((cs, cat)), p)?;
        }
        OptionPriceSource::Day(note) => {
            let at = crate::committee_build::day_note_read(&mut d, note, "the day note");
            let rid = note.id.ok_or_else(|| Error::Invalid("the day note carries no covenant id".into()))?;
            point_ends_with(&mut d, lib, obj, script, id, lid, right, rkey, |d| {
                let o = d.obj(crate::oracle_build::OObj::C(crate::committee_build::CObj::DayNote(note.s)), note.value, Some((at as u16, rid)), "the day note, again");
                if o != at {
                    return invalid("the day note is not written again at its input's index");
                }
                Ok(())
            }, p)?;
        }
    }
    Ok((d.finish()?, right))
}

/// `point_ends` with `extra` writing the outputs after the copy's (at the index of the input it reads).
#[allow(clippy::too_many_arguments)]
fn point_ends_with(d: &mut ODraft, lib: &[u8; 32], obj: &OLive<Pointed>, script: &LibScript, id: Hash, lid: Hash, right: bool, rkey: [u8; 32], extra: impl FnOnce(&mut ODraft) -> Result<()>, p: Payer) -> Result<()> {
    let q = &obj.s;
    let c = &q.st;
    let half = c.bond / 2;
    if right {
        // (Decision 206: whoever answered has ANSWER_PAY; the rest of the disputer's bond stays in the object. Decision
        // 352: no sooner than RIGHT_AGE. The price's answer, by a citation or a day note, writes two marks.)
        let pay = crate::thin_build::answer_pay(c.bond);
        d.held_to(crate::thin::RIGHT_AGE);
        d.out(obj.value - pay as u64, hash_spk(lib, &q.stood().hash()), Some((0, id)), "option statement", None);
        keep_with(d, script, lid, 0)?;
        extra(d)?;
        crate::thin_build::right_pay(d, pay, &rkey, &p);
        return Ok(());
    }
    d.out(obj.value - 2 * c.bond as u64, hash_spk(lib, &c.position), Some((0, id)), "option position", None);
    keep_with(d, script, lid, c.bond - half)?;
    extra(d)?;
    d.fund(p.funds, &p.change_to);
    d.last(c.bond, &q.disputer, "the disputer's bond", &p.change_to);
    d.payout(half, &rkey, "half of the bond lost, to who answered");
    Ok(())
}

/// The companion's arguments of a statement of `kind` at `t0` saying `said` on `on` (as it binds it): its head (the
/// hash and the ten numbers), then the position and the statement.
pub fn risk_args(on: &OptionBilateral, kind: i64, t0: i64, said: &[u8], hd: &crate::option_stmt::RiskHead) -> Vec<Arg> {
    let mut v = vec![bv(crate::option_stmt::head_hash(&on.hash(), kind, t0, said).to_vec())];
    v.extend(hd.nums().iter().map(|x| bv(sm8(*x).to_vec())));
    v.extend([iv(on.base), bv(on.terms()), bv(on.legs_bytes())]);
    if several(on) {
        v.push(iv(on.shape()));
    }
    v.extend([bv(on.moving()), iv(kind), iv(t0), bv(said.to_vec()), bv(crate::option_stmt::search_proof(on, kind, t0, said).unwrap_or_default())]);
    v
}

/// The companion a statement of `kind` saying `said` on `on` is answered beside: the part that finds what the end reads
/// of it (docs/DESIGN-SPLIT.md), of a whole liquidation the one a proof is shown to where there is one.
pub fn risk_script(on: &OptionBilateral, kind: i64, t0: i64, said: &[u8]) -> &'static str {
    let source = if several(on) { "KpfBiRiskOptionLegs" } else { "KpfBiRiskOption" };
    crate::split::risk_part(source, kind, said, crate::option_stmt::search_proof(on, kind, t0, said).is_some())
}

/// Whether a statement on `on` is answered beside the companion of several legs (`KpfBiRiskOptionLegs`, step O2), by
/// `KpfBiAnswerCloseOptionLegs` or `KpfBiAnswerWithdrawOptionLegs`: a position of two legs or more, whatever rows it
/// says (decision 72 of docs/DESIGN-OPTIONS.md: a trace of another count is answered WRONG by the ends of its
/// position's legs).
pub fn several(on: &OptionBilateral) -> bool {
    on.legs.len() >= 2
}

/// The names of the end and the companion that answer point 0 of a statement of `kind` saying `tk` on `on`: those of
/// one leg, or of several (step O2), by the position's legs.
pub fn end_names(kind: i64, tk: &PosWithdraw, on: &OptionBilateral) -> (&'static str, &'static str) {
    let close = !(kind == crate::option_stmt::KIND_WITHDRAW || crate::option_stmt::is_step(kind, tk));
    if on.behind() {
        // (Step O3a: the ends of the 249 form beside O1's companion, which takes both forms.)
        return (if close { "KpfBiAnswerCloseOptionBehind" } else { "KpfBiAnswerWithdrawOptionBehind" }, "KpfBiRiskOption");
    }
    match (close, several(on)) {
        (true, false) => ("KpfBiAnswerCloseOption", "KpfBiRiskOption"),
        (false, false) => ("KpfBiAnswerWithdrawOption", "KpfBiRiskOption"),
        (true, true) => ("KpfBiAnswerCloseOptionLegs", "KpfBiRiskOptionLegs"),
        (false, true) => ("KpfBiAnswerWithdrawOptionLegs", "KpfBiRiskOptionLegs"),
    }
}

/// The answer of point 0 of a disputed statement on `on` (as it binds it), beside a copy of `KpfBiRiskOption` (`risk`,
/// input 2, its head the model's `risk_head`, or `hd` as given): a withdrawal or a step by `KpfBiAnswerWithdrawOption`,
/// a whole liquidation or a close by `KpfBiAnswerCloseOption` (`script` a copy of the one it is). A statement on a
/// position of two legs or more is answered by the ends of several legs beside `KpfBiRiskOptionLegs` (`end_names`). The verdict is the
/// model's (`option_stmt::end_judged`), or `force`'s.
#[allow(clippy::too_many_arguments)]
pub fn option_answer_end(lib: &[u8; 32], obj: &OLive<Pointed>, on: &OptionBilateral, tk: &PosWithdraw, script: &LibScript, risk: &LibScript, rkey: [u8; 32], p: Payer, force: Option<bool>, hd: Option<crate::option_stmt::RiskHead>) -> Result<(OBuilt, bool)> {
    point_of_option(obj, on, tk)?;
    let q = &obj.s;
    let c = &q.st;
    let said = tk.said();
    // (Review IR24-1, joined to the options: an end its script answers by neither verdict is not built, but where a
    // verdict is forced.)
    let right = match force {
        Some(v) => v,
        None => crate::option_stmt::end_judged(on, c.kind, c.t0, tk, &c.stater_key, &c.outs, c.held).ok_or_else(|| Error::Invalid("the end or its companion fails on the statement's numbers whatever verdict it is given: it is answered at a row of its trace".into()))?,
    };
    if force.is_none() && q.point != 0 && right {
        return invalid("a point other than the one disputed is answered only where it is wrong");
    }
    let hd = match hd {
        Some(h) => h,
        None => crate::option_stmt::risk_head(on, c.kind, c.t0, &said).ok_or_else(|| Error::Invalid("no companion takes the position: one leg, or two to five (decision 58 of docs/DESIGN-OPTIONS.md)".into()))?,
    };
    let close = !(c.kind == crate::option_stmt::KIND_WITHDRAW || crate::option_stmt::is_step(c.kind, tk));
    let (end_name, risk_name) = end_names(c.kind, tk, on);
    let mut d = ODraft::new(p.rate, FeeMode::Relay);
    let id = slot_in(&mut d, lib, obj, &q.hash(), 1, 0, "disputed option statement", 0)?;
    let mut args = head(0);
    args[0] = bv([0i64, 2, 2].iter().flat_map(|w| sm8(*w)).collect());
    args.extend(position_args(on, c.kind));
    args.extend(point_args(q, said.clone(), 0, rkey, right));
    if close {
        args.push(bv(c.outs.bytes()));
    } else if on.behind() {
        // (`KpfBiAnswerWithdrawOptionBehind` is shown the leg, which it reads of a step that is right.)
        args.push(bv(on.legs.first().map(|l| l.bytes()).unwrap_or_default()));
    }
    let (_, lid) = copy_in(&mut d, lib, script, end_name, "answer", args)?;
    let (rat, _) = copy_in(&mut d, lib, risk, risk_name, "risk", risk_args(on, c.kind, c.t0, &said, &hd))?;
    point_ends_with(&mut d, lib, obj, script, id, lid, right, rkey, |d| keep_out(d, risk, rat, lid), p)?;
    Ok((d.finish()?, right))
}

/// `KpfStmtVoid` of a statement on an option position out of its time, `on` the position as the statement binds it,
/// which is shown (`thin_build::stated_void_shown`).
pub fn option_void(lib: &[u8; 32], obj: &OLive<Statement>, on: &OptionBilateral, script: &LibScript, ender: [u8; 32], p: Payer) -> Result<OBuilt> {
    if on.hash() != obj.s.position {
        return invalid("the position shown is not the one the statement binds (its stater's time written)");
    }
    crate::thin_build::stated_void_shown(lib, obj, &on.shown(), script, ender, p)
}

/// The script that adds coins to a side of the option position `p`.
pub fn deposit_of(p: &OptionBilateral) -> &'static str {
    if p.behind() {
        "KpfBiDepositBehind"
    } else {
        "KpfBiDeposit"
    }
}

/// `KpfBiDeposit.deposit` of an option position (docs/DESIGN-OPTIONS.md 3.2: it takes the marked fixed part unopened, as
/// `bilateral_build::bilateral_deposit` takes an unmarked one): anyone adds `delta` to `side`'s margin. The payer's coin
/// (or the position's own input) shows the position cooldown. Output 0 the option position, holding `delta` more; its
/// legs and base as they were (the loop's coins before the day less T, "As built, O1", decision 38). With a side behind
/// its reserve (249 bytes) the copy is of `KpfBiDepositBehind` (`deposit_of`), which adds to the side in the position alone.
pub fn option_deposit(lib: &[u8; 32], position: &OLive<OptionBilateral>, script: &LibScript, side: i64, delta: i64, p: Payer) -> Result<(OBuilt, OptionBilateral)> {
    let a = &position.s;
    if (side == crate::cross::SIDE_A && a.holder_behind()) || (side == crate::cross::SIDE_B && a.writer_behind()) {
        return invalid("a side behind its reserve keeps no margin in the position: its owner adds to the reserve");
    }
    let f = landed_at_or_after(a.x.cooldown, position.daa, p.funds, 2)?;
    let f_landed = if f == 0 { position.daa } else { p.funds[f as usize - 2].daa };
    let next = OptionBilateral { x: a.x.added(side, delta, position.daa as i64, f_landed as i64)?, ..a.clone() };
    let mut d = ODraft::new(p.rate, FeeMode::Relay);
    let id = slot_in(&mut d, lib, position, &a.hash(), 1, 0, "option position", 0)?;
    let mut args = head(0);
    args.extend([bv(a.fixed_hash().to_vec()), bv(a.moving()), iv(side), iv(delta), iv(f)]);
    let (_, lid) = copy_in(&mut d, lib, script, deposit_of(a), "deposit", args)?;
    d.out(position.value + delta as u64, hash_spk(lib, &next.hash()), Some((0, id)), "option position", None);
    keep_out(&mut d, script, 1, lid)?;
    d.fund(p.funds, &p.change_to);
    Ok((d.finish()?, next))
}

// ---------------------------------------------------------------- merges (O2)

/// What a merge is shown of a position: one of options, or a futures position of both margins (`OptionBilateral::
/// of_futures`, its hash the built one).
pub struct Merged<'a> {
    pub live: &'a OLive<OptionBilateral>,
    pub marked: bool,
}

impl Merged<'_> {
    fn hash(&self) -> [u8; 32] {
        if self.marked {
            self.live.s.hash()
        } else {
            self.live.s.plain_hash()
        }
    }
    fn shown(&self) -> crate::option_legs::MergeIn<'_> {
        crate::option_legs::MergeIn { pos: &self.live.s, marked: self.marked, held: self.live.value as i64, landed: self.live.daa as i64 }
    }
}

/// The earliest DAA the input a merge by `by` shows may have landed at, as `bilateral_build::merge_coin_time` counts it.
pub fn option_merge_coin_time(x1: &OLive<OptionBilateral>, x2: &OLive<OptionBilateral>, by: crate::bilateral::By) -> i64 {
    let t = [x1.s.x.cooldown, x2.s.x.cooldown, x1.s.x.a_cooldown, x1.s.x.b_cooldown, x2.s.x.a_cooldown, x2.s.x.b_cooldown].into_iter().max().unwrap_or(0);
    if by == crate::bilateral::By::Both {
        return t;
    }
    let late2 = x1.s.x.t.late_daa.saturating_mul(2);
    [x1, x2].iter().filter(|x| x.s.x.cooldown != 0).fold(t, |t, x| t.max((x.daa as i64).saturating_add(late2)))
}

/// `KpfBiMergeOption.merge`: the positions `x1` (input 0) and `x2` (input 1) made one position of options (the model's
/// `option_legs::option_merge`, which refuses what the script refuses), the script at input 2, the payer's coins after
/// it. Output 0 the one position at the first's object, holding what both held; then the change and the copy. `by`: who
/// signs. Returns the transaction and the position.
pub fn option_merge_tx(lib: &[u8; 32], x1: &Merged, x2: &Merged, script: &LibScript, by: impl Into<crate::bilateral::By>, p: Payer) -> Result<(OBuilt, OptionBilateral)> {
    let by = by.into();
    let time = option_merge_coin_time(x1.live, x2.live, by);
    let (f, f_landed) = crate::bilateral_build::landed_from(time, &[(0, x1.live.daa), (1, x2.live.daa)], p.funds, 3)?;
    let out = crate::option_legs::option_merge(&x1.shown(), &x2.shown(), f_landed, by)?;
    let b = option_merge_as(lib, x1, x2, script, &out, x1.live.value + x2.live.value, f, by, p)?;
    Ok((b, out))
}

/// The same with the position written and its value as given (a test's forgeries): nothing is checked here.
#[allow(clippy::too_many_arguments)]
pub fn option_merge_as(lib: &[u8; 32], x1: &Merged, x2: &Merged, script: &LibScript, out: &OptionBilateral, value: u64, f: i64, by: impl Into<crate::bilateral::By>, p: Payer) -> Result<OBuilt> {
    let by = by.into();
    let (a, b) = (&x1.live.s, &x2.live.s);
    let mut d = ODraft::new(p.rate, FeeMode::Relay);
    let id = slot_in(&mut d, lib, x1.live, &x1.hash(), 2, 0, "first position", 0)?;
    slot_in(&mut d, lib, x2.live, &x2.hash(), 2, 1, "second position", 0)?;
    let who: Vec<u8> = [0i64, 1, 1].iter().flat_map(|w| sm8(*w)).collect();
    let marks = i64::from(x1.marked) + 2 * i64::from(x2.marked);
    let mut args = vec![bv(who), bv(sm8(0).to_vec()), iv(pinned::kit().object_len() as i64), bv(a.terms()), iv(marks)];
    args.extend([iv(a.base), bv(a.legs_bytes()), iv(a.shape()), bv(a.moving()), iv(b.base), bv(b.legs_bytes()), iv(b.shape()), bv(b.moving()), iv(f)]);
    args.extend(crate::bilateral_build::sig_args(&a.x, by));
    let (at, lid) = copy_in(&mut d, lib, script, "KpfBiMergeOption", "merge", args)?;
    debug_assert_eq!(at, 2);
    d.out(value, hash_spk(lib, &out.hash()), Some((0, id)), "option position", None);
    d.fund(p.funds, &p.change_to);
    keep_out(&mut d, script, 2, lid)?;
    d.finish()
}

/// `KpfBiMergeOption.drop`: leg `k` (from 1) of the position (input 0) leaves it (the model's `option_legs::option_drop`),
/// the day note of its day at input 1, spent by its `read` and written again at output 1, the script at input 2, the
/// payer's coins after it. Output 0 the position without the leg, holding what it held.
pub fn option_drop_tx(lib: &[u8; 32], position: &OLive<OptionBilateral>, script: &LibScript, k: usize, note: &OLive<crate::committee::DayNote>, p: Payer) -> Result<(OBuilt, OptionBilateral)> {
    let out = crate::option_legs::option_drop(&position.s, k, &note.s)?;
    let b = option_drop_as(lib, position, script, k, note, &out, p)?;
    Ok((b, out))
}

/// The same with the position written as given (a test's forgeries, decision 216's attack): the model is not asked.
pub fn option_drop_as(lib: &[u8; 32], position: &OLive<OptionBilateral>, script: &LibScript, k: usize, note: &OLive<crate::committee::DayNote>, out: &OptionBilateral, p: Payer) -> Result<OBuilt> {
    let a = &position.s;
    let rid = note.id.ok_or_else(|| Error::Invalid("the day note carries no covenant id".into()))?;
    if rid.as_bytes() != note.s.committee {
        return invalid("the day note is not under its committee's id");
    }
    let mut d = ODraft::new(p.rate, FeeMode::Relay);
    let id = slot_in(&mut d, lib, position, &a.hash(), 2, 0, "option position", 0)?;
    let at = crate::committee_build::day_note_read(&mut d, note, "the day note");
    let who: Vec<u8> = [0i64, at as i64, at as i64].iter().flat_map(|w| sm8(*w)).collect();
    let n = &note.s;
    let args = vec![bv(who), bv(sm8(0).to_vec()), iv(pinned::kit().object_len() as i64), bv(a.terms()), iv(a.base), bv(a.legs_bytes()), iv(a.shape()), bv(a.moving()), iv(k as i64), iv(n.price), iv(n.spread), iv(n.lo), iv(n.hi)];
    let (cat, lid) = copy_in(&mut d, lib, script, "KpfBiMergeOption", "drop", args)?;
    d.out(position.value, hash_spk(lib, &out.hash()), Some((0, id)), "option position", None);
    let o = d.obj(crate::oracle_build::OObj::C(crate::committee_build::CObj::DayNote(note.s)), note.value, Some((at as u16, rid)), "the day note, again");
    if o != at {
        return invalid("the day note is not written again at its input's index");
    }
    keep_out(&mut d, script, cat, lid)?;
    d.fund(p.funds, &p.change_to);
    d.finish()
}

// ---------------------------------------------------------------- the holder behind its reserve (O3a)

/// `KpfOrderMatchBehindOption.match`: whoever pays matches the holder's order (input 0, naming its reserve) and the
/// writer's (input 1, naming none) of the series `s` for `n` units at the premium `x` a unit; the script is input 2. Under
/// the orders' id: the position of 249 bytes, then what rests of the holder's order, then of the writer's; a used-up
/// order's owner is paid at its own index from `PAY_MIN`. The reserve is not spent.
#[allow(clippy::too_many_arguments)]
pub fn option_match_behind_tx(lib: &[u8; 32], s: &Series, long: &OLive<crate::either::EitherOrder>, short: &OLive<BilateralOrder>, script: &LibScript, n: i64, x: i64, p: Payer) -> Result<(OBuilt, crate::option_behind::OptionMatchedBehind)> {
    let m = crate::option_behind::option_match_behind(s, &long.s, long.value as i64, &short.s, short.value as i64, n, x, [long.daa as i64, short.daa as i64])?;
    let b = option_match_behind_as(lib, &s.bytes(), long, short, script, n, x, &m, p)?;
    Ok((b, m))
}

/// The same with the series' bytes and what is written as given (a test's forgeries): nothing is checked here.
#[allow(clippy::too_many_arguments)]
pub fn option_match_behind_as(lib: &[u8; 32], series: &[u8], long: &OLive<crate::either::EitherOrder>, short: &OLive<BilateralOrder>, script: &LibScript, n: i64, x: i64, m: &crate::option_behind::OptionMatchedBehind, p: Payer) -> Result<OBuilt> {
    use crate::either::EitherRest;
    let mut d = ODraft::new(p.rate, FeeMode::Relay);
    let idl = slot_in(&mut d, lib, long, &long.s.hash(), 2, 0, "holder's order", 0)?;
    slot_in(&mut d, lib, short, &short.s.hash(), 2, 1, "writer's order", 0)?;
    let who: Vec<u8> = [0i64, 1, 1].iter().flat_map(|w| sm8(*w)).collect();
    let mut args = vec![bv(who), bv(sm8(0).to_vec()), iv(pinned::kit().object_len() as i64), bv(series.to_vec())];
    args.extend([bv(long.s.owner.to_vec()), bv(long.s.sid.to_vec()), bv(long.s.numbers()), bv(short.s.owner.to_vec()), bv(short.s.numbers())]);
    args.extend([iv(n), iv(x)]);
    let (at, lid) = copy_in(&mut d, lib, script, "KpfOrderMatchBehindOption", "match", args)?;
    debug_assert_eq!(at, 2);
    let mut under: std::collections::VecDeque<(u64, ScriptPublicKey, &str)> = std::collections::VecDeque::new();
    under.push_back((m.position.holds() as u64, hash_spk(lib, &m.position.hash()), "option position, the holder behind"));
    if let EitherRest::Order(o, v) = &m.long {
        under.push_back((*v as u64, hash_spk(lib, &o.hash()), "what rests of the holder's order"));
    }
    if let BilateralRest::Order(o, v) = &m.short {
        under.push_back((*v as u64, hash_spk(lib, &o.hash()), "what rests of the writer's order"));
    }
    let backs = [if let EitherRest::Back(v) = m.long { Some((v, long.s.owner)) } else { None }, if let BilateralRest::Back(v) = m.short { Some((v, short.s.owner)) } else { None }];
    let mut funded = false;
    for (i, back) in backs.into_iter().enumerate() {
        if let Some((v, key)) = back {
            d.payout(v, &key, if i == 0 { "the holder's order's owner" } else { "the writer's order's owner" });
        } else if let Some((v, spk, label)) = under.pop_front() {
            d.out(v, spk, Some((0, idl)), label, None);
        } else {
            d.fund(p.funds, &p.change_to);
            funded = true;
        }
    }
    keep_out(&mut d, script, 2, lid)?;
    while let Some((v, spk, label)) = under.pop_front() {
        d.out(v, spk, Some((0, idl)), label, None);
    }
    if !funded {
        d.fund(p.funds, &p.change_to);
    }
    d.finish()
}

/// `KpfOrderEndHeldOption.end` of a holder's series' order that names a reserve (input 0; `series` its 228 bytes):
/// its owner's end (`by_owner`, signed, at any time; a writer's is firm: `option_order_end_firm_tx`), or anyone's at its expiry
/// (the sender keeping one min fill's share of the tip). The script is input 1. Output 0 the owner, all the order holds
/// less the sender's part; output 1 the copy. Returns what the sender keeps.
pub fn option_order_end_tx(lib: &[u8; 32], series: &[u8], order: &OLive<crate::either::EitherOrder>, script: &LibScript, by_owner: bool, p: Payer) -> Result<(OBuilt, i64)> {
    let o = &order.s;
    if blake2b(series) != o.tpl || series.len() != 228 {
        return invalid("the series shown is not the order's");
    }
    let (from, k) = crate::option_behind::order_end(o, order.value as i64, order.daa as i64, by_owner)?;
    let mut d = ODraft::new(p.rate, FeeMode::Relay);
    slot_in(&mut d, lib, order, &o.hash(), 1, 0, "series' order naming a reserve", 0)?;
    let mut args = head(0);
    args.extend([bv(series.to_vec()), bv(o.owner.to_vec()), bv(o.sid.to_vec()), bv(o.numbers())]);
    args.push(if by_owner { Arg::Sig(o.owner) } else { bv(vec![]) });
    let (_, lid) = copy_in(&mut d, lib, script, "KpfOrderEndHeldOption", "end", args)?;
    d.payout(order.value as i64 - k, &o.owner, "the order, back to its owner");
    keep_out(&mut d, script, 1, lid)?;
    d.lock(from.max(0) as u64);
    d.fund(p.funds, &p.change_to);
    Ok((d.finish()?, k))
}

/// The note an end on the 249 form wrote to the holder's reserve (`option_behind::holder_note`), as the payer of a
/// reserve reads it: coins brought to it, no leg, side, payee or key, asking nothing (`either_build::apply_behind` with
/// no leg).
pub fn holder_note_of(on: &OptionBilateral) -> crate::either::EitherNote {
    crate::either::EitherNote { sid: on.sid_a, root: [0; 32], side: 0, payee: [0; 32], key: [0; 32], asked: 0 }
}

// ---------------------------------------------------------------- the writer behind its reserve (O3b)

/// The writer's reserve of a match of a series' book: the reserve, the seed its id is of, the row it takes the option
/// in, and the copy of `KpfResTakeOption` that takes it.
#[derive(Clone, Debug)]
pub struct Writer<'a> {
    pub reserve: &'a OLive<crate::reserve::Reserve>,
    pub seed: [u8; 32],
    pub row: usize,
    pub take: &'a LibScript,
}

/// `KpfOrderMatchBehindOption.write` beside `KpfResTakeOption.take` (step O3b, 4.3): whoever pays matches the holder's
/// order (input 0, naming no reserve, taking a side behind) and the writer's (input 1, naming its reserve) of the series
/// `s` for `n` units at the premium `x`; the match at input 2, the writer's reserve at 3, the take at 4. Under the orders'
/// id: the reserve after its take (the premium in), the position, what rests of the holder's order, of the writer's. A
/// used-up order's owner is paid at its index. The lock time: the copies' quiet, the order's rest and the reserve's quiet.
#[allow(clippy::too_many_arguments)]
pub fn option_match_written_tx(lib: &[u8; 32], s: &Series, long: &OLive<crate::either::EitherOrder>, short: &OLive<crate::either::EitherOrder>, script: &LibScript, w: &Writer, n: i64, x: i64, p: Payer) -> Result<(OBuilt, crate::option_behind::OptionWritten)> {
    let rs = &w.reserve.s;
    let i9 = |v: i64| [&[0x08u8][..], &sm8(v)[..]].concat();
    if crate::reserve::reserve_sid(&w.seed, &s.terms.committee, &rs.terms(), &[i9(s.terms.t.late_daa), i9(0), i9(s.terms.bond_bps)].concat()) != rs.sid {
        return invalid("the seed shown is not the one the writer's reserve's id is of, with the series' committee and terms");
    }
    let m = crate::option_behind::option_match_written(s, &long.s, long.value as i64, &short.s, short.value as i64, n, x, [long.daa as i64, short.daa as i64], rs, w.row)?;
    let b = option_match_written_as(lib, &s.bytes(), long, short, script, w, n, x, &m, p)?;
    Ok((b, m))
}

/// The same with the series' bytes and what is written as given (a test's forgeries): nothing is checked here.
#[allow(clippy::too_many_arguments)]
pub fn option_match_written_as(lib: &[u8; 32], series: &[u8], long: &OLive<crate::either::EitherOrder>, short: &OLive<crate::either::EitherOrder>, script: &LibScript, w: &Writer, n: i64, x: i64, m: &crate::option_behind::OptionWritten, p: Payer) -> Result<OBuilt> {
    use crate::either::EitherRest;
    let mut d = ODraft::new(p.rate, FeeMode::Relay);
    let idl = slot_in(&mut d, lib, long, &long.s.hash(), 2, 0, "holder's order", 0)?;
    slot_in(&mut d, lib, short, &short.s.hash(), 2, 1, "writer's order", 0)?;
    let who: Vec<u8> = [0i64, 1, 1].iter().flat_map(|w| sm8(*w)).collect();
    let mut args = vec![bv(who), bv(sm8(0).to_vec()), iv(pinned::kit().object_len() as i64), bv(series.to_vec())];
    args.extend([bv(long.s.owner.to_vec()), bv(long.s.numbers()), bv(short.s.owner.to_vec()), bv(short.s.sid.to_vec()), bv(short.s.numbers())]);
    // (The take's copy is the second input of the library's id, after this copy: the script finds it there by
    // `OpCovInputIdx`, docs/SIZE-V23.md, decision 142.)
    args.extend([iv(n), iv(x), iv(1)]);
    let (at, lid) = copy_in(&mut d, lib, script, "KpfOrderMatchBehindOption", "write", args)?;
    debug_assert_eq!(at, 2);
    let r = w.reserve;
    slot_in(&mut d, lib, r, &r.s.hash(), 4, 0, "the writer's reserve", 0)?;
    let twho: Vec<u8> = [3i64; 3].iter().flat_map(|w| sm8(*w)).collect();
    let rs = &r.s;
    let targs = vec![bv(twho), bv(sm8(0).to_vec()), iv(pinned::kit().object_len() as i64), bv(series.to_vec()), bv(rs.rows_bytes()), bv(rs.books_head()), bv(rs.moving()), bv(w.seed.to_vec()), bv(m.position.moving()), iv(m.position.base), iv(w.row as i64), iv(1), bv(short.s.numbers()), iv(n), iv(x)];
    // (The writer's order, `jo`, is the second input of the orders' id: `OpCovInputIdx`, decision 142.)
    let (t, tlid) = copy_in(&mut d, lib, w.take, "KpfResTakeOption", "take", targs)?;
    debug_assert_eq!(t, 4);
    d.lock(crate::either::copies_quiet_from(&[script.daa as i64, w.take.daa as i64]).max(crate::either::takeable_from(short.daa as i64, r.daa as i64)).max(0) as u64);
    let mut under: std::collections::VecDeque<(u64, ScriptPublicKey, &str)> = std::collections::VecDeque::new();
    under.push_back((r.value + m.premium as u64, hash_spk(lib, &m.reserve.hash()), "the writer's reserve, the option taken"));
    under.push_back((m.position.holds() as u64, hash_spk(lib, &m.position.hash()), "option position, the writer behind"));
    if let EitherRest::Order(o, v) = &m.long {
        under.push_back((*v as u64, hash_spk(lib, &o.hash()), "what rests of the holder's order"));
    }
    if let EitherRest::Order(o, v) = &m.short {
        under.push_back((*v as u64, hash_spk(lib, &o.hash()), "what rests of the writer's order"));
    }
    let backs = [if let EitherRest::Back(v) = m.long { Some((v, long.s.owner)) } else { None }, if let EitherRest::Back(v) = m.short { Some((v, short.s.owner)) } else { None }];
    // (An index the id's outputs leave before the take's copy takes the payer's change, so that no output of dust
    // weighs on the storage mass.)
    let mut funded = false;
    for i in 0..5usize {
        match i {
            2 => keep_out(&mut d, script, 2, lid)?,
            4 => keep_out(&mut d, w.take, 4, tlid)?,
            0 | 1 if backs[i].is_some() => {
                let (v, key) = backs[i].expect("a back");
                d.payout(v, &key, if i == 0 { "the holder's order's owner" } else { "the writer's order's owner" });
            }
            _ => match under.pop_front() {
                Some((v, spk, label)) => {
                    d.out(v, spk, Some((0, idl)), label, None);
                }
                None if !funded => {
                    d.fund(p.funds, &p.change_to);
                    funded = true;
                }
                None => {
                    d.payout(crate::bilateral::PAY_MIN, &p.change_to, "a filler");
                }
            },
        }
    }
    while let Some((v, spk, label)) = under.pop_front() {
        d.out(v, spk, Some((0, idl)), label, None);
    }
    if !funded {
        d.fund(p.funds, &p.change_to);
    }
    d.finish()
}

/// `KpfOrderEndFirmOption.end` of a writer's series' order naming its reserve, firm (decision 103): input 0 the order, 1
/// the end's copy (`end`), 2 its reserve (shown, written again as it was), 3 a copy of `KpfResTakeOption` (its
/// `release`), 4 a copy `script` of the match (its `stand`); output 0 the owner, 1, 3 and 4 the copies again, 2 the
/// reserve. By its owner (`by_owner`, signed) from
/// `order_end_firm`'s time, or by anyone from its expiry and that time, the sender keeping one min fill's share of the
/// tip. Returns what the sender keeps.
#[allow(clippy::too_many_arguments)]
pub fn option_order_end_firm_tx(lib: &[u8; 32], series: &[u8], order: &OLive<crate::either::EitherOrder>, script: &LibScript, reserve: &OLive<crate::reserve::Reserve>, take: &LibScript, end: &LibScript, by_owner: bool, p: Payer) -> Result<(OBuilt, i64)> {
    let o = &order.s;
    if blake2b(series) != o.tpl || series.len() != 228 {
        return invalid("the series shown is not the order's");
    }
    if reserve.s.sid != o.sid || reserve.s.owner != o.owner {
        return invalid("the reserve shown is not the one the order names, or not its owner's");
    }
    let (from, k) = crate::option_behind::order_end_firm(o, order.value as i64, order.daa as i64, reserve.daa as i64, &[script.daa as i64, take.daa as i64], by_owner)?;
    let r = reserve;
    let mut d = ODraft::new(p.rate, FeeMode::Relay);
    slot_in(&mut d, lib, order, &o.hash(), 1, 0, "writer's series' order naming its reserve", 0)?;
    let who: Vec<u8> = [0i64, 2, 3].iter().flat_map(|w| sm8(*w)).collect();
    let mut args = vec![bv(who), bv(sm8(0).to_vec()), iv(pinned::kit().object_len() as i64), bv(series.to_vec()), bv(o.owner.to_vec()), bv(o.sid.to_vec()), bv(o.numbers()), bv([r.s.fixed_hash().to_vec(), r.s.moving()].concat())];
    args.push(if by_owner { Arg::Sig(o.owner) } else { bv(vec![]) });
    args.push(iv(4));
    let (_, lid) = copy_in(&mut d, lib, end, "KpfOrderEndBehind", "end", args)?;
    let id = slot_in(&mut d, lib, r, &r.s.hash(), 1, 1, "the writer's reserve", 0)?;
    let (_, tlid) = copy_in(&mut d, lib, take, "KpfResTakeOption", "release", vec![iv(1), iv(2)])?;
    copy_in(&mut d, lib, script, "KpfOrderMatchBehindOption", "stand", vec![iv(0)])?;
    d.payout(order.value as i64 - k, &o.owner, "the order, back to its owner");
    keep_out(&mut d, end, 1, lid)?;
    d.out(r.value, hash_spk(lib, &r.s.hash()), Some((2, id)), "the writer's reserve, as it was", None);
    keep_out(&mut d, take, 3, tlid)?;
    keep_out(&mut d, script, 4, lid)?;
    d.lock(from.max(0) as u64);
    d.fund(p.funds, &p.change_to);
    Ok((d.finish()?, k))
}

/// `KpfBiApplyWithdrawOptionBehind.apply` (step O3b): the holder's mark `obj` (its trace `tk`) that stood on `on` (the
/// position as it binds it), with the writer's reserve (input 2): applied, or the position given back where the reserve
/// does not pay (`option_behind::mark_written_applied`). Output 0 the position, 1 the copy, 2 the reserve; the stater's
/// amount and bond the last. Its lock time is the first time the mark could be applied.
pub fn option_mark_apply_tx(lib: &[u8; 32], obj: &OLive<Statement>, on: &OptionBilateral, tk: &PosWithdraw, reserve: &OLive<crate::reserve::Reserve>, script: &LibScript, p: Payer) -> Result<(OBuilt, crate::option_behind::MarkWritten)> {
    let ma = crate::option_behind::mark_written_applied(on, tk, &obj.s, &reserve.s)?;
    Ok((option_mark_apply_as(lib, obj, on, tk, reserve, script, &ma, p)?, ma))
}

/// The same with what is written as given (a test's forgeries).
#[allow(clippy::too_many_arguments)]
pub fn option_mark_apply_as(lib: &[u8; 32], obj: &OLive<Statement>, on: &OptionBilateral, tk: &PosWithdraw, reserve: &OLive<crate::reserve::Reserve>, script: &LibScript, ma: &crate::option_behind::MarkWritten, p: Payer) -> Result<OBuilt> {
    let c = &obj.s;
    let rs = &reserve.s;
    let leg = on.legs.first().ok_or_else(|| Error::Invalid("a mark is of one leg".into()))?;
    let mut d = ODraft::new(p.rate, FeeMode::Relay);
    let id = slot_in(&mut d, lib, obj, &c.hash(), 1, 0, "the holder's mark", 0)?;
    let who: Vec<u8> = [0i64, 2, 2].iter().flat_map(|w| sm8(*w)).collect();
    let args = vec![bv(who), bv(sm8(0).to_vec()), iv(pinned::kit().object_len() as i64), iv(on.base), bv(on.terms()), bv(leg.bytes()), bv(on.moving()), iv(c.t0), bv(tk.said()), bv(c.outs.bytes()), iv(c.bond), bv(c.stater_key.to_vec()), iv(c.max_delay), iv(c.held), bv(rs.rows_bytes()), bv(rs.books_head()), bv(rs.moving()), iv(ma.row as i64)];
    let (_, lid) = copy_in(&mut d, lib, script, "KpfBiApplyWithdrawOptionBehind", "apply", args)?;
    slot_in(&mut d, lib, reserve, &rs.hash(), 1, 1, "the writer's reserve", 0)?;
    d.lock(crate::either::mark_first(c, obj.daa as i64).max(0) as u64);
    d.out(ma.value as u64, hash_spk(lib, &ma.to), Some((0, id)), if ma.whole { "the position, marked" } else { "the position, given back" }, None);
    let (kq, kr) = c.kept_split(obj.value as i64);
    crate::bilateral_build::keep_out_with(&mut d, script, 1, lid, kr)?;
    let rv = (reserve.value as i64).checked_add(ma.moved).filter(|v| *v >= 0).ok_or_else(|| Error::Invalid("what the reserve would hold is beyond what is counted".into()))?;
    d.out(rv as u64, hash_spk(lib, &ma.reserve.hash()), Some((0, id)), "the writer's reserve", None);
    d.fund(p.funds, &p.change_to);
    d.last(ma.to_stater + kq, &c.stater_key, "the stater's amount and bond", &p.change_to);
    d.finish()
}

/// `KpfBiGiveBackBehind.back` of an option position: one grid step after the holder's mark `obj` could first be applied, anyone
/// gives the position back whatever the reserve holds, `ender` paid 0.1 KAS of the stater's bond. No reserve is shown.
pub fn option_mark_back_tx(lib: &[u8; 32], obj: &OLive<Statement>, on: &OptionBilateral, tk: &PosWithdraw, script: &LibScript, ender: [u8; 32], p: Payer) -> Result<OBuilt> {
    let c = &obj.s;
    if c.kind != crate::option_stmt::KIND_WITHDRAW || !c.outs.is_mark() || on.hash() != c.position || tk.arg() != c.arg || !on.writer_behind() {
        return invalid("the statement is not a holder's mark on this position (as it binds it)");
    }
    let lock = crate::either::mark_first(c, obj.daa as i64) + crate::either::MARK_STANDS_DAA;
    let mut d = ODraft::new(p.rate, FeeMode::Relay);
    let id = slot_in(&mut d, lib, obj, &c.hash(), 1, 0, "the holder's mark", 0)?;
    let mut args = head(0);
    args.extend([bv(on.fixed_hash().to_vec()), bv(on.moving()), iv(c.kind), iv(c.t0), bv(tk.arg().to_vec()), bv(c.outs.bytes()), iv(c.bond), bv(c.stater_key.to_vec()), iv(c.max_delay), iv(c.held), bv(ender.to_vec())]);
    let (_, lid) = copy_in(&mut d, lib, script, crate::either_build::GIVE_BACK, "back", args)?;
    d.lock(lock.max(0) as u64);
    d.out(c.held as u64, hash_spk(lib, &crate::option_behind::given_back(on, &c.stater_key, c.t0).hash()), Some((0, id)), "the position, given back", None);
    let (kq, kr) = c.kept_split(obj.value as i64);
    crate::bilateral_build::keep_out_with(&mut d, script, 1, lid, kr)?;
    d.fund(p.funds, &p.change_to);
    d.last(crate::either::MARK_ENDER_PAY, &ender, "who gave it back", &p.change_to);
    d.payout(c.bond - crate::either::MARK_ENDER_PAY + kq, &c.stater_key, "the stater's bond less what the ender is paid");
    d.finish()
}

/// The note a close in the cell b wrote to the writer's reserve (`option_behind::written_note`), as the payer reads it.
pub fn written_note_of(on: &OptionBilateral, asked: i64) -> crate::either::EitherNote {
    crate::option_behind::written_note(on, asked)
}

/// `KpfResApplyLeftOptionBilateral.apply` of the note `note` (input 2) of the written option `leg` to the writer's
/// reserve (input 0; `option_behind::apply_written`). Output 0 the reserve, 1 the copy, then the claim where there is
/// one; the payment to the note's key is the last output.
pub fn apply_written_tx(lib: &[u8; 32], reserve: &OLive<crate::reserve::Reserve>, note: &OLive<crate::either::EitherNote>, leg: &crate::options::Leg, script: &LibScript, p: Payer) -> Result<(OBuilt, crate::either::Applied)> {
    let a = crate::option_behind::apply_written(&reserve.s, &note.s, leg, note.value as i64)?;
    Ok((apply_written_as(lib, reserve, note, leg, &a, script, p)?, a))
}

/// The same with what is written as given (a test's forgeries). A small payoff is filled up out of the sender's coin.
pub fn apply_written_as(lib: &[u8; 32], reserve: &OLive<crate::reserve::Reserve>, note: &OLive<crate::either::EitherNote>, leg: &crate::options::Leg, a: &crate::either::Applied, script: &LibScript, p: Payer) -> Result<OBuilt> {
    crate::oracle_build::filled_up(a.to_key, |pay| apply_written_paying(lib, reserve, note, leg, a, pay, script, &p))
}

#[allow(clippy::too_many_arguments)]
fn apply_written_paying(lib: &[u8; 32], reserve: &OLive<crate::reserve::Reserve>, note: &OLive<crate::either::EitherNote>, leg: &crate::options::Leg, a: &crate::either::Applied, pay: i64, script: &LibScript, p: &Payer) -> Result<OBuilt> {
    let s = &reserve.s;
    let n = &note.s;
    let mut d = ODraft::new(p.rate, FeeMode::Relay);
    let id = slot_in(&mut d, lib, reserve, &s.hash(), 1, 0, "the writer's reserve", 0)?;
    let who: Vec<u8> = [0i64, 2, 2].iter().flat_map(|w| sm8(*w)).collect();
    let args = vec![bv(who), bv(sm8(0).to_vec()), iv(pinned::kit().object_len() as i64), bv(s.terms()), bv(s.rows_bytes()), bv(s.books_head()), bv(s.moving()), bv(leg.bytes()), iv(a.row.unwrap_or(0) as i64), bv(n.key.to_vec()), iv(n.asked)];
    let (_, lid) = copy_in(&mut d, lib, script, "KpfResApplyLeftOptionBilateral", "apply", args)?;
    slot_in(&mut d, lib, note, &n.hash(), 1, 1, "the written option's note", 0)?;
    let value = (reserve.value as i64).checked_add(a.came).and_then(|v| v.checked_sub(a.paid)).filter(|v| *v >= 0).ok_or_else(|| Error::Invalid("what the reserve would hold is beyond what is counted".into()))?;
    d.out(value as u64, hash_spk(lib, &a.reserve.hash()), Some((0, id)), "the writer's reserve", None);
    keep_out(&mut d, script, 1, lid)?;
    if let Some((c, cv)) = &a.claim {
        d.out(*cv as u64, hash_spk(lib, &c.hash()), Some((0, id)), "a claim", None);
    }
    d.fund(p.funds, &p.change_to);
    if pay > 0 {
        d.last(pay, &n.key, "the holder's payoff", &p.change_to);
    }
    d.finish()
}