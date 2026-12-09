//! The pinned compiled scripts of a reserve on either side, the first piece (`contracts/artifacts/either/`, written and
//! checked by `kpf-artifacts`; docs/DESIGN-RESERVE-EITHER-SIDE.md, section 9): a list of their own.
//!
//! Script sizes (compiled bytes, version 1), as pinned in contracts/artifacts/either/manifest.json:
//! `KpfResOpenBilateral` 771, `KpfOrderPlaceBehind` 948, `KpfOrderCancelBehind` 1,457, `KpfResTakeLeg` 3,612,
//! `KpfOrderMatchBehind` 4,145, `KpfBiStateBehind` 2,486, `KpfBiAnswerCloseBehind` 2,871, `KpfBiAnswerPriceBehind`
//! 1,703, `KpfResApplyLeftBilateral` 4,760, `KpfResWithdrawBilateral` 2,020, `KpfBiDepositBehind` 589,
//! `KpfBiCloseBothBehind` 776; of several legs `KpfBiStateLegsBehind` 2,183, `KpfBiAnswerCloseLegsBehind` 2,961,
//! `KpfBiAnswerPriceLegsBehind` 1,716, `KpfBiCloseBothLegsBehind` 790, `KpfResApplyLeftManyBilateral` 7,136,
//! `KpfBiMergeBehind` 2,970, `KpfBiNetBehind` 2,869; of the holding fee `KpfResTakeLegFee` 3,765,
//! `KpfOrderMatchBehindFee` 4,284, `KpfBiAnswerPriceHoldingFeeBehind` 1,740, `KpfResApplyLeftFeeBilateral` 8,227,
//! `KpfBiMergeHoldingFeeBehind` 3,111, `KpfBiNetHoldingFeeBehind` 4,547; of a hand-over and an offered side
//! `KpfBiHandOverBehind` 2,705, `KpfOfferTakeBehind` 3,069; of a called reserve `KpfResCallPayBilateral` 3,148; of a mark `KpfBiAnswerWithdrawBehind` 2,504 and `KpfBiApplyWithdrawBehind` 4,937
//! (docs/DESIGN-MARK-LIVE.md, "As built, step 1", which changed `KpfBiStateBehind` too: it takes kind 2); of a mark with
//! both sides behind the companion `KpfResSettleBilateral` 2,149 (docs/DESIGN-MARK-LIVE.md, "As built, step 3: both sides
//! behind": `KpfBiStateBehind` 3,542, `KpfBiAnswerWithdrawBehind` 2,617 and `KpfBiApplyWithdrawBehind` 5,554, which holds
//! the companion's address, after it); parts on this form (docs/DESIGN-PORTS-LIVE.md, "As built, parts on the 249 form
//! (P2)") changed all four: `KpfBiStateBehind` 3,994, `KpfBiAnswerWithdrawBehind` 3,139, `KpfResSettleBilateral` 2,672 and
//! `KpfBiApplyWithdrawBehind` 6,115.
//! Build LEGS (docs/DESIGN-LAYOUT-W3.md, "As built, build LEGS") added the apply of a mark of several legs,
//! `KpfBiApplyWithdrawLegsBehind`, the twenty-eighth, and changed `KpfBiStateLegsBehind` (it takes kind 2).
//! Rebuild B (docs/DESIGN-IR-CORRECTIONS.md, "As built") changed seven of them, rebuild C ("As built, rebuild C")
//! twelve, the corrections of review IR5 ("As built, the corrections of review IR5") five: the three payers and the two
//! statements; branch par/script ("As built, the script's open items") two; and rebuild D (docs/DESIGN-RESERVE-SOUND.md,
//! "As built, rebuild D") ten, the match's two by the take's address they hold, and retired `KpfResTakeHandOver`
//! (3,368), which took a side into a newcomer's reserve; the exposure rule (docs/RESEARCH-RESERVE-EXPOSURE.md, "As
//! built, the exposure rule") five: the placement (the terms whole), the two takes (the rest, the quiet, the expiry and
//! the counter margin's cap), and the match's two by the take's address; and the corrections of review IR8
//! (docs/DESIGN-RESERVE-SOUND.md, "As built, the corrections of review IR8") one, the call's pay, which holds a claim's
//! root and the counter claim's to be a claim's; and the corrections of review IR9 (docs/RESEARCH-RESERVE-EXPOSURE.md,
//! "As built, the corrections of review IR9") five: the cancel (an order that names a reserve firm 1,200 DAA after it
//! landed, its reserve shown and its output 40 DAA unspent; refunded by anyone only once idle), the two takes (the
//! counter margin at most the maintenance), and the match's two by the take's address; and the corrections of review
//! IR10 (docs/RESEARCH-RESERVE-EXPOSURE.md, "As built, the corrections of review IR10") three: the match's two (their
//! own copy and each take's 20 DAA unspent; and the firm end of an order that names a reserve, its owner's cancel or
//! anyone's refund at its expiry, in a copy of its book's match beside a copy of the take, each 40 DAA unspent) and the
//! cancel (of an order of a side in the position alone, as before the firm order).
//! `either_engine.rs` holds them to these numbers.

use std::collections::BTreeMap;
use std::sync::OnceLock;

use silverscript_abi::SilAbiArtifact;

/// The twenty-eight, in the order a library's genesis writes them after the bilateral family's: the reserve, the take
/// (whose address the match holds), the match (the order's placement and cancel are the bilateral family's since one
/// book a market, docs/DESIGN-ONE-BOOK.md: `KpfOrderPlace`, `KpfOrderCancel`), the statement, its two answers, the
/// payer, the owner's withdrawal (a reserve of this form takes no statement), an addition, a close by both; then of
/// several legs the statement's, the two answers' and the close by both's twins, the payer of several legs, the merge
/// and the net; then of a holding fee (`FEE_TWINS_BEHIND`) the price's answer, the payer, the merge and the net; then the two of a hand-over and an offered side (`HAND_OVER_BEHIND`), the
/// pay of a called reserve (`CALL_BEHIND`) and the two of a mark (`MARK_BEHIND`), the apply after the companion of a mark
/// with both sides behind (`SETTLE_BEHIND`), whose address it holds; then the apply of a mark of several legs
/// (`MARK_LEGS_BEHIND`).
pub const EITHER: [&str; 28] = ["KpfResOpenBilateral", "KpfResTakeLeg", "KpfOrderMatchBehind", "KpfBiStateBehind", "KpfBiAnswerCloseBehind", "KpfBiAnswerPriceBehind", "KpfResApplyLeftBilateral", "KpfResWithdrawBilateral", "KpfBiDepositBehind", "KpfBiCloseBothBehind", "KpfBiStateLegsBehind", "KpfBiAnswerCloseLegsBehind", "KpfBiAnswerPriceLegsBehind", "KpfBiCloseBothLegsBehind", "KpfResApplyLeftManyBilateral", "KpfBiMergeBehind", "KpfBiNetBehind", "KpfBiAnswerPriceHoldingFeeBehind", "KpfResApplyLeftFeeBilateral", "KpfBiMergeHoldingFeeBehind", "KpfBiNetHoldingFeeBehind", "KpfBiHandOverBehind", "KpfOfferTakeBehind", "KpfResCallPayBilateral", "KpfBiAnswerWithdrawBehind", "KpfResSettleBilateral", "KpfBiApplyWithdrawBehind", "KpfBiApplyWithdrawLegsBehind"];

/// The apply of a mark of several legs, one side behind its reserve (docs/DESIGN-LAYOUT-W3.md, 3.3 and "As built, build
/// LEGS"): two to four legs, each in its own row of the reserve. A library written before it (every one before 9
/// December 2026) has none: its marks are of one leg, and its objects stay under it.
pub const MARK_LEGS_BEHIND: [&str; 1] = ["KpfBiApplyWithdrawLegsBehind"];

/// The companion of a mark on a position with both sides behind their own reserves (docs/DESIGN-MARK-LIVE.md, "As built,
/// step 3: both sides behind"): it writes the receiving reserve beside `KpfBiApplyWithdrawBehind`, deciding by the
/// position that script writes. A library written before it (the 59 of 8 December 2026, the 124 written before that)
/// has none: its marks are of one side behind, and its objects stay under it.
pub const SETTLE_BEHIND: [&str; 1] = ["KpfResSettleBilateral"];

/// The two of a mark on this form (docs/DESIGN-MARK-LIVE.md, "As built, step 1"): the end of a withdrawal of the whole
/// (kind 2) of one side in the position and one behind, and its apply with the reserve in one transaction (or the
/// position given back). `KpfBiStateBehind` takes kind 2 since. A library written before them has none, and its
/// objects stay under it.
pub const MARK_BEHIND: [&str; 2] = ["KpfBiAnswerWithdrawBehind", "KpfBiApplyWithdrawBehind"];

/// The two of a hand-over and an offered side on this form (docs/DESIGN-RESERVE-EITHER-SIDE.md, "A hand-over and an
/// offered side"; the third, `KpfResTakeHandOver`, retired by rebuild D): a library of 119 written before them has none,
/// and its objects stay under it.
pub const HAND_OVER_BEHIND: [&str; 2] = ["KpfBiHandOverBehind", "KpfOfferTakeBehind"];

/// The pay of a called reserve of this form (docs/DESIGN-RESERVE-EITHER-SIDE.md, "The call, written again"): a reserve
/// is called by the note it cannot pay, its positions are ended by the ends of this form, and its claims are paid their
/// share by this script. A library written before a reserve of this form could be called has none of it.
pub const CALL_BEHIND: [&str; 1] = ["KpfResCallPayBilateral"];

/// The four twins of a holding fee on this form that follow a position (docs/DESIGN-RESERVE-EITHER-SIDE.md, "The holding
/// fee"; its take and its match are `KpfResTakeLeg` and `KpfOrderMatchBehind` since one book a market,
/// docs/DESIGN-ONE-BOOK.md): a library of 113 written before them has none, and its objects stay under it.
pub const FEE_TWINS_BEHIND: [&str; 4] = ["KpfBiAnswerPriceHoldingFeeBehind", "KpfResApplyLeftFeeBilateral", "KpfBiMergeHoldingFeeBehind", "KpfBiNetHoldingFeeBehind"];

const MANIFEST_JSON: &str = include_str!("../../../contracts/artifacts/either/manifest.json");
const TEXTS: [(&str, &str); 28] = [
    ("KpfResOpenBilateral", include_str!("../../../contracts/artifacts/either/KpfResOpenBilateral.json")),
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
    ("KpfBiAnswerPriceHoldingFeeBehind", include_str!("../../../contracts/artifacts/either/KpfBiAnswerPriceHoldingFeeBehind.json")),
    ("KpfResApplyLeftFeeBilateral", include_str!("../../../contracts/artifacts/either/KpfResApplyLeftFeeBilateral.json")),
    ("KpfBiMergeHoldingFeeBehind", include_str!("../../../contracts/artifacts/either/KpfBiMergeHoldingFeeBehind.json")),
    ("KpfBiNetHoldingFeeBehind", include_str!("../../../contracts/artifacts/either/KpfBiNetHoldingFeeBehind.json")),
    ("KpfBiHandOverBehind", include_str!("../../../contracts/artifacts/either/KpfBiHandOverBehind.json")),
    ("KpfOfferTakeBehind", include_str!("../../../contracts/artifacts/either/KpfOfferTakeBehind.json")),
    ("KpfResCallPayBilateral", include_str!("../../../contracts/artifacts/either/KpfResCallPayBilateral.json")),
    ("KpfBiAnswerWithdrawBehind", include_str!("../../../contracts/artifacts/either/KpfBiAnswerWithdrawBehind.json")),
    ("KpfResSettleBilateral", include_str!("../../../contracts/artifacts/either/KpfResSettleBilateral.json")),
    ("KpfBiApplyWithdrawBehind", include_str!("../../../contracts/artifacts/either/KpfBiApplyWithdrawBehind.json")),
    ("KpfBiApplyWithdrawLegsBehind", include_str!("../../../contracts/artifacts/either/KpfBiApplyWithdrawLegsBehind.json")),
];

pub fn manifest_text() -> &'static str {
    MANIFEST_JSON
}

/// (name, the artifact's text) of the twenty-eight.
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
