//! The pinned compiled scripts of the hold of a statement that stands again (`contracts/artifacts/hold/`, written and
//! checked by `kpf-artifacts`), docs/DESIGN-STAKE-CAP.md (5 and "As built"): `KpfStmtHold`, the library's script that
//! freezes, voids and thaws such a statement, and `KpfStruck`, the committee's record of an emptied member that a void
//! reads (not a script of the library: an output under a committee's id, its script before and after its state the
//! build constants `STRUCK_PRE` and `STRUCK_SUF` of `KpfStmtHold`). A list of its own, so that the built lists' pinned
//! bytes do not move; a library of the live forms holds `KpfStmtHold` after the four of the silence
//! (`bilateral_build::bilateral_lib_names`): 91 names.

use std::collections::BTreeMap;
use std::sync::OnceLock;

use silverscript_abi::SilAbiArtifact;

/// The library's script of the hold, in the order a library's genesis writes it.
pub const HOLD: [&str; 1] = ["KpfStmtHold"];
/// The committee's record (decision 204), pinned beside it.
pub const STRUCK: &str = "KpfStruck";

const MANIFEST_JSON: &str = include_str!("../../../contracts/artifacts/hold/manifest.json");
const TEXTS: [(&str, &str); 2] = [("KpfStmtHold", include_str!("../../../contracts/artifacts/hold/KpfStmtHold.json")), ("KpfStruck", include_str!("../../../contracts/artifacts/hold/KpfStruck.json"))];

pub fn manifest_text() -> &'static str {
    MANIFEST_JSON
}

/// (name, the artifact's text) of each of the two.
pub fn artifact_texts() -> &'static [(&'static str, &'static str)] {
    &TEXTS
}

fn bases() -> &'static BTreeMap<&'static str, SilAbiArtifact> {
    static A: OnceLock<BTreeMap<&'static str, SilAbiArtifact>> = OnceLock::new();
    A.get_or_init(|| TEXTS.iter().map(|(n, t)| (*n, serde_json::from_str(t).unwrap_or_else(|e| panic!("contracts/artifacts/hold/{n}.json: {e}")))).collect())
}

/// The pinned artifact of one of them (its ABI encodes the signature script of an entry).
pub fn base(name: &str) -> Option<&'static SilAbiArtifact> {
    bases().get(name)
}

fn codes() -> &'static BTreeMap<&'static str, Vec<u8>> {
    static C: OnceLock<BTreeMap<&'static str, Vec<u8>>> = OnceLock::new();
    C.get_or_init(|| bases().iter().map(|(n, a)| (*n, a.contracts.values().next().expect("one contract").compiled.bytecode.clone())).collect())
}

/// The bytes of the library's script of the hold (`KpfStmtHold`); `None` of any other name, the record's too (its
/// script is the record's own: `struck_script`).
pub fn script(name: &str) -> Option<&'static [u8]> {
    if HOLD.contains(&name) {
        codes().get(name).map(|v| v.as_slice())
    } else {
        None
    }
}

/// The record's script before and after its state (`STRUCK_PRE`, `STRUCK_SUF`), from its pinned artifact.
pub fn struck_parts() -> &'static (Vec<u8>, Vec<u8>) {
    static P: OnceLock<(Vec<u8>, Vec<u8>)> = OnceLock::new();
    P.get_or_init(|| {
        let a = base(STRUCK).expect("the record's artifact");
        let c = &a.contracts.values().next().expect("one contract").compiled;
        let (pre, _, suf) = c.script_parts(&c.bytecode).expect("the record's state span");
        (pre.to_vec(), suf.to_vec())
    })
}

/// The record's state: `push(market) + push8(first) + push8(end)`.
pub fn struck_state(market: &[u8; 32], first: i64, end: i64) -> Vec<u8> {
    use crate::state::sm8;
    [&[0x20][..], &market[..], &[0x08], &sm8(first), &[0x08], &sm8(end)].concat()
}

/// The record's redeem script of a state.
pub fn struck_script(market: &[u8; 32], first: i64, end: i64) -> Vec<u8> {
    let (pre, suf) = struck_parts();
    [&pre[..], &struck_state(market, first, end), &suf[..]].concat()
}
