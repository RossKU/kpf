//! The pinned compiled scripts of token collateral on the form of both margins in the position, step T1
//! (`contracts/artifacts/token/`, written and checked by `kpf-artifacts`; docs/DESIGN-TOKEN-LIVE.md, 3 and "As built,
//! T1"): a list of their own, so that the built lists' pinned bytes do not move.
//!
//! Script sizes (compiled bytes, version 1), as pinned in contracts/artifacts/token/manifest.json: `KpfBiDepositToken`
//! 1,656, `KpfBiStateToken` 3,103, `KpfBiAnswerCloseToken` 5,689, `KpfBiAnswerPriceToken` 2,045, `KpfBiPayVaultNote`
//! 1,154 (13,647 in all; the paper's estimate 11,790, 19,098 at four times the new part). `token_engine.rs` holds
//! them to these numbers.

use std::collections::BTreeMap;
use std::sync::OnceLock;

use silverscript_abi::SilAbiArtifact;

/// The five, in the order a library's genesis writes them after a reserve on either side's: the deposit, the end's
/// statement, its two answers (the end and every point of a row of a token position), and the vault note's payment.
/// A library written before them has none: no position in it takes a token leg.
pub const TOKEN: [&str; 5] = ["KpfBiDepositToken", "KpfBiStateToken", "KpfBiAnswerCloseToken", "KpfBiAnswerPriceToken", "KpfBiPayVaultNote"];

const MANIFEST_JSON: &str = include_str!("../../../contracts/artifacts/token/manifest.json");
const TEXTS: [(&str, &str); 5] = [
    ("KpfBiDepositToken", include_str!("../../../contracts/artifacts/token/KpfBiDepositToken.json")),
    ("KpfBiStateToken", include_str!("../../../contracts/artifacts/token/KpfBiStateToken.json")),
    ("KpfBiAnswerCloseToken", include_str!("../../../contracts/artifacts/token/KpfBiAnswerCloseToken.json")),
    ("KpfBiAnswerPriceToken", include_str!("../../../contracts/artifacts/token/KpfBiAnswerPriceToken.json")),
    ("KpfBiPayVaultNote", include_str!("../../../contracts/artifacts/token/KpfBiPayVaultNote.json")),
];

pub fn manifest_text() -> &'static str {
    MANIFEST_JSON
}

/// (name, the artifact's text) of the five.
pub fn artifact_texts() -> &'static [(&'static str, &'static str)] {
    &TEXTS
}

fn bases() -> &'static BTreeMap<&'static str, SilAbiArtifact> {
    static A: OnceLock<BTreeMap<&'static str, SilAbiArtifact>> = OnceLock::new();
    A.get_or_init(|| TEXTS.iter().map(|(n, t)| (*n, serde_json::from_str(t).unwrap_or_else(|e| panic!("contracts/artifacts/token/{n}.json: {e}")))).collect())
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
    TOKEN.into_iter().find(|n| *n == name)
}
