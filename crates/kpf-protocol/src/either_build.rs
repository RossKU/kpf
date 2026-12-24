//! The builders of a reserve on either side, the first piece (docs/DESIGN-RESERVE-EITHER-SIDE.md, section 9): a library
//! of the bilateral family with the nine (two copies of `KpfResTakeLeg`), a reserve opened in a bilateral registry, an
//! order of tag 32 placed and cancelled, a match with a take a side behind, a close or a liquidation stated and its
//! end answered, a price answered, and a note of kind 33 applied. Each builds one transaction for the engine; nothing
//! here sends one. A statement's application, its dispute and its rows' answers are the built ones
//! (`bilateral_build::bilateral_apply`, `bilateral_point`, `bilateral_answer_row`).

use kaspa_consensus_core::tx::Transaction;
use kaspa_consensus_core::Hash;
use silverscript_abi::ArtifactValue;

use crate::bilateral::{fee_leg_bytes, BilateralOffer, BilateralTerms, HoldingFee, PosWithdraw, Pointed, Statement};
use crate::bilateral_build::{copy_in, head, keep_out, point_args, point_ends, slot_in};
use crate::cross::XLeg;
use crate::either::*;
use crate::error::{invalid, Error, Result};
use crate::oracle_build::{filled_up, OBuilt, ODraft, OLive};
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

/// `KpfOrderPlace.place`: the owner places `o` through a bilateral anchor. Output 0 the order, 1 the copy, 2 the
/// anchor again. `terms` are the order's terms whole (201 bytes): an order that names a reserve shows
/// them, so that anyone reads at once what it may be matched at (docs/RESEARCH-RESERVE-EXPOSURE.md); another shows
/// their hash, and `terms` are not read. The model's other checks are not asked here: what the script refuses is
/// refused when it is run.
pub fn place_behind(lib: &[u8; 32], anchor: &Anchor, script: &LibScript, o: &EitherOrder, terms: &[u8], p: Payer) -> Result<OBuilt> {
    if !o.behind() {
        return place_behind_shown(lib, anchor, script, o, &o.tpl, p);
    }
    if crate::committee::blake2b(terms) != o.tpl {
        return invalid("an order behind a reserve shows its terms whole at its placement: the terms given are not the order's (its hash is of other terms)");
    }
    place_behind_shown(lib, anchor, script, o, terms, p)
}

/// `place_behind` showing `shown` as the terms (whole, or their hash) whatever the order is: nothing is checked here (a
/// test's forgery: an order behind a reserve placed with its terms' hash alone).
pub fn place_behind_shown(lib: &[u8; 32], anchor: &Anchor, script: &LibScript, o: &EitherOrder, shown: &[u8], p: Payer) -> Result<OBuilt> {
    let mut d = ODraft::new(p.rate, FeeMode::Relay);
    let id = slot_in(&mut d, lib, anchor, &crate::bilateral::anchor_bilateral_hash(), 1, 0, "bilateral anchor", 0)?;
    let mut args = head(0);
    args.extend([bv(shown.to_vec()), bv(o.owner.to_vec()), bv(o.sid.to_vec())]);
    args.extend([o.direction, o.left, o.price, o.margin, o.tip, o.counter_margin, o.margin_cap, o.min_fill, o.expiry, o.fee].map(iv));
    args.push(bv(o.seed.to_vec()));
    args.push(Arg::Sig(o.owner));
    let (_, lid) = copy_in(&mut d, lib, script, "KpfOrderPlace", "place", args)?;
    d.out(o.value() as u64, hash_spk(lib, &o.hash()), Some((0, id)), "order of tag 32", None);
    keep_out(&mut d, script, 1, lid)?;
    d.out(anchor.value, crate::bilateral_build::anchor_bilateral_spk(lib), Some((0, id)), "bilateral anchor", None);
    d.fund(p.funds, &p.change_to);
    d.finish()
}

/// The firm end of an order that names a reserve (review IR10-1): what its cancel and its refund at the expiry run
/// beside. Its reserve, shown and written again as it was; a copy of `KpfResTakeLeg`, as a take of it runs one; and the
/// order's terms whole (201 bytes). The end runs in a copy of its own script (`end`, of `KpfOrderEndFirmBehind`), beside
/// a copy of the match that goes on as it is; that copy, the take's and the reserve each stood `2 x QUIET_DAA` unspent: a
/// jam of what a take spends ends in no cancel and no refund.
#[derive(Clone, Copy, Debug)]
pub struct Firm<'a> {
    pub reserve: &'a OLive<Reserve>,
    pub take: &'a LibScript,
    /// A copy of the end's own script.
    pub end: &'a LibScript,
    pub terms: &'a [u8],
}

/// The match and the take of a side behind (one book a market: one of each, docs/DESIGN-ONE-BOOK.md, 5).
pub const MATCH_BEHIND: (&str, &str) = ("KpfOrderMatchBehind", "KpfResTakeLeg");

/// The cancel of an order of tag 32 by its owner; all it holds to the owner at output 0. An order of a side in the
/// position is cancelled by `KpfOrderCancel.cancel` (`script` a copy of it, `firm` none). An order that names a
/// reserve is firm (reviews IR9-1 and IR10-1): `firm` holds its reserve, a copy of the take and its terms, and
/// `script` is a copy of `KpfOrderMatchBehind`, shown to have stood (`firm_end`).
pub fn cancel_behind(lib: &[u8; 32], order: &OLive<EitherOrder>, firm: Option<&Firm>, script: &LibScript, p: Payer) -> Result<OBuilt> {
    held_firm(order, firm)?;
    cancel_behind_as(lib, order, firm, script, p)
}

/// What `cancel_behind` and `refund_behind` check of an order and its firm end.
fn held_firm(order: &OLive<EitherOrder>, firm: Option<&Firm>) -> Result<()> {
    let o = &order.s;
    match firm {
        Some(f) if o.behind() && f.reserve.s.sid != o.sid => invalid("the reserve shown is not the one the order names"),
        Some(f) if o.behind() && f.reserve.s.owner != o.owner => invalid("the reserve shown is not of the order's owner"),
        Some(f) if o.behind() && crate::committee::blake2b(f.terms) != o.tpl => invalid("the terms shown are not the order's"),
        Some(f) if o.behind() && f.take.s != MATCH_BEHIND.1 => invalid(format!("the copy of the take is not one of {}", MATCH_BEHIND.1)),
        None if o.behind() => invalid("an order that names a reserve ends with that reserve shown beside it (its file: --reserve), a copy of the take (--take) and in a copy of the match of a side behind (--script)"),
        Some(_) if !o.behind() => invalid("an order of a side in the position ends with no reserve shown"),
        _ => Ok(()),
    }
}

/// The same, nothing checked here (a test's forgeries: a reserve of another order shown, or none).
pub fn cancel_behind_as(lib: &[u8; 32], order: &OLive<EitherOrder>, firm: Option<&Firm>, script: &LibScript, p: Payer) -> Result<OBuilt> {
    let o = &order.s;
    if let Some(f) = firm {
        return firm_end(lib, order, f, script, None, p);
    }
    let mut d = ODraft::new(p.rate, FeeMode::Relay);
    slot_in(&mut d, lib, order, &o.hash(), 1, 0, "order of tag 32", 0)?;
    let mut args = head(0);
    args.extend([bv(o.tpl.to_vec()), bv(o.owner.to_vec()), bv(o.sid.to_vec())]);
    args.extend([o.direction, o.left, o.price, o.margin, o.tip, o.counter_margin, o.margin_cap, o.min_fill, o.expiry, o.fee, o.first].map(iv));
    args.push(bv(o.seed.to_vec()));
    args.push(Arg::Sig(o.owner));
    let (_, lid) = copy_in(&mut d, lib, script, "KpfOrderCancel", "cancel", args)?;
    d.payout(order.value as i64, &o.owner, "the order, back to its owner");
    keep_out(&mut d, script, 1, lid)?;
    d.fund(p.funds, &p.change_to);
    d.finish()
}

/// The sender's part of a refund of `o` holding `value`: one min fill's share of its tip, rounded down, a note's least
/// left to the owner.
fn refund_part(o: &EitherOrder, value: i64) -> i64 {
    let u = o.min_fill.max(1).min(o.left.max(1));
    let left = o.left.max(1);
    ((o.tip / left) * u + ((o.tip % left) * u) / left).min(value - crate::reserve::NOTE_MIN).max(0)
}

/// The firm end of an order that names a reserve, in a copy of `KpfOrderEndFirmBehind` beside the copy `script` of
/// `KpfOrderMatchBehind` (review IR10-1): its owner's cancel, or with `refund` (the sender's part) anyone's refund at its
/// expiry. Input 0 the order, 1 the end's copy, 2 the reserve, 3 the take's copy (its `release`), 4 the match's (its
/// `stand`); output 0 the owner, 1, 3 and 4 the copies again, 2 the reserve as it was. The lock time is
/// `refundable_from` or `firm_from` of the landings of the order, its reserve, the match's copy and the take's.
fn firm_end(lib: &[u8; 32], order: &OLive<EitherOrder>, f: &Firm, script: &LibScript, refund: Option<i64>, p: Payer) -> Result<OBuilt> {
    let o = &order.s;
    let (mname, tname) = MATCH_BEHIND;
    let r = f.reserve;
    let mut d = ODraft::new(p.rate, FeeMode::Relay);
    slot_in(&mut d, lib, order, &o.hash(), 1, 0, "order of tag 32", 0)?;
    let who: Vec<u8> = [0i64, 2, 3].iter().flat_map(|w| sm8(*w)).collect();
    let mut args = vec![bv(who), bv(sm8(0).to_vec()), iv(pinned::kit().object_len() as i64), bv(f.terms.to_vec()), bv(o.owner.to_vec()), bv(o.sid.to_vec()), bv(o.numbers()), bv([r.s.fixed_hash().to_vec(), r.s.moving()].concat())];
    // (The owner's signature for a cancel; nothing for a refund.)
    args.push(if refund.is_some() { bv(vec![]) } else { Arg::Sig(o.owner) });
    args.push(iv(4));
    let (_, lid) = copy_in(&mut d, lib, f.end, "KpfOrderEndBehind", "end", args)?;
    let id = slot_in(&mut d, lib, r, &r.s.hash(), 1, 1, "reserve", 0)?;
    let (_, tlid) = copy_in(&mut d, lib, f.take, tname, "release", vec![iv(1), iv(2)])?;
    copy_in(&mut d, lib, script, mname, "stand", vec![iv(0)])?;
    d.payout(order.value as i64 - refund.unwrap_or(0), &o.owner, "the order, back to its owner");
    keep_out(&mut d, f.end, 1, lid)?;
    d.out(r.value, hash_spk(lib, &r.s.hash()), Some((2, id)), "reserve", None);
    keep_out(&mut d, f.take, 3, tlid)?;
    keep_out(&mut d, script, 4, lid)?;
    let copies = [script.daa as i64, f.take.daa as i64];
    let from = match refund {
        Some(_) => refundable_from(order.daa as i64, r.daa as i64, &copies, o.expiry).unwrap_or(0),
        None => firm_from(order.daa as i64, r.daa as i64, &copies),
    };
    d.lock(from.max(0) as u64);
    d.fund(p.funds, &p.change_to);
    d.finish()
}

/// The refund of an order of tag 32 by anyone once its time came, the sender keeping one min fill's share of its tip
/// (returned with the build), the owner paid the rest at output 0. An order that names a reserve and has an expiry is
/// refunded at that expiry on the firm cancel's terms (review IR10-2): `firm` as for its cancel, `script` a copy of
/// `KpfOrderMatchBehind`, the lock time `refundable_from`. With `firm` none, `KpfOrderCancel.refund` (`script` a copy of
/// it): an order of a side in the position with an expiry is refunded with a coin of the payer that landed at or after
/// it; an order of no expiry, or one that names a reserve, once it stood ninety days (`IDLE_DAA`) unspent.
pub fn refund_behind(lib: &[u8; 32], order: &OLive<EitherOrder>, firm: Option<&Firm>, script: &LibScript, p: Payer) -> Result<(OBuilt, i64)> {
    let o = &order.s;
    let value = order.value as i64;
    if value < crate::reserve::NOTE_MIN {
        return invalid("the order holds less than a note's least");
    }
    let k = refund_part(o, value);
    if let Some(f) = firm {
        held_firm(order, firm)?;
        if o.expiry <= 0 {
            return invalid("an order of no expiry is refunded only once ninety days idle, with no reserve shown");
        }
        return Ok((firm_end(lib, order, f, script, Some(k), p)?, k));
    }
    let mut d = ODraft::new(p.rate, FeeMode::Relay);
    // (An order of no expiry, or one behind a reserve, is held to ninety days of age by its object.)
    let idle = o.expiry == 0 || o.behind();
    slot_in(&mut d, lib, order, &o.hash(), 1, 0, "order of tag 32", if idle { crate::bilateral::IDLE_DAA as u64 } else { 0 })?;
    let mut args = head(if idle { crate::bilateral::IDLE_DAA } else { 0 });
    args.extend([bv(o.tpl.to_vec()), bv(o.owner.to_vec()), bv(o.sid.to_vec())]);
    args.extend([o.direction, o.left, o.price, o.margin, o.tip, o.counter_margin, o.margin_cap, o.min_fill, o.expiry, o.fee, o.first].map(iv));
    args.push(bv(o.seed.to_vec()));
    // (The payer's first coin is input 2: the coin that landed at or after the expiry.)
    args.push(iv(2));
    let (_, lid) = copy_in(&mut d, lib, script, "KpfOrderCancel", "refund", args)?;
    d.payout(value - k, &o.owner, "the order, back to its owner");
    keep_out(&mut d, script, 1, lid)?;
    d.fund(p.funds, &p.change_to);
    Ok((d.finish()?, k))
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
/// at its index. The fee is the resting order's, the one whose input landed first (`daa`; the long at one DAA score),
/// counted from the later landing (docs/DESIGN-ONE-BOOK.md, 3). Each side's birth is of its order's seed and landing
/// (docs/DESIGN-LAYOUT-W3.md, "As built, build BIRTH").
#[allow(clippy::too_many_arguments)]
pub fn match_behind(lib: &[u8; 32], tpl: &BilateralTerms, long: &OLive<EitherOrder>, short: &OLive<EitherOrder>, a: Option<&Behind>, b: Option<&Behind>, script: &LibScript, n: i64, x: i64, p: Payer) -> Result<(OBuilt, MatchedBehind)> {
    match_behind_adding(lib, tpl, long, short, a, b, script, n, x, 0, 0, p)
}

/// `match_behind` where the transaction brings `add_a` and `add_b` coins into the reserves behind A and B
/// (`either::take_adding`, with the leg's fee where it has one): a hedge's floor (rebuild D, 4.1), or what a take lacks
/// that a taker brings (review IR9-3).
#[allow(clippy::too_many_arguments)]
pub fn match_behind_adding(lib: &[u8; 32], tpl: &BilateralTerms, long: &OLive<EitherOrder>, short: &OLive<EitherOrder>, a: Option<&Behind>, b: Option<&Behind>, script: &LibScript, n: i64, x: i64, add_a: i64, add_b: i64, p: Payer) -> Result<(OBuilt, MatchedBehind)> {
    let mut m = either_match_at(tpl, &long.s, long.value as i64, &short.s, short.value as i64, n, x, [long.daa as i64, short.daa as i64])?;
    m.position.x = m.position.x.stamped(crate::bilateral::match_stamp(long.daa, short.daa));
    if m.position.behind(crate::cross::SIDE_A) != a.is_some() || m.position.behind(crate::cross::SIDE_B) != b.is_some() {
        return invalid("a reserve is shown for each side behind, and for no other");
    }
    exposed_both(&tpl.t, long, short)?;
    let leg = tpl.leg(n, x);
    let f = m.position.x.fee_of(0);
    let ra = a.map(|r| take_adding(&r.reserve.s, crate::cross::SIDE_A, &leg, f.as_ref(), r.row, add_a)).transpose()?;
    let rb = b.map(|r| take_adding(&r.reserve.s, crate::cross::SIDE_B, &leg, f.as_ref(), r.row, add_b)).transpose()?;
    let fee = f.map(|f| (f.fee, f.from));
    let built = match_built(lib, &tpl.bytes(), long, short, a, b, script, n, x, &m, ra.as_ref(), rb.as_ref(), fee, p)?;
    Ok((built, MatchedBehind { m, a: ra, b: rb }))
}

/// The exposure rule's checks of each order behind a reserve (`EitherOrder::exposed`), at its landing.
fn exposed_both(t: &crate::cross::XTerms, long: &OLive<EitherOrder>, short: &OLive<EitherOrder>) -> Result<()> {
    long.s.exposed(t, long.daa as i64)?;
    short.s.exposed(t, short.daa as i64)
}

/// The same with the terms' bytes and what is written as given (a test's forgeries): nothing is checked here. The lock
/// time is the first DAA each take may land at (`takeable_from`: its order rested, its reserve quiet).
#[allow(clippy::too_many_arguments)]
pub fn match_behind_as(lib: &[u8; 32], tpl: &[u8], long: &OLive<EitherOrder>, short: &OLive<EitherOrder>, a: Option<&Behind>, b: Option<&Behind>, script: &LibScript, n: i64, x: i64, m: &EitherMatched, ra: Option<&Reserve>, rb: Option<&Reserve>, p: Payer) -> Result<OBuilt> {
    match_built(lib, tpl, long, short, a, b, script, n, x, m, ra, rb, None, p)
}

/// A match of a side behind: `fee` the leg's fee a unit a day and its clock, which each take is shown, or none (each take
/// shown nothing for both).
#[allow(clippy::too_many_arguments)]
pub fn match_built(lib: &[u8; 32], tpl: &[u8], long: &OLive<EitherOrder>, short: &OLive<EitherOrder>, a: Option<&Behind>, b: Option<&Behind>, script: &LibScript, n: i64, x: i64, m: &EitherMatched, ra: Option<&Reserve>, rb: Option<&Reserve>, fee: Option<(i64, i64)>, p: Payer) -> Result<OBuilt> {
    let (mname, tname) = MATCH_BEHIND;
    let mut d = ODraft::new(p.rate, FeeMode::Relay);
    let idl = slot_in(&mut d, lib, long, &long.s.hash(), 2, 0, "long order", 0)?;
    slot_in(&mut d, lib, short, &short.s.hash(), 2, 1, "short order", 0)?;
    let who: Vec<u8> = [0i64, 1, 1].iter().flat_map(|w| sm8(*w)).collect();
    // (The takes' inputs: each reserve, then its take, after the match. The match finds each take by its place among
    // the inputs of the library's id, after the match's own copy: `OpCovInputIdx`, docs/SIZE-V23.md, decision 142.)
    let (ta, tb) = (if a.is_some() { 1 } else { 0 }, if b.is_some() { if a.is_some() { 2 } else { 1 } } else { 0 });
    let mut args = vec![bv(who), bv(sm8(0).to_vec()), iv(pinned::kit().object_len() as i64), bv(tpl.to_vec())];
    args.extend([bv(long.s.owner.to_vec()), bv(long.s.sid.to_vec()), bv(long.s.numbers())]);
    args.extend([bv(short.s.owner.to_vec()), bv(short.s.sid.to_vec()), bv(short.s.numbers())]);
    args.extend([iv(n), iv(x), iv(ta), iv(tb)]);
    let (at, lid) = copy_in(&mut d, lib, script, mname, "match", args)?;
    debug_assert_eq!(at, 2);
    // (Review IR10-1: the match's copy and each take's stood their quiet, as the reserve did.)
    d.lock(copies_quiet_from(&[script.daa as i64]).max(0) as u64);
    let mut copies = vec![(2usize, script.clone(), lid)];
    for (side, r, jo, order) in [(1i64, a, 0i64, &long.s), (2, b, 1, &short.s)] {
        let Some(r) = r else { continue };
        // (The exposure rule: the take lands no sooner than its order's rest and its reserve's quiet.)
        let landed = if side == 1 { long.daa } else { short.daa };
        d.lock(takeable_from(landed as i64, r.reserve.daa as i64).max(0) as u64);
        let k = 1 + 2 * copies.len();
        slot_in(&mut d, lib, r.reserve, &r.reserve.s.hash(), k as i64 + 1, 0, "reserve", 0)?;
        let who: Vec<u8> = [k as i64; 3].iter().flat_map(|w| sm8(*w)).collect();
        let mut targs = vec![bv(who), bv(sm8(0).to_vec()), iv(pinned::kit().object_len() as i64), bv(tpl.to_vec()), bv(r.reserve.s.rows_bytes()), bv(r.reserve.s.books_head()), bv(r.reserve.s.moving()), bv(r.seed.to_vec()), bv(m.position.moving())];
        // (`jo`, the side's order, is its place among the inputs of the orders' id, the long's 0 and the short's 1, as it
        // is its input: `OpCovInputIdx`, decision 142.)
        targs.extend([iv(side), iv(r.row as i64), iv(jo), bv(order.numbers()), iv(n), iv(x)]);
        let (f, from) = fee.unwrap_or((0, 0));
        targs.extend([iv(f), iv(from)]);
        let (t, tlid) = copy_in(&mut d, lib, r.take, tname, "take", targs)?;
        d.lock(copies_quiet_from(&[r.take.daa as i64]).max(0) as u64);
        copies.push((t, r.take.clone(), tlid));
    }
    // What stands under the id, in its order; then who is paid at the orders' indexes.
    let mut under: std::collections::VecDeque<(u64, kaspa_consensus_core::tx::ScriptPublicKey, &str)> = std::collections::VecDeque::new();
    for (r, after, label) in [(a, ra, "reserve A"), (b, rb, "reserve B")] {
        if let (Some(r), Some(after)) = (r, after) {
            // (Coins the transaction brings into the reserve are what it holds more after the take: rebuild D.)
            let added = (after.held - r.reserve.s.held).max(0) as u64;
            under.push_back((r.reserve.value + added, hash_spk(lib, &after.hash()), label));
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
/// (input 0), its note's side `ns` and what it asks; its stater signs. Output 0 the statement, 1 the copy. Its payload
/// carries the position's legs (`post::Legs`), where the members read the market of a disputed price (review IR13,
/// IR13-3). Nothing is checked here.
#[allow(clippy::too_many_arguments)]
pub fn state_behind(lib: &[u8; 32], position: &OLive<Either>, script: &LibScript, st: &Statement, said: &[u8], ns: i64, asked: i64, p: Payer) -> Result<OBuilt> {
    state_behind_shown(lib, position, script, st, said, ns, asked, None, p)
}

/// `state_behind`, where a stranger closes a side behind a called reserve: that reserve (`shown`) is input 2, named at
/// places 1 and 2, and written again as it is at output 2 ("The call, written again", 2). A side's own statement may
/// show the reserve its note asks the same way (review IR4-5).
#[allow(clippy::too_many_arguments)]
pub fn state_behind_shown(lib: &[u8; 32], position: &OLive<Either>, script: &LibScript, st: &Statement, said: &[u8], ns: i64, asked: i64, shown: Option<&OLive<Reserve>>, p: Payer) -> Result<OBuilt> {
    state_behind_note(lib, position, script, st, said, ns, asked, shown, None, p)
}

/// `state_behind_shown` of an exit (docs/DESIGN-EXIT-ONE.md, 2.3, with the corrections of review IR14): the side's exit
/// note `note` spent at the third place of `who` (the input after the reserve shown, or after the copy), its `xn`
/// shown, and written again as it was, the id's last output. The statement holds what `st` says beside its bond: the
/// position's coins, and what the ticket of a side behind brings of its fee, which its output holds less. An exit's
/// fee pays every mass the mempool ranks it by (`FeeMode::Priority`: review IR14-5).
#[allow(clippy::too_many_arguments)]
pub fn state_behind_note(lib: &[u8; 32], position: &OLive<Either>, script: &LibScript, st: &Statement, said: &[u8], ns: i64, asked: i64, shown: Option<&OLive<Reserve>>, note: Option<&OLive<crate::exit::ExitNote>>, p: Payer) -> Result<OBuilt> {
    let a = &position.s;
    let mut d = ODraft::new(p.rate, if note.is_some() { FeeMode::Priority } else { FeeMode::Relay });
    let id = slot_in(&mut d, lib, position, &a.hash(), 1, 0, "position", 0)?;
    let mut args = head(0);
    let jr = if shown.is_some() { 2i64 } else { 0 };
    let jn = if note.is_some() { 2 + shown.is_some() as i64 } else { jr };
    if shown.is_some() || note.is_some() {
        args[0] = bv([0i64, jr, jn].iter().flat_map(|w| sm8(*w)).collect());
    }
    // (No statement shows a leg: docs/DESIGN-LAYOUT-W3.md, 3.1.)
    let form = [a.x.terms(), a.x.legs_root().to_vec()].concat();
    let (rf, rm) = match shown {
        Some(r) => (r.s.fixed_hash().to_vec(), r.s.moving()),
        None => (vec![0; 32], vec![0; 171]),
    };
    let xn = note.map(|n| n.s.xn_249(a)).unwrap_or_default();
    args.extend([bv(a.fixed().to_vec()), bv(a.moving()), iv(st.kind), iv(st.t0), bv(said.to_vec()), bv(st.outs.bytes()), bv(st.stater_key.to_vec()), bv(form), iv(ns), iv(asked), bv(rf), bv(rm), bv(xn), Arg::Sig(st.stater_key)]);
    let (_, lid) = copy_in(&mut d, lib, script, a.named("KpfBiStateBehind"), "state", args)?;
    d.payload = crate::post::legs_either(a).payload();
    if let Some(r) = shown {
        slot_in(&mut d, lib, r, &r.s.hash(), 1, 1, "the called reserve", 0)?;
    }
    if let Some(n) = note {
        slot_in(&mut d, lib, n, &n.s.hash(), 1, 2, "the side's exit note", 0)?;
    }
    d.lock(st.t0 as u64);
    // (Review A24C-4: the fee of a side behind is its ticket's coins.)
    let own = if note.is_some() { (st.held as u64).checked_sub(position.value).ok_or_else(|| Error::Invalid("the statement says less than the position holds".into()))? } else { 0 };
    d.out(position.value + own + st.bond as u64, hash_spk(lib, &st.hash()), Some((0, id)), "statement", None);
    keep_out(&mut d, script, 1, lid)?;
    if let Some(r) = shown {
        d.out(r.value, hash_spk(lib, &r.s.hash()), Some((0, id)), "the called reserve, as it is", None);
    }
    if let Some(n) = note {
        let left = n.value.checked_sub(own).filter(|v| *v >= crate::bilateral::PAY_MIN as u64).ok_or_else(|| Error::Invalid("the ticket's coins do not pay its fee and stay a payment (0.1 KAS): its owner replaces it".into()))?;
        d.out(left, hash_spk(lib, &n.s.hash()), Some((0, id)), "the side's exit note, again", None);
    }
    d.fund(p.funds, &p.change_to);
    d.finish()
}

/// An exit (docs/DESIGN-EXIT-ONE.md, 2.3): the close of `side` at the prices `a` of `t0` by `stater` (any key) through the
/// side's exit note `note`, showing `shown` (the reserve its note asks) where given (the model's `Either::exit_by`).
#[allow(clippy::too_many_arguments)]
pub fn exit_behind(lib: &[u8; 32], position: &OLive<Either>, note: &OLive<crate::exit::ExitNote>, script: &LibScript, side: i64, a: &[i64], t0: i64, stater: [u8; 32], shown: Option<&OLive<Reserve>>, p: Payer) -> Result<(OBuilt, Statement, PosWithdraw, EitherEnd)> {
    let (st, tk, e) = position.s.exit_by(side, a, t0, position.value as i64, stater, &note.s, shown.map(|r| &r.s))?;
    Ok((state_behind_note(lib, position, script, &st, &tk.said(), e.note.side, e.note.asked, shown, Some(note), p)?, st, tk, e))
}

/// A stranger's close of `side`, behind the called reserve `reserve`, at a price a leg `a` of `t0`, stated by `stater`
/// (the model's `closed_by_anyone`).
#[allow(clippy::too_many_arguments)]
pub fn close_by_anyone(lib: &[u8; 32], position: &OLive<Either>, reserve: &OLive<Reserve>, script: &LibScript, side: i64, a: &[i64], t0: i64, stater: [u8; 32], p: Payer) -> Result<(OBuilt, Statement, PosWithdraw, EitherEnd)> {
    let (st, tk, e) = position.s.closed_by_anyone(side, a, t0, position.value as i64, stater, &reserve.s)?;
    Ok((state_behind_shown(lib, position, script, &st, &tk.said(), e.note.side, e.note.asked, Some(reserve), p)?, st, tk, e))
}

/// An end by `side`'s own key (or a liquidation by the other's) at a price a leg `a` of `t0`, showing `reserve`, the
/// reserve its note asks (the model's `ends_by_shown`, review IR4-5): its bond counts no more of the ask than that
/// reserve holds. The reserve is input 2, named at places 1 and 2, and written again as it is.
#[allow(clippy::too_many_arguments)]
pub fn end_behind_shown(lib: &[u8; 32], position: &OLive<Either>, reserve: &OLive<Reserve>, script: &LibScript, kind: i64, side: i64, a: &[i64], t0: i64, p: Payer) -> Result<(OBuilt, Statement, PosWithdraw, EitherEnd)> {
    if a.len() != position.s.x.legs.len() {
        return invalid("a price a leg");
    }
    let (st, tk, e) = position.s.ends_by_shown(kind, side, a, t0, position.value as i64, &reserve.s)?;
    Ok((state_behind_shown(lib, position, script, &st, &tk.said(), e.note.side, e.note.asked, Some(reserve), p)?, st, tk, e))
}

/// A close (kind 4) by `side`, or a liquidation (kind 3) on it, at the price `a` of `t0`, every leg's (the model's
/// `ends_by`).
#[allow(clippy::too_many_arguments)]
pub fn end_behind(lib: &[u8; 32], position: &OLive<Either>, script: &LibScript, kind: i64, side: i64, a: i64, t0: i64, p: Payer) -> Result<(OBuilt, Statement, PosWithdraw, EitherEnd)> {
    end_behind_at(lib, position, script, kind, side, &vec![a; position.s.x.legs.len()], t0, p)
}

/// `end_behind` at a price a leg, `a`, each of its market's at `t0` (a position of several markets).
#[allow(clippy::too_many_arguments)]
pub fn end_behind_at(lib: &[u8; 32], position: &OLive<Either>, script: &LibScript, kind: i64, side: i64, a: &[i64], t0: i64, p: Payer) -> Result<(OBuilt, Statement, PosWithdraw, EitherEnd)> {
    if a.len() != position.s.x.legs.len() {
        return invalid("a price a leg");
    }
    let (st, tk, e) = position.s.ends_by(kind, side, a, t0, position.value as i64)?;
    Ok((state_behind(lib, position, script, &st, &tk.said(), e.note.side, e.note.asked, p)?, st, tk, e))
}

fn point_of(obj: &OLive<Pointed>, on: &Either, tk: &PosWithdraw) -> Result<()> {
    let c = &obj.s.st;
    if c.arg != tk.arg() || on.hash() != c.position {
        return invalid("the statement is not the one given, or the position not the one it binds (its stater's time written)");
    }
    Ok(())
}

/// `KpfBiAnswerCloseBehind.answer` (one leg) or `KpfBiAnswerCloseLegsBehind.answer` (several): the point 0 of a disputed
/// end on `on` (the position as the statement binds it). Of several legs a liquidation shows the legs and their mask
/// (`close_legs_behind_shown`). The verdict is the model's (`Either::end_right`); with `force` the one given.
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
    // (`ob`: the outputs shown, so that the answer reads an exit's last entry: docs/DESIGN-EXIT-ONE.md, 2.3.)
    args.push(bv(c.outs.bytes()));
    if on.x.legs.len() >= 2 {
        let (lk, mk) = close_legs_behind_shown(on, c.kind);
        args.push(bv(lk));
        args.push(iv(mk));
    }
    let (_, lid) = copy_in(&mut d, lib, script, on.named("KpfBiAnswerCloseBehind"), "answer", args)?;
    point_ends(&mut d, lib, obj, script, id, lid, right, rkey, None, p)?;
    Ok((d.finish()?, right))
}

/// What `KpfBiAnswerCloseLegsBehind` is shown at `lk` and `mk` (docs/DESIGN-LAYOUT-W3.md, "STEP-LEGS", SL.2): of a
/// liquidation of two to four legs, the position's legs one after the other (111 bytes, or 129 with a holding fee) and
/// the mask of those of 129 bytes; else nothing and 0.
pub fn close_legs_behind_shown(on: &Either, kind: i64) -> (Vec<u8>, i64) {
    if kind != crate::thin::KIND_POSITION_LIQUIDATE || on.x.legs.len() > crate::either_legs::MARK_LEGS_MAX {
        return (vec![], 0);
    }
    (legs_bytes(&on.x.legs, &on.fees()), fee_mask_of(&on.fees()))
}

/// `KpfBiStateBehind.state` of a mark (kind 2, docs/DESIGN-MARK-LIVE.md, step 1): `side` takes out `amount` (nothing: it
/// settles only; a side behind takes out nothing) at the price `a` of `t0` (the model's `marked_by`). `shown` is the
/// reserve behind the side behind, shown and written again as it is, where the gain it is asked is beyond what the
/// position holds (review IR5-3). Output 0 the statement, 1 the copy.
#[allow(clippy::too_many_arguments)]
pub fn mark_behind(lib: &[u8; 32], position: &OLive<Either>, script: &LibScript, side: i64, amount: i64, a: i64, t0: i64, shown: Option<&OLive<Reserve>>, p: Payer) -> Result<(OBuilt, Statement, PosWithdraw, Marked)> {
    part_behind(lib, position, script, side, amount, 0, a, t0, shown, p)
}

/// A part (docs/DESIGN-LAYOUT-W3.md, 3.1): `KpfBiStateBehind.state` of a mark by `side` that also cuts the one leg by
/// `u` units (0: a plain mark), taking out `amount` (nothing or a payment; nothing for a side behind) at the price `a` of
/// `t0` (the model's `parted_by`), the cut written in the row's second chain. Output 0 the statement, 1 the copy.
#[allow(clippy::too_many_arguments)]
pub fn part_behind(lib: &[u8; 32], position: &OLive<Either>, script: &LibScript, side: i64, amount: i64, u: i64, a: i64, t0: i64, shown: Option<&OLive<Reserve>>, p: Payer) -> Result<(OBuilt, Statement, PosWithdraw, Marked)> {
    let (st, tk, m) = position.s.parted_by(side, amount, u, a, t0, position.value as i64, shown.map(|r| &r.s))?;
    Ok((state_behind_shown(lib, position, script, &st, &tk.said(), m.behind, m.gain.max(0), shown, p)?, st, tk, m))
}

/// A ticket's part on this form (docs/DESIGN-LAYOUT-W3.md, 4): the mark of `side` at the price `a` of `t0` by `stater`
/// (any key) through the side's exit note `note` (the model's `Either::part_by`), the leg cut to the units the fired
/// level keeps, the note's fee its amount (out of the side's margin, or of its reserve at the apply where it is behind);
/// the note written again, so the ticket stands after the part.
#[allow(clippy::too_many_arguments)]
pub fn ticket_part_behind(lib: &[u8; 32], position: &OLive<Either>, note: &OLive<crate::exit::ExitNote>, script: &LibScript, side: i64, a: i64, t0: i64, stater: [u8; 32], shown: Option<&OLive<Reserve>>, p: Payer) -> Result<(OBuilt, Statement, PosWithdraw, Marked)> {
    let (st, tk, m) = position.s.part_by(side, a, t0, position.value as i64, stater, &note.s, shown.map(|r| &r.s))?;
    Ok((state_behind_note(lib, position, script, &st, &tk.said(), m.behind, m.gain.max(0), shown, Some(note), p)?, st, tk, m))
}

/// A step (docs/DESIGN-LAYOUT-W3.md, 2): `KpfBiStateBehind.state` of the liquidation of `side`, in the position, by the key of
/// the side behind at the price `a` of `t0`, cutting the leg by the least that leaves the side at its floor on what
/// stays after the fee (the model's `Either::stepped_by`). `shown`, the reserve behind, may be shown and written again
/// as it is. Output 0 the statement, 1 the copy. `KpfBiApplyWithdrawBehind` applies it as a mark.
#[allow(clippy::too_many_arguments)]
pub fn step_behind(lib: &[u8; 32], position: &OLive<Either>, script: &LibScript, side: i64, a: i64, t0: i64, shown: Option<&OLive<Reserve>>, p: Payer) -> Result<(OBuilt, Statement, PosWithdraw, Marked)> {
    let (st, tk, m) = position.s.stepped_by(side, a, t0, position.value as i64, shown.map(|r| &r.s))?;
    Ok((state_behind_shown(lib, position, script, &st, &tk.said(), m.behind, m.gain.max(0), shown, p)?, st, tk, m))
}

/// A step of several legs behind a reserve (docs/DESIGN-LAYOUT-W3.md, "STEP-LEGS", SL.1): `KpfBiStateLegsBehind.state` of
/// the liquidation of `side`, in the position, by the key of the side behind at the prices `a` (one a leg) of `t0`,
/// cutting leg `k` by the least that leaves the side at its floor on what stays after the fee (the model's
/// `Either::legs_stepped_by`). Output 0 the statement, 1 the copy. `KpfBiApplyWithdrawLegsBehind` applies it.
#[allow(clippy::too_many_arguments)]
pub fn step_legs_behind(lib: &[u8; 32], position: &OLive<Either>, script: &LibScript, side: i64, k: i64, a: &[i64], t0: i64, shown: Option<&OLive<Reserve>>, p: Payer) -> Result<(OBuilt, Statement, PosWithdraw, Marked)> {
    let (st, tk, m) = position.s.legs_stepped_by(side, k, a, t0, position.value as i64, shown.map(|r| &r.s))?;
    Ok((state_behind_shown(lib, position, script, &st, &tk.said(), m.behind, m.gain.max(0), shown, p)?, st, tk, m))
}

/// `KpfBiAnswerWithdrawBehind.answer`: the point 0 of a disputed mark or step on `on` (the position as the statement binds
/// it), told its kind. The verdict is the model's (`Either::end_right`); with `force` the one given.
#[allow(clippy::too_many_arguments)]
pub fn answer_withdraw_behind(lib: &[u8; 32], obj: &OLive<Pointed>, on: &Either, tk: &PosWithdraw, script: &LibScript, rkey: [u8; 32], p: Payer, force: Option<bool>) -> Result<(OBuilt, bool)> {
    point_of(obj, on, tk)?;
    let q = &obj.s;
    let c = &q.st;
    if c.kind != crate::thin::KIND_POSITION_WITHDRAW && !crate::bilateral::is_step(c.kind, tk) {
        return invalid("KpfBiAnswerWithdrawBehind answers a mark (kind 2) or a step (kind 3 with a cut)");
    }
    let right = force.unwrap_or_else(|| on.end_right(c.kind, tk, &c.stater_key, &c.outs, c.held));
    if force.is_none() && q.point != 0 && right {
        return invalid("a point other than the one disputed is answered only where it is wrong");
    }
    Ok((answer_withdraw_behind_by(lib, obj, on, tk, script, rkey, p, right)?, right))
}

/// `answer_withdraw_behind` whatever the statement is, the verdict `right` as given (a test's: an answer the script must
/// refuse to give either way).
#[allow(clippy::too_many_arguments)]
pub fn answer_withdraw_behind_by(lib: &[u8; 32], obj: &OLive<Pointed>, on: &Either, tk: &PosWithdraw, script: &LibScript, rkey: [u8; 32], p: Payer, right: bool) -> Result<OBuilt> {
    let q = &obj.s;
    let c = &q.st;
    let mut d = ODraft::new(p.rate, FeeMode::Relay);
    let id = slot_in(&mut d, lib, obj, &q.hash(), 1, 0, "disputed statement", 0)?;
    let mut args = head(0);
    // (No statement shows a leg: the root, docs/DESIGN-LAYOUT-W3.md, 3.1.)
    args.extend([bv(on.x.terms()), bv(on.x.legs_root().to_vec()), bv(on.moving()), iv(c.kind)]);
    args.extend(point_args(q, tk.said(), 0, rkey, right));
    let (_, lid) = copy_in(&mut d, lib, script, "KpfBiAnswerWithdrawBehind", "answer", args)?;
    point_ends(&mut d, lib, obj, script, id, lid, right, rkey, None, p)?;
    d.finish()
}

/// `KpfBiApplyWithdrawBehind.apply`: the mark `obj` (its trace `tk`) that stood on `on` (the position as it binds it),
/// with the reserve behind its side behind (input 2): applied, or the position given back where the reserve does not
/// pay (`either::mark_applied`). Output 0 the position, 1 the copy, 2 the reserve; the stater's amount and bond the last.
/// Its lock time is the first time the mark could be applied (`mark_first`).
pub fn apply_mark_behind(lib: &[u8; 32], obj: &OLive<Statement>, on: &Either, tk: &PosWithdraw, reserve: &OLive<Reserve>, script: &LibScript, p: Payer) -> Result<(OBuilt, MarkApplied)> {
    let ma = mark_applied(on, tk, &obj.s, &reserve.s)?;
    Ok((apply_mark_behind_as(lib, obj, on, tk, reserve, script, &ma, p)?, ma))
}

/// The same with what is written as given (a test's forgeries).
#[allow(clippy::too_many_arguments)]
pub fn apply_mark_behind_as(lib: &[u8; 32], obj: &OLive<Statement>, on: &Either, tk: &PosWithdraw, reserve: &OLive<Reserve>, script: &LibScript, ma: &MarkApplied, p: Payer) -> Result<OBuilt> {
    let c = &obj.s;
    let rs = &reserve.s;
    let mut d = ODraft::new(p.rate, FeeMode::Relay);
    let id = slot_in(&mut d, lib, obj, &c.hash(), 1, 0, "mark", 0)?;
    let who: Vec<u8> = [0i64, 2, 2].iter().flat_map(|w| sm8(*w)).collect();
    if on.x.legs.len() != 1 {
        return invalid("a mark is of one leg");
    }
    // (Its leg of 111 bytes, or of 129 with its holding fee and its clock: step 2, docs/DESIGN-MARK-LIVE.md 3.8.)
    // (`t`, the input of the companion of a mark with both sides behind, is not read here: one side is behind.)
    let args = vec![bv(who), bv(sm8(0).to_vec()), iv(pinned::kit().object_len() as i64), bv(on.x.terms()), bv(on.x.leg_bytes_at(0)), bv(on.moving()), iv(c.kind), iv(c.t0), bv(tk.said()), bv(c.outs.bytes()), iv(c.bond), bv(c.stater_key.to_vec()), iv(c.max_delay), iv(c.held), bv(rs.terms()), bv(rs.rows_bytes()), bv(rs.books_head()), bv(rs.moving()), iv(ma.row as i64), iv(0)];
    let (_, lid) = copy_in(&mut d, lib, script, "KpfBiApplyWithdrawBehind", "apply", args)?;
    slot_in(&mut d, lib, reserve, &rs.hash(), 1, 1, "reserve", 0)?;
    d.lock(mark_first(c, obj.daa as i64).max(0) as u64);
    let to = if ma.whole { c.outs.list()[0].to } else { ma.position.hash() };
    d.out(ma.value as u64, hash_spk(lib, &to), Some((0, id)), if ma.whole { "the position, marked" } else { "the position, given back" }, None);
    // (Decision 206: of what an answer kept of the disputer's bond, a quarter of the bond to the stater, the rest to
    // the copy.)
    let (kq, kr) = c.kept_split(obj.value as i64);
    crate::bilateral_build::keep_out_with(&mut d, script, 1, lid, kr)?;
    let rv = (reserve.value as i64).checked_add(ma.moved).filter(|v| *v >= 0).ok_or_else(|| Error::Invalid("what the reserve would hold is beyond what is counted".into()))?;
    d.out(rv as u64, hash_spk(lib, &ma.reserve.hash()), Some((0, id)), "reserve", None);
    d.fund(p.funds, &p.change_to);
    // (Review IR19-2: a part of the side behind pays the side in the position its margin on the cut units, the
    // statement's second entry, at the one before the last.)
    match c.outs.list().get(1).filter(|_| ma.whole) {
        Some(o) => {
            d.last(o.value, &o.to, "the side in the position's margin on the cut units", &p.change_to);
            d.payout(ma.to_stater + kq, &c.stater_key, "the stater's amount and bond");
        }
        None => {
            d.last(ma.to_stater + kq, &c.stater_key, "the stater's amount and bond", &p.change_to);
        }
    }
    d.finish()
}

/// `KpfBiApplyWithdrawBehind.apply` beside `KpfResSettleBilateral.settle` (docs/DESIGN-MARK-LIVE.md, "As built, step 3: both
/// sides behind"): the mark `obj` (its trace `tk`) that stood on `on`, both sides behind, with the reserves `ra` and `rb`
/// behind sides A and B (`either::mark_applied_both` sorts them into the paying one and the receiving one): applied, or
/// the position and both reserves given back where the paying reserve does not pay. Inputs: 0 the statement, 1 the
/// apply's copy, 2 the paying reserve, 3 the companion's copy, 4 the receiving reserve. Outputs: 0 the position, 1 the
/// apply's copy, 2 the paying reserve, 3 the companion's copy, 4 the receiving reserve; the stater's amount and bond the
/// last. Refused where the receiving reserve does not take the mark (`back` gives it back one grid step after it could
/// first be applied).
#[allow(clippy::too_many_arguments)]
pub fn apply_mark_both(lib: &[u8; 32], obj: &OLive<Statement>, on: &Either, tk: &PosWithdraw, ra: &OLive<Reserve>, rb: &OLive<Reserve>, script: &LibScript, settle: &LibScript, p: Payer) -> Result<(OBuilt, MarkBoth)> {
    let mb = mark_applied_both(on, tk, &obj.s, &ra.s, &rb.s)?;
    let (r, w) = if mb.ma.reserve.sid == ra.s.sid { (ra, rb) } else { (rb, ra) };
    Ok((apply_mark_both_as(lib, obj, on, tk, r, w, script, settle, &mb, p)?, mb))
}

/// The same with the paying reserve `r` and the receiving one `w` given, and what is written as given (a test's
/// forgeries).
#[allow(clippy::too_many_arguments)]
pub fn apply_mark_both_as(lib: &[u8; 32], obj: &OLive<Statement>, on: &Either, tk: &PosWithdraw, r: &OLive<Reserve>, w: &OLive<Reserve>, script: &LibScript, settle: &LibScript, mb: &MarkBoth, p: Payer) -> Result<OBuilt> {
    let c = &obj.s;
    let ma = &mb.ma;
    let (rs, ws) = (&r.s, &w.s);
    if on.x.legs.len() != 1 {
        return invalid("a mark is of one leg");
    }
    let mut d = ODraft::new(p.rate, FeeMode::Relay);
    let id = slot_in(&mut d, lib, obj, &c.hash(), 1, 0, "mark", 0)?;
    let who: Vec<u8> = [0i64, 2, 2].iter().flat_map(|w| sm8(*w)).collect();
    let pos = |at: &mut Vec<Arg>| at.extend([bv(on.x.terms()), bv(on.x.leg_bytes_at(0)), bv(on.moving()), iv(c.t0), bv(tk.said()), bv(c.outs.bytes()), iv(c.bond), bv(c.stater_key.to_vec()), iv(c.max_delay), iv(c.held)]);
    let mut args = vec![bv(who), bv(sm8(0).to_vec()), iv(pinned::kit().object_len() as i64), bv(on.x.terms()), bv(on.x.leg_bytes_at(0)), bv(on.moving()), iv(c.kind), iv(c.t0), bv(tk.said()), bv(c.outs.bytes()), iv(c.bond), bv(c.stater_key.to_vec()), iv(c.max_delay), iv(c.held)];
    args.extend([bv(rs.terms()), bv(rs.rows_bytes()), bv(rs.books_head()), bv(rs.moving()), iv(ma.row as i64), iv(3)]);
    let (_, lid) = copy_in(&mut d, lib, script, "KpfBiApplyWithdrawBehind", "apply", args)?;
    slot_in(&mut d, lib, r, &rs.hash(), 1, 1, "the paying reserve", 0)?;
    let wwho: Vec<u8> = [4i64, 4, 4].iter().flat_map(|w| sm8(*w)).collect();
    let mut sargs = vec![bv(wwho), bv(sm8(0).to_vec()), iv(pinned::kit().object_len() as i64)];
    pos(&mut sargs);
    sargs.extend([iv(0), bv(ws.terms()), bv(ws.rows_bytes()), bv(ws.books_head()), bv(ws.moving()), iv(mb.settled_row as i64)]);
    let (_, sid) = copy_in(&mut d, lib, settle, "KpfResSettleBilateral", "settle", sargs)?;
    slot_in(&mut d, lib, w, &ws.hash(), 3, 0, "the receiving reserve", 0)?;
    d.lock(mark_first(c, obj.daa as i64).max(0) as u64);
    let to = if ma.whole { c.outs.list()[0].to } else { ma.position.hash() };
    d.out(ma.value as u64, hash_spk(lib, &to), Some((0, id)), if ma.whole { "the position, marked" } else { "the position, given back" }, None);
    let (kq, kr) = c.kept_split(obj.value as i64);
    crate::bilateral_build::keep_out_with(&mut d, script, 1, lid, kr)?;
    let rv = (r.value as i64).checked_add(ma.moved).filter(|v| *v >= 0).ok_or_else(|| Error::Invalid("what the paying reserve would hold is beyond what is counted".into()))?;
    d.out(rv as u64, hash_spk(lib, &ma.reserve.hash()), Some((0, id)), "the paying reserve", None);
    keep_out(&mut d, settle, 3, sid)?;
    let wv = (w.value as i64).checked_add(mb.settled_moved).filter(|v| *v >= 0).ok_or_else(|| Error::Invalid("what the receiving reserve would hold is beyond what is counted".into()))?;
    d.out(wv as u64, hash_spk(lib, &mb.settled.hash()), Some((0, id)), "the receiving reserve", None);
    d.fund(p.funds, &p.change_to);
    d.last(ma.to_stater + kq, &c.stater_key, "the stater's amount and bond", &p.change_to);
    d.finish()
}

/// The script that gives back a mark nobody applied, of every position of the 249 form.
pub const GIVE_BACK: &str = "KpfBiGiveBackBehind";

/// `KpfBiGiveBackBehind.back` (review IR11-1): one grid step after the mark `obj` could first be applied, anyone
/// gives the position back whatever the reserve holds, `ender` paid `MARK_ENDER_PAY` of the stater's bond. No reserve
/// is shown. Output 0 the position given back, 1 the copy; the ender at the one before the last, the stater the last.
pub fn give_back_mark(lib: &[u8; 32], obj: &OLive<Statement>, on: &Either, tk: &PosWithdraw, script: &LibScript, ender: [u8; 32], p: Payer) -> Result<OBuilt> {
    let c = &obj.s;
    if (c.kind != crate::thin::KIND_POSITION_WITHDRAW && c.kind != crate::thin::KIND_POSITION_LIQUIDATE) || !c.outs.is_mark() || on.hash() != c.position || tk.arg() != c.arg {
        return invalid("the statement is not a mark (or a step) on this position (as it binds it)");
    }
    give_back_mark_at(lib, obj, on, tk, script, ender, mark_first(c, obj.daa as i64) + MARK_STANDS_DAA, p)
}

/// The same at the lock time `lock` (a test's: before the grid step).
#[allow(clippy::too_many_arguments)]
pub fn give_back_mark_at(lib: &[u8; 32], obj: &OLive<Statement>, on: &Either, tk: &PosWithdraw, script: &LibScript, ender: [u8; 32], lock: i64, p: Payer) -> Result<OBuilt> {
    let c = &obj.s;
    let mut d = ODraft::new(p.rate, FeeMode::Relay);
    let id = slot_in(&mut d, lib, obj, &c.hash(), 1, 0, "mark", 0)?;
    let mut args = head(0);
    args.extend([bv(on.fixed().to_vec()), bv(on.moving()), iv(c.kind), iv(c.t0), bv(tk.arg().to_vec()), bv(c.outs.bytes()), iv(c.bond), bv(c.stater_key.to_vec()), iv(c.max_delay), iv(c.held), bv(ender.to_vec())]);
    let (_, lid) = copy_in(&mut d, lib, script, GIVE_BACK, "back", args)?;
    d.lock(lock.max(0) as u64);
    d.out(c.held as u64, hash_spk(lib, &crate::either::mark_given_back_by(on, &c.stater_key, c.t0).hash()), Some((0, id)), "the position, given back", None);
    let (kq, kr) = c.kept_split(obj.value as i64);
    crate::bilateral_build::keep_out_with(&mut d, script, 1, lid, kr)?;
    d.fund(p.funds, &p.change_to);
    d.last(MARK_ENDER_PAY, &ender, "who gave it back", &p.change_to);
    d.payout(c.bond - MARK_ENDER_PAY + kq, &c.stater_key, "the stater's bond less what the ender is paid");
    d.finish()
}

// ---------------------------------------------------------------- several legs behind a reserve (build LEGS)

/// The script that applies a mark of `on` (and gives it back): `KpfBiApplyWithdrawBehind` of one leg,
/// `KpfBiApplyWithdrawLegsBehind` of several (docs/DESIGN-LAYOUT-W3.md, "As built, build LEGS").
pub fn apply_of(on: &Either) -> &'static str {
    if on.x.legs.len() >= 2 {
        "KpfBiApplyWithdrawLegsBehind"
    } else {
        "KpfBiApplyWithdrawBehind"
    }
}

/// A mark of several legs behind a reserve (docs/DESIGN-LAYOUT-W3.md, 3.3): `KpfBiStateLegsBehind.state` of a mark by
/// `side` that cuts leg `k` by `u` units (0: a plain mark), taking out `amount` (nothing or a payment; nothing for a
/// side behind) at the prices `a` (one a leg) of `t0` (the model's `Either::legs_parted_by`), the cut written in row
/// k's second chain. `shown` is the reserve behind, shown and written again as it is, where the gain it is asked is
/// beyond what the position holds (review IR5-3). Output 0 the statement, 1 the copy.
#[allow(clippy::too_many_arguments)]
pub fn part_legs_behind(lib: &[u8; 32], position: &OLive<Either>, script: &LibScript, side: i64, amount: i64, k: i64, u: i64, a: &[i64], t0: i64, shown: Option<&OLive<Reserve>>, p: Payer) -> Result<(OBuilt, Statement, PosWithdraw, Marked)> {
    let (st, tk, m) = position.s.legs_parted_by(side, amount, k, u, a, t0, position.value as i64, shown.map(|r| &r.s))?;
    Ok((state_behind_shown(lib, position, script, &st, &tk.said(), m.behind, m.gain.max(0), shown, p)?, st, tk, m))
}

/// A ticket's part on a position of several legs behind a reserve (docs/DESIGN-LAYOUT-W3.md, 4): the mark of `side`
/// at the prices `a` of `t0` by `stater` (any key) through the side's exit note `note` (the model's
/// `Either::legs_part_by`), the note's leg k cut to the units the fired level keeps, the note's fee its amount (out of
/// the side's margin, or of its reserve at the apply where it is behind); the note written again, so the ticket stands.
#[allow(clippy::too_many_arguments)]
pub fn ticket_part_legs_behind(lib: &[u8; 32], position: &OLive<Either>, note: &OLive<crate::exit::ExitNote>, script: &LibScript, side: i64, a: &[i64], t0: i64, stater: [u8; 32], shown: Option<&OLive<Reserve>>, p: Payer) -> Result<(OBuilt, Statement, PosWithdraw, Marked)> {
    let (st, tk, m) = position.s.legs_part_by(side, a, t0, position.value as i64, stater, &note.s, shown.map(|r| &r.s))?;
    Ok((state_behind_note(lib, position, script, &st, &tk.said(), m.behind, m.gain.max(0), shown, Some(note), p)?, st, tk, m))
}

/// A leg out of several legs behind a reserve (docs/DESIGN-LEG-OUT.md, 2): `KpfBiStateLegsBehind.state` of the side's
/// own mark that takes leg `k` out whole at the prices `a` (one a leg) of `t0`, taking out `amount` (nothing, or a
/// payment of the side in the position; nothing for a side behind), the model's `Either::legs_taken_out`. `shown` as
/// `part_legs_behind`'s. Output 0 the statement, 1 the copy.
#[allow(clippy::too_many_arguments)]
pub fn leg_out_behind(lib: &[u8; 32], position: &OLive<Either>, script: &LibScript, side: i64, amount: i64, k: i64, a: &[i64], t0: i64, shown: Option<&OLive<Reserve>>, p: Payer) -> Result<(OBuilt, Statement, PosWithdraw, Marked)> {
    let (st, tk, m) = position.s.legs_taken_out(side, amount, k, a, t0, position.value as i64, shown.map(|r| &r.s))?;
    Ok((state_behind_shown(lib, position, script, &st, &tk.said(), m.behind, m.gain.max(0), shown, p)?, st, tk, m))
}

/// A ticket's leg out on a position of several legs behind a reserve (docs/DESIGN-LEG-OUT.md, 2.3): the mark of `side`
/// at the prices `a` of `t0` by `stater` (any key) through the side's exit note `note` where a level that keeps nothing
/// fires or its time has come (the model's `Either::legs_out_by`), the note's leg k out whole, the note's fee its amount
/// (out of the side's margin, or of its reserve at the apply where it is behind); the note written again.
#[allow(clippy::too_many_arguments)]
pub fn ticket_out_legs_behind(lib: &[u8; 32], position: &OLive<Either>, note: &OLive<crate::exit::ExitNote>, script: &LibScript, side: i64, a: &[i64], t0: i64, stater: [u8; 32], shown: Option<&OLive<Reserve>>, p: Payer) -> Result<(OBuilt, Statement, PosWithdraw, Marked)> {
    let (st, tk, m) = position.s.legs_out_by(side, a, t0, position.value as i64, stater, &note.s, shown.map(|r| &r.s))?;
    Ok((state_behind_note(lib, position, script, &st, &tk.said(), m.behind, m.gain.max(0), shown, Some(note), p)?, st, tk, m))
}

/// `KpfBiApplyWithdrawLegsBehind.apply`: the mark `obj` (its trace `tk`) that stood on `on` (the position of several
/// legs as it binds it), with the reserve behind its side behind (input 2): applied, or the position given back where
/// the reserve does not pay (`either_legs::mark_applied_legs`). Output 0 the position, 1 the copy, 2 the reserve; the
/// stater's amount and bond the last, a part's payment to the side in the position before it. Its lock time is the
/// first time the mark could be applied (`mark_first`).
pub fn apply_mark_legs_behind(lib: &[u8; 32], obj: &OLive<Statement>, on: &Either, tk: &PosWithdraw, reserve: &OLive<Reserve>, script: &LibScript, p: Payer) -> Result<(OBuilt, MarkApplied)> {
    let ma = crate::either_legs::mark_applied_legs(on, tk, &obj.s, &reserve.s)?;
    Ok((apply_mark_legs_behind_as(lib, obj, on, tk, reserve, script, &ma, p)?, ma))
}

/// The same with what is written as given (a test's forgeries); `ma.row` the legs' rows packed, two bits a leg.
#[allow(clippy::too_many_arguments)]
pub fn apply_mark_legs_behind_as(lib: &[u8; 32], obj: &OLive<Statement>, on: &Either, tk: &PosWithdraw, reserve: &OLive<Reserve>, script: &LibScript, ma: &MarkApplied, p: Payer) -> Result<OBuilt> {
    let c = &obj.s;
    let rs = &reserve.s;
    if on.x.legs.len() < 2 {
        return invalid("a mark of several legs");
    }
    let mut d = ODraft::new(p.rate, FeeMode::Relay);
    let id = slot_in(&mut d, lib, obj, &c.hash(), 1, 0, "mark", 0)?;
    let who: Vec<u8> = [0i64, 2, 2].iter().flat_map(|w| sm8(*w)).collect();
    // (Its legs one after the other, 111 bytes each or 129 with a holding fee and its clock: the mask says which.)
    let legs: Vec<u8> = (0..on.x.legs.len()).flat_map(|i| on.x.leg_bytes_at(i)).collect();
    let args = vec![bv(who), bv(sm8(0).to_vec()), iv(pinned::kit().object_len() as i64), bv(on.x.terms()), bv(legs), iv(fee_mask_of(&on.x.fees)), bv(on.moving()), iv(c.kind), iv(c.t0), bv(tk.said()), bv(c.outs.bytes()), iv(c.bond), bv(c.stater_key.to_vec()), iv(c.max_delay), iv(c.held), bv(rs.terms()), bv(rs.rows_bytes()), bv(rs.books_head()), bv(rs.moving()), iv(ma.row as i64)];
    let (_, lid) = copy_in(&mut d, lib, script, "KpfBiApplyWithdrawLegsBehind", "apply", args)?;
    slot_in(&mut d, lib, reserve, &rs.hash(), 1, 1, "reserve", 0)?;
    d.lock(mark_first(c, obj.daa as i64).max(0) as u64);
    let to = if ma.whole { c.outs.list()[0].to } else { ma.position.hash() };
    d.out(ma.value as u64, hash_spk(lib, &to), Some((0, id)), if ma.whole { "the position, marked" } else { "the position, given back" }, None);
    // (Decision 206: of what an answer kept of the disputer's bond, a quarter of the bond to the stater, the rest to
    // the copy.)
    let (kq, kr) = c.kept_split(obj.value as i64);
    crate::bilateral_build::keep_out_with(&mut d, script, 1, lid, kr)?;
    let rv = (reserve.value as i64).checked_add(ma.moved).filter(|v| *v >= 0).ok_or_else(|| Error::Invalid("what the reserve would hold is beyond what is counted".into()))?;
    d.out(rv as u64, hash_spk(lib, &ma.reserve.hash()), Some((0, id)), "reserve", None);
    d.fund(p.funds, &p.change_to);
    // (Review IR19-2: a part of the side behind pays the side in the position its margin on the cut units, the
    // statement's second entry, at the one before the last.)
    match c.outs.list().get(1).filter(|_| ma.whole) {
        Some(o) => {
            d.last(o.value, &o.to, "the side in the position's margin on the cut units", &p.change_to);
            d.payout(ma.to_stater + kq, &c.stater_key, "the stater's amount and bond");
        }
        None => {
            d.last(ma.to_stater + kq, &c.stater_key, "the stater's amount and bond", &p.change_to);
        }
    }
    d.finish()
}

/// `KpfBiAnswerPriceBehind.answer` (one leg) or `KpfBiAnswerPriceLegsBehind.answer` (several): the point 2i (the price
/// of row i, its leg's) of a disputed end on `on`, answered by a citation (input 2). The verdict is the note's band's
/// (`thin::price_verdict`, review IR13-11): refused where the note proves neither (`thin::NEITHER`), unless `force`
/// asks one.
#[allow(clippy::too_many_arguments)]
pub fn answer_price_behind(lib: &[u8; 32], obj: &OLive<Pointed>, on: &Either, tk: &PosWithdraw, script: &LibScript, cite: (&LibScript, &crate::thin_build::Cited), rkey: [u8; 32], p: Payer, force: Option<bool>) -> Result<(OBuilt, bool)> {
    answer_price_behind_at(lib, obj, on, tk, script, cite, obj.s.point, rkey, p, force)
}

/// `answer_price_behind` of the price point `at`, which may be another point than the one disputed: then answered
/// WRONG alone.
#[allow(clippy::too_many_arguments)]
pub fn answer_price_behind_at(lib: &[u8; 32], obj: &OLive<Pointed>, on: &Either, tk: &PosWithdraw, script: &LibScript, cite: (&LibScript, &crate::thin_build::Cited), at: i64, rkey: [u8; 32], p: Payer, force: Option<bool>) -> Result<(OBuilt, bool)> {
    point_of(obj, on, tk)?;
    let q = &obj.s;
    let c = &q.st;
    let i = (at / 2) as usize;
    if at % 2 != 0 || i == 0 || i > tk.rows.len() || tk.rows.len() != on.x.legs.len() {
        return invalid("the price of row i, a row a leg, is the point 2i");
    }
    let (l, nt) = (&on.x.legs[i - 1], &cite.1.note);
    let prev = on.x.chain_before(i - 1);
    if nt.committee != l.committee || nt.market != l.market || nt.t0 != c.t0 {
        return invalid("the citation is not of the leg's committee and market and the statement's time");
    }
    // (One-sided, docs/DESIGN-IR-CORRECTIONS.md E5: within g against the stater, within the citation's spread in its
    // favour; of every price of the note's band, review IR13-11. A row whose chain is not the row before's is wrong.)
    let before_g = if i >= 2 { tk.rows[i - 2].g } else { [0; 32] };
    let right = match force {
        Some(v) => v,
        None if prev != before_g => false,
        None => nt.verdict(l, tk.rows[i - 1].a, on.x.t.g_bps, crate::thin::stater_favours_up(&c.stater_key, &on.x.a_key, &on.x.b_key, l)).ok_or_else(|| Error::Invalid(crate::thin::NEITHER.into()))?,
    };
    if at != q.point && right && force.is_none() {
        return invalid("a point other than the one disputed is answered only where it is wrong");
    }
    let mut d = ODraft::new(p.rate, FeeMode::Relay);
    let id = slot_in(&mut d, lib, obj, &q.hash(), 1, 0, "disputed statement", 0)?;
    let who: Vec<u8> = [0i64, 2, 2].iter().flat_map(|w| sm8(*w)).collect();
    let mut args = vec![bv(who), bv(sm8(0).to_vec()), iv(pinned::kit().object_len() as i64), bv(on.x.terms()), bv(on.x.legs_root().to_vec()), bv(on.moving()), iv(c.kind)];
    args.extend(point_args(q, tk.said(), at, rkey, right));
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
    if at < 1 || at % 2 != 1 || i > tk.rows.len() {
        return invalid("a row is the point 2i - 1, of a leg and a row of the trace");
    }
    // (Review IR26-4: opened by the position's chain that hashes to the row's, whatever its place, as
    // `bilateral_cmds::opening_bilateral`; the leg of its place where none does.)
    let g = tk.rows[i - 1].g;
    let k = (0..on.x.legs.len()).find(|k| on.x.chain_before(k + 1) == g).unwrap_or(i - 1);
    if k >= on.x.legs.len() {
        return invalid("a row is the point 2i - 1, of a leg and a row of the trace");
    }
    let (l, f) = (on.x.legs[k], on.x.fee_of(k).ok_or_else(|| Error::Invalid("the leg carries no holding fee: KpfStmtAnswerRow answers its row".into()))?);
    let prev = on.x.chain_before(k);
    let before = if i == 1 { crate::thin::Row::ZERO } else { tk.rows[i - 2] };
    let leave = (tk.skip == i as i64).then(|| tk.leave.unwrap_or((crate::reserve::Head::EMPTY, 0)));
    let right = match (force, crate::bilateral::fee_row_judged_cut(&prev, &l, &f, &before, &tk.rows[i - 1], leave, tk.cut_at(i - 1), c.t0)) {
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
/// carries one. A small payment is filled up out of the sender's coin (`filled_up`).
#[allow(clippy::too_many_arguments)]
pub fn apply_behind_fees_as(lib: &[u8; 32], reserve: &OLive<Reserve>, note: &OLive<EitherNote>, legs: &[XLeg], fees: &[Option<HoldingFee>], a: &Applied, script: &LibScript, p: Payer) -> Result<OBuilt> {
    filled_up(a.to_key, |pay| apply_behind_paying(lib, reserve, note, legs, fees, a, pay, script, &p))
}

#[allow(clippy::too_many_arguments)]
fn apply_behind_paying(lib: &[u8; 32], reserve: &OLive<Reserve>, note: &OLive<EitherNote>, legs: &[XLeg], fees: &[Option<HoldingFee>], a: &Applied, pay: i64, script: &LibScript, p: &Payer) -> Result<OBuilt> {
    let s = &reserve.s;
    let n = &note.s;
    let mut d = ODraft::new(p.rate, FeeMode::Relay);
    let id = slot_in(&mut d, lib, reserve, &s.hash(), 1, 0, "reserve", 0)?;
    let who: Vec<u8> = [0i64, 2, 2].iter().flat_map(|w| sm8(*w)).collect();
    // (A note with no leg shows its root in the place of its leg: a claim's, or nothing for coins. Rebuild D.)
    let shown = if legs.is_empty() { n.root.to_vec() } else { legs_bytes(legs, fees) };
    let mut args = vec![bv(who), bv(sm8(0).to_vec()), iv(pinned::kit().object_len() as i64), bv(s.terms()), bv(s.rows_bytes()), bv(s.books_head()), bv(s.moving()), bv(shown)];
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
    if pay > 0 {
        d.last(pay, &n.key, "what the reserve pays", &p.change_to);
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

/// `KpfResWithdrawBilateral.back`: a called reserve (input 0) brought back by anyone, or its call given its time (the
/// model's `back_next`: the reserve returned is called still, and `called` its landing); output 0 the reserve, 1 the copy.
pub fn back_behind(lib: &[u8; 32], reserve: &OLive<Reserve>, script: &LibScript, p: Payer) -> Result<(OBuilt, Reserve)> {
    let next = back_next(&reserve.s, reserve.daa as i64)?;
    Ok((back_behind_as(lib, reserve, script, &next, p)?, next))
}

/// The same, the reserve after as given (a test's forgeries).
pub fn back_behind_as(lib: &[u8; 32], reserve: &OLive<Reserve>, script: &LibScript, next: &Reserve, p: Payer) -> Result<OBuilt> {
    let s = &reserve.s;
    let mut d = ODraft::new(p.rate, FeeMode::Relay);
    let id = slot_in(&mut d, lib, reserve, &s.hash(), 1, 0, "reserve", 0)?;
    let mut args = head(0);
    args.extend([bv(s.terms()), bv(crate::committee::blake2b(&s.rows_bytes()).to_vec()), bv(s.books_head()), bv(s.moving()), iv(if s.called == CALLED { reserve.daa as i64 } else { 0 })]);
    d.lock(back_from(s) as u64);
    let (_, lid) = copy_in(&mut d, lib, script, "KpfResWithdrawBilateral", "back", args)?;
    d.out(reserve.value, hash_spk(lib, &next.hash()), Some((0, id)), "reserve", None);
    keep_out(&mut d, script, 1, lid)?;
    d.fund(p.funds, &p.change_to);
    d.finish()
}

/// `KpfResCallPayBilateral.pay`: the claim (input 2) of the called reserve (input 0) paid its share. Output 0 the
/// reserve, 1 the copy, then the note of coins to a payee reserve, then the claim again; a key is paid at the last
/// output.
pub fn call_pay_behind(lib: &[u8; 32], reserve: &OLive<Reserve>, claim: &OLive<EitherNote>, script: &LibScript, p: Payer) -> Result<(OBuilt, SharePaid)> {
    call_pay_behind_at(lib, reserve, claim, script, 0, None, p)
}

/// `call_pay_behind` where the reserve and the claim are `age` DAA old (`either::share_paid_at`): a claim to a reserve
/// whose part is below a note's least is swept at thirty days even where that reserve is still owed, the transaction
/// asking that age of both (review IR1-5), and only where that payee alone owes the reserve: `counter`, the payee's
/// own claim to this reserve, is shown at place 2 (input 3), as old, and written again as it is (review IR4-1).
pub fn call_pay_behind_at(lib: &[u8; 32], reserve: &OLive<Reserve>, claim: &OLive<EitherNote>, script: &LibScript, age: i64, counter: Option<&OLive<EitherNote>>, p: Payer) -> Result<(OBuilt, SharePaid)> {
    let sp = share_paid_at(&reserve.s, &claim.s, claim.value as i64, age, counter.map(|c| &c.s))?;
    let shown = if sp.counter.is_some() { counter } else { None };
    Ok((call_pay_behind_shown(lib, reserve, claim, script, &sp, shown, p)?, sp))
}

/// `KpfResCallPayBilateral.pay` ended by the claim's key (`either::share_ended`): its part with its own coins, the rest
/// written off. The transaction is signed by that key.
pub fn call_end_claim_behind(lib: &[u8; 32], reserve: &OLive<Reserve>, claim: &OLive<EitherNote>, script: &LibScript, p: Payer) -> Result<(OBuilt, SharePaid)> {
    let sp = share_ended(&reserve.s, &claim.s, claim.value as i64)?;
    if claim.s.side + sp.paid == claim.s.asked {
        return invalid("the claim is whole with its part: it is paid, not ended (`call_pay_behind`)");
    }
    Ok((call_pay_behind_as(lib, reserve, claim, script, &sp, p)?, sp))
}

/// The same, of what is written as given (a test's forgeries).
pub fn call_pay_behind_as(lib: &[u8; 32], reserve: &OLive<Reserve>, claim: &OLive<EitherNote>, script: &LibScript, sp: &SharePaid, p: Payer) -> Result<OBuilt> {
    call_pay_behind_shown(lib, reserve, claim, script, sp, None, p)
}

/// `call_pay_behind_as` with the payee's claim to the reserve shown at place 2 (input 3) and written again as it is,
/// after the payee's coins (review IR4-1); `None`: place 2 repeats the claim's.
pub fn call_pay_behind_shown(lib: &[u8; 32], reserve: &OLive<Reserve>, claim: &OLive<EitherNote>, script: &LibScript, sp: &SharePaid, counter: Option<&OLive<EitherNote>>, p: Payer) -> Result<OBuilt> {
    let s = &reserve.s;
    let c = &claim.s;
    let mut d = ODraft::new(p.rate, FeeMode::Relay);
    // (The age the pay asks of the reserve and the claim: thirty days where a claim to a reserve is swept while that
    // reserve is still owed, review IR1-5; else nothing.)
    let age = sp.age.max(0);
    let id = slot_in(&mut d, lib, reserve, &s.hash(), 1, 0, "reserve", age as u64)?;
    let who: Vec<u8> = [0i64, 2, if counter.is_some() { 3 } else { 2 }].iter().flat_map(|w| sm8(*w)).collect();
    // (Ended by its key where it signs: review T41-6. The sweep signs nothing.)
    let sig = if sp.by_key { Arg::Sig(c.key) } else { bv(vec![0; 65]) };
    let dn = counter.map(|x| x.s).unwrap_or(EitherNote { sid: NONE, root: NONE, side: 0, payee: NONE, key: NONE, asked: 0 });
    let args = vec![bv(who), bv(sm8(age).to_vec()), iv(pinned::kit().object_len() as i64), bv(s.terms()), bv(s.rows_bytes()), bv(s.books_head()), bv(s.moving()), iv(c.side), bv(c.payee.to_vec()), bv(c.key.to_vec()), iv(c.asked), bv(c.root.to_vec()), iv(dn.side), bv(dn.key.to_vec()), iv(dn.asked), bv(dn.root.to_vec()), sig];
    let (_, lid) = copy_in(&mut d, lib, script, "KpfResCallPayBilateral", "pay", args)?;
    slot_in(&mut d, lib, claim, &c.hash(), 1, 1, "claim", age as u64)?;
    if let Some(x) = counter {
        slot_in(&mut d, lib, x, &x.s.hash(), 1, 2, "the payee's claim to the reserve", age as u64)?;
    }
    d.out(reserve.value.saturating_sub(sp.paid as u64), hash_spk(lib, &sp.reserve.hash()), Some((0, id)), "reserve", None);
    keep_out(&mut d, script, 1, lid)?;
    if let Some((n, v)) = &sp.coins {
        d.out(*v as u64, hash_spk(lib, &n.hash()), Some((0, id)), "the payee's coins", None);
    }
    if let Some(n) = &sp.again {
        d.out(claim.value, hash_spk(lib, &n.hash()), Some((0, id)), "the claim again", None);
    }
    if let Some(x) = counter {
        d.out(x.value, hash_spk(lib, &x.s.hash()), Some((0, id)), "the payee's claim to the reserve, as it is", None);
    }
    d.fund(p.funds, &p.change_to);
    if sp.to_key > 0 {
        d.last(sp.to_key, &c.key, "the claim's share", &p.change_to);
    }
    d.finish()
}

/// The signature of the side that stays, where a hand-over or a taking changes the side's backing (a leaver behind a
/// reserve: review T40-1); else 65 bytes of nothing, which the script does not read.
pub fn stayer_sig(a: &Either, side: i64) -> Result<Arg> {
    if a.backing_changes(side, false) {
        Ok(Arg::Sig(a.x.key_of(3 - side).ok_or_else(|| Error::Invalid("a side is 1 (A) or 2 (B)".into()))?))
    } else {
        Ok(bv(vec![0; 65]))
    }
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
    let note = position.s.closed_both(ns, asked)?;
    Ok((close_both_behind_as(lib, position, script, ns, asked, note_value, to_a, to_b, p)?, note))
}

/// The same, what the note asks not checked (a test's forgeries): the script judges the note written.
#[allow(clippy::too_many_arguments)]
pub fn close_both_behind_as(lib: &[u8; 32], position: &OLive<Either>, script: &LibScript, ns: i64, asked: i64, note_value: i64, to_a: i64, to_b: i64, p: Payer) -> Result<OBuilt> {
    let a = &position.s;
    if (ns != crate::cross::SIDE_A && ns != crate::cross::SIDE_B) || !a.behind(ns) || asked < 0 {
        return invalid("a close by both writes the note of a side behind, asking nothing or more");
    }
    let o = 3 - ns;
    let key = a.x.key_of(o).ok_or_else(|| Error::Invalid("a position has two keys".into()))?;
    let note = EitherNote { sid: a.sid_of(ns), root: a.x.legs_root(), side: ns, payee: a.sid_of(o), key, asked };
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
    args.extend([bv(a.fixed_shown()), bv(a.moving()), iv(ns), Arg::Sig(a.x.a_key), Arg::Sig(a.x.b_key)]);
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
    d.finish()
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
    Ok((merge_behind_as(lib, p1, p2, script, by, &one, &back, p)?, one))
}

/// `merge_behind` writing `one` and paying `back` as given (a test's forgeries of what the script refuses).
#[allow(clippy::too_many_arguments)]
pub fn merge_behind_as(lib: &[u8; 32], p1: &OLive<Either>, p2: &OLive<Either>, script: &LibScript, by: By, one: &Either, back: &[([u8; 32], i64)], p: Payer) -> Result<OBuilt> {
    let f = p.funds.iter().enumerate().max_by_key(|(_, c)| c.daa).map(|(i, _)| i as i64 + 3).unwrap_or(0);
    let (a, b) = (&p1.s, &p2.s);
    let mut d = ODraft::new(p.rate, FeeMode::Relay);
    let id = slot_in(&mut d, lib, p1, &a.hash(), 1, 0, "first position", 0)?;
    let who: Vec<u8> = [0i64, 2, 2].iter().flat_map(|w| sm8(*w)).collect();
    // (Each position by all its legs: docs/DESIGN-LAYOUT-W3.md, "STEP-LEGS", SL.4.)
    let args = vec![bv(who), bv(sm8(0).to_vec()), iv(pinned::kit().object_len() as i64), bv(a.x.terms()), bv(a.x.legs.iter().flat_map(leg_bytes).collect()), bv(a.moving()), bv(b.x.legs.iter().flat_map(leg_bytes).collect()), bv(b.moving()), iv(f), sig_or_none(by.a_signs(), a.x.a_key), sig_or_none(by.b_signs(), a.x.b_key)];
    let (_, lid) = copy_in(&mut d, lib, script, "KpfBiMergeBehind", "merge", args)?;
    slot_in(&mut d, lib, p2, &b.hash(), 1, 2, "second position", 0)?;
    let paid: i64 = back.iter().map(|(_, v)| *v).sum();
    d.out(p1.value + p2.value - paid as u64, hash_spk(lib, &one.hash()), Some((0, id)), "position", None);
    keep_out(&mut d, script, 1, lid)?;
    d.fund(p.funds, &p.change_to);
    match back {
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
    d.finish()
}

/// `KpfBiMergeHoldingFeeBehind.merge`: `merge_behind` of two positions of which one carries the count's flag of a
/// holding fee (`Either::merged_fee`), both keys signing; each shown by its legs and their mask.
pub fn merge_behind_fee(lib: &[u8; 32], p1: &OLive<Either>, p2: &OLive<Either>, script: &LibScript, p: Payer) -> Result<(OBuilt, Either)> {
    let f_landed = p.funds.iter().map(|f| f.daa as i64).max().unwrap_or(0);
    let (one, back) = Either::merged_fee(&p1.s, p1.value as i64, p1.daa as i64, &p2.s, p2.value as i64, p2.daa as i64, f_landed)?;
    Ok((merge_behind_fee_as(lib, p1, p2, script, &one, &back, p)?, one))
}

/// `merge_behind_fee` writing `one` and paying `back` as given (a test's forgeries of what the script refuses).
pub fn merge_behind_fee_as(lib: &[u8; 32], p1: &OLive<Either>, p2: &OLive<Either>, script: &LibScript, one: &Either, back: &[([u8; 32], i64)], p: Payer) -> Result<OBuilt> {
    let f = p.funds.iter().enumerate().max_by_key(|(_, c)| c.daa).map(|(i, _)| i as i64 + 3).unwrap_or(0);
    let (a, b) = (&p1.s, &p2.s);
    let mut d = ODraft::new(p.rate, FeeMode::Relay);
    let id = slot_in(&mut d, lib, p1, &a.hash(), 1, 0, "first position", 0)?;
    let who: Vec<u8> = [0i64, 2, 2].iter().flat_map(|w| sm8(*w)).collect();
    let args = vec![bv(who), bv(sm8(0).to_vec()), iv(pinned::kit().object_len() as i64), bv(a.x.terms()), bv(legs_bytes(&a.x.legs, &a.fees())), iv(fee_mask_of(&a.fees())), bv(a.moving()), bv(legs_bytes(&b.x.legs, &b.fees())), iv(fee_mask_of(&b.fees())), bv(b.moving()), iv(f), Arg::Sig(a.x.a_key), Arg::Sig(a.x.b_key)];
    let (_, lid) = copy_in(&mut d, lib, script, "KpfBiMergeHoldingFeeBehind", "merge", args)?;
    slot_in(&mut d, lib, p2, &b.hash(), 1, 2, "second position", 0)?;
    let paid: i64 = back.iter().map(|(_, v)| *v).sum();
    d.out(p1.value + p2.value - paid as u64, hash_spk(lib, &one.hash()), Some((0, id)), "position", None);
    keep_out(&mut d, script, 1, lid)?;
    d.fund(p.funds, &p.change_to);
    match back {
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
    d.finish()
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

// ---------------------------------------------------------------- a hand-over and an offered side

/// What a hand-over or a taking writes under the id, in its order (the position, the leaver behind's note and its
/// reserve as it was), laid in the places that are not the copies' (`copies`: index, script, id), plain fillers
/// between where a copy's place is further on.
fn lay(d: &mut ODraft, lib: &[u8; 32], idp: Hash, copies: &[(usize, LibScript, Hash)], under: Vec<(u64, [u8; 32], &str)>, filler_to: &[u8; 32]) -> Result<()> {
    let mut under: std::collections::VecDeque<(u64, [u8; 32], &str)> = under.into();
    let last = copies.iter().map(|(i, _, _)| *i).max().unwrap_or(0);
    for i in 0..=last {
        if let Some((_, s, l)) = copies.iter().find(|(c, _, _)| *c == i) {
            keep_out(d, s, i, *l)?;
        } else if let Some((v, h, label)) = under.pop_front() {
            d.out(v, hash_spk(lib, &h), Some((0, idp)), label, None);
        } else {
            d.payout(crate::bilateral::PAY_MIN, filler_to, "a filler");
        }
    }
    while let Some((v, h, label)) = under.pop_front() {
        d.out(v, hash_spk(lib, &h), Some((0, idp)), label, None);
    }
    Ok(())
}

/// What `KpfBiHandOverBehind` and `KpfOfferTakeBehind` are shown of a leaver's reserve (`res`): its terms, its four rows,
/// its ledger's head and its moving part, 750 bytes; nothing where the leaver is in the position.
pub fn leaver_shown(r: Option<&OLive<Reserve>>) -> Vec<u8> {
    r.map(|r| [r.s.terms(), r.s.rows_bytes(), r.s.books_head(), r.s.moving()].concat()).unwrap_or_default()
}

/// The leaver's reserve where the side is behind (`leaver_lets_go`), or nothing where it is in the position.
fn leaver_of<'a>(a: &Either, side: i64, leaver: Option<&'a OLive<Reserve>>) -> Result<Option<&'a OLive<Reserve>>> {
    if !a.behind(side) {
        return Ok(None);
    }
    let r = leaver.ok_or_else(|| Error::Invalid("a leaver behind shows its reserve: it hands its side over only where that reserve holds what its owner's withdrawal keeps (or the plain form: it closes, and the newcomer enters)".into()))?;
    leaver_lets_go(&r.s, a.sid_of(side))?;
    Ok(Some(r))
}

/// `KpfBiHandOverBehind.handOver`, or of a leaver in the position `KpfBiHandOver.handOver` (`Either::hand_over_by`): `side` of the position (input 0) handed to `to`, a newcomer in the position, bringing
/// `margin` where the leaver is behind; a leaver behind is paid `paid` into its reserve's note, a leaver in the position
/// `price` beside (plain coins, its own output). Both keys sign; the newcomer funds. A leaver behind shows its reserve
/// (`leaver`, the last input of the id, written again as it was): it hands its side over only where that reserve holds
/// what its owner's withdrawal keeps (`leaver_lets_go`). A newcomer behind a reserve does not take a side by hand-over
/// (rebuild D, docs/DESIGN-RESERVE-SOUND.md 4.6): the leaver closes and the newcomer enters by a match. Returns the
/// transaction and what the model writes.
#[allow(clippy::too_many_arguments)]
pub fn hand_over_behind(lib: &[u8; 32], position: &OLive<Either>, script: &LibScript, side: i64, to: [u8; 32], leaver: Option<&OLive<Reserve>>, margin: i64, paid: i64, price: i64, p: Payer) -> Result<(OBuilt, Handed)> {
    let a = &position.s;
    let leaver = leaver_of(a, side, leaver)?;
    let first = 2 + leaver.is_some() as usize;
    let t = a.x.time_of(side).ok_or_else(|| Error::Invalid("a side is 1 (A) or 2 (B)".into()))?;
    let f = crate::bilateral_build::landed_at_or_after(t, position.daa, p.funds, first)?;
    let f_landed = if f == 0 { position.daa } else { p.funds[f as usize - first].daa };
    let h = a.handed(side, to, NONE, margin, paid, position.daa as i64, f_landed as i64, position.value as i64)?;
    if price < 0 || (a.behind(side) && price != 0) {
        return invalid("what the newcomer pays a leaver in the position beside is not below zero; a leaver behind is paid into its reserve (`paid`)");
    }
    let b = hand_over_behind_as(lib, position, script, side, to, leaver, margin, paid, price, &h, f, p)?;
    Ok((b, h))
}

/// The same with what is written as given (a test's forgeries), the input shown landed at `f`: nothing is checked here.
#[allow(clippy::too_many_arguments)]
pub fn hand_over_behind_as(lib: &[u8; 32], position: &OLive<Either>, script: &LibScript, side: i64, to: [u8; 32], leaver: Option<&OLive<Reserve>>, margin: i64, paid: i64, price: i64, h: &Handed, f: i64, p: Payer) -> Result<OBuilt> {
    let a = &position.s;
    let leaver_key = a.x.key_of(side).ok_or_else(|| Error::Invalid("a position has two keys".into()))?;
    let mut d = ODraft::new(p.rate, FeeMode::Relay);
    let idp = slot_in(&mut d, lib, position, &a.hash(), 1, 0, "position", 0)?;
    // (The leaver's reserve, where it is shown, is the last input.)
    let jr = if leaver.is_some() { 2i64 } else { 0 };
    let mut args = vec![bv([0i64, jr, jr].iter().flat_map(|w| sm8(*w)).collect()), bv(sm8(0).to_vec()), iv(pinned::kit().object_len() as i64)];
    if a.behind(side) {
        let form = [a.x.terms(), a.x.legs_root().to_vec()].concat();
        args.extend([bv(form), bv(a.moving()), iv(side), bv(to.to_vec()), iv(margin), iv(paid), iv(f), bv(leaver_shown(leaver)), Arg::Sig(leaver_key), Arg::Sig(to), stayer_sig(a, side)?]);
    } else {
        args.extend([bv(a.fixed().to_vec()), bv(a.moving()), iv(side), bv(to.to_vec()), iv(f), Arg::Sig(leaver_key), Arg::Sig(to)]);
    }
    let (_, lid) = copy_in(&mut d, lib, script, a.hand_over_by(side), "handOver", args)?;
    let copies = vec![(1usize, script.clone(), lid)];
    let mut under = vec![(h.value as u64, h.position.hash(), "position")];
    if let Some((n, v)) = h.note {
        under.push((v as u64, n.hash(), "the leaver's note"));
    }
    if let Some(r) = leaver {
        under.push((r.value, r.s.hash(), "the leaver's reserve, as it was"));
    }
    if let Some(r) = leaver {
        slot_in(&mut d, lib, r, &r.s.hash(), 1, 1, "the leaver's reserve", 0)?;
    }
    lay(&mut d, lib, idp, &copies, under, &p.change_to)?;
    d.fund(p.funds, &p.change_to);
    let pay = h.to_leaver + price;
    if pay > 0 {
        d.last(pay, &leaver_key, "the leaver: its margin back, and what the newcomer pays it", &p.change_to);
    }
    d.finish()
}

/// `KpfOfferTakeBehind.take`, or of a leaver in the position `KpfOfferTakeBilateral.take` (`Either::offer_take_by`): the side `note` offers of the position (input 0; the note at input 2) taken by `n`, a
/// newcomer in the position adding `delta`. The newcomer signs alone and funds. The leaver is paid the price, the
/// margin above the base and the note's coins less the gift: into its reserve's note where it is behind, at the last
/// output where it is in the position. A leaver behind has its reserve shown (`leaver`, the last input of the id,
/// written again as it was): its side is taken only where that reserve holds what its owner's withdrawal keeps
/// (`leaver_lets_go`). A newcomer behind a reserve does not take an offered side (rebuild D, 4.6). Returns the
/// transaction and what the model writes.
#[allow(clippy::too_many_arguments)]
pub fn offer_take_behind(lib: &[u8; 32], position: &OLive<Either>, note: &OLive<BilateralOffer>, script: &LibScript, n: [u8; 32], leaver: Option<&OLive<Reserve>>, delta: i64, p: Payer) -> Result<(OBuilt, Handed)> {
    let (a, o) = (&position.s, &note.s);
    let leaver = leaver_of(a, o.side, leaver)?;
    let first = 3 + leaver.is_some() as usize;
    let t = a.x.time_of(o.side).ok_or_else(|| Error::Invalid("a side is 1 (A) or 2 (B)".into()))?;
    let f = crate::bilateral_build::landed_at_or_after(t, position.daa, p.funds, first)?;
    let f_landed = if f == 0 { position.daa } else { p.funds[f as usize - first].daa };
    let h = a.offer_taken(o, n, NONE, delta, position.daa as i64, f_landed as i64, position.value as i64, note.value as i64)?;
    let mut d = ODraft::new(p.rate, FeeMode::Relay);
    let idp = slot_in(&mut d, lib, position, &a.hash(), 1, 0, "position", 0)?;
    // (The leaver's reserve, where it is shown, is the last input.)
    let jr = if leaver.is_some() { 3i64 } else { 2 };
    let who: Vec<u8> = [0i64, 2, jr].iter().flat_map(|w| sm8(*w)).collect();
    let behind = a.behind(o.side);
    let first_arg = if behind { [a.x.terms(), a.x.legs_root().to_vec()].concat() } else { a.fixed().to_vec() };
    let mut args = vec![bv(who), bv(sm8(0).to_vec()), iv(pinned::kit().object_len() as i64), bv(first_arg), bv(a.moving())];
    args.extend([iv(o.side), iv(o.base), iv(o.price), iv(o.gift), bv(o.to.to_vec()), iv(o.expiry), iv(delta), bv(n.to_vec()), iv(f)]);
    if behind {
        args.extend([bv(leaver_shown(leaver)), Arg::Sig(n), stayer_sig(a, o.side)?]);
    } else {
        args.push(Arg::Sig(n));
    }
    let (_, lid) = copy_in(&mut d, lib, script, a.offer_take_by(o.side), "take", args)?;
    slot_in(&mut d, lib, note, &o.hash(), 1, 1, "offered side", 0)?;
    let copies = vec![(1usize, script.clone(), lid)];
    let mut under = vec![(h.value as u64, h.position.hash(), "position")];
    if let Some((x, v)) = h.note {
        under.push((v as u64, x.hash(), "the leaver's note"));
    }
    if let Some(r) = leaver {
        under.push((r.value, r.s.hash(), "the leaver's reserve, as it was"));
    }
    if let Some(r) = leaver {
        slot_in(&mut d, lib, r, &r.s.hash(), 1, 2, "the leaver's reserve", 0)?;
    }
    lay(&mut d, lib, idp, &copies, under, &p.change_to)?;
    d.fund(p.funds, &p.change_to);
    if h.to_leaver > 0 {
        d.last(h.to_leaver, &o.key, "the leaver: the price, the margin added since the offer and the note's coins less the gift", &p.change_to);
    }
    Ok((d.finish()?, h))
}
