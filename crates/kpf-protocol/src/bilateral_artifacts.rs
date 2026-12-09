//! The pinned compiled scripts of bilateral positions, steps 1 and 2 and several legs (`contracts/artifacts/bilateral/`, written
//! and checked by `kpf-artifacts` in every build): a list of their own, in no library of the default build (review S1
//! of docs/DESIGN-BILATERAL-STEP1.md). A library that holds them is the library of the default build and these fourteen
//! (`bilateral_build::bilateral_lib_genesis`): 89 scripts, on testnet-10 alone (docs/DESIGN-STEP2-LEGS.md, its last section: one
//! library as the testnet's expedient; 87 before the offered side's two, docs/DESIGN-STEP3-OFFERED.md 2.6).
//!
//! Script sizes (compiled bytes, version 1), as pinned: `KpfOrderPlace` 854 (842 before its ways 11 and 12),
//! `KpfOrderMatch` 3,061 (2,996 before the mark and the least dispute period), `KpfOrderCancel` 1,370, `KpfBiDeposit` 549,
//! `KpfBiCloseBoth` 420; step 2's `KpfBiState` 1,932 (1,919 before the lock time held to t0, docs/DESIGN-RESERVE-SOUND.md, "As built, the live t0 fix"; 1,960 before the bond's floor of the stater's counter margin, a withdrawal that
//! names no leg and the odd time), `KpfBiAnswerWithdraw` 2,189 (1,979 before the count of rows and the other side's liquidation),
//! `KpfBiAnswerClose` 3,298 (2,412 before an end of n legs and the fee of the largest leg), `KpfBiAnswerPrice` 1,599,
//! `KpfBiHandOver` 701 (678 before it kept the parity of the side's time); several legs' `KpfBiMerge` 2,445 and `KpfBiNet`
//! 3,843 (2,331 and 3,613 before review T32's corrections; the paper's estimates: 3,000 and 2,700); the offered side's `KpfOfferPlaceBilateral` 1,789 and `KpfOfferTakeBilateral`
//! 1,196 (the paper's estimates: 1,700 to 1,900 and 1,300). `bilateral_library`, `two2_library`, `two3_library` and
//! `offer_library` hold them to these numbers.

use std::collections::BTreeMap;
use std::sync::OnceLock;

use serde::Deserialize;
use silverscript_abi::SilAbiArtifact;

/// The nineteen scripts, in the order a library's genesis writes them after the default library's: step 1's five (the
/// order's placement and cancel of every order of a market's one book, the match of two sides in the position:
/// docs/DESIGN-ONE-BOOK.md), then step 2's five (docs/DESIGN-BILATERAL-STEP2.md 0, with its section 10: no `KpfTOver2`),
/// then the two of several legs (docs/DESIGN-STEP2-LEGS.md 0), then the offered side's two (docs/DESIGN-STEP3-OFFERED.md
/// 2.2 and 2.3), then the two twins of a holding fee that follow a position (docs/DESIGN-SWITCHES.md, B.9's first piece;
/// its match is `KpfOrderMatch` since one book), then the merge's twin and the net's (its piece 6), then the sort's out
/// (`OUT`).
pub const BILATERAL: [&str; 19] = ["KpfOrderPlace", "KpfOrderMatch", "KpfOrderCancel", "KpfBiDeposit", "KpfBiCloseBoth", "KpfBiState", "KpfBiAnswerWithdraw", "KpfBiAnswerClose", "KpfBiAnswerPrice", "KpfBiHandOver", "KpfBiMerge", "KpfBiNet", "KpfOfferPlaceBilateral", "KpfOfferTakeBilateral", "KpfBiAnswerRowHoldingFee", "KpfBiAnswerPriceHoldingFee", "KpfBiMergeHoldingFee", "KpfBiNetHoldingFee", "KpfBiOut"];

/// The sort's out (docs/DESIGN-SORT-LIVE.md, 12.2 and "As built, S1"): a participant in the middle of two positions of
/// both margins in the position, of one leg each, leaves, and its two counterparties face each other. A library written
/// before it has none: its positions are not re-paired, and its objects stay under it.
pub const OUT: [&str; 1] = ["KpfBiOut"];

const MANIFEST_JSON: &str = include_str!("../../../contracts/artifacts/bilateral/manifest.json");
const TEXTS: [(&str, &str); 19] = [
    ("KpfOrderPlace", include_str!("../../../contracts/artifacts/bilateral/KpfOrderPlace.json")),
    ("KpfOrderMatch", include_str!("../../../contracts/artifacts/bilateral/KpfOrderMatch.json")),
    ("KpfOrderCancel", include_str!("../../../contracts/artifacts/bilateral/KpfOrderCancel.json")),
    ("KpfBiDeposit", include_str!("../../../contracts/artifacts/bilateral/KpfBiDeposit.json")),
    ("KpfBiCloseBoth", include_str!("../../../contracts/artifacts/bilateral/KpfBiCloseBoth.json")),
    ("KpfBiState", include_str!("../../../contracts/artifacts/bilateral/KpfBiState.json")),
    ("KpfBiAnswerWithdraw", include_str!("../../../contracts/artifacts/bilateral/KpfBiAnswerWithdraw.json")),
    ("KpfBiAnswerClose", include_str!("../../../contracts/artifacts/bilateral/KpfBiAnswerClose.json")),
    ("KpfBiAnswerPrice", include_str!("../../../contracts/artifacts/bilateral/KpfBiAnswerPrice.json")),
    ("KpfBiHandOver", include_str!("../../../contracts/artifacts/bilateral/KpfBiHandOver.json")),
    ("KpfBiMerge", include_str!("../../../contracts/artifacts/bilateral/KpfBiMerge.json")),
    ("KpfBiNet", include_str!("../../../contracts/artifacts/bilateral/KpfBiNet.json")),
    ("KpfOfferPlaceBilateral", include_str!("../../../contracts/artifacts/bilateral/KpfOfferPlaceBilateral.json")),
    ("KpfOfferTakeBilateral", include_str!("../../../contracts/artifacts/bilateral/KpfOfferTakeBilateral.json")),
    ("KpfBiAnswerRowHoldingFee", include_str!("../../../contracts/artifacts/bilateral/KpfBiAnswerRowHoldingFee.json")),
    ("KpfBiAnswerPriceHoldingFee", include_str!("../../../contracts/artifacts/bilateral/KpfBiAnswerPriceHoldingFee.json")),
    ("KpfBiMergeHoldingFee", include_str!("../../../contracts/artifacts/bilateral/KpfBiMergeHoldingFee.json")),
    ("KpfBiNetHoldingFee", include_str!("../../../contracts/artifacts/bilateral/KpfBiNetHoldingFee.json")),
    ("KpfBiOut", include_str!("../../../contracts/artifacts/bilateral/KpfBiOut.json")),
];

#[derive(Clone, Debug, Deserialize)]
pub struct BilateralContract {
    pub source: String,
    pub source_sha256: String,
    pub artifact: String,
    pub artifact_sha256: String,
    pub script_len: usize,
}

#[derive(Clone, Debug, Deserialize)]
pub struct BilateralManifest {
    pub format: String,
    pub compiler: String,
    pub contracts: BTreeMap<String, BilateralContract>,
}

pub fn manifest() -> &'static BilateralManifest {
    static M: OnceLock<BilateralManifest> = OnceLock::new();
    M.get_or_init(|| serde_json::from_str(MANIFEST_JSON).expect("contracts/artifacts/bilateral/manifest.json"))
}

pub fn manifest_text() -> &'static str {
    MANIFEST_JSON
}

/// (name, the artifact's text) of the fourteen.
pub fn artifact_texts() -> &'static [(&'static str, &'static str)] {
    &TEXTS
}

fn bases() -> &'static BTreeMap<&'static str, SilAbiArtifact> {
    static A: OnceLock<BTreeMap<&'static str, SilAbiArtifact>> = OnceLock::new();
    A.get_or_init(|| TEXTS.iter().map(|(n, t)| (*n, serde_json::from_str(t).unwrap_or_else(|e| panic!("contracts/artifacts/bilateral/{n}.json: {e}")))).collect())
}

/// The pinned artifact of one of the fourteen (its ABI encodes the signature script of an entry).
pub fn base(name: &str) -> Option<&'static SilAbiArtifact> {
    bases().get(name)
}

fn codes() -> &'static BTreeMap<&'static str, Vec<u8>> {
    static C: OnceLock<BTreeMap<&'static str, Vec<u8>>> = OnceLock::new();
    C.get_or_init(|| bases().iter().map(|(n, a)| (*n, a.contracts.values().next().expect("one contract").compiled.bytecode.clone())).collect())
}

/// The bytes of one of the fourteen.
pub fn script(name: &str) -> Option<&'static [u8]> {
    codes().get(name).map(|v| v.as_slice())
}

/// The name of one of the fourteen, as `&'static str`.
pub fn named(name: &str) -> Option<&'static str> {
    BILATERAL.into_iter().find(|n| *n == name)
}
