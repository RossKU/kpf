//! One exit, with stops anyone executes (docs/DESIGN-EXIT-ONE.md, second writing; its "As built" section holds): the
//! model of the exit note, the user's ticket of a position side.
//!
//! The ticket is the offer note that exists (`KpfOfferPlaceBilateral`, tag 31) addressed to a mark no key signs for, so
//! that no take passes and no new script places, cancels or refunds it (2.1):
//!
//! | Field | In an exit note |
//! |---|---|
//! | `h` | `hu`, the user's side: `blake2b(push(fixed) + i9(T) [+ push(sid)] + moving[138..156] + i9(k) + i9(uLo) + i9(uHi))`, `push(sid)` on the 249 form (2.2; docs/DESIGN-LAYOUT-W3.md, 4.2) |
//! | `key`, `side` | the user's key and side |
//! | `base`, `price` | `lo` and `hi`: anyone may close the side at a stated price at or below `lo (1 - g/2)`, or at or above `hi (1 + g/2)`; 0 for none |
//! | `gift` | the fee F, paid to whoever executes it, out of the side's own share, when the close is applied |
//! | `to` | `EXIT_MARK` (24 bytes) and `after` (8 bytes): from grid time `after` anyone may close at the market; 0 for never |
//! | `expiry` | 0: refunded by anyone only after ninety idle days, and the tool renews it before |
//! | its coins | the user's own: written again by an execution, back to the user at a cancel or a `replace` (1 KAS by default, so that its storage mass is 40,000 grams) |
//!
//! `T` is the user's own side time (166 of A, 175 of B), `fixed` the position's fixed part, `sid` the reserve behind
//! the user's side or 32 zero bytes, `moving[138..156]` the position's birth (two numbers with their pushes), `k` the
//! leg the ticket reads and cuts (1 to the legs), `uLo` and `uHi` the units each level closes (nothing: the whole; else a
//! part of leg k by them: docs/DESIGN-LAYOUT-W3.md, 4). Nothing of the counterparty is bound: its key, time, margin and
//! reserve, the position cooldown and both margins move freely under a live ticket. k, uLo and uHi are in `h` alone:
//! the transaction that places a ticket carries them in its payload (`ticket_payload`), so that anyone reads them.
//!
//! As corrected after review IR14 (docs/DESIGN-EXIT-ONE.md, "As built, the corrections of review IR14"): an execution
//! spends the note and writes it again as it was, and the fee is the note's `gift`, paid out of the side's own share
//! when the close is applied. A failed execution (voided, answered wrong, lapsed) so moves nothing of the user's: the
//! position comes back as it was and the ticket stands.

use crate::bilateral::{Bilateral, BilateralOffer, NOTE_MIN, PAY_MIN};
use crate::either::BEHIND_LEAST;
use crate::committee::blake2b;
use crate::cross::{SIDE_A, SIDE_B};
use crate::either::Either;
use crate::error::{Error, Result};
use crate::oracle_build::{OBuilt, ODraft, OPartial};
use crate::state::{sm8, BPS, LONG};
use crate::tx::{FeeMode, KeyUtxo};
use kaspa_consensus_core::tx::{Transaction, UtxoEntry};
use kaspa_consensus_core::Hash;

/// What the mark is the hash of: `EXIT_MARK` is its first 24 bytes (2.1).
pub const EXIT_MARK_PREIMAGE: &[u8] = b"kpf exit note 1";

/// The fee the tool writes where none is said: 0.2 KAS (2.7), within `fee_cap` of the side's bond.
pub const EXIT_FEE_DEFAULT: i64 = NOTE_MIN;

/// What a ticket holds where the tool is not told: 1 KAS, the user's own coins (review IR14-5). A note under a covenant
/// is two storage units, so it weighs 4 x 10^12 / v grams: 40,000 at 1 KAS against 200,000 at 0.2, and a block's storage
/// mass takes nine tickets of 1 KAS in one `placeMany` where it took two of 0.2.
pub const TICKET_VALUE_DEFAULT: i64 = 100_000_000;

/// The most fee a side behind a reserve pays out of what its end's note brings its reserve: the least a side behind
/// holds in the position, less what the reserve's apply keeps (`KpfBiAnswerCloseBehind`).
pub const BEHIND_FEE_MAX: i64 = BEHIND_LEAST - NOTE_MIN;

/// The first 24 bytes of `blake2b("kpf exit note 1")`: with any 8 bytes after it, `to` is no key anyone holds, so no take
/// of an exit note passes (`KpfOfferTakeBilateral`, `KpfOfferTakeBehind`: the newcomer signs as `to` where it is not
/// zeros; review IR12, Checked 1).
pub fn exit_mark() -> [u8; 24] {
    blake2b(EXIT_MARK_PREIMAGE)[..24].try_into().expect("24 bytes")
}

/// Whether `to` is an exit note's: it begins with `EXIT_MARK` (`offer place` refuses such a `to`).
pub fn is_exit_to(to: &[u8; 32]) -> bool {
    to[..24] == exit_mark()
}

/// `to` of an exit note whose market close is open from `after`: `EXIT_MARK` and `after`'s 8 bytes.
pub fn exit_to(after: i64) -> [u8; 32] {
    let mut to = [0u8; 32];
    to[..24].copy_from_slice(&exit_mark());
    to[24..].copy_from_slice(&sm8(after));
    to
}

fn p33(h: &[u8; 32]) -> Vec<u8> {
    [&[0x20][..], h].concat()
}

fn i9(v: i64) -> Vec<u8> {
    [&[0x08][..], &sm8(v)].concat()
}

fn no<T>(why: impl Into<String>) -> Result<T> {
    Err(Error::Invalid(why.into()))
}

/// What a ticket binds of how it closes (docs/DESIGN-LAYOUT-W3.md, 4.2): the leg `k` its trigger reads and it cuts, and
/// the units each level closes, nothing for the whole.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Closes {
    pub k: i64,
    pub u_lo: i64,
    pub u_hi: i64,
}

impl Closes {
    /// A ticket of leg 1 whose levels close the whole: what every ticket of a position of one leg was before tickets
    /// closed parts.
    pub const WHOLE: Closes = Closes { k: 1, u_lo: 0, u_hi: 0 };

    fn tail(&self) -> Vec<u8> {
        [i9(self.k), i9(self.u_lo), i9(self.u_hi)].concat()
    }
}

/// The user's side of a position of 183 bytes (2.2; docs/DESIGN-LAYOUT-W3.md, 4.2): `blake2b(push(fixed) + i9(T) +
/// moving[138..156] + i9(k) + i9(uLo) + i9(uHi))`, `T` the side's own time.
pub fn hu_183(x: &Bilateral, side: i64, c: &Closes) -> Result<[u8; 32]> {
    let t = x.time_of(side).ok_or_else(|| Error::Invalid("a side is 1 (A) or 2 (B)".into()))?;
    Ok(blake2b(&[p33(&x.fixed_hash()), i9(t), x.moving()[138..156].to_vec(), c.tail()].concat()))
}

/// The user's side of a position of 249 bytes (2.2): `blake2b(push(fixed) + i9(T) + push(sid) + moving[138..156] + i9(k)
/// + i9(uLo) + i9(uHi))`, `sid` the reserve behind the side or 32 zero bytes.
pub fn hu_249(e: &Either, side: i64, c: &Closes) -> Result<[u8; 32]> {
    let t = e.x.time_of(side).ok_or_else(|| Error::Invalid("a side is 1 (A) or 2 (B)".into()))?;
    Ok(blake2b(&[p33(&e.fixed()), i9(t), p33(&e.sid_of(side)), e.moving()[138..156].to_vec(), c.tail()].concat()))
}

/// The price of row `k` of what a statement says (`said`'s 116 + 112 (k - 1)), the row a ticket's trigger reads; `None`
/// where `k` is no row of it.
pub fn row_price(said: &[u8], k: i64) -> Option<i64> {
    let at = 116 + 112 * usize::try_from(k.checked_sub(1)?).ok()?;
    said.get(at..at + 8).map(|b| i64::from_le_bytes(b.try_into().expect("8 bytes")))
}

/// What a transaction that places tickets carries in its payload, so that anyone reads how each closes: this, then
/// 56 bytes a ticket, its `h` and its k, uLo and uHi (8 bytes each).
pub const TICKET_MAGIC: &[u8] = b"kpf ticket 1";

/// The payload of a transaction that places these tickets (`TICKET_MAGIC`): empty where every one closes the whole of
/// leg 1 (`Closes::WHOLE`), which a reader takes where it reads nothing.
pub fn ticket_payload(notes: &[ExitNote]) -> Vec<u8> {
    let told: Vec<&ExitNote> = notes.iter().filter(|n| n.closes() != Closes::WHOLE).collect();
    if told.is_empty() {
        return vec![];
    }
    let mut b = TICKET_MAGIC.to_vec();
    for n in told {
        b.extend_from_slice(&n.hu);
        b.extend_from_slice(&sm8(n.k));
        b.extend_from_slice(&sm8(n.u_lo));
        b.extend_from_slice(&sm8(n.u_hi));
    }
    b
}

/// How the ticket of side bytes `h` closes, as a payload says it (`ticket_payload`); `None` where it does not.
pub fn ticket_payload_read(payload: &[u8], h: &[u8; 32]) -> Option<Closes> {
    let body = payload.strip_prefix(TICKET_MAGIC)?;
    let int = |b: &[u8]| i64::from_le_bytes(b.try_into().expect("8 bytes"));
    body.chunks(56).filter(|c| c.len() == 56).find(|c| &c[..32] == h).map(|c| Closes { k: int(&c[32..40]), u_lo: int(&c[40..48]), u_hi: int(&c[48..56]) })
}

/// The exit note of a position side (2.1): the user's levels, its open time and its expiry.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ExitNote {
    /// The user's side (`hu_183`, `hu_249`).
    pub hu: [u8; 32],
    /// The user's key, at the side's place.
    pub key: [u8; 32],
    /// 1 (A) or 2 (B).
    pub side: i64,
    /// Anyone closes the side at a stated price at or below `lo (1 - g/2)`; 0 for none.
    pub lo: i64,
    /// Anyone closes the side at a stated price at or above `hi (1 + g/2)`; 0 for none.
    pub hi: i64,
    /// From this grid time anyone closes the side at the market; 0 for never.
    pub after: i64,
    /// From this DAA anyone refunds the note; 0 for none (the tool's: it renews before ninety idle days).
    pub expiry: i64,
    /// The fee, the note's `gift`: paid to whoever executes it, out of the side's own share, when the close is
    /// applied, or the amount of its part; never on another end. A payment: `PAY_MIN` or more.
    pub fee: i64,
    /// The leg its trigger reads and it cuts (1 to the position's legs), and the units each level closes, nothing for
    /// the whole (docs/DESIGN-LAYOUT-W3.md, 4): bound in `hu`.
    pub k: i64,
    pub u_lo: i64,
    pub u_hi: i64,
}

impl ExitNote {
    /// The offer note it is (`KpfOfferPlaceBilateral`'s fields): `base` the low level, `price` the high, the fee its
    /// gift.
    pub fn offer(&self) -> BilateralOffer {
        BilateralOffer { h: self.hu, key: self.key, side: self.side, base: self.lo, price: self.hi, gift: self.fee, to: exit_to(self.after), expiry: self.expiry }
    }

    /// The exit note an offer note is, where its `to` begins with `EXIT_MARK`.
    pub fn of_offer(o: &BilateralOffer) -> Option<ExitNote> {
        if !is_exit_to(&o.to) {
            return None;
        }
        let after = i64::from_le_bytes(o.to[24..].try_into().ok()?);
        Some(ExitNote { hu: o.h, key: o.key, side: o.side, lo: o.base, hi: o.price, after, expiry: o.expiry, fee: o.gift, k: 1, u_lo: 0, u_hi: 0 })
    }

    /// `of_offer` with how it closes `c`, which the note's state does not show (it is in `hu`; the placement's payload
    /// says it: `ticket_payload_read`).
    pub fn of_offer_with(o: &BilateralOffer, c: Closes) -> Option<ExitNote> {
        ExitNote::of_offer(o).map(|n| ExitNote { k: c.k, u_lo: c.u_lo, u_hi: c.u_hi, ..n })
    }

    /// How it closes: its leg and each level's units.
    pub fn closes(&self) -> Closes {
        Closes { k: self.k, u_lo: self.u_lo, u_hi: self.u_hi }
    }

    pub fn hash(&self) -> [u8; 32] {
        self.offer().hash()
    }

    /// The 64 bytes the state scripts are shown beside the note (`xn`): `lo`, `hi`, `after`, `expiry`, the fee, `k`, `uLo`
    /// and `uHi`, 8 each (docs/DESIGN-LAYOUT-W3.md, 4.2).
    pub fn xn(&self) -> [u8; 64] {
        let mut b = [0u8; 64];
        for (i, v) in [self.lo, self.hi, self.after, self.expiry, self.fee, self.k, self.u_lo, self.u_hi].into_iter().enumerate() {
            b[8 * i..8 * i + 8].copy_from_slice(&sm8(v));
        }
        b
    }

    /// The note a ticket's statement showed (`xn`, 64 bytes) of the side `side` of the position of 183 bytes `x` as it
    /// stood when stated: the note the execution wrote again (review IR14-1), as a reader rebuilds it.
    pub fn from_xn_183(x: &Bilateral, side: i64, xn: &[u8]) -> Option<ExitNote> {
        let c = Self::closes_of_xn(xn)?;
        ExitNote::from_xn(hu_183(x, side, &c).ok()?, x.key_of(side)?, side, xn)
    }

    /// `from_xn_183` of a position of 249 bytes.
    pub fn from_xn_249(e: &Either, side: i64, xn: &[u8]) -> Option<ExitNote> {
        let c = Self::closes_of_xn(xn)?;
        ExitNote::from_xn(hu_249(e, side, &c).ok()?, e.x.key_of(side)?, side, xn)
    }

    pub fn closes_of_xn(xn: &[u8]) -> Option<Closes> {
        if xn.len() != 64 {
            return None;
        }
        let at = |k: usize| i64::from_le_bytes(xn[8 * k..8 * k + 8].try_into().expect("8 bytes"));
        Some(Closes { k: at(5), u_lo: at(6), u_hi: at(7) })
    }

    /// The note of `xn` (64 bytes) whose side bytes are `hu` and key `key`.
    pub fn from_xn(hu: [u8; 32], key: [u8; 32], side: i64, xn: &[u8]) -> Option<ExitNote> {
        let c = Self::closes_of_xn(xn)?;
        let at = |k: usize| i64::from_le_bytes(xn[8 * k..8 * k + 8].try_into().expect("8 bytes"));
        Some(ExitNote { hu, key, side, lo: at(0), hi: at(1), after: at(2), expiry: at(3), fee: at(4), k: c.k, u_lo: c.u_lo, u_hi: c.u_hi })
    }

    /// Whether the note is of the position `x` (183): its key is the side's and `hu` the side's now, with its leg and
    /// units.
    pub fn of_183(&self, x: &Bilateral) -> bool {
        x.key_of(self.side) == Some(self.key) && hu_183(x, self.side, &self.closes()).is_ok_and(|h| h == self.hu)
    }

    /// Whether the note is of the position `e` (249).
    pub fn of_249(&self, e: &Either) -> bool {
        e.x.key_of(self.side) == Some(self.key) && hu_249(e, self.side, &self.closes()).is_ok_and(|h| h == self.hu)
    }

    /// Whether a close of the side stated at `a` (row k's price) at the grid time `t0` passes the trigger on a position
    /// of tolerance `g_bps` (2.3): `t0` at or after `after`, or `a` past a level by half the tolerance. A product past
    /// 64 bits is a refusal, as the script's. Of the levels' units nothing asked: `fires` asks them.
    pub fn trigger_met(&self, a: i64, t0: i64, g_bps: i64) -> bool {
        trigger_met(self.lo, self.hi, self.after, a, t0, g_bps)
    }

    /// Whether a statement through the ticket that cuts `u` units (nothing: a close) at row k's price `a` and the grid
    /// time `t0` passes the state scripts' trigger (docs/DESIGN-LAYOUT-W3.md, 4.2): the time, with nothing cut; or a
    /// level past by half the tolerance, cutting that level's units (nothing: the whole). A product past 64 bits fails
    /// the script, so it is no trigger here.
    pub fn fires(&self, a: i64, t0: i64, g_bps: i64, u: i64) -> bool {
        let q = room_bps(g_bps);
        let Some(ab) = a.checked_mul(BPS) else { return false };
        let (Some(l), Some(h)) = (self.lo.checked_mul(BPS - q), self.hi.checked_mul(BPS + q)) else { return false };
        (self.after > 0 && t0 >= self.after && u == 0) || (self.lo > 0 && ab <= l && u == self.u_lo) || (self.hi > 0 && ab >= h && u == self.u_hi)
    }

    /// The units a statement through the ticket at row k's price `a` and `t0` cuts, where the ticket fires: `Some(0)` a
    /// close (the time, or a level of the whole), `Some(u)` a part of a level's units; the low level's where it fires,
    /// then the high's, then the time; `None` where nothing fires.
    pub fn fired_units(&self, a: i64, t0: i64, g_bps: i64) -> Option<i64> {
        [self.u_lo, self.u_hi, 0].into_iter().find(|u| self.fires(a, t0, g_bps, *u))
    }

    /// The ranges `place` asks of the note holding `value` (its fee and a note's least at the least), and those of an
    /// exit note: a fee that is a payment, the levels and the time not below nothing, a level or a time.
    pub fn check(&self, value: i64) -> Result<()> {
        if self.fee < PAY_MIN {
            return no("an exit note's fee is a payment: 0.1 KAS or more");
        }
        if self.lo < 0 || self.hi < 0 || self.after < 0 {
            return no("a level and the time are nothing or more");
        }
        if self.lo == 0 && self.hi == 0 && self.after == 0 {
            return no("an exit note has a level or a time");
        }
        if self.lo > 0 && self.hi > 0 && self.lo >= self.hi {
            return no("the low level is below the high one");
        }
        if self.k < 1 || self.u_lo < 0 || self.u_hi < 0 {
            return no("a ticket's leg is 1 or more, and each level's units nothing (the whole) or more");
        }
        if self.side != SIDE_A && self.side != SIDE_B {
            return no("a side is 1 (A) or 2 (B)");
        }
        if let Some(why) = crate::bilateral::offer_place_refusal(&self.offer(), value) {
            return no(format!("KpfOfferPlaceBilateral refuses it: {why}"));
        }
        Ok(())
    }
}

/// Half the tolerance, the room past a level (2.3, IR12-3): `q = g/2` in basis points.
pub fn room_bps(g_bps: i64) -> i64 {
    g_bps / 2
}

/// The state scripts' trigger (2.3): `t0 >= after > 0`, or `a * BPS <= lo * (BPS - q)` with `lo > 0`, or `a * BPS >=
/// hi * (BPS + q)` with `hi > 0`; `q = g/2`. A product past 64 bits fails the script, so it is no trigger here.
pub fn trigger_met(lo: i64, hi: i64, after: i64, a: i64, t0: i64, g_bps: i64) -> bool {
    let q = room_bps(g_bps);
    let mul = |x: i64, y: i64| x.checked_mul(y);
    if after > 0 && t0 >= after {
        return true;
    }
    let ab = match mul(a, BPS) {
        Some(v) => v,
        None => return false,
    };
    if lo > 0 && mul(lo, BPS - q).is_some_and(|l| ab <= l) {
        return true;
    }
    if hi > 0 && mul(hi, BPS + q).is_some_and(|h| ab >= h) {
        return true;
    }
    false
}

/// The price at which a level fires and fills at the most (2.3): `lo (1 - g/2)` rounded down, `hi (1 + g/2)` rounded up
/// (the least and the most price a stated close may say and pass the trigger).
pub fn fills_at(lo: i64, hi: i64, g_bps: i64) -> (Option<i64>, Option<i64>) {
    let q = room_bps(g_bps) as i128;
    let b = BPS as i128;
    let l = (lo > 0).then(|| ((lo as i128 * (b - q)) / b) as i64);
    let h = (hi > 0).then(|| ((hi as i128 * (b + q) + b - 1) / b) as i64);
    (l, h)
}

/// The levels `lo` and `hi` of a side's stop and take-profit (2.8): a long side stops below and takes above; a short
/// side stops above and takes below. Nothing for a level not said.
pub fn levels(side_long: bool, stop: Option<i64>, take: Option<i64>) -> (i64, i64) {
    let (s, t) = (stop.unwrap_or(0), take.unwrap_or(0));
    if side_long {
        (s, t)
    } else {
        (t, s)
    }
}

/// Whether the side is long on a position of one leg (`dir` the leg's direction, A's): A holds the leg's direction.
pub fn side_long(leg_dir: i64, side: i64) -> bool {
    (leg_dir == LONG) == (side == SIDE_A)
}

/// The most fee the tool writes (review IR14-1): what a late execution costs a stranger who states it on a position
/// whose side's close has the bond `R`, `KpfStmtVoid`'s cut of a stater of neither key: a quarter of `R` less the
/// ender's pay, the ender's pay (0.1 KAS) at the least and `R` less it at the most. 0.1 KAS at `R` of 0.2 to 0.5,
/// 0.475 at 2. The script holds no bound: an execution that does not stand pays its fee to nobody, so the bound only
/// keeps the fee within what the position's own bond counts.
pub fn fee_cap(bond: i64) -> i64 {
    ((bond - PAY_MIN) / 4).max(PAY_MIN).min(bond - PAY_MIN).max(PAY_MIN)
}

/// What a late execution costs its stater on a position whose side's close has the bond `R` (`KpfStmtVoid`, voided by
/// its own stater, the ender's pay back to it): a key of neither side `fee_cap(R)`, burned; the other side's key a
/// quarter of `R` less the ender's pay, to the user's margin (where the user is in the position; else burned).
pub fn late_cost(bond: i64, counterparty: bool) -> i64 {
    if counterparty {
        (bond - PAY_MIN) / 4
    } else {
        fee_cap(bond)
    }
}

// ---------------------------------------------------------------- the close by both, carried on chain

/// What a carrier's payload begins with (docs/DESIGN-EXIT-ONE.md, "As built, the exit's leftovers"): a close by both
/// written partly signed by the user for the counterparty, on chain, so that no relay carries it.
pub const ASK_MAGIC: &[u8] = b"kpf exit ask 1";

/// A close by both written partly signed, as a carrier's payload holds it: the library and the position it closes
/// (its state's hash), the counterparty's key that signs last, the objects' states it spends and writes (as
/// `BilateralObj::encode` writes them), and the partly signed transaction.
#[derive(Clone, Debug)]
pub struct AskNote {
    pub lib: [u8; 32],
    pub position: [u8; 32],
    pub counterparty: [u8; 32],
    pub states: Vec<Vec<u8>>,
    pub part: OPartial,
}

type AskWire = ([u8; 32], [u8; 32], [u8; 32], Vec<Vec<u8>>, Transaction, Vec<UtxoEntry>, Vec<(u32, [u8; 32])>, Vec<(u32, u32, [u8; 32])>, Vec<(u32, Vec<u8>, [u8; 32])>);

impl AskNote {
    /// The payload: `ASK_MAGIC`, then the note in borsh. The labels are not carried: nothing a signer checks is in them.
    pub fn payload(&self) -> Result<Vec<u8>> {
        let p = &self.part;
        let w: AskWire = (
            self.lib,
            self.position,
            self.counterparty,
            self.states.clone(),
            p.tx.clone(),
            p.entries.clone(),
            p.open.iter().map(|(i, k)| (*i as u32, *k)).collect(),
            p.open_sigs.iter().map(|(i, at, k)| (*i as u32, *at as u32, *k)).collect(),
            p.created.iter().map(|(i, r, h)| (*i as u32, r.clone(), h.as_bytes())).collect(),
        );
        let body = borsh::to_vec(&w).map_err(|x| Error::Invalid(format!("the note's encoding: {x}")))?;
        Ok([ASK_MAGIC, &body[..]].concat())
    }

    /// The note a payload holds, if it begins with `ASK_MAGIC` and reads whole.
    pub fn of_payload(b: &[u8]) -> Option<AskNote> {
        let body = b.strip_prefix(ASK_MAGIC)?;
        let (lib, position, counterparty, states, mut tx, entries, open, open_sigs, created): AskWire = borsh::from_slice(body).ok()?;
        tx.finalize();
        if tx.inputs.len() != entries.len() {
            return None;
        }
        let (ni, no) = (tx.inputs.len(), tx.outputs.len());
        let part = OPartial {
            tx,
            entries,
            open: open.into_iter().map(|(i, k)| (i as usize, k)).collect(),
            input_labels: vec![String::new(); ni],
            output_labels: vec![String::new(); no],
            created: created.into_iter().map(|(i, r, h)| (i as usize, r, Hash::from_bytes(h))).collect(),
            open_sigs: open_sigs.into_iter().map(|(i, at, k)| (i as usize, at as usize, k)).collect(),
        };
        Some(AskNote { lib, position, counterparty, states, part })
    }
}

/// The carrier (docs/DESIGN-EXIT-ONE.md 2.8, review IR12-7, as built in "the exit's leftovers"): the coins `funds` of
/// the user's key (the previous partial's coin first, which this spends, so that the previous partial is dead) paid
/// whole to the user's own key `to`, less the fee, the payload the new partial. That output funds the partial after
/// the next: no transaction can carry a partial that spends its own output, since the partial's signature covers the
/// coin's outpoint, whose id covers the payload.
pub fn ask_carrier(funds: &[KeyUtxo], to: &[u8; 32], payload: Vec<u8>, rate: u64) -> Result<OBuilt> {
    if funds.is_empty() {
        return Err(Error::Invalid("a carrier spends a coin".into()));
    }
    let mut d = ODraft::new(rate, FeeMode::Relay);
    d.fund(funds, to);
    d.payload = payload;
    d.finish()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_mark_and_the_note() {
        let m = exit_mark();
        assert_eq!(m.len(), 24);
        let to = exit_to(123_400);
        assert!(is_exit_to(&to));
        assert!(!is_exit_to(&[0; 32]));
        let n = ExitNote { hu: [7; 32], key: [9; 32], side: 2, lo: 900, hi: 1_100, after: 123_400, expiry: 0, fee: 20_000_000, k: 1, u_lo: 0, u_hi: 0 };
        assert_eq!(ExitNote::of_offer(&n.offer()), Some(n));
        assert_eq!(n.xn()[16..24], to[24..]);
        assert_eq!(n.xn()[32..40], 20_000_000i64.to_le_bytes());
        // (How it closes is in `hu` alone; the placement's payload says it where it is not the whole of leg 1.)
        let part = ExitNote { k: 2, u_hi: 5, ..n };
        assert_eq!(ExitNote::from_xn(part.hu, part.key, part.side, &part.xn()), Some(part));
        assert_eq!(ticket_payload(&[n]), Vec::<u8>::new());
        assert_eq!(ticket_payload_read(&ticket_payload(&[n, part]), &part.hu), Some(part.closes()));
        // (The fee bound: 0.1 KAS from the least bond to 0.5 KAS of bond, then a quarter of the bond less 0.1.)
        assert_eq!(fee_cap(20_000_000), 10_000_000);
        assert_eq!(fee_cap(40_000_000), 10_000_000);
        assert_eq!(fee_cap(60_000_000), 12_500_000);
        assert_eq!(fee_cap(200_000_000), 47_500_000);
    }

    #[test]
    fn the_trigger_at_half_the_tolerance() {
        // g = 50 bp: q = 25 bp. A stop at 9.60 fires at 9.576 and below; a take at 11 at 11.0275 and above.
        let (lo, hi) = (960_000_000, 1_100_000_000);
        assert!(trigger_met(lo, 0, 0, 957_600_000, 100, 50));
        assert!(!trigger_met(lo, 0, 0, 957_600_001, 100, 50));
        assert!(trigger_met(0, hi, 0, 1_102_750_000, 100, 50));
        assert!(!trigger_met(0, hi, 0, 1_102_749_999, 100, 50));
        assert!(trigger_met(0, 0, 200, 1, 200, 50));
        assert!(!trigger_met(0, 0, 200, 1, 100, 50));
        assert!(!trigger_met(0, 0, 0, 1, 100, 50));
        assert_eq!(fills_at(lo, hi, 50), (Some(957_600_000), Some(1_102_750_000)));
        assert!(!trigger_met(lo, 0, 0, i64::MAX / 2, 100, 50));
    }
}
