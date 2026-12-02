//! The pinned compiled scripts of bilateral positions, steps 1 and 2 and several legs (`contracts/artifacts/two/`, written
//! and checked by `kpf-artifacts --features bilateral`): a list of their own, in no library of the default build (review S1
//! of docs/DESIGN-BILATERAL-STEP1.md). A library that holds them is the library of the default build and these twelve
//! (`bilateral_build::bilateral_lib_genesis`): 87 scripts, on testnet-10 alone (docs/DESIGN-STEP2-LEGS.md, its last section: one
//! library as the testnet's expedient).
//!
//! Script sizes (compiled bytes, version 1), as pinned: `KpfTPlace2` 854 (842 before its ways 11 and 12),
//! `KpfTMatch2` 3,061 (2,996 before the mark and the least dispute period), `KpfTOff2` 1,370, `KpfTAdd2` 549,
//! `KpfTBoth2` 420; step 2's `KpfTChange2` 1,919 (1,960 before the bond's floor of the stater's counter margin, a withdrawal that
//! names no leg and the odd time), `KpfTStepEnd2` 2,189 (1,979 before the count of rows and the other side's step),
//! `KpfTStepLiq2` 3,298 (2,412 before an end of n legs and the fee of the largest leg), `KpfTStepPrice2` 1,599,
//! `KpfTPass2` 701 (678 before it kept the parity of the side's time); several legs' `KpfTGather2` 2,331 and `KpfTNet2`
//! 3,613 (the paper's estimates: 3,000 and 2,700). `bilateral_library`, `two2_library` and `two3_library` hold them to these
//! numbers.

use std::collections::BTreeMap;
use std::sync::OnceLock;

use serde::Deserialize;
use silverscript_abi::SilAbiArtifact;

/// The twelve scripts, in the order a library's genesis writes them after the default library's: step 1's five, then
/// step 2's five (docs/DESIGN-BILATERAL-STEP2.md 0, with its section 10: no `KpfTOver2`), then the two of several legs
/// (docs/DESIGN-STEP2-LEGS.md 0).
pub const BILATERAL: [&str; 12] = ["KpfTPlace2", "KpfTMatch2", "KpfTOff2", "KpfTAdd2", "KpfTBoth2", "KpfTChange2", "KpfTStepEnd2", "KpfTStepLiq2", "KpfTStepPrice2", "KpfTPass2", "KpfTGather2", "KpfTNet2"];

const MANIFEST_JSON: &str = include_str!("../../../contracts/artifacts/two/manifest.json");
const TEXTS: [(&str, &str); 12] = [
    ("KpfTPlace2", include_str!("../../../contracts/artifacts/two/KpfTPlace2.json")),
    ("KpfTMatch2", include_str!("../../../contracts/artifacts/two/KpfTMatch2.json")),
    ("KpfTOff2", include_str!("../../../contracts/artifacts/two/KpfTOff2.json")),
    ("KpfTAdd2", include_str!("../../../contracts/artifacts/two/KpfTAdd2.json")),
    ("KpfTBoth2", include_str!("../../../contracts/artifacts/two/KpfTBoth2.json")),
    ("KpfTChange2", include_str!("../../../contracts/artifacts/two/KpfTChange2.json")),
    ("KpfTStepEnd2", include_str!("../../../contracts/artifacts/two/KpfTStepEnd2.json")),
    ("KpfTStepLiq2", include_str!("../../../contracts/artifacts/two/KpfTStepLiq2.json")),
    ("KpfTStepPrice2", include_str!("../../../contracts/artifacts/two/KpfTStepPrice2.json")),
    ("KpfTPass2", include_str!("../../../contracts/artifacts/two/KpfTPass2.json")),
    ("KpfTGather2", include_str!("../../../contracts/artifacts/two/KpfTGather2.json")),
    ("KpfTNet2", include_str!("../../../contracts/artifacts/two/KpfTNet2.json")),
];

#[derive(Clone, Debug, Deserialize)]
pub struct BilateralContract {
    pub source: String,
    pub source_sha256: String,
    pub artifact: String,
    pub artifact_sha256: String,
    pub script_len: usize,
}

#[derive(Clone, Debug, Deserialize)]
pub struct BilateralManifest {
    pub format: String,
    pub compiler: String,
    pub contracts: BTreeMap<String, BilateralContract>,
}

pub fn manifest() -> &'static BilateralManifest {
    static M: OnceLock<BilateralManifest> = OnceLock::new();
    M.get_or_init(|| serde_json::from_str(MANIFEST_JSON).expect("contracts/artifacts/two/manifest.json"))
}

pub fn manifest_text() -> &'static str {
    MANIFEST_JSON
}

/// (name, the artifact's text) of the twelve.
pub fn artifact_texts() -> &'static [(&'static str, &'static str)] {
    &TEXTS
}

fn bases() -> &'static BTreeMap<&'static str, SilAbiArtifact> {
    static A: OnceLock<BTreeMap<&'static str, SilAbiArtifact>> = OnceLock::new();
    A.get_or_init(|| TEXTS.iter().map(|(n, t)| (*n, serde_json::from_str(t).unwrap_or_else(|e| panic!("contracts/artifacts/two/{n}.json: {e}")))).collect())
}

/// The pinned artifact of one of the twelve (its ABI encodes the signature script of an entry).
pub fn base(name: &str) -> Option<&'static SilAbiArtifact> {
    bases().get(name)
}

fn codes() -> &'static BTreeMap<&'static str, Vec<u8>> {
    static C: OnceLock<BTreeMap<&'static str, Vec<u8>>> = OnceLock::new();
    C.get_or_init(|| bases().iter().map(|(n, a)| (*n, a.contracts.values().next().expect("one contract").compiled.bytecode.clone())).collect())
}

/// The bytes of one of the twelve.
pub fn script(name: &str) -> Option<&'static [u8]> {
    codes().get(name).map(|v| v.as_slice())
}

/// The name of one of the twelve, as `&'static str`.
pub fn named(name: &str) -> Option<&'static str> {
    BILATERAL.into_iter().find(|n| *n == name)
}
