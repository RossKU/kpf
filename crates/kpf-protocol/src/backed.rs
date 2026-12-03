//! A reserve-backed position in the form of `docs/ARCHITECTURE-CLEARING.md` 13: its user's coins and its legs, and nothing
//! of the clearing side (the other side is its reserve's ledger). The model of `KpfBackedAnswerRow` and `KpfBackedAnswerWithdrawClose`, with the
//! scripts' integer arithmetic.
//!
//! - A leg's entry stays. What the legs gained or lost counts for the user's standing and moves no coin until a leg
//!   leaves.
//! - Three kinds of statement: the user withdraws coins (7), legs close by the user's statement (8), a liquidation of the
//!   user (9). Each is stated with a trace, a row a leg, as a position's are; a row has a position's
//!   length (112 bytes) and other sums.
//! - A note's least of the user's coins is no coin of the position's in any test: it stays with the user whatever
//!   happens (review 47, F75).
//! - Two tests. **Standing** is of the net (the coins and what all the legs gained or lost, against the maintenance
//!   of the notional of all): it decides a liquidation. **What leaves as coins** (a withdrawal; what a leg that gained is asked
//!   of the reserve where it leaves alone) leaves the coins at the maintenance of the legs that stay and at what
//!   those have lost, each counted alone: a gain of a leg that stays is no coin.
//! - Six legs at most, counted in the moving part where a position has its first counter margin; and, where it has its
//!   second, the time before which the user states nothing again: a withdrawal and a close write their own time and
//!   twice the longest a statement lives, so that between two of them the position is free for a liquidation.
//! - A close is of one leg or of all. Of all, the reserve is asked the position's net, once, beyond the band. A leg
//!   that lost closes alone where the coins pay what it lost.
//! - A leg is opened by a statement of the user and of the reserve's holder (kind 10), stated in a transaction that
//!   spends the reserve: the ledger takes the leg there. The statement stands on the position marked (a push more in
//!   its moving part); ended, the mark is undone and a note takes the leg out of the ledger again.
//! - What a close writes is one note to the reserve ([`Left`]): the legs, the user's key, and what the reserve is
//!   asked; below zero where the position pays the reserve, and the note then holds those coins.

use crate::committee::blake2b;
use crate::cross::XLeg;
use crate::backed_row::{crow_after, CHead, CRow, Part, CHEAD_LEN, CROW_LEN};
use crate::error::{Error, Result};
use crate::reserve::{Left, NOTE_MIN};
use crate::state::{sm8, BPS, LOCK_TIME_THRESHOLD, LONG, SHORT};
use crate::thin::{leg_bytes, Position, Out, Outs, Row, Statement};

/// The user withdraws coins from a reserve-backed position.
pub const KIND_C_WITHDRAW: i64 = 7;
/// Legs close in a reserve-backed position by its user's statement: one, or all.
pub const KIND_C_LEG_CLOSE: i64 = 8;
/// A liquidation of a reserve-backed position's user.
pub const KIND_C_LIQUIDATE: i64 = 9;
/// One reserve-backed position made two: a leg leaves it for a position of its own (`docs/ARCHITECTURE-CLEARING.md` 16.2).
pub const KIND_C_SPLIT: i64 = 12;

/// A gain withdrawn of a leg that stays: the leg's entry is from now a price the user says, and what it gained
/// up to there is asked of the reserve (`docs/ARCHITECTURE-CLEARING.md` 16.3).
pub const KIND_C_MARK: i64 = 13;

/// A token leg leaves a reserve-backed position by its user's statement (`docs/ARCHITECTURE-CLEARING.md` 16.12).
pub const KIND_C_TOK_OUT: i64 = 14;
/// A token leg is sold in a liquidation of its user: the stater pays the position and has the vault note.
pub const KIND_C_TOK_SOLD: i64 = 15;
/// The note that a token leg left: the vault note its vault pays.
pub const NOTE_VAULT: i64 = 14;

/// Whether a kind is one of a reserve-backed position's own that `KpfStmtState` states (7 to 9, 12 to 15).
pub fn c_kind(kind: i64) -> bool {
    (KIND_C_WITHDRAW..=KIND_C_LIQUIDATE).contains(&kind) || (KIND_C_SPLIT..=KIND_C_TOK_SOLD).contains(&kind)
}

/// The tag of a vault's state, and of a token's market's name.
pub const VAULT_TAG: i64 = 16;
pub const SPOT_TAG: i64 = 18;

/// The token a vault holds: its covenant id, the hash of its program's template, the lengths of the program
/// before and after its state, and its extension commitment (`docs/ARCHITECTURE-CLEARING.md` 16.12).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TokenOf {
    pub id: [u8; 32],
    pub tpl: [u8; 32],
    pub pre: i64,
    pub suf: i64,
    pub ext: [u8; 32],
}

impl TokenOf {
    /// A token of the reference KCC-20 program (the one this crate has: `vendor/kob`).
    pub fn reference(id: [u8; 32], ext: [u8; 32]) -> TokenOf {
        let t = crate::artifacts::token_template();
        TokenOf { id, tpl: t.hash, pre: t.prefix.len() as i64, suf: t.suffix.len() as i64, ext }
    }

    /// The name of the market that prices the token: the hash of the token. No token is priced as another.
    pub fn market(&self) -> [u8; 32] {
        let i9 = |v: i64| [&[8u8][..], &sm8(v)].concat();
        blake2b(&[i9(SPOT_TAG), p33(&self.id), p33(&self.tpl), p33(&self.ext)].concat())
    }
}

/// A vault: an object under a covenant id of its own, which is the owner of the tokens held for one token leg of
/// a reserve-backed position. It says the id its position's objects are under, the token, and the amount.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Vault {
    pub rid: [u8; 32],
    pub token: TokenOf,
    pub amount: i64,
}

impl Vault {
    pub fn hash(&self) -> [u8; 32] {
        let i9 = |v: i64| [&[8u8][..], &sm8(v)].concat();
        let t = &self.token;
        blake2b(&[i9(12), i9(VAULT_TAG), p33(&self.rid), p33(&t.id), p33(&t.tpl), i9(t.pre), i9(t.suf), p33(&t.ext), i9(self.amount)].concat())
    }
}

/// A vault note: the note, under the position's id, that the token leg of the chain `chain` (the leg alone) left its
/// position, to the key `key`. The leg names its vault and the amount; the vault pays it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VaultNote {
    pub chain: [u8; 32],
    pub key: [u8; 32],
}

impl VaultNote {
    pub fn hash(&self) -> [u8; 32] {
        let i9 = |v: i64| [&[8u8][..], &sm8(v)].concat();
        blake2b(&[i9(12), i9(NOTE_VAULT), p33(&self.chain), p33(&self.key)].concat())
    }

    pub fn value(&self) -> i64 {
        NOTE_MIN
    }
}
/// The direction of a token leg (`docs/ARCHITECTURE-CLEARING.md` 16.12): a token held for the position, counted as
/// coins at its notional less a discount. Where a futures leg has its committee it names its vault, and where a
/// futures leg has its entry it says its discount, in basis points.
pub const DIR_SPOT: i64 = 7;

/// In the place of the leg that leaves: every leg.
pub const ALL: i64 = -1;
/// The most legs a reserve-backed position has (what one transaction liquidates under a call, and one note takes out).
pub const C_LEGS_MAX: usize = 6;

fn p33(h: &[u8; 32]) -> Vec<u8> {
    [&[0x20][..], h].concat()
}

// The engine's integers are 64 bits and checked, and have no least value: these are `None` where a script fails.
fn ck(v: Option<i64>) -> Option<i64> {
    v.filter(|x| *x != i64::MIN)
}
pub(crate) fn add(a: i64, b: i64) -> Option<i64> {
    ck(a.checked_add(b))
}
pub(crate) fn sub(a: i64, b: i64) -> Option<i64> {
    ck(a.checked_sub(b))
}
pub(crate) fn worth(n: i64, sc: i64, p: i64) -> Option<i64> {
    if sc == 0 {
        return None;
    }
    add(add(ck((n / sc).checked_mul(p))?, ck((n % sc).checked_mul(p / sc))?)?, ck((n % sc).checked_mul(p % sc))? / sc)
}
pub(crate) fn rate_up(w: i64, r: i64) -> Option<i64> {
    add(ck((w / BPS).checked_mul(r))?, add(ck((w % BPS).checked_mul(r))?, BPS - 1)? / BPS)
}
/// `x` by `num` over `den`, as the scripts compute it without the product leaving 64 bits: rounded up, or down.
/// Nothing where `den` is nothing.
fn over(x: i64, num: i64, den: i64, up: bool) -> Option<i64> {
    if den <= 0 {
        return Some(0);
    }
    let rest = ck((x % den).checked_mul(num))?;
    add(ck((x / den).checked_mul(num))?, if up { add(rest, den - 1)? / den } else { rest / den })
}

pub(crate) fn rate_down(w: i64, r: i64) -> Option<i64> {
    add(ck((w / BPS).checked_mul(r))?, ck((w % BPS).checked_mul(r))? / BPS)
}

/// What a reserve-backed position's leg says where a leg of a position no reserve backs has its committee (docs 17.2):
/// the time it was opened, and an option's expiry, strike and premium a unit (nothing, for a futures leg). Its committee
/// is its reserve's, shown apart wherever a price of it is answered. (A token leg names its vault there.)
pub fn leg_more(time: i64, day: i64, strike: i64, premium: i64) -> [u8; 32] {
    let mut b = [0u8; 32];
    for (i, x) in [time, day, strike, premium].iter().enumerate() {
        b[8 * i..8 * i + 8].copy_from_slice(&sm8(*x));
    }
    b
}

/// The time a reserve-backed position's leg was opened, as a script reads the eight bytes.
pub fn leg_time(l: &XLeg) -> i64 {
    let mut b: [u8; 8] = l.committee[..8].try_into().expect("eight bytes");
    let below = b[7] & 0x80 != 0;
    b[7] &= 0x7f;
    let m = i64::from_le_bytes(b);
    if below { -m } else { m }
}

/// A tick of a holding fee (docs 15.19): a thousandth of a day, at ten blocks a second.
pub const FEE_TICK: i64 = crate::holding::TICK;
/// The most ticks a count takes: an overflow bound alone (docs/DESIGN-SWITCHES.md, B.5).
pub const FEE_TICKS_MAX: i64 = crate::holding::TICKS_MAX;
/// The longest a leg's fee runs from its clock to its end at an entry: 30 days (docs/DESIGN-SWITCHES.md, B.5).
pub const FEE_TERM: i64 = crate::holding::TERM;
/// A leg's fee a unit a day is at most its entry over this, in size (50 basis points a day).
pub const FEE_CAP: i64 = crate::holding::CAP;
/// The most a futures leg with a fee is, in whole units, of what a leg is (`thin::leg_size_ok`): an eighth.
pub const FEE_SIZE_PART: i64 = crate::holding::SIZE_PART;

/// How long before its time a futures leg's fee is counted from: nothing as it is opened; two legs made one say it.
pub fn fee_back(l: &XLeg) -> i64 {
    crate::holding::back(l)
}

/// A futures leg's fee a unit a day, signed by the direction: above nothing the long pays the short, below nothing
/// the short pays the long (docs/DESIGN-SWITCHES.md, B.5). An option leg has its strike there.
pub fn fee_unit(l: &XLeg) -> i64 {
    crate::holding::unit(l)
}

/// The DAA score after which a futures leg's fee counts no more; nothing for a leg with no fee.
pub fn fee_end(l: &XLeg) -> i64 {
    crate::holding::end(l)
}

/// The fee a unit a day as side A pays it: above nothing side A pays, below nothing side B pays.
pub fn fee_of_a(l: &XLeg) -> i64 {
    crate::holding::of_a(l)
}

/// Whether side B, the side behind the reserve, pays the leg's fee.
pub fn fee_paid_by_b(l: &XLeg) -> bool {
    crate::holding::paid_by_b(l)
}

/// A futures leg that stands in a reserve-backed position, with the fee a unit a day `unit` where it had its own,
/// its clock and its end as they were.
pub fn leg_with_fee(l: &XLeg, unit: i64) -> XLeg {
    XLeg { committee: leg_more(leg_time(l), fee_back(l), unit, fee_end(l)), ..*l }
}

/// The time a futures leg's fee is counted from, its clock: its time, less what it says. `None`: it does not fit.
pub fn fee_from(l: &XLeg) -> Option<i64> {
    crate::holding::clock(l)
}

/// What a futures leg is charged a day, whichever side pays: its units' notional at the size of its fee.
pub fn fee_day(l: &XLeg) -> Option<i64> {
    crate::holding::day(l)
}

/// What a futures leg owes for being held at the time `t`, whichever side pays: from its clock to the earlier of `t`
/// and its end, rounded down (docs/DESIGN-SWITCHES.md, B.5, item 3).
pub fn fee_count(l: &XLeg, t: i64) -> Option<i64> {
    crate::holding::count(l, t)
}

/// What a futures leg owes for being held at the time `t`, as side A has it: above nothing where side A pays, below
/// nothing where side B pays. Side A's gain is less by it. `None`: a number does not fit (the script takes no
/// verdict).
pub fn fee_at(l: &XLeg, t: i64) -> Option<i64> {
    crate::holding::signed(l, t)
}

/// The leg's bound: where side B pays, its fee from its clock to its end, which its reserve's basis holds.
pub fn fee_bound(l: &XLeg) -> Option<i64> {
    crate::holding::bound(l)
}

/// Whether a futures leg that says a fee, of either sign, is within the size a leg with a fee has.
pub fn fee_size_ok(l: &XLeg) -> bool {
    crate::holding::size_ok(l)
}

/// Whether a futures leg entered at `t0` says its fee as an entry may (`holding::entry_ok`).
pub fn fee_entry_ok(l: &XLeg, t0: i64) -> bool {
    crate::holding::entry_ok(l, t0)
}

/// The leg as it stands in a reserve-backed position it was opened at `t0` (a futures leg: with no fee).
pub fn leg_entered(l: &XLeg, t0: i64) -> XLeg {
    leg_entered_with(l, t0, 0)
}

/// The leg as it stands in a reserve-backed position it was opened at `t0`, a futures leg with the fee a unit a day
/// `unit` to its longest end. Before it is opened a leg says its reserve's committee where it then says these: the
/// fee is given apart.
pub fn leg_entered_with(l: &XLeg, t0: i64, unit: i64) -> XLeg {
    leg_entered_until(l, t0, unit, crate::holding::end_at(t0, unit))
}

/// As `leg_entered_with`, the fee to the end `end` (docs/DESIGN-SWITCHES.md, B.5, item 2).
pub fn leg_entered_until(l: &XLeg, t0: i64, unit: i64, end: i64) -> XLeg {
    // (An option leg keeps its expiry, its strike and its premium a unit: docs 17.2.)
    match crate::backed_row::option_of(l) {
        Some(o) => XLeg { committee: leg_more(t0, o.day, o.strike, o.premium), ..*l },
        None if l.dir == LONG || l.dir == SHORT => crate::holding::entered(l, t0, unit, end),
        None => XLeg { committee: leg_more(t0, 0, 0, 0), ..*l },
    }
}

/// (The row before docs 17.8h, kept as what the row of `backed_row.rs` is held against in `tests/crow_model.rs`: its seven
/// numbers and two chains are in that row as they are here.)
/// A row of a reserve-backed position's trace. It has a position's row's bytes, and these sums over the legs up to it at
/// the prices stated: `gain`, what all gained or lost; `wa`, the notional of all; `wb`, the notional of the legs that stay;
/// `ea`, what the legs that stay have lost, each counted alone; `eb`, what the legs that leave gained or
/// lost. `g` is the chain of the legs, `h` the chain of the legs that stay (their entries as they are).
pub fn c_row_after(before: &Row, l: &XLeg, a: i64, leaves: bool) -> Option<Row> {
    let w = worth(l.size, l.scale, a)?;
    let d = sub(w, worth(l.size, l.scale, l.entry)?)?;
    let d = if l.dir == LONG { d } else { sub(0, d)? };
    let g = blake2b(&[&before.g[..], &leg_bytes(l)].concat());
    if l.dir == DIR_SPOT {
        // (A token leg stays: nothing for the legs' notional or for what they gained; what it counts is the sixth sum.)
        let counted = add(rate_down(w, sub(BPS, l.entry)?)?, 1)?;
        return Some(Row { a, tk: add(before.tk, counted)?, g, h: blake2b(&[&before.h[..], &leg_bytes(l)].concat()), ..*before });
    }
    let (gain, wa) = (add(before.gain, d)?, add(before.wa, w)?);
    Some(if leaves {
        Row { a, gain, wa, wb: before.wb, ea: before.ea, eb: add(before.eb, d)?, tk: before.tk, g, h: before.h }
    } else {
        Row { a, gain, wa, wb: add(before.wb, w)?, ea: add(before.ea, (-d).max(0))?, eb: before.eb, tk: before.tk, g, h: blake2b(&[&before.h[..], &leg_bytes(l)].concat()) }
    })
}

/// The row of the leg that a mark names (kind 13): it stays, its entry from now `ne`. Of a mark the sums are:
/// `gain`, what the marked leg has unrealized beyond `ne` at the price stated (no other leg adds to it); `wa`,
/// the notional of all; `wb`, the notional of the others; `ea`, what the others have lost, each counted alone; `eb`,
/// what the marked leg gained up to `ne`.
pub fn c_row_marked(before: &Row, l: &XLeg, a: i64, ne: i64) -> Option<Row> {
    let w = worth(l.size, l.scale, a)?;
    let wne = worth(l.size, l.scale, ne)?;
    let (r, kept) = (sub(wne, worth(l.size, l.scale, l.entry)?)?, sub(w, wne)?);
    let (r, kept) = if l.dir == LONG { (r, kept) } else { (sub(0, r)?, sub(0, kept)?) };
    let g = blake2b(&[&before.g[..], &leg_bytes(l)].concat());
    let at = XLeg { entry: ne, ..*l };
    Some(Row { a, gain: add(before.gain, kept)?, wa: add(before.wa, w)?, wb: before.wb, ea: before.ea, eb: add(before.eb, r)?, tk: before.tk, g, h: blake2b(&[&before.h[..], &leg_bytes(&at)].concat()) })
}

/// The chain of one leg that leaves alone (what its note names it by).
pub fn chain_of_one(l: &XLeg) -> [u8; 32] {
    Left::chain(&[*l])
}

/// What a statement on a reserve-backed position shows: the amount (a withdrawal's; a liquidation's fee), the leg that leaves (0 none,
/// [`ALL`] every leg), the chain of the leg that leaves alone, the head its rows compute with (the rate, the
/// tolerance, T and the lines: docs 17.8h), and the trace.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CSaid {
    pub amount: i64,
    pub skip: i64,
    pub lc: [u8; 32],
    pub head: CHead,
    pub rows: Vec<CRow>,
}

/// Where a statement's rows begin: after two numbers, a chain and the head.
pub const C_SAID_AT: usize = 48 + CHEAD_LEN;

fn crows_bytes(rows: &[CRow]) -> Vec<u8> {
    rows.iter().flat_map(|r| r.bytes()).collect()
}

impl CSaid {
    pub fn said(&self) -> Vec<u8> {
        [sm8(self.amount).to_vec(), sm8(self.skip).to_vec(), self.lc.to_vec(), self.head.bytes(), crows_bytes(&self.rows)].concat()
    }

    pub fn arg(&self) -> [u8; 32] {
        blake2b(&self.said())
    }

    pub fn read(said: &[u8]) -> Option<CSaid> {
        if said.len() < C_SAID_AT || (said.len() - C_SAID_AT) % CROW_LEN != 0 {
            return None;
        }
        let int = |b: &[u8]| crate::state::int8(b);
        let rows = said[C_SAID_AT..].chunks(CROW_LEN).map(CRow::read).collect::<Option<Vec<CRow>>>()?;
        Some(CSaid { amount: int(&said[..8]), skip: int(&said[8..16]), lc: said[16..48].try_into().expect("32 bytes"), head: CHead::read(&said[48..C_SAID_AT])?, rows })
    }
}

/// `KpfBackedAnswerRow`: row `i` (from 1) is opened by a chain `prev` and a leg that hash to its chain (`None` where they do
/// not, or where a sum does not fit: the script then takes neither verdict). `leg_before` is the leg of the row
/// before (none for the first row), which the script is shown and holds to that row's chain: a leg of another
/// market closes the group, a leg of the same market says the same prices. The row is wrong where `prev` is not
/// the chain of the row before it, where the leg is no futures or token leg, where a price is out of its range,
/// where the leg leaves alone and is not the one the statement names by its chain; and else right exactly when it
/// is the row of `backed_row::crow_after`.
pub fn c_row_judged(prev: &[u8; 32], leg_before: Option<&XLeg>, l: &XLeg, before: &CRow, row: &CRow, i: i64, s: &CSaid) -> Option<bool> {
    c_row_judged_of(KIND_C_LEG_CLOSE, prev, leg_before, l, before, row, i, s)
}

/// As `c_row_judged`, of a statement of `kind`: of a mark (13) the leg named stays, at the entry the statement
/// says where a withdrawal has its amount, and the other legs add nothing to the first sum; of a liquidation (9) a row says a
/// second price, within the lower rate of its first.
#[allow(clippy::too_many_arguments)]
pub fn c_row_judged_of(kind: i64, prev: &[u8; 32], leg_before: Option<&XLeg>, l: &XLeg, before: &CRow, row: &CRow, i: i64, s: &CSaid) -> Option<bool> {
    c_row_judged_at(kind, 0, prev, leg_before, l, before, row, i, s)
}

/// As `c_row_judged_of`, of a statement stated at the time `t0` (an option leg's row reads it: docs 17.8i).
#[allow(clippy::too_many_arguments)]
pub fn c_row_judged_at(kind: i64, t0: i64, prev: &[u8; 32], leg_before: Option<&XLeg>, l: &XLeg, before: &CRow, row: &CRow, i: i64, s: &CSaid) -> Option<bool> {
    c_row_judged_with(kind, t0, &s.head, s.amount, s.skip, &s.lc, prev, &two_before(&s.rows, i), leg_before, l, before, row, i)
}

/// The chain two rows before row `i` (from 1), as the rows say it: what the script opens the row before's chain
/// from, with the leg before.
fn two_before(rows: &[CRow], i: i64) -> [u8; 32] {
    usize::try_from(i - 3).ok().and_then(|k| rows.get(k)).map(|r| r.g).unwrap_or([0; 32])
}

#[allow(clippy::too_many_arguments)]
fn c_row_judged_with(kind: i64, t0: i64, head: &CHead, amount: i64, skip: i64, lc: &[u8; 32], prev: &[u8; 32], g2: &[u8; 32], leg_before: Option<&XLeg>, l: &XLeg, before: &CRow, row: &CRow, i: i64) -> Option<bool> {
    if row.g == [0; 32] {
        return Some(false);
    }
    if blake2b(&[&prev[..], &leg_bytes(l)].concat()) != row.g {
        return None;
    }
    if *prev != before.g {
        return Some(false);
    }
    // (The row before's chain is opened by the leg before, from the chain two rows before: or the script fails.)
    match leg_before {
        Some(b) if i > 1 => {
            if blake2b(&[&g2[..], &leg_bytes(b)].concat()) != before.g {
                return None;
            }
        }
        // (The script reads no leg before of the first row: review T13, W6.)
        _ if i <= 1 => {}
        _ => return None,
    }
    let leaves = skip == i || skip == ALL;
    // (A token leg is named by no statement but of the kinds of its own, 14 and 15; and those name a token leg, one.)
    let tok = kind == KIND_C_TOK_OUT || kind == KIND_C_TOK_SOLD;
    if (skip == i && chain_of_one(l) != *lc) || (l.dir == DIR_SPOT && leaves && !tok) || (tok && (skip == ALL || (leaves && l.dir != DIR_SPOT))) {
        // (The script computes nothing of a row it has found wrong: but a row whose price is out of range is
        // wrong by that as well, so the order does not matter here.)
        return Some(false);
    }
    let part = if !leaves { Part::Stays } else if kind == KIND_C_MARK { Part::Marked(amount) } else { Part::Leaves };
    Some(crow_after(kind, head, t0, usize::try_from(i - 1).ok()?, before, leg_before.filter(|_| i > 1), l, row.a, row.q, part)? == Some(*row))
}

/// What a statement on a reserve-backed position makes of it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct COutcome {
    /// The position as it goes on; `None` where every leg left and it is ended.
    pub after: Option<Position>,
    /// What goes to the user's key (a withdrawal's amount; what an ended position held, less what it paid).
    pub paid: i64,
    /// The fee of a liquidation, to whoever stated it.
    pub fee: i64,
    /// The note to the reserve that legs left.
    pub note: Option<Left>,
    /// The position of the leg that left for a position of its own (a split).
    pub split: Option<Position>,
    /// The note to the reserve that a leg was marked.
    pub mark: Option<crate::reserve::MarkNote>,
    /// The vault note of a token leg that left.
    pub vault_note: Option<VaultNote>,
    /// The note of what a sale paid the reserve of what the position owed.
    pub owed: Option<crate::reserve::Owed>,
    pub outs: Outs,
}

impl Position {
    /// What this position's statements say for their rows to compute with: its terms' rate (the maintenance and the
    /// tolerance) and tolerance, and T, twice its max delay and its dispute period (docs 17.8h).
    pub fn c_head(&self) -> CHead {
        CHead { rate: self.t.mmr_bps + self.t.g_bps, tolerance: self.t.g_bps, t: 2 * (self.t.late_daa + self.dispute_period), lines: 0 }
    }

    /// The trace of a statement of `kind` at the prices `a` and a liquidation's prices `q`, one a leg, each leg doing what
    /// `part` says of it. `None` where a sum does not fit or no right trace is (two legs of one market next to
    /// one another are stated at one price).
    pub fn c_trace_of(&self, kind: i64, a: &[i64], q: &[i64], part: impl Fn(usize, &XLeg) -> Part) -> Option<Vec<CRow>> {
        // (An option leg's row is of the statement's time: its trace is written with one, `c_trace_at`.)
        if self.legs.iter().any(|l| crate::backed_row::option_of(l).is_some()) {
            return None;
        }
        self.c_trace_at(kind, 0, &self.c_head(), a, q, part)
    }

    /// The same, stated at the time `t0` with the head `head` (an option leg's row reads the time, T and its line).
    pub fn c_trace_at(&self, kind: i64, t0: i64, head: &CHead, a: &[i64], q: &[i64], part: impl Fn(usize, &XLeg) -> Part) -> Option<Vec<CRow>> {
        if a.len() != self.legs.len() || q.len() != self.legs.len() {
            return None;
        }
        crate::backed_row::ctrace(kind, head, t0, &self.legs, a, q, |i| part(i, &self.legs[i]))
    }

    /// The trace of a statement on this reserve-backed position at the prices `a`, one a leg; `skip`: the leg that leaves
    /// (0 none, [`ALL`] every leg). `None` where a sum does not fit or no right trace is.
    pub fn c_trace(&self, a: &[i64], skip: i64) -> Option<Vec<CRow>> {
        // (A token leg is named by no statement but of its own kinds: here it stays, its row is wrong where it is
        // named, and the end sees what it counts.)
        self.c_trace_of(KIND_C_LEG_CLOSE, a, a, |i, l| if (skip == ALL || skip == i as i64 + 1) && l.dir != DIR_SPOT { Part::Leaves } else { Part::Stays })
    }

    /// The trace of a liquidation that names the leg `skip` (or [`ALL`]) at the prices `a`, due by the prices `q`.
    pub fn c_trace_step(&self, a: &[i64], q: &[i64], skip: i64) -> Option<Vec<CRow>> {
        self.c_trace_of(KIND_C_LIQUIDATE, a, q, |i, l| if (skip == ALL || skip == i as i64 + 1) && l.dir != DIR_SPOT { Part::Leaves } else { Part::Stays })
    }

    /// The prices a liquidation is due by if it is due by any: for each group (legs of one market next to one another),
    /// the end of the lower rate at which the group gains least.
    pub fn c_step_prices(&self, a: &[i64]) -> Option<Vec<i64>> {
        self.c_step_prices_at(0, a)
    }

    /// The same at the time `t0`, with option legs: for each group, of the two ends of the lower rate and of every
    /// strike within them with the price either side, the one at which the group gains least (an option within
    /// T of its expiry counted only where it loses). Review T15, Y6.
    pub fn c_step_prices_at(&self, t0: i64, a: &[i64]) -> Option<Vec<i64>> {
        if self.legs.iter().all(|l| crate::backed_row::option_of(l).is_none()) {
            return self.c_step_prices_plain(a);
        }
        let head = self.c_head();
        let mut q = a.to_vec();
        let mut i = 0;
        while i < self.legs.len() {
            let mut j = i;
            while j < self.legs.len() && self.legs[j].market == self.legs[i].market {
                j += 1;
            }
            let p = *a.get(i)?;
            let d = rate_up(p, head.lower())?;
            let (lo, hi) = (sub(p, d)?.max(0), add(p, d)?);
            let mut tries = vec![lo, hi, p];
            for l in &self.legs[i..j] {
                if let Some(o) = crate::backed_row::option_of(l) {
                    tries.extend([o.strike - 1, o.strike, o.strike + 1].into_iter().filter(|x| *x >= lo && *x <= hi));
                }
            }
            // (What the group gains to a price: the row's own sum, of a trace of the group alone.)
            let group: Vec<XLeg> = self.legs[i..j].to_vec();
            let moved = |x: i64| -> Option<i64> {
                let rows = crate::backed_row::ctrace(KIND_C_LIQUIDATE, &head, t0, &group, &vec![p; group.len()], &vec![x; group.len()], |_| Part::Stays)?;
                rows.last().map(|r| r.m)
            };
            let mut best = (moved(tries[0])?, tries[0]);
            for x in &tries[1..] {
                let got = moved(*x)?;
                if got < best.0 {
                    best = (got, *x);
                }
            }
            for x in q.iter_mut().take(j).skip(i) {
                *x = best.1;
            }
            i = j;
        }
        Some(q)
    }

    fn c_step_prices_plain(&self, a: &[i64]) -> Option<Vec<i64>> {
        let lower = self.c_head().lower();
        let mut q = a.to_vec();
        let mut i = 0;
        while i < self.legs.len() {
            let mut j = i;
            while j < self.legs.len() && self.legs[j].market == self.legs[i].market {
                j += 1;
            }
            let p = *a.get(i)?;
            let d = rate_up(p, lower)?;
            let (lo, hi) = (sub(p, d)?.max(0), add(p, d)?);
            let (mut down, mut up) = (0i64, 0i64);
            for l in self.legs[i..j].iter().filter(|l| l.dir != DIR_SPOT) {
                let w = worth(l.size, l.scale, p)?;
                let s = |x: i64| if l.dir == LONG { Some(x) } else { sub(0, x) };
                down = add(down, s(sub(worth(l.size, l.scale, lo)?, w)?)?)?;
                up = add(up, s(sub(worth(l.size, l.scale, hi)?, w)?)?)?;
            }
            for x in q.iter_mut().take(j).skip(i) {
                *x = if down <= up { lo } else { hi };
            }
            i = j;
        }
        Some(q)
    }

    /// The trace of a mark of the leg `skip` (from 1) at the prices `a`, the leg's entry from now `ne`.
    pub fn c_trace_marked(&self, a: &[i64], skip: i64, ne: i64) -> Option<Vec<CRow>> {
        self.c_trace_of(KIND_C_MARK, a, a, |i, l| if (skip == ALL || skip == i as i64 + 1) && l.dir != DIR_SPOT { Part::Marked(ne) } else { Part::Stays })
    }

    /// The trace of a statement that names the token leg `skip` (from 1): tokens leave (14) or are sold (15).
    pub fn c_trace_tok(&self, kind: i64, a: &[i64], skip: i64) -> Option<Vec<CRow>> {
        // (These kinds name a token leg: there is no trace of them that names another.)
        if usize::try_from(skip - 1).ok().and_then(|k| self.legs.get(k)).is_some_and(|l| l.dir != DIR_SPOT) {
            return None;
        }
        self.c_trace_of(kind, a, a, |i, _| if skip == i as i64 + 1 { Part::Leaves } else { Part::Stays })
    }

    /// The entry nearest the price `a` that a mark of the leg `l` says: what the leg keeps unrealized there is
    /// the tolerance twice of its notional at `a`, at the least. `None` where there is none within the leg's limits
    /// (or the leg is too small for a price's step to count).
    pub fn mark_entry(&self, l: &XLeg, a: i64) -> Option<i64> {
        let g2 = add(self.t.g_bps, self.t.g_bps)?;
        let w = worth(l.size, l.scale, a)?;
        let band = rate_up(w, g2)?;
        let step = rate_up(a, g2)?;
        let mut ne = if l.dir == LONG { sub(a, step)? } else { add(a, step)? };
        for _ in 0..64 {
            if ne <= 0 || ne > l.price_max {
                return None;
            }
            let wne = worth(l.size, l.scale, ne)?;
            if (if l.dir == LONG { sub(w, wne)? } else { sub(wne, w)? }) >= band {
                return Some(ne);
            }
            ne = if l.dir == LONG { ne - 1 } else { ne + 1 };
        }
        None
    }

    /// The hash of this position with other coins of its user's and another chain of legs.
    pub fn c_hash(&self, coins: i64, chain: &[u8; 32]) -> [u8; 32] {
        self.c_next(coins, chain, self.a_counter_margin, self.b_counter_margin)
    }

    /// The same, with another count of legs and another time (where a position has its counter margins: `docs` 14.2).
    pub fn c_next(&self, coins: i64, chain: &[u8; 32], count: i64, time: i64) -> [u8; 32] {
        let next = Position { a_margin: coins, a_counter_margin: count, b_counter_margin: time, ..self.clone() };
        blake2b(&[p33(&blake2b(&[self.terms(), p33(chain)].concat())), next.moving()].concat())
    }

    /// As `c_next`, of a position that owes `owes`.
    pub fn c_next_owing(&self, coins: i64, chain: &[u8; 32], count: i64, time: i64, owes: i64) -> [u8; 32] {
        Position { b_margin: owes, ..self.clone() }.c_next(coins, chain, count, time)
    }

    /// `KpfBackedDepositToken`: this reserve-backed position with the token leg `leg` appended, done on an output that landed at
    /// `landed`: a leg more counted, and the time before which nothing is done on it at will. The position owes
    /// nothing and has room for a leg; the leg is a token leg of the token `token` (its market is the token's
    /// name), with an amount, and a discount of the liquidation fee's rate and the tolerance twice at the least.
    pub fn spot_added(&self, leg: &XLeg, token: &TokenOf, landed: i64) -> Result<Position> {
        self.c_check()?;
        self.owes_nothing()?;
        let no = |why: &str| Err(Error::Invalid(format!("no tokens are deposited in this position: {why}")));
        if self.legs.len() >= C_LEGS_MAX {
            return no("it has six legs");
        }
        if leg.dir != DIR_SPOT || leg.size <= 0 || leg.scale <= 0 || leg.price_max <= 0 || worth(leg.size, leg.scale, leg.price_max).is_none() {
            return no("the leg is a token leg with an amount, a scale and a price limit its worth is counted at");
        }
        if leg.market != token.market() {
            return no("the leg's market is not the token's name");
        }
        let least = self.t.liq_fee_bps.checked_add(2 * self.t.g_bps).filter(|x| *x >= 0);
        if least.is_none_or(|x| leg.entry < x) || leg.entry > BPS || self.t.g_bps < 0 || self.t.liq_fee_bps < 0 {
            return no("the discount is the liquidation fee's rate and the tolerance twice at the least, the whole at the most");
        }
        let mut legs = self.legs.clone();
        legs.push(*leg);
        let next = Position { legs, a_counter_margin: self.a_counter_margin + 1, cooldown: self.at_will(landed), ..self.clone() };
        next.c_check()?;
        Ok(next)
    }

    /// Whether this reserve-backed position owes its reserve nothing: what every script but a liquidation, a sale and a payment
    /// asks of it.
    pub fn owes_nothing(&self) -> Result<()> {
        if self.b_margin != 0 {
            return Err(Error::Invalid("the position owes its reserve: until that is paid it is liquidated, a token leg of it is sold, or it is paid for, and nothing else".into()));
        }
        Ok(())
    }

    /// `KpfBackedPayOwed.pay`: anyone pays `amount` of what this position owes its reserve (all of it, or a KAS or more):
    /// the position that owes that much less, and the note that holds the coins.
    pub fn owed_paid(&self, amount: i64) -> Result<(Position, crate::reserve::Owed)> {
        let Some(sid) = self.reserve else { return Err(Error::Invalid("a position no reserve backs owes no reserve".into())) };
        let owes = self.b_margin;
        if owes <= 0 || amount <= 0 || amount > owes || (amount != owes && amount < 100_000_000) {
            return Err(Error::Invalid("what is paid is of what the position owes: all of it, or a KAS or more".into()));
        }
        Ok((Position { b_margin: owes - amount, ..self.clone() }, crate::reserve::Owed { sid, amount }))
    }

    /// The bond of a statement of `kind` on this reserve-backed position that says `amount` where a withdrawal has its
    /// amount: a sale's (15) is no less than a hundredth of what it pays (review 63, F111).
    /// Of a statement that legs leave (8) or that a leg is marked (13) it is `NOTE_BACK` more: what the one note
    /// such a statement writes holds for its user (docs 15.21).
    pub fn c_bond_for(&self, kind: i64, amount: i64) -> i64 {
        if kind == KIND_C_TOK_SOLD {
            self.c_bond().max(amount / 100)
        } else if kind == KIND_C_LEG_CLOSE || kind == KIND_C_MARK {
            self.c_bond().saturating_add(crate::reserve::NOTE_BACK)
        } else {
            self.c_bond()
        }
    }

    /// A reserve-backed position of this form: under a reserve, of no more than six legs, each a leg, counted; nothing of
    /// a second party's; a bond.
    pub fn c_check(&self) -> Result<()> {
        // (Its futures legs as a position's are; a token leg has a size, a scale and a discount.)
        let (spot, rest): (Vec<XLeg>, Vec<XLeg>) = self.legs.iter().partition(|l| l.dir == DIR_SPOT);
        // (An option leg, docs 17.2, 17.8i: a size and an entry as a futures leg's; a strike within its market's
        // limit; an expiry after the time it was opened; a premium not below nothing, whose worth is counted.)
        let (options, futures): (Vec<XLeg>, Vec<XLeg>) = rest.into_iter().partition(|l| crate::backed_row::option_of(l).is_some());
        if !futures.is_empty() {
            Position { legs: futures, ..self.clone() }.check()?;
        }
        if options.iter().any(|l| {
            let o = crate::backed_row::option_of(l).expect("an option leg");
            !crate::thin::leg_size_ok(l) || l.entry <= 0 || l.entry > l.price_max || o.strike <= 0 || o.strike > l.price_max || o.premium < 0 || o.premium > l.price_max || o.day <= leg_time(l) || worth(l.size, l.scale, o.premium).is_none()
        }) {
            return Err(Error::Invalid("an option leg has a size and an entry as a futures leg's, a strike within its market's limit, an expiry after the time it was opened, and a premium not below nothing".into()));
        }
        if spot.iter().any(|l| l.size <= 0 || l.scale <= 0 || !(1..=BPS).contains(&l.entry) || l.price_max <= 0 || worth(l.size, l.scale, l.price_max).is_none()) {
            return Err(Error::Invalid("a token leg has an amount, a scale, a price limit its worth is counted at, and a discount of 1 to 10000 basis points".into()));
        }
        // (Where a position has side B's margin a reserve-backed position says what it owes its reserve: docs 16.18.)
        if self.reserve.is_none() || self.legs.len() > C_LEGS_MAX || self.a_counter_margin != self.legs.len() as i64 || self.b_margin < 0 {
            return Err(Error::Invalid("not a reserve-backed position of this form: under a reserve, six legs at most and counted, nothing of a second party's, coins enough for a bond".into()));
        }
        Ok(())
    }

    /// `KpfBackedAnswerWithdrawClose`: what the end of a statement's trace makes of this position holding `held`, by the last row's
    /// sums. `None`: the script takes neither verdict (a sum does not fit). `Some(None)`: the statement is not the
    /// rule's. Else what the position becomes and the outputs that say so.
    pub fn c_end(&self, kind: i64, s: &CSaid, stater_key: &[u8; 32], held: i64, t0: i64) -> Option<Option<COutcome>> {
        self.c_end_as(kind, s, stater_key, held, t0, true)
    }

    /// As `backed_answer_withdraw_close`; `strict`: a liquidation's statement says the rule's fee (else whatever it says, the outcome has the
    /// rule's: how a liquidation is stated).
    fn c_end_as(&self, kind: i64, s: &CSaid, stater_key: &[u8; 32], held: i64, t0: i64, strict: bool) -> Option<Option<COutcome>> {
        if kind == KIND_C_SPLIT {
            return self.c_split_end(s, stater_key, held, t0);
        }
        if kind == KIND_C_MARK {
            return self.c_mark_end(s, stater_key, held, t0);
        }
        if kind == KIND_C_TOK_OUT || kind == KIND_C_TOK_SOLD {
            return self.c_tok_end(kind, s, stater_key, held, t0);
        }
        let Some(sid) = self.reserve else { return Some(None) };
        let n = s.rows.len() as i64;
        // (A position of no leg takes a withdrawal, stated with no row.)
        if n < 1 && kind != KIND_C_WITHDRAW {
            return Some(None);
        }
        let zero = CRow::ZERO;
        let row = s.rows.last().unwrap_or(&zero);
        let (gain, w, ws, ls, gl, tk) = (row.gain, row.w, row.ws, row.ls, row.gl, row.tk);
        // (A position that owes takes a liquidation, and nothing else of these kinds.)
        let owes = self.b_margin;
        if !(KIND_C_WITHDRAW..=KIND_C_LIQUIDATE).contains(&kind) || row.g != self.legs_root() || w < 0 || ws < 0 || ws > w || ls < 0 || tk < 0 || owes < 0 || (owes != 0 && kind != KIND_C_LIQUIDATE) || !self.c_head_held(s) {
            return Some(None);
        }
        // What is asked: R with the last group closed, of all the legs and of those that stay (docs 17.4, 17.8h).
        let (ra, rs) = row.closed()?;
        // The premiums of all the option legs and of those that stay; what the option legs that leave pay of
        // theirs; how many legs that stay are not held options, and whether a held option leaves (docs 17.8i).
        let (pa, ps, po, rl) = (row.pa, row.ps, row.po, row.rl);
        if pa < 0 || ps < 0 || ps > pa || po < 0 || row.ns < 0 {
            return Some(None);
        }
        let pl = sub(pa, ps)?;
        let (ns_stay, held_leaves) = (row.ns % crate::backed_row::NS_HELD_LEAVES, row.ns / crate::backed_row::NS_HELD_LEAVES > 0);
        // (A note's least is no coin of the position's: it stays with the user where every leg leaves.)
        let coins = self.a_margin;
        let m = sub(coins, NOTE_MIN)?;
        let g = self.t.g_bps;
        // The legs counted, and the time before which the user states nothing again; what a statement of the
        // user's writes there: its own time and twice the longest a statement lives.
        let (count, quiet) = (self.a_counter_margin, self.b_counter_margin);
        let life = add(self.t.late_daa, ck(self.dispute_period.checked_mul(2))?)?;
        let next = add(t0, ck(life.checked_mul(2))?)?;
        let when = if kind == KIND_C_LIQUIDATE { quiet } else { next };
        if kind != KIND_C_LIQUIDATE && t0 < quiet {
            return Some(None);
        }
        let out = |v: Vec<(Out, bool)>, after: Option<Position>, paid: i64, fee: i64, note: Option<Left>| Outs::with_notes(&v).map(|outs| COutcome { after, paid, fee, note, split: None, mark: None, vault_note: None, owed: None, outs });
        if kind == KIND_C_WITHDRAW {
            if s.skip != 0 || *stater_key != self.a_key || s.amount <= 0 {
                return Some(None);
            }
            // (No more than the coins: what a token leg counts leaves no coin that is not there.)
            let short = sub(m, s.amount)? < 0;
            // (Tokens stand for no premium: the coins hold the premiums. Review T15, Y1.)
            if add(sub(m, s.amount)?, tk)? < add(add(ra, pa)?, ls)? || short || sub(m, s.amount)? < pa {
                return Some(None);
            }
            let left = sub(coins, s.amount)?;
            let after = Position { a_margin: left, b_counter_margin: when, ..self.clone() };
            let v = vec![(Out { key: false, to: self.c_next(left, &self.legs_root(), count, when), value: sub(held, s.amount)? }, false), (Out { key: true, to: *stater_key, value: s.amount }, false)];
            return Some(out(v, Some(after), s.amount, 0, None));
        }
        let mut all = s.skip == ALL;
        if s.skip == 0 || s.skip < ALL || s.skip > n || (kind == KIND_C_LEG_CLOSE && *stater_key != self.a_key) || (kind == KIND_C_LIQUIDATE && s.skip < 1) {
            return Some(None);
        }
        let wl = sub(w, ws)?;
        let mut fee = 0;
        let mut owing = false;
        // (Of the premiums the legs that leave pay: what the coins pay, and what is set against what they gained.)
        let (mut prem, mut set) = (0i64, 0i64);
        // (What the coins do not pay of the premium of the leg named: with no token held it does not leave alone
        // then, review T15, Y3; beside tokens the position owes it, Y1.)
        let mut unpaid = 0i64;
        if kind == KIND_C_LEG_CLOSE {
            if !all {
                // (A leg that lost: the coins pay it, and what stays is at the level of an entry: N65.)
                let stands = if gl >= 0 { add(m, tk)? >= add(add(rs, ps)?, ls)? && m >= ps } else { add(m, gl)? >= 0 && add(add(m, gain)?, tk)? >= add(rs, ps)? && add(m, gl)? >= ps };
                if !stands {
                    return Some(None);
                }
            }
        } else {
            // Due by the prices the rows say: what a liquidation would leave the position is below nothing. What the legs
            // gained to those prices counts less the band where it is above nothing, and no less than nothing
            // (docs 17.8g, D).
            // (The fee of a liquidation of every leg is of what is asked, the net: R by the fee's rate over the rate.
            // Its band: the entries' part, the tolerance of what the legs are worth, and the leaving's part, R
            // by the tolerance over the rate. Reviews T13, W3, and T14, O1.)
            let up = add(self.t.mmr_bps, g)?;
            let band_all = row.band()?;
            // (Of what is asked: R and the premiums.)
            let fee_all = over(add(ra, pa)?, self.t.liq_fee_bps, up, false)?;
            // (What the legs that stay lost, together.)
            let nls = sub(0, sub(gain, gl)?)?.max(0);
            let mut sx = add(gain, row.m)?;
            if sx >= 0 {
                sx = sub(sx, band_all)?.max(0);
            }
            let e = sub(add(m, tk)?, owes)?;
            // (Due: below the premiums.)
            if add(e, sx)? >= pa {
                return Some(None);
            }
            if !all {
                // The fee of the leg named: of its notional; of an option (it adds nothing to the legs' notional), of what
                // it can lose alone and its premium, by the fee's rate over the rate.
                let base = if wl == 0 { over(add(rl, pl)?, self.t.liq_fee_bps, up, false)? } else { rate_down(wl, self.t.liq_fee_bps)? };
                // (What the leg named pays of its premium where it leaves alone: an option's premium is PA less PS;
                // a holder's whole, a writer's less what it lost. `po` is of every option leg.)
                let pol = if wl != 0 { 0 } else if held_leaves { pl } else { add(pl, gl.min(0))?.max(0) };
                // (Not beside tokens: a position that holds them is not taken whole. Review T15, Y2.)
                if held_leaves && ns_stay != 0 && tk == 0 {
                    // A held option is named alone only where every leg that stays is a held option (review
                    // T12, E13): else every leg leaves.
                    all = true;
                } else if gl < 0 {
                    // The leg named lost: the coins pay what it lost, then of its premium what they can; it
                    // leaves alone where the position lacks less after it than before (docs 17.4; counted before
                    // the fee), its fee no more than the coins hold beyond those, what the legs that stay lost
                    // and the premiums that stay (review 47, F73; review T14, O4).
                    let pay = sub(0, gl)?;
                    prem = pol.min(sub(m, pay)?.max(0));
                    fee = base.min(sub(sub(sub(sub(m, pay)?, prem)?, nls)?, ps)?.max(0));
                    let before = sub(sub(add(ra, pa)?, e)?, gain)?.max(0);
                    let after = sub(add(rs, ps)?, sub(add(e, gain)?, prem)?)?.max(0);
                    unpaid = sub(pol, prem)?;
                    if tk != 0 {
                        // (A position that holds tokens is not taken whole: the leg named leaves alone, and the
                        // position owes what the coins do not pay. Review T13, W1.)
                        owing = m < pay || unpaid > 0;
                    } else if after >= before || m < pay || unpaid > 0 {
                        all = true;
                    }
                } else {
                    // The leg named gained: only where no leg that stays has lost (each alone: review T14,
                    // O2). Its premium is set against what it gained beyond its band, and the coins pay the
                    // rest of it. A position that holds tokens is not taken whole; with none, it leaves alone
                    // where the position lacks less after it and the coins hold the premiums that stay (O3),
                    // and else every leg leaves.
                    if ls != 0 {
                        return Some(None);
                    }
                    set = pol.min(sub(gl, row.bl)?.max(0));
                    prem = sub(pol, set)?.min(m.max(0));
                    fee = base.min(sub(sub(m, prem)?, ps)?.max(0));
                    unpaid = sub(sub(pol, set)?, prem)?;
                    if tk == 0 {
                        let left = sub(sub(m, owes)?, prem)?;
                        let before = sub(sub(add(ra, pa)?, sub(m, owes)?)?, gain)?.max(0);
                        let after = sub(add(rs, ps)?, sub(add(left, gain)?, gl)?)?.max(0);
                        if after >= before || left < ps || unpaid > 0 {
                            all = true;
                        }
                    } else {
                        owing = unpaid > 0;
                    }
                }
            }
            if all {
                fee = fee_all;
            }
        }
        // (Not every leg while the position holds a token leg: its tokens leave, or are sold, first.)
        if all && tk != 0 {
            return Some(None);
        }
        let (mut pay, mut asked);
        let mut setoff = 0;
        let v;
        let outcome;
        if all {
            // Every leg leaves, in the order loss, premium, fee: the coins pay what the legs lost together; what
            // the legs that leave pay of their premiums is set against what they gained beyond the band, and the
            // coins pay the rest of it as far as they go (what they do not pay is not owed: 17.3); then the fee.
            let room = m.max(0);
            pay = 0;
            let mut x = 0;
            if gain < 0 {
                pay = sub(0, gain)?.min(room);
            } else {
                x = sub(gain, row.band()?)?.max(0);
            }
            set = po.min(x);
            prem = sub(po, set)?.min(sub(room, pay)?);
            // (What the position owes its reserve is set against what its legs ask of it: review 64, F112. What is
            // asked is below nothing by what the coins pay, of loss and of premium.)
            asked = sub(x, set)?;
            asked = sub(sub(sub(asked, asked.min(owes))?, pay)?, prem)?;
            fee = fee.min(sub(sub(room, pay)?, prem)?);
            pay = add(pay, prem)?;
            let paid = sub(sub(held, pay)?, fee)?;
            let note = Left { sid, legs: self.legs.clone(), key: self.a_key, asked };
            let mut o = vec![(Out { key: true, to: self.a_key, value: paid }, false)];
            if fee > 0 {
                o.push((Out { key: true, to: *stater_key, value: fee }, false));
            }
            o.push((Out { key: false, to: note.hash_of(&self.legs_root()), value: add(NOTE_MIN, pay)? }, true));
            v = o;
            outcome = (None, paid, Some(note));
        } else {
            pay = 0;
            if gl < 0 {
                pay = sub(0, gl)?;
                asked = gl;
            } else {
                // (The band of a leg that leaves alone: the row's. Its premium is set against what it gained
                // beyond that.)
                asked = sub(sub(gl, row.bl)?.max(0), set)?;
                // (And the position owes that much less.)
                setoff = asked.min(owes);
                asked = sub(asked, setoff)?;
            }
            // A position that holds tokens and whose coins do not pay the leg: the coins pay what they can of what
            // it lost, then of the fee, and the position owes the rest. It writes the position's time.
            let room1 = m.max(0);
            let (mut more, mut when) = (sub(0, setoff)?, when);
            if owing {
                more = pay;
                pay = pay.min(room1);
                more = sub(more, pay)?;
                asked = sub(0, pay)?;
                when = when.max(add(add(t0, self.t.late_daa)?, self.dispute_period)?);
            }
            // (Beside tokens the position owes what the coins do not pay of the leg's premium.)
            more = add(more, unpaid)?;
            // (The coins pay of the leg's premium what the rule found: with what it lost, in the note.)
            asked = sub(asked, prem)?;
            pay = add(pay, prem)?;
            fee = fee.min(sub(room1, pay)?);
            let owes = add(owes, more)?;
            let left = sub(sub(coins, pay)?, fee)?;
            let k = s.skip as usize - 1;
            let leg = self.legs.get(k).copied();
            let legs: Vec<XLeg> = self.legs.iter().enumerate().filter(|(i, _)| *i != k).map(|(_, l)| *l).collect();
            let after = Position { legs, a_margin: left, b_margin: owes, a_counter_margin: sub(count, 1)?, b_counter_margin: when, ..self.clone() };
            // (The note names the leg by the chain the statement says: its row holds that to the leg.)
            let note = leg.map(|l| Left { sid, legs: vec![l], key: self.a_key, asked });
            let mut o = vec![(Out { key: false, to: self.c_next_owing(left, &row.h, sub(count, 1)?, when, owes), value: sub(sub(held, pay)?, fee)? }, false)];
            if fee > 0 {
                o.push((Out { key: true, to: *stater_key, value: fee }, false));
            }
            o.push((Out { key: false, to: Left { sid, legs: vec![], key: self.a_key, asked }.hash_of(&s.lc), value: add(NOTE_MIN, pay)? }, true));
            v = o;
            outcome = (Some(after), 0, note);
        }
        if strict && s.amount != fee {
            return Some(None);
        }
        Some(out(v, outcome.0, outcome.1, fee, outcome.2))
    }

    /// Whether the head of a statement is this position's (the lines are not held: nothing reads them yet).
    fn c_head_held(&self, s: &CSaid) -> bool {
        let mine = self.c_head();
        (s.head.rate, s.head.tolerance, s.head.t) == (mine.rate, mine.tolerance, mine.t)
    }

    /// `KpfBackedAnswerSplit`: what the end of a split makes of this position holding `held`: leg `s.skip` leaves it for a
    /// position of its own with `s.amount` of the coins. Each of the two stands by itself at the prices stated,
    /// every leg counted as badly as it can be: the one that stays by the test of a withdrawal with what stays; the new
    /// one by its own leg. No note: the reserve's ledger is as it was. `None`, `Some(None)`: as `backed_answer_withdraw_close`.
    pub fn c_split_end(&self, s: &CSaid, stater_key: &[u8; 32], held: i64, t0: i64) -> Option<Option<COutcome>> {
        if self.reserve.is_none() {
            return Some(None);
        }
        let n = s.rows.len() as i64;
        let zero = CRow::ZERO;
        // (A leg of two or more: the last leg of a position does not leave it for another.)
        let mut ok = n >= 2;
        let row = if ok { s.rows.last().unwrap_or(&zero) } else { &zero };
        let (w, ws, ls, gl) = (row.w, row.ws, row.ls, row.gl);
        ok = ok && row.g == self.legs_root() && w >= 0 && ws >= 0 && ws <= w && ls >= 0 && row.tk >= 0 && self.b_margin == 0 && self.c_head_held(s);
        let (_, rs) = row.closed()?;
        let coins = self.a_margin;
        let (count, quiet) = (self.a_counter_margin, self.b_counter_margin);
        let when = add(t0, ck(add(self.t.late_daa, ck(self.dispute_period.checked_mul(2))?)?.checked_mul(2))?)?;
        ok = ok && *stater_key == self.a_key && t0 >= quiet && s.skip >= 1 && s.skip <= n && s.amount > 0 && s.amount <= coins;
        if !ok {
            return Some(None);
        }
        // (No more than the coins: what a token leg counts leaves no coin that is not there.)
        let short = sub(sub(coins, s.amount)?, NOTE_MIN)? < 0;
        if add(sub(sub(coins, s.amount)?, NOTE_MIN)?, row.tk)? < add(add(rs, row.ps)?, ls)? || short || sub(sub(coins, s.amount)?, NOTE_MIN)? < row.ps {
            return Some(None);
        }
        // (The leg that moves, alone: what it can lose at either end of a move of the rate.)
        let lost = if gl < 0 { sub(0, gl)? } else { 0 };
        // (And its premium: an option moves with it. Docs 17.4, 17.8i.)
        if sub(s.amount, NOTE_MIN)? < add(add(row.rl, sub(row.pa, row.ps)?)?, lost)? {
            return Some(None);
        }
        let k = s.skip as usize - 1;
        let Some(leg) = self.legs.get(k).copied() else { return Some(None) };
        let left = sub(coins, s.amount)?;
        let legs: Vec<XLeg> = self.legs.iter().enumerate().filter(|(i, _)| *i != k).map(|(_, l)| *l).collect();
        let stays = Position { legs, a_margin: left, a_counter_margin: sub(count, 1)?, b_counter_margin: when, ..self.clone() };
        let new = Position { legs: vec![leg], a_margin: s.amount, a_counter_margin: 1, b_counter_margin: when, ..self.clone() };
        // (The two are named by the chains the statement says: its rows hold those to the legs.)
        let v = vec![
            (Out { key: false, to: self.c_next(left, &row.h, sub(count, 1)?, when), value: sub(held, s.amount)? }, false),
            (Out { key: false, to: self.c_next(s.amount, &s.lc, 1, when), value: s.amount }, true),
        ];
        Some(Outs::with_notes(&v).map(|outs| COutcome { after: Some(stays), paid: 0, fee: 0, note: None, split: Some(new), mark: None, vault_note: None, owed: None, outs }))
    }

    /// `KpfBackedAnswerMark`: what the end of a mark makes of this position holding `held`: leg `s.skip` has its entry from now
    /// at `s.amount`, and what it gained up to there is asked of the reserve. The user's, at or after the position's
    /// time, which it writes; what the leg has unrealized beyond its new entry is the tolerance twice of its notional
    /// at the least (the band a close takes: taken once over the mark and the close); and the position stands
    /// as after a withdrawal. `None`, `Some(None)`: as `backed_answer_withdraw_close`.
    pub fn c_mark_end(&self, s: &CSaid, stater_key: &[u8; 32], held: i64, t0: i64) -> Option<Option<COutcome>> {
        let Some(sid) = self.reserve else { return Some(None) };
        let n = s.rows.len() as i64;
        let zero = CRow::ZERO;
        let row = s.rows.last().unwrap_or(&zero);
        let (kept, w, ws, ls, gl) = (row.gain, row.w, row.ws, row.ls, row.gl);
        let mut ok = n >= 1 && row.g == self.legs_root() && w >= 0 && ws >= 0 && ws <= w && ls >= 0 && row.tk >= 0 && self.b_margin == 0 && self.c_head_held(s);
        let (ra, _) = row.closed()?;
        let coins = self.a_margin;
        let quiet = self.b_counter_margin;
        let when = add(t0, ck(add(self.t.late_daa, ck(self.dispute_period.checked_mul(2))?)?.checked_mul(2))?)?;
        ok = ok && *stater_key == self.a_key && t0 >= quiet && s.amount > 0 && s.skip >= 1 && s.skip <= n && gl > 0;
        if !ok {
            return Some(None);
        }
        let thin = kept < row.bl;
        if add(sub(coins, NOTE_MIN)?, row.tk)? < add(add(ra, row.pa)?, ls)? || thin || sub(coins, NOTE_MIN)? < row.pa {
            return Some(None);
        }
        let k = s.skip as usize - 1;
        let Some(leg) = self.legs.get(k).copied() else { return Some(None) };
        let mut legs = self.legs.clone();
        legs[k].entry = s.amount;
        let after = Position { legs, b_counter_margin: when, ..self.clone() };
        let note = crate::reserve::MarkNote { sid, leg, entry: s.amount, key: self.a_key, asked: gl };
        // (The position and the note are named by the chains the statement says: its rows hold those to the legs.)
        let v = vec![(Out { key: false, to: self.c_next(coins, &row.h, self.a_counter_margin, when), value: held }, false), (Out { key: false, to: note.hash_of(&s.lc), value: NOTE_MIN }, true)];
        Some(Outs::with_notes(&v).map(|outs| COutcome { after: Some(after), paid: 0, fee: 0, note: None, split: None, mark: Some(note), vault_note: None, owed: None, outs }))
    }

    /// `KpfBackedAnswerTokenOut`: what the end of a statement that a token leg leaves (14) or is sold in a liquidation (15) makes of
    /// this position holding `held`. 14: the user's, at or after the position's time, which it writes; the position
    /// passes the test of a withdrawal without the leg. 15: anyone's, where a liquidation is due and no liquidation of a futures leg
    /// is; the stater pays `s.amount`, at least the leg's worth less the liquidation fee's rate, and the coins
    /// grow by it. Either writes the position without the leg, and a vault note. `None`, `Some(None)`: as `backed_answer_withdraw_close`.
    pub fn c_tok_end(&self, kind: i64, s: &CSaid, stater_key: &[u8; 32], held: i64, t0: i64) -> Option<Option<COutcome>> {
        if self.reserve.is_none() {
            return Some(None);
        }
        let n = s.rows.len() as i64;
        let zero = CRow::ZERO;
        let row = s.rows.last().unwrap_or(&zero);
        let (w, ls, tw, tk) = (row.w, row.ls, row.gl, row.tk);
        let (_, rs) = row.closed()?;
        // (The end is shown the leg the statement names, which hashes to the chain said: with none it takes
        // neither verdict. And it is a token leg. Review 62, F109.)
        let named = self.legs.iter().find(|l| chain_of_one(l) == s.lc)?;
        let owes = self.b_margin;
        let mut ok = n >= 1 && row.g == self.legs_root() && w >= 0 && ls >= 0 && tw >= 0 && tk >= 0 && owes >= 0 && named.dir == DIR_SPOT && self.c_head_held(s);
        let coins = self.a_margin;
        let m = sub(coins, NOTE_MIN)?;
        let liq = self.t.liq_fee_bps;
        let (count, quiet) = (self.a_counter_margin, self.b_counter_margin);
        let when = add(t0, ck(add(self.t.late_daa, ck(self.dispute_period.checked_mul(2))?)?.checked_mul(2))?)?;
        ok = ok && s.skip >= 1 && s.skip <= n;
        let (mut after, mut time, mut key, mut to_reserve) = (coins, quiet, self.a_key, 0);
        if kind == KIND_C_TOK_OUT {
            ok = ok && *stater_key == self.a_key && t0 >= quiet && s.amount == 0 && owes == 0;
            time = when;
            if ok && (add(m, tk)? < add(add(rs, row.ps)?, ls)? || m < row.ps) {
                ok = false;
            }
        } else {
            // A sale: of a position that owes, at or after its time. The reserve is paid first, as far as the position
            // owes; the rest is the position's coins.
            key = *stater_key;
            ok = ok && owes > 0 && t0 >= quiet && s.amount > 0;
            if ok {
                let enough = s.amount >= sub(tw, rate_down(tw, liq)?)?;
                to_reserve = s.amount.min(owes);
                after = sub(add(coins, s.amount)?, to_reserve)?;
                ok = enough;
            }
        }
        let k = s.skip as usize;
        if !ok || k < 1 || k > self.legs.len() {
            return Some(None);
        }
        let legs: Vec<XLeg> = self.legs.iter().enumerate().filter(|(i, _)| *i != k - 1).map(|(_, l)| *l).collect();
        let left_owing = sub(owes, to_reserve)?;
        let pos = Position { legs, a_margin: after, b_margin: left_owing, a_counter_margin: sub(count, 1)?, b_counter_margin: time, ..self.clone() };
        let owed = (to_reserve > 0).then_some(crate::reserve::Owed { sid: self.reserve?, amount: to_reserve });
        let vault_note = VaultNote { chain: s.lc, key };
        // (The position and the vault note are named by the chains the statement says: its rows hold those to the legs.)
        let mut v = vec![(Out { key: false, to: self.c_next_owing(after, &row.h, sub(count, 1)?, time, left_owing), value: add(held, sub(after, coins)?)? }, false), (Out { key: false, to: vault_note.hash(), value: NOTE_MIN }, true)];
        if let Some(n) = &owed {
            v.push((Out { key: false, to: n.hash(), value: n.value() }, true));
        }
        Some(Outs::with_notes(&v).map(|outs| COutcome { after: Some(pos), paid: 0, fee: 0, note: None, split: None, mark: None, vault_note: Some(vault_note), owed, outs }))
    }

    /// What a stater pays at the least for the token leg `l` sold in a liquidation at the price `a`: its worth less the
    /// liquidation fee's rate.
    pub fn tok_price(&self, l: &XLeg, a: i64) -> Option<i64> {
        let w = worth(l.size, l.scale, a)?;
        sub(w, rate_down(w, self.t.liq_fee_bps)?)
    }

    /// `KpfBackedAnswerWithdrawClose`'s verdict on the end of a statement with the outputs `outs` (`None`: neither).
    pub fn c_end_judged(&self, kind: i64, s: &CSaid, stater_key: &[u8; 32], outs: &Outs, held: i64, t0: i64) -> Option<bool> {
        Some(self.c_end(kind, s, stater_key, held, t0)?.is_some_and(|o| o.outs == *outs))
    }

    /// The first point of a statement on this reserve-backed position that is wrong at the committee's prices `c` (one a
    /// leg), for whoever disputes: 0 the end, 2i - 1 row i, 2i the price of row i. `None`: it is the rule's.
    pub fn c_wrong_point(&self, kind: i64, s: &CSaid, stater_key: &[u8; 32], outs: &Outs, held: i64, t0: i64, c: &[i64]) -> Option<i64> {
        if self.c_end_judged(kind, s, stater_key, outs, held, t0) == Some(false) {
            return Some(0);
        }
        self.c_rows_wrong_point_by(&s.rows, c, &|i, l, before, row| c_row_judged_at(kind, t0, &before.g, i.checked_sub(1).map(|k| &self.legs[k]), l, before, row, i as i64 + 1, s))
    }

    /// As `Position::rows_wrong_point_by`, of a reserve-backed position's rows: the first row that does not carry the chain
    /// of its leg, or that `judge` does not find right, or whose price is not within the tolerance of the
    /// committee's. (A liquidation's second price is its stater's, held to the first by the row: no point of its own.)
    pub fn c_rows_wrong_point_by(&self, rows: &[CRow], c: &[i64], judge: &dyn Fn(usize, &XLeg, &CRow, &CRow) -> Option<bool>) -> Option<i64> {
        let (n, m) = (rows.len(), self.legs.len());
        let mut chain = vec![[0u8; 32]];
        for l in &self.legs {
            chain.push(blake2b(&[&chain[chain.len() - 1][..], &leg_bytes(l)].concat()));
        }
        let own = |k: usize| -> Option<[u8; 32]> { (k + m >= n + 1).then(|| chain[k + m - n]) };
        if let Some(k) = (1..=n).rev().find(|k| own(*k) != Some(rows[k - 1].g) || rows[k - 1].g == [0; 32]) {
            return Some(if rows[k - 1].g == [0; 32] || k == n { 2 * k as i64 - 1 } else { 2 * k as i64 + 1 });
        }
        for (i, l) in self.legs.iter().enumerate() {
            // (A trace of fewer rows than legs, which `KpfStmtState` takes, is wrong at the first row it does not have:
            // nobody shows that row, and its point lapses at the stater's cost. Review T31-7.)
            let Some(row) = rows.get(i) else { return Some(2 * i as i64 + 1) };
            let before = if i == 0 { CRow::ZERO } else { rows[i - 1] };
            if judge(i, l, &before, row) != Some(true) {
                return Some(2 * i as i64 + 1);
            }
            let a = row.a;
            if !crate::thin::price_right_at(l, a, c[i], self.t.g_bps) {
                return Some(2 * i as i64 + 2);
            }
        }
        None
    }

    /// The statement of `kind` on this reserve-backed position holding `held`, at the prices `a` (one a leg) and the time
    /// `t0`: a withdrawal of `amount` (7), a close of the leg `skip` or of [`ALL`] (8), a liquidation that names the leg
    /// `skip` (9, by `stater_key`).
    #[allow(clippy::too_many_arguments)]
    pub fn c_state(&self, kind: i64, amount: i64, skip: i64, a: &[i64], t0: i64, held: i64, stater_key: [u8; 32]) -> Result<(Statement, CSaid, COutcome)> {
        self.c_check()?;
        let no = |why: &str| Error::Invalid(format!("no statement on this reserve-backed position: {why}"));
        if a.len() != self.legs.len() || !crate::thin::statable_time(t0) || a.iter().zip(&self.legs).any(|(p, l)| *p <= 0 || *p > l.price_max) {
            return Err(no("it is stated with one price a leg, within its market's limit, and a time of the members' grid"));
        }
        // (A mark says the leg's new entry where a withdrawal has its amount; with none given, the nearest the rule allows.)
        let amount = if kind == KIND_C_MARK && amount == 0 {
            let leg = usize::try_from(skip - 1).ok().and_then(|k| self.legs.get(k)).ok_or_else(|| no("a mark names one leg"))?;
            self.mark_entry(leg, a[skip as usize - 1]).ok_or_else(|| no("the leg has no entry to be marked at within its limits"))?
        } else {
            amount
        };
        // (Tokens sold in a liquidation: with nothing said, the stater pays the least the rule allows.)
        let tok = kind == KIND_C_TOK_OUT || kind == KIND_C_TOK_SOLD;
        let amount = if kind == KIND_C_TOK_SOLD && amount == 0 {
            let leg = usize::try_from(skip - 1).ok().and_then(|k| self.legs.get(k)).ok_or_else(|| no("tokens sold are one leg's"))?;
            self.tok_price(leg, a[skip as usize - 1]).ok_or_else(|| no("the leg's worth is beyond what is counted"))?
        } else {
            amount
        };
        // (A liquidation is stated by the prices that show it due if any do. A statement is stated at its time: an option
        // leg's row reads it; and with the lines of its held options that ask its user least.)
        let named = |i: usize, l: &XLeg| (skip == ALL || skip == i as i64 + 1) && (l.dir != DIR_SPOT) == !tok;
        let part = |i: usize, l: &XLeg| if !named(i, l) { Part::Stays } else if kind == KIND_C_MARK { Part::Marked(amount) } else { Part::Leaves };
        let q = if kind == KIND_C_LIQUIDATE { self.c_step_prices_at(t0, a) } else { Some(a.to_vec()) };
        let head = self.c_head_for(kind, t0, a, &part);
        // (No statement names a leg of the other sort: a token leg by a kind that is not of tokens, or the
        // reverse. Its row would be wrong. Review T15, Y6.)
        let one = usize::try_from(skip - 1).ok().and_then(|k| self.legs.get(k));
        let rows = if one.is_some_and(|l| (l.dir == DIR_SPOT) != tok) { None } else { q.and_then(|q| self.c_trace_at(kind, t0, &head, a, &q, part)) }.ok_or_else(|| no("a sum of its trace is beyond what is counted (or the leg named is no token leg, where tokens leave or are sold)"))?;
        let lc = if skip >= 1 { self.legs.get(skip as usize - 1).map(chain_of_one).unwrap_or([0; 32]) } else { [0; 32] };
        let mut s = CSaid { amount, skip, lc, head, rows };
        // (A liquidation states its fee: the rule's.)
        if kind == KIND_C_LIQUIDATE {
            if let Some(Some(o)) = self.c_end_as(kind, &s, &stater_key, held, t0, false) {
                s.amount = o.fee;
                if let Some(Some(o)) = self.c_end(kind, &s, &stater_key, held, t0) {
                    return Ok((self.c_stated(kind, &s, &o, t0, held, stater_key), s, o));
                }
            }
            return Err(no("the user is not below its maintenance at these prices, or the leg named gained while another lost"));
        }
        let o = self.c_end(kind, &s, &stater_key, held, t0).flatten().ok_or_else(|| no("the rule does not allow it at these prices and this time (a withdrawal, or what a leg that gained is asked, leaves the coins at the maintenance of the legs that stay and at what they have lost; a leg that lost leaves alone where the coins pay what it lost; the user states it, and not before the time its position says)"))?;
        Ok((self.c_stated(kind, &s, &o, t0, held, stater_key), s, o))
    }

    /// The head of a statement of `kind` at the time `t0` and the prices `a`: this position's, with the lines of its
    /// held options that ask least (a bit a leg; in a liquidation the lines are of nothing whatever is said). Docs 17.8i.
    pub fn c_head_least(&self, kind: i64, t0: i64, a: &[i64]) -> CHead {
        self.c_head_for(kind, t0, a, &|_, _| Part::Stays)
    }

    /// The same for a statement whose legs do what `part` says: the lines that ask least of what its end tests
    /// (what is asked of all the legs, of those that stay, and of the leg that moves alone, together).
    pub fn c_head_for(&self, kind: i64, t0: i64, a: &[i64], part: &dyn Fn(usize, &XLeg) -> Part) -> CHead {
        let head = self.c_head();
        let held: Vec<usize> = self.legs.iter().enumerate().filter(|(_, l)| crate::backed_row::option_of(l).is_some_and(|o| o.held)).map(|(i, _)| i).collect();
        if kind == KIND_C_LIQUIDATE || held.is_empty() {
            return head;
        }
        let asked = |lines: i64| self.c_trace_at(kind, t0, &CHead { lines, ..head }, a, a, |i, l| part(i, l)).and_then(|r| r.last().and_then(|x| Some(add(add(x.closed()?.0, x.closed()?.1)?, x.rl)?)));
        let mut best = (asked(0), 0i64);
        for pick in 1..(1i64 << held.len()) {
            let lines = held.iter().enumerate().filter(|(k, _)| pick >> k & 1 == 1).map(|(_, i)| 1i64 << i).sum();
            let got = asked(lines);
            if got.is_some() && (best.0.is_none() || got < best.0) {
                best = (got, lines);
            }
        }
        CHead { lines: best.1, ..head }
    }

    fn c_stated(&self, kind: i64, s: &CSaid, o: &COutcome, t0: i64, held: i64, stater_key: [u8; 32]) -> Statement {
        Statement { position: self.hash(), dispute_period: self.dispute_period, max_delay: self.t.late_daa, kind, t0, arg: s.arg(), outs: o.outs, bond: self.c_bond_for(kind, s.amount), stater_key, held }
    }
}

// ---------------------------------------------------------------- an opening of a leg (kind 10; docs 14.3)

impl Position {
    /// The bond of a statement on a reserve-backed position (kinds 7 to 10): the position's, and a note's least at the
    /// least (`KpfStmtState`, `KpfBackedOpenLeg`: where no age can be asked the bond is the price. Review 56, F100).
    pub fn c_bond(&self) -> i64 {
        // (Of its coins: what a reserve-backed position owes its reserve, where a position has side B's margin, is no coin
        // of its pot. docs 16.18.)
        let pot = self.a_margin;
        ((pot / BPS) * self.bond_bps + ((pot % BPS) * self.bond_bps) / BPS).max(NOTE_MIN)
    }

    /// `KpfOfferPlace.place` (docs 15.13): this reserve-backed position offered by its user for `price`, in a transaction whose
    /// position's output landed at `landed`: the position again, its time a max delay after, and the note of the
    /// offer, which is of that state.
    pub fn offered(&self, price: i64, landed: i64) -> Result<(Position, Offer)> {
        self.c_check()?;
        self.owes_nothing()?;
        let sid = self.reserve.ok_or_else(|| Error::Invalid("a position no reserve backs is not offered".into()))?;
        if !(NOTE_MIN..=crate::cross::MARGIN_MAX).contains(&price) {
            return Err(Error::Invalid("an offer's price is paid in an output a block takes: a note's least, at the least".into()));
        }
        let next = Position { cooldown: self.at_will(landed), ..self.clone() };
        let offer = Offer { sid, position: next.hash(), key: self.a_key, price };
        Ok((next, offer))
    }

    /// `KpfOfferTake.take`: this position, which `offer` is of, in the hands of `to`.
    pub fn taken_by(&self, offer: &Offer, to: [u8; 32], landed: i64) -> Result<Position> {
        if offer.position != self.hash() || offer.key != self.a_key || Some(offer.sid) != self.reserve {
            return Err(Error::Invalid("the offer is not of this position as it stands: the position changed since, and the note is spent by its key (cancel)".into()));
        }
        self.passed(to, landed)
    }

    /// `KpfBidMatch.match` and `KpfBidHitOffered.hit` (docs 15.24): this position, which `offer` is of, meets `bid`, which holds `held`.
    /// Nobody signs a match (`own` false): the bid is its bidder's leave and the offer's note the user's. The
    /// position's user is paid what it asked; whoever sends has a fee out of what is between the two limits, no
    /// more than the terms' least fee of a keeper and than a note's least, and none where the bid's key is the
    /// user's; the bidder keeps the rest. Where the user signs (`own`: `bid hit`) it is paid what the bid pays, and
    /// there is no fee. The position and the bid after are a fill's.
    pub fn met(&self, bid: &Bid, held: i64, offer: &Offer, landed: i64, own: bool) -> Result<Met> {
        self.taken_by(offer, bid.key, landed)?;
        let (next, after, pay) = self.filled(bid, held, landed)?;
        if offer.price < NOTE_MIN || offer.price > pay {
            return Err(Error::Invalid(format!("the two do not cross: the offer asks {} and the bid pays {pay} for this position", offer.price)));
        }
        let fee = if own || bid.key == self.a_key { 0 } else { self.t.keeper_fee_min.max(0).min(NOTE_MIN).min(pay - offer.price) };
        Ok(Met { next, after, pay, ask: offer.price, fee, own })
    }

    /// `KpfBidMatchPart.match` (docs 15.24): what `bid`, which holds `held`, still takes is fewer units than this position,
    /// which `offer` is of, has: those units go to the bidder with their part of the coins, the rest stays its
    /// user's and is offered for the rest of the price. Nobody signs, and whoever sends chooses nothing: the units
    /// are the bid's. The user is paid the part of what it asked, rounded up; the fee of whoever sends is a
    /// match's (the terms' least fee of a keeper, a note's least at the most, no more than what is between; none
    /// where the bid's key is the user's): a part of the fee by the units left a bid of few units to no sender,
    /// and was no bound on what the meetings of one position pay in all (review T25, P1 and P2).
    pub fn met_part(&self, bid: &Bid, held: i64, offer: &Offer, landed: i64) -> Result<MetPart> {
        let units = bid.left;
        let (_, _, note, ask) = self.taken_part(offer, units, bid.key, landed)?;
        let (part, rest, after, pay) = self.filled_part(bid, held, units, landed)?;
        if note.position != rest.hash() {
            return Err(Error::Invalid("the rest of a part taken is not the rest of a part filled".into()));
        }
        if ask > pay {
            return Err(Error::Invalid(format!("the two do not cross: the offer asks {ask} for the part and the bid pays {pay}")));
        }
        let fee = if bid.key == self.a_key { 0 } else { self.t.keeper_fee_min.max(0).min(NOTE_MIN).min(pay - ask) };
        Ok(MetPart { part, rest, after, note, pay, ask, fee })
    }

    /// `KpfBidHit.hit` (docs 15.14): this reserve-backed position of one futures leg handed to the bid's key, the bid
    /// holding `held`: the position in the bidder's hands, the bid after, and what the position's user is paid: the
    /// position's coins and what its leg gained at the bid's price.
    pub fn filled(&self, bid: &Bid, held: i64, landed: i64) -> Result<(Position, Bid, i64)> {
        let no = |why: &str| Err(Error::Invalid(format!("the bid does not take this position: {why}")));
        let [l] = self.legs.as_slice() else { return no("a bid takes a position of one leg") };
        if Some(bid.sid) != self.reserve || self.b_margin != 0 {
            return no("it is of another reserve, or it owes or is owed");
        }
        if (l.dir != LONG && l.dir != SHORT) || l.dir != bid.direction || Bid::template(&self.terms(), l) != bid.tpl {
            return no("its leg is not a futures leg of the bid's direction, market, scale and limit, or its terms are not the bid's");
        }
        if l.size <= 0 || l.size > bid.left || bid.price <= 0 || bid.price > l.price_max {
            return no("its units are more than the bid still takes, or the bid's price is beyond the leg's limit");
        }
        let beyond = || Error::Invalid("the bid's numbers are beyond what is counted".into());
        let w = |x: i64| worth(l.size, l.scale, x).ok_or_else(beyond);
        let (wp, we) = (w(bid.price)?, w(l.entry)?);
        let gain = if l.dir == LONG { wp - we } else { we - wp };
        // (The fee, docs/DESIGN-SWITCHES.md, B.5, item 9: a leg whose fee a unit a day, as its side A pays it, is above
        // the bid's most is not taken; what is paid is less by what the leg owes to the bid's time where side A pays
        // it, more where side B pays it.)
        if !crate::holding::bid_takes(l, bid.fmax) {
            return no("its leg's fee a unit a day, as the bidder would pay it, is above the most the bid takes");
        }
        let fee = fee_at(l, bid.upto).ok_or_else(beyond)?;
        let pay = self.a_margin.checked_add(gain).and_then(|x| x.checked_sub(fee)).ok_or_else(beyond)?;
        if self.a_margin > w(bid.cmax)? {
            return no("it holds more coins a unit than the bid takes: its user takes them out first");
        }
        if pay < w(bid.floor)? || pay < NOTE_MIN {
            return no("at the bid's price it is worth less than the bid's floor, or than an output a block takes");
        }
        if pay > held - NOTE_MIN {
            return no("the bid does not hold what the position is worth at its price");
        }
        let next = self.passed(bid.key, landed)?;
        Ok((next, Bid { left: bid.left - l.size, ..*bid }, pay))
    }

    /// A part of this reserve-backed position of one futures leg (docs 15.14): `units` of its leg, whole units and fewer
    /// than all, with its coins in their proportion (rounded down); and the rest. Both as the position is in
    /// everything else. No price is read: a whole number of units is worth the same in two parts as in one.
    pub fn parted(&self, units: i64) -> Result<(Position, Position)> {
        let no = |why: &str| Err(Error::Invalid(format!("no part of this position: {why}")));
        self.c_check()?;
        let [l] = self.legs.as_slice() else { return no("it is not a position of one leg") };
        if (l.dir != LONG && l.dir != SHORT) || self.b_margin != 0 || self.reserve.is_none() {
            return no("its leg is no futures leg, or it owes or is owed");
        }
        if units <= 0 || units >= l.size || units % l.scale != 0 {
            return no("a part is of whole units, fewer than all");
        }
        let c1 = ((self.a_margin as i128 * units as i128) / l.size as i128) as i64;
        if c1 < NOTE_MIN || self.a_margin - c1 < NOTE_MIN {
            return no("a part and the rest each hold a note's least of coins");
        }
        let of = |size: i64, coins: i64| Position { legs: vec![XLeg { size, ..*l }], a_margin: coins, ..self.clone() };
        Ok((of(units, c1), of(l.size - units, self.a_margin - c1)))
    }

    /// `KpfOfferTakePart.take`: `units` of this offered position in the hands of `to`, for the price's part (rounded up);
    /// the rest its user's, offered for the rest of the price. The part, the rest, the rest's note, what is paid.
    pub fn taken_part(&self, offer: &Offer, units: i64, to: [u8; 32], landed: i64) -> Result<(Position, Position, Offer, i64)> {
        if offer.position != self.hash() || offer.key != self.a_key || Some(offer.sid) != self.reserve {
            return Err(Error::Invalid("the offer is not of this position as it stands".into()));
        }
        let (part, rest) = self.parted(units)?;
        let size = self.legs[0].size as i128;
        let p1 = ((offer.price as i128 * units as i128 + size - 1) / size) as i64;
        if p1 < NOTE_MIN || offer.price - p1 < NOTE_MIN {
            return Err(Error::Invalid("the part's price and the rest's are each paid in an output a block takes".into()));
        }
        let time = self.at_will(landed);
        let part = Position { a_key: to, cooldown: time, ..part };
        let rest = Position { cooldown: time, ..rest };
        let note = Offer { position: rest.hash(), price: offer.price - p1, ..*offer };
        Ok((part, rest, note, p1))
    }

    /// `KpfBidHitPart.hit`: `units` of this position handed to the bid's key. The part, the rest, the bid after, what
    /// the position's user is paid: the part's coins and what its units gained at the bid's price.
    pub fn filled_part(&self, bid: &Bid, held: i64, units: i64, landed: i64) -> Result<(Position, Position, Bid, i64)> {
        let (part, rest) = self.parted(units)?;
        // (The part is a position the bid takes whole: the same rule, of its units and its coins.)
        let (taken, after, pay) = part.filled(bid, held, landed)?;
        Ok((taken, Position { cooldown: self.at_will(landed), ..rest }, after, pay))
    }

    /// `KpfBackedNet.net` (docs 15.15): the futures legs `i` < `k` of this position, the same in market, scale, limit
    /// and direction, made one where the first was: the units summed; the entry the price at which the sum is worth what
    /// the two were worth at theirs, rounded against the user (for a long the least such price, for a short the
    /// greatest); the time the later of the two. Nothing else of the position changes but its time.
    pub fn merged(&self, i: usize, k: usize, landed: i64) -> Result<Position> {
        let no = |why: &str| Err(Error::Invalid(format!("the legs are not made one: {why}")));
        self.c_check()?;
        if self.reserve.is_none() || self.b_margin != 0 {
            return no("the position is backed by no reserve, or it owes or is owed");
        }
        let (Some(a), Some(b)) = (self.legs.get(i), self.legs.get(k)) else { return no("the position has no such legs") };
        if i >= k || a.market != b.market || a.scale != b.scale || a.price_max != b.price_max || a.dir != b.dir || (a.dir != LONG && a.dir != SHORT) {
            return no("two futures legs of one market, scale, limit and direction, the first named first");
        }
        let beyond = || Error::Invalid("the legs together are beyond what is counted".into());
        let size = a.size.checked_add(b.size).ok_or_else(beyond)?;
        let at = |e: i64| worth(size, a.scale, e);
        let w = worth(a.size, a.scale, a.entry).zip(worth(b.size, b.scale, b.entry)).and_then(|(x, y)| x.checked_add(y)).ok_or_else(beyond)?;
        // (From the quotient, a step or two to the price the rounding asks.)
        let mut entry = ((w as i128 * a.scale as i128) / size as i128) as i64;
        if a.dir == LONG {
            while at(entry).ok_or_else(beyond)? < w {
                entry += 1;
            }
            while entry > 1 && at(entry - 1).ok_or_else(beyond)? >= w {
                entry -= 1;
            }
        } else {
            while entry > 0 && at(entry).ok_or_else(beyond)? > w {
                entry -= 1;
            }
            while at(entry + 1).ok_or_else(beyond)? <= w {
                entry += 1;
            }
        }
        // (The fee, docs/DESIGN-SWITCHES.md, B.5, item 8: one payer, for side B signs no net; the merged day rounded
        // down, its end the earlier of the fee legs', its clock so that it owes there no more than the two.)
        let tm = leg_time(a).max(leg_time(b));
        let (unit, back, end) = crate::holding::merged(a, b, size, tm).map_err(|why| Error::Invalid(format!("the legs are not made one: {why}")))?;
        let leg = XLeg { committee: leg_more(tm, back, unit, end), size, entry, ..*a };
        if !fee_size_ok(&leg) {
            return no("with a fee the merged leg is beyond the size a leg with a fee has");
        }
        if entry <= 0 || entry > a.price_max || !crate::thin::leg_size_ok(&leg) {
            return no("the merged leg's entry is out of its market's limit, or its size beyond what is computed");
        }
        let mut legs = self.legs.clone();
        legs[i] = leg;
        legs.remove(k);
        Ok(Position { legs, a_counter_margin: self.a_counter_margin - 1, cooldown: self.at_will(landed), ..self.clone() })
    }

    /// `KpfBackedHandOver`: this reserve-backed position in another user's hands: the key `to` where its user's was, and nothing
    /// else of it changed (`docs/ARCHITECTURE-CLEARING.md` 15.1). Its reserve's ledger is as it was.
    pub fn passed(&self, to: [u8; 32], landed: i64) -> Result<Position> {
        self.c_check()?;
        self.owes_nothing()?;
        Ok(Position { a_key: to, cooldown: self.at_will(landed), ..self.clone() })
    }

    /// The time before which nothing is done on a reserve-backed position at will (an addition, a hand-over), where a
    /// position has its lease: after such a thing done on an output that landed at `landed`, that time and a
    /// max delay, or the time it had where that is later (review 57, F104).
    pub fn at_will(&self, landed: i64) -> i64 {
        self.cooldown.max(landed.saturating_add(self.t.late_daa))
    }

    /// `KpfBackedMerge`: this reserve-backed position and `other`, of one user under one reserve that is not called, as one: the
    /// legs of this then of the other (six at most), the coins of both, the later of the two times (15.2).
    pub fn joined(&self, other: &Position, reserve: &crate::reserve::Reserve) -> Result<Position> {
        self.c_check()?;
        other.c_check()?;
        self.owes_nothing()?;
        other.owes_nothing()?;
        let same = self.a_key == other.a_key && self.b_key == other.b_key && self.t == other.t && self.dispute_period == other.dispute_period && self.bond_bps == other.bond_bps && self.reserve == other.reserve;
        if !same || self.reserve != Some(reserve.sid) || self.b_key != reserve.owner || reserve.called != 0 || self.legs.len() + other.legs.len() > C_LEGS_MAX {
            return Err(Error::Invalid("two positions are merged where they are one user's under one reserve, the same but for their legs, coins and time; the reserve is not called; and they have six legs at most between them".into()));
        }
        let coins = add(self.a_margin, other.a_margin).ok_or_else(|| Error::Invalid("the coins of the two are beyond what is counted".into()))?;
        Ok(Position { legs: [self.legs.clone(), other.legs.clone()].concat(), a_margin: coins, a_counter_margin: (self.legs.len() + other.legs.len()) as i64, b_counter_margin: self.b_counter_margin.max(other.b_counter_margin), cooldown: self.cooldown.max(other.cooldown), ..self.clone() })
    }
}

/// What is less than this is not paid by an output of its own under a call (`KpfResCallClose`, `KpfResCallVoidOpenLeg`): beside
/// a note and the call a block takes no smaller payment. It is the liquidator's.
pub const PAY_MIN: i64 = NOTE_MIN;

/// What a call close makes of a reserve-backed position (`KpfResCallClose`; `docs/ARCHITECTURE-CLEARING.md` 14.6): the
/// call's row of each leg; what the legs gained or lost at the call's prices; what the position pays the reserve for
/// it (out of its coins, a note's least staying, which is then the note's own least); the terms' fee of whoever
/// sends it (no output: what the transaction leaves is its funder's); what the user is paid (with the bond of a statement it stated, where the
/// call close ends one); the bonds of a statement another stated and of its disputer; and the note that the legs left
/// (what it asks is the gain, or below zero what was paid). A payment of less than [`PAY_MIN`] is nothing here.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CallClose {
    pub at: Vec<usize>,
    pub gain: i64,
    pub pay: i64,
    pub fee: i64,
    pub user: i64,
    pub claimer_bond: i64,
    pub disputer_bond: i64,
    pub note: Left,
    /// What the young legs gained together, less their band (docs 17.8c): a claim of the second class, which the
    /// call close's note says beside what it asks (`Left::hash_step`).
    pub young: i64,
    /// The position that goes on, where it holds token legs: with them, what is left of its coins, and what it owes.
    pub after: Option<Position>,
}

impl CallClose {
    /// The hash of the note the call close writes: of a kind of its own (tag 9).
    pub fn note_hash(&self) -> [u8; 32] {
        self.note.hash_step(self.young)
    }
}

impl Position {
    /// `KpfResCallClose`: this reserve-backed position, whose output holds `v` (the bonds of a statement on it apart), liquidated
    /// under the call `call` of its reserve. `None`: no call close of it under this call (another reserve's; no leg; a leg
    /// of no row of the call; a sum that does not fit).
    pub fn call_close(&self, call: &crate::reserve::Called, v: i64) -> Option<CallClose> {
        self.call_close_over(call, v, None)
    }

    /// As `call_close`, over a statement that is ended: (its bond, its stater, whether it is disputed).
    pub fn call_close_over(&self, call: &crate::reserve::Called, v: i64, stood: Option<(i64, [u8; 32], bool)>) -> Option<CallClose> {
        self.call_close_at(call, v, stood, 0)
    }

    /// As `call_close_over`, of an output that landed at `landed`: a position that holds token legs goes on with
    /// them, and where the call close makes it owe it says the time of that landing, a max delay and a dispute period.
    pub fn call_close_at(&self, call: &crate::reserve::Called, v: i64, stood: Option<(i64, [u8; 32], bool)>, landed: i64) -> Option<CallClose> {
        let sid = self.reserve.filter(|s| *s == call.sid)?;
        if self.legs.is_empty() || self.legs.len() > C_LEGS_MAX || self.a_counter_margin != self.legs.len() as i64 {
            return None;
        }
        let (mut gain, mut at) = (0i64, vec![]);
        // (17.9: a leg opened less than T before the call's time, T twice a max delay and a dispute period,
        // is young. The young legs of a position are counted together: nothing where they gained, paid where
        // they lost.)
        let mut young = 0i64;
        // (The sum of the young legs' larger notionals, at the entry or at the call's price: their band's base.)
        let mut ymax = 0i64;
        let ywin = ck(2i64.checked_mul(add(self.t.late_daa, self.dispute_period)?))?;
        // (The legs that stay: a token leg, and an option leg whose expiry is at or before the call's time, which has
        // ended and leaves at its expiry's price once the position is liquidated. Review T19, second round.)
        let stays = |l: &XLeg| l.dir == DIR_SPOT || crate::backed_row::option_of(l).is_some_and(|o| o.day <= call.time);
        let tokens: Vec<XLeg> = self.legs.iter().filter(|l| stays(l)).copied().collect();
        let futures: Vec<XLeg> = self.legs.iter().filter(|l| !stays(l)).copied().collect();
        if futures.is_empty() || self.b_margin < 0 {
            return None;
        }
        for l in &self.legs {
            // (A token leg is in no row of the call: it stays with the position. Its place among the rows named
            // is read by nothing.)
            if stays(l) {
                at.push(0);
                continue;
            }
            // (A futures leg, or an option leg of an expiry after the call's time: one whose expiry has come has ended, and
            // its position is liquidated once it has left. Docs 17.8j, 11.)
            let o = crate::backed_row::option_of(l);
            if (l.dir != LONG && l.dir != SHORT && o.is_none()) || l.scale <= 0 || l.size <= 0 || l.entry <= 0 {
                return None;
            }
            // (The price the call's list has for the leg's market: the market plain, its price's limit, no expiry.
            // The place is the list's: docs 17.8b, 17.8d.)
            let name = l.market;
            let list = call.list();
            let r = list.iter().position(|e| e.market == name && e.limit == l.price_max && e.day == 0)?;
            let p = list[r].price;
            if p < 0 {
                return None;
            }
            let (wp, we) = (worth(l.size, l.scale, p)?, worth(l.size, l.scale, l.entry)?);
            let d = match o {
                // (A futures leg: less its fee to the call's time. Docs 15.19.)
                None => sub(if l.dir == LONG { sub(wp, we)? } else { sub(we, wp)? }, fee_at(l, call.time)?)?,
                // (What it is worth exercised at the call's price less the same at its entry: for its user where
                // it holds the option, against it where it wrote it. No premium moves.)
                Some(o) => {
                    let ex = |x: i64| if o.call { sub(x, o.strike) } else { sub(o.strike, x) }.map(|v| v.max(0));
                    let g = sub(worth(l.size, l.scale, ex(p)?)?, worth(l.size, l.scale, ex(l.entry)?)?)?;
                    if o.held { g } else { sub(0, g)? }
                }
            };
            if leg_time(l) > sub(call.time, ywin)? {
                young = add(young, d)?;
                ymax = add(ymax, wp.max(we))?;
            } else {
                gain = add(gain, d)?;
            }
            at.push(r);
        }
        if young < 0 {
            gain = add(gain, young)?;
        }
        // (Where the young gained: a claim of the second class, less their band: the tolerance twice of the sum
        // of their larger notionals, rounded up once. Nothing of it is set off, paid by or to the position.)
        let yask = if young > 0 { sub(young, rate_up(ymax, ck(2i64.checked_mul(self.t.g_bps))?)?)?.max(0) } else { 0 };
        // (A position that holds token legs goes on: it keeps a KAS of its coins back. Review 64, F113.)
        let keep = if tokens.is_empty() { 0 } else { crate::reserve::OWING_KEEP };
        let room = sub(sub(self.a_margin, NOTE_MIN)?, keep)?.max(0);
        let (pay, asked) = if gain < 0 {
            let pay = sub(0, gain)?.min(room);
            (pay, sub(0, pay)?)
        } else {
            (0, gain)
        };
        // (An output that holds less than its position says pays what it holds: review 54, F89.)
        let (pay, asked) = if pay > v { (v, sub(0, v)?) } else { (pay, asked) };
        if v < 0 {
            return None;
        }
        // (The note's least is the position's own, the one that stays in it while it has a leg: whoever sends it adds
        // nothing, but where the output holds less. Review 54, F93.)
        let rest = v - pay;
        let rest = rest - NOTE_MIN.min(rest);
        let fee = self.t.keeper_fee_min.clamp(0, NOTE_MIN).min(rest).min(if keep > 0 { (rest - keep).max(0) } else { rest });
        let mut user = rest - fee;
        let (mut cb, mut db) = (0, 0);
        if let Some((bond, stater_key, disputed)) = stood {
            if stater_key == self.a_key {
                user = add(user, bond)?;
            } else {
                cb = bond;
            }
            if disputed {
                db = bond;
            }
        }
        // (What the position owes its reserve is set against what its legs ask of it: review 64, F112.)
        let setoff = asked.max(0).min(self.b_margin);
        let asked = sub(asked, setoff)?;
        let least = |x: i64| if x < PAY_MIN { 0 } else { x };
        // A position that holds token legs goes on with them: what is left of its coins stays in it, and what its
        // futures legs lost beyond what the coins paid, it owes its reserve.
        let after = if tokens.is_empty() {
            None
        } else {
            let more = if gain < 0 { sub(sub(0, gain)?, pay)? } else { sub(0, setoff)? };
            let quiet = if more > 0 { self.b_counter_margin.max(add(add(landed, self.t.late_daa)?, self.dispute_period)?) } else { self.b_counter_margin };
            Some(Position { a_margin: user, b_margin: add(self.b_margin, more)?, a_counter_margin: tokens.len() as i64, b_counter_margin: quiet, legs: tokens, ..self.clone() })
        };
        let user = if after.is_some() { 0 } else { user };
        Some(CallClose { at, gain, pay, fee, user: least(user), claimer_bond: least(cb), disputer_bond: least(db), note: Left { sid, legs: futures, key: self.a_key, asked }, young: yask, after })
    }
}

/// A leg is opened in a reserve-backed position by a statement of its user and of its reserve's holder, stated with the reserve.
pub const KIND_C_ENTER: i64 = 10;
/// The mark of a position under an opening that is not applied: a push more at the end of its moving part (180
/// bytes: no script that takes a position takes it).
pub const MARK: [u8; 9] = [0x08, 1, 0, 0, 0, 0, 0, 0, 0];
/// The note that a leg was not opened (a note that a leg left, asking nothing, of a kind of its own).
pub const NOTE_UNENTERED: i64 = 8;

/// What an opening says: the coins the user adds, the reserve's row the leg takes, the leg whole, the head its rows
/// compute with, the place the leg takes among the legs (the last: docs 17.8h, review T12, E2), and the position's
/// trace with the leg as its last row.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CEnterSaid {
    pub add: i64,
    pub r: i64,
    pub leg: XLeg,
    pub head: CHead,
    pub place: i64,
    pub rows: Vec<CRow>,
}

/// Where an opening's rows begin: after two numbers, the leg, the head and the place.
pub const C_ENTER_SAID_AT: usize = 127 + CHEAD_LEN + 8;

impl CEnterSaid {
    pub fn said(&self) -> Vec<u8> {
        [sm8(self.add).to_vec(), sm8(self.r).to_vec(), leg_bytes(&self.leg), self.head.bytes(), sm8(self.place).to_vec(), crows_bytes(&self.rows)].concat()
    }

    pub fn arg(&self) -> [u8; 32] {
        blake2b(&self.said())
    }

    pub fn read(said: &[u8]) -> Option<CEnterSaid> {
        if said.len() < C_ENTER_SAID_AT + CROW_LEN || (said.len() - C_ENTER_SAID_AT) % CROW_LEN != 0 {
            return None;
        }
        let int = |b: &[u8]| crate::state::int8(b);
        let rows = said[C_ENTER_SAID_AT..].chunks(CROW_LEN).map(CRow::read).collect::<Option<Vec<CRow>>>()?;
        Some(CEnterSaid { add: int(&said[..8]), r: int(&said[8..16]), leg: crate::thin::leg_read(&said[16..127])?, head: CHead::read(&said[127..127 + CHEAD_LEN])?, place: int(&said[127 + CHEAD_LEN..C_ENTER_SAID_AT]), rows })
    }
}

/// A position under an opening that is not applied: the position as the opening makes it (the leg at the end of its
/// chain, the coins added, a leg more counted), with the mark.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Marked(pub Position);

impl Marked {
    pub fn moving(&self) -> Vec<u8> {
        [self.0.moving(), MARK.to_vec()].concat()
    }

    pub fn hash(&self) -> [u8; 32] {
        blake2b(&[p33(&self.0.fixed_hash()), self.moving()].concat())
    }

    /// The leg that has not been opened, and the chain before it.
    pub fn leg(&self) -> Option<(XLeg, [u8; 32])> {
        let (l, before) = self.0.legs.split_last()?;
        Some((*l, Left::chain(before)))
    }

    /// `KpfBackedCancelLeg`: the position without the leg, unmarked, a leg fewer counted, the coins added staying, less
    /// the terms' least fee of a keeper (as far as the coins go above a note's least); the fee; and the note that
    /// the leg was not opened.
    pub fn undone(&self) -> Option<(Position, i64, Unentered)> {
        self.undone_back().map(|(after, fee, note, _)| (after, fee, note))
    }

    /// The premium an opening added, where the leg it says is an option the user writes: the premium a unit by the
    /// units (`KpfBackedOpenLegOption` holds what such an opening adds to it). Nothing for any other leg.
    pub fn premium_added(l: &XLeg) -> Option<i64> {
        match crate::backed_row::option_of(l) {
            Some(o) if !o.held => worth(l.size, l.scale, o.premium),
            _ => Some(0),
        }
    }

    /// `undone`, and what returns to the reserve's holder (the position's second key) of a written option's premium,
    /// before the keeper's fee: all of it, as far as the coins go above a note's least; nothing where that is
    /// less than a note's least (it stays in the position). Docs 17.8j, B2.
    pub fn undone_back(&self) -> Option<(Position, i64, Unentered, i64)> {
        let a = &self.0;
        let (l, _) = self.leg()?;
        let mut back = Marked::premium_added(&l)?.min(sub(a.a_margin, NOTE_MIN)?);
        if back < NOTE_MIN {
            back = 0;
        }
        let coins = sub(a.a_margin, back)?;
        let fee = a.t.keeper_fee_min.min(sub(coins, NOTE_MIN)?).max(0);
        let legs = a.legs[..a.legs.len() - 1].to_vec();
        let after = Position { legs, a_margin: sub(coins, fee)?, a_counter_margin: sub(a.a_counter_margin, 1)?, ..a.clone() };
        Some((after, fee, Unentered { sid: a.reserve?, leg: l, key: a.a_key }, back))
    }
}

/// The kind of a bid.
pub const NOTE_BID: i64 = 25;

/// What a match makes of an offered position and a bid (`Position::met`; docs 15.24).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Met {
    /// The position in the bidder's hands.
    pub next: Position,
    /// The bid after: the units less.
    pub after: Bid,
    /// What the bid pays for the position by its own rule.
    pub pay: i64,
    /// What the offer asks.
    pub ask: i64,
    /// What whoever sends has.
    pub fee: i64,
    /// The user signed (`bid hit`).
    pub own: bool,
}

/// What a match of a part makes (`Position::met_part`; docs 15.24).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MetPart {
    /// The part, in the bidder's hands.
    pub part: Position,
    /// The rest, its user's.
    pub rest: Position,
    /// The bid after: no unit left.
    pub after: Bid,
    /// The IOU: the rest of the price.
    pub note: Offer,
    /// What the bid pays for the part by its own rule.
    pub pay: i64,
    /// The part of what the offer asks, which the user is paid.
    pub ask: i64,
    /// What whoever sends has.
    pub fee: i64,
}

impl Met {
    /// What the position's user is paid, beside what its note held.
    pub fn paid(&self) -> i64 {
        if self.own { self.pay } else { self.ask }
    }

    /// What the bid holds less.
    pub fn less(&self) -> i64 {
        if self.own { self.pay } else { self.ask + self.fee }
    }
}

/// A bid (docs 15.14): coins that wait for a position of one futures leg of the reserve `sid`, of the template `tpl`
/// (a position's terms, its leg's market, scale and limit) and the direction `way`. `key`, the bidder, has the position;
/// its user is paid its coins and what the leg gained at `price`. `left`: the units it still takes. `cmax`: the
/// most coins a unit a position may hold. `floor`: the least a position must be worth a unit at the price.
/// `fmax`: the most a leg's fee a unit a day as the bidder pays it, signed: below nothing, the least it is paid
/// (docs/DESIGN-SWITCHES.md, B.5, item 9). `upto`: the time a fill counts the leg's fee to (what is paid is less by
/// it where the bidder's side pays, more where it is paid).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Bid {
    pub sid: [u8; 32],
    pub key: [u8; 32],
    pub tpl: [u8; 32],
    pub direction: i64,
    pub price: i64,
    pub left: i64,
    pub cmax: i64,
    pub floor: i64,
    pub fmax: i64,
    pub upto: i64,
}

impl Bid {
    pub fn hash(&self) -> [u8; 32] {
        blake2b(&[i9(12), p33(&self.sid), i9(NOTE_BID), p33(&self.key), p33(&self.tpl), i9(self.direction), i9(self.price), i9(self.left), i9(self.cmax), i9(self.floor), i9(self.fmax), i9(self.upto)].concat())
    }

    /// The template of a position's terms and a leg: the terms, the leg's market, its scale and its limit.
    pub fn template(terms: &[u8], l: &XLeg) -> [u8; 32] {
        let b = crate::thin::leg_bytes(l);
        blake2b(&[terms, &b[0..33], &b[66..84]].concat())
    }

    /// The least a bid's output holds: what it pays is above a note's least, and a note's least stays.
    pub fn value(&self) -> i64 {
        2 * NOTE_MIN
    }

    /// Whether `KpfBidPlace.place` writes it. Its most fee is signed: below nothing, the least the bidder is paid
    /// (docs/DESIGN-SWITCHES.md, B.5, item 9).
    pub fn opens(&self) -> bool {
        let m = crate::cross::MARGIN_MAX;
        (self.direction == LONG || self.direction == SHORT) && self.price > 0 && self.price <= m && self.left > 0 && self.left <= m && (0..=m).contains(&self.cmax) && (0..=m).contains(&self.floor) && (-m..=m).contains(&self.fmax) && (0..LOCK_TIME_THRESHOLD).contains(&self.upto)
    }
}

/// The kind of the note of an offer.
pub const NOTE_OFFER: i64 = 24;

/// The note of an offer (docs 15.13): the position of the state `position`, of the reserve `sid`, is taken by whoever
/// pays `price` to `key`, its user.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Offer {
    pub sid: [u8; 32],
    pub position: [u8; 32],
    pub key: [u8; 32],
    pub price: i64,
}

impl Offer {
    pub fn hash(&self) -> [u8; 32] {
        blake2b(&[i9(12), p33(&self.sid), i9(NOTE_OFFER), p33(&self.position), p33(&self.key), i9(self.price)].concat())
    }

    pub fn value(&self) -> i64 {
        NOTE_MIN
    }
}

/// The note that a leg was not opened: applied to its reserve as a note that the leg left, asking nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Unentered {
    pub sid: [u8; 32],
    pub leg: XLeg,
    pub key: [u8; 32],
}

impl Unentered {
    pub fn hash(&self) -> [u8; 32] {
        blake2b(&[i9(12), p33(&self.sid), i9(NOTE_UNENTERED), p33(&chain_of_one(&self.leg)), p33(&self.key), i9(0)].concat())
    }

    pub fn value(&self) -> i64 {
        NOTE_MIN
    }

    /// What it does to the ledger: what a note that the leg left, asking nothing, does.
    pub fn as_left(&self) -> Left {
        Left { sid: self.sid, legs: vec![self.leg], key: self.key, asked: 0 }
    }
}

fn i9(v: i64) -> Vec<u8> {
    [&[0x08][..], &sm8(v)].concat()
}

/// `KpfBackedAnswerRow` on a row of an opening: as a row of a reserve-backed position's statement in which nothing leaves; and the
/// last row is of the leg said, at its entry.
pub fn c_enter_row_judged(prev: &[u8; 32], leg_before: Option<&XLeg>, l: &XLeg, before: &CRow, row: &CRow, i: i64, s: &CEnterSaid) -> Option<bool> {
    c_enter_row_judged_at(0, prev, leg_before, l, before, row, i, s)
}

/// As `c_enter_row_judged`, of an opening stated at the time `t0` (an option leg the position holds reads it; an
/// option is not the leg an opening says: it is opened by 17.8's seventh step).
#[allow(clippy::too_many_arguments)]
pub fn c_enter_row_judged_at(t0: i64, prev: &[u8; 32], leg_before: Option<&XLeg>, l: &XLeg, before: &CRow, row: &CRow, i: i64, s: &CEnterSaid) -> Option<bool> {
    // (A token leg is opened by no opening: the last row of one is wrong whatever it sums.)
    // (An option is opened where its time is the statement's and its expiry is more than T after it: docs 17.8j, 8.)
    if i == s.rows.len() as i64 && (l.dir == DIR_SPOT || crate::backed_row::option_of(l).is_some_and(|o| leg_time(l) != t0 || o.day.checked_sub(t0).is_none_or(|x| x <= s.head.t))) {
        return if row.g != [0; 32] && blake2b(&[&prev[..], &leg_bytes(l)].concat()) != row.g { None } else { Some(false) };
    }
    // (The script finds the row of another leg than the one said wrong before it computes: so does this.)
    let last = i == s.rows.len() as i64;
    let g2 = two_before(&s.rows, i);
    let opened = i <= 1 || leg_before.is_some_and(|b| blake2b(&[&g2[..], &leg_bytes(b)].concat()) == before.g);
    if row.g != [0; 32] && blake2b(&[&prev[..], &leg_bytes(l)].concat()) == row.g && *prev == before.g && opened && last && !(*l == s.leg && l.entry == row.a) {
        return Some(false);
    }
    c_row_judged_with(KIND_C_ENTER, t0, &s.head, 0, 0, &[0; 32], prev, &g2, leg_before, l, before, row, i)
}

impl Position {
    /// `KpfBackedOpenLeg`: what stating the opening of `leg` with `add` coins more makes of this position, at the time `t0`:
    /// the marked position. `None` where the script refuses (a statement on it stands elsewhere: the object is then
    /// not the position).
    pub fn c_marked(&self, leg: &XLeg, more: i64, t0: i64) -> Option<Marked> {
        let ok = self.reserve.is_some()
            && self.b_margin == 0
            && (0..LOCK_TIME_THRESHOLD).contains(&t0)
            && t0 >= self.b_counter_margin
            && (0..C_LEGS_MAX as i64).contains(&self.a_counter_margin)
            && more >= 0
            // (A futures leg, or an option leg of an expiry more than T after the statement's time, a written one
            // adding its premium exactly: docs 17.8j, 8 and B2; review T18, U3 and U5. `KpfBackedOpenLegOption` holds both.)
            // (A futures leg says the entry's time, nothing, its fee a unit a day, signed, and its end: the fee's
            // size the entry over FEE_CAP at the most, the leg then within a fee's size, and the end after the time and
            // at most FEE_TERM after it, or no fee and no end. docs/DESIGN-SWITCHES.md, B.5.)
            && ((leg.dir != LONG && leg.dir != SHORT) || (leg.committee == leg_more(t0, 0, fee_unit(leg), fee_end(leg)) && fee_entry_ok(leg, t0)))
            && (leg.dir == LONG || leg.dir == SHORT || crate::backed_row::option_of(leg).is_some_and(|o| o.strike > 0 && o.strike <= leg.price_max && o.premium >= 0 && o.premium <= leg.price_max && o.day.checked_sub(t0).is_some_and(|x| x > self.c_head().t) && (o.held || Marked::premium_added(leg) == Some(more))))
            && leg.scale > 0
            && leg.scale <= 1_000_000_000
            && leg.size > 0
            && leg.size <= crate::cross::MARGIN_MAX
            && leg.price_max > 0
            && leg.entry > 0
            && leg.entry <= leg.price_max
            && leg.size / leg.scale <= crate::cross::MARGIN_MAX / leg.price_max - 1;
        let coins = add(self.a_margin, more)?;
        if !ok || coins > crate::cross::MARGIN_MAX {
            return None;
        }
        let mut legs = self.legs.clone();
        legs.push(*leg);
        Some(Marked(Position { legs, a_margin: coins, a_counter_margin: self.a_counter_margin + 1, ..self.clone() }))
    }

    /// `KpfBackedAnswerOpenLeg`: whether the end of an opening's trace is right for the marked position holding `held`: the user
    /// stands, of the net, with the leg; and the one output is the position with the leg, unmarked, with its time.
    /// `None`: a sum does not fit.
    pub fn c_enter_end(marked: &Marked, s: &CEnterSaid, stater_key: &[u8; 32], held: i64, t0: i64) -> Option<Option<(Position, Outs)>> {
        let a = &marked.0;
        let Some(row) = s.rows.last() else { return Some(None) };
        let mine = a.c_head();
        if row.g != a.legs_root() || row.w < 0 || row.ls < 0 || row.tk < 0 || a.b_margin != 0 || *stater_key != a.a_key || (s.head.rate, s.head.tolerance, s.head.t) != (mine.rate, mine.tolerance, mine.t) || s.place != s.rows.len() as i64 {
            return Some(None);
        }
        let (ra, _) = row.closed()?;
        let life = add(a.t.late_daa, ck(a.dispute_period.checked_mul(2))?)?;
        let next = add(t0, ck(life.checked_mul(2))?)?;
        if add(add(sub(a.a_margin, NOTE_MIN)?, row.gain)?, row.tk)? < add(ra, row.pa)? || add(sub(a.a_margin, NOTE_MIN)?, row.gain)? < row.pa {
            return Some(None);
        }
        let after = Position { b_counter_margin: next, ..a.clone() };
        let outs = Outs::of(&[Out { key: false, to: after.hash(), value: held }]);
        Some(outs.map(|o| (after, o)))
    }

    /// The first point of a stated opening that is wrong at the committee's prices `c` (one a leg of the marked
    /// position): 0 the end, 2i - 1 row i, 2i the price of row i.
    pub fn c_enter_wrong_point(marked: &Marked, s: &CEnterSaid, stater_key: &[u8; 32], outs: &Outs, held: i64, t0: i64, c: &[i64]) -> Option<i64> {
        if Position::c_enter_end(marked, s, stater_key, held, t0).is_some_and(|o| !o.is_some_and(|(_, x)| x == *outs)) {
            return Some(0);
        }
        marked.0.c_rows_wrong_point_by(&s.rows, c, &|i, l, before, row| c_enter_row_judged_at(t0, &before.g, i.checked_sub(1).map(|k| &marked.0.legs[k]), l, before, row, i as i64 + 1, s))
    }

    /// The statement of the opening of `leg` (its entry its price) into this reserve-backed position holding `held`, with
    /// `add` coins more, taking the reserve's row `r`, at the prices `a` of the legs it has (one each) and the time
    /// `t0`: the statement, what it says, the marked position, and the position it becomes.
    pub fn c_enter(&self, leg: XLeg, more: i64, r: i64, a: &[i64], t0: i64, held: i64) -> Result<(Statement, CEnterSaid, Marked, Position)> {
        self.c_enter_fee(leg, 0, more, r, a, t0, held)
    }

    /// As `c_enter`, a futures leg with the fee a unit a day `unit`, signed, to its longest end (docs/DESIGN-SWITCHES.md,
    /// B.5).
    #[allow(clippy::too_many_arguments)]
    pub fn c_enter_fee(&self, leg: XLeg, unit: i64, more: i64, r: i64, a: &[i64], t0: i64, held: i64) -> Result<(Statement, CEnterSaid, Marked, Position)> {
        self.c_enter_until(leg, unit, crate::holding::end_at(t0, unit), more, r, a, t0, held)
    }

    /// As `c_enter_fee`, the fee to the end `end` (docs/DESIGN-SWITCHES.md, B.5, item 2).
    #[allow(clippy::too_many_arguments)]
    pub fn c_enter_until(&self, leg: XLeg, unit: i64, end: i64, more: i64, r: i64, a: &[i64], t0: i64, held: i64) -> Result<(Statement, CEnterSaid, Marked, Position)> {
        self.c_check()?;
        self.owes_nothing()?;
        // (The leg as it stands in the position: it says the time it was opened where it had its committee. 17.2.)
        let leg = leg_entered_until(&leg, t0, unit, end);
        let no = |why: &str| Error::Invalid(format!("no opening of a leg in this reserve-backed position: {why}"));
        if crate::backed_row::option_of(&leg).is_some_and(|o| o.day.checked_sub(t0).is_none_or(|x| x <= self.c_head().t)) {
            return Err(no("an option is opened more than T before its expiry (T: twice a max delay and a dispute period): its row would be answered wrong"));
        }
        // (An option the user writes: what its opening adds is its premium, exactly. Docs 17.8j, B2.)
        if crate::backed_row::option_of(&leg).is_some_and(|o| !o.held) && Marked::premium_added(&leg) != Some(more) {
            return Err(no("the opening of an option the user writes adds its premium exactly (the premium a unit by the units): coins of the user's own are added apart"));
        }
        if a.len() != self.legs.len() || a.iter().zip(&self.legs).any(|(p, l)| *p <= 0 || *p > l.price_max) {
            return Err(no("it is stated with one price a leg the position has, within its market's limit"));
        }
        let marked = self.c_marked(&leg, more, t0).ok_or_else(|| no("the position is at six legs or before its time, or the leg is no futures leg within its bounds, or the coins are beyond what is counted"))?;
        let prices: Vec<i64> = a.iter().copied().chain([leg.entry]).collect();
        // (Stated at its time, with the lines of the position's held options that ask its user least.)
        let head = marked.0.c_head_least(KIND_C_ENTER, t0, &prices);
        let rows = marked.0.c_trace_at(KIND_C_ENTER, t0, &head, &prices, &prices, |_, _| Part::Stays).ok_or_else(|| no("a sum of its trace is beyond what is counted, or two legs of one market next to one another are stated at two prices (a leg that is opened next to a leg of its market is opened at that leg's price)"))?;
        let s = CEnterSaid { add: more, r, leg, head, place: rows.len() as i64, rows };
        let held = held.checked_add(more).ok_or_else(|| no("what it holds is beyond what is counted"))?;
        let (after, outs) = Position::c_enter_end(&marked, &s, &self.a_key, held, t0).flatten().ok_or_else(|| no("the user does not stand at its maintenance with the leg, at these prices"))?;
        let st = Statement { position: marked.hash(), dispute_period: self.dispute_period, max_delay: self.t.late_daa, kind: KIND_C_ENTER, t0, arg: s.arg(), outs, bond: marked.0.c_bond(), stater_key: self.a_key, held };
        Ok((st, s, marked, after))
    }
}
