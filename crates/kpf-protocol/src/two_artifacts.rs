//! The pinned compiled scripts of accounts of two, step 1 (`contracts/artifacts/two/`, written and checked by
//! `kpf-artifacts --features two`): a list of their own, in no library of the default build (review S1 of
//! docs/DESIGN-BILATERAL-STEP1.md). A library that holds them is the library of the default build and these five
//! (`two_build::two_lib_genesis`), for the engine only in step 1.
//!
//! Script sizes (compiled bytes, version 1), as pinned: `KpfTPlace2` 841, `KpfTMatch2` 2,996, `KpfTOff2` 1,370,
//! `KpfTAdd2` 549, `KpfTBoth2` 420 (the paper's estimates: 800, 2,900, 1,250, 650, 420). `two_library` holds them
//! to these numbers.

use std::collections::BTreeMap;
use std::sync::OnceLock;

use serde::Deserialize;
use silverscript_abi::SilAbiArtifact;

/// The five scripts, in the order a library's genesis writes them after the default library's.
pub const TWO: [&str; 5] = ["KpfTPlace2", "KpfTMatch2", "KpfTOff2", "KpfTAdd2", "KpfTBoth2"];

const MANIFEST_JSON: &str = include_str!("../../../contracts/artifacts/two/manifest.json");
const TEXTS: [(&str, &str); 5] = [
    ("KpfTPlace2", include_str!("../../../contracts/artifacts/two/KpfTPlace2.json")),
    ("KpfTMatch2", include_str!("../../../contracts/artifacts/two/KpfTMatch2.json")),
    ("KpfTOff2", include_str!("../../../contracts/artifacts/two/KpfTOff2.json")),
    ("KpfTAdd2", include_str!("../../../contracts/artifacts/two/KpfTAdd2.json")),
    ("KpfTBoth2", include_str!("../../../contracts/artifacts/two/KpfTBoth2.json")),
];

#[derive(Clone, Debug, Deserialize)]
pub struct TwoContract {
    pub source: String,
    pub source_sha256: String,
    pub artifact: String,
    pub artifact_sha256: String,
    pub script_len: usize,
}

#[derive(Clone, Debug, Deserialize)]
pub struct TwoManifest {
    pub format: String,
    pub compiler: String,
    pub contracts: BTreeMap<String, TwoContract>,
}

pub fn manifest() -> &'static TwoManifest {
    static M: OnceLock<TwoManifest> = OnceLock::new();
    M.get_or_init(|| serde_json::from_str(MANIFEST_JSON).expect("contracts/artifacts/two/manifest.json"))
}

pub fn manifest_text() -> &'static str {
    MANIFEST_JSON
}

/// (name, the artifact's text) of the five.
pub fn artifact_texts() -> &'static [(&'static str, &'static str)] {
    &TEXTS
}

fn bases() -> &'static BTreeMap<&'static str, SilAbiArtifact> {
    static A: OnceLock<BTreeMap<&'static str, SilAbiArtifact>> = OnceLock::new();
    A.get_or_init(|| TEXTS.iter().map(|(n, t)| (*n, serde_json::from_str(t).unwrap_or_else(|e| panic!("contracts/artifacts/two/{n}.json: {e}")))).collect())
}

/// The pinned artifact of one of the five (its ABI encodes the signature script of an entry).
pub fn base(name: &str) -> Option<&'static SilAbiArtifact> {
    bases().get(name)
}

fn codes() -> &'static BTreeMap<&'static str, Vec<u8>> {
    static C: OnceLock<BTreeMap<&'static str, Vec<u8>>> = OnceLock::new();
    C.get_or_init(|| bases().iter().map(|(n, a)| (*n, a.contracts.values().next().expect("one contract").compiled.bytecode.clone())).collect())
}

/// The bytes of one of the five.
pub fn script(name: &str) -> Option<&'static [u8]> {
    codes().get(name).map(|v| v.as_slice())
}

/// The name of one of the five, as `&'static str`.
pub fn named(name: &str) -> Option<&'static str> {
    TWO.into_iter().find(|n| *n == name)
}
