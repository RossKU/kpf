//! The builders of a reserve on either side, the first piece (docs/DESIGN-RESERVE-EITHER-SIDE.md, section 9): a library
//! of the bilateral family with the nine (two copies of `KpfResTakeLeg`), a reserve opened in a bilateral registry, an
//! order of tag 32 placed and cancelled, a match with a take a side behind, a close or a liquidation stated and its
//! end answered, a price answered, and a note of kind 33 applied. Each builds one transaction for the engine; nothing
//! here sends one. A statement's application, its dispute and its rows' answers are the built ones
//! (`bilateral_build::bilateral_apply`, `bilateral_point`, `bilateral_answer_row`).

use kaspa_consensus_core::tx::Transaction;
use kaspa_consensus_core::Hash;
use silverscript_abi::ArtifactValue;

use crate::bilateral::{fee_leg_bytes, BilateralTerms, FeeTerms, HoldingFee, PosWithdraw, Pointed, Statement};
use crate::bilateral_build::{copy_in, head, keep_out, point_args, point_ends, slot_in};
use crate::cross::XLeg;
use crate::either::*;
use crate::error::{invalid, Error, Result};
use crate::oracle_build::{OBuilt, ODraft, OLive};
use crate::reserve::Reserve;
use crate::state::sm8;
use crate::thin::leg_bytes;
use crate::thin_artifacts as pinned;
use crate::thin_build::{hash_spk, Anchor, LibScript, Payer};
use crate::tx::{Arg, FeeMode};

fn iv(v: i64) -> Arg {
    Arg::V(ArtifactValue::Int(v))
}

fn bv(b: Vec<u8>) -> Arg {
    Arg::V(ArtifactValue::Bytes(b))
}

/// The library of the bilateral family holds the nine (`bilateral_lib_names`), and with one copy of each, a second
/// copy of the take: a match of two sides behind runs two (RE-10). Its genesis is `bilateral_lib_genesis`.
pub fn either_lib_genesis(copies: usize, script_value: u64, committee: Option<[u8; 32]>, p: Payer) -> Result<(OBuilt, [u8; 32])> {
    crate::bilateral_build::bilateral_lib_genesis(copies, script_value, committee, p)
}

/// The copies of the scripts a genesis (or a copy) transaction wrote, the nine among them (`bilateral_lib_scripts`).
pub fn either_lib_scripts(b: &Transaction, daa: u64) -> Vec<LibScript> {
    crate::bilateral_build::bilateral_lib_scripts(b, daa)
}

/// `KpfResOpenBilateral.open`: `owner` opens a reserve through a bilateral anchor (tag 28), holding `held`. Output 0 the
/// reserve, 1 the copy, 2 the anchor again.
#[allow(clippy::too_many_arguments)]
pub fn reserve_open_bilateral(lib: &[u8; 32], anchor: &Anchor, script: &LibScript, t: crate::cross::XTerms, committee: [u8; 32], owner: [u8; 32], held: i64, bond_bps: i64, p: Payer) -> Result<(OBuilt, Reserve)> {
    let mut reserve = reserve_opened(t, owner, held, bond_bps);
    reserve.sid = crate::thin_build::reserve_id(anchor, &committee, &reserve);
    let mut d = ODraft::new(p.rate, FeeMode::Relay);
    let id = slot_in(&mut d, lib, anchor, &crate::bilateral::anchor_bilateral_hash(), 1, 0, "bilateral anchor", 0)?;
    let mut args = head(0);
    args.extend([bv(reserve.terms()), bv(reserve.moving()), bv(committee.to_vec()), Arg::Sig(owner)]);
    let (_, lid) = copy_in(&mut d, lib, script, "KpfResOpenBilateral", "open", args)?;
    d.out((held + crate::reserve::RESERVE_CARRIER) as u64, hash_spk(lib, &reserve.hash()), Some((0, id)), "reserve", None);
    keep_out(&mut d, script, 1, lid)?;
    d.out(anchor.value, crate::bilateral_build::anchor_bilateral_spk(lib), Some((0, id)), "bilateral anchor", None);
    d.fund(p.funds, &p.change_to);
    Ok((d.finish()?, reserve))
}

/// `KpfOrderPlaceBehind.place`: the owner places `o` through a bilateral anchor. Output 0 the order, 1 the copy, 2 the
/// anchor again. The model's checks are not asked here: what the script refuses is refused when it is run.
pub fn place_behind(lib: &[u8; 32], anchor: &Anchor, script: &LibScript, o: &EitherOrder, p: Payer) -> Result<OBuilt> {
    let mut d = ODraft::new(p.rate, FeeMode::Relay);
    let id = slot_in(&mut d, lib, anchor, &crate::bilateral::anchor_bilateral_hash(), 1, 0, "bilateral anchor", 0)?;
    let mut args = head(0);
    args.extend([bv(o.tpl.to_vec()), bv(o.owner.to_vec()), bv(o.sid.to_vec())]);
    args.extend([o.direction, o.left, o.price, o.margin, o.tip, o.counter_margin, o.margin_cap, o.min_fill, o.expiry].map(iv));
    args.push(Arg::Sig(o.owner));
    let (_, lid) = copy_in(&mut d, lib, script, "KpfOrderPlaceBehind", "place", args)?;
    d.out(o.value() as u64, hash_spk(lib, &o.hash()), Some((0, id)), "order of tag 32", None);
    keep_out(&mut d, script, 1, lid)?;
    d.out(anchor.value, crate::bilateral_build::anchor_bilateral_spk(lib), Some((0, id)), "bilateral anchor", None);
    d.fund(p.funds, &p.change_to);
    d.finish()
}

/// `KpfOrderCancelBehind.cancel`: the owner cancels its order; all it holds to the owner at output 0. With `beside`, an
/// object of the same id spent beside it (named by nobody: the cancel refuses it by its count, a test's forgery).
pub fn cancel_behind(lib: &[u8; 32], order: &OLive<EitherOrder>, script: &LibScript, p: Payer) -> Result<OBuilt> {
    let o = &order.s;
    let mut d = ODraft::new(p.rate, FeeMode::Relay);
    slot_in(&mut d, lib, order, &o.hash(), 1, 0, "order of tag 32", 0)?;
    let mut args = head(0);
    args.extend([bv(o.tpl.to_vec()), bv(o.owner.to_vec()), bv(o.sid.to_vec())]);
    args.extend([o.direction, o.left, o.price, o.margin, o.tip, o.counter_margin, o.margin_cap, o.min_fill, o.expiry].map(iv));
    args.push(Arg::Sig(o.owner));
    let (_, lid) = copy_in(&mut d, lib, script, "KpfOrderCancelBehind", "cancel", args)?;
    d.payout(order.value as i64, &o.owner, "the order, back to its owner");
    keep_out(&mut d, script, 1, lid)?;
    d.fund(p.funds, &p.change_to);
    d.finish()
}

/// A reserve behind a side of a match: the reserve, the seed its id is of, the row it takes the leg in.
#[derive(Clone, Debug)]
pub struct Behind<'a> {
    pub reserve: &'a OLive<Reserve>,
    pub seed: [u8; 32],
    pub row: usize,
    /// The copy of `KpfResTakeLeg` that takes it.
    pub take: &'a LibScript,
}

/// What a match writes beside the model's: each reserve after its take.
#[derive(Clone, Debug)]
pub struct MatchedBehind {
    pub m: EitherMatched,
    pub a: Option<Reserve>,
    pub b: Option<Reserve>,
}

/// `KpfOrderMatchBehind.match` with a `KpfResTakeLeg.take` for each side behind: the long order (input 0) and the short
/// one (1) of `tpl` for `n` units at `x`; the match at input 2; then, for A behind, its reserve and its take, then the
/// same for B. Under the orders' id, in order: the reserves, the position, the rests. A used-up order's owner is paid
/// at its index.
#[allow(clippy::too_many_arguments)]
pub fn match_behind(lib: &[u8; 32], tpl: &BilateralTerms, long: &OLive<EitherOrder>, short: &OLive<EitherOrder>, a: Option<&Behind>, b: Option<&Behind>, script: &LibScript, n: i64, x: i64, p: Payer) -> Result<(OBuilt, MatchedBehind)> {
    let m = either_match(tpl, &long.s, long.value as i64, &short.s, short.value as i64, n, x)?;
    if m.position.behind(crate::cross::SIDE_A) != a.is_some() || m.position.behind(crate::cross::SIDE_B) != b.is_some() {
        return invalid("a reserve is shown for each side behind, and for no other");
    }
    let leg = tpl.leg(n, x);
    let ra = a.map(|r| take(&r.reserve.s, crate::cross::SIDE_A, &leg, r.row)).transpose()?;
    let rb = b.map(|r| take(&r.reserve.s, crate::cross::SIDE_B, &leg, r.row)).transpose()?;
    let built = match_behind_as(lib, &tpl.bytes(), long, short, a, b, script, n, x, &m, ra.as_ref(), rb.as_ref(), p)?;
    Ok((built, MatchedBehind { m, a: ra, b: rb }))
}

/// `KpfOrderMatchBehindFee.match` with a `KpfResTakeLegFee.take` for each side behind (`Behind.take` its copy): as
/// `match_behind`, of two orders of the fee book `ft`; the fee is counted from the later of the two orders' landings
/// (their inputs' DAA, as the script reads them).
#[allow(clippy::too_many_arguments)]
pub fn match_behind_fee(lib: &[u8; 32], ft: &FeeTerms, long: &OLive<EitherOrder>, short: &OLive<EitherOrder>, a: Option<&Behind>, b: Option<&Behind>, script: &LibScript, n: i64, x: i64, p: Payer) -> Result<(OBuilt, MatchedBehind)> {
    let from = long.daa.max(short.daa) as i64;
    let m = either_match_fee(ft, &long.s, long.value as i64, &short.s, short.value as i64, n, x, from)?;
    if m.position.behind(crate::cross::SIDE_A) != a.is_some() || m.position.behind(crate::cross::SIDE_B) != b.is_some() {
        return invalid("a reserve is shown for each side behind, and for no other");
    }
    let leg = ft.terms.leg(n, x);
    let f = m.position.x.fee_of(0);
    let ra = a.map(|r| take_fee(&r.reserve.s, crate::cross::SIDE_A, &leg, f.as_ref(), r.row)).transpose()?;
    let rb = b.map(|r| take_fee(&r.reserve.s, crate::cross::SIDE_B, &leg, f.as_ref(), r.row)).transpose()?;
    let fee = f.map(|f| (f.fee, f.from));
    let built = match_built(lib, &ft.bytes(), long, short, a, b, script, n, x, &m, ra.as_ref(), rb.as_ref(), fee, p)?;
    Ok((built, MatchedBehind { m, a: ra, b: rb }))
}

/// The same with the terms' bytes and what is written as given (a test's forgeries): nothing is checked here.
#[allow(clippy::too_many_arguments)]
pub fn match_behind_as(lib: &[u8; 32], tpl: &[u8], long: &OLive<EitherOrder>, short: &OLive<EitherOrder>, a: Option<&Behind>, b: Option<&Behind>, script: &LibScript, n: i64, x: i64, m: &EitherMatched, ra: Option<&Reserve>, rb: Option<&Reserve>, p: Payer) -> Result<OBuilt> {
    match_built(lib, tpl, long, short, a, b, script, n, x, m, ra, rb, None, p)
}

/// A match of either book: `fee` the leg's fee a unit a day and its clock (the fee's twins, whose take is shown them),
/// or none.
#[allow(clippy::too_many_arguments)]
pub fn match_built(lib: &[u8; 32], tpl: &[u8], long: &OLive<EitherOrder>, short: &OLive<EitherOrder>, a: Option<&Behind>, b: Option<&Behind>, script: &LibScript, n: i64, x: i64, m: &EitherMatched, ra: Option<&Reserve>, rb: Option<&Reserve>, fee: Option<(i64, i64)>, p: Payer) -> Result<OBuilt> {
    let (mname, tname) = if fee.is_some() { ("KpfOrderMatchBehindFee", "KpfResTakeLegFee") } else { ("KpfOrderMatchBehind", "KpfResTakeLeg") };
    let mut d = ODraft::new(p.rate, FeeMode::Relay);
    let idl = slot_in(&mut d, lib, long, &long.s.hash(), 2, 0, "long order", 0)?;
    slot_in(&mut d, lib, short, &short.s.hash(), 2, 1, "short order", 0)?;
    let who: Vec<u8> = [0i64, 1, 1].iter().flat_map(|w| sm8(*w)).collect();
    // (The takes' inputs: each reserve, then its take, after the match.)
    let (ta, tb) = (if a.is_some() { 4 } else { 0 }, if b.is_some() { if a.is_some() { 6 } else { 4 } } else { 0 });
    let mut args = vec![bv(who), bv(sm8(0).to_vec()), iv(pinned::kit().object_len() as i64), bv(tpl.to_vec())];
    args.extend([bv(long.s.owner.to_vec()), bv(long.s.sid.to_vec()), bv(long.s.numbers())]);
    args.extend([bv(short.s.owner.to_vec()), bv(short.s.sid.to_vec()), bv(short.s.numbers())]);
    args.extend([iv(n), iv(x), iv(ta), iv(tb)]);
    let (at, lid) = copy_in(&mut d, lib, script, mname, "match", args)?;
    debug_assert_eq!(at, 2);
    let mut copies = vec![(2usize, script.clone(), lid)];
    for (side, r, jo, order) in [(1i64, a, 0i64, &long.s), (2, b, 1, &short.s)] {
        let Some(r) = r else { continue };
        let k = 1 + 2 * copies.len();
        slot_in(&mut d, lib, r.reserve, &r.reserve.s.hash(), k as i64 + 1, 0, "reserve", 0)?;
        let who: Vec<u8> = [k as i64; 3].iter().flat_map(|w| sm8(*w)).collect();
        let mut targs = vec![bv(who), bv(sm8(0).to_vec()), iv(pinned::kit().object_len() as i64), bv(tpl.to_vec()), bv(r.reserve.s.rows_bytes()), bv(r.reserve.s.books_head()), bv(r.reserve.s.moving()), bv(r.seed.to_vec()), bv(m.position.moving())];
        targs.extend([iv(side), iv(r.row as i64), iv(jo), bv(order.numbers()), iv(n), iv(x)]);
        if let Some((f, from)) = fee {
            targs.extend([iv(f), iv(from)]);
        }
        let (t, tlid) = copy_in(&mut d, lib, r.take, tname, "take", targs)?;
        copies.push((t, r.take.clone(), tlid));
    }
    // What stands under the id, in its order; then who is paid at the orders' indexes.
    let mut under: std::collections::VecDeque<(u64, kaspa_consensus_core::tx::ScriptPublicKey, &str)> = std::collections::VecDeque::new();
    for (r, after, label) in [(a, ra, "reserve A"), (b, rb, "reserve B")] {
        if let (Some(r), Some(after)) = (r, after) {
            under.push_back((r.reserve.value, hash_spk(lib, &after.hash()), label));
        }
    }
    under.push_back((m.value as u64, hash_spk(lib, &m.position.hash()), "position"));
    for (r, label) in [(&m.long_rest, "what rests of the long order"), (&m.short_rest, "what rests of the short order")] {
        if let EitherRest::Order(o, v) = r {
            under.push_back((*v as u64, hash_spk(lib, &o.hash()), label));
        }
    }
    let total = 1 + 2 * copies.len();
    for i in 0..total {
        if let Some((_, s, l)) = copies.iter().find(|(c, _, _)| *c == i) {
            keep_out(&mut d, s, i, *l)?;
        } else if i < 2 {
            let (r, key) = if i == 0 { (&m.long_rest, &long.s.owner) } else { (&m.short_rest, &short.s.owner) };
            if let EitherRest::Back(v) = r {
                d.payout(*v, key, "an order's owner");
            } else if let Some((v, spk, label)) = under.pop_front() {
                d.out(v, spk, Some((0, idl)), label, None);
            } else {
                d.payout(crate::bilateral::PAY_MIN, &p.change_to, "a filler");
            }
        } else if let Some((v, spk, label)) = under.pop_front() {
            d.out(v, spk, Some((0, idl)), label, None);
        } else {
            d.payout(crate::bilateral::PAY_MIN, &p.change_to, "a filler");
        }
    }
    while let Some((v, spk, label)) = under.pop_front() {
        d.out(v, spk, Some((0, idl)), label, None);
    }
    d.fund(p.funds, &p.change_to);
    d.finish()
}

/// `KpfBiStateBehind.state` (one leg) or `KpfBiStateLegsBehind.state` (several): the statement `st` on the position
/// (input 0), its note's side `ns` and what it asks; its stater signs. Output 0 the statement, 1 the copy. Nothing is
/// checked here.
#[allow(clippy::too_many_arguments)]
pub fn state_behind(lib: &[u8; 32], position: &OLive<Either>, script: &LibScript, st: &Statement, said: &[u8], ns: i64, asked: i64, p: Payer) -> Result<OBuilt> {
    let a = &position.s;
    let mut d = ODraft::new(p.rate, FeeMode::Relay);
    let id = slot_in(&mut d, lib, position, &a.hash(), 1, 0, "position", 0)?;
    let mut args = head(0);
    let form = [a.x.terms(), a.x.legs_root().to_vec()].concat();
    args.extend([bv(a.fixed().to_vec()), bv(a.moving()), iv(st.kind), iv(st.t0), bv(said.to_vec()), bv(st.outs.bytes()), bv(st.stater_key.to_vec()), bv(form), iv(ns), iv(asked), Arg::Sig(st.stater_key)]);
    let (_, lid) = copy_in(&mut d, lib, script, a.named("KpfBiStateBehind"), "state", args)?;
    d.lock(st.t0 as u64);
    d.out(position.value + st.bond as u64, hash_spk(lib, &st.hash()), Some((0, id)), "statement", None);
    keep_out(&mut d, script, 1, lid)?;
    d.fund(p.funds, &p.change_to);
    d.finish()
}

/// A close (kind 4) by `side`, or a liquidation (kind 3) on it, at the price `a` of `t0`, every leg's (they are of one
/// market: the model's `ends_by`).
#[allow(clippy::too_many_arguments)]
pub fn end_behind(lib: &[u8; 32], position: &OLive<Either>, script: &LibScript, kind: i64, side: i64, a: i64, t0: i64, p: Payer) -> Result<(OBuilt, Statement, PosWithdraw, EitherEnd)> {
    let (st, tk, e) = position.s.ends_by(kind, side, &vec![a; position.s.x.legs.len()], t0, position.value as i64)?;
    Ok((state_behind(lib, position, script, &st, &tk.said(), e.note.side, e.note.asked, p)?, st, tk, e))
}

fn point_of(obj: &OLive<Pointed>, on: &Either, tk: &PosWithdraw) -> Result<()> {
    let c = &obj.s.st;
    if c.arg != tk.arg() || on.hash() != c.position {
        return invalid("the statement is not the one given, or the position not the one it binds (its stater's time written)");
    }
    Ok(())
}

/// `KpfBiAnswerCloseBehind.answer`: the point 0 of a disputed end on `on` (the position as the statement binds it). The
/// verdict is the model's (`Either::end_right`); with `force` the one given.
#[allow(clippy::too_many_arguments)]
pub fn answer_close_behind(lib: &[u8; 32], obj: &OLive<Pointed>, on: &Either, tk: &PosWithdraw, script: &LibScript, rkey: [u8; 32], p: Payer, force: Option<bool>) -> Result<(OBuilt, bool)> {
    point_of(obj, on, tk)?;
    let q = &obj.s;
    let c = &q.st;
    let right = force.unwrap_or_else(|| on.end_right(c.kind, tk, &c.stater_key, &c.outs, c.held));
    if force.is_none() && q.point != 0 && right {
        return invalid("a point other than the one disputed is answered only where it is wrong");
    }
    let mut d = ODraft::new(p.rate, FeeMode::Relay);
    let id = slot_in(&mut d, lib, obj, &q.hash(), 1, 0, "disputed statement", 0)?;
    let mut args = head(0);
    args.extend([bv(on.x.terms()), bv(on.x.legs_root().to_vec()), bv(on.moving()), iv(c.kind)]);
    args.extend(point_args(q, tk.said(), 0, rkey, right));
    let (_, lid) = copy_in(&mut d, lib, script, on.named("KpfBiAnswerCloseBehind"), "answer", args)?;
    point_ends(&mut d, lib, obj, script, id, lid, right, rkey, None, p)?;
    Ok((d.finish()?, right))
}

/// `KpfBiAnswerPriceBehind.answer` (one leg) or `KpfBiAnswerPriceLegsBehind.answer` (several): the point 2i (the price
/// of row i, its leg's) of a disputed end on `on`, answered by a citation (input 2).
#[allow(clippy::too_many_arguments)]
pub fn answer_price_behind(lib: &[u8; 32], obj: &OLive<Pointed>, on: &Either, tk: &PosWithdraw, script: &LibScript, cite: (&LibScript, &crate::thin_build::Cited), rkey: [u8; 32], p: Payer, force: Option<bool>) -> Result<(OBuilt, bool)> {
    point_of(obj, on, tk)?;
    let q = &obj.s;
    let c = &q.st;
    let i = (q.point / 2) as usize;
    if q.point % 2 != 0 || i == 0 || i > tk.rows.len() || tk.rows.len() != on.x.legs.len() {
        return invalid("the price of row i, a row a leg, is the point 2i");
    }
    let (l, nt) = (&on.x.legs[i - 1], &cite.1.note);
    let prev = on.x.chain_before(i - 1);
    if nt.committee != l.committee || nt.market != l.market || nt.t0 != c.t0 {
        return invalid("the citation is not of the leg's committee and market and the statement's time");
    }
    let right = force.unwrap_or_else(|| crate::thin::price_right(l, &tk.rows[i - 1], nt.price, on.x.t.g_bps));
    let mut d = ODraft::new(p.rate, FeeMode::Relay);
    let id = slot_in(&mut d, lib, obj, &q.hash(), 1, 0, "disputed statement", 0)?;
    let who: Vec<u8> = [0i64, 2, 2].iter().flat_map(|w| sm8(*w)).collect();
    let mut args = vec![bv(who), bv(sm8(0).to_vec()), iv(pinned::kit().object_len() as i64), bv(on.x.terms()), bv(on.x.legs_root().to_vec()), bv(on.moving()), iv(c.kind)];
    args.extend(point_args(q, tk.said(), q.point, rkey, right));
    args.extend([bv(prev.to_vec()), bv(on.x.leg_bytes_at(i - 1))]);
    let (_, lid) = copy_in(&mut d, lib, script, price_twin_of(on, i - 1), "answer", args)?;
    let (cat, _) = crate::thin_build::cite_in(&mut d, lib, cite.0, cite.1)?;
    point_ends(&mut d, lib, obj, script, id, lid, right, rkey, Some((cite.0, cat)), p)?;
    Ok((d.finish()?, right))
}

/// The script that answers the price of leg `i` of `on`: the twin of a leg with a holding fee, else the form's.
pub fn price_twin_of(on: &Either, i: usize) -> &'static str {
    if on.x.fee_of(i).is_some() {
        "KpfBiAnswerPriceHoldingFeeBehind"
    } else {
        on.named("KpfBiAnswerPriceBehind")
    }
}

/// `KpfBiAnswerRowHoldingFee.answer` of the point `at` (the row of leg i, a leg with a holding fee) of a disputed end on
/// `on` (the position as the statement binds it): the built twin, which takes the position's hash, so it serves this
/// form. The verdict is the model's (`fee_row_judged` at the statement's time); with `force` the one given.
#[allow(clippy::too_many_arguments)]
pub fn answer_row_fee_behind(lib: &[u8; 32], obj: &OLive<Pointed>, on: &Either, tk: &PosWithdraw, at: i64, script: &LibScript, rkey: [u8; 32], p: Payer, force: Option<bool>) -> Result<(OBuilt, bool)> {
    point_of(obj, on, tk)?;
    let q = &obj.s;
    let c = &q.st;
    let i = ((at + 1) / 2) as usize;
    if at < 1 || at % 2 != 1 || i > on.x.legs.len() || i > tk.rows.len() {
        return invalid("a row is the point 2i - 1, of a leg and a row of the trace");
    }
    let (l, f) = (on.x.legs[i - 1], on.x.fee_of(i - 1).ok_or_else(|| Error::Invalid("the leg carries no holding fee: KpfStmtAnswerRow answers its row".into()))?);
    let prev = on.x.chain_before(i - 1);
    let before = if i == 1 { crate::thin::Row::ZERO } else { tk.rows[i - 2] };
    let leave = (tk.skip == i as i64).then(|| tk.leave.unwrap_or((crate::reserve::Head::EMPTY, 0)));
    let right = match (force, crate::bilateral::fee_row_judged(&prev, &l, &f, &before, &tk.rows[i - 1], leave, c.t0)) {
        (Some(v), _) => v,
        (None, Some(v)) => v,
        (None, None) => return invalid("the chain and the leg do not open the row's chain"),
    };
    if force.is_none() && at != q.point && right {
        return invalid("a point other than the one disputed is answered only where it is wrong");
    }
    let mut d = ODraft::new(p.rate, FeeMode::Relay);
    let id = slot_in(&mut d, lib, obj, &q.hash(), 1, 0, "disputed statement", 0)?;
    let mut args = vec![bv(vec![0; 24]), bv(sm8(0).to_vec()), iv(pinned::kit().object_len() as i64), bv(c.position.to_vec()), iv(c.kind)];
    args.extend(point_args(q, tk.said(), at, rkey, right));
    args.extend([bv(prev.to_vec()), bv(fee_leg_bytes(&l, Some(&f)))]);
    let (_, lid) = copy_in(&mut d, lib, script, "KpfBiAnswerRowHoldingFee", "answer", args)?;
    point_ends(&mut d, lib, obj, script, id, lid, right, rkey, None, p)?;
    Ok((d.finish()?, right))
}

/// `KpfResApplyLeftBilateral.apply` (no leg or one) or `KpfResApplyLeftManyBilateral.apply` (two to six) of the note
/// `note` (input 2) to the reserve (input 0), its legs shown. Output 0 the reserve, 1 the copy, then the payee's note,
/// then the claim; a payment to a key is the last output.
pub fn apply_behind(lib: &[u8; 32], reserve: &OLive<Reserve>, note: &OLive<EitherNote>, legs: &[XLeg], script: &LibScript, p: Payer) -> Result<(OBuilt, Applied)> {
    let a = apply(&reserve.s, &note.s, legs, note.value as i64)?;
    Ok((apply_behind_as(lib, reserve, note, legs, &a, script, p)?, a))
}

/// The payer of a note of `n` legs.
pub fn payer_of(n: usize) -> &'static str {
    if n >= 2 {
        "KpfResApplyLeftManyBilateral"
    } else {
        "KpfResApplyLeftBilateral"
    }
}

/// The payer of a note of legs with the fees `fees` (one a leg, or none): the fee's twin where a leg carries one.
pub fn payer_of_fees(n: usize, fees: &[Option<HoldingFee>]) -> &'static str {
    if fees.iter().any(|f| f.is_some()) {
        "KpfResApplyLeftFeeBilateral"
    } else {
        payer_of(n)
    }
}

/// `apply_behind` of a note whose legs carry holding fees (`fees`, one a leg, or none).
pub fn apply_behind_fees(lib: &[u8; 32], reserve: &OLive<Reserve>, note: &OLive<EitherNote>, legs: &[XLeg], fees: &[Option<HoldingFee>], script: &LibScript, p: Payer) -> Result<(OBuilt, Applied)> {
    let a = apply_fees(&reserve.s, &note.s, legs, fees, note.value as i64)?;
    Ok((apply_behind_fees_as(lib, reserve, note, legs, fees, &a, script, p)?, a))
}

/// The same with what is written as given (a test's forgeries).
pub fn apply_behind_as(lib: &[u8; 32], reserve: &OLive<Reserve>, note: &OLive<EitherNote>, legs: &[XLeg], a: &Applied, script: &LibScript, p: Payer) -> Result<OBuilt> {
    apply_behind_fees_as(lib, reserve, note, legs, &[], a, script, p)
}

/// `apply_behind_as` of legs with their fees: `KpfResApplyLeftFeeBilateral` (its mask of 129-byte legs) where a leg
/// carries one.
#[allow(clippy::too_many_arguments)]
pub fn apply_behind_fees_as(lib: &[u8; 32], reserve: &OLive<Reserve>, note: &OLive<EitherNote>, legs: &[XLeg], fees: &[Option<HoldingFee>], a: &Applied, script: &LibScript, p: Payer) -> Result<OBuilt> {
    let s = &reserve.s;
    let n = &note.s;
    let mut d = ODraft::new(p.rate, FeeMode::Relay);
    let id = slot_in(&mut d, lib, reserve, &s.hash(), 1, 0, "reserve", 0)?;
    let who: Vec<u8> = [0i64, 2, 2].iter().flat_map(|w| sm8(*w)).collect();
    let mut args = vec![bv(who), bv(sm8(0).to_vec()), iv(pinned::kit().object_len() as i64), bv(s.terms()), bv(s.rows_bytes()), bv(s.books_head()), bv(s.moving()), bv(legs_bytes(legs, fees))];
    let name = payer_of_fees(legs.len(), fees);
    if name == "KpfResApplyLeftFeeBilateral" {
        args.push(iv(fee_mask_of(fees)));
    }
    args.extend([iv(a.row.unwrap_or(0) as i64), iv(n.side), bv(n.payee.to_vec()), bv(n.key.to_vec()), iv(n.asked)]);
    let (_, lid) = copy_in(&mut d, lib, script, name, "apply", args)?;
    slot_in(&mut d, lib, note, &n.hash(), 1, 1, "note", 0)?;
    let value = (reserve.value as i64).checked_add(a.came).and_then(|v| v.checked_sub(a.paid)).filter(|v| *v >= 0).ok_or_else(|| Error::Invalid("what the reserve would hold is beyond what is counted".into()))?;
    d.out(value as u64, hash_spk(lib, &a.reserve.hash()), Some((0, id)), "reserve", None);
    keep_out(&mut d, script, 1, lid)?;
    if let Some((pn, pv)) = &a.payee_note {
        d.out(*pv as u64, hash_spk(lib, &pn.hash()), Some((0, id)), "the payee's note", None);
    }
    if let Some((c, cv)) = &a.claim {
        d.out(*cv as u64, hash_spk(lib, &c.hash()), Some((0, id)), "a claim", None);
    }
    d.fund(p.funds, &p.change_to);
    if a.to_key > 0 {
        d.last(a.to_key, &n.key, "what the reserve pays", &p.change_to);
    }
    d.finish()
}

/// `KpfResWithdrawBilateral.withdraw`: the owner takes `amount` of its reserve (input 0), which owes nothing and keeps
/// what `either::kept` says; output 0 the reserve, 1 the copy; the amount to the owner is the last output.
pub fn withdraw_behind(lib: &[u8; 32], reserve: &OLive<Reserve>, script: &LibScript, amount: i64, p: Payer) -> Result<(OBuilt, Reserve)> {
    let next = withdrawn(&reserve.s, amount)?;
    Ok((withdraw_behind_as(lib, reserve, script, amount, &next, p)?, next))
}

/// The same, what is written as given (a test's forgeries).
pub fn withdraw_behind_as(lib: &[u8; 32], reserve: &OLive<Reserve>, script: &LibScript, amount: i64, next: &Reserve, p: Payer) -> Result<OBuilt> {
    let s = &reserve.s;
    let mut d = ODraft::new(p.rate, FeeMode::Relay);
    let id = slot_in(&mut d, lib, reserve, &s.hash(), 1, 0, "reserve", 0)?;
    let mut args = head(0);
    args.extend([bv(s.terms()), bv(s.rows_bytes()), bv(s.books_head()), bv(s.moving()), iv(amount), Arg::Sig(s.owner)]);
    let (_, lid) = copy_in(&mut d, lib, script, "KpfResWithdrawBilateral", "withdraw", args)?;
    d.out(reserve.value.saturating_sub(amount as u64), hash_spk(lib, &next.hash()), Some((0, id)), "reserve", None);
    keep_out(&mut d, script, 1, lid)?;
    d.fund(p.funds, &p.change_to);
    d.last(amount, &s.owner, "the owner's withdrawal", &p.change_to);
    d.finish()
}

/// The id of the registry an object is under (for a test's forgeries).
pub fn id_of<T>(o: &OLive<T>) -> Result<Hash> {
    o.id.ok_or_else(|| Error::Invalid("the object carries no covenant id".into()))
}

/// `KpfBiDepositBehind.deposit`: `delta` added to the margin of `side`, a side in the position (input 0); the input
/// shown to have landed at or after its cooldown is the position's or a funding input's. Output 0 the position, 1 the
/// copy.
pub fn deposit_behind(lib: &[u8; 32], position: &OLive<Either>, script: &LibScript, side: i64, delta: i64, p: Payer) -> Result<(OBuilt, Either)> {
    let a = &position.s;
    let f = crate::bilateral_build::landed_at_or_after(a.x.cooldown, position.daa, p.funds, 2)?;
    let f_landed = if f == 0 { position.daa } else { p.funds[f as usize - 2].daa };
    let next = a.deposited(side, delta, position.daa as i64, f_landed as i64)?;
    Ok((deposit_behind_as(lib, position, script, side, delta, &next, p)?, next))
}

/// The same, what is written as given (a test's forgeries).
pub fn deposit_behind_as(lib: &[u8; 32], position: &OLive<Either>, script: &LibScript, side: i64, delta: i64, next: &Either, p: Payer) -> Result<OBuilt> {
    let a = &position.s;
    let f = crate::bilateral_build::landed_at_or_after(a.x.cooldown, position.daa, p.funds, 2)?;
    let mut d = ODraft::new(p.rate, FeeMode::Relay);
    let id = slot_in(&mut d, lib, position, &a.hash(), 1, 0, "position", 0)?;
    let mut args = head(0);
    args.extend([bv(a.fixed().to_vec()), bv(a.moving()), iv(side), iv(delta), iv(f)]);
    let (_, lid) = copy_in(&mut d, lib, script, "KpfBiDepositBehind", "deposit", args)?;
    d.out(position.value + delta as u64, hash_spk(lib, &next.hash()), Some((0, id)), "position", None);
    keep_out(&mut d, script, 1, lid)?;
    d.fund(p.funds, &p.change_to);
    d.finish()
}

/// `KpfBiCloseBothBehind.close`: A and B sign; the position (input 0) ends, its note (output 0: of the side `ns`, behind,
/// asking `asked`, holding `note_value`) and the copy (output 1), then `to_a` to A and `to_b` to B. The note and the two
/// parts are all the position holds, so that nothing of it goes to the payer.
#[allow(clippy::too_many_arguments)]
pub fn close_both_behind(lib: &[u8; 32], position: &OLive<Either>, script: &LibScript, ns: i64, asked: i64, note_value: i64, to_a: i64, to_b: i64, p: Payer) -> Result<(OBuilt, EitherNote)> {
    let a = &position.s;
    let note = a.closed_both(ns, asked)?;
    if note_value < a.both_least(ns) {
        return invalid("the note holds a note's least, and a side's least more where it pays into the other side's reserve");
    }
    let parts = [note_value, to_a, to_b];
    if parts.iter().any(|v| *v < 0) || parts.iter().sum::<i64>() != position.value as i64 {
        return invalid("the note and the two parts are all the position holds, none below nothing");
    }
    let mut d = ODraft::new(p.rate, FeeMode::Relay);
    let id = slot_in(&mut d, lib, position, &a.hash(), 1, 0, "position", 0)?;
    let mut args = head(0);
    let form = [a.x.terms(), a.x.legs_root().to_vec()].concat();
    args.extend([bv(a.fixed().to_vec()), bv(a.moving()), bv(form), iv(ns), iv(asked), Arg::Sig(a.x.a_key), Arg::Sig(a.x.b_key)]);
    let (_, lid) = copy_in(&mut d, lib, script, a.named("KpfBiCloseBothBehind"), "close", args)?;
    d.out(note_value as u64, hash_spk(lib, &note.hash()), Some((0, id)), "note", None);
    keep_out(&mut d, script, 1, lid)?;
    d.fund(p.funds, &p.change_to);
    if to_a > 0 {
        d.payout(to_a, &a.x.a_key, "side a");
    }
    if to_b > 0 {
        d.payout(to_b, &a.x.b_key, "side b");
    }
    Ok((d.finish()?, note))
}

// ---------------------------------------------------------------- several legs: a merge and a net

/// The signature `by` asks of a side, or 65 bytes of nothing where it does not sign.
fn sig_or_none(signs: bool, key: [u8; 32]) -> Arg {
    if signs {
        Arg::Sig(key)
    } else {
        bv(vec![0u8; 65])
    }
}

/// `KpfBiMergeBehind.merge`: the positions `p1` (input 0) and `p2` (input 2) made one (`Either::merged`), signed as `by`
/// says; the input shown landed is a funding input at or after every time (the last funding input). Output 0 the one
/// position, 1 the copy; the leasts paid back are the last outputs (A's last).
pub fn merge_behind(lib: &[u8; 32], p1: &OLive<Either>, p2: &OLive<Either>, script: &LibScript, by: By, p: Payer) -> Result<(OBuilt, Either)> {
    let f_landed = p.funds.iter().map(|f| f.daa as i64).max().unwrap_or(0);
    let (one, back) = Either::merged(&p1.s, p1.value as i64, p1.daa as i64, &p2.s, p2.value as i64, p2.daa as i64, f_landed, by)?;
    let f = p.funds.iter().enumerate().max_by_key(|(_, c)| c.daa).map(|(i, _)| i as i64 + 3).unwrap_or(0);
    let (a, b) = (&p1.s, &p2.s);
    let mut d = ODraft::new(p.rate, FeeMode::Relay);
    let id = slot_in(&mut d, lib, p1, &a.hash(), 1, 0, "first position", 0)?;
    let who: Vec<u8> = [0i64, 2, 2].iter().flat_map(|w| sm8(*w)).collect();
    let last = a.x.legs.last().ok_or_else(|| Error::Invalid("a position has a leg".into()))?;
    let prev = chain_of(&a.x.legs[..a.x.legs.len() - 1]);
    let args = vec![bv(who), bv(sm8(0).to_vec()), iv(pinned::kit().object_len() as i64), bv(a.x.terms()), bv(leg_bytes(last)), bv(prev.to_vec()), bv(a.moving()), bv(b.x.legs.iter().flat_map(leg_bytes).collect()), bv(b.moving()), iv(f), sig_or_none(by.a_signs(), a.x.a_key), sig_or_none(by.b_signs(), a.x.b_key)];
    let (_, lid) = copy_in(&mut d, lib, script, "KpfBiMergeBehind", "merge", args)?;
    slot_in(&mut d, lib, p2, &b.hash(), 1, 2, "second position", 0)?;
    let paid: i64 = back.iter().map(|(_, v)| *v).sum();
    d.out(p1.value + p2.value - paid as u64, hash_spk(lib, &one.hash()), Some((0, id)), "position", None);
    keep_out(&mut d, script, 1, lid)?;
    d.fund(p.funds, &p.change_to);
    match back.as_slice() {
        [] => {}
        [(k, v)] => {
            d.last(*v, k, "a side behind's least back", &p.change_to);
        }
        [(ka, va), (kb, vb)] => {
            d.pad(0, &p.change_to);
            d.payout(*vb, kb, "side b's least back");
            d.payout(*va, ka, "side a's least back");
        }
        _ => return invalid("two sides at the most"),
    }
    Ok((d.finish()?, one))
}

/// `KpfBiMergeHoldingFeeBehind.merge`: `merge_behind` of two positions of which one carries the count's flag of a
/// holding fee (`Either::merged_fee`), both keys signing; the first shown by its last leg (111 or 129 bytes), the second
/// by its legs and their mask.
pub fn merge_behind_fee(lib: &[u8; 32], p1: &OLive<Either>, p2: &OLive<Either>, script: &LibScript, p: Payer) -> Result<(OBuilt, Either)> {
    let f_landed = p.funds.iter().map(|f| f.daa as i64).max().unwrap_or(0);
    let (one, back) = Either::merged_fee(&p1.s, p1.value as i64, p1.daa as i64, &p2.s, p2.value as i64, p2.daa as i64, f_landed)?;
    let f = p.funds.iter().enumerate().max_by_key(|(_, c)| c.daa).map(|(i, _)| i as i64 + 3).unwrap_or(0);
    let (a, b) = (&p1.s, &p2.s);
    let mut d = ODraft::new(p.rate, FeeMode::Relay);
    let id = slot_in(&mut d, lib, p1, &a.hash(), 1, 0, "first position", 0)?;
    let who: Vec<u8> = [0i64, 2, 2].iter().flat_map(|w| sm8(*w)).collect();
    let k = a.x.legs.len();
    let args = vec![bv(who), bv(sm8(0).to_vec()), iv(pinned::kit().object_len() as i64), bv(a.x.terms()), bv(a.x.leg_bytes_at(k - 1)), bv(a.x.chain_before(k - 1).to_vec()), bv(a.moving()), bv(legs_bytes(&b.x.legs, &b.fees())), iv(fee_mask_of(&b.fees())), bv(b.moving()), iv(f), Arg::Sig(a.x.a_key), Arg::Sig(a.x.b_key)];
    let (_, lid) = copy_in(&mut d, lib, script, "KpfBiMergeHoldingFeeBehind", "merge", args)?;
    slot_in(&mut d, lib, p2, &b.hash(), 1, 2, "second position", 0)?;
    let paid: i64 = back.iter().map(|(_, v)| *v).sum();
    d.out(p1.value + p2.value - paid as u64, hash_spk(lib, &one.hash()), Some((0, id)), "position", None);
    keep_out(&mut d, script, 1, lid)?;
    d.fund(p.funds, &p.change_to);
    match back.as_slice() {
        [] => {}
        [(k, v)] => {
            d.last(*v, k, "a side behind's least back", &p.change_to);
        }
        [(ka, va), (kb, vb)] => {
            d.pad(0, &p.change_to);
            d.payout(*vb, kb, "side b's least back");
            d.payout(*va, ka, "side a's least back");
        }
        _ => return invalid("two sides at the most"),
    }
    Ok((d.finish()?, one))
}

/// `KpfBiNetHoldingFeeBehind.net`: `net_behind` of a position under the count's flag (`Either::netted_fee`), `t` the time
/// the cancelled units' balance is paid to (0 where none is read). Output 0 the position after, 1 the copy, 2 the note.
#[allow(clippy::too_many_arguments)]
pub fn net_behind_fee(lib: &[u8; 32], pos: &OLive<Either>, script: &LibScript, ia: usize, ib: usize, t: i64, by: By, p: Payer) -> Result<(OBuilt, Either, EitherNote, i64)> {
    let f_landed = p.funds.iter().map(|f| f.daa as i64).max().unwrap_or(0);
    let (after, note, least, moved) = pos.s.netted_fee(pos.value as i64, ia, ib, t, pos.daa as i64, f_landed, by)?;
    let f = p.funds.iter().enumerate().max_by_key(|(_, c)| c.daa).map(|(i, _)| i as i64 + 2).unwrap_or(0);
    let a = &pos.s;
    let mut d = ODraft::new(p.rate, FeeMode::Relay);
    let id = slot_in(&mut d, lib, pos, &a.hash(), 1, 0, "position", 0)?;
    let mut args = head(0);
    args.extend([bv(a.x.terms()), bv(legs_bytes(&a.x.legs, &a.fees())), iv(fee_mask_of(&a.fees())), bv(a.moving()), iv(ia as i64), iv(ib as i64), iv(t), iv(f), sig_or_none(by.a_signs(), a.x.a_key), sig_or_none(by.b_signs(), a.x.b_key)]);
    let (_, lid) = copy_in(&mut d, lib, script, "KpfBiNetHoldingFeeBehind", "net", args)?;
    d.out(pos.value - moved as u64, hash_spk(lib, &after.hash()), Some((0, id)), "position", None);
    keep_out(&mut d, script, 1, lid)?;
    d.out(least as u64, hash_spk(lib, &note.hash()), Some((0, id)), "note", None);
    d.fund(p.funds, &p.change_to);
    Ok((d.finish()?, after, note, least))
}

/// `KpfBiNetBehind.net`: the legs at `ia < ib` of the position (input 0) set off (`Either::netted`), signed as `by` says;
/// the input shown landed is the last funding input. Output 0 the position after, 1 the copy, 2 the note.
#[allow(clippy::too_many_arguments)]
pub fn net_behind(lib: &[u8; 32], pos: &OLive<Either>, script: &LibScript, ia: usize, ib: usize, by: By, p: Payer) -> Result<(OBuilt, Either, EitherNote, i64)> {
    let f_landed = p.funds.iter().map(|f| f.daa as i64).max().unwrap_or(0);
    let (after, note, least, moved) = pos.s.netted(pos.value as i64, ia, ib, pos.daa as i64, f_landed, by)?;
    let f = p.funds.iter().enumerate().max_by_key(|(_, c)| c.daa).map(|(i, _)| i as i64 + 2).unwrap_or(0);
    let a = &pos.s;
    let mut d = ODraft::new(p.rate, FeeMode::Relay);
    let id = slot_in(&mut d, lib, pos, &a.hash(), 1, 0, "position", 0)?;
    let mut args = head(0);
    args.extend([bv(a.x.terms()), bv(a.x.legs.iter().flat_map(leg_bytes).collect()), bv(a.moving()), iv(ia as i64), iv(ib as i64), iv(f), sig_or_none(by.a_signs(), a.x.a_key), sig_or_none(by.b_signs(), a.x.b_key)]);
    let (_, lid) = copy_in(&mut d, lib, script, "KpfBiNetBehind", "net", args)?;
    d.out(pos.value - moved as u64, hash_spk(lib, &after.hash()), Some((0, id)), "position", None);
    keep_out(&mut d, script, 1, lid)?;
    d.out(least as u64, hash_spk(lib, &note.hash()), Some((0, id)), "note", None);
    d.fund(p.funds, &p.change_to);
    Ok((d.finish()?, after, note, least))
}
