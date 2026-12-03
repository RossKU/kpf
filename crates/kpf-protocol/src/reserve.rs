//! The reserve (docs/ARCHITECTURE-CLEARING.md 6a): a clearing party's reserve, the notes written to it by what happens
//! in the positions it backs, and what applying a note does. The model of `KpfResOpen`, `KpfResApplyLeft`,
//! `KpfResApplyLeftMany`, `KpfResVoidLeft` and `KpfBackedCloseEmpty`, with the scripts' integer arithmetic.
//!
//! - A [`Reserve`] has a position's form with a moving part of 171 bytes: its owner's key as A, no second key, what it
//!   holds as A's margin, and its own id at the end. Its fixed part is the hash of its terms and of its ledger (four
//!   rows, each named by its key: docs 17.8d).
//! - A reserve-backed position is a [`Position`] with `reserve` set: the same 171 bytes, the id being the reserve's.
//! - A note to a reserve is an object of its own ([`Left`], [`Rest`]; the old form's notes: a leg opened or closed, a
//!   deposit, or what a user is still owed.

use crate::ledger::Key;
use crate::committee::blake2b;
use crate::cross::{XLeg, XTerms};
use crate::error::{Error, Result};
use crate::state::{sm8, LONG};
use crate::state::BPS;
use crate::thin::{Position, Out, Outs, Statement, KIND_RESERVE_WITHDRAW};

/// The rows of a reserve that the scripts take, until the ledger is a tree (docs 17.8d, stage 2): the first four places.
pub const RESERVE_ROWS: usize = 4;
/// The places a row can stand at in a reserve's ledger: the leaves of the tree but the head's.
pub const PLACES: usize = 63;

/// One of something a place: a row, a price, a row's head. Made of four (the first four places), it has nothing at
/// the others.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Places<T>(pub [T; PLACES]);

impl<T: Copy + Default> Default for Places<T> {
    fn default() -> Self {
        Places([T::default(); PLACES])
    }
}

impl<T: Copy + Default> From<[T; RESERVE_ROWS]> for Places<T> {
    fn from(a: [T; RESERVE_ROWS]) -> Self {
        let mut p = Places::default();
        p.0[..RESERVE_ROWS].copy_from_slice(&a);
        p
    }
}

impl<T: Copy + Default> From<&[T; RESERVE_ROWS]> for Places<T> {
    fn from(a: &[T; RESERVE_ROWS]) -> Self {
        (*a).into()
    }
}

impl<T: Copy> From<&Places<T>> for Places<T> {
    fn from(a: &Places<T>) -> Self {
        *a
    }
}

impl<T> std::ops::Deref for Places<T> {
    type Target = [T; PLACES];
    fn deref(&self) -> &[T; PLACES] {
        &self.0
    }
}

impl<T> std::ops::DerefMut for Places<T> {
    fn deref_mut(&mut self) -> &mut [T; PLACES] {
        &mut self.0
    }
}

impl<'a, T> IntoIterator for &'a Places<T> {
    type Item = &'a T;
    type IntoIter = std::slice::Iter<'a, T>;
    fn into_iter(self) -> Self::IntoIter {
        self.0.iter()
    }
}

impl<T: Copy + Default + PartialEq> PartialEq<[T; RESERVE_ROWS]> for Places<T> {
    fn eq(&self, o: &[T; RESERVE_ROWS]) -> bool {
        *self == Places::from(*o)
    }
}

impl<T: Copy> Places<T> {
    pub fn map<U>(self, f: impl FnMut(T) -> U) -> Places<U> {
        Places(self.0.map(f))
    }
}
/// The least a note holds (`NOTE_MIN` of the scripts).
pub const NOTE_MIN: i64 = 20_000_000;
/// What a reserve's output holds beside what the reserve holds for its users (`RESERVE_CARRIER` of `KpfResOpen`): a
/// reserve that paid everything out is still an output a block takes.
pub const RESERVE_CARRIER: i64 = 100_000_000;

fn p33(h: &[u8; 32]) -> Vec<u8> {
    [&[0x20][..], h].concat()
}

fn i9(v: i64) -> Vec<u8> {
    [&[0x08][..], &sm8(v)].concat()
}

/// A market as an uncovered position's take names the row a leg leaves (`thin::PosWithdraw`): 84 bytes, the hash of a
/// kind and of the market's name, the committee, the scale and the price's limit. (A reserve's row is named by its
/// key, plain: `RowHead`.)
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Head {
    pub market: [u8; 32],
    pub committee: [u8; 32],
    pub scale: i64,
    pub price_max: i64,
}

impl Head {
    /// No market: an empty row's, and a deposit's or an owed note's.
    pub const EMPTY: Head = Head { market: [0; 32], committee: [0; 32], scale: 0, price_max: 0 };

    /// The row a leg is counted in, in a reserve: named by the hash of its kind and of its market's name. A market's
    /// futures legs have one row and its options another (options are not set against futures legs, and no leg of
    /// the one kind is counted in the row of the other, whatever its market is called).
    pub fn of(l: &XLeg) -> Head {
        let market = if crate::thin::option_of(l).is_some() { option_market(&l.market) } else { futures_market(&l.market) };
        Head { market, committee: l.committee, scale: l.scale, price_max: l.price_max }
    }

    pub fn bytes(&self) -> Vec<u8> {
        [p33(&self.market), p33(&self.committee), i9(self.scale), i9(self.price_max)].concat()
    }

    /// The row of the same market: its name, its scale and its price's limit. (A reserve-backed position's leg does not
    /// say its committee: every row of a reserve is of the reserve's one. Docs 17.2.)
    pub fn same_row(&self, o: &Head) -> bool {
        (self.market, self.scale, self.price_max) == (o.market, o.scale, o.price_max)
    }
}

/// A reserve's id: the hash of its opening (`seed`, the hash of its anchor's outpoint), of the one committee whose
/// prices the positions under it are counted at, and of the terms and periods (max delay, dispute period, bond rate)
/// those positions have, which are the reserve's own. A leg opens in a position under the reserve only where the leg's
/// committee and the position's terms and periods give this id.
pub fn reserve_sid(seed: &[u8; 32], committee: &[u8; 32], terms: &[u8], periods: &[u8]) -> [u8; 32] {
    blake2b(&[&seed[..], committee, terms, periods].concat())
}

/// The name the options of a market are counted under in a reserve: `blake2b(push8(13) + push(market))`.
pub fn option_market(market: &[u8; 32]) -> [u8; 32] {
    blake2b(&[i9(crate::thin::OPTION_TAG), p33(market)].concat())
}

/// The name the futures legs of a market are counted under in a reserve: `blake2b(push8(14) + push(market))`.
pub fn futures_market(market: &[u8; 32]) -> [u8; 32] {
    blake2b(&[i9(crate::thin::FUTURES_TAG), p33(market)].concat())
}

/// What a leg says of the row it is counted in (docs 17.6, 17.8d), 78 bytes: the row's key, plain (the market, and
/// an expiry, a kind and a strike: three of nothing for a market's futures row), its market's scale and its price's
/// limit. No committee: every row of a reserve is of the reserve's one, which its id is opened by.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RowHead {
    pub key: Key,
    pub scale: i64,
    pub price_max: i64,
}

impl Default for RowHead {
    fn default() -> Self {
        RowHead::EMPTY
    }
}

impl Default for ReserveRow {
    fn default() -> Self {
        ReserveRow::EMPTY
    }
}

impl RowHead {
    /// No market: an empty row's.
    pub const EMPTY: RowHead = RowHead { key: Key::HEAD, scale: 0, price_max: 0 };

    /// The futures row of a leg's market.
    pub fn of(l: &XLeg) -> RowHead {
        RowHead { key: Key::futures(l.market), scale: l.scale, price_max: l.price_max }
    }

    pub fn bytes(&self) -> Vec<u8> {
        [self.key.bytes(), i9(self.scale), i9(self.price_max)].concat()
    }
}

/// A row of a reserve, 105 bytes (the tree's leaf without its tag and the key after it): its key, its market's scale
/// and price's limit, the clearing party's net units in it over the positions the reserve backs (below zero: it is
/// short), the sum of the legs' sizes, and what its legs were opened at (kept in a row with an expiry: nothing in a
/// futures row, whose legs' entries are in the one number over all rows).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ReserveRow {
    pub key: Key,
    pub scale: i64,
    pub price_max: i64,
    pub net: i64,
    pub gross: i64,
    pub entered: i64,
}

impl ReserveRow {
    pub const EMPTY: ReserveRow = ReserveRow { key: Key::HEAD, scale: 0, price_max: 0, net: 0, gross: 0, entered: 0 };

    /// A row of a head, with its units.
    pub fn of(head: RowHead, net: i64, gross: i64) -> ReserveRow {
        ReserveRow { key: head.key, scale: head.scale, price_max: head.price_max, net, gross, entered: 0 }
    }

    /// The futures row of a market.
    pub fn futures(market: [u8; 32], scale: i64, price_max: i64, net: i64, gross: i64) -> ReserveRow {
        ReserveRow::of(RowHead { key: Key::futures(market), scale, price_max }, net, gross)
    }

    pub fn head(&self) -> RowHead {
        RowHead { key: self.key, scale: self.scale, price_max: self.price_max }
    }

    /// Whether it is a row of no market.
    pub fn no_market(&self) -> bool {
        self.key.market == [0; 32]
    }

    pub fn bytes(&self) -> Vec<u8> {
        [self.head().bytes(), i9(self.net), i9(self.gross), i9(self.entered)].concat()
    }
}

/// The point of a withdrawal's or a call's dispute that is a row of its trace (the row's number among the trace's, from
/// nothing) and the one that is a price of its list (its number in the list, from nothing): tests and tools say
/// points by these, which move when the ledger is a tree.
pub fn trace_row_point(row: usize) -> i64 {
    row as i64 + 1
}

pub fn trace_price_point(e: usize) -> i64 {
    (RESERVE_ROWS + 1 + e) as i64
}

/// A clearing party's reserve.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Reserve {
    /// Its terms, a position's ten: the maintenance rate is the rate on the net, the liquidation fee's rate the rate
    /// on the gross, the tolerance the tolerance.
    pub t: XTerms,
    pub rows: Places<ReserveRow>,
    pub owner: [u8; 32],
    pub held: i64,
    pub cooldown: i64,
    pub dispute_period: i64,
    pub bond_bps: i64,
    pub sid: [u8; 32],
    /// What its legs were opened at: the sum of side B's units times their entries (where a position has A's counter
    /// margin). With it the reserve knows what its side has gained or lost at given prices.
    pub basis: i64,
    /// Whether it is called (where a position has B's counter margin): nothing, or the time of the call.
    pub called: i64,
    /// What it owes by claims (where a position has side B's margin): nothing while it is not called.
    pub owed: i64,
    /// The claims' numbers of a called reserve (docs 17.8c): three of nothing while it is not called.
    pub claims: Claims,
    /// The root of the tree of its option rows (docs 17.8j, 1): of the head leaf alone while it has none.
    pub root: [u8; 32],
    /// The sum of the gross units of its option rows: with the four rows', the sum in the ledger's hash.
    pub dgross: i64,
}

/// The claims' numbers of a called reserve (docs 17.8c), beside what it owes by claims of the first class (`owed`,
/// which does not fall when a claim is paid): what it has paid to the first class, what it owes by claims of the
/// second, and what it has paid to those.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Claims {
    pub paid1: i64,
    pub owed2: i64,
    pub paid2: i64,
}

impl Claims {
    /// 27 bytes: what a script hashes of them.
    pub fn bytes(&self) -> Vec<u8> {
        [i9(self.paid1), i9(self.owed2), i9(self.paid2)].concat()
    }
}

impl Reserve {
    /// A position with this reserve's terms and moving part and no leg: what the bytes are taken from.
    fn shell(&self) -> Position {
        Position { t: self.t, legs: vec![], a_key: self.owner, b_key: [0; 32], a_margin: self.held, b_margin: self.owed, cooldown: self.cooldown, dispute_period: self.dispute_period, bond_bps: self.bond_bps, a_counter_margin: self.basis, b_counter_margin: self.called, reserve: Some(self.sid) }
    }

    /// A reserve as `KpfResOpen` writes it: no row taken.
    pub fn opened(t: XTerms, owner: [u8; 32], held: i64, expiry: i64, dispute_daa: i64, bond_bps: i64, sid: [u8; 32]) -> Reserve {
        Reserve { t, rows: Places::default(), owner, held, cooldown: expiry, dispute_period: dispute_daa, bond_bps, sid, basis: 0, called: 0, owed: 0, claims: Claims::default(), root: Reserve::root_opened(), dgross: 0 }
    }

    pub fn terms(&self) -> Vec<u8> {
        self.shell().terms()
    }

    /// The root of a tree of option rows with the head leaf alone: what a reserve is opened with (`KpfResOpen`'s
    /// constant).
    pub fn root_opened() -> [u8; 32] {
        crate::ledger::Ledger::opened().root()
    }

    /// The four rows the scripts take, 420 bytes.
    pub fn rows_bytes(&self) -> Vec<u8> {
        self.rows.iter().take(RESERVE_ROWS).flat_map(|r| r.bytes()).collect()
    }

    /// The sum of the rows' gross units (a call ends where it is nothing).
    pub fn gross_sum(&self) -> i64 {
        self.rows.iter().fold(self.dgross, |a, x| a.saturating_add(x.gross))
    }

    /// The hash of the claims' numbers (docs 17.8c).
    pub fn claims_hash(&self) -> [u8; 32] {
        blake2b(&self.claims.bytes())
    }

    /// What a script that shows the rows is shown beside them, 69 bytes: the sum of the gross and the claims'
    /// three numbers, plain, and the root of the option rows' tree.
    pub fn books_head(&self) -> Vec<u8> {
        [i9(self.gross_sum()), self.claims.bytes(), p33(&self.root)].concat()
    }

    /// The ledger's hash (docs 17.6, 17.8a): of the sum of the rows' gross units, of the hash of the rows, and of the
    /// hash of the claims' numbers. A script that touches no row carries it as 32 bytes.
    pub fn books_hash(&self) -> [u8; 32] {
        blake2b(&[i9(self.gross_sum()), p33(&blake2b(&self.rows_bytes())), p33(&self.root), p33(&self.claims_hash())].concat())
    }

    pub fn fixed_hash(&self) -> [u8; 32] {
        blake2b(&[self.terms(), p33(&self.books_hash())].concat())
    }

    /// The moving part, 171 bytes.
    pub fn moving(&self) -> Vec<u8> {
        self.shell().moving()
    }

    pub fn hash(&self) -> [u8; 32] {
        blake2b(&[p33(&self.fixed_hash()), self.moving()].concat())
    }

    /// The row a leg of the head `head` is opened in: the row of that head, or the first empty one.
    pub fn row_for(&self, head: &RowHead) -> Option<usize> {
        self.rows.iter().take(RESERVE_ROWS).position(|r| r.head() == *head).or_else(|| self.rows.iter().take(RESERVE_ROWS).position(|r| *r == ReserveRow::EMPTY))
    }

    /// The futures row of a market, where the reserve has one.
    pub fn row(&self, market: &[u8; 32]) -> Option<&ReserveRow> {
        self.rows.iter().find(|r| r.key == Key::futures(*market) && !r.no_market())
    }

    /// The reserve with these rows for its own (four at the most; the others of no market).
    pub fn of_rows(&self, rows: &[ReserveRow]) -> Reserve {
        let mut s = *self;
        s.rows = Places::default();
        s.rows[..rows.len()].copy_from_slice(rows);
        s
    }

    /// The reserve with the id its opening by `seed` gives it, for a committee (`reserve_sid`: what an entry and a
    /// price's answer hold it to).
    pub fn seeded(&self, seed: &[u8; 32], committee: &[u8; 32]) -> Reserve {
        Reserve { sid: reserve_sid(seed, committee, &self.terms(), &self.moving()[93..120]), ..*self }
    }

    /// Whether the reserve's id is its opening's by `seed`, for a committee.
    pub fn is_of(&self, seed: &[u8; 32], committee: &[u8; 32]) -> bool {
        self.sid == reserve_sid(seed, committee, &self.terms(), &self.moving()[93..120])
    }

}

/// Side B's units in a leg's market: below zero where A is long. An option counts with its size whichever way it
/// stands (whoever holds it, the other party may come to owe by it as far as its underlying moves).
pub fn units_of(l: &XLeg) -> i64 {
    if l.dir == LONG && crate::thin::option_of(l).is_none() {
        -l.size
    } else {
        l.size
    }
}

impl Position {
    /// `KpfBackedCloseEmpty`: what a reserve-backed position of no leg pays its user where it is ended.
    pub fn ended(&self) -> Result<i64> {
        if self.reserve.is_none() || !self.legs.is_empty() || self.b_margin != 0 {
            return Err(Error::Invalid("a position is ended where a reserve backs it, it has no leg (each closes by its own statement first), and nothing of a second party's".into()));
        }
        Ok(self.a_margin)
    }
}

/// The note that legs left a reserve-backed position (`KpfResApplyLeft`; `docs/ARCHITECTURE-CLEARING.md` 13).
pub const NOTE_LEFT: i64 = 6;
/// What a note that legs left asked and the reserve did not hold.
pub const NOTE_REST: i64 = 7;

/// The note that legs left a reserve-backed position: the legs (one, or all the position had), the user's key, and what
/// the reserve is asked for them; below zero where the position paid the reserve (the legs lost), and the note then
/// holds those coins. It is applied whole: each leg is taken out of the reserve's ledger and what is asked is settled,
/// in one transaction.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Left {
    pub sid: [u8; 32],
    pub legs: Vec<XLeg>,
    pub key: [u8; 32],
    pub asked: i64,
}

impl Left {
    /// The chain of legs, as a position's is: for all a position's legs it is the position's own.
    pub fn chain(legs: &[XLeg]) -> [u8; 32] {
        legs.iter().fold([0u8; 32], |g, l| blake2b(&[&g[..], &crate::thin::leg_bytes(l)].concat()))
    }

    pub fn hash(&self) -> [u8; 32] {
        self.hash_of(&Left::chain(&self.legs))
    }

    /// The note's hash with the chain of its legs given.
    pub fn hash_of(&self, chain: &[u8; 32]) -> [u8; 32] {
        blake2b(&[i9(12), p33(&self.sid), i9(NOTE_LEFT), p33(chain), p33(&self.key), i9(self.asked)].concat())
    }

    /// What the note holds: a note's least, and what the position paid for the legs (what is asked, below zero).
    pub fn value(&self) -> i64 {
        NOTE_MIN.saturating_add(self.asked.saturating_neg().max(0))
    }

    /// The hash of the note a call close writes (tag 9; docs 17.8c): it says, beside what is asked, what the
    /// young legs gained together less their band, which is a claim of the second class.
    pub fn hash_step(&self, young: i64) -> [u8; 32] {
        blake2b(&[i9(12), p33(&self.sid), i9(NOTE_LIQUIDATE), p33(&Left::chain(&self.legs)), p33(&self.key), i9(self.asked), i9(young)].concat())
    }

    /// The note's hash by its kind: a position's own (6), or a call close's (9) with what the young gained.
    pub fn hash_as(&self, tag: i64, young: i64) -> [u8; 32] {
        if tag == NOTE_LIQUIDATE { self.hash_step(young) } else { self.hash() }
    }
}

/// The note that legs left by a call close (`KpfResCallClose`): of a kind of its own, since it says two amounts.
pub const NOTE_LIQUIDATE: i64 = 9;

/// The note that a leg of a reserve-backed position was marked (`KpfResApplyMark`; docs 16.3).
pub const NOTE_MARK: i64 = 13;

/// The note that a leg was marked: the leg as it was, its new entry, the user's key, and what the reserve is asked:
/// what the leg gained between its two entries. No unit moves by it: the reserve's rows are as they were, and what
/// its legs were opened at takes the new entry for the old.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MarkNote {
    pub sid: [u8; 32],
    pub leg: XLeg,
    pub entry: i64,
    pub key: [u8; 32],
    pub asked: i64,
}

impl MarkNote {
    pub fn hash(&self) -> [u8; 32] {
        self.hash_of(&Left::chain(&[self.leg]))
    }

    /// The note's hash with the chain of its leg given.
    pub fn hash_of(&self, chain: &[u8; 32]) -> [u8; 32] {
        blake2b(&[i9(12), p33(&self.sid), i9(NOTE_MARK), p33(chain), i9(self.entry), p33(&self.key), i9(self.asked)].concat())
    }

    /// What the note holds: a note's least.
    pub fn value(&self) -> i64 {
        NOTE_MIN
    }
}

/// What a position that goes on from a call close keeps of its coins, and its output holds at the least: a KAS
/// (review 64, F113).
pub const OWING_KEEP: i64 = 100_000_000;

/// The note that holds what was paid of what a reserve-backed position owes its reserve (`KpfBackedPayOwed`; docs 16.18).
pub const NOTE_OWED: i64 = 15;

/// The note of a payment of what a position owes: the reserve and the amount. It holds a note's least and the
/// amount, and its reserve takes what it holds above the least, no more than it says.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Owed {
    pub sid: [u8; 32],
    pub amount: i64,
}

impl Owed {
    pub fn hash(&self) -> [u8; 32] {
        blake2b(&[i9(12), p33(&self.sid), i9(NOTE_OWED), i9(self.amount)].concat())
    }

    pub fn value(&self) -> i64 {
        NOTE_MIN.saturating_add(self.amount.max(0))
    }
}

/// What a note that legs left asked and the reserve did not pay: counted in what the reserve owes when it is written,
/// and paid as far as the reserve holds, later; or, of a called reserve, at one share once no row has a unit (docs
/// 14.6; review 54, F94).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rest {
    pub sid: [u8; 32],
    pub key: [u8; 32],
    pub amount: i64,
}

impl Rest {
    /// The note as a claim: its amount of the first class, nothing of it paid, nothing of the second.
    pub fn claim(&self) -> Claim {
        Claim { sid: self.sid, key: self.key, amount1: self.amount, paid1: 0, amount2: 0, paid2: 0 }
    }

    pub fn hash(&self) -> [u8; 32] {
        self.claim().hash()
    }

    pub fn value(&self) -> i64 {
        NOTE_MIN
    }
}

/// A claim on a reserve (docs 17.8c; the IOU, tag 7): its amount of the first class and what it has
/// been paid of it, and the same of the second class. While its reserve is not called it is a [`Rest`]: an amount of
/// the first class, and three numbers of nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Claim {
    pub sid: [u8; 32],
    pub key: [u8; 32],
    pub amount1: i64,
    pub paid1: i64,
    pub amount2: i64,
    pub paid2: i64,
}

impl Claim {
    pub fn hash(&self) -> [u8; 32] {
        blake2b(&[i9(12), p33(&self.sid), i9(NOTE_REST), p33(&self.key), i9(self.amount1), i9(self.paid1), i9(self.amount2), i9(self.paid2)].concat())
    }

    pub fn value(&self) -> i64 {
        NOTE_MIN
    }
}

/// What a reserve takes of a note that asks `asked` and whose output holds `holds`: nothing where it asks nothing or
/// something; else what the output holds above a note's least, and no more than the note says it holds.
pub fn held_for(asked: i64, holds: i64) -> i64 {
    if asked >= 0 {
        return 0;
    }
    let more = holds.saturating_sub(NOTE_MIN).max(0);
    if asked > -more { -asked } else { more }
}

/// What a note of legs or of a mark holds for its user (docs 15.21): 5 KAS, in the bond of the statement that
/// writes the note (kinds 8 and 13). Applying it puts it in the note; a void statement and a point nobody
/// answered give it back to the stater. A note of a note's least alone weighs two fifths of a block's room.
pub const NOTE_BACK: i64 = 500_000_000;

/// What the script that applies a note pays its key of what the note's output holds: all above a note's least
/// and above what the reserve takes, where that is a note's least or more (less is whoever applies it's, as the
/// note's least is).
pub fn back_for(asked: i64, holds: i64) -> i64 {
    let spare = holds.saturating_sub(NOTE_MIN).max(0) - held_for(asked, holds);
    if spare < NOTE_MIN { 0 } else { spare }
}

/// What of the bond of a statement of `kind` is a note's (`NOTE_BACK` of a statement that legs leave or that a
/// leg is marked, whose bond is more than that; else nothing).
pub fn note_back(kind: i64, bond: i64) -> i64 {
    if (kind == crate::backed::KIND_C_LEG_CLOSE || kind == crate::backed::KIND_C_MARK) && bond > NOTE_BACK { NOTE_BACK } else { 0 }
}

impl Reserve {
    /// What a futures leg is to the ledger: the row of its market's futures legs, side B's units in it (the size
    /// below zero where A is long), and what it adds to what the legs were opened at: its notional at its entry signed
    /// as side B's, and its bound where side B pays its fee (`holding::basis_of`; docs/DESIGN-SWITCHES.md, B.5). An
    /// entry adds it and a leaving takes it off.
    fn book_of(l: &XLeg) -> Result<(RowHead, i64, i64)> {
        if (l.dir != LONG && l.dir != crate::state::SHORT) || l.size <= 0 || l.scale <= 0 || l.entry <= 0 {
            return Err(Error::Invalid("the ledger is of futures legs: a direction, a size, a scale and an entry".into()));
        }
        let basis = crate::holding::basis_of(l).ok_or_else(|| Error::Invalid("the leg's notional is beyond what is counted".into()))?;
        let head = RowHead::of(l);
        Ok(if l.dir == LONG { (head, -l.size, basis) } else { (head, l.size, basis) })
    }

    /// The reserve with the leg in its ledger: its row with the leg's units, and what the legs were opened at with
    /// the leg's entry (what the statement of the leg's opening does, in the transaction that states it).
    pub fn booked(&self, l: &XLeg) -> Result<Reserve> {
        let (head, units, basis) = Reserve::book_of(l)?;
        let r = self.row_for(&head).ok_or_else(|| Error::Invalid("the reserve has no row for the leg's market: its four are other markets'".into()))?;
        let mut s = *self;
        let row = &mut s.rows[r];
        (row.key, row.scale, row.price_max) = (head.key, head.scale, head.price_max);
        row.net = row.net.checked_add(units).ok_or_else(|| Error::Invalid("the row is beyond what is counted".into()))?;
        row.gross = row.gross.checked_add(l.size).ok_or_else(|| Error::Invalid("the row is beyond what is counted".into()))?;
        s.basis = s.basis.checked_add(basis).ok_or_else(|| Error::Invalid("what the legs were opened at is beyond what is counted".into()))?;
        Ok(s)
    }

    /// What an option leg is to the ledger (docs 17.8j, 5): the option row of its market, its expiry, calls or puts, and
    /// its strike; the clearing side's units in it (the size where the user wrote it, the size below nothing
    /// where the user holds it); and what it is worth exercised at its entry, signed the same way: what the
    /// row's number and the reserve's one number of what the legs were opened at take. No premium is in the ledger.
    pub fn book_of_option(l: &XLeg) -> Result<(RowHead, i64, i64)> {
        let Some(o) = crate::backed_row::option_of(l) else { return Err(Error::Invalid("the leg is no option leg".into())) };
        if l.size <= 0 || l.scale <= 0 || l.entry <= 0 || o.strike <= 0 || o.day <= 0 {
            return Err(Error::Invalid("an option leg has a size, a scale, an entry, a strike and an expiry".into()));
        }
        let ex = if o.call { l.entry.checked_sub(o.strike) } else { o.strike.checked_sub(l.entry) }.map(|v| v.max(0));
        let we = ex.and_then(|x| worth(l.size, l.scale, x)).ok_or_else(|| Error::Invalid("the leg's notional is beyond what is counted".into()))?;
        let key = Key { market: l.market, day: o.day, of: if o.call { crate::ledger::OF_CALLS } else { crate::ledger::OF_PUTS }, strike: o.strike };
        let head = RowHead { key, scale: l.scale, price_max: l.price_max };
        Ok(if o.held { (head, -l.size, -we) } else { (head, l.size, we) })
    }

    /// What an option row is asked alone, at the price `p` and the upper rate, with the rate on its gross (the row's
    /// gate: docs 17.8j, 7).
    fn dated_gate(&self, row: &crate::ledger::Row, p: i64) -> Option<i64> {
        let (_, wg, asked) = self.dated_adds(row, p, false)?;
        asked.checked_add(rate_up(wg, gross_rate_up(&self.t))?)
    }

    /// `KpfBackedOpenLegOption`: the reserve with an option leg in its ledger (docs 17.8j, 5 and 7), `books` being its tree. The
    /// leg's row is listed (no opening puts a row in) and has the leg's scale and limit; the row and what the legs
    /// were opened at take the leg, within bounds; the row's gate: what the reserve holds, less what it owes, is
    /// at least what the row is asked with the leg, at the leg's entry; or the row is asked no more with the leg
    /// than without it. The reserve's time as a futures opening writes it. Not while the reserve is called.
    pub fn entered_d(&self, ledger: &crate::ledger::Ledger, l: &XLeg, t0: i64) -> Result<(Reserve, crate::ledger::Ledger)> {
        let no = |why: &str| Err(Error::Invalid(format!("the reserve does not take the option leg: {why}")));
        if self.called != 0 {
            return no("it is called");
        }
        if ledger.root() != self.root {
            return no("the ledger shown is not the reserve's");
        }
        let (head, units, basis) = Reserve::book_of_option(l)?;
        let Some(row) = ledger.row(&head.key) else { return no("its series is not listed in the reserve's ledger") };
        if (row.scale, row.price_max) != (head.scale, head.price_max) {
            return no("the leg's scale and limit are not its row's");
        }
        let max = crate::cross::MARGIN_MAX;
        let net = row.net.checked_add(units).filter(|n| (-max..=max).contains(n));
        let gross = row.gross.checked_add(l.size).filter(|g| *g <= max);
        let entered = row.entered.checked_add(basis).filter(|x| *x != i64::MIN);
        let (Some(net), Some(gross), Some(entered), Some(b)) = (net, gross, entered, self.basis.checked_add(basis).filter(|b| *b != i64::MIN)) else { return no("its books are beyond what is counted") };
        let with = crate::ledger::Row { net, gross, entered, ..row };
        let (Some(need), Some(before)) = (self.dated_gate(&with, l.entry), self.dated_gate(&row, l.entry)) else { return no("its row's requirement is beyond what is counted") };
        if self.held.checked_sub(self.owed).is_none_or(|free| free < need) && need > before {
            return no("the row's gate: what the reserve holds, less what it owes, is below what the leg's row is asked with the leg, and the leg raises it");
        }
        let until = self.dispute_period.checked_mul(2).and_then(|w| w.checked_add(self.t.late_daa)).and_then(|x| x.checked_add(t0));
        let Some(until) = until else { return no("its time is beyond what is counted") };
        if self.cooldown.checked_add(self.t.late_daa).is_none_or(|least| until < least) {
            return no("an opening's time is a max delay after the last: the reserve's time is too near, or ahead");
        }
        let next = ledger.moved(&head.key, units, l.size, basis)?;
        let Some(dgross) = self.dgross.checked_add(l.size) else { return no("its books are beyond what is counted") };
        Ok((Reserve { root: next.root(), dgross, basis: b, cooldown: until, ..*self }, next))
    }

    /// `KpfResApplyLeftOption.apply` (docs 17.8j, 9): the reserve, and its tree `books`, once a note of legs of which some have an
    /// expiry is applied: each option leg out of its option row (the row has it: its units, its scale and limit) and
    /// out of what the legs were opened at; the futures legs and what is asked as `left_holding` has them. Not
    /// of a called reserve (its notes are counted in their class: with the call close for option legs).
    #[allow(clippy::type_complexity)]
    pub fn left_d(&self, ledger: &crate::ledger::Ledger, n: &Left, holds: i64) -> Result<(Reserve, crate::ledger::Ledger, Vec<usize>, i64, Option<Rest>)> {
        let no = |why: &str| Err(Error::Invalid(format!("the note is not applied: {why}")));
        if self.called != 0 {
            return no("the reserve is called");
        }
        if ledger.root() != self.root {
            return no("the ledger shown is not the reserve's");
        }
        let (mut b, mut s) = (ledger.clone(), *self);
        for l in n.legs.iter().filter(|l| crate::backed_row::option_of(l).is_some()) {
            let (head, units, basis) = Reserve::book_of_option(l)?;
            let Some(row) = b.row(&head.key) else { return no("an option leg is in no row of the reserve's tree") };
            if (row.scale, row.price_max) != (head.scale, head.price_max) || row.gross < l.size {
                return no("an option leg's row is of another scale or limit, or has fewer units than the leg");
            }
            b = b.moved(&head.key, units.checked_neg().unwrap_or(0), -l.size, basis.checked_neg().unwrap_or(0))?;
            let (Some(bs), Some(dg)) = (s.basis.checked_sub(basis).filter(|x| *x != i64::MIN), s.dgross.checked_sub(l.size).filter(|x| *x >= 0)) else { return no("the ledger is beyond what is counted") };
            (s.basis, s.dgross) = (bs, dg);
        }
        s.root = b.root();
        let rest = Left { legs: n.legs.iter().filter(|l| crate::backed_row::option_of(l).is_none()).copied().collect(), ..n.clone() };
        if !rest.legs.is_empty() {
            let (next, at, paid, claim) = s.left_holding(&rest, holds)?;
            return Ok((next, b, at, paid, claim));
        }
        // (A note of option legs alone: what is asked, as `left_class` has it of a reserve that is not called. What
        // the position paid, which the note holds, is the reserve's coins; what is asked is paid as far as it holds,
        // and the rest is owed.)
        if n.sid != self.sid || n.legs.is_empty() || n.legs.len() > 6 {
            return no("it is to another reserve, or not of one to six legs");
        }
        let beyond = || Error::Invalid("the ledger is beyond what is counted".into());
        if n.asked < 0 {
            s.held = s.held.checked_add(held_for(n.asked, holds)).ok_or_else(beyond)?;
        }
        let pay = n.asked.max(0).min(s.held);
        let owed = n.asked.max(0) - pay;
        s.held -= pay;
        s.owed = s.owed.checked_add(owed).ok_or_else(beyond)?;
        Ok((s, b, vec![], pay, (owed > 0).then_some(Rest { sid: n.sid, key: n.key, amount: owed })))
    }

    /// `KpfResApplyLeftOptionCalled.apply`, `KpfResApplyLeftManyOptionCalled.apply` (and their twins for a reserve that is not called): `left_class` of a
    /// note of which some legs are option legs, with the reserve's tree `books` (docs 17.8j, 9 and C2). Each option
    /// leg out of its option row, each futures leg out of its row among the four; what is asked as `left_class` has
    /// it: paid as far as the reserve holds where it is not called, counted in its class where it is, a leg young by
    /// the time it was opened whatever it is.
    #[allow(clippy::type_complexity)]
    pub fn left_d_class(&self, ledger: &crate::ledger::Ledger, n: &Left, tag: i64, young: i64, holds: i64) -> Result<(Reserve, crate::ledger::Ledger, Vec<usize>, i64, Option<Claim>)> {
        let no = |why: &str| Err(Error::Invalid(format!("the note that legs left is not applied: {why}")));
        let step = tag == NOTE_LIQUIDATE;
        if (!step && (tag != NOTE_LEFT || young != 0)) || (step && (self.called == 0 || young < 0)) {
            return no("it is a position's own (6), or a call close's (9), which is of a called reserve and says what its young legs gained");
        }
        if step && ((young != 0 && !n.legs.iter().any(|l| self.young(l))) || (n.asked > 0 && n.legs.iter().all(|l| self.young(l)))) {
            return no("a call close's note is held to its legs: nothing of the young's where no leg is young, nothing asked above nothing where every leg is");
        }
        if n.sid != self.sid || n.legs.is_empty() || n.legs.len() > 6 {
            return no("it is to another reserve, or not of one to six legs");
        }
        if ledger.root() != self.root {
            return no("the ledger shown is not the reserve's");
        }
        let beyond = || Error::Invalid("the ledger is beyond what is counted".into());
        let (mut b, mut s, mut at) = (ledger.clone(), *self, vec![]);
        for l in &n.legs {
            if crate::backed_row::option_of(l).is_some() {
                let (head, units, basis) = Reserve::book_of_option(l)?;
                let Some(row) = b.row(&head.key) else { return no("an option leg is in no row of the reserve's tree") };
                if (row.scale, row.price_max) != (head.scale, head.price_max) || row.gross < l.size {
                    return no("an option leg's row is of another scale or limit, or has fewer units than the leg");
                }
                b = b.moved(&head.key, units.checked_neg().ok_or_else(beyond)?, -l.size, basis.checked_neg().ok_or_else(beyond)?)?;
                s.basis = s.basis.checked_sub(basis).filter(|x| *x != i64::MIN).ok_or_else(beyond)?;
                s.dgross = s.dgross.checked_sub(l.size).filter(|x| *x >= 0).ok_or_else(beyond)?;
            } else {
                let (head, units, basis) = Reserve::book_of(l)?;
                let Some(r) = s.rows.iter().position(|row| row.head() == head) else { return no("a leg is in no row of the reserve") };
                let row = &mut s.rows[r];
                if row.gross < l.size {
                    return no("a row has fewer units than the leg");
                }
                row.net = row.net.checked_sub(units).filter(|x| *x != i64::MIN).ok_or_else(beyond)?;
                row.gross -= l.size;
                if row.net == 0 && row.gross == 0 && row.entered == 0 {
                    (row.key, row.scale, row.price_max) = (Key::HEAD, 0, 0);
                }
                s.basis = s.basis.checked_sub(basis).filter(|x| *x != i64::MIN).ok_or_else(beyond)?;
                at.push(r);
            }
        }
        s.root = b.root();
        if n.asked < 0 {
            s.held = s.held.checked_add(held_for(n.asked, holds)).ok_or_else(beyond)?;
        }
        let (pay, a1, a2) = if self.called == 0 {
            let pay = n.asked.max(0).min(s.held);
            (pay, n.asked.max(0) - pay, 0)
        } else {
            let (a1, a2) = self.classed(n.asked, &n.legs, step);
            (0, a1, a2.checked_add(young).ok_or_else(beyond)?)
        };
        s.held -= pay;
        s.owed = s.owed.checked_add(a1).ok_or_else(beyond)?;
        s.claims.owed2 = s.claims.owed2.checked_add(a2).ok_or_else(beyond)?;
        Ok((s, b, at, pay, (a1 > 0 || a2 > 0).then_some(Claim { sid: n.sid, key: n.key, amount1: a1, paid1: 0, amount2: a2, paid2: 0 })))
    }

    /// `KpfResVoidLeftOption` (docs 17.8j, C3; review T18, W2): the first option leg of a note that is no leg of the reserve's
    /// tree `books`: no leg at all (`book_of_option` refuses it); or no leaf is of its key; or its leaf is of
    /// another scale or limit, or has fewer units than the note's legs of that series together. Such a note is
    /// applied by nothing, and is spent, the reserve as it is. `None`: every option leg is in the tree.
    pub fn gone_at_d(&self, ledger: &crate::ledger::Ledger, n: &Left) -> Option<usize> {
        n.legs.iter().position(|l| {
            if crate::backed_row::option_of(l).is_none() {
                return false;
            }
            let Ok((head, _, _)) = Reserve::book_of_option(l) else { return true };
            let Some(row) = ledger.row(&head.key) else { return true };
            let units: i64 = n.legs.iter().filter(|x| x.size > 0 && crate::backed_row::option_of(x).is_some_and(|o| (x.market, o.day, o.strike, o.call, x.scale, x.price_max) == (l.market, head.key.day, head.key.strike, head.key.of == crate::ledger::OF_CALLS, l.scale, l.price_max))).map(|x| x.size).fold(0i64, |a, b| a.saturating_add(b));
            (row.scale, row.price_max) != (head.scale, head.price_max) || row.gross < units
        })
    }

    /// `KpfResVoidLeftOption`: the reserve once such a note is spent: as it is, holding what the note held for it.
    pub fn voided_d(&self, ledger: &crate::ledger::Ledger, n: &Left, holds: i64) -> Result<Reserve> {
        if n.sid != self.sid || ledger.root() != self.root || self.gone_at_d(ledger, n).is_none() {
            return Err(Error::Invalid("the note is not spent: it is to another reserve, the ledger shown is not the reserve's, or every option leg of it is in the reserve's tree".into()));
        }
        let held = self.held.checked_add(held_for(n.asked, holds)).ok_or_else(|| Error::Invalid("the ledger is beyond what is counted".into()))?;
        Ok(Reserve { held, ..*self })
    }

    /// `KpfResWriteExpiry` (docs 17.8g, B; 17.8j, 10; D1): the expiry's leaf of a market and an expiry, which says "not written", is
    /// written once: with the committee's price of the expiry (the lower of it and the market's limit), or, with no
    /// price, "none". The reserve, its ledger, and the reserve's price note of the expiry.
    pub fn day_in(&self, ledger: &crate::ledger::Ledger, market: [u8; 32], day: i64, price: Option<i64>) -> Result<(Reserve, crate::ledger::Ledger, DayNote)> {
        use crate::ledger::DaySaid;
        let no = |why: &str| Err(Error::Invalid(format!("the expiry's leaf is not written: {why}")));
        if ledger.root() != self.root {
            return no("the ledger shown is not the reserve's");
        }
        let key = Key::day_of(market, day);
        if ledger.row(&key).and_then(|l| l.day_said()) != Some(DaySaid::NotWritten) {
            return no("no leaf of the market and the expiry stands, or it is written");
        }
        let (next, note) = match price {
            Some(p) => {
                let Some(row) = self.rows.iter().take(RESERVE_ROWS).find(|x| x.key == Key::futures(market) && !x.no_market()) else { return no("its market has no row among the four") };
                let p = p.min(row.price_max);
                if p <= 0 {
                    return no("an expiry's price is above nothing");
                }
                (ledger.moved(&key, 0, 0, p)?, DayNote { sid: self.sid, market, day, price: p, none: false })
            }
            None => (ledger.moved(&key, 1, 0, 0)?, DayNote { sid: self.sid, market, day, price: 0, none: true }),
        };
        Ok((Reserve { root: next.root(), ..*self }, next, note))
    }

    /// The time from which "none" is written for an expiry (`KpfResWriteExpiry.fallback`): twice what a call's claims wait.
    pub fn day_fallback(&self, day: i64) -> Option<i64> {
        day.checked_add(self.t.late_daa.checked_add(self.dispute_period.checked_mul(3)?)?.checked_mul(2)?)
    }

    /// What an option row past its expiry adds to a trace's sum of net worth, by its expiry's leaf (docs 17.8j, 6; D2):
    /// written with a price, what its net is worth exercised there (below nothing where the clearing side wrote);
    /// written "none", what its legs were opened at; `Some(None)` where the leaf is not written (or does not
    /// stand). `None`: beyond what is counted.
    pub fn ended_adds(ledger: &crate::ledger::Ledger, row: &crate::ledger::Row) -> Option<Option<i64>> {
        use crate::ledger::DaySaid;
        match ledger.row(&Key::day_of(row.key.market, row.key.day)).and_then(|l| l.day_said()) {
            Some(DaySaid::Price(p)) => {
                let x = if row.key.of == crate::ledger::OF_CALLS { p.checked_sub(row.key.strike)? } else { row.key.strike.checked_sub(p)? }.max(0);
                let w = worth(row.net.checked_abs()?, row.scale, x)?;
                Some(Some(if row.net < 0 { w.checked_neg()? } else { w }))
            }
            Some(DaySaid::None) => Some(Some(row.entered)),
            _ => Some(None),
        }
    }

    /// `KpfBackedExpireLeg.expire` (docs 17.8j, D3): the option leg `k` of the position `a`, whose expiry's leaf is written, leaves
    /// the position and its row at the expiry's price. The reserve, its ledger and the position after, and what the
    /// position's output holds more (what the reserve paid into it), or less (what it paid the reserve). `value` and
    /// `node daa`: what the position's output holds, and where it landed.
    #[allow(clippy::type_complexity)]
    pub fn day_end(&self, ledger: &crate::ledger::Ledger, a: &crate::thin::Position, k: usize, value: i64, daa: i64) -> Result<(Reserve, crate::ledger::Ledger, crate::thin::Position, i64, Option<Claim>)> {
        use crate::ledger::DaySaid;
        let no = |why: &str| Err(Error::Invalid(format!("no ended leg leaves its position: {why}")));
        let beyond = || Error::Invalid("the ledger is beyond what is counted".into());
        // (A called reserve as well: under a call an ended leg leaves so, and by no call close. Review T19, X1.)
        if a.reserve != Some(self.sid) || ledger.root() != self.root {
            return no("the position is of another reserve, or the ledger shown is not the reserve's");
        }
        let Some(l) = a.legs.get(k) else { return no("the position has no such leg") };
        let Some(o) = crate::backed_row::option_of(l) else { return no("the leg named is no option leg") };
        // (The legs that a call close leaves: a token leg, an option leg of an expiry at or before the time, the call's or
        // where the position's output landed. Under a call the leg is of an expiry at or before the call's time, and
        // every other leg is such a leg: the position is liquidated first. Review T19, X7 and X8.)
        let now = if self.called != 0 { self.called } else { daa };
        let live = a.legs.iter().enumerate().filter(|(i, x)| *i != k && x.dir != crate::backed::DIR_SPOT && !crate::backed_row::option_of(x).is_some_and(|y| y.day <= now)).count();
        let others = a.legs.iter().enumerate().filter(|(i, x)| *i != k && crate::backed_row::option_of(x).is_some_and(|y| y.day <= now)).count();
        // (The other ended option legs whose expiry is less than a max delay old: review T20, Y13.)
        let fresh = a.legs.iter().enumerate().filter(|(i, x)| *i != k && crate::backed_row::option_of(x).is_some_and(|y| y.day <= now && y.day.saturating_add(a.t.late_daa) > now)).count();
        if self.called != 0 && (o.day > self.called || live != 0) {
            return no("under a call: a leg of an expiry after the call's time is liquidated, and a position is liquidated before its ended legs leave");
        }
        let (d, po) = match ledger.row(&Key::day_of(l.market, o.day)).and_then(|r| r.day_said()) {
            Some(DaySaid::Price(p)) => {
                let ex = |x: i64| if o.call { x.checked_sub(o.strike) } else { o.strike.checked_sub(x) }.map(|v| v.max(0));
                let wq = worth(l.size, l.scale, ex(p).ok_or_else(beyond)?).ok_or_else(beyond)?;
                let we = worth(l.size, l.scale, ex(l.entry).ok_or_else(beyond)?).ok_or_else(beyond)?;
                if o.held { (wq - we, worth(l.size, l.scale, o.premium).ok_or_else(beyond)?) } else { (we - wq, 0) }
            }
            Some(DaySaid::None) => (0, 0),
            _ => return no("its day's leaf is not written"),
        };
        let (head, units, basis) = Reserve::book_of_option(l)?;
        let Some(row) = ledger.row(&head.key) else { return no("the leg is in no row of the reserve's tree") };
        if (row.scale, row.price_max) != (head.scale, head.price_max) || row.gross < l.size {
            return no("the leg's row is of another scale or limit, or has fewer units than the leg");
        }
        let b = ledger.moved(&head.key, units.checked_neg().ok_or_else(beyond)?, -l.size, basis.checked_neg().ok_or_else(beyond)?)?;
        let mut s = *self;
        s.basis = s.basis.checked_sub(basis).ok_or_else(beyond)?;
        s.dgross -= l.size;
        s.root = b.root();
        let mut pos = a.clone();
        pos.legs.remove(k);
        pos.a_counter_margin -= 1;
        // (What the position owes; or, below nothing, what the reserve owes it of ended legs that gained while another
        // ended option leg was left in it: review T19, X9.)
        let (mut credit, mut owes, mut margin, mut delta) = ((-a.b_margin).max(0), a.b_margin.max(0), a.a_margin, 0i64);
        let net = d - po;
        let (mut a1, mut back) = (0i64, 0i64);
        if net > 0 {
            let setoff = net.min(owes);
            owes -= setoff;
            // (A called reserve pays nothing: X6. What the reserve does not pay into the position is the rest: X2.)
            let paid = if self.called != 0 { 0 } else { (net - setoff).min(s.held.max(0)) };
            a1 = net - setoff - paid;
            if a1 > 0 && live != 0 {
                return no("the reserve does not pay what the leg gained, and the position has a leg that may lose: the rest would leave it");
            }
            // (Of a reserve that is not called it is held in the position, while another ended option leg is left,
            // only where each such leg's expiry is a max delay old: a call that lands later is of a time at or after
            // their expiries. The leg waits a max delay at the most. Review T20, Y2, Y9, Y13.)
            if a1 > 0 && self.called == 0 && others > 0 && fresh > 0 {
                return no("the reserve does not hold what the leg gained, and another ended option leg of the position ended less than a max delay ago: a max delay after its expiry, or that one first");
            }
            s.held -= paid;
            margin += paid;
            delta += paid;
            credit += a1;
        } else {
            let mut need = -net;
            back = need.min(credit);
            credit -= back;
            need -= back;
            // (Under a call, while another ended option leg is left in the position, no coin is taken: what the leg
            // lost is owed, whole, and set off against what the other gains, whichever leaves first. Review T20, Y3.)
            let hold = self.called != 0 && others > 0;
            let pay = if hold { 0 } else { need.min((margin.min(value) - NOTE_MIN).max(0)) };
            // (It is owed whole, its premium as well, called or not, whichever leg is the last: Y8, Y12.)
            let due = need + back;
            if pay + back < due {
                owes += due - pay - back;
                pos.b_counter_margin = pos.b_counter_margin.max(daa + a.t.late_daa + a.dispute_period);
            }
            s.held += pay;
            margin -= pay;
            delta -= pay;
        }
        // (A position left with no leg pays what it holds above a note's least against what it owes: X10.)
        // (And under a call the last ended option leg of a position: what the legs before it lost was owed. Y3.)
        if (a.legs.len() == 1 || (self.called != 0 && others == 0)) && owes > 0 {
            // (A position that goes on with other legs keeps a KAS, as a call close leaves it.)
            let keep = if a.legs.len() == 1 { NOTE_MIN } else { OWING_KEEP };
            let r2 = (margin.min(value + delta) - keep).max(0).min(owes);
            owes -= r2;
            s.held += r2;
            margin -= r2;
            delta -= r2;
        }
        s.owed = s.owed.checked_add(a1 - back).ok_or_else(beyond)?;
        // (The IOU where no other ended option leg is left; else it stays in the position.)
        let noted = if others == 0 { std::mem::take(&mut credit) } else { 0 };
        pos.a_margin = margin;
        pos.b_margin = if credit > 0 { -credit } else { owes };
        let claim = (noted > 0).then_some(Claim { sid: self.sid, key: a.a_key, amount1: noted, paid1: 0, amount2: 0, paid2: 0 });
        Ok((s, b, pos, delta, claim))
    }

    /// The reserve's committee is the leg's, for a leg that is opened: the reserve's id is the hash of `seed`, of that
    /// committee, and of the terms and periods of the positions under it (`KpfBackedOpenLeg`; review 51, F80).
    pub fn of_committee(&self, seed: &[u8; 32], l: &XLeg) -> bool {
        self.sid == reserve_sid(seed, &l.committee, &self.terms(), &self.moving()[93..120])
    }

    /// `KpfBackedOpenLeg`: the reserve with the leg in its ledger, in the row `r`: the row is the leg's market's, or no
    /// market's where no other row is that market's; the row and what the legs were opened at take the leg, within
    /// bounds. Not while the reserve is called.
    pub fn entered(&self, l: &XLeg, r: usize, t0: i64) -> Result<Reserve> {
        let no = |why: &str| Err(Error::Invalid(format!("the reserve does not take the leg: {why}")));
        if self.called != 0 {
            return no("it is called");
        }
        let (head, units, basis) = Reserve::book_of(l)?;
        let Some(row) = self.rows.get(r).filter(|_| r < RESERVE_ROWS) else { return no("it has four rows") };
        // (A market of nothing is no row's: the rows of no market have its key.)
        if row.head() != head && (*row != ReserveRow::EMPTY || self.rows.iter().any(|x| x.key == head.key)) {
            return no("the row is another market's, or the leg's market has a row of its own");
        }
        // (A row is made only for a market that is one: no number of its id nothing written below zero. Review T9, Q1.)
        if row.head() != head && !head.key.well_made() {
            return no("a market of which a number of the id is nothing written below zero has no row: it is one market with another id, by their numbers");
        }
        let mut s = *self;
        let max = crate::cross::MARGIN_MAX;
        let net = s.rows[r].net.checked_add(units).filter(|n| (-max..=max).contains(n));
        let gross = s.rows[r].gross.checked_add(l.size).filter(|g| *g <= max);
        let (Some(net), Some(gross), Some(b)) = (net, gross, s.basis.checked_add(basis).filter(|b| *b != i64::MIN)) else { return no("its books are beyond what is counted") };
        // The row's gate (docs 17.8c; `KpfBackedOpenLeg`): what the reserve holds, less what it owes, is at least the upper
        // requirement of this row with the leg, at the leg's own entry; or the row is asked no more with the leg
        // than without it.
        // (Where side B pays the leg's fee, its bound is added to what the row is asked with the leg: the gate sees
        // this leg's bound as it sees this row. docs/DESIGN-SWITCHES.md, B.5, item 7.)
        let asked = |n: i64, g: i64| need_of(worth(n.checked_abs()?, l.scale, l.entry)?, worth(g, l.scale, l.entry)?, &self.t, true);
        let (Some(need), Some(before)) = (asked(net, gross).and_then(|x| crate::holding::gated(x, l)), asked(self.rows[r].net, self.rows[r].gross)) else { return no("its row's requirement is beyond what is counted") };
        if self.held.checked_sub(self.owed).is_none_or(|free| free < need) && need > before {
            return no("the row's gate: what the reserve holds, less what it owes, is below the upper requirement of the leg's row with the leg and the leg's bound, and the leg raises it");
        }
        // (The row's ninth field, the count of its market's leaves in the tree, stays: 17.8j, 2.)
        s.rows[r] = ReserveRow { entered: self.rows[r].entered, ..ReserveRow::of(head, net, gross) };
        s.basis = b;
        // (The reserve's time: no withdrawal before the opening is applied or ended. Review 51, F82. And an opening's time is
        // a max delay after the last: what this opening writes is a max delay or more after what the reserve says.
        // Review 57, F103.)
        let until = self.dispute_period.checked_mul(2).and_then(|w| w.checked_add(self.t.late_daa)).and_then(|x| x.checked_add(t0));
        let Some(until) = until else { return no("its time is beyond what is counted") };
        if self.cooldown.checked_add(self.t.late_daa).is_none_or(|least| until < least) {
            return no("an opening's time is a max delay after the last: the reserve's time is too near, or ahead");
        }
        s.cooldown = until;
        Ok(s)
    }

    /// `KpfResApplyLeft.apply` (a note of one leg) and `KpfResApplyLeftMany.apply` (of two to six): the reserve once the note that
    /// legs left is applied, whole: each leg out of its row and out of what the legs were opened at; what is
    /// asked paid as far as the reserve holds, and the IOU; or, below zero, what the note holds added
    /// to what the reserve holds. Also the row of each leg. Refused where a leg is in no row, or where the reserve is
    /// called and something is asked.
    pub fn left(&self, n: &Left) -> Result<(Reserve, Vec<usize>, i64, Option<Rest>)> {
        self.left_holding(n, n.value())
    }

    /// Whether a leg is young at this reserve's call (docs 17.9): it was opened after the call's time less T, T twice a
    /// max delay and a dispute period. No leg is, of a reserve that is not called.
    pub fn young(&self, l: &XLeg) -> bool {
        let t = self.t.late_daa.saturating_add(self.dispute_period).saturating_mul(2);
        self.called != 0 && crate::backed::leg_time(l) > self.called.saturating_sub(t)
    }

    /// Whether anything was paid to a claim of this reserve: what is counted after is of the second class.
    pub fn paid_any(&self) -> bool {
        self.claims.paid1.saturating_add(self.claims.paid2) > 0
    }

    /// The ledger as `KpfResApplyMarkCalled` is shown them, 101 bytes: the sum of the rows' gross units, the hash of the
    /// rows, the claims' three numbers, and the root of the option rows' tree.
    pub fn books_open(&self) -> Vec<u8> {
        [i9(self.gross_sum()), blake2b(&self.rows_bytes()).to_vec(), self.claims.bytes(), p33(&self.root)].concat()
    }

    /// What a called reserve counts of an amount asked by a note of the legs `legs` (docs 17.8c): of the second
    /// class where a leg of a position's own note is young or anything was paid to a claim; else of the first.
    fn classed(&self, asked: i64, legs: &[XLeg], step: bool) -> (i64, i64) {
        if asked <= 0 {
            return (0, 0);
        }
        if self.paid_any() || (!step && legs.iter().any(|l| self.young(l))) { (0, asked) } else { (asked, 0) }
    }

    /// As `left`, of a note whose output holds `holds`: where the note says it holds what a position paid, the
    /// reserve takes what the output holds above a note's least, and no more than the note says (a note is not
    /// taken at its word: a wrong statement nobody disputed writes one that says anything. Review 53, F86).
    pub fn left_holding(&self, n: &Left, holds: i64) -> Result<(Reserve, Vec<usize>, i64, Option<Rest>)> {
        let (s, at, pay, claim) = self.left_class(n, NOTE_LEFT, 0, holds)?;
        match claim {
            Some(c) if c.amount2 != 0 => Err(Error::Invalid("the note's amount is a claim of the second class (a leg of it is young at the call, or a claim was paid already): `left_class` gives it".into())),
            c => Ok((s, at, pay, c.map(|c| Rest { sid: c.sid, key: c.key, amount: c.amount1 }))),
        }
    }

    /// `KpfResApplyLeft.apply`, `KpfResApplyLeftMany.apply` (docs 17.8c): a note that legs left, of a position's own (`tag` 6) or
    /// of a call close (`tag` 9, with what its young legs gained, `young`), applied to this reserve. Not called: as
    /// ever, what is asked is paid as far as the reserve holds and the rest is owed. Called: nothing is paid, and
    /// what is asked is counted in its class. The reserve after, the rows, what is paid, and the claim written.
    pub fn left_class(&self, n: &Left, tag: i64, young: i64, holds: i64) -> Result<(Reserve, Vec<usize>, i64, Option<Claim>)> {
        let no = |why: &str| Err(Error::Invalid(format!("the note that legs left is not applied: {why}")));
        let step = tag == NOTE_LIQUIDATE;
        if (!step && (tag != NOTE_LEFT || young != 0)) || (step && (self.called == 0 || young < 0)) {
            return no("it is a position's own (6), or a call close's (9), which is of a called reserve and says what its young legs gained");
        }
        if step && ((young != 0 && !n.legs.iter().any(|l| self.young(l))) || (n.asked > 0 && n.legs.iter().all(|l| self.young(l)))) {
            return no("a call close's note is held to its legs: nothing of the young's where no leg is young, nothing asked above nothing where every leg is");
        }
        if n.sid != self.sid {
            return no("it is to another reserve");
        }
        if n.legs.is_empty() || n.legs.len() > 6 {
            return no("it is of one to six legs");
        }
        let beyond = || Error::Invalid("the ledger is beyond what is counted".into());
        if self.gone(n) {
            return no("a leg of it is in no row of the reserve, or the row has fewer units than the note's legs of it: it is applied by nothing, and spent by `KpfResVoidLeft`");
        }
        let mut s = *self;
        let mut at = vec![];
        for l in &n.legs {
            let (head, units, basis) = Reserve::book_of(l)?;
            let Some(r) = s.rows.iter().position(|row| row.head() == head) else { return no("a leg is in no row of the reserve") };
            let row = &mut s.rows[r];
            if row.gross < l.size {
                return no("a row has fewer units than the leg");
            }
            row.net = row.net.checked_sub(units).filter(|x| *x != i64::MIN).ok_or_else(beyond)?;
            row.gross -= l.size;
            // (A row that counts leaves of its market in the tree keeps its head with no unit: 17.8j, 2.)
            if row.net == 0 && row.gross == 0 && row.entered == 0 {
                (row.key, row.scale, row.price_max) = (Key::HEAD, 0, 0);
            }
            s.basis = s.basis.checked_sub(basis).filter(|x| *x != i64::MIN).ok_or_else(beyond)?;
            at.push(r);
        }
        if n.asked < 0 {
            // (What the position paid for the legs, which the note holds.)
            s.held = s.held.checked_add(held_for(n.asked, holds)).ok_or_else(beyond)?;
        }
        // (Called: nothing is paid, and what is asked is counted in its class. Not called: what is not paid is
        // owed, and the IOU says it.)
        let (pay, a1, a2) = if self.called == 0 {
            let pay = n.asked.max(0).min(s.held);
            (pay, n.asked.max(0) - pay, 0)
        } else {
            let (a1, a2) = self.classed(n.asked, &n.legs, step);
            (0, a1, a2.checked_add(young).ok_or_else(beyond)?)
        };
        s.held -= pay;
        s.owed = s.owed.checked_add(a1).ok_or_else(beyond)?;
        s.claims.owed2 = s.claims.owed2.checked_add(a2).ok_or_else(beyond)?;
        Ok((s, at, pay, (a1 > 0 || a2 > 0).then_some(Claim { sid: n.sid, key: n.key, amount1: a1, paid1: 0, amount2: a2, paid2: 0 })))
    }

    /// `KpfResVoidLeft`: the first leg of a note that is no leg of this ledger (no futures leg; no row of its
    /// market; or its market's row has fewer units than the note's legs of it): such a note is applied by nothing,
    /// and is spent, the reserve as it is (review 51, F81). `None`: every leg is in the ledger.
    pub fn gone_at(&self, n: &Left) -> Option<usize> {
        n.legs.iter().position(|l| {
            // (An option leg is a leg of the option rows: `KpfResVoidLeft` judges none, and counts the units of
            // futures legs alone against a futures row. Review T18, U1.)
            if crate::backed_row::option_of(l).is_some() {
                return false;
            }
            // (`KpfResVoidLeft` reads no fee: a leg is in the books by its head and its units alone.)
            if (l.dir != LONG && l.dir != crate::state::SHORT) || l.size <= 0 || l.scale <= 0 || l.entry <= 0 {
                return true;
            }
            let head = RowHead::of(l);
            let Some(row) = self.rows.iter().find(|row| row.head() == head) else { return true };
            let units: i64 = n.legs.iter().filter(|x| (x.market, x.scale, x.price_max) == (l.market, l.scale, l.price_max) && x.size > 0 && crate::backed_row::option_of(x).is_none()).map(|x| x.size).fold(0i64, |a, b| a.saturating_add(b));
            row.gross < units
        })
    }

    pub fn gone(&self, n: &Left) -> bool {
        self.gone_at(n).is_some()
    }

    /// `KpfResVoidLeft`: the reserve after a note of a leg that is no leg of its ledger is spent: as it is, but that it
    /// holds what the note held for it (asked below zero: what a position paid. Review 52, F84).
    pub fn voided(&self, n: &Left) -> Result<Reserve> {
        self.voided_holding(n, n.value())
    }

    /// As `voided`, of a note whose output holds `holds` (as `left_holding`).
    pub fn voided_holding(&self, n: &Left, holds: i64) -> Result<Reserve> {
        if n.sid != self.sid || n.legs.is_empty() || n.legs.len() > 6 || !self.gone(n) {
            return Err(Error::Invalid("a note is spent so where it is to this reserve, of one to six legs, and one of them is no leg of the ledger".into()));
        }
        let held = self.held.checked_add(held_for(n.asked, holds)).ok_or_else(|| Error::Invalid("the ledger is beyond what is counted".into()))?;
        Ok(Reserve { held, ..*self })
    }

    /// `KpfResApplyMark.apply`: the reserve once the note that a leg was marked is applied. What is asked is what the
    /// leg gained between its two entries (a note that asks anything else is applied by nothing); what the legs
    /// were opened at moves by as much, so that the equity is what it was at any price; and it is paid as far as
    /// the reserve holds (nothing while it is called), the rest owed and written as an IOU. No row is
    /// read: it is applied whatever the rows hold by then.
    pub fn marked(&self, n: &MarkNote) -> Result<(Reserve, i64, Option<Rest>)> {
        let (s, pay, claim) = self.marked_class(n)?;
        match claim {
            Some(c) if c.amount2 != 0 => Err(Error::Invalid("the mark's amount is a claim of the second class (its leg is young at the call, or a claim was paid already): `marked_class` gives it".into())),
            c => Ok((s, pay, c.map(|c| Rest { sid: c.sid, key: c.key, amount: c.amount1 }))),
        }
    }

    /// `KpfResApplyMark.apply` (docs 16.3, 17.8c): as `left_class`, of the note that a leg was marked: under a call
    /// its amount is of the second class where the leg is young or anything was paid to a claim.
    pub fn marked_class(&self, n: &MarkNote) -> Result<(Reserve, i64, Option<Claim>)> {
        let no = |why: &str| Err(Error::Invalid(format!("the note that a leg was marked is not applied: {why}")));
        if n.sid != self.sid {
            return no("it is to another reserve");
        }
        let l = &n.leg;
        if (l.dir != LONG && l.dir != crate::state::SHORT) || l.size <= 0 || l.scale <= 0 || l.entry <= 0 || n.entry <= 0 || n.asked <= 0 {
            return no("it is of a futures leg, an entry, and something asked");
        }
        let beyond = || Error::Invalid("the ledger is beyond what is counted".into());
        let fits = |v: Option<i64>| v.filter(|x| *x != i64::MIN).ok_or_else(beyond);
        let (we, wn) = (fits(worth(l.size, l.scale, l.entry))?, fits(worth(l.size, l.scale, n.entry))?);
        let dlt = fits(wn.checked_sub(we))?;
        let gained = if l.dir == LONG { dlt } else { fits(0i64.checked_sub(dlt))? };
        if n.asked != gained {
            return no("it asks other than what the leg gained between its two entries");
        }
        let mut s = *self;
        // (Side B's units in the leg: the size below zero where A is long.)
        s.basis = fits(if l.dir == LONG { s.basis.checked_sub(dlt) } else { s.basis.checked_add(dlt) })?;
        let (pay, a1, a2) = if self.called == 0 {
            let pay = n.asked.min(s.held);
            (pay, n.asked - pay, 0)
        } else {
            let (a1, a2) = self.classed(n.asked, std::slice::from_ref(l), false);
            (0, a1, a2)
        };
        s.held -= pay;
        s.owed = s.owed.checked_add(a1).ok_or_else(beyond)?;
        s.claims.owed2 = s.claims.owed2.checked_add(a2).ok_or_else(beyond)?;
        Ok((s, pay, (a1 > 0 || a2 > 0).then_some(Claim { sid: n.sid, key: n.key, amount1: a1, paid1: 0, amount2: a2, paid2: 0 })))
    }

    /// `KpfBackedPayOwed.apply`: the reserve once a note of what a position paid of what it owed is applied, the note's
    /// output holding `holds`: the reserve holds what that is above a note's least, and no more than the note says.
    pub fn paid_in(&self, n: &Owed, holds: i64) -> Result<Reserve> {
        if n.sid != self.sid || n.amount <= 0 {
            return Err(Error::Invalid("the note of a payment is to this reserve, and of something".into()));
        }
        let more = holds.saturating_sub(NOTE_MIN).clamp(0, n.amount);
        let held = self.held.checked_add(more).ok_or_else(|| Error::Invalid("the ledger is beyond what is counted".into()))?;
        Ok(Reserve { held, ..*self })
    }

    /// `KpfResApplyLeft.rest`: an IOU is paid as far as the reserve holds.
    pub fn rest_paid(&self, r: &Rest) -> Result<(Reserve, i64, Option<Rest>)> {
        if r.sid != self.sid || r.amount <= 0 {
            return Err(Error::Invalid("the IOU is to this reserve, and of something".into()));
        }
        if r.amount > self.owed {
            // (Never counted: spent, and nothing is paid, called or not.)
            return Ok((*self, 0, None));
        }
        if self.called != 0 {
            return Err(Error::Invalid("the reserve is called: its own script pays every IOU its share".into()));
        }
        let pay = r.amount.min(self.held);
        if pay <= 0 {
            return Err(Error::Invalid("the reserve holds nothing to pay it with".into()));
        }
        Ok((Reserve { held: self.held - pay, owed: self.owed - pay, ..*self }, pay, (pay < r.amount).then_some(Rest { amount: r.amount - pay, ..*r })))
    }
}

/// A call of a reserve, stated by anyone (`docs/ARCHITECTURE-CLEARING.md` 14.6): what it says is a withdrawal's bytes with
/// nothing where the amount is.
pub const KIND_CALL: i64 = 11;
/// The call's tag among the objects under a reserve's id.
pub const NOTE_CALL: i64 = 11;
/// A call's bond is no more than so many of the terms' least fee of a keeper.
pub const CALL_BOND_FEES: i64 = 100;
/// A call's bond is no less than what the reserve holds divided by this, whatever the cap (step 1; T30 H4).
pub const CALL_HELD_DIV: i64 = 100;
/// A withdrawal's bond is this at the least.
pub const DRAW_BOND_MIN: i64 = 100_000_000;
/// What a call holds, out of its reserve's carrier.
pub const CALL_HOLD: i64 = RESERVE_CARRIER / 2;

/// The call of a reserve: an object of its own under the reserve's id, written where a call is applied. Every call close
/// under the call is shown it: the rows' names as they stood, and the price of each.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Called {
    pub sid: [u8; 32],
    pub time: i64,
    pub heads: Places<RowHead>,
    pub prices: Places<i64>,
}

impl Called {
    /// The list of the call's prices (docs 17.8b): one for each market a row has (the market plain, its price's
    /// limit, no expiry, the price), in the order of the markets. (A market of two rows has one price: the first
    /// row's.)
    pub fn list(&self) -> Vec<Priced> {
        let mut list: Vec<Priced> = vec![];
        for (h, p) in self.heads.iter().zip(&self.prices).filter(|(h, _)| h.key.market != [0; 32]) {
            if list.iter().all(|x| x.market != h.key.market) {
                list.push(Priced { market: h.key.market, limit: h.price_max, day: 0, price: *p });
            }
        }
        list.sort_by_key(|p| p.numbers());
        list
    }

    /// What the call's object holds: the list, 56 bytes a price.
    pub fn body(&self) -> Vec<u8> {
        self.list().iter().flat_map(|p| p.bytes()).collect()
    }

    /// The hash of the call of a reserve at a time, of a list's bytes (what `KpfResAnswerCall` writes out of what a
    /// call's statement says).
    pub fn hash_of(sid: &[u8; 32], time: i64, list: &[u8]) -> [u8; 32] {
        blake2b(&[i9(12), p33(sid), i9(NOTE_CALL), i9(time), p33(&blake2b(list))].concat())
    }

    pub fn hash(&self) -> [u8; 32] {
        Called::hash_of(&self.sid, self.time, &self.body())
    }

    /// What the call's output holds: half of what the reserve's output held beside what the reserve holds (an output
    /// under a covenant weighs four times a plain one in a block, and a call close writes the call again beside a
    /// note: at a note's least the two were four fifths of a block).
    pub fn value(&self) -> i64 {
        CALL_HOLD
    }
}

/// What a withdrawal states (kind 5): the amount, and a price a row.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Draw {
    pub amount: i64,
    pub prices: Places<i64>,
}

impl Draw {
    /// The amount and the prices of a statement's trace (docs 17.8b): for each row the price its list has at the
    /// place the row names (nothing where it names none). What the statement says is the trace: `Reserve::traced`.
    pub fn read(said: &[u8]) -> Option<Draw> {
        let t = Traced::read(said)?;
        let mut prices = Places::<i64>::default();
        for (p, r) in prices.iter_mut().zip(&t.rows) {
            *p = usize::try_from(r.at).ok().and_then(|i| t.list.get(i)).map_or(0, |e| e.price);
        }
        Some(Draw { amount: t.amount, prices })
    }
}

// The engine's integers are 64 bits and checked: a sum or a product beyond them fails the script. These follow the
// scripts' arithmetic step by step and are `None` where the script would fail.
fn worth(n: i64, sc: i64, p: i64) -> Option<i64> {
    (n / sc).checked_mul(p)?.checked_add((n % sc).checked_mul(p / sc)?)?.checked_add((n % sc).checked_mul(p % sc)? / sc)
}

fn rate_up(w: i64, r: i64) -> Option<i64> {
    (w / BPS).checked_mul(r)?.checked_add((w % BPS).checked_mul(r)?.checked_add(BPS - 1)? / BPS)
}

/// The rate on the gross: half the maintenance rate less three times the tolerance. What a book that is netted
/// keeps for the time between one side's close and a call (`docs/ARCHITECTURE-CLEARING.md` 12).
pub fn gross_rate(t: &crate::cross::XTerms) -> i64 {
    // (Counted without wrapping: a reserve is opened with any terms, and a script's same steps fail where they do
    // not fit 64 bits. Review T23, L3.)
    (t.mmr_bps.saturating_sub(t.g_bps.saturating_mul(3)) / 2).max(0)
}

/// The rate on the gross at the upper level (docs 17.8f, S1): half of the rate on the gross and the lower rate on the
/// net together, and the tolerance more than the rate on the gross at the least. A book netted whole then holds
/// what one of its sides alone is asked at the lower level: a reserve that held its upper requirement is at or above
/// its lower level after any of its legs leave. (It was the rate and the tolerance: 2.25 % where this is 3.13 %,
/// at a maintenance rate of 5 % and a tolerance of 0.5 %.)
pub fn gross_rate_up(t: &crate::cross::XTerms) -> i64 {
    let (lo, net) = (gross_rate(t), t.mmr_bps.saturating_sub(t.g_bps));
    if net >= lo.saturating_add(t.g_bps.saturating_mul(2)) {
        lo.saturating_add(net).saturating_add(1) / 2
    } else {
        lo.saturating_add(t.g_bps)
    }
}

/// The requirement at its upper level (`up`: the rate on the net counted the tolerance more, the rate on the gross
/// at its upper level; a withdrawal and an entry are held to
/// it) or its lower (the rate on the net the tolerance less; a call is right below it), of the notional `wn` of the
/// net units and `wg` of the gross.
fn need_of(wn: i64, wg: i64, t: &crate::cross::XTerms, up: bool) -> Option<i64> {
    let (rn, rg) = if up { (t.mmr_bps.saturating_add(t.g_bps), gross_rate_up(t)) } else { (t.mmr_bps.saturating_sub(t.g_bps).max(0), gross_rate(t)) };
    rate_up(wn, rn)?.checked_add(rate_up(wg, rg)?)
}

impl Reserve {
    /// The bond of a statement on the reserve: its bond rate of what it holds (`KpfStmtState`'s arithmetic).
    pub fn bond(&self) -> i64 {
        // (A withdrawal's bond is a KAS at the least: `KpfStmtState`. A withdrawal that is not the rule's, answered wrong by
        // its owner's other key, gives the reserve back for half of it, and no age holds a withdrawal: reviews 54 and
        // 56, F88, F101.)
        self.shell().bond().max(DRAW_BOND_MIN)
    }

    /// (The notional of the net units summed, of the gross, and what side B's net units are worth: above zero where it
    /// is long.) `None` where a row that has a market has no price within its limit, or a number is beyond 64 bits.
    fn worths(&self, p: &Places<i64>) -> Option<(i64, i64, i64)> {
        let (mut wn, mut wg, mut sn) = (0i64, 0i64, 0i64);
        for (row, p) in self.rows.iter().zip(p) {
            if row.key.market == [0; 32] {
                continue;
            }
            if *p <= 0 || *p > row.price_max || row.scale <= 0 {
                return None;
            }
            let w = worth(row.net.checked_abs()?, row.scale, *p)?;
            wn = wn.checked_add(w)?;
            sn = if row.net < 0 { sn.checked_sub(w)? } else { sn.checked_add(w)? };
            wg = wg.checked_add(worth(row.gross.checked_abs()?, row.scale, *p)?)?;
        }
        Some((wn, wg, sn))
    }

    /// What the reserve is asked at the prices `p` (one a row), at its upper level, with `KpfResAnswerWithdraw`'s
    /// arithmetic: the maintenance rate of the notional of every row's net units and the rate on the gross of the
    /// notional of every row's gross units, each counted the tolerance more.
    pub fn requirement(&self, p: impl Into<Places<i64>>) -> Option<i64> {
        self.level(p, true)
    }

    /// The requirement at its upper level (`up`) or its lower.
    pub fn level(&self, p: impl Into<Places<i64>>, up: bool) -> Option<i64> {
        let (wn, wg, _) = self.worths(&p.into())?;
        need_of(wn, wg, &self.t, up)
    }

    /// The reserve's equity at the prices `p`: what it holds, and what its net units are worth there, less what its
    /// legs were opened at.
    pub fn equity(&self, p: impl Into<Places<i64>>) -> Option<i64> {
        let (_, _, sn) = self.worths(&p.into())?;
        self.held.checked_add(sn)?.checked_sub(self.basis)
    }

    /// `KpfResAnswerWithdraw`, step by step: whether the end of a withdrawal is within the rule before its outputs are looked at
    /// (`Some(true)`), is not (`Some(false)`), or cannot be computed by the script (`None`: a sum or a product is
    /// beyond 64 bits, and the script fails whatever verdict is shown). Where it cannot be computed nobody answers
    /// a dispute of the end, the dispute lapses and the withdrawal ends with both bonds returned: such a reserve is withdrawn
    /// from only while nobody disputes. Its rows are that large only by legs its owner signed for.
    pub fn draw_end_judged(&self, d: &Draw, stater_key: &[u8; 32], t0: i64) -> Option<bool> {
        let mut ok = *stater_key == self.owner && d.amount > 0;
        let (mut wn, mut wg, mut sn) = (0i64, 0i64, 0i64);
        for (row, p) in self.rows.iter().zip(&d.prices) {
            if row.key.market == [0; 32] {
                continue;
            }
            let (net, gross) = (row.net.checked_abs()?, row.gross.checked_abs()?);
            if *p <= 0 || *p > row.price_max || row.scale <= 0 {
                ok = false;
            }
            if ok {
                let w = worth(net, row.scale, *p)?;
                wn = wn.checked_add(w)?;
                sn = if row.net < 0 { sn.checked_sub(w)? } else { sn.checked_add(w)? };
                wg = wg.checked_add(worth(gross, row.scale, *p)?)?;
            }
        }
        let need = need_of(wn, wg, &self.t, true)?;
        // Of coins it holds; its equity then at the upper level; not while it is called. (The script computes the
        // equity whatever it found before: where that does not fit it gives no verdict. And the engine's numbers
        // have no least value of 64 bits.)
        let has = self.held.checked_sub(d.amount)?;
        let equity = has.checked_add(sn)?.checked_sub(self.basis)?;
        if has == i64::MIN || equity == i64::MIN || has.checked_add(sn)? == i64::MIN {
            return None;
        }
        // (Not before the time the reserve says; and the time a withdrawal writes is computed whatever was found.)
        self.draw_time(t0)?;
        Some(ok && has >= 0 && self.called == 0 && equity >= need && t0 >= self.cooldown)
    }

    /// The time a withdrawal stated at `t0` writes, before which no withdrawal is stated again: its own time and twice the
    /// longest a statement lives (the max delay and two dispute periods). It stands where a position has its
    /// expiry (`docs` 14.5).
    pub fn draw_time(&self, t0: i64) -> Option<i64> {
        let life = self.t.late_daa.checked_add(self.dispute_period.checked_mul(2)?)?;
        t0.checked_add(life.checked_mul(2)?).filter(|x| *x != i64::MIN)
    }

    /// The reserve once `amount` is withdrawn by a withdrawal stated at `t0`.
    pub fn drawn(&self, amount: i64, t0: i64) -> Reserve {
        Reserve { held: self.held - amount, cooldown: self.draw_time(t0).unwrap_or(self.cooldown), ..*self }
    }

    /// `KpfResAnswerWithdraw`: whether the end of a withdrawal stated by `stater_key` is right for this reserve, whose output held
    /// `held` when it was stated.
    pub fn draw_end_right(&self, d: &Draw, stater_key: &[u8; 32], outs: &Outs, held: i64, t0: i64) -> bool {
        if self.draw_end_judged(d, stater_key, t0) != Some(true) {
            return false;
        }
        Outs::of(&[Out { key: false, to: self.drawn(d.amount, t0).hash(), value: held - d.amount }, Out { key: true, to: *stater_key, value: d.amount }]).is_some_and(|o| o == *outs)
    }

    /// `KpfResAnswerPrice`: whether the price of the row `r` (1 to 4) of a withdrawal is within the tolerance of the
    /// committee's `c`. A row with no market is of nothing: right.
    pub fn draw_price_right(&self, d: &Draw, r: usize, c: i64) -> bool {
        let Some(row) = self.rows.get(r.wrapping_sub(1)) else { return true };
        if row.key.market == [0; 32] {
            return true;
        }
        let (a, g) = (d.prices[r - 1], self.t.g_bps);
        let p = c.min(row.price_max);
        a > 0 && a >= p * (BPS - g) / BPS && a <= ((p * (BPS + g) + BPS - 1) / BPS).min(row.price_max)
    }

    /// The first point of a stated withdrawal that is wrong at the committee's prices `c` (one a row): 0 the end, r the
    /// price of row r. `None`: the withdrawal is the rule's.
    pub fn draw_wrong_point(&self, d: &Draw, stater_key: &[u8; 32], outs: &Outs, held: i64, t0: i64, c: impl Into<Places<i64>>) -> Option<i64> {
        match self.traced(d, false) {
            Some(t) => self.trace_wrong_point(&t, false, stater_key, outs, held, t0, c),
            None => Some(0),
        }
    }

    /// The first point of a stated trace that is wrong, at the committee's prices `c` (one a row of the ledger):
    /// 0 the end, 1 to 4 a row, 4 + e the price e of the list (docs 17.8b). `None`: it is the rule's.
    #[allow(clippy::too_many_arguments)]
    pub fn trace_wrong_point(&self, t: &Traced, call: bool, stater_key: &[u8; 32], outs: &Outs, held: i64, t0: i64, c: impl Into<Places<i64>>) -> Option<i64> {
        let end = if call { self.call_trace_end_right(t, stater_key, outs, held, t0) } else { self.draw_trace_end_right(t, stater_key, outs, held, t0) };
        if !end {
            return Some(0);
        }
        if let Some(r) = (1..=RESERVE_ROWS).find(|r| self.trace_row_judged(t, *r, call) != Some(true)) {
            return Some(r as i64);
        }
        let c: Places<i64> = c.into();
        // (An entry no row is of is priced as any other, at a price this is not given: only its order and its expiry
        // are judged here. Review T9, Q2.)
        let cited = |x: &Priced| self.rows.iter().position(|r| r.key.market == x.market && !r.no_market()).map_or(x.price, |i| c[i]);
        (1..=t.list.len()).find(|e| !self.trace_price_right(t, *e, cited(&t.list[*e - 1]))).map(|e| 4 + e as i64)
    }

    /// `KpfResAnswerWithdraw`, of a trace: whether the end of a withdrawal is right, its outputs with it.
    pub fn draw_trace_end_right(&self, t: &Traced, stater_key: &[u8; 32], outs: &Outs, held: i64, t0: i64) -> bool {
        if self.draw_trace_end_judged(t, stater_key, t0) != Some(true) {
            return false;
        }
        Outs::of(&[Out { key: false, to: self.drawn(t.amount, t0).hash(), value: held - t.amount }, Out { key: true, to: *stater_key, value: t.amount }]).is_some_and(|o| o == *outs)
    }

    /// The outputs of a call that is the rule's by its trace: the reserve called, the call (of the list the trace
    /// says), and the fee to the caller.
    pub fn call_trace_outs(&self, t: &Traced, stater_key: &[u8; 32], t0: i64, held: i64) -> Option<Outs> {
        let (ok, pay) = self.call_trace_end_judged(t, t0, held)?;
        if !ok {
            return None;
        }
        let next = Reserve { held: self.held - pay, called: t0, ..*self };
        let mut v = vec![(Out { key: false, to: next.hash(), value: held - pay - CALL_HOLD }, false), (Out { key: false, to: Called::hash_of(&self.sid, t0, &t.list_bytes()), value: CALL_HOLD }, true)];
        if pay > 0 {
            v.push((Out { key: true, to: *stater_key, value: pay }, false));
        }
        Outs::with_notes(&v)
    }

    /// `KpfResAnswerCall`, of a trace: whether the end of a call is right, its outputs with it.
    pub fn call_trace_end_right(&self, t: &Traced, stater_key: &[u8; 32], outs: &Outs, held: i64, t0: i64) -> bool {
        self.call_trace_outs(t, stater_key, t0, held).is_some_and(|o| o == *outs)
    }

    /// The most the owner withdraws at the prices `p`.
    pub fn draw_max(&self, p: impl Into<Places<i64>>) -> i64 {
        let p: Places<i64> = p.into();
        if self.called != 0 {
            return 0;
        }
        match (self.equity(p), self.requirement(p)) {
            (Some(e), Some(need)) => (e - need).min(self.held).max(0),
            _ => 0,
        }
    }

    /// The statement of a withdrawal of `amount` at the prices `p` by the reserve's holder, on a reserve whose output holds
    /// `held`. Refused where the reserve would hold less than its requirement at those prices.
    pub fn draw(&self, amount: i64, p: impl Into<Places<i64>>, t0: i64, held: i64) -> Result<(Statement, Draw)> {
        if !crate::thin::statable_time(t0) {
            return Err(Error::Invalid(format!("a withdrawal is stated at a time of the members' grid, a multiple of {} DAA (`KpfStmtState`): {t0} is not", crate::thin::GRID)));
        }
        let p: Places<i64> = p.into();
        let d = Draw { amount, prices: p };
        let outs = Outs::of(&[Out { key: false, to: self.drawn(amount, t0).hash(), value: held - amount }, Out { key: true, to: self.owner, value: amount }]).ok_or_else(|| Error::Invalid("the withdrawal's outputs".into()))?;
        if !self.draw_end_right(&d, &self.owner, &outs, held, t0) {
            return Err(Error::Invalid(format!("the reserve would hold less than its requirement at these prices (it holds {}, and is asked {:?}), or the amount is not above zero, or it is stated before the time the reserve says ({})", self.held, self.requirement(p), self.cooldown)));
        }
        let t = self.traced(&d, false).ok_or_else(|| Error::Invalid("the rows at these prices are beyond what is counted: nobody states this withdraw".into()))?;
        Ok((Statement { position: self.hash(), dispute_period: self.dispute_period, max_delay: self.t.late_daa, kind: KIND_RESERVE_WITHDRAW, t0, arg: t.arg(), outs, bond: self.bond(), stater_key: self.owner, held }, d))
    }

    /// The bond of a call: the reserve's, no more than a hundred times the terms' least fee of a keeper, then no less
    /// than a hundredth of what the reserve holds, and no less than a note's least (`KpfStmtState`: a reserve that holds
    /// nothing is called still, and a large one by anyone; the floor of a hundredth wins over the cap, step 1, T30
    /// H4: a false call stakes a hundredth of what it can take, however large the reserve).
    pub fn call_bond(&self) -> i64 {
        // (The cap where it is a number a script computes: review 54, F91.)
        let b = self.shell().bond();
        (if self.t.keeper_fee_min <= i64::MAX / CALL_BOND_FEES { b.min(CALL_BOND_FEES * self.t.keeper_fee_min) } else { b }).max(self.held / CALL_HELD_DIV).max(NOTE_MIN)
    }

    /// Whether `stater_key` may state `kind` on this reserve (`KpfStmtState`, step 1): a withdrawal its owner alone, a call anyone.
    pub fn may_state(&self, kind: i64, stater_key: &[u8; 32]) -> bool {
        crate::thin::may_state(kind, &self.owner, &[0; 32], stater_key)
    }

    /// `KpfResAnswerCall`, step by step, before the outputs are looked at: whether a call at the prices `d` says (and
    /// nothing where a withdrawal says its amount), stated at `t0` on the reserve whose output held `held`, is within the
    /// rule; and what the caller is paid out of what the reserve holds. `None` where the script computes no verdict
    /// (a sum or a product beyond 64 bits). The prices are each moved the tolerance in the reserve's favour: up
    /// where its side is long in the row, down where it is short or has no net unit.
    pub fn call_end_judged(&self, d: &Draw, t0: i64, held: i64) -> Option<(bool, i64)> {
        let mut ok = d.amount == 0 && t0 > 0;
        let g = self.t.g_bps;
        let (mut wn, mut wg, mut sn) = (0i64, 0i64, 0i64);
        for (row, p) in self.rows.iter().zip(&d.prices) {
            if row.key.market == [0; 32] {
                continue;
            }
            let (net, gross) = (row.net.checked_abs()?, row.gross.checked_abs()?);
            let pm = row.price_max;
            if *p <= 0 || *p > pm || row.scale <= 0 {
                ok = false;
            }
            if ok {
                let down = p.checked_mul(BPS - g)? / BPS;
                let q = if row.net > 0 { (p.checked_mul(BPS + g)?.checked_add(BPS - 1)? / BPS).min(pm) } else { down };
                let w = worth(net, row.scale, q)?;
                wn = wn.checked_add(w)?;
                sn = if row.net < 0 { sn.checked_sub(w)? } else { sn.checked_add(w)? };
                wg = wg.checked_add(worth(gross, row.scale, q)?)?;
            }
        }
        let need = need_of(wn, wg, &self.t, false)?;
        let with = self.held.checked_add(sn)?;
        let equity = with.checked_sub(self.basis)?;
        if with == i64::MIN || equity == i64::MIN {
            return None;
        }
        // (The fee whole, or none: a part of it is no payable amount.)
        let fee = self.t.keeper_fee_min.max(0);
        let pay = if self.held < fee { 0 } else { fee };
        let left = held.checked_sub(pay)?.checked_sub(CALL_HOLD)?;
        Some((ok && self.called == 0 && equity < need && left >= CALL_HOLD, pay))
    }

    /// Whether a call is due at the prices `p`: what `call_end_judged` computes, for whoever watches.
    pub fn call_due(&self, p: impl Into<Places<i64>>) -> bool {
        self.call_end_judged(&Draw { amount: 0, prices: p.into() }, 1, i64::MAX / 2).is_some_and(|(ok, _)| ok)
    }

    /// The reserve called at `t0`, having paid `pay`; and the call, at the prices `p`. (The call names the market of
    /// every futures row that has a unit: a head of no unit is in no list. Review T17, V4. With units in option rows
    /// the list is the trace's: with the call close for option legs, 17.8j's step C.)
    pub fn called_at(&self, p: impl Into<Places<i64>>, t0: i64, pay: i64) -> (Reserve, Called) {
        (Reserve { held: self.held - pay, called: t0, ..*self }, Called { sid: self.sid, time: t0, heads: self.rows.map(|r| if r.gross != 0 || r.net != 0 { r.head() } else { RowHead::default() }), prices: p.into() })
    }

    /// As `called_at`, of a reserve whose tree is `books` (docs 17.8j, C4; review T17, V4): the call names the market
    /// of every row that has a unit, a futures row's and an option row's by its market's head among the four: the
    /// list a call's trace says (`traced_with`).
    pub fn called_at_with(&self, ledger: &crate::ledger::Ledger, p: impl Into<Places<i64>>, t0: i64, pay: i64) -> (Reserve, Called) {
        let dated: Vec<[u8; 32]> = ledger.in_order().iter().skip(1).filter(|r| r.gross != 0).map(|r| r.key.market).collect();
        let heads = self.rows.map(|r| if r.gross != 0 || r.net != 0 || (!r.no_market() && dated.contains(&r.key.market)) { r.head() } else { RowHead::default() });
        (Reserve { held: self.held - pay, called: t0, ..*self }, Called { sid: self.sid, time: t0, heads, prices: p.into() })
    }

    /// The outputs of a call that is the rule's: the reserve called, the call, and the fee to the caller.
    pub fn call_outs(&self, d: &Draw, stater_key: &[u8; 32], t0: i64, held: i64) -> Option<Outs> {
        let (ok, pay) = self.call_end_judged(d, t0, held)?;
        if !ok {
            return None;
        }
        let (next, call) = self.called_at(&d.prices, t0, pay);
        let mut v = vec![(Out { key: false, to: next.hash(), value: held - pay - CALL_HOLD }, false), (Out { key: false, to: call.hash(), value: call.value() }, true)];
        if pay > 0 {
            v.push((Out { key: true, to: *stater_key, value: pay }, false));
        }
        Outs::with_notes(&v)
    }

    /// `KpfResAnswerCall`: whether the end of a call stated by `stater_key` is right for this reserve, whose output held
    /// `held` when it was stated.
    pub fn call_end_right(&self, d: &Draw, stater_key: &[u8; 32], outs: &Outs, held: i64, t0: i64) -> bool {
        self.call_outs(d, stater_key, t0, held).is_some_and(|o| o == *outs)
    }

    /// The first point of a stated call that is wrong at the committee's prices `c` (one a row): 0 the end, r the
    /// price of row r. `None`: the call is the rule's.
    pub fn call_wrong_point(&self, d: &Draw, stater_key: &[u8; 32], outs: &Outs, held: i64, t0: i64, c: impl Into<Places<i64>>) -> Option<i64> {
        match self.traced(d, true) {
            Some(t) => self.trace_wrong_point(&t, true, stater_key, outs, held, t0, c),
            None => Some(0),
        }
    }

    /// The statement of a call at the prices `p` by `stater_key` (anyone), on a reserve whose output holds `held`.
    /// Refused where the reserve is not below its lower level at those prices.
    pub fn call(&self, p: impl Into<Places<i64>>, t0: i64, held: i64, stater_key: [u8; 32]) -> Result<(Statement, Draw)> {
        if !crate::thin::statable_time(t0) {
            return Err(Error::Invalid(format!("a call is stated at a time of the members' grid, a multiple of {} DAA (`KpfStmtState`): {t0} is not", crate::thin::GRID)));
        }
        let d = Draw { amount: 0, prices: p.into() };
        let outs = self.call_outs(&d, &stater_key, t0, held).ok_or_else(|| Error::Invalid("no call is due at these prices: the reserve's equity, each price moved the tolerance in its favour, is at its lower level or above; or the reserve is called; or a row that has a market has no price".into()))?;
        let t = self.traced(&d, true).ok_or_else(|| Error::Invalid("the rows at these prices are beyond what is counted: nobody states this call".into()))?;
        Ok((Statement { position: self.hash(), dispute_period: self.dispute_period, max_delay: self.t.late_daa, kind: KIND_CALL, t0, arg: t.arg(), outs, bond: self.call_bond(), stater_key, held }, d))
    }

    /// `KpfResCallPay.pay`: an IOU is paid its share by its called reserve, once no row has a unit: the
    /// amount times what the reserve holds over what it owes, rounded down, and no more than the amount. Above 3,000,000,000 sompi
    /// owed both are counted in a larger unit (what is owed rounded up, what is held down), so that no product
    /// is beyond a script's numbers. The reserve after, and what is paid.
    pub fn claim_paid(&self, r: &Rest) -> Result<(Reserve, i64)> {
        self.claim_paid_at(&r.claim(), i64::MAX).map(|(s, pay, _)| (s, pay))
    }

    /// The time from which a called reserve pays its claims: the call's time, a max delay and three dispute periods
    /// (every statement of before the call is applied by then, and its note counted).
    pub fn claims_time(&self) -> Option<i64> {
        self.called.checked_add(self.t.late_daa)?.checked_add(self.dispute_period.checked_mul(3)?)
    }

    /// `KpfResCallPay.pay` (docs 17.8c): a claim is paid by its called reserve, once no row has a unit and an input
    /// of the transaction landed at `landed`, at or after the time of the claims. W is all the reserve ever held
    /// for its claims (what it holds and what it has paid). The first class: the amount where W covers what is
    /// owed, else its part of W over what is owed, rounded down (above 3,000,000,000 sompi owed both are counted
    /// in a larger unit: what is owed rounded up, W down); less what it was paid, and no more than is held or
    /// than its class is still owed. The second class, of what W has beyond what the first is owed, the same.
    /// A part below a note's least waits; a claim that is whole thereby is spent whatever its size. The reserve
    /// after, what is paid, and the claim as it goes on where it is not whole.
    pub fn claim_paid_at(&self, c: &Claim, landed: i64) -> Result<(Reserve, i64, Option<Claim>)> {
        let no = |why: &str| Err(Error::Invalid(format!("the claim is not paid: {why}")));
        // (By the sum of the gross of every row, as `KpfResCallPay`: a market's head of no unit may stand. T17, V3.)
        if c.sid != self.sid || self.called == 0 || self.gross_sum() != 0 {
            return no("a claim is paid by its reserve, called, once no row of it has a unit");
        }
        if self.claims_time().is_none_or(|t| landed < t) {
            return no("no claim is paid before the call's time, a max delay and three dispute periods");
        }
        let (c1, d1, c2, d2, h) = (self.owed, self.claims.paid1, self.claims.owed2, self.claims.paid2, self.held);
        if c.paid1 < 0 || c.paid1 > c.amount1 || c.amount1 > c1 || c.paid2 < 0 || c.paid2 > c.amount2 || c.amount2 > c2 || c.amount1.checked_add(c.amount2).is_none_or(|x| x <= 0) || h < 0 {
            return no("its amounts are no less than what it was paid and no more than its reserve owes its class");
        }
        let beyond = || Error::Invalid("the claim is not paid: a sum is beyond what is counted".into());
        let w = h.checked_add(d1).and_then(|x| x.checked_add(d2)).ok_or_else(beyond)?;
        let part = |a: i64, over: i64, of: i64| {
            let u = [(3_000_000_000_000_000_000i64, 1_000_000_000_000i64), (3_000_000_000_000_000, 1_000_000_000), (3_000_000_000_000, 1_000_000), (3_000_000_000, 1_000)].iter().find(|(at, _)| of >= *at).map(|(_, u)| *u).unwrap_or(1);
            let (x, o) = (over / u, (of - 1) / u + 1);
            (a / o) * x + (a % o) * x / o
        };
        let e1 = if w >= c1 { c.amount1 } else { part(c.amount1, w, c1) };
        let p1 = (e1 - c.paid1).min(h).min(c1 - d1).max(0);
        let s = w - c1;
        let e2 = if s <= 0 {
            0
        } else if s >= c2 {
            c.amount2
        } else {
            part(c.amount2, s, c2)
        };
        let p2 = (e2 - c.paid2).min(s - d2).min(c2 - d2).max(0);
        let pay = p1 + p2;
        let whole = c.paid1 + p1 == c.amount1 && c.paid2 + p2 == c.amount2;
        if pay < NOTE_MIN && !whole {
            return no("its part is below a note's least: it waits");
        }
        let next = Reserve { held: h - pay, claims: Claims { paid1: d1 + p1, owed2: c2, paid2: d2 + p2 }, ..*self };
        Ok((next, pay, (!whole).then_some(Claim { paid1: c.paid1 + p1, paid2: c.paid2 + p2, ..*c })))
    }

    /// `KpfResCallPay.end`: the call ends where no row has a unit and nothing is owed by claims: the reserve not
    /// called.
    pub fn call_off(&self, call: &Called) -> Result<Reserve> {
        if call.sid != self.sid || self.called == 0 || self.gross_sum() != 0 || self.claims.paid1 != self.owed || self.claims.paid2 != self.claims.owed2 {
            return Err(Error::Invalid("a call ends where its reserve is called, no row of it has a unit and what it has paid its claims is what it owes them".into()));
        }
        Ok(Reserve { called: 0, owed: 0, claims: Claims::default(), ..*self })
    }

    /// The form a statement on the reserve shows: its terms and the ledger's hash.
    pub fn form(&self) -> Vec<u8> {
        [self.terms(), self.books_hash().to_vec()].concat()
    }
}

// ---------------------------------------------------------------- a withdrawal and a call as traces (docs 17.8b)

/// Eight bytes as a script reads a number: the magnitude, and the top bit its sign.
fn num8(b: &[u8]) -> i64 {
    let mut x: [u8; 8] = b.try_into().expect("eight bytes");
    let below = x[7] & 0x80 != 0;
    x[7] &= 0x7f;
    let m = i64::from_le_bytes(x);
    if below { -m } else { m }
}

/// A price of the list a withdrawal and a call say (docs 17.8b), 56 bytes: a market, plain (one entry a market, whatever
/// rows are its), its price's limit, an expiry (nothing: the price now) and the price.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Priced {
    pub market: [u8; 32],
    pub limit: i64,
    pub day: i64,
    pub price: i64,
}

impl Priced {
    pub fn bytes(&self) -> Vec<u8> {
        [self.market.to_vec(), sm8(self.limit).to_vec(), sm8(self.day).to_vec(), sm8(self.price).to_vec()].concat()
    }

    /// What the list is ordered by: the market's 32 bytes as four numbers of 8 bytes, then the expiry.
    pub fn numbers(&self) -> [i64; 5] {
        let m = |i: usize| num8(&self.market[8 * i..8 * i + 8]);
        [m(0), m(1), m(2), m(3), self.day]
    }

    pub fn below(&self, o: &Priced) -> bool {
        self.numbers() < o.numbers()
    }
}

/// A row of a withdrawal's or a call's trace, 40 bytes: the row's place in the ledger, the place of its price in the
/// list, and the three sums up to and with it: what the net units are worth, what the gross units are worth, and
/// what the clearing side's net units are worth signed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TraceRow {
    pub place: i64,
    pub at: i64,
    pub wn: i64,
    pub wg: i64,
    pub sn: i64,
}

/// By what an option row is taken out of a reserve's ledger (docs 17.8j, 4): its owner's signature; its expiry's leaf, written;
/// or the reserve being called.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RowOutBy {
    Owner,
    DayWritten,
    Called,
}

impl Reserve {
    /// `KpfResPutRowOption.put` (docs 17.8j, 2 and 4): the owner lists an option row. `books` are the reserve's (their root is
    /// its root). The row `r` of the four is the market's futures row, whose scale and limit the row takes; or an
    /// empty place where no row is the market's, which becomes its head with no unit. Its ninth field counts the
    /// market's leaves in the tree: one more, and two where the expiry's leaf is put in with the row. Not while the
    /// reserve is called.
    pub fn row_in(&self, ledger: &crate::ledger::Ledger, key: Key, scale: i64, limit: i64, r: usize, place: usize, place_day: Option<usize>) -> Result<(Reserve, crate::ledger::Ledger)> {
        let no = |why: &str| Err(Error::Invalid(format!("no row is put into the reserve's ledger: {why}")));
        if self.called != 0 {
            return no("it is called");
        }
        if ledger.root() != self.root {
            return no("the ledger shown is not the reserve's");
        }
        let head = RowHead { key: Key::futures(key.market), scale, price_max: limit };
        let Some(row) = self.rows.get(r).filter(|_| r < RESERVE_ROWS).copied() else { return no("it has four rows") };
        if row.head() != head {
            let free = row == ReserveRow::EMPTY && !self.rows.iter().any(|x| x.key == head.key);
            if !free || !head.key.well_made() || scale <= 0 || scale > crate::state::SCALE_MAX || limit <= 0 || limit > crate::cross::MARGIN_MAX {
                return no("the row named is not its market's, nor an empty place for a market that has none and is one, of a scale and a limit within bounds");
            }
        }
        let next = ledger.listed(key, scale, limit, place, place_day)?;
        let mut s = *self;
        let more = if place_day.is_some() { 2 } else { 1 };
        s.rows[r] = ReserveRow { entered: row.entered + more, ..ReserveRow::of(head, row.net, row.gross) };
        s.root = next.root();
        Ok((s, next))
    }

    /// `KpfResRemoveRowOption.out` (docs 17.8j, 4): an option row of no unit is taken out by the owner, by anyone once its expiry's
    /// leaf is written, or by anyone where the reserve is called; an expiry's leaf by anyone, where no row of its expiry
    /// stands. The market's futures row counts one less, and is the empty row where it counts nothing and has no
    /// unit.
    pub fn row_out(&self, ledger: &crate::ledger::Ledger, key: &Key, by: RowOutBy) -> Result<(Reserve, crate::ledger::Ledger)> {
        let no = |why: &str| Err(Error::Invalid(format!("no row is taken out of the reserve's ledger: {why}")));
        if ledger.root() != self.root {
            return no("the ledger shown is not the reserve's");
        }
        let Some(r) = self.rows.iter().take(RESERVE_ROWS).position(|x| x.key == Key::futures(key.market) && !x.no_market()) else { return no("its market has no row among the four") };
        if key.is_dated() {
            let written = ledger.row(&Key::day_of(key.market, key.day)).and_then(|l| l.day_said()).is_some_and(|x| x != crate::ledger::DaySaid::NotWritten);
            let may = match by {
                RowOutBy::Owner => true,
                RowOutBy::DayWritten => written,
                RowOutBy::Called => self.called != 0,
            };
            if !may {
                return no("its day's leaf is not written, and the reserve is not called: its owner takes it out");
            }
        }
        let next = ledger.unlisted(key)?;
        let mut s = *self;
        let row = &mut s.rows[r];
        row.entered -= 1;
        if row.entered < 0 {
            return no("the market's row counts no leaf");
        }
        if row.entered == 0 && row.net == 0 && row.gross == 0 {
            *row = ReserveRow::EMPTY;
        }
        s.root = next.root();
        Ok((s, next))
    }
}

/// What a withdrawal (kind 5) and a call (kind 11) say (docs 17.8b): an amount (a call's is nothing), the list of prices
/// in order, and a row of the trace a row of the ledger. `e` and `n` are the two counts as they are written (the
/// list's and the rows' lengths, where the statement is well made).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Traced {
    pub amount: i64,
    pub e: i64,
    pub list: Vec<Priced>,
    pub n: i64,
    pub rows: Vec<TraceRow>,
    /// A row a leaf of the tree of option rows, in the tree's order, the head's leaf first (docs 17.8j, 6): none for
    /// a reserve whose tree has the head's leaf alone.
    pub dated: Vec<DatedTrace>,
}

/// The byte that begins the option rows of a trace, after the four rows: with it a statement that has them is of an
/// odd length beyond a trace's 184 bytes, and one that has none is of an even one.
pub const DATED_TAG: u8 = 0x44;
/// The most option rows a trace says: the head's leaf and the sixty-three a tree has beside it.
pub const DATED_MAX: usize = 64;

/// A row of a trace that is of a leaf of the tree (an option row, or an expiry's leaf), 80 bytes: the leaf's place, the
/// place of its market's price in the list, the three sums of a trace's row up to and with it, what the option rows
/// are asked up to and with it, and the hash of the key the leaf names.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DatedTrace {
    pub place: i64,
    pub at: i64,
    pub wn: i64,
    pub wg: i64,
    pub sn: i64,
    pub ro: i64,
    pub nk: [u8; 32],
}

impl DatedTrace {
    pub fn bytes(&self) -> Vec<u8> {
        [[self.place, self.at, self.wn, self.wg, self.sn, self.ro].into_iter().flat_map(sm8).collect::<Vec<u8>>(), self.nk.to_vec()].concat()
    }
}

/// The point of a withdrawal's or a call's dispute that is the option row `k` of its trace (from 1; one beyond the last is
/// the point that no leaf is left out at the end).
pub fn trace_dated_point(k: usize) -> i64 {
    100 + k as i64
}

impl Traced {
    /// The list's bytes: what a call's object holds.
    pub fn list_bytes(&self) -> Vec<u8> {
        self.list.iter().flat_map(|p| p.bytes()).collect()
    }

    /// 184 bytes and 56 a price.
    pub fn said(&self) -> Vec<u8> {
        let rows: Vec<u8> = self.rows.iter().flat_map(|r| [r.place, r.at, r.wn, r.wg, r.sn].into_iter().flat_map(sm8).collect::<Vec<u8>>()).collect();
        let dated: Vec<u8> = if self.dated.is_empty() { vec![] } else { [vec![DATED_TAG], sm8(self.dated.len() as i64).to_vec(), self.dated.iter().flat_map(|r| r.bytes()).collect()].concat() };
        [sm8(self.amount).to_vec(), sm8(self.e).to_vec(), self.list_bytes(), sm8(self.n).to_vec(), rows, dated].concat()
    }

    pub fn arg(&self) -> [u8; 32] {
        blake2b(&self.said())
    }

    /// What is said read back, where its length is a trace's (the counts are read as they are written).
    pub fn read(said: &[u8]) -> Option<Traced> {
        if said.len() < 184 {
            return None;
        }
        let n = |at: usize| num8(&said[at..at + 8]);
        // (With option rows, of an odd length: the count of the list is read as it is written, and after the four
        // rows come a byte, a count and 80 bytes a row. Docs 17.8j, 6.)
        let has = (said.len() - 184) % 2 == 1;
        let e = if has { usize::try_from(n(8)).ok().filter(|e| *e <= RESERVE_ROWS)? } else { (said.len() - 184) / 56 };
        let base = 184 + 56 * e;
        let mut dated = vec![];
        if has {
            if said.len() < base + 9 + 80 || said[base] != DATED_TAG || (said.len() - base - 9) % 80 != 0 {
                return None;
            }
            let nd = (said.len() - base - 9) / 80;
            if nd > DATED_MAX || n(base + 1) != nd as i64 {
                return None;
            }
            dated = (0..nd).map(|i| base + 9 + 80 * i).map(|a| DatedTrace { place: n(a), at: n(a + 8), wn: n(a + 16), wg: n(a + 24), sn: n(a + 32), ro: n(a + 40), nk: said[a + 48..a + 80].try_into().expect("32 bytes") }).collect();
        } else if (said.len() - 184) % 56 != 0 || e > RESERVE_ROWS {
            return None;
        }
        let list = (0..e).map(|i| 16 + 56 * i).map(|a| Priced { market: said[a..a + 32].try_into().expect("32 bytes"), limit: n(a + 32), day: n(a + 40), price: n(a + 48) }).collect();
        let at = 16 + 56 * e;
        let rows = (0..RESERVE_ROWS).map(|i| at + 8 + 40 * i).map(|a| TraceRow { place: n(a), at: n(a + 8), wn: n(a + 16), wg: n(a + 24), sn: n(a + 32) }).collect();
        // (Only what is written back the same: a number of nothing has two forms in eight bytes, and a script
        // that compares bytes takes one. Review T5, R1.)
        Some(Traced { amount: n(0), e: n(8), list, n: n(at), rows, dated }).filter(|t| t.said() == said)
    }
}

impl Reserve {
    /// The price a row is counted at: the price said for a withdrawal; for a call the price moved the tolerance in the
    /// reserve's favour (up where its side is long in the row and no more than the limit, down otherwise).
    fn counted_at(&self, row: &ReserveRow, p: i64, call: bool) -> Option<i64> {
        if !call {
            return Some(p);
        }
        let g = self.t.g_bps;
        let down = p.checked_mul(BPS - g)? / BPS;
        Some(if row.net > 0 { (p.checked_mul(BPS + g)?.checked_add(BPS - 1)? / BPS).min(row.price_max) } else { down })
    }

    /// The trace of a withdrawal or a call at the prices `d` gives, one a row (docs 17.8b): the list of the rows' prices
    /// in order, and a row of the trace a row of the ledger. A row with no market, and a row whose price is not
    /// one (nothing, or beyond its limit), adds nothing: the second is answered wrong at its point. `None` where
    /// a notional or a sum is beyond 64 bits, and where two rows of one market are given two prices or have two
    /// limits (a market has one entry of the list): nobody states such a trace.
    pub fn traced(&self, d: &Draw, call: bool) -> Option<Traced> {
        let mut list: Vec<Priced> = vec![];
        // (A market's head of no unit is in no list and reads no price: docs 17.8j, 6.)
        for (r, p) in self.rows.iter().zip(&d.prices).filter(|(r, _)| !r.no_market() && (r.gross != 0 || r.net != 0)) {
            match list.iter().find(|x| x.market == r.key.market) {
                Some(x) if (x.limit, x.price) == (r.price_max, *p) => {}
                Some(_) => return None,
                None => list.push(Priced { market: r.key.market, limit: r.price_max, day: 0, price: *p }),
            }
        }
        list.sort_by_key(|p| p.numbers());
        let (mut wn, mut wg, mut sn) = (0i64, 0i64, 0i64);
        let mut rows = vec![];
        for (i, (row, p)) in self.rows.iter().zip(&d.prices).enumerate().take(RESERVE_ROWS) {
            let mut at = 0;
            if row.key.market != [0; 32] && (row.gross != 0 || row.net != 0) {
                at = list.iter().position(|x| x.market == row.key.market && x.limit == row.price_max)? as i64;
                if *p > 0 && *p <= row.price_max && row.scale > 0 {
                    let q = self.counted_at(row, *p, call)?;
                    let w = worth(row.net.checked_abs()?, row.scale, q)?;
                    wn = wn.checked_add(w)?;
                    sn = if row.net < 0 { sn.checked_sub(w)? } else { sn.checked_add(w)? };
                    wg = wg.checked_add(worth(row.gross.checked_abs()?, row.scale, q)?)?;
                }
            }
            rows.push(TraceRow { place: i as i64, at, wn, wg, sn });
        }
        Some(Traced { amount: d.amount, e: list.len() as i64, list, n: RESERVE_ROWS as i64, rows, dated: vec![] })
    }

    /// What an option row of an expiry to come adds to a trace at its market's price `p` (docs 17.8j, 6): to the clearing
    /// side's worth, what its net is worth exercised; to the gross's worth, its gross at the price; and what it is
    /// asked alone by a move of the rate. Where the clearing side wrote: what its net is worth exercised at the
    /// worse end, less the same now. Where it holds: what it is worth now less the same at the worse end, and all
    /// it is worth now where the strike is between the ends. A call counts it at the price moved the tolerance in
    /// the reserve's favour and at the lower rate. `None` beyond 64 bits.
    pub fn dated_adds(&self, row: &crate::ledger::Row, p: i64, call: bool) -> Option<(i64, i64, i64)> {
        let calls = row.key.of == crate::ledger::OF_CALLS;
        // (A call's price is moved up only where the row's worth to the reserve rises with it: it holds calls, or
        // wrote puts. With no net unit, down, as a futures row. Review T17, V2.)
        let (g, holds) = (self.t.g_bps, row.net > 0);
        let q = if !call {
            p
        } else if (holds && calls) || (row.net < 0 && !calls) {
            (p.checked_mul(BPS + g)?.checked_add(BPS - 1)? / BPS).min(row.price_max)
        } else {
            p.checked_mul(BPS - g)? / BPS
        };
        let rate = if call { (self.t.mmr_bps - g).max(0) } else { self.t.mmr_bps + g };
        let (l, u) = crate::backed_row::ends(q, rate)?;
        let u = u.min(row.price_max);
        let k = row.key.strike;
        let ex = |x: i64| if calls { x.checked_sub(k).map(|v| v.max(0)) } else { k.checked_sub(x).map(|v| v.max(0)) };
        let units = row.net.checked_abs()?;
        let w = |x: i64| worth(units, row.scale, ex(x)?);
        let (now, low, high) = (w(q)?, w(l)?, w(u)?);
        let asked = if row.net < 0 {
            low.max(high).checked_sub(now)?.max(0)
        } else if row.net > 0 && l < k && k < u {
            now
        } else if row.net > 0 {
            now.checked_sub(low.min(high))?.max(0)
        } else {
            0
        };
        Some((if row.net < 0 { now.checked_neg()? } else { now }, worth(row.gross, row.scale, q)?, asked))
    }

    /// The trace of a withdrawal or a call over the reserve's four rows and the leaves of `books` (its tree: their root
    /// is its root), at the time `t0`: `traced`, and a row a leaf. A leaf of no unit (an expiry's leaf among them)
    /// carries the sums. `None` as `traced`, and where an option row with a unit has no price or is past its expiry
    /// (a withdrawal is wrong over one, and a call's row of one is answered by another script: 17.8j, 6 and D).
    pub fn traced_with(&self, ledger: &crate::ledger::Ledger, d: &Draw, call: bool, t0: i64) -> Option<Traced> {
        let leaves: Vec<crate::ledger::Row> = ledger.in_order().into_iter().skip(1).collect();
        // (The list has the market of every row that has a unit: a futures row's, and an option row's by its market's
        // head among the four.)
        let mut list: Vec<Priced> = vec![];
        let price_of = |m: &[u8; 32]| self.rows.iter().zip(&d.prices).find(|(r, _)| r.key.market == *m && !r.no_market()).map(|(r, p)| (r.price_max, *p));
        for m in self.rows.iter().filter(|r| !r.no_market() && (r.gross != 0 || r.net != 0)).map(|r| r.key.market).chain(leaves.iter().filter(|r| r.gross != 0).map(|r| r.key.market)) {
            if !list.iter().any(|x| x.market == m) {
                let (limit, price) = price_of(&m)?;
                list.push(Priced { market: m, limit, day: 0, price });
            }
        }
        list.sort_by_key(|p| p.numbers());
        let (mut wn, mut wg, mut sn) = (0i64, 0i64, 0i64);
        let mut rows = vec![];
        for (i, (row, p)) in self.rows.iter().zip(&d.prices).enumerate().take(RESERVE_ROWS) {
            let mut at = 0;
            if row.key.market != [0; 32] && (row.gross != 0 || row.net != 0) {
                at = list.iter().position(|x| x.market == row.key.market && x.limit == row.price_max)? as i64;
                if *p > 0 && *p <= row.price_max && row.scale > 0 {
                    let q = self.counted_at(row, *p, call)?;
                    let w = worth(row.net.checked_abs()?, row.scale, q)?;
                    wn = wn.checked_add(w)?;
                    sn = if row.net < 0 { sn.checked_sub(w)? } else { sn.checked_add(w)? };
                    wg = wg.checked_add(worth(row.gross.checked_abs()?, row.scale, q)?)?;
                }
            }
            rows.push(TraceRow { place: i as i64, at, wn, wg, sn });
        }
        let mut ro = 0i64;
        let mut dated = vec![];
        // (The head's leaf is the first row where the tree has any other: it adds nothing and names the first.)
        if !leaves.is_empty() {
            let head = ledger.row(&Key::HEAD)?;
            dated.push(DatedTrace { place: ledger.place_of(&Key::HEAD)? as i64, at: 0, wn, wg, sn, ro, nk: head.next });
        }
        for leaf in &leaves {
            let mut at = 0;
            if leaf.gross != 0 {
                // (A row past its expiry is counted by its expiry's leaf: written, what it says and no price read; not
                // written, a withdrawal is wrong and a call counts it as a row of an expiry to come. Docs 17.8j, 6; D2.)
                let ended = if leaf.key.is_dated() && leaf.key.day <= t0 {
                    // (No withdrawal is traced over a row past its expiry that has a unit: review T19, X3.)
                    if !call {
                        return None;
                    }
                    Self::ended_adds(ledger, leaf)?
                } else {
                    None
                };
                if let Some(s) = ended {
                    sn = sn.checked_add(s)?;
                } else {
                    at = list.iter().position(|x| x.market == leaf.key.market && x.limit == leaf.price_max)? as i64;
                    let p = list[at as usize].price;
                    if !leaf.key.is_dated() || (leaf.key.day <= t0 && !call) || p <= 0 || p > leaf.price_max || leaf.scale <= 0 {
                        return None;
                    }
                    let (s, g, r) = self.dated_adds(leaf, p, call)?;
                    sn = sn.checked_add(s)?;
                    wg = wg.checked_add(g)?;
                    ro = ro.checked_add(r)?;
                }
            }
            dated.push(DatedTrace { place: ledger.place_of(&leaf.key)? as i64, at, wn, wg, sn, ro, nk: leaf.next });
        }
        Some(Traced { amount: d.amount, e: list.len() as i64, list, n: RESERVE_ROWS as i64, rows, dated })
    }

    /// `KpfResAnswerRowOption`: whether the option row `k` (from 1) of a trace is right for this ledger, at the time `t0`.
    /// The first is of the head's leaf (the fourth row's sums, and the key the head names); a later one of the leaf
    /// whose key the row before carries. One beyond the last is right where no key is left; with no option row
    /// said, where the head's leaf names none. `None` where the script
    /// computes no verdict: a sum beyond 64 bits; a hash carried that is no leaf's key; a call's row of an ended
    /// expiry with a unit (another script's: D).
    pub fn trace_dated_judged(&self, ledger: &crate::ledger::Ledger, t: &Traced, k: usize, call: bool, t0: i64) -> Option<bool> {
        if k == 0 || t.rows.len() != RESERVE_ROWS {
            return Some(false);
        }
        // (A point beyond the one after the last row is of nothing: right. Review T17, V1.)
        if k > t.dated.len() + 1 {
            return Some(true);
        }
        let head = ledger.row(&Key::HEAD)?;
        let last4 = t.rows[RESERVE_ROWS - 1];
        if t.dated.is_empty() {
            // (No option row is said: right where the head's leaf, shown, names none.)
            return Some(head.next == Key::HEAD.hash());
        }
        if k == 1 {
            // (The first is the head's leaf: at its place, the fourth row's sums, nothing asked, the key it names.)
            let cur = t.dated[0];
            return Some(ledger.place_of(&Key::HEAD) == usize::try_from(cur.place).ok() && (cur.wn, cur.wg, cur.sn, cur.ro) == (last4.wn, last4.wg, last4.sn, 0) && cur.nk == head.next);
        }
        let prev = t.dated[k - 2];
        if k == t.dated.len() + 1 {
            return Some(prev.nk == Key::HEAD.hash());
        }
        if prev.nk == Key::HEAD.hash() {
            return Some(false);
        }
        let cur = t.dated[k - 1];
        let leaf = ledger.leaves.iter().flatten().find(|r| r.key != Key::HEAD && r.key.hash() == prev.nk).copied()?;
        let mut ok = ledger.place_of(&leaf.key) == usize::try_from(cur.place).ok() && cur.nk == leaf.next;
        if leaf.gross == 0 {
            return Some(ok && (cur.wn, cur.wg, cur.sn, cur.ro) == (prev.wn, prev.wg, prev.sn, prev.ro));
        }
        if leaf.key.is_dated() && leaf.key.day <= t0 {
            // (An expired option: by its expiry's leaf, which the script is shown. Docs 17.8j, 6; D2.)
            ledger.row(&Key::day_of(leaf.key.market, leaf.key.day))?;
            if leaf.scale <= 0 {
                return Some(false);
            }
            // (A withdrawal is wrong while such a row has a unit, whatever its leaf says: review T19, X3.)
            if !call {
                return Some(false);
            }
            if let Some(s) = Self::ended_adds(ledger, &leaf)? {
                return Some(ok && (cur.wn, cur.wg, cur.ro) == (prev.wn, prev.wg, prev.ro) && cur.sn == prev.sn.checked_add(s)?);
            }
        }
        if cur.at < 0 || cur.at >= t.list.len() as i64 {
            return Some(false);
        }
        let en = t.list[cur.at as usize];
        let p = en.price;
        if en.market != leaf.key.market || en.limit != leaf.price_max || en.day != 0 || p <= 0 || p > leaf.price_max || leaf.scale <= 0 || !leaf.key.is_dated() {
            return Some(false);
        }
        let (s, g, r) = self.dated_adds(&leaf, p, call)?;
        ok = ok && cur.wn == prev.wn && cur.wg == prev.wg.checked_add(g)? && cur.sn == prev.sn.checked_add(s)? && cur.ro == prev.ro.checked_add(r)?;
        Some(ok)
    }

    /// `KpfResAnswerRow`: whether the row `at` (1 to 4) of a trace is right for this ledger. `None` where the script
    /// computes no verdict (a notional or a sum beyond 64 bits).
    pub fn trace_row_judged(&self, t: &Traced, at: usize, call: bool) -> Option<bool> {
        let (Some(row), Some(cur)) = (self.rows.get(at.wrapping_sub(1)), t.rows.get(at.wrapping_sub(1))) else { return Some(false) };
        let prev = if at >= 2 { t.rows[at - 2] } else { TraceRow { place: 0, at: 0, wn: 0, wg: 0, sn: 0 } };
        let ok = cur.place == at as i64 - 1;
        // (A row with no market, and a market's head of no unit, add nothing and read no price: 17.8j, 6.)
        if row.key.market == [0; 32] || (row.gross == 0 && row.net == 0) {
            return Some(ok && (cur.wn, cur.wg, cur.sn) == (prev.wn, prev.wg, prev.sn));
        }
        if cur.at < 0 || cur.at >= t.list.len() as i64 {
            return Some(false);
        }
        let en = t.list[cur.at as usize];
        let (p, sc, pm) = (en.price, row.scale, row.price_max);
        if !ok || en.market != row.key.market || en.limit != pm || en.day != 0 || p <= 0 || p > pm || sc <= 0 {
            return Some(false);
        }
        let q = self.counted_at(row, p, call)?;
        let (w, v) = (worth(row.net.checked_abs()?, sc, q)?, worth(row.gross.checked_abs()?, sc, q)?);
        let sn = if row.net < 0 { prev.sn.checked_sub(w)? } else { prev.sn.checked_add(w)? };
        Some(cur.wn == prev.wn.checked_add(w)? && cur.wg == prev.wg.checked_add(v)? && cur.sn == sn)
    }

    /// `KpfResAnswerPrice`: whether the price `e` (from 1) of a trace's list is right: in its order after the one
    /// before it, of no expiry, and within the tolerance of the committee's `c`. One beyond the list is of nothing:
    /// right. (Where the order or the expiry is wrong, no price is cited.)
    pub fn trace_price_right(&self, t: &Traced, e: usize, c: i64) -> bool {
        let Some(en) = t.list.get(e.wrapping_sub(1)) else { return true };
        if (e >= 2 && !t.list[e - 2].below(en)) || en.day != 0 {
            return false;
        }
        let (a, g) = (en.price, self.t.g_bps);
        let p = c.min(en.limit);
        a > 0 && a >= p * (BPS - g) / BPS && a <= ((p * (BPS + g) + BPS - 1) / BPS).min(en.limit)
    }

    /// The last row's sums, and whether the counts written are the trace's.
    fn trace_sums(t: &Traced) -> (bool, i64, i64, i64) {
        let made = t.e == t.list.len() as i64 && t.n == RESERVE_ROWS as i64 && t.rows.len() == RESERVE_ROWS;
        match t.dated.last() {
            Some(r) => (made, r.wn, r.wg, r.sn),
            None => t.rows.last().map_or((false, 0, 0, 0), |r| (made, r.wn, r.wg, r.sn)),
        }
    }

    /// What the option rows of a trace are asked, by its last row (nothing where it has none).
    fn trace_asked(t: &Traced) -> i64 {
        t.dated.last().map_or(0, |r| r.ro)
    }

    /// `KpfResAnswerWithdraw`, of a trace: whether the end of a withdrawal is within the rule, by the last row's sums and no row
    /// read. `None` where the script computes no verdict.
    pub fn draw_trace_end_judged(&self, t: &Traced, stater_key: &[u8; 32], t0: i64) -> Option<bool> {
        let (made, wn, wg, sn) = Reserve::trace_sums(t);
        let ok = made && *stater_key == self.owner && t.amount > 0;
        let need = need_of(wn, wg, &self.t, true)?.checked_add(Reserve::trace_asked(t))?;
        let has = self.held.checked_sub(t.amount)?;
        let equity = has.checked_add(sn)?.checked_sub(self.basis)?;
        if has == i64::MIN || equity == i64::MIN || has.checked_add(sn)? == i64::MIN {
            return None;
        }
        self.draw_time(t0)?;
        Some(ok && has >= 0 && self.called == 0 && equity >= need && t0 >= self.cooldown)
    }

    /// `KpfResAnswerCall`, of a trace: whether a call is the rule's, by the last row's sums, and what the caller is
    /// paid. `None` where the script computes no verdict.
    pub fn call_trace_end_judged(&self, t: &Traced, t0: i64, held: i64) -> Option<(bool, i64)> {
        let (made, wn, wg, sn) = Reserve::trace_sums(t);
        let ok = made && t.amount == 0 && t0 > 0;
        let need = need_of(wn, wg, &self.t, false)?.checked_add(Reserve::trace_asked(t))?;
        let with = self.held.checked_add(sn)?;
        let equity = with.checked_sub(self.basis)?;
        if with == i64::MIN || equity == i64::MIN {
            return None;
        }
        let fee = self.t.keeper_fee_min.max(0);
        let pay = if self.held < fee { 0 } else { fee };
        let left = held.checked_sub(pay)?.checked_sub(CALL_HOLD)?;
        Some((ok && self.called == 0 && equity < need && left >= CALL_HOLD, pay))
    }
}

#[cfg(test)]
mod trace_tests {
    use super::*;

    struct Rng(u64);
    impl Rng {
        fn next(&mut self) -> u64 {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 7;
            self.0 ^= self.0 << 17;
            self.0
        }
        fn below(&mut self, n: i64) -> i64 {
            (self.next() % n as u64) as i64
        }
    }

    fn terms() -> XTerms {
        XTerms { term: 0, mmr_bps: 500, g_bps: 50, liq_fee_bps: 50, keeper_fee_min: 10_000_000, carrier: 0, idle_daa: 0, grace_daa: 0, late_daa: 100, quiet_daa: 0 }
    }

    fn reserve(r: &mut Rng) -> Reserve {
        let mut s = Reserve::opened(terms(), [7; 32], 0, 0, 50, 1_000, [9; 32]);
        for i in 0..RESERVE_ROWS {
            if r.below(4) == 0 {
                continue;
            }
            // (Names whose numbers have a sign, and equal first numbers.)
            let mut market = [0u8; 32];
            market[0] = r.below(3) as u8;
            market[7] = if r.below(2) == 0 { 0x80 } else { 0 };
            market[20] = 1 + i as u8;
            let huge = r.below(40) == 0;
            let gross = if huge { i64::MAX / 3 } else { 1 + r.below(1_000_000_000_000) };
            let net = (r.below(2 * gross.min(1 << 40) + 1) - gross.min(1 << 40)).clamp(-gross, gross);
            s.rows[i] = ReserveRow::futures(market, 100_000_000, 1_000_000_000_000, net, gross);
        }
        s.held = r.below(1_000_000_000_000);
        s.basis = r.below(2_000_000_000_000) - 1_000_000_000_000;
        s.cooldown = r.below(3) * 5_000;
        if r.below(20) == 0 {
            s.called = 6_000;
        }
        s
    }

    /// 17.8b's claim: a trace of the three sums, judged a row at a time and at its end, gives the verdict the end
    /// gives today over the four rows. And a trace with any number moved is wrong at its own point.
    #[test]
    fn a_trace_judged_a_row_at_a_time_is_the_verdict_of_the_end_over_the_rows() {
        let mut r = Rng(0x17_08b);
        let (mut right, mut wrong, mut none, mut lies) = (0, 0, 0, 0);
        for _ in 0..40_000 {
            let s = reserve(&mut r);
            let mut prices = Places::<i64>::default();
            for (p, row) in prices.iter_mut().zip(&s.rows) {
                *p = match r.below(12) {
                    0 => 0,
                    1 => row.price_max + 1,
                    _ => 1 + r.below(3_000_000_000),
                };
            }
            let stater_key = if r.below(10) == 0 { [8; 32] } else { s.owner };
            let t0 = r.below(12_000);
            for call in [false, true] {
                let d = Draw { amount: if call { (r.below(10) == 0) as i64 } else { r.below(s.held.max(1) + 5) }, prices };
                let old = if call { s.call_end_judged(&d, t0, s.held + 300_000_000).map(|x| x.0) } else { s.draw_end_judged(&d, &stater_key, t0) };
                let Some(t) = s.traced(&d, call) else {
                    // (Or judged wrong, where a row before the one that does not fit had no price: the loop over
                    // the rows stopped there. A trace's row is answered by itself.)
                    assert_ne!(old, Some(true), "what nobody can state, the end did not judge right");
                    none += 1;
                    continue;
                };
                assert_eq!(Traced::read(&t.said()).as_ref(), Some(&t));
                assert_eq!(t.said().len(), 184 + 56 * t.list.len());
                assert!(t.list.windows(2).all(|w| w[0].below(&w[1])), "the list in order, no market twice");
                let rows: Vec<Option<bool>> = (1..=RESERVE_ROWS).map(|at| s.trace_row_judged(&t, at, call)).collect();
                let end = if call { s.call_trace_end_judged(&t, t0, s.held + 300_000_000).map(|x| x.0) } else { s.draw_trace_end_judged(&t, &stater_key, t0) };
                let all = rows.iter().all(|x| *x == Some(true)) && end == Some(true);
                let any_wrong = rows.contains(&Some(false)) || end == Some(false);
                match old {
                    Some(true) => {
                        assert!(all, "right by the end over the rows: every row and the end right");
                        right += 1;
                    }
                    Some(false) => {
                        assert!(any_wrong, "wrong by the end over the rows: a row or the end wrong");
                        wrong += 1;
                    }
                    None => {
                        assert!(!all, "no verdict by the end over the rows: not all right by the trace");
                        none += 1;
                    }
                }
                assert_eq!(all, old == Some(true));
                if !all {
                    continue;
                }
                // Any number of a right trace moved is wrong at its own point (and the list's order at a price's).
                for i in 0..RESERVE_ROWS {
                    for f in 0..5 {
                        let mut lie = t.clone();
                        let x = &mut lie.rows[i];
                        *[&mut x.place, &mut x.at, &mut x.wn, &mut x.wg, &mut x.sn][f] += 1;
                        let empty = s.rows[i].key.market == [0; 32];
                        // (An empty row's place of a price is read by nothing; a row's place of a price moved
                        // names another entry or none.)
                        let judged = s.trace_row_judged(&lie, i + 1, call);
                        if f == 1 && empty {
                            assert_eq!(judged, Some(true));
                        } else {
                            assert_eq!(judged, Some(false), "row {i}, number {f}");
                        }
                        lies += 1;
                    }
                }
                for (e, written) in [(t.e + 1, t.n), (t.e, t.n + 1), (t.e, t.n - 1)] {
                    let lie = Traced { e, n: written, ..t.clone() };
                    let end = if call { s.call_trace_end_judged(&lie, t0, s.held + 300_000_000).map(|x| x.0) } else { s.draw_trace_end_judged(&lie, &stater_key, t0) };
                    assert_eq!(end, Some(false), "a count written that is not the trace's");
                }
                if t.list.len() >= 2 {
                    let mut lie = t.clone();
                    lie.list.swap(0, 1);
                    assert!(!s.trace_price_right(&lie, 2, lie.list[1].price), "the list out of its order");
                    let twice = Traced { list: vec![t.list[0], t.list[0]], ..t.clone() };
                    assert!(!s.trace_price_right(&twice, 2, t.list[0].price), "a market twice");
                }
                for (e, en) in t.list.iter().enumerate() {
                    assert!(s.trace_price_right(&t, e + 1, en.price));
                    assert!(!s.trace_price_right(&t, e + 1, en.price * 2 + 1_000));
                    let dated = Traced { list: t.list.iter().map(|x| Priced { day: 9, ..*x }).collect(), ..t.clone() };
                    assert!(!s.trace_price_right(&dated, e + 1, en.price), "a day, before the day is built");
                }
                assert!(s.trace_price_right(&t, t.list.len() + 1, 1), "a point beyond the list is of nothing");
            }
        }
        println!("{right} right, {wrong} wrong, {none} of no verdict; {lies} numbers moved, each wrong at its row");
        assert!(right > 2_000 && wrong > 2_000 && none > 100);
    }
}

/// The reserve's price note of an expiry (docs 17.8g, B; written by `KpfResWriteExpiry`): the one price of a market and an expiry for every
/// leg of the reserve, or "none". An object in the fee pool's form under the library's id, with no owner.
pub const NOTE_DAY: i64 = 23;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DayNote {
    pub sid: [u8; 32],
    pub market: [u8; 32],
    pub day: i64,
    pub price: i64,
    pub none: bool,
}

impl DayNote {
    pub fn hash(&self) -> [u8; 32] {
        blake2b(&[i9(NOTE_DAY), p33(&self.sid), p33(&self.market), i9(self.day), i9(self.price), i9(self.none as i64)].concat())
    }
}
