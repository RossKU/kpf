//! One exit, with stops anyone executes (docs/DESIGN-EXIT-ONE.md, second writing; its "As built" section holds): the
//! model of the exit note, the user's ticket of a position side.
//!
//! The ticket is the offer note that exists (`KpfOfferPlaceBilateral`, tag 31) addressed to a mark no key signs for, so
//! that no take passes and no new script places, cancels or refunds it (2.1):
//!
//! | Field | In an exit note |
//! |---|---|
//! | `h` | the ticket (docs/DESIGN-LAYOUT-W3.md, 4.2): `blake2b(terms(90) + i9(T) [+ push(sid)] + birth(9) + legK[0..84] + legK[93..102] + keepLo + keepHi)` |
//! | `key`, `side` | the user's key and side |
//! | `base`, `price` | `lo` and `hi`: anyone may close the side at a stated price at or below `lo (1 - g/2)`, or at or above `hi (1 + g/2)`; 0 for none |
//! | `gift` | the fee F, paid to whoever executes it, out of the side's own share, when the close is applied |
//! | `to` | `EXIT_MARK` (24 bytes) and `after` (8 bytes): from grid time `after` anyone may close at the market; 0 for never |
//! | `expiry` | 0: refunded by anyone only after ninety idle days, and the tool renews it before |
//! | its coins | the user's own: written again by an execution, back to the user at a cancel or a `replace` (1 KAS by default, so that its storage mass is 40,000 grams) |
//!
//! `T` is the user's own side time (166 of A, 175 of B), `terms` the position's ten terms, `sid` the reserve behind the
//! user's side or 32 zero bytes, `birth` the user's side's own birth with its push (`moving[138..147]` of A,
//! `moving[147..156]` of B: docs/DESIGN-LAYOUT-W3.md, 5, one birth a side), and leg k's
//! identity its market, committee, scale, limit and direction. Nothing of the counterparty is bound, nor any unit, entry,
//! margin or root: the ticket outlives a part another key executes (docs/DESIGN-LAYOUT-W3.md, 4.1, the second writing).
//! Each level says the units of leg k it keeps: nothing is the whole (a close, kind 4), else a part (kind 2) leaving that
//! many.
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
use crate::options::OptionBilateral;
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

/// Leg k's identity as a ticket binds it (docs/DESIGN-LAYOUT-W3.md, 4.2): its 111 bytes' 0..84 (market, committee, scale and
/// limit, with their pushes) and 93..102 (its direction, with its push). `None` where the position has no leg k.
pub fn leg_identity(x: &Bilateral, k: i64) -> Option<Vec<u8>> {
    let l = x.legs.get((k as usize).wrapping_sub(1))?;
    let b = crate::thin::leg_bytes(l);
    Some([&b[..84], &b[93..102]].concat())
}

/// The side's own birth with its push, the 9 bytes a ticket of `side` binds: `moving[138..147]` of A, `moving[147..156]`
/// of B (docs/DESIGN-LAYOUT-W3.md, 5: one birth a side). Before build BIRTH they hold the prices promised, read as bytes.
pub fn side_birth(moving: &[u8], side: i64) -> Vec<u8> {
    let at = 129 + 9 * side as usize;
    moving[at..at + 9].to_vec()
}

/// The ticket's `h` on a position of 183 bytes (docs/DESIGN-LAYOUT-W3.md, 4.2): `blake2b(terms + i9(T) + the side's own
/// birth + leg k's identity + keepLo + keepHi)`, `T` the side's own time; 217 bytes hashed. k picks the leg whose
/// identity is bound and is not bound itself: the ticket follows its leg to whatever place a merge or a net gives it.
pub fn ticket_h_183(x: &Bilateral, side: i64, k: i64, keep_lo: i64, keep_hi: i64) -> Result<[u8; 32]> {
    let t = x.time_of(side).ok_or_else(|| Error::Invalid("a side is 1 (A) or 2 (B)".into()))?;
    let id = leg_identity(x, k).ok_or_else(|| Error::Invalid("the ticket names no leg of the position".into()))?;
    Ok(blake2b(&[x.terms(), i9(t), side_birth(&x.moving(), side), id, sm8(keep_lo).to_vec(), sm8(keep_hi).to_vec()].concat()))
}

/// The ticket's `h` on a position of 249 bytes: as `ticket_h_183` with `push(sid)` after the side's time, `sid` the
/// reserve behind the side or 32 zero bytes; 250 bytes hashed.
pub fn ticket_h_249(e: &Either, side: i64, k: i64, keep_lo: i64, keep_hi: i64) -> Result<[u8; 32]> {
    let t = e.x.time_of(side).ok_or_else(|| Error::Invalid("a side is 1 (A) or 2 (B)".into()))?;
    let id = leg_identity(&e.x, k).ok_or_else(|| Error::Invalid("the ticket names no leg of the position".into()))?;
    Ok(blake2b(&[e.x.terms(), i9(t), p33(&e.sid_of(side)), side_birth(&e.x.moving(), side), id, sm8(keep_lo).to_vec(), sm8(keep_hi).to_vec()].concat()))
}

/// The ticket's `h` on a position of options of both margins, as `KpfBiStateOption` builds it: `ticket_h_183` of that
/// form, leg k's identity the same bytes of its 111 or 138. A ticket placed on a futures position is so one of the
/// position of options a merge makes of it, where the merge keeps the side's time and birth.
pub fn ticket_h_option(x: &OptionBilateral, side: i64, k: i64, keep_lo: i64, keep_hi: i64) -> Result<[u8; 32]> {
    if x.behind() {
        return no("a position of options with a side behind its reserve takes no ticket (KpfBiStateOptionBehind)");
    }
    let t = x.x.time_of(side).ok_or_else(|| Error::Invalid("a side is 1 (A) or 2 (B)".into()))?;
    let l = x.legs.get((k as usize).wrapping_sub(1)).ok_or_else(|| Error::Invalid("the ticket names no leg of the position".into()))?.bytes();
    Ok(blake2b(&[x.terms(), i9(t), side_birth(&x.moving(), side), l[..84].to_vec(), l[93..102].to_vec(), sm8(keep_lo).to_vec(), sm8(keep_hi).to_vec()].concat()))
}

/// The `h` of a ticket of the whole on the first leg (k 1, both keeps nothing) of a position of 183 bytes.
pub fn hu_183(x: &Bilateral, side: i64) -> Result<[u8; 32]> {
    ticket_h_183(x, side, 1, 0, 0)
}

/// The `h` of a ticket of the whole on the first leg of a position of 249 bytes.
pub fn hu_249(e: &Either, side: i64) -> Result<[u8; 32]> {
    ticket_h_249(e, side, 1, 0, 0)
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
    /// The fee, the note's `gift`: paid to whoever executes it, out of the side's own share, when the close or the part
    /// is applied; never on another end. A payment: `PAY_MIN` or more.
    pub fee: i64,
    /// The leg the ticket names, 1 to the legs: its trigger reads row k's price, and its part cuts leg k.
    pub k: i64,
    /// The units of leg k the low level keeps when it fires (nothing: the whole, a close).
    pub keep_lo: i64,
    /// The units of leg k the high level keeps.
    pub keep_hi: i64,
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
        Some(ExitNote { hu: o.h, key: o.key, side: o.side, lo: o.base, hi: o.price, after, expiry: o.expiry, fee: o.gift, k: 1, keep_lo: 0, keep_hi: 0 })
    }

    pub fn hash(&self) -> [u8; 32] {
        self.offer().hash()
    }

    /// The 64 bytes of numbers the state scripts are shown beside the note (`xn`'s first 64): `lo`, `hi`, `after`,
    /// `expiry`, the fee, `k`, `keep_lo` and `keep_hi`, 8 each.
    pub fn xn(&self) -> [u8; 64] {
        let mut b = [0u8; 64];
        for (i, v) in [self.lo, self.hi, self.after, self.expiry, self.fee, self.k, self.keep_lo, self.keep_hi].iter().enumerate() {
            b[8 * i..8 * i + 8].copy_from_slice(&sm8(*v));
        }
        b
    }

    /// `xn` whole on the position `x` (183): the 64 bytes, the chain before leg k and leg k (111 bytes, or 129 with its
    /// holding fee), which open row k's chain (docs/DESIGN-LAYOUT-W3.md, 4.2).
    pub fn xn_183(&self, x: &Bilateral) -> Vec<u8> {
        let k = (self.k.max(1) as usize).min(x.legs.len().max(1));
        if x.legs.is_empty() {
            return self.xn().to_vec();
        }
        [self.xn().to_vec(), x.chain_before(k - 1).to_vec(), x.leg_bytes_at(k - 1)].concat()
    }

    /// `xn_183` of a position of 249 bytes.
    pub fn xn_249(&self, e: &Either) -> Vec<u8> {
        self.xn_183(&e.x)
    }

    /// `xn_183` of a position of options: leg k's 111 or 138 bytes.
    pub fn xn_option(&self, x: &OptionBilateral) -> Vec<u8> {
        let k = (self.k.max(1) as usize).min(x.legs.len().max(1));
        match x.legs.get(k - 1) {
            Some(l) => [self.xn().to_vec(), x.chain_before(k - 1).to_vec(), l.bytes()].concat(),
            None => self.xn().to_vec(),
        }
    }

    /// The note on the position of options `x`, as `on_183`.
    pub fn on_option(&self, x: &OptionBilateral) -> Option<ExitNote> {
        if x.key_of(self.side) != Some(self.key) {
            return None;
        }
        let fits = |k: i64| ticket_h_option(x, self.side, k, self.keep_lo, self.keep_hi).is_ok_and(|h| h == self.hu);
        std::iter::once(self.k).chain(1..=x.legs.len() as i64).find(|k| fits(*k)).map(|k| ExitNote { k, ..*self })
    }

    /// The note an exit's statement showed (`xn`, its first 64 bytes) of the side `side` of a position whose ticket
    /// `h` is `hu` and key `key`: the note the execution wrote again (review IR14-1), as a reader rebuilds it.
    pub fn from_xn(hu: [u8; 32], key: [u8; 32], side: i64, xn: &[u8]) -> Option<ExitNote> {
        if xn.len() < 64 {
            return None;
        }
        let at = |k: usize| i64::from_le_bytes(xn[8 * k..8 * k + 8].try_into().expect("8 bytes"));
        Some(ExitNote { hu, key, side, lo: at(0), hi: at(1), after: at(2), expiry: at(3), fee: at(4), k: at(5), keep_lo: at(6), keep_hi: at(7) })
    }

    /// Whether the note is of the position `x` (183): its key is the side's and `hu` the ticket's `h` there now.
    pub fn of_183(&self, x: &Bilateral) -> bool {
        self.on_183(x).is_some()
    }

    /// Whether the note is of the position `e` (249).
    pub fn of_249(&self, e: &Either) -> bool {
        self.on_249(e).is_some()
    }

    /// The note on the position `x` (183), its k the place of the leg it binds there (docs/DESIGN-LAYOUT-W3.md, 4.2:
    /// the leg is bound by what it is, not by its place, so the ticket follows it through a merge or a net that moves
    /// it): its own k where that leg is the one, else the first that is. None: of no leg of the position.
    pub fn on_183(&self, x: &Bilateral) -> Option<ExitNote> {
        if x.key_of(self.side) != Some(self.key) {
            return None;
        }
        let fits = |k: i64| ticket_h_183(x, self.side, k, self.keep_lo, self.keep_hi).is_ok_and(|h| h == self.hu);
        std::iter::once(self.k).chain(1..=x.legs.len() as i64).find(|k| fits(*k)).map(|k| ExitNote { k, ..*self })
    }

    /// The note on the position `e` (249), as `on_183`.
    pub fn on_249(&self, e: &Either) -> Option<ExitNote> {
        if e.x.key_of(self.side) != Some(self.key) {
            return None;
        }
        let fits = |k: i64| ticket_h_249(e, self.side, k, self.keep_lo, self.keep_hi).is_ok_and(|h| h == self.hu);
        std::iter::once(self.k).chain(1..=e.x.legs.len() as i64).find(|k| fits(*k)).map(|k| ExitNote { k, ..*self })
    }

    /// Whether a statement of `kind` passes the state scripts' trigger (docs/DESIGN-LAYOUT-W3.md, 4.2), row k's price
    /// `a` at `t0`, the tolerance `g_bps`, `kp` nothing for a close or a leg out and, of a part, the units it leaves leg
    /// k: at or after `after`, where `kp` is nothing (a close of one leg, or leg k out: docs/DESIGN-LEG-OUT.md, 2.3); or
    /// row k's price past a level by half the tolerance whose keep is `kp`. A product past 64 bits is no trigger, as the
    /// script's. (`kind` is the statement's; the trigger reads `kp` alone.)
    pub fn fires(&self, a: i64, t0: i64, g_bps: i64, kind: i64, kp: i64) -> bool {
        let _ = kind;
        let q = room_bps(g_bps);
        if kp == 0 && self.after > 0 && t0 >= self.after {
            return true;
        }
        let Some(ab) = a.checked_mul(BPS) else { return false };
        if self.lo > 0 && self.lo.checked_mul(BPS - q).is_some_and(|l| ab <= l) && self.keep_lo == kp {
            return true;
        }
        self.hi > 0 && self.hi.checked_mul(BPS + q).is_some_and(|h| ab >= h) && self.keep_hi == kp
    }

    /// Whether the ticket's leg out (docs/DESIGN-LEG-OUT.md, 2.3) fires at row k's price `a` and `t0`: what fires a close of
    /// one leg, a level that keeps nothing or the time.
    pub fn out_fires(&self, a: i64, t0: i64, g_bps: i64) -> bool {
        self.fires(a, t0, g_bps, crate::thin::KIND_POSITION_WITHDRAW, 0)
    }

    /// The keep of a level that keeps units and fires at row k's price `a` (the low one first): what a part leaves leg
    /// k. `None` where none does.
    pub fn part_keep(&self, a: i64, g_bps: i64) -> Option<i64> {
        let q = room_bps(g_bps);
        let ab = a.checked_mul(BPS)?;
        if self.lo > 0 && self.keep_lo > 0 && self.lo.checked_mul(BPS - q).is_some_and(|l| ab <= l) {
            return Some(self.keep_lo);
        }
        (self.hi > 0 && self.keep_hi > 0 && self.hi.checked_mul(BPS + q).is_some_and(|h| ab >= h)).then_some(self.keep_hi)
    }

    /// Whether a close (kind 4) fires at row k's price `a` and `t0`: the time, or a level that keeps nothing. On a position
    /// of several legs, where a leg out is built, the same trigger takes leg k out (`out_fires`).
    pub fn close_fires(&self, a: i64, t0: i64, g_bps: i64) -> bool {
        self.fires(a, t0, g_bps, crate::thin::KIND_POSITION_CLOSE, 0)
    }

    /// Whether a close of the side stated at `a` (the first row's price) at the grid time `t0` passes the trigger on a
    /// position of tolerance `g_bps` (2.3): `t0` at or after `after`, or `a` past a level by half the tolerance. A
    /// product past 64 bits is a refusal, as the script's.
    pub fn trigger_met(&self, a: i64, t0: i64, g_bps: i64) -> bool {
        trigger_met(self.lo, self.hi, self.after, a, t0, g_bps)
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
        if self.k < 1 || self.keep_lo < 0 || self.keep_hi < 0 {
            return no("a ticket names its leg k, 1 or more, and keeps nothing or more units at each level");
        }
        if self.lo > 0 && self.hi > 0 && self.lo >= self.hi {
            return no("the low level is below the high one");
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

// ---------------------------------------------------------------- a ticket's leg and keeps, carried on chain

/// What the payload of a ticket's placement, renewal or replace begins with where a ticket it writes names a leg other
/// than 1 or keeps units (docs/DESIGN-LAYOUT-W3.md, 4.2): the note's state binds its leg and keeps in `h` and does not
/// say them, so anyone who would execute it reads them here. Nothing is believed: a reader rebuilds `h` from them and
/// the position, and a note whose `h` they do not give is of no position.
pub const TICKET_MAGIC: &[u8] = b"kpf ticket 1";

/// The payload naming the leg and the keeps of the tickets among `notes` that are not of the whole of leg 1: the magic,
/// then each one's note state (32), k, keepLo and keepHi (8 each). Empty where there is none.
pub fn ticket_payload(notes: &[ExitNote]) -> Vec<u8> {
    let said: Vec<&ExitNote> = notes.iter().filter(|n| n.k != 1 || n.keep_lo != 0 || n.keep_hi != 0).collect();
    if said.is_empty() {
        return vec![];
    }
    let mut b = TICKET_MAGIC.to_vec();
    for n in said {
        b.extend_from_slice(&n.hash());
        b.extend_from_slice(&n.k.to_le_bytes());
        b.extend_from_slice(&n.keep_lo.to_le_bytes());
        b.extend_from_slice(&n.keep_hi.to_le_bytes());
    }
    b
}

/// What a payload says of tickets (`ticket_payload`): each note state with its leg and keeps; nothing where it is not one.
pub fn tickets_of_payload(b: &[u8]) -> Vec<([u8; 32], i64, i64, i64)> {
    let Some(rest) = b.strip_prefix(TICKET_MAGIC) else { return vec![] };
    if rest.len() % 56 != 0 {
        return vec![];
    }
    let i8at = |c: &[u8], at: usize| i64::from_le_bytes(c[at..at + 8].try_into().expect("8 bytes"));
    rest.chunks(56).map(|c| (c[..32].try_into().expect("32 bytes"), i8at(c, 32), i8at(c, 40), i8at(c, 48))).collect()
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
        let n = ExitNote { hu: [7; 32], key: [9; 32], side: 2, lo: 900, hi: 1_100, after: 123_400, expiry: 0, fee: 20_000_000, k: 1, keep_lo: 0, keep_hi: 0 };
        assert_eq!(ExitNote::of_offer(&n.offer()), Some(n));
        assert_eq!(n.xn()[16..24], to[24..]);
        assert_eq!(n.xn()[32..40], 20_000_000i64.to_le_bytes());
        assert_eq!(n.xn()[40..48], 1i64.to_le_bytes(), "k, then the two keeps");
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
