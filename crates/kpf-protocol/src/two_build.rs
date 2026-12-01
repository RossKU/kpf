//! The builders of accounts of two, step 1 (docs/DESIGN-BILATERAL-STEP1.md 7.2; the feature `two`): a library that
//! holds the default library's scripts and the five, an order placed, two orders matched, an order taken off or
//! ended, margin added, an account closed by both. Each builds one transaction for the engine; nothing here sends
//! one (the commands `two-*` send them, on testnet-10 alone: the paper's section 11).
//!
//! Every operation has the shape of the library's: the objects first (`KpfSlot.go`, which accepts a script of its
//! library that names it), then a copy of the operation's script (which goes on at its own index), then the
//! payer's coins; the change last.

use kaspa_consensus_core::tx::{ScriptPublicKey, Transaction, UtxoEntry};
use kaspa_consensus_core::Hash;
use kaspa_txscript::pay_to_script_hash_script;
use silverscript_abi::ArtifactValue;

use crate::error::{invalid, Error, Result};
use crate::oracle_build::{OBuilt, ODraft, OLive, OPlan, OWhich};
use crate::state::sm8;
use crate::thin::{TObj, ORACLE_FEE};
use crate::thin_artifacts::{self as pinned, COLLECTORS, FEE_POOL, SCRIPTS, SLOT};
use crate::thin_build::{fee_pool_spk, genesis_fee_pool, hash_spk, object_spk, Anchor, FeePoolOf, LibScript, Payer, COPIES_MAX, COPY_MANY, GENESIS_MAGIC, SCRIPT_VALUE_MIN};
use crate::tx::{Arg, FeeMode, KeyUtxo};
use crate::two::{both_paid, two_match as match_model, Two, TwoMatched, TwoOrder, TwoRest, TwoTemplate, IDLE_DAA};
use crate::two_artifacts::{self as two_pinned, TWO};

fn iv(v: i64) -> Arg {
    Arg::V(ArtifactValue::Int(v))
}

fn bv(b: Vec<u8>) -> Arg {
    Arg::V(ArtifactValue::Bytes(b))
}

/// The bytes of a script of a library with the five: the default library's, or one of the five.
pub fn code_of(name: &str) -> Result<&'static [u8]> {
    pinned::kit().script(name).or_else(|| two_pinned::script(name)).ok_or_else(|| Error::Invalid(format!("{name} is not a script of a library with accounts of two")))
}

/// The address of a script of such a library (the same in every library).
pub fn two_script_spk(name: &str) -> Result<ScriptPublicKey> {
    Ok(pay_to_script_hash_script(code_of(name)?))
}

/// The scripts of a library with accounts of two, in the order its genesis writes them: the default library's 75,
/// then the five.
pub fn two_lib_names() -> Vec<&'static str> {
    SCRIPTS.iter().chain(TWO.iter()).copied().collect()
}

/// The least each copy of a library with the five holds for its genesis to be one transaction a block takes (as
/// `lib_copy_least`, for its 80 scripts).
pub fn two_lib_copy_least(copies: usize) -> u64 {
    let outputs = (copies * two_lib_names().len() + 2) as u64;
    let sompi = outputs * 4_000_000_000_000 / 450_000;
    (sompi.div_ceil(100_000_000) * 100_000_000).max(SCRIPT_VALUE_MIN)
}

/// A library's genesis with the five beside the default library's scripts (as `lib_genesis_for`).
pub fn two_lib_genesis(copies: usize, script_value: u64, committee: Option<[u8; 32]>, p: Payer) -> Result<(OBuilt, [u8; 32])> {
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
        for n in two_lib_names() {
            d.genesis_script(two_script_spk(n)?, script_value, 0, true, n);
        }
    }
    if copies == 1 {
        d.genesis_script(two_script_spk("KpfTCite")?, script_value, 0, true, "KpfTCite");
    }
    if let Some(r) = committee {
        d.genesis_script(fee_pool_spk(&FeePoolOf { committee: r, floor: script_value as i64 }), script_value, 0, true, FEE_POOL);
        d.payload = [GENESIS_MAGIC.to_vec(), r.to_vec(), sm8(script_value as i64).to_vec()].concat();
    }
    let b = d.finish()?;
    let id = b.tx.outputs[1].covenant.as_ref().map(|c| c.covenant_id.as_bytes()).ok_or_else(|| Error::Invalid("the genesis wrote no script".into()))?;
    Ok((b, id))
}

/// The name of the script an output pays to, if it pays to one of a library with the five.
fn two_script_named(spk: &ScriptPublicKey) -> Option<&'static str> {
    two_lib_names().into_iter().find(|n| two_script_spk(n).is_ok_and(|s| s == *spk))
}

/// `lib_check` for a library with the five: every output under the id is one of the 80 scripts (or the fee pool
/// the payload names), every one of the 80 is there, two copies of `KpfTCite`, and the id is these outputs'.
pub fn two_lib_check(tx: &Transaction) -> Result<[u8; 32]> {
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
        match two_script_named(&o.script_public_key) {
            Some(n) => {
                seen.insert(n);
                cites += (n == "KpfTCite") as usize;
                if said.as_ref().is_some_and(|of| (o.value as i64) < of.floor) {
                    return invalid(format!("output {i}, a copy of {n}, holds less than the floor the genesis says a sweep leaves in a copy"));
                }
            }
            None if fee_pool.as_ref() == Some(&o.script_public_key) && fee_pools == 0 => fee_pools = 1,
            None => return invalid(format!("REFUSED: output {i} under the library's id is not one of the family's scripts. Whoever can spend it can take every object of this library")),
        }
    }
    if let Some(missing) = two_lib_names().into_iter().find(|n| !seen.contains(n)) {
        return invalid(format!("the library has no copy of {missing}: an object in it could not use that operation"));
    }
    if cites < 2 {
        return invalid("the library has one copy of KpfTCite");
    }
    let from = tx.inputs.get(auth as usize).ok_or_else(|| Error::Invalid("the authorizing input of the library's outputs is not in the transaction".into()))?.previous_outpoint;
    let bare: Vec<(u32, kaspa_consensus_core::tx::TransactionOutput)> = bound.iter().map(|(i, o)| (*i, kaspa_consensus_core::tx::TransactionOutput { covenant: None, ..(*o).clone() })).collect();
    if kaspa_consensus_core::hashing::covenant_id::covenant_id(from, bare.iter().map(|(i, o)| (*i, o)).collect::<Vec<_>>().into_iter()) != id {
        return invalid("REFUSED: the id is not the covenant id of these outputs: this transaction is not the id's genesis");
    }
    Ok(id.as_bytes())
}

/// The copies of the scripts a genesis (or a copy) transaction wrote, the five among them, as live UTXOs.
pub fn two_lib_scripts(b: &Transaction, daa: u64) -> Vec<LibScript> {
    let mut v = vec![];
    for (i, o) in b.outputs.iter().enumerate() {
        let (Some(c), Some(name)) = (&o.covenant, two_script_named(&o.script_public_key)) else { continue };
        v.push(OLive { s: name, value: o.value, id: Some(c.covenant_id), op: kaspa_consensus_core::tx::TransactionOutpoint { transaction_id: b.id(), index: i as u32 }, daa });
    }
    v
}

/// `KpfTCopy.copy` of a copy of any script of a library with the five (as `lib_copy`): input 0 a copy of
/// `KpfTCopy`, input 1 the copy, which runs its `release`; outputs 0 and 1 the two again, then `k` copies more.
pub fn two_lib_copy(lib: &[u8; 32], script: &LibScript, copy: &LibScript, k: usize, p: Payer) -> Result<OBuilt> {
    let lid = Hash::from_bytes(*lib);
    if script.s != "KpfTCopy" || script.id != Some(lid) || copy.id != Some(lid) || copy.op == script.op {
        return invalid("a copy of KpfTCopy and another copy of a script of this library");
    }
    if COLLECTORS.contains(&copy.s) || !(1..=COPY_MANY).contains(&k) {
        return invalid(format!("a script that collects is not copied, and one transaction writes 1 to {COPY_MANY} copies"));
    }
    let mut d = ODraft::new(p.rate, FeeMode::Relay);
    let code = code_of("KpfTCopy")?.to_vec();
    let of = code_of(copy.s)?.to_vec();
    let entry_of = |value: u64, daa: u64, id: Option<Hash>, code: &[u8]| UtxoEntry::new(value, pay_to_script_hash_script(code), daa, false, id);
    let who: Vec<u8> = [1i64, 1, 1].iter().flat_map(|w| sm8(*w)).collect();
    d.input(script.op, entry_of(script.value, script.daa, script.id, &code), OPlan::Contract { which: OWhich::T("KpfTCopy"), redeem: code, entry: "copy", args: vec![bv(who), iv(of.len() as i64), iv(2), iv(k as i64)] }, "KpfTCopy", 0);
    d.input(copy.op, entry_of(copy.value, copy.daa, copy.id, &of), OPlan::Contract { which: OWhich::T(copy.s), redeem: of, entry: "release", args: vec![iv(0), iv(0)] }, copy.s, 0);
    d.out(script.value + ORACLE_FEE as u64, two_script_spk("KpfTCopy")?, Some((0, lid)), "KpfTCopy", None);
    d.out(copy.value, two_script_spk(copy.s)?, Some((1, lid)), copy.s, None);
    for _ in 0..k {
        d.out(copy.value, two_script_spk(copy.s)?, Some((1, lid)), "a copy more", None);
    }
    d.fund(p.funds, &p.change_to);
    d.finish()
}

/// The first three arguments of every entry: the places (all 0 but for a match), the age, the object's length.
fn head(age: i64) -> Vec<Arg> {
    vec![bv(vec![0; 24]), bv(sm8(age).to_vec()), iv(pinned::kit().object_len() as i64)]
}

/// An object of the state `h` as an input named by the script at input `l`, place `k`, held to the age `age`.
/// Returns its covenant id.
#[allow(clippy::too_many_arguments)]
fn slot_in<T>(d: &mut ODraft, lib: &[u8; 32], obj: &OLive<T>, h: &[u8; 32], l: i64, k: i64, label: &str, age: u64) -> Result<Hash> {
    let id = obj.id.ok_or_else(|| Error::Invalid(format!("the {label} carries no covenant id")))?;
    d.contract(obj, OWhich::T(SLOT), pinned::kit().object(lib, h), "go", vec![iv(l), iv(k)], label, age);
    Ok(id)
}

/// A copy of the script `name` as the next input, running `entry`. Returns its index and the library's id.
fn copy_in(d: &mut ODraft, lib: &[u8; 32], script: &LibScript, name: &'static str, entry: &'static str, args: Vec<Arg>) -> Result<(usize, Hash)> {
    if script.s != name || script.id.map(|h| h.as_bytes()) != Some(*lib) {
        return invalid(format!("the script given is not a copy of {name} in this library"));
    }
    let code = code_of(name)?.to_vec();
    let i = d.input(script.op, UtxoEntry::new(script.value, pay_to_script_hash_script(&code), script.daa, false, script.id), OPlan::Contract { which: OWhich::T(name), redeem: code, entry, args }, name, 0);
    Ok((i, Hash::from_bytes(*lib)))
}

/// The copy goes on at the next output, which must be its own index, holding the oracle fee more.
fn keep_out(d: &mut ODraft, script: &LibScript, at: usize, lid: Hash) -> Result<()> {
    let i = d.out(script.value + ORACLE_FEE as u64, two_script_spk(script.s)?, Some((at as u16, lid)), script.s, None);
    if i != at {
        return invalid("the copy of the script is not written at its own index");
    }
    Ok(())
}

/// The input of a transaction that landed at or after `time`: one of the payer's coins (inputs from `first` on),
/// or the object itself (input 0).
fn landed_at_or_after(time: i64, object_daa: u64, funds: &[KeyUtxo], first: usize) -> Result<i64> {
    if let Some(i) = funds.iter().position(|c| c.daa as i64 >= time) {
        Ok((first + i) as i64)
    } else if object_daa as i64 >= time {
        Ok(0)
    } else {
        invalid(format!("no input landed at or after DAA {time}: fund with a coin that landed at or after it"))
    }
}

fn order_args(o: &TwoOrder) -> Vec<Arg> {
    vec![bv(o.owner.to_vec()), iv(o.left), iv(o.limit), iv(o.margin), iv(o.tip), iv(o.ask), iv(o.keep), iv(o.least), iv(o.end)]
}

/// The fields `KpfTPlace2` and `KpfTOff2` are shown: the template's hash, the owner, the way, then the rest.
fn order_fields(o: &TwoOrder) -> Vec<Arg> {
    let mut v = vec![bv(o.tpl.to_vec()), bv(o.owner.to_vec())];
    v.extend([o.way, o.left, o.limit, o.margin, o.tip, o.ask, o.keep, o.least, o.end].map(iv));
    v
}

/// `KpfTPlace2.place`: the owner places `o` through an anchor of the registry. Output 0 the order, holding its
/// margin and its tip (a note's least at the least), output 1 the script, output 2 the anchor again.
pub fn two_place(lib: &[u8; 32], anchor: &Anchor, script: &LibScript, o: &TwoOrder, p: Payer) -> Result<OBuilt> {
    o.check()?;
    if p.funds.is_empty() {
        return invalid("an order needs a funding input");
    }
    let mut d = ODraft::new(p.rate, FeeMode::Relay);
    let id = slot_in(&mut d, lib, anchor, &TObj::Anchor.hash(), 1, 0, "anchor", 0)?;
    let mut args = head(0);
    args.extend(order_fields(o));
    args.push(Arg::Sig(o.owner));
    let (_, lid) = copy_in(&mut d, lib, script, "KpfTPlace2", "place", args)?;
    d.out(o.value() as u64, hash_spk(lib, &o.hash()), Some((0, id)), "order of two", None);
    keep_out(&mut d, script, 1, lid)?;
    d.out(anchor.value, object_spk(lib, &TObj::Anchor), Some((0, id)), "anchor", None);
    d.fund(p.funds, &p.change_to);
    d.finish()
}

/// `KpfTMatch2.match`: whoever pays matches the long order (input 0) and the short one (input 1) of `tpl` for `n`
/// units at `x`; the script is input 2. Under the orders' id: the account, then what rests of the long order, then
/// of the short one. A used-up order's owner is paid at its own index (outputs 0 and 1) from `PAY_MIN`; the
/// outputs of the id fill those places where nobody is paid there, and the copy goes on at output 2. The tips'
/// shares are in the payer's change.
#[allow(clippy::too_many_arguments)]
pub fn two_match(lib: &[u8; 32], tpl: &TwoTemplate, long: &OLive<TwoOrder>, short: &OLive<TwoOrder>, script: &LibScript, n: i64, x: i64, p: Payer) -> Result<(OBuilt, TwoMatched)> {
    let m = match_model(tpl, &long.s, long.value as i64, &short.s, short.value as i64, n, x)?;
    let b = two_match_as(lib, &tpl.bytes(), long, short, script, n, x, &m, p)?;
    Ok((b, m))
}

/// The same with the template's bytes and what is written as given (a test's forgeries): nothing is checked here;
/// what the script refuses is refused when the transaction is run.
#[allow(clippy::too_many_arguments)]
pub fn two_match_as(lib: &[u8; 32], tpl: &[u8], long: &OLive<TwoOrder>, short: &OLive<TwoOrder>, script: &LibScript, n: i64, x: i64, m: &TwoMatched, p: Payer) -> Result<OBuilt> {
    let mut d = ODraft::new(p.rate, FeeMode::Relay);
    let idl = slot_in(&mut d, lib, long, &long.s.hash(), 2, 0, "long order", 0)?;
    slot_in(&mut d, lib, short, &short.s.hash(), 2, 1, "short order", 0)?;
    let who: Vec<u8> = [0i64, 1, 1].iter().flat_map(|w| sm8(*w)).collect();
    let mut args = vec![bv(who), bv(sm8(0).to_vec()), iv(pinned::kit().object_len() as i64), bv(tpl.to_vec())];
    args.extend(order_args(&long.s));
    args.extend(order_args(&short.s));
    args.extend([iv(n), iv(x)]);
    let (at, lid) = copy_in(&mut d, lib, script, "KpfTMatch2", "match", args)?;
    debug_assert_eq!(at, 2);
    // What stands under the id, in its order; then who is paid at the orders' indexes.
    let mut under: std::collections::VecDeque<(u64, ScriptPublicKey, &str)> = std::collections::VecDeque::new();
    under.push_back((m.account.pot() as u64, hash_spk(lib, &m.account.hash()), "account of two"));
    for (r, label) in [(&m.long, "what rests of the long order"), (&m.short, "what rests of the short order")] {
        if let TwoRest::Order(o, v) = r {
            under.push_back((*v as u64, hash_spk(lib, &o.hash()), label));
        }
    }
    let mut funded = false;
    for (i, (r, key)) in [(&m.long, &long.s.owner), (&m.short, &short.s.owner)].into_iter().enumerate() {
        if let TwoRest::Back(v) = r {
            d.payout(*v, key, if i == 0 { "the long order's owner" } else { "the short order's owner" });
        } else if let Some((v, spk, label)) = under.pop_front() {
            d.out(v, spk, Some((0, idl)), label, None);
        } else {
            d.fund(p.funds, &p.change_to);
            funded = true;
        }
    }
    keep_out(&mut d, script, 2, lid)?;
    while let Some((v, spk, label)) = under.pop_front() {
        d.out(v, spk, Some((0, idl)), label, None);
    }
    if !funded {
        d.fund(p.funds, &p.change_to);
    }
    d.finish()
}

fn order_end(lib: &[u8; 32], order: &OLive<TwoOrder>, script: &LibScript, signed: bool, p: Payer) -> Result<(OBuilt, i64, i64)> {
    let o = &order.s;
    let mut d = ODraft::new(p.rate, FeeMode::Relay);
    let (to_owner, k, age, f) = if signed {
        (order.value as i64, 0, 0, 0)
    } else if o.end > 0 {
        let f = landed_at_or_after(o.end, order.daa, p.funds, 2)?;
        let landed = if f == 0 { order.daa } else { p.funds[f as usize - 2].daa };
        let (a, k) = o.ended(order.value as i64, landed as i64, 0)?;
        (a, k, 0, f)
    } else {
        let (a, k) = o.ended(order.value as i64, 0, IDLE_DAA)?;
        (a, k, IDLE_DAA, 0)
    };
    slot_in(&mut d, lib, order, &o.hash(), 1, 0, "order of two", age as u64)?;
    let mut args = head(age);
    args.extend(order_fields(o));
    args.push(if signed { Arg::Sig(o.owner) } else { iv(f) });
    let (_, lid) = copy_in(&mut d, lib, script, "KpfTOff2", if signed { "off" } else { "end" }, args)?;
    d.payout(to_owner, &o.owner, "the order, back to its owner");
    keep_out(&mut d, script, 1, lid)?;
    d.fund(p.funds, &p.change_to);
    Ok((d.finish()?, to_owner, k))
}

/// `KpfTOff2.off`: the owner takes its order off (its key signs); all the order holds to the owner at output 0.
pub fn two_off(lib: &[u8; 32], order: &OLive<TwoOrder>, script: &LibScript, p: Payer) -> Result<OBuilt> {
    Ok(order_end(lib, order, script, true, p)?.0)
}

/// `KpfTOff2.end`: anyone ends an order after its end (an input that landed at or after it is shown: the payer's
/// coin, or the order's own input), or an order of no end once its input is `IDLE_DAA` old. The owner is paid at
/// output 0; the sender keeps one least fill's share of the tip in its change. Returns (the transaction, what the
/// owner is paid, what the sender keeps).
pub fn two_end(lib: &[u8; 32], order: &OLive<TwoOrder>, script: &LibScript, p: Payer) -> Result<(OBuilt, i64, i64)> {
    order_end(lib, order, script, false, p)
}

/// `KpfTAdd2.add`: anyone adds `delta` to `side`'s margin. The payer's coin (or the account's own input) shows
/// the time at will. Output 0 the account, holding `delta` more.
pub fn two_add(lib: &[u8; 32], account: &OLive<Two>, script: &LibScript, side: i64, delta: i64, p: Payer) -> Result<(OBuilt, Two)> {
    let a = &account.s;
    let f = landed_at_or_after(a.at_will, account.daa, p.funds, 2)?;
    let f_landed = if f == 0 { account.daa } else { p.funds[f as usize - 2].daa };
    let next = a.added(side, delta, account.daa as i64, f_landed as i64)?;
    let mut d = ODraft::new(p.rate, FeeMode::Relay);
    let id = slot_in(&mut d, lib, account, &a.hash(), 1, 0, "account of two", 0)?;
    let mut args = head(0);
    args.extend([bv(a.fixed_hash().to_vec()), bv(a.moving()), iv(side), iv(delta), iv(f)]);
    let (_, lid) = copy_in(&mut d, lib, script, "KpfTAdd2", "add", args)?;
    d.out(account.value + delta as u64, hash_spk(lib, &next.hash()), Some((0, id)), "account of two", None);
    keep_out(&mut d, script, 1, lid)?;
    d.fund(p.funds, &p.change_to);
    Ok((d.finish()?, next))
}

/// `KpfTBoth2.both`: A and B sign; the account ends, `to_a` to A at output 0 (or the change there where A has
/// nothing), the copy at output 1, `to_b` to B after it. The two parts are all the account holds (review T28-6:
/// `both_paid`), so that nothing of it goes to the payer.
pub fn two_both(lib: &[u8; 32], account: &OLive<Two>, script: &LibScript, to_a: i64, to_b: i64, p: Payer) -> Result<OBuilt> {
    let a = &account.s;
    both_paid(account.value as i64, to_a, to_b)?;
    let mut d = ODraft::new(p.rate, FeeMode::Relay);
    slot_in(&mut d, lib, account, &a.hash(), 1, 0, "account of two", 0)?;
    let mut args = head(0);
    args.extend([bv(a.fixed_hash().to_vec()), bv(a.moving()), Arg::Sig(a.a_key), Arg::Sig(a.b_key)]);
    let (_, lid) = copy_in(&mut d, lib, script, "KpfTBoth2", "both", args)?;
    if to_a > 0 {
        d.payout(to_a, &a.a_key, "side a");
        keep_out(&mut d, script, 1, lid)?;
        d.fund(p.funds, &p.change_to);
    } else {
        d.fund(p.funds, &p.change_to);
        keep_out(&mut d, script, 1, lid)?;
    }
    if to_b > 0 {
        d.payout(to_b, &a.b_key, "side b");
    }
    d.finish()
}
