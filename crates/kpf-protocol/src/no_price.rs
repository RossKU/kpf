//! The committee's silence on the live forms (docs/DESIGN-SILENCE.md, decisions 146 to 163 as amended by its review, S1
//! to S9, and 164 on, "As built"): a statement of no price (kind 6) on a position of any family, its answer by a price
//! (`KpfBiAnswerNoPrice`), its fallback close (`KpfStmtApply`, as built, once it is Q old) and its void (`KpfStmtVoid`,
//! its late window the position's own dispute period).
//!
//! The model counts as the three state scripts count, from the bytes they are shown (`Silent`): the family (`fam`), the
//! base of an option position, the terms, every leg and the moving part. Nothing here sends a transaction; the builders
//! (`no_price_state`, `no_price_answer`) build one for the engine.

use kaspa_consensus_core::Hash;

use crate::bilateral::Bilateral;
use crate::bilateral_build::{code_of, copy_in, head, keep_out, slot_in};
use crate::committee::blake2b;
use crate::error::{Error, Result};
use crate::oracle_build::{OBuilt, ODraft, OLive};
use crate::state::{int8, sm8};
use crate::thin::{Out, Outs, Statement, LATE_AGAIN, P_PRICE};
use crate::thin_build::{hash_spk, LibScript, Payer};
use crate::tx::{Arg, FeeMode};

/// The kind of a statement of no price (decision 146).
pub const KIND_NO_PRICE: i64 = 6;
/// Q at the least: a day (decision 150), whatever the terms' fallback period says.
pub const QUIET_LEAST: i64 = 864_000;
/// What whoever answers a true statement of no price is paid of its bond (review S1; `KpfBiAnswerNoPrice.ENDER_PAY`).
pub const ENDER_PAY: i64 = 10_000_000;
/// What a statement of no price says: the side, the leg k, the day asked (8 bytes each), leg k's market and committee
/// (66) and the other side's key (32; decision 164).
pub const SAID_LEN: usize = 122;
/// The least a side behind leaves in the position, the least its note holds (`BEHIND_LEAST`).
pub const BEHIND_LEAST: i64 = 100_000_000;
/// What a vault note holds (`VAULT_VALUE`).
pub const VAULT_VALUE: i64 = 100_000_000;
/// The families (`fam`): futures, a token leg, options, and on the 249 form a position of several futures legs.
pub const FAM_FUTURES: i64 = 0;
pub const FAM_TOKEN: i64 = 1;
pub const FAM_OPTIONS: i64 = 2;
pub const FAM_LEGS: i64 = 3;
/// Where the terms hold the fallback period.
pub const QUIET_AT: usize = 82;

const PAY_MIN: i64 = 10_000_000;
const NOTE_MIN: i64 = 20_000_000;
const BPS: i64 = 10_000;
const GRID: i64 = 100;
const TICK: i64 = 864;
const TICKS_MAX: i64 = 1_000_000;
const MARK: i64 = 1_000;
const LEGS_MAX: usize = 6;
const BOND_PART: i64 = 5;
const LOCK_TIME_THRESHOLD: i64 = 500_000_000_000;

fn i9(v: i64) -> Vec<u8> {
    [&[0x08][..], &sm8(v)].concat()
}
fn p33(h: &[u8; 32]) -> Vec<u8> {
    [&[0x20][..], &h[..]].concat()
}
fn no<T>(why: impl Into<String>) -> Result<T> {
    Err(Error::Invalid(why.into()))
}
fn at8(b: &[u8], at: usize) -> i64 {
    int8(&b[at..at + 8])
}
fn bv(b: Vec<u8>) -> Arg {
    Arg::V(silverscript_abi::ArtifactValue::Bytes(b))
}
fn iv(v: i64) -> Arg {
    Arg::V(silverscript_abi::ArtifactValue::Int(v))
}

/// `quoteAt` as the scripts compute it, None where 64 bits do not hold it (the script fails).
pub fn quote_at(n: i64, sc: i64, r: i64) -> Option<i64> {
    if sc <= 0 {
        return None;
    }
    let (m, w) = (n % sc, n / sc);
    w.checked_mul(r)?.checked_add(m.checked_mul(r / sc)?)?.checked_add(m.checked_mul(r % sc)? / sc)
}

/// A position as a statement of no price is shown it (docs/DESIGN-SILENCE.md 3.1): its family, the base of an option
/// position (0 otherwise), its terms (90 bytes), every leg's bytes (111, 129 with a holding fee, 138 an option, 144 the
/// token leg, the last), and its moving part (183 bytes, or 249 with a side behind).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Silent {
    pub fam: i64,
    pub base: i64,
    pub terms: Vec<u8>,
    pub legs: Vec<Vec<u8>>,
    pub moving: Vec<u8>,
}

/// The answer of a statement of no price, by its price's time (review S1, decisions 151 and 152).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ending {
    /// A price of a time from t0 to t0 + `P_PRICE`: the statement was false, half its bond (rounded down) to whoever
    /// answers and the rest to the other side. Or the day note of the day asked, this writing of it landed [`SEEN`] or
    /// more before t0 (decision 367 of docs/DESIGN-STAKE-CAP.md).
    False,
    /// A later price, or a younger day note of the day asked: the silence ended, `ENDER_PAY` to whoever answers and the rest
    /// of the bond back to its stater.
    Ended,
}

impl Silent {
    /// A position of both margins of futures legs (`Bilateral`, 183 bytes).
    pub fn of_bilateral(a: &Bilateral) -> Silent {
        Silent { fam: FAM_FUTURES, base: 0, terms: a.terms(), legs: (0..a.legs.len()).map(|i| a.leg_bytes_at(i)).collect(), moving: a.moving() }
    }

    /// A position of 249 bytes of futures legs: of one leg the plain family, of several `FAM_LEGS`.
    pub fn of_either(e: &crate::either::Either) -> Silent {
        let fam = if e.x.legs.len() >= 2 { FAM_LEGS } else { FAM_FUTURES };
        Silent { fam, base: 0, terms: e.x.terms(), legs: (0..e.x.legs.len()).map(|i| e.x.leg_bytes_at(i)).collect(), moving: e.moving() }
    }

    /// A position with a token leg, of 183 or 249 bytes.
    pub fn of_token(t: &crate::token::TokenPosition) -> Silent {
        let mut legs: Vec<Vec<u8>> = (0..t.x.legs.len()).map(|i| t.x.leg_bytes_at(i)).collect();
        legs.push(t.tl.bytes());
        Silent { fam: FAM_TOKEN, base: 0, terms: t.terms(), legs, moving: t.moving() }
    }

    /// A position of option legs, of 183 bytes (O1, O2) or 249 (O3a, O3b).
    pub fn of_option(o: &crate::options::OptionBilateral) -> Silent {
        Silent { fam: FAM_OPTIONS, base: o.base, terms: o.terms(), legs: o.legs.iter().map(|l| l.bytes()).collect(), moving: o.moving() }
    }

    /// Whether it is of the 249 form.
    pub fn behind_form(&self) -> bool {
        self.moving.len() == 249
    }

    /// The state script that states on it.
    pub fn script(&self) -> &'static str {
        match (self.behind_form(), self.fam) {
            (false, _) => "KpfBiStateNoPrice",
            (true, FAM_OPTIONS) => "KpfBiStateNoPriceOptionBehind",
            (true, _) => "KpfBiStateNoPriceBehind",
        }
    }

    /// The part of it that states on it: of one leg, or of several (docs/DESIGN-SPLIT.md).
    pub fn part(&self) -> &'static str {
        match (self.script(), self.n() == 1) {
            ("KpfBiStateNoPrice", true) => "KpfBiStateNoPriceOne",
            ("KpfBiStateNoPrice", false) => "KpfBiStateNoPriceLegs",
            ("KpfBiStateNoPriceBehind", true) => "KpfBiStateNoPriceOneBehind",
            ("KpfBiStateNoPriceBehind", false) => "KpfBiStateNoPriceLegsBehind",
            (name, _) => name,
        }
    }

    /// The number of legs the count says.
    pub fn n(&self) -> usize {
        (at8(&self.moving, 157) % MARK).max(0) as usize
    }

    /// Bit i set where leg i is the family's longer leg (129 bytes under a holding fee, 138 an option; review S8).
    pub fn mask(&self) -> i64 {
        self.legs.iter().enumerate().filter(|(_, l)| l.len() == 129 || l.len() == 138).map(|(i, _)| 1i64 << i).sum()
    }

    /// The legs one after the other, as the scripts are shown them.
    pub fn legs_bytes(&self) -> Vec<u8> {
        self.legs.concat()
    }

    /// The root of the legs and the chain of the legs before the last.
    pub fn roots(&self) -> ([u8; 32], [u8; 32]) {
        let mut h = [0u8; 32];
        let mut pre = h;
        for l in &self.legs {
            pre = h;
            h = blake2b(&[&h[..], l].concat());
        }
        (h, pre)
    }

    pub fn root(&self) -> [u8; 32] {
        self.roots().0
    }

    /// Its fixed part: the family's mark (a token's, an option's and its base) first, the mark of several legs last.
    pub fn fixed(&self) -> [u8; 32] {
        let pf = match self.fam {
            FAM_TOKEN => i9(35),
            FAM_OPTIONS => [i9(38), i9(self.base)].concat(),
            _ => vec![],
        };
        let sf = if self.fam == FAM_LEGS { i9(34) } else { vec![] };
        blake2b(&[pf, self.terms.clone(), p33(&self.root()), sf].concat())
    }

    pub fn hash(&self) -> [u8; 32] {
        blake2b(&[p33(&self.fixed()), self.moving.clone()].concat())
    }

    /// What `KpfStmtVoid` is shown of the position a statement binds: the push of its fixed part's hash and its moving
    /// part.
    pub fn shown(&self) -> Vec<u8> {
        [p33(&self.fixed()), self.moving.clone()].concat()
    }

    /// The key of `side` (raw), as the moving part has it.
    pub fn key_of(&self, side: i64) -> [u8; 32] {
        let at = (33 * side - 32) as usize;
        self.moving[at..at + 32].try_into().expect("32 bytes")
    }

    pub fn margin_of(&self, side: i64) -> i64 {
        at8(&self.moving, (58 + 9 * side) as usize)
    }

    /// Whether `side` is behind its reserve (the 249 form, its id not nothing).
    pub fn behind(&self, side: i64) -> bool {
        self.behind_form() && self.moving[(151 + 33 * side) as usize..(183 + 33 * side) as usize] != [0u8; 32]
    }

    /// The side's cooldown: before it the side states nothing.
    pub fn time_of(&self, side: i64) -> i64 {
        at8(&self.moving, (166 + 9 * (side - 1)) as usize)
    }

    /// Q: the terms' fallback period, a day at the least (decision 150).
    pub fn quiet(&self) -> i64 {
        at8(&self.terms, QUIET_AT).max(QUIET_LEAST)
    }

    /// The day asked of leg `k` (1-based) at `t0`: its day D where it is an option ended at t0, else nothing; refused
    /// where another option leg ended at t0 on another day (review S2: drop it at its day note first, or name it).
    pub fn day_asked(&self, k: usize, t0: i64) -> Result<i64> {
        let lk = self.legs.get(k.wrapping_sub(1)).ok_or_else(|| Error::Invalid(format!("leg {k} is not one of the position's {} legs", self.legs.len())))?;
        let asked = if lk.len() == 138 && at8(lk, 112) <= t0 { at8(lk, 112) } else { 0 };
        for (i, l) in self.legs.iter().enumerate() {
            if l.len() == 138 && at8(l, 112) <= t0 && at8(l, 112) != asked {
                return no(format!(
                    "leg {} is an option ended at its day D {} with another day than the one asked ({}): an ended leg whose day note stands is dropped first (`position drop`), one without its note is named, its day asked (docs/DESIGN-SILENCE.md 3.1, review S2)",
                    i + 1,
                    at8(l, 112),
                    if asked == 0 { "none".to_string() } else { asked.to_string() }
                ));
            }
        }
        Ok(asked)
    }

    /// What `side` states naming leg `k` at `t0`: 122 bytes.
    pub fn said(&self, side: i64, k: usize, t0: i64) -> Result<Vec<u8>> {
        if side != 1 && side != 2 {
            return no("the side is a (1) or b (2)");
        }
        let asked = self.day_asked(k, t0)?;
        let lk = &self.legs[k - 1];
        Ok([sm8(side).to_vec(), sm8(k as i64).to_vec(), sm8(asked).to_vec(), lk[..66].to_vec(), self.key_of(3 - side).to_vec()].concat())
    }

    /// A's gain at every leg's entry (decisions 153 to 155): each fee leg's fee from its clock to `t0` + Q, signed as its
    /// direction says; each option unwound, its premium `x n` back to its holder less `I`, its worth exercised at its
    /// entry, not below nothing (review S3). None where 64 bits do not hold it.
    pub fn gain(&self, t0: i64) -> Option<i64> {
        let tq = t0.checked_add(self.quiet())?;
        let mut g: i64 = 0;
        for l in &self.legs {
            let (dir, sz, sc) = (at8(l, 94), at8(l, 85), at8(l, 67));
            if l.len() == 129 {
                let mut af = at8(l, 112);
                let from = at8(l, 121);
                let tk = if tq > from { ((tq - from) / TICK).min(TICKS_MAX) } else { 0 };
                let mut sg = 1;
                if af < 0 {
                    af = -af;
                    sg = -1;
                }
                if dir == 1 {
                    sg = -sg;
                }
                let day = quote_at(sz, sc, af)?;
                let owed = (day / 1000).checked_mul(tk)?.checked_add(((day % 1000).checked_mul(tk)? + 999) / 1000)?;
                g = g.checked_add(sg * owed)?;
            }
            if l.len() == 138 {
                let mut va = quote_at(sz, sc, at8(l, 103))?.checked_sub(quote_at(sz, sc, dir / 8)?)?;
                if dir % 8 > 4 {
                    va = -va;
                }
                let v = quote_at(sz, sc, at8(l, 121))?.checked_sub(va.max(0))?.max(0);
                g = g.checked_add(if dir % 2 == 0 { -v } else { v })?;
            }
        }
        Some(g)
    }

    /// The vault note's entry of a token position: every unit back to the token side's key (u 0).
    fn vault_entry(&self) -> Option<(Out, bool)> {
        let tl = self.legs.last()?;
        let ts = at8(tl, 94) - 70;
        if ts != 1 && ts != 2 {
            return None;
        }
        let (to, owner) = (&self.moving[(66 - 33 * ts) as usize..(99 - 33 * ts) as usize], &self.moving[(33 * ts - 33) as usize..(33 * ts) as usize]);
        let h = blake2b(&[i9(12), i9(36), p33(&blake2b(&[&[0u8; 32][..], tl].concat())), to.to_vec(), i9(0), owner.to_vec()].concat());
        Some((Out { key: false, to: h, value: VAULT_VALUE }, true))
    }

    /// The fallback close's outputs (docs/DESIGN-SILENCE.md 3.3) at `t0`, the object holding `held`, and the side whose
    /// note it is and what the note asks (`r`, `ak`), as the state scripts count them. None where the script refuses
    /// (the position holds too little, or the arithmetic does not hold).
    pub fn fallback(&self, t0: i64, held: i64) -> Option<(Outs, i64, i64)> {
        let g = self.gain(t0)?;
        let (am0, bm0) = (self.margin_of(1), self.margin_of(2));
        let vault = if self.fam == FAM_TOKEN { VAULT_VALUE } else { 0 };
        let mut v: Vec<(Out, bool)> = vec![];
        let (mut r, mut ak) = (2, g);
        if !self.behind_form() {
            let pot = am0.checked_add(bm0)?;
            if held < pot.checked_add(vault)? || pot < PAY_MIN {
                return None;
            }
            let mut am = am0.checked_add(g)?.clamp(0, pot);
            let mut bm = pot - am;
            if am < PAY_MIN {
                bm += am;
                am = 0;
            }
            if bm < PAY_MIN {
                am += bm;
                bm = 0;
            }
            if am >= PAY_MIN {
                v.push((Out { key: true, to: self.key_of(1), value: am }, false));
            }
            if bm >= PAY_MIN {
                v.push((Out { key: true, to: self.key_of(2), value: bm }, false));
            }
            r = 0;
            ak = 0;
        } else {
            let (ba, bb) = (self.behind(1) as i64, self.behind(2) as i64);
            if ba + bb == 0 || (self.fam == FAM_TOKEN && ba + bb == 2) || (self.fam == FAM_OPTIONS && ba + bb != 1) {
                return None;
            }
            if held < am0.checked_add(bm0)?.checked_add(BEHIND_LEAST * (ba + bb))?.checked_add(vault)? {
                return None;
            }
            let mv = &self.moving;
            let z = [0u8; 32];
            let (root, pre) = self.roots();
            if ba + bb == 2 {
                if g < 0 {
                    r = 1;
                    ak = -g;
                }
                let h = blake2b(&[i9(12), mv[(150 + 33 * r) as usize..(183 + 33 * r) as usize].to_vec(), i9(33), p33(&root), i9(r), mv[(249 - 33 * r) as usize..(282 - 33 * r) as usize].to_vec(), mv[(66 - 33 * r) as usize..(99 - 33 * r) as usize].to_vec(), i9(ak)].concat());
                v.push((Out { key: false, to: h, value: 2 * BEHIND_LEAST }, false));
            } else {
                let p = 1 + ba;
                r = 3 - p;
                let mp = self.margin_of(p);
                let gp = if p == 2 { -g } else { g };
                let mut c = (-gp).max(0).min(mp);
                let mut due = mp - c;
                if due < PAY_MIN {
                    c += due;
                    due = 0;
                }
                ak = gp.max(0);
                let nr = if self.fam == FAM_TOKEN { pre } else { root };
                let h = if self.fam == FAM_OPTIONS && bb == 0 {
                    blake2b(&[i9(12), mv[183..216].to_vec(), i9(33), p33(&z), i9(0), p33(&z), p33(&z), i9(0)].concat())
                } else {
                    blake2b(&[i9(12), mv[(150 + 33 * r) as usize..(183 + 33 * r) as usize].to_vec(), i9(33), p33(&nr), i9(r), p33(&z), mv[(33 * p - 33) as usize..(33 * p) as usize].to_vec(), i9(ak)].concat())
                };
                v.push((Out { key: false, to: h, value: BEHIND_LEAST + c }, false));
                if due >= PAY_MIN {
                    v.push((Out { key: true, to: self.key_of(p), value: due }, false));
                }
            }
        }
        if self.fam == FAM_TOKEN {
            v.push(self.vault_entry()?);
        }
        Some((Outs::with_notes(&v)?, r, ak))
    }

    /// The bond of `side`'s statement of no price at `t0` (decision 151): twice the greatest of the lesser margin, the
    /// counter margin asked of the stater, an option position's base and, on the 249 form, what the note asks of a reserve
    /// not the stater's own, whole (decision 165), at the bond rate, rounded down, 0.2 KAS at the least; a token position's
    /// adds a fifth of what its token counts at its cap less the haircut.
    pub fn bond(&self, side: i64, t0: i64, held: i64) -> Option<i64> {
        let (_, r, ak) = self.fallback(t0, held)?;
        let mv = &self.moving;
        let mut lesser = self.margin_of(1).min(self.margin_of(2));
        lesser = lesser.max(at8(mv, (130 - 9 * (side - 1)) as usize)).max(self.base);
        if r > 0 && self.key_of(r) != self.key_of(side) && ak > lesser {
            lesser = ak;
        }
        let twice = lesser.checked_mul(2)?;
        let rate = at8(mv, 112);
        let mut bond = (twice / BPS).checked_mul(rate)?.checked_add((twice % BPS).checked_mul(rate)? / BPS)?.max(NOTE_MIN);
        if self.fam == FAM_TOKEN {
            let tl = self.legs.last()?;
            let wc = quote_at(at8(tl, 85), at8(tl, 67), at8(tl, 76))?;
            let hc = BPS - at8(tl, 103);
            bond = bond.checked_add(((wc / BPS).checked_mul(hc)?.checked_add((wc % BPS).checked_mul(hc)? / BPS)?) / BOND_PART)?;
        }
        Some(bond)
    }

    /// The moving part the statement binds: `side`'s time written, `t0 + 2 (max delay + 2 dispute periods) + 1` (the
    /// position's own dispute period, not Q).
    pub fn bound(&self, side: i64, t0: i64) -> Silent {
        let (late, dp) = (at8(&self.moving, 94), at8(&self.moving, 103));
        let at = (166 + 9 * (side - 1)) as usize;
        let mut mv = self.moving.clone();
        mv[at..at + 8].copy_from_slice(&sm8(t0 + 2 * (late + 2 * dp) + 1));
        Silent { moving: mv, ..self.clone() }
    }

    /// Why the state script refuses `stater`'s statement of no price of `side` naming leg `k` at `t0`, the object
    /// holding `held`, None where it takes it (the tool's mirror of the script's `require`s, but the signature).
    pub fn refusal(&self, side: i64, k: usize, t0: i64, held: i64, stater: &[u8; 32]) -> Option<String> {
        let mv = &self.moving;
        if self.fam < 0 || self.fam > 3 || (!self.behind_form() && self.fam == FAM_LEGS) || (self.fam != FAM_OPTIONS && self.base != 0) || self.base < 0 {
            return Some("not a family a statement of no price takes".into());
        }
        if side != 1 && side != 2 {
            return Some("the side is a (1) or b (2)".into());
        }
        if self.key_of(side) != *stater {
            return Some(format!("the stater is not side {}'s key: a statement of no price is the side's own (docs/DESIGN-SILENCE.md 3.1)", if side == 1 { "a" } else { "b" }));
        }
        if t0 < 0 || t0 >= LOCK_TIME_THRESHOLD || t0 % GRID != 0 {
            return Some("t0 is a time of the price grid (a multiple of 100 DAA)".into());
        }
        if t0 < self.time_of(side) {
            return Some(format!("the side's cooldown is DAA {}: it states nothing before it", self.time_of(side)));
        }
        if self.n() != self.legs.len() || self.legs.is_empty() || self.legs.len() > LEGS_MAX || k == 0 || k > self.legs.len() {
            return Some(format!("leg {k} is not one of the position's {} legs", self.legs.len()));
        }
        if let Err(e) = self.day_asked(k, t0) {
            return Some(e.to_string());
        }
        if !(0..LATE_AGAIN).contains(&at8(mv, 94)) {
            return Some("the max delay is out of range".into());
        }
        if self.quiet() >= LOCK_TIME_THRESHOLD {
            return Some("the terms' fallback period is beyond a time".into());
        }
        if self.fallback(t0, held).is_none() || self.bond(side, t0, held).is_none() {
            return Some("the position holds less than its margins and leasts, its margins are below a payment, or its numbers are beyond the script's arithmetic: no fallback close is written".into());
        }
        None
    }

    /// `stater`'s statement of no price of `side` naming leg `k` at `t0` (the object holding `held`) and what it says:
    /// kind 6, Q in the place of the dispute period, the outputs of the fallback close bound (decisions 146 to 155).
    pub fn statement(&self, side: i64, k: usize, t0: i64, held: i64) -> Result<(Statement, Vec<u8>)> {
        let stater = self.key_of(side);
        if let Some(why) = self.refusal(side, k, t0, held, &stater) {
            return no(why);
        }
        let said = self.said(side, k, t0)?;
        let (outs, _, _) = self.fallback(t0, held).ok_or_else(|| Error::Invalid("no fallback close".into()))?;
        let bond = self.bond(side, t0, held).ok_or_else(|| Error::Invalid("no bond".into()))?;
        let st = Statement { position: self.bound(side, t0).hash(), dispute_period: self.quiet(), max_delay: at8(&self.moving, 94), kind: KIND_NO_PRICE, t0, arg: blake2b(&said), outs, bond, stater_key: stater, held };
        Ok((st, said))
    }
}

/// How long a day note stood before t0 for the stater of "no day note of D" to have seen it (`KpfBiAnswerNoPrice.SEEN`):
/// a minute.
pub const SEEN: i64 = 600;

/// How a statement of no price at `t0` that asks `asked` (a day, or nothing) is answered by a price of the time `tc` (a
/// citation's time, or a day note's day; `noted` where it is a day note: its output's landing): refused (None), or how it
/// ends (review S1; decision 367 of docs/DESIGN-STAKE-CAP.md).
pub fn ending(t0: i64, asked: i64, tc: i64, noted: Option<u64>) -> Option<Ending> {
    if asked > 0 {
        return noted.filter(|_| tc == asked).map(|landed| if landed as i64 + SEEN <= t0 { Ending::False } else { Ending::Ended });
    }
    if tc < t0 {
        return None;
    }
    Some(if tc - t0 <= P_PRICE { Ending::False } else { Ending::Ended })
}

/// What a statement of no price says, read back: (side, k, the day asked, leg k's market and committee, the other side's
/// key).
pub fn said_read(said: &[u8]) -> Option<(i64, i64, i64, [u8; 32], [u8; 32], [u8; 32])> {
    if said.len() != SAID_LEN || said[24] != 0x20 || said[57] != 0x20 {
        return None;
    }
    Some((at8(said, 0), at8(said, 8), at8(said, 16), said[25..57].try_into().ok()?, said[58..90].try_into().ok()?, said[90..122].try_into().ok()?))
}

/// `KpfBiStateNoPrice.state` (or its twins of the 249 form): `side`'s statement of no price naming leg `k` at `t0` on the
/// position (input 0, its object of the state `position.s.hash()`); the side's key signs. Output 0 the statement, holding
/// the position's coins and the bond; output 1 the copy. Locked to `t0`. Returns the transaction, the statement and what
/// it says.
#[allow(clippy::too_many_arguments)]
pub fn no_price_state(lib: &[u8; 32], position: &OLive<Silent>, script: &LibScript, side: i64, k: usize, t0: i64, p: Payer) -> Result<(OBuilt, Statement, Vec<u8>)> {
    let (st, said) = position.s.statement(side, k, t0, position.value as i64)?;
    Ok((no_price_state_as(lib, position, script, &st, &said, p)?, st, said))
}

/// [`no_price_state`] of the statement `st` and what it says, `said`, as they are given: nothing is checked here (a test's
/// forgery; what the script refuses is refused when it is run). The stater's key signs.
pub fn no_price_state_as(lib: &[u8; 32], position: &OLive<Silent>, script: &LibScript, st: &Statement, said: &[u8], p: Payer) -> Result<OBuilt> {
    let a = &position.s;
    let name = a.script();
    let mut d = ODraft::new(p.rate, FeeMode::Relay);
    let id = slot_in(&mut d, lib, position, &a.hash(), 1, 0, "position", 0)?;
    let mut args = head(0);
    let (t0, said, key) = (st.t0, said.to_vec(), st.stater_key);
    match name {
        "KpfBiStateNoPrice" => args.extend([bv(a.moving.clone()), iv(a.fam), iv(a.base), bv(a.terms.clone()), bv(a.legs_bytes()), iv(a.mask()), iv(t0), bv(said), bv(key.to_vec()), Arg::Sig(key)]),
        "KpfBiStateNoPriceBehind" => args.extend([bv(a.moving.clone()), iv(a.fam), bv(a.terms.clone()), bv(a.legs_bytes()), iv(a.mask()), iv(t0), bv(said), bv(key.to_vec()), Arg::Sig(key)]),
        _ => args.extend([bv(a.moving.clone()), iv(a.base), bv(a.terms.clone()), bv(a.legs_bytes()), iv(t0), bv(said), bv(key.to_vec()), Arg::Sig(key)]),
    }
    let (_, lid) = copy_in(&mut d, lib, script, name, "state", args)?;
    d.lock(t0.max(0) as u64);
    d.out(position.value + st.bond.max(0) as u64, hash_spk(lib, &st.hash()), Some((0, id)), "statement of no price", None);
    keep_out(&mut d, script, 1, lid)?;
    d.fund(p.funds, &p.change_to);
    d.finish()
}

/// Where the price that answers a statement of no price is read: a citation (a copy of `KpfPriceCite` citing a note of
/// the leg's committee and market), or the committee's day note (spent by its `read` and written again).
pub enum NoPriceSource<'a> {
    Cite(&'a LibScript, &'a crate::thin_build::Cited),
    Day(&'a OLive<crate::committee::DayNote>),
}

impl NoPriceSource<'_> {
    /// The time of the price: a citation's time, or a day note's day; and whether it is a day note.
    pub fn time(&self) -> (i64, bool) {
        match self {
            NoPriceSource::Cite(_, n) => (n.note.t0, false),
            NoPriceSource::Day(note) => (note.s.day, true),
        }
    }
}

/// How the price `source` ends the statement of no price `c` that says `said`, or why it does not (the model of
/// `KpfBiAnswerNoPrice`'s `require`s).
pub fn answer_refusal(c: &Statement, said: &[u8], source: &NoPriceSource) -> Result<Ending> {
    if c.kind != KIND_NO_PRICE || blake2b(said) != c.arg {
        return no("the statement is not of no price (kind 6), or what is shown as said is not what it states");
    }
    let (_, _, asked, market, committee, _) = said_read(said).ok_or_else(|| Error::Invalid("what is said is not a statement of no price's 122 bytes".into()))?;
    match source {
        NoPriceSource::Cite(_, n) => {
            if n.note.committee != committee || n.note.market != market {
                return no("the citation is not of the leg's committee and market");
            }
        }
        NoPriceSource::Day(note) => {
            if note.s.committee != committee || note.s.market != market || note.id.map(|h| h.as_bytes()) != Some(committee) {
                return no("the day note is not of the leg's committee (under its id) and market");
            }
        }
    }
    let (tc, _) = source.time();
    let noted = match source {
        NoPriceSource::Cite(..) => None,
        NoPriceSource::Day(note) => Some(note.daa),
    };
    ending(c.t0, asked, tc, noted).ok_or_else(|| {
        Error::Invalid(if asked > 0 { format!("the statement asks the day note of D {asked}: that day note alone answers it") } else { format!("the price is of DAA {tc}, before the statement's time {}: it answers only a time at or after it", c.t0) })
    })
}

/// `KpfBiAnswerNoPrice.answer`: anyone ends the statement of no price `obj` (what it says: `said`) by a price; `rkey` is
/// paid for the answer. Input 0 the statement, 1 the copy, 2 the citation or the day note. Outputs 0 the position as the
/// statement binds it (holding the bond less), 1 the copy, 2 the citing copy or the day note again, then the funder's
/// change, then the bond's two payments: false (a price of a time from t0 to t0 + `P_PRICE`, or a day note [`SEEN`] older than t0), the rest of the bond to the
/// other side's key and half of it (rounded down) to `rkey`, last; ended, the rest to the stater and `ENDER_PAY` to
/// `rkey`, last. Refused where the price does not answer it.
pub fn no_price_answer(lib: &[u8; 32], obj: &OLive<Statement>, said: &[u8], script: &LibScript, source: NoPriceSource, rkey: [u8; 32], p: Payer) -> Result<(OBuilt, Ending)> {
    let how = answer_refusal(&obj.s, said, &source)?;
    Ok((no_price_answer_as(lib, obj, said, script, source, rkey, how, p)?, how))
}

/// [`no_price_answer`] paying as `how` says, nothing checked here (a test's forgery: what the script refuses is refused
/// when it is run). Where `rkey` funds it (`p.change_to`), its pay is the funder's change, the last output, and no
/// output of its own is written (an output of 0.1 KAS weighs 100,000 grams of storage mass, as a late void's ender's pay:
/// `thin_build::VOID_FOLD_ROOM`), unless the change would hold less than the pay and that room.
#[allow(clippy::too_many_arguments)]
pub fn no_price_answer_as(lib: &[u8; 32], obj: &OLive<Statement>, said: &[u8], script: &LibScript, source: NoPriceSource, rkey: [u8; 32], how: Ending, p: Payer) -> Result<OBuilt> {
    let pay = match how {
        Ending::False => obj.s.bond / 2,
        Ending::Ended => ENDER_PAY,
    };
    if rkey == p.change_to {
        if let Ok(b) = answer_built(lib, obj, said, script, &source, rkey, how, Payer { funds: p.funds, change_to: p.change_to, rate: p.rate }, true) {
            if b.change.is_some_and(|c| b.tx.outputs[c].value as i64 >= pay + crate::thin_build::VOID_FOLD_ROOM) {
                return Ok(b);
            }
        }
    }
    answer_built(lib, obj, said, script, &source, rkey, how, p, false)
}

#[allow(clippy::too_many_arguments)]
fn answer_built(lib: &[u8; 32], obj: &OLive<Statement>, said: &[u8], script: &LibScript, source: &NoPriceSource, rkey: [u8; 32], how: Ending, p: Payer, fold: bool) -> Result<OBuilt> {
    let c = &obj.s;
    let other: [u8; 32] = said.get(90..122).and_then(|b| b.try_into().ok()).unwrap_or([0; 32]);
    let band = match &source {
        NoPriceSource::Cite(..) => (0, 0, 0, 0, 0),
        NoPriceSource::Day(note) => (note.s.day, note.s.price, note.s.spread, note.s.lo, note.s.hi),
    };
    let mut d = ODraft::new(p.rate, FeeMode::Relay);
    let id = slot_in(&mut d, lib, obj, &c.hash(), 1, 0, "statement of no price", 0)?;
    let mut args = head(0);
    args[0] = bv([0i64, 2, 2].iter().flat_map(|w| sm8(*w)).collect());
    args.extend([bv(c.position.to_vec()), iv(c.t0), bv(said.to_vec()), bv(c.outs.hash().to_vec()), iv(c.bond), bv(c.stater_key.to_vec()), iv(c.dispute_period), iv(c.max_delay), iv(c.held), bv(rkey.to_vec()), iv(band.0), iv(band.1), iv(band.2), iv(band.3), iv(band.4)]);
    let (_, lid) = copy_in(&mut d, lib, script, "KpfBiAnswerNoPrice", "answer", args)?;
    let at = match source {
        NoPriceSource::Cite(cs, cited) => crate::thin_build::cite_in(&mut d, lib, cs, cited)?.0,
        NoPriceSource::Day(note) => crate::committee_build::day_note_read(&mut d, note, "the day note"),
    };
    d.out(obj.value - c.bond as u64, hash_spk(lib, &c.position), Some((0, id)), "the position again", None);
    keep_out(&mut d, script, 1, lid)?;
    match source {
        NoPriceSource::Cite(cs, _) => crate::thin_build::cite_out(&mut d, cs, at, Hash::from_bytes(*lib))?,
        NoPriceSource::Day(note) => {
            let rid = note.id.ok_or_else(|| Error::Invalid("the day note carries no covenant id".into()))?;
            let o = d.obj(crate::oracle_build::OObj::C(crate::committee_build::CObj::DayNote(note.s)), note.value, Some((at as u16, rid)), "the day note, again");
            if o != at {
                return no("the day note is not written again at its input's index");
            }
        }
    }
    let (pay, to) = match how {
        Ending::False => (c.bond / 2, other),
        Ending::Ended => (ENDER_PAY, c.stater_key),
    };
    if fold {
        d.fund_inputs(p.funds);
        d.last(c.bond - pay, &to, "the rest of the bond", &p.change_to);
        d.change_out(&p.change_to, "the change, with the answer's pay");
    } else {
        d.fund(p.funds, &p.change_to);
        d.last(c.bond - pay, &to, "the rest of the bond", &p.change_to);
        d.payout(pay, &rkey, "to who answered");
    }
    let _ = code_of("KpfBiAnswerNoPrice")?;
    d.finish()
}

// ---------------------------------------------------------------- the file of a statement of no price

/// The first byte of a statement of no price among a bilateral registry's objects (`BilateralObj::NoPrice`).
pub const NO_PRICE_OBJ_TAG: u8 = 40;

/// The field of a position's file that holds its family's object: `bilateral` (a position of both margins or of 249
/// bytes, `BilateralObj`), `option` (`OptionObj`), `token` (`TokenObj`).
pub const FAMILY_FIELDS: [&str; 3] = ["bilateral", "option", "token"];

/// A statement of no price as its file keeps it: the position it binds as the script is shown it (`on`, the stater's
/// time written), the statement and what it says, and the same position as its family's file keeps it (`field`, one of
/// `FAMILY_FIELDS`, and that family's object's bytes), which an answer or a void writes again.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NoPriceObj {
    pub on: Silent,
    pub st: Statement,
    pub said: Vec<u8>,
    pub field: u8,
    pub family: Vec<u8>,
}

impl Silent {
    /// Its bytes in a file: the family, the base, the terms, the count of legs and each leg's length and bytes, the
    /// moving part's length (two bytes) and the moving part.
    pub fn bytes(&self) -> Vec<u8> {
        let mut v = [vec![self.fam as u8], sm8(self.base).to_vec(), self.terms.clone(), vec![self.legs.len() as u8]].concat();
        for l in &self.legs {
            v.push(l.len() as u8);
            v.extend(l);
        }
        v.extend((self.moving.len() as u16).to_le_bytes());
        v.extend(&self.moving);
        v
    }

    /// Read back from the front of `b`, and how many bytes it took.
    pub fn read(b: &[u8]) -> Option<(Silent, usize)> {
        let fam = *b.first()? as i64;
        let base = int8(b.get(1..9)?);
        let terms = b.get(9..99)?.to_vec();
        let n = *b.get(99)? as usize;
        let mut at = 100;
        let mut legs = vec![];
        for _ in 0..n {
            let len = *b.get(at)? as usize;
            if ![111, 129, 138, 144].contains(&len) {
                return None;
            }
            legs.push(b.get(at + 1..at + 1 + len)?.to_vec());
            at += 1 + len;
        }
        let ml = u16::from_le_bytes(b.get(at..at + 2)?.try_into().ok()?) as usize;
        if ml != 183 && ml != 249 {
            return None;
        }
        let moving = b.get(at + 2..at + 2 + ml)?.to_vec();
        Some((Silent { fam, base, terms, legs, moving }, at + 2 + ml))
    }
}

impl NoPriceObj {
    pub fn hash(&self) -> [u8; 32] {
        self.st.hash()
    }

    /// The field of its family's file.
    pub fn field_name(&self) -> &'static str {
        FAMILY_FIELDS.get(self.field as usize).copied().unwrap_or("bilateral")
    }

    pub fn encode(&self) -> Vec<u8> {
        [vec![NO_PRICE_OBJ_TAG], self.on.bytes(), crate::bilateral::stated_bytes(&self.st), self.said.clone(), vec![self.field], self.family.clone()].concat()
    }

    /// Read back (without its first byte, the tag): held to the statement's position and words.
    pub fn decode(rest: &[u8]) -> Result<NoPriceObj> {
        let bad = |why: &str| Error::Decode(format!("not the state of a statement of no price: {why}"));
        let (on, at) = Silent::read(rest).ok_or_else(|| bad("the position it binds"))?;
        let (st, n) = crate::bilateral::stated_read(&rest[at..]).ok_or_else(|| bad("the statement"))?;
        let at = at + n;
        let said = rest.get(at..at + SAID_LEN).ok_or_else(|| bad("what it says"))?.to_vec();
        let field = *rest.get(at + SAID_LEN).ok_or_else(|| bad("its family's field"))?;
        let family = rest[at + SAID_LEN + 1..].to_vec();
        if st.kind != KIND_NO_PRICE || st.position != on.hash() || st.arg != blake2b(&said) || field as usize >= FAMILY_FIELDS.len() {
            return Err(bad("the statement is not of kind 6, of the position and the words its file gives"));
        }
        Ok(NoPriceObj { on, st, said, field, family })
    }

    /// When the fallback close may first be applied: Q after its landing.
    pub fn applies_from(&self, landed: u64) -> i64 {
        landed as i64 + self.st.dispute_period
    }
}

/// The three state scripts of a statement of no price.
pub const STATE_SCRIPTS: [&str; 3] = ["KpfBiStateNoPrice", "KpfBiStateNoPriceBehind", "KpfBiStateNoPriceOptionBehind"];

/// The arguments an input's signature script shows to the entry of one of `names` it spends a copy of, by their names:
/// the script, and each argument's bytes. None where it spends a copy of none of them, or another entry's.
fn entry_args(i: &kaspa_consensus_core::tx::TransactionInput, names: &[&'static str]) -> Option<(&'static str, Vec<(String, Vec<u8>)>)> {
    let mut p = crate::thin_read::pushes(&i.signature_script)?;
    let (redeem, tag) = (p.pop()?, p.pop()?);
    // (A source of several scripts is told by the bytes of any of its parts, and named by its own name.)
    let name = names.iter().flat_map(|n| crate::split::parts_of(n)).find(|n| crate::bilateral_build::code_of(n).ok() == Some(&redeem[..]))?;
    let abi = crate::thin_artifacts::base(name)?;
    let (_, e) = abi.contracts.values().next()?.entries.iter().find(|(_, e)| e.dispatch_tag.as_bytes()[..] == tag[..])?;
    if e.params.len() != p.len() {
        return None;
    }
    Some((crate::split::whole_of(name), e.params.iter().map(|q| q.name.clone()).zip(p).collect()))
}

fn arg_of(args: &[(String, Vec<u8>)], k: &str) -> Option<Vec<u8>> {
    args.iter().find(|(n, _)| n == k).map(|(_, b)| b.clone())
}

/// A statement of no price as its own transaction says it (decision 134's reading, as a member reads a dispute).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Stated {
    pub script: &'static str,
    pub t0: i64,
    pub said: Vec<u8>,
    /// The position it is stated on, as its state script is shown it (decision 187): the moving part, the family, the
    /// base, the terms and the legs by the mask, the token leg the last of 144 bytes. None where its legs do not read so.
    pub on: Option<Silent>,
    /// The output of the position it spent, its input, and the library.
    pub position: kaspa_consensus_core::tx::TransactionOutpoint,
    pub input: usize,
    pub lib: [u8; 32],
    /// The output that holds the statement: the one that goes on from the position's input.
    pub output: Option<usize>,
}

/// Every statement of no price a transaction states: one a copy of a state script it spends, each with the position its
/// own `who` names (review A24D-2: a statement put behind another was read by nobody).
pub fn stated_in(tx: &kaspa_consensus_core::tx::Transaction) -> Vec<Stated> {
    let read = |copy: usize| {
        let (script, args) = entry_args(&tx.inputs[copy], &STATE_SCRIPTS)?;
        let (t0, said) = (crate::thin_read::num(&arg_of(&args, "t0")?)?, arg_of(&args, "said")?);
        if said.len() != SAID_LEN {
            return None;
        }
        let (input, lib, _) = crate::thin_read::object_named(tx, copy)?;
        let output = (0..tx.outputs.len()).find(|k| crate::thin_read::authorized_by(tx, *k) == Some(input));
        Some(Stated { script, t0, said, on: silent_in(script, &args), position: tx.inputs[input].previous_outpoint, input, lib, output })
    };
    (0..tx.inputs.len()).filter_map(read).collect()
}

/// The position a state script of a statement of no price was shown, read back from its arguments (`Stated::on`).
fn silent_in(script: &str, args: &[(String, Vec<u8>)]) -> Option<Silent> {
    let num = |k: &str| arg_of(args, k).and_then(|b| crate::thin_read::num(&b));
    let (moving, terms) = (arg_of(args, "moving")?, arg_of(args, "terms")?);
    let (fam, base) = match script {
        "KpfBiStateNoPrice" => (num("fam")?, num("base")?),
        "KpfBiStateNoPriceBehind" => (num("fam")?, 0),
        _ => (FAM_OPTIONS, num("base")?),
    };
    let legs = match arg_of(args, "leg") {
        Some(l) => vec![l],
        None => {
            let (all, mask) = (arg_of(args, "legs")?, num("mask")?);
            let n = (at8(&moving, 157) % MARK).max(0) as usize;
            let mut v = vec![];
            let mut at = 0;
            for k in 0..n {
                let len = if fam == FAM_TOKEN && k + 1 == n { 144 } else if mask >> k & 1 == 1 { if fam == FAM_OPTIONS { 138 } else { 129 } } else { 111 };
                v.push(all.get(at..at + len)?.to_vec());
                at += len;
            }
            if at != all.len() {
                return None;
            }
            v
        }
    };
    Some(Silent { fam, base, terms, legs, moving })
}

/// The token position `s` shows, where it is one (decision 187: the registry, which keeps no token position's file,
/// rebuilds a statement of no price of one from its state transaction alone).
pub fn token_of(s: &Silent) -> Option<crate::token::TokenPosition> {
    if s.fam != FAM_TOKEN {
        return None;
    }
    let (tl, others) = s.legs.split_last()?;
    let legs: Vec<crate::cross::XLeg> = others.iter().map(|l| (l.len() == 111).then(|| crate::thin::leg_read(l)).flatten()).collect::<Option<_>>()?;
    let t = crate::token::TokenPosition::from_parts(&s.terms, legs, crate::token::TokenLeg::read(tl)?, &s.moving).ok()?;
    (Silent::of_token(&t) == *s).then_some(t)
}

/// An answer of a statement of no price as its own transaction says it: the statement's `t0`, what it says (its leg's
/// committee and market among it), the day of the day note it is answered by (0 where a citation answers it), the
/// statement's output and the library.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Answer {
    pub t0: i64,
    pub said: Vec<u8>,
    pub day: i64,
    pub statement: kaspa_consensus_core::tx::TransactionOutpoint,
    pub lib: [u8; 32],
}

/// Every answer of a statement of no price a transaction sends (`KpfBiAnswerNoPrice.answer`), each read from the signature
/// script of its own copy. Wherever one stands, the committee of that leg signed a price of that market at or after `t0`
/// (decision 185: the count docs/DESIGN-SILENCE.md 5.3 says).
pub fn answered_in(tx: &kaspa_consensus_core::tx::Transaction) -> Vec<Answer> {
    let read = |copy: usize| {
        let (_, args) = entry_args(&tx.inputs[copy], &["KpfBiAnswerNoPrice"])?;
        let num = |k: &str| arg_of(&args, k).and_then(|b| crate::thin_read::num(&b));
        let (t0, said, day) = (num("t0")?, arg_of(&args, "said")?, num("dday")?);
        let (input, lib, _) = crate::thin_read::object_named(tx, copy)?;
        (said.len() == SAID_LEN).then(|| Answer { t0, said, day, statement: tx.inputs[input].previous_outpoint, lib })
    };
    (0..tx.inputs.len()).filter_map(read).collect()
}

/// How far apart the times are that the members post for a statement of no price past its `P_PRICE`: every member takes
/// the same multiple of it, so their posts of one time meet and make a quorum (review A24D-4, decision 443).
pub const LATE_STEP: i64 = P_PRICE;
/// The same once an hour of the statement passed with no quorum: fifteen minutes, so that a committee that is silent
/// pays its few speaking members' posts a hundred times a day at the most.
pub const LATE_STEP_AFTER: i64 = 9_000;
/// An hour of DAA.
const HOUR: i64 = 36_000;

/// The time whose kept signature a member posts for a statement of no price at `t0` that asks `asked` (a day, or
/// nothing), read at `now` (review S1, decision 158; review A24D-4, decision 443): D where it asks D; t0 where t0 is
/// within `P_PRICE` of now; else the newest multiple of `LATE_STEP` (of `LATE_STEP_AFTER` past an hour) at or after t0
/// it keeps, which is the other members' too; else the newest grid time it keeps from t0 on. With `sparing` (much of the
/// day's purse is spent) a multiple of `LATE_STEP` within `P_PRICE` too, the first from t0 on: one post then answers
/// every statement of those three minutes. None where it keeps none.
pub fn post_time(t0: i64, asked: i64, now: i64, sparing: bool, kept: &dyn Fn(i64) -> bool) -> Option<i64> {
    if asked > 0 {
        return kept(asked).then_some(asked);
    }
    if now - t0 <= P_PRICE {
        let t = if sparing { (t0 + LATE_STEP - 1).div_euclid(LATE_STEP) * LATE_STEP } else { t0 };
        if kept(t) {
            return Some(t);
        }
        if sparing {
            return None;
        }
    }
    let step = if now - t0 <= HOUR { LATE_STEP } else { LATE_STEP_AFTER };
    for step in [step, GRID] {
        let mut t = now.div_euclid(step) * step;
        while t >= t0 {
            if kept(t) {
                return Some(t);
            }
            t -= step;
        }
    }
    None
}
