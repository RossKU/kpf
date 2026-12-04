//! The pinned compiled artifacts of the thin family (`contracts/artifacts/`): `KpfObject`, the one script of every
//! object, and the scripts of the operations as a library holds them. The compiler is not a dependency of this crate;
//! `kpf-artifacts` regenerates and checks these files.
//!
//! An object's script is `KpfObject`'s with two values of 32 bytes in it: the covenant id of the library whose scripts
//! may move it, and the hash of its state. A script of an operation has no value of its own: its bytes are the same
//! in every library, so its address is too.

use std::collections::BTreeMap;
use std::sync::OnceLock;

use serde::Deserialize;
use silverscript_abi::SilAbiArtifact;

const MANIFEST_JSON: &str = include_str!("../../../contracts/artifacts/manifest.json");
const TEXTS: [(&str, &str); 104] = [
    ("KpfObject", include_str!("../../../contracts/artifacts/KpfObject.json")),
    ("KpfTAdd", include_str!("../../../contracts/artifacts/KpfTAdd.json")),
    ("KpfTBoth", include_str!("../../../contracts/artifacts/KpfTBoth.json")),
    ("KpfTClose", include_str!("../../../contracts/artifacts/KpfTClose.json")),
    ("KpfTSettle", include_str!("../../../contracts/artifacts/KpfTSettle.json")),
    ("KpfTLate", include_str!("../../../contracts/artifacts/KpfTLate.json")),
    ("KpfTDispute", include_str!("../../../contracts/artifacts/KpfTDispute.json")),
    ("KpfTProve", include_str!("../../../contracts/artifacts/KpfTProve.json")),
    ("KpfTLiq", include_str!("../../../contracts/artifacts/KpfTLiq.json")),
    ("KpfTLiqSettle", include_str!("../../../contracts/artifacts/KpfTLiqSettle.json")),
    ("KpfTCure", include_str!("../../../contracts/artifacts/KpfTCure.json")),
    ("KpfTLiqDispute", include_str!("../../../contracts/artifacts/KpfTLiqDispute.json")),
    ("KpfTLiqProve", include_str!("../../../contracts/artifacts/KpfTLiqProve.json")),
    ("KpfTExit", include_str!("../../../contracts/artifacts/KpfTExit.json")),
    ("KpfTExitEnd", include_str!("../../../contracts/artifacts/KpfTExitEnd.json")),
    ("KpfTExitRefute", include_str!("../../../contracts/artifacts/KpfTExitRefute.json")),
    ("KpfTMatch", include_str!("../../../contracts/artifacts/KpfTMatch.json")),
    ("KpfTCancel", include_str!("../../../contracts/artifacts/KpfTCancel.json")),
    ("KpfTMerge", include_str!("../../../contracts/artifacts/KpfTMerge.json")),
    ("KpfTNovate", include_str!("../../../contracts/artifacts/KpfTNovate.json")),
    ("KpfTPlace", include_str!("../../../contracts/artifacts/KpfTPlace.json")),
    ("KpfTOpen", include_str!("../../../contracts/artifacts/KpfTOpen.json")),
    ("KpfTJoin", include_str!("../../../contracts/artifacts/KpfTJoin.json")),
    ("KpfTTurn", include_str!("../../../contracts/artifacts/KpfTTurn.json")),
    ("KpfTFold", include_str!("../../../contracts/artifacts/KpfTFold.json")),
    ("KpfTLeave", include_str!("../../../contracts/artifacts/KpfTLeave.json")),
    ("KpfTReplace", include_str!("../../../contracts/artifacts/KpfTReplace.json")),
    ("KpfPriceWrite", include_str!("../../../contracts/artifacts/KpfPriceWrite.json")),
    ("KpfPriceWriteExpiry", include_str!("../../../contracts/artifacts/KpfPriceWriteExpiry.json")),
    ("KpfResPutRowOption", include_str!("../../../contracts/artifacts/KpfResPutRowOption.json")),
    ("KpfResRemoveRowOption", include_str!("../../../contracts/artifacts/KpfResRemoveRowOption.json")),
    ("KpfResAnswerRowOption", include_str!("../../../contracts/artifacts/KpfResAnswerRowOption.json")),
    ("KpfBackedOpenLegOption", include_str!("../../../contracts/artifacts/KpfBackedOpenLegOption.json")),
    ("KpfResApplyLeftOption", include_str!("../../../contracts/artifacts/KpfResApplyLeftOption.json")),
    ("KpfResApplyLeftManyOption", include_str!("../../../contracts/artifacts/KpfResApplyLeftManyOption.json")),
    ("KpfResApplyLeftOptionCalled", include_str!("../../../contracts/artifacts/KpfResApplyLeftOptionCalled.json")),
    ("KpfResApplyLeftManyOptionCalled", include_str!("../../../contracts/artifacts/KpfResApplyLeftManyOptionCalled.json")),
    ("KpfResVoidLeftOption", include_str!("../../../contracts/artifacts/KpfResVoidLeftOption.json")),
    ("KpfResWriteExpiry", include_str!("../../../contracts/artifacts/KpfResWriteExpiry.json")),
    ("KpfBackedExpireLeg", include_str!("../../../contracts/artifacts/KpfBackedExpireLeg.json")),
    ("KpfOfferPlace", include_str!("../../../contracts/artifacts/KpfOfferPlace.json")),
    ("KpfOfferTake", include_str!("../../../contracts/artifacts/KpfOfferTake.json")),
    ("KpfOfferTakePart", include_str!("../../../contracts/artifacts/KpfOfferTakePart.json")),
    ("KpfOfferCancel", include_str!("../../../contracts/artifacts/KpfOfferCancel.json")),
    ("KpfBidPlace", include_str!("../../../contracts/artifacts/KpfBidPlace.json")),
    ("KpfBidHit", include_str!("../../../contracts/artifacts/KpfBidHit.json")),
    ("KpfBidHitPart", include_str!("../../../contracts/artifacts/KpfBidHitPart.json")),
    ("KpfBidCancel", include_str!("../../../contracts/artifacts/KpfBidCancel.json")),
    ("KpfBackedNet", include_str!("../../../contracts/artifacts/KpfBackedNet.json")),
    ("KpfLibCopy", include_str!("../../../contracts/artifacts/KpfLibCopy.json")),
    ("KpfPriceCite", include_str!("../../../contracts/artifacts/KpfPriceCite.json")),
    ("KpfStmtState", include_str!("../../../contracts/artifacts/KpfStmtState.json")),
    ("KpfStmtApply", include_str!("../../../contracts/artifacts/KpfStmtApply.json")),
    ("KpfStmtDispute", include_str!("../../../contracts/artifacts/KpfStmtDispute.json")),
    ("KpfStmtVoid", include_str!("../../../contracts/artifacts/KpfStmtVoid.json")),
    ("KpfStmtAnswerWithdrawTwoLegs", include_str!("../../../contracts/artifacts/KpfStmtAnswerWithdrawTwoLegs.json")),
    ("KpfStmtDisputePoint", include_str!("../../../contracts/artifacts/KpfStmtDisputePoint.json")),
    ("KpfStmtAnswerRow", include_str!("../../../contracts/artifacts/KpfStmtAnswerRow.json")),
    ("KpfStmtAnswerPrice", include_str!("../../../contracts/artifacts/KpfStmtAnswerPrice.json")),
    ("KpfStmtAnswerWithdraw", include_str!("../../../contracts/artifacts/KpfStmtAnswerWithdraw.json")),
    ("KpfStmtAnswerClose", include_str!("../../../contracts/artifacts/KpfStmtAnswerClose.json")),
    ("KpfStmtVoidWrongKind", include_str!("../../../contracts/artifacts/KpfStmtVoidWrongKind.json")),
    ("KpfResOpen", include_str!("../../../contracts/artifacts/KpfResOpen.json")),
    ("KpfBackedOpen", include_str!("../../../contracts/artifacts/KpfBackedOpen.json")),
    ("KpfBackedDeposit", include_str!("../../../contracts/artifacts/KpfBackedDeposit.json")),
    ("KpfBackedHandOver", include_str!("../../../contracts/artifacts/KpfBackedHandOver.json")),
    ("KpfBackedMerge", include_str!("../../../contracts/artifacts/KpfBackedMerge.json")),
    ("KpfBackedCloseEmpty", include_str!("../../../contracts/artifacts/KpfBackedCloseEmpty.json")),
    ("KpfResAnswerWithdraw", include_str!("../../../contracts/artifacts/KpfResAnswerWithdraw.json")),
    ("KpfResAnswerRow", include_str!("../../../contracts/artifacts/KpfResAnswerRow.json")),
    ("KpfResAnswerCall", include_str!("../../../contracts/artifacts/KpfResAnswerCall.json")),
    ("KpfResCallClose", include_str!("../../../contracts/artifacts/KpfResCallClose.json")),
    ("KpfResCallCloseOneLeg", include_str!("../../../contracts/artifacts/KpfResCallCloseOneLeg.json")),
    ("KpfBidMatch", include_str!("../../../contracts/artifacts/KpfBidMatch.json")),
    ("KpfBidHitOffered", include_str!("../../../contracts/artifacts/KpfBidHitOffered.json")),
    ("KpfBidMatchPart", include_str!("../../../contracts/artifacts/KpfBidMatchPart.json")),
    ("KpfResCallPay", include_str!("../../../contracts/artifacts/KpfResCallPay.json")),
    ("KpfResCallVoidOpenLeg", include_str!("../../../contracts/artifacts/KpfResCallVoidOpenLeg.json")),
    ("KpfResAnswerPrice", include_str!("../../../contracts/artifacts/KpfResAnswerPrice.json")),
    ("KpfResVoidWithdrawByNote", include_str!("../../../contracts/artifacts/KpfResVoidWithdrawByNote.json")),
    ("KpfResApplyLeft", include_str!("../../../contracts/artifacts/KpfResApplyLeft.json")),
    ("KpfResApplyLeftCalled", include_str!("../../../contracts/artifacts/KpfResApplyLeftCalled.json")),
    ("KpfResPayIou", include_str!("../../../contracts/artifacts/KpfResPayIou.json")),
    ("KpfResApplyLeftMany", include_str!("../../../contracts/artifacts/KpfResApplyLeftMany.json")),
    ("KpfResApplyLeftManyCalled", include_str!("../../../contracts/artifacts/KpfResApplyLeftManyCalled.json")),
    ("KpfBackedAnswerRow", include_str!("../../../contracts/artifacts/KpfBackedAnswerRow.json")),
    ("KpfBackedAnswerWithdrawClose", include_str!("../../../contracts/artifacts/KpfBackedAnswerWithdrawClose.json")),
    ("KpfBackedAnswerSplit", include_str!("../../../contracts/artifacts/KpfBackedAnswerSplit.json")),
    ("KpfBackedAnswerMark", include_str!("../../../contracts/artifacts/KpfBackedAnswerMark.json")),
    ("KpfBackedAnswerTokenOut", include_str!("../../../contracts/artifacts/KpfBackedAnswerTokenOut.json")),
    ("KpfBackedPayOwed", include_str!("../../../contracts/artifacts/KpfBackedPayOwed.json")),
    ("KpfBackedDepositToken", include_str!("../../../contracts/artifacts/KpfBackedDepositToken.json")),
    ("KpfBackedPayVaultNote", include_str!("../../../contracts/artifacts/KpfBackedPayVaultNote.json")),
    ("KpfResApplyMark", include_str!("../../../contracts/artifacts/KpfResApplyMark.json")),
    ("KpfResApplyMarkCalled", include_str!("../../../contracts/artifacts/KpfResApplyMarkCalled.json")),
    ("KpfBackedOpenLeg", include_str!("../../../contracts/artifacts/KpfBackedOpenLeg.json")),
    ("KpfBackedAnswerOpenLeg", include_str!("../../../contracts/artifacts/KpfBackedAnswerOpenLeg.json")),
    ("KpfBackedCancelLeg", include_str!("../../../contracts/artifacts/KpfBackedCancelLeg.json")),
    ("KpfResVoidWithdrawByOpenLeg", include_str!("../../../contracts/artifacts/KpfResVoidWithdrawByOpenLeg.json")),
    ("KpfResVoidLeft", include_str!("../../../contracts/artifacts/KpfResVoidLeft.json")),
    ("KpfFeeSweep", include_str!("../../../contracts/artifacts/KpfFeeSweep.json")),
    ("KpfFeePay", include_str!("../../../contracts/artifacts/KpfFeePay.json")),
    ("KpfPriceNote", include_str!("../../../contracts/artifacts/KpfPriceNote.json")),
    ("KpfFeePool", include_str!("../../../contracts/artifacts/KpfFeePool.json")),
];

/// The object's script.
pub const SLOT: &str = "KpfObject";
/// Where a library's oracle fees merge: an object under the library's own id, written at its genesis.
pub const FEE_POOL: &str = "KpfFeePool";
/// A price the committee signed, written once under the library's id by `KpfPriceWrite` and cited by `KpfPriceCite`.
pub const NOTE: &str = "KpfPriceNote";
/// The scripts that take no oracle fees of their own use: they collect them.
pub const COLLECTORS: [&str; 2] = ["KpfFeeSweep", "KpfFeePay"];
/// The thin position family's scripts: the form before the position (two legs at most, orders matched in pairs,
/// docs/ARCHITECTURE-CLEARING.md, 11). They are not in a library (review T18, W1; 29 November 2026): a build with
/// the feature `legacy` writes them in its genesis as before, for that family's tests.
pub const POSITIONS: [&str; 26] = ["KpfTAdd", "KpfTBoth", "KpfTClose", "KpfTSettle", "KpfTLate", "KpfTDispute", "KpfTProve", "KpfTLiq", "KpfTLiqSettle", "KpfTCure", "KpfTLiqDispute", "KpfTLiqProve", "KpfTExit", "KpfTExitEnd", "KpfTExitRefute", "KpfTMatch", "KpfTCancel", "KpfTMerge", "KpfTNovate", "KpfTPlace", "KpfTOpen", "KpfTJoin", "KpfTTurn", "KpfTFold", "KpfTLeave", "KpfTReplace"];
/// Where the source of a script is, under `contracts/`: the thin position family's are in `legacy/positions/`, the
/// committee's four (`committee_artifacts::COMMITTEE`) in `committee/`, the others beside `KpfObject.sil`. (The
/// artifacts are all in `contracts/artifacts/`, the committee's in its `committee/`.)
pub fn source_path(name: &str) -> String {
    if POSITIONS.contains(&name) {
        format!("legacy/positions/{name}.sil")
    } else if crate::committee_artifacts::COMMITTEE.contains(&name) {
        format!("committee/{name}.sil")
    } else {
        format!("{name}.sil")
    }
}
/// The scripts of a library, in the order its genesis writes them.
#[cfg(not(feature = "legacy"))]
pub const SCRIPTS: [&str; 75] = ["KpfPriceWrite", "KpfPriceWriteExpiry", "KpfPriceCite", "KpfStmtState", "KpfStmtApply", "KpfStmtDispute", "KpfStmtVoid", "KpfStmtAnswerWithdrawTwoLegs", "KpfStmtVoidWrongKind", "KpfStmtDisputePoint", "KpfStmtAnswerRow", "KpfStmtAnswerPrice", "KpfStmtAnswerWithdraw", "KpfStmtAnswerClose", "KpfResOpen", "KpfBackedOpen", "KpfBackedDeposit", "KpfBackedHandOver", "KpfBackedMerge", "KpfBackedCloseEmpty", "KpfResAnswerWithdraw", "KpfResAnswerRow", "KpfResAnswerCall", "KpfResCallClose", "KpfResCallPay", "KpfResCallVoidOpenLeg", "KpfResAnswerPrice", "KpfResVoidWithdrawByNote", "KpfResApplyLeft", "KpfResApplyLeftCalled", "KpfResPayIou", "KpfResApplyLeftMany", "KpfResApplyLeftManyCalled", "KpfResVoidLeft", "KpfBackedAnswerRow", "KpfBackedAnswerWithdrawClose", "KpfBackedAnswerSplit", "KpfBackedAnswerMark", "KpfBackedAnswerTokenOut", "KpfBackedPayOwed", "KpfBackedDepositToken", "KpfBackedPayVaultNote", "KpfResApplyMark", "KpfResApplyMarkCalled", "KpfBackedOpenLeg", "KpfBackedAnswerOpenLeg", "KpfBackedCancelLeg", "KpfResVoidWithdrawByOpenLeg", "KpfResPutRowOption", "KpfResRemoveRowOption", "KpfResAnswerRowOption", "KpfBackedOpenLegOption", "KpfResApplyLeftOption", "KpfResApplyLeftManyOption", "KpfResApplyLeftOptionCalled", "KpfResApplyLeftManyOptionCalled", "KpfResVoidLeftOption", "KpfResWriteExpiry", "KpfBackedExpireLeg", "KpfOfferPlace", "KpfBidPlace", "KpfBackedNet", "KpfLibCopy", "KpfFeeSweep", "KpfFeePay", "KpfResCallCloseOneLeg", "KpfBidMatch", "KpfBidMatchPart", "KpfOfferTake", "KpfOfferTakePart", "KpfOfferCancel", "KpfBidHit", "KpfBidHitPart", "KpfBidCancel", "KpfBidHitOffered"];
/// The scripts of a library, in the order its genesis writes them (with the thin position family's: the feature `legacy`).
#[cfg(feature = "legacy")]
pub const SCRIPTS: [&str; 101] = ["KpfTAdd", "KpfTBoth", "KpfTClose", "KpfTSettle", "KpfTLate", "KpfTDispute", "KpfTProve", "KpfTLiq", "KpfTLiqSettle", "KpfTCure", "KpfTLiqDispute", "KpfTLiqProve", "KpfTExit", "KpfTExitEnd", "KpfTExitRefute", "KpfTMatch", "KpfTCancel", "KpfTMerge", "KpfTNovate", "KpfTPlace", "KpfTOpen", "KpfTJoin", "KpfTTurn", "KpfTFold", "KpfTLeave", "KpfTReplace", "KpfPriceWrite", "KpfPriceWriteExpiry", "KpfPriceCite", "KpfStmtState", "KpfStmtApply", "KpfStmtDispute", "KpfStmtVoid", "KpfStmtAnswerWithdrawTwoLegs", "KpfStmtVoidWrongKind", "KpfStmtDisputePoint", "KpfStmtAnswerRow", "KpfStmtAnswerPrice", "KpfStmtAnswerWithdraw", "KpfStmtAnswerClose", "KpfResOpen", "KpfBackedOpen", "KpfBackedDeposit", "KpfBackedHandOver", "KpfBackedMerge", "KpfBackedCloseEmpty", "KpfResAnswerWithdraw", "KpfResAnswerRow", "KpfResAnswerCall", "KpfResCallClose", "KpfResCallPay", "KpfResCallVoidOpenLeg", "KpfResAnswerPrice", "KpfResVoidWithdrawByNote", "KpfResApplyLeft", "KpfResApplyLeftCalled", "KpfResPayIou", "KpfResApplyLeftMany", "KpfResApplyLeftManyCalled", "KpfResVoidLeft", "KpfBackedAnswerRow", "KpfBackedAnswerWithdrawClose", "KpfBackedAnswerSplit", "KpfBackedAnswerMark", "KpfBackedAnswerTokenOut", "KpfBackedPayOwed", "KpfBackedDepositToken", "KpfBackedPayVaultNote", "KpfResApplyMark", "KpfResApplyMarkCalled", "KpfBackedOpenLeg", "KpfBackedAnswerOpenLeg", "KpfBackedCancelLeg", "KpfResVoidWithdrawByOpenLeg", "KpfResPutRowOption", "KpfResRemoveRowOption", "KpfResAnswerRowOption", "KpfBackedOpenLegOption", "KpfResApplyLeftOption", "KpfResApplyLeftManyOption", "KpfResApplyLeftOptionCalled", "KpfResApplyLeftManyOptionCalled", "KpfResVoidLeftOption", "KpfResWriteExpiry", "KpfBackedExpireLeg", "KpfOfferPlace", "KpfBidPlace", "KpfBackedNet", "KpfLibCopy", "KpfFeeSweep", "KpfFeePay", "KpfResCallCloseOneLeg", "KpfBidMatch", "KpfBidMatchPart", "KpfOfferTake", "KpfOfferTakePart", "KpfOfferCancel", "KpfBidHit", "KpfBidHitPart", "KpfBidCancel", "KpfBidHitOffered"];

/// (name, the artifact's text) of the pinned artifacts.
pub fn artifact_texts() -> &'static [(&'static str, &'static str)] {
    &TEXTS
}

pub fn manifest_text() -> &'static str {
    MANIFEST_JSON
}

#[derive(Clone, Debug, Deserialize)]
pub struct TContract {
    pub source: String,
    pub source_sha256: String,
    pub artifact: String,
    pub artifact_sha256: String,
    pub script_len: usize,
}

/// Where the two values of an object's script are.
#[derive(Clone, Debug, Deserialize)]
pub struct TSlot {
    pub lib_at: usize,
    pub state_at: usize,
    pub sample_lib: String,
    pub sample_state: String,
}

/// Where the writer's key is in a price note's script (the state's hash is where an object's is).
#[derive(Clone, Debug, Deserialize)]
pub struct TNote {
    pub owner_at: usize,
    pub sample_owner: String,
}

#[derive(Clone, Debug, Deserialize)]
pub struct TManifest {
    pub format: String,
    pub compiler: String,
    pub slot: TSlot,
    pub note: TNote,
    pub contracts: BTreeMap<String, TContract>,
}

pub fn manifest() -> &'static TManifest {
    static M: OnceLock<TManifest> = OnceLock::new();
    M.get_or_init(|| serde_json::from_str(MANIFEST_JSON).expect("contracts/artifacts/manifest.json"))
}

fn bases() -> &'static BTreeMap<&'static str, SilAbiArtifact> {
    static A: OnceLock<BTreeMap<&'static str, SilAbiArtifact>> = OnceLock::new();
    A.get_or_init(|| TEXTS.iter().map(|(n, t)| (*n, serde_json::from_str(t).unwrap_or_else(|e| panic!("contracts/artifacts/{n}.json: {e}")))).collect())
}

/// The pinned artifact of a contract of the family (its ABI encodes the signature script of an entry).
pub fn base(name: &str) -> Option<&'static SilAbiArtifact> {
    let b = bases().get(name);
    // (The scripts of bilateral positions are found here too: `bilateral_artifacts`.)
    let b = b.or_else(|| crate::bilateral_artifacts::base(name));
    // (And those of a reserve on either side: `either_artifacts`.)
    b.or_else(|| crate::either_artifacts::base(name))
}

fn code(a: &SilAbiArtifact) -> Vec<u8> {
    a.contracts.values().next().expect("one contract").compiled.bytecode.clone()
}

/// The scripts of the family as bytes.
#[derive(Clone, Debug)]
pub struct TKit {
    /// `KpfObject` with the manifest's sample values.
    slot: Vec<u8>,
    lib_at: usize,
    state_at: usize,
    scripts: BTreeMap<&'static str, Vec<u8>>,
    /// `KpfFeePool` with the manifest's sample state.
    fee_pool: Vec<u8>,
    /// `KpfPriceNote` with the manifest's sample state and writer.
    note: Vec<u8>,
    owner_at: usize,
}

pub fn kit() -> &'static TKit {
    static K: OnceLock<TKit> = OnceLock::new();
    K.get_or_init(|| {
        let m = manifest();
        let slot = code(&bases()[SLOT]);
        assert!(m.slot.lib_at + 32 <= slot.len() && m.slot.state_at + 32 <= slot.len() && (m.slot.lib_at >= m.slot.state_at + 32 || m.slot.state_at >= m.slot.lib_at + 32), "the slot's two values");
        TKit { slot, lib_at: m.slot.lib_at, state_at: m.slot.state_at, scripts: SCRIPTS.iter().map(|n| (*n, code(&bases()[n]))).collect(), fee_pool: code(&bases()[FEE_POOL]), note: code(&bases()[NOTE]), owner_at: m.note.owner_at }
    })
}

impl TKit {
    /// The script of an object of the library `lib` whose state hashes to `state`.
    pub fn object(&self, lib: &[u8; 32], state: &[u8; 32]) -> Vec<u8> {
        let mut s = self.slot.clone();
        s[self.lib_at..self.lib_at + 32].copy_from_slice(lib);
        s[self.state_at..self.state_at + 32].copy_from_slice(state);
        s
    }

    /// (the library's id, the state's hash) of a script, if it is an object's.
    pub fn read(&self, script: &[u8]) -> Option<([u8; 32], [u8; 32])> {
        if script.len() != self.slot.len() {
            return None;
        }
        let lib: [u8; 32] = script[self.lib_at..self.lib_at + 32].try_into().ok()?;
        let state: [u8; 32] = script[self.state_at..self.state_at + 32].try_into().ok()?;
        (self.object(&lib, &state) == script).then_some((lib, state))
    }

    /// The script of a library's fee pool whose state hashes to `state` (the same in every library: it holds no id).
    pub fn fee_pool(&self, state: &[u8; 32]) -> Vec<u8> {
        let mut s = self.fee_pool.clone();
        s[self.state_at..self.state_at + 32].copy_from_slice(state);
        s
    }

    /// The script of a price note whose state hashes to `state`, written by `owner` (the same in every library).
    pub fn note(&self, state: &[u8; 32], owner: &[u8; 32]) -> Vec<u8> {
        let mut s = self.note.clone();
        s[self.state_at..self.state_at + 32].copy_from_slice(state);
        s[self.owner_at..self.owner_at + 32].copy_from_slice(owner);
        s
    }

    /// (the state's hash, the writer's key) of a script, if it is a price note's.
    pub fn read_note(&self, script: &[u8]) -> Option<([u8; 32], [u8; 32])> {
        if script.len() != self.note.len() {
            return None;
        }
        let state: [u8; 32] = script[self.state_at..self.state_at + 32].try_into().ok()?;
        let owner: [u8; 32] = script[self.owner_at..self.owner_at + 32].try_into().ok()?;
        (self.note(&state, &owner) == script).then_some((state, owner))
    }

    /// The state's hash of a script, if it is a fee pool's.
    pub fn read_fee_pool(&self, script: &[u8]) -> Option<[u8; 32]> {
        if script.len() != self.fee_pool.len() {
            return None;
        }
        let state: [u8; 32] = script[self.state_at..self.state_at + 32].try_into().ok()?;
        (self.fee_pool(&state) == script).then_some(state)
    }

    /// The length of every object's script (what a script of the library is told to read of an input).
    pub fn object_len(&self) -> usize {
        self.slot.len()
    }

    /// The bytes of a script of the library.
    pub fn script(&self, name: &str) -> Option<&[u8]> {
        self.scripts.get(name).map(|v| v.as_slice())
    }
}
