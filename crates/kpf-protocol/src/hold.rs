//! The hold of a statement that stands again until the committee's judge can speak (docs/DESIGN-STAKE-CAP.md, 5 and
//! "As built"): `KpfStmtHold`'s freeze, void and thaw, and the committee's record of an emptied member (`KpfStruck`)
//! that a void reads. The model holds each to the script's arithmetic; the builders write what the script asks.
//!
//! - **The freeze** (decision 202): anyone, with F at least the statement's bond, of a statement that stands again; the
//!   object holds F more under `Frozen::hash`, `back` the key F goes back to at a void.
//! - **The void** (decision 205): beside a record (`Struck`) of the committee and market of a leg of the statement's
//!   trace, whose window holds the statement's time (an option leg's day where the statement is at or after it): the
//!   position as the change binds it, the stater's bond to the stater, F to `back`, and the kept bond to the side the
//!   statement was against (`against`).
//! - **The thaw** (decision 203): `W_MAX` after the freeze, the change as it stood again, F to the stater.

use kaspa_consensus_core::tx::ScriptPublicKey;
use silverscript_abi::ArtifactValue;

use crate::bilateral_build::{copy_in, keep_out_with, slot_in};
use crate::committee::blake2b;
use crate::committee_build::CWhich;
use crate::error::{invalid, Result};
use crate::oracle_build::{OBuilt, ODraft, OLive, OWhich};
use crate::state::sm8;
use crate::thin::Statement;
use crate::thin_build::{hash_spk, stated_head, LibScript, Payer};
use crate::tx::{Arg, FeeMode};

/// The tag of a hold's state.
pub const HOLD_TAG: i64 = 41;
/// How long a frozen statement waits for a record before anyone thaws it: thirty days of DAA, the judge's longest age
/// (decisions 203 and 212).
pub const W_MAX: i64 = 25_920_000;
/// The least payment: a kept bond below it stays in the copy at a void.
pub const PAY_MIN: i64 = 10_000_000;
/// What a record holds, out of what the slash that writes it burns (decision 204).
pub const RECORD_VALUE: i64 = 100_000_000;
/// The length of what a statement on a bilateral position binds, shown: the push of the fixed part's hash and a moving
/// part of 183 bytes, or of 249.
pub const BI_SHOWN: usize = 216;
pub const EI_SHOWN: usize = 282;

fn i9(v: i64) -> Vec<u8> {
    [&[0x08][..], &sm8(v)].concat()
}

fn p33(h: &[u8; 32]) -> Vec<u8> {
    [&[0x20][..], &h[..]].concat()
}

/// A number of 8 bytes as the scripts write it (sign and magnitude).
fn rd(b: &[u8]) -> i64 {
    let mut a = [0u8; 8];
    a.copy_from_slice(&b[..8]);
    let neg = a[7] & 0x80 != 0;
    a[7] &= 0x7f;
    let m = i64::from_le_bytes(a);
    if neg {
        -m
    } else {
        m
    }
}

fn iv(v: i64) -> Arg {
    Arg::V(ArtifactValue::Int(v))
}

fn bv(b: Vec<u8>) -> Arg {
    Arg::V(ArtifactValue::Bytes(b))
}

/// A statement that stands again, frozen (`KpfStmtHold.freeze`): the change, the key F goes back to at a void, and F.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Frozen {
    pub st: Statement,
    pub back: [u8; 32],
    pub f: i64,
}

impl Frozen {
    /// The hold's state: `blake2b(push8(41) + push(change) + push(back) + push8(F))`.
    pub fn hash(&self) -> [u8; 32] {
        blake2b(&[i9(HOLD_TAG), p33(&self.st.hash()), p33(&self.back), i9(self.f)].concat())
    }

    /// What a void of the hold, holding `value`, pays: (the stater's bond, F to `back`, the kept bond to the side the
    /// statement was against where it is a payment, the copy's rest). `None` where the hold holds less than its
    /// position, the bond and F.
    pub fn void_split(&self, value: i64) -> Option<(i64, i64, i64, i64)> {
        let kept = value.checked_sub(self.st.held)?.checked_sub(self.st.bond)?.checked_sub(self.f)?;
        if kept < 0 {
            return None;
        }
        Some(if kept >= PAY_MIN { (self.st.bond, self.f, kept, 0) } else { (self.st.bond, self.f, 0, kept) })
    }

    /// The first DAA at which a hold that landed at `landed` thaws.
    pub fn thaws_from(&self, landed: i64) -> i64 {
        landed + W_MAX
    }
}

/// The committee's record of an emptied member (`KpfStruck`): an output under the committee's id, of a market and the
/// window [first, end] in which the committee's notes of that market are not to be trusted (decision 204).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Struck {
    pub committee: [u8; 32],
    pub market: [u8; 32],
    pub first: i64,
    pub end: i64,
}

impl Struck {
    /// The window a slash that empties a stake writes (decision 204, review R4): its end `at + span`, the last time the
    /// stake's signature counts (a member's: its committee's `from` and an epoch less one, the end of the tables of its
    /// last roll, decision 261; an exit's: the decided charge's landing, no span); the first the charged price's time,
    /// or the end less `W_MAX` where that is later.
    pub fn of_slash(committee: [u8; 32], market: [u8; 32], charged: i64, at: i64, span: i64) -> Struck {
        let end = at + span;
        Struck { committee, market, first: charged.max(end - W_MAX), end }
    }

    /// The record a redeem script is, of its pinned template: its market and window (its committee zero: the id it is
    /// under, which its script does not hold). `None`: another script.
    pub fn of_script(redeem: &[u8]) -> Option<Struck> {
        let (pre, suf) = crate::hold_artifacts::struck_parts();
        if redeem.len() != pre.len() + 51 + suf.len() || !redeem.starts_with(pre) || !redeem.ends_with(suf) {
            return None;
        }
        let st = &redeem[pre.len()..pre.len() + 51];
        if st[0] != 0x20 || st[33] != 0x08 || st[42] != 0x08 {
            return None;
        }
        Some(Struck { committee: [0; 32], market: st[1..33].try_into().ok()?, first: rd(&st[34..42]), end: rd(&st[43..51]) })
    }

    /// Its redeem script.
    pub fn script(&self) -> Vec<u8> {
        crate::hold_artifacts::struck_script(&self.market, self.first, self.end)
    }

    /// Its address.
    pub fn spk(&self) -> ScriptPublicKey {
        crate::tx::p2sh_spk(&self.script())
    }

    /// Whether it voids the frozen statement `st`, its trace's leg `leg` shown (its bytes): the leg's market and
    /// committee the record's, and the statement's time in the window (an option leg of 138 bytes at or after its day:
    /// its day).
    pub fn voids(&self, st: &Statement, leg: &[u8]) -> bool {
        if leg.len() < 111 || leg[0] != 0x20 || leg[33] != 0x20 || leg[1..33] != self.market || leg[34..66] != self.committee {
            return false;
        }
        let mut tm = st.t0;
        if leg.len() == 138 {
            let day = rd(&leg[112..120]);
            if st.t0 >= day {
                tm = day;
            }
        }
        (self.first..=self.end).contains(&tm)
    }
}

/// The side a statement was against, as the void pays it the kept bond: the key of the position (shown: the push of
/// its fixed part's hash and its moving part) that is not the stater's; where the stater is neither key, the side said
/// (its first eight bytes).
pub fn against(shown: &[u8], stater: &[u8; 32], said: &[u8]) -> Option<[u8; 32]> {
    if shown.len() != BI_SHOWN && shown.len() != EI_SHOWN || said.len() < 8 {
        return None;
    }
    let ka: [u8; 32] = shown[34..66].try_into().ok()?;
    let kb: [u8; 32] = shown[67..99].try_into().ok()?;
    Some(if *stater == ka {
        kb
    } else if *stater == kb {
        ka
    } else if rd(&said[0..8]) == 2 {
        kb
    } else {
        ka
    })
}

/// The leg of row `i` (from 1) of the trace said: whether `prev` and `leg` open its chain.
pub fn opens(said: &[u8], i: usize, prev: &[u8; 32], leg: &[u8]) -> bool {
    i >= 1 && said.len() >= 116 + 112 * i && blake2b(&[&prev[..], leg].concat())[..] == said[52 + 112 * i..84 + 112 * i]
}

/// `KpfStmtHold.freeze`: anyone freezes the statement `obj`, which stands again, with `f` (at least its bond), F going
/// back to `back` at a void. Output 0 the hold, 1 the copy.
pub fn freeze_tx(lib: &[u8; 32], obj: &OLive<Statement>, script: &LibScript, back: [u8; 32], f: i64, p: Payer) -> Result<(OBuilt, Frozen)> {
    let c = &obj.s;
    if !c.stands_again() {
        return invalid("the statement does not stand again: a fresh statement is disputed, not frozen (decision 202 of docs/DESIGN-STAKE-CAP.md)");
    }
    if f < c.bond {
        return invalid(format!("F is {f} sompi: at least the statement's bond, {}", c.bond));
    }
    freeze_as(lib, obj, script, back, f, p)
}

/// The same with nothing checked (a test's forgeries).
pub fn freeze_as(lib: &[u8; 32], obj: &OLive<Statement>, script: &LibScript, back: [u8; 32], f: i64, p: Payer) -> Result<(OBuilt, Frozen)> {
    let c = &obj.s;
    let fr = Frozen { st: *c, back, f };
    let mut d = ODraft::new(p.rate, FeeMode::Relay);
    let id = slot_in(&mut d, lib, obj, &c.hash(), 1, 0, "statement", 0)?;
    let mut args = stated_head(0, c, false);
    args.extend([bv(back.to_vec()), iv(f)]);
    let (_, lid) = copy_in(&mut d, lib, script, "KpfStmtHold", "freeze", args)?;
    d.out(obj.value + f as u64, hash_spk(lib, &fr.hash()), Some((0, id)), "frozen statement", None);
    keep_out_with(&mut d, script, 1, lid, 0)?;
    d.fund(p.funds, &p.change_to);
    Ok((d.finish()?, fr))
}

/// `KpfStmtHold.thaw`: anyone, `W_MAX` after the freeze: the statement stands again as it stood, holding F less, F to
/// the stater at the last output. Output 0 the statement, 1 the copy.
pub fn thaw_tx(lib: &[u8; 32], obj: &OLive<Frozen>, script: &LibScript, p: Payer) -> Result<OBuilt> {
    thaw_at(lib, obj, script, W_MAX, p)
}

/// The same held to the age `age` (a test's: below `W_MAX`).
pub fn thaw_at(lib: &[u8; 32], obj: &OLive<Frozen>, script: &LibScript, age: i64, p: Payer) -> Result<OBuilt> {
    let fr = &obj.s;
    let c = &fr.st;
    let mut d = ODraft::new(p.rate, FeeMode::Relay);
    let id = slot_in(&mut d, lib, obj, &fr.hash(), 1, 0, "frozen statement", age.max(0) as u64)?;
    let mut args = stated_head(age.max(0) as u64, c, false);
    args.extend([bv(fr.back.to_vec()), iv(fr.f)]);
    let (_, lid) = copy_in(&mut d, lib, script, "KpfStmtHold", "thaw", args)?;
    d.out(obj.value - fr.f as u64, hash_spk(lib, &c.hash()), Some((0, id)), "statement", None);
    keep_out_with(&mut d, script, 1, lid, 0)?;
    d.fund(p.funds, &p.change_to);
    d.last(fr.f, &c.stater_key, "F, to the stater", &p.change_to);
    d.finish()
}

/// What a void shows of the statement: the position it binds (`shown`), its words (`said`), and the leg of row `i`
/// (from 1) of its trace with the chain before it (`prev`).
#[derive(Clone, Debug)]
pub struct VoidShown<'a> {
    pub shown: &'a [u8],
    pub said: &'a [u8],
    pub i: usize,
    pub prev: [u8; 32],
    pub leg: &'a [u8],
}

/// `KpfStmtHold.void`: anyone voids the frozen statement `obj` beside the record `record` (input 2, spent by its `read`
/// and written again at its own index): the position as the change binds it (output 0), the copy (1), the record (2);
/// the stater's bond at the last output, F to `back` before it, the kept bond to the side the statement was against
/// before that where it is a payment.
pub fn void_tx(lib: &[u8; 32], obj: &OLive<Frozen>, script: &LibScript, record: &OLive<Struck>, v: &VoidShown, p: Payer) -> Result<OBuilt> {
    let fr = &obj.s;
    let c = &fr.st;
    if blake2b(v.shown) != c.position || blake2b(v.said) != c.arg || !opens(v.said, v.i, &v.prev, v.leg) {
        return invalid("what is shown is not the statement's position, its words or a leg of its trace");
    }
    if record.id.map(|h| h.as_bytes()) != Some(record.s.committee) || !record.s.voids(c, v.leg) {
        return invalid("the record is not of the leg's committee and market, or the statement's time is outside its window");
    }
    if fr.void_split(obj.value as i64).is_none() || against(v.shown, &c.stater_key, v.said).is_none() {
        return invalid("the hold holds less than its position, the bond and F, or the position shown has no keys");
    }
    void_as(lib, obj, script, record, v, p)
}

/// The same with nothing checked (a test's forgeries).
pub fn void_as(lib: &[u8; 32], obj: &OLive<Frozen>, script: &LibScript, record: &OLive<Struck>, v: &VoidShown, p: Payer) -> Result<OBuilt> {
    let fr = &obj.s;
    let c = &fr.st;
    let (bond, f, kept, rest) = fr.void_split(obj.value as i64).unwrap_or((c.bond, fr.f, 0, 0));
    let to = against(v.shown, &c.stater_key, v.said).unwrap_or([0; 32]);
    let rid = record.id.ok_or_else(|| crate::error::Error::Invalid("the record carries no covenant id".into()))?;
    let mut d = ODraft::new(p.rate, FeeMode::Relay);
    let id = slot_in(&mut d, lib, obj, &fr.hash(), 1, 0, "frozen statement", 0)?;
    let mut args = stated_head(0, c, false);
    args[0] = bv([0i64, 2, 2].iter().flat_map(|w| sm8(*w)).collect());
    args.extend([bv(fr.back.to_vec()), iv(fr.f), bv(v.shown.to_vec()), bv(v.said.to_vec()), iv(v.i as i64), bv(v.prev.to_vec()), bv(v.leg.to_vec()), iv(record.s.first), iv(record.s.end)]);
    let (_, lid) = copy_in(&mut d, lib, script, "KpfStmtHold", "void", args)?;
    let at = d.contract(record, OWhich::C(CWhich::Struck), record.s.script(), "read", vec![], "the record", 0);
    d.out(c.held as u64, hash_spk(lib, &c.position), Some((0, id)), "the position, again", None);
    keep_out_with(&mut d, script, 1, lid, rest)?;
    let o = d.obj(crate::oracle_build::OObj::C(crate::committee_build::CObj::Struck(record.s)), record.value, Some((at as u16, rid)), "the record, again");
    if o != at {
        return invalid("the record is not written again at its input's index");
    }
    d.fund(p.funds, &p.change_to);
    if kept > 0 {
        d.last(kept, &to, "the kept bond, to the side the statement was against", &p.change_to);
        d.payout(f, &fr.back, "F, to who froze it");
    } else {
        d.last(f, &fr.back, "F, to who froze it", &p.change_to);
    }
    d.payout(bond, &c.stater_key, "the stater's bond");
    d.finish()
}

/// What a void of a frozen statement shows, read from the statement object it holds (`BilateralObj::Frozen`), beside
/// the record `rec`: the position as the statement binds it, its words, and the first leg of its trace of the record's
/// committee and market (row i from 1, the chain before it). `None`: the statement object is of no form a void takes,
/// or no leg of it is of the record's committee and market.
pub fn void_shown_of(obj: &crate::bilateral::BilateralObj, rec: &Struck) -> Option<(Vec<u8>, Vec<u8>, usize, [u8; 32], Vec<u8>)> {
    use crate::bilateral::BilateralObj;
    let (x, shown, said) = match obj {
        BilateralObj::Frozen { of, .. } => match of.as_ref() {
            BilateralObj::Statement { on, said, .. } => (on, crate::bilateral_build::bilateral_shown(on), said),
            BilateralObj::Either(crate::either::EitherObj::Statement { on, said, .. }) => (&on.x, on.shown(), said),
            _ => return None,
        },
        _ => return None,
    };
    let legs = x.legs.iter().enumerate().map(|(k, l)| (l.market, l.committee, x.chain_before(k), x.leg_bytes_at(k))).collect();
    shown_at(shown, said, legs, rec)
}

/// The first leg of `legs` (each its market, committee, the chain before it and its bytes, in the trace's order) of the
/// record's committee and market, where row i (from 1) of `said` opens to it: what a void shows.
fn shown_at(shown: Vec<u8>, said: &[u8], legs: Vec<([u8; 32], [u8; 32], [u8; 32], Vec<u8>)>, rec: &Struck) -> Option<(Vec<u8>, Vec<u8>, usize, [u8; 32], Vec<u8>)> {
    let k = legs.iter().position(|(m, c, _, _)| *m == rec.market && *c == rec.committee)?;
    let (_, _, prev, leg) = &legs[k];
    opens(said, k + 1, prev, leg).then(|| (shown, said.to_vec(), k + 1, *prev, leg.clone()))
}

/// `void_shown_of` of a frozen option statement (decision 265 of docs/DESIGN-STAKE-CAP.md): the option position as the
/// statement binds it (216 bytes, or 282 on the 249 form), its words, and its first leg of the record's committee and
/// market (an option leg of 138 bytes, whose day stands for the time at or after it, or a futures leg).
pub fn void_shown_option(obj: &crate::option_stmt::OptionObj, rec: &Struck) -> Option<(Vec<u8>, Vec<u8>, usize, [u8; 32], Vec<u8>)> {
    use crate::option_stmt::OptionObj;
    let OptionObj::Frozen { of, .. } = obj else { return None };
    let OptionObj::Statement { on, said, .. } = of.as_ref() else { return None };
    let legs = on.legs.iter().enumerate().map(|(k, l)| (l.market, l.committee, on.chain_before(k), l.bytes())).collect();
    shown_at(on.shown(), said, legs, rec)
}

/// `void_shown_of` of a frozen token statement (decision 265): the token position as the statement binds it (216 bytes,
/// or 282 on the 249 form), its words, and its first leg of the record's committee and market: a futures leg, or the
/// token leg (144 bytes), the last row, the chain of the others before it.
pub fn void_shown_token(obj: &crate::token::TokenObj, rec: &Struck) -> Option<(Vec<u8>, Vec<u8>, usize, [u8; 32], Vec<u8>)> {
    use crate::token::TokenObj;
    let TokenObj::Frozen { of, .. } = obj else { return None };
    let TokenObj::Statement { on, said, .. } = of.as_ref() else { return None };
    let x = &on.x;
    let mut legs: Vec<([u8; 32], [u8; 32], [u8; 32], Vec<u8>)> = x.legs.iter().enumerate().map(|(k, l)| (l.market, l.committee, x.chain_before(k), x.leg_bytes_at(k))).collect();
    legs.push((on.tl.market, on.tl.committee, x.legs_root(), on.tl.bytes()));
    shown_at(on.shown(), said, legs, rec)
}

/// A record written by a test where a slash would write it: an output under the committee's id (the engine reads its
/// script and its id alone).
pub fn record_spk(s: &Struck) -> ScriptPublicKey {
    s.spk()
}
