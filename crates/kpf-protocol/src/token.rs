//! Token collateral on the live forms (docs/DESIGN-TOKEN-LIVE.md, 2 to 6, "As built, T1" and "As built, T2"): the model
//! of a token leg, of a position that holds one as one side's margin, of its vault and its vault note, and of the end of
//! such a position. Step T1, a position of 183 bytes, both margins in it (`KpfBiDepositToken`, `KpfBiStateToken`,
//! `KpfBiAnswerCloseToken`, `KpfBiAnswerPriceToken`, `KpfBiPayVaultNote`); step T2, a position of 249 bytes whose token is
//! the margin of its side in the position, the other side behind its reserve (`KpfBiDepositTokenBehind`,
//! `KpfBiStateTokenBehind`, `KpfBiAnswerCloseTokenBehind`, and T1's price answer and payment). Every amount a script
//! checks is computed here with the scripts' integer arithmetic, so that a test can hold the two to each other.
//!
//! The rule (2.1): a token leg is margin of one side. It counts as coins worth `TK = worth(amount, p*) (10,000 - h) /
//! 10,000` (rounded down at each step as the scripts round), `p* = min(the stated price, the cap)`, in its side's standing
//! only, never for a coin that leaves. At the end its side's coins pay first; what it owes beyond them, R (its loss and
//! its fee), is paid in its tokens at the same count: the least units `u` whose count is R or more, every unit where
//! none is, to the other side's key; the rest goes back to the token side's key. The end never waits on a token: it
//! writes a vault note that anyone pays later.

use crate::backed::TokenOf;
use crate::bilateral::{stater_of, two_bond, worth, Bilateral, PAY_MIN, MARK};
use crate::committee::blake2b;
use crate::cross::{XLeg, XTerms, MARGIN_MAX, SIDE_A, SIDE_B};
use crate::either::{Either, EitherNote, BEHIND_LEAST, NONE};
use crate::reserve::Reserve;
use crate::error::{Error, Result};
use crate::state::{int8, sm8, BPS, LOCK_TIME_THRESHOLD, SCALE_MAX};
use crate::thin::{Out, Outs, PosWithdraw, Row, Statement, KIND_POSITION_CLOSE, KIND_POSITION_LIQUIDATE, KIND_POSITION_WITHDRAW, LATE_AGAIN};

/// The mark of the fixed part of a position with a token leg: `blake2b(push8(35) + terms + push(root))`, a prefix, so
/// that no script of a position without one rebuilds it, `KpfBiState`'s `form` of any length among them (its byte 90
/// must be a push of 32 bytes, and a prefix puts the terms' last push there).
pub const TOKEN_TAG: i64 = 35;
/// The tag of a vault note of the live forms.
pub const VNOTE_TAG: i64 = 36;
/// The tag of a vault's state of the live forms (the 171 family's is 16).
pub const VAULT_TAG: i64 = 37;
/// The tag of a token's market's name (as the 171 family's).
pub const SPOT_TAG: i64 = crate::backed::SPOT_TAG;
/// The direction of a token leg that is side A's margin, and side B's.
pub const DIR_A: i64 = 71;
pub const DIR_B: i64 = 72;
/// A token leg's bytes: a futures leg's 111 and the push of its vault's id.
pub const TOKEN_LEG_LEN: usize = 144;
/// What the vault and its tokens' output hold each, and what the position holds more for its vault note (S6).
pub const VAULT_VALUE: i64 = 100_000_000;
/// The most a unit of the scale counts at: a million KAS (as a fee leg's market's limit).
pub const CAP_MAX: i64 = 100_000_000_000_000;
/// The bond counts what the token counts at its cap over this, beside the built bond (S9).
pub const BOND_PART: i64 = 5;
/// The form a token statement shows: the terms, the chain of the other legs and the token leg.
pub const TOKEN_FORM_LEN: usize = 90 + 32 + TOKEN_LEG_LEN;

fn p33(h: &[u8; 32]) -> Vec<u8> {
    [&[0x20u8][..], h].concat()
}

fn i9(v: i64) -> Vec<u8> {
    [&[0x08u8][..], &sm8(v)].concat()
}

fn no<T>(why: impl Into<String>) -> Result<T> {
    Err(Error::Invalid(why.into()))
}

/// What `w` sompi count less the haircut `h` (basis points): `w (10,000 - h) / 10,000`, split as the scripts split it.
pub fn haircut(w: i64, h: i64) -> i64 {
    let hc = BPS - h;
    (w / BPS) * hc + ((w % BPS) * hc) / BPS
}

/// A token leg (2.2), 144 bytes: the market named by the token, the position's committee, the scale, the cap in the
/// price limit's place, the amount, the direction (71 side A's margin, 72 side B's), the haircut in the entry's place, and
/// the vault's id.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TokenLeg {
    pub market: [u8; 32],
    pub committee: [u8; 32],
    pub scale: i64,
    pub cap: i64,
    pub amount: i64,
    /// The side whose margin it is: 1 (A) or 2 (B).
    pub side: i64,
    /// The haircut, in basis points.
    pub h: i64,
    pub vault: [u8; 32],
}

impl TokenLeg {
    pub fn dir(&self) -> i64 {
        70 + self.side
    }

    pub fn bytes(&self) -> Vec<u8> {
        [p33(&self.market), p33(&self.committee), i9(self.scale), i9(self.cap), i9(self.amount), i9(self.dir()), i9(self.h), p33(&self.vault)].concat()
    }

    /// A token leg read back from its 144 bytes (`None`: bytes that are no token leg's).
    pub fn read(b: &[u8]) -> Option<TokenLeg> {
        if b.len() != TOKEN_LEG_LEN || b[0] != 0x20 || b[33] != 0x20 || [66, 75, 84, 93, 102].iter().any(|i| b[*i] != 0x08) || b[111] != 0x20 {
            return None;
        }
        let int = |i: usize| int8(&b[i..i + 8]);
        let dir = int(94);
        if dir != DIR_A && dir != DIR_B {
            return None;
        }
        Some(TokenLeg { market: b[1..33].try_into().ok()?, committee: b[34..66].try_into().ok()?, scale: int(67), cap: int(76), amount: int(85), side: dir - 70, h: int(103), vault: b[112..144].try_into().ok()? })
    }

    /// The leg as a price answer reads it: its market, committee, scale and cap (as the price limit), its direction.
    pub fn as_xleg(&self) -> XLeg {
        XLeg { market: self.market, committee: self.committee, scale: self.scale, price_max: self.cap, size: self.amount, dir: self.dir(), entry: self.h }
    }

    /// What `x` units count at the price `p` (`KpfBiAnswerCloseToken.counts`): their worth at `p`, less the haircut.
    pub fn counts(&self, x: i64, p: i64) -> i64 {
        haircut(worth(x, p, self.scale), self.h)
    }

    /// The price the token counts at for a stated price `a`: held to the cap, and not below 0.
    pub fn p_star(&self, a: i64) -> i64 {
        a.min(self.cap).max(0)
    }

    /// TK: what the whole amount counts at the stated price `a`.
    pub fn tk_at(&self, a: i64) -> i64 {
        self.counts(self.amount, self.p_star(a))
    }

    /// What the whole amount counts at the cap: the most a lie of its price moves (S9).
    pub fn tk_cap(&self) -> i64 {
        self.counts(self.amount, self.cap)
    }

    /// The least units whose count at `p` is `need` or more, or every unit where none is (2.1, 3).
    pub fn units_for(&self, need: i64, p: i64) -> i64 {
        if need <= 0 {
            return 0;
        }
        if self.counts(self.amount, p) < need {
            return self.amount;
        }
        let (mut lo, mut hi) = (0i64, self.amount);
        while lo < hi {
            let mid = lo + (hi - lo) / 2;
            if self.counts(mid, p) >= need {
                hi = mid;
            } else {
                lo = mid + 1;
            }
        }
        lo
    }

    /// What `KpfBiDepositToken` asks of the leg on terms `t` (`None`: it takes it): a direction of a side, a scale of 1
    /// to 10^9, a cap of 1 sompi to a million KAS, an amount above nothing whose worth at the cap is computed within
    /// MARGIN_MAX, a haircut at least the liquidation rate and twice the tolerance and below the whole.
    pub fn refusal(&self, t: &XTerms) -> Option<&'static str> {
        if self.side != SIDE_A && self.side != SIDE_B {
            return Some("a token leg is side A's margin or side B's");
        }
        if self.scale <= 0 || self.scale > SCALE_MAX || self.cap <= 0 || self.cap > CAP_MAX || self.amount <= 0 {
            return Some("a token leg's scale is 1 to 10^9, its cap 1 sompi to a million KAS a unit, its amount above nothing");
        }
        let m = self.amount % self.scale;
        let w = (self.amount / self.scale).checked_mul(self.cap).and_then(|q| q.checked_add(m * (self.cap / self.scale))).and_then(|q| q.checked_add((m * (self.cap % self.scale)) / self.scale));
        if !w.is_some_and(|w| (0..=MARGIN_MAX).contains(&w)) {
            return Some("what the amount is worth at the cap passes MARGIN_MAX");
        }
        if self.h < t.liq_fee_bps + 2 * t.g_bps || self.h >= BPS {
            return Some("the haircut is at least the liquidation rate and twice the tolerance, and below 10,000 basis points");
        }
        None
    }
}

/// A vault of the live forms (2.4): an object under an id of its own, which owns the tokens of one token leg. It says
/// the registry's id (where its vault note is written), the token and the amount; tag 37.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VaultLive {
    pub rid: [u8; 32],
    pub token: TokenOf,
    pub amount: i64,
}

impl VaultLive {
    pub fn hash(&self) -> [u8; 32] {
        let t = &self.token;
        blake2b(&[i9(12), i9(VAULT_TAG), p33(&self.rid), p33(&t.id), p33(&t.tpl), i9(t.pre), i9(t.suf), p33(&t.ext), i9(self.amount)].concat())
    }
}

/// A vault note of the live forms (2.4): under the registry's id, holding `VAULT_VALUE`; `u` units of the leg's vault to
/// `to`, the rest to `owner`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VaultNoteLive {
    pub leg: TokenLeg,
    pub to: [u8; 32],
    pub u: i64,
    pub owner: [u8; 32],
}

impl VaultNoteLive {
    pub fn hash(&self) -> [u8; 32] {
        let lh = blake2b(&[&[0u8; 32][..], &self.leg.bytes()].concat());
        blake2b(&[i9(12), i9(VNOTE_TAG), p33(&lh), p33(&self.to), i9(self.u), p33(&self.owner)].concat())
    }
}

/// What the end of a token position pays (3.2): A's due and B's due in coins, the fee stated (the liquidation's) and
/// what of it is paid in coins, R (what the token side owes beyond its coins: its loss and the fee beyond them; nothing
/// where the other side closed at a token price of 0), TK at the stated price, the units `u` to the other side's key,
/// and what no entry pays of the pot (whoever applies has it).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TokenEnd {
    pub pay_a: i64,
    pub pay_b: i64,
    pub fee: i64,
    pub fee_coins: i64,
    pub r: i64,
    pub tk: i64,
    pub u: i64,
    pub to_applier: i64,
    /// On the 249 form (T2): the note of the side behind (its first entry, flag 0) and what it holds; its `pay_a` or
    /// `pay_b` is the due of the side in the position, the other nothing.
    pub note: Option<(EitherNote, i64)>,
}

/// What a withdrawal of a token position (kind 2, step T3.1) writes once applied: the token position again, its legs
/// entered at the rows' prices; or, where the token leg leaves, the plain position of its other legs and the vault note
/// that pays every unit back to the token side's key.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TakeAfter {
    Token(TokenPosition),
    Plain(Bilateral, VaultNoteLive),
}

impl TakeAfter {
    /// The state of the position written.
    pub fn hash(&self) -> [u8; 32] {
        match self {
            TakeAfter::Token(t) => t.hash(),
            TakeAfter::Plain(x, _) => x.hash(),
        }
    }
}

/// A position with a token leg (2.2): `x`, the position of its other legs as `Bilateral` has one (its `count` theirs,
/// without the token leg), the token leg, the last, and the reserve behind each side. Both none: a position of both
/// margins in it (183 bytes, T1). One: the 249 form (T2, 4), the token's side in the position and the other behind its
/// reserve (`x` then as `Either` has it, its count with the bits of the sides behind). The moving part counts one leg
/// more.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TokenPosition {
    pub x: Bilateral,
    pub tl: TokenLeg,
    /// The reserve behind side A and side B (`either::NONE`: in the position).
    pub sids: [[u8; 32]; 2],
}

/// No reserve behind either side: a token position of 183 bytes.
pub const NO_SIDS: [[u8; 32]; 2] = [NONE, NONE];

impl TokenPosition {
    /// A token position of `x` and `tl`: `x` a position of one to five legs and no holding fee, `tl` a leg of a side.
    pub fn of(x: Bilateral, tl: TokenLeg) -> Result<TokenPosition> {
        x.check()?;
        if x.legs.is_empty() || x.legs.len() > 5 || x.has_fee() || x.flagged() {
            return no("a token leg enters a position of one to five legs and no holding fee");
        }
        if let Some(why) = tl.refusal(&x.t) {
            return no(why);
        }
        Ok(TokenPosition { x, tl, sids: NO_SIDS })
    }

    /// A token position of 249 bytes (T2): `e` a position of one to five legs, one side behind its reserve and no holding
    /// fee, `tl` a leg of the side in the position (a reserve holds no token: 2.1, 4.3).
    pub fn of_behind(e: Either, tl: TokenLeg) -> Result<TokenPosition> {
        e.check()?;
        if e.x.legs.is_empty() || e.x.legs.len() > 5 || e.x.has_fee() || e.flagged() {
            return no("a token leg enters a position of one to five legs and no holding fee");
        }
        if e.nb() != 1 || e.behind(tl.side) {
            return no("a token leg on the 249 form is the margin of its side in the position, the other side behind its reserve: a reserve holds no token, and a position of both sides behind takes none (docs/DESIGN-TOKEN-LIVE.md 2.1, 4.3)");
        }
        if let Some(why) = tl.refusal(&e.x.t) {
            return no(why);
        }
        Ok(TokenPosition { x: e.x, tl, sids: [e.sid_a, e.sid_b] })
    }

    /// Whether it is of the 249 form: a side behind its reserve (T2).
    pub fn on_249(&self) -> bool {
        self.sids != NO_SIDS
    }

    /// Whether `side` is behind its reserve.
    pub fn behind(&self, side: i64) -> bool {
        (side == SIDE_A || side == SIDE_B) && self.sids[(side - 1) as usize] != NONE
    }

    /// The reserve behind `side` (`NONE`: in the position).
    pub fn sid_of(&self, side: i64) -> [u8; 32] {
        if side == SIDE_B {
            self.sids[1]
        } else {
            self.sids[0]
        }
    }

    /// The position of its other legs as `Either` has it (the 249 form): `x` and the reserves.
    pub fn either(&self) -> Either {
        Either { x: self.x.clone(), sid_a: self.sids[0], sid_b: self.sids[1] }
    }

    /// The count of legs the moving part says: the other legs, the token leg, and the mark.
    pub fn count(&self) -> i64 {
        self.x.count + 1
    }

    /// The 183 bytes: `x`'s with the count one more; on the 249 form, each side's reserve pushed after them.
    pub fn moving(&self) -> Vec<u8> {
        let m = Bilateral { count: self.count(), ..self.x.clone() }.moving();
        if self.on_249() {
            [m, p33(&self.sids[0]), p33(&self.sids[1])].concat()
        } else {
            m
        }
    }

    pub fn terms(&self) -> Vec<u8> {
        self.x.terms()
    }

    /// The root of the legs' chain, the token leg last.
    pub fn legs_root(&self) -> [u8; 32] {
        blake2b(&[&self.x.legs_root()[..], &self.tl.bytes()].concat())
    }

    /// The marked fixed part: `blake2b(push8(35) + terms + push(root))`.
    pub fn fixed_hash(&self) -> [u8; 32] {
        blake2b(&[i9(TOKEN_TAG), self.terms(), p33(&self.legs_root())].concat())
    }

    pub fn hash(&self) -> [u8; 32] {
        blake2b(&[p33(&self.fixed_hash()), self.moving()].concat())
    }

    /// What `KpfStmtVoid` is shown of this position: the push of its marked fixed part and its 183 bytes, whose hash is its
    /// state (216 bytes: the script reads it as any position of both margins); of the 249 form, 282 bytes (as any
    /// position of a side behind).
    pub fn shown(&self) -> Vec<u8> {
        [p33(&self.fixed_hash()), self.moving()].concat()
    }

    /// The position `KpfStmtVoid` writes again of the statement `st` on it (`self` as the statement binds it) that landed
    /// at `landed` outside its max delay (`Bilateral::voided`): late before its stater may state again, the other side's
    /// margin raised by a quarter of the rest of the stake; else as it is. The token leg stays.
    pub fn voided(&self, st: &Statement, landed: u64) -> TokenPosition {
        let mut x = self.x.clone();
        if self.on_249() {
            // (As `Either::voided`: the quarter into the margin of the side that did not state, where it is in the
            // position; burned where it is behind.)
            let shown = self.shown();
            if st.void_rule(landed, true) == crate::thin::VoidRule::LateBilateral && !st.void_burns(landed, &shown) {
                if let (Some((_, _, credit)), Some(at)) = (st.void_split_shown(landed, &shown), crate::thin::void_credit_at(&shown, &st.stater_key)) {
                    if at == crate::thin::SHOWN_A_MARGIN_AT {
                        x.a_margin += credit;
                    } else {
                        x.b_margin += credit;
                    }
                }
            }
            return self.with(x);
        }
        if st.void_rule(landed, true) == crate::thin::VoidRule::LateBilateral {
            if let Some((_, _, credit)) = st.void_split_shown(landed, &self.shown()) {
                if st.stater_key == self.x.a_key {
                    x.b_margin += credit;
                } else if st.stater_key == self.x.b_key {
                    x.a_margin += credit;
                }
            }
        }
        self.with(x)
    }

    /// What `KpfBiStateToken` is shown at `form`: the terms, the chain of the other legs and the token leg.
    pub fn form(&self) -> Vec<u8> {
        [self.terms(), self.x.legs_root().to_vec(), self.tl.bytes()].concat()
    }

    /// The pot: the two margins, and on the 249 form the least the position holds for its side behind.
    pub fn pot(&self) -> i64 {
        self.x.pot() + if self.on_249() { BEHIND_LEAST } else { 0 }
    }

    /// The token side's key, and the other side's.
    pub fn owner(&self) -> [u8; 32] {
        self.x.key_of(self.tl.side).expect("a side")
    }

    pub fn other(&self) -> [u8; 32] {
        self.x.key_of(3 - self.tl.side).expect("a side")
    }

    /// The bond of a statement on this position whose bond side is `who` (the stater's side by the rule: the side for a
    /// close, the other for a liquidation): `KpfBiState`'s, and a fifth of what the token counts at its cap (S9).
    /// On the 249 form, the bond with no ask of a reserve counted (`bond_of_end`'s least).
    pub fn bond_of(&self, who: i64) -> i64 {
        two_bond(self.x.a_margin, self.x.b_margin, self.x.counter_margin_of(who), self.x.bond_bps) + self.tl.tk_cap() / BOND_PART
    }

    /// The bond of an end on the 249 form (`KpfBiStateTokenBehind`): `KpfBiStateLegsBehind`'s, of `kind` on `side` by
    /// `stater_key`, its note of the side `ns` asking `asked` (counted where that reserve is not the stater's own, no
    /// further than `rh`, what it holds where the statement shows it: `Either::bond_of_end_shown`), and a fifth of what
    /// the token counts at its cap (S9). `i64::MAX` beyond what is counted.
    pub fn bond_of_end(&self, kind: i64, side: i64, ns: i64, asked: i64, stater_key: &[u8; 32], rh: Option<i64>) -> i64 {
        let b = self.either().bond_of_end_shown(kind, side, ns, asked, stater_key, rh);
        if b == i64::MAX {
            return b;
        }
        b.saturating_add(self.tl.tk_cap() / BOND_PART)
    }

    /// This position with `x` replaced (a time written).
    fn with(&self, x: Bilateral) -> TokenPosition {
        TokenPosition { x, ..self.clone() }
    }

    /// The position a statement of `kind` on `side` of `t0` by `stater_key` binds (`Bilateral::bound_by`). On the 249
    /// form as `KpfBiStateTokenBehind` writes it (`Either::bound_stated` with no exit note): the stater's time where it
    /// is the stating side's key, none for any other key (a stranger's close of a side behind a called reserve).
    pub fn bound_by(&self, kind: i64, side: i64, t0: i64, stater_key: &[u8; 32]) -> TokenPosition {
        if self.on_249() {
            return self.with(self.either().bound_stated(kind, side, t0, stater_key, false).x);
        }
        self.with(self.x.bound_by(kind, side, t0, stater_key))
    }

    /// The token row after `before`: the token's price `p`, the sums of the row before, and both chains with the token
    /// leg appended as it is (2.2): no entry moves.
    pub fn token_row(&self, before: &Row, p: i64) -> Row {
        let lb = self.tl.bytes();
        Row { a: p, gain: before.gain, wa: before.wa, wb: before.wb, ea: before.ea, eb: before.eb, tk: 0, g: blake2b(&[&before.g[..], &lb].concat()), h: blake2b(&[&before.h[..], &lb].concat()) }
    }

    /// The trace of an end at the prices `a` of the other legs (one a leg) and `p` of the token, at `t0`: the other
    /// legs' rows as `Bilateral` traces them, then the token row.
    pub fn trace_at(&self, a: &[i64], p: i64, t0: i64) -> Vec<Row> {
        let mut rows = self.x.trace_at(a, t0);
        let before = rows.last().copied().unwrap_or(Row::ZERO);
        rows.push(self.token_row(&before, p));
        rows
    }

    /// `KpfBiAnswerCloseToken`'s arithmetic of an end (kind 3, a liquidation on `side` by the other side's key; kind 4,
    /// a close of `side`): what each is paid and the units, or `None` where the rule does not let the position end so.
    /// `self` is the position as the statement binds it.
    pub fn ended(&self, kind: i64, side: i64, skip: i64, rows: &[Row], stater_key: &[u8; 32]) -> Option<TokenEnd> {
        let (e, ok) = self.core(kind, side, skip, rows, stater_key)?;
        ok.then_some(e)
    }

    /// What `KpfBiAnswerCloseToken` computes of an end, right or not: the end, and whether the rule lets the position end
    /// so (`None` only where the arithmetic passes 64 bits, which the script fails on too). Its `u` is the one the script
    /// asks to be shown whatever the verdict.
    pub fn core(&self, kind: i64, side: i64, skip: i64, rows: &[Row], stater_key: &[u8; 32]) -> Option<(TokenEnd, bool)> {
        if self.on_249() {
            return self.core_behind(kind, side, skip, rows, stater_key);
        }
        // (Review IR26-2: every number as the script computes it, by the engine's arithmetic (`None` where one passes 64
        // bits: the script fails whatever verdict it is given, and the end is answered at a row, `end_judged` and
        // `wrong_row`), never a panic on a number a stater wrote. The last row is read only where its chain is the root,
        // zeros otherwise, as the five ends of review IR25-1 read it.)
        use crate::bilateral::engine::{add, rate_down, rate_up, sub};
        let x = &self.x;
        let tl = &self.tl;
        let last = rows.last().copied().filter(|r| r.g == self.legs_root()).unwrap_or(Row::ZERO);
        let mut ok = !((side != SIDE_A && side != SIDE_B) || rows.len() < 2 || last.g != self.legs_root() || last.wa < 0 || last.wb < 0 || self.count() % MARK != rows.len() as i64 || skip != 0);
        let (mut worth_s, mut extra, mut worth_o, mut extra2) = (last.wa, last.ea, last.wb, last.eb);
        if side != SIDE_A {
            (worth_s, extra, worth_o, extra2) = (last.wb, last.eb, last.wa, last.ea);
        }
        let wk = worth_s.max(worth_o);
        let pot = add(x.a_margin, x.b_margin)?;
        let mut am = add(x.a_margin, last.gain)?;
        let (mut owed, mut lack) = (0, 0);
        if am > pot {
            owed = sub(am, pot)?;
            am = pot;
        }
        if am < 0 {
            lack = sub(0, am)?;
            am = 0;
        }
        let mut bm = sub(pot, am)?;
        let mine = if side == SIDE_A { am } else { bm };
        if side == SIDE_A {
            extra = sub(extra, owed)?;
            extra2 = sub(extra2, lack)?;
        } else {
            extra = sub(extra, lack)?;
            extra2 = sub(extra2, owed)?;
        }
        let (extra, extra2) = (extra.max(0), extra2.max(0));
        let a = last.a;
        let p = tl.p_star(a);
        let tk = tl.counts(tl.amount, p);
        let tlack = if tl.side == SIDE_A { lack } else { owed };
        let (mut sm, mut so) = (mine, sub(pot, mine)?);
        if side == tl.side {
            sm = sub(add(sm, tk)?, tlack)?;
        } else {
            so = sub(add(so, tk)?, tlack)?;
        }
        let rate_lo = sub(x.t.mmr_bps, x.t.g_bps)?.max(0);
        let lo = add(rate_up(worth_s, rate_lo)?, extra)?;
        let lo2 = add(rate_up(worth_o, rate_lo)?, extra2)?;
        let zero = if a == 0 && kind == KIND_POSITION_CLOSE {
            if *stater_key == self.owner() {
                1
            } else if *stater_key == self.other() {
                2
            } else {
                0
            }
        } else {
            0
        };
        let fee = match kind {
            KIND_POSITION_LIQUIDATE => {
                let other = if side == SIDE_A { x.b_key } else { x.a_key };
                if other != *stater_key || sm >= lo {
                    ok = false;
                }
                let has = if side == tl.side { add(mine, tk)? } else { mine };
                rate_down(wk, x.t.liq_fee_bps)?.min(has)
            }
            KIND_POSITION_CLOSE => {
                if sm < add(rate_up(worth_s, add(x.t.mmr_bps, x.t.g_bps)?)?, extra)? && so >= lo2 && !(zero == 1 && tlack > 0) {
                    ok = false;
                }
                0
            }
            _ => return None,
        };
        let fc = if side == SIDE_A { fee.min(am) } else { fee.min(bm) };
        if side == SIDE_A {
            am -= fc;
        } else {
            bm -= fc;
        }
        // (The script counts what is owed beyond the coins whatever the stater: `zero` 2 then asks none.)
        let need = sub(add(tlack, fee)?, fc)?;
        let r = if zero == 2 { 0 } else { need };
        let u = tl.units_for(r, p);
        if am < PAY_MIN {
            bm += am;
            am = 0;
        }
        if bm < PAY_MIN {
            am += bm;
            bm = 0;
        }
        let (pay_a, pay_b, fee_paid) = (if am >= PAY_MIN { am } else { 0 }, if bm >= PAY_MIN { bm } else { 0 }, if fc >= PAY_MIN { fc } else { 0 });
        Some((TokenEnd { pay_a, pay_b, fee, fee_coins: fc, r, tk, u, to_applier: pot - pay_a - pay_b - fee_paid, note: None }, ok))
    }

    /// `KpfBiAnswerCloseTokenBehind`'s arithmetic of an end on the 249 form (4.2), right or not: `p`, the token's side, is
    /// in the position and `q` behind its reserve. `p` is measured with its whole gain and TK; liquidated by `q`'s key
    /// below its maintenance less the tolerance, for the liquidation rate of the greater notional or what it has, its
    /// coins and TK, where less; it closes by its own key at any time, for that fee below its maintenance and the
    /// tolerance more. `q` closes whoever states it (its own key, or anyone's where its reserve is called), for nothing,
    /// and is never liquidated. Its note (`q`'s, flag 0) holds a least and what `p`'s coins pay (its loss as far as its
    /// margin goes and the fee's coins), asking `p`'s gain where it won; `p`'s due to its key where it is 0.1 KAS or more
    /// (else in the note); what `p` owes beyond its coins (its loss beyond its margin and the fee beyond its coins, R)
    /// paid in units at the same count to `q`'s key; a token price of 0 in a close by `q`'s key asks none (2.3).
    fn core_behind(&self, kind: i64, side: i64, skip: i64, rows: &[Row], stater_key: &[u8; 32]) -> Option<(TokenEnd, bool)> {
        // (As `core`, review IR26-2, joined to T2: every number as `KpfBiAnswerCloseTokenBehind` computes it, by the
        // engine's arithmetic, `None` where one passes 64 bits (the script fails whatever verdict it is given), never a
        // panic on what a stater wrote; the last row read only where its chain is the root, zeros otherwise, as the five
        // ends of review IR25-1 read it.)
        use crate::bilateral::engine::{add, rate_down, rate_up, sub};
        let x = &self.x;
        let tl = &self.tl;
        let last = rows.last().copied().filter(|r| r.g == self.legs_root()).unwrap_or(Row::ZERO);
        let mut ok = !(rows.len() < 2 || skip != 0 || last.g != self.legs_root() || self.count() % MARK != rows.len() as i64 || last.wa < 0 || last.wb < 0);
        let side = if side == SIDE_A || side == SIDE_B {
            side
        } else {
            ok = false;
            SIDE_B
        };
        let p = tl.side;
        let q = 3 - p;
        if self.behind(p) || !self.behind(q) {
            ok = false;
        }
        let g = last.gain;
        let gp = if p == SIDE_A { g } else { sub(0, g)? };
        let mp = x.margin_of(p);
        let avail = if gp < 0 { add(mp, gp)? } else { mp }.max(0);
        let a = last.a;
        let pr = tl.p_star(a);
        let tk = tl.counts(tl.amount, pr);
        let zero = if a == 0 && kind == KIND_POSITION_CLOSE {
            if *stater_key == self.other() {
                2
            } else if *stater_key == self.owner() {
                1
            } else {
                0
            }
        } else {
            0
        };
        let t = &x.t;
        let wk = last.wa.max(last.wb);
        let f0 = rate_down(wk, t.liq_fee_bps)?.min(add(avail, tk)?);
        let (ws, es) = last.asked(side);
        let mine = add(add(mp, gp)?, tk)?;
        let lo = add(rate_up(ws, sub(t.mmr_bps, t.g_bps)?.max(0))?, es)?;
        let line = add(rate_up(ws, add(t.mmr_bps, t.g_bps)?)?, es)?;
        let fee = match kind {
            KIND_POSITION_LIQUIDATE => {
                if x.key_of(3 - side) != Some(*stater_key) || side != p || mine >= lo {
                    ok = false;
                }
                f0
            }
            KIND_POSITION_CLOSE => {
                if side == p && mine < line {
                    if x.key_of(p) != Some(*stater_key) {
                        ok = false;
                    }
                    f0
                } else {
                    0
                }
            }
            _ => return None,
        };
        let fc = fee.min(avail);
        let mut c = add(if gp < 0 { sub(0, gp)? } else { 0 }.min(mp), fc)?;
        let mut due = sub(mp, c)?;
        if due < PAY_MIN {
            c = add(c, due)?;
            due = 0;
        }
        let asked = gp.max(0);
        let r = if zero == 2 { 0 } else { add(sub(sub(0, gp)?, mp)?.max(0), sub(fee, fc)?)? };
        let u = tl.units_for(r, pr);
        let note = EitherNote { sid: self.sid_of(q), root: x.legs_root(), side: q, payee: NONE, key: self.owner(), asked };
        let (pay_a, pay_b) = if p == SIDE_A { (due, 0) } else { (0, due) };
        Some((TokenEnd { pay_a, pay_b, fee, fee_coins: fc, r, tk, u, to_applier: 0, note: Some((note, add(BEHIND_LEAST, c)?)) }, ok))
    }

    /// The units `KpfBiAnswerCloseToken` is shown at `u` of a statement of `kind` saying `tk` by `stater_key`: the script's
    /// own, right or wrong (`core`).
    pub fn answer_u(&self, kind: i64, tk: &PosWithdraw, stater_key: &[u8; 32]) -> i64 {
        self.core(kind, tk.side, tk.skip, &tk.rows, stater_key).map(|(e, _)| e.u).unwrap_or(0)
    }

    /// The vault note an end of units `u` writes.
    pub fn vault_note(&self, u: i64) -> VaultNoteLive {
        VaultNoteLive { leg: self.tl, to: self.other(), u, owner: self.owner() }
    }

    /// The entries an end writes, in their order: A's due, B's due and the fee's coins to the stater (each 0.1 KAS or
    /// more), then the vault note (`None`: no payment comes first, and the end is not stated). On the 249 form: the note
    /// of the side behind (flag 0), the due of the side in the position where it is 0.1 KAS or more, the vault note.
    pub fn end_outs(&self, e: &TokenEnd, stater_key: &[u8; 32]) -> Option<Outs> {
        if self.on_249() {
            let (note, nv) = e.note?;
            let p = self.tl.side;
            let due = if p == SIDE_A { e.pay_a } else { e.pay_b };
            let mut v: Vec<(Out, bool)> = vec![(Out { key: false, to: note.hash(), value: nv }, false)];
            if due >= PAY_MIN {
                v.push((Out { key: true, to: self.owner(), value: due }, false));
            }
            v.push((Out { key: false, to: self.vault_note(e.u).hash(), value: VAULT_VALUE }, true));
            return Outs::with_notes(&v);
        }
        self.end_outs_exit(e, stater_key, None)
    }

    /// `end_outs` with an exit's fee `x` the last entry, to the stater.
    pub fn end_outs_exit(&self, e: &TokenEnd, stater_key: &[u8; 32], x: Option<i64>) -> Option<Outs> {
        let mut v: Vec<(Out, bool)> = vec![];
        if e.pay_a >= PAY_MIN {
            v.push((Out { key: true, to: self.x.a_key, value: e.pay_a }, false));
        }
        if e.pay_b >= PAY_MIN {
            v.push((Out { key: true, to: self.x.b_key, value: e.pay_b }, false));
        }
        if e.fee_coins >= PAY_MIN {
            v.push((Out { key: true, to: *stater_key, value: e.fee_coins }, false));
        }
        if v.is_empty() {
            return None;
        }
        v.push((Out { key: false, to: self.vault_note(e.u).hash(), value: VAULT_VALUE }, true));
        if let Some(x) = x {
            v.push((Out { key: true, to: *stater_key, value: x }, false));
        }
        Outs::with_notes(&v)
    }

    /// The end `e` of a close of `side` through its exit note whose fee is `fee`: the side's due less the fee, which
    /// stays a payment (`None`: it cannot pay it so).
    pub fn exit_end(&self, e: &TokenEnd, side: i64, fee: i64) -> Option<TokenEnd> {
        let due = if side == SIDE_A { e.pay_a } else { e.pay_b };
        if fee < PAY_MIN || due.checked_sub(fee)? < PAY_MIN {
            return None;
        }
        Some(if side == SIDE_A { TokenEnd { pay_a: due - fee, ..*e } } else { TokenEnd { pay_b: due - fee, ..*e } })
    }

    /// `KpfBiAnswerCloseToken`: whether the end of a liquidation or a close is right on this position as the statement
    /// binds it, its outputs `outs`, the position holding `held` when stated.
    pub fn end_right(&self, kind: i64, tk: &PosWithdraw, stater_key: &[u8; 32], outs: &Outs, held: i64) -> bool {
        // (A withdrawal, kind 2, is `KpfBiAnswerWithdrawToken`'s: its rule alone, its outputs the statement's to hold.)
        if kind == KIND_POSITION_WITHDRAW {
            return self.take_end_right(tk, stater_key, held);
        }
        if held < self.pot() + VAULT_VALUE || tk.cut() != 0 {
            return false;
        }
        let Some(e) = self.ended(kind, tk.side, tk.skip, &tk.rows, stater_key) else { return false };
        if tk.amount != e.fee {
            return false;
        }
        let Some(plain) = self.end_outs(&e, stater_key) else { return false };
        // (No exit of a token position on the 249 form: its outputs are the end's alone.)
        if self.on_249() {
            return plain == *outs;
        }
        let o = outs.list();
        if kind == KIND_POSITION_CLOSE && o.len() == plain.list().len() + 1 {
            let fee = o[o.len() - 1].value;
            return self.exit_end(&e, tk.side, fee).and_then(|w| self.end_outs_exit(&w, stater_key, Some(fee))).is_some_and(|w| w == *outs);
        }
        plain == *outs
    }

    /// The end's verdict of a statement of `kind` saying `tk` on this position as it binds it (review IR26-2, as
    /// `Bilateral::end_judged` of the 183 form): `None` where `KpfBiAnswerCloseToken` fails whatever verdict it is given
    /// (its arithmetic past 64 bits on the numbers of a last row that carries the root, `core`): no answer of point 0
    /// stands there, and the statement, wrong, is answered at a row (`wrong_row`).
    pub fn end_judged(&self, kind: i64, tk: &PosWithdraw, stater_key: &[u8; 32], outs: &Outs, held: i64) -> Option<bool> {
        // (A withdrawal, kind 2, step T3.1: `KpfBiAnswerWithdrawToken`'s rule alone, `take_end_judged`; `core` counts the
        // ends of kinds 3 and 4 only, and is no verdict of it.)
        if kind == KIND_POSITION_WITHDRAW {
            return self.take_end_judged(tk, stater_key, held);
        }
        self.core(kind, tk.side, tk.skip, &tk.rows, stater_key)?;
        Some(self.end_right(kind, tk, stater_key, outs, held))
    }

    /// The chains a statement's rows carry, counted from the seed (32 zero bytes): after each futures leg, then the root
    /// (the token leg's).
    pub fn chains(&self) -> Vec<[u8; 32]> {
        let mut chain = vec![[0u8; 32]];
        for i in 0..self.x.legs.len() {
            chain.push(blake2b(&[&chain[i][..], &self.x.leg_bytes_at(i)].concat()));
        }
        chain.push(self.legs_root());
        chain
    }

    /// The opening of a row's chain `g` among this position's (review IR26-3, as `bilateral_cmds::opening_bilateral`):
    /// the chain before it and its leg's bytes (a futures leg's 111, the token leg's 144), or the seed's (`Some(None)`:
    /// a row that carries the seed is wrong with no leg shown); `None` where none of the position's chains is `g`.
    pub fn opening(&self, g: &[u8; 32]) -> Option<Option<([u8; 32], usize)>> {
        if *g == [0; 32] {
            return Some(None);
        }
        let chain = self.chains();
        (1..chain.len()).find(|k| chain[*k] == *g).map(|k| Some((chain[k - 1], k)))
    }

    /// What row `i` (from 1) is shown of a leg the statement says leaves (16..24 names it), as `KpfStmtAnswerRow` reads it:
    /// a token position's end names none, and a row so named is held to what is said of its leg.
    fn left_at(tk: &PosWithdraw, i: usize) -> Option<(crate::reserve::Head, i64)> {
        (tk.skip == i as i64).then(|| tk.leave.unwrap_or((crate::reserve::Head::EMPTY, 0)))
    }

    /// The verdict of row `i` (from 1) of `tk` opened by its own chain (review IR26-3): a futures leg's by
    /// `KpfStmtAnswerRow`'s rule, the token leg's by `KpfBiAnswerPriceToken`'s (`token_row_right`), a row of the seed's
    /// wrong; `None` where no chain of the position opens it, or the script fails on it.
    pub fn row_by_chain(&self, tk: &PosWithdraw, i: usize) -> Option<bool> {
        let row = *tk.rows.get(i.checked_sub(1)?)?;
        let before = if i >= 2 { tk.rows[i - 2] } else { Row::ZERO };
        match self.opening(&row.g)? {
            None => Some(false),
            Some((_, k)) if k == self.x.legs.len() + 1 => Some(self.token_row_right(&before, &row)),
            Some((prev, k)) => crate::thin::row_judged_cut(KIND_POSITION_CLOSE, &prev, &self.x.legs[k - 1], &before, &row, Self::left_at(tk, i), tk.side, tk.cut_at(i - 1)),
        }
    }

    /// The first row of `tk`'s trace that is wrong (review IR26-2 and IR26-3, as `thin::Position::rows_wrong_point_priced`
    /// over this position's chains, the token leg the last): counted from the end, the last row that does not carry its
    /// own chain names the row after it, which the position's own chain opens (or itself where it carries the seed);
    /// then each row in order, a futures row by `KpfStmtAnswerRow`'s rule, the token row by `token_row_right`. `None`:
    /// every row is right, or the last row carries neither the root nor the seed (no row is one the position's chains
    /// open: the end is answered WRONG of such a trace, reading no number of it).
    pub fn wrong_row(&self, tk: &PosWithdraw) -> Option<i64> {
        let rows = &tk.rows;
        if rows.last().is_none_or(|r| r.g != self.legs_root() && r.g != [0; 32]) {
            return None;
        }
        if let Some(p) = self.chain_wrong(rows) {
            return Some(p);
        }
        let m = self.x.legs.len() + 1;
        for i in 0..m {
            let Some(row) = rows.get(i) else { return Some(2 * i as i64 + 1) };
            let before = if i == 0 { Row::ZERO } else { rows[i - 1] };
            let right = if i < self.x.legs.len() { crate::thin::row_judged_cut(KIND_POSITION_CLOSE, &before.g, &self.x.legs[i], &before, row, Self::left_at(tk, i + 1), tk.side, tk.cut_at(i)) == Some(true) } else { self.token_row_right(&before, row) };
            if !right {
                return Some(2 * i as i64 + 1);
            }
        }
        None
    }

    /// The chain check of `wrong_row` alone (`thin::Position::rows_wrong_point_priced`'s first stage): counted from the
    /// end, row k of n stands against the position's chain of its leg (the last row against the root); the last row that
    /// does not names the row after it, which the position's own chain opens and which is wrong by it (or itself, where
    /// it carries the seed or is the last). `None`: every row carries its chain, and each row is then judged in order.
    pub fn chain_wrong(&self, rows: &[Row]) -> Option<i64> {
        let chain = self.chains();
        let (n, m) = (rows.len(), chain.len() - 1);
        let own = |k: usize| -> Option<[u8; 32]> { (k + m >= n + 1).then(|| chain[k + m - n]) };
        let k = (1..=n).rev().find(|k| own(*k) != Some(rows[k - 1].g) || rows[k - 1].g == [0; 32])?;
        Some(if rows[k - 1].g == [0; 32] || k == n { 2 * k as i64 - 1 } else { 2 * k as i64 + 1 })
    }

    /// Why `KpfBiStateToken` refuses a statement (`None`: it takes it, the signature aside): kinds 3 and 4, the time of
    /// the grid and come, `said` of the form and cutting nothing, the stater's key (an exit's aside: `exit`), the entries
    /// payments and the vault note of `u` (at most the amount) at its place, summing to no more than `held`.
    #[allow(clippy::too_many_arguments)]
    pub fn state_refusal(&self, kind: i64, t0: i64, said: &[u8], outs: &Outs, stater_key: &[u8; 32], held: i64, u: i64, exit: bool) -> Option<&'static str> {
        let x = &self.x;
        if kind != KIND_POSITION_LIQUIDATE && kind != KIND_POSITION_CLOSE {
            return Some("KpfBiStateToken states a liquidation (3) or a close (4): a withdrawal (2) of a token position is KpfBiStateTokenWithdraw's (`take_refusal`)");
        }
        if !(0..LOCK_TIME_THRESHOLD).contains(&t0) || t0 % crate::thin::GRID != 0 {
            return Some("a time off the members' grid (a multiple of 100 DAA) or out of range");
        }
        if !(0..LATE_AGAIN).contains(&x.t.late_daa) {
            return Some("the max delay is out of range");
        }
        if said.len() < 116 || (said.len() - 116) % 112 != 0 || said.len() > crate::thin::SAID_MAX || said[24] != 0x20 || said[57] != 0x20 || said[90] != 0x08 || said[99] != 0x08 {
            return Some("what is said is not of the length and form of an end (a row a leg, six at the most: review IR26-5)");
        }
        let side = int8(&said[..8]);
        if side != SIDE_A && side != SIDE_B {
            return Some("the side said is not 1 or 2");
        }
        if int8(&said[108..116]) != 0 {
            return Some("an end of a token position cuts nothing: a token position is liquidated whole");
        }
        let st = stater_of(kind, side);
        if t0 < x.time_of(st).unwrap_or(i64::MAX) {
            return Some("the stater's time has not come");
        }
        if !exit && x.key_of(st) != Some(*stater_key) {
            return Some("the stater is not the stater's key (the side's own for a close, the other side's for a liquidation)");
        }
        if exit && kind != KIND_POSITION_CLOSE {
            return Some("an exit note is spent by a close of its side alone");
        }
        if exit && x.legs.len() != 1 {
            return Some("a ticket names one futures leg, and the close of a token position ends every leg: a ticket closes a token position of one futures leg alone (review A24B-2)");
        }
        let o = outs.list();
        let nv = o.len() as i64 - 1 - exit as i64;
        if o.len() < 2 || o.len() > 4 || nv < 1 {
            return Some("the outputs are two to four entries: payments, the vault note, and an exit's fee after it");
        }
        if !(0..=self.tl.amount).contains(&u) {
            return Some("the vault note pays the other side 0 units to the amount");
        }
        let mut sum: i128 = 0;
        for (i, e) in o.iter().enumerate() {
            if i as i64 == nv {
                if !outs.is_note(i) || e.to != self.vault_note(u).hash() || e.value != VAULT_VALUE {
                    return Some("the vault note is not the entry before an exit's fee (or the last), of the token leg, the two keys at their places and u, holding 1 KAS");
                }
            } else if outs.is_note(i) || !e.key {
                return Some("an entry other than the vault note is not a payment");
            }
            if e.value < PAY_MIN {
                return Some("an entry pays below 0.1 KAS");
            }
            sum += e.value as i128;
        }
        if sum > held as i128 {
            return Some("the entries sum to more than the position holds");
        }
        None
    }

    /// Why `KpfBiStateTokenBehind` refuses a statement on the 249 form (`None`: it takes it, the signature aside): kinds
    /// 3 and 4, the time of the grid and come, `said` of the form and cutting nothing; the token's side in the position
    /// and `ns` the other, behind, asking nothing or more; the stater the side's key (a liquidation of the side in the
    /// position by the other's), or anyone's close of the side behind showing its called reserve; a reserve shown the
    /// note's, of a bilateral registry (a side's own statement whose note asks another's reserve more than the position
    /// holds and more than its bond counts shows it, IR5-3); the entries the note rebuilt (flag 0), a payment to the side
    /// in the position, the vault note of `u` last, each 0.1 KAS or more, summing to no more than `held`.
    #[allow(clippy::too_many_arguments)]
    pub fn state_refusal_behind(&self, kind: i64, t0: i64, said: &[u8], outs: &Outs, ns: i64, asked: i64, stater_key: &[u8; 32], held: i64, u: i64, shown: Option<&Reserve>) -> Option<&'static str> {
        let x = &self.x;
        if kind != KIND_POSITION_LIQUIDATE && kind != KIND_POSITION_CLOSE {
            return Some("a statement on a token position is a liquidation (3) or a close (4): its marks and parts are not built (T3)");
        }
        if !(0..LOCK_TIME_THRESHOLD).contains(&t0) || t0 % crate::thin::GRID != 0 {
            return Some("a time off the members' grid (a multiple of 100 DAA) or out of range");
        }
        if !(0..LATE_AGAIN).contains(&x.t.late_daa) {
            return Some("the max delay is out of range");
        }
        if said.len() < 116 || (said.len() - 116) % 112 != 0 || said.len() > crate::thin::SAID_MAX || said[24] != 0x20 || said[57] != 0x20 || said[90] != 0x08 || said[99] != 0x08 {
            return Some("what is said is not of the length and form of an end (a row a leg, six at the most: review IR26-5, joined to T2)");
        }
        let side = int8(&said[..8]);
        if side != SIDE_A && side != SIDE_B {
            return Some("the side said is not 1 or 2");
        }
        if int8(&said[108..116]) != 0 {
            return Some("an end of a token position cuts nothing: a token position is liquidated whole");
        }
        let ts = self.tl.side;
        if ns != 3 - ts || self.behind(ts) || !self.behind(ns) || asked < 0 {
            return Some("the note is of the side behind, the token's side in the position, asking nothing or more");
        }
        if kind == KIND_POSITION_LIQUIDATE && side != ts {
            return Some("a side behind is never liquidated in the position");
        }
        let who2 = stater_of(kind, side);
        if t0 < x.time_of(who2).unwrap_or(i64::MAX) {
            return Some("the stater's time has not come");
        }
        let st = x.key_of(who2) != Some(*stater_key);
        if st && (kind != KIND_POSITION_CLOSE || side != ns || shown.is_none()) {
            return Some("a close is the side's own key, a liquidation the other side's; a stranger's close is of the side behind, its called reserve shown");
        }
        if let Some(r) = shown {
            if r.sid != self.sid_of(ns) || r.dispute_period != 0 || (st && r.called == 0) {
                return Some("the reserve shown is the side behind's, of a bilateral registry, and called where a stranger closes");
            }
        }
        let o = outs.list();
        if o.len() < 2 || o.len() > 3 {
            return Some("the outputs are the note, a payment to the side in the position where there is one, and the vault note");
        }
        let note = EitherNote { sid: self.sid_of(ns), root: x.legs_root(), side: ns, payee: NONE, key: self.owner(), asked };
        if o[0].key || outs.is_note(0) || o[0].to != note.hash() {
            return Some("the first entry is the note rebuilt from the position (flag 0), its root the chain of the other legs");
        }
        if o.len() == 3 && (!o[1].key || o[1].to != self.owner()) {
            return Some("the second entry pays the side in the position");
        }
        if !(0..=self.tl.amount).contains(&u) {
            return Some("the vault note pays the side behind 0 units to the amount");
        }
        let lv = o.len() - 1;
        if !outs.is_note(lv) || o[lv].to != self.vault_note(u).hash() || o[lv].value != VAULT_VALUE {
            return Some("the vault note is the last entry, of the token leg, the two keys at their places and u, holding 1 KAS");
        }
        if o.iter().any(|e| e.value < PAY_MIN) || o.iter().map(|e| e.value as i128).sum::<i128>() > held as i128 {
            return Some("the entries pay 0.1 KAS or more each and no more than the position holds");
        }
        // (IR5-3, as `KpfBiStateLegsBehind`: an ask of another's reserve that would raise the bond beyond what the
        // position holds shows that reserve.)
        if x.key_of(ns) != Some(*stater_key) {
            let base = x.a_margin.min(x.b_margin).max(x.counter_margin_of(who2));
            let ak = match shown {
                Some(r) => asked.min(r.held),
                None => asked,
            };
            if ak > base && shown.is_none() && !st && ak > held {
                return Some("a side's own statement whose note asks the other side's reserve more than the position holds shows that reserve (review IR5-3): give it");
            }
        }
        None
    }

    /// The statement of `kind` on `side` saying `tk`, of `t0`, by `stater_key`, with the outputs `outs` and the vault
    /// note's `u`: refused where `KpfBiStateToken` refuses it or its end would be answered wrong.
    #[allow(clippy::too_many_arguments)]
    pub fn statement(&self, kind: i64, tk: &PosWithdraw, outs: &Outs, t0: i64, held: i64, stater_key: [u8; 32], u: i64, exit: bool) -> Result<Statement> {
        if self.on_249() {
            if exit {
                return no("no exit of a token position on the 249 form (docs/DESIGN-TOKEN-LIVE.md, \"As built, T2\")");
            }
            return self.statement_behind(kind, tk, outs, t0, held, stater_key, u, None);
        }
        if let Some(why) = self.state_refusal(kind, t0, &tk.said(), outs, &stater_key, held, u, exit) {
            return no(format!("KpfBiStateToken refuses it: {why}"));
        }
        let b = self.bound_by(kind, tk.side, t0, &stater_key);
        if !b.end_right(kind, tk, &stater_key, outs, held) {
            return no("its end would be answered wrong at the prices it states");
        }
        Ok(Statement { position: b.hash(), dispute_period: self.x.dispute_period, max_delay: self.x.t.late_daa, kind, t0, arg: tk.arg(), outs: *outs, bond: self.bond_of(stater_of(kind, tk.side)), stater_key, held })
    }

    /// The statement on the 249 form of `kind` on `side` saying `tk`, of `t0`, by `stater_key`, its outputs `outs`, the
    /// vault note's `u` and the reserve `shown` (a stranger's close of the side behind: its called reserve; a side's own
    /// statement: the reserve its note asks, where given): refused where `KpfBiStateTokenBehind` refuses it or its end
    /// would be answered wrong. Its bond `bond_of_end`'s, the ask counted no further than the reserve shown holds.
    #[allow(clippy::too_many_arguments)]
    pub fn statement_behind(&self, kind: i64, tk: &PosWithdraw, outs: &Outs, t0: i64, held: i64, stater_key: [u8; 32], u: i64, shown: Option<&Reserve>) -> Result<Statement> {
        let first = outs.list().first().copied().ok_or_else(|| Error::Invalid("an end has entries".into()))?;
        let b = self.bound_by(kind, tk.side, t0, &stater_key);
        let e = b.ended(kind, tk.side, tk.skip, &tk.rows, &stater_key);
        let (ns, asked) = match e.and_then(|e| e.note) {
            Some((n, _)) if n.hash() == first.to => (n.side, n.asked),
            _ => (3 - self.tl.side, -1),
        };
        if let Some(why) = self.state_refusal_behind(kind, t0, &tk.said(), outs, ns, asked, &stater_key, held, u, shown) {
            return no(format!("KpfBiStateTokenBehind refuses it: {why}"));
        }
        if !b.end_right(kind, tk, &stater_key, outs, held) {
            return no("its end would be answered wrong at the prices it states");
        }
        let bond = self.bond_of_end(kind, tk.side, ns, asked, &stater_key, shown.map(|r| r.held));
        if bond == i64::MAX {
            return no("its bond is beyond what is counted: what the note asks is too large");
        }
        Ok(Statement { position: b.hash(), dispute_period: self.x.dispute_period, max_delay: self.x.t.late_daa, kind, t0, arg: tk.arg(), outs: *outs, bond, stater_key, held })
    }

    /// The note an end of the 249 form writes (its side and what it asks), of a statement saying `tk` by `stater_key`
    /// (`None`: no end the rule writes).
    pub fn note_of(&self, kind: i64, tk: &PosWithdraw, t0: i64, stater_key: &[u8; 32]) -> Option<EitherNote> {
        self.bound_by(kind, tk.side, t0, stater_key).ended(kind, tk.side, tk.skip, &tk.rows, stater_key).and_then(|e| e.note).map(|(n, _)| n)
    }

    /// An end on the 249 form of `kind` on `side` at the prices `a` of the other legs and `p` of the token, of `t0`, stated
    /// by `stater_key`, showing `shown` where given (`statement_behind`).
    #[allow(clippy::too_many_arguments)]
    pub fn end_by_shown(&self, kind: i64, side: i64, a: &[i64], p: i64, t0: i64, held: i64, stater_key: [u8; 32], shown: Option<&Reserve>) -> Result<(Statement, PosWithdraw, TokenEnd)> {
        if !self.on_249() {
            return no("a reserve is shown by a statement on the 249 form alone");
        }
        if a.len() != self.x.legs.len() {
            return no("a price for each of the other legs");
        }
        let rows = self.trace_at(a, p, t0);
        let b = self.bound_by(kind, side, t0, &stater_key);
        let e = b.ended(kind, side, 0, &rows, &stater_key).ok_or_else(|| {
            Error::Invalid(if kind == KIND_POSITION_LIQUIDATE { "a side behind is never liquidated, and the side in the position only below its maintenance less the tolerance, its whole gain and its token counted".into() } else { "no close: the stater is not the side's key, nor anyone's of the side behind a called reserve shown".into() })
        })?;
        let outs = b.end_outs(&e, &stater_key).ok_or_else(|| Error::Invalid("an end's entries".into()))?;
        let tk = PosWithdraw { side, amount: e.fee, rows, skip: 0, leave: None };
        let st = self.statement_behind(kind, &tk, &outs, t0, held, stater_key, e.u, shown)?;
        Ok((st, tk, e))
    }

    /// Whether a side's own end on the 249 form at the prices `a` and `p` of `t0` (the position holding `held`) shows the
    /// reserve behind (IR5-3): its note asks that reserve more than the position holds and more than the bond counts
    /// without it.
    pub fn end_shows(&self, kind: i64, side: i64, a: &[i64], p: i64, t0: i64, held: i64) -> bool {
        let Some(key) = self.x.key_of(stater_of(kind, side)) else { return false };
        if !self.on_249() || a.len() != self.x.legs.len() {
            return false;
        }
        let rows = self.trace_at(a, p, t0);
        let Some(e) = self.bound_by(kind, side, t0, &key).ended(kind, side, 0, &rows, &key) else { return false };
        let Some((n, _)) = e.note else { return false };
        let who2 = stater_of(kind, side);
        let base = self.x.a_margin.min(self.x.b_margin).max(self.x.counter_margin_of(who2));
        self.x.key_of(n.side) != Some(key) && n.asked > base && n.asked > held
    }

    /// The close on the 249 form of the side behind (`3 - tl.side`), whose reserve `r` is called, at the prices `a` and `p`
    /// of `t0`, stated by `stater_key`, not that side's key: anyone (4.3, "Under a call"), the reserve shown.
    #[allow(clippy::too_many_arguments)]
    pub fn closed_by_anyone(&self, a: &[i64], p: i64, t0: i64, held: i64, stater_key: [u8; 32], r: &Reserve) -> Result<(Statement, PosWithdraw, TokenEnd)> {
        self.end_by_shown(KIND_POSITION_CLOSE, 3 - self.tl.side, a, p, t0, held, stater_key, Some(r))
    }

    /// An end of `kind` on `side` at the prices `a` of the other legs and `p` of the token, of `t0`, stated by
    /// `stater_key` (its exit's fee `exit_fee` where it closes through the side's exit note; not on the 249 form).
    #[allow(clippy::too_many_arguments)]
    pub fn end_by(&self, kind: i64, side: i64, a: &[i64], p: i64, t0: i64, held: i64, stater_key: [u8; 32], exit_fee: Option<i64>) -> Result<(Statement, PosWithdraw, TokenEnd)> {
        if self.on_249() {
            if exit_fee.is_some() {
                return no("no exit of a token position on the 249 form (docs/DESIGN-TOKEN-LIVE.md, \"As built, T2\")");
            }
            return self.end_by_shown(kind, side, a, p, t0, held, stater_key, None);
        }
        if a.len() != self.x.legs.len() {
            return no("a price for each of the other legs");
        }
        let rows = self.trace_at(a, p, t0);
        let b = self.bound_by(kind, side, t0, &stater_key);
        let e = b.ended(kind, side, 0, &rows, &stater_key).ok_or_else(|| Error::Invalid(if kind == KIND_POSITION_LIQUIDATE { "the side is not below its maintenance at these prices, its token counted".into() } else { "the side does not stand at its maintenance at these prices, its token counted, nor the other side below its own: it is the other side's to liquidate".into() }))?;
        let (e, outs) = match exit_fee {
            None => (e, b.end_outs(&e, &stater_key).ok_or_else(|| Error::Invalid("no payment of 0.1 KAS comes first: add coins first".into()))?),
            Some(fee) => {
                let w = b.exit_end(&e, side, fee).ok_or_else(|| Error::Invalid("the side's due cannot pay the exit's fee".into()))?;
                (w, b.end_outs_exit(&w, &stater_key, Some(fee)).ok_or_else(|| Error::Invalid("no payment of 0.1 KAS comes first".into()))?)
            }
        };
        let tk = PosWithdraw { side, amount: e.fee, rows, skip: 0, leave: None };
        let st = self.statement(kind, &tk, &outs, t0, held, stater_key, e.u, exit_fee.is_some())?;
        Ok((st, tk, e))
    }

    /// A close (kind 4) of `side` by its own key.
    pub fn close(&self, side: i64, a: &[i64], p: i64, t0: i64, held: i64) -> Result<(Statement, PosWithdraw, TokenEnd)> {
        let key = self.x.key_of(side).ok_or_else(|| Error::Invalid("a close is of side a (1) or b (2)".into()))?;
        self.end_by(KIND_POSITION_CLOSE, side, a, p, t0, held, key, None)
    }

    /// A liquidation (kind 3) of `side` by the other side's key: whole (no step cuts a token position).
    pub fn liq(&self, side: i64, a: &[i64], p: i64, t0: i64, held: i64) -> Result<(Statement, PosWithdraw, TokenEnd)> {
        let key = self.x.key_of(3 - side).ok_or_else(|| Error::Invalid("a liquidation is of side a (1) or b (2)".into()))?;
        self.end_by(KIND_POSITION_LIQUIDATE, side, a, p, t0, held, key, None)
    }

    // ------------------------------------------------------------ a withdrawal (kind 2, step T3.1, "T3 design")

    /// The token row's place in a statement's trace: n, the count of rows (the other legs and the token leg).
    pub fn token_place(&self) -> i64 {
        self.x.legs.len() as i64 + 1
    }

    /// The trace of a withdrawal at the prices `a` of the other legs and `p` of the token, of `t0`, that cuts the futures
    /// leg `k` by `u` (0: none): the other legs' rows as `Bilateral::trace_cut_at` traces them, then the token row.
    pub fn trace_cut_at(&self, a: &[i64], p: i64, t0: i64, k: i64, u: i64) -> Vec<Row> {
        let mut rows = self.x.trace_cut_at(a, t0, k, u);
        let before = rows.last().copied().unwrap_or(Row::ZERO);
        rows.push(self.token_row(&before, p));
        rows
    }

    /// The units a statement's `said` cuts as written at 108..116, whatever leg it leaves out (`KpfBiStateTokenWithdraw`
    /// reads them so).
    fn said_cut(tk: &PosWithdraw) -> i64 {
        tk.leave.map(|(_, u)| u).unwrap_or(0)
    }

    /// The piece a withdrawal's cut is worth at its row's price: the cut leg is `said`'s 100..108 and its scale 91..99.
    fn said_piece(tk: &PosWithdraw) -> Option<i64> {
        let (h, u) = tk.leave?;
        let row = tk.rows.get((h.price_max as usize).wrapping_sub(1))?;
        (h.scale > 0).then(|| worth(u, row.a, h.scale))
    }

    /// The outputs `KpfBiStateTokenWithdraw` holds a withdrawal `tk` of `t0` on this position (as it is, before the
    /// statement binds it) holding `held` to, as its end computes them: the position after (flag 0), the stater's time
    /// written, its legs at the rows' prices (the last row's second chain), A's gain in A's margin, the amount out of the
    /// side's; of a part the counter margins and the other side's margin scaled, the rest of it, `f`, to its key; where the
    /// token leg leaves, the plain position (the row before's second chain, a leg less counted) holding the vault note's
    /// coins less, and that vault note last (every unit back). Then the amount to the stater where it is something, `f`
    /// where it is something. `None` where a margin falls below zero or the trace is not a row a leg.
    pub fn take_outs(&self, tk: &PosWithdraw, t0: i64, held: i64) -> Option<Outs> {
        let x = &self.x;
        let n = self.token_place() as usize;
        if tk.rows.len() != n || self.on_249() {
            return None;
        }
        let last = *tk.rows.last()?;
        let side = tk.side;
        let key = x.key_of(side)?;
        let out = tk.skip != 0;
        let mut nx = self.bound_by(KIND_POSITION_WITHDRAW, side, t0, &key).x;
        nx.a_margin = x.a_margin.checked_add(last.gain)?;
        nx.b_margin = x.b_margin.checked_sub(last.gain)?;
        if side == SIDE_A {
            nx.a_margin = nx.a_margin.checked_sub(tk.amount)?;
        } else {
            nx.b_margin = nx.b_margin.checked_sub(tk.amount)?;
        }
        if nx.a_margin < 0 || nx.b_margin < 0 {
            return None;
        }
        let other = 3 - side;
        let mut paid = 0;
        if tk.cut() != 0 {
            let w = Self::said_piece(tk)?;
            (nx.a_counter_margin, nx.b_counter_margin) = x.cut_asks(last.wa, w);
            paid = crate::bilateral::part_paid_within(nx.margin_of(other), last.wa, w, nx.a_margin + nx.b_margin - crate::reserve::NOTE_MIN);
            if other == SIDE_A {
                nx.a_margin -= paid;
            } else {
                nx.b_margin -= paid;
            }
        }
        let value = held.checked_sub(tk.amount)?.checked_sub(paid)?.checked_sub(if out { VAULT_VALUE } else { 0 })?;
        let h = if out {
            let before = tk.rows[n - 2];
            blake2b(&[p33(&blake2b(&[x.terms(), p33(&before.h)].concat())), nx.moving()].concat())
        } else {
            let t = TokenPosition { x: nx, ..self.clone() };
            blake2b(&[p33(&blake2b(&[i9(TOKEN_TAG), x.terms(), p33(&last.h)].concat())), t.moving()].concat())
        };
        let mut v: Vec<(Out, bool)> = vec![(Out { key: false, to: h, value }, false)];
        if tk.amount != 0 {
            v.push((Out { key: true, to: key, value: tk.amount }, false));
        }
        if paid != 0 {
            v.push((Out { key: true, to: x.key_of(other)?, value: paid }, false));
        }
        if out {
            v.push((Out { key: false, to: self.vault_note(0).hash(), value: VAULT_VALUE }, true));
        }
        Outs::with_notes(&v)
    }

    /// Why `KpfBiStateTokenWithdraw` refuses a withdrawal on this position (`None`: it takes it, the signature aside):
    /// kind 2, the time of the grid and come, `said` of the form with a row a leg (two at the least), the stater the
    /// side's key, the leg left out nothing or the token row's place (then the token side's, cutting nothing), the amount
    /// a payment or nothing (of a part or of the token leg leaving), a part of a futures leg below the token row at least
    /// the least, the position after holding a note's least, and `outs` exactly `take_outs`.
    pub fn take_refusal(&self, t0: i64, said: &[u8], outs: &Outs, stater_key: &[u8; 32], held: i64) -> Option<&'static str> {
        let x = &self.x;
        if self.on_249() {
            return Some("a withdrawal of a token position is of the form of both margins in the position: on the 249 form it is not built (docs/DESIGN-TOKEN-LIVE.md, \"T3 design\", T3.1)");
        }
        if !(0..LOCK_TIME_THRESHOLD).contains(&t0) || t0 % crate::thin::GRID != 0 {
            return Some("a time off the members' grid (a multiple of 100 DAA) or out of range");
        }
        if !(0..LATE_AGAIN).contains(&x.t.late_daa) {
            return Some("the max delay is out of range");
        }
        let n = self.token_place() as usize;
        if said.len() < 116 + 2 * 112 || (said.len() - 116) % 112 != 0 || said.len() > crate::thin::SAID_MAX || said[24] != 0x20 || said[57] != 0x20 || said[90] != 0x08 || said[99] != 0x08 {
            return Some("what is said is not of the length and form of a withdrawal: a row a leg, the token row last, six at the most (review IR26-5, joined to T3.1)");
        }
        let Some(tk) = PosWithdraw::read(said) else { return Some("what is said is no statement's") };
        let side = tk.side;
        if side != SIDE_A && side != SIDE_B {
            return Some("the side said is not 1 or 2");
        }
        if t0 < x.time_of(side).unwrap_or(i64::MAX) {
            return Some("the side's time has not come");
        }
        if x.key_of(side) != Some(*stater_key) {
            return Some("a withdrawal of a token position is stated by the side's own key (no ticket spends it)");
        }
        let u = Self::said_cut(&tk);
        if tk.skip != 0 && (tk.skip != n as i64 || side != self.tl.side || u != 0) {
            return Some("the leg left out is nothing or the token leg (the token row's place), which leaves by the token side's own withdrawal, cutting nothing");
        }
        if tk.amount == 0 {
            if u == 0 && tk.skip == 0 {
                return Some("a withdrawal takes out a payment: nothing only in a part or where the token leg leaves");
            }
        } else if tk.amount < PAY_MIN {
            return Some("a withdrawal below the least payment");
        }
        if tk.rows.len() != n {
            return Some("the trace is not a row a leg, the token row last");
        }
        if u != 0 {
            let k = tk.cut_k();
            if k < 1 || k >= n as i64 {
                return Some("a part cuts a futures leg: k is 1 to the row before the token row");
            }
            // (Review A24A-3, as IR24-1 of `KpfBiState`.)
            if !(1..=crate::state::SCALE_MAX).contains(&tk.cut_scale()) || u < 1 {
                return Some("a part says its leg's scale, 1 to 1,000,000,000, and cuts above nothing");
            }
            let Some(w) = Self::said_piece(&tk) else { return Some("a part says its leg's scale") };
            if let Some(why) = crate::bilateral::part_least_refusal_w(w, tk.rows.last().map(|r| r.wa).unwrap_or(0), x.t.g_bps) {
                return Some(why);
            }
        }
        let Some(want) = self.take_outs(&tk, t0, held) else { return Some("a margin falls below zero at the prices stated") };
        if want.list()[0].value < crate::reserve::NOTE_MIN {
            return Some("the position as it goes on holds less than a note's least");
        }
        if want != *outs {
            return Some("the outputs are not the position as it goes on, the amount, a part's `f` and the vault note where the token leaves, as its end holds them");
        }
        None
    }

    /// `KpfBiAnswerWithdrawToken`: whether the end of a withdrawal `tk` is right on this position as the statement binds
    /// it (the stater's time written), holding `held` when stated. The rule: the stater the side's key; a row a leg, the
    /// last row's chain the root; the position holding its pot and the vault note's coins; the leg left out nothing or the
    /// token row's (the token side's, cutting nothing); a part of a futures leg; the amount a payment or nothing (of a part,
    /// or the token leaving); no margin below zero; the side keeping its floor, no token counted, at most its due but where
    /// the token leaves; neither side left below its line, the token side's tokens counted where they stay. The outputs
    /// are the statement's to hold (`take_refusal`).
    pub fn take_end_right(&self, tk: &PosWithdraw, stater_key: &[u8; 32], held: i64) -> bool {
        self.take_end_judged(tk, stater_key, held) == Some(true)
    }

    /// `take_end_right` with its arithmetic as the script's, by the engine's (review IR26-2, joined to T3.1): `None` where a
    /// number passes 64 bits (a gain, a notional or an extra a stater wrote on a last row that carries the root, a piece of
    /// its cut), where `KpfBiAnswerWithdrawToken` fails whatever verdict it is given; never a panic. The last row is read
    /// only where its chain is the root, as the five ends of review IR25-1 read it.
    pub fn take_end_judged(&self, tk: &PosWithdraw, stater_key: &[u8; 32], held: i64) -> Option<bool> {
        use crate::bilateral::engine::{add, rate_up, sub};
        let x = &self.x;
        let n = self.count() % MARK;
        let Some(last) = tk.rows.last().copied().filter(|r| r.g == self.legs_root()) else { return Some(false) };
        if self.on_249() || tk.rows.len() as i64 != n || n < 2 || last.wa < 0 || last.wb < 0 || held < self.pot() + VAULT_VALUE {
            return Some(false);
        }
        let side = tk.side;
        if (side != SIDE_A && side != SIDE_B) || x.key_of(side) != Some(*stater_key) {
            return Some(false);
        }
        let u = Self::said_cut(tk);
        let out = tk.skip != 0;
        if out && (tk.skip != n || side != self.tl.side || u != 0) {
            return Some(false);
        }
        let w = if u != 0 {
            let k = tk.leave.map(|(h, _)| h.price_max).unwrap_or(0);
            if k < 1 || k >= n {
                return Some(false);
            }
            let (h, cu) = tk.leave?;
            let row = tk.rows.get((h.price_max as usize).wrapping_sub(1))?;
            if h.scale <= 0 {
                return Some(false);
            }
            crate::bilateral::engine::worth(cu, row.a, h.scale)?
        } else {
            0
        };
        let rate = add(x.t.mmr_bps, x.t.g_bps)?;
        let (ws, e) = last.asked(side);
        let floor = if w == 0 {
            add(rate_up(ws, rate)?, e)?.max(if side == SIDE_A { x.b_counter_margin } else { x.a_counter_margin })
        } else {
            let ca = crate::bilateral::cut_scaled_checked(x.a_counter_margin, last.wa, w)?;
            let cb = crate::bilateral::cut_scaled_checked(x.b_counter_margin, last.wa, w)?;
            add(rate_up(sub(ws, w)?, rate)?, e)?.max(if side == SIDE_A { cb } else { ca })
        };
        let (due, _) = x.line_at(side, &last);
        let floor = if out { floor } else { floor.min(due) };
        let (mut am, mut bm) = (add(x.a_margin, last.gain)?, sub(x.b_margin, last.gain)?);
        if side == SIDE_A {
            am = sub(am, tk.amount)?;
        } else {
            bm = sub(bm, tk.amount)?;
        }
        if (tk.amount < PAY_MIN && (tk.amount != 0 || (u == 0 && !out))) || am < 0 || bm < 0 || sub(due, tk.amount)? < floor {
            return Some(false);
        }
        let tkv = self.tl.tk_at(last.a);
        let other = 3 - side;
        let (od, oline) = x.line_at(other, &last);
        if oline == i64::MAX || add(od, if other == self.tl.side { tkv } else { 0 })? < oline {
            return if oline == i64::MAX { None } else { Some(false) };
        }
        let (sd, sline) = x.line_at(side, &last);
        if sline == i64::MAX {
            return None;
        }
        Some(add(sd, if side == self.tl.side && !out { tkv } else { 0 })? >= sline)
    }

    /// What a withdrawal `tk` of `t0` makes once applied, `self` the position as the statement binds it: the token position
    /// with its legs at the rows' prices (`Bilateral::took_cut_at` of the other legs' rows), or, where the token leg
    /// leaves, the plain position and the vault note that pays every unit back. `None` where a margin falls below zero.
    pub fn take_after(&self, tk: &PosWithdraw, t0: i64) -> Option<TakeAfter> {
        let n = self.token_place() as usize;
        if tk.rows.len() != n {
            return None;
        }
        let x = self.x.took_cut_at(tk.side, tk.amount, tk.cut_k(), tk.cut(), &tk.rows[..n - 1], t0)?;
        Some(if tk.skip != 0 { TakeAfter::Plain(x, self.vault_note(0)) } else { TakeAfter::Token(TokenPosition { x, ..self.clone() }) })
    }

    /// The most `side` takes out of this position at the prices `a` and `p` of `t0`, cutting leg `k` by `u` (0: none), or
    /// with its token leg leaving (`out`): its due less its floor on what stays, no token counted (uncapped where the
    /// token leaves); nothing where that is below nothing.
    #[allow(clippy::too_many_arguments)]
    pub fn take_max(&self, side: i64, a: &[i64], p: i64, t0: i64, k: i64, u: i64, out: bool) -> i64 {
        if a.len() != self.x.legs.len() || (u != 0 && self.x.cut_refusal(k, u).is_some()) {
            return 0;
        }
        let rows = self.trace_cut_at(a, p, t0, k, u);
        let Some(last) = rows.last() else { return 0 };
        let w = if u != 0 { self.x.cut_piece(k, u, rows[k as usize - 1].a) } else { 0 };
        let (due, _) = self.x.line_at(side, last);
        let floor = self.x.floor_cut(side, last, w);
        (due - if out { floor } else { floor.min(due) }).max(0)
    }

    /// The withdrawal (kind 2) that `side` takes `amount` out of this position holding `held`, at the prices `a` of the
    /// other legs and `p` of the token, of `t0`: every leg entered again at its price (a mark), cutting the futures leg
    /// `k` by `u` (0: none; a part), or with the token leg leaving (`out`: the token side's alone, cutting nothing).
    /// Refused where `KpfBiStateTokenWithdraw` refuses it or its end would be answered wrong.
    #[allow(clippy::too_many_arguments)]
    pub fn take(&self, side: i64, amount: i64, a: &[i64], p: i64, t0: i64, held: i64, k: i64, u: i64, out: bool) -> Result<(Statement, PosWithdraw)> {
        if self.on_249() {
            return no("a withdrawal of a token position on the 249 form is not built (docs/DESIGN-TOKEN-LIVE.md, \"T3 design\", T3.1: its mark is a twin of the apply of several legs')");
        }
        let key = self.x.key_of(side).ok_or_else(|| Error::Invalid("a withdrawal is by side a (1) or b (2)".into()))?;
        if a.len() != self.x.legs.len() {
            return no("a price for each of the other legs");
        }
        if out && (side != self.tl.side || u != 0) {
            return no("the token leg leaves by its own side's withdrawal, cutting nothing");
        }
        let mut sc = 0;
        if u != 0 {
            if let Some(why) = self.x.cut_refusal(k, u) {
                return no(why);
            }
            sc = self.x.legs[k as usize - 1].scale;
        }
        let rows = self.trace_cut_at(a, p, t0, k, u);
        let tk = if out { PosWithdraw { side, amount, rows, skip: self.token_place(), leave: None } } else { PosWithdraw::of_cut(side, amount, rows, k, sc, u) };
        let outs = self.take_outs(&tk, t0, held).ok_or_else(|| Error::Invalid("the withdrawal leaves a margin below zero at the prices it states".into()))?;
        if let Some(why) = self.take_refusal(t0, &tk.said(), &outs, &key, held) {
            return no(format!("KpfBiStateTokenWithdraw refuses it: {why}"));
        }
        let b = self.bound_by(KIND_POSITION_WITHDRAW, side, t0, &key);
        if !b.take_end_right(&tk, &key, held) {
            return no(if out {
                "its end would be answered wrong at the prices it states: where the token leg leaves the side keeps its whole floor in coins (the maintenance and the tolerance of its notional, or the counter margin asked of it), and the other side is not left below its line"
            } else {
                "its end would be answered wrong at the prices it states: the side keeps its floor in coins, no token counted, and neither side is left below its line (a side's tokens counted in its own standing)"
            });
        }
        Ok((Statement { position: b.hash(), dispute_period: self.x.dispute_period, max_delay: self.x.t.late_daa, kind: KIND_POSITION_WITHDRAW, t0, arg: tk.arg(), outs, bond: self.bond_of(side), stater_key: key, held }, tk))
    }

    // ------------------------------------------------------------ a hand-over (step T3.3, "T3 design")

    /// `side` of this token position handed to `to`, the leaver's key and the newcomer's signing (`landed` the position's
    /// input's landing, `f_landed` the input shown's, `held` what the position holds): the key at the side's place `to`,
    /// its time written as a hand-over writes it, the rest as it was; the side goes with its tokens (the vault note of the
    /// end pays the key at the side's place). On the form of both margins `KpfBiHandOver` takes it as any position of
    /// that form (2.5), either side; on the 249 form `KpfBiHandOverTokenBehind`, of the side in the position alone, the
    /// token's, to a newcomer in the position.
    pub fn handed(&self, side: i64, to: [u8; 32], landed: i64, f_landed: i64, held: i64) -> Result<TokenPosition> {
        let coins = held.checked_sub(VAULT_VALUE).ok_or_else(|| Error::Invalid("what the position holds overflows".into()))?;
        if coins < self.pot() {
            return no("the position holds less than its margins, a least for its side behind and its vault note's coins: it is handed to nobody");
        }
        if self.on_249() {
            if side != self.tl.side {
                return no("on the 249 form a token position's side in the position (the token's) is handed over, to a newcomer in the position: the side behind is not (its leaver closes, and a newcomer enters by a match)");
            }
            let h = self.either().handed(side, to, NONE, self.x.margin_of(side), 0, landed, f_landed, coins)?;
            return Ok(TokenPosition { x: h.position.x, ..self.clone() });
        }
        Ok(TokenPosition { x: self.x.passed(side, to, landed, f_landed, coins)?, ..self.clone() })
    }

    /// `KpfBiAnswerPriceToken`'s verdict of the token row's point 2n - 1 (`before` the row before, `row` the token row):
    /// right where its chain opens with the chain before and the token leg, the price is 0 to the cap, the sums are the
    /// row before's, and the second chain appends the leg as it is.
    pub fn token_row_right(&self, before: &Row, row: &Row) -> bool {
        let lb = self.tl.bytes();
        row.g == blake2b(&[&before.g[..], &lb].concat()) && row.a >= 0 && row.a <= self.tl.cap && (row.gain, row.wa, row.wb, row.ea, row.eb) == (before.gain, before.wa, before.wb, before.ea, before.eb) && row.h == blake2b(&[&before.h[..], &lb].concat())
    }

    /// Whether the token row's price `a` is right with no citation (2.3): 0, in a close, stated by either side's key.
    pub fn zero_free(&self, kind: i64, a: i64, stater_key: &[u8; 32]) -> bool {
        a == 0 && kind == KIND_POSITION_CLOSE && (*stater_key == self.x.a_key || *stater_key == self.x.b_key)
    }

    /// The verdict a note of band `[lo, hi]` proves of the token's price `a` (`thin::price_verdict` of the token leg,
    /// its cap the limit, a price of 0 allowed), judged for `stater_key`.
    pub fn token_price_verdict(&self, a: i64, lo: i64, hi: i64, g_bps: i64, spread_bps: i64, stater_key: &[u8; 32]) -> Option<bool> {
        let up = if *stater_key == self.x.a_key {
            Some(self.tl.side == SIDE_A)
        } else if *stater_key == self.x.b_key {
            Some(self.tl.side == SIDE_B)
        } else {
            None
        };
        let pm = self.tl.cap;
        let within = |x: i64, c: i64| -> bool {
            let (x, c) = (x.min(pm), c.min(pm));
            let (mut lower, mut upper) = (c * (BPS - g_bps) / BPS, (x * (BPS + g_bps) + BPS - 1) / BPS);
            if up != Some(false) {
                upper = x * (BPS + spread_bps) / BPS;
            }
            if up != Some(true) {
                lower = (c * (BPS - spread_bps) + BPS - 1) / BPS;
            }
            a >= 0 && a >= lower && a <= upper.min(pm)
        };
        if within(lo, hi) {
            Some(true)
        } else if !within(hi, lo) {
            Some(false)
        } else {
            None
        }
    }

    /// A token position read back from its terms (90 bytes), its other legs, its token leg and its 183 bytes (the count
    /// one more than the other legs'), or its 249 (T2).
    pub fn from_parts(terms: &[u8], legs: Vec<XLeg>, tl: TokenLeg, moving: &[u8]) -> Result<TokenPosition> {
        if moving.len() != 183 && moving.len() != crate::either::EITHER_MOVING_LEN {
            return Err(Error::Decode("not a token position: its moving part is 183 or 249 bytes".into()));
        }
        let count = int8(&moving[157..165]);
        let mut m = moving.to_vec();
        m[157..165].copy_from_slice(&sm8(count - 1));
        let t = if moving.len() == 183 {
            TokenPosition::of(Bilateral::from_parts(terms, legs, &m)?, tl)?
        } else {
            // (A position of 249 bytes is read as `Either` reads its file: the terms, the legs and the moving part.)
            let lb: Vec<u8> = legs.iter().flat_map(crate::thin::leg_bytes).collect();
            TokenPosition::of_behind(Either::from_file_bytes(&[terms, &lb[..], &m[..]].concat())?, tl)?
        };
        if t.moving() != moving {
            return Err(Error::Decode("not a token position: its bytes".into()));
        }
        Ok(t)
    }
}

/// The deposit of `KpfBiDepositToken` (3.1): the token leg `tl` enters `x` as `tl.side`'s margin, the vault born, the
/// position cooldown written as `KpfBiDeposit` writes it (`landed` the position's input's landing, `f_landed` the input
/// shown's, at or after the position cooldown).
pub fn deposited(x: &Bilateral, tl: TokenLeg, landed: i64, f_landed: i64) -> Result<TokenPosition> {
    if f_landed < x.cooldown {
        return no(format!("the position cooldown is DAA {}: show an input that landed at or after it", x.cooldown));
    }
    let mut next = x.clone();
    next.cooldown = x.cooldown.max(landed.checked_add(x.t.late_daa).ok_or_else(|| Error::Invalid("the time overflows".into()))?);
    TokenPosition::of(next, tl)
}

/// The deposit of `KpfBiDepositTokenBehind` (4.1): the token leg `tl` enters the position `e` of 249 bytes as the margin
/// of its side in the position, the other behind its reserve, the vault born, the position cooldown written as
/// `KpfBiDepositBehind` writes it (`landed` the position's input's landing, `f_landed` the input shown's, at or after the
/// position cooldown). No reserve is spent.
pub fn deposited_behind(e: &Either, tl: TokenLeg, landed: i64, f_landed: i64) -> Result<TokenPosition> {
    if f_landed < e.x.cooldown {
        return no(format!("the position cooldown is DAA {}: show an input that landed at or after it", e.x.cooldown));
    }
    let mut next = e.clone();
    next.x.cooldown = e.x.cooldown.max(landed.checked_add(e.x.t.late_daa).ok_or_else(|| Error::Invalid("the time overflows".into()))?);
    TokenPosition::of_behind(next, tl)
}

/// The token leg of a deposit: `amount` of `token` as `side`'s margin, of the position's committee `committee`, at the
/// scale `scale`, the cap `cap` and the haircut `h`, its vault `vault`.
#[allow(clippy::too_many_arguments)]
pub fn token_leg(token: &TokenOf, committee: [u8; 32], side: i64, amount: i64, scale: i64, cap: i64, h: i64, vault: [u8; 32]) -> TokenLeg {
    TokenLeg { market: token.market(), committee, scale, cap, amount, side, h, vault }
}

// ---------------------------------------------------------------- the objects, as a tool keeps them

/// An object of token collateral, as a file holds its state (the chain holds its hash): a token position, an end
/// stated on one (the position as it binds it, the statement, its words and the vault note's units), such an end
/// disputed at a point, a vault, and a vault note.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TokenObj {
    Position(TokenPosition),
    Statement { on: TokenPosition, st: Statement, said: Vec<u8>, u: i64 },
    Pointed { on: TokenPosition, q: crate::thin::Pointed, said: Vec<u8>, u: i64 },
    Vault(VaultLive),
    Note(VaultNoteLive),
    /// An end that stands again, frozen by `KpfStmtHold` (docs/DESIGN-STAKE-CAP.md 5.2; decision 265): the token statement
    /// object it holds, the key F goes back to at a void, and F.
    Frozen { of: Box<TokenObj>, back: [u8; 32], f: i64 },
}

/// A token position's bytes in a file: its 90 bytes of terms, the count of its other legs (its high bit set on the 249
/// form), 111 bytes each, the token leg's 144 and the 183 bytes (249 on the 249 form).
fn token_position_bytes(t: &TokenPosition) -> Vec<u8> {
    [t.terms(), vec![t.x.legs.len() as u8 | if t.on_249() { 0x80 } else { 0 }], (0..t.x.legs.len()).flat_map(|i| t.x.leg_bytes_at(i)).collect(), t.tl.bytes(), t.moving()].concat()
}

fn token_position_read(b: &[u8]) -> Result<(TokenPosition, usize)> {
    let bad = |why: &str| Error::Decode(format!("not the state of a token object: {why}"));
    let kb = *b.get(90).ok_or_else(|| bad("a position's length"))?;
    let k = (kb & 0x7f) as usize;
    let len = if kb & 0x80 != 0 { crate::either::EITHER_MOVING_LEN } else { 183 };
    let mut at = 91;
    let mut legs = vec![];
    for _ in 0..k {
        legs.push(b.get(at..at + 111).and_then(crate::thin::leg_read).ok_or_else(|| bad("a leg"))?);
        at += 111;
    }
    let tl = b.get(at..at + TOKEN_LEG_LEN).and_then(TokenLeg::read).ok_or_else(|| bad("the token leg"))?;
    at += TOKEN_LEG_LEN;
    let moving = b.get(at..at + len).ok_or_else(|| bad("a position's length"))?;
    Ok((TokenPosition::from_parts(&b[..90], legs, tl, moving)?, at + len))
}

impl TokenObj {
    pub fn hash(&self) -> [u8; 32] {
        match self {
            TokenObj::Position(t) => t.hash(),
            TokenObj::Statement { st, .. } => st.hash(),
            TokenObj::Pointed { q, .. } => q.hash(),
            TokenObj::Vault(v) => v.hash(),
            TokenObj::Note(n) => n.hash(),
            TokenObj::Frozen { .. } => self.frozen().map(|f| f.hash()).unwrap_or([0; 32]),
        }
    }

    pub fn kind(&self) -> &'static str {
        match self {
            TokenObj::Position(_) => "token position",
            TokenObj::Statement { .. } => "token statement",
            TokenObj::Pointed { .. } => "disputed token statement",
            TokenObj::Vault(_) => "vault",
            TokenObj::Note(_) => "vault note",
            TokenObj::Frozen { .. } => "frozen token statement",
        }
    }

    /// The statement a statement object holds.
    pub fn stated(&self) -> Option<&Statement> {
        match self {
            TokenObj::Statement { st, .. } => Some(st),
            _ => None,
        }
    }

    /// A frozen statement's hold (`hold::Frozen`), of the statement its object holds.
    pub fn frozen(&self) -> Option<crate::hold::Frozen> {
        match self {
            TokenObj::Frozen { of, back, f } => of.stated().map(|st| crate::hold::Frozen { st: *st, back: *back, f: *f }),
            _ => None,
        }
    }

    /// Kind 1 a token position; 2 an end stated on one (the position, the statement, u, the words); 3 the same disputed
    /// at a point (the disputer's key and the point before u); 4 a vault (the registry's id, the token's id, template
    /// hash, lengths and extension, the amount); 5 a vault note (the leg, the two keys, u).
    pub fn encode(&self) -> Vec<u8> {
        match self {
            TokenObj::Position(t) => [vec![1], token_position_bytes(t)].concat(),
            TokenObj::Statement { on, st, said, u } => [vec![2], token_position_bytes(on), crate::bilateral::stated_bytes(st), sm8(*u).to_vec(), said.clone()].concat(),
            TokenObj::Pointed { on, q, said, u } => [vec![3], token_position_bytes(on), crate::bilateral::stated_bytes(&q.st), q.disputer.to_vec(), sm8(q.point).to_vec(), sm8(*u).to_vec(), said.clone()].concat(),
            TokenObj::Vault(v) => [vec![4], v.rid.to_vec(), v.token.id.to_vec(), v.token.tpl.to_vec(), sm8(v.token.pre).to_vec(), sm8(v.token.suf).to_vec(), v.token.ext.to_vec(), sm8(v.amount).to_vec()].concat(),
            TokenObj::Note(n) => [vec![5], n.leg.bytes(), n.to.to_vec(), sm8(n.u).to_vec(), n.owner.to_vec()].concat(),
            TokenObj::Frozen { of, back, f } => [vec![crate::hold::HOLD_TAG as u8], back.to_vec(), sm8(*f).to_vec(), of.encode()].concat(),
        }
    }

    pub fn decode(b: &[u8]) -> Result<TokenObj> {
        let bad = |why: &str| Error::Decode(format!("not the state of a token object: {why}"));
        let (kind, rest) = b.split_first().ok_or_else(|| bad("empty"))?;
        let h32 = |b: &[u8]| -> [u8; 32] { b.try_into().expect("32") };
        match kind {
            1 => {
                let (t, end) = token_position_read(rest)?;
                if end != rest.len() {
                    return Err(bad("a position's length"));
                }
                Ok(TokenObj::Position(t))
            }
            2 | 3 => {
                let (on, at) = token_position_read(rest)?;
                let (st, n) = crate::bilateral::stated_read(&rest[at..]).ok_or_else(|| bad("a statement"))?;
                let mut at = at + n;
                let q = if *kind == 3 {
                    let b = rest.get(at..at + 40).ok_or_else(|| bad("a disputed point"))?;
                    at += 40;
                    Some(crate::thin::Pointed { st, disputer: h32(&b[..32]), point: int8(&b[32..40]) })
                } else {
                    None
                };
                let u = int8(rest.get(at..at + 8).ok_or_else(|| bad("the units"))?);
                let said = rest[at + 8..].to_vec();
                if st.position != on.hash() || st.arg != blake2b(&said) || PosWithdraw::read(&said).is_none() {
                    return Err(bad("the statement is not of the position and the words its file gives"));
                }
                Ok(match q {
                    Some(q) => TokenObj::Pointed { on, q, said, u },
                    None => TokenObj::Statement { on, st, said, u },
                })
            }
            4 if rest.len() == 32 * 3 + 8 + 8 + 32 + 8 => Ok(TokenObj::Vault(VaultLive { rid: h32(&rest[..32]), token: TokenOf { id: h32(&rest[32..64]), tpl: h32(&rest[64..96]), pre: int8(&rest[96..104]), suf: int8(&rest[104..112]), ext: h32(&rest[112..144]) }, amount: int8(&rest[144..152]) })),
            // (Kind 41, the hold's tag: a frozen end, the key F goes back to and F before the statement object.)
            k if *k == crate::hold::HOLD_TAG as u8 => {
                let b = rest.get(..40).ok_or_else(|| bad("a frozen statement's key and F"))?;
                let of = TokenObj::decode(&rest[40..])?;
                if of.stated().is_none_or(|st| !st.stands_again()) {
                    return Err(bad("a frozen statement holds a statement that stands again"));
                }
                Ok(TokenObj::Frozen { of: Box::new(of), back: h32(&b[..32]), f: int8(&b[32..40]) })
            }
            5 if rest.len() == TOKEN_LEG_LEN + 32 + 8 + 32 => {
                let leg = TokenLeg::read(&rest[..TOKEN_LEG_LEN]).ok_or_else(|| bad("the token leg"))?;
                let at = TOKEN_LEG_LEN;
                Ok(TokenObj::Note(VaultNoteLive { leg, to: h32(&rest[at..at + 32]), u: int8(&rest[at + 32..at + 40]), owner: h32(&rest[at + 40..at + 72]) }))
            }
            _ => Err(bad("unknown kind")),
        }
    }
}
