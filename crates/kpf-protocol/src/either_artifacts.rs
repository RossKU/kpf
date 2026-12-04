//! The pinned compiled scripts of a reserve on either side, the first piece (`contracts/artifacts/either/`, written and
//! checked by `kpf-artifacts`; docs/DESIGN-RESERVE-EITHER-SIDE.md, section 9): a list of their own.
//!
//! Script sizes (compiled bytes, version 1), as pinned: `KpfResOpenBilateral` 802, `KpfOrderPlaceBehind` 919,
//! `KpfOrderCancelBehind` 1,418, `KpfResTakeLeg` 2,427, `KpfOrderMatchBehind` 3,155, `KpfBiStateBehind` 1,688,
//! `KpfBiAnswerCloseBehind` 2,871, `KpfBiAnswerPriceBehind` 1,599, `KpfResApplyLeftBilateral` 2,660, `KpfResWithdrawBilateral` 1,855, `KpfBiDepositBehind` 589, `KpfBiCloseBothBehind` 776; of several legs
//! `KpfBiStateLegsBehind` 1,701, `KpfBiAnswerCloseLegsBehind` 2,961, `KpfBiAnswerPriceLegsBehind` 1,612,
//! `KpfBiCloseBothLegsBehind` 790, `KpfResApplyLeftManyBilateral` 3,599, `KpfBiMergeBehind` 2,902, `KpfBiNetBehind` 2,869; of the
//! holding fee `KpfResTakeLegFee` 2,575, `KpfOrderMatchBehindFee` 3,298, `KpfBiAnswerPriceHoldingFeeBehind` 1,636,
//! `KpfResApplyLeftFeeBilateral` 5,095, `KpfBiMergeHoldingFeeBehind` 3,061, `KpfBiNetHoldingFeeBehind` 4,545; of a
//! hand-over and an offered side `KpfResTakeHandOver` 2,465, `KpfBiHandOverBehind` 1,710, `KpfOfferTakeBehind` 2,033; of a reserve that
//! cannot pay in full `KpfResStateShortBilateral` 1,264, `KpfResCallCloseBehind` 4,952, `KpfResCallPayBilateral` 1,591.
//! `either_engine.rs` holds them to these numbers.

use std::collections::BTreeMap;
use std::sync::OnceLock;

use silverscript_abi::SilAbiArtifact;

/// The twenty-five, in the order a library's genesis writes them after the bilateral family's: the reserve, the order,
/// its cancel, the take (whose address the match holds), the match, the statement, its two answers, the payer, the
/// owner's withdrawal (a reserve of this form takes no statement), an addition, a close by both; then of several legs
/// the statement's, the two answers' and the close by both's twins, the payer of several legs, the merge and the net;
/// then of a holding fee (`FEE_TWINS_BEHIND`) the take (before the match that holds its address), the match, the price's
/// answer, the payer, the merge and the net; then the three of a hand-over and an offered side (`HAND_OVER_BEHIND`) and
/// the three of a reserve that cannot pay in full (`CALL_BEHIND`).
pub const EITHER: [&str; 31] = ["KpfResOpenBilateral", "KpfOrderPlaceBehind", "KpfOrderCancelBehind", "KpfResTakeLeg", "KpfOrderMatchBehind", "KpfBiStateBehind", "KpfBiAnswerCloseBehind", "KpfBiAnswerPriceBehind", "KpfResApplyLeftBilateral", "KpfResWithdrawBilateral", "KpfBiDepositBehind", "KpfBiCloseBothBehind", "KpfBiStateLegsBehind", "KpfBiAnswerCloseLegsBehind", "KpfBiAnswerPriceLegsBehind", "KpfBiCloseBothLegsBehind", "KpfResApplyLeftManyBilateral", "KpfBiMergeBehind", "KpfBiNetBehind", "KpfResTakeLegFee", "KpfOrderMatchBehindFee", "KpfBiAnswerPriceHoldingFeeBehind", "KpfResApplyLeftFeeBilateral", "KpfBiMergeHoldingFeeBehind", "KpfBiNetHoldingFeeBehind", "KpfResTakeHandOver", "KpfBiHandOverBehind", "KpfOfferTakeBehind", "KpfResStateShortBilateral", "KpfResCallCloseBehind", "KpfResCallPayBilateral"];

/// The six twins of a holding fee on this form (docs/DESIGN-RESERVE-EITHER-SIDE.md, "The holding fee"): a library of
/// 113 written before them has none, and its objects stay under it.
/// The three of a hand-over and an offered side on this form (docs/DESIGN-RESERVE-EITHER-SIDE.md, "A hand-over and an
/// offered side"): a library of 119 written before them has none, and its objects stay under it.
pub const HAND_OVER_BEHIND: [&str; 3] = ["KpfResTakeHandOver", "KpfBiHandOverBehind", "KpfOfferTakeBehind"];

/// The three of a reserve of this form that cannot pay in full (docs/DESIGN-RESERVE-EITHER-SIDE.md, "A reserve that
/// cannot pay in full"): the statement of a call, the call's close and its pay. A library of 122 written before them
/// has none, and its objects stay under it.
pub const CALL_BEHIND: [&str; 3] = ["KpfResStateShortBilateral", "KpfResCallCloseBehind", "KpfResCallPayBilateral"];

pub const FEE_TWINS_BEHIND: [&str; 6] = ["KpfResTakeLegFee", "KpfOrderMatchBehindFee", "KpfBiAnswerPriceHoldingFeeBehind", "KpfResApplyLeftFeeBilateral", "KpfBiMergeHoldingFeeBehind", "KpfBiNetHoldingFeeBehind"];

const MANIFEST_JSON: &str = include_str!("../../../contracts/artifacts/either/manifest.json");
const TEXTS: [(&str, &str); 31] = [
    ("KpfResOpenBilateral", include_str!("../../../contracts/artifacts/either/KpfResOpenBilateral.json")),
    ("KpfOrderPlaceBehind", include_str!("../../../contracts/artifacts/either/KpfOrderPlaceBehind.json")),
    ("KpfOrderCancelBehind", include_str!("../../../contracts/artifacts/either/KpfOrderCancelBehind.json")),
    ("KpfResTakeLeg", include_str!("../../../contracts/artifacts/either/KpfResTakeLeg.json")),
    ("KpfOrderMatchBehind", include_str!("../../../contracts/artifacts/either/KpfOrderMatchBehind.json")),
    ("KpfBiStateBehind", include_str!("../../../contracts/artifacts/either/KpfBiStateBehind.json")),
    ("KpfBiAnswerCloseBehind", include_str!("../../../contracts/artifacts/either/KpfBiAnswerCloseBehind.json")),
    ("KpfBiAnswerPriceBehind", include_str!("../../../contracts/artifacts/either/KpfBiAnswerPriceBehind.json")),
    ("KpfResApplyLeftBilateral", include_str!("../../../contracts/artifacts/either/KpfResApplyLeftBilateral.json")),
    ("KpfResWithdrawBilateral", include_str!("../../../contracts/artifacts/either/KpfResWithdrawBilateral.json")),
    ("KpfBiDepositBehind", include_str!("../../../contracts/artifacts/either/KpfBiDepositBehind.json")),
    ("KpfBiCloseBothBehind", include_str!("../../../contracts/artifacts/either/KpfBiCloseBothBehind.json")),
    ("KpfBiStateLegsBehind", include_str!("../../../contracts/artifacts/either/KpfBiStateLegsBehind.json")),
    ("KpfBiAnswerCloseLegsBehind", include_str!("../../../contracts/artifacts/either/KpfBiAnswerCloseLegsBehind.json")),
    ("KpfBiAnswerPriceLegsBehind", include_str!("../../../contracts/artifacts/either/KpfBiAnswerPriceLegsBehind.json")),
    ("KpfBiCloseBothLegsBehind", include_str!("../../../contracts/artifacts/either/KpfBiCloseBothLegsBehind.json")),
    ("KpfResApplyLeftManyBilateral", include_str!("../../../contracts/artifacts/either/KpfResApplyLeftManyBilateral.json")),
    ("KpfBiMergeBehind", include_str!("../../../contracts/artifacts/either/KpfBiMergeBehind.json")),
    ("KpfBiNetBehind", include_str!("../../../contracts/artifacts/either/KpfBiNetBehind.json")),
    ("KpfResTakeLegFee", include_str!("../../../contracts/artifacts/either/KpfResTakeLegFee.json")),
    ("KpfOrderMatchBehindFee", include_str!("../../../contracts/artifacts/either/KpfOrderMatchBehindFee.json")),
    ("KpfBiAnswerPriceHoldingFeeBehind", include_str!("../../../contracts/artifacts/either/KpfBiAnswerPriceHoldingFeeBehind.json")),
    ("KpfResApplyLeftFeeBilateral", include_str!("../../../contracts/artifacts/either/KpfResApplyLeftFeeBilateral.json")),
    ("KpfBiMergeHoldingFeeBehind", include_str!("../../../contracts/artifacts/either/KpfBiMergeHoldingFeeBehind.json")),
    ("KpfBiNetHoldingFeeBehind", include_str!("../../../contracts/artifacts/either/KpfBiNetHoldingFeeBehind.json")),
    ("KpfResTakeHandOver", include_str!("../../../contracts/artifacts/either/KpfResTakeHandOver.json")),
    ("KpfBiHandOverBehind", include_str!("../../../contracts/artifacts/either/KpfBiHandOverBehind.json")),
    ("KpfOfferTakeBehind", include_str!("../../../contracts/artifacts/either/KpfOfferTakeBehind.json")),
    ("KpfResStateShortBilateral", include_str!("../../../contracts/artifacts/either/KpfResStateShortBilateral.json")),
    ("KpfResCallCloseBehind", include_str!("../../../contracts/artifacts/either/KpfResCallCloseBehind.json")),
    ("KpfResCallPayBilateral", include_str!("../../../contracts/artifacts/either/KpfResCallPayBilateral.json")),
];

pub fn manifest_text() -> &'static str {
    MANIFEST_JSON
}

/// (name, the artifact's text) of the thirty-one.
pub fn artifact_texts() -> &'static [(&'static str, &'static str)] {
    &TEXTS
}

fn bases() -> &'static BTreeMap<&'static str, SilAbiArtifact> {
    static A: OnceLock<BTreeMap<&'static str, SilAbiArtifact>> = OnceLock::new();
    A.get_or_init(|| TEXTS.iter().map(|(n, t)| (*n, serde_json::from_str(t).unwrap_or_else(|e| panic!("contracts/artifacts/either/{n}.json: {e}")))).collect())
}

/// The pinned artifact of one of the nine (its ABI encodes the signature script of an entry).
pub fn base(name: &str) -> Option<&'static SilAbiArtifact> {
    bases().get(name)
}

fn codes() -> &'static BTreeMap<&'static str, Vec<u8>> {
    static C: OnceLock<BTreeMap<&'static str, Vec<u8>>> = OnceLock::new();
    C.get_or_init(|| bases().iter().map(|(n, a)| (*n, a.contracts.values().next().expect("one contract").compiled.bytecode.clone())).collect())
}

/// The bytes of one of the nine.
pub fn script(name: &str) -> Option<&'static [u8]> {
    codes().get(name).map(|v| v.as_slice())
}

/// The name of one of the nine, as `&'static str`.
pub fn named(name: &str) -> Option<&'static str> {
    EITHER.into_iter().find(|n| *n == name)
}
