//! The pinned compiled scripts of options on the live forms (`contracts/artifacts/option/`, written and checked by
//! `kpf-artifacts`), step O1 of docs/DESIGN-OPTIONS.md (3.1; "As built, O1"): the match of a series' book
//! (`KpfOrderMatchOption`), the statement on an option position (`KpfBiStateOption`), its row and price answers
//! (`KpfBiAnswerRowOption`, `KpfBiAnswerPriceOption`), the companion that computes the risk number R
//! (`KpfBiRiskOption`) and the two ends that read it (`KpfBiAnswerCloseOption`, `KpfBiAnswerWithdrawOption`). A list of
//! its own, so that the built lists' pinned bytes do not move; a library of the live forms holds them after the token
//! scripts (`bilateral_build::bilateral_lib_names`).

use std::collections::BTreeMap;
use std::sync::OnceLock;

use silverscript_abi::SilAbiArtifact;

/// The seven scripts of options, in the order a library's genesis writes them.
pub const OPTION: [&str; 7] = ["KpfOrderMatchOption", "KpfBiStateOption", "KpfBiAnswerRowOption", "KpfBiAnswerPriceOption", "KpfBiRiskOption", "KpfBiAnswerCloseOption", "KpfBiAnswerWithdrawOption"];

const MANIFEST_JSON: &str = include_str!("../../../contracts/artifacts/option/manifest.json");
const TEXTS: [(&str, &str); 7] = [
    ("KpfOrderMatchOption", include_str!("../../../contracts/artifacts/option/KpfOrderMatchOption.json")),
    ("KpfBiStateOption", include_str!("../../../contracts/artifacts/option/KpfBiStateOption.json")),
    ("KpfBiAnswerRowOption", include_str!("../../../contracts/artifacts/option/KpfBiAnswerRowOption.json")),
    ("KpfBiAnswerPriceOption", include_str!("../../../contracts/artifacts/option/KpfBiAnswerPriceOption.json")),
    ("KpfBiRiskOption", include_str!("../../../contracts/artifacts/option/KpfBiRiskOption.json")),
    ("KpfBiAnswerCloseOption", include_str!("../../../contracts/artifacts/option/KpfBiAnswerCloseOption.json")),
    ("KpfBiAnswerWithdrawOption", include_str!("../../../contracts/artifacts/option/KpfBiAnswerWithdrawOption.json")),
];

pub fn manifest_text() -> &'static str {
    MANIFEST_JSON
}

/// (name, the artifact's text) of each.
pub fn artifact_texts() -> &'static [(&'static str, &'static str)] {
    &TEXTS
}

fn bases() -> &'static BTreeMap<&'static str, SilAbiArtifact> {
    static A: OnceLock<BTreeMap<&'static str, SilAbiArtifact>> = OnceLock::new();
    A.get_or_init(|| TEXTS.iter().map(|(n, t)| (*n, serde_json::from_str(t).unwrap_or_else(|e| panic!("contracts/artifacts/option/{n}.json: {e}")))).collect())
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

/// The name of one of them, as `&'static str`.
pub fn named(name: &str) -> Option<&'static str> {
    OPTION.into_iter().find(|n| *n == name)
}
