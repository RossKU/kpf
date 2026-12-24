//! The pinned compiled scripts of token collateral (`contracts/artifacts/token/`, written and checked by
//! `kpf-artifacts`): the four of the form of both margins in the position, step T1 (docs/DESIGN-TOKEN-LIVE.md, 3 and
//! "As built, T1"), the three of the 249 form, step T2 (4 and "As built, T2"), and the answer of what leaves a token
//! position going on, step T3.1 and the step of docs/DESIGN-H3-H4.md, 3. The statements of those and the two payments of
//! a vault are parts (`split`, contracts/artifacts/parts/). A list of their own, so that the built lists' pinned bytes do
//! not move. Sizes: contracts/artifacts/token/manifest.json and contracts/README.md; `auditTK1_token.rs`,
//! `auditTK2_token.rs` and `auditTK3_token.rs` hold them.

use std::collections::BTreeMap;
use std::sync::OnceLock;

use silverscript_abi::SilAbiArtifact;

/// The four, in the order a library's genesis writes them after a reserve on either side's: the deposit, the end's
/// statement and its two answers (the end and every point of a row of a token position). The vault's two payments are
/// parts of one source (`split::PARTS`), as are the statements after which a token position goes on.
pub const TOKEN: [&str; 4] = ["KpfBiDepositToken", "KpfBiStateToken", "KpfBiAnswerCloseToken", "KpfBiAnswerPriceToken"];

/// The three of the 249 form (step T2), after the five in a library's genesis: the deposit of a side in the position
/// facing a side behind, the end's statement and its answer. A library written before them (T1's, of 61) has none: no
/// position of 249 bytes in it takes a token leg.
pub const TOKEN_BEHIND: [&str; 3] = ["KpfBiDepositTokenBehind", "KpfBiStateTokenBehind", "KpfBiAnswerCloseTokenBehind"];

/// The end's answer of what leaves a token position of both margins going on, after the three in a library's genesis: a
/// withdrawal, a mark, a part, the token leg leaving (step T3.1) and a step (docs/DESIGN-H3-H4.md, 3).
pub const TOKEN_WITHDRAW: [&str; 1] = ["KpfBiAnswerWithdrawToken"];

const MANIFEST_JSON: &str = include_str!("../../../contracts/artifacts/token/manifest.json");
const TEXTS: [(&str, &str); 8] = [
    ("KpfBiDepositToken", include_str!("../../../contracts/artifacts/token/KpfBiDepositToken.json")),
    ("KpfBiStateToken", include_str!("../../../contracts/artifacts/token/KpfBiStateToken.json")),
    ("KpfBiAnswerCloseToken", include_str!("../../../contracts/artifacts/token/KpfBiAnswerCloseToken.json")),
    ("KpfBiAnswerPriceToken", include_str!("../../../contracts/artifacts/token/KpfBiAnswerPriceToken.json")),
    ("KpfBiDepositTokenBehind", include_str!("../../../contracts/artifacts/token/KpfBiDepositTokenBehind.json")),
    ("KpfBiStateTokenBehind", include_str!("../../../contracts/artifacts/token/KpfBiStateTokenBehind.json")),
    ("KpfBiAnswerCloseTokenBehind", include_str!("../../../contracts/artifacts/token/KpfBiAnswerCloseTokenBehind.json")),
    ("KpfBiAnswerWithdrawToken", include_str!("../../../contracts/artifacts/token/KpfBiAnswerWithdrawToken.json")),
];

pub fn manifest_text() -> &'static str {
    MANIFEST_JSON
}

/// (name, the artifact's text) of the eight.
pub fn artifact_texts() -> &'static [(&'static str, &'static str)] {
    &TEXTS
}

fn bases() -> &'static BTreeMap<&'static str, SilAbiArtifact> {
    static A: OnceLock<BTreeMap<&'static str, SilAbiArtifact>> = OnceLock::new();
    A.get_or_init(|| TEXTS.iter().map(|(n, t)| (*n, serde_json::from_str(t).unwrap_or_else(|e| panic!("contracts/artifacts/token/{n}.json: {e}")))).collect())
}

/// The pinned artifact of one of the eight (its ABI encodes the signature script of an entry).
pub fn base(name: &str) -> Option<&'static SilAbiArtifact> {
    bases().get(name)
}

fn codes() -> &'static BTreeMap<&'static str, Vec<u8>> {
    static C: OnceLock<BTreeMap<&'static str, Vec<u8>>> = OnceLock::new();
    C.get_or_init(|| bases().iter().map(|(n, a)| (*n, a.contracts.values().next().expect("one contract").compiled.bytecode.clone())).collect())
}

/// The bytes of one of the eight.
pub fn script(name: &str) -> Option<&'static [u8]> {
    codes().get(name).map(|v| v.as_slice())
}

/// The name of one of the eight, as `&'static str`.
pub fn named(name: &str) -> Option<&'static str> {
    TOKEN.into_iter().chain(TOKEN_BEHIND).chain(TOKEN_WITHDRAW).find(|n| *n == name)
}
