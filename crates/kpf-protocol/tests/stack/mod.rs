//! What the engine's log says of a signed transaction: the most items the stacks held before an opcode, over its
//! inputs (the engine holds 244), as `bilateral_legs.rs` measures the scripts of two. A transaction of the reserve-backed
//! form spends one copy of a script beside objects whose own scripts hold few items, so the most is that script's.

use kpf_protocol::oracle_build::OSigned;

#[derive(Default)]
struct Log {
    part: Vec<u8>,
    deepest: usize,
}

impl std::io::Write for Log {
    fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
        self.part.extend_from_slice(b);
        while let Some(i) = self.part.iter().position(|c| *c == b'\n') {
            let line: Vec<u8> = self.part.drain(..=i).collect();
            self.deepest = self.deepest.max(String::from_utf8_lossy(&line).matches("\"0x").count());
        }
        Ok(b.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// The most items the stacks held at input `i`, and whether the input failed.
pub fn deepest_at(sg: &OSigned, i: usize) -> (bool, usize) {
    use kaspa_consensus_core::hashing::sighash::SigHashReusedValuesUnsync;
    use kaspa_txscript::{caches::Cache, covenants::CovenantsContext, EngineCtx, EngineFlags, TxScriptEngine};
    let populated = kaspa_consensus_core::tx::PopulatedTransaction::new(&sg.tx, sg.entries.clone());
    let cov = CovenantsContext::from_tx(&populated).expect("the covenant context");
    let reused = SigHashReusedValuesUnsync::new();
    let cache = Cache::new(10_000);
    let mut log = Log::default();
    let failed = {
        let mut vm = TxScriptEngine::from_transaction_input_with_script_units_limit(&populated, &sg.tx.inputs[i], i, &sg.entries[i], EngineCtx::new(&cache).with_reused(&reused).with_covenants_ctx(&cov), EngineFlags { sigop_script_units: 0u64.into() }, u64::MAX.into())
            .with_opcode_execution_log_buffer(&mut log);
        vm.execute().is_err()
    };
    (failed, log.deepest)
}

/// The most items the stacks held over the transaction's inputs; every input passes, and none holds 244.
pub fn deepest(what: &str, sg: &OSigned) -> usize {
    let most = (0..sg.tx.inputs.len()).map(|i| deepest_at(sg, i)).inspect(|(failed, _)| assert!(!failed, "{what}: an input fails")).map(|(_, d)| d).max().unwrap_or(0);
    assert!(most < 244, "{what}: the stack held {most} items (the engine holds 244)");
    println!("{what}: the stack held {most} items at the most (of 244), {} bytes", sg.mass.size);
    most
}
