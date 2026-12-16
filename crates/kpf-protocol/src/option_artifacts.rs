//! The pinned compiled scripts of options on the live forms (`contracts/artifacts/option/`, written and checked by
//! `kpf-artifacts`), step O1 of docs/DESIGN-OPTIONS.md (3.1; "As built, O1"): the match of a series' book
//! (`KpfOrderMatchOption`), the statement on an option position (`KpfBiStateOption`), its row and price answers
//! (`KpfBiAnswerRowOption`, `KpfBiAnswerPriceOption`), the companion that computes the risk number R
//! (`KpfBiRiskOption`) and the two ends that read it (`KpfBiAnswerCloseOption`, `KpfBiAnswerWithdrawOption`). A list of
//! its own, so that the built lists' pinned bytes do not move; a library of the live forms holds them after the token
//! scripts (`bilateral_build::bilateral_lib_names`).
//!
//! Step O2 (docs/DESIGN-OPTIONS.md 3.4, "As built, O2"): the merge of positions of options with each other and with
//! futures positions (`KpfBiMergeOption`), the companion of several legs (`KpfBiRiskOptionLegs`) and the two ends that
//! read it (`KpfBiAnswerCloseOptionLegs`; `KpfBiAnswerWithdrawOptionLegs`, compiled from `KpfBiAnswerWithdrawOption`'s
//! source with the address of the companion of several legs), pinned under `contracts/artifacts/option2/`: a library
//! holds them after the seven (`OPTION_LEGS`).
//!
//! Step O3a (docs/DESIGN-OPTIONS.md 4.2, "As built, O3a"): the holder behind its reserve, on the 249 form: the match
//! and the end of a series' order that names a reserve (`KpfOrderMatchBehindOption`), the statement
//! (`KpfBiStateOptionBehind`) and its two ends (`KpfBiAnswerCloseOptionBehind`, `KpfBiAnswerWithdrawOptionBehind`) beside
//! O1's companion, whose row, price and companion scripts serve both forms; pinned under `contracts/artifacts/option3/`:
//! a library holds them after the four of O2 (`OPTION_BEHIND`).
//!
//! Step O3b (docs/DESIGN-OPTIONS.md 4.3, "As built, O3b"): the writer behind its reserve: the take of a written option
//! into the writer's reserve (`KpfResTakeOption`, beside `KpfOrderMatchBehindOption.write`, whose match holds its
//! address), the apply of the holder's mark out of that reserve (`KpfBiApplyWithdrawOptionBehind`) and the payer of the
//! end's note of a written option (`KpfResApplyLeftOptionBilateral`); pinned beside the four under
//! `contracts/artifacts/option3/`: a library holds them after the four of O3a (`OPTION_WRITER`).

use std::collections::BTreeMap;
use std::sync::OnceLock;

use silverscript_abi::SilAbiArtifact;

/// The seven scripts of options, in the order a library's genesis writes them.
pub const OPTION: [&str; 7] = ["KpfOrderMatchOption", "KpfBiStateOption", "KpfBiAnswerRowOption", "KpfBiAnswerPriceOption", "KpfBiRiskOption", "KpfBiAnswerCloseOption", "KpfBiAnswerWithdrawOption"];

/// The four of step O2, in the order a library's genesis writes them, after the seven.
pub const OPTION_LEGS: [&str; 4] = ["KpfBiMergeOption", "KpfBiRiskOptionLegs", "KpfBiAnswerCloseOptionLegs", "KpfBiAnswerWithdrawOptionLegs"];

/// The four of step O3a, the holder behind its reserve (docs/DESIGN-OPTIONS.md 4.2, "As built, O3a"), in the order a
/// library's genesis writes them, after the four of O2: the match of a series' book whose holder's order names its
/// reserve (and the end of a series' order that names one), the statement, and the two ends beside O1's companion.
pub const OPTION_BEHIND: [&str; 4] = ["KpfOrderMatchBehindOption", "KpfBiStateOptionBehind", "KpfBiAnswerCloseOptionBehind", "KpfBiAnswerWithdrawOptionBehind"];

/// The three of step O3b, the writer behind its reserve (docs/DESIGN-OPTIONS.md 4.3, "As built, O3b"), in the order a
/// library's genesis writes them, after the four of O3a: the take of a written option into the writer's reserve, the
/// apply of the holder's mark out of it, and the payer of the end's note (the paper's `KpfResApplyLeftOption`, a name the
/// 171 family's payer in `contracts/legacy/backed/` holds: decision 92).
pub const OPTION_WRITER: [&str; 3] = ["KpfResTakeOption", "KpfBiApplyWithdrawOptionBehind", "KpfResApplyLeftOptionBilateral"];

/// The most legs a position of options holds: what the companion of several legs takes (`LEGS_MAX` of
/// `KpfBiRiskOptionLegs` and of `KpfBiMergeOption`; decision 58 of docs/DESIGN-OPTIONS.md).
pub const OPTION_LEGS_MAX: usize = 5;

/// The source each of the four is compiled from: its own, but the withdrawal's end, which is
/// `KpfBiAnswerWithdrawOption`'s with the address of the companion of several legs.
pub fn source_of(name: &str) -> &str {
    if name == "KpfBiAnswerWithdrawOptionLegs" {
        "KpfBiAnswerWithdrawOption"
    } else {
        name
    }
}

const MANIFEST_JSON: &str = include_str!("../../../contracts/artifacts/option/manifest.json");
const MANIFEST2_JSON: &str = include_str!("../../../contracts/artifacts/option2/manifest.json");
const MANIFEST3_JSON: &str = include_str!("../../../contracts/artifacts/option3/manifest.json");
const TEXTS3: [(&str, &str); 7] = [
    ("KpfOrderMatchBehindOption", include_str!("../../../contracts/artifacts/option3/KpfOrderMatchBehindOption.json")),
    ("KpfBiStateOptionBehind", include_str!("../../../contracts/artifacts/option3/KpfBiStateOptionBehind.json")),
    ("KpfBiAnswerCloseOptionBehind", include_str!("../../../contracts/artifacts/option3/KpfBiAnswerCloseOptionBehind.json")),
    ("KpfBiAnswerWithdrawOptionBehind", include_str!("../../../contracts/artifacts/option3/KpfBiAnswerWithdrawOptionBehind.json")),
    ("KpfResTakeOption", include_str!("../../../contracts/artifacts/option3/KpfResTakeOption.json")),
    ("KpfBiApplyWithdrawOptionBehind", include_str!("../../../contracts/artifacts/option3/KpfBiApplyWithdrawOptionBehind.json")),
    ("KpfResApplyLeftOptionBilateral", include_str!("../../../contracts/artifacts/option3/KpfResApplyLeftOptionBilateral.json")),
];
const TEXTS: [(&str, &str); 7] = [
    ("KpfOrderMatchOption", include_str!("../../../contracts/artifacts/option/KpfOrderMatchOption.json")),
    ("KpfBiStateOption", include_str!("../../../contracts/artifacts/option/KpfBiStateOption.json")),
    ("KpfBiAnswerRowOption", include_str!("../../../contracts/artifacts/option/KpfBiAnswerRowOption.json")),
    ("KpfBiAnswerPriceOption", include_str!("../../../contracts/artifacts/option/KpfBiAnswerPriceOption.json")),
    ("KpfBiRiskOption", include_str!("../../../contracts/artifacts/option/KpfBiRiskOption.json")),
    ("KpfBiAnswerCloseOption", include_str!("../../../contracts/artifacts/option/KpfBiAnswerCloseOption.json")),
    ("KpfBiAnswerWithdrawOption", include_str!("../../../contracts/artifacts/option/KpfBiAnswerWithdrawOption.json")),
];
const TEXTS2: [(&str, &str); 4] = [
    ("KpfBiMergeOption", include_str!("../../../contracts/artifacts/option2/KpfBiMergeOption.json")),
    ("KpfBiRiskOptionLegs", include_str!("../../../contracts/artifacts/option2/KpfBiRiskOptionLegs.json")),
    ("KpfBiAnswerCloseOptionLegs", include_str!("../../../contracts/artifacts/option2/KpfBiAnswerCloseOptionLegs.json")),
    ("KpfBiAnswerWithdrawOptionLegs", include_str!("../../../contracts/artifacts/option2/KpfBiAnswerWithdrawOptionLegs.json")),
];

pub fn manifest_text() -> &'static str {
    MANIFEST_JSON
}

/// The manifest of the four of O2.
pub fn manifest2_text() -> &'static str {
    MANIFEST2_JSON
}

/// The manifest of the seven of O3 (the four of O3a and the three of O3b).
pub fn manifest3_text() -> &'static str {
    MANIFEST3_JSON
}

/// (name, the artifact's text) of each of the seven of O3.
pub fn artifact3_texts() -> &'static [(&'static str, &'static str)] {
    &TEXTS3
}

/// (name, the artifact's text) of each of the seven.
pub fn artifact_texts() -> &'static [(&'static str, &'static str)] {
    &TEXTS
}

/// (name, the artifact's text) of each of the four of O2.
pub fn artifact2_texts() -> &'static [(&'static str, &'static str)] {
    &TEXTS2
}

fn bases() -> &'static BTreeMap<&'static str, SilAbiArtifact> {
    static A: OnceLock<BTreeMap<&'static str, SilAbiArtifact>> = OnceLock::new();
    A.get_or_init(|| TEXTS.iter().chain(TEXTS2.iter()).chain(TEXTS3.iter()).map(|(n, t)| (*n, serde_json::from_str(t).unwrap_or_else(|e| panic!("contracts/artifacts/option/{n}.json: {e}")))).collect())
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
    OPTION.into_iter().chain(OPTION_LEGS).chain(OPTION_BEHIND).chain(OPTION_WRITER).find(|n| *n == name)
}
