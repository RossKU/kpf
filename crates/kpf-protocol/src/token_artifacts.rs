//! The pinned compiled scripts of token collateral (`contracts/artifacts/token/`, written and checked by
//! `kpf-artifacts`): the five of the form of both margins in the position, step T1 (docs/DESIGN-TOKEN-LIVE.md, 3 and
//! "As built, T1"), the three of the 249 form, step T2 (4 and "As built, T2"), the two of a withdrawal of a token
//! position of both margins, step T3.1 ("T3 design" and "As built, T3"), and the hand-over of a token position of the
//! 249 form, step T3.3. A list of their own, so that the built lists' pinned bytes do not move.
//!
//! Script sizes (compiled bytes, version 1), as pinned in contracts/artifacts/token/manifest.json: `KpfBiDepositToken`
//! 1,656, `KpfBiStateToken` 3,103, `KpfBiAnswerCloseToken` 5,689, `KpfBiAnswerPriceToken` 2,045, `KpfBiPayVaultNote`
//! 1,154 (13,647 in all; the paper's estimate 11,790, 19,098 at four times the new part); `KpfBiDepositTokenBehind`
//! 1,753, `KpfBiStateTokenBehind` 2,519, `KpfBiAnswerCloseTokenBehind` 5,351 (9,623; the paper's 8,190, 12,930 at four
//! times); `KpfBiStateTokenWithdraw` 2,572, `KpfBiAnswerWithdrawToken` 4,948 (7,520; the paper's 6,400, 9,680 at four
//! times); `KpfBiHandOverTokenBehind` 933 (the paper's 1,900, 2,300). `auditTK1_token.rs`, `auditTK2_token.rs` and
//! `auditTK3_token.rs` hold them to these numbers.

use std::collections::BTreeMap;
use std::sync::OnceLock;

use silverscript_abi::SilAbiArtifact;

/// The five, in the order a library's genesis writes them after a reserve on either side's: the deposit, the end's
/// statement, its two answers (the end and every point of a row of a token position), and the vault note's payment.
/// A library written before them has none: no position in it takes a token leg.
pub const TOKEN: [&str; 5] = ["KpfBiDepositToken", "KpfBiStateToken", "KpfBiAnswerCloseToken", "KpfBiAnswerPriceToken", "KpfBiPayVaultNote"];

/// The three of the 249 form (step T2), after the five in a library's genesis: the deposit of a side in the position
/// facing a side behind, the end's statement and its answer. A library written before them (T1's, of 61) has none: no
/// position of 249 bytes in it takes a token leg.
pub const TOKEN_BEHIND: [&str; 3] = ["KpfBiDepositTokenBehind", "KpfBiStateTokenBehind", "KpfBiAnswerCloseTokenBehind"];

/// The two of a withdrawal of a token position of both margins (step T3.1, "T3 design" and "As built, T3"), after the
/// three in a library's genesis: the statement of kind 2 (a withdrawal, a mark, a part, the token leg leaving) and its
/// end's answer. A library written before them (T2's, of 64) has none: a token position in it is not withdrawn from.
pub const TOKEN_WITHDRAW: [&str; 2] = ["KpfBiStateTokenWithdraw", "KpfBiAnswerWithdrawToken"];

/// The hand-over of the side in the position of a token position of the 249 form, the token's side (step T3.3, "T3
/// design" and "As built, T3"), after the two. A library written before it (of 66) has it not: a token position of the
/// 249 form in it is not handed over.
pub const TOKEN_HAND: [&str; 1] = ["KpfBiHandOverTokenBehind"];

const MANIFEST_JSON: &str = include_str!("../../../contracts/artifacts/token/manifest.json");
const TEXTS: [(&str, &str); 11] = [
    ("KpfBiDepositToken", include_str!("../../../contracts/artifacts/token/KpfBiDepositToken.json")),
    ("KpfBiStateToken", include_str!("../../../contracts/artifacts/token/KpfBiStateToken.json")),
    ("KpfBiAnswerCloseToken", include_str!("../../../contracts/artifacts/token/KpfBiAnswerCloseToken.json")),
    ("KpfBiAnswerPriceToken", include_str!("../../../contracts/artifacts/token/KpfBiAnswerPriceToken.json")),
    ("KpfBiPayVaultNote", include_str!("../../../contracts/artifacts/token/KpfBiPayVaultNote.json")),
    ("KpfBiDepositTokenBehind", include_str!("../../../contracts/artifacts/token/KpfBiDepositTokenBehind.json")),
    ("KpfBiStateTokenBehind", include_str!("../../../contracts/artifacts/token/KpfBiStateTokenBehind.json")),
    ("KpfBiAnswerCloseTokenBehind", include_str!("../../../contracts/artifacts/token/KpfBiAnswerCloseTokenBehind.json")),
    ("KpfBiStateTokenWithdraw", include_str!("../../../contracts/artifacts/token/KpfBiStateTokenWithdraw.json")),
    ("KpfBiAnswerWithdrawToken", include_str!("../../../contracts/artifacts/token/KpfBiAnswerWithdrawToken.json")),
    ("KpfBiHandOverTokenBehind", include_str!("../../../contracts/artifacts/token/KpfBiHandOverTokenBehind.json")),
];

pub fn manifest_text() -> &'static str {
    MANIFEST_JSON
}

/// (name, the artifact's text) of the eleven.
pub fn artifact_texts() -> &'static [(&'static str, &'static str)] {
    &TEXTS
}

fn bases() -> &'static BTreeMap<&'static str, SilAbiArtifact> {
    static A: OnceLock<BTreeMap<&'static str, SilAbiArtifact>> = OnceLock::new();
    A.get_or_init(|| TEXTS.iter().map(|(n, t)| (*n, serde_json::from_str(t).unwrap_or_else(|e| panic!("contracts/artifacts/token/{n}.json: {e}")))).collect())
}

/// The pinned artifact of one of the eleven (its ABI encodes the signature script of an entry).
pub fn base(name: &str) -> Option<&'static SilAbiArtifact> {
    bases().get(name)
}

fn codes() -> &'static BTreeMap<&'static str, Vec<u8>> {
    static C: OnceLock<BTreeMap<&'static str, Vec<u8>>> = OnceLock::new();
    C.get_or_init(|| bases().iter().map(|(n, a)| (*n, a.contracts.values().next().expect("one contract").compiled.bytecode.clone())).collect())
}

/// The bytes of one of the eleven.
pub fn script(name: &str) -> Option<&'static [u8]> {
    codes().get(name).map(|v| v.as_slice())
}

/// The name of one of the eleven, as `&'static str`.
pub fn named(name: &str) -> Option<&'static str> {
    TOKEN.into_iter().chain(TOKEN_BEHIND).chain(TOKEN_WITHDRAW).chain(TOKEN_HAND).find(|n| *n == name)
}
