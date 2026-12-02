//! The objects of a position and of the reserve as whoever keeps them writes them down (the chain holds a hash): a
//! position, a reserve, a ledger note to a reserve, and a statement on a position or a reserve, disputed at a point or not. A
//! statement is kept with what it was stated on and the bytes it stated: an answer shows both.
//!
//! The bytes: a kind (20 a position, 21 a reserve, 22 a note that legs left, 23 a statement, 24 a statement disputed
//! at a point, 25 an IOU), then
//! - a position: its terms (90), the count of its legs (one byte), the legs (111 each), its moving part (138 or 171)
//! - a reserve: its terms (90), its four rows (408), its moving part (171)
//! - a note that legs left: the reserve's id, the count of its legs (one byte), the legs (111 each), the user's key,
//!   what is asked (pushed); an IOU: the reserve's id, the key, the amount (pushed)
//! - a statement: the length of what it is stated on (two bytes) and that, as above; dispute period, max delay, kind, time,
//!   bond, held (pushed); the stater's key; the count of its outputs and their 41 bytes each; the length of what
//!   it states (two bytes) and that
//! - a statement disputed: the same, then the disputer's key and the point (pushed)

use crate::committee::blake2b;
use crate::cross::{XLeg, XTerms};
use crate::error::{Error, Result};
use crate::backed::CSaid;
use crate::reserve::{Draw, Left, Rest, Reserve, ReserveRow, RESERVE_CARRIER, RESERVE_ROWS};
use crate::state::int8;
use crate::thin::{leg_bytes, PosWithdraw, Position, Outs, Pointed, Statement, KIND_POSITION_CLOSE, KIND_POSITION_WITHDRAW, KIND_RESERVE_WITHDRAW};

/// What a statement is stated on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Host {
    Position(Position),
    Reserve(Reserve),
    /// A reserve-backed position marked by an opening stated on it (docs 17.8e): the statement of a leg that is opened.
    Marked(crate::backed::Marked),
}

impl Host {
    pub fn hash(&self) -> [u8; 32] {
        match self {
            Host::Position(a) => a.hash(),
            Host::Reserve(s) => s.hash(),
            Host::Marked(m) => m.hash(),
        }
    }

    fn obj(&self) -> PosObj {
        match self {
            Host::Position(a) => PosObj::Position(a.clone()),
            Host::Reserve(s) => PosObj::Reserve(*s),
            Host::Marked(m) => PosObj::Marked(m.clone()),
        }
    }
}

/// An object of a position or of the reserve.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PosObj {
    Position(Position),
    Reserve(Reserve),
    /// The note that legs left a reserve-backed position.
    Left(Left),
    /// What such a note asked and its reserve did not hold.
    Rest(Rest),
    /// The note that a leg of a reserve-backed position was marked.
    Mark(crate::reserve::MarkNote),
    /// The vault note of a token leg that left a reserve-backed position.
    VaultNote(crate::backed::VaultNote),
    /// The note of a payment of what a reserve-backed position owed its reserve.
    Owed(crate::reserve::Owed),
    /// A reserve-backed position under an opening that is not applied: what a disputed opening leaves where it ends.
    Marked(crate::backed::Marked),
    /// The note that a leg was not opened.
    Unentered(crate::backed::Unentered),
    /// The note a call close writes: the legs that left, and what its young legs gained.
    Liquidated { note: Left, young: i64 },
    /// The call of a reserve.
    Called(crate::reserve::Called),
    /// What a called reserve owes a key, by its classes.
    Claim(crate::reserve::Claim),
    /// The note of an offer of a position (docs 15.13).
    Offer(crate::backed::Offer),
    /// A bid: coins that wait for a position (docs 15.14).
    Bid(crate::backed::Bid),
    /// A vault: the owner of the tokens of one token leg (docs 16.12).
    Vault(crate::backed::Vault),
    Statement { on: Host, st: Statement, said: Vec<u8> },
    Pointed { on: Host, q: Pointed, said: Vec<u8> },
}

/// What a transaction publishes of the objects it makes (docs 15.16): in its payload, the word `KPFA1` and each
/// object's state as it is written in a file, its length before it. A state is a claim: whoever reads it holds it
/// to the script of an output of the transaction (`PosObj::hash`), and to nothing else.
pub const PUBLISHED: &[u8; 5] = b"KPFA1";

pub fn publish(objs: &[PosObj]) -> Vec<u8> {
    let mut b = PUBLISHED.to_vec();
    for o in objs {
        let e = o.encode();
        b.extend((e.len() as u16).to_le_bytes());
        b.extend(e);
    }
    b
}

/// The states a payload publishes: those that are written as an object writes itself. A payload of another word,
/// or cut short, publishes what stands before the cut.
pub fn published(payload: &[u8]) -> Vec<PosObj> {
    let mut v = vec![];
    let Some(mut rest) = payload.strip_prefix(&PUBLISHED[..]) else { return v };
    while rest.len() >= 2 {
        let n = u16::from_le_bytes([rest[0], rest[1]]) as usize;
        if rest.len() < 2 + n {
            break;
        }
        if let Ok(o) = PosObj::decode(&rest[2..2 + n]) {
            v.push(o);
        }
        rest = &rest[2 + n..];
    }
    v
}

/// What a statement's outputs make where it is the rule's: the object it was stated on as it goes on, and the notes
/// it writes. Each is one of the statement's outputs (by its hash); of a statement that is not the rule's, the
/// outputs that are nobody's model are not here.
pub fn outcome(on: &Host, st: &Statement, said: &[u8]) -> Vec<PosObj> {
    outcome_with(on, st, said, None)
}

/// As `outcome`, of a reserve whose tree of option rows is `books`: a call names the markets its option rows have.
pub fn outcome_with(on: &Host, st: &Statement, said: &[u8], ledger: Option<&crate::ledger::Ledger>) -> Vec<PosObj> {
    let mut v = vec![];
    match on {
        Host::Reserve(s) if st.kind == crate::reserve::KIND_CALL => {
            // (A call: the reserve called, having paid the caller's fee, and the call.)
            if let (Some(d), Some(t)) = (Draw::read(said), crate::reserve::Traced::read(said)) {
                if let Some((_, pay)) = s.call_trace_end_judged(&t, st.t0, st.held) {
                    let (next, call) = match ledger {
                        Some(b) => s.called_at_with(b, d.prices, st.t0, pay),
                        None => s.called_at(d.prices, st.t0, pay),
                    };
                    v.push(PosObj::Reserve(next));
                    v.push(PosObj::Called(call));
                }
            }
        }
        Host::Reserve(s) => {
            if let Some(d) = Draw::read(said) {
                v.push(PosObj::Reserve(s.drawn(d.amount, st.t0)));
            }
        }
        Host::Position(x) if x.reserve.is_some() => {
            // (A reserve-backed position's own kinds: what the end of the statement makes of it, and the note it writes.)
            let Some(s) = CSaid::read(said) else { return v };
            if let Some(Some(o)) = x.c_end(st.kind, &s, &st.stater_key, st.held, st.t0) {
                v.extend(o.after.map(PosObj::Position));
                v.extend(o.note.map(PosObj::Left));
                v.extend(o.split.map(PosObj::Position));
                v.extend(o.mark.map(PosObj::Mark));
                v.extend(o.vault_note.map(PosObj::VaultNote));
                v.extend(o.owed.map(PosObj::Owed));
            }
        }
        Host::Marked(m) => {
            // (An opening: applied, the position has the leg, unmarked.)
            let Some(s) = crate::backed::CEnterSaid::read(said) else { return v };
            if let Some(Some((after, _))) = Position::c_enter_end(m, &s, &st.stater_key, st.held, st.t0) {
                v.push(PosObj::Position(after));
            }
        }
        Host::Position(x) => {
            let Some(tk) = PosWithdraw::read(said) else { return v };
            if st.kind == KIND_POSITION_WITHDRAW {
                if let Some(next) = x.taken(tk.side, tk.amount, &tk.rows) {
                    v.push(PosObj::Position(next));
                }
            } else if let Some(liquidated) = x.liquidated(st.kind, tk.side, tk.skip, &tk.rows, &st.stater_key) {
                v.push(PosObj::Position(liquidated.after));
            }
        }
    }
    v.retain(|o| st.outs.list().iter().any(|e| !e.key && e.to == o.hash()));
    v
}

fn i9(v: i64) -> Vec<u8> {
    [&[8u8][..], &crate::state::sm8(v)].concat()
}

struct Rd<'a> {
    b: &'a [u8],
    at: usize,
}

impl<'a> Rd<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8]> {
        let end = self.at.checked_add(n).filter(|e| *e <= self.b.len()).ok_or_else(|| bad("it ends early"))?;
        let s = &self.b[self.at..end];
        self.at = end;
        Ok(s)
    }
    fn key(&mut self) -> Result<[u8; 32]> {
        Ok(self.take(32)?.try_into().expect("32 bytes"))
    }
    /// A key or a hash as a script pushes it: 0x20 and 32 bytes.
    fn p33(&mut self) -> Result<[u8; 32]> {
        if self.take(1)? != [0x20] {
            return Err(bad("a push of 32 bytes"));
        }
        self.key()
    }
    /// An integer as a script pushes it: 0x08 and 8 bytes.
    fn int(&mut self) -> Result<i64> {
        if self.take(1)? != [0x08] {
            return Err(bad("a push of 8 bytes"));
        }
        Ok(int8(self.take(8)?))
    }
    fn len2(&mut self) -> Result<usize> {
        let b = self.take(2)?;
        Ok(u16::from_le_bytes([b[0], b[1]]) as usize)
    }
    fn end(&self) -> Result<()> {
        if self.at == self.b.len() { Ok(()) } else { Err(bad("bytes after its end")) }
    }
}

fn bad(why: &str) -> Error {
    Error::Decode(format!("not the state of a position, a reserve, a note or a statement: {why}"))
}

fn terms_of(r: &mut Rd) -> Result<XTerms> {
    Ok(XTerms { term: r.int()?, mmr_bps: r.int()?, g_bps: r.int()?, liq_fee_bps: r.int()?, keeper_fee_min: r.int()?, carrier: r.int()?, idle_daa: r.int()?, grace_daa: r.int()?, late_daa: r.int()?, quiet_daa: r.int()? })
}

/// A reserve's row: its key (the market, an expiry, a kind, a strike), its scale and limit, its net, its gross, and
/// what its legs were opened at.
fn row_of(r: &mut Rd) -> Result<ReserveRow> {
    let key = crate::ledger::Key { market: r.p33()?, day: r.int()?, of: r.int()?, strike: r.int()? };
    Ok(ReserveRow { key, scale: r.int()?, price_max: r.int()?, net: r.int()?, gross: r.int()?, entered: r.int()? })
}

/// The moving part's fields: the two keys, the two margins, the lease, the max delay, the dispute period, the bond
/// rate and the two counter margins; and the reserve's id where the part is 171 bytes.
#[allow(clippy::type_complexity)]
fn moving_of(r: &mut Rd, len: usize) -> Result<([u8; 32], [u8; 32], [i64; 8], Option<[u8; 32]>)> {
    let (a, b) = (r.p33()?, r.p33()?);
    let mut v = [0i64; 8];
    for x in v.iter_mut() {
        *x = r.int()?;
    }
    let sid = match len {
        138 => None,
        171 => Some(r.p33()?),
        _ => return Err(bad("a moving part of 138 or 171 bytes")),
    };
    Ok((a, b, v, sid))
}

fn leg_of(r: &mut Rd) -> Result<XLeg> {
    Ok(XLeg { market: r.p33()?, committee: r.p33()?, scale: r.int()?, price_max: r.int()?, size: r.int()?, dir: r.int()?, entry: r.int()? })
}

fn position_of(r: &mut Rd) -> Result<Position> {
    let t = terms_of(r)?;
    let n = r.take(1)?[0] as usize;
    let mut legs = Vec::with_capacity(n);
    for _ in 0..n {
        legs.push(leg_of(r)?);
    }
    let len = r.b.len() - r.at;
    let (a_key, b_key, v, reserve) = moving_of(r, len)?;
    if v[3] != t.late_daa {
        return Err(bad("the moving part's max delay is not the terms'"));
    }
    Ok(Position { t, legs, a_key, b_key, a_margin: v[0], b_margin: v[1], cooldown: v[2], dispute_period: v[4], bond_bps: v[5], a_counter_margin: v[6], b_counter_margin: v[7], reserve })
}

fn reserve_of(r: &mut Rd) -> Result<Reserve> {
    let t = terms_of(r)?;
    let mut rows = [ReserveRow::EMPTY; RESERVE_ROWS];
    for row in rows.iter_mut() {
        *row = row_of(r)?;
    }
    let (owner, none, v, sid) = moving_of(r, 171)?;
    if none != [0; 32] || v[3] != t.late_daa {
        return Err(bad("a reserve has no second key"));
    }
    // (The claims' three numbers, where they are kept: a reserve kept before they were is one of none.)
    let claims = if r.at < r.b.len() { crate::reserve::Claims { paid1: r.int()?, owed2: r.int()?, paid2: r.int()? } } else { crate::reserve::Claims::default() };
    // (The root of its option rows, where it is kept: a reserve kept without one has none.)
    let root = if r.at < r.b.len() { r.p33()? } else { Reserve::root_opened() };
    let dgross = if r.at < r.b.len() { r.int()? } else { 0 };
    Ok(Reserve { t, rows: rows.into(), owner, held: v[0], cooldown: v[2], dispute_period: v[4], bond_bps: v[5], sid: sid.expect("171 bytes"), basis: v[6], called: v[7], owed: v[1], claims, root, dgross })
}

fn host_bytes(h: &Host) -> Vec<u8> {
    // (A marked position is written as its position under a kind of its own, 32.)
    let b = h.obj().encode();
    [&(b.len() as u16).to_le_bytes()[..], &b].concat()
}

fn stated_bytes(on: &Host, st: &Statement, said: &[u8]) -> Vec<u8> {
    [host_bytes(on), i9(st.dispute_period), i9(st.max_delay), i9(st.kind), i9(st.t0), i9(st.bond), i9(st.held), st.stater_key.to_vec(), vec![st.outs.list().len() as u8], st.outs.bytes(), (said.len() as u16).to_le_bytes().to_vec(), said.to_vec()].concat()
}

fn stated_of(r: &mut Rd) -> Result<(Host, Statement, Vec<u8>)> {
    let n = r.len2()?;
    let hb = r.take(n)?;
    let on = match PosObj::decode(hb)? {
        PosObj::Position(a) => Host::Position(a),
        PosObj::Reserve(s) => Host::Reserve(s),
        PosObj::Marked(m) => Host::Marked(m),
        _ => return Err(bad("a statement is on a position or a reserve")),
    };
    let (window, late, kind, t0, bond, held) = (r.int()?, r.int()?, r.int()?, r.int()?, r.int()?, r.int()?);
    let stater_key = r.key()?;
    let n = r.take(1)?[0] as usize;
    let outs = Outs::read(r.take(41 * n)?).ok_or_else(|| bad("the outputs of a statement"))?;
    let n = r.len2()?;
    let said = r.take(n)?.to_vec();
    // What is stated is of the statement's kind and of what it is stated on.
    let of_kind = match (&on, kind) {
        (Host::Reserve(_), KIND_RESERVE_WITHDRAW) | (Host::Reserve(_), crate::reserve::KIND_CALL) => Draw::read(&said).is_some(),
        (Host::Position(x), KIND_POSITION_WITHDRAW..=KIND_POSITION_CLOSE) => x.reserve.is_none() && PosWithdraw::read(&said).is_some(),
        (Host::Position(x), k) if crate::backed::c_kind(k) => x.reserve.is_some() && CSaid::read(&said).is_some(),
        (Host::Marked(_), crate::backed::KIND_C_ENTER) => crate::backed::CEnterSaid::read(&said).is_some(),
        _ => false,
    };
    if !of_kind {
        return Err(bad("what is stated is not of the statement's kind, or the kind is not one of what it is stated on"));
    }
    Ok((on.clone(), Statement { position: on.hash(), dispute_period: window, max_delay: late, kind, t0, arg: blake2b(&said), outs, bond, stater_key, held }, said))
}

impl PosObj {
    /// The hash the object's script carries.
    pub fn hash(&self) -> [u8; 32] {
        match self {
            PosObj::Position(a) => a.hash(),
            PosObj::Reserve(s) => s.hash(),
            PosObj::Left(n) => n.hash(),
            PosObj::Rest(n) => n.hash(),
            PosObj::Mark(n) => n.hash(),
            PosObj::VaultNote(n) => n.hash(),
            PosObj::Owed(n) => n.hash(),
            PosObj::Marked(m) => m.hash(),
            PosObj::Unentered(n) => n.hash(),
            PosObj::Liquidated { note, young } => note.hash_step(*young),
            PosObj::Called(c) => c.hash(),
            PosObj::Claim(c) => c.hash(),
            PosObj::Offer(o) => o.hash(),
            PosObj::Bid(b) => b.hash(),
            PosObj::Vault(v) => v.hash(),
            PosObj::Statement { st, .. } => st.hash(),
            PosObj::Pointed { q, .. } => q.hash(),
        }
    }

    pub fn kind(&self) -> &'static str {
        match self {
            PosObj::Position(a) => if a.reserve.is_some() { "reserve-backed position" } else { "position" },
            PosObj::Reserve(_) => "reserve",
            PosObj::Left(_) => "ledger note that legs left",
            PosObj::Rest(_) => "IOU",
            PosObj::Mark(_) => "ledger note that a leg was marked",
            PosObj::VaultNote(_) => "vault note of a token leg",
            PosObj::Owed(_) => "ledger note of a payment of what a position owed",
            PosObj::Marked(_) => "marked position",
            PosObj::Unentered(_) => "ledger note that a leg did not open",
            PosObj::Liquidated { .. } => "ledger note of a call close",
            PosObj::Called(_) => "call",
            PosObj::Claim(_) => "claim",
            PosObj::Offer(_) => "offer",
            PosObj::Bid(_) => "bid",
            PosObj::Vault(_) => "vault",
            PosObj::Statement { on: Host::Reserve(_), st, .. } if st.kind == crate::reserve::KIND_CALL => "stated call",
            PosObj::Pointed { on: Host::Reserve(_), q, .. } if q.st.kind == crate::reserve::KIND_CALL => "disputed call",
            PosObj::Statement { on: Host::Reserve(_), .. } => "stated withdrawal",
            PosObj::Statement { .. } => "statement",
            PosObj::Pointed { on: Host::Reserve(_), .. } => "disputed withdrawal",
            PosObj::Pointed { .. } => "disputed statement",
        }
    }

    /// The least the object's output holds for its state to be paid as it says.
    pub fn least_value(&self) -> i64 {
        match self {
            // (A reserve-backed position's output holds its coins: what it owes its reserve, or is owed, is no coin of it.
            // Review T20, Y4.)
            PosObj::Position(a) => if a.reserve.is_some() { a.a_margin } else { a.pot() },
            // (A called reserve's output holds the call's part of the carrier less: the call holds it.)
            PosObj::Reserve(s) => s.held + RESERVE_CARRIER - if s.called != 0 { crate::reserve::CALL_HOLD } else { 0 },
            PosObj::Left(n) => n.value(),
            PosObj::Rest(n) => n.value(),
            PosObj::Mark(n) => n.value(),
            PosObj::VaultNote(n) => n.value(),
            PosObj::Owed(n) => n.value(),
            PosObj::Marked(m) => m.0.a_margin,
            PosObj::Unentered(n) => n.value(),
            PosObj::Liquidated { note, .. } => note.value(),
            PosObj::Called(c) => c.value(),
            PosObj::Claim(c) => c.value(),
            PosObj::Offer(o) => o.value(),
            PosObj::Bid(b) => b.value(),
            // (What a vault's output holds is whoever funds it's to say.)
            PosObj::Vault(_) => 0,
            PosObj::Statement { st, .. } => st.held + st.bond,
            PosObj::Pointed { q, .. } => q.st.held + 2 * q.st.bond,
        }
    }

    pub fn encode(&self) -> Vec<u8> {
        match self {
            PosObj::Position(a) => [vec![20], a.terms(), vec![a.legs.len() as u8], a.legs.iter().flat_map(leg_bytes).collect(), a.moving()].concat(),
            // (The claims' numbers where there are any: a reserve that has none is kept as before they were.)
            PosObj::Reserve(s) => {
                let plain = s.root == Reserve::root_opened();
                [vec![21], s.terms(), s.rows_bytes(), s.moving(), if s.claims == crate::reserve::Claims::default() && plain { vec![] } else { s.claims.bytes() }, if plain { vec![] } else { [vec![0x20], s.root.to_vec(), vec![0x08], crate::state::sm8(s.dgross).to_vec()].concat() }].concat()
            }
            PosObj::Left(n) => [vec![22], n.sid.to_vec(), vec![n.legs.len() as u8], n.legs.iter().flat_map(leg_bytes).collect(), n.key.to_vec(), i9(n.asked)].concat(),
            PosObj::Rest(n) => [vec![25], n.sid.to_vec(), n.key.to_vec(), i9(n.amount)].concat(),
            PosObj::Mark(n) => [vec![29], n.sid.to_vec(), leg_bytes(&n.leg), i9(n.entry), n.key.to_vec(), i9(n.asked)].concat(),
            PosObj::VaultNote(n) => [vec![30], n.chain.to_vec(), n.key.to_vec()].concat(),
            PosObj::Owed(n) => [vec![31], n.sid.to_vec(), i9(n.amount)].concat(),
            PosObj::Marked(m) => {
                let mut b = PosObj::Position(m.0.clone()).encode();
                b[0] = 32;
                b
            }
            PosObj::Unentered(n) => [vec![33], n.sid.to_vec(), leg_bytes(&n.leg), n.key.to_vec()].concat(),
            PosObj::Liquidated { note: n, young } => [vec![34], n.sid.to_vec(), vec![n.legs.len() as u8], n.legs.iter().flat_map(leg_bytes).collect(), n.key.to_vec(), i9(n.asked), i9(*young)].concat(),
            // (A call: the heads of the four rows, and their prices.)
            PosObj::Called(c) => [vec![35], c.sid.to_vec(), i9(c.time), c.heads.iter().take(RESERVE_ROWS).flat_map(|h| [h.key.market.to_vec(), i9(h.key.day), i9(h.key.of), i9(h.key.strike), i9(h.scale), i9(h.price_max)].concat()).collect(), c.prices.iter().take(RESERVE_ROWS).flat_map(|x| i9(*x)).collect()].concat(),
            PosObj::Vault(v) => [vec![39], v.rid.to_vec(), v.token.id.to_vec(), v.token.tpl.to_vec(), i9(v.token.pre), i9(v.token.suf), v.token.ext.to_vec(), i9(v.amount)].concat(),
            PosObj::Bid(b) => [vec![38], b.sid.to_vec(), b.key.to_vec(), b.tpl.to_vec(), i9(b.direction), i9(b.price), i9(b.left), i9(b.cmax), i9(b.floor), i9(b.fmax), i9(b.upto)].concat(),
            PosObj::Offer(o) => [vec![37], o.sid.to_vec(), o.position.to_vec(), o.key.to_vec(), i9(o.price)].concat(),
            PosObj::Claim(c) => [vec![36], c.sid.to_vec(), c.key.to_vec(), i9(c.amount1), i9(c.paid1), i9(c.amount2), i9(c.paid2)].concat(),
            PosObj::Statement { on, st, said } => [vec![23], stated_bytes(on, st, said)].concat(),
            PosObj::Pointed { on, q, said } => [vec![24], stated_bytes(on, &q.st, said), q.disputer.to_vec(), i9(q.point)].concat(),
        }
    }

    /// Reads `encode`'s bytes back, refusing anything that is not exactly an object's state.
    pub fn decode(b: &[u8]) -> Result<PosObj> {
        let (kind, rest) = b.split_first().ok_or_else(|| bad("empty"))?;
        let mut r = Rd { b: rest, at: 0 };
        let o = match kind {
            20 => {
                let a = position_of(&mut r)?;
                if a.legs.len() > 255 {
                    return Err(bad("more legs than are counted"));
                }
                PosObj::Position(a)
            }
            21 => PosObj::Reserve(reserve_of(&mut r)?),
            22 => {
                let sid = r.key()?;
                let n = r.take(1)?[0] as usize;
                let mut legs = Vec::with_capacity(n);
                for _ in 0..n {
                    legs.push(leg_of(&mut r)?);
                }
                PosObj::Left(Left { sid, legs, key: r.key()?, asked: r.int()? })
            }
            25 => PosObj::Rest(Rest { sid: r.key()?, key: r.key()?, amount: r.int()? }),
            31 => PosObj::Owed(crate::reserve::Owed { sid: r.key()?, amount: r.int()? }),
            30 => PosObj::VaultNote(crate::backed::VaultNote { chain: r.key()?, key: r.key()? }),
            29 => PosObj::Mark(crate::reserve::MarkNote { sid: r.key()?, leg: leg_of(&mut r)?, entry: r.int()?, key: r.key()?, asked: r.int()? }),
            32 => PosObj::Marked(crate::backed::Marked(position_of(&mut r)?)),
            34 => {
                let sid = r.key()?;
                let n = r.take(1)?[0] as usize;
                let mut legs = Vec::with_capacity(n);
                for _ in 0..n {
                    legs.push(leg_of(&mut r)?);
                }
                PosObj::Liquidated { note: Left { sid, legs, key: r.key()?, asked: r.int()? }, young: r.int()? }
            }
            35 => {
                let (sid, time) = (r.key()?, r.int()?);
                let mut heads = [crate::reserve::RowHead::default(); RESERVE_ROWS];
                for h in heads.iter_mut() {
                    let key = crate::ledger::Key { market: r.key()?, day: r.int()?, of: r.int()?, strike: r.int()? };
                    *h = crate::reserve::RowHead { key, scale: r.int()?, price_max: r.int()? };
                }
                let mut prices = [0i64; RESERVE_ROWS];
                for x in prices.iter_mut() {
                    *x = r.int()?;
                }
                PosObj::Called(crate::reserve::Called { sid, time, heads: heads.into(), prices: prices.into() })
            }
            39 => {
                let rid = r.key()?;
                let token = crate::backed::TokenOf { id: r.key()?, tpl: r.key()?, pre: r.int()?, suf: r.int()?, ext: r.key()? };
                PosObj::Vault(crate::backed::Vault { rid, token, amount: r.int()? })
            }
            38 => PosObj::Bid(crate::backed::Bid { sid: r.key()?, key: r.key()?, tpl: r.key()?, direction: r.int()?, price: r.int()?, left: r.int()?, cmax: r.int()?, floor: r.int()?, fmax: r.int()?, upto: r.int()? }),
            37 => PosObj::Offer(crate::backed::Offer { sid: r.key()?, position: r.key()?, key: r.key()?, price: r.int()? }),
            36 => PosObj::Claim(crate::reserve::Claim { sid: r.key()?, key: r.key()?, amount1: r.int()?, paid1: r.int()?, amount2: r.int()?, paid2: r.int()? }),
            33 => PosObj::Unentered(crate::backed::Unentered { sid: r.key()?, leg: leg_of(&mut r)?, key: r.key()? }),
            23 => {
                let (on, st, said) = stated_of(&mut r)?;
                PosObj::Statement { on, st, said }
            }
            24 => {
                let (on, st, said) = stated_of(&mut r)?;
                PosObj::Pointed { on, q: Pointed { st, disputer: r.key()?, point: r.int()? }, said }
            }
            _ => return Err(bad("its kind")),
        };
        r.end()?;
        if o.encode() != b {
            return Err(bad("it is not written as the object writes itself"));
        }
        Ok(o)
    }
}
