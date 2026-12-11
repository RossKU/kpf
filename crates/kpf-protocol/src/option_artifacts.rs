//! The pinned compiled scripts of options on the live forms (`contracts/artifacts/option/`, written and checked by
//! `kpf-artifacts`), step O1 of docs/DESIGN-OPTIONS.md: so far the match of a series' book, `KpfOrderMatchOption` (3.1;
//! "As built, O1"). A list of its own, so that the built lists' pinned bytes do not move. No library's genesis writes
//! them yet: an option position is not written on chain until the statement and its answers are built beside the match
//! (the tool refuses a series' order meanwhile).

use std::collections::BTreeMap;
use std::sync::OnceLock;

use silverscript_abi::SilAbiArtifact;

/// The scripts of options built so far, in the order a library's genesis is to write them.
pub const OPTION: [&str; 1] = ["KpfOrderMatchOption"];

const MANIFEST_JSON: &str = include_str!("../../../contracts/artifacts/option/manifest.json");
const TEXTS: [(&str, &str); 1] = [("KpfOrderMatchOption", include_str!("../../../contracts/artifacts/option/KpfOrderMatchOption.json"))];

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
