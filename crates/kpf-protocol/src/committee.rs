//! Committee markets (`docs/DESIGN-COMMITTEE.md`): the staked committee that signs prices, its epoch tables and unbonding stakes, signed prices and
//! attestations, as states with their codecs and as a pure model of every entry of `KpfCommittee`, `KpfEpochTable` and
//! `KpfExit` (what the contract accepts and what it writes).
//!
//! | object | state | bytes |
//! |---|---|---|
//! | committee | `epochDaa, exitDaa, minMemberStake, quorumBps, spreadBps, minTotal, epoch tables, epochTableValue, from` (ints), the table, the holds, the judge block, `chargeBond, chargeDaa`, `last` (the hash of the last roll's table) | 1307 |
//! | epoch table | the table, `total, from, until`, `pay` (the key its retire pays), `quorumBps, spreadBps` | 681 |
//! | unbonding stake | `ownerKey, amount, release`, the hold, the judge block, `chargeBond, chargeDaa` | 191 |
//! | charge | `status, clock, committeeId, stakeKey, payKey, market, t0, price, atStake`, the judge block, `chargeBond, chargeDaa` | 284 |
//! | unbonding stake of the struck family | `ownerKey, amount, release, until`, the stake's terms, the judge block, `chargeBond, chargeDaa` | 200 |
//! | seal of a charge (the struck family) | the charge's id, `born` | 42 |
//!
//! The struck family (`KpfCommitteeStruck`, docs/DESIGN-PQ.md 3.7, decisions 330 to 340) keeps in the 32 bytes of a
//! member's holds its stake's terms ([`StakeTerms`]): since when its signature counts, what tells it from every other
//! stake, what it joined with and how many charges are open on it.
//!
//! The table is one 600-byte push (`0x4d 0x58 0x02` + 15 x (x-only key 32, weight as an 8-byte script number)).
//! Fifteen members: a node admits at most 15 signature operations in an input's script and counts an epoch table's data
//! signatures, one a member (live run 3).

use secp256k1::{Keypair, Message, Secp256k1, XOnlyPublicKey};
use silverscript_abi::ArtifactValue;

use crate::error::{Error, Result};
use crate::judge::{JudgeMarket, JudgeParams};
use crate::state::{encode, sm8, to_args, Cursor, F, BPS, CSV_LIMIT, LOCK_TIME_THRESHOLD};

pub const MEMBERS: usize = 15;
pub const TABLE_LEN: usize = 600;
pub const COMMITTEE_STATE_LEN: usize = 1307;
pub const EPOCH_TABLE_STATE_LEN: usize = 681;
pub const EXIT_STATE_LEN: usize = 191;
/// An unbonding stake of the struck family (`KpfExitStruck`): `until` more.
pub const EXIT_STRUCK_STATE_LEN: usize = 200;
/// A charge's seal (`KpfChargeSeal`): the charge's id and the stake's `born`.
pub const SEAL_STATE_LEN: usize = 42;
pub const CHARGE_STATE_LEN: usize = 284;
/// How many charges made after a charge its witness can name (`DEPTH`).
pub const HOLD_DEPTH: usize = 8;
/// The holds of the members: one hash a member, zero for none; in the struck family the stake's terms ([`StakeTerms`]),
/// zero for an empty place.
pub type Holds = [[u8; 32]; MEMBERS];
pub const NO_HOLD: [u8; 32] = [0; 32];
pub const NO_HOLDS: Holds = [NO_HOLD; MEMBERS];
/// The ids added to a stake's holds after a charge, in order (zero: none).
pub type Later = [[u8; 32]; HOLD_DEPTH];
pub const NO_LATER: Later = [NO_HOLD; HOLD_DEPTH];
pub const CHARGE_PENDING: i64 = 1;
pub const CHARGE_CONTESTED: i64 = 2;
pub const CHARGE_UPHELD: i64 = 3;
pub const CHARGE_REFUTED: i64 = 4;
pub const CHARGE_LAPSED: i64 = 5;
/// What a signed price's digest starts with.
pub const PRICE_TAG: &[u8] = b"kpf-tick-1";
pub const KAS: i64 = 100_000_000;
pub const MEMBER_MAX: i64 = 250_000_000_000_000_000;
pub const TOTAL_MAX: i64 = 4_000_000_000_000_000_000;
pub const MAX_EPOCH_TABLES: i64 = 6;
pub const EPOCH_TABLE_MIN: i64 = 100_000_000;
pub const EPOCH_TABLE_MAX: i64 = 10_000_000_000;
pub const EPOCH_MIN: i64 = 100;
pub const SPREAD_MAX: i64 = 1_000;
/// The age `join`, `topUp` and `leave` need of the committee UTXO (`KpfCommittee.REST_DAA`): a roll needs none.
pub const REST_DAA: u64 = 20;
/// A slashed stake: the sender of the proof keeps one part in `REWARD_DIV`, the rest is burned.
pub const REWARD_DIV: i64 = 10;
/// A burn below this is not required (`BURN_DUST`).
pub const BURN_DUST: i64 = 2_000_000;
/// The largest price an epoch table attests (`KpfEpochTable.PRICE_LIMIT`).
pub const PRICE_LIMIT: i64 = 900_000_000_000_000;
pub const ROLL_MAX: i64 = 1_048_576;

/// Why the model refuses (a contract `require`); for messages only.
pub type Refusal = &'static str;

fn chk(ok: bool, why: Refusal) -> std::result::Result<(), Refusal> {
    if ok {
        Ok(())
    } else {
        Err(why)
    }
}

/// blake2b-256, the contracts' `blake2b` (the hash of a P2SH script public key).
pub fn blake2b(data: &[u8]) -> [u8; 32] {
    kaspa_txscript::pay_to_script_hash_script(data).script()[2..34].try_into().expect("P2SH script")
}

// ---------------------------------------------------------------- the table

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Member {
    pub key: [u8; 32],
    pub weight: i64,
}

impl Member {
    pub const EMPTY: Member = Member { key: [0; 32], weight: 0 };
    pub fn taken(&self) -> bool {
        self.weight > 0
    }
}

pub type Table = [Member; MEMBERS];

pub const EMPTY_TABLE: Table = [Member::EMPTY; MEMBERS];

pub fn table_bytes(t: &Table) -> Vec<u8> {
    let mut b = Vec::with_capacity(TABLE_LEN);
    for s in t {
        b.extend_from_slice(&s.key);
        b.extend_from_slice(&sm8(s.weight));
    }
    b
}

/// The table as its state push.
fn table_push(t: &Table) -> Vec<u8> {
    let mut b = vec![0x4d, 0x58, 0x02];
    b.extend_from_slice(&table_bytes(t));
    b
}

fn read_table(c: &mut Cursor) -> Result<Table> {
    let s = c.b.get(c.at..c.at + 3 + TABLE_LEN).ok_or_else(|| Error::Decode("state ends inside the member table".into()))?;
    if s[..3] != [0x4d, 0x58, 0x02] {
        return Err(Error::Decode(format!("byte {}: expected the 600-byte table push", c.at)));
    }
    let mut t = EMPTY_TABLE;
    for (i, member) in t.iter_mut().enumerate() {
        let e = &s[3 + 40 * i..3 + 40 * i + 40];
        member.key.copy_from_slice(&e[..32]);
        let mut m: [u8; 8] = e[32..40].try_into().expect("8 bytes");
        let neg = m[7] & 0x80 != 0;
        m[7] &= 0x7f;
        let mag = u64::from_le_bytes(m);
        if mag > i64::MAX as u64 || (neg && mag == 0) {
            return Err(Error::Decode(format!("member {i}: weight is not in canonical form")));
        }
        member.weight = if neg { -(mag as i64) } else { mag as i64 };
    }
    c.at += 3 + TABLE_LEN;
    Ok(t)
}

/// What `KpfCommittee.roll` keeps of the table it writes (`last`): the blake2b of its 600 bytes.
pub fn table_hash(t: &Table) -> [u8; 32] {
    blake2b(&table_bytes(t))
}

pub fn total_of(t: &Table) -> i64 {
    t.iter().map(|s| s.weight).sum()
}

// ---------------------------------------------------------------- holds and charges

/// The holds `h` with the charge `cid` added: `blake2b(h || cid)`.
pub fn hold_add(h: &[u8; 32], cid: &[u8; 32]) -> [u8; 32] {
    let mut b = h.to_vec();
    b.extend_from_slice(cid);
    blake2b(&b)
}

/// The holds `a` with the ids of `later` added in order (`fold`).
pub fn hold_fold(a: &[u8; 32], later: &Later) -> [u8; 32] {
    later.iter().filter(|x| **x != NO_HOLD).fold(*a, |h, x| hold_add(&h, x))
}

/// What shows `cid` to be among the holds made of `ids` (the charges of one stake that are not settled, in the order
/// they were made): the holds before it and the ids after it. `None`: it is not among them, or more than
/// [`HOLD_DEPTH`] charges were made after it (they must be settled first).
pub fn hold_witness(ids: &[[u8; 32]], cid: &[u8; 32]) -> Option<([u8; 32], Later)> {
    let at = ids.iter().position(|x| x == cid)?;
    let rest = &ids[at + 1..];
    if rest.len() > HOLD_DEPTH {
        return None;
    }
    let a = ids[..at].iter().fold(NO_HOLD, |h, x| hold_add(&h, x));
    let mut later = NO_LATER;
    later[..rest.len()].copy_from_slice(rest);
    Some((a, later))
}

/// The holds `h` without `cid`, which the witness shows to be among them (`held`).
pub fn hold_without(h: &[u8; 32], cid: &[u8; 32], a: &[u8; 32], later: &Later) -> std::result::Result<[u8; 32], Refusal> {
    chk(*cid != NO_HOLD, "the charge has no covenant id")?;
    chk(hold_fold(&hold_add(a, cid), later) == *h, "the charge is not among the stake's holds with this witness")?;
    Ok(hold_fold(a, later))
}

/// What a refuted charge takes of a stake `w` (`takeOf`, reviews C5 and C6): at most the NO total of its verdict.
/// When less than 1 KAS would be left: all of `w` if this is the stake's last hold, all but 1 KAS while it has
/// `others` (the other charges are settled against that).
pub fn take_of(w: i64, no: i64, others: bool) -> std::result::Result<i64, Refusal> {
    chk(no > 0, "the verdict has no NO total")?;
    let s = w.min(no);
    Ok(if w - s >= KAS {
        s
    } else if others {
        (w - KAS).max(0)
    } else {
        w
    })
}

/// The author's share of a slash that takes `s` (`rewardOf`): a tenth of the lesser of the stake as it was charged
/// and the NO total, and no more than `s`.
pub fn reward_of(s: i64, at_stake: i64, no: i64) -> std::result::Result<i64, Refusal> {
    chk(at_stake > 0, "the charge records no stake")?;
    Ok((at_stake.min(no) / REWARD_DIV).min(s))
}

/// What a held stake `w` keeps when it is shown two prices (`keptOf`, review C5): a tenth, at least 1 KAS.
pub fn kept_of(w: i64) -> std::result::Result<i64, Refusal> {
    let rem = (w / REWARD_DIV).max(KAS);
    chk(w > rem, "a held stake of 1 KAS or less keeps all of it until its charges are settled")?;
    Ok(rem)
}

pub fn later_bytes(l: &Later) -> Vec<u8> {
    l.concat()
}

/// What a charge on a stake of the committee costs, how long it waits for a contest, and who judges it (`judge`,
/// `chargeBond`, `chargeDaa`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ChargeParams {
    pub judge: JudgeMarket,
    pub bond: i64,
    pub daa: i64,
    /// Of a committee that writes day tables (`KpfCommitteeDay`, docs/DESIGN-OPTIONS.md 2.8): its objects run that
    /// family's templates (`committee_artifacts::day_kit`). No byte of a state says it: the template does.
    pub days: bool,
    /// Of a committee whose slash writes the committee's record of a refuted price (`KpfCommitteeStruck`,
    /// docs/DESIGN-STAKE-CAP.md 5.3, docs/DESIGN-PQ.md 3.7): a committee that writes day tables too (`days`), its objects
    /// running that family's templates (`committee_artifacts::struck_kit`).
    pub struck: bool,
}

impl ChargeParams {
    /// `checkCharge` (the judge block's own bounds are the judge's: [`ChargeParams::judge_ok`]).
    pub fn check(&self) -> std::result::Result<(), Refusal> {
        chk(!self.struck || self.days, "a committee that writes the record of a refuted price writes day tables too")?;
        chk(self.bond >= KAS && self.bond <= MEMBER_MAX, "chargeBond out of range")?;
        chk(self.daa > 0 && self.daa < CSV_LIMIT, "chargeDaa out of range")
    }
    /// `KpfStake.checkJudge` of the judge block: a block that fails it gets no stake, so no charge is ever contested.
    pub fn judge_ok(&self) -> bool {
        self.judge.p.check().is_ok()
    }
    /// The family of these parameters' committee: the plain one, the one that writes day tables, or the one whose slash
    /// writes the record of a refuted price.
    pub fn family(&self) -> Family {
        if self.struck {
            Family::Struck
        } else if self.days {
            Family::Day
        } else {
            Family::Plain
        }
    }
    /// Testnet defaults: the judge's (a stake of 100 KAS aged 7 days, rounds of 12 hours), a bond of 10 KAS, an hour
    /// to contest.
    pub fn testnet() -> ChargeParams {
        ChargeParams { judge: JudgeMarket { id: blake2b(b"kpf committee judge 1"), p: JudgeParams::testnet() }, bond: 10 * KAS, daa: 36_000, days: false, struck: false }
    }
    /// The 107 bytes a committee, its exits and its charges share: the judge block as one push, `chargeBond`, `chargeDaa`.
    pub fn state_bytes(&self) -> Vec<u8> {
        let mut b = vec![0x4c, 0x57];
        b.extend_from_slice(&self.judge.bytes());
        b.extend_from_slice(&encode(&[F::I(self.bond), F::I(self.daa)]));
        b
    }
    pub fn args(&self) -> Vec<ArtifactValue> {
        let mut a = vec![ArtifactValue::Bytes(self.judge.bytes())];
        a.extend(to_args(&[F::I(self.bond), F::I(self.daa)]));
        a
    }
    fn read(c: &mut Cursor) -> Result<ChargeParams> {
        let s = c.b.get(c.at..c.at + 89).ok_or_else(|| Error::Decode("state ends inside the judge block".into()))?;
        if s[..2] != [0x4c, 0x57] {
            return Err(Error::Decode(format!("byte {}: expected the 87-byte judge block push", c.at)));
        }
        let mut j = Cursor { b: &s[2..], at: 0 };
        let judge = JudgeMarket { id: j.b32()?, p: JudgeParams { mu_bps: j.int()?, age: j.int()?, unbond: j.int()?, round: j.int()?, burn_bps: j.int()?, min_stake: j.int()? } };
        j.done()?;
        c.at += 89;
        Ok(ChargeParams { judge, bond: c.int()?, daa: c.int()?, days: false, struck: false })
    }
}

/// The three committee families, each of its own templates (no byte of a state says which: the template does).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Family {
    /// `KpfCommittee` (`contracts/artifacts/committee/`).
    Plain,
    /// `KpfCommitteeDay`, which writes day tables (`contracts/artifacts/committee-day/`).
    Day,
    /// `KpfCommitteeStruck`, a day committee whose every slash writes the committee's record of the refuted price
    /// (`contracts/artifacts/committee-struck/`).
    Struck,
}

impl Family {
    /// The parameters of a charge of this family, the others as `c`'s.
    pub fn of(self, c: ChargeParams) -> ChargeParams {
        ChargeParams { days: self != Family::Plain, struck: self == Family::Struck, ..c }
    }
}

/// The shortest exit time of a committee whose slash writes the committee's record: a day (decision 207 of
/// docs/DESIGN-STAKE-CAP.md), checked by its roll.
pub const STRUCK_EXIT_MIN: i64 = 864_000;

/// What the struck family keeps of a stake (`KpfCommitteeStruck.termsOf`, `KpfExitStruck.terms`; docs/DESIGN-PQ.md 3.7):
/// 32 bytes, in the place of the holds of the other families.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StakeTerms {
    /// The first time its signature counts at: the epoch after the one it joined in, or that one where the committee was
    /// never rolled (decision 335).
    pub first: i64,
    /// The DAA score of the committee's output its join spent, which no other stake of the committee has (331).
    pub born: i64,
    /// What it joined with: what a contest of a charge of it brings at the least (334).
    pub base: i64,
    /// Its charges not settled yet (330).
    pub open: i64,
}

impl StakeTerms {
    pub fn bytes(&self) -> [u8; 32] {
        let mut b = [0u8; 32];
        for (k, v) in [self.first, self.born, self.base, self.open].into_iter().enumerate() {
            b[8 * k..8 * k + 8].copy_from_slice(&sm8(v));
        }
        b
    }
    pub fn of(b: &[u8; 32]) -> StakeTerms {
        let at = |k: usize| crate::state::int8(&b[8 * k..8 * k + 8]);
        StakeTerms { first: at(0), born: at(1), base: at(2), open: at(3) }
    }
    fn with_open(&self, open: i64) -> std::result::Result<StakeTerms, Refusal> {
        chk(open >= 0, "no charge is open on the stake")?;
        Ok(StakeTerms { open, ..*self })
    }
}

/// The committee's seal of a charge (`KpfChargeSeal`, decision 330): an output under the committee's id, written beside
/// the charge, that names its id and the stake charged.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Seal {
    pub charge: [u8; 32],
    pub born: i64,
}

impl Seal {
    pub fn state_bytes(&self) -> Vec<u8> {
        encode(&[F::B(self.charge), F::I(self.born)])
    }
    /// Constructor arguments: the charge's template, then the state.
    pub fn ctor(&self, charge_tpl: [u8; 32], pre: i64, suf: i64) -> Vec<ArtifactValue> {
        let mut a = vec![ArtifactValue::Bytes(charge_tpl.to_vec())];
        a.extend(to_args(&[F::I(pre), F::I(suf), F::B(self.charge), F::I(self.born)]));
        a
    }
    pub fn decode_state(b: &[u8]) -> Result<Seal> {
        let mut c = Cursor { b, at: 0 };
        let s = Seal { charge: c.b32()?, born: c.int()? };
        c.done()?;
        Ok(s)
    }
}

/// What a refuted charge of the struck family takes of a stake and where it goes (`KpfCommitteeStruck.slash`,
/// `KpfExitStruck.slash`; decisions 332 and 333).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Taken {
    /// What leaves the stake: no more than the verdict's NO side had at risk, and all but 1 KAS at the most.
    pub taken: i64,
    /// Of it, the author's coin that the record keeps, back to it.
    pub back: i64,
    /// Of it, the author's tenth of the stake charged.
    pub reward: i64,
    pub burned: i64,
}

/// The same of a stake `w` charged at `at_stake`, by a verdict of the NO total `no`.
pub fn taken_of(w: i64, at_stake: i64, no: i64) -> Taken {
    let taken = (w - KAS).min(no);
    let back = taken.min(KAS);
    let reward = (at_stake / REWARD_DIV).min(taken - back);
    Taken { taken, back, reward, burned: taken - back - reward }
}

/// What a forfeit of the struck family leaves of a stake `w` with `open` charges and what it burns (338): the tenth, 1
/// KAS at the least, is not burned; it stays under open charges, else 1 KAS of it does and the rest is the sender's.
pub fn forfeit_struck(w: i64, open: i64) -> (i64, i64) {
    let tenth = (w / REWARD_DIV).max(KAS);
    (if open > 0 { tenth } else { KAS }, w - tenth)
}

/// The build constants of `KpfCommittee` and `KpfExit`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RConsts {
    pub epoch_table_tpl: [u8; 32],
    pub exit_tpl: [u8; 32],
    pub charge_tpl: [u8; 32],
    pub charge_pre: i64,
    pub charge_suf: i64,
}

impl RConsts {
    fn charge_args(&self) -> Vec<ArtifactValue> {
        let mut a = vec![ArtifactValue::Bytes(self.charge_tpl.to_vec())];
        a.extend(to_args(&[F::I(self.charge_pre), F::I(self.charge_suf)]));
        a
    }
}

/// The build constants of `KpfCharge`: the judge's template and entry tags (the oracle family's), the lengths of the
/// committee's and the exit's scripts and the tags of their `slash` and `clear`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ChargeConsts {
    pub judge_tpl: [u8; 32],
    pub judge_pre: i64,
    pub judge_suf: i64,
    pub open_tag: [u8; 4],
    pub resolve_tag: [u8; 4],
    pub committee_len: i64,
    pub exit_len: i64,
    pub committee_slash: [u8; 4],
    pub committee_clear: [u8; 4],
    pub exit_slash: [u8; 4],
    pub exit_clear: [u8; 4],
}

/// The build constants of `KpfChargeStruck`: the judge's as [`ChargeConsts`], and the lengths of the committee's and of
/// its exit's scripts, of the whole signature scripts of their `slash` and `clear`, and their tags.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StruckChargeConsts {
    pub judge_tpl: [u8; 32],
    pub judge_pre: i64,
    pub judge_suf: i64,
    pub open_tag: [u8; 4],
    pub resolve_tag: [u8; 4],
    pub committee_len: i64,
    pub committee_slash_sig: i64,
    pub committee_clear_sig: i64,
    pub exit_len: i64,
    pub exit_sig: i64,
    pub committee_slash: [u8; 4],
    pub committee_clear: [u8; 4],
    pub exit_slash: [u8; 4],
    pub exit_clear: [u8; 4],
}

/// A charge that a key signed a false price (`KpfCharge`, or `KpfChargeStruck` of the struck family).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Charge {
    pub status: i64,
    /// Contested: the DAA score the charge was accepted at. Decided: the NO total of the verdict. Pending: 0.
    pub clock: i64,
    pub committee_id: [u8; 32],
    pub stake_key: [u8; 32],
    pub pay_key: [u8; 32],
    pub market: [u8; 32],
    pub t0: i64,
    pub price: i64,
    /// What the stake held when it was charged.
    pub at_stake: i64,
    pub p: ChargeParams,
}

impl Charge {
    /// The charge `KpfCommittee.charge` and `KpfExit.charge` write.
    pub fn new(committee_id: [u8; 32], stake_key: [u8; 32], pay_key: [u8; 32], market: [u8; 32], t0: i64, price: i64, at_stake: i64, p: ChargeParams) -> Charge {
        Charge { status: CHARGE_PENDING, clock: 0, committee_id, stake_key, pay_key, market, t0, price, at_stake, p }
    }
    fn fields(&self) -> Vec<F> {
        vec![F::I(self.status), F::I(self.clock), F::B(self.committee_id), F::B(self.stake_key), F::B(self.pay_key), F::B(self.market), F::I(self.t0), F::I(self.price), F::I(self.at_stake)]
    }
    pub fn state_bytes(&self) -> Vec<u8> {
        let mut b = encode(&self.fields());
        b.extend_from_slice(&self.p.state_bytes());
        b
    }
    pub fn ctor(&self, k: &ChargeConsts) -> Vec<ArtifactValue> {
        let by = |t: &[u8]| ArtifactValue::Bytes(t.to_vec());
        let mut a = vec![by(&k.judge_tpl)];
        a.extend(to_args(&[F::I(k.judge_pre), F::I(k.judge_suf)]));
        a.extend([by(&k.open_tag), by(&k.resolve_tag)]);
        a.extend(to_args(&[F::I(k.committee_len), F::I(k.exit_len)]));
        a.extend([by(&k.committee_slash), by(&k.committee_clear), by(&k.exit_slash), by(&k.exit_clear)]);
        a.extend(to_args(&self.fields()));
        a.extend(self.p.args());
        a
    }
    /// Constructor arguments of `KpfChargeStruck`.
    pub fn ctor_struck(&self, k: &StruckChargeConsts) -> Vec<ArtifactValue> {
        let by = |t: &[u8]| ArtifactValue::Bytes(t.to_vec());
        let mut a = vec![by(&k.judge_tpl)];
        a.extend(to_args(&[F::I(k.judge_pre), F::I(k.judge_suf)]));
        a.extend([by(&k.open_tag), by(&k.resolve_tag)]);
        a.extend(to_args(&[F::I(k.committee_len), F::I(k.committee_slash_sig), F::I(k.committee_clear_sig), F::I(k.exit_len), F::I(k.exit_sig)]));
        a.extend([by(&k.committee_slash), by(&k.committee_clear), by(&k.exit_slash), by(&k.exit_clear)]);
        a.extend(to_args(&self.fields()));
        a.extend(self.p.args());
        a
    }
    pub fn decode_state(b: &[u8]) -> Result<Charge> {
        let mut c = Cursor { b, at: 0 };
        let w = Charge {
            status: c.int()?,
            clock: c.int()?,
            committee_id: c.b32()?,
            stake_key: c.b32()?,
            pay_key: c.b32()?,
            market: c.b32()?,
            t0: c.int()?,
            price: c.int()?,
            at_stake: c.int()?,
            p: ChargeParams::read(&mut c)?,
        };
        c.done()?;
        Ok(w)
    }
    /// `KpfCharge.contest`, of a charge accepted at `born`.
    /// (Of the struck family with at least the stake charged: [`Charge::contest_least`].)
    pub fn contested(&self, born: i64) -> std::result::Result<Charge, Refusal> {
        chk(self.status == CHARGE_PENDING, "only a pending charge is contested")?;
        self.p.check()?;
        Ok(Charge { status: CHARGE_CONTESTED, clock: born, ..*self })
    }
    /// `KpfCharge.decide`: the judge's leader, the DAA score the contest landed at, and the dispute's NO total.
    pub fn decided(&self, yes_leads: bool, landed: i64, no_total: i64) -> std::result::Result<Charge, Refusal> {
        chk(no_total >= 0, "a negative NO total")?;
        chk(self.status == CHARGE_CONTESTED, "only a contested charge is decided")?;
        let v = if landed >= self.clock + self.p.daa {
            CHARGE_LAPSED
        } else if yes_leads {
            CHARGE_UPHELD
        } else {
            CHARGE_REFUTED
        };
        Ok(Charge { status: v, clock: no_total, ..*self })
    }
    /// What a judge stake that contests this charge holds at the least: the stake charged in the struck family (334),
    /// nothing beyond the judge's own least in the others.
    pub fn contest_least(&self) -> i64 {
        if self.p.struck {
            self.at_stake
        } else {
            0
        }
    }
    /// What this refuted charge of the struck family takes of a stake `w` (332, 333).
    pub fn takes_struck(&self, w: i64) -> std::result::Result<Taken, Refusal> {
        chk(self.status == CHARGE_REFUTED, "only a refuted charge slashes")?;
        chk(w >= KAS, "nothing to slash")?;
        Ok(taken_of(w, self.at_stake, self.clock))
    }
    /// What this refuted charge takes of a stake `w` that has `others` (other holds) or not, and its author's share
    /// of that.
    pub fn takes(&self, w: i64, others: bool) -> std::result::Result<(i64, i64), Refusal> {
        chk(self.status == CHARGE_REFUTED, "only a refuted charge slashes")?;
        chk(w > 0, "nothing to slash")?;
        let s = take_of(w, self.clock, others)?;
        Ok((s, reward_of(s, self.at_stake, self.clock)?))
    }
    /// How a charge of this status, accepted at `born`, leaves its stake at a lock time of `lock`: `Some(true)` it is
    /// slashed, `Some(false)` the hold ends, `None` not yet.
    pub fn outcome(&self, born: i64, lock: i64) -> Option<bool> {
        match self.status {
            CHARGE_REFUTED => Some(true),
            CHARGE_UPHELD | CHARGE_LAPSED => Some(false),
            CHARGE_PENDING if lock >= born + self.p.daa => Some(false),
            _ => None,
        }
    }
    /// Where the bond goes when the hold ends: the charged key if the signed price was upheld, the burn script otherwise.
    pub fn bond_to_key(&self) -> bool {
        self.status == CHARGE_UPHELD
    }
}

// ---------------------------------------------------------------- the committee

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CommitteeParams {
    pub epoch: i64,
    pub exit: i64,
    pub min_member_stake: i64,
    pub quorum_bps: i64,
    /// How far a signed price may lie from the price it attests, in basis points of that price.
    pub spread_bps: i64,
    pub min_total: i64,
    pub epoch_tables: i64,
    pub epoch_table_value: i64,
    /// The judge of its charges and what a charge costs.
    pub charge: ChargeParams,
}

impl CommitteeParams {
    /// `KpfCommittee.checkParams`.
    pub fn check(&self) -> std::result::Result<(), Refusal> {
        chk(self.epoch >= EPOCH_MIN && self.epoch < CSV_LIMIT, "epochDaa out of range")?;
        chk(self.exit >= 0 && self.exit < CSV_LIMIT, "exitDaa out of range")?;
        chk(self.min_member_stake >= KAS && self.min_member_stake <= MEMBER_MAX, "minMemberStake out of range")?;
        chk(self.quorum_bps > BPS / 2 && self.quorum_bps <= BPS, "quorumBps must be above a half and at most all")?;
        chk(self.spread_bps >= 0 && self.spread_bps <= SPREAD_MAX, "spreadBps out of range")?;
        chk(self.min_total >= self.min_member_stake && self.min_total <= TOTAL_MAX, "minTotal out of range")?;
        chk(self.epoch_tables >= 1 && self.epoch_tables <= MAX_EPOCH_TABLES, "epoch tables out of range")?;
        chk(self.epoch_table_value >= EPOCH_TABLE_MIN && self.epoch_table_value <= EPOCH_TABLE_MAX, "epochTableValue out of range")?;
        chk(!self.days() || self.epoch <= crate::options::HOUR_DAA, "a committee that writes day tables has epochs of an hour at the most")?;
        chk(!self.struck() || self.exit >= STRUCK_EXIT_MIN, "a committee whose slash writes the record of a refuted price has an exit time of a day at the least")?;
        self.charge.check()
    }

    /// Whether the committee writes day tables (`KpfCommitteeDay`): its objects run that family's templates.
    pub fn days(&self) -> bool {
        self.charge.days
    }

    /// Whether the committee's slash that empties a member writes the committee's record of it (`KpfCommitteeStruck`).
    pub fn struck(&self) -> bool {
        self.charge.struck
    }

    /// Whether its rolls write day tables: its stakes stay chargeable as long as a day table lives, thirty days and two
    /// epochs after their last epoch (docs/DESIGN-OPTIONS.md 2.8, 5).
    pub fn writes_days(&self) -> bool {
        self.days() && self.exit >= crate::options::exit_daa(self.epoch)
    }

    /// The testnet defaults (docs/DESIGN-COMMITTEE.md 6): epochs of 5 minutes, unbonding of 2 hours, a quorum of 67 %, four
    /// epoch tables of 1 KAS (an output with a covenant id costs about 4 x 10^12 / value grams of storage mass, KIP-9: four
    /// epoch tables of 0.2 KAS are 800,000 grams, above the block limit of 500,000, and a roll that writes them is never mined).
    pub fn testnet() -> CommitteeParams {
        CommitteeParams { epoch: 3_000, exit: 72_000, min_member_stake: 10 * KAS, quorum_bps: 6_700, spread_bps: 10, min_total: 30 * KAS, epoch_tables: 4, epoch_table_value: KAS, charge: ChargeParams::testnet() }
    }

    fn fields(&self) -> Vec<F> {
        vec![F::I(self.epoch), F::I(self.exit), F::I(self.min_member_stake), F::I(self.quorum_bps), F::I(self.spread_bps), F::I(self.min_total), F::I(self.epoch_tables), F::I(self.epoch_table_value)]
    }

    /// The signed weight a price needs of `total`: `ceil(total x quorumBps / 10^4)`.
    pub fn quorum_of(&self, total: i64) -> i64 {
        quorum_of(total, self.quorum_bps)
    }
}

pub fn quorum_of(total: i64, quorum_bps: i64) -> i64 {
    ((total as i128 * quorum_bps as i128 + BPS as i128 - 1) / BPS as i128) as i64
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Committee {
    pub p: CommitteeParams,
    pub from: i64,
    pub members: Table,
    /// The charges each member's stake is held for.
    pub holds: Holds,
    /// The blake2b of the table the last roll wrote, zero before the first roll (review IR13, IR13-5): where the table is
    /// no longer it, a roll writes tables of its new epoch alone, so no stake that came after the last roll prices the
    /// epoch before.
    pub last: [u8; 32],
}

/// The stake of a member on its way out (`KpfExit`; `KpfExitStruck` of the struck family).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Exit {
    pub key: [u8; 32],
    pub amount: i64,
    pub release: i64,
    /// The struck family's: the last time a table lists the member (decision 336). Zero in the others.
    pub until: i64,
    /// The charges this stake is held for (zero: none); the struck family's: its terms ([`Exit::terms`]).
    pub hold: [u8; 32],
    /// The committee's judge block and charge parameters.
    pub charge: ChargeParams,
}

impl Exit {
    /// A stake on its way out that is held for nothing, under the committee parameters `p`.
    pub fn of(key: [u8; 32], amount: i64, release: i64, p: &CommitteeParams) -> Exit {
        Exit { key, amount, release, until: 0, hold: NO_HOLD, charge: p.charge }
    }
    fn fields(&self) -> Vec<F> {
        let mut f = vec![F::B(self.key), F::I(self.amount), F::I(self.release)];
        if self.charge.struck {
            f.push(F::I(self.until));
        }
        f.push(F::B(self.hold));
        f
    }
    /// The struck family's: the stake's terms.
    pub fn terms(&self) -> StakeTerms {
        StakeTerms::of(&self.hold)
    }
    /// Whether a charge is open on it: it is not withdrawn until each is settled.
    pub fn held(&self) -> bool {
        if self.charge.struck {
            self.terms().open > 0
        } else {
            self.hold != NO_HOLD
        }
    }
    /// What a charge of a price of the time `t0` records of the stake (`atStake`), or why the exit takes none: in the
    /// struck family the time is one its signature counted at (335) and the stake what it joined with, or what is left
    /// (334).
    pub fn charged_at(&self, t0: i64) -> std::result::Result<i64, Refusal> {
        if !self.charge.struck {
            return Ok(self.amount);
        }
        let t = self.terms();
        chk(t0 >= t.first, "the time is before the stake's first: its signature counted at none before")?;
        chk(t0 <= self.until, "the time is after the last table that lists the stake")?;
        Ok(t.base.min(self.amount))
    }
    pub fn state_bytes(&self) -> Vec<u8> {
        let mut b = encode(&self.fields());
        b.extend_from_slice(&self.charge.state_bytes());
        b
    }
    /// Constructor arguments: the build constants (the charge's template), then the state.
    pub fn ctor(&self, k: &RConsts) -> Vec<ArtifactValue> {
        let mut a = k.charge_args();
        a.extend(to_args(&self.fields()));
        a.extend(self.charge.args());
        a
    }
    /// Constructor arguments of `KpfExitStruck`: the record's script and the seal's, each before and after its state,
    /// after the charge's constants.
    pub fn ctor_struck(&self, k: &RConsts, struck: (&[u8], &[u8]), seal: (&[u8], &[u8])) -> Vec<ArtifactValue> {
        let mut a = self.ctor(k);
        a.splice(3..3, [struck.0, struck.1, seal.0, seal.1].map(|b| ArtifactValue::Bytes(b.to_vec())));
        a
    }
    pub fn decode_state(b: &[u8]) -> Result<Exit> {
        let mut c = Cursor { b, at: 0 };
        let e = Exit { key: c.b32()?, amount: c.int()?, release: c.int()?, until: 0, hold: c.b32()?, charge: ChargeParams::read(&mut c)? };
        c.done()?;
        Ok(e)
    }
    /// The state of a `KpfExitStruck`.
    pub fn decode_struck_state(b: &[u8]) -> Result<Exit> {
        let mut c = Cursor { b, at: 0 };
        let e = Exit { key: c.b32()?, amount: c.int()?, release: c.int()?, until: c.int()?, hold: c.b32()?, charge: Family::Struck.of(ChargeParams::read(&mut c)?) };
        c.done()?;
        Ok(e)
    }
    /// `KpfExit.charge`: this stake held for the charge `cid` too; of the struck family, one charge more open on it.
    pub fn charged(&self, cid: &[u8; 32]) -> std::result::Result<Exit, Refusal> {
        chk(self.amount > 0, "nothing to charge")?;
        self.charge.check()?;
        if self.charge.struck {
            return Ok(Exit { hold: self.terms().with_open(self.terms().open + 1)?.bytes(), ..*self });
        }
        Ok(Exit { hold: hold_add(&self.hold, cid), ..*self })
    }
    /// `KpfExitStruck.slash`: what the refuted charge `ch`, shown by its seal, takes, and the exit after it, which keeps
    /// 1 KAS at the least and goes on.
    pub fn slash_struck(&self, ch: &Charge) -> std::result::Result<(Exit, Taken), Refusal> {
        chk(self.charge.struck, "an exit of another family")?;
        let t = ch.takes_struck(self.amount)?;
        Ok((Exit { amount: self.amount - t.taken, hold: self.terms().with_open(self.terms().open - 1)?.bytes(), ..*self }, t))
    }
    /// `KpfExitStruck.clear`: a charge of it settled that was not refuted.
    pub fn clear_struck(&self) -> std::result::Result<Exit, Refusal> {
        chk(self.charge.struck, "an exit of another family")?;
        Ok(Exit { hold: self.terms().with_open(self.terms().open - 1)?.bytes(), ..*self })
    }
    /// `KpfExit.slash`: the refuted charge `ch` (of id `cid`) is among the holds. What is left of the exit (`None`:
    /// nothing), what leaves it, and the author's share of that.
    pub fn slash(&self, ch: &Charge, cid: &[u8; 32], a: &[u8; 32], later: &Later) -> std::result::Result<(Option<Exit>, i64, i64), Refusal> {
        chk(!self.charge.struck, "a charge of the struck family is settled by its seal")?;
        let rest = hold_without(&self.hold, cid, a, later)?;
        let (s, reward) = ch.takes(self.amount, rest != NO_HOLD)?;
        Ok(((s < self.amount).then_some(Exit { amount: self.amount - s, hold: rest, ..*self }), s, reward))
    }
    /// What `KpfExit.forfeit` leaves of a held unbonding stake (`None`: it has no hold and nothing is left).
    /// Of the struck family 1 KAS at the least stays in every case (338).
    pub fn forfeit_rest(&self) -> std::result::Result<Option<Exit>, Refusal> {
        if self.charge.struck {
            chk(self.amount > KAS, "1 KAS of it is left, which stays until its release")?;
            return Ok(Some(Exit { amount: forfeit_struck(self.amount, self.terms().open).0, ..*self }));
        }
        if self.hold == NO_HOLD {
            return Ok(None);
        }
        Ok(Some(Exit { amount: kept_of(self.amount)?, ..*self }))
    }
    /// `KpfExit.clear`: the hold for the charge `cid` ends.
    pub fn clear(&self, cid: &[u8; 32], a: &[u8; 32], later: &Later) -> std::result::Result<Exit, Refusal> {
        chk(!self.charge.struck, "a charge of the struck family is settled by its seal")?;
        Ok(Exit { hold: hold_without(&self.hold, cid, a, later)?, ..*self })
    }
    /// `KpfExit.forfeit`: what must be burned of this stake once its key is shown to have signed two prices for one
    /// signed price (0: no burn output is required). An unbonding stake without a hold is gone (a tenth to the sender); a held one keeps
    /// a tenth under its holds ([`Exit::forfeit_rest`]) and the sender gets nothing.
    pub fn forfeit(&self) -> std::result::Result<i64, Refusal> {
        chk(self.amount > 0, "nothing to forfeit")?;
        if self.charge.struck {
            self.forfeit_rest()?;
            return Ok(forfeit_struck(self.amount, self.terms().open).1);
        }
        Ok(match self.forfeit_rest()? {
            Some(x) => self.amount - x.amount,
            None => burn_of(self.amount),
        })
    }
    /// `KpfExit.withdraw` at a lock time of `lock`.
    pub fn withdraw(&self, lock: i64) -> std::result::Result<i64, Refusal> {
        chk(self.release >= 0 && self.release < LOCK_TIME_THRESHOLD, "release out of range")?;
        chk(lock >= self.release, "not released yet")?;
        chk(self.amount > 0, "nothing to withdraw")?;
        chk(!self.held(), "the stake is held for a charge")?;
        Ok(self.amount)
    }
}

impl Committee {
    /// The committee a lineage must begin as: every member empty.
    pub fn empty(p: CommitteeParams, from: i64) -> Committee {
        Committee { p, from, members: EMPTY_TABLE, holds: NO_HOLDS, last: [0; 32] }
    }

    pub fn state_bytes(&self) -> Vec<u8> {
        let mut f = self.p.fields();
        f.push(F::I(self.from));
        let mut b = encode(&f);
        b.extend_from_slice(&table_push(&self.members));
        b.extend_from_slice(&[0x4d, 0xe0, 0x01]);
        b.extend_from_slice(&self.holds.concat());
        b.extend_from_slice(&self.p.charge.state_bytes());
        b.extend_from_slice(&encode(&[F::B(self.last)]));
        b
    }

    /// Constructor arguments: the build constants (the epoch table's, the exit's and the charge's templates), then the
    /// state.
    pub fn ctor(&self, k: &RConsts) -> Vec<ArtifactValue> {
        self.ctor_of(k, None)
    }

    /// Constructor arguments of `KpfCommitteeDay`: the day table's template after the epoch table's.
    pub fn ctor_day(&self, k: &RConsts, day_table_tpl: [u8; 32]) -> Vec<ArtifactValue> {
        self.ctor_of(k, Some(day_table_tpl))
    }

    /// Constructor arguments of `KpfCommitteeStruck`: those of `KpfCommitteeDay`, the record's script and the seal's, each
    /// before and after its state, after the charge's constants.
    pub fn ctor_struck(&self, k: &RConsts, day_table_tpl: [u8; 32], struck: (&[u8], &[u8]), seal: (&[u8], &[u8])) -> Vec<ArtifactValue> {
        let mut a = self.ctor_of(k, Some(day_table_tpl));
        a.splice(6..6, [struck.0, struck.1, seal.0, seal.1].map(|b| ArtifactValue::Bytes(b.to_vec())));
        a
    }

    /// The struck family's: the terms of member `i`'s stake.
    pub fn terms(&self, i: usize) -> StakeTerms {
        StakeTerms::of(&self.holds[i])
    }

    /// Whether a charge is open on member `i`'s stake.
    pub fn held(&self, i: usize) -> bool {
        if self.p.struck() {
            self.terms(i).open > 0
        } else {
            self.holds[i] != NO_HOLD
        }
    }

    /// The last time the signature of a member counts at: the end of the tables of the last roll.
    pub fn until(&self) -> i64 {
        self.from + self.p.epoch - 1
    }

    /// The first time the signature of a stake that joins now counts at (decision 335).
    pub fn first_of_join(&self) -> i64 {
        if self.last == [0; 32] {
            self.from
        } else {
            self.from + self.p.epoch
        }
    }

    /// What a charge of member `i` for a price of the time `t0` records of its stake (`atStake`), or why the committee
    /// takes none: in the struck family the time is one its signature counts at (335) and the stake what it joined with
    /// (334).
    pub fn charged_at(&self, i: usize, t0: i64) -> std::result::Result<i64, Refusal> {
        chk(i < MEMBERS, "no such member")?;
        if !self.p.struck() {
            return Ok(self.members[i].weight);
        }
        let t = self.terms(i);
        chk(t0 >= t.first, "the time is before the member's first: its signature counted at none before")?;
        chk(t0 <= self.until(), "the time is after the tables of the last roll: no signature counts there yet")?;
        Ok(t.base)
    }

    fn ctor_of(&self, k: &RConsts, day_table_tpl: Option<[u8; 32]>) -> Vec<ArtifactValue> {
        let mut f = self.p.fields();
        f.push(F::I(self.from));
        let mut a = vec![ArtifactValue::Bytes(k.epoch_table_tpl.to_vec())];
        a.extend(day_table_tpl.map(|d| ArtifactValue::Bytes(d.to_vec())));
        a.push(ArtifactValue::Bytes(k.exit_tpl.to_vec()));
        a.extend(k.charge_args());
        a.extend(to_args(&f));
        a.push(ArtifactValue::Bytes(table_bytes(&self.members)));
        a.push(ArtifactValue::Bytes(self.holds.concat()));
        a.extend(self.p.charge.args());
        a.push(ArtifactValue::Bytes(self.last.to_vec()));
        a
    }

    pub fn decode_state(b: &[u8]) -> Result<Committee> {
        let mut c = Cursor { b, at: 0 };
        let (epoch, exit, min_member_stake, quorum_bps, spread_bps, min_total, epoch_tables, epoch_table_value) = (c.int()?, c.int()?, c.int()?, c.int()?, c.int()?, c.int()?, c.int()?, c.int()?);
        let from = c.int()?;
        let members = read_table(&mut c)?;
        let hs = c.b.get(c.at..c.at + 483).ok_or_else(|| Error::Decode("state ends inside the holds".into()))?;
        if hs[..3] != [0x4d, 0xe0, 0x01] {
            return Err(Error::Decode(format!("byte {}: expected the 480-byte push of the holds", c.at)));
        }
        let mut holds = NO_HOLDS;
        for (i, h) in holds.iter_mut().enumerate() {
            h.copy_from_slice(&hs[3 + 32 * i..35 + 32 * i]);
        }
        c.at += 483;
        let charge = ChargeParams::read(&mut c)?;
        let last = c.b32()?;
        c.done()?;
        Ok(Committee { p: CommitteeParams { epoch, exit, min_member_stake, quorum_bps, spread_bps, min_total, epoch_tables, epoch_table_value, charge }, from, members, holds, last })
    }

    pub fn total(&self) -> i64 {
        total_of(&self.members)
    }

    /// Does a committee UTXO of `value` back every weight of this table (what every entry checks of the table it writes,
    /// review C2)? A committee that did not begin empty may not.
    pub fn backed(&self, value: i64) -> bool {
        self.members.iter().all(|s| s.weight >= 0 && s.weight <= MEMBER_MAX) && self.total() <= value
    }

    /// When a stake leaving in the current epoch is released: the end of the epoch plus the unbonding time.
    pub fn release(&self) -> i64 {
        self.from + self.p.epoch + self.p.exit
    }

    fn exit_of(&self, i: usize) -> std::result::Result<Exit, Refusal> {
        let rel = self.release();
        chk(rel >= 0 && rel < LOCK_TIME_THRESHOLD, "release out of range")?;
        Ok(Exit { key: self.members[i].key, amount: self.members[i].weight, release: rel, until: if self.p.struck() { self.until() } else { 0 }, hold: self.holds[i], charge: self.p.charge })
    }

    /// The least a newcomer must bid for member i: `minMemberStake` for an empty member, a twentieth more than the holder's
    /// weight for a taken one. `None`: the member cannot be taken (another member is empty or lighter).
    pub fn least_bid(&self, i: usize) -> Option<i64> {
        let w = self.members[i].weight;
        if w == 0 {
            return Some(self.p.min_member_stake);
        }
        if self.members.iter().any(|s| s.weight < w) {
            return None;
        }
        Some((w + w / 20).max(self.p.min_member_stake))
    }

    /// `KpfCommittee.join`: the committee after it, the exit of an outbid holder, and the change of the committee's value.
    pub fn join(&self, i: usize, key: [u8; 32], amount: i64) -> std::result::Result<(Committee, Option<Exit>, i64), Refusal> {
        chk(!self.p.struck(), "a join of the struck family names the landing of the committee's output it spends")?;
        self.join_at(i, key, amount, 0)
    }

    /// The same, spending a committee's output accepted at the DAA score `landed`: what tells the new stake from every
    /// other in the struck family (decision 331).
    pub fn join_at(&self, i: usize, key: [u8; 32], amount: i64, landed: i64) -> std::result::Result<(Committee, Option<Exit>, i64), Refusal> {
        chk(i < MEMBERS, "no such member")?;
        chk(amount >= self.p.min_member_stake, "below minMemberStake")?;
        chk(amount <= MEMBER_MAX, "above the member limit")?;
        let w = self.members[i].weight;
        chk(w >= 0, "negative weight")?;
        let mut exit = None;
        let mut delta = amount;
        if w > 0 {
            chk(self.members.iter().all(|s| s.weight >= w), "another member is empty or lighter")?;
            chk(amount >= w + w / 20, "the bid is not a twentieth above the holder's stake")?;
            exit = Some(self.exit_of(i)?);
            delta -= w;
        }
        let mut r = *self;
        r.members[i] = Member { key, weight: amount };
        r.holds[i] = if self.p.struck() { StakeTerms { first: self.first_of_join(), born: landed, base: amount, open: 0 }.bytes() } else { NO_HOLD };
        Ok((r, exit, delta))
    }

    /// `KpfCommittee.topUp`.
    pub fn top_up(&self, i: usize, amount: i64) -> std::result::Result<Committee, Refusal> {
        chk(i < MEMBERS, "no such member")?;
        chk(amount >= KAS, "a top-up is at least 1 KAS")?;
        let w = self.members[i].weight;
        chk(w > 0, "the member is empty")?;
        chk(amount <= MEMBER_MAX - w, "above the member limit")?;
        chk(!self.p.struck() || w + amount <= 2 * self.terms(i).base, "above twice what the member joined with (a second place, or a new join, adds more)")?;
        let mut r = *self;
        r.members[i].weight = w + amount;
        Ok(r)
    }

    /// `KpfCommittee.leave` (the member's key signs).
    pub fn leave(&self, i: usize) -> std::result::Result<(Committee, Exit), Refusal> {
        chk(i < MEMBERS, "no such member")?;
        chk(self.members[i].weight > 0, "the member is empty")?;
        let exit = self.exit_of(i)?;
        let mut r = *self;
        r.members[i] = Member::EMPTY;
        r.holds[i] = NO_HOLD;
        Ok((r, exit))
    }

    /// `KpfCommittee.forfeit`: member i signed two prices for one time. The committee with the member empty, the stake that
    /// leaves it, and what of it must be burned (0: no burn output is required).
    pub fn forfeit(&self, i: usize) -> std::result::Result<(Committee, i64, i64), Refusal> {
        chk(i < MEMBERS, "no such member")?;
        let w = self.members[i].weight;
        chk(w > 0, "the member is empty")?;
        let mut r = *self;
        if self.p.struck() {
            r.members[i] = Member::EMPTY;
            r.holds[i] = NO_HOLD;
            return Ok((r, w, forfeit_struck(w, self.terms(i).open).1));
        }
        if self.holds[i] != NO_HOLD {
            // Review C5 (C5-F2): a held member keeps a tenth under its holds; all that leaves is burned.
            let rem = kept_of(w)?;
            r.members[i].weight = rem;
            return Ok((r, w - rem, w - rem));
        }
        r.members[i] = Member::EMPTY;
        Ok((r, w, burn_of(w)))
    }

    /// The struck family's: the exit a forfeit of member `i` leaves (338).
    pub fn forfeit_exit(&self, i: usize) -> std::result::Result<Exit, Refusal> {
        chk(self.p.struck(), "a committee of another family")?;
        let x = self.exit_of(i)?;
        Ok(Exit { amount: forfeit_struck(x.amount, x.terms().open).0, ..x })
    }

    /// `KpfCommitteeStruck.slash`: the refuted charge `ch` of member `i`, shown by its seal. The membership ends: the
    /// committee without it, the exit of what is left with its other charges, and what was taken (332, 333).
    pub fn slash_struck(&self, i: usize, ch: &Charge) -> std::result::Result<(Committee, Exit, Taken), Refusal> {
        chk(i < MEMBERS, "no such member")?;
        chk(self.p.struck(), "a committee of another family")?;
        let x = self.exit_of(i)?;
        let t = ch.takes_struck(x.amount)?;
        let mut r = *self;
        r.members[i] = Member::EMPTY;
        r.holds[i] = NO_HOLD;
        Ok((r, Exit { amount: x.amount - t.taken, hold: x.terms().with_open(x.terms().open - 1)?.bytes(), ..x }, t))
    }

    /// `KpfCommitteeStruck.clear`: a charge of member `i` settled that was not refuted.
    pub fn clear_struck(&self, i: usize) -> std::result::Result<Committee, Refusal> {
        chk(i < MEMBERS, "no such member")?;
        chk(self.p.struck(), "a committee of another family")?;
        let mut r = *self;
        r.holds[i] = self.terms(i).with_open(self.terms(i).open - 1)?.bytes();
        Ok(r)
    }

    /// `KpfCommittee.charge`: member i's stake held for the charge `cid` too; of the struck family, one charge more open.
    pub fn charged(&self, i: usize, cid: &[u8; 32]) -> std::result::Result<Committee, Refusal> {
        self.p.charge.check()?;
        chk(i < MEMBERS, "no such member")?;
        chk(self.members[i].weight > 0, "the member is empty")?;
        let mut r = *self;
        r.holds[i] = if self.p.struck() { self.terms(i).with_open(self.terms(i).open + 1)?.bytes() } else { hold_add(&self.holds[i], cid) };
        Ok(r)
    }

    /// `KpfCommittee.slash`: the refuted charge `ch` (of id `cid`) is among member i's holds. The committee after it, the
    /// stake that leaves the member, and the author's share of that (the rest is burned). A member that keeps stake keeps
    /// its other holds.
    pub fn slash(&self, i: usize, ch: &Charge, cid: &[u8; 32], a: &[u8; 32], later: &Later) -> std::result::Result<(Committee, i64, i64), Refusal> {
        chk(i < MEMBERS, "no such member")?;
        chk(!self.p.struck(), "a charge of the struck family is settled by its seal")?;
        let rest = hold_without(&self.holds[i], cid, a, later)?;
        let w = self.members[i].weight;
        chk(w > 0, "the member is empty")?;
        let (s, reward) = ch.takes(w, rest != NO_HOLD)?;
        let mut r = *self;
        if s == w {
            r.members[i] = Member::EMPTY;
            r.holds[i] = NO_HOLD;
        } else {
            r.members[i].weight = w - s;
            r.holds[i] = rest;
        }
        Ok((r, s, reward))
    }

    /// `KpfCommittee.clear`: the hold of member i for the charge `cid` ends.
    pub fn clear(&self, i: usize, cid: &[u8; 32], a: &[u8; 32], later: &Later) -> std::result::Result<Committee, Refusal> {
        chk(i < MEMBERS, "no such member")?;
        chk(!self.p.struck(), "a charge of the struck family is settled by its seal")?;
        let mut r = *self;
        r.holds[i] = hold_without(&self.holds[i], cid, a, later)?;
        Ok(r)
    }

    /// Whether the table changed since the last roll: it is not the one the last roll wrote (`last`), and a roll was made
    /// (review IR13, IR13-5).
    pub fn changed(&self) -> bool {
        self.last != [0; 32] && self.last != table_hash(&self.members)
    }

    /// The least `m` a roll at a present of `now` can take the epoch to, so that the new epoch holds `now`; `None`
    /// while the current epoch has not ended.
    pub fn roll_steps(&self, now: i64) -> Option<i64> {
        let m = (now - self.from) / self.p.epoch;
        (m >= 1).then_some(m)
    }

    /// `KpfCommittee.roll` at a lock time of `lock`, from a committee UTXO of `value`: the committee and the epoch table it writes
    /// `epoch tables` copies of, whose window is the new epoch and the one before it, or the new epoch alone where the table
    /// changed since the last roll (review IR13, IR13-5). The table names no payee here (`pay` zero): the roll's builder
    /// writes the key its roller names (IR13-6).
    pub fn roll(&self, m: i64, lock: i64, value: i64) -> std::result::Result<(Committee, EpochTable), Refusal> {
        self.p.check()?;
        chk(m >= 1 && m <= ROLL_MAX, "m out of range")?;
        let nf = self.from + m * self.p.epoch;
        chk(nf >= 0 && nf + self.p.epoch < LOCK_TIME_THRESHOLD, "epoch out of range")?;
        chk(lock >= nf, "the new epoch has not begun")?;
        chk(self.members.iter().all(|s| s.weight >= 0 && s.weight <= MEMBER_MAX), "a weight out of range")?;
        let total = self.total();
        chk(total >= self.p.min_total, "the total stake is below minTotal")?;
        chk(total <= value, "the committee's value does not back its members")?;
        let mut r = *self;
        r.from = nf;
        r.last = table_hash(&self.members);
        // (The window reaches one epoch back, [nf - E, nf + E): a roll that jumps past a time's epoch still serves it.
        // docs/RESEARCH-COMMITTEE-ONCHAIN.md, "As built, P_PRICE and the roll one epoch back". Not where the table
        // changed since the last roll: then [nf, nf + E), "As built, the corrections of review IR13".)
        let back = if self.changed() { 0 } else { self.p.epoch };
        Ok((r, EpochTable { members: self.members, total, from: nf - back, until: nf + self.p.epoch, quorum_bps: self.p.quorum_bps, spread_bps: self.p.spread_bps, pay: NO_PAY }))
    }

    /// The days a roll by `m` epochs writes day tables of (`KpfCommitteeDay.roll`, docs/DESIGN-OPTIONS.md 2.8, 2): every
    /// multiple of an hour in the days' window, which is the new epoch, and the epoch before it where the window reaches
    /// back and the roll jumped past it or is the first (so that each hour has one day table where every epoch is
    /// rolled). None for a committee that writes no day tables, or whose exit is shorter than a day table's life and two
    /// epochs.
    pub fn roll_days(&self, m: i64) -> Vec<i64> {
        if !self.p.writes_days() {
            return vec![];
        }
        let (e, h) = (self.p.epoch, crate::options::HOUR_DAA);
        let nf = self.from + m * e;
        let back = !self.changed();
        let from = if back && (m >= 2 || self.last == [0; 32]) { nf - e } else { nf }.max(0);
        let d0 = (from + h - 1) / h * h;
        (0..MAX_DAY_TABLES).map(|k| d0 + k * h).filter(|d| *d < nf + e).collect()
    }

    /// The day tables a roll by `m` epochs writes (`pay` zero: the roll's builder writes its roller's key).
    pub fn day_tables(&self, m: i64) -> Vec<DayTable> {
        let total = self.total();
        self.roll_days(m).into_iter().map(|day| DayTable { members: self.members, total, day, pay: NO_PAY, quorum_bps: self.p.quorum_bps, spread_bps: self.p.spread_bps }).collect()
    }
}

/// The most day tables a roll writes: an epoch is an hour at the most, so its days' window holds two hours.
pub const MAX_DAY_TABLES: i64 = 2;

/// What a day note holds at the least (`KpfDayTable.NOTE_VALUE`, `KpfDayNote.NOTE_VALUE`): kept for good.
pub const DAY_NOTE_VALUE: i64 = KAS;

/// A committee's member table for one time, its day (`KpfDayTable`, docs/DESIGN-OPTIONS.md 2.8, 2): written by a roll of
/// `KpfCommitteeDay`, serving that time alone, retired by anyone thirty days after it. Its attest writes a day note.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DayTable {
    pub members: Table,
    pub total: i64,
    pub day: i64,
    /// The key its roll named, whom its retire pays.
    pub pay: [u8; 32],
    pub quorum_bps: i64,
    pub spread_bps: i64,
}

impl DayTable {
    fn fields(&self) -> [F; 5] {
        [F::I(self.total), F::I(self.day), F::B(self.pay), F::I(self.quorum_bps), F::I(self.spread_bps)]
    }
    pub fn state_bytes(&self) -> Vec<u8> {
        let mut b = table_push(&self.members);
        b.extend_from_slice(&encode(&self.fields()));
        b
    }
    /// Constructor arguments: the day note's script before and after its state's hash, then the state.
    pub fn ctor(&self, note_pre: &[u8], note_suf: &[u8]) -> Vec<ArtifactValue> {
        let mut a = vec![ArtifactValue::Bytes(note_pre.to_vec()), ArtifactValue::Bytes(note_suf.to_vec()), ArtifactValue::Bytes(table_bytes(&self.members))];
        a.extend(to_args(&self.fields()));
        a
    }
    pub fn decode_state(b: &[u8]) -> Result<DayTable> {
        let mut c = Cursor { b, at: 0 };
        let members = read_table(&mut c)?;
        let (total, day, pay) = (c.int()?, c.int()?, c.b32()?);
        let t = DayTable { members, total, day, pay, quorum_bps: c.int()?, spread_bps: c.int()? };
        c.done()?;
        Ok(t)
    }
    /// The table as an epoch table that serves its day alone: what `Attestation` reads.
    pub fn as_epoch_table(&self) -> EpochTable {
        EpochTable { members: self.members, total: self.total, from: self.day, until: self.day + 1, quorum_bps: self.quorum_bps, spread_bps: self.spread_bps, pay: self.pay }
    }
    /// From when anyone may retire it: thirty days after its day.
    pub fn retire_from(&self) -> i64 {
        self.day + crate::options::DAY_TABLE_LIFE
    }
    /// `KpfDayTable.attest` at a lock time of `lock`: the note it writes, or why the table refuses.
    pub fn attest(&self, a: &Attestation, committee_id: &[u8; 32], lock: i64) -> std::result::Result<DayNote, Refusal> {
        chk(a.t0 == self.day, "a day table attests its own day alone")?;
        a.check(&self.as_epoch_table(), committee_id, lock)?;
        let (lo, hi) = a.band().ok_or("the attestation includes no member")?;
        Ok(DayNote { committee: *committee_id, market: a.market, day: self.day, price: a.p, spread: self.spread_bps, lo, hi })
    }
}

/// The committee's price of a market at a day (`KpfDayNote`, docs/DESIGN-OPTIONS.md 2.8, 3): an output under the
/// committee's id that a day table writes and nothing takes back. Its script carries the hash of these fields alone; the
/// fields are read from the attest that wrote it, or from the note's file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DayNote {
    pub committee: [u8; 32],
    pub market: [u8; 32],
    pub day: i64,
    pub price: i64,
    pub spread: i64,
    pub lo: i64,
    pub hi: i64,
}

impl DayNote {
    /// `blake2b(push8(39) + push(committee) + push(market) + push8(D) + push8(p) + push8(spread) + push8(lo) + push8(hi))`.
    pub fn state_hash(&self) -> [u8; 32] {
        let i9 = |v: i64| [&[0x08][..], &sm8(v)].concat();
        let p33 = |h: &[u8; 32]| [&[0x20][..], &h[..]].concat();
        blake2b(&[i9(crate::options::DAY_NOTE_TAG), p33(&self.committee), p33(&self.market), i9(self.day), i9(self.price), i9(self.spread), i9(self.lo), i9(self.hi)].concat())
    }
    /// The note's state as its script holds it: one push of the hash.
    pub fn state_bytes(&self) -> Vec<u8> {
        [&[0x20][..], &self.state_hash()[..]].concat()
    }
}

// ---------------------------------------------------------------- epoch tables, signed prices, attestations

/// One epoch's copy of the table (`KpfEpochTable`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EpochTable {
    pub members: Table,
    pub total: i64,
    pub from: i64,
    pub until: i64,
    pub quorum_bps: i64,
    pub spread_bps: i64,
    /// The key the roll that wrote it named, whom its retire pays (review IR13, IR13-6). In the state after `until`, so that
    /// the spread stays its last value (the scripts that read a table read it from the end).
    pub pay: [u8; 32],
}

/// The payee of an epoch table built by hand (a test's, a sample's): a table a roll writes names its roller.
pub const NO_PAY: [u8; 32] = [0; 32];

impl EpochTable {
    fn fields(&self) -> [F; 6] {
        [F::I(self.total), F::I(self.from), F::I(self.until), F::B(self.pay), F::I(self.quorum_bps), F::I(self.spread_bps)]
    }
    pub fn state_bytes(&self) -> Vec<u8> {
        let mut b = table_push(&self.members);
        b.extend_from_slice(&encode(&self.fields()));
        b
    }
    pub fn ctor(&self) -> Vec<ArtifactValue> {
        let mut a = vec![ArtifactValue::Bytes(table_bytes(&self.members))];
        a.extend(to_args(&self.fields()));
        a
    }
    pub fn decode_state(b: &[u8]) -> Result<EpochTable> {
        let mut c = Cursor { b, at: 0 };
        let members = read_table(&mut c)?;
        let (total, from, until, pay) = (c.int()?, c.int()?, c.int()?, c.b32()?);
        let t = EpochTable { members, total, from, until, pay, quorum_bps: c.int()?, spread_bps: c.int()? };
        c.done()?;
        Ok(t)
    }
    /// Does the epoch table serve signed prices at `t0`?
    pub fn covers(&self, t0: i64) -> bool {
        t0 >= self.from && t0 < self.until
    }
    /// The signed weight a price needs.
    pub fn quorum(&self) -> i64 {
        quorum_of(self.total, self.quorum_bps)
    }
    /// Does a signed price lie within the spread of `p` (`|price - p| x 10^4 <= p x spreadBps`)?
    pub fn near(&self, price: i64, p: i64) -> bool {
        (price as i128 - p as i128).abs() * BPS as i128 <= p as i128 * self.spread_bps as i128
    }
    /// From when anyone may retire the epoch table.
    pub fn retire_from(&self) -> i64 {
        self.until + (self.until - self.from)
    }
}

/// What of a slashed stake `w` must be burned: all but a tenth, nothing when that is below the dust.
pub fn burn_of(w: i64) -> i64 {
    let b = w - w / REWARD_DIV;
    if b >= BURN_DUST {
        b
    } else {
        0
    }
}

/// Two signed prices that are proof against their member: one key, one time, two different prices, both signatures valid.
pub fn equivocation(a: &SignedPrice, b: &SignedPrice, committee_id: &[u8; 32], market: &[u8; 32]) -> bool {
    a.key == b.key && a.t0 == b.t0 && a.price != b.price && price_verifies(a, committee_id, market) && price_verifies(b, committee_id, market)
}

/// What a member signs as a signed price: `blake2b("kpf-tick-1" || committee id || market id || t0 || price)`.
pub fn price_digest(committee_id: &[u8; 32], market: &[u8; 32], t0: i64, price: i64) -> [u8; 32] {
    let mut m = PRICE_TAG.to_vec();
    m.extend_from_slice(committee_id);
    m.extend_from_slice(market);
    m.extend_from_slice(&sm8(t0));
    m.extend_from_slice(&sm8(price));
    blake2b(&m)
}

/// One member's signed price: a price at a time and the key's signature.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SignedPrice {
    pub key: [u8; 32],
    pub t0: i64,
    pub price: i64,
    pub sig: [u8; 64],
}

/// Signs a signed price (deterministic Schnorr, no auxiliary randomness; a data signature has no sighash byte).
pub fn sign_price(kp: &Keypair, committee_id: &[u8; 32], market: &[u8; 32], t0: i64, price: i64) -> SignedPrice {
    let d = price_digest(committee_id, market, t0, price);
    let sig = Secp256k1::new().sign_schnorr_no_aux_rand(&Message::from_digest(d), kp);
    SignedPrice { key: kp.x_only_public_key().0.serialize(), t0, price, sig: *sig.as_ref() }
}

/// Is the signature the key's for this signed price?
pub fn price_verifies(t: &SignedPrice, committee_id: &[u8; 32], market: &[u8; 32]) -> bool {
    let Ok(key) = XOnlyPublicKey::from_slice(&t.key) else { return false };
    let Ok(sig) = secp256k1::schnorr::Signature::from_slice(&t.sig) else { return false };
    Secp256k1::new().verify_schnorr(&sig, &Message::from_digest(price_digest(committee_id, market, t.t0, t.price)), &key).is_ok()
}

/// The arguments of `KpfEpochTable.attest`: a price for a grid time and the signed prices that make it a median.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Attestation {
    pub market: [u8; 32],
    pub t0: i64,
    pub p: i64,
    pub bits: i64,
    pub prices: [i64; MEMBERS],
    pub sigs: [[u8; 64]; MEMBERS],
}

impl Attestation {
    /// The attestation of a price at `t0` from signed prices. `p` is a price near which the most weight signed (the middle one
    /// of the candidates: each signed price and the two ends of the band it allows), and every member of the epoch table with a
    /// valid signed price for `t0` within the spread of `p` is included (the first one given per member). Refused when the epoch table does not cover `t0` or no price has a quorum of
    /// the weight within the spread of it.
    pub fn collect(epoch_table: &EpochTable, committee_id: &[u8; 32], market: &[u8; 32], t0: i64, signed_prices: &[SignedPrice]) -> std::result::Result<Attestation, Refusal> {
        chk(epoch_table.covers(t0), "the epoch table does not cover this grid time")?;
        let mut signed: Vec<(usize, &SignedPrice)> = vec![];
        for (i, member) in epoch_table.members.iter().enumerate() {
            if !member.taken() {
                continue;
            }
            if let Some(t) = signed_prices.iter().find(|t| t.key == member.key && t.t0 == t0 && t.price >= 0 && t.price <= PRICE_LIMIT && price_verifies(t, committee_id, market)) {
                signed.push((i, t));
            }
        }
        let weight_near = |p: i64| -> i64 { signed.iter().filter(|(_, t)| epoch_table.near(t.price, p)).map(|(i, _)| epoch_table.members[*i].weight).sum() };
        // A price x is within the spread of p for p in [x B / (B + s), x B / (B - s)]: the weight near p changes only
        // at those ends, so they and the signed prices are every candidate worth trying (review C2, C2-F6: with the
        // signed prices alone, members at 10.00 and 10.08 were attested by the epoch table at 10.04 and by this function not
        // at all).
        let (b, sp) = (BPS as i128, epoch_table.spread_bps.clamp(0, BPS - 1) as i128);
        let mut prices: Vec<i64> = vec![];
        for (_, t) in &signed {
            let x = t.price as i128;
            for c in [x, (x * b + b + sp - 1) / (b + sp), x * b / (b - sp)] {
                if c >= 0 && c <= PRICE_LIMIT as i128 {
                    prices.push(c as i64);
                }
            }
        }
        prices.sort();
        prices.dedup();
        let most = prices.iter().map(|p| weight_near(*p)).max().ok_or("no member of the epoch table signed a price at this grid time")?;
        let at_most: Vec<i64> = prices.into_iter().filter(|p| weight_near(*p) == most).collect();
        let (p, w) = (at_most[at_most.len() / 2], most);
        chk(w >= epoch_table.quorum(), "the weight that signed prices within the spread of one price is below the quorum")?;
        Ok(Attestation::of(epoch_table, market, t0, p, &signed.iter().filter(|(_, t)| epoch_table.near(t.price, p)).map(|(i, t)| (*i, **t)).collect::<Vec<_>>()))
    }

    /// An attestation of `p` that presents exactly the given members' signed prices, whether or not the epoch table accepts it.
    pub fn of(_epoch_table: &EpochTable, market: &[u8; 32], t0: i64, p: i64, members: &[(usize, SignedPrice)]) -> Attestation {
        let mut a = Attestation { market: *market, t0, p, bits: 0, prices: [0; MEMBERS], sigs: [[0; 64]; MEMBERS] };
        for (i, t) in members {
            a.bits |= 1 << i;
            a.prices[*i] = t.price;
            a.sigs[*i] = t.sig;
        }
        a
    }

    /// The same signatures with another price claimed.
    pub fn claiming(mut self, p: i64) -> Attestation {
        self.p = p;
        self
    }

    /// The band of the attestation (review IR13-11): the least and the most price it includes, what `KpfPriceWrite`
    /// writes into the note and the price answers judge by. `None` where it includes no member.
    pub fn band(&self) -> Option<(i64, i64)> {
        let included = (0..MEMBERS).filter(|i| self.bits >> i & 1 == 1).map(|i| self.prices[i]);
        Some((included.clone().min()?, included.max()?))
    }

    /// The attestations a note may be written from out of the signed prices `signed_prices` of `t0` (review IR13-11,
    /// docs/DESIGN-PRICE-BAND.md 5): each quorum window, the members whose valid signed prices lie between two of them
    /// (sorted by price, the first one given per member), whose weight reaches the quorum and which one price `p` holds
    /// within the spread (the window's weighted median, held to the prices that do), its band the window's two ends. Two
    /// windows of one table share a member, so no stated price is proved right by one and wrong by another. The widest
    /// first, then by band.
    pub fn windows(epoch_table: &EpochTable, committee_id: &[u8; 32], market: &[u8; 32], t0: i64, signed_prices: &[SignedPrice]) -> Vec<Attestation> {
        if !epoch_table.covers(t0) {
            return vec![];
        }
        let mut signed: Vec<(usize, SignedPrice)> = vec![];
        for (i, member) in epoch_table.members.iter().enumerate() {
            if !member.taken() {
                continue;
            }
            if let Some(t) = signed_prices.iter().find(|t| t.key == member.key && t.t0 == t0 && t.price >= 0 && t.price <= PRICE_LIMIT && price_verifies(t, committee_id, market)) {
                signed.push((i, *t));
            }
        }
        let mut ends: Vec<i64> = signed.iter().map(|(_, t)| t.price).collect();
        ends.sort();
        ends.dedup();
        let (b, sp) = (BPS as i128, epoch_table.spread_bps.clamp(0, BPS - 1) as i128);
        let mut out: Vec<Attestation> = vec![];
        for (x, lo) in ends.iter().enumerate() {
            for hi in &ends[x..] {
                let members: Vec<(usize, SignedPrice)> = signed.iter().filter(|(_, t)| t.price >= *lo && t.price <= *hi).copied().collect();
                let w: i64 = members.iter().map(|(i, _)| epoch_table.members[*i].weight).sum();
                if w < epoch_table.quorum() {
                    continue;
                }
                // (A price p holds x within the spread for p in [x B / (B + s), x B / (B - s)]: p from the highest's least
                // to the least's most. The window's weighted median, held to them: the members' one price where they sign
                // one.)
                let (from, to) = ((*hi as i128 * b + b + sp - 1) / (b + sp), *lo as i128 * b / (b - sp));
                let mut by_price: Vec<(i64, i64)> = members.iter().map(|(i, t)| (t.price, epoch_table.members[*i].weight)).collect();
                by_price.sort();
                let mut acc = 0i64;
                let median = by_price.iter().find(|(_, wt)| {
                    acc += wt;
                    2 * acc >= w
                }).map(|(x, _)| *x).unwrap_or(*lo);
                let p = (median as i128).clamp(from, to.max(from)).clamp(0, PRICE_LIMIT as i128) as i64;
                if from > to || !members.iter().all(|(_, t)| epoch_table.near(t.price, p)) {
                    continue;
                }
                out.push(Attestation::of(epoch_table, market, t0, p, &members));
            }
        }
        out.sort_by_key(|a| {
            let (lo, hi) = a.band().unwrap_or((0, 0));
            (std::cmp::Reverse(hi - lo), lo)
        });
        out
    }

    /// The six fixed-width arguments of `attest`: market, t0, p, bits, prices (15 x 8), sigs (15 x 64).
    pub fn args(&self) -> Vec<ArtifactValue> {
        let mut prices = Vec::with_capacity(8 * MEMBERS);
        let mut sigs = Vec::with_capacity(64 * MEMBERS);
        for i in 0..MEMBERS {
            prices.extend_from_slice(&sm8(self.prices[i]));
            sigs.extend_from_slice(&self.sigs[i]);
        }
        let b = ArtifactValue::Bytes;
        vec![b(self.market.to_vec()), b(sm8(self.t0).to_vec()), b(sm8(self.p).to_vec()), b(sm8(self.bits).to_vec()), b(prices), b(sigs)]
    }

    /// `KpfEpochTable.attest` at a lock time of `lock`: the signed weight, or why the epoch table refuses.
    pub fn check(&self, epoch_table: &EpochTable, committee_id: &[u8; 32], lock: i64) -> std::result::Result<i64, Refusal> {
        chk(epoch_table.covers(self.t0), "the signed price is outside the epoch table's dispute period")?;
        chk(self.t0 >= 0 && self.t0 < LOCK_TIME_THRESHOLD, "t0 out of range")?;
        chk(lock >= self.t0, "a signed price of the future")?;
        chk(self.p >= 0 && self.p <= PRICE_LIMIT, "price out of range")?;
        chk(epoch_table.spread_bps >= 0 && epoch_table.spread_bps <= BPS, "spreadBps out of range")?;
        chk(epoch_table.total > 0 && epoch_table.total <= TOTAL_MAX, "total out of range")?;
        chk(self.bits >= 0 && self.bits < 1 << MEMBERS, "bits beyond the members")?;
        let mut w = 0i64;
        for i in 0..MEMBERS {
            if self.bits >> i & 1 == 0 {
                continue;
            }
            let member = &epoch_table.members[i];
            chk(member.weight > 0, "an empty member signed")?;
            let t = SignedPrice { key: member.key, t0: self.t0, price: self.prices[i], sig: self.sigs[i] };
            chk(price_verifies(&t, committee_id, &self.market), "a signature does not verify")?;
            chk((self.prices[i] as i128 - self.p as i128).abs() <= PRICE_LIMIT as i128 && epoch_table.near(self.prices[i], self.p), "a signed price lies outside the spread of the price claimed")?;
            w += member.weight;
            chk(w <= epoch_table.total, "more weight than the total")?;
        }
        chk(w >= epoch_table.quorum(), "below the quorum")?;
        Ok(w)
    }
}
