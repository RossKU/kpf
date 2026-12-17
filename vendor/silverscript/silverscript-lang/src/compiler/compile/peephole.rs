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

/// The entrypoint's bytecode with every rewrite applied until none applies.
/// Bytecode that does not parse is returned as it is.
pub(super) fn optimize(bytecode: &[u8]) -> Vec<u8> {
    let Some(mut instrs) = parse(bytecode) else {
        return bytecode.to_vec();
    };
    loop {
        let before = encoded_len(&instrs);
        let (fused, _) = fuse_pairs(rewrite_copy_runs(instrs));
        instrs = fused;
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
