//! The pinned compiled scripts of the committee's silence on the live forms (`contracts/artifacts/silence/`, written
//! and checked by `kpf-artifacts`), docs/DESIGN-SILENCE.md (7.1 and "As built"): the statement of no price on a position
//! of both margins (`KpfBiStateNoPrice`), on a position of 249 bytes of futures or a token leg
//! (`KpfBiStateNoPriceBehind`) and of one option leg (`KpfBiStateNoPriceOptionBehind`; the paper's one script of the 249
//! form split by its cell, review S9), and its answer by a price (`KpfBiAnswerNoPrice`). A list of its own, so that the
//! built lists' pinned bytes do not move; a library of the live forms holds them after the three of O3b
//! (`bilateral_build::bilateral_lib_names`): 90 names.

use std::collections::BTreeMap;
use std::sync::OnceLock;

use silverscript_abi::SilAbiArtifact;

/// The four, in the order a library's genesis writes them.
pub const SILENCE: [&str; 4] = ["KpfBiStateNoPrice", "KpfBiStateNoPriceBehind", "KpfBiStateNoPriceOptionBehind", "KpfBiAnswerNoPrice"];

const MANIFEST_JSON: &str = include_str!("../../../contracts/artifacts/silence/manifest.json");
const TEXTS: [(&str, &str); 4] = [
    ("KpfBiStateNoPrice", include_str!("../../../contracts/artifacts/silence/KpfBiStateNoPrice.json")),
    ("KpfBiStateNoPriceBehind", include_str!("../../../contracts/artifacts/silence/KpfBiStateNoPriceBehind.json")),
    ("KpfBiStateNoPriceOptionBehind", include_str!("../../../contracts/artifacts/silence/KpfBiStateNoPriceOptionBehind.json")),
    ("KpfBiAnswerNoPrice", include_str!("../../../contracts/artifacts/silence/KpfBiAnswerNoPrice.json")),
];

pub fn manifest_text() -> &'static str {
    MANIFEST_JSON
}

/// (name, the artifact's text) of each of the four.
pub fn artifact_texts() -> &'static [(&'static str, &'static str)] {
    &TEXTS
}

fn bases() -> &'static BTreeMap<&'static str, SilAbiArtifact> {
    static A: OnceLock<BTreeMap<&'static str, SilAbiArtifact>> = OnceLock::new();
    A.get_or_init(|| TEXTS.iter().map(|(n, t)| (*n, serde_json::from_str(t).unwrap_or_else(|e| panic!("contracts/artifacts/silence/{n}.json: {e}")))).collect())
}

/// The pinned artifact of one of them (its ABI encodes the signature script of an entry).
pub fn base(name: &str) -> Option<&'static SilAbiArtifact> {
    bases().get(name)
}

fn codes() -> &'static BTreeMap<&'static str, Vec<u8>> {
    static C: OnceLock<BTreeMap<&'static str, Vec<u8>>> = OnceLock::new();
    C.get_or_init(|| bases().iter().map(|(n, a)| (*n, a.contracts.values().next().expect("one contract").compiled.bytecode.clone())).collect())
}

/// The bytes of one of them.
pub fn script(name: &str) -> Option<&'static [u8]> {
    codes().get(name).map(|v| v.as_slice())
}
