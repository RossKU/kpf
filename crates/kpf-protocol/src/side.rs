//! A side of an option position or of a token position, both margins in the position (the 183 form), sold through the
//! scripts that take the fixed part by its hash and open no leg (docs/GOAL-COVERAGE.md, H1): handed over
//! (`KpfBiHandOver`), offered (`KpfOfferPlaceBilateral`) and taken (`KpfOfferTakeBilateral`), and, of an option position,
//! closed by both (`KpfBiCloseBoth`).
//!
//! The rules are the futures position's own (`Bilateral::passed`, `taken`): the key, the side's margin and the side's
//! time alone change; the marked fixed part (an option's legs, the bond's base; the token leg and its vault) stays. What
//! differs is the hash an offer's note is of, which reads the marked fixed part (`offer_hash`).
//!
//! A close by both of a token position is not here: `KpfBiCloseBoth` writes no vault note, and the tokens would stay with
//! the vault for good.

use crate::bilateral::{Bilateral, BilateralOffer};
use crate::bilateral_build::{copy_in, head, keep_out, landed_at_or_after, slot_in};
use crate::committee::blake2b;
use crate::cross::{SIDE_A, SIDE_B};
use crate::error::{invalid, Error, Result};
use crate::options::OptionBilateral;
use crate::oracle_build::{OBuilt, ODraft, OLive};
use crate::state::sm8;
use crate::thin_artifacts as pinned;
use crate::thin_build::{hash_spk, LibScript, Payer};
use crate::token::TokenPosition;
use crate::tx::{Arg, FeeMode};

/// A position whose side is sold with its fixed part unopened: an option position or a token position.
pub trait Sided: Clone {
    /// What the output is called.
    const LABEL: &'static str;
    /// Its two keys, margins, times and terms.
    fn bilateral(&self) -> &Bilateral;
    /// The same position with these.
    fn with(&self, x: Bilateral) -> Self;
    /// The hash of its marked fixed part.
    fn fixed(&self) -> [u8; 32];
    /// Its moving part.
    fn moving_part(&self) -> Vec<u8>;
    /// The hash its script carries.
    fn state_hash(&self) -> [u8; 32];
    /// Whether a side is behind its reserve: the scripts here read 183 bytes and refuse such a position.
    fn a_side_behind(&self) -> bool;
}

impl Sided for OptionBilateral {
    const LABEL: &'static str = "option position";
    fn bilateral(&self) -> &Bilateral {
        &self.x
    }
    fn with(&self, x: Bilateral) -> Self {
        OptionBilateral { x, ..self.clone() }
    }
    fn fixed(&self) -> [u8; 32] {
        self.fixed_hash()
    }
    fn moving_part(&self) -> Vec<u8> {
        self.moving()
    }
    fn state_hash(&self) -> [u8; 32] {
        self.hash()
    }
    fn a_side_behind(&self) -> bool {
        self.behind()
    }
}

impl Sided for TokenPosition {
    const LABEL: &'static str = "token position";
    fn bilateral(&self) -> &Bilateral {
        &self.x
    }
    fn with(&self, x: Bilateral) -> Self {
        TokenPosition { x, ..self.clone() }
    }
    fn fixed(&self) -> [u8; 32] {
        self.fixed_hash()
    }
    fn moving_part(&self) -> Vec<u8> {
        self.moving()
    }
    fn state_hash(&self) -> [u8; 32] {
        self.hash()
    }
    fn a_side_behind(&self) -> bool {
        self.on_249()
    }
}

/// Where the moving part has each side's margin, the position cooldown and each side's time (`KpfOfferTakeBilateral`'s
/// `AMARGIN_AT` and the rest).
const A_MARGIN: usize = 67;
const B_MARGIN: usize = 76;
const AT_WILL: usize = 85;
const A_TIME: usize = 166;
const B_TIME: usize = 175;

fn on_183<T: Sided>(p: &T) -> Result<()> {
    if p.a_side_behind() {
        return invalid(format!("the {} has a side behind its reserve: its side is not sold by the scripts of both margins in the position (docs/GOAL-COVERAGE.md, H3)", T::LABEL));
    }
    Ok(())
}

/// The hash a note of `side` of the position is of: its own with both margins, the position cooldown and the other side's
/// time written as zeros, as `KpfOfferTakeBilateral` computes it over the fixed part it is shown.
pub fn offer_hash<T: Sided>(p: &T, side: i64) -> Result<[u8; 32]> {
    on_183(p)?;
    let other = match side {
        SIDE_A => B_TIME,
        SIDE_B => A_TIME,
        _ => return invalid("a side is 1 (A) or 2 (B)"),
    };
    let mut m = p.moving_part();
    for k in [A_MARGIN, B_MARGIN, AT_WILL, other] {
        m[k..k + 8].fill(0);
    }
    Ok(blake2b(&[&[0x20][..], &p.fixed()[..], &m[..]].concat()))
}

/// The note that offers `side` of the position for `price` (`Bilateral::offered`): its base the side's margin now.
pub fn offered<T: Sided>(p: &T, side: i64, price: i64, gift: i64, to: [u8; 32], expiry: i64) -> Result<BilateralOffer> {
    let x = p.bilateral();
    let key = x.key_of(side).ok_or_else(|| Error::Invalid("a side is 1 (A) or 2 (B)".into()))?;
    let base = if side == SIDE_A { x.a_margin } else { x.b_margin };
    let o = BilateralOffer { h: offer_hash(p, side)?, key, side, base, price, gift, to, expiry };
    o.check()?;
    Ok(o)
}

/// Whether the note is of this position as it stands: its key the side's, its hash the position's.
pub fn is_offer_of<T: Sided>(p: &T, o: &BilateralOffer) -> bool {
    p.bilateral().key_of(o.side) == Some(o.key) && offer_hash(p, o.side).is_ok_and(|h| h == o.h)
}

/// `KpfOfferTakeBilateral.take`: the side the note offers taken by `n`, which adds `delta` to its margin; the position
/// after, and what the leaver is paid at the least. The refusals are the futures position's (`Bilateral::taken`), the note
/// read against this position's own hash.
#[allow(clippy::too_many_arguments)]
pub fn taken<T: Sided>(p: &T, o: &BilateralOffer, n: [u8; 32], delta: i64, landed: i64, f_landed: i64, held: i64, note_held: i64) -> Result<(T, i64)> {
    if !is_offer_of(p, o) {
        return invalid("the note is not of this position: its hash leaves out the two margins, the position cooldown and the other side's cooldown, and nothing else");
    }
    let x = p.bilateral();
    let (y, paid) = x.taken(&BilateralOffer { h: x.offer_hash(o.side)?, ..*o }, n, delta, landed, f_landed, held, note_held)?;
    Ok((p.with(y), paid))
}

/// `KpfBiHandOver.handOver`: `side` of the position handed to `to`, which pays the leaver `price` beside it; the leaver
/// and the newcomer sign. Output 0 the position, 1 the copy, then the leaver's payment and the change.
#[allow(clippy::too_many_arguments)]
pub fn hand_over<T: Sided>(lib: &[u8; 32], position: &OLive<T>, script: &LibScript, side: i64, to: [u8; 32], price: i64, p: Payer) -> Result<(OBuilt, T)> {
    on_183(&position.s)?;
    let x = position.s.bilateral();
    let leaver = x.key_of(side).ok_or_else(|| Error::Invalid("a side is a (1) or b (2)".into()))?;
    if price < 0 {
        return invalid("what the newcomer pays is not below zero (a leaver that pays to be taken out adds its own coins)");
    }
    let f = landed_at_or_after(x.time_of(side).unwrap_or(0), position.daa, p.funds, 2)?;
    let f_landed = if f == 0 { position.daa } else { p.funds[f as usize - 2].daa };
    let next = position.s.with(x.passed(side, to, position.daa as i64, f_landed as i64, position.value as i64)?);
    let mut d = ODraft::new(p.rate, FeeMode::Relay);
    let id = slot_in(&mut d, lib, position, &position.s.state_hash(), 1, 0, T::LABEL, 0)?;
    let mut args = head(0);
    args.extend([bv(position.s.fixed()), bv(position.s.moving_part()), iv(side), bv(to), iv(f), Arg::Sig(leaver), Arg::Sig(to)]);
    let (_, lid) = copy_in(&mut d, lib, script, "KpfBiHandOver", "handOver", args)?;
    d.out(position.value, hash_spk(lib, &next.state_hash()), Some((0, id)), T::LABEL, None);
    keep_out(&mut d, script, 1, lid)?;
    if price > 0 {
        d.payout(price, &leaver, "what the newcomer pays the leaver");
    }
    d.fund(p.funds, &p.change_to);
    Ok((d.finish()?, next))
}

/// `KpfOfferTakeBilateral.take` built: the position (input 0), a copy (1) and the note (2); `n` signs alone. Output 0 the
/// position with `n` at the side's place, 1 the copy, the leaver's payment last.
pub fn offer_take<T: Sided>(lib: &[u8; 32], position: &OLive<T>, note: &OLive<BilateralOffer>, script: &LibScript, n: [u8; 32], delta: i64, p: Payer) -> Result<(OBuilt, T)> {
    let o = &note.s;
    let t = position.s.bilateral().time_of(o.side).ok_or_else(|| Error::Invalid("a side is 1 (A) or 2 (B)".into()))?;
    let f = landed_at_or_after(t, position.daa, p.funds, 3)?;
    let f_landed = if f == 0 { position.daa } else { p.funds[f as usize - 3].daa };
    let (next, paid) = taken(&position.s, o, n, delta, position.daa as i64, f_landed as i64, position.value as i64, note.value as i64)?;
    Ok((offer_take_as(lib, position, note, script, n, delta, &next, position.value + delta as u64, paid, f, p)?, next))
}

/// `offer_take` with what it writes given (a test's forgeries): the position after, what it holds, what the leaver is paid
/// and the input shown.
#[allow(clippy::too_many_arguments)]
pub fn offer_take_as<T: Sided>(lib: &[u8; 32], position: &OLive<T>, note: &OLive<BilateralOffer>, script: &LibScript, n: [u8; 32], delta: i64, next: &T, value: u64, paid: i64, f: i64, p: Payer) -> Result<OBuilt> {
    let (a, o) = (&position.s, &note.s);
    let mut d = ODraft::new(p.rate, FeeMode::Relay);
    let id = slot_in(&mut d, lib, position, &a.state_hash(), 1, 0, T::LABEL, 0)?;
    let who: Vec<u8> = [0i64, 2, 2].iter().flat_map(|w| sm8(*w)).collect();
    let mut args = vec![bv(who), bv(sm8(0)), iv(pinned::kit().object_len() as i64), bv(a.fixed()), bv(a.moving_part())];
    args.extend([iv(o.side), iv(o.base), iv(o.price), iv(o.gift), bv(o.to), iv(o.expiry), iv(delta), bv(n), iv(f), Arg::Sig(n)]);
    let (_, lid) = copy_in(&mut d, lib, script, "KpfOfferTakeBilateral", "take", args)?;
    slot_in(&mut d, lib, note, &o.hash(), 1, 1, "offered side", 0)?;
    d.out(value, hash_spk(lib, &next.state_hash()), Some((0, id)), T::LABEL, None);
    keep_out(&mut d, script, 1, lid)?;
    d.fund(p.funds, &p.change_to);
    d.last(paid, &o.key, "the leaver: the price, the margin added since the offer and the note's coins less the gift", &p.change_to);
    d.finish()
}

/// `KpfBiCloseBoth.close` of an option position: both keys sign, and the two parts are all it holds.
pub fn close_both(lib: &[u8; 32], position: &OLive<OptionBilateral>, script: &LibScript, to_a: i64, to_b: i64, p: Payer) -> Result<OBuilt> {
    on_183(&position.s)?;
    crate::bilateral::both_paid(position.value as i64, to_a, to_b)?;
    let (a, x) = (&position.s, &position.s.x);
    let mut d = ODraft::new(p.rate, FeeMode::Relay);
    slot_in(&mut d, lib, position, &a.hash(), 1, 0, "option position", 0)?;
    let mut args = head(0);
    args.extend([bv(a.fixed_hash()), bv(a.moving()), Arg::Sig(x.a_key), Arg::Sig(x.b_key)]);
    let (_, lid) = copy_in(&mut d, lib, script, "KpfBiCloseBoth", "close", args)?;
    if to_a > 0 {
        d.payout(to_a, &x.a_key, "side a");
        keep_out(&mut d, script, 1, lid)?;
        d.fund(p.funds, &p.change_to);
    } else {
        d.fund(p.funds, &p.change_to);
        keep_out(&mut d, script, 1, lid)?;
    }
    if to_b > 0 {
        d.payout(to_b, &x.b_key, "side b");
    }
    d.finish()
}

fn iv(v: i64) -> Arg {
    Arg::V(silverscript_abi::ArtifactValue::Int(v))
}

fn bv(b: impl AsRef<[u8]>) -> Arg {
    Arg::V(silverscript_abi::ArtifactValue::Bytes(b.as_ref().to_vec()))
}
