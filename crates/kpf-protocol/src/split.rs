//! The scripts of the library that hold a part of a source (docs/DESIGN-SPLIT.md): a source of several entries, or of
//! branches no transaction runs together, is compiled into one script an entry or a case, so that a transaction carries
//! the bytes it runs and no others. Pinned under `contracts/artifacts/split/`, written and checked by `kpf-artifacts`.
//!
//! A source's name is no script of a library: nothing is found, spent or written under it. It names the parts
//! together. A reader matches a spend by it (`whole_of`: every part has its source's arguments, so a reader of one reads
//! all), a builder is told the copy of the part its call runs (`part_of`), and an engine test may give a builder a copy
//! named by the source, which stands for the part the call needs (`any`).

use std::collections::BTreeMap;
use std::sync::OnceLock;

use silverscript_abi::{ArtifactValue, SilAbiArtifact};

use crate::error::{Error, Result};
use crate::thin_build::LibScript;
use crate::tx::Arg;

/// A script of the library compiled from `source`: of the entries `entries` (all where empty; `release` is in every
/// one), and with `case` the source's constant `CASE`, where it has one.
#[derive(Clone, Copy, Debug)]
pub struct Part {
    pub name: &'static str,
    pub source: &'static str,
    pub entries: &'static [&'static str],
    pub case: Option<i64>,
}

const fn entry(name: &'static str, source: &'static str, entries: &'static [&'static str]) -> Part {
    Part { name, source, entries, case: None }
}
const fn case(name: &'static str, source: &'static str, case: i64) -> Part {
    Part { name, source, entries: &[], case: Some(case) }
}

/// The sources that pay a key which does not sign, at an output counted from the last (or, `KpfBiPayVaultNote`, tokens at
/// an object's place): each asks that every input is an object of its own id, a copy of the library or a plain coin
/// (review A24B-3, decision A24C-F5), so that no other script of the transaction asks the same output.
/// `KpfStmtDisputePoint.dispute` and `KpfStmtHold.freeze` pay nobody and do not ask it.
pub const ALONE: [&str; 43] = [
    "KpfBiAnswerClose",
    "KpfBiAnswerCloseBehind",
    "KpfBiAnswerCloseLegsBehind",
    "KpfBiAnswerCloseOption",
    "KpfBiAnswerCloseOptionBehind",
    "KpfBiAnswerCloseOptionLegs",
    "KpfBiAnswerCloseToken",
    "KpfBiAnswerCloseTokenBehind",
    "KpfBiAnswerNoPrice",
    "KpfBiAnswerPrice",
    "KpfBiAnswerPriceBehind",
    "KpfBiAnswerPriceHoldingFee",
    "KpfBiAnswerPriceHoldingFeeBehind",
    "KpfBiAnswerPriceLegsBehind",
    "KpfBiAnswerPriceOption",
    "KpfBiAnswerPriceToken",
    "KpfBiAnswerRowHoldingFee",
    "KpfBiAnswerRowOption",
    "KpfBiAnswerWithdraw",
    "KpfBiAnswerWithdrawBehind",
    "KpfBiAnswerWithdrawOption",
    "KpfBiAnswerWithdrawOptionBehind",
    "KpfBiAnswerWithdrawToken",
    "KpfBiApplyWithdrawBehind",
    "KpfBiApplyWithdrawLegsBehind",
    "KpfBiApplyWithdrawOptionBehind",
    "KpfBiGiveBackBehind",
    "KpfBiMergeBehind",
    "KpfBiMergeHoldingFeeBehind",
    "KpfBiNet",
    "KpfBiNetHoldingFee",
    "KpfOfferTakeBilateral",
    "KpfResApplyLeftBilateral",
    "KpfResApplyLeftFeeBilateral",
    "KpfResApplyLeftManyBilateral",
    "KpfResApplyLeftOptionBilateral",
    "KpfResCallPayBilateral",
    "KpfStmtAnswerRow",
    "KpfStmtApply",
    "KpfStmtDisputePoint",
    "KpfStmtHold",
    "KpfStmtVoid",
    "KpfBiPayVaultNote",
];

/// Whether the entry `entry` of the script `name` (a part or a whole) is of `ALONE`.
pub fn alone(name: &'static str, entry: &str) -> bool {
    !matches!(entry, "release" | "dispute" | "freeze") && ALONE.contains(&whole_of(name))
}

/// The parts, in the order a library's genesis writes them. The parts of one source stand together, its cases from 1.
pub const PARTS: [Part; 63] = [
    entry("KpfOfferPlaceOne", "KpfOfferPlaceBilateral", &["place"]),
    entry("KpfOfferPlaceMany", "KpfOfferPlaceBilateral", &["placeMany"]),
    entry("KpfOfferReplaceNotes", "KpfOfferPlaceBilateral", &["replace"]),
    entry("KpfOfferCancelNote", "KpfOfferPlaceBilateral", &["cancel"]),
    entry("KpfOfferRefundNote", "KpfOfferPlaceBilateral", &["refund"]),
    entry("KpfOrderCancelOwner", "KpfOrderCancel", &["cancel"]),
    entry("KpfOrderCancelRefund", "KpfOrderCancel", &["refund"]),
    case("KpfBiStateWithdraw", "KpfBiState", 1),
    case("KpfBiStateClose", "KpfBiState", 2),
    case("KpfBiStateCut", "KpfBiState", 3),
    case("KpfBiStateTicketClose", "KpfBiState", 4),
    case("KpfBiStateTicketCut", "KpfBiState", 5),
    case("KpfStmtApplyPaid", "KpfStmtApply", 1),
    case("KpfStmtApplyVault", "KpfStmtApply", 2),
    entry("KpfStmtDisputeOpen", "KpfStmtDisputePoint", &["dispute"]),
    entry("KpfStmtDisputeLapse", "KpfStmtDisputePoint", &["lapse"]),
    entry("KpfStmtDisputeDismiss", "KpfStmtDisputePoint", &["dismiss"]),
    case("KpfBiStateMarkBehind", "KpfBiStateBehind", 1),
    case("KpfBiStateCloseBehind", "KpfBiStateBehind", 2),
    case("KpfBiStateTicketMarkBehind", "KpfBiStateBehind", 3),
    case("KpfBiStateTicketCloseBehind", "KpfBiStateBehind", 4),
    case("KpfBiStateMarkLegsBehind", "KpfBiStateLegsBehind", 1),
    case("KpfBiStateCloseLegsBehind", "KpfBiStateLegsBehind", 2),
    case("KpfBiStateTicketLegsBehind", "KpfBiStateLegsBehind", 3),
    case("KpfBiApplyWithdrawTwoLegsBehind", "KpfBiApplyWithdrawLegsBehind", 1),
    case("KpfBiApplyWithdrawMoreLegsBehind", "KpfBiApplyWithdrawLegsBehind", 2),
    case("KpfResApplyLeftOneLeg", "KpfResApplyLeftBilateral", 1),
    case("KpfResApplyLeftNoLeg", "KpfResApplyLeftBilateral", 2),
    case("KpfResApplyLeftTwoLegs", "KpfResApplyLeftManyBilateral", 1),
    case("KpfResApplyLeftMoreLegs", "KpfResApplyLeftManyBilateral", 2),
    case("KpfResApplyLeftFeeOneLeg", "KpfResApplyLeftFeeBilateral", 1),
    case("KpfResApplyLeftFeeLegs", "KpfResApplyLeftFeeBilateral", 2),
    entry("KpfResWithdrawOwner", "KpfResWithdrawBilateral", &["withdraw"]),
    entry("KpfResWithdrawUncall", "KpfResWithdrawBilateral", &["back"]),
    case("KpfBiStateWithdrawOption", "KpfBiStateOption", 1),
    case("KpfBiStateCloseOption", "KpfBiStateOption", 2),
    case("KpfBiStateTicketOption", "KpfBiStateOption", 3),
    entry("KpfBiMergeOptionTwo", "KpfBiMergeOption", &["merge"]),
    entry("KpfBiMergeOptionDrop", "KpfBiMergeOption", &["drop"]),
    case("KpfBiRiskOptionPlain", "KpfBiRiskOption", 1),
    case("KpfBiRiskOptionCut", "KpfBiRiskOption", 2),
    case("KpfBiRiskOptionSearch", "KpfBiRiskOption", 3),
    case("KpfBiRiskOptionAll", "KpfBiRiskOption", 4),
    case("KpfBiRiskOptionLegsPlain", "KpfBiRiskOptionLegs", 1),
    case("KpfBiRiskOptionLegsCut", "KpfBiRiskOptionLegs", 2),
    case("KpfBiRiskOptionLegsSearch", "KpfBiRiskOptionLegs", 3),
    case("KpfBiRiskOptionLegsAll", "KpfBiRiskOptionLegs", 4),
    entry("KpfOrderMatchHeldOption", "KpfOrderMatchBehindOption", &["match"]),
    entry("KpfOrderMatchWrittenOption", "KpfOrderMatchBehindOption", &["write", "stand"]),
    case("KpfBiStateChangeHeldOption", "KpfBiStateOptionBehind", 1),
    case("KpfBiStateCloseHeldOption", "KpfBiStateOptionBehind", 2),
    case("KpfBiStateMarkWrittenOption", "KpfBiStateOptionBehind", 3),
    case("KpfBiStateCloseWrittenOption", "KpfBiStateOptionBehind", 4),
    case("KpfBiStateNoPriceOne", "KpfBiStateNoPrice", 1),
    case("KpfBiStateNoPriceLegs", "KpfBiStateNoPrice", 2),
    case("KpfBiStateNoPriceOneBehind", "KpfBiStateNoPriceBehind", 1),
    case("KpfBiStateNoPriceLegsBehind", "KpfBiStateNoPriceBehind", 2),
    // (A token position of both margins: what cuts nothing, and a part or a step; the vault's two payments.)
    case("KpfBiStateTokenTake", "KpfBiStateTokenWithdraw", 1),
    case("KpfBiStateTokenCut", "KpfBiStateTokenWithdraw", 2),
    case("KpfBiPayVaultWhole", "KpfBiPayVaultNote", 1),
    case("KpfBiPayVaultPart", "KpfBiPayVaultNote", 2),
    // (The firm end of an order that names a reserve, of a market's one book and of a series' book: one source, told
    // apart by the length of the terms and by the match and the take whose copies it shows.)
    entry("KpfOrderEndFirmBehind", "KpfOrderEndBehind", &[]),
    entry("KpfOrderEndFirmOption", "KpfOrderEndBehind", &[]),
];

/// The scripts of their own the split made of entries of other sources: the end of a holder's order that names its
/// reserve (it was `KpfOrderMatchBehindOption`'s), and the give-back of a mark nobody applied (the three applies'
/// `back`, one of them all).
pub const OWN: [&str; 2] = ["KpfOrderEndHeldOption", "KpfBiGiveBackBehind"];

/// Every name of the folder, in the order a library's genesis writes them.
pub fn names() -> impl Iterator<Item = &'static str> {
    PARTS.iter().map(|p| p.name).chain(OWN)
}

/// The part of this name.
pub fn part(name: &str) -> Option<&'static Part> {
    PARTS.iter().find(|p| p.name == name)
}

/// The source of a part, or the name itself of any other script: what a reader matches a spend by.
pub fn whole_of(name: &'static str) -> &'static str {
    part(name).map(|p| p.source).unwrap_or(name)
}

/// The scripts of a library a name stands for: the parts of a source, or the script of that name.
pub fn parts_of(name: &'static str) -> Vec<&'static str> {
    let v: Vec<&'static str> = PARTS.iter().filter(|p| p.source == name).map(|p| p.name).collect();
    if v.is_empty() { vec![name] } else { v }
}

/// Of the scripts `name` stands for, the one whose copy a transaction wrote at its output `i` (a transaction that ran a
/// source's call wrote again the copy of the part it ran); else `name`.
pub fn written(tx: &kaspa_consensus_core::tx::Transaction, i: usize, name: &'static str) -> &'static str {
    parts_of(name).into_iter().find(|m| crate::bilateral_build::bilateral_script_spk(m).is_ok_and(|s| tx.outputs.get(i).is_some_and(|o| o.script_public_key == s))).unwrap_or(name)
}

/// The source of the script an input or a depth is labelled by, where it is a part; else the label.
pub fn whole_label(label: &str) -> String {
    part(label).map(|p| p.source).unwrap_or(label).to_string()
}

/// The bytes of a script, or of the longest part of a source (0: no script of a library).
pub fn most_len(name: &str) -> usize {
    let len = |n: &str| crate::bilateral_build::code_of(n).map(|c| c.len()).unwrap_or(0);
    PARTS.iter().filter(|p| p.source == name).map(|p| len(p.name)).max().unwrap_or_else(|| len(name))
}

/// Whether a name is a source of parts, and so no script of a library.
pub fn is_source(name: &str) -> bool {
    PARTS.iter().any(|p| p.source == name)
}

/// The case of a source a statement on a position of both margins runs. `ticket`: through the side's exit note.
fn state_case(source: &str, kind: i64, said: &[u8], ticket: bool, writer_behind: bool) -> Option<i64> {
    let at = |i: usize| said.get(i..i + 8).map(|b| i64::from_le_bytes(b.try_into().expect("eight bytes"))).unwrap_or(0);
    let (skip, cut) = (at(16), at(108));
    let step = kind == 3 && skip == 0 && cut != 0;
    Some(match source {
        "KpfBiState" if ticket => if kind == 4 { 4 } else { 5 },
        "KpfBiState" => if step || (kind == 2 && (skip != 0 || cut != 0)) { 3 } else if kind == 2 { 1 } else { 2 },
        "KpfBiStateBehind" if ticket => if kind == 4 { 4 } else { 3 },
        "KpfBiStateLegsBehind" | "KpfBiStateOption" if ticket => 3,
        "KpfBiStateBehind" | "KpfBiStateLegsBehind" | "KpfBiStateOption" => if step || kind == 2 { 1 } else { 2 },
        "KpfBiStateTokenWithdraw" => if kind == 3 || cut != 0 { 2 } else { 1 },
        "KpfBiStateOptionBehind" => (if step || kind == 2 { 1 } else { 2 }) + if writer_behind { 2 } else { 0 },
        _ => return None,
    })
}

fn of_case(source: &str, case: i64) -> Option<&'static str> {
    PARTS.iter().find(|p| p.source == source && p.case == Some(case)).map(|p| p.name)
}

/// The part that states `said` of the kind `kind` (`KpfBiState` and its twins of the other forms); of a position of an
/// option with a side behind, `writer_behind` says which.
pub fn state_part(source: &'static str, kind: i64, said: &[u8], ticket: bool, writer_behind: bool) -> &'static str {
    state_case(source, kind, said, ticket, writer_behind).and_then(|c| of_case(source, c)).unwrap_or(source)
}

/// The part that applies a statement of these outputs (41 bytes an entry).
pub fn apply_part(outs: &[u8]) -> &'static str {
    if outs.chunks(41).skip(1).any(|e| e.first() == Some(&2)) { "KpfStmtApplyVault" } else { "KpfStmtApplyPaid" }
}

/// The part of the companion a statement is answered beside: `proof` where one shows its `found`.
pub fn risk_part(source: &'static str, kind: i64, said: &[u8], proof: bool) -> &'static str {
    let at = |i: usize| said.get(i..i + 8).map(|b| i64::from_le_bytes(b.try_into().expect("eight bytes"))).unwrap_or(0);
    // (A withdrawal that names a leg takes it out whole, which the companion of several legs reads as a cut.)
    let out = kind == 2 && source == "KpfBiRiskOptionLegs";
    let cut = kind != 4 && (at(16) == 0 || out) && at(108) != 0;
    of_case(source, if cut { 2 } else if kind != 3 { 1 } else if proof { 3 } else { 4 }).unwrap_or(source)
}

/// The part of `source` that has the entry `entry` alone.
pub fn entry_part(source: &'static str, entry: &str) -> &'static str {
    PARTS.iter().find(|p| p.source == source && p.entries.contains(&entry)).map(|p| p.name).unwrap_or(source)
}

/// The script a call of `name`'s entry `entry` with these arguments runs: `name` itself, or of a source the part whose
/// case the arguments are. `None` where no part takes them.
pub fn part_of(name: &'static str, entry: &str, args: &[Arg]) -> Option<&'static str> {
    if !is_source(name) {
        return Some(name);
    }
    if PARTS.iter().any(|p| p.source == name && !p.entries.is_empty()) {
        return PARTS.iter().find(|p| p.source == name && p.entries.contains(&entry)).map(|p| p.name);
    }
    let abi = base(PARTS.iter().find(|p| p.source == name)?.name)?;
    let params = &abi.contracts.values().next()?.entries.get(entry)?.params;
    let arg = |n: &str| params.iter().position(|p| p.name == n).and_then(|i| args.get(i));
    let bytes = |n: &str| match arg(n) {
        Some(Arg::V(ArtifactValue::Bytes(b))) => b.clone(),
        _ => vec![],
    };
    let int = |n: &str| match arg(n) {
        Some(Arg::V(ArtifactValue::Int(v))) => *v,
        _ => 0,
    };
    let legs_in = |moving: &[u8]| moving.get(157..165).map(|b| i64::from_le_bytes(b.try_into().expect("eight bytes")) % 1_000).unwrap_or(0);
    let case = match name {
        "KpfBiState" | "KpfBiStateBehind" | "KpfBiStateLegsBehind" | "KpfBiStateOption" | "KpfBiStateOptionBehind" => {
            let who = bytes("who");
            let ticket = who.len() == 24 && if matches!(name, "KpfBiState" | "KpfBiStateOption") { who[8..16] != who[..8] } else { name != "KpfBiStateOptionBehind" && who[16..] != who[8..16] };
            let writer = bytes("moving").get(217..249).is_some_and(|b| b != [0; 32]);
            state_case(name, int("kind"), &bytes("said"), ticket, writer)?
        }
        "KpfBiStateTokenWithdraw" => state_case(name, int("kind"), &bytes("said"), false, false)?,
        // (A part's note has no owner: its call shows the vault's id there, the last of the token leg.)
        "KpfBiPayVaultNote" => if bytes("leg").get(112..144).is_some_and(|v| v == bytes("owner")) { 2 } else { 1 },
        "KpfStmtApply" => return Some(apply_part(&bytes("outs"))),
        "KpfBiRiskOption" | "KpfBiRiskOptionLegs" => return Some(risk_part(name, int("kind"), &bytes("said"), !bytes("proof").is_empty())),
        "KpfBiStateNoPrice" | "KpfBiStateNoPriceBehind" => if legs_in(&bytes("moving")) == 1 { 1 } else { 2 },
        "KpfResApplyLeftBilateral" => if bytes("leg").len() == 32 { 2 } else { 1 },
        "KpfResApplyLeftFeeBilateral" => if bytes("legs").len() <= 129 { 1 } else { 2 },
        "KpfResApplyLeftManyBilateral" => if bytes("legs").len() <= 222 { 1 } else { 2 },
        "KpfBiApplyWithdrawLegsBehind" => if bytes("legs").len() < 333 { 1 } else { 2 },
        "KpfOrderEndBehind" => return Some(if bytes("tpl").len() == 201 { "KpfOrderEndFirmBehind" } else { "KpfOrderEndFirmOption" }),
        _ => return None,
    };
    of_case(name, case)
}

/// The copy a call runs: `script`, held to be a copy of the part the call needs; or, of an engine test, a copy named by
/// the source (`any`), taken as a copy of that part.
pub fn resolved(script: &LibScript, name: &'static str, entry: &str, args: &[Arg]) -> Result<LibScript> {
    let need = part_of(name, entry, args).ok_or_else(|| Error::Invalid(format!("no script of the library takes this call of {name}.{entry}")))?;
    if script.s != need && !(is_source(name) && script.s == name) {
        return Err(Error::Invalid(format!("the script given is not a copy of {need} in this library (it is one of {})", script.s)));
    }
    Ok(LibScript { s: need, ..script.clone() })
}

/// Of the copies `scripts`, one of `name`; of a source, a copy of a part of it named by the source, which a builder takes
/// as a copy of whichever part its call runs (`resolved`). For the engine tests, whose worlds hold one copy a name.
pub fn any(scripts: &[LibScript], name: &str) -> Option<LibScript> {
    let source = PARTS.iter().find(|p| p.source == name).map(|p| p.source);
    match source {
        Some(source) => scripts.iter().find(|s| whole_of(s.s) == source).map(|s| LibScript { s: source, ..s.clone() }),
        None => scripts.iter().find(|s| s.s == name).cloned(),
    }
}

const MANIFEST_JSON: &str = include_str!("../../../contracts/artifacts/split/manifest.json");
include!("split_texts.rs");

pub fn manifest_text() -> &'static str {
    MANIFEST_JSON
}

/// (name, the artifact's text) of each.
pub fn artifact_texts() -> &'static [(&'static str, &'static str)] {
    &TEXTS
}

fn bases() -> &'static BTreeMap<&'static str, SilAbiArtifact> {
    static A: OnceLock<BTreeMap<&'static str, SilAbiArtifact>> = OnceLock::new();
    A.get_or_init(|| TEXTS.iter().map(|(n, t)| (*n, serde_json::from_str(t).unwrap_or_else(|e| panic!("contracts/artifacts/split/{n}.json: {e}")))).collect())
}

/// The pinned artifact of one of them (its ABI encodes the signature script of an entry).
pub fn base(name: &str) -> Option<&'static SilAbiArtifact> {
    bases().get(name)
}

/// The artifact that holds the entry `entry` of a script or of a source: the part that has it, or of a source of cases its
/// first (each has its source's entries and arguments).
pub fn base_of(name: &str, entry: &str) -> Option<&'static SilAbiArtifact> {
    let part = PARTS.iter().find(|p| p.source == name && (p.case.is_some() || p.entries.contains(&entry) || entry == "release"));
    crate::thin_artifacts::base(part.map(|p| p.name).unwrap_or(name))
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
    names().find(|n| *n == name)
}
