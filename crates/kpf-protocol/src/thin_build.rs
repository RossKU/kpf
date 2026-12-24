//! The builders of the thin family (docs/DESIGN-COMMITTEE.md 8a): a library's genesis, a position's opening, and every
//! operation the library's scripts allow except the proof (which waits for the price notes).
//!
//! Every operation has the same shape. Input 0 is the object (`KpfObject.go`, which accepts a script of its library that
//! names it), input 1 the script of the operation (a UTXO of the library, which goes on unchanged as output 1), then
//! the funder's inputs. Output 0 is what the object becomes, or the first payout if it ends; payouts the scripts place
//! from the end of the outputs are written last.

use kaspa_consensus_core::tx::ScriptPublicKey;
use kaspa_consensus_core::Hash;
use kaspa_txscript::pay_to_script_hash_script;
use silverscript_abi::ArtifactValue;

use crate::error::{invalid, Error, Result};
use crate::oracle_build::{OBuilt, ODraft, OLive, OPartial, OPlan, OWhich};
use crate::state::sm8;
use crate::thin::{folded, joined, left, match_orders, merged, novated, turned_legs, turned_users, ThinPosition, Leaving, Novation, Claim, Disputed, Liq, LiqObj, LiqState, Matched, Order, ExitClaim, Rest, TObj, Template, Note, Change, Take, Position, PosWithdraw, Pointed, Statement, NOTE_VALUE, ORACLE_FEE, MERGE_TIP, ORDER_MIN};
use crate::thin_artifacts::{self as pinned, COLLECTORS, FEE_POOL, NOTE, SCRIPTS, SLOT};
use crate::tx::{Arg, FeeMode, KeySet, KeyUtxo};

/// What an opening's payload begins with, before the position's fixed and moving parts.
pub const OPENING_MAGIC: [u8; 4] = *b"KPF\x01";
/// The most copies of each script a library's genesis writes.
pub const COPIES_MAX: usize = 8;
/// The least a script of a library holds (an output's storage mass falls with its value, and every use writes it
/// again).
pub const SCRIPT_VALUE_MIN: u64 = 100_000_000;

/// A copy of a script of a library on the chain (`s`: its name).
pub type LibScript = OLive<&'static str>;

/// Who pays for a transaction and where its change goes.
#[derive(Clone, Copy, Debug)]
pub struct Payer<'a> {
    pub funds: &'a [KeyUtxo],
    pub change_to: [u8; 32],
    pub rate: u64,
}

fn iv(v: i64) -> Arg {
    Arg::V(ArtifactValue::Int(v))
}

fn bv(b: Vec<u8>) -> Arg {
    Arg::V(ArtifactValue::Bytes(b))
}

fn script_of(name: &str) -> Result<&'static [u8]> {
    pinned::kit().script(name).ok_or_else(|| Error::Invalid(format!("{name} is not a script of the thin family")))
}

/// The address of a script of the family (the same in every library).
pub fn script_spk(name: &str) -> Result<ScriptPublicKey> {
    Ok(pay_to_script_hash_script(script_of(name)?))
}

/// The address of an object in the library `lib`.
pub fn object_spk(lib: &[u8; 32], o: &TObj) -> ScriptPublicKey {
    pay_to_script_hash_script(&o.script(lib))
}

/// What a genesis' payload begins with, before the id of the committee its fee pool is for.
pub const GENESIS_MAGIC: [u8; 4] = *b"KPF\x02";

/// What a fee pool's state names: the committee the oracle fees are for, and what a copy of a script and the fee pool go on holding.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FeePoolOf {
    pub committee: [u8; 32],
    pub floor: i64,
}

impl FeePoolOf {
    pub fn script(&self) -> Vec<u8> {
        pinned::kit().fee_pool(&crate::thin::fee_pool_hash(&self.committee, self.floor))
    }
}

/// A library's fee pool on the chain.
pub type FeePool = OLive<FeePoolOf>;

/// The address of a fee pool (the same in every library).
pub fn fee_pool_spk(of: &FeePoolOf) -> ScriptPublicKey {
    pay_to_script_hash_script(&of.script())
}

/// The least each copy of a library of `copies` copies of each script holds for its genesis to be one transaction
/// a block takes, in whole KAS. An output under a covenant id weighs 4 x 10^12 over its value in sompi, and a
/// block takes 500,000: so the least follows the count of scripts (with 70 scripts, 7 KAS for one copy of each
/// and 13 for two). Review 66, F115.
pub fn lib_copy_least(copies: usize) -> u64 {
    // (The copies, the second copy of the citation's script where there is one of each, and a fee pool.)
    let outputs = (copies * SCRIPTS.len() + 2) as u64;
    let sompi = outputs * 4_000_000_000_000 / 450_000;
    (sompi.div_ceil(100_000_000) * 100_000_000).max(SCRIPT_VALUE_MIN)
}

/// A library's genesis without a fee pool: what its operations leave in the copies stays there.
pub fn lib_genesis(copies: usize, script_value: u64, p: Payer) -> Result<(OBuilt, [u8; 32])> {
    lib_genesis_for(copies, script_value, None, p)
}

/// A library's genesis: `copies` of each script under one covenant id, each holding `script_value`, authorized by the
/// funder's first input, and with `committee` the fee pool its oracle fees gather in for that committee (the last output of the id,
/// holding `script_value` too; the payload names the committee and that value, which is what a sweep leaves in a copy).
/// Output 0 is the change.
pub fn lib_genesis_for(copies: usize, script_value: u64, committee: Option<[u8; 32]>, p: Payer) -> Result<(OBuilt, [u8; 32])> {
    if !(1..=COPIES_MAX).contains(&copies) {
        return invalid(format!("a library holds 1 to {COPIES_MAX} copies of each script"));
    }
    if script_value < SCRIPT_VALUE_MIN {
        return invalid("a script of a library holds at least 1 KAS");
    }
    if p.funds.is_empty() {
        return invalid("a library's genesis needs a funding input");
    }
    let mut d = ODraft::new(p.rate, FeeMode::Relay);
    d.fund(p.funds, &p.change_to);
    for _ in 0..copies {
        for n in SCRIPTS {
            d.genesis_script(script_spk(n)?, script_value, 0, true, n);
        }
    }
    // A withdrawal on a position of two legs is answered with two citations in one transaction, each a copy of its own:
    // a library of one copy of each script has a second of this one.
    if copies == 1 {
        d.genesis_script(script_spk("KpfPriceCite")?, script_value, 0, true, "KpfPriceCite");
    }
    if let Some(r) = committee {
        d.genesis_script(fee_pool_spk(&FeePoolOf { committee: r, floor: script_value as i64 }), script_value, 0, true, FEE_POOL);
        d.payload = [GENESIS_MAGIC.to_vec(), r.to_vec(), sm8(script_value as i64).to_vec()].concat();
    }
    let b = d.finish()?;
    let id = b.tx.outputs[1].covenant.as_ref().map(|c| c.covenant_id.as_bytes()).ok_or_else(|| Error::Invalid("the genesis wrote no script".into()))?;
    Ok((b, id))
}

/// The name of the family's script an output pays to, if it pays to one.
fn script_named(spk: &ScriptPublicKey) -> Option<&'static str> {
    SCRIPTS.into_iter().find(|n| script_spk(n).is_ok_and(|s| s == *spk))
}

/// Reads a transaction as a library's genesis and returns the library's id, or says why it is not one a position
/// can be trusted to (review T1b, F4). An object accepts whatever carries its library's id, so a library is safe
/// only if every output its genesis wrote under the id is one of the family's scripts: one output more, of any
/// script, takes every object of the library. This checks that the outputs under the id are all of one id and one
/// authorizing input, that each pays to a pinned script, that every script of the family is among them, and that
/// the id is the covenant id of exactly these outputs (so the transaction is the id's genesis and nothing else was
/// written under it there). After its genesis nothing is written under the id but by its scripts: a note of the
/// form its writer pins, or more copies of a script by `KpfLibCopy`, each paying to what a script of the library
/// pays to (docs 15.20); every other entry asks for as many outputs under the id as inputs. Where the payload names
/// a fee pool, no copy holds less than the floor it says: a copy is written holding what the copy it is of holds,
/// and a thin one would keep the oracle fees back.
/// One output may be the fee pool of the committee the payload names: it is spent only beside a script
/// of the library that names it, and it names nothing itself (an object is moved by an input whose signature script
/// begins with the 24 bytes of the places; a fee pool's begins with a number).
pub fn lib_check(tx: &kaspa_consensus_core::tx::Transaction) -> Result<[u8; 32]> {
    let bound: Vec<(u32, &kaspa_consensus_core::tx::TransactionOutput)> = tx.outputs.iter().enumerate().filter(|(_, o)| o.covenant.is_some()).map(|(i, o)| (i as u32, o)).collect();
    let first = bound.first().and_then(|(_, o)| o.covenant).ok_or_else(|| Error::Invalid("the transaction writes no output under a covenant id: not a library's genesis".into()))?;
    let (id, auth) = (first.covenant_id, first.authorizing_input);
    if bound.iter().any(|(_, o)| o.covenant.map(|c| (c.covenant_id, c.authorizing_input)) != Some((id, auth))) {
        return invalid("the transaction writes outputs under more than one covenant id: not a library's genesis alone");
    }
    let mut seen = std::collections::BTreeSet::new();
    let mut cites = 0;
    let said = genesis_fee_pool(tx);
    let fee_pool = said.as_ref().map(fee_pool_spk);
    let mut fee_pools = 0;
    for (i, o) in &bound {
        match script_named(&o.script_public_key) {
            Some(n) => {
                seen.insert(n);
                cites += (n == "KpfPriceCite") as usize;
                if said.as_ref().is_some_and(|of| (o.value as i64) < of.floor) {
                    return invalid(format!("output {i}, a copy of {n}, holds less than the floor the genesis says a sweep leaves in a copy: copies of it would keep the oracle fees back"));
                }
            }
            None if fee_pool.as_ref() == Some(&o.script_public_key) && fee_pools == 0 => fee_pools = 1,
            None => return invalid(format!("REFUSED: output {i} under the library's id is not one of the family's scripts. Whoever can spend it can take every object of this library")),
        }
    }
    if let Some(missing) = SCRIPTS.into_iter().find(|n| !seen.contains(n)) {
        return invalid(format!("the library has no copy of {missing}: an object in it could not use that operation"));
    }
    if cites < 2 {
        return invalid("the library has one copy of KpfPriceCite: a withdrawal on a position of two legs, answered with two citations, could not be answered in it");
    }
    let from = tx.inputs.get(auth as usize).ok_or_else(|| Error::Invalid("the authorizing input of the library's outputs is not in the transaction".into()))?.previous_outpoint;
    let bare: Vec<(u32, kaspa_consensus_core::tx::TransactionOutput)> = bound.iter().map(|(i, o)| (*i, kaspa_consensus_core::tx::TransactionOutput { covenant: None, ..(*o).clone() })).collect();
    if kaspa_consensus_core::hashing::covenant_id::covenant_id(from, bare.iter().map(|(i, o)| (*i, o)).collect::<Vec<_>>().into_iter()) != id {
        return invalid("REFUSED: the id is not the covenant id of these outputs: this transaction is not the id's genesis, and what the genesis wrote is not shown");
    }
    Ok(id.as_bytes())
}

/// What a genesis' payload says of its fee pool, if it names one: the committee, and what a copy keeps.
pub fn genesis_fee_pool(tx: &kaspa_consensus_core::tx::Transaction) -> Option<FeePoolOf> {
    let r = tx.payload.strip_prefix(&GENESIS_MAGIC).filter(|r| r.len() == 40)?;
    let floor = i64::from_le_bytes(r[32..].try_into().ok()?);
    (floor >= SCRIPT_VALUE_MIN as i64).then_some(FeePoolOf { committee: r[..32].try_into().ok()?, floor })
}

/// The fee pool a genesis transaction wrote, as a live UTXO, if it wrote one.
pub fn lib_fee_pool(b: &kaspa_consensus_core::tx::Transaction, daa: u64) -> Option<FeePool> {
    let r = genesis_fee_pool(b)?;
    let spk = fee_pool_spk(&r);
    b.outputs.iter().enumerate().find(|(_, o)| o.covenant.is_some() && o.script_public_key == spk).map(|(i, o)| OLive { s: r, value: o.value, id: o.covenant.map(|c| c.covenant_id), op: kaspa_consensus_core::tx::TransactionOutpoint { transaction_id: b.id(), index: i as u32 }, daa })
}

/// The copies of the scripts a genesis transaction wrote, as live UTXOs: each output under a covenant id that pays to
/// one of the family's scripts, named by its script (not by its place). `lib_check` says whether the whole is a library.
pub fn lib_scripts(b: &kaspa_consensus_core::tx::Transaction, daa: u64) -> Vec<LibScript> {
    let mut v = vec![];
    for (i, o) in b.outputs.iter().enumerate() {
        let (Some(c), Some(name)) = (&o.covenant, script_named(&o.script_public_key)) else { continue };
        v.push(OLive { s: name, value: o.value, id: Some(c.covenant_id), op: kaspa_consensus_core::tx::TransactionOutpoint { transaction_id: b.id(), index: i as u32 }, daa });
    }
    v
}

/// What an opening publishes, so that anybody can test a claim on the position: the two parts of its state.
pub fn opening_payload(a: &ThinPosition) -> Vec<u8> {
    [&OPENING_MAGIC[..], &a.fixed(), &a.moving()].concat()
}

/// The position an opening's payload publishes, if the payload is one.
pub fn read_opening(payload: &[u8]) -> Option<ThinPosition> {
    let rest = payload.strip_prefix(&OPENING_MAGIC[..])?;
    if rest.len() != crate::thin::FIXED_LEN + crate::thin::MOVING_LEN {
        return None;
    }
    ThinPosition::from_parts(&rest[..crate::thin::FIXED_LEN], &rest[crate::thin::FIXED_LEN..]).ok()
}

/// An anchor of a library's registry, live.
pub type Anchor = OLive<()>;
/// The least an anchor holds (every placement writes it again).
pub const ANCHOR_VALUE_MIN: u64 = 100_000_000;

/// A registry's genesis: `copies` anchors of the library `lib` under one covenant id of their own, the registry's. Every order
/// and position that enters through one of them (`KpfTPlace`) is under that id, and so is whatever a script writes from
/// them. Returns the transaction and the registry's id.
pub fn registry_genesis(lib: &[u8; 32], copies: usize, value: u64, p: Payer) -> Result<(OBuilt, [u8; 32])> {
    if !(1..=64).contains(&copies) {
        return invalid("a registry begins with 1 to 64 anchors");
    }
    if value < ANCHOR_VALUE_MIN {
        return invalid("an anchor holds at least 1 KAS");
    }
    if p.funds.is_empty() {
        return invalid("a registry's genesis needs a funding input");
    }
    let mut d = ODraft::new(p.rate, FeeMode::Relay);
    d.fund(p.funds, &p.change_to);
    for _ in 0..copies {
        d.genesis_script(object_spk(lib, &TObj::Anchor), value, 0, true, "anchor");
    }
    let b = d.finish()?;
    let id = b.tx.outputs[1].covenant.as_ref().map(|c| c.covenant_id.as_bytes()).ok_or_else(|| Error::Invalid("the genesis wrote no anchor".into()))?;
    Ok((b, id))
}

/// Whether `tx` is the genesis of a registry of the library `lib`: every output under a covenant id is an anchor of that
/// library, all under one id, and that id is the covenant id of those outputs. An object of any other state written
/// there would be an order or a position nobody signed, among those the scripts take for signed. Returns the id.
pub fn registry_check(tx: &kaspa_consensus_core::tx::Transaction, lib: &[u8; 32]) -> Result<[u8; 32]> {
    let bound: Vec<(u32, &kaspa_consensus_core::tx::TransactionOutput)> = tx.outputs.iter().enumerate().filter(|(_, o)| o.covenant.is_some()).map(|(i, o)| (i as u32, o)).collect();
    let first = bound.first().and_then(|(_, o)| o.covenant).ok_or_else(|| Error::Invalid("the transaction writes no output under a covenant id: not a registry's genesis".into()))?;
    let (id, auth) = (first.covenant_id, first.authorizing_input);
    if bound.iter().any(|(_, o)| o.covenant.map(|c| (c.covenant_id, c.authorizing_input)) != Some((id, auth))) {
        return invalid("the transaction writes outputs under more than one covenant id: not a registry's genesis alone");
    }
    let anchor = object_spk(lib, &TObj::Anchor);
    if let Some((i, _)) = bound.iter().find(|(_, o)| o.script_public_key != anchor) {
        return invalid(format!("REFUSED: output {i} under the registry's id is not an anchor of this library. An order or a position written there was signed by nobody, and the scripts would take it for one that was"));
    }
    let from = tx.inputs.get(auth as usize).ok_or_else(|| Error::Invalid("the authorizing input of the registry's outputs is not in the transaction".into()))?.previous_outpoint;
    let bare: Vec<(u32, kaspa_consensus_core::tx::TransactionOutput)> = bound.iter().map(|(i, o)| (*i, kaspa_consensus_core::tx::TransactionOutput { covenant: None, ..(*o).clone() })).collect();
    if kaspa_consensus_core::hashing::covenant_id::covenant_id(from, bare.iter().map(|(i, o)| (*i, o)).collect::<Vec<_>>().into_iter()) != id {
        return invalid("REFUSED: the id is not the covenant id of these outputs: this transaction is not the id's genesis, and what the genesis wrote is not shown");
    }
    Ok(id.as_bytes())
}

/// The anchors a registry's genesis wrote, as live UTXOs.
pub fn registry_anchors(tx: &kaspa_consensus_core::tx::Transaction, lib: &[u8; 32], daa: u64) -> Vec<Anchor> {
    let anchor = object_spk(lib, &TObj::Anchor);
    tx.outputs
        .iter()
        .enumerate()
        .filter(|(_, o)| o.covenant.is_some() && o.script_public_key == anchor)
        .map(|(i, o)| OLive { s: (), value: o.value, id: o.covenant.map(|c| c.covenant_id), op: kaspa_consensus_core::tx::TransactionOutpoint { transaction_id: tx.id(), index: i as u32 }, daa })
        .collect()
}

/// What enters a registry: input 0 the anchor, input 1 a copy of `name` (`KpfTPlace` for an order, `KpfTOpen` for a position); output 0 what enters, output 1 the script,
/// output 2 the anchor again. Returns the registry's id.
fn enters(d: &mut ODraft, lib: &[u8; 32], anchor: &Anchor, script: &LibScript, name: &'static str, entry: &'static str, args: Vec<Arg>, o: TObj, value: u64) -> Result<Hash> {
    let (id, lid) = enter(d, lib, anchor, TObj::Anchor, script, name, entry, args, 0)?;
    d.out(value, object_spk(lib, &o), Some((0, id)), o.kind(), None);
    keep(d, script, lid)?;
    d.out(anchor.value, object_spk(lib, &TObj::Anchor), Some((0, id)), "anchor", None);
    Ok(id)
}

/// A position's opening in the library `lib`, through an anchor of its registry (`KpfTOpen`): both parties sign. B's
/// inputs, if any are given, pay B's margin (the rest back to `b_change`), the payer's pay A's margin, the carrier and
/// the fee (and B's margin if B gave no input). Output 0 is the position, under the registry's id. With `publish` the
/// transaction's payload carries the position's state.
pub fn open(lib: &[u8; 32], anchor: &Anchor, script: &LibScript, a: &ThinPosition, b_funds: &[KeyUtxo], b_change: &[u8; 32], publish: bool, p: Payer) -> Result<OBuilt> {
    a.check()?;
    // Without inputs of the counterparty the payer pays its margin too.
    let b_in: u64 = b_funds.iter().map(|u| u.amount).sum();
    let back = if b_funds.is_empty() { 0 } else { (b_in as i64).checked_sub(a.x.b_margin).filter(|v| *v >= 0).ok_or_else(|| Error::Invalid("the counterparty's inputs do not cover its margin".into()))? };
    if back > 0 && back < crate::tx::DUST_OUTPUT_MIN as i64 {
        return invalid("the counterparty's inputs leave a change below the dust limit: give inputs that are exact or leave more");
    }
    if p.funds.is_empty() && b_funds.is_empty() {
        return invalid("an opening needs a funding input");
    }
    let mut d = ODraft::new(p.rate, FeeMode::Relay);
    let mut args = head(0, a);
    args.extend([Arg::Sig(a.x.a_key), Arg::Sig(a.x.b_key)]);
    enters(&mut d, lib, anchor, script, "KpfTOpen", "open", args, TObj::ThinPosition(*a), a.x.floor() as u64)?;
    for u in b_funds {
        d.key(u, "the counterparty's margin");
    }
    if back > 0 {
        d.plain(back, b_change, "the counterparty's change");
    }
    d.fund(p.funds, &p.change_to);
    if publish {
        d.payload = opening_payload(a);
    }
    d.finish()
}

/// The first five arguments of every entry: the inputs it serves (the object, thrice), the age it asks of it, the
/// object's length, and the two parts of the position (the fixed one as its hash).
fn head(age: u64, a: &ThinPosition) -> Vec<Arg> {
    vec![bv(vec![0; 24]), bv(sm8(age as i64).to_vec()), iv(pinned::kit().object_len() as i64), bv(a.fixed_hash().to_vec()), bv(a.moving())]
}

/// Inputs 0 and 1 of an operation: the object and a copy of the script, with the entry's arguments after the head.
/// Returns the object's covenant id and the library's.
fn enter<T>(d: &mut ODraft, lib: &[u8; 32], obj: &OLive<T>, o: TObj, script: &LibScript, name: &'static str, entry: &'static str, args: Vec<Arg>, age: u64) -> Result<(Hash, Hash)> {
    let id = obj.id.ok_or_else(|| Error::Invalid(format!("the {} carries no covenant id", o.kind())))?;
    // (Of a source compiled into several scripts, `name` is the source's and the copy one of the part this call runs.)
    let script = &crate::split::resolved(script, name, entry, &args)?;
    let name = script.s;
    if script.id.map(|h| h.as_bytes()) != Some(*lib) {
        return invalid(format!("the script given is not a copy of {name} in the object's library"));
    }
    let lid = Hash::from_bytes(*lib);
    d.contract(obj, OWhich::T(SLOT), o.script(lib), "go", vec![iv(1), iv(0)], o.kind(), age);
    let code = script_of(name)?.to_vec();
    d.input(script.op, kaspa_consensus_core::tx::UtxoEntry::new(script.value, pay_to_script_hash_script(&code), script.daa, false, script.id), OPlan::Contract { which: OWhich::T(name), redeem: code, entry, args }, name, 0);
    Ok((id, lid))
}

/// Output 1: the script goes on as it is.
fn keep(d: &mut ODraft, script: &LibScript, lid: Hash) -> Result<()> {
    keep_with(d, script, lid, 0)
}

/// What a use of the script `name` leaves in its copy: the oracle fees, but for the two scripts that collect them.
pub fn oracle_fee_of(name: &str) -> i64 {
    if COLLECTORS.contains(&name) { 0 } else { ORACLE_FEE }
}

/// Output 1: the script goes on, its copy holding the oracle fees and `more` than it did (what an entry leaves there).
fn keep_with(d: &mut ODraft, script: &LibScript, lid: Hash, more: i64) -> Result<()> {
    // (The script input 1 spends: of a source of several scripts, the part this call ran.)
    let (spk, label) = (d.spk_in(1)?, d.label_in(1));
    let i = d.out(script.value + (oracle_fee_of(script.s) + more) as u64, spk, Some((1, lid)), &label, None);
    debug_assert_eq!(i, 1);
    Ok(())
}

/// `KpfTAdd`: the owner of `side` adds `delta` to its margin.
pub fn add(lib: &[u8; 32], position: &OLive<ThinPosition>, script: &LibScript, side: i64, delta: i64, p: Payer) -> Result<(OBuilt, ThinPosition)> {
    let a = &position.s;
    let next = a.added(side, delta).ok_or_else(|| Error::Invalid("the margin added must be positive, of side a or b, and within range".into()))?;
    let key = a.key_of(side).expect("a side");
    let mut d = ODraft::new(p.rate, FeeMode::Relay);
    let mut args = head(0, a);
    args.extend([iv(side), iv(delta), Arg::Sig(key)]);
    let (id, lid) = enter(&mut d, lib, position, TObj::ThinPosition(*a), script, "KpfTAdd", "add", args, 0)?;
    d.out(position.value + delta as u64, object_spk(lib, &TObj::ThinPosition(next)), Some((0, id)), "position", None);
    keep(&mut d, script, lid)?;
    d.fund(p.funds, &p.change_to);
    Ok((d.finish()?, next))
}

/// `KpfTClose`: `side` states what it is owed at the prices `a` of the time `t0` and posts the bond. With `amount`
/// absent the statement is what the rule gives (a close the rule does not allow there is refused); given, it is stated
/// as given, which a dispute tests.
pub fn close(lib: &[u8; 32], position: &OLive<ThinPosition>, script: &LibScript, side: i64, t0: i64, prices: [i64; 2], amount: Option<i64>, p: Payer) -> Result<(OBuilt, Claim)> {
    let a = &position.s;
    let claim = match amount {
        None => a.true_claim(side, t0, prices).ok_or_else(|| Error::Invalid("the rule of a close gives this side nothing to declare at these prices (a liquidation is due, or the side or the signed price is not valid)".into()))?,
        Some(v) => a.claim(side, t0, prices, v).ok_or_else(|| Error::Invalid("a claim states an amount of 0 to the pot, for side a or b, at a valid signed price".into()))?,
    };
    let key = a.key_of(side).expect("a side");
    let mut d = ODraft::new(p.rate, FeeMode::Relay);
    let mut args = head(0, a);
    args.extend([iv(side), iv(t0), iv(prices[0]), iv(prices[1]), iv(claim.amount), Arg::Sig(key)]);
    let (id, lid) = enter(&mut d, lib, position, TObj::ThinPosition(*a), script, "KpfTClose", "close", args, 0)?;
    d.out(position.value + claim.bond as u64, object_spk(lib, &TObj::Claim(claim)), Some((0, id)), "claim", None);
    keep(&mut d, script, lid)?;
    d.fund(p.funds, &p.change_to);
    Ok((d.finish()?, claim))
}

fn stated(c: &Claim) -> Vec<Arg> {
    vec![iv(c.side), iv(c.t0), iv(c.a[0]), iv(c.a[1]), iv(c.amount), iv(c.bond)]
}

/// The payouts of a transaction that ends an object: (to A at output 0, to B at the last output). Where A has nothing
/// the change takes output 0.
fn pay_out(d: &mut ODraft, script: &LibScript, lid: Hash, a: &ThinPosition, pa: i64, pb: i64, p: Payer) -> Result<()> {
    if pa > 0 {
        d.payout(pa, &a.x.a_key, "party a");
        keep(d, script, lid)?;
        d.fund(p.funds, &p.change_to);
    } else {
        d.fund(p.funds, &p.change_to);
        keep(d, script, lid)?;
    }
    if pb > 0 {
        d.last(pb, &a.x.b_key, "party b", &p.change_to);
    }
    Ok(())
}

/// `KpfTSettle`: anyone settles an undisputed claim that landed in time, once it is a dispute period old.
pub fn settle(lib: &[u8; 32], claim: &OLive<Claim>, script: &LibScript, p: Payer) -> Result<OBuilt> {
    let c = &claim.s;
    if !c.in_time(claim.daa) {
        return invalid("the claim landed later than lateDaa after its time: it is ended as late, not settled");
    }
    let (pa, pb) = c.settle_pay(claim.value as i64);
    let mut d = ODraft::new(p.rate, FeeMode::Relay);
    let mut args = head(c.position.dispute_daa as u64, &c.position);
    args.extend(stated(c));
    let (_, lid) = enter(&mut d, lib, claim, TObj::Claim(*c), script, "KpfTSettle", "settle", args, c.position.dispute_daa as u64)?;
    pay_out(&mut d, script, lid, &c.position, pa, pb, p)?;
    d.finish()
}

/// The two payouts of a claim that is ended as late: half of its bond to the party it was made against (the output
/// before the last), the rest to who ended it (the last).
fn bond_shared(d: &mut ODraft, other: &[u8; 32], ender: &[u8; 32], to_ender: i64, to_other: i64, p: Payer) {
    if to_other > 0 {
        d.last(to_other, other, "half of the bond, to the party the claim was made against", &p.change_to);
    } else {
        d.last(100_000_000, &p.change_to, "filler", &p.change_to);
    }
    d.payout(to_ender, ender, "half of the bond, to who ended the claim");
}

/// `KpfTLate`: `ender` ends a claim that landed late or before its own time: the position again, the stater's bond
/// shared by `ender` and the other party.
pub fn late(lib: &[u8; 32], claim: &OLive<Claim>, script: &LibScript, ender: [u8; 32], p: Payer) -> Result<(OBuilt, ThinPosition)> {
    let c = &claim.s;
    if c.in_time(claim.daa) {
        return invalid("the claim landed in time: it is settled or disputed, not ended as late");
    }
    let (rest, to_ender, to_other) = c.late_pay(claim.value as i64).ok_or_else(|| Error::Invalid("the claim holds less than its bond".into()))?;
    let mut d = ODraft::new(p.rate, FeeMode::Relay);
    let mut args = head(0, &c.position);
    args.extend(stated(c));
    args.push(bv(ender.to_vec()));
    let (id, lid) = enter(&mut d, lib, claim, TObj::Claim(*c), script, "KpfTLate", "late", args, 0)?;
    d.out(rest as u64, object_spk(lib, &TObj::ThinPosition(c.position)), Some((0, id)), "position", None);
    keep(&mut d, script, lid)?;
    d.fund(p.funds, &p.change_to);
    bond_shared(&mut d, &c.other_key(), &ender, to_ender, to_other, p);
    Ok((d.finish()?, c.position))
}

/// `KpfTDispute.dispute`: `disputer` asks for the proof of a claim that landed in time and posts a bond as large as
/// the stater's.
pub fn dispute(lib: &[u8; 32], claim: &OLive<Claim>, script: &LibScript, disputer: [u8; 32], p: Payer) -> Result<(OBuilt, Disputed)> {
    let c = &claim.s;
    if !c.in_time(claim.daa) {
        return invalid("the claim landed later than lateDaa after its time: it is ended as late, not disputed");
    }
    if c.bond <= 0 {
        return invalid("a claim without a bond cannot be disputed");
    }
    let next = c.disputed(disputer);
    let mut d = ODraft::new(p.rate, FeeMode::Relay);
    let mut args = head(0, &c.position);
    args.extend(stated(c));
    args.push(bv(disputer.to_vec()));
    let (id, lid) = enter(&mut d, lib, claim, TObj::Claim(*c), script, "KpfTDispute", "dispute", args, 0)?;
    d.out(claim.value + c.bond as u64, object_spk(lib, &TObj::Disputed(next)), Some((0, id)), "disputed claim", None);
    keep(&mut d, script, lid)?;
    d.fund(p.funds, &p.change_to);
    Ok((d.finish()?, next))
}

/// `KpfTDispute.lapse`: anyone ends a disputed claim nobody proved within the dispute period: the position again, half of the
/// stater's bond to the party the claim was made against, the rest and its own bond to the disputer (the last output).
pub fn lapse(lib: &[u8; 32], dis: &OLive<Disputed>, script: &LibScript, p: Payer) -> Result<(OBuilt, ThinPosition)> {
    let c = &dis.s.claim;
    let (rest, to_disputer, to_claimer) = dis.s.lapse_pay(dis.value as i64).ok_or_else(|| Error::Invalid("the disputed claim holds less than its two bonds".into()))?;
    let mut d = ODraft::new(p.rate, FeeMode::Relay);
    let mut args = head(c.position.dispute_daa as u64, &c.position);
    args.extend(stated(c));
    args.push(bv(dis.s.disputer.to_vec()));
    let (id, lid) = enter(&mut d, lib, dis, TObj::Disputed(dis.s), script, "KpfTDispute", "lapse", args, c.position.dispute_daa as u64)?;
    d.out(rest as u64, object_spk(lib, &TObj::ThinPosition(c.position)), Some((0, id)), "position", None);
    keep(&mut d, script, lid)?;
    d.fund(p.funds, &p.change_to);
    // The script reads the two payouts from the end: the stater's bond, then the disputer's.
    d.last(to_claimer, &dis.s.claimer_key(), "the stater's bond", &p.change_to);
    d.payout(to_disputer, &dis.s.disputer, "the disputer's bond");
    Ok((d.finish()?, c.position))
}

/// `KpfTBoth`: the two parties end the position as they agreed, `to_a` to A and `to_b` to B (the script asks for the
/// two signatures and nothing else, so the same entry carries any other agreement; this builder writes a payout).
pub fn both_close(lib: &[u8; 32], position: &OLive<ThinPosition>, script: &LibScript, to_a: i64, to_b: i64, p: Payer) -> Result<OBuilt> {
    let a = &position.s;
    if to_a < 0 || to_b < 0 || to_a.checked_add(to_b).map(|s| s > position.value as i64).unwrap_or(true) {
        return invalid("the two payouts are not negative and together at most what the position holds");
    }
    let mut d = ODraft::new(p.rate, FeeMode::Relay);
    let mut args = head(0, a);
    args.extend([Arg::Sig(a.x.a_key), Arg::Sig(a.x.b_key)]);
    let (_, lid) = enter(&mut d, lib, position, TObj::ThinPosition(*a), script, "KpfTBoth", "both", args, 0)?;
    pay_out(&mut d, script, lid, a, to_a, to_b, p)?;
    d.finish()
}

// ---------------------------------------------------------------- the proof

/// An epoch table of a leg's committee and the attestation of the claim's signed price it is spent with.
pub type Attested<'a> = (&'a OLive<crate::committee::EpochTable>, &'a crate::committee::Attestation);

/// The epoch tables of a proof as inputs 2 (and 3), checked against the position's legs, the signed price and the prices stated;
/// returns the places the script is told and the epoch tables' covenant ids.
fn epoch_tables_in(d: &mut ODraft, a: &ThinPosition, t0: i64, prices: [i64; 2], t1: Attested, t2: Option<Attested>) -> Result<(Vec<u8>, Vec<Hash>)> {
    ticks_in(d, a, [Some((t0, prices[0])), Some((t0, prices[1]))], t1, t2)
}

/// As `epoch_tables_in`, each leg's attestation held to its own (signed price, price) where one is given.
fn ticks_in(d: &mut ODraft, a: &ThinPosition, want: [Option<(i64, i64)>; 2], t1: Attested, t2: Option<Attested>) -> Result<(Vec<u8>, Vec<Hash>)> {
    let two = a.x.legs[1].size > 0;
    if two != t2.is_some() {
        return invalid("a proof spends one epoch table for each leg the position has");
    }
    let mut rids = vec![];
    for (i, (epoch_table, att)) in [Some(t1), t2].into_iter().flatten().enumerate() {
        let l = &a.x.legs[i];
        if epoch_table.id.map(|h| h.as_bytes()) != Some(l.committee) || att.market != l.market {
            return invalid(format!("epoch table {} or its attestation is not of the committee and the market of leg {}", i + 1, i + 1));
        }
        d.lock(att.t0 as u64);
        if want[i].is_some_and(|(t0, p)| att.t0 != t0 || (p >= 0 && att.p != p)) {
            return invalid(format!("attestation {} is not of the time (and, where one is asked, the price) the claim states (the committee signed {} at DAA {})", i + 1, att.p, att.t0));
        }
        if epoch_table.s.spread_bps * 4 > a.x.t.g_bps {
            return invalid("the committee's spread leaves the position's tolerance g no margin");
        }
        rids.push(crate::committee_build::attest_input(d, epoch_table, att, att.t0 as u64)?);
    }
    let who: Vec<u8> = [0i64, 2, if two { 3 } else { 2 }].iter().flat_map(|w| sm8(*w)).collect();
    Ok((who, rids))
}

/// The epoch tables go on at their own indices (outputs 2 and 3).
fn epoch_tables_out(d: &mut ODraft, t1: Attested, t2: Option<Attested>, rids: &[Hash]) {
    for (i, (epoch_table, _)) in [Some(t1), t2].into_iter().flatten().enumerate() {
        d.obj(crate::oracle_build::OObj::C(crate::committee_build::CObj::EpochTable(epoch_table.s)), epoch_table.value, Some((2 + i as u16, rids[i])), "epoch table");
    }
}

/// `KpfTProve`: the stater answers a dispute with the committee's signatures. Inputs 2 (and 3) are an epoch table of each
/// leg's committee spent by its attest for the claim's signed price and prices; the script computes the rule and, the amount
/// being the rule's, pays the stater its amount and both bonds at once. A claim that is not the rule's is refused
/// here as it would be by the script.
pub fn prove(lib: &[u8; 32], dis: &OLive<Disputed>, script: &LibScript, t1: Attested, t2: Option<Attested>, p: Payer) -> Result<OBuilt> {
    prove_with(lib, dis, script, t1, t2, p, true)
}

/// `prove` without the tool's own check of the claim: what the script itself answers to a claim that is not the
/// rule's (the tests' use; the transaction it builds is refused by the engine).
#[doc(hidden)]
pub fn prove_with(lib: &[u8; 32], dis: &OLive<Disputed>, script: &LibScript, t1: Attested, t2: Option<Attested>, p: Payer, checked: bool) -> Result<OBuilt> {
    let c = &dis.s.claim;
    let a = &c.position;
    // The committee's prices need not be the claim's: a claim states its stater's own, and is proved when its amount
    // is at most what the committee's give.
    let signed = [t1.1.p, t2.map_or(0, |t| t.1.p)];
    if checked && !c.within(signed) {
        return invalid(format!("the claim states {} sompi at prices of its own {:?}, and the committee signs {signed:?}, which give its side {}: nobody proves it (it is refuted: `refute`)", c.amount, c.a, a.x.close_pay(c.side, signed).map_or("no close".to_string(), |_| format!("{} sompi", a.x.owed_at(c.side, signed)))));
    }
    let mut d = ODraft::new(p.rate, FeeMode::Relay);
    // The object and the script are inputs 0 and 1; the script's arguments name the epoch tables, which come next.
    let mut probe = ODraft::new(p.rate, FeeMode::Relay);
    let (who, _) = epoch_tables_in(&mut probe, a, c.t0, [-1, -1], t1, t2)?;
    let mut args = vec![bv(who), bv(sm8(0).to_vec()), iv(pinned::kit().object_len() as i64), bv(a.fixed()), bv(a.moving())];
    args.extend(stated(c));
    args.extend([bv(dis.s.disputer.to_vec()), bv(dis.s.disputer.to_vec()), iv(1)]);
    let (_, lid) = enter(&mut d, lib, dis, TObj::Disputed(dis.s), script, "KpfTProve", "answer", args, 0)?;
    let (_, rids) = epoch_tables_in(&mut d, a, c.t0, [-1, -1], t1, t2)?;
    let (pa, pb, kept) = dis.s.prove_pay(dis.value as i64);
    let funded = pa <= 0;
    if pa > 0 {
        d.payout(pa, &a.x.a_key, "party a");
    } else {
        d.fund(p.funds, &p.change_to);
    }
    keep_with(&mut d, script, lid, kept)?;
    epoch_tables_out(&mut d, t1, t2, &rids);
    if !funded {
        d.fund(p.funds, &p.change_to);
    }
    if pb > 0 {
        d.last(pb, &a.x.b_key, "party b", &p.change_to);
    }
    d.finish()
}

/// `KpfTProve.answer` with the verdict 0: anyone answers a dispute against the claim, with the committee's signatures for the claim's
/// time: the claim states more than the committee's prices give its side (or closes where no close is allowed). The position
/// again (output 0); the disputer has its bond back, `refuter` half of the stater's (the last two outputs), and the
/// other half stays in the script's copy.
pub fn refute(lib: &[u8; 32], dis: &OLive<Disputed>, script: &LibScript, t1: Attested, t2: Option<Attested>, refuter: [u8; 32], p: Payer) -> Result<(OBuilt, ThinPosition)> {
    refute_with(lib, dis, script, t1, t2, refuter, p, true)
}

/// `refute` without the tool's own check (the tests' use).
#[doc(hidden)]
#[allow(clippy::too_many_arguments)]
pub fn refute_with(lib: &[u8; 32], dis: &OLive<Disputed>, script: &LibScript, t1: Attested, t2: Option<Attested>, refuter: [u8; 32], p: Payer, checked: bool) -> Result<(OBuilt, ThinPosition)> {
    let c = &dis.s.claim;
    let a = &c.position;
    let signed = [t1.1.p, t2.map_or(0, |t| t.1.p)];
    if checked && c.within(signed) {
        return invalid(format!("the claim states {} sompi and the committee signs {signed:?}, which give its side as much or more: it is not refuted (it is proved: `prove`)", c.amount));
    }
    let (rest, to_disputer, to_refuter, kept) = dis.s.refute_pay(dis.value as i64).ok_or_else(|| Error::Invalid("the disputed claim holds less than its two bonds".into()))?;
    let mut d = ODraft::new(p.rate, FeeMode::Relay);
    let mut probe = ODraft::new(p.rate, FeeMode::Relay);
    let (who, _) = epoch_tables_in(&mut probe, a, c.t0, [-1, -1], t1, t2)?;
    let mut args = vec![bv(who), bv(sm8(0).to_vec()), iv(pinned::kit().object_len() as i64), bv(a.fixed()), bv(a.moving())];
    args.extend(stated(c));
    args.extend([bv(dis.s.disputer.to_vec()), bv(refuter.to_vec()), iv(0)]);
    let (id, lid) = enter(&mut d, lib, dis, TObj::Disputed(dis.s), script, "KpfTProve", "answer", args, 0)?;
    let (_, rids) = epoch_tables_in(&mut d, a, c.t0, [-1, -1], t1, t2)?;
    d.out(rest as u64, object_spk(lib, &TObj::ThinPosition(*a)), Some((0, id)), "position", None);
    keep_with(&mut d, script, lid, kept)?;
    epoch_tables_out(&mut d, t1, t2, &rids);
    d.fund(p.funds, &p.change_to);
    d.last(to_disputer, &dis.s.disputer, "the disputer's bond", &p.change_to);
    if to_refuter > 0 {
        d.payout(to_refuter, &refuter, "half of the stater's bond, to who refuted");
    } else {
        d.plain(100_000_000, &p.change_to, "filler");
    }
    Ok((d.finish()?, *a))
}

/// `KpfTLiqProve`: the liquidator answers a dispute with the committee's signatures (inputs 2 and 3 as `prove`). The
/// script computes the rule of a liquidation; the fee and the cure stated being the rule's, the claim becomes a
/// proved one (output 0), which waits a dispute period again, and the liquidator has the disputer's bond (the last output).
pub fn liq_prove(lib: &[u8; 32], l: &OLive<LiqObj>, script: &LibScript, t1: Attested, t2: Option<Attested>, p: Payer) -> Result<(OBuilt, LiqObj)> {
    liq_prove_with(lib, l, script, t1, t2, p, true)
}

/// `liq_prove` without the tool's own check of the claim (as `prove_with`).
#[doc(hidden)]
pub fn liq_prove_with(lib: &[u8; 32], l: &OLive<LiqObj>, script: &LibScript, t1: Attested, t2: Option<Attested>, p: Payer, checked: bool) -> Result<(OBuilt, LiqObj)> {
    let q = &l.s.liq;
    let a = &q.position;
    let LiqState::Disputed(dkey) = l.s.state else { return invalid("only a disputed liquidation is proved") };
    let signed = [t1.1.p, t2.map_or(0, |t| t.1.p)];
    if checked && !q.within(signed) {
        return invalid(format!("the liquidation is not within the rule at the prices {signed:?} the committee signs: nobody proves it (it is refuted: `liq_refute`)"));
    }
    let rest = (l.value as i64).checked_sub(q.bond).filter(|v| *v >= 0).ok_or_else(|| Error::Invalid("the disputed liquidation holds less than a bond".into()))?;
    let mut probe = ODraft::new(p.rate, FeeMode::Relay);
    let (who, _) = epoch_tables_in(&mut probe, a, q.t0, [-1, -1], t1, t2)?;
    let mut args = vec![bv(who), bv(sm8(0).to_vec()), iv(pinned::kit().object_len() as i64), bv(a.fixed()), bv(a.moving())];
    args.extend(liq_stated(q));
    args.extend([iv(q.bond), bv(q.liquidator.to_vec()), bv(dkey.to_vec()), bv(dkey.to_vec()), iv(1)]);
    let mut d = ODraft::new(p.rate, FeeMode::Relay);
    let (id, lid) = enter(&mut d, lib, l, TObj::Liq(l.s), script, "KpfTLiqProve", "answer", args, 0)?;
    let (_, rids) = epoch_tables_in(&mut d, a, q.t0, [-1, -1], t1, t2)?;
    let (to_liquidator, kept) = l.s.prove_pay();
    let next = LiqObj { liq: *q, state: LiqState::Proved };
    d.out(rest as u64, object_spk(lib, &TObj::Liq(next)), Some((0, id)), "proved liquidation", None);
    keep_with(&mut d, script, lid, kept)?;
    epoch_tables_out(&mut d, t1, t2, &rids);
    d.fund(p.funds, &p.change_to);
    if to_liquidator > 0 {
        d.last(to_liquidator, &q.liquidator, "half of the disputer's bond, to the liquidator", &p.change_to);
    }
    Ok((d.finish()?, next))
}

/// `KpfTLiqProve.answer` with the verdict 0: anyone answers a dispute against the liquidation, with the committee's signatures for its
/// time: it is not within the rule at the committee's prices. The position again (output 0); the disputer has its
/// bond back, `refuter` half of the liquidator's (the last two outputs), and the other half stays in the script's copy.
pub fn liq_refute(lib: &[u8; 32], l: &OLive<LiqObj>, script: &LibScript, t1: Attested, t2: Option<Attested>, refuter: [u8; 32], p: Payer) -> Result<(OBuilt, ThinPosition)> {
    liq_refute_with(lib, l, script, t1, t2, refuter, p, true)
}

/// `liq_refute` without the tool's own check (the tests' use).
#[doc(hidden)]
#[allow(clippy::too_many_arguments)]
pub fn liq_refute_with(lib: &[u8; 32], l: &OLive<LiqObj>, script: &LibScript, t1: Attested, t2: Option<Attested>, refuter: [u8; 32], p: Payer, checked: bool) -> Result<(OBuilt, ThinPosition)> {
    let q = &l.s.liq;
    let a = &q.position;
    let LiqState::Disputed(dkey) = l.s.state else { return invalid("only a disputed liquidation is refuted") };
    let signed = [t1.1.p, t2.map_or(0, |t| t.1.p)];
    if checked && q.within(signed) {
        return invalid(format!("the liquidation is within the rule at the prices {signed:?} the committee signs: it is not refuted (it is proved: `liq_prove`)"));
    }
    let (rest, to_disputer, to_refuter, kept) = l.s.refute_pay(l.value as i64).ok_or_else(|| Error::Invalid("the disputed liquidation holds less than its two bonds".into()))?;
    let mut probe = ODraft::new(p.rate, FeeMode::Relay);
    let (who, _) = epoch_tables_in(&mut probe, a, q.t0, [-1, -1], t1, t2)?;
    let mut args = vec![bv(who), bv(sm8(0).to_vec()), iv(pinned::kit().object_len() as i64), bv(a.fixed()), bv(a.moving())];
    args.extend(liq_stated(q));
    args.extend([iv(q.bond), bv(q.liquidator.to_vec()), bv(dkey.to_vec()), bv(refuter.to_vec()), iv(0)]);
    let mut d = ODraft::new(p.rate, FeeMode::Relay);
    let (id, lid) = enter(&mut d, lib, l, TObj::Liq(l.s), script, "KpfTLiqProve", "answer", args, 0)?;
    let (_, rids) = epoch_tables_in(&mut d, a, q.t0, [-1, -1], t1, t2)?;
    d.out(rest as u64, object_spk(lib, &TObj::ThinPosition(*a)), Some((0, id)), "position", None);
    keep_with(&mut d, script, lid, kept)?;
    epoch_tables_out(&mut d, t1, t2, &rids);
    d.fund(p.funds, &p.change_to);
    d.last(to_disputer, &dkey, "the disputer's bond", &p.change_to);
    if to_refuter > 0 {
        d.payout(to_refuter, &refuter, "half of the liquidator's bond, to who refuted");
    } else {
        d.plain(100_000_000, &p.change_to, "filler");
    }
    Ok((d.finish()?, *a))
}

// ---------------------------------------------------------------- the liquidation

fn liq_stated(l: &Liq) -> Vec<Arg> {
    vec![iv(l.side), iv(l.t0), iv(l.a[0]), iv(l.a[1]), iv(l.fee), iv(l.add)]
}

fn liq_live_obj(l: &OLive<LiqObj>) -> TObj {
    TObj::Liq(l.s)
}

/// `KpfTLiq.liquidate`: `liquidator` states that `side` is below its maintenance at the prices `a` of the time `t0`
/// and posts the bond. With `stated` absent the fee and the cure are the rule's (a position the rule does not
/// liquidate there is refused); given, they are stated as given, which a dispute tests.
#[allow(clippy::too_many_arguments)]
pub fn liquidate(lib: &[u8; 32], position: &OLive<ThinPosition>, script: &LibScript, side: i64, t0: i64, prices: [i64; 2], stated: Option<(i64, i64)>, liquidator: [u8; 32], p: Payer) -> Result<(OBuilt, LiqObj)> {
    let a = &position.s;
    let liq = match stated {
        None => a.liquidation(side, t0, prices, liquidator).ok_or_else(|| Error::Invalid("the rule does not liquidate this side at these prices (it has its maintenance there, or the other party lacks its own)".into()))?,
        Some((fee, add)) => a.liq_stated(side, t0, prices, fee, add, liquidator).ok_or_else(|| Error::Invalid("a liquidation states a fee of 0 to the pot and a cure above 0, for side a or b, at a valid signed price".into()))?,
    };
    let mut d = ODraft::new(p.rate, FeeMode::Relay);
    let mut args = head(0, a);
    args.extend(liq_stated(&liq));
    args.push(bv(liquidator.to_vec()));
    let (id, lid) = enter(&mut d, lib, position, TObj::ThinPosition(*a), script, "KpfTLiq", "liquidate", args, 0)?;
    let next = LiqObj { liq, state: LiqState::Claimed };
    d.out(position.value + liq.bond as u64, object_spk(lib, &TObj::Liq(next)), Some((0, id)), "liquidation", None);
    keep(&mut d, script, lid)?;
    d.fund(p.funds, &p.change_to);
    Ok((d.finish()?, next))
}

/// `KpfTLiq.late`: `ender` ends a liquidation that landed late or before its own time: the position again, half of the
/// liquidator's bond to `ender` (the last output), the other half left in the script's copy.
pub fn liq_late(lib: &[u8; 32], l: &OLive<LiqObj>, script: &LibScript, ender: [u8; 32], p: Payer) -> Result<(OBuilt, ThinPosition)> {
    let q = &l.s.liq;
    if l.s.state != LiqState::Claimed || q.in_time(l.daa) {
        return invalid("only a liquidation nobody disputed that landed later than lateDaa after its time, or before it, is ended as late");
    }
    let (rest, to_ender, stays) = q.late_pay(l.value as i64).ok_or_else(|| Error::Invalid("the liquidation holds less than its bond".into()))?;
    let mut d = ODraft::new(p.rate, FeeMode::Relay);
    let mut args = head(0, &q.position);
    args.extend(liq_stated(q));
    args.extend([iv(q.bond), bv(q.liquidator.to_vec()), bv(ender.to_vec())]);
    let (id, lid) = enter(&mut d, lib, l, liq_live_obj(l), script, "KpfTLiq", "late", args, 0)?;
    d.out(rest as u64, object_spk(lib, &TObj::ThinPosition(q.position)), Some((0, id)), "position", None);
    keep_with(&mut d, script, lid, stays)?;
    d.fund(p.funds, &p.change_to);
    if to_ender > 0 {
        d.last(to_ender, &ender, "half of the bond, to who ended the claim", &p.change_to);
    }
    Ok((d.finish()?, q.position))
}

/// `KpfTLiqSettle`: anyone settles a liquidation nobody cured, once it is a dispute period old: one nobody disputed that
/// landed in time, or a proved one. The liquidator has its fee and its bond (output 0), the other party the rest.
pub fn liq_settle(lib: &[u8; 32], l: &OLive<LiqObj>, script: &LibScript, p: Payer) -> Result<OBuilt> {
    let q = &l.s.liq;
    let proved = match l.s.state {
        LiqState::Claimed if q.in_time(l.daa) => 0,
        LiqState::Claimed => return invalid("the liquidation landed later than lateDaa after its time: it is ended as late, not settled"),
        LiqState::Proved => 1,
        LiqState::Disputed(_) => return invalid("the liquidation is disputed: its liquidator proves it, or it lapses"),
    };
    let (mine, rest) = q.settle_pay(l.value as i64);
    let w = q.position.dispute_daa as u64;
    let mut d = ODraft::new(p.rate, FeeMode::Relay);
    let mut args = head(w, &q.position);
    args.extend(liq_stated(q));
    args.extend([iv(q.bond), bv(q.liquidator.to_vec()), iv(proved)]);
    let (_, lid) = enter(&mut d, lib, l, liq_live_obj(l), script, "KpfTLiqSettle", "settle", args, w)?;
    if mine > 0 {
        d.payout(mine, &q.liquidator, "the liquidator's fee and bond");
        keep(&mut d, script, lid)?;
        d.fund(p.funds, &p.change_to);
    } else {
        d.fund(p.funds, &p.change_to);
        keep(&mut d, script, lid)?;
    }
    if rest > 0 {
        d.last(rest, &q.winner_key(), "the other party", &p.change_to);
    }
    d.finish()
}

/// `KpfTCure`: the side liquidated signs and adds what the claim asks: the position again with that margin, the
/// liquidator's bond back (the last output). Of a claim nobody disputed, once it is half a dispute period old; of a proved
/// one, at any time; a disputed one is not cured.
pub fn cure(lib: &[u8; 32], l: &OLive<LiqObj>, script: &LibScript, p: Payer) -> Result<(OBuilt, ThinPosition)> {
    let q = &l.s.liq;
    let age = l.s.cure_age().ok_or_else(|| Error::Invalid("the liquidation is disputed: its liquidator proves it, and then it is cured, or it lapses".into()))? as u64;
    let next = q.cured().ok_or_else(|| Error::Invalid("the cure would take the margin out of its range".into()))?;
    let rest = (l.value as i64).checked_sub(q.bond).filter(|v| *v >= 0).ok_or_else(|| Error::Invalid("the liquidation holds less than its bond".into()))?;
    let mut d = ODraft::new(p.rate, FeeMode::Relay);
    let mut args = head(age, &q.position);
    args.extend(liq_stated(q));
    args.extend([iv(q.bond), bv(q.liquidator.to_vec()), iv(l.s.state_no()), Arg::Sig(q.loser_key())]);
    let (id, lid) = enter(&mut d, lib, l, liq_live_obj(l), script, "KpfTCure", "cure", args, age)?;
    d.out((rest + q.add) as u64, object_spk(lib, &TObj::ThinPosition(next)), Some((0, id)), "position", None);
    keep(&mut d, script, lid)?;
    d.fund(p.funds, &p.change_to);
    if q.bond > 0 {
        d.last(q.bond, &q.liquidator, "the liquidator's bond", &p.change_to);
    }
    Ok((d.finish()?, next))
}

/// `KpfTLiqDispute.dispute`: `disputer` asks for the proof of a liquidation that landed in time, with a bond as large
/// as the liquidator's.
pub fn liq_dispute(lib: &[u8; 32], l: &OLive<LiqObj>, script: &LibScript, disputer: [u8; 32], p: Payer) -> Result<(OBuilt, LiqObj)> {
    let q = &l.s.liq;
    if l.s.state != LiqState::Claimed {
        return invalid("a liquidation is disputed once: this one is disputed or proved already");
    }
    if !q.in_time(l.daa) {
        return invalid("the liquidation landed later than lateDaa after its time: it is ended as late, not disputed");
    }
    if q.bond <= 0 {
        return invalid("a liquidation without a bond cannot be disputed");
    }
    let next = LiqObj { liq: *q, state: LiqState::Disputed(disputer) };
    let mut d = ODraft::new(p.rate, FeeMode::Relay);
    let mut args = head(0, &q.position);
    args.extend(liq_stated(q));
    args.extend([iv(q.bond), bv(q.liquidator.to_vec()), bv(disputer.to_vec())]);
    let (id, lid) = enter(&mut d, lib, l, liq_live_obj(l), script, "KpfTLiqDispute", "dispute", args, 0)?;
    d.out(l.value + q.bond as u64, object_spk(lib, &TObj::Liq(next)), Some((0, id)), "disputed liquidation", None);
    keep(&mut d, script, lid)?;
    d.fund(p.funds, &p.change_to);
    Ok((d.finish()?, next))
}

/// `KpfTLiqDispute.lapse`: anyone ends a disputed liquidation its liquidator did not prove within the dispute period: the
/// position again, the disputer its bond and half of the liquidator's (the last output), the other half left in the
/// script's copy.
pub fn liq_lapse(lib: &[u8; 32], l: &OLive<LiqObj>, script: &LibScript, p: Payer) -> Result<(OBuilt, ThinPosition)> {
    let q = &l.s.liq;
    let LiqState::Disputed(dkey) = l.s.state else { return invalid("only a disputed liquidation lapses") };
    let (rest, to_disputer, to_liquidator) = l.s.lapse_pay(l.value as i64).ok_or_else(|| Error::Invalid("the disputed liquidation holds less than its two bonds".into()))?;
    let w = q.position.dispute_daa as u64;
    let mut d = ODraft::new(p.rate, FeeMode::Relay);
    let mut args = head(w, &q.position);
    args.extend(liq_stated(q));
    args.extend([iv(q.bond), bv(q.liquidator.to_vec()), bv(dkey.to_vec())]);
    let (id, lid) = enter(&mut d, lib, l, liq_live_obj(l), script, "KpfTLiqDispute", "lapse", args, w)?;
    d.out(rest as u64, object_spk(lib, &TObj::ThinPosition(q.position)), Some((0, id)), "position", None);
    keep(&mut d, script, lid)?;
    d.fund(p.funds, &p.change_to);
    // The script reads the two payouts from the end: the liquidator's bond, then the disputer's.
    d.last(to_liquidator, &q.liquidator, "the liquidator's bond", &p.change_to);
    d.payout(to_disputer, &dkey, "the disputer's bond");
    Ok((d.finish()?, q.position))
}

// ---------------------------------------------------------------- the exit from a committee that stopped signing

fn exit_stated(q: &ExitClaim) -> Vec<Arg> {
    vec![iv(q.side), iv(q.since)]
}

/// The two payouts of a "no price" claim that is ended (as `bond_shared`).
fn exit_ended(d: &mut ODraft, q: &ExitClaim, ender: &[u8; 32], to_ender: i64, to_other: i64, p: Payer) {
    bond_shared(d, &q.other_key(), ender, to_ender, to_other, p);
}

/// `KpfTExit.exit`: the owner of `side` states that the committee signed no price of one of the position's markets
/// since the DAA `since`, and posts the bond. Settled at the entries after the position's exit time, unless somebody
/// shows the prices.
pub fn exit(lib: &[u8; 32], position: &OLive<ThinPosition>, script: &LibScript, side: i64, since: i64, p: Payer) -> Result<(OBuilt, ExitClaim)> {
    let a = &position.s;
    let q = a.exit(side, since).ok_or_else(|| Error::Invalid("an exit claim is of side a or b, since a valid DAA".into()))?;
    let mut d = ODraft::new(p.rate, FeeMode::Relay);
    let mut args = head(0, a);
    args.extend(exit_stated(&q));
    args.push(Arg::Sig(a.key_of(side).expect("a side")));
    let (id, lid) = enter(&mut d, lib, position, TObj::ThinPosition(*a), script, "KpfTExit", "exit", args, 0)?;
    d.out(position.value + q.bond as u64, object_spk(lib, &TObj::ExitClaim(q)), Some((0, id)), "exit claim", None);
    keep(&mut d, script, lid)?;
    d.fund(p.funds, &p.change_to);
    Ok((d.finish()?, q))
}

/// `KpfTExit.early`: `ender` ends a claim that landed before its own `since`: the position again, the bond shared.
pub fn exit_early(lib: &[u8; 32], l: &OLive<ExitClaim>, script: &LibScript, ender: [u8; 32], p: Payer) -> Result<(OBuilt, ThinPosition)> {
    let q = &l.s;
    if q.of_the_past(l.daa) {
        return invalid("the claim landed at or after its `since`: it is ended by the prices it denies, or settled");
    }
    let (rest, to_ender, to_other) = q.end_pay(l.value as i64).ok_or_else(|| Error::Invalid("the claim holds less than its bond".into()))?;
    let mut d = ODraft::new(p.rate, FeeMode::Relay);
    let mut args = head(0, &q.position);
    args.extend(exit_stated(q));
    args.extend([iv(q.bond), bv(ender.to_vec())]);
    let (id, lid) = enter(&mut d, lib, l, TObj::ExitClaim(*q), script, "KpfTExit", "early", args, 0)?;
    d.out(rest as u64, object_spk(lib, &TObj::ThinPosition(q.position)), Some((0, id)), "position", None);
    keep(&mut d, script, lid)?;
    d.fund(p.funds, &p.change_to);
    exit_ended(&mut d, q, &ender, to_ender, to_other, p);
    Ok((d.finish()?, q.position))
}

/// `KpfTExitEnd`: anyone settles a "no price" claim nobody ended, once it is as old as the position's exit time:
/// each party its margin.
pub fn exit_settle(lib: &[u8; 32], l: &OLive<ExitClaim>, script: &LibScript, p: Payer) -> Result<OBuilt> {
    let q = &l.s;
    if !q.of_the_past(l.daa) {
        return invalid("the claim landed before its own `since`: it is ended, not settled");
    }
    let w = q.position.exit_daa() as u64;
    let (pa, pb) = q.settle_pay(l.value as i64);
    let mut d = ODraft::new(p.rate, FeeMode::Relay);
    let mut args = head(w, &q.position);
    args.extend(exit_stated(q));
    args.push(iv(q.bond));
    let (_, lid) = enter(&mut d, lib, l, TObj::ExitClaim(*q), script, "KpfTExitEnd", "settle", args, w)?;
    pay_out(&mut d, script, lid, &q.position, pa, pb, p)?;
    d.finish()
}

/// `KpfTExitRefute`: `ender` ends a "no price" claim with the prices it denies: an epoch table of each leg's committee spent
/// by its attest for a signed price at or after the claim's `since` (the signed prices may differ a leg). The position again, the bond
/// shared by `ender` and the party the claim was made against.
pub fn exit_refute(lib: &[u8; 32], l: &OLive<ExitClaim>, script: &LibScript, t1: Attested, t2: Option<Attested>, ender: [u8; 32], p: Payer) -> Result<(OBuilt, ThinPosition)> {
    exit_refute_with(lib, l, script, t1, t2, ender, p, true)
}

/// `quiet_refute` without the tool's own check of the signed prices' time (as `prove_with`).
#[doc(hidden)]
#[allow(clippy::too_many_arguments)]
pub fn exit_refute_with(lib: &[u8; 32], l: &OLive<ExitClaim>, script: &LibScript, t1: Attested, t2: Option<Attested>, ender: [u8; 32], p: Payer, checked: bool) -> Result<(OBuilt, ThinPosition)> {
    let q = &l.s;
    let a = &q.position;
    if checked && [Some(t1), t2].into_iter().flatten().any(|(_, att)| att.t0 < q.since) {
        return invalid(format!("a signed price older than the claim's `since` ({}) does not answer it", q.since));
    }
    let (rest, to_ender, to_other) = q.end_pay(l.value as i64).ok_or_else(|| Error::Invalid("the claim holds less than its bond".into()))?;
    let mut probe = ODraft::new(p.rate, FeeMode::Relay);
    let (who, _) = ticks_in(&mut probe, a, [None, None], t1, t2)?;
    let (x1, x2) = (t1.1, t2.map(|t| t.1));
    let mut args = vec![bv(who), bv(sm8(0).to_vec()), iv(pinned::kit().object_len() as i64), bv(a.fixed()), bv(a.moving())];
    args.extend(exit_stated(q));
    args.extend([iv(q.bond), iv(x1.t0), iv(x1.p), iv(x2.map_or(0, |x| x.t0)), iv(x2.map_or(0, |x| x.p)), bv(ender.to_vec())]);
    let mut d = ODraft::new(p.rate, FeeMode::Relay);
    let (id, lid) = enter(&mut d, lib, l, TObj::ExitClaim(*q), script, "KpfTExitRefute", "refute", args, 0)?;
    let (_, rids) = ticks_in(&mut d, a, [None, None], t1, t2)?;
    d.out(rest as u64, object_spk(lib, &TObj::ThinPosition(*a)), Some((0, id)), "position", None);
    keep(&mut d, script, lid)?;
    epoch_tables_out(&mut d, t1, t2, &rids);
    d.fund(p.funds, &p.change_to);
    exit_ended(&mut d, q, &ender, to_ender, to_other, p);
    Ok((d.finish()?, *a))
}

// ---------------------------------------------------------------- orders between users

fn order_args(o: &Order) -> Vec<Arg> {
    vec![bv(o.owner.to_vec()), iv(o.size), iv(o.limit), iv(o.margin), iv(o.tip), iv(o.expiry), iv(o.min_fill), iv(o.min_counter)]
}

/// An order placed in the library `lib`: output 0, under a covenant id of its own, holding its margin and its tip.
/// The payer's first input authorizes it.
pub fn order_place(lib: &[u8; 32], anchor: &Anchor, script: &LibScript, o: &Order, p: Payer) -> Result<OBuilt> {
    o.check()?;
    if o.value() < ORDER_MIN {
        return invalid("an order holds at least 0.2 KAS of margin and tip");
    }
    if p.funds.is_empty() {
        return invalid("an order needs a funding input");
    }
    let mut d = ODraft::new(p.rate, FeeMode::Relay);
    let mut args = vec![bv(vec![0; 24]), bv(sm8(0).to_vec()), iv(pinned::kit().object_len() as i64), bv(o.tpl.to_vec()), bv(o.owner.to_vec())];
    args.extend([o.dir, o.size, o.limit, o.margin, o.tip, o.expiry, o.min_fill, o.min_counter].map(iv));
    args.push(Arg::Sig(o.owner));
    enters(&mut d, lib, anchor, script, "KpfTPlace", "place", args, TObj::Order(*o), o.value() as u64)?;
    d.fund(p.funds, &p.change_to);
    d.finish()
}

/// `KpfTMatch`: whoever pays for this transaction matches a long order (input 0) and a short one (input 1) of the
/// template `tpl` and of one registry for `n` units at the price `x`; the script is input 2. Output 0 is the position; what
/// is left of each order is written after it (the long's first); the two tips' shares stay in the payer's change.
pub fn order_match(lib: &[u8; 32], tpl: &Template, long: &OLive<Order>, short: &OLive<Order>, script: &LibScript, n: i64, x: i64, p: Payer) -> Result<(OBuilt, Matched)> {
    let m = match_orders(tpl, &long.s, long.value as i64, &short.s, short.value as i64, n, x)?;
    let idl = match (long.id, short.id) {
        (Some(a), Some(b)) if a == b => a,
        _ => return invalid("the two orders are not of one registry: one of them did not enter it through an anchor"),
    };
    let ids = idl;
    if script.s != "KpfTMatch" || script.id.map(|h| h.as_bytes()) != Some(*lib) {
        return invalid("the script given is not a copy of KpfTMatch in the orders' library");
    }
    let lid = Hash::from_bytes(*lib);
    let mut d = ODraft::new(p.rate, FeeMode::Relay);
    d.contract(long, OWhich::T(SLOT), TObj::Order(long.s).script(lib), "go", vec![iv(2), iv(0)], "long order", 0);
    d.contract(short, OWhich::T(SLOT), TObj::Order(short.s).script(lib), "go", vec![iv(2), iv(1)], "short order", 0);
    let who: Vec<u8> = [0i64, 1, 1].iter().flat_map(|w| sm8(*w)).collect();
    let mut args = vec![bv(who), bv(sm8(0).to_vec()), iv(pinned::kit().object_len() as i64), bv(tpl.bytes())];
    args.extend(order_args(&long.s));
    args.extend(order_args(&short.s));
    args.extend([iv(n), iv(x)]);
    let code = script_of("KpfTMatch")?.to_vec();
    d.input(script.op, kaspa_consensus_core::tx::UtxoEntry::new(script.value, pay_to_script_hash_script(&code), script.daa, false, script.id), OPlan::Contract { which: OWhich::T("KpfTMatch"), redeem: code, entry: "match", args }, "KpfTMatch", 0);
    // Output 0: the position. Output 1: what rests of the long order (the second output of its id), else what rests of
    // the short one, else the change. Output 2: the script.
    d.out((m.position.x.a_margin + m.position.x.b_margin) as u64, object_spk(lib, &TObj::ThinPosition(m.position)), Some((0, idl)), "position", None);
    let rests = |d: &mut ODraft, r: &Rest, auth: u16, id: Hash, label: &str| {
        if let Rest::Order(o, v) = r {
            d.out(*v as u64, object_spk(lib, &TObj::Order(*o)), Some((auth, id)), label, None);
        }
    };
    let (long_rests, short_rests) = (matches!(m.long, Rest::Order(..)), matches!(m.short, Rest::Order(..)));
    let mut funded = false;
    if long_rests {
        rests(&mut d, &m.long, 0, idl, "what rests of the long order");
    } else if short_rests {
        rests(&mut d, &m.short, 1, ids, "what rests of the short order");
    } else {
        d.fund(p.funds, &p.change_to);
        funded = true;
    }
    d.out(script.value + ORACLE_FEE as u64, script_spk("KpfTMatch")?, Some((2, lid)), "KpfTMatch", None);
    if long_rests && short_rests {
        rests(&mut d, &m.short, 1, ids, "what rests of the short order");
    }
    if !funded {
        d.fund(p.funds, &p.change_to);
    }
    // The tips' shares are written nowhere: the payer's change has them.
    Ok((d.finish()?, m))
}

fn order_end(lib: &[u8; 32], order: &OLive<Order>, script: &LibScript, signed: bool, p: Payer) -> Result<OBuilt> {
    let o = &order.s;
    let mut d = ODraft::new(p.rate, FeeMode::Relay);
    let mut args = vec![bv(vec![0; 24]), bv(sm8(0).to_vec()), iv(pinned::kit().object_len() as i64), bv(o.tpl.to_vec()), bv(o.owner.to_vec()), iv(o.dir), iv(o.size), iv(o.limit), iv(o.margin), iv(o.tip), iv(o.expiry), iv(o.min_fill), iv(o.min_counter)];
    if signed {
        args.push(Arg::Sig(o.owner));
    } else {
        d.lock(o.expiry as u64);
    }
    let (_, lid) = enter(&mut d, lib, order, TObj::Order(*o), script, "KpfTCancel", if signed { "cancel" } else { "expire" }, args, 0)?;
    d.payout(order.value as i64, &o.owner, "the order, back to its owner");
    keep(&mut d, script, lid)?;
    d.fund(p.funds, &p.change_to);
    d.finish()
}

/// `KpfTCancel.cancel`: the owner takes its order back (its key signs).
pub fn order_cancel(lib: &[u8; 32], order: &OLive<Order>, script: &LibScript, p: Payer) -> Result<OBuilt> {
    order_end(lib, order, script, true, p)
}

/// `KpfTCancel.expire`: anyone returns an order to its owner from its expiry on (the lock time proves the DAA).
pub fn order_expire(lib: &[u8; 32], order: &OLive<Order>, script: &LibScript, p: Payer) -> Result<OBuilt> {
    order_end(lib, order, script, false, p)
}

// ---------------------------------------------------------------- two positions into one

/// `KpfTMerge`: whoever pays for this transaction merges two positions of the same two parties and of one registry (inputs 0 and 1; the
/// script is input 2). Output 0 is the one position, under the first's covenant id, holding what the two held less
/// `MERGE_TIP`, which the payer's change takes.
pub fn merge(lib: &[u8; 32], first: &OLive<ThinPosition>, second: &OLive<ThinPosition>, script: &LibScript, p: Payer) -> Result<(OBuilt, ThinPosition)> {
    let out = merged(&first.s, &second.s)?;
    let id1 = match (first.id, second.id) {
        (Some(a), Some(b)) if a == b => a,
        _ => return invalid("the two positions are not of one registry: one of them was not opened or matched in it"),
    };
    if first.op == second.op {
        return invalid("a position is not merged with itself");
    }
    if script.s != "KpfTMerge" || script.id.map(|h| h.as_bytes()) != Some(*lib) {
        return invalid("the script given is not a copy of KpfTMerge in the positions' library");
    }
    let held = first.value as i64 + second.value as i64;
    if held < MERGE_TIP || held - MERGE_TIP < out.pot() {
        return invalid("the two positions hold less than their margins");
    }
    let lid = Hash::from_bytes(*lib);
    let mut d = ODraft::new(p.rate, FeeMode::Relay);
    d.contract(first, OWhich::T(SLOT), TObj::ThinPosition(first.s).script(lib), "go", vec![iv(2), iv(0)], "first position", 0);
    d.contract(second, OWhich::T(SLOT), TObj::ThinPosition(second.s).script(lib), "go", vec![iv(2), iv(1)], "second position", 0);
    let who: Vec<u8> = [0i64, 1, 1].iter().flat_map(|w| sm8(*w)).collect();
    let l2 = &second.s.x.legs[0];
    let args = vec![bv(who), bv(sm8(0).to_vec()), iv(pinned::kit().object_len() as i64), bv(first.s.fixed()), bv(first.s.moving()), iv(l2.size), iv(l2.entry), iv(second.s.x.a_margin), iv(second.s.x.b_margin), iv(second.s.a_min_counter), iv(second.s.b_min_counter)];
    let code = script_of("KpfTMerge")?.to_vec();
    d.input(script.op, kaspa_consensus_core::tx::UtxoEntry::new(script.value, pay_to_script_hash_script(&code), script.daa, false, script.id), OPlan::Contract { which: OWhich::T("KpfTMerge"), redeem: code, entry: "merge", args }, "KpfTMerge", 0);
    d.out((held - MERGE_TIP) as u64, object_spk(lib, &TObj::ThinPosition(out)), Some((0, id1)), "position", None);
    d.fund(p.funds, &p.change_to);
    d.out(script.value + ORACLE_FEE as u64, script_spk("KpfTMerge")?, Some((2, lid)), "KpfTMerge", None);
    Ok((d.finish()?, out))
}

// ---------------------------------------------------------------- a user leaves two positions

/// `KpfTNovate`: whoever pays for this transaction takes a user out of two positions of one registry that cancel each other: `x`, in
/// which it is long (its A; input 0), and `y`, in which it is short (its B; input 1); the script is input 2. The
/// positions written (the two it faced against each other, and what is left of the larger position) are outputs 0 and
/// 1, with their places returned; the user's own is the last output.
pub fn novate(lib: &[u8; 32], x: &OLive<ThinPosition>, y: &OLive<ThinPosition>, script: &LibScript, p: Payer) -> Result<(OBuilt, Novation, Vec<(usize, ThinPosition)>)> {
    novate_with(lib, x, y, script, p, true)
}

/// `KpfTReplace`: whoever pays for this transaction matches two orders of a registry into a position of it: the
/// party `side` of `x` leaves by its own order the other way, and the owner of the other order takes its place, in one
/// transaction where a match and a novation were two. The tips' shares of the two orders are the payer's.
#[allow(clippy::too_many_arguments)]
pub fn replace(lib: &[u8; 32], x: &OLive<ThinPosition>, long: &OLive<Order>, short: &OLive<Order>, script: &LibScript, n: i64, price: i64, side: i64, p: Payer) -> Result<(OBuilt, crate::thin::Replaced)> {
    replace_with(lib, x, long, short, script, n, price, side, p, true)
}

/// As `replace`; `rules: false` builds what the script must refuse (a test's).
#[doc(hidden)]
#[allow(clippy::too_many_arguments)]
pub fn replace_with(lib: &[u8; 32], x: &OLive<ThinPosition>, long: &OLive<Order>, short: &OLive<Order>, script: &LibScript, n: i64, price: i64, side: i64, p: Payer, rules: bool) -> Result<(OBuilt, crate::thin::Replaced)> {
    let r = crate::thin::replaced(&x.s, x.value as i64, &long.s, long.value as i64, &short.s, short.value as i64, n, price, side, rules)?;
    let id = match (x.id, long.id, short.id) {
        (Some(a), Some(b), Some(c)) if a == b && b == c => a,
        _ => return invalid("the position and the two orders are not of one registry"),
    };
    if script.s != "KpfTReplace" || script.id.map(|h| h.as_bytes()) != Some(*lib) {
        return invalid("the script given is not a copy of KpfTReplace in the position's library");
    }
    let lid = Hash::from_bytes(*lib);
    let mut d = ODraft::new(p.rate, FeeMode::Relay);
    d.contract(x, OWhich::T(SLOT), TObj::ThinPosition(x.s).script(lib), "go", vec![iv(3), iv(0)], "the position", 0);
    d.contract(long, OWhich::T(SLOT), TObj::Order(long.s).script(lib), "go", vec![iv(3), iv(1)], "long order", 0);
    d.contract(short, OWhich::T(SLOT), TObj::Order(short.s).script(lib), "go", vec![iv(3), iv(2)], "short order", 0);
    let who: Vec<u8> = [0i64, 1, 2].iter().flat_map(|w| sm8(*w)).collect();
    let mut args = vec![bv(who), bv(sm8(0).to_vec()), iv(pinned::kit().object_len() as i64), bv(x.s.fixed()), bv(x.s.moving())];
    args.extend(order_args(&long.s));
    args.extend(order_args(&short.s));
    args.extend([iv(n), iv(price), iv(side)]);
    let code = script_of("KpfTReplace")?.to_vec();
    d.input(script.op, kaspa_consensus_core::tx::UtxoEntry::new(script.value, pay_to_script_hash_script(&code), script.daa, false, script.id), OPlan::Contract { which: OWhich::T("KpfTReplace"), redeem: code, entry: "replace", args }, "KpfTReplace", 0);
    // Under the registry's id, in this order: what is left of the position, the new position, what rests of the long
    // order, what rests of the short one. The script is input 3 and goes on at output 3.
    let mut objs: Vec<(TObj, i64, u16, &str)> = vec![];
    if let Some((a, v)) = r.rest {
        objs.push((TObj::ThinPosition(a), v, 0, "what is left of the position"));
    }
    if let Some((a, v)) = r.z {
        objs.push((TObj::ThinPosition(a), v, 0, "the position, the newcomer in the leaver's place"));
    }
    if let Rest::Order(o, v) = r.long {
        objs.push((TObj::Order(o), v, 1, "what rests of the long order"));
    }
    if let Rest::Order(o, v) = r.short {
        objs.push((TObj::Order(o), v, 2, "what rests of the short order"));
    }
    let mut funded = false;
    for k in 0..3 {
        if let Some((o, v, auth, label)) = objs.get(k) {
            d.out(*v as u64, object_spk(lib, o), Some((*auth, id)), label, None);
        } else if !funded {
            d.fund(p.funds, &p.change_to);
            funded = true;
        } else {
            d.plain(100_000_000, &p.change_to, "filler");
        }
    }
    d.out(script.value + ORACLE_FEE as u64, script_spk("KpfTReplace")?, Some((3, lid)), "KpfTReplace", None);
    if let Some((o, v, auth, label)) = objs.get(3) {
        d.out(*v as u64, object_spk(lib, o), Some((*auth, id)), label, None);
    }
    if !funded {
        d.fund(p.funds, &p.change_to);
    }
    // From the end: the user that leaves (last); when the newcomer is the one that stays, its own the place before.
    if r.to_stayer > 0 {
        d.last(r.to_stayer, &r.stayer, "the one that stays, paid", &p.change_to);
        if r.to_leaver > 0 {
            d.payout(r.to_leaver, &r.leaver, "the user that leaves");
        } else {
            d.plain(100_000_000, &p.change_to, "filler");
        }
    } else if r.to_leaver > 0 {
        d.last(r.to_leaver, &r.leaver, "the user that leaves", &p.change_to);
    }
    // The tips' shares are written nowhere: the payer's change has them.
    Ok((d.finish()?, r))
}

/// As `novate`; `rules: false` builds what the script must refuse (a test's).
pub fn novate_with(lib: &[u8; 32], x: &OLive<ThinPosition>, y: &OLive<ThinPosition>, script: &LibScript, p: Payer, rules: bool) -> Result<(OBuilt, Novation, Vec<(usize, ThinPosition)>)> {
    let nv = novated(&x.s, x.value as i64, &y.s, y.value as i64, rules)?;
    let id = match (x.id, y.id) {
        (Some(a), Some(b)) if a == b => a,
        _ => return invalid("the two positions are not of one registry: one of them was not opened or matched in it"),
    };
    if script.s != "KpfTNovate" || script.id.map(|h| h.as_bytes()) != Some(*lib) {
        return invalid("the script given is not a copy of KpfTNovate in the positions' library");
    }
    let lid = Hash::from_bytes(*lib);
    let mut d = ODraft::new(p.rate, FeeMode::Relay);
    d.contract(x, OWhich::T(SLOT), TObj::ThinPosition(x.s).script(lib), "go", vec![iv(2), iv(0)], "the position the user is long in", 0);
    d.contract(y, OWhich::T(SLOT), TObj::ThinPosition(y.s).script(lib), "go", vec![iv(2), iv(1)], "the position the user is short in", 0);
    let who: Vec<u8> = [0i64, 1, 1].iter().flat_map(|w| sm8(*w)).collect();
    let ly = &y.s.x.legs[0];
    let args = vec![
        bv(who),
        bv(sm8(0).to_vec()),
        iv(pinned::kit().object_len() as i64),
        bv(x.s.fixed()),
        bv(x.s.moving()),
        bv(y.s.x.a_key.to_vec()),
        iv(ly.size),
        iv(ly.entry),
        iv(y.s.x.a_margin),
        iv(y.s.x.b_margin),
        iv(y.s.a_min_counter),
        iv(y.s.b_min_counter),
    ];
    let code = script_of("KpfTNovate")?.to_vec();
    d.input(script.op, kaspa_consensus_core::tx::UtxoEntry::new(script.value, pay_to_script_hash_script(&code), script.daa, false, script.id), OPlan::Contract { which: OWhich::T("KpfTNovate"), redeem: code, entry: "novate", args }, "KpfTNovate", 0);
    // Under the registry's id, in this order: what is left of X, the new position, what is left of Y.
    let mut objs: Vec<(ThinPosition, i64, u16, Hash, &str)> = vec![];
    if let Some((a, v)) = nv.rest_x {
        objs.push((a, v, 0, id, "what is left of the first position"));
    }
    if let Some((a, v)) = nv.z {
        objs.push((a, v, 0, id, "the position of the two that stay"));
    }
    if let Some((a, v)) = nv.rest_y {
        objs.push((a, v, 1, id, "what is left of the second position"));
    }
    let mut made = vec![];
    let mut funded = false;
    for k in 0..2 {
        if let Some((a, v, auth, id, label)) = objs.get(k) {
            let i = d.out(*v as u64, object_spk(lib, &TObj::ThinPosition(*a)), Some((*auth, *id)), label, None);
            made.push((i, *a));
        } else if !funded {
            d.fund(p.funds, &p.change_to);
            funded = true;
        } else {
            d.plain(100_000_000, &p.change_to, "filler");
        }
    }
    d.out(script.value + ORACLE_FEE as u64, script_spk("KpfTNovate")?, Some((2, lid)), "KpfTNovate", None);
    if !funded {
        d.fund(p.funds, &p.change_to);
    }
    // From the end: the user that leaves (last); when the two that stay are one user, its own two places before.
    if nv.to_stayer > 0 {
        d.last(nv.to_stayer, &x.s.x.b_key, "the one that stays, paid", &p.change_to);
        d.plain(100_000_000, &p.change_to, "filler");
        if nv.to_leaver > 0 {
            d.payout(nv.to_leaver, &x.s.x.a_key, "the user that leaves");
        } else {
            d.plain(100_000_000, &p.change_to, "filler");
        }
    } else if nv.to_leaver > 0 {
        d.last(nv.to_leaver, &x.s.x.a_key, "the user that leaves", &p.change_to);
    }
    Ok((d.finish()?, nv, made))
}

// ---------------------------------------------------------------- two markets into one position

/// `KpfTJoin`: the two users sign, and whoever pays for this transaction joins their two positions, of one registry and of two
/// markets (inputs 0 and 1; the script is input 2). Output 0 is the cross position, holding what the two held less
/// `MERGE_TIP`, which the payer's change takes.
pub fn join(lib: &[u8; 32], first: &OLive<ThinPosition>, second: &OLive<ThinPosition>, script: &LibScript, p: Payer) -> Result<(OBuilt, ThinPosition)> {
    let out = joined(&first.s, &second.s)?;
    let id = match (first.id, second.id) {
        (Some(a), Some(b)) if a == b => a,
        _ => return invalid("the two positions are not of one registry: one of them was not opened or matched in it"),
    };
    if script.s != "KpfTJoin" || script.id.map(|h| h.as_bytes()) != Some(*lib) {
        return invalid("the script given is not a copy of KpfTJoin in the positions' library");
    }
    let held = first.value as i64 + second.value as i64;
    if held < MERGE_TIP || held - MERGE_TIP < out.pot() {
        return invalid("the two positions hold less than their margins");
    }
    let lid = Hash::from_bytes(*lib);
    let mut d = ODraft::new(p.rate, FeeMode::Relay);
    d.contract(first, OWhich::T(SLOT), TObj::ThinPosition(first.s).script(lib), "go", vec![iv(2), iv(0)], "first position", 0);
    d.contract(second, OWhich::T(SLOT), TObj::ThinPosition(second.s).script(lib), "go", vec![iv(2), iv(1)], "second position", 0);
    let who: Vec<u8> = [0i64, 1, 1].iter().flat_map(|w| sm8(*w)).collect();
    let turned = first.s.x.a_key != second.s.x.a_key;
    let leg = second.s.fixed()[90..201].to_vec();
    let args = vec![
        bv(who),
        bv(sm8(0).to_vec()),
        iv(pinned::kit().object_len() as i64),
        bv(first.s.fixed()),
        bv(first.s.moving()),
        bv(leg),
        iv(turned as i64),
        iv(second.s.x.a_margin),
        iv(second.s.x.b_margin),
        iv(second.s.a_min_counter),
        iv(second.s.b_min_counter),
        Arg::Sig(first.s.x.a_key),
        Arg::Sig(first.s.x.b_key),
    ];
    let code = script_of("KpfTJoin")?.to_vec();
    d.input(script.op, kaspa_consensus_core::tx::UtxoEntry::new(script.value, pay_to_script_hash_script(&code), script.daa, false, script.id), OPlan::Contract { which: OWhich::T("KpfTJoin"), redeem: code, entry: "join", args }, "KpfTJoin", 0);
    d.out((held - MERGE_TIP) as u64, object_spk(lib, &TObj::ThinPosition(out)), Some((0, id)), "position", None);
    d.fund(p.funds, &p.change_to);
    d.out(script.value + ORACLE_FEE as u64, script_spk("KpfTJoin")?, Some((2, lid)), "KpfTJoin", None);
    Ok((d.finish()?, out))
}

// ---------------------------------------------------------------- one side of a position of two legs

/// `KpfTTurn`: the same position written the other way round (`users`: its two users change places; else its two legs
/// do). Anyone, once the position is `TURN_AGE` old.
pub fn turn(lib: &[u8; 32], position: &OLive<ThinPosition>, script: &LibScript, users: bool, p: Payer) -> Result<(OBuilt, ThinPosition)> {
    let out = if users { turned_users(&position.s) } else { turned_legs(&position.s)? };
    let age = crate::thin::TURN_AGE;
    let args = vec![bv(vec![0; 24]), bv(sm8(age as i64).to_vec()), iv(pinned::kit().object_len() as i64), bv(position.s.fixed()), bv(position.s.moving()), iv(if users { 1 } else { 2 })];
    let mut d = ODraft::new(p.rate, FeeMode::Relay);
    let (id, lid) = enter(&mut d, lib, position, TObj::ThinPosition(position.s), script, "KpfTTurn", "turn", args, age)?;
    d.out(position.value, object_spk(lib, &TObj::ThinPosition(out)), Some((0, id)), "position", None);
    keep(&mut d, script, lid)?;
    d.fund(p.funds, &p.change_to);
    Ok((d.finish()?, out))
}

/// The two inputs and the script's of an operation on two positions of one registry: `x` shown whole, then `more`.
fn two_positions(d: &mut ODraft, lib: &[u8; 32], x: &OLive<ThinPosition>, y: &OLive<ThinPosition>, script: &LibScript, name: &'static str, entry: &'static str, more: Vec<Arg>) -> Result<(Hash, Hash)> {
    let id = match (x.id, y.id) {
        (Some(a), Some(b)) if a == b => a,
        _ => return invalid("the two positions are not of one registry: one of them was not opened or matched in it"),
    };
    if x.op == y.op {
        return invalid("a position is not put together with itself");
    }
    if script.s != name || script.id.map(|h| h.as_bytes()) != Some(*lib) {
        return invalid(format!("the script given is not a copy of {name} in the positions' library"));
    }
    d.contract(x, OWhich::T(SLOT), TObj::ThinPosition(x.s).script(lib), "go", vec![iv(2), iv(0)], "first position", 0);
    d.contract(y, OWhich::T(SLOT), TObj::ThinPosition(y.s).script(lib), "go", vec![iv(2), iv(1)], "second position", 0);
    let who: Vec<u8> = [0i64, 1, 1].iter().flat_map(|w| sm8(*w)).collect();
    let mut args = vec![bv(who), bv(sm8(0).to_vec()), iv(pinned::kit().object_len() as i64), bv(x.s.fixed()), bv(x.s.moving())];
    args.extend(more);
    let code = script_of(name)?.to_vec();
    d.input(script.op, kaspa_consensus_core::tx::UtxoEntry::new(script.value, pay_to_script_hash_script(&code), script.daa, false, script.id), OPlan::Contract { which: OWhich::T(name), redeem: code, entry, args }, name, 0);
    Ok((id, Hash::from_bytes(*lib)))
}

/// `KpfTFold`: whoever pays for this transaction folds the position `y` into the first leg of `x` (the same two users,
/// one registry). Output 0 is the position after, holding what the two held less `MERGE_TIP`.
pub fn fold(lib: &[u8; 32], x: &OLive<ThinPosition>, y: &OLive<ThinPosition>, script: &LibScript, p: Payer) -> Result<(OBuilt, ThinPosition)> {
    let out = folded(&x.s, &y.s)?;
    let held = x.value as i64 + y.value as i64;
    if held < MERGE_TIP || held - MERGE_TIP < out.pot() {
        return invalid("the two positions hold less than their margins");
    }
    let turned = x.s.x.a_key != y.s.x.a_key;
    let ly = &y.s.x.legs[0];
    let more = vec![iv(turned as i64), iv(ly.size), iv(ly.entry), iv(y.s.x.a_margin), iv(y.s.x.b_margin), iv(y.s.a_min_counter), iv(y.s.b_min_counter)];
    let mut d = ODraft::new(p.rate, FeeMode::Relay);
    let (id, lid) = two_positions(&mut d, lib, x, y, script, "KpfTFold", "fold", more)?;
    d.out((held - MERGE_TIP) as u64, object_spk(lib, &TObj::ThinPosition(out)), Some((0, id)), "position", None);
    d.fund(p.funds, &p.change_to);
    d.out(script.value + ORACLE_FEE as u64, script_spk("KpfTFold")?, Some((2, lid)), "KpfTFold", None);
    Ok((d.finish()?, out))
}

/// `KpfTLeave`: the two users of `x` sign, and whoever pays for this transaction takes the first leg of `x` (two legs;
/// its A the user that sells) to the third user of `y`. Output 0 is `x` after, output 1 the position of the two that face each other, then what is
/// left of `y`; the user's margin in `y` is the last output.
pub fn leave(lib: &[u8; 32], x: &OLive<ThinPosition>, y: &OLive<ThinPosition>, script: &LibScript, p: Payer) -> Result<(OBuilt, Leaving)> {
    leave_with(lib, x, y, script, p, true)
}

/// As `leave`; `rules: false` builds what the script must refuse (a test's).
pub fn leave_with(lib: &[u8; 32], x: &OLive<ThinPosition>, y: &OLive<ThinPosition>, script: &LibScript, p: Payer, rules: bool) -> Result<(OBuilt, Leaving)> {
    let lv = left(&x.s, x.value as i64, &y.s, y.value as i64, rules)?;
    let ly = &y.s.x.legs[0];
    let third = if x.s.x.legs[0].dir == crate::state::LONG { y.s.x.a_key } else { y.s.x.b_key };
    let more = vec![bv(third.to_vec()), iv(ly.size), iv(ly.entry), iv(y.s.x.a_margin), iv(y.s.x.b_margin), iv(y.s.a_min_counter), iv(y.s.b_min_counter), Arg::Sig(x.s.x.a_key), Arg::Sig(x.s.x.b_key)];
    let mut d = ODraft::new(p.rate, FeeMode::Relay);
    let (id, lid) = two_positions(&mut d, lib, x, y, script, "KpfTLeave", "leave", more)?;
    d.out(lv.x_after.1 as u64, object_spk(lib, &TObj::ThinPosition(lv.x_after.0)), Some((0, id)), "the position after", None);
    d.out(lv.z.1 as u64, object_spk(lib, &TObj::ThinPosition(lv.z.0)), Some((0, id)), "the position of the two that face each other", None);
    d.out(script.value + ORACLE_FEE as u64, script_spk("KpfTLeave")?, Some((2, lid)), "KpfTLeave", None);
    if let Some((r, v)) = lv.rest_y {
        d.out(v as u64, object_spk(lib, &TObj::ThinPosition(r)), Some((1, id)), "what is left of the second position", None);
    }
    d.fund(p.funds, &p.change_to);
    if lv.to_leaver > 0 {
        d.last(lv.to_leaver, &x.s.x.a_key, "the user that sold the leg", &p.change_to);
    }
    Ok((d.finish()?, lv))
}

// ---------------------------------------------------------------- the oracle fees

fn collector(script: &LibScript, name: &'static str, lib: &[u8; 32], fee_pool: &FeePool) -> Result<Hash> {
    if script.s != name || script.id.map(|h| h.as_bytes()) != Some(*lib) {
        return invalid(format!("the script given is not a copy of {name} in this library"));
    }
    if fee_pool.id.map(|h| h.as_bytes()) != Some(*lib) {
        return invalid("the fee pool given is not this library's");
    }
    Ok(Hash::from_bytes(*lib))
}

/// Inputs 0 and 1 of a collection: the fee pool and a copy of the collecting script, whose arguments begin with the
/// places, the age, the length of the fee pool's script and the committee.
fn fee_pool_in(d: &mut ODraft, fee_pool: &FeePool, script: &LibScript, name: &'static str, entry: &'static str, who: [i64; 3], more: Vec<Arg>) -> Result<()> {
    let redeem = fee_pool.s.script();
    let mut args = vec![bv(who.iter().flat_map(|w| sm8(*w)).collect()), bv(sm8(0).to_vec()), iv(redeem.len() as i64), bv(fee_pool.s.committee.to_vec()), iv(fee_pool.s.floor)];
    args.extend(more);
    d.contract(fee_pool, OWhich::T(FEE_POOL), redeem, "go", vec![iv(1), iv(0)], "fee pool", 0);
    let code = script_of(name)?.to_vec();
    d.input(script.op, kaspa_consensus_core::tx::UtxoEntry::new(script.value, pay_to_script_hash_script(&code), script.daa, false, script.id), OPlan::Contract { which: OWhich::T(name), redeem: code, entry, args }, name, 0);
    Ok(())
}

/// `KpfFeeSweep`: what gathered in `copy` above its floor moves to the fee pool, less the sender's part (which its change
/// takes). Returns what moved and what of it reached the fee pool.
pub fn sweep(lib: &[u8; 32], fee_pool: &FeePool, script: &LibScript, copy: &LibScript, p: Payer) -> Result<(OBuilt, i64, i64)> {
    let lid = collector(script, "KpfFeeSweep", lib, fee_pool)?;
    if copy.id.map(|h| h.as_bytes()) != Some(*lib) || copy.op == script.op {
        return invalid("the copy to sweep is another copy of a script of this library");
    }
    if COLLECTORS.contains(&copy.s) {
        return invalid("a copy of a script that collects takes no oracle fees: there is nothing in it to sweep");
    }
    let (moved, to_fee_pool) = crate::thin::swept(copy.value as i64, fee_pool.s.floor).ok_or_else(|| Error::Invalid(format!("the copy holds less than {} sompi above its floor: nothing to sweep yet", crate::thin::SWEEP_MIN)))?;
    let mut d = ODraft::new(p.rate, FeeMode::Relay);
    fee_pool_in(&mut d, fee_pool, script, "KpfFeeSweep", "sweep", [0, 2, 2], vec![])?;
    let code = script_of(copy.s)?.to_vec();
    d.input(copy.op, kaspa_consensus_core::tx::UtxoEntry::new(copy.value, pay_to_script_hash_script(&code), copy.daa, false, copy.id), OPlan::Contract { which: OWhich::T(copy.s), redeem: code, entry: "release", args: vec![iv(1), iv(1)] }, copy.s, 0);
    d.out(fee_pool.value + to_fee_pool as u64, fee_pool_spk(&fee_pool.s), Some((0, lid)), "fee pool", None);
    keep(&mut d, script, lid)?;
    d.out(fee_pool.s.floor as u64, script_spk(copy.s)?, Some((2, lid)), copy.s, None);
    d.fund(p.funds, &p.change_to);
    Ok((d.finish()?, moved, to_fee_pool))
}

/// The most copies one transaction of `KpfLibCopy` writes.
pub const COPY_MANY: usize = 8;

/// `KpfLibCopy.copy` (docs 15.20): `k` more copies of the script `copy` is a copy of, each holding what `copy` holds,
/// paid by the funder. Input 0 a copy of `KpfLibCopy`, input 1 the copy, which runs its `release`; outputs 0 and 1 the
/// two again, then the `k` copies. Where `copy` is the copy of `KpfLibCopy` itself (`KpfLibCopy.more`): one input under
/// the id, output 0 the script again, then the copies. Nobody signs but the funder.
pub fn lib_copy(lib: &[u8; 32], script: &LibScript, copy: &LibScript, k: usize, p: Payer) -> Result<OBuilt> {
    let lid = Hash::from_bytes(*lib);
    if script.s != "KpfLibCopy" || script.id != Some(lid) {
        return invalid("the script given is not a copy of KpfLibCopy in this library");
    }
    if copy.id != Some(lid) {
        return invalid("the copy to write more of is a copy of a script of this library");
    }
    if COLLECTORS.contains(&copy.s) {
        return invalid("a copy of a script that collects lets go of nothing: it is not copied");
    }
    if !(1..=COPY_MANY).contains(&k) {
        return invalid(format!("one transaction writes 1 to {COPY_MANY} copies"));
    }
    let mut d = ODraft::new(p.rate, FeeMode::Relay);
    let code = script_of("KpfLibCopy")?.to_vec();
    let entry_of = |value: u64, daa: u64, id: Option<Hash>, code: &[u8]| kaspa_consensus_core::tx::UtxoEntry::new(value, pay_to_script_hash_script(code), daa, false, id);
    if copy.op == script.op {
        d.input(script.op, entry_of(script.value, script.daa, script.id, &code), OPlan::Contract { which: OWhich::T("KpfLibCopy"), redeem: code, entry: "more", args: vec![iv(1), iv(k as i64)] }, "KpfLibCopy", 0);
        d.out(script.value + ORACLE_FEE as u64, script_spk("KpfLibCopy")?, Some((0, lid)), "KpfLibCopy", None);
        for _ in 0..k {
            d.out(script.value, script_spk("KpfLibCopy")?, Some((0, lid)), "a copy more", None);
        }
    } else {
        let of = script_of(copy.s)?.to_vec();
        let who: Vec<u8> = [1i64, 1, 1].iter().flat_map(|w| sm8(*w)).collect();
        d.input(script.op, entry_of(script.value, script.daa, script.id, &code), OPlan::Contract { which: OWhich::T("KpfLibCopy"), redeem: code, entry: "copy", args: vec![bv(who), iv(of.len() as i64), iv(2), iv(k as i64)] }, "KpfLibCopy", 0);
        d.input(copy.op, entry_of(copy.value, copy.daa, copy.id, &of), OPlan::Contract { which: OWhich::T(copy.s), redeem: of, entry: "release", args: vec![iv(0), iv(0)] }, copy.s, 0);
        d.out(script.value + ORACLE_FEE as u64, script_spk("KpfLibCopy")?, Some((0, lid)), "KpfLibCopy", None);
        d.out(copy.value, script_spk(copy.s)?, Some((1, lid)), copy.s, None);
        for _ in 0..k {
            d.out(copy.value, script_spk(copy.s)?, Some((1, lid)), "a copy more", None);
        }
    }
    d.fund(p.funds, &p.change_to);
    d.finish()
}

/// `KpfFeePay`: the fee pool is paid to the members of its committee, each by its weight, less the sender's part. Input 2 is a
/// epoch table of the committee spent by its attest (any signed price of its dispute period a quorum signed): its table is who is paid.
/// The epoch table is one of an epoch that has ended (the fees are paid in arrears, to the members that served the epoch).
/// The payer gives one coin: the transaction is the fee pool, the script, the epoch table and that coin (review T1b, F22).
/// Returns what each member is paid, in the table's order.
pub fn pay(lib: &[u8; 32], fee_pool: &FeePool, script: &LibScript, t: Attested, p: Payer) -> Result<(OBuilt, Vec<([u8; 32], i64)>)> {
    let lid = collector(script, "KpfFeePay", lib, fee_pool)?;
    let (epoch_table, att) = t;
    if epoch_table.id.map(|h| h.as_bytes()) != Some(fee_pool.s.committee) {
        return invalid("the epoch table is not of the committee this library's oracle fees are for");
    }
    let (taken, shares) = crate::thin::oracle_fee_shares(fee_pool.value as i64, fee_pool.s.floor, &epoch_table.s.members, epoch_table.s.total).ok_or_else(|| Error::Invalid("the fee pool holds nothing to share yet".into()))?;
    if let Some((_, smallest)) = shares.iter().min_by_key(|s| s.1) {
        if *smallest < crate::oracle::VIABLE_OUTPUT_MIN as i64 {
            return invalid(format!("the smallest member's share is {smallest} sompi: an output that small cannot be mined. Every member is paid at once or none is: the fee pool is paid when it holds more"));
        }
    }
    let mut d = ODraft::new(p.rate, FeeMode::Relay);
    let [coin] = p.funds else {
        return invalid("a payment is paid for by one coin: its transaction is the fee pool, the script, the epoch table and that coin");
    };
    fee_pool_in(&mut d, fee_pool, script, "KpfFeePay", "pay", [0, 0, 0], vec![bv(coin.key.to_vec())])?;
    // The table paid is an ended epoch's: the transaction is not valid before the epoch table's `until`.
    d.lock(att.t0.max(epoch_table.s.until) as u64);
    let rid = crate::committee_build::attest_input(&mut d, epoch_table, att, att.t0 as u64)?;
    d.out(fee_pool.value - taken as u64, fee_pool_spk(&fee_pool.s), Some((0, lid)), "fee pool", None);
    keep(&mut d, script, lid)?;
    d.obj(crate::oracle_build::OObj::C(crate::committee_build::CObj::EpochTable(epoch_table.s)), epoch_table.value, Some((2, rid)), "epoch table");
    for (key, share) in &shares {
        d.out(*share as u64, crate::tx::p2pk_spk(key), None, "member", None);
    }
    d.fund(p.funds, &p.change_to);
    Ok((d.finish()?, shares))
}

// ---------------------------------------------------------------- price notes and their citation

/// The address of a price note (the same in every library; the output is under a library's id).
pub fn price_note_spk(n: &Note) -> ScriptPublicKey {
    pay_to_script_hash_script(&pinned::kit().note(&n.hash(), &n.owner))
}

/// A copy of the script `name` of the library `lib` as the next input, spent by `entry`.
fn copy_in(d: &mut ODraft, lib: &[u8; 32], script: &LibScript, name: &'static str, entry: &'static str, args: Vec<Arg>) -> Result<(usize, Hash)> {
    let script = &crate::split::resolved(script, name, entry, &args)?;
    let name = script.s;
    if script.id.map(|h| h.as_bytes()) != Some(*lib) {
        return invalid(format!("the script given is not a copy of {name} in this library"));
    }
    let code = script_of(name)?.to_vec();
    let i = d.input(script.op, kaspa_consensus_core::tx::UtxoEntry::new(script.value, pay_to_script_hash_script(&code), script.daa, false, script.id), OPlan::Contract { which: OWhich::T(name), redeem: code, entry, args }, name, 0);
    Ok((i, Hash::from_bytes(*lib)))
}

/// `KpfPriceWrite`: the committee's price for a market and a time written once, as a note under the library's id that any
/// number of transactions cite (`cite`). Input 0 is the payer's first coin, input 1 the script, input 2 the
/// committee's epoch table spent by its attest; output 0 is the note (a citation reads the first output of the
/// transaction it cites), outputs 1 and 2 the script and the epoch table as they go on. What the note holds returns
/// to `owner` (`price_note_reclaim`). The note's band is the least and the most price the attestation includes
/// (`Attestation::band`; review IR13-11).
pub fn price_write(lib: &[u8; 32], script: &LibScript, t: Attested, owner: [u8; 32], p: Payer) -> Result<(OBuilt, Note)> {
    let Some(band) = t.1.band() else {
        return invalid("the attestation includes no member's price: it has no band");
    };
    price_write_band(lib, script, t, owner, band, p)
}

/// `price_write` with the band `(lo, hi)` given: the script holds every price the attestation includes within it and
/// `lo` not below zero, so a band wider than the included prices is taken (it proves less, both ways) and one that
/// leaves a price out is refused at the script.
pub fn price_write_band(lib: &[u8; 32], script: &LibScript, t: Attested, owner: [u8; 32], band: (i64, i64), p: Payer) -> Result<(OBuilt, Note)> {
    let (epoch_table, att) = t;
    let [coin, more @ ..] = p.funds else {
        return invalid("a note's transaction begins with a coin of its payer");
    };
    let Some(committee) = epoch_table.id.map(|h| h.as_bytes()) else {
        return invalid("the epoch table carries no covenant id");
    };
    let note = Note { committee, market: att.market, t0: att.t0, price: att.p, spread_bps: epoch_table.s.spread_bps, lo: band.0, hi: band.1, owner };
    let mut d = ODraft::new(p.rate, FeeMode::Relay);
    d.key(coin, "funding");
    let (_, lid) = copy_in(&mut d, lib, script, "KpfPriceWrite", "write", vec![iv(2), iv(0), bv(committee.to_vec()), bv(att.market.to_vec()), iv(att.t0), bv(owner.to_vec()), iv(band.0), iv(band.1)])?;
    d.lock(att.t0 as u64);
    let rid = crate::committee_build::attest_input(&mut d, epoch_table, att, att.t0 as u64)?;
    d.out(NOTE_VALUE as u64, price_note_spk(&note), Some((1, lid)), "price note", None);
    keep(&mut d, script, lid)?;
    d.obj(crate::oracle_build::OObj::C(crate::committee_build::CObj::EpochTable(epoch_table.s)), epoch_table.value, Some((2, rid)), "epoch table");
    d.fund(more, &p.change_to);
    Ok((d.finish()?, note))
}

/// `KpfPriceNote.reclaim`: what a note holds returns to its writer's key (output 0). Anyone sends it, at any time: a
/// citation is of the transaction that wrote the note, not of its output.
pub fn price_note_reclaim(note: &OLive<Note>, p: Payer) -> Result<OBuilt> {
    let mut d = ODraft::new(p.rate, FeeMode::Relay);
    d.contract(note, OWhich::T(NOTE), pinned::kit().note(&note.s.hash(), &note.s.owner), "reclaim", vec![], "price note", 0);
    d.plain(note.value as i64, &note.s.owner, "back to the note's writer");
    d.fund(p.funds, &p.change_to);
    d.finish()
}

// ---------------------------------------------------------------- the committee's expiry note (docs 17.8g, A)

/// The script of an expiry's price note: the fee pool's with the expiry's state (the same in every library).
pub fn expiry_note_script(n: &crate::thin::Day) -> Vec<u8> {
    pinned::kit().fee_pool(&n.hash())
}

/// The address of an expiry's price note (the output is under a library's id).
pub fn expiry_note_spk(n: &crate::thin::Day) -> ScriptPublicKey {
    pay_to_script_hash_script(&expiry_note_script(n))
}

/// `KpfPriceWriteExpiry`: the committee's price of a market at an expiry written as a price note that stays, under the library's id. As
/// `price_write`: input 0 is the payer's first coin, input 1 the script, input 2 the committee's epoch table spent by
/// its attest; output 0 is the note, outputs 1 and 2 the script and the epoch table as they go on. Nobody takes the
/// note back.
pub fn price_write_expiry(lib: &[u8; 32], script: &LibScript, t: Attested, p: Payer) -> Result<(OBuilt, crate::thin::Day)> {
    let (epoch_table, att) = t;
    let [coin, more @ ..] = p.funds else {
        return invalid("an expiry's price note's transaction begins with a coin of its payer");
    };
    let Some(committee) = epoch_table.id.map(|h| h.as_bytes()) else {
        return invalid("the epoch table carries no covenant id");
    };
    let day = crate::thin::Day { committee, market: att.market, day: att.t0, price: att.p, spread_bps: epoch_table.s.spread_bps };
    let mut d = ODraft::new(p.rate, FeeMode::Relay);
    d.key(coin, "funding");
    let (_, lid) = copy_in(&mut d, lib, script, "KpfPriceWriteExpiry", "write", vec![iv(2), iv(0), bv(committee.to_vec()), bv(att.market.to_vec()), iv(att.t0)])?;
    d.lock(att.t0 as u64);
    let rid = crate::committee_build::attest_input(&mut d, epoch_table, att, att.t0 as u64)?;
    d.out(crate::thin::DAY_MIN as u64, expiry_note_spk(&day), Some((1, lid)), "expiry's price note", None);
    keep(&mut d, script, lid)?;
    d.obj(crate::oracle_build::OObj::C(crate::committee_build::CObj::EpochTable(epoch_table.s)), epoch_table.value, Some((2, rid)), "epoch table");
    d.fund(more, &p.change_to);
    Ok((d.finish()?, day))
}

/// The most steps `KpfPriceCite` follows in a lane's activity and in the lanes' tree.
pub const CITE_ACTIVITY_MAX: usize = 14;
pub const CITE_LANES_MAX: usize = 12;

/// What a citation is shown: the note, the transaction that wrote it (without its payload and signature scripts),
/// and what leads from it to the commitment of the chain block that accepted it.
#[derive(Clone, Debug)]
pub struct Cited {
    pub note: Note,
    pub id: Hash,
    pub rest: Vec<u8>,
    pub inputs: usize,
    pub payload_digest: Hash,
    pub witness: crate::cite::Witness,
}

impl Cited {
    /// The citation of the note `note` as the transaction `tx` wrote it under the library `lib`, by the witness of
    /// the chain block that accepted `tx`. Refused when `tx` is not a note's writing as the script reads one.
    pub fn of(tx: &kaspa_consensus_core::tx::Transaction, lib: &[u8; 32], note: Note, witness: crate::cite::Witness) -> Result<Cited> {
        let first = tx.outputs.first().ok_or_else(|| Error::Invalid("the transaction has no output".into()))?;
        if tx.version != 1 || first.script_public_key != price_note_spk(&note) || first.covenant.map(|c| c.covenant_id.as_bytes()) != Some(*lib) {
            return invalid("the transaction's first output is not this note under this library's id");
        }
        if witness.activity_path.len() > CITE_ACTIVITY_MAX || witness.lanes_path.len() > CITE_LANES_MAX {
            return invalid(format!("the block's proof is {} steps in the lane's activity and {} in the lanes' tree: the citation follows {CITE_ACTIVITY_MAX} and {CITE_LANES_MAX} (the note is written again, in another block)", witness.activity_path.len(), witness.lanes_path.len()));
        }
        Ok(Cited { note, id: tx.id(), rest: kaspa_consensus_core::hashing::tx::transaction_v1_rest_preimage(tx), inputs: tx.inputs.len(), payload_digest: kaspa_consensus_core::hashing::tx::payload_digest(&tx.payload), witness })
    }

    /// The commitment the citation leads to: the chain block's, if the citation holds.
    pub fn commitment(&self) -> Hash {
        self.witness.commitment(&self.id, 1)
    }

    fn args(&self) -> Vec<Arg> {
        let pack = |path: &[crate::cite::Step]| -> (Vec<u8>, i64) { (path.iter().flat_map(|(h, _)| h.as_bytes()).collect(), path.iter().enumerate().map(|(i, (_, right))| (*right as i64) << i).sum()) };
        let (w, n) = (&self.witness, &self.note);
        let (act, act_bits) = pack(&w.activity_path);
        let (smt, smt_bits) = pack(&w.lanes_path);
        let h = |x: &Hash| bv(x.as_bytes().to_vec());
        vec![
            h(&w.block), bv(n.committee.to_vec()), bv(n.market.to_vec()), bv(sm8(n.t0).to_vec()), bv(sm8(n.price).to_vec()), bv(sm8(n.spread_bps).to_vec()), bv(n.owner.to_vec()),
            bv(sm8(n.lo).to_vec()), bv(sm8(n.hi).to_vec()),
            bv(self.rest.clone()), iv(self.inputs as i64), h(&self.payload_digest), iv(w.merge_idx as i64),
            bv(act), iv(act_bits), iv(w.activity_path.len() as i64),
            h(&w.parent_ref), h(&w.lane_key), h(&w.context), iv(w.blue_score as i64),
            bv(smt), iv(smt_bits), iv(w.lanes_path.len() as i64),
            h(&w.inactivity_shortcut), h(&w.payload_and_ctx), h(&w.parent_commitment),
        ]
    }
}

/// A copy of `KpfPriceCite` as the next input, holding the citation `c`; the caller writes the copy's output at the same
/// index (`cite_out`). Refused here when this thread's chain view (`verify::set_chain_view`) does not give the
/// citation's block the commitment the citation leads to. It runs beside the answer that names it (decision 281 of
/// docs/DESIGN-SPLIT.md): the last input before the citations, at its second place, or its third for a second citation.
pub fn cite_in(d: &mut ODraft, lib: &[u8; 32], script: &LibScript, c: &Cited) -> Result<(usize, Hash)> {
    match crate::verify::chain_commitment(&c.witness.block) {
        None => return invalid("the citation's chain block is not in the chain view: its commitment is read in a node's header first"),
        Some(seen) if seen != c.commitment() => return invalid("the citation does not lead to the commitment of its chain block"),
        _ => {}
    }
    let at = d.inputs();
    let l = (0..at).rev().find(|i| d.label_in(*i) != "KpfPriceCite").unwrap_or(0);
    cite_as(d, lib, script, c, l as i64, (at - l) as i64)
}

/// `cite_in` naming the input `l` and its place `k` as given: nothing is checked here.
fn cite_as(d: &mut ODraft, lib: &[u8; 32], script: &LibScript, c: &Cited, l: i64, k: i64) -> Result<(usize, Hash)> {
    copy_in(d, lib, script, "KpfPriceCite", "cite", [c.args(), vec![iv(l), iv(k)]].concat())
}

/// The copy of `KpfPriceCite` goes on, as the next output (which the caller has brought to the copy's input index).
pub fn cite_out(d: &mut ODraft, script: &LibScript, at: usize, lid: Hash) -> Result<()> {
    let i = d.out(script.value + ORACLE_FEE as u64, script_spk(script.s)?, Some((at as u16, lid)), script.s, None);
    if i != at {
        return invalid("the citing script's output is not at its input's index");
    }
    Ok(())
}

/// A citation in input 0 and output 0, for the engine tests of what it proves. `beside`: input 1 stands in for the answer
/// that names it, an input under the library's id whose signature script begins as an answer's and whose own script takes
/// anything; without it, the citation alone, which the script refuses (decision 281 of docs/DESIGN-SPLIT.md).
pub fn cite_probe(lib: &[u8; 32], script: &LibScript, c: &Cited, beside: bool, p: Payer) -> Result<OBuilt> {
    let mut d = ODraft::new(p.rate, FeeMode::Relay);
    if crate::verify::chain_commitment(&c.witness.block) != Some(c.commitment()) {
        return invalid("the citation does not lead to the commitment of its chain block, or the block is not in the chain view");
    }
    let (at, lid) = cite_as(&mut d, lib, script, c, beside as i64, 1)?;
    if beside {
        // (OP_DROP OP_TRUE.)
        let code = vec![0x75u8, 0x51];
        let spk = pay_to_script_hash_script(&code);
        let op = kaspa_consensus_core::tx::TransactionOutpoint { transaction_id: Hash::from_bytes([0x5a; 32]), index: 0 };
        let sig = [crate::tx::push_data(&[sm8(0), sm8(0), sm8(0)].concat()), crate::tx::push_data(&code)].concat();
        let i = d.input(op, kaspa_consensus_core::tx::UtxoEntry::new(script.value, spk.clone(), script.daa, false, Some(lid)), OPlan::Raw { sig }, "a stand-in for the answer", 0);
        cite_out(&mut d, script, at, lid)?;
        d.out(script.value, spk, Some((i as u16, lid)), "the stand-in", None);
    } else {
        cite_out(&mut d, script, at, lid)?;
    }
    d.fund(p.funds, &p.change_to);
    d.finish()
}

// ---------------------------------------------------------------- a statement

/// The arguments of the scripts that are shown a statement and not its position: the inputs they serve, the age
/// they ask, the object's length, then the statement (its outputs as their hash, or as they are for the application).
fn change_head(age: u64, c: &Change, outs_whole: bool) -> Vec<Arg> {
    let a = &c.position;
    vec![
        bv(vec![0; 24]), bv(sm8(age as i64).to_vec()), iv(pinned::kit().object_len() as i64), bv(a.hash().to_vec()), iv(c.kind), iv(c.t0), bv(c.arg().to_vec()),
        bv(if outs_whole { c.outs.bytes() } else { c.outs.hash().to_vec() }), iv(c.bond), bv(c.stater_key.to_vec()), iv(a.dispute_daa), iv(a.x.t.late_daa), iv(c.held),
    ]
}

/// `KpfStmtState` for a withdrawal: the owner of `tk.side` states that the position's entries move to the prices `tk.a` and
/// that it withdraws `tk.amount`, and posts the bond. It signs; nothing is computed on the chain. After the
/// position's dispute period anyone applies it (`stmt_apply`); before, anyone disputes it (`stmt_dispute`) or,
/// holding citations of the committee's prices for `t0`, answers it at once (`answer_withdraw_two_legs`).
pub fn withdraw_two_legs(lib: &[u8; 32], position: &OLive<ThinPosition>, script: &LibScript, tk: Take, t0: i64, p: Payer) -> Result<(OBuilt, Change)> {
    let c = position.s.take(tk, t0, position.value as i64)?;
    Ok((stmt_state(lib, position, script, &c, p)?, c))
}

/// `KpfStmtState.state`: the change `c` of the position is stated as it is given (its stater signs, and the bond is
/// the position's). The script computes nothing: what is stated here against the rule is disputed and refuted.
pub fn stmt_state(lib: &[u8; 32], position: &OLive<ThinPosition>, script: &LibScript, c: &Change, p: Payer) -> Result<OBuilt> {
    let a = &position.s;
    if c.position != *a || c.bond != a.bond() || c.disputer.is_some() || c.kind != crate::thin::KIND_WITHDRAW || c.held != position.value as i64 {
        return invalid("the change is not a statement on this position (its position, its bond or its kind)");
    }
    let mut d = ODraft::new(p.rate, FeeMode::Relay);
    let mut args = head(0, a);
    // (A position shows no form: kind 1 is of a position.)
    args.extend([iv(c.kind), iv(c.t0), bv(c.take.said()), bv(c.outs.bytes()), bv(c.stater_key.to_vec()), bv(vec![]), Arg::Sig(c.stater_key)]);
    let (id, lid) = enter(&mut d, lib, position, TObj::ThinPosition(*a), script, "KpfStmtState", "state", args, 0)?;
    d.lock(c.t0 as u64);
    d.out(position.value + c.bond as u64, object_spk(lib, &TObj::Change(*c)), Some((0, id)), "statement", None);
    keep(&mut d, script, lid)?;
    d.fund(p.funds, &p.change_to);
    d.finish()
}

/// `KpfStmtApply`: anyone applies a statement nobody disputed, once it is a dispute period old: its outputs
/// as it stated them (the position as it goes on at output 0, the payments from the end), and the stater's bond.
/// `next` is the position the change's first output states, for whoever keeps it.
pub fn stmt_apply(lib: &[u8; 32], change: &OLive<Change>, script: &LibScript, p: Payer) -> Result<OBuilt> {
    let c = &change.s;
    if c.disputer.is_some() {
        return invalid("the change is disputed: it is answered or lapses, not applied");
    }
    if !c.in_time(change.daa) {
        return invalid("the statement landed outside the position's max delay of its time: it is voided, not applied");
    }
    let outs = c.outs.list();
    let w = c.position.dispute_daa as u64;
    let mut d = ODraft::new(p.rate, FeeMode::Relay);
    let (id, lid) = enter(&mut d, lib, change, TObj::Change(*c), script, "KpfStmtApply", "apply", change_head(w, c, true), w)?;
    if outs[0].key {
        d.payout(outs[0].value, &outs[0].to, "payment 0");
    } else {
        d.out(outs[0].value as u64, pay_to_script_hash_script(&pinned::kit().object(lib, &outs[0].to)), Some((0, id)), "position", None);
    }
    keep(&mut d, script, lid)?;
    d.fund(p.funds, &p.change_to);
    // From the end: the bond first (the lowest place), then the payments, the first of them last.
    d.last(c.bond, &c.stater_key, "the stater's bond", &p.change_to);
    for o in outs[1..].iter().rev() {
        d.payout(o.value, &o.to, "payment");
    }
    d.finish()
}

/// `KpfStmtDispute.dispute`: `disputer` asks for the proof of a statement that landed in time, with a bond as
/// large as the stater's.
pub fn stmt_dispute(lib: &[u8; 32], change: &OLive<Change>, script: &LibScript, disputer: [u8; 32], p: Payer) -> Result<(OBuilt, Change)> {
    let c = &change.s;
    if c.disputer.is_some() || !c.in_time(change.daa) || c.kind != crate::thin::KIND_WITHDRAW {
        return invalid("the change is disputed already, or its statement landed outside the position's max delay of its time (it is voided), or it is of a kind that is disputed by a point");
    }
    let next = c.disputed(disputer);
    let mut d = ODraft::new(p.rate, FeeMode::Relay);
    let mut args = change_head(0, c, false);
    args.push(bv(disputer.to_vec()));
    let (id, lid) = enter(&mut d, lib, change, TObj::Change(*c), script, "KpfStmtDispute", "dispute", args, 0)?;
    d.out(change.value + c.bond as u64, object_spk(lib, &TObj::Change(next)), Some((0, id)), "disputed change", None);
    keep(&mut d, script, lid)?;
    d.fund(p.funds, &p.change_to);
    Ok((d.finish()?, next))
}

/// `KpfStmtDispute.lapse`: a disputed change nobody answered within the dispute period: the position again, and
/// both bonds back.
pub fn stmt_lapse(lib: &[u8; 32], change: &OLive<Change>, script: &LibScript, p: Payer) -> Result<(OBuilt, ThinPosition)> {
    let c = &change.s;
    let Some(disputer) = c.disputer else {
        return invalid("the change is not disputed");
    };
    let w = c.position.dispute_daa as u64;
    let mut d = ODraft::new(p.rate, FeeMode::Relay);
    let mut args = change_head(w, c, false);
    args.push(bv(disputer.to_vec()));
    let (id, lid) = enter(&mut d, lib, change, TObj::Change(*c), script, "KpfStmtDispute", "lapse", args, w)?;
    d.out(change.value - 2 * c.bond as u64, object_spk(lib, &TObj::ThinPosition(c.position)), Some((0, id)), "position", None);
    keep(&mut d, script, lid)?;
    d.fund(p.funds, &p.change_to);
    d.last(c.bond, &c.stater_key, "the stater's bond", &p.change_to);
    d.payout(c.bond, &disputer, "the disputer's bond");
    Ok((d.finish()?, c.position))
}

/// `KpfStmtVoid`: `ender` ends a statement that landed before its time or more than the position's max delay
/// after it: the position again, half the stake to `ender`, half burned ([`void_outputs`]; review 58, F105; review
/// T31-5). A statement of kinds 2 to 4 is ended with the position it binds shown, here a position of 138 bytes, which is
/// no bilateral position: its price is the whole stake.
pub fn stmt_void(lib: &[u8; 32], change: &OLive<Change>, script: &LibScript, ender: [u8; 32], p: Payer) -> Result<(OBuilt, ThinPosition)> {
    let c = &change.s;
    if c.disputer.is_some() || c.in_time(change.daa) {
        return invalid("the statement landed in time (or is disputed): it is applied, disputed or answered, not voided");
    }
    let st = c.as_stated();
    let shown = if (2..=4).contains(&st.kind) { [&[0x20u8][..], &c.position.fixed_hash()[..], &c.position.moving()[..]].concat() } else { vec![] };
    let mut d = ODraft::new(p.rate, FeeMode::Relay);
    let mut args = change_head(0, c, false);
    args.push(bv(ender.to_vec()));
    args.push(bv(shown));
    let (id, lid) = enter(&mut d, lib, change, TObj::Change(*c), script, "KpfStmtVoid", "void", args, 0)?;
    d.out(change.value - c.bond as u64, object_spk(lib, &TObj::ThinPosition(c.position)), Some((0, id)), "position", None);
    keep(&mut d, script, lid)?;
    d.fund(p.funds, &p.change_to);
    void_outputs(&mut d, &st, change.daa, &[], ender, &p.change_to, false);
    Ok((d.finish()?, c.position))
}

/// `KpfStmtVoid` on a statement of a position or of a reserve (`Statement`): anyone ends one that landed before the
/// time it says, or more than its max delay after: the object again, half the stake to `ender`, half burned
/// ([`void_outputs`]). A statement of kinds 2 to 4 needs the position it binds shown: [`stated_void_shown`], and on a
/// bilateral position `bilateral_build::bilateral_void`.
pub fn stated_void(lib: &[u8; 32], obj: &OLive<Statement>, script: &LibScript, ender: [u8; 32], p: Payer) -> Result<OBuilt> {
    stated_void_shown(lib, obj, &[], script, ender, p)
}

/// `KpfStmtVoid` with `shown`, the position the statement binds (the push of its fixed part's hash and its moving part,
/// which hash to the statement's `position`), which the script asks of kinds 2 to 4 and reads of no other. Shown in
/// `BILATERAL_SHOWN` bytes it is a bilateral position, and of a statement that landed late on it, before its stater may
/// state again, `ender` has `VOID_ENDER_PAY` (0.1 KAS), the side that did not state a quarter of the rest credited to its
/// margin in the position written again (no output of its own: [`Statement::void_shown_after`]), and the stater the rest
/// of the bond ([`Statement::void_split_shown`]; docs/DESIGN-STEP3-OFFERED.md, "A statement that lands late on a
/// bilateral position gives most of its bond back"). Shown in `EITHER_SHOWN` bytes it is a position of 249 bytes: the
/// same, a side's own stake no more than the bond the position asks of it, and the quarter burned where the other side
/// is behind a reserve or the stater is neither side (branch par/script). Every other one loses its stake, half to
/// `ender` and half burned.
///
/// Late on a bilateral position, where `ender` funds the void (`p.change_to`), its pay is its change: the last output is
/// the funder's change, at least `VOID_ENDER_PAY`, and no output of 0.1 KAS of its own is written, which would weigh
/// 100,000 grams of storage mass (KIP-9, `10^12 / value`: what it pays, at 100 sompi a gram of the mass a block counts).
/// Where the funding leaves less than `VOID_FOLD_ROOM` above the pay, or another key funds it, the pay is an output of
/// its own as the script reads it.
pub fn stated_void_shown(lib: &[u8; 32], obj: &OLive<Statement>, shown: &[u8], script: &LibScript, ender: [u8; 32], p: Payer) -> Result<OBuilt> {
    let late = obj.s.void_rule_shown(obj.daa, shown) == crate::thin::VoidRule::LateBilateral;
    if late && ender == p.change_to {
        let to_ender = obj.s.void_split_shown(obj.daa, shown).map(|x| x.1).unwrap_or(0);
        if let Ok(b) = stated_void_built(lib, obj, shown, script, ender, Payer { funds: p.funds, change_to: p.change_to, rate: p.rate }, true) {
            if b.change.is_some_and(|c| b.tx.outputs[c].value as i64 >= to_ender + VOID_FOLD_ROOM) {
                return Ok(b);
            }
        }
    }
    stated_void_built(lib, obj, shown, script, ender, p, false)
}

/// What the funding of a late bilateral void leaves above the ender's pay, at the least, where the pay is folded into
/// the funder's change: room for the network's fee, so that the change stays at least the pay once it is paid.
pub const VOID_FOLD_ROOM: i64 = 10_000_000;

/// [`stated_void_shown`], the ender's pay of a late bilateral void folded into its change (`fold`) or not.
fn stated_void_built(lib: &[u8; 32], obj: &OLive<Statement>, shown: &[u8], script: &LibScript, ender: [u8; 32], p: Payer, fold: bool) -> Result<OBuilt> {
    let c = &obj.s;
    if c.in_time(obj.daa) {
        return invalid("the statement landed in time: it is applied, disputed or answered, not voided");
    }
    let shown_counts = (2..=4).contains(&c.kind) || c.kind == crate::no_price::KIND_NO_PRICE;
    if shown_counts && crate::committee::blake2b(shown) != c.position {
        return invalid("a statement of kind 2 to 4 or of no price (6) is ended with the position it binds shown, which hashes to it (on a bilateral position: `bilateral_void` with the position as the statement binds it)");
    }
    let (Some((_, _, rest)), Some(after)) = (c.void_split_shown(obj.daa, shown), c.void_position(obj.daa, shown)) else {
        return invalid("the stater is neither side of the bilateral position of 183 bytes shown (or its numbers are beyond the script's arithmetic): the script refuses the void");
    };
    let late = c.void_rule_shown(obj.daa, shown) == crate::thin::VoidRule::LateBilateral && !c.void_burns(obj.daa, shown);
    let credit = if late { rest } else { 0 };
    let mut d = ODraft::new(p.rate, FeeMode::Relay);
    let mut args = stated_head(0, c, false);
    args.push(bv(ender.to_vec()));
    args.push(bv(shown.to_vec()));
    let (id, lid) = enter_hash(&mut d, lib, obj, &c.hash(), "statement", script, "KpfStmtVoid", "void", args, 0)?;
    let (value, label) = if late { (obj.value - c.bond as u64 + credit as u64, "object (the other side's margin credited)") } else { (obj.value - c.bond as u64, "object") };
    d.out(value, hash_spk(lib, &after), Some((0, id)), label, None);
    keep(&mut d, script, lid)?;
    if fold {
        d.fund_inputs(p.funds);
    } else {
        d.fund(p.funds, &p.change_to);
    }
    void_outputs(&mut d, c, obj.daa, shown, ender, &p.change_to, fold);
    d.finish().map_err(|e| match e {
        Error::Invalid(m) if m.contains("too small to be mined") => Error::Invalid(format!(
            "{m}. The script bounds the position's output from below only: whoever ends the statement may give the position what makes the transaction a block's, of its own coins in the same transaction (the position then holds that much more), or wait for a larger bond"
        )),
        e => e,
    })
}

/// The outputs `KpfStmtVoid` places from the end ([`Statement::void_split_shown`]).
///  - Late on a bilateral position before its stater may state again: the stater's rest of the bond before the last
///    (where it is above nothing) and the ender's `VOID_ENDER_PAY` last, or there the funder's change where it is the
///    ender's (`fold`); the other side's quarter is in the position's output and has none of its own. Where the stater
///    has nothing back (a bond of 0.1 KAS or less, which no `KpfBiState` statement is), a filler keeps the ender's
///    output past the inputs' places.
///  - Every other: what the stater has back two before the last (where it is above nothing), the burned half before
///    the last and the ender's half last; where the stater has nothing back, the burned half and the ender's alone,
///    where half of the stake is above nothing.
/// Each is topped up by the funder to `VIABLE_OUTPUT_MIN` where it is less (the script bounds them from below only),
/// which no statement of a script's least bond needs: the least an output of a late bilateral void holds is the
/// stater's 0.075 KAS of a bond of 0.2. No copy keeps any of it: no pool pays the committee's members for a statement
/// out of its time and no sender takes it as its fee (review T31-5).
fn void_outputs(d: &mut ODraft, c: &Statement, landed: u64, shown: &[u8], ender: [u8; 32], filler_to: &[u8; 32], fold: bool) {
    let rule = c.void_rule_shown(landed, shown);
    let Some((back, to_ender, rest)) = c.void_split_shown(landed, shown) else { return };
    let to = |v: i64| (v.max(0) as u64).max(crate::oracle::VIABLE_OUTPUT_MIN);
    if c.void_burns(landed, shown) {
        // Late on a position of 249 bytes where no side in the position takes the cut: the stater's rest two before the
        // last, the cut burned before the last, the ender's pay last (the funder's change where it is the ender's).
        if back > 0 {
            d.last(back, &c.stater_key, "the bond back to the stater, less the ender's pay and the cut burned", filler_to);
            d.out(to(rest), crate::lock::burn_spk(), None, "the cut of the stake, burned", None);
        } else {
            d.last_script(to(rest), crate::lock::burn_spk(), "the cut of the stake, burned", filler_to);
        }
        if fold {
            d.change_out(&ender, "change, with the ender's pay (who ended the statement)");
        } else {
            d.out(to(to_ender), crate::tx::p2pk_spk(&ender), None, "the ender's pay, to who ended the statement", None);
        }
        return;
    }
    if rule == crate::thin::VoidRule::LateBilateral {
        if back > 0 {
            d.last(back, &c.stater_key, "the bond back to the stater, less the ender's pay and the other side's quarter", filler_to);
        } else {
            d.pad(1, filler_to);
        }
        if fold {
            d.change_out(&ender, "change, with the ender's pay (who ended the statement)");
        } else {
            d.out(to(to_ender), crate::tx::p2pk_spk(&ender), None, "the ender's pay, to who ended the statement", None);
        }
        return;
    }
    if back > 0 {
        d.last(back, &c.stater_key, "what the statement's note would have held, back to the stater", filler_to);
        d.out(to(rest), crate::lock::burn_spk(), None, "half the stake, burned", None);
        d.out(to(to_ender), crate::tx::p2pk_spk(&ender), None, "half the stake, to who ended the statement", None);
    } else if to_ender > 0 {
        d.last_script(to(rest), crate::lock::burn_spk(), "half the stake, burned", filler_to);
        d.out(to(to_ender), crate::tx::p2pk_spk(&ender), None, "half the stake, to who ended the statement", None);
    }
}

/// A statement killed (review T35-7): a coin of its transaction's funding spent back to its funder, alone, so that the
/// statement, which spends the same coin, never lands. One input, the change to `p.change_to`.
pub fn kill(coin: &KeyUtxo, p: Payer) -> Result<OBuilt> {
    let mut d = ODraft::new(p.rate, FeeMode::Relay);
    d.fund(std::slice::from_ref(coin), &p.change_to);
    d.finish()
}

/// The burn output of `KpfStmtDisputePoint.dismiss` (review T31-5), of `value` at the least: below
/// `VIABLE_OUTPUT_MIN` (a bond no script asks: of a few sompi) the funder tops it up to that, as `ODraft::payout` does a
/// payment, which the scripts take (they bound the burn from below only), instead of a transaction never mined.
fn burn_of(value: i64) -> u64 {
    (value.max(0) as u64).max(crate::oracle::VIABLE_OUTPUT_MIN)
}

/// What `KpfStmtVoid` burns of the bond of a statement out of its time where it loses its stake (a time ahead, or any
/// form but a bilateral position): the half of the bond less what its note would have held that is not the ender's
/// (nothing where that half is nothing). Review T31-5. A late one on a bilateral position burns nothing:
/// [`Statement::void_split`].
pub fn void_burned(c: &Statement) -> i64 {
    c.void_split(0, false).2
}

/// What `KpfStmtDisputePoint.dismiss` burns of the bond a disputer lost by a dispute that landed too late: the half that is not
/// paid to the stater and to whoever dismissed it. Review T31-5.
pub fn dismiss_burned(c: &Statement) -> i64 {
    if c.bond / 4 >= ANSWER_PAY_MIN {
        c.bond - 2 * (c.bond / 4)
    } else {
        c.bond - c.bond / 2
    }
}

/// `KpfStmtAnswerWithdrawTwoLegs.answer`: a stated withdrawal is answered by the committee's prices for its time, read in citations (`cites`: a copy
/// of `KpfPriceCite` and the citation of each used leg's note, in the legs' order). The verdict is the rule's
/// (`ThinPosition::take_within`): within, the withdrawal is applied and the stater has its amount, its bond and, disputed,
/// half of the disputer's; not within, the position again, the disputer's bond back and half of the stater's to
/// `rkey`. A statement nobody disputed is answered the same way, at once. Returns the verdict and the position that
/// is left. Inputs: the object, the script, the citing copies; the chain view is set first (`verify::set_chain_view`).
pub fn answer_withdraw_two_legs(lib: &[u8; 32], change: &OLive<Change>, script: &LibScript, cites: &[(&LibScript, &Cited)], rkey: [u8; 32], p: Payer) -> Result<(OBuilt, bool, ThinPosition)> {
    answer_withdraw_two_legs_with(lib, change, script, cites, rkey, p, None)
}

/// As `answer_withdraw_two_legs`; with `force` the transaction says that verdict whatever the rule gives (for whoever tests that
/// the script refuses it).
#[allow(clippy::too_many_arguments)]
pub fn answer_withdraw_two_legs_with(lib: &[u8; 32], change: &OLive<Change>, script: &LibScript, cites: &[(&LibScript, &Cited)], rkey: [u8; 32], p: Payer, force: Option<bool>) -> Result<(OBuilt, bool, ThinPosition)> {
    let c = &change.s;
    let a = &c.position;
    let tk = c.take;
    if c.kind != crate::thin::KIND_WITHDRAW {
        return invalid("the change is not a withdrawal on a position");
    }
    if c.disputer.is_none() && !c.in_time(change.daa) {
        return invalid("the statement landed outside the position's max delay of its time: it is voided, not answered");
    }
    let two = a.x.legs[1].size > 0;
    if cites.len() != 1 + two as usize {
        return invalid("an answer holds one citation for each leg the position has");
    }
    let mut prices = [0i64; 2];
    for (i, (_, cited)) in cites.iter().enumerate() {
        let (l, n) = (&a.x.legs[i], &cited.note);
        if n.committee != l.committee || n.market != l.market || n.t0 != c.t0 {
            return invalid(format!("citation {} is not of the committee, the market and the time of leg {}", i + 1, i + 1));
        }
        if n.spread_bps * 4 > a.x.t.g_bps {
            return invalid("the committee's spread leaves the position's tolerance g no margin");
        }
        prices[i] = n.price;
    }
    let held = c.held;
    let within = force.unwrap_or_else(|| a.take_within(&tk, &c.stater_key, &c.outs, held, prices));
    let disputed = c.disputer.is_some();
    let rkey = if within { if disputed { c.disputer.expect("disputed") } else { c.stater_key } } else { rkey };
    let half = c.bond / 2;
    let mut d = ODraft::new(p.rate, FeeMode::Relay);
    let who: Vec<u8> = [0i64, 2, if two { 3 } else { 2 }].iter().flat_map(|w| sm8(*w)).collect();
    let args = vec![
        bv(who), bv(sm8(0).to_vec()), iv(pinned::kit().object_len() as i64), bv(a.fixed()), bv(a.moving()), iv(c.t0), bv(tk.said()),
        bv(c.outs.hash().to_vec()), iv(c.bond), iv(c.held), bv(c.stater_key.to_vec()), iv(disputed as i64), bv(c.disputer.unwrap_or([0; 32]).to_vec()), bv(rkey.to_vec()), iv(within as i64),
    ];
    let (id, lid) = enter(&mut d, lib, change, TObj::Change(*c), script, "KpfStmtAnswerWithdrawTwoLegs", "answer", args, 0)?;
    let mut copies = vec![];
    for (copy, cited) in cites {
        copies.push((*copy, cite_in(&mut d, lib, copy, cited)?.0));
    }
    let after = if within { a.taken(&tk).unwrap_or(*a) } else { *a };
    let kept = if within { if disputed { c.bond - half } else { 0 } } else { c.bond - half };
    d.out((held - if within { tk.amount } else { 0 }) as u64, object_spk(lib, &TObj::ThinPosition(after)), Some((0, id)), "position", None);
    keep_with(&mut d, script, lid, kept)?;
    for (copy, at) in copies {
        cite_out(&mut d, copy, at, lid)?;
    }
    d.fund(p.funds, &p.change_to);
    if within {
        d.last(tk.amount + c.bond + if disputed { half } else { 0 }, &c.stater_key, "the stater: its amount and its bond", &p.change_to);
    } else {
        match c.disputer {
            Some(dk) => d.last(c.bond, &dk, "the disputer's bond", &p.change_to),
            None => d.last(100_000_000, &p.change_to, "filler", &p.change_to),
        };
        d.payout(half, &rkey, "half of the bond lost, to who answered");
    }
    Ok((d.finish()?, within, after))
}

// ---------------------------------------------------------------- positions of any number of legs

/// The address of an object of the library `lib` whose state hashes to `h`.
pub fn hash_spk(lib: &[u8; 32], h: &[u8; 32]) -> ScriptPublicKey {
    pay_to_script_hash_script(&pinned::kit().object(lib, h))
}

/// Inputs 0 and 1 of an operation on an object known by its state's hash: the object and a copy of the script.
#[allow(clippy::too_many_arguments)]
pub(crate) fn enter_hash<T>(d: &mut ODraft, lib: &[u8; 32], obj: &OLive<T>, h: &[u8; 32], label: &str, script: &LibScript, name: &'static str, entry: &'static str, args: Vec<Arg>, age: u64) -> Result<(Hash, Hash)> {
    let id = obj.id.ok_or_else(|| Error::Invalid(format!("the {label} carries no covenant id")))?;
    d.contract(obj, OWhich::T(SLOT), pinned::kit().object(lib, h), "go", vec![iv(1), iv(0)], label, age);
    let (_, lid) = copy_in(d, lib, script, name, entry, args)?;
    Ok((id, lid))
}

pub(crate) fn stated_head(age: u64, c: &Statement, outs_whole: bool) -> Vec<Arg> {
    vec![
        bv(vec![0; 24]), bv(sm8(age as i64).to_vec()), iv(pinned::kit().object_len() as i64), bv(c.position.to_vec()), iv(c.kind), iv(c.t0), bv(c.arg.to_vec()),
        bv(if outs_whole { c.outs.bytes() } else { c.outs.hash().to_vec() }), iv(c.bond), bv(c.stater_key.to_vec()), iv(c.dispute_period), iv(c.max_delay), iv(c.held),
    ]
}

/// What `KpfStmtState` refuses before anything is computed (step 1): an object of a dispute period below
/// [`crate::thin::DISPUTE_MIN`], and a stater that is not the key the kind asks (`crate::thin::may_state`).
pub fn stated_by(first: &[u8; 32], second: &[u8; 32], dispute_daa: i64, kind: i64, stater_key: &[u8; 32]) -> Result<()> {
    if dispute_daa < crate::thin::DISPUTE_MIN {
        return invalid(format!("the object's dispute period is {dispute_daa} DAA: no statement is taken on an object of less than {} (a watch has that long to dispute one)", crate::thin::DISPUTE_MIN));
    }
    if !crate::thin::may_state(kind, first, second, stater_key) {
        return invalid("the stater is not the key this kind is stated by: a withdrawal by the reserve's holder, a reserve-backed position's own kinds by its user, a partial liquidation and a sale by its user or its reserve's holder");
    }
    Ok(())
}

/// `KpfStmtState.state` on a position: the statement `st` as it is given (its stater signs).
pub fn position_state(lib: &[u8; 32], position: &OLive<Position>, script: &LibScript, st: &Statement, said: &[u8], p: Payer) -> Result<OBuilt> {
    let a = &position.s;
    // (A reserve-backed position's own kinds have a bond of a note's least at the least: review 56, F100.)
    // (A sale's bond is no less than a hundredth of what it says it pays.)
    let bond = if crate::backed::c_kind(st.kind) { a.c_bond_for(st.kind, if said.len() >= 8 { crate::state::int8(&said[..8]) } else { 0 }) } else { a.bond() };
    if st.position != a.hash() || st.bond != bond || st.dispute_period != a.dispute_period || st.max_delay != a.t.late_daa {
        return invalid("the statement is not one on this position (its hash, its bond, its dispute period or its max delay)");
    }
    state_raw(lib, position, &a.fixed_hash(), &a.moving(), st, said, if st.kind >= 2 { a.form() } else { vec![] }, script, p)
}

/// `KpfStmtState.state` on any object whose state is a fixed part's hash and a moving part: the statement and the form
/// as they are given. Nothing is checked here: what the script refuses is refused when the transaction is run.
#[allow(clippy::too_many_arguments)]
pub fn state_raw<T>(lib: &[u8; 32], obj: &OLive<T>, fixed: &[u8; 32], moving: &[u8], st: &Statement, said: &[u8], form: Vec<u8>, script: &LibScript, p: Payer) -> Result<OBuilt> {
    if crate::committee::blake2b(said) != st.arg {
        return invalid("what is shown as stated is not what the statement's argument is the hash of");
    }
    let age = 0i64;
    let mut d = ODraft::new(p.rate, FeeMode::Relay);
    let args = vec![bv(vec![0; 24]), bv(sm8(age).to_vec()), iv(pinned::kit().object_len() as i64), bv(fixed.to_vec()), bv(moving.to_vec()), iv(st.kind), iv(st.t0), bv(said.to_vec()), bv(st.outs.bytes()), bv(st.stater_key.to_vec()), bv(form), Arg::Sig(st.stater_key)];
    let (id, lid) = enter_hash(&mut d, lib, obj, &st.position, "object", script, "KpfStmtState", "state", args, age as u64)?;
    d.lock(st.t0 as u64);
    d.out(obj.value + st.bond as u64, hash_spk(lib, &st.hash()), Some((0, id)), "statement", None);
    keep(&mut d, script, lid)?;
    d.fund(p.funds, &p.change_to);
    d.finish()
}

/// `KpfStmtDispute.dispute` on a statement known by its hashes (the script takes kind 1 only). Returns the hash
/// of the disputed statement's state.
pub fn stated_dispute(lib: &[u8; 32], obj: &OLive<Statement>, script: &LibScript, disputer: [u8; 32], p: Payer) -> Result<(OBuilt, [u8; 32])> {
    let c = &obj.s;
    let next = crate::committee::blake2b(&[&[0x20][..], &c.hash(), &[0x20], &disputer].concat());
    let mut d = ODraft::new(p.rate, FeeMode::Relay);
    let mut args = stated_head(0, c, false);
    args.push(bv(disputer.to_vec()));
    let (id, lid) = enter_hash(&mut d, lib, obj, &c.hash(), "statement", script, "KpfStmtDispute", "dispute", args, 0)?;
    d.out(obj.value + c.bond as u64, hash_spk(lib, &next), Some((0, id)), "disputed change", None);
    keep(&mut d, script, lid)?;
    d.fund(p.funds, &p.change_to);
    Ok((d.finish()?, next))
}

/// `KpfStmtState` for a withdrawal on a position: the owner of `side` states the prices `a` (one a leg) and what it withdraws
/// with the trace of that (kept by whoever watches: an answer is shown it).
pub fn position_withdraw(lib: &[u8; 32], position: &OLive<Position>, script: &LibScript, side: i64, amount: i64, a: &[i64], t0: i64, p: Payer) -> Result<(OBuilt, Statement, PosWithdraw)> {
    let (st, tk) = position.s.take(side, amount, a, t0, position.value as i64)?;
    Ok((position_state(lib, position, script, &st, &tk.said(), p)?, st, tk))
}

/// `KpfStmtState` for a partial liquidation of a position: `liquidator` states that `side` stands below its
/// maintenance at the prices `a` and that the leg `skip` leaves the position, for the fee the rule gives.
#[allow(clippy::too_many_arguments)]
pub fn position_liquidate(lib: &[u8; 32], position: &OLive<Position>, script: &LibScript, side: i64, skip: i64, a: &[i64], t0: i64, liquidator: [u8; 32], p: Payer) -> Result<(OBuilt, Statement, PosWithdraw)> {
    let (st, tk) = position.s.liq_step(side, skip, a, t0, position.value as i64, liquidator)?;
    Ok((position_state(lib, position, script, &st, &tk.said(), p)?, st, tk))
}

/// `KpfStmtVoidWrongKind.void`: a withdrawal of kind 1 stated on a position, which no script could answer, ends as one that is not
/// within the rule: the position again, the disputer's bond back (`disputer`: who disputed it, if anyone), half of
/// the stater's to `rkey`.
pub fn void_wrong_kind<T>(lib: &[u8; 32], obj: &OLive<T>, st: &Statement, disputer: Option<[u8; 32]>, position: &Position, script: &LibScript, rkey: [u8; 32], p: Payer) -> Result<OBuilt> {
    if st.kind != crate::thin::KIND_WITHDRAW || st.position != position.hash() {
        return invalid("the statement is not of kind 1 on this position");
    }
    let h = match disputer {
        None => st.hash(),
        Some(dk) => crate::committee::blake2b(&[&[0x20][..], &st.hash(), &[0x20], &dk].concat()),
    };
    let half = st.bond / 2;
    let bonds = st.bond * (1 + disputer.is_some() as i64);
    let mut d = ODraft::new(p.rate, FeeMode::Relay);
    let args = vec![bv(vec![0; 24]), bv(sm8(0).to_vec()), iv(pinned::kit().object_len() as i64), bv(position.terms()), bv(position.legs_root().to_vec()), bv(position.moving()), iv(st.t0), bv(st.arg.to_vec()), bv(st.outs.hash().to_vec()), iv(st.bond), iv(st.held), bv(st.stater_key.to_vec()), iv(disputer.is_some() as i64), bv(disputer.unwrap_or([0; 32]).to_vec()), bv(rkey.to_vec())];
    let (id, lid) = enter_hash(&mut d, lib, obj, &h, "statement", script, "KpfStmtVoidWrongKind", "void", args, 0)?;
    d.out(obj.value - bonds as u64, hash_spk(lib, &st.position), Some((0, id)), "position", None);
    keep_with(&mut d, script, lid, st.bond - half)?;
    d.fund(p.funds, &p.change_to);
    match disputer {
        Some(dk) => d.last(st.bond, &dk, "the disputer's bond", &p.change_to),
        None => d.last(100_000_000, &p.change_to, "filler", &p.change_to),
    };
    d.payout(half, &rkey, "half of the bond lost, to who showed the position");
    d.finish()
}

/// `KpfStmtApply` on a statement known by its hashes: applied once it is a dispute period old.
pub fn stated_apply(lib: &[u8; 32], obj: &OLive<Statement>, script: &LibScript, p: Payer) -> Result<OBuilt> {
    let c = &obj.s;
    // (It stood a dispute period; or it was written at or after the last time to dispute it, and is applied at once;
    // one that stands again stood a dispute period since: decision 201 of docs/DESIGN-STAKE-CAP.md.)
    let age = if (obj.daa as i64) < c.last_dispute() || c.stands_again() { c.dispute_period as u64 } else { 0 };
    stated_apply_at(lib, obj, script, age, p)
}

/// `stated_apply` held to the age `age` (a test's: before a statement that stands again stood its dispute period).
pub fn stated_apply_at(lib: &[u8; 32], obj: &OLive<Statement>, script: &LibScript, age: u64, p: Payer) -> Result<OBuilt> {
    let c = &obj.s;
    if !c.in_time(obj.daa) && !c.stands_again() {
        return invalid("the statement landed outside the max delay of its time: it is voided, not applied");
    }
    let outs = c.outs.list();
    let mut d = ODraft::new(p.rate, FeeMode::Relay);
    // (Decision 206: of what an answer kept of the disputer's bond, a quarter of the bond to the stater, the rest to the
    // copy.)
    let (kq, kr) = c.kept_split(obj.value as i64);
    let (id, lid) = enter_hash(&mut d, lib, obj, &c.hash(), "statement", script, "KpfStmtApply", "apply", stated_head(age, c, true), age)?;
    if outs[0].key {
        d.payout(outs[0].value, &outs[0].to, "payment 0");
    } else {
        d.out(outs[0].value as u64, hash_spk(lib, &outs[0].to), Some((0, id)), "position", None);
    }
    keep_with(&mut d, script, lid, kr)?;
    d.fund(p.funds, &p.change_to);
    // (What of the bond is a note's is put in the note the rule writes, the entry after the first, which pays it
    // to its user's key when it is applied; the stater is paid the rest. Docs 15.21.)
    let first = if outs.len() >= 2 && c.outs.is_note(1) { Some(1) } else { None };
    let back = if first.is_some() { crate::reserve::note_back(c.kind, c.bond) } else { 0 };
    d.last(c.bond - back + kq, &c.stater_key, "the stater's bond", &p.change_to);
    for (i, o) in outs.iter().enumerate().skip(1).rev() {
        if c.outs.is_note(i) {
            let more = if Some(i) == first { back } else { 0 };
            d.out((o.value + more) as u64, hash_spk(lib, &o.to), Some((0, id)), "note", None);
        } else {
            d.payout(o.value, &o.to, "payment");
        }
    }
    d.finish()
}

/// `KpfStmtDisputePoint.dispute`: `disputer` disputes one point of a stated withdrawal on a position (0 the end, 2i - 1 row i, 2i
/// the price of row i), with a bond as large as the stater's.
pub fn point_dispute(lib: &[u8; 32], obj: &OLive<Statement>, script: &LibScript, disputer: [u8; 32], point: i64, p: Payer) -> Result<(OBuilt, Pointed)> {
    point_dispute_with(lib, obj, script, disputer, point, &[], p)
}

/// `point_dispute` with `hint` as its payload (docs/RESEARCH-COMMITTEE-ONCHAIN.md, form P: `post::dispute_payload`, the
/// committee, the market and the time whose price the dispute asks, and the position's legs; no script reads it, and a
/// member holds the legs to the statement's own transaction before it believes them).
pub fn point_dispute_with(lib: &[u8; 32], obj: &OLive<Statement>, script: &LibScript, disputer: [u8; 32], point: i64, hint: &[u8], p: Payer) -> Result<(OBuilt, Pointed)> {
    point_dispute_said(lib, obj, None, script, disputer, point, hint, p)
}

/// `point_dispute_with`, the statement's words `said` shown where it stands again (decision 366: the script counts its
/// rows by them, and takes a dispute of a price of one).
#[allow(clippy::too_many_arguments)]
pub fn point_dispute_said(lib: &[u8; 32], obj: &OLive<Statement>, said: Option<&[u8]>, script: &LibScript, disputer: [u8; 32], point: i64, hint: &[u8], p: Payer) -> Result<(OBuilt, Pointed)> {
    if obj.s.stands_again() && said.is_none_or(|w| point > 2 * crate::thin::rows_said(w)) {
        return invalid("the statement stands again: its words are shown, and the point is the price of a row of them (decision 366 of docs/DESIGN-STAKE-CAP.md)");
    }
    if !obj.s.takes_dispute(point) {
        return invalid("the statement stands again: it is disputed at a price of it (2i) that was not disputed yet, and at nothing else (decision 364 of docs/DESIGN-STAKE-CAP.md); freeze it where a price answered is a lie (`statement freeze`)");
    }
    point_dispute_as(lib, obj, said.filter(|_| obj.s.stands_again()), script, disputer, point, hint, p)
}

/// `point_dispute_said` with neither rule of a statement that stands again checked (a test's forgery).
#[allow(clippy::too_many_arguments)]
pub fn point_dispute_as(lib: &[u8; 32], obj: &OLive<Statement>, said: Option<&[u8]>, script: &LibScript, disputer: [u8; 32], point: i64, hint: &[u8], p: Payer) -> Result<(OBuilt, Pointed)> {
    let c = &obj.s;
    if !c.in_time(obj.daa) || !(crate::thin::KIND_POSITION_WITHDRAW..=crate::backed::KIND_C_TOK_SOLD).contains(&c.kind) || point < 0 {
        return invalid("the statement is not one on a position that landed in time, or the point is below zero");
    }
    if !c.stands_again() && (obj.daa as i64) >= c.last_dispute() {
        return invalid("the statement was written at or after the last time to dispute it: no dispute of it lands in time");
    }
    let next = Pointed { st: *c, disputer, point };
    let mut d = ODraft::new(p.rate, FeeMode::Relay);
    let mut args = stated_head(0, c, false);
    if let Some(w) = said {
        args[6] = bv(w.to_vec());
    }
    args.extend([bv(disputer.to_vec()), iv(point)]);
    let (id, lid) = enter_hash(&mut d, lib, obj, &c.hash(), "statement", script, "KpfStmtDisputePoint", "dispute", args, 0)?;
    d.out(obj.value + c.bond as u64, hash_spk(lib, &next.hash()), Some((0, id)), "disputed point", None);
    keep(&mut d, script, lid)?;
    d.fund(p.funds, &p.change_to);
    d.payload = hint.to_vec();
    Ok((d.finish()?, next))
}

/// `KpfStmtDisputePoint.dismiss`: a dispute that landed after the last time to dispute its statement is dismissed by anyone,
/// at once: the statement stands again, and of the disputer's bond a quarter is the stater's and a quarter
/// `rkey`'s, who dismissed it (half the stater's where a quarter is below 0.1 KAS); the rest is burned, at the
/// output before the stater's ([`dismiss_burned`]; review T31-5: no copy keeps it).
pub fn point_dismiss(lib: &[u8; 32], obj: &OLive<Pointed>, script: &LibScript, rkey: [u8; 32], p: Payer) -> Result<OBuilt> {
    let q = &obj.s;
    let c = &q.st;
    if !q.late(obj.daa) {
        return invalid("the dispute landed by the last time to dispute: it is answered, or lapses");
    }
    let (half, quarter) = (c.bond / 2, c.bond / 4);
    let split = quarter >= ANSWER_PAY_MIN;
    let mut d = ODraft::new(p.rate, FeeMode::Relay);
    let mut args = stated_head(0, &q.bound(), false);
    args.extend([bv(q.disputer.to_vec()), iv(q.point), bv(rkey.to_vec())]);
    let (id, lid) = enter_hash(&mut d, lib, obj, &q.hash(), "disputed point", script, "KpfStmtDisputePoint", "dismiss", args, 0)?;
    d.out(obj.value - c.bond as u64, hash_spk(lib, &q.dismissed().hash()), Some((0, id)), "statement", None);
    keep(&mut d, script, lid)?;
    d.fund(p.funds, &p.change_to);
    if split {
        d.last(quarter, &rkey, "a quarter of the bond lost, to who dismissed it", &p.change_to);
        d.out(burn_of(dismiss_burned(c)), crate::lock::burn_spk(), None, "half of the bond lost, burned", None);
        d.payout(quarter, &c.stater_key, "a quarter of the bond lost, to the stater");
    } else {
        d.last_script(burn_of(dismiss_burned(c)), crate::lock::burn_spk(), "half of the bond lost, burned", &p.change_to);
        d.payout(half, &c.stater_key, "half of the bond lost, to the stater");
    }
    d.finish()
}

/// `KpfStmtDisputePoint.lapse`: a disputed point nobody answered within the dispute period, or
/// [`crate::thin::P_PRICE`] where that is longer (`Pointed::lapse_age`): the position again, holding what it held, both
/// bonds back (kinds 5 and up: at the stater's cost), and what an earlier answer kept of a bond in the copy. Only of a
/// dispute that landed by the last time to dispute.
pub fn point_lapse(lib: &[u8; 32], obj: &OLive<Pointed>, script: &LibScript, p: Payer) -> Result<OBuilt> {
    let q = &obj.s;
    let c = &q.st;
    if q.late(obj.daa) {
        return invalid("the dispute landed after the last time to dispute: it is dismissed, and lapses nothing");
    }
    let age = q.lapse_age() as u64;
    let mut d = ODraft::new(p.rate, FeeMode::Relay);
    let mut args = stated_head(age, &q.bound(), false);
    args.extend([bv(q.disputer.to_vec()), iv(q.point)]);
    let (id, lid) = enter_hash(&mut d, lib, obj, &q.hash(), "disputed point", script, "KpfStmtDisputePoint", "lapse", args, age)?;
    let more = obj.value as i64 - 2 * c.bond - c.held;
    d.out(c.held as u64, hash_spk(lib, &c.position), Some((0, id)), "position", None);
    if c.kind >= crate::thin::KIND_RESERVE_WITHDRAW && c.kind != crate::backed::KIND_C_ENTER {
        // (A point of a withdrawal, of an old leg opening or of a statement on a reserve-backed position that nobody answered: the
        // prices are the stater's to show. Its bond is lost, half to the disputer. A leg opening of the new form is
        // two parties' trade: it ends at nobody's cost.)
        // (What of the stater's bond is a note's is no part of what the point costs: it goes back. Docs 15.21.)
        let back = crate::reserve::note_back(c.kind, c.bond);
        let half = (c.bond - back) / 2;
        // (The other half is burned, at the output before the disputer's: neither the copy nor a fee takes it, so no
        // pool pays the committee's members for a silence and no sender takes it as its fee. Step 1; K1, K2, Z8.)
        let burned = lapse_burned(c);
        keep_with(&mut d, script, lid, more)?;
        d.fund(p.funds, &p.change_to);
        if back > 0 {
            d.last(back, &c.stater_key, "what the statement's note would have held, back to the stater", &p.change_to);
            d.out(burned as u64, crate::lock::burn_spk(), None, "half of the stater's bond, burned", None);
        } else {
            d.last_script(burned as u64, crate::lock::burn_spk(), "half of the stater's bond, burned", &p.change_to);
        }
        d.payout(c.bond + half, &q.disputer, "the disputer's bond, and half of the rest of the stater's");
        return Ok(d.finish()?);
    }
    keep_with(&mut d, script, lid, more)?;
    d.fund(p.funds, &p.change_to);
    d.last(c.bond, &c.stater_key, "the stater's bond", &p.change_to);
    d.payout(c.bond, &q.disputer, "the disputer's bond");
    Ok(d.finish()?)
}

/// What `KpfStmtDisputePoint.lapse` burns of a lapsed point's stater's bond (kinds 5 and up but a leg opening): the half that is
/// not the disputer's, of the bond less what its note would have held. Nothing for the other kinds (both bonds back).
pub fn lapse_burned(c: &Statement) -> i64 {
    if c.kind >= crate::thin::KIND_RESERVE_WITHDRAW && c.kind != crate::backed::KIND_C_ENTER {
        let back = crate::reserve::note_back(c.kind, c.bond);
        c.bond - back - (c.bond - back) / 2
    } else {
        0
    }
}

/// The least quarter of a bond that a right answer pays to who answered (`ends` of the answering scripts): two
/// outputs of less fit in no transaction, and the stater then has half, in one output (review 50, F77). 0.1 KAS:
/// beside the output of an object that holds a note's least (0.2 KAS: 200,000 of a block's 500,000 in storage
/// mass) two outputs of 0.05 KAS fit no block (found after review T13: docs 17.8h, X1).
pub const ANSWER_PAY_MIN: i64 = 10_000_000;

/// What whoever answers a point right is paid of the disputer's bond, where the bond holds twice it (decision 206 of
/// docs/DESIGN-STAKE-CAP.md): the rest is kept in the object, shared at the apply or given at a void.
pub const ANSWER_PAY: i64 = 10_000_000;

/// Whether the answer `script` keeps the disputer's bond in the object at a right point (decision 206): the answers of
/// the library of the live forms, `KpfStmtAnswerRow` and every `KpfBiAnswer*` but `KpfBiAnswerNoPrice`; the shared
/// answers only the 171 family's and the thin family's objects reach share it as before.
pub fn answer_keeps(script: &str) -> bool {
    script == "KpfStmtAnswerRow" || (script.starts_with("KpfBiAnswer") && script != "KpfBiAnswerNoPrice")
}

/// The tail of a right answer that keeps the disputer's bond (decision 206): `pay` to `rkey` at the last output. Where
/// `rkey` funds the answer (`p.change_to`) and its coins hold the pay and `VOID_FOLD_ROOM` more, the pay is the funder's
/// change, the last output, and no output of 0.1 KAS of its own is written (it would weigh 100,000 grams of storage mass,
/// the whole of a standard transaction's: decision 217 of docs/DESIGN-STAKE-CAP.md).
pub(crate) fn right_pay(d: &mut ODraft, pay: i64, rkey: &[u8; 32], p: &Payer) {
    let funds: i64 = p.funds.iter().map(|u| u.amount as i64).sum();
    if pay > 0 && *rkey == p.change_to && funds >= pay + VOID_FOLD_ROOM {
        d.fund_inputs(p.funds);
        d.pad(0, &p.change_to);
        d.change_out(&p.change_to, "the change, with the answer's pay");
    } else {
        d.fund(p.funds, &p.change_to);
        if pay > 0 {
            d.last(pay, rkey, "who answered", &p.change_to);
        }
    }
}

/// What a right answer pays whoever answered of a disputer's bond `bond` where the answer keeps the rest.
pub fn answer_pay(bond: i64) -> i64 {
    if bond >= 2 * ANSWER_PAY {
        ANSWER_PAY
    } else {
        0
    }
}

/// How the answer of a point ends (`ends` of the answering scripts): right, the statement stands again, and of the
/// disputer's bond a quarter is the stater's and a quarter `rkey`'s, who answered (half stays in the copy); wrong, the position again, the disputer's bond back and half of the stater's to
/// `rkey`. `more` adds what stands between the script's output and the funding (a citing copy's output).
#[allow(clippy::too_many_arguments)]
fn point_ends(d: &mut ODraft, lib: &[u8; 32], obj: &OLive<Pointed>, script: &LibScript, id: Hash, lid: Hash, right: bool, rkey: [u8; 32], cite: Option<(&LibScript, usize)>, p: Payer) -> Result<()> {
    let q = &obj.s;
    let c = &q.st;
    let half = c.bond / 2;
    // (A quarter each to the stater and to who answered where a quarter is a payable amount; else half to the
    // stater, in one output: two outputs of less fit in no transaction.)
    let split = right && c.bond / 4 >= ANSWER_PAY_MIN;
    let quarter = c.bond / 4;
    if right && answer_keeps(script.s) {
        // (Decision 206: whoever answered has ANSWER_PAY; the rest of the disputer's bond stays in the object.)
        let pay = answer_pay(c.bond);
        d.held_to(crate::thin::RIGHT_AGE);
        d.out(obj.value - pay as u64, hash_spk(lib, &q.stood().hash()), Some((0, id)), "statement", None);
        keep_with(d, script, lid, 0)?;
        if let Some((copy, at)) = cite {
            cite_out(d, copy, at, lid)?;
        }
        crate::thin_build::right_pay(d, pay, &rkey, &p);
        return Ok(());
    }
    if right {
        d.out(obj.value - c.bond as u64, hash_spk(lib, &q.stood().hash()), Some((0, id)), "statement", None);
    } else {
        d.out(obj.value - 2 * c.bond as u64, hash_spk(lib, &c.position), Some((0, id)), "position", None);
    }
    keep_with(d, script, lid, if split { c.bond - 2 * quarter } else { c.bond - half })?;
    if let Some((copy, at)) = cite {
        cite_out(d, copy, at, lid)?;
    }
    d.fund(p.funds, &p.change_to);
    if right {
        if split {
            d.last(quarter, &rkey, "a quarter of the bond lost, to who answered", &p.change_to);
            d.payout(quarter, &c.stater_key, "a quarter of the bond lost, to the stater");
        } else {
            d.last(half, &c.stater_key, "half of the bond lost, to the stater", &p.change_to);
        }
    } else {
        d.last(c.bond, &q.disputer, "the disputer's bond", &p.change_to);
        d.payout(half, &rkey, "half of the bond lost, to who answered");
    }
    Ok(())
}

/// The arguments the three answers of a point share after the object's opening.
fn point_args(q: &Pointed, tk: &PosWithdraw, at: i64, rkey: [u8; 32], verdict: bool) -> Vec<Arg> {
    point_args_said(q, tk.said(), at, rkey, verdict)
}

fn point_args_said(q: &Pointed, said: Vec<u8>, at: i64, rkey: [u8; 32], verdict: bool) -> Vec<Arg> {
    let c = &q.bound();
    vec![iv(c.t0), bv(said), bv(c.outs.hash().to_vec()), iv(c.bond), bv(c.stater_key.to_vec()), iv(c.dispute_period), iv(c.max_delay), iv(c.held)]
        .into_iter()
        .chain([bv(q.disputer.to_vec()), iv(q.point), iv(at), bv(rkey.to_vec()), iv(verdict as i64)])
        .collect()
}

fn point_open(obj: &OLive<Pointed>, tk: &PosWithdraw, at: i64, want: impl Fn(i64) -> bool) -> Result<usize> {
    let q = &obj.s;
    if q.st.arg != tk.arg() || !(crate::thin::KIND_POSITION_WITHDRAW..=crate::thin::KIND_POSITION_CLOSE).contains(&q.st.kind) || !want(at) {
        return invalid("the statement is not the one given, or the point is not one this script answers");
    }
    Ok(((at + 1) / 2) as usize)
}

/// `KpfStmtAnswerRow.answer`: the point 2i - 1 of a stated withdrawal is answered with the leg the trace has at i. Returns the
/// verdict (the model's, `row_right`; with `force` the one given, for whoever tests that the script refuses it).
#[allow(clippy::too_many_arguments)]
pub fn answer_row(lib: &[u8; 32], obj: &OLive<Pointed>, tk: &PosWithdraw, leg: &crate::cross::XLeg, script: &LibScript, rkey: [u8; 32], p: Payer, force: Option<bool>) -> Result<(OBuilt, bool)> {
    let i = ((obj.s.point + 1) / 2) as usize;
    let prev = if i >= 2 && i <= tk.rows.len() { tk.rows[i - 2].g } else { [0; 32] };
    answer_row_at(lib, obj, tk, obj.s.point, &prev, leg, script, rkey, p, force)
}

/// As `answer_row`, of the point `at` (the one disputed, or any other that is answered wrong), the row's chain opened
/// by `prev` and the leg: where `prev` is not the chain of the row before, the row is wrong.
#[allow(clippy::too_many_arguments)]
pub fn answer_row_at(lib: &[u8; 32], obj: &OLive<Pointed>, tk: &PosWithdraw, at: i64, prev: &[u8; 32], leg: &crate::cross::XLeg, script: &LibScript, rkey: [u8; 32], p: Payer, force: Option<bool>) -> Result<(OBuilt, bool)> {
    let n = tk.rows.len();
    // (A point beyond the trace, odd or even, is answered here: right.)
    let i = point_open(obj, tk, at, |pt| pt >= 1 && (pt % 2 == 1 || pt > 2 * n as i64))?;
    let q = &obj.s;
    let right = if i > n {
        force.unwrap_or(true)
    } else {
        let before = if i == 1 { crate::thin::Row::ZERO } else { tk.rows[i - 2] };
        let leave = (tk.skip == i as i64).then(|| tk.leave.unwrap_or((crate::reserve::Head::EMPTY, 0)));
        // (A row that carries the seed of every chain is wrong whatever chain and leg are shown.)
        // (A row the statement cuts: docs/DESIGN-LAYOUT-W3.md, 3.1.)
        match (force, crate::thin::row_judged_cut(crate::thin::KIND_POSITION_CLOSE, prev, leg, &before, &tk.rows[i - 1], leave, tk.side, tk.cut_at(i - 1))) {
            (Some(v), _) => v,
            (None, Some(v)) => v,
            (None, None) => return invalid("the chain and the leg given do not open the row's chain: the row is answered by neither verdict"),
        }
    };
    if force.is_none() && at != q.point && right {
        return invalid("a point other than the one disputed is answered only where it is wrong");
    }
    let c = &q.st;
    let mut d = ODraft::new(p.rate, FeeMode::Relay);
    let mut args = vec![bv(vec![0; 24]), bv(sm8(0).to_vec()), iv(pinned::kit().object_len() as i64), bv(c.position.to_vec()), iv(c.kind)];
    args.extend(point_args(q, tk, at, rkey, right));
    args.extend([bv(prev.to_vec()), bv(crate::thin::leg_bytes(leg))]);
    let (id, lid) = enter_hash(&mut d, lib, obj, &q.hash(), "disputed point", script, "KpfStmtAnswerRow", "answer", args, 0)?;
    point_ends(&mut d, lib, obj, script, id, lid, right, rkey, None, p)?;
    Ok((d.finish()?, right))
}

/// `KpfStmtAnswerPrice.answer`: the point 2i is answered with the committee's price for the leg's market at the
/// statement's time, in a citation (the chain view is set first).
#[allow(clippy::too_many_arguments)]
pub fn answer_price(lib: &[u8; 32], obj: &OLive<Pointed>, position: &Position, tk: &PosWithdraw, script: &LibScript, cite: (&LibScript, &Cited), rkey: [u8; 32], p: Payer, force: Option<bool>) -> Result<(OBuilt, bool)> {
    let at = obj.s.point;
    let i = point_open(obj, tk, at, |pt| pt >= 2 && pt % 2 == 0)?;
    let q = &obj.s;
    let c = &q.st;
    if position.hash() != c.position || i > position.legs.len() || i > tk.rows.len() {
        return invalid("the position is not the one the statement is on");
    }
    let (l, n) = (&position.legs[i - 1], &cite.1.note);
    if n.committee != l.committee || n.market != l.market || n.t0 != c.t0 || n.spread_bps * 4 > position.t.g_bps {
        return invalid("the citation is not of the leg's committee and market and the statement's time, or the committee's spread leaves the tolerance no margin");
    }
    // (The row's chain is opened by the position's own chain before the leg: where the trace's is another, wrong.)
    let prev = position.legs[..i - 1].iter().fold([0u8; 32], |g, x| crate::committee::blake2b(&[&g[..], &crate::thin::leg_bytes(x)].concat()));
    let before_g = if i >= 2 { tk.rows[i - 2].g } else { [0; 32] };
    let right = force.unwrap_or_else(|| prev == before_g && crate::thin::price_right(l, &tk.rows[i - 1], n.price, position.t.g_bps));
    let mut d = ODraft::new(p.rate, FeeMode::Relay);
    let who: Vec<u8> = [0i64, 2, 2].iter().flat_map(|w| sm8(*w)).collect();
    let mut args = vec![bv(who), bv(sm8(0).to_vec()), iv(pinned::kit().object_len() as i64), bv(position.terms()), bv(position.legs_root().to_vec()), bv(position.moving()), iv(c.kind)];
    args.extend(point_args(q, tk, at, rkey, right));
    args.extend([bv(prev.to_vec()), bv(crate::thin::leg_bytes(l))]);
    // (The seed of the reserve's id: read where the leg is a token leg, whose committee is its reserve's.)
    args.push(bv(vec![0u8; 32]));
    let (id, lid) = enter_hash(&mut d, lib, obj, &q.hash(), "disputed point", script, "KpfStmtAnswerPrice", "answer", args, 0)?;
    let (at, _) = cite_in(&mut d, lib, cite.0, cite.1)?;
    point_ends(&mut d, lib, obj, script, id, lid, right, rkey, Some((cite.0, at)), p)?;
    Ok((d.finish()?, right))
}

/// `KpfStmtAnswerWithdraw.answer`: the point 0 is answered: whether the last row is the position's and the withdrawal keeps the rule.
#[allow(clippy::too_many_arguments)]
pub fn answer_withdraw(lib: &[u8; 32], obj: &OLive<Pointed>, position: &Position, tk: &PosWithdraw, script: &LibScript, rkey: [u8; 32], p: Payer, force: Option<bool>) -> Result<(OBuilt, bool)> {
    point_open(obj, tk, 0, |pt| pt == 0)?;
    let q = &obj.s;
    let other = q.point != 0;
    let c = &q.st;
    if position.hash() != c.position {
        return invalid("the position is not the one the statement is on");
    }
    let liq = c.kind != crate::thin::KIND_POSITION_WITHDRAW;
    let held = c.held;
    let right = force.unwrap_or_else(|| if liq { position.step_end_right(c.kind, tk, &c.stater_key, &c.outs, held) } else { position.end_right(tk, &c.stater_key, &c.outs, held) });
    if force.is_none() && other && right {
        return invalid("a point other than the one disputed is answered only where it is wrong");
    }
    let mut d = ODraft::new(p.rate, FeeMode::Relay);
    let mut args = vec![bv(vec![0; 24]), bv(sm8(0).to_vec()), iv(pinned::kit().object_len() as i64), bv(position.terms()), bv(position.legs_root().to_vec()), bv(position.moving())];
    if liq {
        args.push(iv(c.kind));
    }
    args.extend(point_args(q, tk, 0, rkey, right));
    // (The end of a withdrawal by `KpfStmtAnswerWithdraw`, of a partial liquidation by `KpfStmtAnswerClose`: the script given is the kind's.)
    let (id, lid) = enter_hash(&mut d, lib, obj, &q.hash(), "disputed point", script, if liq { "KpfStmtAnswerClose" } else { "KpfStmtAnswerWithdraw" }, "answer", args, 0)?;
    point_ends(&mut d, lib, obj, script, id, lid, right, rkey, None, p)?;
    Ok((d.finish()?, right))
}

// ---------------------------------------------------------------- the reserve

/// Through an anchor of the registry: the object of the state hash `h` enters holding `value`, the script goes on,
/// and the anchor is written again.
#[allow(clippy::too_many_arguments)]
fn enters_hash(d: &mut ODraft, lib: &[u8; 32], anchor: &Anchor, script: &LibScript, name: &'static str, entry: &'static str, args: Vec<Arg>, h: &[u8; 32], value: u64, label: &str) -> Result<Hash> {
    let (id, lid) = enter(d, lib, anchor, TObj::Anchor, script, name, entry, args, 0)?;
    d.out(value, hash_spk(lib, h), Some((0, id)), label, None);
    keep(d, script, lid)?;
    d.out(anchor.value, object_spk(lib, &TObj::Anchor), Some((0, id)), "anchor", None);
    Ok(id)
}

fn slot_head() -> Vec<Arg> {
    vec![bv(vec![0; 24]), bv(sm8(0).to_vec()), iv(pinned::kit().object_len() as i64)]
}

/// What the id of the reserve a `KpfResOpen` through `anchor` opens is the hash of, beside its committee: the hash
/// of the anchor's outpoint.
pub fn reserve_seed(anchor: &Anchor) -> [u8; 32] {
    crate::committee::blake2b(&[&anchor.op.transaction_id.as_bytes()[..], &sm8(anchor.op.index as i64)].concat())
}

/// The id of the reserve a `KpfResOpen` through `anchor` opens for the committee `committee`, with the terms and
/// periods of `reserve`: a leg opens in a position under it only if the leg's committee is that one and the position's
/// terms and periods are those.
pub fn reserve_id(anchor: &Anchor, committee: &[u8; 32], reserve: &crate::reserve::Reserve) -> [u8; 32] {
    crate::reserve::reserve_sid(&reserve_seed(anchor), committee, &reserve.terms(), &reserve.moving()[93..120])
}

/// `KpfResOpen`: `owner` opens a reserve of the terms `t` through an anchor, holding `held`.
#[allow(clippy::too_many_arguments)]
pub fn reserve_open(lib: &[u8; 32], anchor: &Anchor, script: &LibScript, t: crate::cross::XTerms, committee: [u8; 32], owner: [u8; 32], held: i64, expiry: i64, dispute_daa: i64, bond_bps: i64, p: Payer) -> Result<(OBuilt, crate::reserve::Reserve)> {
    let mut reserve = crate::reserve::Reserve::opened(t, owner, held, expiry, dispute_daa, bond_bps, [0; 32]);
    reserve.sid = reserve_id(anchor, &committee, &reserve);
    let mut d = ODraft::new(p.rate, FeeMode::Relay);
    let mut args = slot_head();
    args.extend([bv(reserve.terms()), bv(reserve.moving()), bv(committee.to_vec()), Arg::Sig(owner)]);
    enters_hash(&mut d, lib, anchor, script, "KpfResOpen", "open", args, &reserve.hash(), (held + crate::reserve::RESERVE_CARRIER) as u64, "reserve")?;
    d.fund(p.funds, &p.change_to);
    Ok((d.finish()?, reserve))
}

/// `KpfBackedOpen`: the two parties open the reserve-backed position `a` (no leg yet; its reserve named) through an anchor.
pub fn position_open(lib: &[u8; 32], anchor: &Anchor, script: &LibScript, a: &Position, seed: [u8; 32], committee: [u8; 32], p: Payer) -> Result<OBuilt> {
    if a.reserve.is_none() || !a.legs.is_empty() || a.a_margin < 0 || a.b_margin < 0 || a.pot() <= 0 {
        return invalid("a reserve-backed position is opened with its reserve named, no leg, and margins that hold something");
    }
    if a.reserve != Some(crate::reserve::reserve_sid(&seed, &committee, &a.terms(), &a.periods())) {
        return invalid("a reserve-backed position has its reserve's terms, max delay, dispute period and bond rate: the reserve's id is of them, of its committee and of its opening (the seed)");
    }
    if a.dispute_period == 0 {
        return invalid("a reserve-backed position of 171 bytes has a dispute period: a reserve of none is of a bilateral registry, and backs no such position (review IR8-3)");
    }
    position_open_as(lib, anchor, script, a, seed, committee, p)
}

/// As `position_open`, the position as it is given (for whoever tests what the script refuses).
pub fn position_open_as(lib: &[u8; 32], anchor: &Anchor, script: &LibScript, a: &Position, seed: [u8; 32], committee: [u8; 32], p: Payer) -> Result<OBuilt> {
    let mut d = ODraft::new(p.rate, FeeMode::Relay);
    let mut args = slot_head();
    args.extend([bv(a.terms()), bv(a.moving()), bv(seed.to_vec()), bv(committee.to_vec()), Arg::Sig(a.a_key), Arg::Sig(a.b_key)]);
    enters_hash(&mut d, lib, anchor, script, "KpfBackedOpen", "open", args, &a.hash(), a.pot() as u64, "position")?;
    d.fund(p.funds, &p.change_to);
    d.finish()
}

/// `KpfBackedDeposit` on any object of a moving part of 171 bytes: `side`'s key adds `delta` to its margin.
#[allow(clippy::too_many_arguments)]
fn add_c<T>(lib: &[u8; 32], obj: &OLive<T>, script: &LibScript, fixed: [u8; 32], moving: Vec<u8>, side: i64, key: [u8; 32], delta: i64, next: [u8; 32], label: &str, p: Payer) -> Result<OBuilt> {
    if delta <= 0 {
        return invalid("what is added is above zero");
    }
    let h = crate::committee::blake2b(&[&[0x20][..], &fixed, &moving].concat());
    let mut d = ODraft::new(p.rate, FeeMode::Relay);
    // (A reserve is added to at any time, a note's least or more at a time: review 56, F101. A position says the time
    // before which nothing is done on it at will, and the transaction shows an input that landed at or after it:
    // review 57, F104.)
    let reserve = moving.get(34..66).is_some_and(|k| k.iter().all(|x| *x == 0));
    if reserve && delta < crate::reserve::NOTE_MIN {
        return invalid("a reserve is added to by a note's least or more at a time");
    }
    let f = if reserve { 0 } else { at_will_input(moving.get(85..93).map(crate::state::int8).unwrap_or(0), obj.daa, p.funds)? };
    let mut args = slot_head();
    args.extend([bv(fixed.to_vec()), bv(moving), iv(side), iv(delta), iv(f), Arg::Sig(key)]);
    let (id, lid) = enter_hash(&mut d, lib, obj, &h, label, script, "KpfBackedDeposit", "deposit", args, 0)?;
    d.out(obj.value + delta as u64, hash_spk(lib, &next), Some((0, id)), label, None);
    keep(&mut d, script, lid)?;
    d.fund(p.funds, &p.change_to);
    d.finish()
}

/// `KpfBackedDeposit`: a reserve's holder adds `delta` to what it holds.
pub fn reserve_deposit(lib: &[u8; 32], reserve: &OLive<crate::reserve::Reserve>, script: &LibScript, delta: i64, p: Payer) -> Result<(OBuilt, crate::reserve::Reserve)> {
    let s = &reserve.s;
    let next = crate::reserve::Reserve { held: s.held + delta, ..*s };
    Ok((add_c(lib, reserve, script, s.fixed_hash(), s.moving(), crate::cross::SIDE_A, s.owner, delta, next.hash(), "reserve", p)?, next))
}

/// A leaf of a reserve's tree of option rows as a script is shown it, 138 bytes (the row without its tag).
fn leaf138(r: &crate::ledger::Row) -> Vec<u8> {
    r.bytes()[9..].to_vec()
}

fn beside192(b: &[[u8; 32]; crate::ledger::DEPTH]) -> Vec<u8> {
    b.iter().flat_map(|h| h.to_vec()).collect()
}

/// `KpfResPutRowOption.put` (docs 17.8j, 4): a reserve's holder lists the option row `key`, at the empty place `place`, by the row
/// `r` of the four (the market's futures row, or an empty place for its head); `place_day`: the empty place of the
/// expiry's leaf, where none stands for the row's market and expiry. The reserve and its ledger after.
#[allow(clippy::too_many_arguments)]
pub fn put_row_option(lib: &[u8; 32], reserve: &OLive<crate::reserve::Reserve>, ledger: &crate::ledger::Ledger, script: &LibScript, key: crate::ledger::Key, scale: i64, limit: i64, r: usize, place: usize, place_day: Option<usize>, p: Payer) -> Result<(OBuilt, crate::reserve::Reserve, crate::ledger::Ledger)> {
    use crate::ledger::{Key, Row};
    let s = &reserve.s;
    let (next, after) = s.row_in(ledger, key, scale, limit, r, place, place_day)?;
    let before = ledger.before(&key).ok_or_else(|| Error::Invalid("the key is in the ledger".into()))?;
    let sb = ledger.shown(&before.key).ok_or_else(|| Error::Invalid("the leaf before is no leaf".into()))?;
    let named = ledger.leaves.iter().flatten().find(|x| x.key != Key::HEAD && x.key.hash() == before.next).map_or(Key::HEAD, |x| x.key);
    // (Each path is against the ledger as the write before it left them.)
    let mut b1 = ledger.clone();
    b1.leaves[sb.place] = Some(Row { next: key.hash(), ..before });
    let day = Key::day_of(key.market, key.day);
    let (mode, leafd, pd, beside_d) = match place_day {
        Some(pd) => {
            let mut b2 = b1.clone();
            b2.leaves[place] = Some(Row { key, scale, price_max: limit, net: 0, gross: 0, entered: 0, next: day.hash() });
            (1, vec![0u8; 138], pd, b2.beside(pd))
        }
        None => {
            let sd = ledger.shown(&day).ok_or_else(|| Error::Invalid("the expiry's leaf does not stand".into()))?;
            (0, leaf138(&sd.row), sd.place, sd.beside)
        }
    };
    let mut d = ODraft::new(p.rate, FeeMode::Relay);
    let mut args = slot_head();
    args.extend([bv(s.terms()), bv(s.moving()), bv(s.rows_bytes()), bv(s.books_head()), bv(leaf138(&before)), iv(sb.place as i64), bv(beside192(&sb.beside)), bv(named.bytes()), iv(key.day), iv(key.of), iv(key.strike), bv(key.market.to_vec()), iv(scale), iv(limit), iv(r as i64), iv(place as i64), bv(beside192(&b1.beside(place))), iv(mode), bv(leafd), iv(pd as i64), bv(beside192(&beside_d)), Arg::Sig(s.owner)]);
    let (id, lid) = enter_hash(&mut d, lib, reserve, &s.hash(), "reserve", script, "KpfResPutRowOption", "put", args, 0)?;
    d.out(reserve.value, hash_spk(lib, &next.hash()), Some((0, id)), "reserve", None);
    keep(&mut d, script, lid)?;
    d.fund(p.funds, &p.change_to);
    Ok((d.finish()?, next, after))
}

/// `KpfResRemoveRowOption.out` (docs 17.8j, 4): the leaf `key` (an option row of no unit, or an expiry's leaf whose expiry has no row) is
/// taken out of a reserve's ledger. An option row by its owner, by its expiry leaf written, or by its reserve's call.
pub fn remove_row_option(lib: &[u8; 32], reserve: &OLive<crate::reserve::Reserve>, ledger: &crate::ledger::Ledger, script: &LibScript, key: &crate::ledger::Key, by: crate::reserve::RowOutBy, p: Payer) -> Result<(OBuilt, crate::reserve::Reserve, crate::ledger::Ledger)> {
    use crate::ledger::Key;
    use crate::reserve::RowOutBy;
    let s = &reserve.s;
    let (next, after) = s.row_out(ledger, key, by)?;
    let sr = ledger.shown(key).ok_or_else(|| Error::Invalid("no leaf of the key".into()))?;
    let before = ledger.namer(key).ok_or_else(|| Error::Invalid("no leaf names the key".into()))?;
    let pb = ledger.place_of(&before.key).ok_or_else(|| Error::Invalid("the leaf before is no leaf".into()))?;
    let mut b1 = ledger.clone();
    b1.leaves[sr.place] = None;
    let r = s.rows.iter().position(|x| x.key == Key::futures(key.market)).ok_or_else(|| Error::Invalid("the market has no row among the four".into()))?;
    let nothing = (vec![0u8; 138], 0usize, vec![0u8; 192]);
    let (mode, (leafd, pd, beside_d), sig) = match by {
        _ if key.is_day() => (0, nothing, bv(vec![0u8; 65])),
        RowOutBy::Owner => (0, nothing, Arg::Sig(s.owner)),
        RowOutBy::DayWritten => {
            let sd = ledger.shown(&Key::day_of(key.market, key.day)).ok_or_else(|| Error::Invalid("the expiry's leaf does not stand".into()))?;
            (1, (leaf138(&sd.row), sd.place, beside192(&sd.beside)), bv(vec![0u8; 65]))
        }
        RowOutBy::Called => (2, nothing, bv(vec![0u8; 65])),
    };
    let mut d = ODraft::new(p.rate, FeeMode::Relay);
    let mut args = slot_head();
    args.extend([bv(s.terms()), bv(s.moving()), bv(s.rows_bytes()), bv(s.books_head()), bv(leaf138(&sr.row)), iv(sr.place as i64), bv(beside192(&sr.beside)), bv(leaf138(&before)), iv(pb as i64), bv(beside192(&b1.beside(pb))), iv(r as i64), iv(mode), bv(leafd), iv(pd as i64), bv(beside_d), sig]);
    let (id, lid) = enter_hash(&mut d, lib, reserve, &s.hash(), "reserve", script, "KpfResRemoveRowOption", "out", args, 0)?;
    d.out(reserve.value, hash_spk(lib, &next.hash()), Some((0, id)), "reserve", None);
    keep(&mut d, script, lid)?;
    d.fund(p.funds, &p.change_to);
    Ok((d.finish()?, next, after))
}

/// The address of a reserve's note of an expiry: the fee pool's script with the note's state (under the library's id).
pub fn expiry_price_spk(n: &crate::reserve::DayNote) -> ScriptPublicKey {
    pay_to_script_hash_script(&pinned::kit().fee_pool(&n.hash()))
}

/// `KpfResWriteExpiry` (docs 17.8j, D1): the expiry's leaf of a market and an expiry is written. `by`: the committee's price note of the
/// expiry, the reserve's seed (`price`); or nothing (`none`: the payer's first coin landed at or after the fallback's
/// time). Output 0 the reserve, 1 the script; then the committee's note as it is (`price`), and the reserve's note.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn write_expiry(lib: &[u8; 32], reserve: &OLive<crate::reserve::Reserve>, ledger: &crate::ledger::Ledger, script: &LibScript, market: [u8; 32], day: i64, by: Option<(&OLive<crate::thin::Day>, [u8; 32])>, p: Payer) -> Result<(OBuilt, crate::reserve::Reserve, crate::ledger::Ledger, crate::reserve::DayNote)> {
    let (next, after, note) = reserve.s.day_in(ledger, market, day, by.map(|(n, _)| n.s.price))?;
    Ok((write_expiry_as(lib, reserve, ledger, script, market, day, by, next, note, p)?, next, after, note))
}

/// As `write_expiry`, the reserve after and the note said (for whoever tests what the script refuses).
#[allow(clippy::too_many_arguments)]
pub fn write_expiry_as(lib: &[u8; 32], reserve: &OLive<crate::reserve::Reserve>, ledger: &crate::ledger::Ledger, script: &LibScript, market: [u8; 32], day: i64, by: Option<(&OLive<crate::thin::Day>, [u8; 32])>, next: crate::reserve::Reserve, note: crate::reserve::DayNote, p: Payer) -> Result<OBuilt> {
    use crate::ledger::Key;
    let s = &reserve.s;
    let sl = ledger.shown(&Key::day_of(market, day)).ok_or_else(|| Error::Invalid("no leaf of the market and the expiry".into()))?;
    let mut d = ODraft::new(p.rate, FeeMode::Relay);
    let who: Vec<u8> = [0i64, if by.is_some() { 2 } else { 0 }, 0].iter().flat_map(|w| sm8(*w)).collect();
    let mut args = vec![bv(who), bv(sm8(0).to_vec()), iv(pinned::kit().object_len() as i64), bv(s.terms()), bv(s.moving()), bv(s.rows_bytes()), bv(s.books_head()), bv(leaf138(&sl.row)), iv(sl.place as i64), bv(beside192(&sl.beside))];
    match by {
        Some((n, seed)) => {
            let r = s.rows.iter().position(|x| x.key == Key::futures(market)).unwrap_or(0);
            args.extend([iv(r as i64), bv(seed.to_vec()), bv(n.s.committee.to_vec()), iv(n.s.price), iv(n.s.spread_bps), iv(2), iv(3)]);
            let (id, lid) = enter_hash(&mut d, lib, reserve, &s.hash(), "reserve", script, "KpfResWriteExpiry", "price", args, 0)?;
            d.contract(n, OWhich::T(FEE_POOL), expiry_note_script(&n.s), "go", vec![iv(1), iv(1)], "expiry's price note", 0);
            d.out(reserve.value, hash_spk(lib, &next.hash()), Some((0, id)), "reserve", None);
            keep(&mut d, script, lid)?;
            d.out(n.value, expiry_note_spk(&n.s), Some((1, lid)), "expiry's price note", None);
            d.out(crate::thin::DAY_MIN as u64, expiry_price_spk(&note), Some((1, lid)), "reserve's note of the expiry", None);
        }
        None => {
            args.extend([iv(2), iv(2)]);
            let (id, lid) = enter_hash(&mut d, lib, reserve, &s.hash(), "reserve", script, "KpfResWriteExpiry", "fallback", args, 0)?;
            d.out(reserve.value, hash_spk(lib, &next.hash()), Some((0, id)), "reserve", None);
            keep(&mut d, script, lid)?;
            d.out(crate::thin::DAY_MIN as u64, expiry_price_spk(&note), Some((1, lid)), "reserve's note of the expiry", None);
        }
    }
    d.fund(p.funds, &p.change_to);
    d.finish()
}

/// `KpfBackedExpireLeg.expire` (docs 17.8j, D3): the ended option leg `k` of a position leaves it and its row of the reserve's
/// tree `ledger`, at the expiry price, in one transaction that spends both. Output 0 the reserve, 1 the script, 2 the
/// position.
#[allow(clippy::type_complexity)]
pub fn expire_leg(lib: &[u8; 32], reserve: &OLive<crate::reserve::Reserve>, ledger: &crate::ledger::Ledger, position: &OLive<Position>, k: usize, script: &LibScript, p: Payer) -> Result<(OBuilt, crate::reserve::Reserve, crate::ledger::Ledger, Position, i64, Option<crate::reserve::Claim>)> {
    let (next, after, pos, delta, claim) = reserve.s.day_end(ledger, &position.s, k, position.value as i64, position.daa as i64)?;
    Ok((expire_leg_as(lib, reserve, ledger, position, k, next, &pos, delta, claim, script, p)?, next, after, pos, delta, claim))
}

/// As `expire_leg`, the reserve and the position after and what moves said (for whoever tests what the script refuses).
#[allow(clippy::too_many_arguments)]
pub fn expire_leg_as(lib: &[u8; 32], reserve: &OLive<crate::reserve::Reserve>, ledger: &crate::ledger::Ledger, position: &OLive<Position>, k: usize, next: crate::reserve::Reserve, pos: &Position, delta: i64, claim: Option<crate::reserve::Claim>, script: &LibScript, p: Payer) -> Result<OBuilt> {
    use crate::ledger::Key;
    let (s, a) = (&reserve.s, &position.s);
    let l = a.legs.get(k).ok_or_else(|| Error::Invalid("the position has no such leg".into()))?;
    let (day, strike, of) = match crate::backed_row::option_of(l) {
        Some(o) => (o.day, o.strike, if o.call { crate::ledger::OF_CALLS } else { crate::ledger::OF_PUTS }),
        None => (0, 0, crate::ledger::OF_CALLS),
    };
    let nothing = || (vec![0u8; 138], 0i64, vec![0u8; 192]);
    let show = |key: Key| ledger.shown(&key).map_or_else(nothing, |x| (leaf138(&x.row), x.place as i64, beside192(&x.beside)));
    let (leaf, pl, beside) = show(Key { market: l.market, day, of, strike });
    let (leafd, pd, besided) = show(Key::day_of(l.market, day));
    let mut d = ODraft::new(p.rate, FeeMode::Relay);
    let who: Vec<u8> = [0i64, 2, 2].iter().flat_map(|w| sm8(*w)).collect();
    let args = vec![
        bv(who), bv(sm8(0).to_vec()), iv(pinned::kit().object_len() as i64), bv(s.terms()), bv(s.rows_bytes()), bv(s.books_head()), bv(s.moving()),
        bv(a.terms()), bv(a.legs.iter().flat_map(crate::thin::leg_bytes).collect()), bv(a.moving()), iv(k as i64),
        bv(leaf), iv(pl), bv(beside), bv(leafd), iv(pd), bv(besided),
    ];
    let (id, lid) = enter_hash(&mut d, lib, reserve, &s.hash(), "reserve", script, "KpfBackedExpireLeg", "expire", args, 0)?;
    d.contract(position, OWhich::T(SLOT), pinned::kit().object(lib, &a.hash()), "go", vec![iv(1), iv(1)], "position", 0);
    let moved = |v: u64, by: i64| u64::try_from(v as i64 + by).map_err(|_| Error::Invalid("what an output would hold is below nothing".into()));
    d.out(moved(reserve.value, -delta)?, hash_spk(lib, &next.hash()), Some((0, id)), "reserve", None);
    keep(&mut d, script, lid)?;
    d.out(moved(position.value, delta)?, hash_spk(lib, &pos.hash()), Some((0, id)), "position", None);
    // (The IOU, which whoever sends the transaction gives its least: review T19, X2.)
    if let Some(c) = &claim {
        d.out(c.value() as u64, hash_spk(lib, &c.hash()), Some((0, id)), "note", None);
    }
    d.fund(p.funds, &p.change_to);
    d.finish()
}

/// `KpfBackedDeposit`: a party of a reserve-backed position adds `delta` to its margin.
pub fn position_deposit(lib: &[u8; 32], position: &OLive<Position>, script: &LibScript, side: i64, delta: i64, p: Payer) -> Result<(OBuilt, Position)> {
    let a = &position.s;
    let (key, next) = match side {
        crate::cross::SIDE_A => (a.a_key, Position { a_margin: a.a_margin + delta, cooldown: a.at_will(position.daa as i64), ..a.clone() }),
        crate::cross::SIDE_B => (a.b_key, Position { b_margin: a.b_margin + delta, ..a.clone() }),
        _ => return invalid("a margin is added by side a (1) or b (2)"),
    };
    if a.reserve.is_none() {
        return invalid("this position is not reserve-backed: its margin is added to by the script of a position");
    }
    // (A reserve-backed position has nothing of a second party's: `KpfBackedDeposit` takes side A alone. Side B is built, for a
    // test to show it refused.)
    Ok((add_c(lib, position, script, a.fixed_hash(), a.moving(), side, key, delta, next.hash(), "position", p)?, next))
}

/// `KpfBackedCloseEmpty`: `side`'s key ends a reserve-backed position that has no leg: A's margin to A (output 0), B's as a deposit
/// to the position's reserve. Returns the deposit's note.
pub fn close_empty(lib: &[u8; 32], position: &OLive<Position>, script: &LibScript, side: i64, p: Payer) -> Result<OBuilt> {
    let a = &position.s;
    let to_a = a.ended()?;
    let key = match side {
        crate::cross::SIDE_A => a.a_key,
        crate::cross::SIDE_B => a.b_key,
        _ => return invalid("a position is ended by side a (1) or b (2)"),
    };
    let mut d = ODraft::new(p.rate, FeeMode::Relay);
    let mut args = slot_head();
    args.extend([bv(a.terms()), bv(a.moving()), iv(side), Arg::Sig(key)]);
    let (id, lid) = enter_hash(&mut d, lib, position, &a.hash(), "position", script, "KpfBackedCloseEmpty", "close", args, 0)?;
    if to_a > 0 {
        d.payout(to_a, &a.a_key, "party a");
        keep(&mut d, script, lid)?;
        d.fund(p.funds, &p.change_to);
    } else {
        d.fund(p.funds, &p.change_to);
        keep(&mut d, script, lid)?;
    }
    let _ = id;
    d.finish()
}

/// `KpfStmtState` for a leg that leaves a position by its party's own statement (kind 4): the owner of `side` states
/// the prices `a` and that the leg `skip` leaves. On a reserve-backed position the application writes the ledger note that it left,
/// and the note of what A is owed where the pot is short.
#[allow(clippy::too_many_arguments)]
pub fn position_leg_close(lib: &[u8; 32], position: &OLive<Position>, script: &LibScript, side: i64, skip: i64, a: &[i64], t0: i64, p: Payer) -> Result<(OBuilt, Statement, PosWithdraw, crate::thin::Liquidated)> {
    let x = &position.s;
    let stater_key = if side == crate::cross::SIDE_A { x.a_key } else { x.b_key };
    let (st, tk, liquidated) = x.step(crate::thin::KIND_POSITION_CLOSE, side, skip, a, t0, position.value as i64, stater_key)?;
    Ok((position_state(lib, position, script, &st, &tk.said(), p)?, st, tk, liquidated))
}

/// `KpfStmtState` for a withdrawal stated by `stater_key`: the side's key, or anyone for side B of a reserve-backed position (the
/// amount is then a deposit to the position's reserve).
#[allow(clippy::too_many_arguments)]
pub fn position_withdraw_by(lib: &[u8; 32], position: &OLive<Position>, script: &LibScript, side: i64, amount: i64, a: &[i64], t0: i64, stater_key: [u8; 32], p: Payer) -> Result<(OBuilt, Statement, PosWithdraw)> {
    let (st, tk) = position.s.take_by(side, amount, a, t0, position.value as i64, stater_key)?;
    Ok((position_state(lib, position, script, &st, &tk.said(), p)?, st, tk))
}

// ---------------------------------------------------------------- a reserve-backed position's own statements

/// `KpfStmtState.state` on a reserve-backed position (`crate::backed`): a withdrawal of `amount` (kind 7), a leaving of the leg
/// `skip` or of every leg (8, `skip` -1), or a partial liquidation of its user that names the leg `skip` (9, by
/// `stater_key`), at the prices `a`, one a leg.
#[allow(clippy::too_many_arguments)]
pub fn backed_state(lib: &[u8; 32], position: &OLive<Position>, script: &LibScript, kind: i64, amount: i64, skip: i64, a: &[i64], t0: i64, stater_key: [u8; 32], p: Payer) -> Result<(OBuilt, Statement, crate::backed::CSaid, crate::backed::COutcome)> {
    stated_by(&position.s.a_key, &position.s.b_key, position.s.dispute_period, kind, &stater_key)?;
    let (st, s, o) = position.s.c_state(kind, amount, skip, a, t0, position.value as i64, stater_key)?;
    Ok((position_state(lib, position, script, &st, &s.said(), p)?, st, s, o))
}

fn c_open(obj: &OLive<Pointed>, s: &crate::backed::CSaid) -> Result<()> {
    let c = &obj.s.st;
    if c.arg != s.arg() || !crate::backed::c_kind(c.kind) {
        return invalid("the statement is not the one given, or is none of a reserve-backed position's own");
    }
    Ok(())
}

/// `KpfBackedAnswerRow.answer`: the point `at` (2i - 1: the one disputed, or any other that is answered wrong) of a statement
/// on a reserve-backed position, the row's chain opened by `prev` and the leg. Returns the verdict (the model's,
/// `c_row_judged`; with `force` the one given, for whoever tests that the script refuses it).
#[allow(clippy::too_many_arguments)]
pub fn backed_answer_row(lib: &[u8; 32], obj: &OLive<Pointed>, s: &crate::backed::CSaid, at: i64, prev: &[u8; 32], leg_before: Option<&crate::cross::XLeg>, leg: &crate::cross::XLeg, script: &LibScript, rkey: [u8; 32], p: Payer, force: Option<bool>) -> Result<(OBuilt, bool)> {
    c_open(obj, s)?;
    let n = s.rows.len();
    if at < 1 || (at % 2 == 0 && at <= 2 * n as i64) {
        return invalid("the point is not a row's, nor beyond the trace");
    }
    let i = ((at + 1) / 2) as usize;
    let q = &obj.s;
    let right = if i > n {
        force.unwrap_or(true)
    } else {
        let before = if i == 1 { crate::backed_row::CRow::ZERO } else { s.rows[i - 2] };
        match (force, crate::backed::c_row_judged_at(obj.s.st.kind, obj.s.st.t0, prev, leg_before, leg, &before, &s.rows[i - 1], i as i64, s)) {
            (Some(v), _) => v,
            (None, Some(v)) => v,
            (None, None) => return invalid("the chain and the leg given do not open the row's chain, or a sum does not fit: the row is answered by neither verdict"),
        }
    };
    if force.is_none() && at != q.point && right {
        return invalid("a point other than the one disputed is answered only where it is wrong");
    }
    let c = &q.st;
    let mut d = ODraft::new(p.rate, FeeMode::Relay);
    let mut args = vec![bv(vec![0; 24]), bv(sm8(0).to_vec()), iv(pinned::kit().object_len() as i64), bv(c.position.to_vec()), iv(c.kind)];
    args.extend(point_args_said(q, s.said(), at, rkey, right));
    // (The leg before, which the script holds to the row before's chain: 17.8h.)
    args.extend([bv(prev.to_vec()), bv(crate::thin::leg_bytes(leg)), bv(leg_before.map(crate::thin::leg_bytes).unwrap_or_default())]);
    let (id, lid) = enter_hash(&mut d, lib, obj, &q.hash(), "disputed point", script, "KpfBackedAnswerRow", "answer", args, 0)?;
    point_ends(&mut d, lib, obj, script, id, lid, right, rkey, None, p)?;
    Ok((d.finish()?, right))
}

/// `KpfStmtAnswerPrice.answer` on a statement of a reserve-backed position: the point 2i, with the committee's price for the
/// leg's market at the statement's time, in a citation.
#[allow(clippy::too_many_arguments)]
pub fn backed_answer_price(lib: &[u8; 32], obj: &OLive<Pointed>, position: &Position, s: &crate::backed::CSaid, script: &LibScript, cite: (&LibScript, &Cited), rkey: [u8; 32], p: Payer, force: Option<bool>) -> Result<(OBuilt, bool)> {
    backed_answer_price_seeded(lib, obj, position, s, script, cite, [0; 32], rkey, p, force)
}

/// As `backed_answer_price`, with the seed of the reserve's id: the price of a token leg's row is the reserve's committee's, and
/// the script opens the reserve's id (the hash of the seed, the committee, the terms and the periods) for it.
#[allow(clippy::too_many_arguments)]
pub fn backed_answer_price_seeded(lib: &[u8; 32], obj: &OLive<Pointed>, position: &Position, s: &crate::backed::CSaid, script: &LibScript, cite: (&LibScript, &Cited), price_seed: [u8; 32], rkey: [u8; 32], p: Payer, force: Option<bool>) -> Result<(OBuilt, bool)> {
    c_open(obj, s)?;
    let q = &obj.s;
    let c = &q.st;
    let at = q.point;
    let i = (at / 2) as usize;
    if at < 2 || at % 2 != 0 || position.hash() != c.position || i > position.legs.len() || i > s.rows.len() {
        return invalid("the point is not a price's, or the position is not the one the statement is on");
    }
    let (l, n) = (&position.legs[i - 1], &cite.1.note);
    // (A reserve-backed position's leg does not say its committee: it is its reserve's, whose id the seed opens. 17.2.)
    let committee = position.reserve == Some(crate::reserve::reserve_sid(&price_seed, &n.committee, &position.terms(), &position.moving()[93..120]));
    if !committee || n.market != l.market || n.t0 != c.t0 || n.spread_bps * 4 > position.t.g_bps {
        return invalid("the citation is not of the leg's committee and market and the statement's time, or the committee's spread leaves the tolerance no margin");
    }
    let prev = position.legs[..i - 1].iter().fold([0u8; 32], |g, x| crate::committee::blake2b(&[&g[..], &crate::thin::leg_bytes(x)].concat()));
    let before_g = if i >= 2 { s.rows[i - 2].g } else { [0; 32] };
    let right = force.unwrap_or_else(|| prev == before_g && crate::thin::price_right_at(l, s.rows[i - 1].a, n.price, position.t.g_bps));
    let mut d = ODraft::new(p.rate, FeeMode::Relay);
    let who: Vec<u8> = [0i64, 2, 2].iter().flat_map(|w| sm8(*w)).collect();
    let mut args = vec![bv(who), bv(sm8(0).to_vec()), iv(pinned::kit().object_len() as i64), bv(position.terms()), bv(position.legs_root().to_vec()), bv(position.moving()), iv(c.kind)];
    args.extend(point_args_said(q, s.said(), at, rkey, right));
    args.extend([bv(prev.to_vec()), bv(crate::thin::leg_bytes(l))]);
    // (The seed of the reserve's id: read where the leg is a token leg, whose committee is its reserve's.)
    args.push(bv(price_seed.to_vec()));
    let (id, lid) = enter_hash(&mut d, lib, obj, &q.hash(), "disputed point", script, "KpfStmtAnswerPrice", "answer", args, 0)?;
    let (at, _) = cite_in(&mut d, lib, cite.0, cite.1)?;
    point_ends(&mut d, lib, obj, script, id, lid, right, rkey, Some((cite.0, at)), p)?;
    Ok((d.finish()?, right))
}

/// `KpfBackedAnswerWithdrawClose.answer`: the point 0 of a statement on a reserve-backed position: whether the last row is the position's and
/// the statement keeps its kind's rule.
#[allow(clippy::too_many_arguments)]
pub fn backed_answer_withdraw_close(lib: &[u8; 32], obj: &OLive<Pointed>, position: &Position, s: &crate::backed::CSaid, script: &LibScript, rkey: [u8; 32], p: Payer, force: Option<bool>) -> Result<(OBuilt, bool)> {
    c_open(obj, s)?;
    let q = &obj.s;
    let c = &q.st;
    if position.hash() != c.position {
        return invalid("the position is not the one the statement is on");
    }
    let right = match (force, position.c_end_judged(c.kind, s, &c.stater_key, &c.outs, c.held, c.t0)) {
        (Some(v), _) => v,
        (None, Some(v)) => v,
        (None, None) => return invalid("a sum of the end does not fit: it is answered by neither verdict"),
    };
    if force.is_none() && q.point != 0 && right {
        return invalid("a point other than the one disputed is answered only where it is wrong");
    }
    let mut d = ODraft::new(p.rate, FeeMode::Relay);
    // (The end of a split and of a mark each have a script of their own, which is told no kind; the end of a token
    // leg's leaving and of its sale have one between them, which is.)
    let (name, told) = match c.kind {
        crate::backed::KIND_C_SPLIT => ("KpfBackedAnswerSplit", false),
        crate::backed::KIND_C_MARK => ("KpfBackedAnswerMark", false),
        crate::backed::KIND_C_TOK_OUT | crate::backed::KIND_C_TOK_SOLD => ("KpfBackedAnswerTokenOut", true),
        _ => ("KpfBackedAnswerWithdrawClose", true),
    };
    let mut args = vec![bv(vec![0; 24]), bv(sm8(0).to_vec()), iv(pinned::kit().object_len() as i64), bv(position.terms()), bv(position.legs_root().to_vec()), bv(position.moving())];
    if told {
        args.push(iv(c.kind));
    }
    args.extend(point_args_said(q, s.said(), 0, rkey, right));
    if name == "KpfBackedAnswerTokenOut" {
        // (The end of a token leg's leaving or sale is shown the leg the statement names.)
        let Some(leg) = position.legs.iter().find(|l| crate::backed::chain_of_one(l) == s.lc) else { return invalid("the statement names no leg of the position: nobody answers its end") };
        args.push(bv(crate::thin::leg_bytes(leg)));
    }
    let (id, lid) = enter_hash(&mut d, lib, obj, &q.hash(), "disputed point", script, name, "answer", args, 0)?;
    point_ends(&mut d, lib, obj, script, id, lid, right, rkey, None, p)?;
    Ok((d.finish()?, right))
}

// ---------------------------------------------------------------- the opening of a leg in a reserve-backed position

/// `KpfBackedOpenLeg.state`: the opening of `leg` in a reserve-backed position, with `more` coins, at the prices `a` of the legs
/// it has and the time `t0`, stated in a transaction that spends its reserve: input 0 the position, input 2 the
/// reserve; output 0 the statement, on the position marked, output 2 the reserve with the leg in its books. The owner
/// of the reserve and the user sign. Returns also the statement, what it says, the marked position, the position it
/// becomes, and the reserve after.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn open_leg_state(lib: &[u8; 32], position: &OLive<Position>, reserve: &OLive<crate::reserve::Reserve>, script: &LibScript, seed: [u8; 32], leg: crate::cross::XLeg, more: i64, a: &[i64], t0: i64, p: Payer) -> Result<(OBuilt, Statement, crate::backed::CEnterSaid, crate::backed::Marked, Position, crate::reserve::Reserve)> {
    open_leg_state_fee(lib, position, reserve, script, seed, leg, 0, more, a, t0, p)
}

/// As `open_leg_state`, a futures leg with the fee a unit a day `unit`, signed, to its longest end
/// (docs/DESIGN-SWITCHES.md, B.5).
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn open_leg_state_fee(lib: &[u8; 32], position: &OLive<Position>, reserve: &OLive<crate::reserve::Reserve>, script: &LibScript, seed: [u8; 32], leg: crate::cross::XLeg, unit: i64, more: i64, a: &[i64], t0: i64, p: Payer) -> Result<(OBuilt, Statement, crate::backed::CEnterSaid, crate::backed::Marked, Position, crate::reserve::Reserve)> {
    open_leg_state_until(lib, position, reserve, script, seed, leg, unit, crate::holding::end_at(t0, unit), more, a, t0, p)
}

/// As `open_leg_state_fee`, the fee to the end `end` (docs/DESIGN-SWITCHES.md, B.5, item 2). The reserve after holds
/// the leg's bound in its basis where side B pays.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn open_leg_state_until(lib: &[u8; 32], position: &OLive<Position>, reserve: &OLive<crate::reserve::Reserve>, script: &LibScript, seed: [u8; 32], leg: crate::cross::XLeg, unit: i64, end: i64, more: i64, a: &[i64], t0: i64, p: Payer) -> Result<(OBuilt, Statement, crate::backed::CEnterSaid, crate::backed::Marked, Position, crate::reserve::Reserve)> {
    let s = &reserve.s;
    if s.dispute_period == 0 {
        return invalid("a reserve of a bilateral registry (a dispute period of nothing) takes no leg of a position of 171 bytes (review IR8-3)");
    }
    if !s.of_committee(&seed, &leg) {
        return invalid("the leg is not of the reserve's committee (the reserve's id is the hash of its opening, its committee, and the terms and periods of its positions)");
    }
    let head = crate::reserve::RowHead::of(&leg);
    let r = s.row_for(&head).ok_or_else(|| Error::Invalid("the reserve has no row for the leg's market: its four are other markets'".into()))?;
    let next = s.entered(&crate::backed::leg_entered_until(&leg, t0, unit, end), r, t0)?;
    let (st, said, marked, after) = position.s.c_enter_until(leg, unit, end, more, r as i64, a, t0, position.value as i64)?;
    let b = open_leg_state_as(lib, position, reserve, script, seed, leg.committee, &st, &said, &next, p)?;
    Ok((b, st, said, marked, after, next))
}

/// As `open_leg_state`, the statement, what it says and the reserve after as they are given (for whoever tests what
/// the script refuses, and what is answered wrong). The reserve's committee is given beside the seed of its opening:
/// no row says it, and the leg said says its time where a leg said its committee.
#[allow(clippy::too_many_arguments)]
pub fn open_leg_state_as(lib: &[u8; 32], position: &OLive<Position>, reserve: &OLive<crate::reserve::Reserve>, script: &LibScript, seed: [u8; 32], committee: [u8; 32], st: &Statement, said: &crate::backed::CEnterSaid, next: &crate::reserve::Reserve, p: Payer) -> Result<OBuilt> {
    let (a, s) = (&position.s, &reserve.s);
    if a.reserve != Some(s.sid) || a.b_key != s.owner || said.add < 0 {
        return invalid("the reserve is not the position's (its id; its owner the position's second key), or coins are taken where they are added");
    }
    let mut d = ODraft::new(p.rate, FeeMode::Relay);
    let who: Vec<u8> = [0i64, 2, 2].iter().flat_map(|w| sm8(*w)).collect();
    // (An input that landed at or after the opening's time: the funder's first coin (input 3), the reserve (2) or the
    // position (0). Review 58, F105.)
    let f = if p.funds.first().is_some_and(|c| c.daa as i64 >= st.t0) {
        3
    } else if reserve.daa as i64 >= st.t0 {
        2
    } else if position.daa as i64 >= st.t0 {
        0
    } else {
        return invalid("an entry's time is not ahead of the chain: fund with a coin that landed at or after it");
    };
    // (The reserve's committee, shown: the head of the row the leg is counted in, in the reserve after.)
    if usize::try_from(said.r).ok().and_then(|r| next.rows.get(r)).is_none() {
        return invalid("the entry names no row of the reserve");
    }
    let args = vec![
        bv(who), bv(sm8(0).to_vec()), iv(pinned::kit().object_len() as i64), bv(a.terms()), bv(a.legs_root().to_vec()), bv(a.moving()), bv(s.rows_bytes()), bv(s.books_head()), bv(s.moving()),
        bv(seed.to_vec()), bv(committee.to_vec()), iv(st.t0), bv(said.said()), bv(st.outs.bytes()), iv(f), Arg::Sig(a.a_key), Arg::Sig(a.b_key),
    ];
    let (id, lid) = enter_hash(&mut d, lib, position, &a.hash(), "position", script, "KpfBackedOpenLeg", "state", args, 0)?;
    d.contract(reserve, OWhich::T(SLOT), pinned::kit().object(lib, &s.hash()), "go", vec![iv(1), iv(1)], "reserve", 0);
    d.lock(st.t0 as u64);
    d.out(position.value + (said.add + st.bond) as u64, hash_spk(lib, &st.hash()), Some((0, id)), "stated leg opening", None);
    keep(&mut d, script, lid)?;
    d.out(reserve.value, hash_spk(lib, &next.hash()), Some((0, id)), "reserve", None);
    d.fund(p.funds, &p.change_to);
    d.finish()
}

/// `KpfBackedOpenLegOption.state` (docs 17.8j, 8): the opening of an option leg in a reserve-backed position is stated, with the reserve,
/// whose tree of option rows is `ledger`: the leg's row is listed there. The reserve's `committee` is given (an option
/// leg says its expiry, strike and premium where a leg said its committee). What `open_leg_state` gives, and the ledger
/// after.
#[allow(clippy::too_many_arguments)]
pub fn open_leg_option_state(lib: &[u8; 32], position: &OLive<Position>, reserve: &OLive<crate::reserve::Reserve>, ledger: &crate::ledger::Ledger, script: &LibScript, seed: [u8; 32], committee: [u8; 32], leg: crate::cross::XLeg, more: i64, a: &[i64], t0: i64, p: Payer) -> Result<(OBuilt, Statement, crate::backed::CEnterSaid, crate::backed::Marked, Position, crate::reserve::Reserve, crate::ledger::Ledger)> {
    let s = &reserve.s;
    if s.dispute_period == 0 {
        return invalid("a reserve of a bilateral registry (a dispute period of nothing) takes no leg of a position of 171 bytes (review IR8-3)");
    }
    if s.sid != crate::reserve::reserve_sid(&seed, &committee, &s.terms(), &s.moving()[93..120]) {
        return invalid("the committee given is not the reserve's (the reserve's id is the hash of its opening, its committee, and the terms and periods of its positions)");
    }
    let entered = crate::backed::leg_entered(&leg, t0);
    let (next, after_books) = s.entered_d(ledger, &entered, t0)?;
    let (st, said, marked, after) = position.s.c_enter(leg, more, 0, a, t0, position.value as i64)?;
    let b = open_leg_option_state_as(lib, position, reserve, ledger, script, seed, committee, &st, &said, &next, p)?;
    Ok((b, st, said, marked, after, next, after_books))
}

/// As `open_leg_option_state`, the statement, what it says and the reserve after as they are given.
#[allow(clippy::too_many_arguments)]
pub fn open_leg_option_state_as(lib: &[u8; 32], position: &OLive<Position>, reserve: &OLive<crate::reserve::Reserve>, ledger: &crate::ledger::Ledger, script: &LibScript, seed: [u8; 32], committee: [u8; 32], st: &Statement, said: &crate::backed::CEnterSaid, next: &crate::reserve::Reserve, p: Payer) -> Result<OBuilt> {
    let (a, s) = (&position.s, &reserve.s);
    if a.reserve != Some(s.sid) || a.b_key != s.owner || said.add < 0 {
        return invalid("the reserve is not the position's (its id; its owner the position's second key), or coins are taken where they are added");
    }
    let (head, _, _) = crate::reserve::Reserve::book_of_option(&said.leg)?;
    let shown = ledger.shown(&head.key).ok_or_else(|| Error::Invalid("the leg's series is not listed in the reserve's ledger".into()))?;
    let mut d = ODraft::new(p.rate, FeeMode::Relay);
    let who: Vec<u8> = [0i64, 2, 2].iter().flat_map(|w| sm8(*w)).collect();
    let f = if p.funds.first().is_some_and(|c| c.daa as i64 >= st.t0) {
        3
    } else if reserve.daa as i64 >= st.t0 {
        2
    } else if position.daa as i64 >= st.t0 {
        0
    } else {
        return invalid("an entry's time is not ahead of the chain: fund with a coin that landed at or after it");
    };
    let args = vec![
        bv(who), bv(sm8(0).to_vec()), iv(pinned::kit().object_len() as i64), bv(a.terms()), bv(a.legs_root().to_vec()), bv(a.moving()), bv(s.rows_bytes()), bv(s.books_head()), bv(s.moving()),
        bv(seed.to_vec()), bv(committee.to_vec()), iv(st.t0), bv(said.said()), bv(st.outs.bytes()), iv(f), Arg::Sig(a.a_key), Arg::Sig(a.b_key),
        bv(leaf138(&shown.row)), iv(shown.place as i64), bv(beside192(&shown.beside)),
    ];
    let (id, lid) = enter_hash(&mut d, lib, position, &a.hash(), "position", script, "KpfBackedOpenLegOption", "state", args, 0)?;
    d.contract(reserve, OWhich::T(SLOT), pinned::kit().object(lib, &s.hash()), "go", vec![iv(1), iv(1)], "reserve", 0);
    d.lock(st.t0 as u64);
    d.out(position.value + (said.add + st.bond) as u64, hash_spk(lib, &st.hash()), Some((0, id)), "stated leg opening", None);
    keep(&mut d, script, lid)?;
    d.out(reserve.value, hash_spk(lib, &next.hash()), Some((0, id)), "reserve", None);
    d.fund(p.funds, &p.change_to);
    d.finish()
}

fn c_enter_open(obj: &OLive<Pointed>, s: &crate::backed::CEnterSaid, marked: Option<&crate::backed::Marked>) -> Result<()> {
    let c = &obj.s.st;
    if c.arg != s.arg() || c.kind != crate::backed::KIND_C_ENTER || marked.is_some_and(|m| m.hash() != c.position) {
        return invalid("the statement is not the entry given, or the marked position is not the one it is on");
    }
    Ok(())
}

/// `KpfBackedAnswerRow.answer` on a row of a leg opening (the point `at`, 2i - 1, or any other that is answered wrong; a point
/// beyond the trace is of nothing: right).
#[allow(clippy::too_many_arguments)]
pub fn open_leg_answer_row(lib: &[u8; 32], obj: &OLive<Pointed>, s: &crate::backed::CEnterSaid, at: i64, prev: &[u8; 32], leg_before: Option<&crate::cross::XLeg>, leg: &crate::cross::XLeg, script: &LibScript, rkey: [u8; 32], p: Payer, force: Option<bool>) -> Result<(OBuilt, bool)> {
    c_enter_open(obj, s, None)?;
    let n = s.rows.len();
    if at < 1 || (at % 2 == 0 && at <= 2 * n as i64) {
        return invalid("the point is not a row's, nor beyond the trace");
    }
    let i = ((at + 1) / 2) as usize;
    let q = &obj.s;
    let right = if i > n {
        force.unwrap_or(true)
    } else {
        let before = if i == 1 { crate::backed_row::CRow::ZERO } else { s.rows[i - 2] };
        match (force, crate::backed::c_enter_row_judged_at(obj.s.st.t0, prev, leg_before, leg, &before, &s.rows[i - 1], i as i64, s)) {
            (Some(v), _) => v,
            (None, Some(v)) => v,
            (None, None) => return invalid("the chain and the leg given do not open the row's chain, or a sum does not fit: the row is answered by neither verdict"),
        }
    };
    if force.is_none() && at != q.point && right {
        return invalid("a point other than the one disputed is answered only where it is wrong");
    }
    let c = &q.st;
    let mut d = ODraft::new(p.rate, FeeMode::Relay);
    let mut args = vec![bv(vec![0; 24]), bv(sm8(0).to_vec()), iv(pinned::kit().object_len() as i64), bv(c.position.to_vec()), iv(c.kind)];
    args.extend(point_args_said(q, s.said(), at, rkey, right));
    // (The leg before, which the script holds to the row before's chain: 17.8h.)
    args.extend([bv(prev.to_vec()), bv(crate::thin::leg_bytes(leg)), bv(leg_before.map(crate::thin::leg_bytes).unwrap_or_default())]);
    let (id, lid) = enter_hash(&mut d, lib, obj, &q.hash(), "disputed point", script, "KpfBackedAnswerRow", "answer", args, 0)?;
    point_ends(&mut d, lib, obj, script, id, lid, right, rkey, None, p)?;
    Ok((d.finish()?, right))
}

/// `KpfStmtAnswerPrice.answer` on a price of an opening's trace (point 2i), with the committee's price for the leg's
/// market at the statement's time, in a citation. The last row's is the price of the leg that is opened.
#[allow(clippy::too_many_arguments)]
pub fn open_leg_answer_price(lib: &[u8; 32], obj: &OLive<Pointed>, marked: &crate::backed::Marked, s: &crate::backed::CEnterSaid, script: &LibScript, cite: (&LibScript, &Cited), price_seed: [u8; 32], rkey: [u8; 32], p: Payer, force: Option<bool>) -> Result<(OBuilt, bool)> {
    c_enter_open(obj, s, Some(marked))?;
    let (q, position) = (&obj.s, &marked.0);
    let c = &q.st;
    let at = q.point;
    let i = (at / 2) as usize;
    if at < 2 || at % 2 != 0 || i > position.legs.len() || i > s.rows.len() {
        return invalid("the point is not a price's");
    }
    let (l, n) = (&position.legs[i - 1], &cite.1.note);
    // (The committee is the reserve's, whose id the seed opens: 17.2.)
    if position.reserve != Some(crate::reserve::reserve_sid(&price_seed, &n.committee, &position.terms(), &marked.moving()[93..120])) || n.market != l.market || n.t0 != c.t0 || n.spread_bps * 4 > position.t.g_bps {
        return invalid("the citation is not of the reserve's committee, the leg's market and the statement's time, or the committee's spread leaves the tolerance no margin");
    }
    let prev = crate::reserve::Left::chain(&position.legs[..i - 1]);
    let before_g = if i >= 2 { s.rows[i - 2].g } else { [0; 32] };
    let right = force.unwrap_or_else(|| prev == before_g && crate::thin::price_right_at(l, s.rows[i - 1].a, n.price, position.t.g_bps));
    let mut d = ODraft::new(p.rate, FeeMode::Relay);
    let who: Vec<u8> = [0i64, 2, 2].iter().flat_map(|w| sm8(*w)).collect();
    let mut args = vec![bv(who), bv(sm8(0).to_vec()), iv(pinned::kit().object_len() as i64), bv(position.terms()), bv(position.legs_root().to_vec()), bv(marked.moving()), iv(c.kind)];
    args.extend(point_args_said(q, s.said(), at, rkey, right));
    args.extend([bv(prev.to_vec()), bv(crate::thin::leg_bytes(l))]);
    // (The seed of the reserve's id: read where the leg is a token leg, whose committee is its reserve's.)
    args.push(bv(price_seed.to_vec()));
    let (id, lid) = enter_hash(&mut d, lib, obj, &q.hash(), "disputed point", script, "KpfStmtAnswerPrice", "answer", args, 0)?;
    let (at, _) = cite_in(&mut d, lib, cite.0, cite.1)?;
    point_ends(&mut d, lib, obj, script, id, lid, right, rkey, Some((cite.0, at)), p)?;
    Ok((d.finish()?, right))
}

/// `KpfBackedAnswerOpenLeg.answer`: point 0 of an opening: whether the user stands with the leg and the output is the
/// position with it.
#[allow(clippy::too_many_arguments)]
pub fn answer_open_leg(lib: &[u8; 32], obj: &OLive<Pointed>, marked: &crate::backed::Marked, s: &crate::backed::CEnterSaid, script: &LibScript, rkey: [u8; 32], p: Payer, force: Option<bool>) -> Result<(OBuilt, bool)> {
    c_enter_open(obj, s, Some(marked))?;
    let q = &obj.s;
    let c = &q.st;
    let judged = Position::c_enter_end(marked, s, &c.stater_key, c.held, c.t0).map(|o| o.is_some_and(|(_, outs)| outs == c.outs));
    let right = match (force, judged) {
        (Some(v), _) => v,
        (None, Some(v)) => v,
        (None, None) => return invalid("a sum of the end does not fit: it is answered by neither verdict"),
    };
    if force.is_none() && q.point != 0 && right {
        return invalid("a point other than the one disputed is answered only where it is wrong");
    }
    let mut d = ODraft::new(p.rate, FeeMode::Relay);
    let mut args = vec![bv(vec![0; 24]), bv(sm8(0).to_vec()), iv(pinned::kit().object_len() as i64), bv(marked.0.terms()), bv(marked.0.legs_root().to_vec()), bv(marked.moving())];
    args.extend(point_args_said(q, s.said(), 0, rkey, right));
    let (id, lid) = enter_hash(&mut d, lib, obj, &q.hash(), "disputed point", script, "KpfBackedAnswerOpenLeg", "answer", args, 0)?;
    point_ends(&mut d, lib, obj, script, id, lid, right, rkey, None, p)?;
    Ok((d.finish()?, right))
}

/// `KpfBackedCancelLeg.cancel`: an opening that ended left the marked position; anyone undoes it. Output 0 the position
/// without the leg, output 2 the ledger note that the leg was not opened; the terms' least fee of a keeper, out of the
/// position's coins, to `rkey`.
pub fn cancel_leg(lib: &[u8; 32], obj: &OLive<crate::backed::Marked>, script: &LibScript, p: Payer) -> Result<(OBuilt, Position, crate::backed::Unentered)> {
    let m = &obj.s;
    let ((leg, before), (after, fee, note, back)) = m.leg().zip(m.undone_back()).ok_or_else(|| Error::Invalid("the marked position has no leg to undo, or its coins are beyond what is counted".into()))?;
    let mut d = ODraft::new(p.rate, FeeMode::Relay);
    // (A written option's premium returns to the reserve's holder, the position's second key, in the last output.)
    let args = vec![bv(vec![0; 24]), bv(sm8(0).to_vec()), iv(pinned::kit().object_len() as i64), bv(m.0.terms()), bv(before.to_vec()), bv(crate::thin::leg_bytes(&leg)), bv(m.moving())];
    let (id, lid) = enter_hash(&mut d, lib, obj, &m.hash(), "marked position", script, "KpfBackedCancelLeg", "cancel", args, 0)?;
    d.out(obj.value - (back + fee) as u64, hash_spk(lib, &after.hash()), Some((0, id)), "position", None);
    keep(&mut d, script, lid)?;
    d.out(note.value() as u64, hash_spk(lib, &note.hash()), Some((0, id)), "note", None);

    // (No output of the fee: the position holds it less, and what the transaction leaves is its funder's. Beside the
    // position and the note a block takes no small payment: review 51, F83.)
    d.fund(p.funds, &p.change_to);
    if back > 0 {
        d.last(back, &m.0.b_key, "premium returned", &p.change_to);
    }
    Ok((d.finish()?, after, note))
}

// ---------------------------------------------------------------- the notes of a reserve held to its requirement

/// The script that applies a note of so many legs to a reserve that is not called: `KpfResApplyLeft` of one, `KpfResApplyLeftMany`
/// of two to six.
pub fn left_script(legs: usize) -> &'static str {
    if legs == 1 {
        "KpfResApplyLeft"
    } else {
        "KpfResApplyLeftMany"
    }
}

/// The script that applies a note of so many legs to this reserve: a called reserve's notes are applied by the twins
/// `KpfResApplyLeftCalled` and `KpfResApplyLeftManyCalled`, which count what is asked in its class; the others carry nothing of the classes
/// (docs 17.8e).
pub fn left_script_on(reserve: &crate::reserve::Reserve, legs: usize) -> &'static str {
    match (reserve.called != 0, legs == 1) {
        (false, true) => "KpfResApplyLeft",
        (false, false) => "KpfResApplyLeftMany",
        (true, true) => "KpfResApplyLeftCalled",
        (true, false) => "KpfResApplyLeftManyCalled",
    }
}

/// The script a note's applying is built with: the one its reserve's state asks for (`state`); or its twin, where
/// the twin's copy is what is given (the twin then refuses the reserve by its state: for whoever tests that).
fn of_pair(given: &LibScript, state: &'static str) -> &'static str {
    const PAIRS: [(&str, &str); 3] = [("KpfResApplyLeft", "KpfResApplyLeftCalled"), ("KpfResApplyLeftMany", "KpfResApplyLeftManyCalled"), ("KpfResApplyMark", "KpfResApplyMarkCalled")];
    PAIRS.iter().find_map(|(a, c)| if state == *a && given.s == *c { Some(*c) } else if state == *c && given.s == *a { Some(*a) } else { None }).unwrap_or(state)
}

/// The script that applies a note of a mark to this reserve: `KpfResApplyMark`, or `KpfResApplyMarkCalled` for a called one.
pub fn mark_script_on(reserve: &crate::reserve::Reserve) -> &'static str {
    if reserve.called != 0 {
        "KpfResApplyMarkCalled"
    } else {
        "KpfResApplyMark"
    }
}

/// `KpfResApplyLeft.apply` or `KpfResApplyLeftMany.apply` (`left_script`: the copy given is that script's): the note that legs
/// left a reserve-backed position is applied to its reserve, whole. Input 0 is the reserve, input 2 the note; output 0 the
/// reserve without the legs, output 2 the IOU where the reserve did not hold what was asked; what it paid
/// is the last output, to the user's key.
pub fn apply_left(lib: &[u8; 32], reserve: &OLive<crate::reserve::Reserve>, note: &OLive<crate::reserve::Left>, script: &LibScript, p: Payer) -> Result<(OBuilt, crate::reserve::Reserve, Option<crate::reserve::Rest>)> {
    let (next, at, paid, rest) = reserve.s.left_holding(&note.s, note.value as i64)?;
    apply_left_as(lib, reserve, note, &at, next, paid, rest, script, p)
}

/// As `apply_left`, of a note by its kind (docs 17.8c): a position's own (`tag` 6), or a call close's (`tag` 9,
/// with what its young legs gained, `young`: `CallClose::young`). Returns the claim written where the reserve did not
/// pay, which under a call says its class.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn apply_left_called(lib: &[u8; 32], reserve: &OLive<crate::reserve::Reserve>, note: &OLive<crate::reserve::Left>, tag: i64, young: i64, script: &LibScript, p: Payer) -> Result<(OBuilt, crate::reserve::Reserve, Option<crate::reserve::Claim>)> {
    let (next, at, paid, claim) = reserve.s.left_class(&note.s, tag, young, note.value as i64)?;
    apply_left_as_called(lib, reserve, note, tag, young, &at, next, paid, claim, script, p)
}

/// As `apply_left_called`, with the rows named and the outputs said (for whoever tests what the script refuses).
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn apply_left_as_called(lib: &[u8; 32], reserve: &OLive<crate::reserve::Reserve>, note: &OLive<crate::reserve::Left>, tag: i64, young: i64, at: &[usize], next: crate::reserve::Reserve, paid: i64, claim: Option<crate::reserve::Claim>, script: &LibScript, p: Payer) -> Result<(OBuilt, crate::reserve::Reserve, Option<crate::reserve::Claim>)> {
    left_apply_of(lib, reserve, note, &note.s, note.s.hash_as(tag, young), tag, young, at, next, paid, claim, script, p)
}

/// As `apply_left`, with the rows named and the outputs said (for whoever tests what the script refuses).
#[allow(clippy::too_many_arguments)]
pub fn apply_left_as(lib: &[u8; 32], reserve: &OLive<crate::reserve::Reserve>, note: &OLive<crate::reserve::Left>, at: &[usize], next: crate::reserve::Reserve, paid: i64, rest: Option<crate::reserve::Rest>, script: &LibScript, p: Payer) -> Result<(OBuilt, crate::reserve::Reserve, Option<crate::reserve::Rest>)> {
    let (b, next, claim) = left_apply_of(lib, reserve, note, &note.s, note.s.hash(), crate::reserve::NOTE_LEFT, 0, at, next, paid, rest.map(|r| r.claim()), script, p)?;
    Ok((b, next, claim.map(|c| crate::reserve::Rest { sid: c.sid, key: c.key, amount: c.amount1 })))
}

/// `KpfResApplyLeft.apply` on the ledger note that a leg was not opened (`KpfBackedCancelLeg` wrote it): the leg is taken out of the
/// reserve's ledger at its entry, and nothing is paid.
pub fn apply_unentered(lib: &[u8; 32], reserve: &OLive<crate::reserve::Reserve>, note: &OLive<crate::backed::Unentered>, script: &LibScript, p: Payer) -> Result<(OBuilt, crate::reserve::Reserve)> {
    let left = note.s.as_left();
    let (next, at, paid, rest) = reserve.s.left(&left)?;
    let (b, next, _) = left_apply_of(lib, reserve, note, &left, note.s.hash(), crate::backed::NOTE_UNENTERED, 0, &at, next, paid, rest.map(|r| r.claim()), script, p)?;
    Ok((b, next))
}

/// `KpfResApplyLeftOption.apply` (docs 17.8j, 9): a note that one option leg left is applied to its reserve, which is not called
/// and whose tree of option rows is `ledger`. The reserve and the ledger after, and the IOU where the
/// reserve did not hold what was asked.
pub fn apply_left_option(lib: &[u8; 32], reserve: &OLive<crate::reserve::Reserve>, ledger: &crate::ledger::Ledger, note: &OLive<crate::reserve::Left>, script: &LibScript, p: Payer) -> Result<(OBuilt, crate::reserve::Reserve, crate::ledger::Ledger, Option<crate::reserve::Rest>)> {
    let (next, after, at, paid, rest) = reserve.s.left_d(ledger, &note.s, note.value as i64)?;
    let b = if note.s.legs.len() == 1 { apply_left_option_of(lib, reserve, ledger, note, &note.s, note.s.hash(), crate::reserve::NOTE_LEFT, next, paid, rest, script, p)? } else { apply_left_many_option_of(lib, reserve, ledger, note, &at, next, paid, rest, script, p)? };
    Ok((b, next, after, rest))
}

/// `KpfResApplyLeftManyOption.apply` (docs 17.8j, 9): a note of two to six legs of which some are option legs, with the rows of
/// its futures legs (`at`, in their order) and the outputs said. Each option leg is shown its leaf, its place and
/// its path in the ledger as the legs before it left them.
#[allow(clippy::too_many_arguments)]
pub fn apply_left_many_option_of(lib: &[u8; 32], reserve: &OLive<crate::reserve::Reserve>, ledger: &crate::ledger::Ledger, note: &OLive<crate::reserve::Left>, at: &[usize], next: crate::reserve::Reserve, paid: i64, rest: Option<crate::reserve::Rest>, script: &LibScript, p: Payer) -> Result<OBuilt> {
    let (s, n) = (&reserve.s, &note.s);
    if n.legs.len() < 2 || n.legs.len() > 6 {
        return invalid("a note of two to six legs");
    }
    let (mut b, mut rows, mut leaves, mut places, mut besides) = (ledger.clone(), vec![], vec![], vec![], vec![]);
    let mut futures = at.iter();
    for l in &n.legs {
        if crate::backed_row::option_of(l).is_some() {
            let (head, units, basis) = crate::reserve::Reserve::book_of_option(l)?;
            let shown = b.shown(&head.key).ok_or_else(|| Error::Invalid("an option leg's series is not in the reserve's books".into()))?;
            leaves.extend(leaf138(&shown.row));
            places.extend(sm8(shown.place as i64));
            besides.extend(beside192(&shown.beside));
            rows.extend(sm8(0));
            b = b.moved(&head.key, units.checked_neg().unwrap_or(0), -l.size, basis.checked_neg().unwrap_or(0))?;
        } else {
            let r = futures.next().ok_or_else(|| Error::Invalid("a row a futures leg of the note".into()))?;
            leaves.extend(vec![0u8; 138]);
            places.extend(sm8(0));
            besides.extend(vec![0u8; 192]);
            rows.extend(sm8(*r as i64));
        }
    }
    let mut d = ODraft::new(p.rate, FeeMode::Relay);
    let who: Vec<u8> = [0i64, 2, 2].iter().flat_map(|w| sm8(*w)).collect();
    let args = vec![
        bv(who), bv(sm8(0).to_vec()), iv(pinned::kit().object_len() as i64), bv(s.terms()), bv(s.rows_bytes()), bv(s.books_head()), bv(s.moving()), bv(n.legs.iter().flat_map(crate::thin::leg_bytes).collect()), bv(rows), bv(n.key.to_vec()), iv(n.asked), iv(crate::reserve::NOTE_LEFT), iv(0),
        bv(leaves), bv(places), bv(besides),
    ];
    let (id, lid) = enter_hash(&mut d, lib, reserve, &s.hash(), "reserve", script, "KpfResApplyLeftManyOption", "apply", args, 0)?;
    d.contract(note, OWhich::T(SLOT), pinned::kit().object(lib, &n.hash()), "go", vec![iv(1), iv(1)], "note", 0);
    let taken = crate::reserve::held_for(n.asked, note.value as i64);
    let value = (reserve.value as i64).checked_sub(paid).and_then(|v| v.checked_add(taken)).filter(|v| *v >= 0).ok_or_else(|| Error::Invalid("what the reserve would hold is beyond what is counted".into()))?;
    d.out(value as u64, hash_spk(lib, &next.hash()), Some((0, id)), "reserve", None);
    keep(&mut d, script, lid)?;
    if let Some(left) = &rest {
        let c = left.claim();
        d.out(c.value() as u64, hash_spk(lib, &c.hash()), Some((0, id)), "note", None);
    }
    d.fund(p.funds, &p.change_to);
    // (What the note's output holds above its least and what the reserve takes is its user's: docs 15.21.)
    let back = crate::reserve::back_for(n.asked, note.value as i64);
    if paid + back > 0 {
        d.last(paid + back, &n.key, "what the user is paid, and what the note held for it", &p.change_to);
    }
    d.finish()
}

/// `KpfResApplyLeftOption.apply` on the ledger note that an option leg was not opened (`KpfBackedCancelLeg` wrote it): the leg is taken out
/// of its option row at its entry, and nothing is paid.
pub fn apply_unentered_option(lib: &[u8; 32], reserve: &OLive<crate::reserve::Reserve>, ledger: &crate::ledger::Ledger, note: &OLive<crate::backed::Unentered>, script: &LibScript, p: Payer) -> Result<(OBuilt, crate::reserve::Reserve, crate::ledger::Ledger)> {
    let left = note.s.as_left();
    let (next, after, _, paid, rest) = reserve.s.left_d(ledger, &left, NOTE_MIN_OF_A_NOTE)?;
    let b = apply_left_option_of(lib, reserve, ledger, note, &left, note.s.hash(), crate::backed::NOTE_UNENTERED, next, paid, rest, script, p)?;
    Ok((b, next, after))
}

/// What a note that asks nothing holds: a note's least.
const NOTE_MIN_OF_A_NOTE: i64 = crate::reserve::NOTE_MIN;

/// As `apply_left_option`, the note's kind and the outputs said (for whoever tests what the script refuses).
#[allow(clippy::too_many_arguments)]
pub fn apply_left_option_of<N>(lib: &[u8; 32], reserve: &OLive<crate::reserve::Reserve>, ledger: &crate::ledger::Ledger, note: &OLive<N>, n: &crate::reserve::Left, nhash: [u8; 32], tag: i64, next: crate::reserve::Reserve, paid: i64, rest: Option<crate::reserve::Rest>, script: &LibScript, p: Payer) -> Result<OBuilt> {
    let s = &reserve.s;
    let [leg] = n.legs.as_slice() else { return invalid("a note of one option leg (several legs: with the note of several, docs 17.8j, 9)") };
    let (head, _, _) = crate::reserve::Reserve::book_of_option(leg)?;
    let shown = ledger.shown(&head.key).ok_or_else(|| Error::Invalid("the leg's series is not in the reserve's books".into()))?;
    let mut d = ODraft::new(p.rate, FeeMode::Relay);
    let who: Vec<u8> = [0i64, 2, 2].iter().flat_map(|w| sm8(*w)).collect();
    let args = vec![
        bv(who), bv(sm8(0).to_vec()), iv(pinned::kit().object_len() as i64), bv(s.terms()), bv(s.rows_bytes()), bv(s.books_head()), bv(s.moving()), bv(crate::thin::leg_bytes(leg)), iv(0), bv(n.key.to_vec()), iv(n.asked), iv(tag), iv(0),
        bv(leaf138(&shown.row)), iv(shown.place as i64), bv(beside192(&shown.beside)),
    ];
    let (id, lid) = enter_hash(&mut d, lib, reserve, &s.hash(), "reserve", script, "KpfResApplyLeftOption", "apply", args, 0)?;
    d.contract(note, OWhich::T(SLOT), pinned::kit().object(lib, &nhash), "go", vec![iv(1), iv(1)], "note", 0);
    let taken = crate::reserve::held_for(n.asked, note.value as i64);
    let value = (reserve.value as i64).checked_sub(paid).and_then(|v| v.checked_add(taken)).filter(|v| *v >= 0).ok_or_else(|| Error::Invalid("what the reserve would hold is beyond what is counted".into()))?;
    d.out(value as u64, hash_spk(lib, &next.hash()), Some((0, id)), "reserve", None);
    keep(&mut d, script, lid)?;
    if let Some(left) = &rest {
        let c = left.claim();
        d.out(c.value() as u64, hash_spk(lib, &c.hash()), Some((0, id)), "note", None);
    }
    d.fund(p.funds, &p.change_to);
    // (What the note's output holds above its least and what the reserve takes is its user's: docs 15.21.)
    let back = crate::reserve::back_for(n.asked, note.value as i64);
    if paid + back > 0 {
        d.last(paid + back, &n.key, "what the user is paid, and what the note held for it", &p.change_to);
    }
    d.finish()
}

/// `KpfResApplyLeftOptionCalled.apply`, `KpfResApplyLeftManyOptionCalled.apply` (docs 17.8j, C2): a note with option legs applied to a CALLED reserve
/// whose tree is `ledger`: a position's own (`tag` 6) or a call close's (`tag` 9, with what its young legs gained).
/// The reserve and the ledger after, and the claim written, which says its class.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn apply_left_option_called(lib: &[u8; 32], reserve: &OLive<crate::reserve::Reserve>, ledger: &crate::ledger::Ledger, note: &OLive<crate::reserve::Left>, tag: i64, young: i64, script: &LibScript, p: Payer) -> Result<(OBuilt, crate::reserve::Reserve, crate::ledger::Ledger, Option<crate::reserve::Claim>)> {
    let (next, after, at, paid, claim) = reserve.s.left_d_class(ledger, &note.s, tag, young, note.value as i64)?;
    let b = apply_left_option_called_of(lib, reserve, ledger, note, &note.s, note.s.hash_as(tag, young), tag, young, &at, next, paid, claim, script, p)?;
    Ok((b, next, after, claim))
}

/// As `apply_left_option_called`, of the note that an option leg was not opened (tag 8: it asks nothing).
pub fn apply_unentered_option_called(lib: &[u8; 32], reserve: &OLive<crate::reserve::Reserve>, ledger: &crate::ledger::Ledger, note: &OLive<crate::backed::Unentered>, script: &LibScript, p: Payer) -> Result<(OBuilt, crate::reserve::Reserve, crate::ledger::Ledger)> {
    let left = note.s.as_left();
    let (next, after, at, paid, claim) = reserve.s.left_d_class(ledger, &left, crate::reserve::NOTE_LEFT, 0, crate::reserve::NOTE_MIN)?;
    let b = apply_left_option_called_of(lib, reserve, ledger, note, &left, note.s.hash(), crate::backed::NOTE_UNENTERED, 0, &at, next, paid, claim, script, p)?;
    Ok((b, next, after))
}

/// As `apply_left_option_called`, the note's hash and kind and the outputs said (for whoever tests what the scripts refuse).
/// A note of one leg by `KpfResApplyLeftOptionCalled`, of several by `KpfResApplyLeftManyOptionCalled`.
#[allow(clippy::too_many_arguments)]
pub fn apply_left_option_called_of<N>(lib: &[u8; 32], reserve: &OLive<crate::reserve::Reserve>, ledger: &crate::ledger::Ledger, note: &OLive<N>, n: &crate::reserve::Left, nhash: [u8; 32], tag: i64, young: i64, at: &[usize], next: crate::reserve::Reserve, paid: i64, claim: Option<crate::reserve::Claim>, script: &LibScript, p: Payer) -> Result<OBuilt> {
    let s = &reserve.s;
    if n.legs.is_empty() || n.legs.len() > 6 {
        return invalid("a note of one to six legs");
    }
    let (mut b, mut rows, mut leaves, mut places, mut besides) = (ledger.clone(), vec![], vec![], vec![], vec![]);
    let mut futures = at.iter();
    for l in &n.legs {
        if crate::backed_row::option_of(l).is_some() {
            let (head, units, basis) = crate::reserve::Reserve::book_of_option(l)?;
            let shown = b.shown(&head.key).ok_or_else(|| Error::Invalid("an option leg's series is not in the reserve's books".into()))?;
            leaves.extend(leaf138(&shown.row));
            places.push(shown.place as i64);
            besides.extend(beside192(&shown.beside));
            rows.push(0i64);
            b = b.moved(&head.key, units.checked_neg().unwrap_or(0), -l.size, basis.checked_neg().unwrap_or(0))?;
        } else {
            let r = futures.next().ok_or_else(|| Error::Invalid("a row a futures leg of the note".into()))?;
            leaves.extend(vec![0u8; 138]);
            places.push(0);
            besides.extend(vec![0u8; 192]);
            rows.push(*r as i64);
        }
    }
    let mut d = ODraft::new(p.rate, FeeMode::Relay);
    let who: Vec<u8> = [0i64, 2, 2].iter().flat_map(|w| sm8(*w)).collect();
    let mut args = vec![bv(who), bv(sm8(0).to_vec()), iv(pinned::kit().object_len() as i64), bv(s.terms()), bv(s.rows_bytes()), bv(s.books_head()), bv(s.moving())];
    let name = if n.legs.len() == 1 {
        if crate::backed_row::option_of(&n.legs[0]).is_none() {
            return invalid("a note of one futures leg is applied by the futures' script");
        }
        args.extend([bv(crate::thin::leg_bytes(&n.legs[0])), iv(0), bv(n.key.to_vec()), iv(n.asked), iv(tag), iv(young), bv(leaves), iv(places[0]), bv(besides)]);
        "KpfResApplyLeftOptionCalled"
    } else {
        args.extend([bv(n.legs.iter().flat_map(crate::thin::leg_bytes).collect()), bv(rows.iter().flat_map(|r| sm8(*r)).collect()), bv(n.key.to_vec()), iv(n.asked), iv(tag), iv(young), bv(leaves), bv(places.iter().flat_map(|r| sm8(*r)).collect()), bv(besides)]);
        "KpfResApplyLeftManyOptionCalled"
    };
    let (id, lid) = enter_hash(&mut d, lib, reserve, &s.hash(), "reserve", script, name, "apply", args, 0)?;
    d.contract(note, OWhich::T(SLOT), pinned::kit().object(lib, &nhash), "go", vec![iv(1), iv(1)], "note", 0);
    let taken = crate::reserve::held_for(n.asked, note.value as i64);
    let value = (reserve.value as i64).checked_sub(paid).and_then(|v| v.checked_add(taken)).filter(|v| *v >= 0).ok_or_else(|| Error::Invalid("what the reserve would hold is beyond what is counted".into()))?;
    d.out(value as u64, hash_spk(lib, &next.hash()), Some((0, id)), "reserve", None);
    keep(&mut d, script, lid)?;
    if let Some(c) = &claim {
        d.out(c.value() as u64, hash_spk(lib, &c.hash()), Some((0, id)), "note", None);
    }
    d.fund(p.funds, &p.change_to);
    // (What the note's output holds above its least and what the reserve takes is its user's: docs 15.21.)
    let back = crate::reserve::back_for(n.asked, note.value as i64);
    if paid + back > 0 {
        d.last(paid + back, &n.key, "what the user is paid, and what the note held for it", &p.change_to);
    }
    d.finish()
}

/// `KpfResVoidLeft.void`: a note of legs one of which is no leg of the reserve's ledger is spent, the reserve as it is
/// (it is applied by nothing, and would end every withdrawal). `k`: the leg that is not in the ledger (`Reserve::gone_at`).
pub fn void_left(lib: &[u8; 32], reserve: &OLive<crate::reserve::Reserve>, note: &OLive<crate::reserve::Left>, k: usize, script: &LibScript, p: Payer) -> Result<OBuilt> {
    left_void_of(lib, reserve, note, &note.s, note.s.hash(), crate::reserve::NOTE_LEFT, 0, k, script, p)
}

/// As `void_left`, of a note by its kind: a call close's is tag 9, with what its young legs gained.
#[allow(clippy::too_many_arguments)]
pub fn void_left_called(lib: &[u8; 32], reserve: &OLive<crate::reserve::Reserve>, note: &OLive<crate::reserve::Left>, tag: i64, young: i64, k: usize, script: &LibScript, p: Payer) -> Result<OBuilt> {
    left_void_of(lib, reserve, note, &note.s, note.s.hash_as(tag, young), tag, young, k, script, p)
}

/// As `void_left`, of the note that a leg was not opened.
pub fn void_unentered(lib: &[u8; 32], reserve: &OLive<crate::reserve::Reserve>, note: &OLive<crate::backed::Unentered>, script: &LibScript, p: Payer) -> Result<OBuilt> {
    left_void_of(lib, reserve, note, &note.s.as_left(), note.s.hash(), crate::backed::NOTE_UNENTERED, 0, 0, script, p)
}

/// `KpfResVoidLeftOption.void` (docs 17.8j, C3): a note one of whose option legs (`k`: `Reserve::gone_at_d`) is no leg of the
/// reserve's tree `ledger` is spent, the reserve as it is. Shown the leaf of the leg's key, or the leaf before where
/// none stands. `tag`, `young` and the note's hash as it is (a position's own: 6, `Left::hash`; a call close's: 9).
#[allow(clippy::too_many_arguments)]
pub fn void_left_option<N>(lib: &[u8; 32], reserve: &OLive<crate::reserve::Reserve>, ledger: &crate::ledger::Ledger, note: &OLive<N>, n: &crate::reserve::Left, nhash: [u8; 32], tag: i64, young: i64, k: usize, script: &LibScript, p: Payer) -> Result<OBuilt> {
    use crate::ledger::Key;
    let s = &reserve.s;
    if n.sid != s.sid || n.legs.is_empty() || n.legs.len() > 6 || k >= n.legs.len() {
        return invalid("a note to this reserve, of one to six legs, and one of them named");
    }
    let l = &n.legs[k];
    // (The leaf of the leg's key; or, where none stands, the leaf before it; for a leg that is no leg, any.)
    let key = crate::backed_row::option_of(l).map(|o| Key { market: l.market, day: o.day, of: if o.call { crate::ledger::OF_CALLS } else { crate::ledger::OF_PUTS }, strike: o.strike });
    let shown = key.and_then(|k| ledger.shown(&k).or_else(|| ledger.before(&k).and_then(|r| ledger.shown(&r.key)))).or_else(|| ledger.shown(&Key::HEAD)).ok_or_else(|| Error::Invalid("the ledger has no leaf to show".into()))?;
    let named = ledger.leaves.iter().flatten().find(|x| x.key != Key::HEAD && x.key.hash() == shown.row.next).map_or(Key::HEAD, |x| x.key);
    let mut d = ODraft::new(p.rate, FeeMode::Relay);
    let who: Vec<u8> = [0i64, 2, 2].iter().flat_map(|w| sm8(*w)).collect();
    let args = vec![
        bv(who), bv(sm8(0).to_vec()), iv(pinned::kit().object_len() as i64), bv(s.terms()), bv(s.rows_bytes()), bv(s.books_head()), bv(s.moving()),
        bv(n.legs.iter().flat_map(crate::thin::leg_bytes).collect()), iv(k as i64), bv(n.key.to_vec()), iv(n.asked), iv(tag), iv(young),
        bv(leaf138(&shown.row)), iv(shown.place as i64), bv(beside192(&shown.beside)), bv(named.bytes()),
    ];
    let (id, lid) = enter_hash(&mut d, lib, reserve, &s.hash(), "reserve", script, "KpfResVoidLeftOption", "void", args, 0)?;
    d.contract(note, OWhich::T(SLOT), pinned::kit().object(lib, &nhash), "go", vec![iv(1), iv(1)], "note", 0);
    let more = crate::reserve::held_for(n.asked, note.value as i64);
    let next = s.voided_d(ledger, n, note.value as i64).unwrap_or(*s);
    d.out(reserve.value + more as u64, hash_spk(lib, &next.hash()), Some((0, id)), "reserve", None);
    keep(&mut d, script, lid)?;
    d.fund(p.funds, &p.change_to);
    d.finish()
}

#[allow(clippy::too_many_arguments)]
fn left_void_of<N>(lib: &[u8; 32], reserve: &OLive<crate::reserve::Reserve>, note: &OLive<N>, n: &crate::reserve::Left, nhash: [u8; 32], tag: i64, young: i64, k: usize, script: &LibScript, p: Payer) -> Result<OBuilt> {
    let s = &reserve.s;
    if n.sid != s.sid || n.legs.is_empty() || n.legs.len() > 6 || k >= n.legs.len() {
        return invalid("a note to this reserve, of one to six legs, and one of them named");
    }
    let mut d = ODraft::new(p.rate, FeeMode::Relay);
    let who: Vec<u8> = [0i64, 2, 2].iter().flat_map(|w| sm8(*w)).collect();
    let args = vec![
        bv(who), bv(sm8(0).to_vec()), iv(pinned::kit().object_len() as i64), bv(s.terms()), bv(s.rows_bytes()), bv(s.books_head()), bv(s.moving()),
        bv(n.legs.iter().flat_map(crate::thin::leg_bytes).collect()), iv(k as i64), bv(n.key.to_vec()), iv(n.asked), iv(tag), iv(young),
    ];
    let (id, lid) = enter_hash(&mut d, lib, reserve, &s.hash(), "reserve", script, "KpfResVoidLeft", "void", args, 0)?;
    d.contract(note, OWhich::T(SLOT), pinned::kit().object(lib, &nhash), "go", vec![iv(1), iv(1)], "note", 0);
    // (The reserve holds what the note held for it: `Reserve::voided`. Where the leg named is a leg of the ledger the
    // reserve is written as it is, and the script refuses.)
    let more = crate::reserve::held_for(n.asked, note.value as i64);
    let next = s.voided_holding(n, note.value as i64).unwrap_or(*s);
    d.out(reserve.value + more as u64, hash_spk(lib, &next.hash()), Some((0, id)), "reserve", None);
    keep(&mut d, script, lid)?;
    d.fund(p.funds, &p.change_to);
    d.finish()
}

/// The applying of a note of legs whose object is `note` (its state's hash `nhash`, its kind `tag`).
#[allow(clippy::too_many_arguments)]
fn left_apply_of<N>(lib: &[u8; 32], reserve: &OLive<crate::reserve::Reserve>, note: &OLive<N>, n: &crate::reserve::Left, nhash: [u8; 32], tag: i64, young: i64, at: &[usize], next: crate::reserve::Reserve, paid: i64, rest: Option<crate::reserve::Claim>, script: &LibScript, p: Payer) -> Result<(OBuilt, crate::reserve::Reserve, Option<crate::reserve::Claim>)> {
    let s = &reserve.s;
    if n.legs.is_empty() || at.len() != n.legs.len() {
        return invalid("a note of legs, and a row a leg");
    }
    let mut d = ODraft::new(p.rate, FeeMode::Relay);
    let who: Vec<u8> = [0i64, 2, 2].iter().flat_map(|w| sm8(*w)).collect();
    let mut args = vec![bv(who), bv(sm8(0).to_vec()), iv(pinned::kit().object_len() as i64), bv(s.terms()), bv(s.rows_bytes()), bv(s.books_head()), bv(s.moving())];
    if n.legs.len() == 1 {
        args.extend([bv(crate::thin::leg_bytes(&n.legs[0])), iv(at[0] as i64)]);
    } else {
        args.extend([bv(n.legs.iter().flat_map(crate::thin::leg_bytes).collect()), bv(at.iter().flat_map(|r| sm8(*r as i64)).collect())]);
    }
    // (The note's kind, and what a call close's says its young legs gained: docs 17.8c.)
    args.extend([bv(n.key.to_vec()), iv(n.asked), iv(tag), iv(young)]);
    let (id, lid) = enter_hash(&mut d, lib, reserve, &s.hash(), "reserve", script, of_pair(script, left_script_on(s, n.legs.len())), "apply", args, 0)?;
    d.contract(note, OWhich::T(SLOT), pinned::kit().object(lib, &nhash), "go", vec![iv(1), iv(1)], "note", 0);
    // (Below zero, what is asked is what the position paid: the note holds it, and the reserve takes what the note's
    // output holds above a note's least, and no more than the note says.)
    let taken = crate::reserve::held_for(n.asked, note.value as i64);
    let value = (reserve.value as i64).checked_sub(paid).and_then(|v| v.checked_add(taken)).filter(|v| *v >= 0).ok_or_else(|| Error::Invalid("what the reserve would hold is beyond what is counted".into()))?;
    d.out(value as u64, hash_spk(lib, &next.hash()), Some((0, id)), "reserve", None);
    keep(&mut d, script, lid)?;
    if let Some(left) = &rest {
        d.out(left.value() as u64, hash_spk(lib, &left.hash()), Some((0, id)), "note", None);
    }
    d.fund(p.funds, &p.change_to);
    // (What the note's output holds above its least and what the reserve takes is its user's: docs 15.21.)
    let back = crate::reserve::back_for(n.asked, note.value as i64);
    if paid + back > 0 {
        d.last(paid + back, &n.key, "what the user is paid, and what the note held for it", &p.change_to);
    }
    Ok((d.finish()?, next, rest))
}

/// `KpfResApplyMark.apply`: the note that a leg was marked is applied to its reserve. Input 0 is the reserve, input 2 the
/// note; output 0 the reserve, what its legs were entered at moved by what it paid or owes; output 2 the note of the
/// rest where the reserve did not hold what was asked; what it paid is the last output, to the user's key.
pub fn apply_mark(lib: &[u8; 32], reserve: &OLive<crate::reserve::Reserve>, note: &OLive<crate::reserve::MarkNote>, script: &LibScript, p: Payer) -> Result<(OBuilt, crate::reserve::Reserve, Option<crate::reserve::Rest>)> {
    let (next, paid, rest) = reserve.s.marked(&note.s)?;
    apply_mark_as(lib, reserve, note, next, paid, rest, script, p)
}

/// As `apply_mark`, with the claim written, which under a call says its class (docs 17.8c).
#[allow(clippy::type_complexity)]
pub fn apply_mark_called(lib: &[u8; 32], reserve: &OLive<crate::reserve::Reserve>, note: &OLive<crate::reserve::MarkNote>, script: &LibScript, p: Payer) -> Result<(OBuilt, crate::reserve::Reserve, Option<crate::reserve::Claim>)> {
    let (next, paid, claim) = reserve.s.marked_class(&note.s)?;
    apply_mark_as_called(lib, reserve, note, next, paid, claim, script, p)
}

/// As `apply_mark_as`, of the claim as it is given.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn apply_mark_as(lib: &[u8; 32], reserve: &OLive<crate::reserve::Reserve>, note: &OLive<crate::reserve::MarkNote>, next: crate::reserve::Reserve, paid: i64, rest: Option<crate::reserve::Rest>, script: &LibScript, p: Payer) -> Result<(OBuilt, crate::reserve::Reserve, Option<crate::reserve::Rest>)> {
    let (b, next, claim) = apply_mark_as_called(lib, reserve, note, next, paid, rest.map(|r| r.claim()), script, p)?;
    Ok((b, next, claim.map(|c| crate::reserve::Rest { sid: c.sid, key: c.key, amount: c.amount1 })))
}

/// As `apply_mark_called`, with the outputs said (for whoever tests what the script refuses).
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn apply_mark_as_called(lib: &[u8; 32], reserve: &OLive<crate::reserve::Reserve>, note: &OLive<crate::reserve::MarkNote>, next: crate::reserve::Reserve, paid: i64, rest: Option<crate::reserve::Claim>, script: &LibScript, p: Payer) -> Result<(OBuilt, crate::reserve::Reserve, Option<crate::reserve::Claim>)> {
    let (s, n) = (&reserve.s, &note.s);
    let mut d = ODraft::new(p.rate, FeeMode::Relay);
    let who: Vec<u8> = [0i64, 2, 2].iter().flat_map(|w| sm8(*w)).collect();
    let args = vec![
        bv(who), bv(sm8(0).to_vec()), iv(pinned::kit().object_len() as i64), bv(s.terms()), bv(if of_pair(script, mark_script_on(s)) == "KpfResApplyMarkCalled" { s.books_open() } else { s.books_hash().to_vec() }), bv(s.moving()),
        bv(crate::thin::leg_bytes(&n.leg)), iv(n.entry), bv(n.key.to_vec()), iv(n.asked),
    ];
    let (id, lid) = enter_hash(&mut d, lib, reserve, &s.hash(), "reserve", script, of_pair(script, mark_script_on(s)), "apply", args, 0)?;
    d.contract(note, OWhich::T(SLOT), pinned::kit().object(lib, &n.hash()), "go", vec![iv(1), iv(1)], "note", 0);
    let value = (reserve.value as i64).checked_sub(paid).filter(|v| *v >= 0).ok_or_else(|| Error::Invalid("what the reserve would hold is beyond what is counted".into()))?;
    d.out(value as u64, hash_spk(lib, &next.hash()), Some((0, id)), "reserve", None);
    keep(&mut d, script, lid)?;
    if let Some(left) = &rest {
        d.out(left.value() as u64, hash_spk(lib, &left.hash()), Some((0, id)), "note", None);
    }
    d.fund(p.funds, &p.change_to);
    // (What the note's output holds above its least and what the reserve takes is its user's: docs 15.21.)
    let back = crate::reserve::back_for(n.asked, note.value as i64);
    if paid + back > 0 {
        d.last(paid + back, &n.key, "what the user is paid, and what the note held for it", &p.change_to);
    }
    Ok((d.finish()?, next, rest))
}

/// `KpfBackedAnswerTokenOut.lapse`: a sale of tokens (kind 15) that stands and that nobody applied, as old as its life
/// (`Statement::sale_life`), is ended by anyone: the position again, half of the bond to `ender`, half in the script's
/// copy. `age`: the age the transaction says of the statement's output (the life, for whoever does not test).
pub fn token_out_lapse(lib: &[u8; 32], obj: &OLive<Statement>, script: &LibScript, ender: [u8; 32], age: u64, p: Payer) -> Result<OBuilt> {
    let c = &obj.s;
    if c.kind != crate::backed::KIND_C_TOK_SOLD {
        return invalid("only a sale of tokens is ended as not applied");
    }
    let half = c.bond / 2;
    let mut d = ODraft::new(p.rate, FeeMode::Relay);
    let mut args = vec![bv(vec![0; 24]), bv(sm8(age as i64).to_vec()), iv(pinned::kit().object_len() as i64), bv(c.position.to_vec()), iv(c.t0), bv(c.arg.to_vec()), bv(c.outs.hash().to_vec()), iv(c.bond), bv(c.stater_key.to_vec()), iv(c.dispute_period), iv(c.max_delay), iv(c.held)];
    args.push(bv(ender.to_vec()));
    let (id, lid) = enter_hash(&mut d, lib, obj, &c.hash(), "statement", script, "KpfBackedAnswerTokenOut", "lapse", args, age)?;
    d.out(obj.value - c.bond as u64, hash_spk(lib, &c.position), Some((0, id)), "object", None);
    keep_with(&mut d, script, lid, c.bond - half)?;
    d.fund(p.funds, &p.change_to);
    if half > 0 {
        d.last(half, &ender, "half the bond, to who ended the sale", &p.change_to);
    }
    d.finish()
}

/// What a vault's output and a token output hold, in KAS: a carrier a block takes beside the others.
pub const VAULT_VALUE: u64 = 100_000_000;

/// The token input of a transaction: a holding of the reference program, its leader (the first input of the
/// token's id), which says the next states. `key`: the owner's key where a key owns it; none where a covenant id
/// does (a vault's presence is the leave).
pub(crate) fn token_in(d: &mut ODraft, tokens: &OLive<crate::kob::TokenState>, next: &[crate::kob::TokenState], key: Option<[u8; 32]>) -> Result<(usize, Hash)> {
    let id = tokens.id.ok_or_else(|| Error::Invalid("the tokens carry no covenant id".into()))?;
    let witness = match key {
        Some(k) => Arg::LeaderSig(k),
        None => Arg::V(ArtifactValue::Bytes(vec![0x00])),
    };
    let args = vec![Arg::V(ArtifactValue::Array(next.iter().map(|s| s.value()).collect())), witness];
    let entry = kaspa_consensus_core::tx::UtxoEntry::new(tokens.value, tokens.s.spk(), tokens.daa, false, Some(id));
    let i = d.input(tokens.op, entry, OPlan::Contract { which: OWhich::Token, redeem: tokens.s.redeem(), entry: "transfer", args }, "tokens", 0);
    Ok((i, id))
}

/// `KpfBackedDepositToken`: `amount` of the user's tokens `tokens` enter a reserve-backed position as a token leg at the discount
/// `disc` (basis points), priced in units of `scale` up to `price_max`. Input 0 is the position, input 2 the
/// tokens, input 3 the funder's first coin (which gives birth to the vault); output 0 the position with the leg,
/// output 2 the vault, output 3 the tokens owned by the vault's id, output 4 the user's token change. The user
/// and the reserve's holder sign. Returns also the position after, the vault, the leg and the tokens' state.
#[allow(clippy::too_many_arguments)]
pub fn deposit_token(lib: &[u8; 32], position: &OLive<Position>, script: &LibScript, tokens: &OLive<crate::kob::TokenState>, amount: i64, disc: i64, scale: i64, price_max: i64, p: Payer) -> Result<(OBuilt, Position, crate::backed::Vault, crate::cross::XLeg, crate::kob::TokenState)> {
    let a = &position.s;
    let rid = position.id.ok_or_else(|| Error::Invalid("the position carries no covenant id".into()))?;
    let tid = tokens.id.ok_or_else(|| Error::Invalid("the tokens carry no covenant id".into()))?;
    let Some(coin) = p.funds.first() else { return invalid("tokens enter with a coin of the funder's: it gives birth to the vault") };
    if amount <= 0 || amount > tokens.s.amount || tokens.s.scheme != crate::kob::SCHEME_P2PK || tokens.s.owner != a.a_key {
        return invalid("the tokens are the user's own (owned by its key), and no fewer than enter");
    }
    let token = crate::backed::TokenOf::reference(tid.as_bytes(), tokens.s.ext.as_bytes());
    let vault = crate::backed::Vault { rid: rid.as_bytes(), token, amount };
    // (The vault's id is of the coin that gives birth to it and of its output, the third: it is known before the
    // leg that names it is written.)
    let born = kaspa_consensus_core::tx::TransactionOutput { value: VAULT_VALUE, script_public_key: hash_spk(lib, &vault.hash()), covenant: None };
    let vid = kaspa_consensus_core::hashing::covenant_id::covenant_id(coin.outpoint, std::iter::once((2u32, &born)));
    let leg = crate::cross::XLeg { market: token.market(), committee: vid.as_bytes(), scale, price_max, size: amount, dir: crate::backed::DIR_SPOT, entry: disc };
    let next = a.spot_added(&leg, &token, position.daa as i64)?;
    // An input that landed at or after the position's time: the funder's coin (input 3), or the position (0).
    let f = if coin.daa as i64 >= a.cooldown {
        3
    } else if position.daa as i64 >= a.cooldown {
        0
    } else {
        return invalid("the position says a time before which nothing is done on it at will: fund with a coin that landed at or after it");
    };
    let custody = crate::kob::TokenState::covid(amount, vid, tokens.s.ext);
    let change = (tokens.s.amount > amount).then(|| crate::kob::TokenState::p2pk(tokens.s.amount - amount, tokens.s.owner, tokens.s.ext));
    let mut d = ODraft::new(p.rate, FeeMode::Relay);
    let args = vec![
        bv(vec![0; 24]), bv(sm8(0).to_vec()), iv(pinned::kit().object_len() as i64), bv(a.terms()), bv(a.legs_root().to_vec()), bv(a.moving()), bv(crate::thin::leg_bytes(&leg)),
        bv(token.id.to_vec()), bv(token.tpl.to_vec()), iv(token.pre), iv(token.suf), bv(token.ext.to_vec()), iv(2), iv(2), iv(3), iv(f), iv(3), Arg::Sig(a.a_key), Arg::Sig(a.b_key),
    ];
    let (id, lid) = enter_hash(&mut d, lib, position, &a.hash(), "position", script, "KpfBackedDepositToken", "deposit", args, 0)?;
    let states: Vec<crate::kob::TokenState> = std::iter::once(custody.clone()).chain(change.clone()).collect();
    let (ti, _) = token_in(&mut d, tokens, &states, Some(tokens.s.owner))?;
    d.out(position.value, hash_spk(lib, &next.hash()), Some((0, id)), "position", None);
    keep(&mut d, script, lid)?;
    let vo = d.genesis_script(hash_spk(lib, &vault.hash()), VAULT_VALUE, 3, false, "vault");
    let co = d.out(VAULT_VALUE, custody.spk(), Some((ti as u16, tid)), "the vault's tokens", None);
    if let Some(c) = &change {
        d.out(tokens.value.max(VAULT_VALUE), c.spk(), Some((ti as u16, tid)), "the user's tokens", None);
    }
    if (ti, vo, co) != (2, 2, 3) {
        return invalid("the places of the tokens, the vault and its tokens are not the ones the script is told");
    }
    d.fund(p.funds, &p.change_to);
    Ok((d.finish()?, next, vault, leg, custody))
}

/// `KpfBackedPayVaultNote`: a vault note is paid. Input 0 is the vault, input 2 the vault note, input 3 the vault's tokens; output
/// 0 the tokens, owned by the vault note's key. The vault ends and the vault note is spent. `leg`: the token leg the
/// vault note is of.
pub fn backed_pay_vault_note(lib: &[u8; 32], vault: &OLive<crate::backed::Vault>, vault_note: &OLive<crate::backed::VaultNote>, tokens: &OLive<crate::kob::TokenState>, leg: &crate::cross::XLeg, script: &LibScript, p: Payer) -> Result<(OBuilt, crate::kob::TokenState)> {
    let (v, t) = (&vault.s, &vault_note.s);
    let vid = vault.id.ok_or_else(|| Error::Invalid("the vault carries no covenant id".into()))?;
    let tid = tokens.id.ok_or_else(|| Error::Invalid("the tokens carry no covenant id".into()))?;
    if crate::backed::chain_of_one(leg) != t.chain || leg.committee != vid.as_bytes() || leg.size != v.amount || vault_note.id.map(|x| x.as_bytes()) != Some(v.rid) {
        return invalid("the vault note is of the leg shown, under the id the vault says; the leg names this vault and its amount");
    }
    if tokens.s.amount != v.amount || tokens.s.owner != vid.as_bytes() || tokens.s.scheme != crate::kob::SCHEME_COVID || tid.as_bytes() != v.token.id {
        return invalid("the tokens are the vault's: of its token and amount, owned by its id");
    }
    let paid = crate::kob::TokenState::p2pk(v.amount, t.key, tokens.s.ext);
    let mut d = ODraft::new(p.rate, FeeMode::Relay);
    let who: Vec<u8> = [0i64, 2, 2].iter().flat_map(|w| sm8(*w)).collect();
    let k = &v.token;
    let args = vec![
        bv(who), bv(sm8(0).to_vec()), iv(pinned::kit().object_len() as i64), bv(v.rid.to_vec()), bv(k.id.to_vec()), bv(k.tpl.to_vec()), iv(k.pre), iv(k.suf), bv(k.ext.to_vec()),
        bv(crate::thin::leg_bytes(leg)), bv(t.key.to_vec()), iv(3), iv(0),
    ];
    let (_, lid) = enter_hash(&mut d, lib, vault, &v.hash(), "vault", script, "KpfBackedPayVaultNote", "pay", args, 0)?;
    d.contract(vault_note, OWhich::T(SLOT), pinned::kit().object(lib, &t.hash()), "go", vec![iv(1), iv(1)], "vault note", 0);
    let (ti, _) = token_in(&mut d, tokens, std::slice::from_ref(&paid), None)?;
    d.out(tokens.value.max(VAULT_VALUE), paid.spk(), Some((ti as u16, tid)), "the tokens, to the vault note's key", None);
    keep(&mut d, script, lid)?;
    if ti != 3 {
        return invalid("the place of the tokens is not the one the script is told");
    }
    d.fund(p.funds, &p.change_to);
    Ok((d.finish()?, paid))
}

/// `KpfBackedPayOwed.pay`: anyone pays `amount` of what a reserve-backed position owes its reserve. Output 0 is the position, owing
/// that much less; output 2 the note that holds the coins.
pub fn owed_pay(lib: &[u8; 32], position: &OLive<Position>, script: &LibScript, amount: i64, p: Payer) -> Result<(OBuilt, Position, crate::reserve::Owed)> {
    let (next, note) = position.s.owed_paid(amount)?;
    let b = owed_pay_as(lib, position, script, amount, &next, &note, p)?;
    Ok((b, next, note))
}

/// As `owed_pay`, with the outputs said (for whoever tests what the script refuses).
pub fn owed_pay_as(lib: &[u8; 32], position: &OLive<Position>, script: &LibScript, amount: i64, next: &Position, note: &crate::reserve::Owed, p: Payer) -> Result<OBuilt> {
    let a = &position.s;
    let mut d = ODraft::new(p.rate, FeeMode::Relay);
    let args = vec![bv(vec![0; 24]), bv(sm8(0).to_vec()), iv(pinned::kit().object_len() as i64), bv(a.fixed_hash().to_vec()), bv(a.moving()), iv(amount)];
    let (id, lid) = enter_hash(&mut d, lib, position, &a.hash(), "position", script, "KpfBackedPayOwed", "pay", args, 0)?;
    d.out(position.value, hash_spk(lib, &next.hash()), Some((0, id)), "position", None);
    keep(&mut d, script, lid)?;
    d.out(note.value() as u64, hash_spk(lib, &note.hash()), Some((0, id)), "note", None);
    d.fund(p.funds, &p.change_to);
    d.finish()
}

/// `KpfBackedPayOwed.apply`: a note of what was paid of what a position owed is applied to its reserve. Input 0 is the
/// reserve, input 2 the note; output 0 the reserve, holding that much more.
pub fn owed_apply(lib: &[u8; 32], reserve: &OLive<crate::reserve::Reserve>, note: &OLive<crate::reserve::Owed>, script: &LibScript, p: Payer) -> Result<(OBuilt, crate::reserve::Reserve)> {
    let next = reserve.s.paid_in(&note.s, note.value as i64)?;
    Ok((owed_apply_as(lib, reserve, note, next, script, p)?, next))
}

/// As `owed_apply`, with the reserve after said.
pub fn owed_apply_as(lib: &[u8; 32], reserve: &OLive<crate::reserve::Reserve>, note: &OLive<crate::reserve::Owed>, next: crate::reserve::Reserve, script: &LibScript, p: Payer) -> Result<OBuilt> {
    let (s, n) = (&reserve.s, &note.s);
    let mut d = ODraft::new(p.rate, FeeMode::Relay);
    let who: Vec<u8> = [0i64, 2, 2].iter().flat_map(|w| sm8(*w)).collect();
    let args = vec![bv(who), bv(sm8(0).to_vec()), iv(pinned::kit().object_len() as i64), bv(s.terms()), bv(s.books_hash().to_vec()), bv(s.moving()), iv(n.amount)];
    let (id, lid) = enter_hash(&mut d, lib, reserve, &s.hash(), "reserve", script, "KpfBackedPayOwed", "apply", args, 0)?;
    d.contract(note, OWhich::T(SLOT), pinned::kit().object(lib, &n.hash()), "go", vec![iv(1), iv(1)], "note", 0);
    let more = (next.held - s.held).max(0);
    d.out(reserve.value + more as u64, hash_spk(lib, &next.hash()), Some((0, id)), "reserve", None);
    keep(&mut d, script, lid)?;
    d.fund(p.funds, &p.change_to);
    d.finish()
}

/// `KpfResApplyLeft.rest`: an IOU is paid as far as the reserve holds.
pub fn pay_iou(lib: &[u8; 32], reserve: &OLive<crate::reserve::Reserve>, note: &OLive<crate::reserve::Rest>, script: &LibScript, p: Payer) -> Result<(OBuilt, crate::reserve::Reserve, Option<crate::reserve::Rest>)> {
    let (s, n) = (&reserve.s, &note.s);
    let (next, paid, rest) = s.rest_paid(n)?;
    let mut d = ODraft::new(p.rate, FeeMode::Relay);
    let who: Vec<u8> = [0i64, 2, 2].iter().flat_map(|w| sm8(*w)).collect();
    let args = vec![bv(who), bv(sm8(0).to_vec()), iv(pinned::kit().object_len() as i64), bv(s.terms()), bv(s.rows_bytes()), bv(s.books_head()), bv(s.moving()), bv(n.key.to_vec()), iv(n.amount)];
    let (id, lid) = enter_hash(&mut d, lib, reserve, &s.hash(), "reserve", script, "KpfResPayIou", "pay", args, 0)?;
    d.contract(note, OWhich::T(SLOT), pinned::kit().object(lib, &n.hash()), "go", vec![iv(1), iv(1)], "note", 0);
    d.out((reserve.value as i64 - paid) as u64, hash_spk(lib, &next.hash()), Some((0, id)), "reserve", None);
    keep(&mut d, script, lid)?;
    if let Some(left) = &rest {
        d.out(left.value() as u64, hash_spk(lib, &left.hash()), Some((0, id)), "note", None);
    }
    d.fund(p.funds, &p.change_to);
    if paid > 0 {
        d.last(paid, &n.key, "what the user is paid", &p.change_to);
    }
    Ok((d.finish()?, next, rest))
}

// ---------------------------------------------------------------- a leg is opened by a statement

// ---------------------------------------------------------------- the withdrawal

/// `KpfStmtState` for a withdrawal: the reserve's holder states that it withdraws `amount` at the prices `prices` (one a row).
/// After the dispute period anyone applies it (`stated_apply`); before, anyone disputes its end or the price of a
/// row (`point_dispute`: the points 0 and 1 to 4), or ends it by a note to the reserve that is not applied
/// (`draw_note`).
pub fn reserve_withdraw(lib: &[u8; 32], reserve: &OLive<crate::reserve::Reserve>, script: &LibScript, amount: i64, prices: [i64; 4], t0: i64, p: Payer) -> Result<(OBuilt, Statement, crate::reserve::Draw)> {
    let s = &reserve.s;
    stated_by(&s.owner, &[0; 32], s.dispute_period, crate::thin::KIND_RESERVE_WITHDRAW, &s.owner)?;
    let (st, d) = s.draw(amount, prices, t0, reserve.value as i64)?;
    let said = trace_of(s, &d, st.kind)?.said();
    Ok((state_raw(lib, reserve, &s.fixed_hash(), &s.moving(), &st, &said, s.form(), script, p)?, st, d))
}

/// The trace a withdrawal or a call says at the prices `dr` gives, one a row (docs 17.8b).
fn trace_of(reserve: &crate::reserve::Reserve, dr: &crate::reserve::Draw, kind: i64) -> Result<crate::reserve::Traced> {
    // (A reserve whose tree has leaves says a row a leaf: its trace is made on its ledger, `Reserve::traced_with`, and
    // stated and answered by the builders that take a trace. Review T17, V4.)
    if reserve.root != crate::reserve::Reserve::root_opened() {
        return invalid("the reserve's tree has leaves: its withdrawal or call says its dated rows, by a trace made over its books");
    }
    reserve.traced(dr, kind == crate::reserve::KIND_CALL).ok_or_else(|| Error::Invalid("the reserve's rows at these prices are beyond what a script computes: nobody states or answers this".into()))
}

fn draw_open(obj: &OLive<Pointed>, reserve: &crate::reserve::Reserve, t: &crate::reserve::Traced) -> Result<()> {
    let c = &obj.s.st;
    if (c.kind != crate::thin::KIND_RESERVE_WITHDRAW && c.kind != crate::reserve::KIND_CALL) || c.arg != t.arg() || c.position != reserve.hash() {
        return invalid("the statement is not this withdrawal, or this call, on this reserve");
    }
    Ok(())
}

/// `KpfStmtState.state`: `stater_key` (anyone) states a call of the reserve at the prices `prices` of the time `t0`.
#[allow(clippy::too_many_arguments)]
pub fn reserve_call(lib: &[u8; 32], reserve: &OLive<crate::reserve::Reserve>, script: &LibScript, prices: [i64; 4], t0: i64, stater_key: [u8; 32], p: Payer) -> Result<(OBuilt, Statement, crate::reserve::Draw)> {
    let s = &reserve.s;
    stated_by(&s.owner, &[0; 32], s.dispute_period, crate::reserve::KIND_CALL, &stater_key)?;
    let (st, d) = s.call(prices, t0, reserve.value as i64, stater_key)?;
    let said = trace_of(s, &d, st.kind)?.said();
    Ok((state_raw(lib, reserve, &s.fixed_hash(), &s.moving(), &st, &said, s.form(), script, p)?, st, d))
}

/// As `reserve_call`, of a reserve whose tree of option rows is `ledger`: the call says the trace made over them
/// (`Reserve::traced_with`; review T17, V4), and its outputs are the trace's (`call_trace_outs`).
#[allow(clippy::too_many_arguments)]
pub fn reserve_call_with(lib: &[u8; 32], reserve: &OLive<crate::reserve::Reserve>, ledger: &crate::ledger::Ledger, script: &LibScript, prices: [i64; 4], t0: i64, stater_key: [u8; 32], p: Payer) -> Result<(OBuilt, Statement, crate::reserve::Traced)> {
    let s = &reserve.s;
    if ledger.root() != s.root {
        return invalid("the ledger given is not the reserve's tree");
    }
    stated_by(&s.owner, &[0; 32], s.dispute_period, crate::reserve::KIND_CALL, &stater_key)?;
    if !crate::thin::statable_time(t0) {
        return invalid(format!("a call is stated at a time of the members' grid, a multiple of {} DAA (`KpfStmtState`): {t0} is not", crate::thin::GRID));
    }
    let d = crate::reserve::Draw { amount: 0, prices: prices.into() };
    let t = s.traced_with(ledger, &d, true, t0).ok_or_else(|| Error::Invalid("the rows at these prices are beyond what is counted: nobody states this call".into()))?;
    let held = reserve.value as i64;
    let outs = s.call_trace_outs(&t, &stater_key, t0, held).ok_or_else(|| Error::Invalid("no call is due at these prices: the reserve's equity, each price moved the tolerance in its favour, is at its lower level or above; or the reserve is called; or a row that has a market has no price".into()))?;
    let st = Statement { position: s.hash(), dispute_period: s.dispute_period, max_delay: s.t.late_daa, kind: crate::reserve::KIND_CALL, t0, arg: t.arg(), outs, bond: s.call_bond(), stater_key, held };
    Ok((state_raw(lib, reserve, &s.fixed_hash(), &s.moving(), &st, &t.said(), s.form(), script, p)?, st, t))
}

/// The input that shows a reserve-backed position's time has come (`KpfBackedDeposit`, `KpfBackedHandOver`): one that landed at or after the
/// time before which nothing is done on the position at will. The first of the funder's coins (input 2), or the
/// position itself (input 0). `Err` where neither did: the funder's coin is older than the position's last change
/// and a max delay.
fn at_will_input(time: i64, object_daa: u64, funds: &[KeyUtxo]) -> Result<i64> {
    // (Any of the funder's coins, not the first alone: they are the inputs from the third on, in their order.)
    if let Some(i) = funds.iter().position(|c| c.daa as i64 >= time) {
        Ok(2 + i as i64)
    } else if object_daa as i64 >= time {
        Ok(0)
    } else {
        invalid("nothing is done on the position at will before the time it says: fund with a coin that landed at or after it")
    }
}

/// `KpfBackedHandOver.handOver`: a reserve-backed position's user hands its side to the key `to` (docs 15.1): both sign, the taker (the
/// funder here) pays the leaver `paid` in plain coins in the same transaction, and the position's output has stood
/// a max delay. Nothing else of the position changes, and its reserve is not shown.
pub fn position_hand_over(lib: &[u8; 32], position: &OLive<Position>, script: &LibScript, to: [u8; 32], paid: i64, p: Payer) -> Result<(OBuilt, Position)> {
    let a = &position.s;
    let next = a.passed(to, position.daa as i64)?;
    let f = at_will_input(a.cooldown, position.daa, p.funds)?;
    let mut d = ODraft::new(p.rate, FeeMode::Relay);
    let mut args = slot_head();
    args.extend([bv(a.fixed_hash().to_vec()), bv(a.moving()), bv(to.to_vec()), iv(f), Arg::Sig(a.a_key), Arg::Sig(to)]);
    let (id, lid) = enter_hash(&mut d, lib, position, &a.hash(), "position", script, "KpfBackedHandOver", "handOver", args, 0)?;
    d.out(position.value, hash_spk(lib, &next.hash()), Some((0, id)), "position", None);
    keep(&mut d, script, lid)?;
    d.fund(p.funds, &p.change_to);
    if paid > 0 {
        d.payout(paid, &a.a_key, "what the taker pays the leaver");
    }
    Ok((d.finish()?, next))
}

/// `KpfOfferPlace.place` (docs 15.13): a reserve-backed position's user offers it for `price`: the position again, its time a
/// max delay after, and the note of the offer (output 2). The funder's first coin, or the position's output, landed
/// at or after the position's time.
pub fn offer_place(lib: &[u8; 32], position: &OLive<Position>, script: &LibScript, price: i64, p: Payer) -> Result<(OBuilt, Position, crate::backed::Offer)> {
    offer_place_holding(lib, position, script, price, crate::reserve::NOTE_MIN, p)
}

/// As `offer_place`, the note holding `key coins` (a note's least, at the least). Whoever takes the position pays its
/// user the price and what the note held, and `cancel` gives it back: what the note holds is its user's throughout.
/// An output under an id weighs 4 x 10^12 over its value of a block's 500,000 (docs 15.21): a note of the least
/// is two fifths of a block.
pub fn offer_place_holding(lib: &[u8; 32], position: &OLive<Position>, script: &LibScript, price: i64, coins: i64, p: Payer) -> Result<(OBuilt, Position, crate::backed::Offer)> {
    if !(crate::reserve::NOTE_MIN..=crate::cross::MARGIN_MAX).contains(&coins) {
        return invalid("an offer's note holds a note's least at the least");
    }
    let a = &position.s;
    let (next, offer) = a.offered(price, position.daa as i64)?;
    let f = at_will_input(a.cooldown, position.daa, p.funds)?;
    let mut d = ODraft::new(p.rate, FeeMode::Relay);
    let mut args = slot_head();
    args.extend([bv(a.fixed_hash().to_vec()), bv(a.moving()), iv(price), iv(f), Arg::Sig(a.a_key)]);
    let (id, lid) = enter_hash(&mut d, lib, position, &a.hash(), "position", script, "KpfOfferPlace", "place", args, 0)?;
    d.out(position.value, hash_spk(lib, &next.hash()), Some((0, id)), "position", None);
    keep(&mut d, script, lid)?;
    d.out(coins as u64, hash_spk(lib, &offer.hash()), Some((0, id)), "offer", None);
    d.fund(p.funds, &p.change_to);
    Ok((d.finish()?, next, offer))
}

/// `KpfOfferTake.take`: whoever takes the position the offer `note` is of (the key `to`, which signs) pays its user
/// the price, and what the note held, in the last output. Input 0 the position, input 2 the note. The funder's
/// first coin (input 3), the position or the note landed at or after the position's time.
pub fn offer_take(lib: &[u8; 32], position: &OLive<Position>, note: &OLive<crate::backed::Offer>, script: &LibScript, to: [u8; 32], p: Payer) -> Result<(OBuilt, Position)> {
    let a = &position.s;
    let next = a.taken_by(&note.s, to, position.daa as i64)?;
    let f = at_will_beside(a, position.daa, p.funds)?;
    let mut d = ODraft::new(p.rate, FeeMode::Relay);
    let who: Vec<u8> = [0i64, 2, 2].iter().flat_map(|w| sm8(*w)).collect();
    let args = vec![bv(who), bv(sm8(0).to_vec()), iv(pinned::kit().object_len() as i64), bv(a.fixed_hash().to_vec()), bv(a.moving()), iv(note.s.price), bv(to.to_vec()), iv(f), Arg::Sig(to)];
    let (id, lid) = enter_hash(&mut d, lib, position, &a.hash(), "position", script, "KpfOfferTake", "take", args, 0)?;
    d.contract(note, OWhich::T(SLOT), pinned::kit().object(lib, &note.s.hash()), "go", vec![iv(1), iv(1)], "offer", 0);
    d.out(position.value, hash_spk(lib, &next.hash()), Some((0, id)), "position", None);
    keep(&mut d, script, lid)?;
    d.fund(p.funds, &p.change_to);
    d.last(note.s.price + note.value as i64, &a.a_key, "the price, to the position's user", &p.change_to);
    Ok((d.finish()?, next))
}

/// `KpfOfferCancel.cancel`: the key of an offer's note spends it (the offer is withdrawn, or its position changed). What
/// the note held is in the transaction's change: the key signs the whole of it, and no script says where it goes.
pub fn offer_cancel(lib: &[u8; 32], note: &OLive<crate::backed::Offer>, script: &LibScript, p: Payer) -> Result<OBuilt> {
    let o = &note.s;
    let mut d = ODraft::new(p.rate, FeeMode::Relay);
    let mut args = slot_head();
    args.extend([bv([&[0x20u8][..], &o.sid[..]].concat()), bv(o.position.to_vec()), bv(o.key.to_vec()), iv(o.price), Arg::Sig(o.key)]);
    let (_, lid) = enter_hash(&mut d, lib, note, &o.hash(), "offer", script, "KpfOfferCancel", "cancel", args, 0)?;
    d.fund(p.funds, &p.change_to);
    keep(&mut d, script, lid)?;
    d.finish()
}

/// `KpfBidPlace.place` (docs 15.14): a bid opened through an anchor of the registry, holding `key coins`.
pub fn bid_place(lib: &[u8; 32], anchor: &Anchor, script: &LibScript, bid: &crate::backed::Bid, coins: u64, p: Payer) -> Result<OBuilt> {
    if !bid.opens() || (coins as i64) < bid.value() {
        return invalid("a bid has a way (long or short), a price and units above nothing, and holds twice a note's least at the least");
    }
    let mut d = ODraft::new(p.rate, FeeMode::Relay);
    let mut args = slot_head();
    args.extend([bv([&[0x20u8][..], &bid.sid[..]].concat()), bv(bid.key.to_vec()), bv(bid.tpl.to_vec()), iv(bid.direction), iv(bid.price), iv(bid.left), iv(bid.cmax), iv(bid.floor), iv(bid.fmax), iv(bid.upto), iv(coins as i64)]);
    enters_hash(&mut d, lib, anchor, script, "KpfBidPlace", "place", args, &bid.hash(), coins, "bid")?;
    d.fund(p.funds, &p.change_to);
    d.finish()
}

/// `KpfBidMatch.match` (`own` false: nobody signs, anyone sends) and `KpfBidHitOffered.hit` (`own`: the position's user signs): a
/// position that stands offered matches a bid (docs 15.24). Input 0 the position, input 2 the bid, input 3 the offer's
/// note; output 0 the position in the bidder's hands, output 2 the bid again, less what it paid; the last output the
/// position's user's: what it asked (or, where it signed, what the bid pays) and what its note held. The payer's
/// first coin (input 4), the position or the bid landed at or after the position's time. What the transaction
/// leaves its payer is the match's fee.
pub fn bid_match(lib: &[u8; 32], position: &OLive<Position>, bid: &OLive<crate::backed::Bid>, note: &OLive<crate::backed::Offer>, script: &LibScript, own: bool, p: Payer) -> Result<(OBuilt, crate::backed::Met)> {
    let a = &position.s;
    if (position.value as i64) < a.a_margin {
        return invalid("the position's output holds less than the coins its state says: no bid pays for them");
    }
    let met = a.met(&bid.s, bid.value as i64, &note.s, position.daa as i64, own)?;
    Ok((bid_match_as(lib, position, bid, note, &met, script, p)?, met))
}

/// As `bid match`, with the outcome given (a test writes one the rule does not make).
pub fn bid_match_as(lib: &[u8; 32], position: &OLive<Position>, bid: &OLive<crate::backed::Bid>, note: &OLive<crate::backed::Offer>, met: &crate::backed::Met, script: &LibScript, p: Payer) -> Result<OBuilt> {
    let a = &position.s;
    // (Any of the payer's coins that landed at or after the position's time shows it, not the first alone: review
    // T24, K2. They are the inputs from the fifth on, in their order.)
    let f = if let Some(i) = p.funds.iter().position(|c| c.daa as i64 >= a.cooldown) {
        4 + i as i64
    } else if position.daa as i64 >= a.cooldown {
        0
    } else if bid.daa as i64 >= a.cooldown {
        2
    } else {
        return invalid("nothing is done on the position at will before the time it says: fund with a coin that landed at or after it");
    };
    let b = &bid.s;
    let [leg] = a.legs.as_slice() else { return invalid("a match is of a position of one leg") };
    let mut d = ODraft::new(p.rate, FeeMode::Relay);
    let who: Vec<u8> = [0i64, 2, 3].iter().flat_map(|w| sm8(*w)).collect();
    let mut args = vec![
        bv(who), bv(sm8(0).to_vec()), iv(pinned::kit().object_len() as i64), bv(a.terms()), bv(crate::thin::leg_bytes(leg)), bv(a.moving()), bv(b.key.to_vec()),
        iv(b.direction), iv(b.price), iv(b.left), iv(b.cmax), iv(b.floor), iv(b.fmax), iv(b.upto), iv(met.ask), iv(f),
    ];
    if met.own {
        args.push(Arg::Sig(a.a_key));
    }
    let (id, lid) = enter_hash(&mut d, lib, position, &a.hash(), "position", script, if met.own { "KpfBidHitOffered" } else { "KpfBidMatch" }, if met.own { "hit" } else { "match" }, args, 0)?;
    d.contract(bid, OWhich::T(SLOT), pinned::kit().object(lib, &b.hash()), "go", vec![iv(1), iv(1)], "bid", 0);
    d.contract(note, OWhich::T(SLOT), pinned::kit().object(lib, &note.s.hash()), "go", vec![iv(1), iv(2)], "note", 0);
    d.out(position.value, hash_spk(lib, &met.next.hash()), Some((0, id)), "position", None);
    keep(&mut d, script, lid)?;
    let less = u64::try_from(met.less()).ok().filter(|l| *l <= bid.value).ok_or_else(|| Error::Invalid("the bid holds less than the match takes of it".into()))?;
    d.out(bid.value - less, hash_spk(lib, &met.after.hash()), Some((0, id)), "bid", None);
    d.fund(p.funds, &p.change_to);
    d.last(met.paid() + note.value as i64, &a.a_key, "what the position's user is paid, and what its note held", &p.change_to);
    d.finish()
}

/// `KpfBidMatchPart.match` (docs 15.24): a position that stands offered has more units than a bid still takes: that
/// many go to the bidder, and nobody signs. Input 0 the position, input 2 the bid, input 3 the offer's note; output
/// 0 the part, the bidder's; output 2 the rest, its user's; output 3 the bid, with no unit left; output 4 the note
/// of the rest; the last output the user's: the part of what it asked.
pub fn bid_match_part(lib: &[u8; 32], position: &OLive<Position>, bid: &OLive<crate::backed::Bid>, note: &OLive<crate::backed::Offer>, script: &LibScript, p: Payer) -> Result<(OBuilt, crate::backed::MetPart)> {
    let a = &position.s;
    if (position.value as i64) < a.a_margin {
        return invalid("the position's output holds less than the coins its state says: no bid pays for them");
    }
    let met = a.met_part(&bid.s, bid.value as i64, &note.s, position.daa as i64)?;
    Ok((bid_match_part_as(lib, position, bid, note, &met, script, p)?, met))
}

/// As `bid_match_part`, with the outcome given (a test writes one the rule does not make).
pub fn bid_match_part_as(lib: &[u8; 32], position: &OLive<Position>, bid: &OLive<crate::backed::Bid>, note: &OLive<crate::backed::Offer>, met: &crate::backed::MetPart, script: &LibScript, p: Payer) -> Result<OBuilt> {
    let a = &position.s;
    let f = if let Some(i) = p.funds.iter().position(|c| c.daa as i64 >= a.cooldown) {
        4 + i as i64
    } else if position.daa as i64 >= a.cooldown {
        0
    } else if bid.daa as i64 >= a.cooldown {
        2
    } else {
        return invalid("nothing is done on the position at will before the time it says: fund with a coin that landed at or after it");
    };
    let b = &bid.s;
    let [leg] = a.legs.as_slice() else { return invalid("a match is of a position of one leg") };
    let mut d = ODraft::new(p.rate, FeeMode::Relay);
    let who: Vec<u8> = [0i64, 2, 3].iter().flat_map(|w| sm8(*w)).collect();
    let args = vec![
        bv(who), bv(sm8(0).to_vec()), iv(pinned::kit().object_len() as i64), bv(a.terms()), bv(crate::thin::leg_bytes(leg)), bv(a.moving()), bv(b.key.to_vec()),
        iv(b.direction), iv(b.price), iv(b.left), iv(b.cmax), iv(b.floor), iv(b.fmax), iv(b.upto), iv(note.s.price), iv(f),
    ];
    let (id, lid) = enter_hash(&mut d, lib, position, &a.hash(), "position", script, "KpfBidMatchPart", "match", args, 0)?;
    d.contract(bid, OWhich::T(SLOT), pinned::kit().object(lib, &b.hash()), "go", vec![iv(1), iv(1)], "bid", 0);
    d.contract(note, OWhich::T(SLOT), pinned::kit().object(lib, &note.s.hash()), "go", vec![iv(1), iv(2)], "note", 0);
    let c1 = u64::try_from(met.part.a_margin).ok().filter(|c| *c <= position.value).ok_or_else(|| Error::Invalid("the part holds more than the position".into()))?;
    d.out(c1, hash_spk(lib, &met.part.hash()), Some((0, id)), "the part", None);
    keep(&mut d, script, lid)?;
    d.out(position.value - c1, hash_spk(lib, &met.rest.hash()), Some((0, id)), "the rest", None);
    let less = u64::try_from(met.ask + met.fee).ok().filter(|l| *l <= bid.value).ok_or_else(|| Error::Invalid("the bid holds less than the match takes of it".into()))?;
    d.out(bid.value - less, hash_spk(lib, &met.after.hash()), Some((0, id)), "bid", None);
    d.out(note.value, hash_spk(lib, &met.note.hash()), Some((0, id)), "note", None);
    d.fund(p.funds, &p.change_to);
    d.last(met.ask, &a.a_key, "what the position's user is paid for the part", &p.change_to);
    d.finish()
}

/// `KpfBidHit.hit`: the user of a position of one futures leg hands it to the bid's key and is paid what it is
/// worth at the bid's price, in the last output. Input 0 the position, input 2 the bid; output 0 the position in the
/// bidder's hands, output 2 the bid again. The funder's first coin (input 3) or the position landed at or after the
/// position's time. Returns also the position and the bid after, and what is paid.
pub fn bid_hit(lib: &[u8; 32], position: &OLive<Position>, bid: &OLive<crate::backed::Bid>, script: &LibScript, p: Payer) -> Result<(OBuilt, Position, crate::backed::Bid, i64)> {
    let a = &position.s;
    if (position.value as i64) < a.a_margin {
        return invalid("the position's output holds less than the coins its state says: no bid pays for them");
    }
    let (next, after, pay) = a.filled(&bid.s, bid.value as i64, position.daa as i64)?;
    let f = at_will_beside(a, position.daa, p.funds)?;
    let b = &bid.s;
    let mut d = ODraft::new(p.rate, FeeMode::Relay);
    let who: Vec<u8> = [0i64, 2, 2].iter().flat_map(|w| sm8(*w)).collect();
    let args = vec![
        bv(who), bv(sm8(0).to_vec()), iv(pinned::kit().object_len() as i64), bv(a.terms()), bv(crate::thin::leg_bytes(&a.legs[0])), bv(a.moving()), bv(b.key.to_vec()),
        iv(b.direction), iv(b.price), iv(b.left), iv(b.cmax), iv(b.floor), iv(b.fmax), iv(b.upto), iv(f), Arg::Sig(a.a_key),
    ];
    let (id, lid) = enter_hash(&mut d, lib, position, &a.hash(), "position", script, "KpfBidHit", "hit", args, 0)?;
    d.contract(bid, OWhich::T(SLOT), pinned::kit().object(lib, &b.hash()), "go", vec![iv(1), iv(1)], "bid", 0);
    d.out(position.value, hash_spk(lib, &next.hash()), Some((0, id)), "position", None);
    keep(&mut d, script, lid)?;
    d.out(bid.value - pay as u64, hash_spk(lib, &after.hash()), Some((0, id)), "bid", None);
    d.fund(p.funds, &p.change_to);
    d.last(pay, &a.a_key, "what the bid pays the position's user", &p.change_to);
    Ok((d.finish()?, next, after, pay))
}

/// `KpfBidCancel.cancel`: the bidder spends its bid. What it held is in the transaction's change: the key signs the whole
/// of it.
pub fn bid_cancel(lib: &[u8; 32], bid: &OLive<crate::backed::Bid>, script: &LibScript, p: Payer) -> Result<OBuilt> {
    let b = &bid.s;
    let mut d = ODraft::new(p.rate, FeeMode::Relay);
    let mut args = slot_head();
    args.extend([bv([&[0x20u8][..], &b.sid[..]].concat()), bv(b.key.to_vec()), bv(b.tpl.to_vec()), iv(b.direction), iv(b.price), iv(b.left), iv(b.cmax), iv(b.floor), iv(b.fmax), iv(b.upto), Arg::Sig(b.key)]);
    let (_, lid) = enter_hash(&mut d, lib, bid, &b.hash(), "bid", script, "KpfBidCancel", "cancel", args, 0)?;
    d.fund(p.funds, &p.change_to);
    keep(&mut d, script, lid)?;
    d.finish()
}

/// The input that shows the position's time has come where a note or a bid stands at input 2: the funder's first
/// coin (input 3), or the position itself.
fn at_will_beside(a: &Position, position_daa: u64, funds: &[KeyUtxo]) -> Result<i64> {
    // (Any of the funder's coins, not the first alone: they are the inputs from the fourth on, in their order.)
    if let Some(i) = funds.iter().position(|c| c.daa as i64 >= a.cooldown) {
        Ok(3 + i as i64)
    } else if position_daa as i64 >= a.cooldown {
        Ok(0)
    } else {
        invalid("nothing is done on the position at will before the time it says: fund with a coin that landed at or after it")
    }
}

/// `KpfOfferTakePart.take` (docs 15.14): `units` of an offered position of one futures leg taken by `to`, which signs and
/// pays the price's part in the last output. Output 0 the part, output 2 the rest (its user's), output 3 the note
/// of the rest. Returns also the part, the rest, the note and what is paid.
#[allow(clippy::type_complexity)]
pub fn offer_take_part(lib: &[u8; 32], position: &OLive<Position>, note: &OLive<crate::backed::Offer>, script: &LibScript, units: i64, to: [u8; 32], p: Payer) -> Result<(OBuilt, Position, Position, crate::backed::Offer, i64)> {
    let a = &position.s;
    let (part, rest, next, paid) = a.taken_part(&note.s, units, to, position.daa as i64)?;
    let f = at_will_beside(a, position.daa, p.funds)?;
    let mut d = ODraft::new(p.rate, FeeMode::Relay);
    let who: Vec<u8> = [0i64, 2, 2].iter().flat_map(|w| sm8(*w)).collect();
    let args = vec![
        bv(who), bv(sm8(0).to_vec()), iv(pinned::kit().object_len() as i64), bv(a.terms()), bv(crate::thin::leg_bytes(&a.legs[0])), bv(a.moving()), iv(note.s.price), iv(units), bv(to.to_vec()), iv(f), Arg::Sig(to),
    ];
    let (id, lid) = enter_hash(&mut d, lib, position, &a.hash(), "position", script, "KpfOfferTakePart", "take", args, 0)?;
    d.contract(note, OWhich::T(SLOT), pinned::kit().object(lib, &note.s.hash()), "go", vec![iv(1), iv(1)], "offer", 0);
    d.out(part.a_margin as u64, hash_spk(lib, &part.hash()), Some((0, id)), "the part", None);
    keep(&mut d, script, lid)?;
    d.out(position.value - part.a_margin as u64, hash_spk(lib, &rest.hash()), Some((0, id)), "the rest", None);
    d.out(note.value, hash_spk(lib, &next.hash()), Some((0, id)), "offer of the rest", None);
    d.fund(p.funds, &p.change_to);
    d.last(paid, &a.a_key, "the part's price, to the position's user", &p.change_to);
    Ok((d.finish()?, part, rest, next, paid))
}

/// `KpfBidHitPart.hit`: `units` of a position of one futures leg handed to a bid by its user's signature. Output 0 the
/// part (the bidder's), output 2 the rest (its user's), output 3 the bid again. Returns also the part, the rest,
/// the bid after and what the user is paid.
#[allow(clippy::type_complexity)]
pub fn bid_hit_part(lib: &[u8; 32], position: &OLive<Position>, bid: &OLive<crate::backed::Bid>, script: &LibScript, units: i64, p: Payer) -> Result<(OBuilt, Position, Position, crate::backed::Bid, i64)> {
    let a = &position.s;
    if (position.value as i64) < a.a_margin {
        return invalid("the position's output holds less than the coins its state says: no bid pays for them");
    }
    let (part, rest, after, pay) = a.filled_part(&bid.s, bid.value as i64, units, position.daa as i64)?;
    let f = at_will_beside(a, position.daa, p.funds)?;
    let b = &bid.s;
    let mut d = ODraft::new(p.rate, FeeMode::Relay);
    let who: Vec<u8> = [0i64, 2, 2].iter().flat_map(|w| sm8(*w)).collect();
    let args = vec![
        bv(who), bv(sm8(0).to_vec()), iv(pinned::kit().object_len() as i64), bv(a.terms()), bv(crate::thin::leg_bytes(&a.legs[0])), bv(a.moving()), bv(b.key.to_vec()),
        iv(b.direction), iv(b.price), iv(b.left), iv(b.cmax), iv(b.floor), iv(b.fmax), iv(b.upto), iv(units), iv(f), Arg::Sig(a.a_key),
    ];
    let (id, lid) = enter_hash(&mut d, lib, position, &a.hash(), "position", script, "KpfBidHitPart", "hit", args, 0)?;
    d.contract(bid, OWhich::T(SLOT), pinned::kit().object(lib, &b.hash()), "go", vec![iv(1), iv(1)], "bid", 0);
    d.out(part.a_margin as u64, hash_spk(lib, &part.hash()), Some((0, id)), "the part", None);
    keep(&mut d, script, lid)?;
    d.out(position.value - part.a_margin as u64, hash_spk(lib, &rest.hash()), Some((0, id)), "the rest", None);
    d.out(bid.value - pay as u64, hash_spk(lib, &after.hash()), Some((0, id)), "bid", None);
    d.fund(p.funds, &p.change_to);
    d.last(pay, &a.a_key, "what the bid pays the position's user", &p.change_to);
    Ok((d.finish()?, part, rest, after, pay))
}

/// `KpfBackedNet.net` (docs 15.15): the user of a reserve-backed position makes its futures legs `i` < `k`, of one market
/// and direction, one. The funder's first coin, or the position's output, landed at or after the position's time.
pub fn position_net(lib: &[u8; 32], position: &OLive<Position>, script: &LibScript, i: usize, k: usize, p: Payer) -> Result<(OBuilt, Position)> {
    let next = position.s.merged(i, k, position.daa as i64)?;
    Ok((position_net_as(lib, position, script, i, k, &next, p)?, next))
}

/// As `position_net`, with the position after given (a test writes one the rule does not make): the entry of its
/// leg `i` is what the script is told, and its fee a unit a day.
pub fn position_net_as(lib: &[u8; 32], position: &OLive<Position>, script: &LibScript, i: usize, k: usize, next: &Position, p: Payer) -> Result<OBuilt> {
    let a = &position.s;
    let Some((told, unit)) = next.legs.get(i).map(|l| (l.entry, crate::backed::fee_unit(l))) else { return invalid("the position after has no such leg") };
    let f = at_will_input(a.cooldown, position.daa, p.funds)?;
    let mut d = ODraft::new(p.rate, FeeMode::Relay);
    let mut args = slot_head();
    args.extend([bv(a.terms()), bv(a.legs.iter().flat_map(crate::thin::leg_bytes).collect()), bv(a.moving()), iv(i as i64), iv(k as i64), iv(told), iv(unit), iv(f), Arg::Sig(a.a_key)]);
    let (id, lid) = enter_hash(&mut d, lib, position, &a.hash(), "position", script, "KpfBackedNet", "net", args, 0)?;
    d.out(position.value, hash_spk(lib, &next.hash()), Some((0, id)), "position", None);
    keep(&mut d, script, lid)?;
    d.fund(p.funds, &p.change_to);
    d.finish()
}

/// `KpfBackedMerge.merge`: two reserve-backed positions of one user under one reserve become one (docs 15.2), by the user's
/// signature. The reserve is shown and written again as it is (it is not called), and every object has stood a
/// max delay.
pub fn position_merge(lib: &[u8; 32], first: &OLive<Position>, second: &OLive<Position>, reserve: &OLive<crate::reserve::Reserve>, script: &LibScript, p: Payer) -> Result<(OBuilt, Position)> {
    let (a, b, s) = (&first.s, &second.s, &reserve.s);
    let next = a.joined(b, s)?;
    let late = a.t.late_daa.max(0);
    let legs = |x: &Position| -> Vec<u8> { x.legs.iter().flat_map(crate::thin::leg_bytes).collect() };
    let mut d = ODraft::new(p.rate, FeeMode::Relay);
    let who: Vec<u8> = [0i64, 2, 3].iter().flat_map(|w| sm8(*w)).collect();
    let args = vec![
        bv(who), bv(sm8(late).to_vec()), iv(pinned::kit().object_len() as i64), bv(a.terms()), bv(legs(a)), bv(a.moving()), bv(legs(b)), bv(b.moving()), bv(s.fixed_hash().to_vec()), bv(s.moving()), Arg::Sig(a.a_key),
    ];
    let (id, lid) = enter_hash(&mut d, lib, first, &a.hash(), "position", script, "KpfBackedMerge", "merge", args, late as u64)?;
    d.contract(second, OWhich::T(SLOT), pinned::kit().object(lib, &b.hash()), "go", vec![iv(1), iv(1)], "second position", late as u64);
    d.contract(reserve, OWhich::T(SLOT), pinned::kit().object(lib, &s.hash()), "go", vec![iv(1), iv(2)], "reserve", late as u64);
    d.out(first.value + second.value, hash_spk(lib, &next.hash()), Some((0, id)), "position", None);
    keep(&mut d, script, lid)?;
    d.out(reserve.value, hash_spk(lib, &s.hash()), Some((0, id)), "reserve", None);
    d.fund(p.funds, &p.change_to);
    Ok((d.finish()?, next))
}

/// Whether a statement is of a call's time or after, as `KpfResCallClose` and `KpfResCallVoidOpenLeg` read it: its own time is at
/// or after the call's; or it stands as it was stated (not disputed, and not standing again) and landed at or
/// after it. (A statement that stands again, or is disputed, is an object no older than the answer or the
/// dispute: it is held to its own time. Review 54, F90.)
pub fn after_call(st: &Statement, disputed: bool, landed: u64, call_time: i64) -> bool {
    st.t0 >= call_time || (!disputed && st.max_delay < crate::thin::LATE_AGAIN && landed as i64 >= call_time)
}

/// The max delay a statement's object binds, standing or with a point disputed (`Pointed::bound`).
fn delay_of(st: &Statement, pointed: Option<([u8; 32], i64)>) -> i64 {
    pointed.map_or(st.max_delay, |(disputer, point)| Pointed { st: *st, disputer, point }.bound().max_delay)
}

/// What a statement on an object is shown as, standing or disputed: (the form, the hash of the object's state, the
/// bonds it holds, the disputer's key, the point).
fn stood_of(st: &Statement, pointed: Option<([u8; 32], i64)>) -> (i64, [u8; 32], i64, [u8; 32], i64) {
    match pointed {
        None => (1, st.hash(), st.bond, [0; 32], 0),
        Some((disputer, point)) => (2, Pointed { st: *st, disputer, point }.hash(), 2 * st.bond, disputer, point),
    }
}

/// `KpfResCallClose.close`: anyone closes the reserve-backed position `position` under the call of its reserve: every leg leaves at
/// the call's price. `obj` is the position's object, or (`stood`) a statement of the position's own kinds on it,
/// disputed or not, that landed at or after the call's time: it is ended, and its bonds go back. The funder adds
/// the note's least (and has it back where the note is applied), and has what the transaction leaves: the fee.
#[allow(clippy::too_many_arguments)]
pub fn call_close<T>(lib: &[u8; 32], obj: &OLive<T>, position: &Position, stood: Option<(&Statement, Option<([u8; 32], i64)>)>, call: &OLive<crate::reserve::Called>, script: &LibScript, p: Payer) -> Result<(OBuilt, crate::backed::CallClose)> {
    let bonds = stood.map(|(st, pointed)| stood_of(st, pointed).2).unwrap_or(0);
    if let Some((st, _)) = stood {
        if st.position != position.hash() || !crate::backed::c_kind(st.kind) || !after_call(st, stood.is_some_and(|(_, q)| q.is_some()), obj.daa, call.s.time) {
            return invalid("the statement is not one of this position's own kinds of the call's time or after: it stands, and is answered and applied as any");
        }
    }
    let v = (obj.value as i64).checked_sub(bonds).filter(|v| *v >= 0).ok_or_else(|| Error::Invalid("the object holds less than its bonds".into()))?;
    let over = stood.map(|(st, pointed)| (st.bond, st.stater_key, pointed.is_some()));
    let step = position.call_close_at(&call.s, v, over, obj.daa as i64).ok_or_else(|| Error::Invalid("no call close of this position under this call: another reserve's, no leg, or a leg of no row of the call".into()))?;
    if script.s == "KpfResCallCloseOneLeg" && position.legs.len() != 1 {
        return invalid("KpfResCallCloseOneLeg closes a position of one leg: this one is liquidated by KpfResCallClose");
    }
    Ok((call_close_as(lib, obj, position, stood, call, &step, script, p)?, step))
}

/// As `call_close`, with the outcome given (a test writes one the rule does not make).
#[allow(clippy::too_many_arguments)]
pub fn call_close_as<T>(lib: &[u8; 32], obj: &OLive<T>, position: &Position, stood: Option<(&Statement, Option<([u8; 32], i64)>)>, call: &OLive<crate::reserve::Called>, step: &crate::backed::CallClose, script: &LibScript, p: Payer) -> Result<OBuilt> {
    let (form, h, _, dkey, point) = match stood {
        None => (0, position.hash(), 0, [0; 32], 0),
        Some((st, pointed)) => stood_of(st, pointed),
    };
    let mut d = ODraft::new(p.rate, FeeMode::Relay);
    let who: Vec<u8> = [0i64, 2, 2].iter().flat_map(|w| sm8(*w)).collect();
    let mut args = vec![
        bv(who), bv(sm8(0).to_vec()), iv(pinned::kit().object_len() as i64), bv(position.terms()), bv(position.legs.iter().flat_map(crate::thin::leg_bytes).collect()),
        bv(step.at.iter().flat_map(|r| sm8(*r as i64)).collect()), bv(position.moving()), iv(call.s.time), bv(call.s.body()), iv(form),
    ];
    match stood {
        Some((st, pointed)) => args.extend([iv(st.kind), iv(st.t0), bv(st.arg.to_vec()), bv(st.outs.hash().to_vec()), iv(st.bond), bv(st.stater_key.to_vec()), iv(st.dispute_period), iv(delay_of(st, pointed)), iv(st.held)]),
        None => args.extend([iv(0), iv(0), bv(vec![0; 32]), bv(vec![0; 32]), iv(0), bv(vec![0; 32]), iv(0), iv(0), iv(0)]),
    }
    args.extend([bv(dkey.to_vec()), iv(point)]);
    // (A position of one leg is liquidated by the script of one leg where that is the copy given: a sixth of the
    // other's lines. The other closes it as well.)
    let name = if script.s == "KpfResCallCloseOneLeg" { "KpfResCallCloseOneLeg" } else { "KpfResCallClose" };
    let (id, lid) = enter_hash(&mut d, lib, obj, &h, "position", script, name, "close", args, 0)?;
    d.contract(call, OWhich::T(SLOT), pinned::kit().object(lib, &call.s.hash()), "go", vec![iv(1), iv(1)], "call", 0);
    d.out(call.value, hash_spk(lib, &call.s.hash()), Some((0, id)), "call", None);
    keep(&mut d, script, lid)?;
    d.out((crate::reserve::NOTE_MIN + step.pay) as u64, hash_spk(lib, &step.note_hash()), Some((0, id)), "note", None);
    // (A position that holds token legs goes on with them: it holds its coins, and a KAS at the least, which
    // whoever closes it puts in where the coins are less.)
    if let Some(next) = &step.after {
        d.out(next.a_margin.max(crate::reserve::OWING_KEEP) as u64, hash_spk(lib, &next.hash()), Some((0, id)), "position", None);
    }
    d.fund(p.funds, &p.change_to);
    // The payments, the last the user's: the disputer's bond, the stater's, the user. (No output of the fee: what
    // the transaction leaves is its funder's.)
    let mut pays: Vec<(i64, [u8; 32], &str)> = vec![];
    if step.disputer_bond > 0 {
        pays.push((step.disputer_bond, dkey, "the disputer's bond"));
    }
    if let Some((st, _)) = stood.filter(|_| step.claimer_bond > 0) {
        pays.push((step.claimer_bond, st.stater_key, "the stater's bond"));
    }
    if step.user > 0 {
        pays.push((step.user, position.a_key, "the user"));
    }
    for (i, (v, k, what)) in pays.iter().enumerate() {
        if i == 0 {
            d.last(*v, k, what, &p.change_to);
        } else {
            d.payout(*v, k, what);
        }
    }
    d.finish()
}

/// `KpfResCallPay.pay` (docs 17.8c): anyone pays a claim its part of all its called reserve ever held for its
/// claims, once no row of the reserve has a unit and the time of the claims has come (an input that landed then
/// shows it: the funder's first coin, the claim or the reserve). The claim is written again while it is not whole.
/// Returns also the reserve after, what is paid, and the claim as it goes on.
#[allow(clippy::type_complexity)]
pub fn call_pay_claim(lib: &[u8; 32], reserve: &OLive<crate::reserve::Reserve>, note: &OLive<crate::reserve::Claim>, script: &LibScript, p: Payer) -> Result<(OBuilt, crate::reserve::Reserve, i64, Option<crate::reserve::Claim>)> {
    let landed = p.funds.first().map_or(0, |c| c.daa).max(note.daa).max(reserve.daa) as i64;
    let (next, paid, left) = reserve.s.claim_paid_at(&note.s, landed)?;
    Ok((call_pay_claim_as(lib, reserve, note, next, paid, left, script, p)?, next, paid, left))
}

/// As `call_pay_claim`, of a claim none of which was paid (an IOU).
pub fn call_pay_iou(lib: &[u8; 32], reserve: &OLive<crate::reserve::Reserve>, note: &OLive<crate::reserve::Rest>, script: &LibScript, p: Payer) -> Result<(OBuilt, crate::reserve::Reserve, i64)> {
    let c = OLive { s: note.s.claim(), value: note.value, id: note.id, op: note.op, daa: note.daa };
    call_pay_claim(lib, reserve, &c, script, p).map(|(b, next, paid, _)| (b, next, paid))
}

/// As `call_pay_iou`, with the outcome given (the claim spent whole).
pub fn call_pay_iou_as(lib: &[u8; 32], reserve: &OLive<crate::reserve::Reserve>, note: &OLive<crate::reserve::Rest>, next: crate::reserve::Reserve, paid: i64, script: &LibScript, p: Payer) -> Result<OBuilt> {
    let c = OLive { s: note.s.claim(), value: note.value, id: note.id, op: note.op, daa: note.daa };
    call_pay_claim_as(lib, reserve, &c, next, paid, None, script, p)
}

/// As `call_pay_claim`, with the outcome given: the reserve after, what is paid, and the claim as it goes on.
#[allow(clippy::too_many_arguments)]
pub fn call_pay_claim_as(lib: &[u8; 32], reserve: &OLive<crate::reserve::Reserve>, note: &OLive<crate::reserve::Claim>, next: crate::reserve::Reserve, paid: i64, left: Option<crate::reserve::Claim>, script: &LibScript, p: Payer) -> Result<OBuilt> {
    let (s, n) = (&reserve.s, &note.s);
    let mut d = ODraft::new(p.rate, FeeMode::Relay);
    let who: Vec<u8> = [0i64, 2, 2].iter().flat_map(|w| sm8(*w)).collect();
    // (The input that shows the time: the latest of the funder's first coin (input 3), the claim (2), the reserve.)
    let coin = p.funds.first().map_or(0, |c| c.daa);
    let f = if coin >= note.daa && coin >= reserve.daa && !p.funds.is_empty() {
        3
    } else if note.daa >= reserve.daa {
        2
    } else {
        0
    };
    let args = vec![
        bv(who), bv(sm8(0).to_vec()), iv(pinned::kit().object_len() as i64), bv(s.terms()), bv(s.rows_bytes()), bv(s.books_head()), bv(s.moving()), bv(n.key.to_vec()),
        iv(n.amount1), iv(n.paid1), iv(n.amount2), iv(n.paid2), iv(f),
    ];
    let (id, lid) = enter_hash(&mut d, lib, reserve, &s.hash(), "reserve", script, "KpfResCallPay", "pay", args, 0)?;
    d.contract(note, OWhich::T(SLOT), pinned::kit().object(lib, &n.hash()), "go", vec![iv(1), iv(1)], "claim", 0);
    let value = (reserve.value as i64).checked_sub(paid).filter(|v| *v >= 0).ok_or_else(|| Error::Invalid("the reserve's output holds less than is paid".into()))?;
    d.out(value as u64, hash_spk(lib, &next.hash()), Some((0, id)), "reserve", None);
    keep(&mut d, script, lid)?;
    if let Some(left) = left {
        d.out(note.value, hash_spk(lib, &left.hash()), Some((0, id)), "the claim again", None);
    }
    d.fund(p.funds, &p.change_to);
    // (The payment that makes a claim whole pays its key what the claim's note held as well: review T6, K1.)
    let due = if left.is_none() { paid.saturating_add(note.value as i64) } else { paid };
    d.last(due, &n.key, "the claim's part", &p.change_to);
    d.finish()
}

/// `KpfResCallPay.end`: anyone ends the call of a reserve no row of which has a unit and which owes nothing by claims:
/// the reserve not called, and the call spent (what it held returns to the reserve's output).
pub fn end_call(lib: &[u8; 32], reserve: &OLive<crate::reserve::Reserve>, call: &OLive<crate::reserve::Called>, script: &LibScript, p: Payer) -> Result<(OBuilt, crate::reserve::Reserve)> {
    let next = reserve.s.call_off(&call.s)?;
    Ok((end_call_as(lib, reserve, call, next, script, p)?, next))
}

/// As `end_call`, with the reserve that goes on given.
pub fn end_call_as(lib: &[u8; 32], reserve: &OLive<crate::reserve::Reserve>, call: &OLive<crate::reserve::Called>, next: crate::reserve::Reserve, script: &LibScript, p: Payer) -> Result<OBuilt> {
    let s = &reserve.s;
    let mut d = ODraft::new(p.rate, FeeMode::Relay);
    let who: Vec<u8> = [0i64, 2, 2].iter().flat_map(|w| sm8(*w)).collect();
    let args = vec![bv(who), bv(sm8(0).to_vec()), iv(pinned::kit().object_len() as i64), bv(s.terms()), bv(s.rows_bytes()), bv(s.books_head()), bv(s.moving()), iv(call.s.time), bv(crate::committee::blake2b(&call.s.body()).to_vec())];
    let (id, lid) = enter_hash(&mut d, lib, reserve, &s.hash(), "reserve", script, "KpfResCallPay", "end", args, 0)?;
    d.contract(call, OWhich::T(SLOT), pinned::kit().object(lib, &call.s.hash()), "go", vec![iv(1), iv(1)], "call", 0);
    d.out(reserve.value + call.value, hash_spk(lib, &next.hash()), Some((0, id)), "reserve", None);
    keep(&mut d, script, lid)?;
    d.fund(p.funds, &p.change_to);
    d.finish()
}

/// `KpfResCallVoidOpenLeg.void`: anyone ends a leg opening (kind 10, on the position marked), standing or disputed, that landed
/// at or after the time of the call of its reserve: the marked position again, the bonds back.
#[allow(clippy::too_many_arguments)]
pub fn call_void_open_leg<T>(lib: &[u8; 32], obj: &OLive<T>, st: &Statement, pointed: Option<([u8; 32], i64)>, marked: &crate::backed::Marked, call: &OLive<crate::reserve::Called>, script: &LibScript, p: Payer) -> Result<OBuilt> {
    if st.kind != crate::backed::KIND_C_ENTER || st.position != marked.hash() || marked.0.reserve != Some(call.s.sid) || !after_call(st, pointed.is_some(), obj.daa, call.s.time) {
        return invalid("the statement is no leg opening on this marked position, under this call's reserve, of the call's time or after");
    }
    let (form, h, bonds, dkey, point) = stood_of(st, pointed);
    let mut d = ODraft::new(p.rate, FeeMode::Relay);
    let who: Vec<u8> = [0i64, 2, 2].iter().flat_map(|w| sm8(*w)).collect();
    let args = vec![
        bv(who), bv(sm8(0).to_vec()), iv(pinned::kit().object_len() as i64), bv(marked.0.fixed_hash().to_vec()), bv(marked.moving()), iv(st.t0), bv(st.arg.to_vec()), bv(st.outs.hash().to_vec()),
        iv(st.bond), bv(st.stater_key.to_vec()), iv(st.dispute_period), iv(delay_of(st, pointed)), iv(st.held), iv(form), bv(dkey.to_vec()), iv(point), iv(call.s.time), bv(crate::committee::blake2b(&call.s.body()).to_vec()),
    ];
    let (id, lid) = enter_hash(&mut d, lib, obj, &h, "stated leg opening", script, "KpfResCallVoidOpenLeg", "void", args, 0)?;
    d.contract(call, OWhich::T(SLOT), pinned::kit().object(lib, &call.s.hash()), "go", vec![iv(1), iv(1)], "call", 0);
    d.out(obj.value - bonds as u64, hash_spk(lib, &st.position), Some((0, id)), "marked position", None);
    keep(&mut d, script, lid)?;
    d.out(call.value, hash_spk(lib, &call.s.hash()), Some((0, id)), "call", None);
    d.fund(p.funds, &p.change_to);
    // (A bond of less than a note's least is not asked: it is the funder's.)
    if st.bond >= crate::backed::PAY_MIN {
        match pointed {
            Some((disputer, _)) => {
                d.last(st.bond, &disputer, "the disputer's bond", &p.change_to);
                d.payout(st.bond, &st.stater_key, "the stater's bond");
            }
            None => {
                d.last(st.bond, &st.stater_key, "the stater's bond", &p.change_to);
            }
        }
    }
    d.finish()
}

/// `KpfResAnswerCall.answer`: the point 0 of a call is answered: whether the reserve's equity, by the last row's sums of
/// the trace, is below its lower level, and the outputs are the reserve called, the call and the fee. No row is shown.
#[allow(clippy::too_many_arguments)]
pub fn answer_call(lib: &[u8; 32], obj: &OLive<Pointed>, reserve: &crate::reserve::Reserve, dr: &crate::reserve::Draw, script: &LibScript, rkey: [u8; 32], p: Payer, force: Option<bool>) -> Result<(OBuilt, bool)> {
    answer_call_t(lib, obj, reserve, &trace_of(reserve, dr, crate::reserve::KIND_CALL)?, script, rkey, p, force)
}

/// As `answer_call`, of the trace as it was said (for whoever answers a statement that is not the rule's).
#[allow(clippy::too_many_arguments)]
pub fn answer_call_t(lib: &[u8; 32], obj: &OLive<Pointed>, reserve: &crate::reserve::Reserve, t: &crate::reserve::Traced, script: &LibScript, rkey: [u8; 32], p: Payer, force: Option<bool>) -> Result<(OBuilt, bool)> {
    draw_open(obj, reserve, t)?;
    let q = &obj.s;
    let c = &q.st;
    if c.kind != crate::reserve::KIND_CALL {
        return invalid("the statement is a withdrawal: its end is answered by `reserve_answer_withdraw`");
    }
    if force.is_none() && reserve.call_trace_end_judged(t, c.t0, c.held).is_none() {
        return invalid("the trace's sums are beyond what a script computes: nobody answers this point, and the dispute lapses");
    }
    let right = force.unwrap_or_else(|| reserve.call_trace_end_right(t, &c.stater_key, &c.outs, c.held, c.t0));
    if force.is_none() && q.point != 0 && right {
        return invalid("a point other than the one disputed is answered only where it is wrong");
    }
    let mut d = ODraft::new(p.rate, FeeMode::Relay);
    let mut args = end_args(reserve);
    args.extend(point_args_said(q, t.said(), 0, rkey, right));
    let (id, lid) = enter_hash(&mut d, lib, obj, &q.hash(), "disputed point", script, "KpfResAnswerCall", "answer", args, 0)?;
    point_ends(&mut d, lib, obj, script, id, lid, right, rkey, None, p)?;
    Ok((d.finish()?, right))
}

fn reserve_args(reserve: &crate::reserve::Reserve, who: Vec<u8>) -> Vec<Arg> {
    vec![bv(who), bv(sm8(0).to_vec()), iv(pinned::kit().object_len() as i64), bv(reserve.terms()), bv(reserve.rows_bytes()), bv(reserve.books_head()), bv(reserve.moving())]
}

/// What an end is shown of the reserve: its terms, the ledger's hash and its moving part. No row (docs 17.8b).
fn end_args(reserve: &crate::reserve::Reserve) -> Vec<Arg> {
    vec![bv(vec![0; 24]), bv(sm8(0).to_vec()), iv(pinned::kit().object_len() as i64), bv(reserve.terms()), bv(reserve.books_hash().to_vec()), bv(reserve.moving())]
}

/// `KpfResAnswerWithdraw.answer`: the point 0 of a withdrawal is answered: whether the reserve holds its requirement, by the last
/// row's sums of the trace, once the amount is withdrawn, and the outputs are that. No row is shown.
#[allow(clippy::too_many_arguments)]
pub fn reserve_answer_withdraw(lib: &[u8; 32], obj: &OLive<Pointed>, reserve: &crate::reserve::Reserve, dr: &crate::reserve::Draw, script: &LibScript, rkey: [u8; 32], p: Payer, force: Option<bool>) -> Result<(OBuilt, bool)> {
    reserve_answer_withdraw_t(lib, obj, reserve, &trace_of(reserve, dr, crate::thin::KIND_RESERVE_WITHDRAW)?, script, rkey, p, force)
}

/// As `reserve_answer_withdraw`, of the trace as it was said.
#[allow(clippy::too_many_arguments)]
pub fn reserve_answer_withdraw_t(lib: &[u8; 32], obj: &OLive<Pointed>, reserve: &crate::reserve::Reserve, t: &crate::reserve::Traced, script: &LibScript, rkey: [u8; 32], p: Payer, force: Option<bool>) -> Result<(OBuilt, bool)> {
    draw_open(obj, reserve, t)?;
    let q = &obj.s;
    let c = &q.st;
    if c.kind != crate::thin::KIND_RESERVE_WITHDRAW {
        return invalid("the statement is a call: its end is answered by `answer_call`");
    }
    if force.is_none() && reserve.draw_trace_end_judged(t, &c.stater_key, c.t0).is_none() {
        return invalid("the trace's sums are beyond what a script computes: nobody answers this point, and the dispute lapses");
    }
    let right = force.unwrap_or_else(|| reserve.draw_trace_end_right(t, &c.stater_key, &c.outs, c.held, c.t0));
    if force.is_none() && q.point != 0 && right {
        return invalid("a point other than the one disputed is answered only where it is wrong");
    }
    let mut d = ODraft::new(p.rate, FeeMode::Relay);
    let mut args = end_args(reserve);
    args.extend(point_args_said(q, t.said(), 0, rkey, right));
    let (id, lid) = enter_hash(&mut d, lib, obj, &q.hash(), "disputed point", script, "KpfResAnswerWithdraw", "answer", args, 0)?;
    point_ends(&mut d, lib, obj, script, id, lid, right, rkey, None, p)?;
    Ok((d.finish()?, right))
}

/// `KpfResAnswerRow.answer`: the point `at` (1 to 4) of a withdrawal or of a call is answered: whether the trace's row is
/// the row of the ledger at its place, at the price the list has for it, and its sums the row before's and its own.
#[allow(clippy::too_many_arguments)]
pub fn reserve_answer_row(lib: &[u8; 32], obj: &OLive<Pointed>, reserve: &crate::reserve::Reserve, dr: &crate::reserve::Draw, at: i64, script: &LibScript, rkey: [u8; 32], p: Payer, force: Option<bool>) -> Result<(OBuilt, bool)> {
    reserve_answer_row_t(lib, obj, reserve, &trace_of(reserve, dr, obj.s.st.kind)?, at, script, rkey, p, force)
}

/// As `reserve_answer_row`, of the trace as it was said.
#[allow(clippy::too_many_arguments)]
pub fn reserve_answer_row_t(lib: &[u8; 32], obj: &OLive<Pointed>, reserve: &crate::reserve::Reserve, t: &crate::reserve::Traced, at: i64, script: &LibScript, rkey: [u8; 32], p: Payer, force: Option<bool>) -> Result<(OBuilt, bool)> {
    draw_open(obj, reserve, t)?;
    let q = &obj.s;
    let c = &q.st;
    if !(1..=4).contains(&at) {
        return invalid("a row of a trace is a point 1 to 4");
    }
    let judged = reserve.trace_row_judged(t, at as usize, c.kind == crate::reserve::KIND_CALL);
    if force.is_none() && judged.is_none() {
        return invalid("the row's worth or a sum is beyond what a script computes: nobody answers this point, and the dispute lapses");
    }
    let right = force.unwrap_or(judged == Some(true));
    if force.is_none() && at != q.point && right {
        return invalid("a point other than the one disputed is answered only where it is wrong");
    }
    let mut d = ODraft::new(p.rate, FeeMode::Relay);
    let mut args = reserve_args(reserve, vec![0; 24]);
    args.extend(point_args_said(q, t.said(), at, rkey, right));
    args.push(iv(c.kind));
    let (id, lid) = enter_hash(&mut d, lib, obj, &q.hash(), "disputed point", script, "KpfResAnswerRow", "answer", args, 0)?;
    point_ends(&mut d, lib, obj, script, id, lid, right, rkey, None, p)?;
    Ok((d.finish()?, right))
}

/// `KpfResAnswerRowOption.answer` (docs 17.8j, 6): the option row `k` (from 1; the point 100 and k) of a withdrawal's or a call's
/// trace is answered, shown one leaf of the reserve's tree `ledger` by its path: the head's leaf for the first row,
/// and where no option row is said; else the leaf whose key the row before carries.
#[allow(clippy::too_many_arguments)]
pub fn reserve_answer_row_option(lib: &[u8; 32], obj: &OLive<Pointed>, reserve: &crate::reserve::Reserve, ledger: &crate::ledger::Ledger, t: &crate::reserve::Traced, k: i64, script: &LibScript, rkey: [u8; 32], p: Payer, force: Option<bool>) -> Result<(OBuilt, bool)> {
    use crate::ledger::Key;
    draw_open(obj, reserve, t)?;
    let q = &obj.s;
    let c = &q.st;
    if k < 1 {
        return invalid("an option row of a trace is a point from 101");
    }
    if ledger.root() != reserve.root {
        return invalid("the ledger shown is not the reserve's");
    }
    let judged = reserve.trace_dated_judged(ledger, t, k as usize, c.kind == crate::reserve::KIND_CALL, c.t0);
    if force.is_none() && judged.is_none() {
        return invalid("the row's worth or a sum is beyond what a script computes, the row before carries a hash that is no leaf's key, or the row is a call's of an expired option: nobody answers this point here, and the dispute lapses");
    }
    let right = force.unwrap_or(judged == Some(true));
    if force.is_none() && crate::reserve::trace_dated_point(k as usize) != q.point && right {
        return invalid("a point other than the one disputed is answered only where it is wrong");
    }
    // (The leaf shown: the one the row before names; the head's for the first row, and where none is read.)
    let carried = if k >= 2 { t.dated.get(k as usize - 2).map(|r| r.nk) } else { None };
    let key = carried.and_then(|h| ledger.leaves.iter().flatten().find(|r| r.key != Key::HEAD && r.key.hash() == h).map(|r| r.key)).unwrap_or(Key::HEAD);
    let shown = ledger.shown(&key).ok_or_else(|| Error::Invalid("the leaf is not in the ledger".into()))?;
    let mut d = ODraft::new(p.rate, FeeMode::Relay);
    let mut args = reserve_args(reserve, vec![0; 24]);
    args.extend(point_args_said(q, t.said(), k, rkey, right));
    args.push(iv(c.kind));
    args.extend([bv(leaf138(&shown.row)), iv(shown.place as i64), bv(beside192(&shown.beside))]);
    // (The expiry's leaf of the row shown, by a second path: read for a row of an expired option. D2.)
    match ledger.shown(&Key::day_of(shown.row.key.market, shown.row.key.day)).filter(|_| shown.row.key.is_dated()) {
        Some(x) => args.extend([bv(leaf138(&x.row)), iv(x.place as i64), bv(beside192(&x.beside))]),
        None => args.extend([bv(vec![0u8; 138]), iv(0), bv(vec![0u8; 192])]),
    }
    let (id, lid) = enter_hash(&mut d, lib, obj, &q.hash(), "disputed point", script, "KpfResAnswerRowOption", "answer", args, 0)?;
    point_ends(&mut d, lib, obj, script, id, lid, right, rkey, None, p)?;
    Ok((d.finish()?, right))
}

/// `KpfResAnswerPrice.answer`: the point `at` (5 and above: the price `at - 4` of the list) of a withdrawal or of a call is
/// answered with the committee's price for that market at the statement's time, in a citation. A point beyond the
/// list is answered right with none; an entry out of its order, or of an expiry, wrong with none. A market in the list
/// is plain: the citation is of that market and of the reserve's committee, which the answer shows with the `seed`
/// of the reserve's opening (the reserve's id is their hash with its terms and periods).
#[allow(clippy::too_many_arguments)]
pub fn reserve_answer_price(lib: &[u8; 32], obj: &OLive<Pointed>, reserve: &crate::reserve::Reserve, seed: [u8; 32], dr: &crate::reserve::Draw, at: i64, script: &LibScript, cite: Option<(&LibScript, &Cited)>, rkey: [u8; 32], p: Payer, force: Option<bool>) -> Result<(OBuilt, bool)> {
    reserve_answer_price_t(lib, obj, reserve, seed, &trace_of(reserve, dr, obj.s.st.kind)?, at, script, cite, rkey, p, force)
}

/// As `reserve_answer_price`, of the trace as it was said.
#[allow(clippy::too_many_arguments)]
pub fn reserve_answer_price_t(lib: &[u8; 32], obj: &OLive<Pointed>, reserve: &crate::reserve::Reserve, seed: [u8; 32], t: &crate::reserve::Traced, at: i64, script: &LibScript, cite: Option<(&LibScript, &Cited)>, rkey: [u8; 32], p: Payer, force: Option<bool>) -> Result<(OBuilt, bool)> {
    draw_open(obj, reserve, t)?;
    let q = &obj.s;
    let c = &q.st;
    if !(5..=100).contains(&at) {
        return invalid("a price of the list is a point from 5 to 100 (the points 1 to 4 are the rows': `reserve_answer_row`; from 101 the option rows': `reserve_answer_row_option`)");
    }
    let e = (at - 4) as usize;
    let en = t.list.get(e - 1);
    // (Cited where the entry is in its order and of no expiry: else it is wrong with nothing cited.)
    let cited_for = en.filter(|x| (e < 2 || t.list[e - 2].below(x)) && x.day == 0);
    // The committee the citation is of: the reserve's, which its id is opened by.
    let mut committee = [0u8; 32];
    let right = match (cited_for, cite) {
        (Some(x), Some((_, cited))) => {
            let n = &cited.note;
            committee = n.committee;
            if !reserve.is_of(&seed, &n.committee) || n.market != x.market || n.t0 != c.t0 || n.spread_bps * 4 > reserve.t.g_bps {
                return invalid("the citation is not of the reserve's committee (its id opened by the seed) and the entry's market and the statement's time, or the committee's spread leaves the tolerance no margin");
            }
            force.unwrap_or_else(|| reserve.trace_price_right(t, e, n.price))
        }
        (Some(_), None) => return invalid("the entry is in its order: its price is answered with a citation"),
        (None, Some(_)) => return invalid("the point is beyond the list, or its entry is out of its order or of an expiry: it is answered with no citation"),
        (None, None) => force.unwrap_or(en.is_none()),
    };
    if force.is_none() && at != q.point && right {
        return invalid("a point other than the one disputed is answered only where it is wrong");
    }
    let mut d = ODraft::new(p.rate, FeeMode::Relay);
    let who: Vec<u8> = [0i64, if cite.is_some() { 2 } else { 0 }, if cite.is_some() { 2 } else { 0 }].iter().flat_map(|w| sm8(*w)).collect();
    let mut args = reserve_args(reserve, who);
    args.extend(point_args_said(q, t.said(), at, rkey, right));
    args.push(bv(seed.to_vec()));
    args.push(bv(committee.to_vec()));
    // (Of a withdrawal, or of a call: the statement's kind.)
    args.push(iv(c.kind));
    let (id, lid) = enter_hash(&mut d, lib, obj, &q.hash(), "disputed point", script, "KpfResAnswerPrice", "answer", args, 0)?;
    let cited = match cite {
        Some((copy, cited)) => Some((copy, cite_in(&mut d, lib, copy, cited)?.0)),
        None => None,
    };
    point_ends(&mut d, lib, obj, script, id, lid, right, rkey, cited, p)?;
    Ok((d.finish()?, right))
}

/// As `draw_note`, by a note that legs left a reserve-backed position (whatever it asks).
#[allow(clippy::too_many_arguments)]
pub fn void_withdraw_by_note_left<T>(lib: &[u8; 32], obj: &OLive<T>, st: &Statement, pointed: Option<([u8; 32], i64)>, reserve: &crate::reserve::Reserve, note: &OLive<crate::reserve::Left>, script: &LibScript, rkey: [u8; 32], p: Payer) -> Result<OBuilt> {
    let n = &note.s;
    if n.sid != reserve.sid {
        return invalid("the note is to another reserve");
    }
    // (The legs are shown, and their chain is the note's: review 54, F87.)
    let legs: Vec<u8> = n.legs.iter().flat_map(crate::thin::leg_bytes).collect();
    draw_note_of(lib, obj, st, pointed, reserve, note, n.hash(), (crate::reserve::NOTE_LEFT, legs, n.key, n.asked), script, rkey, p)
}

/// As `draw_note`, by a note that a leg was marked, where it is one the reserve would apply (review 60, F108).
#[allow(clippy::too_many_arguments)]
pub fn void_withdraw_by_note_mark<T>(lib: &[u8; 32], obj: &OLive<T>, st: &Statement, pointed: Option<([u8; 32], i64)>, reserve: &crate::reserve::Reserve, note: &OLive<crate::reserve::MarkNote>, script: &LibScript, rkey: [u8; 32], p: Payer) -> Result<OBuilt> {
    if reserve.marked(&note.s).is_err() {
        return invalid("the note is to another reserve, or asks other than its leg gained between its two entries: the reserve applies no such note, and it ends no withdrawal");
    }
    void_withdraw_by_note_mark_as(lib, obj, st, pointed, reserve, note, script, rkey, p)
}

/// As `void_withdraw_by_note_mark`, whatever the note says (for whoever tests what the script refuses).
#[allow(clippy::too_many_arguments)]
pub fn void_withdraw_by_note_mark_as<T>(lib: &[u8; 32], obj: &OLive<T>, st: &Statement, pointed: Option<([u8; 32], i64)>, reserve: &crate::reserve::Reserve, note: &OLive<crate::reserve::MarkNote>, script: &LibScript, rkey: [u8; 32], p: Payer) -> Result<OBuilt> {
    let n = &note.s;
    let shown = [crate::thin::leg_bytes(&n.leg), sm8(n.entry).to_vec()].concat();
    draw_note_of(lib, obj, st, pointed, reserve, note, n.hash(), (crate::reserve::NOTE_MARK, shown, n.key, n.asked), script, rkey, p)
}

/// As `draw_note`, by an IOU.
#[allow(clippy::too_many_arguments)]
pub fn void_withdraw_by_note_iou<T>(lib: &[u8; 32], obj: &OLive<T>, st: &Statement, pointed: Option<([u8; 32], i64)>, reserve: &crate::reserve::Reserve, note: &OLive<crate::reserve::Rest>, script: &LibScript, rkey: [u8; 32], p: Payer) -> Result<OBuilt> {
    let n = &note.s;
    if n.sid != reserve.sid {
        return invalid("the note is to another reserve");
    }
    if n.amount > reserve.owed {
        return invalid("the reserve owes less than the note asks: it was never counted, and ends no withdrawal (it is spent for nothing)");
    }
    draw_note_of(lib, obj, st, pointed, reserve, note, n.hash(), (crate::reserve::NOTE_REST, vec![], n.key, n.amount), script, rkey, p)
}

/// A leg opening of a reserve that ended and is not undone, as `KpfResVoidWithdrawByOpenLeg` is shown it: the marked position it left,
/// or the ledger note of a leg not opened. (An opening that stands or is disputed is not shown: it wrote the reserve's
/// time, and no withdrawal is stated before it is applied or ended.)
pub enum Pending<'a> {
    Marked(&'a OLive<crate::backed::Marked>),
    Note(&'a OLive<crate::backed::Unentered>),
}

/// `KpfResVoidWithdrawByOpenLeg.void`: a stated withdrawal (disputed at a point or not) is ended by a leg opening of its reserve that is not
/// applied, whenever it landed: the ledger the withdrawal was stated on has a leg that may yet not be opened. The
/// reserve again; what is shown goes on as it is; the stater's bond is lost, half to `rkey`.
#[allow(clippy::too_many_arguments)]
pub fn void_withdraw_by_open_leg<T>(lib: &[u8; 32], obj: &OLive<T>, st: &Statement, pointed: Option<([u8; 32], i64)>, reserve: &crate::reserve::Reserve, pending: Pending, script: &LibScript, rkey: [u8; 32], p: Payer) -> Result<OBuilt> {
    if st.kind != crate::thin::KIND_RESERVE_WITHDRAW || st.position != reserve.hash() {
        return invalid("the statement is not a withdrawal on this reserve");
    }
    // (The form; the marked position's terms, the chain before its last leg and its moving part; the leg, of the
    // position or of the note; a key; what the object's state is the hash of; its value. What is shown is opened:
    // review 54, F87.)
    let (form, sid, eterms, eroot, emoving, eleg, ekey, nhash, value): (i64, [u8; 32], Vec<u8>, [u8; 32], Vec<u8>, Vec<u8>, [u8; 32], [u8; 32], u64) = match &pending {
        Pending::Marked(m) => {
            let (leg, before) = m.s.leg().ok_or_else(|| Error::Invalid("the marked position has no leg".into()))?;
            (0, m.s.0.reserve.unwrap_or([0; 32]), m.s.0.terms(), before, m.s.moving(), crate::thin::leg_bytes(&leg), [0; 32], m.s.hash(), m.value)
        }
        Pending::Note(n) => (3, n.s.sid, vec![0; 90], [0; 32], vec![0; 180], crate::thin::leg_bytes(&n.s.leg), n.s.key, n.s.hash(), n.value),
    };
    if sid != reserve.sid {
        return invalid("what is shown is no entry of this reserve that ended and is not undone");
    }
    let h = match pointed {
        None => st.hash(),
        Some((disputer, point)) => Pointed { st: *st, disputer, point }.hash(),
    };
    let bonds = st.bond * (1 + pointed.is_some() as i64);
    let half = st.bond / 2;
    let mut d = ODraft::new(p.rate, FeeMode::Relay);
    let who: Vec<u8> = [0i64, 2, 2].iter().flat_map(|w| sm8(*w)).collect();
    let args = vec![
        bv(who), bv(sm8(0).to_vec()), iv(pinned::kit().object_len() as i64), bv(reserve.fixed_hash().to_vec()), bv(reserve.moving()), iv(st.t0), bv(st.arg.to_vec()), bv(st.outs.hash().to_vec()),
        iv(st.bond), bv(st.stater_key.to_vec()), iv(st.dispute_period), iv(delay_of(st, pointed)), iv(st.held), iv(pointed.is_some() as i64), bv(pointed.map(|x| x.0).unwrap_or([0; 32]).to_vec()), iv(pointed.map(|x| x.1).unwrap_or(0)),
        iv(form), bv(eterms), bv(eroot.to_vec()), bv(emoving), bv(eleg), bv(ekey.to_vec()), bv(rkey.to_vec()),
    ];
    let (id, lid) = enter_hash(&mut d, lib, obj, &h, "stated withdrawal", script, "KpfResVoidWithdrawByOpenLeg", "void", args, 0)?;
    match &pending {
        Pending::Marked(m) => d.contract(*m, OWhich::T(SLOT), pinned::kit().object(lib, &nhash), "go", vec![iv(1), iv(1)], "entry", 0),
        Pending::Note(n) => d.contract(*n, OWhich::T(SLOT), pinned::kit().object(lib, &nhash), "go", vec![iv(1), iv(1)], "entry", 0),
    };
    d.out(obj.value - bonds as u64, hash_spk(lib, &st.position), Some((0, id)), "reserve", None);
    keep_with(&mut d, script, lid, st.bond - half)?;
    d.out(value, hash_spk(lib, &nhash), Some((0, id)), "entry", None);
    d.fund(p.funds, &p.change_to);
    match pointed {
        Some((disputer, _)) => d.last(st.bond, &disputer, "the disputer's bond", &p.change_to),
        None => d.last(100_000_000, &p.change_to, "filler", &p.change_to),
    };
    d.payout(half, &rkey, "half of the bond lost, to who showed the entry");
    d.finish()
}

/// `KpfResVoidWithdrawByNote.void` with the note given by its hash and by what the script is shown of it (its kind, the 84 bytes
/// where a market stands, two numbers, a key, an amount).
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn draw_note_of<T, N>(lib: &[u8; 32], obj: &OLive<T>, st: &Statement, pointed: Option<([u8; 32], i64)>, reserve: &crate::reserve::Reserve, note: &OLive<N>, nhash: [u8; 32], shown: (i64, Vec<u8>, [u8; 32], i64), script: &LibScript, rkey: [u8; 32], p: Payer) -> Result<OBuilt> {
    if st.kind != crate::thin::KIND_RESERVE_WITHDRAW || st.position != reserve.hash() {
        return invalid("the statement is not a withdrawal on this reserve");
    }
    if note.daa >= obj.daa {
        return invalid("the note landed at or after the statement");
    }
    let h = match pointed {
        None => st.hash(),
        Some((disputer, point)) => Pointed { st: *st, disputer, point }.hash(),
    };
    let bonds = st.bond * (1 + pointed.is_some() as i64);
    let half = st.bond / 2;
    let mut d = ODraft::new(p.rate, FeeMode::Relay);
    let who: Vec<u8> = [0i64, 2, 2].iter().flat_map(|w| sm8(*w)).collect();
    let args = vec![
        bv(who), bv(sm8(0).to_vec()), iv(pinned::kit().object_len() as i64), bv(reserve.fixed_hash().to_vec()), bv(reserve.moving()), iv(st.t0), bv(st.arg.to_vec()), bv(st.outs.hash().to_vec()),
        iv(st.bond), bv(st.stater_key.to_vec()), iv(st.dispute_period), iv(delay_of(st, pointed)), iv(st.held), iv(pointed.is_some() as i64), bv(pointed.map(|x| x.0).unwrap_or([0; 32]).to_vec()), iv(pointed.map(|x| x.1).unwrap_or(0)),
        iv(shown.0), bv(shown.1), bv(shown.2.to_vec()), iv(shown.3), bv(rkey.to_vec()),
    ];
    let (id, lid) = enter_hash(&mut d, lib, obj, &h, "stated withdrawal", script, "KpfResVoidWithdrawByNote", "void", args, 0)?;
    d.contract(note, OWhich::T(SLOT), pinned::kit().object(lib, &nhash), "go", vec![iv(1), iv(1)], "note", 0);
    d.out(obj.value - bonds as u64, hash_spk(lib, &st.position), Some((0, id)), "reserve", None);
    keep_with(&mut d, script, lid, st.bond - half)?;
    d.out(note.value, hash_spk(lib, &nhash), Some((0, id)), "note", None);
    d.fund(p.funds, &p.change_to);
    match pointed {
        Some((disputer, _)) => d.last(st.bond, &disputer, "the disputer's bond", &p.change_to),
        None => d.last(100_000_000, &p.change_to, "filler", &p.change_to),
    };
    d.payout(half, &rkey, "half of the bond lost, to who showed the note");
    d.finish()
}

// ---------------------------------------------------------------- an executor's coins

/// The payer's coins as `count` coins of `each` and the change: a transaction takes a coin, and one not yet in a
/// block is not taken again, so an executor sends as many transactions a round as it has coins.
pub fn split(count: usize, each: u64, p: Payer) -> Result<OBuilt> {
    if !(1..=32).contains(&count) {
        return invalid("1 to 32 coins a transaction");
    }
    if each < 20_000_000 {
        return invalid("a coin of less than 0.2 KAS pays for little and costs its storage: 0.2 KAS at least");
    }
    if p.funds.is_empty() {
        return invalid("no coin to split");
    }
    let mut d = ODraft::new(p.rate, FeeMode::Relay);
    for _ in 0..count {
        d.plain(each as i64, &p.change_to, "coin");
    }
    d.fund(p.funds, &p.change_to);
    d.finish()
}

/// A payment of `amount` to the key `to`, with `payload` as the transaction's payload (a note anyone who reads the
/// transaction reads; at most 1,000 bytes).
pub fn send(to: &[u8; 32], amount: u64, payload: Vec<u8>, p: Payer) -> Result<OBuilt> {
    if amount < 20_000_000 {
        return invalid("an output of less than 0.2 KAS costs its storage: 0.2 KAS at least");
    }
    if payload.len() > 1_000 {
        return invalid("a note of at most 1,000 bytes");
    }
    if p.funds.is_empty() {
        return invalid("no coin to pay with");
    }
    let mut d = ODraft::new(p.rate, FeeMode::Relay);
    d.plain(amount as i64, to, "payment");
    d.fund(p.funds, &p.change_to);
    d.payload = payload;
    d.finish()
}

// ---------------------------------------------------------------- signing on two machines

/// Keys as a builder is given them: as they are, or each replaced by another (`sign_apart`).
pub type Swap<'a> = &'a dyn Fn([u8; 32]) -> [u8; 32];

pub fn swap_position(x: ThinPosition, f: Swap) -> ThinPosition {
    let mut y = x;
    (y.x.a_key, y.x.b_key) = (f(x.x.a_key), f(x.x.b_key));
    y
}

pub fn swap_funds(u: &[KeyUtxo], f: Swap) -> Vec<KeyUtxo> {
    u.iter().map(|x| KeyUtxo { outpoint: x.outpoint, amount: x.amount, daa: x.daa, key: f(x.key) }).collect()
}

/// A transaction that two users sign (an opening, a close by both, a merge, a leg that leaves), signed by the keys at
/// hand only: the others sign on their own machines (`OPartial::sign_more`), and the last has the whole
/// (`OPartial::finished`). `mk` builds the transaction with the keys it is given.
///
/// A script that waits for a signature cannot be run, so what it costs to run cannot be measured, and the budget an
/// input commits to is signed. It is measured on a twin: the same transaction built with a key of this call's own in
/// the place of every key (the same inputs, the same sizes, the same path through every script), which is signed
/// whole here. Returned with the partly signed transaction: its size in bytes when whole.
pub fn sign_apart(mk: &dyn Fn(Swap) -> Result<OBuilt>, keys: &KeySet) -> Result<(OPartial, u64)> {
    let b = mk(&|k| k)?;
    let twin_keys = std::cell::RefCell::new(KeySet::new());
    let twin = |k: [u8; 32]| -> [u8; 32] {
        let secret = crate::committee::blake2b(&[&b"kpf twin key"[..], &k[..]].concat());
        twin_keys.borrow_mut().add_secret(&secret).expect("a hash is a secret key")
    };
    let tb = mk(&twin)?;
    let tw = tb.sign(&twin_keys.borrow())?;
    if tw.tx.inputs.len() != b.tx.inputs.len() || tw.tx.outputs.len() != b.tx.outputs.len() {
        return invalid("the twin of this transaction has another shape");
    }
    Ok((b.sign_open(keys, &tw.units)?, tw.mass.size))
}
