#![allow(non_upper_case_globals)] // Match the VM's opcode constant names.

//! KPF: a peephole pass over one entrypoint's bytecode.
//!
//! Each rewrite replaces a run of adjacent instructions with a shorter run
//! that leaves the same stacks and fails on the same inputs, given the stack
//! the compiler laid out (stack analysis proves every depth these runs touch is
//! there). Instructions are adjacent only inside one branch, so no rewrite
//! spans IF, ELSE or ENDIF. The pass runs only where no debug info is
//! recorded, since it moves byte offsets.
//!
//! - A run of copies (DUP, OVER, 2DUP, 3DUP, 2OVER and `n PICK`) is emitted
//!   again from what it copies, preferring the ops that copy two or three
//!   items: `OVER OVER` is `2DUP`, `n PICK n+1 PICK` is `n PICK DUP`.
//! - `DROP DROP` is `2DROP`; `EQUAL VERIFY`, `NUMEQUAL VERIFY` and `CHECKSIG
//!   VERIFY` are their VERIFY forms; `SWAP DROP` is `NIP`; `1 ADD` and `1 SUB`
//!   are `1ADD` and `1SUB`; `1 ROLL` is `SWAP` and `2 ROLL` is `ROT`; `0 ROLL`
//!   and `TOALTSTACK FROMALTSTACK` do nothing; `SIZE 1 DIV` and `SIZE NIP 1
//!   DIV` are `SIZE` and `SIZE NIP`; two pushes joined by `CAT` are one push.
//! - A number held to a least and to a most, one after the other, is held to
//!   both by one `WITHIN`; `0 NUMEQUAL` is `NOT`, `0 NUMNOTEQUAL` is
//!   `0NOTEQUAL`, `0 x SUB` is `x NEGATE`, and `NOT IF` of a condition is
//!   `NOTIF`.

use kaspa_txscript::opcodes::codes::*;
use kaspa_txscript::script_builder::ScriptBuilder;
use kaspa_txscript::{MAX_SCRIPT_ELEMENT_SIZE, deserialize_i64, serialize_i64};

#[derive(Clone, Debug, PartialEq, Eq)]
struct Instr {
    opcode: u8,
    raw: Vec<u8>,
}

impl Instr {
    fn op(opcode: u8) -> Self {
        Self { opcode, raw: vec![opcode] }
    }

    /// The bytes a push puts on the stack, where it is a push.
    fn pushed(&self) -> Option<Vec<u8>> {
        match self.opcode {
            Op0 => Some(vec![]),
            Op1Negate => Some(vec![0x81]),
            Op1..=Op16 => Some(vec![self.opcode - Op1 + 1]),
            0x01..=0x4b => Some(self.raw[1..].to_vec()),
            OpPushData1 => Some(self.raw[2..].to_vec()),
            OpPushData2 => Some(self.raw[3..].to_vec()),
            OpPushData4 => Some(self.raw[5..].to_vec()),
            _ => None,
        }
    }

    /// The number a push holds where it is a minimally encoded small number.
    fn small_number(&self) -> Option<i64> {
        match self.opcode {
            Op0 => Some(0),
            Op1Negate => Some(-1),
            Op1..=Op16 => Some(i64::from(self.opcode - Op1 + 1)),
            1..=2 => {
                let data = &self.raw[1..];
                let n = deserialize_i64(data).ok()?;
                (serialize_i64(n, None).ok()?.as_slice() == data).then_some(n)
            }
            _ => None,
        }
    }
}

fn parse(bytecode: &[u8]) -> Option<Vec<Instr>> {
    let mut out = Vec::new();
    let mut i = 0usize;
    while i < bytecode.len() {
        let opcode = bytecode[i];
        let len = match opcode {
            0x01..=0x4b => 1 + opcode as usize,
            OpPushData1 => 2 + *bytecode.get(i + 1)? as usize,
            OpPushData2 => 3 + u16::from_le_bytes([*bytecode.get(i + 1)?, *bytecode.get(i + 2)?]) as usize,
            OpPushData4 => {
                5 + u32::from_le_bytes([*bytecode.get(i + 1)?, *bytecode.get(i + 2)?, *bytecode.get(i + 3)?, *bytecode.get(i + 4)?])
                    as usize
            }
            _ => 1,
        };
        out.push(Instr { opcode, raw: bytecode.get(i..i + len)?.to_vec() });
        i += len;
    }
    Some(out)
}

/// The canonical push of `data` (the one `ScriptBuilder::add_data` writes).
fn push_of(data: &[u8]) -> Instr {
    let mut builder = ScriptBuilder::new();
    builder.add_data(data).expect("a push of at most one element");
    let raw = builder.drain();
    Instr { opcode: raw[0], raw }
}

fn pick_instrs(depth: i64) -> Vec<Instr> {
    match depth {
        0 => vec![Instr::op(OpDup)],
        1 => vec![Instr::op(OpOver)],
        _ => {
            let mut builder = ScriptBuilder::new();
            builder.add_i64(depth).expect("a stack depth is a small number");
            let push = builder.drain();
            vec![Instr { opcode: push[0], raw: push }, Instr::op(OpPick)]
        }
    }
}

fn encoded_len(instrs: &[Instr]) -> usize {
    instrs.iter().map(|instr| instr.raw.len()).sum()
}

/// What a run of copies starting at `start` copies, as the depths (at the
/// run's start) of the items it pushes in order, and where the run ends.
fn copy_run(instrs: &[Instr], start: usize) -> (Vec<i64>, usize) {
    let mut pushed: Vec<i64> = Vec::new();
    let mut at = start;
    let origin = |pushed: &Vec<i64>, depth: i64| -> i64 {
        let above = pushed.len() as i64;
        if depth < above { pushed[(above - 1 - depth) as usize] } else { depth - above }
    };
    loop {
        let depths: Vec<i64> = match instrs.get(at).map(|instr| instr.opcode) {
            Some(OpDup) => vec![0],
            Some(OpOver) => vec![1],
            Some(Op2Dup) => vec![1, 0],
            Some(Op3Dup) => vec![2, 1, 0],
            Some(Op2Over) => vec![3, 2],
            _ => match (instrs.get(at).and_then(Instr::small_number), instrs.get(at + 1).map(|instr| instr.opcode)) {
                (Some(n), Some(OpPick)) if n >= 0 => {
                    let copied = origin(&pushed, n);
                    pushed.push(copied);
                    at += 2;
                    continue;
                }
                _ => break,
            },
        };
        // A multi-item copy reads all its depths before it pushes.
        let copied: Vec<i64> = depths.iter().map(|depth| origin(&pushed, *depth)).collect();
        pushed.extend(copied);
        at += 1;
    }
    (pushed, at)
}

/// Copies of the items at `targets` (depths at the start), pushed in order.
fn synthesize_copies(targets: &[i64]) -> Vec<Instr> {
    let mut out = Vec::new();
    let mut pushed: Vec<i64> = Vec::new();
    let at_depth = |pushed: &Vec<i64>, depth: i64| -> i64 {
        let above = pushed.len() as i64;
        if depth < above { pushed[(above - 1 - depth) as usize] } else { depth - above }
    };
    let mut i = 0;
    while i < targets.len() {
        let rest = &targets[i..];
        let matches = |depths: &[i64]| rest.len() >= depths.len() && depths.iter().zip(rest).all(|(d, t)| at_depth(&pushed, *d) == *t);
        let group: Option<(u8, &[i64])> = if matches(&[2, 1, 0]) {
            Some((Op3Dup, &[2, 1, 0]))
        } else if matches(&[1, 0]) {
            Some((Op2Dup, &[1, 0]))
        } else if matches(&[3, 2]) {
            Some((Op2Over, &[3, 2]))
        } else {
            None
        };
        if let Some((opcode, depths)) = group {
            let copied: Vec<i64> = depths.iter().map(|depth| at_depth(&pushed, *depth)).collect();
            pushed.extend(copied);
            out.push(Instr::op(opcode));
            i += depths.len();
            continue;
        }
        // The shallowest item that holds the target: a copy of it made in this
        // run, or the item itself.
        let target = rest[0];
        let above = pushed.len() as i64;
        let depth = (0..above).find(|depth| at_depth(&pushed, *depth) == target).unwrap_or(target + above);
        out.extend(pick_instrs(depth));
        pushed.push(target);
        i += 1;
    }
    out
}

fn rewrite_copy_runs(instrs: Vec<Instr>) -> Vec<Instr> {
    let mut out = Vec::with_capacity(instrs.len());
    let mut i = 0;
    while i < instrs.len() {
        let (targets, end) = copy_run(&instrs, i);
        if end > i {
            let synthesized = synthesize_copies(&targets);
            if encoded_len(&synthesized) < encoded_len(&instrs[i..end]) {
                out.extend(synthesized);
            } else {
                out.extend_from_slice(&instrs[i..end]);
            }
            i = end;
        } else {
            out.push(instrs[i].clone());
            i += 1;
        }
    }
    out
}

/// The shorter form of two adjacent instructions, where there is one.
fn fuse_pair(a: &Instr, b: &Instr) -> Option<Vec<Instr>> {
    let fused = match (a.opcode, b.opcode) {
        (OpDrop, OpDrop) => vec![Instr::op(Op2Drop)],
        (OpEqual, OpVerify) => vec![Instr::op(OpEqualVerify)],
        (OpNumEqual, OpVerify) => vec![Instr::op(OpNumEqualVerify)],
        (OpCheckSig, OpVerify) => vec![Instr::op(OpCheckSigVerify)],
        (OpSwap, OpDrop) => vec![Instr::op(OpNip)],
        (OpSwap, OpNip) => vec![Instr::op(OpDrop)],
        (OpNumEqual, OpNot) => vec![Instr::op(OpNumNotEqual)],
        (_, OpNumEqual) if a.small_number() == Some(0) => vec![Instr::op(OpNot)],
        (_, OpNumNotEqual) if a.small_number() == Some(0) => vec![Instr::op(Op0NotEqual)],
        (OpToAltStack, OpFromAltStack) => vec![],
        (_, OpAdd) if a.small_number() == Some(1) => vec![Instr::op(Op1Add)],
        (_, OpSub) if a.small_number() == Some(1) => vec![Instr::op(Op1Sub)],
        (_, OpRoll) => match a.small_number() {
            Some(0) => vec![],
            Some(1) => vec![Instr::op(OpSwap)],
            Some(2) => vec![Instr::op(OpRot)],
            _ => return None,
        },
        _ => return None,
    };
    Some(fused)
}

fn fuse_pairs(instrs: Vec<Instr>) -> (Vec<Instr>, bool) {
    let mut out: Vec<Instr> = Vec::with_capacity(instrs.len());
    let mut changed = false;
    for instr in instrs {
        // A size divided by one is the size: OP_SIZE pushes a valid number.
        // (`x.length` of a byte array is SIZE NIP 1 DIV.)
        if instr.opcode == OpDiv && out.last().and_then(Instr::small_number) == Some(1) {
            let n = out.len();
            let of_size = (n >= 2 && out[n - 2].opcode == OpSize) || (n >= 3 && out[n - 2].opcode == OpNip && out[n - 3].opcode == OpSize);
            if of_size {
                out.pop();
                changed = true;
                continue;
            }
        }
        // A pushed number times one is that number.
        if instr.opcode == OpMul && out.last().and_then(Instr::small_number) == Some(1) && out.len() >= 2 && number(&out[out.len() - 2]).is_some() {
            out.pop();
            changed = true;
            continue;
        }
        // Two pushes joined are one push of the joined bytes, where that fits
        // one push. (The constant parts of an address: 0x0000, OP_BLAKE2B,
        // 0x20 and the hash, OP_EQUAL.)
        if instr.opcode == OpCat && out.len() >= 2 {
            let n = out.len();
            if let (Some(a), Some(b)) = (out[n - 2].pushed(), out[n - 1].pushed())
                && a.len() + b.len() <= MAX_SCRIPT_ELEMENT_SIZE
            {
                let joined = push_of(&[a, b].concat());
                out.truncate(n - 2);
                out.push(joined);
                changed = true;
                continue;
            }
        }
        if let Some(last) = out.last()
            && let Some(fused) = fuse_pair(last, &instr)
        {
            out.pop();
            out.extend(fused);
            changed = true;
            continue;
        }
        out.push(instr);
    }
    (out, changed)
}

/// Whether an instruction leaves the VM's own true or false on top.
fn is_condition(instr: &Instr) -> bool {
    matches!(
        instr.opcode,
        OpEqual | OpNumEqual | OpNumNotEqual | OpLessThan | OpLessThanOrEqual | OpGreaterThan | OpGreaterThanOrEqual | OpBoolAnd | OpBoolOr
            | OpWithin
    )
}

/// The number a push of up to eight bytes holds, minimally encoded.
fn number(instr: &Instr) -> Option<i64> {
    let data = instr.pushed()?;
    let n = deserialize_i64(&data).ok()?;
    (serialize_i64(n, None).ok()?.as_slice() == data).then_some(n)
}

/// How an item is brought to the top at `at`: its depth, whether it stays where
/// it was, and the instructions read.
fn access(instrs: &[Instr], at: usize) -> Option<(i64, bool, usize)> {
    match instrs.get(at)?.opcode {
        OpDup => Some((0, true, 1)),
        OpOver => Some((1, true, 1)),
        OpSwap => Some((1, false, 1)),
        OpRot => Some((2, false, 1)),
        _ => {
            let n = instrs[at].small_number().filter(|n| *n >= 0)?;
            match instrs.get(at + 1)?.opcode {
                OpPick => Some((n, true, 2)),
                OpRoll => Some((n, false, 2)),
                _ => None,
            }
        }
    }
}

/// `n CMP VERIFY` at `at`: the least it lets through (the first of the two), or
/// one more than the most (the second).
fn bound(instrs: &[Instr], at: usize) -> Option<(Option<i64>, Option<i64>)> {
    if instrs.get(at + 2)?.opcode != OpVerify {
        return None;
    }
    let n = number(&instrs[at])?;
    match instrs[at + 1].opcode {
        OpGreaterThanOrEqual => Some((Some(n), None)),
        OpGreaterThan => Some((Some(n.checked_add(1)?), None)),
        OpLessThan => Some((None, Some(n))),
        OpLessThanOrEqual => Some((None, Some(n.checked_add(1)?))),
        _ => None,
    }
}

/// Two bounds of one item, one after the other, as one WITHIN. The first reads
/// a copy of the item, the second a copy or the item itself. A bound of a copy
/// followed by a WITHIN of the same item that holds as much is left out.
fn fuse_bounds(instrs: Vec<Instr>) -> Vec<Instr> {
    let mut out = Vec::with_capacity(instrs.len());
    let mut i = 0;
    while i < instrs.len() {
        let implied = (|| {
            let (depth, stays, n) = access(&instrs, i)?;
            let first = bound(&instrs, i + n)?;
            let at = i + n + 3;
            let n2 = match access(&instrs, at) {
                Some((d, _, n2)) if d == depth => n2,
                _ if depth == 0 => 0,
                _ => return None,
            };
            let (low, high) = (number(instrs.get(at + n2)?)?, number(instrs.get(at + n2 + 1)?)?);
            let within = instrs.get(at + n2 + 2)?.opcode == OpWithin && instrs.get(at + n2 + 3)?.opcode == OpVerify;
            let holds = match first {
                (Some(least), None) => low >= least,
                (None, Some(most)) => high <= most,
                _ => false,
            };
            (stays && within && holds).then_some(at)
        })();
        if let Some(at) = implied {
            i = at;
            continue;
        }
        let fused = (|| {
            let (depth, stays, n) = access(&instrs, i)?;
            let first = bound(&instrs, i + n)?;
            let second_at = i + n + 3;
            // The item is where it was. On top, it is read by the bound itself.
            let (n2, own) = match access(&instrs, second_at) {
                Some((d, _, n2)) if stays && d == depth => (n2, false),
                _ if stays && depth == 0 => (0, true),
                _ => return None,
            };
            let second = bound(&instrs, second_at + n2)?;
            let (low, high) = match (first, second) {
                ((Some(low), None), (None, Some(high))) | ((None, Some(high)), (Some(low), None)) => (low, high),
                _ => return None,
            };
            let push = |v: i64| {
                let mut builder = ScriptBuilder::new();
                builder.add_i64(v).ok()?;
                let raw = builder.drain();
                Some(Instr { opcode: raw[0], raw })
            };
            let mut run = if own { vec![] } else { instrs[second_at..second_at + n2].to_vec() };
            run.extend([push(low)?, push(high)?, Instr::op(OpWithin), Instr::op(OpVerify)]);
            let end = second_at + n2 + 3;
            (encoded_len(&run) < encoded_len(&instrs[i..end])).then_some((run, end))
        })();
        match fused {
            Some((run, end)) => {
                out.extend(run);
                i = end;
            }
            None => {
                out.push(instrs[i].clone());
                i += 1;
            }
        }
    }
    out
}

/// `0 x SUB` as `x NEGATE`, where x is an item of the stack, and `c NOT IF` as
/// `c NOTIF`, where c is the VM's own true or false.
fn fuse_runs(instrs: Vec<Instr>) -> Vec<Instr> {
    let mut out: Vec<Instr> = Vec::with_capacity(instrs.len());
    let mut i = 0;
    while i < instrs.len() {
        if instrs[i].small_number() == Some(0)
            && let Some((depth, stays, n)) = access(&instrs, i + 1)
            && depth >= 1
            && instrs.get(i + 1 + n).is_some_and(|instr| instr.opcode == OpSub)
        {
            if stays {
                out.extend(pick_instrs(depth - 1));
            } else if depth > 1 {
                out.push(push_of(&serialize_i64(depth - 1, None).expect("a depth")));
                out.push(Instr::op(OpRoll));
            }
            out.push(Instr::op(OpNegate));
            i += 2 + n;
            continue;
        }
        if instrs[i].opcode == OpNot && instrs.get(i + 1).is_some_and(|instr| instr.opcode == OpIf) && out.last().is_some_and(is_condition) {
            out.push(Instr::op(OpNotIf));
            i += 2;
            continue;
        }
        out.push(instrs[i].clone());
        i += 1;
    }
    out
}

/// The entrypoint's bytecode with every rewrite applied until none applies.
/// Bytecode that does not parse is returned as it is.
pub(super) fn optimize(bytecode: &[u8]) -> Vec<u8> {
    let Some(mut instrs) = parse(bytecode) else {
        return bytecode.to_vec();
    };
    loop {
        let before = encoded_len(&instrs);
        let (fused, _) = fuse_pairs(rewrite_copy_runs(instrs));
        instrs = fuse_bounds(fuse_runs(fused));
        if encoded_len(&instrs) >= before {
            break;
        }
    }
    instrs.into_iter().flat_map(|instr| instr.raw).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use kaspa_consensus_core::hashing::sighash::SigHashReusedValuesUnsync;
    use kaspa_consensus_core::tx::PopulatedTransaction;
    use kaspa_txscript::caches::Cache;
    use kaspa_txscript::{EngineFlags, TxScriptEngine};

    /// The stacks a script leaves, or its error, from items 1..=n pushed first.
    fn run(prefix_items: i64, script: &[u8]) -> Result<(Vec<Vec<u8>>, Vec<Vec<u8>>), String> {
        let mut builder = ScriptBuilder::new();
        for value in 1..=prefix_items {
            builder.add_data(&[value as u8; 3]).unwrap();
        }
        builder.add_ops(script).unwrap();
        let script = builder.drain();
        let reused = SigHashReusedValuesUnsync::new();
        let cache = Cache::new(16);
        TxScriptEngine::<PopulatedTransaction, SigHashReusedValuesUnsync>::from_script(&script, &reused, &cache, EngineFlags::default())
            .execute_and_return_stacks()
            .map(|stacks| {
                (
                    stacks.dstack.iter().map(|entry| entry.to_vec()).collect(),
                    stacks.astack.iter().map(|entry| entry.to_vec()).collect(),
                )
            })
            .map_err(|error| format!("{error:?}"))
    }

    fn same_effect(script: &[u8], items: i64) -> Vec<u8> {
        let optimized = optimize(script);
        assert_eq!(run(items, &optimized), run(items, script), "{script:02x?} -> {optimized:02x?}");
        optimized
    }

    #[test]
    fn over_over_is_2dup() {
        assert_eq!(same_effect(&[OpOver, OpOver], 4), vec![Op2Dup]);
    }

    #[test]
    fn a_pick_of_the_item_just_picked_is_dup() {
        assert_eq!(same_effect(&[Op5, OpPick, Op6, OpPick], 8), vec![Op5, OpPick, OpDup]);
        assert_eq!(same_effect(&[OpOver, Op2, OpPick], 4), vec![OpOver, OpDup]);
    }

    #[test]
    fn three_picks_of_the_top_three_are_3dup() {
        assert_eq!(same_effect(&[Op2, OpPick, Op2, OpPick, Op2, OpPick], 5), vec![Op3Dup]);
    }

    #[test]
    fn two_picks_of_depths_three_and_two_are_2over() {
        assert_eq!(same_effect(&[Op3, OpPick, Op3, OpPick], 5), vec![Op2Over]);
    }

    #[test]
    fn the_common_slice_of_eight_shrinks() {
        // OVER OVER 2 PICK 8 ADD SUBSTR: b.slice(at, at + 8) of the two items on top.
        let script = [OpOver, OpOver, Op2, OpPick, Op8, OpAdd];
        assert_eq!(same_effect(&script, 3), vec![Op2Dup, OpDup, Op8, OpAdd]);
    }

    #[test]
    fn a_copy_run_that_is_already_short_stays() {
        assert_eq!(same_effect(&[Op7, OpPick, Op3, OpPick], 9), vec![Op7, OpPick, Op3, OpPick]);
    }

    #[test]
    fn pairs_fuse() {
        assert_eq!(same_effect(&[OpDrop, OpDrop, OpDrop], 4), vec![Op2Drop, OpDrop]);
        assert_eq!(same_effect(&[OpSwap, OpDrop], 3), vec![OpNip]);
        assert_eq!(same_effect(&[OpToAltStack, OpFromAltStack], 2), Vec::<u8>::new());
        assert_eq!(same_effect(&[Op1, OpRoll, Op2, OpRoll, Op0, OpRoll], 4), vec![OpSwap, OpRot]);
        assert_eq!(same_effect(&[OpDup, OpEqual, OpVerify], 2), vec![OpDup, OpEqualVerify]);
        assert_eq!(same_effect(&[Op5, Op1, OpAdd, Op1, OpSub, Op5, OpNumEqual, OpVerify], 1), vec![Op5, Op1Add, Op1Sub, Op5, OpNumEqualVerify]);
    }

    #[test]
    fn pushes_joined_are_one_push() {
        // The constant head of an address around a hash on the stack: 0x0000 OP_BLAKE2B, then 0x20.
        let script = [0x02, 0x00, 0x00, 0x01, 0xaa, OpCat, 0x01, 0x20, OpCat, OpSwap, OpCat];
        assert_eq!(same_effect(&script, 1), vec![0x04, 0x00, 0x00, 0xaa, 0x20, OpSwap, OpCat]);
        // Small numbers are their bytes; an empty push joins to nothing.
        assert_eq!(same_effect(&[Op5, Op0, OpCat, Op1Negate, OpCat], 0), vec![0x02, 0x05, 0x81]);
        // One byte from 1 to 16 is pushed as OP_N, as the builder pushes it.
        assert_eq!(same_effect(&[Op0, Op7, OpCat], 0), vec![Op7]);
    }

    #[test]
    fn a_length_of_bytes_is_its_size() {
        // x.length: SIZE SWAP DROP 1 DIV.
        assert_eq!(same_effect(&[OpSize, OpSwap, OpDrop, Op1, OpDiv], 1), vec![OpSize, OpNip]);
        assert_eq!(same_effect(&[OpSize, Op1, OpDiv], 1), vec![OpSize]);
        // A division by one of anything else stays.
        assert_eq!(same_effect(&[OpDup, Op1, OpDiv], 0).len(), 3);
    }

    #[test]
    fn fused_verifies_fail_where_the_pairs_fail() {
        for script in [vec![Op1, Op2, OpEqual, OpVerify], vec![Op1, Op2, OpNumEqual, OpVerify]] {
            let optimized = optimize(&script);
            assert!(optimized.len() < script.len());
            assert!(run(0, &optimized).is_err());
            assert!(run(0, &script).is_err());
        }
        // Too wide a number fails ADD and 1ADD alike.
        let wide = [0x09, 1, 2, 3, 4, 5, 6, 7, 8, 9, Op1, OpAdd];
        assert_eq!(optimize(&wide).len(), wide.len() - 1);
        assert!(run(0, &optimize(&wide)).is_err());
        assert!(run(0, &wide).is_err());
    }

    /// A script of numbers and its rewrite: the same stacks, or both fail.
    fn same_on(numbers: &[i64], script: &[u8]) -> Vec<u8> {
        let optimized = optimize(script);
        let with = |script: &[u8]| {
            let mut builder = ScriptBuilder::new();
            for n in numbers {
                builder.add_i64(*n).unwrap();
            }
            builder.add_ops(script).unwrap();
            run(0, &builder.drain())
        };
        let (a, b) = (with(&optimized), with(script));
        assert_eq!(a.is_ok(), b.is_ok(), "{numbers:?} {script:02x?} -> {optimized:02x?}");
        if a.is_ok() {
            assert_eq!(a, b, "{numbers:?} {script:02x?} -> {optimized:02x?}");
        }
        optimized
    }

    #[test]
    fn two_bounds_of_an_item_are_one_within() {
        for x in -2..12 {
            // On top: a copy held to the least, the item to the most.
            let top = [OpDup, Op0, OpGreaterThanOrEqual, OpVerify, Op9, OpLessThanOrEqual, OpVerify];
            assert_eq!(same_on(&[7, x], &top), vec![Op0, Op10, OpWithin, OpVerify]);
            // Deeper, the item stays or is moved, and the most comes first.
            let kept = [Op2, OpPick, Op8, OpLessThan, OpVerify, Op2, OpPick, Op1, OpGreaterThan, OpVerify];
            assert_eq!(same_on(&[x, 1, 2], &kept), vec![Op2, OpPick, Op2, Op8, OpWithin, OpVerify]);
            let moved = [Op3, OpPick, Op1, OpGreaterThanOrEqual, OpVerify, Op3, OpRoll, Op8, OpLessThan, OpVerify];
            assert_eq!(same_on(&[x, 1, 2, 3], &moved), vec![Op3, OpRoll, Op1, Op8, OpWithin, OpVerify]);
            // Two leasts, or two items, are two checks.
            let leasts = [OpDup, Op0, OpGreaterThanOrEqual, OpVerify, Op1, OpGreaterThan, OpVerify];
            assert_eq!(same_on(&[x], &leasts).len(), leasts.len());
            let two = [OpOver, Op0, OpGreaterThanOrEqual, OpVerify, OpDup, Op8, OpLessThan, OpVerify];
            assert_eq!(same_on(&[x, 3], &two).len(), two.len());
        }
    }

    #[test]
    fn a_bound_a_within_holds_is_left_out() {
        for x in -2..12 {
            let kept = [OpDup, Op0, OpGreaterThanOrEqual, OpVerify, OpDup, Op0, Op9, OpWithin, OpVerify];
            assert_eq!(same_on(&[x], &kept), vec![OpDup, Op0, Op9, OpWithin, OpVerify]);
            let last = [Op2, OpPick, Op10, OpLessThan, OpVerify, Op2, OpRoll, Op0, Op9, OpWithin, OpVerify];
            assert_eq!(same_on(&[x, 1, 2], &last), vec![OpRot, Op0, Op9, OpWithin, OpVerify]);
            // One that holds more stays.
            let more = [OpDup, Op3, OpGreaterThanOrEqual, OpVerify, OpDup, Op0, Op9, OpWithin, OpVerify];
            assert_eq!(same_on(&[x], &more).len(), more.len());
        }
        assert_eq!(same_on(&[], &[0x01, 0x40, Op1, OpMul]), vec![0x01, 0x40]);
        assert_eq!(same_on(&[5], &[Op1, OpMul]).len(), 2);
    }

    #[test]
    fn nothing_and_not_have_their_own_forms() {
        for x in -1..3 {
            assert_eq!(same_on(&[x], &[Op0, OpNumEqual]), vec![OpNot]);
            assert_eq!(same_on(&[x], &[Op0, OpNumNotEqual]), vec![Op0NotEqual]);
            assert_eq!(same_on(&[x, 9], &[Op0, Op2, OpPick, OpSub]), vec![OpOver, OpNegate]);
            assert_eq!(same_on(&[x, 9], &[Op0, OpOver, OpSub]), vec![OpDup, OpNegate]);
            assert_eq!(same_on(&[x, 9], &[Op0, Op2, OpRoll, OpSub]), vec![OpSwap, OpNegate]);
            assert_eq!(same_on(&[x, 9], &[Op0, OpSwap, OpSub]), vec![OpNegate]);
            assert_eq!(same_on(&[1, x], &[Op1, OpNumEqual, OpNot, OpIf, Op1Add, OpEndIf]), vec![Op1, OpNumNotEqual, OpIf, Op1Add, OpEndIf]);
            assert_eq!(same_on(&[1, x], &[Op1, OpLessThan, OpNot, OpIf, Op1Add, OpEndIf]), vec![Op1, OpLessThan, OpNotIf, Op1Add, OpEndIf]);
            // Not of a number that no condition left stays.
            assert_eq!(same_on(&[1, x], &[OpNot, OpIf, Op1Add, OpEndIf]).len(), 4);
        }
        assert_eq!(same_on(&[4, 5], &[OpSwap, OpNip]), vec![OpDrop]);
    }

    #[test]
    fn pushes_are_not_read_as_opcodes() {
        // A push whose data holds the bytes of OVER OVER is left as it is.
        let script = [0x02, OpOver, OpOver, OpDrop, OpDrop];
        assert_eq!(same_effect(&script, 1), vec![0x02, OpOver, OpOver, Op2Drop]);
    }

    #[test]
    fn nothing_spans_a_branch() {
        let script = [OpDrop, OpIf, OpDrop, OpElse, OpDrop, OpEndIf, OpDrop];
        assert_eq!(optimize(&script), script.to_vec());
    }
}
