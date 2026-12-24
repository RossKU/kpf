//! A member's price on chain, form P of docs/RESEARCH-COMMITTEE-ONCHAIN.md: no script reads any of this.
//!
//! A **post** is a version-1 transaction of a member: one input, a coin at its key's own P2PK address; one output, the
//! change back to that address; the payload `kpf-post-1` ‖ committee id (32) ‖ r (1) ‖ r records of market (32), t0
//! (8), price (8), the member's x-only key (32) and its data signature (64). The signature is the one `price sign` and
//! `member run` make (`committee::sign_price`): whoever reads a post copies it into an epoch table's `attest`, which checks
//! it as it checks every signature. Nothing here is trusted by a script: a post with a price changed is refused by the
//! attest, whatever the reader made of it.
//!
//! A **hint** is what a dispute's builder writes in the dispute's own payload: `kpf-ask-1` ‖ committee (32) ‖ market (32)
//! ‖ t0 (8). It spares a member the reading of the position a dispute is of; it is never trusted: a member posts only
//! where the dispute's own transaction disputes a price point at the hint's time ([`disputes_in`], [`price_point`]).
//!
//! The market of a disputed leg is read without trusting anyone from the position's **legs** ([`Legs`]: `kpf-legs-1` ‖
//! the position's fixed part's hash ‖ the bytes of each leg), held to the statement's own `state` transaction
//! ([`Shown`]): that transaction shows the position's fixed part's hash, its moving part and its terms with the root of its
//! legs, and the hash of those is the position it spent. The legs travel in the statement's own transaction's payload
//! (every statement the tool writes carries them: review IR13, IR13-3), and after the hint in the dispute's payload: a
//! dispute with no hint, or with a hint that names another market, is so priced all the same, from a transaction the
//! stater wrote and nobody else can change.

use kaspa_consensus_core::tx::Transaction;

use crate::committee::{price_verifies, EpochTable, SignedPrice, PRICE_LIMIT};
use crate::error::{Error, Result};
use crate::oracle_build::{ODraft, OBuilt};
use crate::state::{int8, sm8};
use crate::tx::{FeeMode, KeyUtxo};

/// What a post's payload begins with.
pub const POST_TAG: &[u8; 10] = b"kpf-post-1";
/// What a dispute's hint begins with.
pub const ASK_TAG: &[u8; 9] = b"kpf-ask-1";
/// The bytes of one record: market, t0, price, key, signature.
pub const RECORD_LEN: usize = 32 + 8 + 8 + 32 + 64;
/// The bytes before the records: the tag, the committee, their number.
pub const POST_HEAD: usize = POST_TAG.len() + 32 + 1;
/// The most records one post carries (a payload of 907 bytes: the tool's notes are kept under 1,000 bytes).
pub const RECORDS_MAX: usize = 6;
/// The bytes of a hint.
pub const ASK_LEN: usize = ASK_TAG.len() + 32 + 32 + 8;

/// One signed price a post publishes, with its market.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Record {
    pub market: [u8; 32],
    pub sp: SignedPrice,
}

/// What a post's payload says: the committee and its records.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Post {
    pub committee: [u8; 32],
    pub records: Vec<Record>,
}

impl Post {
    /// The payload: `kpf-post-1` ‖ committee ‖ r ‖ the records.
    pub fn payload(&self) -> Vec<u8> {
        let mut b = Vec::with_capacity(POST_HEAD + RECORD_LEN * self.records.len());
        b.extend_from_slice(POST_TAG);
        b.extend_from_slice(&self.committee);
        b.push(self.records.len() as u8);
        for r in &self.records {
            b.extend_from_slice(&r.market);
            b.extend_from_slice(&sm8(r.sp.t0));
            b.extend_from_slice(&sm8(r.sp.price));
            b.extend_from_slice(&r.sp.key);
            b.extend_from_slice(&r.sp.sig);
        }
        b
    }

    /// The post a payload is, if it is one: the tag, a committee, a count, and exactly that many records. Nothing is
    /// verified here (`verified` does).
    pub fn read(payload: &[u8]) -> Option<Post> {
        let rest = payload.strip_prefix(&POST_TAG[..])?;
        if rest.len() < 33 {
            return None;
        }
        let committee: [u8; 32] = rest[..32].try_into().ok()?;
        let r = rest[32] as usize;
        let body = &rest[33..];
        if r == 0 || body.len() != r * RECORD_LEN {
            return None;
        }
        let records = body
            .chunks(RECORD_LEN)
            .map(|c| Record {
                market: c[..32].try_into().expect("32 bytes"),
                sp: SignedPrice { t0: int8(&c[32..40]), price: int8(&c[40..48]), key: c[48..80].try_into().expect("32 bytes"), sig: c[80..144].try_into().expect("64 bytes") },
            })
            .collect();
        Some(Post { committee, records })
    }

    /// The records whose signature is their key's for this committee and their market.
    pub fn verified(&self) -> Vec<Record> {
        self.records.iter().filter(|r| r.sp.price >= 0 && r.sp.price <= PRICE_LIMIT && price_verifies(&r.sp, &self.committee, &r.market)).copied().collect()
    }
}

/// The hint a dispute's builder writes: the committee, the market and the time whose price the dispute asks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ask {
    pub committee: [u8; 32],
    pub market: [u8; 32],
    pub t0: i64,
}

impl Ask {
    pub fn payload(&self) -> Vec<u8> {
        [&ASK_TAG[..], &self.committee, &self.market, &sm8(self.t0)].concat()
    }
    /// The hint a payload begins with (the legs may follow it: [`legs_in`]).
    pub fn read(payload: &[u8]) -> Option<Ask> {
        let rest = payload.strip_prefix(&ASK_TAG[..]).filter(|r| r.len() >= ASK_LEN - ASK_TAG.len())?;
        Some(Ask { committee: rest[..32].try_into().ok()?, market: rest[32..64].try_into().ok()?, t0: int8(&rest[64..72]) })
    }
}

/// The post a transaction is, if its payload reads as one.
pub fn post_of(tx: &Transaction) -> Option<Post> {
    Post::read(&tx.payload)
}

/// The hint a transaction's payload carries, if it carries one.
pub fn ask_of(tx: &Transaction) -> Option<Ask> {
    Ask::read(&tx.payload)
}

/// A post of the member whose key holds `coin`: that coin in, its change back to the same key out, the records in the
/// payload. Refused where a record is not the coin key's own, does not verify, or is of a price an epoch table never
/// attests; one to [`RECORDS_MAX`] records.
pub fn post_tx(coin: &KeyUtxo, post: &Post, rate: u64) -> Result<OBuilt> {
    if post.records.is_empty() || post.records.len() > RECORDS_MAX {
        return Err(Error::Invalid(format!("a post carries 1 to {RECORDS_MAX} records")));
    }
    for r in &post.records {
        if r.sp.key != coin.key {
            return Err(Error::Invalid("a member posts its own signed prices: every record's key is the key of the coin it spends".into()));
        }
        if !(0..=PRICE_LIMIT).contains(&r.sp.price) || !price_verifies(&r.sp, &post.committee, &r.market) {
            return Err(Error::Invalid("a record's signature is not its key's for this committee and market".into()));
        }
    }
    let mut d = ODraft::new(rate, FeeMode::Relay);
    d.fund(std::slice::from_ref(coin), &coin.key);
    d.payload = post.payload();
    d.finish()
}

/// Whether a dispute of a statement of `kind` at `point` disputes a price: a point of kind 2, 3 or 4 at an even number
/// above 0 (`KpfStmtAnswerPrice`, `KpfBiAnswerPrice*`: the point 2i is the price of the row i).
pub fn price_point(kind: i64, point: i64) -> bool {
    crate::thin::is_price_point(kind, point)
}

/// Whether a dispute of a statement of `kind`, at any point, asks the members' posts of its prices (decision 357 of
/// docs/DESIGN-STAKE-CAP.md): kind 2, 3 or 4.
pub fn asks_prices(kind: i64) -> bool {
    (crate::thin::KIND_POSITION_WITHDRAW..=crate::thin::KIND_POSITION_CLOSE).contains(&kind)
}

/// What a dispute's own transaction shows of what it disputes: its statement's kind, time, stater and dispute period,
/// the point (none for a whole statement, `KpfStmtDispute`), and the disputer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Disputed {
    pub script: &'static str,
    pub kind: i64,
    pub t0: i64,
    pub point: Option<i64>,
    pub disputer: [u8; 32],
    pub stater: [u8; 32],
    pub dispute_period: i64,
    /// The hash of the position the statement binds.
    pub position: [u8; 32],
    /// The output of the statement the dispute spends (its object's input).
    pub statement: kaspa_consensus_core::tx::TransactionOutpoint,
    /// The library whose object it is, and the input of the copy the dispute runs.
    pub lib: [u8; 32],
    pub copy: usize,
}

impl Disputed {
    /// Whether it asks the members' posts: a point of a statement on a position (`asks_prices`), whichever it is.
    pub fn asks_price(&self) -> bool {
        self.point.is_some() && asks_prices(self.kind)
    }
}

/// Every dispute a transaction makes: one an input that spends a copy of `KpfStmtDisputePoint` or `KpfStmtDispute` by its
/// entry `dispute` (read from that input's own signature script, as `thin_read::call_of` reads a call), each of the
/// statement its own `who` names (review A24D-3: a dispute put behind another was read by nobody).
pub fn disputes_in(tx: &Transaction) -> Vec<Disputed> {
    let read = |copy: usize| {
        let c = crate::thin_read::call_of(&tx.inputs[copy].signature_script)?;
        if c.entry != "dispute" || !["KpfStmtDisputePoint", "KpfStmtDispute"].contains(&c.script) {
            return None;
        }
        let point = if c.script == "KpfStmtDisputePoint" { Some(c.int("point")?) } else { None };
        let (j, lib, _) = crate::thin_read::object_named(tx, copy)?;
        Some(Disputed { script: c.script, kind: c.int("kind")?, t0: c.int("t0")?, point, disputer: c.key("dkey")?, stater: c.key("stater")?, dispute_period: c.int("disputePeriod")?, position: c.key("position")?, statement: tx.inputs[j].previous_outpoint, lib, copy })
    };
    (0..tx.inputs.len()).filter_map(read).collect()
}

/// What a payload begins with where it carries a position's legs.
pub const LEGS_TAG: &[u8; 10] = b"kpf-legs-1";

/// A position's legs as its fixed part commits to them: the fixed part's hash, and each leg's bytes as the root of the
/// legs folds them (`Bilateral::leg_bytes_at`: the leg, and its holding fee where it has one).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Legs {
    pub fixed: [u8; 32],
    pub legs: Vec<Vec<u8>>,
}

impl Legs {
    /// `kpf-legs-1` ‖ fixed ‖ n ‖ n times (length ‖ the leg's bytes).
    pub fn payload(&self) -> Vec<u8> {
        let mut b = LEGS_TAG.to_vec();
        b.extend_from_slice(&self.fixed);
        b.push(self.legs.len() as u8);
        for l in &self.legs {
            b.push(l.len() as u8);
            b.extend_from_slice(l);
        }
        b
    }

    /// The legs a payload carries from its start, exactly.
    pub fn read(b: &[u8]) -> Option<Legs> {
        let rest = b.strip_prefix(&LEGS_TAG[..])?;
        if rest.len() < 33 {
            return None;
        }
        let fixed: [u8; 32] = rest[..32].try_into().ok()?;
        let n = rest[32] as usize;
        let mut at = 33;
        let mut legs = vec![];
        for _ in 0..n {
            let k = *rest.get(at)? as usize;
            legs.push(rest.get(at + 1..at + 1 + k)?.to_vec());
            at += 1 + k;
        }
        (at == rest.len() && n > 0).then_some(Legs { fixed, legs })
    }

    /// The root of the legs (`Bilateral::legs_root`).
    pub fn root(&self) -> [u8; 32] {
        self.legs.iter().fold([0u8; 32], |g, l| crate::committee::blake2b(&[&g[..], l].concat()))
    }

    /// The committee and the market of the leg `i` (from 0): its first two pushes of 32 bytes.
    pub fn market_of(&self, i: usize) -> Option<([u8; 32], [u8; 32])> {
        let l = self.legs.get(i)?;
        if l.len() < 66 || l[0] != 0x20 || l[33] != 0x20 {
            return None;
        }
        Some((l[34..66].try_into().ok()?, l[1..33].try_into().ok()?))
    }
}

/// The legs of a position of the 183 form, as its fixed part commits to them.
pub fn legs_bilateral(a: &crate::bilateral::Bilateral) -> Legs {
    Legs { fixed: a.fixed_hash(), legs: (0..a.legs.len()).map(|i| a.leg_bytes_at(i)).collect() }
}

/// The legs of a position of the 249 form, as its fixed part commits to them.
pub fn legs_either(a: &crate::either::Either) -> Legs {
    Legs { fixed: a.fixed(), legs: (0..a.x.legs.len()).map(|i| a.x.leg_bytes_at(i)).collect() }
}

/// The legs a payload carries: after a hint, or alone.
pub fn legs_in(payload: &[u8]) -> Option<Legs> {
    match payload.strip_prefix(&ASK_TAG[..]) {
        Some(_) => Legs::read(payload.get(ASK_LEN..)?),
        None => Legs::read(payload),
    }
}

/// The payload of a dispute of a price: the hint, and the position's legs after it.
pub fn dispute_payload(ask: &Ask, legs: &Legs) -> Vec<u8> {
    [ask.payload(), legs.payload()].concat()
}

/// The scripts whose entry `state` writes a statement on a position of either live form, and on a position with a token
/// leg (`KpfBiStateToken`, docs/DESIGN-TOKEN-LIVE.md, "As built, T1", and its twin of the 249 form,
/// `KpfBiStateTokenBehind`, "As built, T2", and the withdrawal's, `KpfBiStateTokenWithdraw`, "As built, T3": its `form`
/// shows the token leg after the root of the other legs, and the token's price is the last leg's), and on an option
/// position (`KpfBiStateOption`, and with a side behind its reserve `KpfBiStateOptionBehind`, docs/DESIGN-OPTIONS.md, "As built, O1": it is shown no fixed part but the base and the
/// form it builds the marked one from).
pub const STATE_SCRIPTS: [&str; 8] = ["KpfBiState", "KpfBiStateBehind", "KpfBiStateLegsBehind", "KpfBiStateToken", "KpfBiStateTokenBehind", "KpfBiStateTokenWithdraw", "KpfBiStateOption", "KpfBiStateOptionBehind"];

/// An entry of a script of a library with bilateral positions as a signature script calls it: the script, the entry, and
/// its arguments by name (the pushes before the entry's tag and the code, held to the entry's count of parameters).
fn call_in(sig: &[u8], names: &[&'static str]) -> Option<(&'static str, String, Vec<(String, Vec<u8>)>)> {
    let mut p = crate::thin_read::pushes(sig)?;
    let code = p.pop()?;
    let tag = p.pop()?;
    // (A statement's source is compiled into a script a case: the source's name and the part's own bytes.)
    let name = names.iter().flat_map(|n| crate::split::parts_of(n)).find(|n| crate::bilateral_build::code_of(n).ok() == Some(&code[..]))?;
    let abi = crate::thin_artifacts::base(name)?;
    let (entry, e) = abi.contracts.values().next()?.entries.iter().find(|(_, e)| e.dispatch_tag.as_bytes()[..] == tag[..])?;
    (e.params.len() == p.len()).then(|| (crate::split::whole_of(name), entry.to_string(), e.params.iter().map(|q| q.name.clone()).zip(p).collect()))
}

/// What a statement's own `state` transaction shows of the position it was stated on, held to that position: its fixed
/// part's hash and its moving part hash to the state of the object the transaction spent.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Shown {
    pub script: &'static str,
    pub fixed: [u8; 32],
    pub moving: Vec<u8>,
    /// The position's terms (90 bytes) and the root of its legs, as the statement's `form` shows them.
    pub terms: Vec<u8>,
    pub root: [u8; 32],
    /// The state hash of the position spent.
    pub position: [u8; 32],
    /// Of an option position, the base its statement showed (`base` of `KpfBiStateOption` and its twin behind).
    pub base: Option<i64>,
    /// The inputs of the transaction the copy names (`who`), the position's the first.
    pub places: [i64; 3],
}

/// The marked fixed part of an option position of the terms `terms` (90 bytes), the root `root` and the base `base`
/// (docs/DESIGN-OPTIONS.md 2.5: `blake2b(push8(38) ‖ push8(base) ‖ terms ‖ push(root))`).
fn option_fixed(terms: &[u8], root: &[u8; 32], base: i64) -> [u8; 32] {
    let i9 = |v: i64| [&[0x08u8][..], &crate::state::sm8(v)[..]].concat();
    crate::committee::blake2b(&[&i9(crate::options::OPTION_MARK)[..], &i9(base)[..], terms, &[0x20], &root[..]].concat())
}

impl Shown {
    /// Whether `l` are this position's legs: of its fixed part, folding to its root, and that root and its terms the
    /// fixed part (of one leg `blake2b(terms ‖ push(root))`, of several of the 249 form the mark more, of a position with
    /// a token leg the token's mark before: `blake2b(push8(35) ‖ terms ‖ push(root))`, `token::TokenPosition::fixed_hash`;
    /// of an option position the option's mark and the base before, `options::OptionBilateral::fixed_hash`).
    pub fn holds(&self, l: &Legs) -> bool {
        let root = l.root();
        let one = crate::committee::blake2b(&[&self.terms[..], &[0x20], &root[..]].concat());
        let many = crate::committee::blake2b(&[&self.terms[..], &[0x20], &root[..], &[&[0x08u8][..], &crate::state::sm8(crate::either::LEGS_TAG)[..]].concat()[..]].concat());
        let token = crate::committee::blake2b(&[&[0x08u8][..], &crate::state::sm8(crate::token::TOKEN_TAG)[..], &self.terms[..], &[0x20], &root[..]].concat());
        let option = self.base.is_some_and(|b| self.fixed == option_fixed(&self.terms, &root, b));
        l.fixed == self.fixed && root == self.root && (self.fixed == one || self.fixed == many || self.fixed == token || option)
    }

    /// The keys of side A and side B (the first two pushes of the moving part).
    pub fn keys(&self) -> Option<([u8; 32], [u8; 32])> {
        let m = &self.moving;
        if m.len() < 66 || m[0] != 0x20 || m[33] != 0x20 {
            return None;
        }
        Some((m[1..33].try_into().ok()?, m[34..66].try_into().ok()?))
    }
}

/// Every position the `state` entries of a transaction show, one a copy of `STATE_SCRIPTS` it spends, each held to the
/// object its own `who` names: `blake2b(push(fixed) ‖ moving)` is that object's state (review A24D-3: read by the first
/// script and the first object, a statement beside another was read as the other, or not at all).
pub fn states_shown(tx: &Transaction) -> Vec<Shown> {
    (0..tx.inputs.len()).filter_map(|copy| state_at(tx, copy)).collect()
}

/// The positions the statement at the output `output` of `tx` may be stated on: that whose copy names the input the
/// output goes on from (`thin_read::authorized_by`); every one shown where the output is bound to no input. Empty: the
/// output was written by another operation (an answer, a dismissal), whatever is stated beside it.
pub fn state_written(tx: &Transaction, output: usize) -> Vec<Shown> {
    let by = crate::thin_read::authorized_by(tx, output).map(|a| a as i64);
    states_shown(tx).into_iter().filter(|s| by.is_none_or(|a| s.places.contains(&a))).collect()
}

/// The position the copy at the input `copy` of `tx` states on, where it is a statement's.
fn state_at(tx: &Transaction, copy: usize) -> Option<Shown> {
    let sig = &tx.inputs[copy].signature_script;
    let (script, entry, args) = call_in(sig, &STATE_SCRIPTS)?;
    if entry != "state" {
        return None;
    }
    let arg = |n: &str| args.iter().find(|(k, _)| k == n).map(|(_, v)| v.clone());
    let (moving, form) = (arg("moving")?, arg("form")?);
    // (An option statement is shown no fixed part: its script builds the marked one from the base and the form, and so
    // does the reader.)
    let base = if matches!(script, "KpfBiStateOption" | "KpfBiStateOptionBehind") { Some(crate::thin_read::num(&arg("base")?)?) } else { None };
    let fixed: [u8; 32] = match base {
        Some(b) if form.len() == 122 => option_fixed(&form[..90], &form[90..122].try_into().ok()?, b),
        Some(_) => return None,
        None => arg("fixed")?.try_into().ok()?,
    };
    // (A token statement's form: the terms, the root of the other legs and the token leg, whose root is that root with
    // the token leg folded in; every other statement's: the terms and the root.)
    let root: [u8; 32] = match (script, form.len()) {
        ("KpfBiStateToken" | "KpfBiStateTokenBehind" | "KpfBiStateTokenWithdraw", n) if n == crate::token::TOKEN_FORM_LEN => crate::committee::blake2b(&form[90..]),
        ("KpfBiStateToken" | "KpfBiStateTokenBehind" | "KpfBiStateTokenWithdraw", _) => return None,
        (_, 122) => form[90..].try_into().ok()?,
        _ => return None,
    };
    let (_, _, position) = crate::thin_read::object_named(tx, copy)?;
    if crate::committee::blake2b(&[&[0x20u8][..], &fixed[..], &moving[..]].concat()) != position {
        return None;
    }
    Some(Shown { script, fixed, moving, terms: form[..90].to_vec(), root, position, base, places: crate::thin_read::places(sig)? })
}

/// The object of the library `lib` that the output `output` of `tx` goes on from: the output spent. That of the input the
/// output's binding names, where it is an object of `lib`; else the transaction's one object of `lib`, and none where it
/// spends several.
pub fn object_before(tx: &Transaction, output: usize, lib: &[u8; 32]) -> Option<kaspa_consensus_core::tx::TransactionOutpoint> {
    let of = |j: usize| tx.inputs.get(j).filter(|i| crate::thin_read::slot_of(&i.signature_script).is_some_and(|(l, _)| l == *lib)).map(|i| i.previous_outpoint);
    crate::thin_read::authorized_by(tx, output).and_then(of).or_else(|| {
        let mut all = (0..tx.inputs.len()).filter_map(of);
        all.next().filter(|_| all.next().is_none())
    })
}

/// A payload of a position's legs at a side's address: `coin` in (a coin of the payer), its change back; where `to` is
/// another key than the coin's, 0.2 KAS to it (an output a reader of `to's` address lists; the least the tool writes).
pub fn legs_tx(coin: &KeyUtxo, to: &[u8; 32], legs: &Legs, rate: u64) -> Result<OBuilt> {
    if legs.legs.is_empty() || legs.legs.len() > 6 {
        return Err(Error::Invalid("a position holds one to six legs".into()));
    }
    if *to == coin.key {
        let mut d = ODraft::new(rate, FeeMode::Relay);
        d.fund(std::slice::from_ref(coin), &coin.key);
        d.payload = legs.payload();
        return d.finish();
    }
    crate::thin_build::send(to, 20_000_000, legs.payload(), crate::thin_build::Payer { funds: std::slice::from_ref(coin), change_to: coin.key, rate })
}

/// The signed prices of `records` that an attest of `table` for `market` at `t0` takes: each of a member of the table,
/// of this committee, market and time, verifying; the first of each key.
pub fn of_table(table: &EpochTable, committee: &[u8; 32], market: &[u8; 32], t0: i64, records: &[Record]) -> Vec<SignedPrice> {
    let mut out: Vec<SignedPrice> = vec![];
    for r in records {
        if r.market != *market || r.sp.t0 != t0 || out.iter().any(|s| s.key == r.sp.key) {
            continue;
        }
        if !table.members.iter().any(|m| m.taken() && m.key == r.sp.key) {
            continue;
        }
        if (0..=PRICE_LIMIT).contains(&r.sp.price) && price_verifies(&r.sp, committee, market) {
            out.push(r.sp);
        }
    }
    out
}

/// The signed prices an attest carries (review IR13-11, docs/DESIGN-PRICE-BAND.md 5): the signature script of an epoch
/// table's input spent by `attest` (beside `KpfPriceWrite` in a note's transaction, or any other claim), its members read
/// in `table`, the epoch table it was spent as. Two notes of one time that disagree carry two prices of each member they
/// share, so their attests are proof against those members as posts are (`twice` over both). `None`: not an attest's
/// signature script.
pub fn attest_records(sig_script: &[u8], table: &EpochTable) -> Option<Vec<Record>> {
    if sig_script.len() < 1_153 || sig_script[0] != 0x20 || sig_script[33] != 0x08 || sig_script[42] != 0x08 || sig_script[51] != 0x08 || sig_script[60..62] != [0x4c, 0x78] || sig_script[182..185] != [0x4d, 0xc0, 0x03] {
        return None;
    }
    let int = |i: usize| crate::state::int8(&sig_script[i..i + 8]);
    let (market, t0, bits): ([u8; 32], i64, i64) = (sig_script[1..33].try_into().ok()?, int(34), int(52));
    let mut out = vec![];
    for (i, m) in table.members.iter().enumerate() {
        if bits >> i & 1 == 0 {
            continue;
        }
        let sig: [u8; 64] = sig_script[185 + 64 * i..249 + 64 * i].try_into().ok()?;
        out.push(Record { market, sp: SignedPrice { key: m.key, t0, price: int(62 + 8 * i), sig } });
    }
    Some(out)
}

/// Two different prices of one key for one market and time among `records` of `committee`, both verifying: proof against
/// the key (`KpfCommittee.forfeit`, `KpfExit.forfeit`). Each pair once.
pub fn twice(committee: &[u8; 32], records: &[Record]) -> Vec<(Record, Record)> {
    let mut out: Vec<(Record, Record)> = vec![];
    for (i, a) in records.iter().enumerate() {
        for b in &records[i + 1..] {
            if a.market == b.market && a.sp.key == b.sp.key && a.sp.t0 == b.sp.t0 && a.sp.price != b.sp.price && crate::committee::equivocation(&a.sp, &b.sp, committee, &a.market) && !out.iter().any(|(x, _)| x.sp.key == a.sp.key && x.market == a.market && x.sp.t0 == a.sp.t0) {
                out.push((*a, *b));
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::committee::sign_price;
    use kaspa_consensus_core::tx::{TransactionId, TransactionOutpoint};
    use secp256k1::{Keypair, Secp256k1, SecretKey};

    fn kp(seed: u8) -> Keypair {
        Keypair::from_secret_key(&Secp256k1::new(), &SecretKey::from_slice(&[seed; 32]).unwrap())
    }

    #[test]
    fn a_post_and_a_hint_read_back_as_written() {
        let k = kp(7);
        let (committee, m1, m2) = ([1u8; 32], [2u8; 32], [3u8; 32]);
        let p = Post { committee, records: vec![Record { market: m1, sp: sign_price(&k, &committee, &m1, 33_500, 1_000_000_000) }, Record { market: m2, sp: sign_price(&k, &committee, &m2, 33_600, 7) }] };
        let b = p.payload();
        assert_eq!(b.len(), POST_HEAD + 2 * RECORD_LEN);
        assert_eq!(Post::read(&b), Some(p.clone()));
        assert_eq!(p.verified().len(), 2);
        // (One byte more or less is no post; a price changed is a post whose record does not verify.)
        assert_eq!(Post::read(&b[..b.len() - 1]), None);
        let mut c = b.clone();
        c[POST_HEAD + 40] ^= 1;
        assert_eq!(Post::read(&c).map(|q| q.verified().len()), Some(1));
        let a = Ask { committee, market: m1, t0: 33_500 };
        assert_eq!(a.payload().len(), ASK_LEN);
        assert_eq!(Ask::read(&a.payload()), Some(a));
        assert_eq!(Ask::read(&b), None);
    }

    #[test]
    fn a_post_spends_one_coin_of_its_member_and_pays_it_back() {
        let k = kp(8);
        let key = k.x_only_public_key().0.serialize();
        let committee = [4u8; 32];
        let market = [5u8; 32];
        let coin = KeyUtxo { outpoint: TransactionOutpoint { transaction_id: TransactionId::from_bytes([9; 32]), index: 0 }, amount: 100_000_000, daa: 0, key };
        let p = Post { committee, records: vec![Record { market, sp: sign_price(&k, &committee, &market, 100, 5) }] };
        let b = post_tx(&coin, &p, crate::tx::MIN_FEE_RATE).unwrap();
        assert_eq!((b.tx.version, b.tx.inputs.len(), b.tx.outputs.len()), (1, 1, 1));
        assert_eq!(b.tx.outputs[0].script_public_key, crate::tx::p2pk_spk(&key));
        assert_eq!(post_of(&b.tx), Some(p.clone()));
        let other = kp(9);
        let q = Post { committee, records: vec![Record { market, sp: sign_price(&other, &committee, &market, 100, 5) }] };
        assert!(post_tx(&coin, &q, crate::tx::MIN_FEE_RATE).is_err(), "another key's record");
        let mut ks = crate::tx::KeySet::new();
        ks.add_keypair(k);
        let sg = b.sign(&ks).unwrap();
        assert!(crate::verify::verify(&sg.tx, &sg.entries).is_ok());
        assert!(sg.fee < 300_000, "a post of one record pays about 0.0018 KAS at the floor: {}", sg.fee);
    }

    #[test]
    fn legs_read_back_after_a_hint_and_name_their_market() {
        let leg = |m: u8| crate::thin::leg_bytes(&crate::cross::XLeg { market: [m; 32], committee: [9; 32], scale: 100_000_000, price_max: 1_000, size: 5, dir: 1, entry: 10 });
        let l = Legs { fixed: [3; 32], legs: vec![leg(1), leg(2)] };
        let a = Ask { committee: [9; 32], market: [2; 32], t0: 7 };
        let p = dispute_payload(&a, &l);
        assert_eq!((Ask::read(&p), legs_in(&p)), (Some(a), Some(l.clone())));
        assert_eq!(legs_in(&l.payload()), Some(l.clone()));
        assert_eq!(l.market_of(1), Some(([9; 32], [2; 32])));
        assert_eq!(l.market_of(2), None);
        assert_eq!(Legs::read(&l.payload()[..l.payload().len() - 1]), None);
    }

    #[test]
    fn two_prices_of_one_time_are_found_once() {
        let k = kp(10);
        let (committee, market) = ([6u8; 32], [7u8; 32]);
        let r = |p: i64, t0: i64| Record { market, sp: sign_price(&k, &committee, &market, t0, p) };
        let v = vec![r(10, 100), r(10, 100), r(11, 100), r(12, 100), r(10, 200)];
        let t = twice(&committee, &v);
        assert_eq!(t.len(), 1);
        assert_eq!((t[0].0.sp.price, t[0].1.sp.price), (10, 11));
        assert!(price_point(4, 2) && price_point(2, 4) && !price_point(4, 1) && !price_point(4, 0) && !price_point(5, 2) && !price_point(1, 2));
    }
}
