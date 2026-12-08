//! The pinned compiled scripts of the 171-byte family (`contracts/legacy/artifacts/backed/`, written and checked by
//! `kpf-artifacts`; their sources in `contracts/legacy/backed/`): a position with one side behind a reserve, side A
//! fixed as the side in the position and side B as the side behind (a reserve-backed position), its reserve, its
//! notes, its bids and offers, its calls, its options, token legs, marks and parts. The founder moved the family to
//! `contracts/legacy/` on 7 December 2026, ahead of porting its features to the form of 249 bytes (docs/PRINCIPLES.md;
//! docs/DESIGN-RESERVE-SOUND.md, "As built, the 171 family to legacy"). No command of the tool makes or works one of
//! its objects.
//!
//! Their bytes are still read: a library of the live forms written before 8 December 2026
//! (`bilateral_build::bilateral_lib_names_before`) holds them among the 75 scripts before the bilateral family's, and a
//! library is its genesis, so such a library reads as it did. The library that `library create --form bilateral`
//! writes since holds none of them (`bilateral_build::bilateral_lib_names`).

use std::collections::BTreeMap;
use std::sync::OnceLock;

use serde::Deserialize;

/// The fifty-seven, in the order a library's genesis writes them among the 75 (`thin_artifacts::SCRIPTS`).
pub const BACKED: [&str; 57] = ["KpfResOpen", "KpfBackedOpen", "KpfBackedHandOver", "KpfBackedMerge", "KpfBackedCloseEmpty", "KpfResAnswerWithdraw", "KpfResAnswerRow", "KpfResAnswerCall", "KpfResCallClose", "KpfResCallPay", "KpfResCallVoidOpenLeg", "KpfResAnswerPrice", "KpfResVoidWithdrawByNote", "KpfResApplyLeft", "KpfResApplyLeftCalled", "KpfResPayIou", "KpfResApplyLeftMany", "KpfResApplyLeftManyCalled", "KpfResVoidLeft", "KpfBackedAnswerRow", "KpfBackedAnswerWithdrawClose", "KpfBackedAnswerSplit", "KpfBackedAnswerMark", "KpfBackedAnswerTokenOut", "KpfBackedPayOwed", "KpfBackedDepositToken", "KpfBackedPayVaultNote", "KpfResApplyMark", "KpfResApplyMarkCalled", "KpfBackedOpenLeg", "KpfBackedAnswerOpenLeg", "KpfBackedCancelLeg", "KpfResVoidWithdrawByOpenLeg", "KpfResPutRowOption", "KpfResRemoveRowOption", "KpfResAnswerRowOption", "KpfBackedOpenLegOption", "KpfResApplyLeftOption", "KpfResApplyLeftManyOption", "KpfResApplyLeftOptionCalled", "KpfResApplyLeftManyOptionCalled", "KpfResVoidLeftOption", "KpfResWriteExpiry", "KpfBackedExpireLeg", "KpfOfferPlace", "KpfBidPlace", "KpfBackedNet", "KpfResCallCloseOneLeg", "KpfBidMatch", "KpfBidMatchPart", "KpfOfferTake", "KpfOfferTakePart", "KpfOfferCancel", "KpfBidHit", "KpfBidHitPart", "KpfBidCancel", "KpfBidHitOffered"];

const MANIFEST_JSON: &str = include_str!("../../../contracts/legacy/artifacts/backed/manifest.json");
const TEXTS: [(&str, &str); 57] = [
    ("KpfResOpen", include_str!("../../../contracts/legacy/artifacts/backed/KpfResOpen.json")),
    ("KpfBackedOpen", include_str!("../../../contracts/legacy/artifacts/backed/KpfBackedOpen.json")),
    ("KpfBackedHandOver", include_str!("../../../contracts/legacy/artifacts/backed/KpfBackedHandOver.json")),
    ("KpfBackedMerge", include_str!("../../../contracts/legacy/artifacts/backed/KpfBackedMerge.json")),
    ("KpfBackedCloseEmpty", include_str!("../../../contracts/legacy/artifacts/backed/KpfBackedCloseEmpty.json")),
    ("KpfResAnswerWithdraw", include_str!("../../../contracts/legacy/artifacts/backed/KpfResAnswerWithdraw.json")),
    ("KpfResAnswerRow", include_str!("../../../contracts/legacy/artifacts/backed/KpfResAnswerRow.json")),
    ("KpfResAnswerCall", include_str!("../../../contracts/legacy/artifacts/backed/KpfResAnswerCall.json")),
    ("KpfResCallClose", include_str!("../../../contracts/legacy/artifacts/backed/KpfResCallClose.json")),
    ("KpfResCallPay", include_str!("../../../contracts/legacy/artifacts/backed/KpfResCallPay.json")),
    ("KpfResCallVoidOpenLeg", include_str!("../../../contracts/legacy/artifacts/backed/KpfResCallVoidOpenLeg.json")),
    ("KpfResAnswerPrice", include_str!("../../../contracts/legacy/artifacts/backed/KpfResAnswerPrice.json")),
    ("KpfResVoidWithdrawByNote", include_str!("../../../contracts/legacy/artifacts/backed/KpfResVoidWithdrawByNote.json")),
    ("KpfResApplyLeft", include_str!("../../../contracts/legacy/artifacts/backed/KpfResApplyLeft.json")),
    ("KpfResApplyLeftCalled", include_str!("../../../contracts/legacy/artifacts/backed/KpfResApplyLeftCalled.json")),
    ("KpfResPayIou", include_str!("../../../contracts/legacy/artifacts/backed/KpfResPayIou.json")),
    ("KpfResApplyLeftMany", include_str!("../../../contracts/legacy/artifacts/backed/KpfResApplyLeftMany.json")),
    ("KpfResApplyLeftManyCalled", include_str!("../../../contracts/legacy/artifacts/backed/KpfResApplyLeftManyCalled.json")),
    ("KpfResVoidLeft", include_str!("../../../contracts/legacy/artifacts/backed/KpfResVoidLeft.json")),
    ("KpfBackedAnswerRow", include_str!("../../../contracts/legacy/artifacts/backed/KpfBackedAnswerRow.json")),
    ("KpfBackedAnswerWithdrawClose", include_str!("../../../contracts/legacy/artifacts/backed/KpfBackedAnswerWithdrawClose.json")),
    ("KpfBackedAnswerSplit", include_str!("../../../contracts/legacy/artifacts/backed/KpfBackedAnswerSplit.json")),
    ("KpfBackedAnswerMark", include_str!("../../../contracts/legacy/artifacts/backed/KpfBackedAnswerMark.json")),
    ("KpfBackedAnswerTokenOut", include_str!("../../../contracts/legacy/artifacts/backed/KpfBackedAnswerTokenOut.json")),
    ("KpfBackedPayOwed", include_str!("../../../contracts/legacy/artifacts/backed/KpfBackedPayOwed.json")),
    ("KpfBackedDepositToken", include_str!("../../../contracts/legacy/artifacts/backed/KpfBackedDepositToken.json")),
    ("KpfBackedPayVaultNote", include_str!("../../../contracts/legacy/artifacts/backed/KpfBackedPayVaultNote.json")),
    ("KpfResApplyMark", include_str!("../../../contracts/legacy/artifacts/backed/KpfResApplyMark.json")),
    ("KpfResApplyMarkCalled", include_str!("../../../contracts/legacy/artifacts/backed/KpfResApplyMarkCalled.json")),
    ("KpfBackedOpenLeg", include_str!("../../../contracts/legacy/artifacts/backed/KpfBackedOpenLeg.json")),
    ("KpfBackedAnswerOpenLeg", include_str!("../../../contracts/legacy/artifacts/backed/KpfBackedAnswerOpenLeg.json")),
    ("KpfBackedCancelLeg", include_str!("../../../contracts/legacy/artifacts/backed/KpfBackedCancelLeg.json")),
    ("KpfResVoidWithdrawByOpenLeg", include_str!("../../../contracts/legacy/artifacts/backed/KpfResVoidWithdrawByOpenLeg.json")),
    ("KpfResPutRowOption", include_str!("../../../contracts/legacy/artifacts/backed/KpfResPutRowOption.json")),
    ("KpfResRemoveRowOption", include_str!("../../../contracts/legacy/artifacts/backed/KpfResRemoveRowOption.json")),
    ("KpfResAnswerRowOption", include_str!("../../../contracts/legacy/artifacts/backed/KpfResAnswerRowOption.json")),
    ("KpfBackedOpenLegOption", include_str!("../../../contracts/legacy/artifacts/backed/KpfBackedOpenLegOption.json")),
    ("KpfResApplyLeftOption", include_str!("../../../contracts/legacy/artifacts/backed/KpfResApplyLeftOption.json")),
    ("KpfResApplyLeftManyOption", include_str!("../../../contracts/legacy/artifacts/backed/KpfResApplyLeftManyOption.json")),
    ("KpfResApplyLeftOptionCalled", include_str!("../../../contracts/legacy/artifacts/backed/KpfResApplyLeftOptionCalled.json")),
    ("KpfResApplyLeftManyOptionCalled", include_str!("../../../contracts/legacy/artifacts/backed/KpfResApplyLeftManyOptionCalled.json")),
    ("KpfResVoidLeftOption", include_str!("../../../contracts/legacy/artifacts/backed/KpfResVoidLeftOption.json")),
    ("KpfResWriteExpiry", include_str!("../../../contracts/legacy/artifacts/backed/KpfResWriteExpiry.json")),
    ("KpfBackedExpireLeg", include_str!("../../../contracts/legacy/artifacts/backed/KpfBackedExpireLeg.json")),
    ("KpfOfferPlace", include_str!("../../../contracts/legacy/artifacts/backed/KpfOfferPlace.json")),
    ("KpfBidPlace", include_str!("../../../contracts/legacy/artifacts/backed/KpfBidPlace.json")),
    ("KpfBackedNet", include_str!("../../../contracts/legacy/artifacts/backed/KpfBackedNet.json")),
    ("KpfResCallCloseOneLeg", include_str!("../../../contracts/legacy/artifacts/backed/KpfResCallCloseOneLeg.json")),
    ("KpfBidMatch", include_str!("../../../contracts/legacy/artifacts/backed/KpfBidMatch.json")),
    ("KpfBidMatchPart", include_str!("../../../contracts/legacy/artifacts/backed/KpfBidMatchPart.json")),
    ("KpfOfferTake", include_str!("../../../contracts/legacy/artifacts/backed/KpfOfferTake.json")),
    ("KpfOfferTakePart", include_str!("../../../contracts/legacy/artifacts/backed/KpfOfferTakePart.json")),
    ("KpfOfferCancel", include_str!("../../../contracts/legacy/artifacts/backed/KpfOfferCancel.json")),
    ("KpfBidHit", include_str!("../../../contracts/legacy/artifacts/backed/KpfBidHit.json")),
    ("KpfBidHitPart", include_str!("../../../contracts/legacy/artifacts/backed/KpfBidHitPart.json")),
    ("KpfBidCancel", include_str!("../../../contracts/legacy/artifacts/backed/KpfBidCancel.json")),
    ("KpfBidHitOffered", include_str!("../../../contracts/legacy/artifacts/backed/KpfBidHitOffered.json")),
];

#[derive(Clone, Debug, Deserialize)]
pub struct BackedContract {
    pub source: String,
    pub source_sha256: String,
    pub artifact: String,
    pub artifact_sha256: String,
    pub script_len: usize,
}

#[derive(Clone, Debug, Deserialize)]
pub struct BackedManifest {
    pub format: String,
    pub compiler: String,
    pub contracts: BTreeMap<String, BackedContract>,
}

pub fn manifest() -> &'static BackedManifest {
    static M: OnceLock<BackedManifest> = OnceLock::new();
    M.get_or_init(|| serde_json::from_str(MANIFEST_JSON).expect("contracts/legacy/artifacts/backed/manifest.json"))
}

pub fn manifest_text() -> &'static str {
    MANIFEST_JSON
}

/// (name, the artifact's text) of the fifty-seven.
pub fn artifact_texts() -> &'static [(&'static str, &'static str)] {
    &TEXTS
}

/// Whether `name` is one of the fifty-seven.
pub fn is_backed(name: &str) -> bool {
    BACKED.contains(&name)
}
