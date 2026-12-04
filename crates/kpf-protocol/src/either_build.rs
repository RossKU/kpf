//! The builders of a reserve on either side, the first piece (docs/DESIGN-RESERVE-EITHER-SIDE.md, section 9): a library
//! of the bilateral family with the nine (two copies of `KpfResTakeLeg`), a reserve opened in a bilateral registry, an
//! order of tag 32 placed and cancelled, a match with a take a side behind, a close or a liquidation stated and its
//! end answered, a price answered, and a note of kind 33 applied. Each builds one transaction for the engine; nothing
//! here sends one. A statement's application, its dispute and its rows' answers are the built ones
//! (`bilateral_build::bilateral_apply`, `bilateral_point`, `bilateral_answer_row`).

use kaspa_consensus_core::tx::Transaction;
use kaspa_consensus_core::Hash;
use silverscript_abi::ArtifactValue;

use crate::bilateral::{BilateralTerms, PosWithdraw, Pointed, Statement};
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

/// The same with the terms' bytes and what is written as given (a test's forgeries): nothing is checked here.
#[allow(clippy::too_many_arguments)]
pub fn match_behind_as(lib: &[u8; 32], tpl: &[u8], long: &OLive<EitherOrder>, short: &OLive<EitherOrder>, a: Option<&Behind>, b: Option<&Behind>, script: &LibScript, n: i64, x: i64, m: &EitherMatched, ra: Option<&Reserve>, rb: Option<&Reserve>, p: Payer) -> Result<OBuilt> {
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
    let (at, lid) = copy_in(&mut d, lib, script, "KpfOrderMatchBehind", "match", args)?;
    debug_assert_eq!(at, 2);
    let mut copies = vec![(2usize, script.clone(), lid)];
    for (side, r, jo, order) in [(1i64, a, 0i64, &long.s), (2, b, 1, &short.s)] {
        let Some(r) = r else { continue };
        let k = 1 + 2 * copies.len();
        slot_in(&mut d, lib, r.reserve, &r.reserve.s.hash(), k as i64 + 1, 0, "reserve", 0)?;
        let who: Vec<u8> = [k as i64; 3].iter().flat_map(|w| sm8(*w)).collect();
        let mut targs = vec![bv(who), bv(sm8(0).to_vec()), iv(pinned::kit().object_len() as i64), bv(tpl.to_vec()), bv(r.reserve.s.rows_bytes()), bv(r.reserve.s.books_head()), bv(r.reserve.s.moving()), bv(r.seed.to_vec()), bv(m.position.moving())];
        targs.extend([iv(side), iv(r.row as i64), iv(jo), bv(order.numbers()), iv(n), iv(x)]);
        let (t, tlid) = copy_in(&mut d, lib, r.take, "KpfResTakeLeg", "take", targs)?;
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

/// `KpfBiStateBehind.state`: the statement `st` on the position (input 0), its note's side `ns` and what it asks; its
/// stater signs. Output 0 the statement, 1 the copy. Nothing is checked here.
#[allow(clippy::too_many_arguments)]
pub fn state_behind(lib: &[u8; 32], position: &OLive<Either>, script: &LibScript, st: &Statement, said: &[u8], ns: i64, asked: i64, p: Payer) -> Result<OBuilt> {
    let a = &position.s;
    let mut d = ODraft::new(p.rate, FeeMode::Relay);
    let id = slot_in(&mut d, lib, position, &a.hash(), 1, 0, "position", 0)?;
    let mut args = head(0);
    let form = [a.x.terms(), a.x.legs_root().to_vec()].concat();
    args.extend([bv(a.x.fixed_hash().to_vec()), bv(a.moving()), iv(st.kind), iv(st.t0), bv(said.to_vec()), bv(st.outs.bytes()), bv(st.stater_key.to_vec()), bv(form), iv(ns), iv(asked), Arg::Sig(st.stater_key)]);
    let (_, lid) = copy_in(&mut d, lib, script, "KpfBiStateBehind", "state", args)?;
    d.lock(st.t0 as u64);
    d.out(position.value + st.bond as u64, hash_spk(lib, &st.hash()), Some((0, id)), "statement", None);
    keep_out(&mut d, script, 1, lid)?;
    d.fund(p.funds, &p.change_to);
    d.finish()
}

/// A close (kind 4) by `side`, or a liquidation (kind 3) on it, at the price `a` of `t0` (the model's `ends_by`).
#[allow(clippy::too_many_arguments)]
pub fn end_behind(lib: &[u8; 32], position: &OLive<Either>, script: &LibScript, kind: i64, side: i64, a: i64, t0: i64, p: Payer) -> Result<(OBuilt, Statement, PosWithdraw, EitherEnd)> {
    let (st, tk, e) = position.s.ends_by(kind, side, &[a], t0, position.value as i64)?;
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
    let (_, lid) = copy_in(&mut d, lib, script, "KpfBiAnswerCloseBehind", "answer", args)?;
    point_ends(&mut d, lib, obj, script, id, lid, right, rkey, None, p)?;
    Ok((d.finish()?, right))
}

/// `KpfBiAnswerPriceBehind.answer`: the point 2 (the one leg's price) of a disputed end on `on`, answered by a citation
/// (input 2).
#[allow(clippy::too_many_arguments)]
pub fn answer_price_behind(lib: &[u8; 32], obj: &OLive<Pointed>, on: &Either, tk: &PosWithdraw, script: &LibScript, cite: (&LibScript, &crate::thin_build::Cited), rkey: [u8; 32], p: Payer, force: Option<bool>) -> Result<(OBuilt, bool)> {
    point_of(obj, on, tk)?;
    let q = &obj.s;
    let c = &q.st;
    if q.point != 2 || tk.rows.len() != 1 {
        return invalid("the price of the one leg is the point 2");
    }
    let (l, nt) = (&on.x.legs[0], &cite.1.note);
    if nt.committee != l.committee || nt.market != l.market || nt.t0 != c.t0 {
        return invalid("the citation is not of the leg's committee and market and the statement's time");
    }
    let right = force.unwrap_or_else(|| crate::thin::price_right(l, &tk.rows[0], nt.price, on.x.t.g_bps));
    let mut d = ODraft::new(p.rate, FeeMode::Relay);
    let id = slot_in(&mut d, lib, obj, &q.hash(), 1, 0, "disputed statement", 0)?;
    let who: Vec<u8> = [0i64, 2, 2].iter().flat_map(|w| sm8(*w)).collect();
    let mut args = vec![bv(who), bv(sm8(0).to_vec()), iv(pinned::kit().object_len() as i64), bv(on.x.terms()), bv(on.x.legs_root().to_vec()), bv(on.moving()), iv(c.kind)];
    args.extend(point_args(q, tk.said(), 2, rkey, right));
    args.extend([bv([0u8; 32].to_vec()), bv(leg_bytes(l))]);
    let (_, lid) = copy_in(&mut d, lib, script, "KpfBiAnswerPriceBehind", "answer", args)?;
    let (cat, _) = crate::thin_build::cite_in(&mut d, lib, cite.0, cite.1)?;
    point_ends(&mut d, lib, obj, script, id, lid, right, rkey, Some((cite.0, cat)), p)?;
    Ok((d.finish()?, right))
}

/// `KpfResApplyLeftBilateral.apply` of the note `note` (input 2) to the reserve (input 0), the leg shown where the note has
/// one. Output 0 the reserve, 1 the copy, then the payee's note, then the claim; a payment to a key is the last output.
pub fn apply_behind(lib: &[u8; 32], reserve: &OLive<Reserve>, note: &OLive<EitherNote>, leg: Option<&XLeg>, script: &LibScript, p: Payer) -> Result<(OBuilt, Applied)> {
    let a = apply(&reserve.s, &note.s, leg, note.value as i64)?;
    Ok((apply_behind_as(lib, reserve, note, leg, &a, script, p)?, a))
}

/// The same with what is written as given (a test's forgeries).
pub fn apply_behind_as(lib: &[u8; 32], reserve: &OLive<Reserve>, note: &OLive<EitherNote>, leg: Option<&XLeg>, a: &Applied, script: &LibScript, p: Payer) -> Result<OBuilt> {
    let s = &reserve.s;
    let n = &note.s;
    let mut d = ODraft::new(p.rate, FeeMode::Relay);
    let id = slot_in(&mut d, lib, reserve, &s.hash(), 1, 0, "reserve", 0)?;
    let who: Vec<u8> = [0i64, 2, 2].iter().flat_map(|w| sm8(*w)).collect();
    let args = vec![bv(who), bv(sm8(0).to_vec()), iv(pinned::kit().object_len() as i64), bv(s.terms()), bv(s.rows_bytes()), bv(s.books_head()), bv(s.moving()), bv(leg.map(leg_bytes).unwrap_or_default()), iv(a.row.unwrap_or(0) as i64), iv(n.side), bv(n.payee.to_vec()), bv(n.key.to_vec()), iv(n.asked)];
    let (_, lid) = copy_in(&mut d, lib, script, "KpfResApplyLeftBilateral", "apply", args)?;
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

/// `KpfResWithdrawBilateral.withdraw`: the owner takes `amount` of its reserve (input 0), which backs no leg and owes
/// nothing; output 0 the reserve, 1 the copy; the amount to the owner is the last output.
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
    args.extend([bv(a.x.fixed_hash().to_vec()), bv(a.moving()), iv(side), iv(delta), iv(f)]);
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
    args.extend([bv(a.x.fixed_hash().to_vec()), bv(a.moving()), bv(form), iv(ns), iv(asked), Arg::Sig(a.x.a_key), Arg::Sig(a.x.b_key)]);
    let (_, lid) = copy_in(&mut d, lib, script, "KpfBiCloseBothBehind", "close", args)?;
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

/// `KpfResStateBilateral.state`: the owner of a reserve of this form (input 0) states that it withdraws `amount` at the
/// prices `prices` (one a row) of `t0` while its legs are open (`either::withdraw_stated`). Disputed, answered and
/// applied as any withdrawal (`KpfStmtDisputePoint`, `reserve_answer_withdraw`, `KpfStmtApply`). Output 0 the statement,
/// 1 the copy.
pub fn withdraw_stated_behind(lib: &[u8; 32], reserve: &OLive<Reserve>, script: &LibScript, amount: i64, prices: [i64; 4], t0: i64, p: Payer) -> Result<(OBuilt, Statement, crate::reserve::Draw)> {
    let s = &reserve.s;
    let (st, d) = withdraw_stated(s, amount, prices, t0, reserve.value as i64)?;
    let said = s.traced(&d, false).ok_or_else(|| Error::Invalid("the rows at these prices are beyond what is counted".into()))?.said();
    Ok((withdraw_stated_as(lib, reserve, script, &st, &said, p)?, st, d))
}

/// The same, the statement and what it says as given (a test's forgeries).
pub fn withdraw_stated_as(lib: &[u8; 32], reserve: &OLive<Reserve>, script: &LibScript, st: &Statement, said: &[u8], p: Payer) -> Result<OBuilt> {
    let s = &reserve.s;
    let mut d = ODraft::new(p.rate, FeeMode::Relay);
    let id = slot_in(&mut d, lib, reserve, &s.hash(), 1, 0, "reserve", 0)?;
    let mut args = head(0);
    args.extend([bv(s.fixed_hash().to_vec()), bv(s.moving()), iv(st.t0), bv(said.to_vec()), bv(st.outs.bytes()), Arg::Sig(s.owner)]);
    let (_, lid) = copy_in(&mut d, lib, script, "KpfResStateBilateral", "state", args)?;
    d.lock(st.t0 as u64);
    d.out(reserve.value + st.bond as u64, hash_spk(lib, &st.hash()), Some((0, id)), "statement", None);
    keep_out(&mut d, script, 1, lid)?;
    d.fund(p.funds, &p.change_to);
    d.finish()
}

// ---------------------------------------------------------------- a withdrawal voided by what waits for its reserve

/// What a void of a withdrawal stated on a reserve of this form shows beside it: a note of kind 33 of that reserve, or
/// an order of tag 32 of its owner behind it.
pub enum VoidShown<'a> {
    Note(&'a OLive<EitherNote>),
    Order(&'a OLive<EitherOrder>),
}

/// `KpfResVoidWithdrawBilateral.void`: the withdrawal stated on `reserve` (input 0, `stated`; disputed where `point`
/// gives the disputer and the point) ended by what is shown (input 2), as `rkey`. Output 0 the reserve again, 1 the
/// copy, 2 what is shown as it is; at the end the disputer's bond, then the stater's bond (half of it to `rkey` where
/// what is shown landed before the withdrawal's time, the other half kept in the copy).
#[allow(clippy::too_many_arguments)]
pub fn void_withdraw_behind(lib: &[u8; 32], stated: &OLive<Statement>, point: Option<([u8; 32], i64)>, reserve: &Reserve, shown: VoidShown, script: &LibScript, rkey: [u8; 32], p: Payer) -> Result<OBuilt> {
    let st = &stated.s;
    if st.position != reserve.hash() || st.kind != crate::thin::KIND_RESERVE_WITHDRAW {
        return invalid("the statement is not a withdrawal of this reserve");
    }
    let h = point.map(|(d, k)| Pointed { st: *st, disputer: d, point: k }.hash()).unwrap_or_else(|| st.hash());
    let (kind, bytes, sh, sv, sd) = match &shown {
        VoidShown::Note(n) => {
            if n.s.sid != reserve.sid {
                return invalid("the note is of another reserve");
            }
            let b = [p33v(&n.s.root), i9v(n.s.side), p33v(&n.s.payee), p33v(&n.s.key), i9v(n.s.asked)].concat();
            (NOTE_BEHIND, b, n.s.hash(), n.value, n.daa)
        }
        VoidShown::Order(o) => {
            if o.s.owner != reserve.owner || o.s.sid != reserve.sid {
                return invalid("the order is not of the reserve's owner behind it");
            }
            (ORDER_BEHIND_TAG, [p33v(&o.s.tpl), o.s.numbers()].concat(), o.s.hash(), o.value, o.daa)
        }
    };
    let disputed = point.is_some() as i64;
    let lost = (sd as i64) < st.t0;
    let (paid, keep) = if lost { (st.bond / 2, st.bond - st.bond / 2) } else { (st.bond, 0) };
    let mut d = ODraft::new(p.rate, FeeMode::Relay);
    let id = slot_in(&mut d, lib, stated, &h, 1, 0, "withdrawal", 0)?;
    let who: Vec<u8> = [0i64, 2, 2].iter().flat_map(|w| sm8(*w)).collect();
    let (dkey, pt) = point.unwrap_or(([0; 32], 0));
    let args = vec![bv(who), bv(sm8(0).to_vec()), iv(pinned::kit().object_len() as i64), bv(reserve.fixed_hash().to_vec()), bv(reserve.moving()), iv(st.t0), bv(st.arg.to_vec()), bv(crate::committee::blake2b(&st.outs.bytes()).to_vec()), iv(st.bond), iv(st.dispute_period), iv(st.max_delay), iv(st.held), iv(disputed), bv(dkey.to_vec()), iv(pt), iv(kind), bv(bytes), bv(rkey.to_vec())];
    let (_, lid) = copy_in(&mut d, lib, script, "KpfResVoidWithdrawBilateral", "void", args)?;
    match &shown {
        VoidShown::Note(n) => slot_in(&mut d, lib, *n, &sh, 1, 1, "note", 0)?,
        VoidShown::Order(o) => slot_in(&mut d, lib, *o, &sh, 1, 1, "order", 0)?,
    };
    d.out(stated.value - ((1 + disputed) * st.bond) as u64, hash_spk(lib, &reserve.hash()), Some((0, id)), "reserve", None);
    crate::bilateral_build::keep_with(&mut d, script, lid, keep)?;
    d.out(sv, hash_spk(lib, &sh), Some((0, id)), "what was shown", None);
    d.fund(p.funds, &p.change_to);
    let to = if lost { rkey } else { reserve.owner };
    if disputed == 1 {
        d.last(st.bond, &dkey, "the disputer's bond", &p.change_to);
        if paid > 0 {
            d.payout(paid, &to, "the stater's bond");
        }
    } else if paid > 0 {
        d.last(paid, &to, "the stater's bond", &p.change_to);
    }
    d.finish()
}

fn p33v(h: &[u8; 32]) -> Vec<u8> {
    [&[0x20u8][..], h].concat()
}

fn i9v(v: i64) -> Vec<u8> {
    [&[0x08u8][..], &sm8(v)].concat()
}
