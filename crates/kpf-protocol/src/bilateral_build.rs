//! The builders of bilateral positions, steps 1 and 2, several legs and the offered side (docs/DESIGN-BILATERAL-STEP1.md 7.2,
//! -STEP2.md 6.2, DESIGN-STEP2-LEGS.md 5.2, DESIGN-STEP3-OFFERED.md 6.2): a library that holds the
//! default library's scripts and the fourteen (89: one library, the testnet's expedient), a bilateral registry (anchors of tag 28),
//! an order placed, two orders matched, an order cancelled or refunded, margin added, a position closed by both; and a
//! statement on a bilateral position, its answers, its application or end, a side handed to a newcomer, two positions
//! merged and two legs netted; a side offered by a note, the note cancelled or refunded, and the side taken. Each
//! builds one transaction for the engine; nothing here sends one (the bilateral commands send them, on testnet-10
//! alone) and nothing here verifies one at the engine (the tests and the commands do).
//!
//! Every operation has the shape of the library's: the objects first (`KpfObject.go`, which accepts a script of its
//! library that names it), then a copy of the operation's script (which goes on at its own index), then the
//! payer's coins; the change last.

use kaspa_consensus_core::tx::{ScriptPublicKey, Transaction, UtxoEntry};
use kaspa_consensus_core::Hash;
use kaspa_txscript::pay_to_script_hash_script;
use silverscript_abi::ArtifactValue;

use crate::error::{invalid, Error, Result};
use crate::oracle_build::{OBuilt, ODraft, OLive, OPlan, OWhich};
use crate::state::sm8;
use crate::committee::blake2b;
use crate::cross::XLeg;
use crate::thin::{leg_bytes, ORACLE_FEE};
use crate::thin_artifacts::{self as pinned, COLLECTORS, FEE_POOL, SCRIPTS, SLOT};
use crate::thin_build::{fee_pool_spk, genesis_fee_pool, hash_spk, Anchor, FeePoolOf, LibScript, Payer, ANCHOR_VALUE_MIN, COPIES_MAX, COPY_MANY, GENESIS_MAGIC, SCRIPT_VALUE_MIN};
use crate::tx::{Arg, FeeMode, KeyUtxo};
use crate::bilateral::{anchor_bilateral_hash, both_paid, is_step, offer_place_refusal, PosWithdraw, By, Pointed, Shown, Statement, Bilateral, BilateralEnd, BilateralMatched, BilateralNet, BilateralOffer, BilateralOrder, BilateralRest, BilateralTerms, IDLE_DAA, KIND_POSITION_CLOSE, KIND_POSITION_LIQUIDATE, KIND_POSITION_WITHDRAW, fee_leg_bytes};
use crate::bilateral_artifacts::{self as bilateral_pinned, BILATERAL, OUT};

fn iv(v: i64) -> Arg {
    Arg::V(ArtifactValue::Int(v))
}

fn bv(b: Vec<u8>) -> Arg {
    Arg::V(ArtifactValue::Bytes(b))
}

/// The bytes of a script of a library with the fourteen: the default library's, or one of the fourteen.
pub fn code_of(name: &str) -> Result<&'static [u8]> {
    pinned::kit().script(name).or_else(|| bilateral_pinned::script(name)).or_else(|| crate::either_artifacts::script(name)).or_else(|| crate::token_artifacts::script(name)).or_else(|| crate::option_artifacts::script(name)).or_else(|| crate::silence_artifacts::script(name)).or_else(|| crate::hold_artifacts::script(name)).ok_or_else(|| Error::Invalid(format!("{name} is not a script of a library with bilateral positions")))
}

/// The address of a script of such a library (the same in every library).
pub fn bilateral_script_spk(name: &str) -> Result<ScriptPublicKey> {
    Ok(pay_to_script_hash_script(code_of(name)?))
}

/// The eight shared scripts that no object of the live forms reaches: the statement machinery of the 171-byte family
/// and of the thin position family (a statement of `KpfStmtState`, a whole dispute, kind 1's answer and its void, and
/// the answers of a price, a withdrawal and a close of an object of 138, 171 or 180 bytes) and the price note of an
/// option's day. No live script holds their addresses, and no live builder, loop, watch or reader spends a copy of one.
/// A library of the live forms written before 8 December 2026 holds them; a new one does not (docs/DESIGN-RESERVE-SOUND.md,
/// "As built, the live library without the 171 family").
pub const LEFT_SHARED: [&str; 8] = ["KpfPriceWriteExpiry", "KpfStmtState", "KpfStmtDispute", "KpfStmtAnswerWithdrawTwoLegs", "KpfStmtVoidWrongKind", "KpfStmtAnswerPrice", "KpfStmtAnswerWithdraw", "KpfStmtAnswerClose"];

/// The scripts of a library of the live forms, in the order its genesis writes them: the ten shared scripts a live
/// object reaches (`SHARED` less `LEFT_SHARED`), the nineteen of both margins in the position (the sort's out the
/// last: docs/DESIGN-SORT-LIVE.md, "As built, S1") and the twenty-eight of a reserve on either side, then the five of
/// token collateral on the form of both margins in the position (`token_artifacts::TOKEN`, docs/DESIGN-TOKEN-LIVE.md,
/// "As built, T1") and the three of the 249 form (`token_artifacts::TOKEN_BEHIND`, "As built, T2"), and the two of a
/// withdrawal of a token position of both margins (`token_artifacts::TOKEN_WITHDRAW`, "As built, T3") and the hand-over
/// of a token position of the 249 form (`token_artifacts::TOKEN_HAND`), then the seven of options on the form of both
/// margins (`option_artifacts::OPTION`, docs/DESIGN-OPTIONS.md, "As built, O1") and the four of merges of options and
/// their legs (`option_artifacts::OPTION_LEGS`, "As built, O2"), then the four of the holder behind its reserve
/// (`option_artifacts::OPTION_BEHIND`, "As built, O3a") and the three of the writer behind (`option_artifacts::
/// OPTION_WRITER`, "As built, O3b"), then the four of the committee's silence (`silence_artifacts::SILENCE`,
/// docs/DESIGN-SILENCE.md, "As built"), then the hold of a statement that stands again (`hold_artifacts::HOLD`,
/// docs/DESIGN-STAKE-CAP.md, "As built"): 91 since the hold (90 since the silence, 86 since O3b, 83 since O3a; 79 since the review line, the out among them, was joined
/// to O2; 78 before, 74 before O2, 67 before O1, 66 before the hand-over, 64 before T3, 61 before T2; the review line's
/// own was 62). Nothing of the 171-byte family (docs/DESIGN-RESERVE-SOUND.md, "As built, the live library without
/// the 171 family").
pub fn bilateral_lib_names() -> Vec<&'static str> {
    pinned::SHARED.iter().filter(|n| !LEFT_SHARED.contains(n)).chain(BILATERAL.iter()).chain(crate::either_artifacts::EITHER.iter()).chain(crate::token_artifacts::TOKEN.iter()).chain(crate::token_artifacts::TOKEN_BEHIND.iter()).chain(crate::token_artifacts::TOKEN_WITHDRAW.iter()).chain(crate::token_artifacts::TOKEN_HAND.iter()).chain(crate::option_artifacts::OPTION.iter()).chain(crate::option_artifacts::OPTION_LEGS.iter()).chain(crate::option_artifacts::OPTION_BEHIND.iter()).chain(crate::option_artifacts::OPTION_WRITER.iter()).chain(crate::silence_artifacts::SILENCE.iter()).chain(crate::hold_artifacts::HOLD.iter()).copied().collect()
}

/// Whether a library (by the scripts its genesis wrote) has the hold of a statement that stands again
/// (docs/DESIGN-STAKE-CAP.md, "As built"): one written before it (of 90 or fewer) freezes nothing.
pub fn lib_has_hold(scripts: &[LibScript]) -> bool {
    crate::hold_artifacts::HOLD.iter().all(|n| scripts.iter().any(|s| s.s == *n))
}

/// Whether a library (by the scripts its genesis wrote) has the four of the committee's silence (docs/DESIGN-SILENCE.md,
/// "As built"): one written before them (of 86 or fewer) takes no statement of no price.
pub fn lib_has_silence(scripts: &[LibScript]) -> bool {
    crate::silence_artifacts::SILENCE.iter().all(|n| scripts.iter().any(|s| s.s == *n))
}

/// Whether a library (by the scripts its genesis wrote) has the three of O3b (docs/DESIGN-OPTIONS.md, "As built, O3b"):
/// one written before them holds no option position with the writer behind its reserve.
pub fn lib_has_option_writer(scripts: &[LibScript]) -> bool {
    crate::option_artifacts::OPTION_WRITER.iter().all(|n| scripts.iter().any(|s| s.s == *n))
}

/// Whether a library (by the scripts its genesis wrote) has the four of O3a (docs/DESIGN-OPTIONS.md, "As built, O3a"):
/// one written before them (of 79 or fewer) holds no option position with the holder behind its reserve.
pub fn lib_has_option_behind(scripts: &[LibScript]) -> bool {
    crate::option_artifacts::OPTION_BEHIND.iter().all(|n| scripts.iter().any(|s| s.s == *n))
}

/// Whether a library (by the scripts its genesis wrote) has the four of O2 (docs/DESIGN-OPTIONS.md, "As built, O2"): one
/// written before them (of 74 or fewer) merges no position of options and holds none of several legs.
pub fn lib_has_option_legs(scripts: &[LibScript]) -> bool {
    crate::option_artifacts::OPTION_LEGS.iter().all(|n| scripts.iter().any(|s| s.s == *n))
}

/// Whether a library (by the scripts its genesis wrote) has the seven of options (docs/DESIGN-OPTIONS.md, "As built,
/// O1"): one written before them (of 67 or fewer) holds no option position.
pub fn lib_has_option(scripts: &[LibScript]) -> bool {
    crate::option_artifacts::OPTION.iter().all(|n| scripts.iter().any(|s| s.s == *n))
}

/// The scripts a library of the live forms written before 8 December 2026 holds, in the order its genesis wrote them:
/// the default library's 75 (the eighteen shared and the 171-byte family's fifty-seven), then the nineteen and the
/// thirty (124; 122 before the two of a mark, and fewer before: `bilateral_lib_check`), without the companion of a mark
/// with both sides behind, which came after (`SETTLE_BEHIND`), the apply of a mark of several legs, after that
/// (`LEGS_BEHIND`), and the sort's out (`OUT`). The 75 are the last of `SCRIPTS`: with the feature
/// `legacy` it holds the thin position family's twenty-six before them (review IR10-8).
pub fn bilateral_lib_names_before() -> Vec<&'static str> {
    SCRIPTS[SCRIPTS.len() - 75..].iter().chain(BILATERAL.iter().filter(|n| !OUT.contains(n))).chain(crate::either_artifacts::EITHER.iter().filter(|n| !crate::either_artifacts::SETTLE_BEHIND.contains(n) && !crate::either_artifacts::LEGS_BEHIND.contains(n))).copied().collect()
}

/// Whether a library (by the scripts its genesis wrote) has the companion of a mark with both sides behind
/// (`KpfResSettleBilateral`): one written before it (the 59 of 8 December 2026, or the 124 before) marks a position of one
/// side behind alone.
pub fn lib_has_settle(scripts: &[LibScript]) -> bool {
    crate::either_artifacts::SETTLE_BEHIND.iter().all(|n| scripts.iter().any(|s| s.s == *n))
}

/// Whether a library (by the scripts its genesis wrote) has the apply of a mark of several legs behind a reserve
/// (`KpfBiApplyWithdrawLegsBehind`, docs/DESIGN-LAYOUT-W3.md, "As built, build LEGS"): one written before it marks a
/// position of one leg alone.
pub fn lib_has_legs(scripts: &[LibScript]) -> bool {
    crate::either_artifacts::LEGS_BEHIND.iter().all(|n| scripts.iter().any(|s| s.s == *n))
}

/// Whether a library (by the scripts its genesis wrote) has the sort's out (`KpfBiOut`, docs/DESIGN-SORT-LIVE.md, "As
/// built, S1"): one written before it re-pairs no position.
pub fn lib_has_out(scripts: &[LibScript]) -> bool {
    OUT.iter().all(|n| scripts.iter().any(|s| s.s == *n))
}

/// Whether a library (by the scripts its genesis wrote) has the five of token collateral (docs/DESIGN-TOKEN-LIVE.md, "As
/// built, T1"): one written before them takes no token leg.
pub fn lib_has_token(scripts: &[LibScript]) -> bool {
    crate::token_artifacts::TOKEN.iter().all(|n| scripts.iter().any(|s| s.s == *n))
}

/// Whether a library (by the scripts its genesis wrote) has the three of token collateral on the 249 form
/// (docs/DESIGN-TOKEN-LIVE.md, "As built, T2"): one written before them (T1's, of 61) takes no token leg on a position of
/// a side behind its reserve.
pub fn lib_has_token_behind(scripts: &[LibScript]) -> bool {
    crate::token_artifacts::TOKEN_BEHIND.iter().all(|n| scripts.iter().any(|s| s.s == *n))
}

/// Whether a library (by the scripts its genesis wrote) has the two of a withdrawal of a token position of both margins
/// (docs/DESIGN-TOKEN-LIVE.md, "As built, T3"): one written before them (T2's, of 64) withdraws nothing from a token
/// position.
pub fn lib_has_token_withdraw(scripts: &[LibScript]) -> bool {
    crate::token_artifacts::TOKEN_WITHDRAW.iter().all(|n| scripts.iter().any(|s| s.s == *n))
}

/// Whether a library (by the scripts its genesis wrote) has the hand-over of a token position of the 249 form
/// (docs/DESIGN-TOKEN-LIVE.md, "As built, T3", T3.3): one written before it (of 66 or fewer) hands over no token position
/// of that form.
pub fn lib_has_token_hand(scripts: &[LibScript]) -> bool {
    crate::token_artifacts::TOKEN_HAND.iter().all(|n| scripts.iter().any(|s| s.s == *n))
}

/// The scripts a library of the live forms written before 8 December 2026 holds and a new one does not, in that genesis'
/// order: the 171-byte family's fifty-seven and `LEFT_SHARED` (65). A library holds all of them or none; no command
/// spends a copy of one.
pub fn lib_left_names() -> Vec<&'static str> {
    SCRIPTS[SCRIPTS.len() - 75..].iter().copied().filter(|n| LEFT_SHARED.contains(n) || crate::backed_artifacts::is_backed(n)).collect()
}

/// Every script a library of the live forms may hold, one written before 8 December 2026 or a new one: a reader knows
/// a copy under a library's id by these (`bilateral_lib_names`, then `lib_left_names`).
pub fn bilateral_lib_known() -> Vec<&'static str> {
    let mut v = bilateral_lib_names();
    v.extend(lib_left_names());
    v
}

/// Whether a library (by the scripts its genesis wrote) was written before 8 December 2026, with the 65 of
/// `lib_left_names`.
pub fn lib_has_left(scripts: &[LibScript]) -> bool {
    lib_left_names().iter().all(|n| scripts.iter().any(|s| s.s == *n))
}

/// Whether a library (by the scripts its genesis wrote) has the nineteen of a reserve on either side; one written before
/// them has none, and its objects stay under it. (The companion of a mark with both sides behind is not asked:
/// `lib_has_settle`; nor the apply of a mark of several legs: `lib_has_legs`.)
pub fn lib_has_either(scripts: &[LibScript]) -> bool {
    crate::either_artifacts::EITHER.iter().filter(|n| !crate::either_artifacts::SETTLE_BEHIND.contains(n) && !crate::either_artifacts::LEGS_BEHIND.contains(n)).all(|n| scripts.iter().any(|s| s.s == *n))
}

/// The two twins of a holding fee a library needs for a fee leg of both margins in the position (docs/DESIGN-SWITCHES.md,
/// B.9's first piece; its match is `KpfOrderMatch` since one book a market, docs/DESIGN-ONE-BOOK.md): a library of 92
/// and later has them, one of 89 written before them has none.
pub const FEE_TWINS: [&str; 2] = ["KpfBiAnswerRowHoldingFee", "KpfBiAnswerPriceHoldingFee"];

/// The twin of a merge of a position with a holding fee (B.9, piece 6): a library of 93 has it, one of 92 or 89 written
/// before it has none.
pub const MERGE_TWIN: &str = "KpfBiMergeHoldingFee";

/// The twin of a net of a position with a holding fee (docs/DESIGN-SWITCHES.md, its section on the net's twin): a
/// library of 94 has it, one of 93, 92 or 89 written before it has none.
pub const NET_TWIN: &str = "KpfBiNetHoldingFee";

/// Whether a library (by the scripts its genesis wrote) has the net's twin.
pub fn lib_has_net_fee(scripts: &[LibScript]) -> bool {
    scripts.iter().any(|s| s.s == NET_TWIN)
}

/// Whether a library (by the scripts its genesis wrote) has the three twins of a holding fee.
pub fn lib_has_fee(scripts: &[LibScript]) -> bool {
    FEE_TWINS.iter().all(|n| scripts.iter().any(|s| s.s == *n))
}

/// The scripts of which a library's genesis of one copy each writes four (review IR3-4): the dispute, which every
/// dispute of both bilateral forms spends, and the statement of the form of both margins, so that one copy held by a
/// waiting transaction holds no watch's duty behind it.
pub const FOUR_COPIES: [&str; 2] = ["KpfStmtDisputePoint", "KpfBiState"];

/// The scripts of which the exit asks four copies (docs/DESIGN-EXIT-ONE.md, 2.9, "As built"): the two statements of the
/// 249 form, so that a stop lands within its max delay on one of four, and the offer's script, which places, replaces and
/// cancels every ticket, so that four users' tickets move in each block. Since review IR22-6 the applies the W3 set runs
/// through as well: `KpfStmtApply`, which applies every statement of the 183 form that stood (every step, part, close
/// and withdrawal), and the two applies of a mark behind a reserve, `KpfBiApplyWithdrawBehind` and
/// `KpfBiApplyWithdrawLegsBehind` (every mark, part and step behind a reserve, applied within one grid step or given back
/// by anyone). `KpfBiState` has four from the genesis (`FOUR_COPIES`). The genesis holds no more (with three more of
/// each of the first three its storage mass is 523,603 grams, above a block's 500,000): `library copy` writes three
/// more of each after it (`bilateral_lib_copy`, k = 3), one transaction a script; no compiled byte moves.
pub const EXIT_COPIES: [&str; 6] = ["KpfBiStateBehind", "KpfBiStateLegsBehind", "KpfOfferPlaceBilateral", "KpfStmtApply", "KpfBiApplyWithdrawBehind", "KpfBiApplyWithdrawLegsBehind"];

/// The sort's out, of which `library create` writes three more copies after the genesis as it writes those of
/// `EXIT_COPIES` (docs/DESIGN-SORT-LIVE.md 12.7, IR18-4): K's signature covers the copy's outpoint, so with one copy
/// any out that lands first kills every other signed out of the library; with four, outs of different middles land side
/// by side.
pub const SORT_COPIES: [&str; 1] = ["KpfBiOut"];

/// The scripts a match of a side behind a reserve runs, of which a library's genesis of one copy each writes two
/// (review IR10-1): a match spends its copy and each take's only where it stood `QUIET_DAA` unspent, so that a copy
/// spent just before a rest's end gives no match built on it an edge; with two of each, a match of one side behind
/// takes the copy another match did not, and a match of two sides behind runs two copies of the take (RE-10).
/// `library copy` writes more.
pub const RACE_COPIES: [&str; 2] = ["KpfOrderMatchBehind", "KpfResTakeLeg"];

/// The least each copy of a library of the live forms holds for its genesis to be one transaction a block takes (as
/// `lib_copy_least`): 8 KAS for the 79 since the review line was joined (7.91), as for main's 78 and 74 before it; 7 KAS
/// for main's 67 to 61 and the review line's 62 (6.40); 6 KAS for the 57 of the sort's out (5.96), as for the 56 and the
/// 55 before it; 7 for the 60 and the 59 of three books (13 KAS for the 124 of a library written before 8 December 2026:
/// docs/DESIGN-RESERVE-SOUND.md, "As built, the live library without the 171 family").
pub fn bilateral_lib_copy_least(copies: usize) -> u64 {
    // (The copies, a second of KpfPriceCite and of each of `RACE_COPIES` where there is one of each, three more of each
    // of `FOUR_COPIES`, and a fee pool.)
    let outputs = (copies * bilateral_lib_names().len() + 2 + (RACE_COPIES.len() + 3 * FOUR_COPIES.len()) * (copies == 1) as usize) as u64;
    let sompi = outputs * 4_000_000_000_000 / 450_000;
    (sompi.div_ceil(100_000_000) * 100_000_000).max(SCRIPT_VALUE_MIN)
}

/// A library's genesis of the live forms' scripts, `bilateral_lib_names` (as `lib_genesis_for`).
pub fn bilateral_lib_genesis(copies: usize, script_value: u64, committee: Option<[u8; 32]>, p: Payer) -> Result<(OBuilt, [u8; 32])> {
    bilateral_lib_genesis_of(&bilateral_lib_names(), copies, script_value, committee, p)
}

/// A library's genesis of the scripts `names` (the 59, or a test's library as one was written before: the 124 of
/// `bilateral_lib_names_before`, or fewer), as `bilateral_lib_genesis` writes it.
pub fn bilateral_lib_genesis_of(names: &[&'static str], copies: usize, script_value: u64, committee: Option<[u8; 32]>, p: Payer) -> Result<(OBuilt, [u8; 32])> {
    if !(1..=COPIES_MAX).contains(&copies) {
        return invalid(format!("a library holds 1 to {COPIES_MAX} copies of each script"));
    }
    if script_value < SCRIPT_VALUE_MIN {
        return invalid("a script of a library holds at least 1 KAS");
    }
    if p.funds.is_empty() {
        return invalid("a library's genesis needs a funding input");
    }
    let mut d = ODraft::new(p.rate, FeeMode::Relay);
    d.fund(p.funds, &p.change_to);
    for _ in 0..copies {
        for n in names.iter().copied() {
            d.genesis_script(bilateral_script_spk(n)?, script_value, 0, true, n);
        }
    }
    if copies == 1 {
        d.genesis_script(bilateral_script_spk("KpfPriceCite")?, script_value, 0, true, "KpfPriceCite");
        // (A match of two sides behind runs two copies of the take, RE-10; and two of each script a match of a side
        // behind runs, each spent only once it stood its quiet: review IR10-1.)
        for n in RACE_COPIES {
            if names.contains(&n) {
                d.genesis_script(bilateral_script_spk(n)?, script_value, 0, true, n);
            }
        }
        // (Four copies of the dispute and of KpfBiState: review IR3-4.)
        for n in FOUR_COPIES {
            if names.contains(&n) {
                for _ in 0..3 {
                    d.genesis_script(bilateral_script_spk(n)?, script_value, 0, true, n);
                }
            }
        }
    }
    if let Some(r) = committee {
        d.genesis_script(fee_pool_spk(&FeePoolOf { committee: r, floor: script_value as i64 }), script_value, 0, true, FEE_POOL);
        d.payload = [GENESIS_MAGIC.to_vec(), r.to_vec(), sm8(script_value as i64).to_vec()].concat();
    }
    let b = d.finish()?;
    let id = b.tx.outputs[1].covenant.as_ref().map(|c| c.covenant_id.as_bytes()).ok_or_else(|| Error::Invalid("the genesis wrote no script".into()))?;
    Ok((b, id))
}

/// The name of the script an output pays to, if it pays to one a library of the live forms may hold (one written before
/// 8 December 2026 among them: `bilateral_lib_known`).
fn bilateral_script_named(spk: &ScriptPublicKey) -> Option<&'static str> {
    bilateral_lib_known().into_iter().find(|n| bilateral_script_spk(n).is_ok_and(|s| s == *spk))
}

/// `lib_check` for a library of the live forms: every output under the id is one of its scripts (or the fee pool the
/// payload names), every one of the 59 is there (fewer in one written before the later scripts of the live forms), the
/// 65 of `lib_left_names` all (a library written before 8 December 2026) or none, two copies of `KpfPriceCite`, and the
/// id is these outputs'.
pub fn bilateral_lib_check(tx: &Transaction) -> Result<[u8; 32]> {
    let bound: Vec<(u32, &kaspa_consensus_core::tx::TransactionOutput)> = tx.outputs.iter().enumerate().filter(|(_, o)| o.covenant.is_some()).map(|(i, o)| (i as u32, o)).collect();
    let first = bound.first().and_then(|(_, o)| o.covenant).ok_or_else(|| Error::Invalid("the transaction writes no output under a covenant id: not a library's genesis".into()))?;
    let (id, auth) = (first.covenant_id, first.authorizing_input);
    if bound.iter().any(|(_, o)| o.covenant.map(|c| (c.covenant_id, c.authorizing_input)) != Some((id, auth))) {
        return invalid("the transaction writes outputs under more than one covenant id: not a library's genesis alone");
    }
    let mut seen = std::collections::BTreeSet::new();
    let (mut cites, mut takes) = (0, 0);
    let said = genesis_fee_pool(tx);
    let fee_pool = said.as_ref().map(fee_pool_spk);
    let mut fee_pools = 0;
    for (i, o) in &bound {
        match bilateral_script_named(&o.script_public_key) {
            Some(n) => {
                seen.insert(n);
                cites += (n == "KpfPriceCite") as usize;
                takes += (n == "KpfResTakeLeg") as usize;
                if said.as_ref().is_some_and(|of| (o.value as i64) < of.floor) {
                    return invalid(format!("output {i}, a copy of {n}, holds less than the floor the genesis says a sweep leaves in a copy"));
                }
            }
            None if fee_pool.as_ref() == Some(&o.script_public_key) && fee_pools == 0 => fee_pools = 1,
            // (Review IR17-2: a script of older bytes is refused the same way: the tool knows one code a name, so a library is read
            // only by the tool of its own scripts' bytes. Said, as the page does.)
            None => return invalid(format!("REFUSED: output {i} under the library's id is not one of the family's scripts as this tool compiles them. Either whoever can spend it can take every object of this library, or the library was written by another version of this tool, whose scripts' bytes differ (the 59 written on 8 December 2026 holds older bytes of KpfBiStateBehind, KpfBiAnswerWithdrawBehind and KpfBiApplyWithdrawBehind): a library is read only by the tool of its own scripts' bytes, so its positions are operated and closed with that version of the tool, and new ones are entered in a library this tool wrote (`library create`)")),
        }
    }
    // (A library of 89, written before the three twins of a holding fee, has none of them: its objects stay under it, and
    // a fee book is not of it. Of the three, all or none. docs/DESIGN-SWITCHES.md, "As built, Part B".)
    // (A library of 92 has the three and not the merge's twin; one of 93 the merge's and not the net's. Each later twin
    // only with those before it.)
    let fee = |n: &&str| FEE_TWINS.contains(n) || *n == MERGE_TWIN || *n == NET_TWIN;
    let none_of_fee = !seen.iter().any(fee);
    let no_merge = !seen.contains(MERGE_TWIN);
    let no_net = !seen.contains(NET_TWIN);
    if no_merge && !no_net {
        return invalid("the library has the net's twin of a holding fee and not the merge's: an object in it could not be merged");
    }
    // (A library written before the nineteen of a reserve on either side has none of them; of the nineteen, all or none, and
    // two copies of the take where they are: docs/DESIGN-RESERVE-EITHER-SIDE.md, 9 and RE-10.)
    // (A library of 113 written before the six twins of a holding fee on that form has none of them; of the six, all or
    // none, and two copies of the fee's take where they are: docs/DESIGN-RESERVE-EITHER-SIDE.md, "The holding fee".)
    let either = |n: &&str| crate::either_artifacts::EITHER.contains(n);
    let either_fee = |n: &&str| crate::either_artifacts::FEE_TWINS_BEHIND.contains(n);
    let none_of_either = !seen.iter().any(either);
    let none_of_either_fee = !seen.iter().any(either_fee);
    // (A library of 119 written before the two of a hand-over and an offered side on that form has none of them; of
    // the two, both or none: docs/DESIGN-RESERVE-EITHER-SIDE.md, "A hand-over and an offered side". The third,
    // `KpfResTakeHandOver`, is retired by rebuild D: docs/DESIGN-RESERVE-SOUND.md, 4.6.)
    let either_hand = |n: &&str| crate::either_artifacts::HAND_OVER_BEHIND.contains(n);
    let none_of_either_hand = !seen.iter().any(either_hand);
    // (A library written before a reserve of this form could be called has not its pay:
    // docs/DESIGN-RESERVE-EITHER-SIDE.md, "The call, written again".)
    let either_call = |n: &&str| crate::either_artifacts::CALL_BEHIND.contains(n);
    let none_of_either_call = !seen.iter().any(either_call);
    // (A library written before the two of a mark on that form has neither: docs/DESIGN-MARK-LIVE.md, "As built, step
    // 1". Of the two, both or none.)
    let either_mark = |n: &&str| crate::either_artifacts::MARK_BEHIND.contains(n);
    let none_of_either_mark = !seen.iter().any(either_mark);
    // (A library written before the companion of a mark with both sides behind (the 59 of 8 December 2026, the 124 and
    // fewer before) has it not: docs/DESIGN-MARK-LIVE.md, "As built, step 3: both sides behind".)
    let either_settle = |n: &&str| crate::either_artifacts::SETTLE_BEHIND.contains(n);
    let none_of_either_settle = !seen.iter().any(either_settle);
    // (A library written before the apply of a mark of several legs behind a reserve has it not:
    // docs/DESIGN-LAYOUT-W3.md, "As built, build LEGS".)
    let either_legs = |n: &&str| crate::either_artifacts::LEGS_BEHIND.contains(n);
    let none_of_either_legs = !seen.iter().any(either_legs);
    // (A library written before the sort's out has it not: docs/DESIGN-SORT-LIVE.md, "As built, S1".)
    let out = |n: &&str| OUT.contains(n);
    let none_of_out = !seen.iter().any(out);
    // (A library written before the five of token collateral has none of them: docs/DESIGN-TOKEN-LIVE.md, "As built,
    // T1". Of the five, all or none; and none in a library written before 8 December 2026, whose `KpfStmtState`
    // writes notes no token script holds.)
    let token = |n: &&str| crate::token_artifacts::TOKEN.contains(n);
    let none_of_token = !seen.iter().any(token);
    // (A library written before the three of the 249 form (T1's, of 61) has none of them: docs/DESIGN-TOKEN-LIVE.md, "As
    // built, T2". Of the three, all or none, and only beside the five.)
    let token_behind = |n: &&str| crate::token_artifacts::TOKEN_BEHIND.contains(n);
    let none_of_token_behind = !seen.iter().any(token_behind);
    if !none_of_token_behind && none_of_token {
        return invalid("the library has the scripts of token collateral on the 249 form and none of the five of T1: such a library holds the five and the three");
    }
    // (A library written before the two of a withdrawal of a token position (T2's, of 64) has neither:
    // docs/DESIGN-TOKEN-LIVE.md, "As built, T3". Of the two, both or none, and only beside the eight.)
    let token_withdraw = |n: &&str| crate::token_artifacts::TOKEN_WITHDRAW.contains(n);
    let none_of_token_withdraw = !seen.iter().any(token_withdraw);
    if !none_of_token_withdraw && (none_of_token || none_of_token_behind) {
        return invalid("the library has the scripts of a withdrawal of a token position and not the eight of T1 and T2: such a library holds the eight and the two");
    }
    // (A library written before the hand-over of a token position of the 249 form (of 66 or fewer) has it not; it comes
    // only beside the ten.)
    let token_hand = |n: &&str| crate::token_artifacts::TOKEN_HAND.contains(n);
    let none_of_token_hand = !seen.iter().any(token_hand);
    if !none_of_token_hand && (none_of_token || none_of_token_behind || none_of_token_withdraw) {
        return invalid("the library has the hand-over of a token position and not the ten of T1, T2 and T3.1: such a library holds the ten and the hand-over");
    }
    // (A library written before the seven of options (of 67 or fewer) has none of them: docs/DESIGN-OPTIONS.md, "As built,
    // O1". Of the seven, all or none, and only beside the eleven of token collateral.)
    let option = |n: &&str| crate::option_artifacts::OPTION.contains(n);
    let none_of_option = !seen.iter().any(option);
    if !none_of_option && (none_of_token || none_of_token_behind || none_of_token_withdraw || none_of_token_hand) {
        return invalid("the library has the scripts of options and not the eleven of token collateral: such a library holds the eleven and the seven");
    }
    // (A library written before the four of O2 (of 74 or fewer) has none of them: docs/DESIGN-OPTIONS.md, "As built,
    // O2". Of the four, all or none, and only beside the seven.)
    let option_legs = |n: &&str| crate::option_artifacts::OPTION_LEGS.contains(n);
    let none_of_option_legs = !seen.iter().any(option_legs);
    if !none_of_option_legs && none_of_option {
        return invalid("the library has the scripts of merges of options and not the seven of options: such a library holds the seven and the four");
    }
    // (A library written before the four of O3a (of 79 or fewer) has none of them: docs/DESIGN-OPTIONS.md, "As built,
    // O3a". Of the four, all or none, and only beside the eleven of O1 and O2.)
    let option_behind = |n: &&str| crate::option_artifacts::OPTION_BEHIND.contains(n);
    let none_of_option_behind = !seen.iter().any(option_behind);
    if !none_of_option_behind && (none_of_option || none_of_option_legs) {
        return invalid("the library has the scripts of options with the holder behind its reserve and not the eleven of O1 and O2: such a library holds the eleven and the four");
    }
    // (A library written before the three of O3b (of 83 or fewer) has none of them: docs/DESIGN-OPTIONS.md, "As built,
    // O3b". Of the three, all or none, and only beside the fifteen of O1, O2 and O3a.)
    let option_writer = |n: &&str| crate::option_artifacts::OPTION_WRITER.contains(n);
    let none_of_option_writer = !seen.iter().any(option_writer);
    if !none_of_option_writer && (none_of_option || none_of_option_legs || none_of_option_behind) {
        return invalid("the library has the scripts of options with the writer behind its reserve and not the fifteen of O1, O2 and O3a: such a library holds the fifteen and the three");
    }
    // (A library written before the four of the committee's silence (of 86 or fewer) has none of them:
    // docs/DESIGN-SILENCE.md, "As built". Of the four, all or none, and only beside the eighteen of O1 to O3b.)
    let silence = |n: &&str| crate::silence_artifacts::SILENCE.contains(n);
    let none_of_silence = !seen.iter().any(silence);
    // (A library written before the hold (of 90 or fewer) has none of it: docs/DESIGN-STAKE-CAP.md, "As built". It is
    // only beside the four of the silence.)
    let hold = |n: &&str| crate::hold_artifacts::HOLD.contains(n);
    let none_of_hold = !seen.iter().any(hold);
    if !none_of_hold && none_of_silence {
        return invalid("the library has the hold of a statement that stands again and not the four of the committee's silence: such a library holds the four and the hold");
    }
    if !none_of_silence && (none_of_option || none_of_option_legs || none_of_option_behind || none_of_option_writer) {
        return invalid("the library has the scripts of the committee's silence and not the eighteen of O1 to O3b: such a library holds the eighteen and the four");
    }
    // (A library written before 8 December 2026 holds the 171-byte family's fifty-seven and the eight shared scripts no
    // live object reaches; a new one holds none of them. Of the 65, all or none: docs/DESIGN-RESERVE-SOUND.md, "As built,
    // the live library without the 171 family".)
    let left = lib_left_names();
    if left.iter().any(|n| seen.contains(n)) {
        if !none_of_token || !none_of_token_behind || !none_of_token_withdraw || !none_of_token_hand || !none_of_option || !none_of_option_legs || !none_of_option_behind || !none_of_option_writer || !none_of_silence || !none_of_hold {
            return invalid("the library has the scripts of a library of the live forms written before 8 December 2026 and those of token collateral or of options: such a library holds none of them");
        }
        if let Some(m) = left.iter().find(|n| !seen.contains(*n)) {
            return invalid(format!("the library has some of the scripts a library of the live forms written before 8 December 2026 holds and no copy of {m}: such a library holds all 65 of them, and a new one none"));
        }
    }
    if let Some(missing) = bilateral_lib_names().into_iter().find(|n| !seen.contains(n) && !(none_of_fee && fee(n)) && !(no_merge && *n == MERGE_TWIN) && !(no_net && *n == NET_TWIN) && !(none_of_either && either(n)) && !(none_of_either_fee && either_fee(n)) && !(none_of_either_hand && either_hand(n)) && !(none_of_either_call && either_call(n)) && !(none_of_either_mark && either_mark(n)) && !(none_of_either_settle && either_settle(n)) && !(none_of_either_legs && either_legs(n)) && !(none_of_out && out(n)) && !(none_of_token && token(n)) && !(none_of_token_behind && token_behind(n)) && !(none_of_token_withdraw && token_withdraw(n)) && !(none_of_token_hand && token_hand(n)) && !(none_of_option && option(n)) && !(none_of_option_legs && option_legs(n)) && !(none_of_option_behind && option_behind(n)) && !(none_of_option_writer && option_writer(n)) && !(none_of_silence && silence(n)) && !(none_of_hold && hold(n))) {
        return invalid(format!("the library has no copy of {missing}: an object in it could not use that operation"));
    }
    if !none_of_either && takes < 2 {
        return invalid("the library has one copy of KpfResTakeLeg: a match of two sides behind runs two");
    }
    if cites < 2 {
        return invalid("the library has one copy of KpfPriceCite");
    }
    let from = tx.inputs.get(auth as usize).ok_or_else(|| Error::Invalid("the authorizing input of the library's outputs is not in the transaction".into()))?.previous_outpoint;
    let bare: Vec<(u32, kaspa_consensus_core::tx::TransactionOutput)> = bound.iter().map(|(i, o)| (*i, kaspa_consensus_core::tx::TransactionOutput { covenant: None, ..(*o).clone() })).collect();
    if kaspa_consensus_core::hashing::covenant_id::covenant_id(from, bare.iter().map(|(i, o)| (*i, o)).collect::<Vec<_>>().into_iter()) != id {
        return invalid("REFUSED: the id is not the covenant id of these outputs: this transaction is not the id's genesis");
    }
    Ok(id.as_bytes())
}

/// The copies of the scripts a genesis (or a copy) transaction wrote, as live UTXOs (of a library written before 8 December
/// 2026, the 65 of `lib_left_names` among them).
pub fn bilateral_lib_scripts(b: &Transaction, daa: u64) -> Vec<LibScript> {
    let mut v = vec![];
    for (i, o) in b.outputs.iter().enumerate() {
        let (Some(c), Some(name)) = (&o.covenant, bilateral_script_named(&o.script_public_key)) else { continue };
        v.push(OLive { s: name, value: o.value, id: Some(c.covenant_id), op: kaspa_consensus_core::tx::TransactionOutpoint { transaction_id: b.id(), index: i as u32 }, daa });
    }
    v
}

/// `KpfLibCopy.copy` of a copy of any script of a library with the fourteen (as `lib_copy`): input 0 a copy of
/// `KpfLibCopy`, input 1 the copy, which runs its `release`; outputs 0 and 1 the two again, then `k` copies more.
pub fn bilateral_lib_copy(lib: &[u8; 32], script: &LibScript, copy: &LibScript, k: usize, p: Payer) -> Result<OBuilt> {
    let lid = Hash::from_bytes(*lib);
    if script.s != "KpfLibCopy" || script.id != Some(lid) || copy.id != Some(lid) || copy.op == script.op {
        return invalid("a copy of KpfLibCopy and another copy of a script of this library");
    }
    if COLLECTORS.contains(&copy.s) || !(1..=COPY_MANY).contains(&k) {
        return invalid(format!("a script that collects is not copied, and one transaction writes 1 to {COPY_MANY} copies"));
    }
    let mut d = ODraft::new(p.rate, FeeMode::Relay);
    let code = code_of("KpfLibCopy")?.to_vec();
    let of = code_of(copy.s)?.to_vec();
    let entry_of = |value: u64, daa: u64, id: Option<Hash>, code: &[u8]| UtxoEntry::new(value, pay_to_script_hash_script(code), daa, false, id);
    let who: Vec<u8> = [1i64, 1, 1].iter().flat_map(|w| sm8(*w)).collect();
    d.input(script.op, entry_of(script.value, script.daa, script.id, &code), OPlan::Contract { which: OWhich::T("KpfLibCopy"), redeem: code, entry: "copy", args: vec![bv(who), iv(of.len() as i64), iv(2), iv(k as i64)] }, "KpfLibCopy", 0);
    d.input(copy.op, entry_of(copy.value, copy.daa, copy.id, &of), OPlan::Contract { which: OWhich::T(copy.s), redeem: of, entry: "release", args: vec![iv(0), iv(0)] }, copy.s, 0);
    d.out(script.value + ORACLE_FEE as u64, bilateral_script_spk("KpfLibCopy")?, Some((0, lid)), "KpfLibCopy", None);
    d.out(copy.value, bilateral_script_spk(copy.s)?, Some((1, lid)), copy.s, None);
    for _ in 0..k {
        d.out(copy.value, bilateral_script_spk(copy.s)?, Some((1, lid)), "a copy more", None);
    }
    d.fund(p.funds, &p.change_to);
    d.finish()
}

/// The first three arguments of every entry: the places (all 0 but for a match), the age, the object's length.
pub(crate) fn head(age: i64) -> Vec<Arg> {
    vec![bv(vec![0; 24]), bv(sm8(age).to_vec()), iv(pinned::kit().object_len() as i64)]
}

/// An object of the state `h` as an input named by the script at input `l`, place `k`, held to the age `age`.
/// Returns its covenant id.
#[allow(clippy::too_many_arguments)]
pub(crate) fn slot_in<T>(d: &mut ODraft, lib: &[u8; 32], obj: &OLive<T>, h: &[u8; 32], l: i64, k: i64, label: &str, age: u64) -> Result<Hash> {
    let id = obj.id.ok_or_else(|| Error::Invalid(format!("the {label} carries no covenant id")))?;
    d.contract(obj, OWhich::T(SLOT), pinned::kit().object(lib, h), "go", vec![iv(l), iv(k)], label, age);
    Ok(id)
}

/// A copy of the script `name` as the next input, running `entry`. Returns its index and the library's id.
pub(crate) fn copy_in(d: &mut ODraft, lib: &[u8; 32], script: &LibScript, name: &'static str, entry: &'static str, args: Vec<Arg>) -> Result<(usize, Hash)> {
    if script.s != name || script.id.map(|h| h.as_bytes()) != Some(*lib) {
        return invalid(format!("the script given is not a copy of {name} in this library"));
    }
    let code = code_of(name)?.to_vec();
    let i = d.input(script.op, UtxoEntry::new(script.value, pay_to_script_hash_script(&code), script.daa, false, script.id), OPlan::Contract { which: OWhich::T(name), redeem: code, entry, args }, name, 0);
    Ok((i, Hash::from_bytes(*lib)))
}

/// The copy goes on at the next output, which must be its own index, holding the oracle fee more.
pub(crate) fn keep_out(d: &mut ODraft, script: &LibScript, at: usize, lid: Hash) -> Result<()> {
    keep_out_with(d, script, at, lid, 0)
}

/// `keep_out` with `more` in the copy besides the fee (a kept bond's rest at an apply: decision 206).
pub(crate) fn keep_out_with(d: &mut ODraft, script: &LibScript, at: usize, lid: Hash, more: i64) -> Result<()> {
    let i = d.out(script.value + (ORACLE_FEE + more) as u64, bilateral_script_spk(script.s)?, Some((at as u16, lid)), script.s, None);
    if i != at {
        return invalid("the copy of the script is not written at its own index");
    }
    Ok(())
}

/// The input of a transaction that landed at or after `time`: one of the payer's coins (inputs from `first` on),
/// or the object itself (input 0).
pub(crate) fn landed_at_or_after(time: i64, object_daa: u64, funds: &[KeyUtxo], first: usize) -> Result<i64> {
    if let Some(i) = funds.iter().position(|c| c.daa as i64 >= time) {
        Ok((first + i) as i64)
    } else if object_daa as i64 >= time {
        Ok(0)
    } else {
        invalid(format!("no input landed at or after DAA {time}: fund with a coin that landed at or after it"))
    }
}

/// The fields `KpfOrderCancel` is shown of an order of a side in the position: the terms' hash, the owner, its reserve
/// (nothing), the direction, then the rest, the fee and the first landing the last.
fn order_fields(o: &BilateralOrder) -> Vec<Arg> {
    let mut v = vec![bv(o.tpl.to_vec()), bv(o.owner.to_vec()), bv(vec![0; 32])];
    v.extend([o.direction, o.left, o.price, o.margin, o.tip, o.counter_margin, o.margin_cap, o.min_fill, o.expiry, o.fee, o.first].map(iv));
    v.push(bv(o.seed.to_vec()));
    v
}

/// `KpfOrderPlace.place`: the owner places `o`, an order of a side in the position (its reserve nothing, its terms'
/// hash shown), through an anchor of a bilateral registry (tag 28: step 2, 1.1). Output 0 the order, holding its margin
/// and its tip (a note's least at the least), output 1 the script, output 2 the anchor again.
pub fn bilateral_place(lib: &[u8; 32], anchor: &Anchor, script: &LibScript, o: &BilateralOrder, p: Payer) -> Result<OBuilt> {
    o.check()?;
    if o.first != 0 {
        return invalid("an order is placed with no first landing (KpfOrderPlace writes nothing there): a match writes it into what rests of an order");
    }
    if p.funds.is_empty() {
        return invalid("an order needs a funding input");
    }
    crate::either_build::place_behind_shown(lib, anchor, script, &crate::either::EitherOrder::of_side(o), &o.tpl, p)
}

/// `KpfOrderMatch.match`: whoever pays matches the long order (input 0) and the short one (input 1) of `tpl` for `n`
/// units at `x`; the script is input 2. The fee is the resting order's, the one whose input landed first (`daa`; the
/// long at one DAA score), counted from the later landing (docs/DESIGN-ONE-BOOK.md, 3); each side's birth is of its order's
/// seed and landing (docs/DESIGN-LAYOUT-W3.md, "As built, build BIRTH"). Under the orders' id: the position,
/// then what rests of the long order, then
/// of the short one. A used-up order's owner is paid at its own index (outputs 0 and 1) from `PAY_MIN`; the
/// outputs of the id fill those places where nobody is paid there, and the copy goes on at output 2. The tips'
/// shares are in the payer's change.
#[allow(clippy::too_many_arguments)]
pub fn bilateral_match(lib: &[u8; 32], tpl: &BilateralTerms, long: &OLive<BilateralOrder>, short: &OLive<BilateralOrder>, script: &LibScript, n: i64, x: i64, p: Payer) -> Result<(OBuilt, BilateralMatched)> {
    let mut m = crate::bilateral::bilateral_match_at(tpl, &long.s, long.value as i64, &short.s, short.value as i64, n, x, [long.daa as i64, short.daa as i64])?;
    m.position = m.position.stamped(crate::bilateral::match_stamp(long.daa, short.daa));
    let b = bilateral_match_as(lib, &tpl.bytes(), long, short, script, n, x, &m, p)?;
    Ok((b, m))
}

/// The same with the terms' bytes and what is written as given (a test's forgeries): nothing is checked here;
/// what the script refuses is refused when the transaction is run.
#[allow(clippy::too_many_arguments)]
pub fn bilateral_match_as(lib: &[u8; 32], tpl: &[u8], long: &OLive<BilateralOrder>, short: &OLive<BilateralOrder>, script: &LibScript, n: i64, x: i64, m: &BilateralMatched, p: Payer) -> Result<OBuilt> {
    let mut d = ODraft::new(p.rate, FeeMode::Relay);
    let idl = slot_in(&mut d, lib, long, &long.s.hash(), 2, 0, "long order", 0)?;
    slot_in(&mut d, lib, short, &short.s.hash(), 2, 1, "short order", 0)?;
    let who: Vec<u8> = [0i64, 1, 1].iter().flat_map(|w| sm8(*w)).collect();
    let mut args = vec![bv(who), bv(sm8(0).to_vec()), iv(pinned::kit().object_len() as i64), bv(tpl.to_vec())];
    args.extend([bv(long.s.owner.to_vec()), bv(long.s.numbers()), bv(short.s.owner.to_vec()), bv(short.s.numbers())]);
    args.extend([iv(n), iv(x)]);
    let (at, lid) = copy_in(&mut d, lib, script, "KpfOrderMatch", "match", args)?;
    debug_assert_eq!(at, 2);
    // What stands under the id, in its order; then who is paid at the orders' indexes.
    let mut under: std::collections::VecDeque<(u64, ScriptPublicKey, &str)> = std::collections::VecDeque::new();
    under.push_back((m.position.pot() as u64, hash_spk(lib, &m.position.hash()), "bilateral position"));
    for (r, label) in [(&m.long, "what rests of the long order"), (&m.short, "what rests of the short order")] {
        if let BilateralRest::Order(o, v) = r {
            under.push_back((*v as u64, hash_spk(lib, &o.hash()), label));
        }
    }
    let mut funded = false;
    for (i, (r, key)) in [(&m.long, &long.s.owner), (&m.short, &short.s.owner)].into_iter().enumerate() {
        if let BilateralRest::Back(v) = r {
            d.payout(*v, key, if i == 0 { "the long order's owner" } else { "the short order's owner" });
        } else if let Some((v, spk, label)) = under.pop_front() {
            d.out(v, spk, Some((0, idl)), label, None);
        } else {
            d.fund(p.funds, &p.change_to);
            funded = true;
        }
    }
    keep_out(&mut d, script, 2, lid)?;
    while let Some((v, spk, label)) = under.pop_front() {
        d.out(v, spk, Some((0, idl)), label, None);
    }
    if !funded {
        d.fund(p.funds, &p.change_to);
    }
    d.finish()
}

fn order_end(lib: &[u8; 32], order: &OLive<BilateralOrder>, script: &LibScript, signed: bool, p: Payer) -> Result<(OBuilt, i64, i64)> {
    let o = &order.s;
    let mut d = ODraft::new(p.rate, FeeMode::Relay);
    let (to_owner, k, age, f) = if signed {
        (order.value as i64, 0, 0, 0)
    } else if o.expiry > 0 {
        let f = landed_at_or_after(o.expiry, order.daa, p.funds, 2)?;
        let landed = if f == 0 { order.daa } else { p.funds[f as usize - 2].daa };
        let (a, k) = o.ended(order.value as i64, landed as i64, 0)?;
        (a, k, 0, f)
    } else {
        let (a, k) = o.ended(order.value as i64, 0, IDLE_DAA)?;
        (a, k, IDLE_DAA, 0)
    };
    slot_in(&mut d, lib, order, &o.hash(), 1, 0, "bilateral order", age as u64)?;
    let mut args = head(age);
    args.extend(order_fields(o));
    args.push(if signed { Arg::Sig(o.owner) } else { iv(f) });
    let (_, lid) = copy_in(&mut d, lib, script, "KpfOrderCancel", if signed { "cancel" } else { "refund" }, args)?;
    d.payout(to_owner, &o.owner, "the order, back to its owner");
    keep_out(&mut d, script, 1, lid)?;
    d.fund(p.funds, &p.change_to);
    Ok((d.finish()?, to_owner, k))
}

/// `KpfOrderCancel.cancel`: the owner cancels its order (its key signs); all the order holds to the owner at output 0.
pub fn bilateral_cancel(lib: &[u8; 32], order: &OLive<BilateralOrder>, script: &LibScript, p: Payer) -> Result<OBuilt> {
    Ok(order_end(lib, order, script, true, p)?.0)
}

/// `KpfOrderCancel.refund`: anyone refunds an order after its expiry (an input that landed at or after it is shown: the payer's
/// coin, or the order's own input), or an order of no expiry once its input is `IDLE_DAA` old. The owner is paid at
/// output 0; the sender keeps one min fill's share of the tip in its change. Returns (the transaction, what the
/// owner is paid, what the sender keeps).
pub fn bilateral_refund(lib: &[u8; 32], order: &OLive<BilateralOrder>, script: &LibScript, p: Payer) -> Result<(OBuilt, i64, i64)> {
    order_end(lib, order, script, false, p)
}

/// `KpfBiDeposit.deposit`: anyone adds `delta` to `side`'s margin. The payer's coin (or the position's own input) shows
/// the position cooldown. Output 0 the position, holding `delta` more.
pub fn bilateral_deposit(lib: &[u8; 32], position: &OLive<Bilateral>, script: &LibScript, side: i64, delta: i64, p: Payer) -> Result<(OBuilt, Bilateral)> {
    let a = &position.s;
    let f = landed_at_or_after(a.cooldown, position.daa, p.funds, 2)?;
    let f_landed = if f == 0 { position.daa } else { p.funds[f as usize - 2].daa };
    let next = a.added(side, delta, position.daa as i64, f_landed as i64)?;
    let mut d = ODraft::new(p.rate, FeeMode::Relay);
    let id = slot_in(&mut d, lib, position, &a.hash(), 1, 0, "bilateral position", 0)?;
    let mut args = head(0);
    args.extend([bv(a.fixed_hash().to_vec()), bv(a.moving()), iv(side), iv(delta), iv(f)]);
    let (_, lid) = copy_in(&mut d, lib, script, "KpfBiDeposit", "deposit", args)?;
    d.out(position.value + delta as u64, hash_spk(lib, &next.hash()), Some((0, id)), "bilateral position", None);
    keep_out(&mut d, script, 1, lid)?;
    d.fund(p.funds, &p.change_to);
    Ok((d.finish()?, next))
}

/// `KpfBiCloseBoth.close`: A and B sign; the position ends, `to_a` to A at output 0 (or the change there where A has
/// nothing), the copy at output 1, `to_b` to B after it. The two parts are all the position holds (review T28-6:
/// `both_paid`), so that nothing of it goes to the payer.
pub fn bilateral_close_both(lib: &[u8; 32], position: &OLive<Bilateral>, script: &LibScript, to_a: i64, to_b: i64, p: Payer) -> Result<OBuilt> {
    let a = &position.s;
    both_paid(position.value as i64, to_a, to_b)?;
    let mut d = ODraft::new(p.rate, FeeMode::Relay);
    slot_in(&mut d, lib, position, &a.hash(), 1, 0, "bilateral position", 0)?;
    let mut args = head(0);
    args.extend([bv(a.fixed_hash().to_vec()), bv(a.moving()), Arg::Sig(a.a_key), Arg::Sig(a.b_key)]);
    let (_, lid) = copy_in(&mut d, lib, script, "KpfBiCloseBoth", "close", args)?;
    if to_a > 0 {
        d.payout(to_a, &a.a_key, "side a");
        keep_out(&mut d, script, 1, lid)?;
        d.fund(p.funds, &p.change_to);
    } else {
        d.fund(p.funds, &p.change_to);
        keep_out(&mut d, script, 1, lid)?;
    }
    if to_b > 0 {
        d.payout(to_b, &a.b_key, "side b");
    }
    d.finish()
}

// ================================================================ step 2 (docs/DESIGN-BILATERAL-STEP2.md; its section 10 holds)
//
// A bilateral registry (anchors of tag 28), a statement on a bilateral position (`KpfBiState`: a withdrawal, a liquidation by the
// other side, a close), the answers of its end (`KpfBiAnswerWithdraw`, `KpfBiAnswerClose`) and of a price
// (`KpfBiAnswerPrice`, beside a `KpfPriceCite`), a side handed to a newcomer (`KpfBiHandOver`). What the default library's
// generic scripts do on any statement is their builders' in `thin_build`, used as they are: a point disputed, lapsed
// or dismissed (`point_dispute`, `point_lapse`, `point_dismiss`: `KpfStmtDisputePoint`), a row answered (`answer_row_at`:
// `KpfStmtAnswerRow`), a statement applied (`stated_apply`: `KpfStmtApply`) or voided (`stated_void`:
// `KpfStmtVoid`). The functions below of those names are those builders, named for this family.

/// The address of an anchor of a bilateral registry in the library `lib`.
pub fn anchor_bilateral_spk(lib: &[u8; 32]) -> ScriptPublicKey {
    hash_spk(lib, &anchor_bilateral_hash())
}

/// A bilateral registry's genesis (1.1): `copies` bilateral anchors (tag 28) of the library `lib` under one covenant id of
/// their own, as `thin_build::registry_genesis` writes anchors of 7. Returns the transaction and the registry's id.
pub fn bilateral_registry_genesis(lib: &[u8; 32], copies: usize, value: u64, p: Payer) -> Result<(OBuilt, [u8; 32])> {
    if !(1..=64).contains(&copies) {
        return invalid("a registry begins with 1 to 64 anchors");
    }
    if value < ANCHOR_VALUE_MIN {
        return invalid("an anchor holds at least 1 KAS");
    }
    if p.funds.is_empty() {
        return invalid("a registry's genesis needs a funding input");
    }
    let mut d = ODraft::new(p.rate, FeeMode::Relay);
    d.fund(p.funds, &p.change_to);
    for _ in 0..copies {
        d.genesis_script(anchor_bilateral_spk(lib), value, 0, true, "bilateral anchor");
    }
    let b = d.finish()?;
    let id = b.tx.outputs[1].covenant.as_ref().map(|c| c.covenant_id.as_bytes()).ok_or_else(|| Error::Invalid("the genesis wrote no anchor".into()))?;
    Ok((b, id))
}

/// Whether `tx` is the genesis of a bilateral registry of the library `lib` (as `thin_build::registry_check`, for
/// anchors of 28): every output under a covenant id is a bilateral anchor of that library, all under one id, and that
/// id is those outputs' covenant id. Returns the id.
pub fn bilateral_registry_check(tx: &Transaction, lib: &[u8; 32]) -> Result<[u8; 32]> {
    let bound: Vec<(u32, &kaspa_consensus_core::tx::TransactionOutput)> = tx.outputs.iter().enumerate().filter(|(_, o)| o.covenant.is_some()).map(|(i, o)| (i as u32, o)).collect();
    let first = bound.first().and_then(|(_, o)| o.covenant).ok_or_else(|| Error::Invalid("the transaction writes no output under a covenant id: not a registry's genesis".into()))?;
    let (id, auth) = (first.covenant_id, first.authorizing_input);
    if bound.iter().any(|(_, o)| o.covenant.map(|c| (c.covenant_id, c.authorizing_input)) != Some((id, auth))) {
        return invalid("the transaction writes outputs under more than one covenant id: not a registry's genesis alone");
    }
    let anchor = anchor_bilateral_spk(lib);
    if let Some((i, _)) = bound.iter().find(|(_, o)| o.script_public_key != anchor) {
        return invalid(format!("REFUSED: output {i} under the registry's id is not a bilateral anchor of this library (tag 28). An order written there was signed by nobody, and the scripts would take it for one that was"));
    }
    let from = tx.inputs.get(auth as usize).ok_or_else(|| Error::Invalid("the authorizing input of the registry's outputs is not in the transaction".into()))?.previous_outpoint;
    let bare: Vec<(u32, kaspa_consensus_core::tx::TransactionOutput)> = bound.iter().map(|(i, o)| (*i, kaspa_consensus_core::tx::TransactionOutput { covenant: None, ..(*o).clone() })).collect();
    if kaspa_consensus_core::hashing::covenant_id::covenant_id(from, bare.iter().map(|(i, o)| (*i, o)).collect::<Vec<_>>().into_iter()) != id {
        return invalid("REFUSED: the id is not the covenant id of these outputs: this transaction is not the id's genesis, and what the genesis wrote is not shown");
    }
    Ok(id.as_bytes())
}

/// The bilateral anchors a registry's genesis wrote, as live UTXOs.
pub fn bilateral_registry_anchors(tx: &Transaction, lib: &[u8; 32], daa: u64) -> Vec<Anchor> {
    let anchor = anchor_bilateral_spk(lib);
    tx.outputs
        .iter()
        .enumerate()
        .filter(|(_, o)| o.covenant.is_some() && o.script_public_key == anchor)
        .map(|(i, o)| OLive { s: (), value: o.value, id: o.covenant.map(|c| c.covenant_id), op: kaspa_consensus_core::tx::TransactionOutpoint { transaction_id: tx.id(), index: i as u32 }, daa })
        .collect()
}

/// The copy goes on at output 1, holding the oracle fee and `more` (what an answer leaves of the bonds).
pub(crate) fn keep_with(d: &mut ODraft, script: &LibScript, lid: Hash, more: i64) -> Result<()> {
    let i = d.out(script.value + (ORACLE_FEE + more) as u64, bilateral_script_spk(script.s)?, Some((1, lid)), script.s, None);
    if i != 1 {
        return invalid("the copy of the script is not written at its own index");
    }
    Ok(())
}

/// `KpfBiState.state`: the statement `st` on the position (input 0), as it is given; its stater signs. Output 0 the
/// statement, holding the position's coins and the bond; output 1 the copy. The transaction's lock time is `t0`, so
/// that it lands no earlier. Its payload carries the position's legs (`post::Legs`), where the members read the market of
/// a disputed price (review IR13, IR13-3). Nothing is checked here: what the script refuses is refused when it is run.
pub fn bilateral_state(lib: &[u8; 32], position: &OLive<Bilateral>, script: &LibScript, st: &Statement, said: &[u8], p: Payer) -> Result<OBuilt> {
    if blake2b(said) != st.arg {
        return invalid("what is shown as stated is not what the statement's argument is the hash of");
    }
    let a = &position.s;
    let mut d = ODraft::new(p.rate, FeeMode::Relay);
    let id = slot_in(&mut d, lib, position, &a.hash(), 1, 0, "bilateral position", 0)?;
    let mut args = head(0);
    args.extend([bv(a.fixed_hash().to_vec()), bv(a.moving()), iv(st.kind), iv(st.t0), bv(said.to_vec()), bv(st.outs.bytes()), bv(st.stater_key.to_vec()), bv(a.form()), bv(vec![]), Arg::Sig(st.stater_key)]);
    let (_, lid) = copy_in(&mut d, lib, script, "KpfBiState", "state", args)?;
    d.lock(st.t0 as u64);
    d.payload = crate::post::legs_bilateral(a).payload();
    d.out(position.value + st.bond as u64, hash_spk(lib, &st.hash()), Some((0, id)), "bilateral statement", None);
    keep_out(&mut d, script, 1, lid)?;
    d.fund(p.funds, &p.change_to);
    d.finish()
}

/// `KpfBiState.state` of an exit or a ticket's part (docs/DESIGN-EXIT-ONE.md, 2.3, with the corrections of review IR14;
/// docs/DESIGN-LAYOUT-W3.md, 4): the statement `st` on the position (input 0) through the side's exit note `note` (input 2,
/// named at places 1 and 2, its `xn` shown with the chain before its leg k and leg k); the stater signs. Output 0 the statement, holding the position's coins and the bond; output 1 the copy;
/// output 2 the note again, as it was. Locked to `t0`, its payload the legs. Its fee pays every mass the mempool ranks
/// it by, the storage of the note written again among them (`FeeMode::Priority`: review IR14-5).
pub fn bilateral_state_exit(lib: &[u8; 32], position: &OLive<Bilateral>, note: &OLive<crate::exit::ExitNote>, script: &LibScript, st: &Statement, said: &[u8], p: Payer) -> Result<OBuilt> {
    if blake2b(said) != st.arg {
        return invalid("what is shown as stated is not what the statement's argument is the hash of");
    }
    let a = &position.s;
    let mut d = ODraft::new(p.rate, FeeMode::Priority);
    let id = slot_in(&mut d, lib, position, &a.hash(), 1, 0, "bilateral position", 0)?;
    let mut args = head(0);
    args[0] = bv([0i64, 2, 2].iter().flat_map(|w| sm8(*w)).collect());
    args.extend([bv(a.fixed_hash().to_vec()), bv(a.moving()), iv(st.kind), iv(st.t0), bv(said.to_vec()), bv(st.outs.bytes()), bv(st.stater_key.to_vec()), bv(a.form()), bv(note.s.xn_183(a)), Arg::Sig(st.stater_key)]);
    let (_, lid) = copy_in(&mut d, lib, script, "KpfBiState", "state", args)?;
    slot_in(&mut d, lib, note, &note.s.hash(), 1, 1, "the side's exit note", 0)?;
    d.lock(st.t0 as u64);
    d.payload = crate::post::legs_bilateral(a).payload();
    d.out(position.value + st.bond as u64, hash_spk(lib, &st.hash()), Some((0, id)), "bilateral statement", None);
    keep_out(&mut d, script, 1, lid)?;
    d.out(note.value, hash_spk(lib, &note.s.hash()), Some((0, id)), "the side's exit note, again", None);
    d.fund(p.funds, &p.change_to);
    d.finish()
}

/// An exit (docs/DESIGN-EXIT-ONE.md, 2.3): the close of `side` at the prices `a` of `t0` by `stater` (any key) through the
/// side's exit note `note` (the model's `Bilateral::exit_by`): the note's fee the last entry, out of the side's due,
/// paid to the stater when applied; the note written again.
#[allow(clippy::too_many_arguments)]
pub fn bilateral_exit(lib: &[u8; 32], position: &OLive<Bilateral>, note: &OLive<crate::exit::ExitNote>, script: &LibScript, side: i64, a: &[i64], t0: i64, stater: [u8; 32], p: Payer) -> Result<(OBuilt, Statement, PosWithdraw, BilateralEnd)> {
    let (st, tk, e) = position.s.exit_by(side, a, t0, position.value as i64, stater, &note.s)?;
    Ok((bilateral_state_exit(lib, position, note, script, &st, &tk.said(), p)?, st, tk, e))
}

/// A withdrawal (kind 2): `side` withdraws `amount` at the prices `a` of `t0` (the model's `Bilateral::take`, which refuses
/// what `KpfBiState` refuses and what its end would answer wrong). Returns the transaction, the statement and what
/// it says.
#[allow(clippy::too_many_arguments)]
pub fn bilateral_withdraw(lib: &[u8; 32], position: &OLive<Bilateral>, script: &LibScript, side: i64, amount: i64, a: &[i64], t0: i64, p: Payer) -> Result<(OBuilt, Statement, PosWithdraw)> {
    let (st, tk) = position.s.take(side, amount, a, t0, position.value as i64)?;
    Ok((bilateral_state(lib, position, script, &st, &tk.said(), p)?, st, tk))
}

/// A part (docs/DESIGN-LAYOUT-W3.md, 3.1): the withdrawal of `bilateral_withdraw` that also cuts the position's first leg
/// by `u` units (`bilateral_part_leg` of leg 1).
#[allow(clippy::too_many_arguments)]
pub fn bilateral_part(lib: &[u8; 32], position: &OLive<Bilateral>, script: &LibScript, side: i64, amount: i64, u: i64, a: &[i64], t0: i64, p: Payer) -> Result<(OBuilt, Statement, PosWithdraw)> {
    bilateral_part_leg(lib, position, script, side, amount, 1, u, a, t0, p)
}

/// A part of leg `k` (docs/DESIGN-LAYOUT-W3.md, 3.1; the model's `Bilateral::take_cut`): the leg goes on with `size - u`
/// units at its row's price, the cut written in row k's second chain, both counter margins scaled by the notional that
/// stays, `amount` (nothing, or a payment up to what is above the side's floor on what stays) to the side. No leg is
/// shown: `KpfBiState` is shown the terms and the root.
#[allow(clippy::too_many_arguments)]
pub fn bilateral_part_leg(lib: &[u8; 32], position: &OLive<Bilateral>, script: &LibScript, side: i64, amount: i64, k: i64, u: i64, a: &[i64], t0: i64, p: Payer) -> Result<(OBuilt, Statement, PosWithdraw)> {
    let (st, tk) = position.s.take_cut(side, amount, k, u, a, t0, position.value as i64)?;
    Ok((bilateral_state(lib, position, script, &st, &tk.said(), p)?, st, tk))
}

/// A ticket's part (docs/DESIGN-LAYOUT-W3.md, 4): the part of `side` at the prices `a` of `t0` by `stater` (any key)
/// through the side's exit note `note`, its leg k cut to the units the fired level keeps, the note's fee the amount, paid
/// to the stater at the apply out of the side's margin (the model's `Bilateral::part_by`); the note written again, so the
/// ticket stands after the part.
#[allow(clippy::too_many_arguments)]
pub fn bilateral_ticket_part(lib: &[u8; 32], position: &OLive<Bilateral>, note: &OLive<crate::exit::ExitNote>, script: &LibScript, side: i64, a: &[i64], t0: i64, stater: [u8; 32], p: Payer) -> Result<(OBuilt, Statement, PosWithdraw)> {
    let (st, tk) = position.s.part_by(side, a, t0, position.value as i64, stater, &note.s)?;
    Ok((bilateral_state_exit(lib, position, note, script, &st, &tk.said(), p)?, st, tk))
}

/// A leg out (docs/DESIGN-LEG-OUT.md, 2): `side`'s own withdrawal (kind 2) that takes leg `k` out whole at the prices
/// `a` of `t0`, taking out `amount` (nothing, or a payment up to what is above its floor on what stays), the model's
/// `Bilateral::take_out`. No leg is shown: `KpfBiState` is shown the terms and the root.
#[allow(clippy::too_many_arguments)]
pub fn bilateral_leg_out(lib: &[u8; 32], position: &OLive<Bilateral>, script: &LibScript, side: i64, amount: i64, k: i64, a: &[i64], t0: i64, p: Payer) -> Result<(OBuilt, Statement, PosWithdraw)> {
    let (st, tk) = position.s.take_out(side, amount, k, a, t0, position.value as i64)?;
    Ok((bilateral_state(lib, position, script, &st, &tk.said(), p)?, st, tk))
}

/// A ticket's leg out (docs/DESIGN-LEG-OUT.md, 2.3): of `side` at the prices `a` of `t0` by `stater` (any key) through
/// the side's exit note `note`, where a level that keeps nothing fires or its time has come, on a position of two legs
/// or more: the note's leg k out whole, the note's fee the amount, paid to the stater at the apply out of the side's
/// margin (the model's `Bilateral::out_by`); the note written again.
#[allow(clippy::too_many_arguments)]
pub fn bilateral_ticket_out(lib: &[u8; 32], position: &OLive<Bilateral>, note: &OLive<crate::exit::ExitNote>, script: &LibScript, side: i64, a: &[i64], t0: i64, stater: [u8; 32], p: Payer) -> Result<(OBuilt, Statement, PosWithdraw)> {
    let (st, tk) = position.s.out_by(side, a, t0, position.value as i64, stater, &note.s)?;
    Ok((bilateral_state_exit(lib, position, note, script, &st, &tk.said(), p)?, st, tk))
}

/// A close (kind 4) by `side` at the prices `a` of `t0`: the position ends, each side its due.
#[allow(clippy::too_many_arguments)]
pub fn bilateral_close(lib: &[u8; 32], position: &OLive<Bilateral>, script: &LibScript, side: i64, a: &[i64], t0: i64, p: Payer) -> Result<(OBuilt, Statement, PosWithdraw, BilateralEnd)> {
    let (st, tk, e) = position.s.leave(side, a, t0, position.value as i64)?;
    Ok((bilateral_state(lib, position, script, &st, &tk.said(), p)?, st, tk, e))
}

/// A liquidation (kind 3) on `side`, stated by the other side's key, at the prices `a` of `t0`: the position ends, the
/// liquidated side its due less the fee, the other its due, the liquidator (the other side) the fee.
#[allow(clippy::too_many_arguments)]
pub fn bilateral_liquidate(lib: &[u8; 32], position: &OLive<Bilateral>, script: &LibScript, side: i64, a: &[i64], t0: i64, p: Payer) -> Result<(OBuilt, Statement, PosWithdraw, BilateralEnd)> {
    let (st, tk, e) = position.s.liq(side, a, t0, position.value as i64)?;
    Ok((bilateral_state(lib, position, script, &st, &tk.said(), p)?, st, tk, e))
}

/// `KpfStmtDisputePoint.dispute` of a bilateral statement (`thin_build::point_dispute`, as it is).
pub fn bilateral_point(lib: &[u8; 32], obj: &OLive<Statement>, script: &LibScript, disputer: [u8; 32], point: i64, p: Payer) -> Result<(OBuilt, Pointed)> {
    crate::thin_build::point_dispute(lib, obj, script, disputer, point, p)
}

/// `bilateral_point` with `hint` as its payload (`thin_build::point_dispute_with`): a price point's dispute names the
/// committee, the market and the time the members' posts are asked of, and the position's legs (`post::dispute_payload`).
pub fn bilateral_point_asking(lib: &[u8; 32], obj: &OLive<Statement>, script: &LibScript, disputer: [u8; 32], point: i64, hint: &[u8], p: Payer) -> Result<(OBuilt, Pointed)> {
    crate::thin_build::point_dispute_with(lib, obj, script, disputer, point, hint, p)
}

/// `KpfStmtApply` of a bilateral statement nobody disputed (`thin_build::stated_apply`, as it is).
pub fn bilateral_apply(lib: &[u8; 32], obj: &OLive<Statement>, script: &LibScript, p: Payer) -> Result<OBuilt> {
    crate::thin_build::stated_apply(lib, obj, script, p)
}

/// `KpfStmtVoid` of a bilateral statement out of its time, `on` the position as the statement binds it (its stater's
/// time written), which is shown (`thin_build::stated_void_shown`): landed late, before its stater may state again,
/// `ender` has 0.1 KAS, the side that did not state a quarter of the rest in its margin (the position written again is
/// `on.voided(st, landed)`), the stater the rest of the bond; of a time ahead, or later than that, the stake is lost,
/// half to `ender` and half burned (docs/DESIGN-STEP3-OFFERED.md, "A statement that lands late on a bilateral position
/// gives most of its bond back").
pub fn bilateral_void(lib: &[u8; 32], obj: &OLive<Statement>, on: &Bilateral, script: &LibScript, ender: [u8; 32], p: Payer) -> Result<OBuilt> {
    if on.hash() != obj.s.position {
        return invalid("the position shown is not the one the statement binds (its stater's time written)");
    }
    crate::thin_build::stated_void_shown(lib, obj, &bilateral_shown(on), script, ender, p)
}

/// What `KpfStmtVoid` is shown of a bilateral position: the push of its fixed part's hash and its 183 bytes, the
/// `BILATERAL_SHOWN` bytes whose hash is its state.
pub fn bilateral_shown(on: &Bilateral) -> Vec<u8> {
    [&[0x20u8][..], &on.fixed_hash()[..], &on.moving()[..]].concat()
}

/// `KpfStmtDisputePoint.lapse` of a point nobody answered (`thin_build::point_lapse`, as it is): the position as bound, both
/// bonds back.
pub fn bilateral_lapse(lib: &[u8; 32], obj: &OLive<Pointed>, script: &LibScript, p: Payer) -> Result<OBuilt> {
    crate::thin_build::point_lapse(lib, obj, script, p)
}

/// `KpfStmtDisputePoint.dismiss` of a dispute that landed too late (`thin_build::point_dismiss`, as it is).
pub fn bilateral_dismiss(lib: &[u8; 32], obj: &OLive<Pointed>, script: &LibScript, rkey: [u8; 32], p: Payer) -> Result<OBuilt> {
    crate::thin_build::point_dismiss(lib, obj, script, rkey, p)
}

/// `KpfStmtAnswerRow.answer` of the point `at` (a row) of a bilateral statement (`thin_build::answer_row_at`, as it is).
#[allow(clippy::too_many_arguments)]
pub fn bilateral_answer_row(lib: &[u8; 32], obj: &OLive<Pointed>, tk: &PosWithdraw, at: i64, prev: &[u8; 32], leg: &XLeg, script: &LibScript, rkey: [u8; 32], p: Payer, force: Option<bool>) -> Result<(OBuilt, bool)> {
    crate::thin_build::answer_row_at(lib, obj, tk, at, prev, leg, script, rkey, p, force)
}

/// How the answer of a point ends (`ends` of the answering twins), as `thin_build`'s: right, the statement stands
/// again, of the disputer's bond a quarter is the stater's and a quarter `rkey`'s (half the stater's where a
/// quarter is below 0.1 KAS); wrong, the position as bound again, the disputer's bond back and half the stater's to
/// `rkey`. `cite`: a citing copy's output, between the script's and the funding.
#[allow(clippy::too_many_arguments)]
pub(crate) fn point_ends(d: &mut ODraft, lib: &[u8; 32], obj: &OLive<Pointed>, script: &LibScript, id: Hash, lid: Hash, right: bool, rkey: [u8; 32], cite: Option<(&LibScript, usize)>, p: Payer) -> Result<()> {
    let q = &obj.s;
    let c = &q.st;
    let (half, quarter) = (c.bond / 2, c.bond / 4);
    let split = right && quarter >= crate::thin_build::ANSWER_PAY_MIN;
    if right {
        // (Decision 206: whoever answered has ANSWER_PAY; the rest of the disputer's bond stays in the object.)
        let pay = crate::thin_build::answer_pay(c.bond);
        d.out(obj.value - pay as u64, hash_spk(lib, &c.again().hash()), Some((0, id)), "bilateral statement", None);
        keep_with(d, script, lid, 0)?;
        if let Some((copy, at)) = cite {
            crate::thin_build::cite_out(d, copy, at, lid)?;
        }
        crate::thin_build::right_pay(d, pay, &rkey, &p);
        return Ok(());
    }
    if right {
        d.out(obj.value - c.bond as u64, hash_spk(lib, &c.again().hash()), Some((0, id)), "bilateral statement", None);
    } else {
        d.out(obj.value - 2 * c.bond as u64, hash_spk(lib, &c.position), Some((0, id)), "bilateral position", None);
    }
    keep_with(d, script, lid, if split { c.bond - 2 * quarter } else { c.bond - half })?;
    if let Some((copy, at)) = cite {
        crate::thin_build::cite_out(d, copy, at, lid)?;
    }
    d.fund(p.funds, &p.change_to);
    if right {
        if split {
            d.last(quarter, &rkey, "a quarter of the bond lost, to who answered", &p.change_to);
            d.payout(quarter, &c.stater_key, "a quarter of the bond lost, to the stater");
        } else {
            d.last(half, &c.stater_key, "half of the bond lost, to the stater", &p.change_to);
        }
    } else {
        d.last(c.bond, &q.disputer, "the disputer's bond", &p.change_to);
        d.payout(half, &rkey, "half of the bond lost, to who answered");
    }
    Ok(())
}

/// The arguments the answers of a point share after the position: the statement, the dispute, the point answered,
/// who answers and the verdict.
pub(crate) fn point_args(q: &Pointed, said: Vec<u8>, at: i64, rkey: [u8; 32], verdict: bool) -> Vec<Arg> {
    let c = &q.st;
    vec![iv(c.t0), bv(said), bv(c.outs.hash().to_vec()), iv(c.bond), bv(c.stater_key.to_vec()), iv(c.dispute_period), iv(c.max_delay), iv(c.held), bv(q.disputer.to_vec()), iv(q.point), iv(at), bv(rkey.to_vec()), iv(verdict as i64)]
}

fn point_of_bilateral(obj: &OLive<Pointed>, on: &Bilateral, tk: &PosWithdraw) -> Result<()> {
    let c = &obj.s.st;
    if c.arg != tk.arg() || !(KIND_POSITION_WITHDRAW..=KIND_POSITION_CLOSE).contains(&c.kind) {
        return invalid("the statement is not the one given, or not of kind 2 to 4");
    }
    if on.hash() != c.position {
        return invalid("the position is not the one the statement binds (its stater's time written)");
    }
    Ok(())
}

/// `KpfBiAnswerWithdraw.answer` (a withdrawal or a step) or `KpfBiAnswerClose.answer` (a whole liquidation, a close): the point
/// 0 of a disputed statement on `on`, the position as the statement binds it. The verdict is the model's
/// (`Bilateral::end_right`); with `force` the one given, for whoever tests that the script refuses it. A withdrawal's or
/// a step's answer is told the kind; a liquidation's is shown the position's legs and their mask (`lk` and `mk`,
/// docs/DESIGN-LAYOUT-W3.md 2.2 and "STEP-LEGS", SL.2), a close's nothing there.
#[allow(clippy::too_many_arguments)]
pub fn bilateral_answer_withdraw(lib: &[u8; 32], obj: &OLive<Pointed>, on: &Bilateral, tk: &PosWithdraw, script: &LibScript, rkey: [u8; 32], p: Payer, force: Option<bool>) -> Result<(OBuilt, bool)> {
    point_of_bilateral(obj, on, tk)?;
    let q = &obj.s;
    let c = &q.st;
    let right = force.unwrap_or_else(|| on.end_right(c.kind, tk, &c.stater_key, &c.outs, c.held));
    if force.is_none() && q.point != 0 && right {
        return invalid("a point other than the one disputed is answered only where it is wrong");
    }
    let liq = c.kind != KIND_POSITION_WITHDRAW && !is_step(c.kind, tk);
    Ok((bilateral_answer_by(lib, obj, on, tk, script, liq, rkey, p, right)?, right))
}

/// `bilateral_answer_withdraw` by the script `script` as given: the close answer's arguments where `close`, the withdrawal
/// answer's otherwise, whatever the statement is, and the verdict `right` as given (a test's: an answer a script must
/// refuse to give either way).
#[allow(clippy::too_many_arguments)]
pub fn bilateral_answer_by(lib: &[u8; 32], obj: &OLive<Pointed>, on: &Bilateral, tk: &PosWithdraw, script: &LibScript, close: bool, rkey: [u8; 32], p: Payer, right: bool) -> Result<OBuilt> {
    let q = &obj.s;
    let c = &q.st;
    let liq = close;
    let mut d = ODraft::new(p.rate, FeeMode::Relay);
    let id = slot_in(&mut d, lib, obj, &q.hash(), 1, 0, "disputed bilateral statement", 0)?;
    let mut args = head(0);
    args.extend([bv(on.terms()), bv(if liq { on.legs_root().to_vec() } else { on.root_shown(tk) }), bv(on.moving()), iv(c.kind)]);
    args.extend(point_args(q, tk.said(), 0, rkey, right));
    if liq {
        // (`ob`: the outputs shown, so that the answer reads an exit's last entry: docs/DESIGN-EXIT-ONE.md, 2.3.)
        args.push(bv(c.outs.bytes()));
        let (lk, mk) = close_legs_shown(on, c.kind);
        args.push(bv(lk));
        args.push(iv(mk));
    }
    let (_, lid) = copy_in(&mut d, lib, script, if liq { "KpfBiAnswerClose" } else { "KpfBiAnswerWithdraw" }, "answer", args)?;
    point_ends(&mut d, lib, obj, script, id, lid, right, rkey, None, p)?;
    d.finish()
}

/// What `KpfBiAnswerClose` is shown at `lk` and `mk` (docs/DESIGN-LAYOUT-W3.md, "STEP-LEGS", SL.2): of a liquidation,
/// the position's legs one after the other (111 bytes, or 129 with a holding fee) and the mask of those of 129 bytes,
/// bit i of leg i; of a close, nothing and 0.
pub fn close_legs_shown(on: &Bilateral, kind: i64) -> (Vec<u8>, i64) {
    if kind != KIND_POSITION_LIQUIDATE {
        return (vec![], 0);
    }
    let legs = (0..on.legs.len()).flat_map(|i| on.leg_bytes_at(i)).collect();
    let mask = (0..on.legs.len()).filter(|i| on.fee_of(*i).is_some()).map(|i| 1i64 << i).sum();
    (legs, mask)
}

/// A step (docs/DESIGN-LAYOUT-W3.md, 2): the liquidation (kind 3) of `side` by the other side's key at the prices `a` of
/// `t0` that cuts leg `k` by the least that leaves the side at its floor on what stays after the fee (the model's
/// `Bilateral::step`). The position goes on; the stater is paid the fee and its margin on the cut at the apply.
#[allow(clippy::too_many_arguments)]
pub fn bilateral_step(lib: &[u8; 32], position: &OLive<Bilateral>, script: &LibScript, side: i64, k: i64, a: &[i64], t0: i64, p: Payer) -> Result<(OBuilt, Statement, PosWithdraw)> {
    let (st, tk) = position.s.step(side, k, a, t0, position.value as i64)?;
    Ok((bilateral_state(lib, position, script, &st, &tk.said(), p)?, st, tk))
}

/// What the other side's tool states on `side` (the model's `Bilateral::liq_or_step`): the least step where one restores,
/// else the whole liquidation. `Ok(None)` where the side is not below its line.
#[allow(clippy::too_many_arguments)]
pub fn bilateral_liq_or_step(lib: &[u8; 32], position: &OLive<Bilateral>, script: &LibScript, side: i64, a: &[i64], t0: i64, p: Payer) -> Result<Option<(OBuilt, Statement, PosWithdraw, Option<BilateralEnd>)>> {
    let Some((st, tk, e)) = position.s.liq_or_step(side, a, t0, position.value as i64)? else { return Ok(None) };
    Ok(Some((bilateral_state(lib, position, script, &st, &tk.said(), p)?, st, tk, e)))
}

/// `KpfBiAnswerPrice.answer`: the point 2i of a disputed statement on `on` (as it binds it), answered by the
/// committee's price note for the leg's market at the statement's time in a citation (input 2; the chain view is set
/// first: `verify::set_chain_view`). The verdict is the note's band's (`thin::price_verdict`, review IR13-11): refused
/// where the note proves neither (`thin::NEITHER`), unless `force` asks one.
#[allow(clippy::too_many_arguments)]
pub fn bilateral_answer_price(lib: &[u8; 32], obj: &OLive<Pointed>, on: &Bilateral, tk: &PosWithdraw, script: &LibScript, cite: (&LibScript, &crate::thin_build::Cited), rkey: [u8; 32], p: Payer, force: Option<bool>) -> Result<(OBuilt, bool)> {
    bilateral_answer_price_at(lib, obj, on, tk, script, cite, obj.s.point, rkey, p, force)
}

/// `bilateral_answer_price` of the price point `at`, which may be another point than the one disputed: then answered
/// WRONG alone (an answer may answer another point WRONG, `KpfBiAnswerPrice`), as the loop answers a shield's wrong
/// price within the shield's own dispute (decision 224 of docs/DESIGN-STAKE-CAP.md, and 233).
#[allow(clippy::too_many_arguments)]
pub fn bilateral_answer_price_at(lib: &[u8; 32], obj: &OLive<Pointed>, on: &Bilateral, tk: &PosWithdraw, script: &LibScript, cite: (&LibScript, &crate::thin_build::Cited), at: i64, rkey: [u8; 32], p: Payer, force: Option<bool>) -> Result<(OBuilt, bool)> {
    point_of_bilateral(obj, on, tk)?;
    let q = &obj.s;
    let c = &q.st;
    if at < 2 || at % 2 != 0 {
        return invalid("a price is the point 2i");
    }
    let i = (at / 2) as usize;
    if i > on.legs.len() || i > tk.rows.len() {
        return invalid("the point is beyond the legs or the trace");
    }
    let (l, n) = (&on.legs[i - 1], &cite.1.note);
    if n.committee != l.committee || n.market != l.market || n.t0 != c.t0 || n.spread_bps * 4 > on.t.g_bps {
        return invalid("the citation is not of the leg's committee and market and the statement's time, or the committee's spread leaves the tolerance no margin");
    }
    let prev = on.chain_before(i - 1);
    let before_g = if i >= 2 { tk.rows[i - 2].g } else { [0; 32] };
    // (One-sided, docs/DESIGN-IR-CORRECTIONS.md E5: within g against the stater, within the citation's spread in its
    // favour; of every price of the note's band, review IR13-11.)
    let right = match force {
        Some(v) => v,
        None if prev != before_g => false,
        None => n.verdict(l, tk.rows[i - 1].a, on.t.g_bps, crate::thin::stater_favours_up(&c.stater_key, &on.a_key, &on.b_key, l)).ok_or_else(|| Error::Invalid(crate::thin::NEITHER.into()))?,
    };
    if at != q.point && right && force.is_none() {
        return invalid("a point other than the one disputed is answered only where it is wrong");
    }
    let mut d = ODraft::new(p.rate, FeeMode::Relay);
    let id = slot_in(&mut d, lib, obj, &q.hash(), 1, 0, "disputed bilateral statement", 0)?;
    let who: Vec<u8> = [0i64, 2, 2].iter().flat_map(|w| sm8(*w)).collect();
    let mut args = vec![bv(who), bv(sm8(0).to_vec()), iv(pinned::kit().object_len() as i64), bv(on.terms()), bv(on.legs_root().to_vec()), bv(on.moving()), iv(c.kind)];
    args.extend(point_args(q, tk.said(), at, rkey, right));
    // (A leg with a holding fee is shown whole, 129 bytes, to the twin: docs/DESIGN-SWITCHES.md, B.9.)
    args.extend([bv(prev.to_vec()), bv(on.leg_bytes_at(i - 1))]);
    let name = if on.fee_of(i - 1).is_some() { "KpfBiAnswerPriceHoldingFee" } else { "KpfBiAnswerPrice" };
    let (_, lid) = copy_in(&mut d, lib, script, name, "answer", args)?;
    let (cat, _) = crate::thin_build::cite_in(&mut d, lib, cite.0, cite.1)?;
    point_ends(&mut d, lib, obj, script, id, lid, right, rkey, Some((cite.0, cat)), p)?;
    Ok((d.finish()?, right))
}

/// `KpfBiHandOver.handOver`: `side`'s key (`s`) hands its side to `to` (`t`); both sign the whole, the one that stays does
/// not. The newcomer funds (`p`, the payer, whose change it is) and pays the leaver `price` in the same transaction
/// (output 2, where it is above nothing). The payer's first coin, or the position's input, landed at or after the
/// side cooldown (review T29-2: not the position cooldown). Returns the transaction and the position as it goes on.
pub fn bilateral_hand_over(lib: &[u8; 32], position: &OLive<Bilateral>, script: &LibScript, side: i64, to: [u8; 32], price: i64, p: Payer) -> Result<(OBuilt, Bilateral)> {
    let a = &position.s;
    let leaver = a.key_of(side).ok_or_else(|| Error::Invalid("a side is a (1) or b (2)".into()))?;
    let f = landed_at_or_after(a.time_of(side).unwrap_or(0), position.daa, p.funds, 2)?;
    let f_landed = if f == 0 { position.daa } else { p.funds[f as usize - 2].daa };
    let next = a.passed(side, to, position.daa as i64, f_landed as i64, position.value as i64)?;
    if price < 0 {
        return invalid("what the newcomer pays is not below zero (a leaver that pays to be taken out adds its own coins)");
    }
    let mut d = ODraft::new(p.rate, FeeMode::Relay);
    let id = slot_in(&mut d, lib, position, &a.hash(), 1, 0, "bilateral position", 0)?;
    let mut args = head(0);
    args.extend([bv(a.fixed_hash().to_vec()), bv(a.moving()), iv(side), bv(to.to_vec()), iv(f), Arg::Sig(leaver), Arg::Sig(to)]);
    let (_, lid) = copy_in(&mut d, lib, script, "KpfBiHandOver", "handOver", args)?;
    d.out(position.value, hash_spk(lib, &next.hash()), Some((0, id)), "bilateral position", None);
    keep_out(&mut d, script, 1, lid)?;
    if price > 0 {
        d.payout(price, &leaver, "what the newcomer pays the leaver");
    }
    d.fund(p.funds, &p.change_to);
    Ok((d.finish()?, next))
}

// ================================================================ several legs (docs/DESIGN-STEP2-LEGS.md; its last section holds)
//
// Two positions of the same two keys made one (`KpfBiMerge`), two legs of one market in one position offset or combined
// (`KpfBiNet`): by nobody's signature (every side's time nothing or even), by one side's key alone (its own time
// nothing or even: review T32-2), or by both keys' (any times); `by` is `By` (or `true` both, `false` nobody). Unless
// both sign, the input shown landed two max delays after each position did (T32-3). The sender's coins pay the fees and
// the copy's 0.002 KAS; nothing is tipped.

/// The signatures a merge or a net carries: A's of the whole where A signs, B's where B does, else 65 bytes of
/// nothing in its place (the scripts read a last byte other than 1 so).
pub(crate) fn sig_args(a: &Bilateral, by: By) -> [Arg; 2] {
    let none = || bv(vec![0; 65]);
    [if by.a_signs() { Arg::Sig(a.a_key) } else { none() }, if by.b_signs() { Arg::Sig(a.b_key) } else { none() }]
}

/// The index of an input that landed at or after `time`: a payer's coin (inputs from `first` on), else an object at
/// one of `objects` (its index, its DAA).
pub(crate) fn landed_from(time: i64, objects: &[(usize, u64)], funds: &[KeyUtxo], first: usize) -> Result<(i64, i64)> {
    if let Some(i) = funds.iter().position(|c| c.daa as i64 >= time) {
        return Ok(((first + i) as i64, funds[i].daa as i64));
    }
    if let Some((i, daa)) = objects.iter().find(|(_, d)| *d as i64 >= time) {
        return Ok((*i as i64, *daa as i64));
    }
    invalid(format!("no input landed at or after DAA {time}: fund with a coin that landed at or after it"))
}

/// The latest of the times a merge's input is held to: both position cooldowns and the four side cooldowns.
pub fn merge_time(x1: &Bilateral, x2: &Bilateral) -> i64 {
    [x1.cooldown, x2.cooldown, x1.a_cooldown, x1.b_cooldown, x2.a_cooldown, x2.b_cooldown].into_iter().max().unwrap_or(0)
}

/// The earliest DAA the input a merge by `by` shows may have landed at: `merge_time`, and unless both sign two
/// max delays after each position that carries a position cooldown landed (review T32-3, as T32-9 left it in
/// `KpfBiMerge` and `merge_refusal`; review T34-5: a position fresh from a match or a taking merges at once).
pub fn merge_coin_time(x1: &OLive<Bilateral>, x2: &OLive<Bilateral>, by: By) -> i64 {
    let t = merge_time(&x1.s, &x2.s);
    if by == By::Both {
        return t;
    }
    let late2 = x1.s.t.late_daa.saturating_mul(2);
    [x1, x2].iter().filter(|x| x.s.cooldown != 0).fold(t, |t, x| t.max((x.daa as i64).saturating_add(late2)))
}

/// The earliest DAA the input a net by `by` shows may have landed at: the position cooldown, and unless both sign two
/// max delays after the position landed (review T32-3).
pub fn net_coin_time(x: &OLive<Bilateral>, by: By) -> i64 {
    if by == By::Both {
        return x.s.cooldown;
    }
    x.s.cooldown.max((x.daa as i64).saturating_add(x.s.t.late_daa.saturating_mul(2)))
}

/// `KpfBiMerge.merge`: the positions `x1` (input 0) and `x2` (input 1) made one (the model's `Bilateral::merge`, which
/// refuses what the script refuses), the script at input 2, the payer's coins after it. Output 0 the one position at
/// the first's slot, holding what both held; output 1 the change; output 2 the copy. `by`: who signs (`By`; `true`
/// both, a partly signed transaction passing between them; `false` nobody). Returns the transaction and the position.
pub fn bilateral_merge(lib: &[u8; 32], x1: &OLive<Bilateral>, x2: &OLive<Bilateral>, script: &LibScript, by: impl Into<By>, p: Payer) -> Result<(OBuilt, Bilateral)> {
    let by = by.into();
    let (f, f_landed) = landed_from(merge_coin_time(x1, x2, by), &[(0, x1.daa), (1, x2.daa)], p.funds, 3)?;
    let out = Bilateral::merge(&Shown { x: &x1.s, held: x1.value as i64, landed: x1.daa as i64 }, &Shown { x: &x2.s, held: x2.value as i64, landed: x2.daa as i64 }, f_landed, by)?;
    let b = bilateral_merge_as(lib, x1, x2, script, &out, x1.value + x2.value, f, by, p)?;
    Ok((b, out))
}

/// The same with the position written and its value as given (a test's forgeries): nothing is checked here; what the
/// script refuses is refused when the transaction is run.
#[allow(clippy::too_many_arguments)]
pub fn bilateral_merge_as(lib: &[u8; 32], x1: &OLive<Bilateral>, x2: &OLive<Bilateral>, script: &LibScript, out: &Bilateral, value: u64, f: i64, by: impl Into<By>, p: Payer) -> Result<OBuilt> {
    let (a, b) = (&x1.s, &x2.s);
    let last = a.legs.last().ok_or_else(|| Error::Invalid("the first position has no leg".into()))?;
    let prev = a.chain_before(a.legs.len() - 1);
    let mut d = ODraft::new(p.rate, FeeMode::Relay);
    let id = slot_in(&mut d, lib, x1, &a.hash(), 2, 0, "first bilateral position", 0)?;
    slot_in(&mut d, lib, x2, &b.hash(), 2, 1, "second bilateral position", 0)?;
    let who: Vec<u8> = [0i64, 1, 1].iter().flat_map(|w| sm8(*w)).collect();
    let mut args = vec![bv(who), bv(sm8(0).to_vec()), iv(pinned::kit().object_len() as i64), bv(a.terms()), bv(leg_bytes(last)), bv(prev.to_vec()), bv(a.moving()), bv(b.legs.iter().flat_map(leg_bytes).collect()), bv(b.moving()), iv(f)];
    args.extend(sig_args(a, by.into()));
    let (at, lid) = copy_in(&mut d, lib, script, "KpfBiMerge", "merge", args)?;
    debug_assert_eq!(at, 2);
    d.out(value, hash_spk(lib, &out.hash()), Some((0, id)), "bilateral position", None);
    d.fund(p.funds, &p.change_to);
    keep_out(&mut d, script, 2, lid)?;
    d.finish()
}

/// `KpfBiNet.net`: the legs `ia < ib` of the position (input 0) offset or combined (the model's `Bilateral::net`), the script
/// at input 1, the payer's coins after it; `ep` the combined leg's entry, or 0 for an offset. Where the position goes on:
/// output 0 the position, output 1 the copy, then the change. Where it ends: output 0 the change, output 1 the copy,
/// B's due at the one before the last output and A's at the last (a filler between, so that each is after every
/// input's index).
#[allow(clippy::too_many_arguments)]
pub fn bilateral_net(lib: &[u8; 32], x: &OLive<Bilateral>, script: &LibScript, ia: usize, ib: usize, ep: i64, by: impl Into<By>, p: Payer) -> Result<(OBuilt, BilateralNet)> {
    let by = by.into();
    let (f, f_landed) = landed_from(net_coin_time(x, by), &[(0, x.daa)], p.funds, 2)?;
    let net = x.s.net(x.value as i64, ia, ib, ep, x.daa as i64, f_landed, by)?;
    let b = bilateral_net_as(lib, x, script, ia, ib, ep, &net, f, by, p)?;
    Ok((b, net))
}

/// The same with what the net writes as given (a test's forgeries).
#[allow(clippy::too_many_arguments)]
pub fn bilateral_net_as(lib: &[u8; 32], x: &OLive<Bilateral>, script: &LibScript, ia: usize, ib: usize, ep: i64, net: &BilateralNet, f: i64, by: impl Into<By>, p: Payer) -> Result<OBuilt> {
    let a = &x.s;
    let mut d = ODraft::new(p.rate, FeeMode::Relay);
    let id = slot_in(&mut d, lib, x, &a.hash(), 1, 0, "bilateral position", 0)?;
    let mut args = head(0);
    args.extend([bv(a.terms()), bv(a.legs.iter().flat_map(leg_bytes).collect()), bv(a.moving()), iv(ia as i64), iv(ib as i64), iv(ep), iv(f)]);
    args.extend(sig_args(a, by.into()));
    let (_, lid) = copy_in(&mut d, lib, script, "KpfBiNet", "net", args)?;
    match net {
        BilateralNet::Goes(next) => {
            d.out(x.value, hash_spk(lib, &next.hash()), Some((0, id)), "bilateral position", None);
            keep_out(&mut d, script, 1, lid)?;
            d.fund(p.funds, &p.change_to);
        }
        BilateralNet::Ends { pay_a, pay_b } => {
            d.fund(p.funds, &p.change_to);
            keep_out(&mut d, script, 1, lid)?;
            if *pay_b > 0 {
                d.last(*pay_b, &a.b_key, "side b", &p.change_to);
                if *pay_a > 0 {
                    d.payout(*pay_a, &a.a_key, "side a");
                } else {
                    d.plain(100_000_000, &p.change_to, "filler");
                }
            } else {
                d.last(*pay_a, &a.a_key, "side a", &p.change_to);
            }
        }
    }
    d.finish()
}

/// Who a tool of `key` signs a merge or a net of positions by, tried in this order: nobody where it takes them, else
/// `key`'s side alone (review T32-2: the other side stated on one of them), of the position `x` (the first of a
/// merge), where `key` is one of its sides.
fn bys_of(x: &Bilateral, key: &[u8; 32]) -> Vec<By> {
    let mut v = vec![By::Nobody];
    if x.a_key == *key {
        v.push(By::A);
    } else if x.b_key == *key {
        v.push(By::B);
    }
    v
}

/// The pairs of positions a tool of `key` merges in a folder (`accounts`, live), oldest first: for each counterparty,
/// the two oldest positions with it that nobody's signature merges, or else `key`'s alone (`merge_refusal`, with the
/// input shown at the earliest it may have landed, `merge_coin_time`), the older first, and who signs. One pair a
/// counterparty a pass.
pub fn merges_of(positions: &[OLive<Bilateral>], key: &[u8; 32]) -> Vec<(usize, usize, By)> {
    let mut idx: Vec<usize> = (0..positions.len()).filter(|i| positions[*i].s.a_key == *key || positions[*i].s.b_key == *key).collect();
    idx.sort_by_key(|i| (positions[*i].daa, *i));
    let other = |a: &Bilateral| if a.a_key == *key { a.b_key } else { a.a_key };
    let mut seen = std::collections::BTreeSet::new();
    let mut out = vec![];
    for (k, &i) in idx.iter().enumerate() {
        let cp = other(&positions[i].s);
        if seen.contains(&cp) {
            continue;
        }
        for &j in &idx[k + 1..] {
            if other(&positions[j].s) != cp {
                continue;
            }
            let (x1, x2) = (&positions[i], &positions[j]);
            let s1 = Shown { x: &x1.s, held: x1.value as i64, landed: x1.daa as i64 };
            let s2 = Shown { x: &x2.s, held: x2.value as i64, landed: x2.daa as i64 };
            if let Some(by) = bys_of(&x1.s, key).into_iter().find(|by| crate::bilateral::merge_refusal(&s1, &s2, merge_coin_time(x1, x2, *by), *by).is_none()) {
                seen.insert(cp);
                out.push((i, j, by));
                break;
            }
        }
    }
    out
}

/// The net a tool of `key` sends on a position (opposite directions first, then the same direction, until one leg a market): the
/// pair, its entry and who signs (nobody's where it is taken, else `key`'s side alone), where the model takes it
/// with the input shown at the earliest it may have landed (`net_coin_time`).
pub fn nets_of(x: &OLive<Bilateral>, key: &[u8; 32]) -> Option<(usize, usize, i64, By)> {
    let (ia, ib) = x.s.net_pair()?;
    let ep = x.s.net_entry(ia, ib)?;
    let by = bys_of(&x.s, key).into_iter().find(|by| x.s.net(x.value as i64, ia, ib, ep, x.daa as i64, net_coin_time(x, *by), *by).is_ok())?;
    Some((ia, ib, ep, by))
}

/// `nets_of` for a position under the count's flag of a holding fee (`KpfBiNetHoldingFee`): where the pair's cancelled
/// units owe each other a fee on balance, only the side it is paid to signs, and the time is the later clock here (the
/// tool pays to its coin's landing).
pub fn nets_fee_of(x: &OLive<Bilateral>, key: &[u8; 32]) -> Option<(usize, usize, i64, By)> {
    let (ia, ib) = x.s.net_pair()?;
    let ep = x.s.net_entry(ia, ib)?;
    let rl = [x.s.fee_of(ia), x.s.fee_of(ib)].iter().flatten().map(|f| f.from).max().unwrap_or(0);
    let t = x.s.net_fee_time(ia, ib, rl.max(1));
    let by = bys_of(&x.s, key).into_iter().find(|by| x.s.net_fee(x.value as i64, ia, ib, ep, t, x.daa as i64, net_coin_time(x, *by).max(rl).max(t), *by).is_ok())?;
    Some((ia, ib, ep, by))
}

// ================================================================ step 3: the offered side (docs/DESIGN-STEP3-OFFERED.md 2 and 6.2;
// its last section, review T33, holds)
//
// A side offered by a note placed through an anchor (`KpfOfferPlaceBilateral.place`), cancelled by its leaver or refunded by
// anyone after its expiry (`cancel`, `refund`), and taken by a newcomer that signs alone (`KpfOfferTakeBilateral.take`).

/// `KpfOfferPlaceBilateral.place`: the leaver (`o.key`, which signs) places the note `o` through an anchor of a bilateral
/// registry, the note holding `value` (its gift and a note's least at the least: the tool writes 5 KAS, docs 15.21).
/// Output 0 the note, output 1 the copy, output 2 the anchor again.
pub fn bilateral_offer_place(lib: &[u8; 32], anchor: &Anchor, script: &LibScript, o: &BilateralOffer, value: u64, p: Payer) -> Result<OBuilt> {
    if let Some(why) = offer_place_refusal(o, value as i64) {
        return invalid(format!("KpfOfferPlaceBilateral refuses it: {why}"));
    }
    if p.funds.is_empty() {
        return invalid("an offer needs a funding input");
    }
    bilateral_offer_place_as(lib, anchor, script, o, value, p)
}

/// `bilateral_offer_place` with the transaction's payload `payload`: a ticket's leg and keeps
/// (`exit::ticket_payload`, docs/DESIGN-LAYOUT-W3.md 4.2), which its state binds in `h` and does not say.
pub fn bilateral_offer_place_noted(lib: &[u8; 32], anchor: &Anchor, script: &LibScript, o: &BilateralOffer, value: u64, p: Payer, payload: Vec<u8>) -> Result<OBuilt> {
    if let Some(why) = offer_place_refusal(o, value as i64) {
        return invalid(format!("KpfOfferPlaceBilateral refuses it: {why}"));
    }
    if p.funds.is_empty() {
        return invalid("an offer needs a funding input");
    }
    bilateral_offer_place_as_with(lib, anchor, script, o, value, p, payload)
}

/// The fee mode of a transaction of offer notes (review IR14-5): where any is an exit's ticket, every mass the mempool
/// ranks it by is paid, its storage among them (a ticket is an output under a covenant, two storage units:
/// `FeeMode::Priority`), so that a placement, a renewal or a cancel of tickets ranks with the transactions that pay
/// the relay floor; an offered side's note as before.
pub fn notes_fee_mode<'a>(mut notes: impl Iterator<Item = &'a BilateralOffer>) -> FeeMode {
    if notes.any(|o| crate::exit::is_exit_to(&o.to)) {
        FeeMode::Priority
    } else {
        FeeMode::Relay
    }
}

/// The same with the note and its value as given (a test's forgeries): nothing is checked here.
pub fn bilateral_offer_place_as(lib: &[u8; 32], anchor: &Anchor, script: &LibScript, o: &BilateralOffer, value: u64, p: Payer) -> Result<OBuilt> {
    bilateral_offer_place_as_with(lib, anchor, script, o, value, p, vec![])
}

fn bilateral_offer_place_as_with(lib: &[u8; 32], anchor: &Anchor, script: &LibScript, o: &BilateralOffer, value: u64, p: Payer, payload: Vec<u8>) -> Result<OBuilt> {
    let mut d = ODraft::new(p.rate, notes_fee_mode([o].into_iter()));
    let id = slot_in(&mut d, lib, anchor, &anchor_bilateral_hash(), 1, 0, "bilateral anchor", 0)?;
    let mut args = head(0);
    args.extend(offer_fields(o));
    args.push(Arg::Sig(o.key));
    let (_, lid) = copy_in(&mut d, lib, script, "KpfOfferPlaceBilateral", "place", args)?;
    d.out(value, hash_spk(lib, &o.hash()), Some((0, id)), "offered side", None);
    keep_out(&mut d, script, 1, lid)?;
    d.out(anchor.value, anchor_bilateral_spk(lib), Some((0, id)), "bilateral anchor", None);
    d.payload = payload;
    d.fund(p.funds, &p.change_to);
    d.finish()
}

/// The 104 bytes of a note's fields `KpfOfferPlaceBilateral.replace` and `placeMany` read: `h`, the side, the base, the
/// price, the gift, `to` and the expiry (the key is the entry's).
pub fn offer_bytes(o: &BilateralOffer) -> Vec<u8> {
    [&o.h[..], &sm8(o.side), &sm8(o.base), &sm8(o.price), &sm8(o.gift), &o.to, &sm8(o.expiry)].concat()
}

/// `KpfOfferPlaceBilateral.replace` (docs/DESIGN-EXIT-ONE.md, 2.9): one to three notes of one key spent (the first at
/// input 0, the others after the copy, at inputs 2 and 3, named at places 1 and 2) and none to three of the same key
/// written, each holding the value given, in one transaction the key signs. Output 0 the first new note (or, of none,
/// what the old ones held, to the key), output 1 the copy, then the other new notes, then what the old notes held beyond
/// the new ones, to the key (below 0.1 KAS, to the first new note).
pub fn bilateral_offer_replace(lib: &[u8; 32], olds: &[OLive<BilateralOffer>], news: &[(BilateralOffer, u64)], script: &LibScript, p: Payer) -> Result<OBuilt> {
    bilateral_offer_replace_noted(lib, olds, news, script, p, vec![])
}

/// `bilateral_offer_replace` with the transaction's payload `payload` (`bilateral_offer_place_noted`).
pub fn bilateral_offer_replace_noted(lib: &[u8; 32], olds: &[OLive<BilateralOffer>], news: &[(BilateralOffer, u64)], script: &LibScript, p: Payer, payload: Vec<u8>) -> Result<OBuilt> {
    if olds.is_empty() || olds.len() > 3 || news.len() > 3 {
        return invalid("a replace spends one to three notes and writes none to three");
    }
    let key = olds[0].s.key;
    if olds.iter().any(|o| o.s.key != key) || news.iter().any(|(o, _)| o.key != key) {
        return invalid("a replace is of the notes of one key");
    }
    for (o, v) in news {
        if let Some(why) = offer_place_refusal(o, *v as i64) {
            return invalid(format!("KpfOfferPlaceBilateral refuses a new note: {why}"));
        }
    }
    let mut d = ODraft::new(p.rate, notes_fee_mode(olds.iter().map(|o| &o.s).chain(news.iter().map(|(o, _)| o))));
    let id = slot_in(&mut d, lib, &olds[0], &olds[0].s.hash(), 1, 0, "a note replaced", 0)?;
    // (Note k at place k: the first at input 0, the others at inputs 2 and 3; a place after the last names it again.)
    let p1 = if olds.len() > 1 { 2i64 } else { 0 };
    let places = [0i64, p1, if olds.len() > 2 { 3 } else { p1 }];
    let mut args = head(0);
    args[0] = bv(places.iter().flat_map(|w| sm8(*w)).collect());
    let ob: Vec<u8> = olds.iter().flat_map(|o| offer_bytes(&o.s)).collect();
    let nb: Vec<u8> = news.iter().flat_map(|(o, _)| offer_bytes(o)).collect();
    args.extend([bv(key.to_vec()), bv(ob), bv(nb), Arg::Sig(key)]);
    let (_, lid) = copy_in(&mut d, lib, script, "KpfOfferPlaceBilateral", "replace", args)?;
    for (k, o) in olds.iter().enumerate().skip(1) {
        slot_in(&mut d, lib, o, &o.s.hash(), 1, k as i64, "a note replaced", 0)?;
    }
    let held: u64 = olds.iter().map(|o| o.value).sum();
    let given: u64 = news.iter().map(|(_, v)| *v).sum();
    let rest = held.saturating_sub(given);
    let small = rest > 0 && rest < crate::bilateral::PAY_MIN as u64;
    match news.first() {
        Some((o, v)) => {
            d.out(*v + if small { rest } else { 0 }, hash_spk(lib, &o.hash()), Some((0, id)), "a note", None);
        }
        None => {
            d.payout(held as i64, &key, "the notes, back to their key");
        }
    }
    keep_out(&mut d, script, 1, lid)?;
    for (o, v) in news.iter().skip(1) {
        d.out(*v, hash_spk(lib, &o.hash()), Some((0, id)), "a note", None);
    }
    if !news.is_empty() && rest >= crate::bilateral::PAY_MIN as u64 {
        d.payout(rest as i64, &key, "what the old notes held beyond the new ones");
    }
    d.payload = payload;
    d.fund(p.funds, &p.change_to);
    d.finish()
}

/// `KpfOfferPlaceBilateral.placeMany` (docs/DESIGN-EXIT-ONE.md, 2.9): one to nine notes of one key placed through one
/// anchor in one transaction the key signs. Outputs: the first note, the copy, the other notes, the anchor again.
pub fn bilateral_offer_place_many(lib: &[u8; 32], anchor: &Anchor, script: &LibScript, news: &[(BilateralOffer, u64)], p: Payer) -> Result<OBuilt> {
    bilateral_offer_place_many_noted(lib, anchor, script, news, p, vec![])
}

/// `bilateral_offer_place_many` with the transaction's payload `payload` (`bilateral_offer_place_noted`).
pub fn bilateral_offer_place_many_noted(lib: &[u8; 32], anchor: &Anchor, script: &LibScript, news: &[(BilateralOffer, u64)], p: Payer, payload: Vec<u8>) -> Result<OBuilt> {
    if news.is_empty() || news.len() > 9 {
        return invalid("placeMany writes one to nine notes");
    }
    let key = news[0].0.key;
    if news.iter().any(|(o, _)| o.key != key) {
        return invalid("placeMany places the notes of one key");
    }
    for (o, v) in news {
        if let Some(why) = offer_place_refusal(o, *v as i64) {
            return invalid(format!("KpfOfferPlaceBilateral refuses a note: {why}"));
        }
    }
    let mut d = ODraft::new(p.rate, notes_fee_mode(news.iter().map(|(o, _)| o)));
    let id = slot_in(&mut d, lib, anchor, &anchor_bilateral_hash(), 1, 0, "bilateral anchor", 0)?;
    let mut args = head(0);
    let nb: Vec<u8> = news.iter().flat_map(|(o, _)| offer_bytes(o)).collect();
    args.extend([bv(key.to_vec()), bv(nb), Arg::Sig(key)]);
    let (_, lid) = copy_in(&mut d, lib, script, "KpfOfferPlaceBilateral", "placeMany", args)?;
    d.out(news[0].1, hash_spk(lib, &news[0].0.hash()), Some((0, id)), "a note", None);
    keep_out(&mut d, script, 1, lid)?;
    for (o, v) in news.iter().skip(1) {
        d.out(*v, hash_spk(lib, &o.hash()), Some((0, id)), "a note", None);
    }
    d.out(anchor.value, anchor_bilateral_spk(lib), Some((0, id)), "bilateral anchor", None);
    d.payload = payload;
    d.fund(p.funds, &p.change_to);
    d.finish()
}

/// The fields `KpfOfferPlaceBilateral`'s entries are shown after the first three: `h`, the key, the side, the base, the
/// price, the gift, `to` and the expiry.
fn offer_fields(o: &BilateralOffer) -> Vec<Arg> {
    vec![bv(o.h.to_vec()), bv(o.key.to_vec()), iv(o.side), iv(o.base), iv(o.price), iv(o.gift), bv(o.to.to_vec()), iv(o.expiry)]
}

fn offer_end(lib: &[u8; 32], note: &OLive<BilateralOffer>, script: &LibScript, signed: bool, p: Payer) -> Result<(OBuilt, i64, i64)> {
    let o = &note.s;
    let (to_key, k, age, f) = if signed {
        (note.value as i64, 0, 0, 0)
    } else if o.expiry > 0 {
        let f = landed_at_or_after(o.expiry, note.daa, p.funds, 2)?;
        let landed = if f == 0 { note.daa } else { p.funds[f as usize - 2].daa };
        let (a, k) = o.refunded(note.value as i64, landed as i64, 0)?;
        (a, k, 0, f)
    } else {
        let (a, k) = o.refunded(note.value as i64, 0, IDLE_DAA)?;
        (a, k, IDLE_DAA, 0)
    };
    let mut d = ODraft::new(p.rate, notes_fee_mode([o].into_iter()));
    slot_in(&mut d, lib, note, &o.hash(), 1, 0, "offered side", age as u64)?;
    let mut args = head(age);
    args.extend(offer_fields(o));
    args.push(if signed { Arg::Sig(o.key) } else { iv(f) });
    let (_, lid) = copy_in(&mut d, lib, script, "KpfOfferPlaceBilateral", if signed { "cancel" } else { "refund" }, args)?;
    d.payout(to_key, &o.key, "the note, back to its leaver");
    keep_out(&mut d, script, 1, lid)?;
    d.fund(p.funds, &p.change_to);
    Ok((d.finish()?, to_key, k))
}

/// `KpfOfferPlaceBilateral.cancel`: the leaver cancels its note (its key signs); all the note holds to the leaver at
/// output 0.
pub fn bilateral_offer_cancel(lib: &[u8; 32], note: &OLive<BilateralOffer>, script: &LibScript, p: Payer) -> Result<OBuilt> {
    Ok(offer_end(lib, note, script, true, p)?.0)
}

/// `KpfOfferPlaceBilateral.refund`: anyone refunds a note after its expiry (an input that landed at or after it is shown:
/// the payer's coin, or the note's own input), or a note of no expiry once its input is `IDLE_DAA` old. The leaver is
/// paid all the note holds less `PAY_MIN` at output 0; the sender keeps `PAY_MIN` in its change. Returns (the
/// transaction, what the leaver is paid, what the sender keeps).
pub fn bilateral_offer_refund(lib: &[u8; 32], note: &OLive<BilateralOffer>, script: &LibScript, p: Payer) -> Result<(OBuilt, i64, i64)> {
    offer_end(lib, note, script, false, p)
}

/// `KpfOfferTakeBilateral.take`: the newcomer `n` (which signs and funds: `p`, whose change is its own) takes the side the
/// note offers of the position, adding `delta` to the side's margin. Input 0 the position, input 1 the copy, input 2 the
/// note; the payer's coins after them. Output 0 the position (holding `delta` more), output 1 the copy, then the change,
/// and the leaver's payment last (the place of input 0 counted from the end; fillers of 1 KAS to the change's key
/// between where the outputs are fewer than the inputs). The payer's first coin that landed at or after the side's
/// cooldown, or the position's input, shows it. Returns the transaction and the position as it goes on.
pub fn bilateral_offer_take(lib: &[u8; 32], position: &OLive<Bilateral>, note: &OLive<BilateralOffer>, script: &LibScript, n: [u8; 32], delta: i64, p: Payer) -> Result<(OBuilt, Bilateral)> {
    let a = &position.s;
    let t = a.time_of(note.s.side).ok_or_else(|| Error::Invalid("a side is 1 (A) or 2 (B)".into()))?;
    let f = landed_at_or_after(t, position.daa, p.funds, 3)?;
    let f_landed = if f == 0 { position.daa } else { p.funds[f as usize - 3].daa };
    let (next, paid) = a.taken(&note.s, n, delta, position.daa as i64, f_landed as i64, position.value as i64, note.value as i64)?;
    let b = bilateral_offer_take_as(lib, position, note, script, n, delta, &next, position.value + delta as u64, paid, f, p)?;
    Ok((b, next))
}

/// The same with the position written, its value and the leaver's payment as given (a test's forgeries): nothing is
/// checked here; what the script refuses is refused when the transaction is run.
#[allow(clippy::too_many_arguments)]
pub fn bilateral_offer_take_as(lib: &[u8; 32], position: &OLive<Bilateral>, note: &OLive<BilateralOffer>, script: &LibScript, n: [u8; 32], delta: i64, next: &Bilateral, value: u64, paid: i64, f: i64, p: Payer) -> Result<OBuilt> {
    let (a, o) = (&position.s, &note.s);
    let mut d = ODraft::new(p.rate, FeeMode::Relay);
    let id = slot_in(&mut d, lib, position, &a.hash(), 1, 0, "bilateral position", 0)?;
    let who: Vec<u8> = [0i64, 2, 2].iter().flat_map(|w| sm8(*w)).collect();
    let mut args = vec![bv(who), bv(sm8(0).to_vec()), iv(pinned::kit().object_len() as i64), bv(a.fixed_hash().to_vec()), bv(a.moving())];
    args.extend([iv(o.side), iv(o.base), iv(o.price), iv(o.gift), bv(o.to.to_vec()), iv(o.expiry), iv(delta), bv(n.to_vec()), iv(f), Arg::Sig(n)]);
    let (at, lid) = copy_in(&mut d, lib, script, "KpfOfferTakeBilateral", "take", args)?;
    debug_assert_eq!(at, 1);
    slot_in(&mut d, lib, note, &o.hash(), 1, 1, "offered side", 0)?;
    d.out(value, hash_spk(lib, &next.hash()), Some((0, id)), "bilateral position", None);
    keep_out(&mut d, script, 1, lid)?;
    d.fund(p.funds, &p.change_to);
    d.last(paid, &o.key, "the leaver: the price, the margin added since the offer and the note's coins less the gift", &p.change_to);
    d.finish()
}

/// The notes of offers of the key `key` among `notes`, each with the position of `positions` it is of (`None`: of no
/// position there): what a leaver's tool cancels at their expiry or where of no position (3.2, 8), and what `book` lists.
pub fn offers_of(notes: &[OLive<BilateralOffer>], positions: &[OLive<Bilateral>], key: &[u8; 32]) -> Vec<(usize, Option<usize>)> {
    notes.iter().enumerate().filter(|(_, o)| o.s.key == *key).map(|(i, o)| (i, positions.iter().position(|x| o.s.of_position(&x.s) && x.id == o.id))).collect()
}

// ================================================================ the holding fee (docs/DESIGN-SWITCHES.md, B.9's first piece)
//
// The answers of a row and of a price of a leg with a holding fee (`KpfBiAnswerRowHoldingFee`,
// `KpfBiAnswerPriceHoldingFee`, the latter by `bilateral_answer_price`, which takes the twin where the leg carries a
// fee). Its match is `bilateral_match` (one book a market: the resting order's fee, docs/DESIGN-ONE-BOOK.md).
// Everything else of such a position is its family's builders, as they are.

/// `KpfBiAnswerRowHoldingFee.answer` of the point `at`, the row of a leg with a holding fee, of a disputed statement on `on`
/// (the position as the statement binds it): the row's chain opened by `prev` and the leg's 129 bytes. The verdict is the
/// model's (`fee_row_judged_cut`, at the statement's time); with `force` the one given, for whoever tests that the script
/// refuses it. A point beyond the trace and a row of a leg with no fee are `bilateral_answer_row`'s (`KpfStmtAnswerRow`).
#[allow(clippy::too_many_arguments)]
pub fn bilateral_answer_row_fee(lib: &[u8; 32], obj: &OLive<Pointed>, on: &Bilateral, tk: &PosWithdraw, at: i64, prev: &[u8; 32], script: &LibScript, rkey: [u8; 32], p: Payer, force: Option<bool>) -> Result<(OBuilt, bool)> {
    point_of_bilateral(obj, on, tk)?;
    let q = &obj.s;
    let c = &q.st;
    if at < 1 || at % 2 != 1 {
        return invalid("a row is the point 2i - 1");
    }
    let i = ((at + 1) / 2) as usize;
    // (Review IR26-4: the leg is the one after the chain `prev` shown, the row opened by its own chain whatever its place;
    // the leg of its place where `prev` is no chain of the position's.)
    let k = (0..on.legs.len()).find(|k| on.chain_before(*k) == *prev).unwrap_or(i.wrapping_sub(1));
    if k >= on.legs.len() || i > tk.rows.len() {
        return invalid("the point is beyond the legs or the trace: KpfStmtAnswerRow answers it, with no leg");
    }
    let (l, f) = (on.legs[k], on.fee_of(k).ok_or_else(|| Error::Invalid("the leg carries no holding fee: KpfStmtAnswerRow answers its row".into()))?);
    let before = if i == 1 { crate::thin::Row::ZERO } else { tk.rows[i - 2] };
    let leave = (tk.skip == i as i64).then(|| tk.leave.unwrap_or((crate::reserve::Head::EMPTY, 0)));
    let right = match (force, crate::bilateral::fee_row_judged_cut(prev, &l, &f, &before, &tk.rows[i - 1], leave, tk.cut_at(i - 1), c.t0)) {
        (Some(v), _) => v,
        (None, Some(v)) => v,
        (None, None) => return invalid("the chain and the leg given do not open the row's chain: the row is answered by neither verdict"),
    };
    if force.is_none() && at != q.point && right {
        return invalid("a point other than the one disputed is answered only where it is wrong");
    }
    let mut d = ODraft::new(p.rate, FeeMode::Relay);
    let id = slot_in(&mut d, lib, obj, &q.hash(), 1, 0, "disputed bilateral statement", 0)?;
    let mut args = vec![bv(vec![0; 24]), bv(sm8(0).to_vec()), iv(pinned::kit().object_len() as i64), bv(c.position.to_vec()), iv(c.kind)];
    args.extend(point_args(q, tk.said(), at, rkey, right));
    args.extend([bv(prev.to_vec()), bv(fee_leg_bytes(&l, Some(&f)))]);
    let (_, lid) = copy_in(&mut d, lib, script, "KpfBiAnswerRowHoldingFee", "answer", args)?;
    point_ends(&mut d, lib, obj, script, id, lid, right, rkey, None, p)?;
    Ok((d.finish()?, right))
}

/// `KpfBiMergeHoldingFee.merge`: the positions `x1` (input 0) and `x2` (input 1), one of them under the count's flag of a
/// holding fee, made one (the model's `Bilateral::merge_fee`), both sides signing; the script at input 2, the payer's
/// coins after it. As `bilateral_merge`, the first shown by its last leg (111 or 129 bytes) and the chain before it, the
/// second by all its legs and the mask of its legs of 129 bytes. Returns the transaction and the position.
pub fn bilateral_merge_fee(lib: &[u8; 32], x1: &OLive<Bilateral>, x2: &OLive<Bilateral>, script: &LibScript, p: Payer) -> Result<(OBuilt, Bilateral)> {
    let (f, f_landed) = landed_from(merge_time(&x1.s, &x2.s), &[(0, x1.daa), (1, x2.daa)], p.funds, 3)?;
    let out = Bilateral::merge_fee(&Shown { x: &x1.s, held: x1.value as i64, landed: x1.daa as i64 }, &Shown { x: &x2.s, held: x2.value as i64, landed: x2.daa as i64 }, f_landed)?;
    let b = bilateral_merge_fee_as(lib, x1, x2, script, &out, x1.value + x2.value, f, p)?;
    Ok((b, out))
}

/// The same with the position written and its value as given (a test's forgeries): nothing is checked here.
#[allow(clippy::too_many_arguments)]
pub fn bilateral_merge_fee_as(lib: &[u8; 32], x1: &OLive<Bilateral>, x2: &OLive<Bilateral>, script: &LibScript, out: &Bilateral, value: u64, f: i64, p: Payer) -> Result<OBuilt> {
    let (a, b) = (&x1.s, &x2.s);
    let n = a.legs.len();
    if n == 0 {
        return invalid("the first position has no leg");
    }
    let mut d = ODraft::new(p.rate, FeeMode::Relay);
    let id = slot_in(&mut d, lib, x1, &a.hash(), 2, 0, "first bilateral position", 0)?;
    slot_in(&mut d, lib, x2, &b.hash(), 2, 1, "second bilateral position", 0)?;
    let who: Vec<u8> = [0i64, 1, 1].iter().flat_map(|w| sm8(*w)).collect();
    let legs2: Vec<u8> = (0..b.legs.len()).flat_map(|i| b.leg_bytes_at(i)).collect();
    let mut args = vec![bv(who), bv(sm8(0).to_vec()), iv(pinned::kit().object_len() as i64), bv(a.terms()), bv(a.leg_bytes_at(n - 1)), bv(a.chain_before(n - 1).to_vec()), bv(a.moving()), bv(legs2), iv(b.fee_mask()), bv(b.moving()), iv(f)];
    args.extend(sig_args(a, By::Both));
    let (at, lid) = copy_in(&mut d, lib, script, "KpfBiMergeHoldingFee", "merge", args)?;
    debug_assert_eq!(at, 2);
    d.out(value, hash_spk(lib, &out.hash()), Some((0, id)), "bilateral position", None);
    d.fund(p.funds, &p.change_to);
    keep_out(&mut d, script, 2, lid)?;
    d.finish()
}

/// `KpfBiNetHoldingFee.net`: the legs `ia < ib` of a position under the count's flag of a holding fee (input 0) netted or
/// combined with their fees (the model's `Bilateral::net_fee`, which refuses what the script refuses), the script at
/// input 1, the payer's coins after it, as `bilateral_net`; `t` the time the cancelled units are paid to (0 where they
/// owe each other nothing on balance, `Bilateral::net_fee_time`), or below zero for the tool's: the landing of the
/// latest coin shown, where they owe a fee, else 0. The legs are shown with the mask of those of 129 bytes. Returns the
/// transaction and what the net leaves.
#[allow(clippy::too_many_arguments)]
pub fn bilateral_net_fee(lib: &[u8; 32], x: &OLive<Bilateral>, script: &LibScript, ia: usize, ib: usize, ep: i64, t: i64, by: impl Into<By>, p: Payer) -> Result<(OBuilt, BilateralNet)> {
    let by = by.into();
    // (The input shown lands at or after the position's times and both fee legs' clocks, and after `t`.)
    let clocks = [x.s.fee_of(ia), x.s.fee_of(ib)].iter().flatten().map(|f| f.from).max().unwrap_or(0);
    let need = net_coin_time(x, by).max(clocks).max(t);
    let (f, f_landed) = match p.funds.iter().enumerate().filter(|(_, c)| c.daa as i64 >= need).max_by_key(|(_, c)| c.daa) {
        Some((i, c)) if t < 0 => ((2 + i) as i64, c.daa as i64),
        _ => landed_from(need, &[(0, x.daa)], p.funds, 2)?,
    };
    let t = if t < 0 { x.s.net_fee_time(ia, ib, f_landed) } else { t };
    let (net, fees) = x.s.net_fee_full(x.value as i64, ia, ib, ep, t, x.daa as i64, f_landed, by)?;
    let fp = fees.merged.map(|m| m.fee).unwrap_or(0);
    let b = bilateral_net_fee_as(lib, x, script, ia, ib, ep, fp, t, &net, f, by, p)?;
    Ok((b, net))
}

/// The same with what the net writes and the merged leg's fee as given (a test's forgeries).
#[allow(clippy::too_many_arguments)]
pub fn bilateral_net_fee_as(lib: &[u8; 32], x: &OLive<Bilateral>, script: &LibScript, ia: usize, ib: usize, ep: i64, fp: i64, t: i64, net: &BilateralNet, f: i64, by: impl Into<By>, p: Payer) -> Result<OBuilt> {
    let a = &x.s;
    let mut d = ODraft::new(p.rate, FeeMode::Relay);
    let id = slot_in(&mut d, lib, x, &a.hash(), 1, 0, "bilateral position", 0)?;
    let legs: Vec<u8> = (0..a.legs.len()).flat_map(|i| a.leg_bytes_at(i)).collect();
    let mut args = head(0);
    args.extend([bv(a.terms()), bv(legs), iv(a.fee_mask()), bv(a.moving()), iv(ia as i64), iv(ib as i64), iv(ep), iv(fp), iv(t), iv(f)]);
    args.extend(sig_args(a, by.into()));
    let (_, lid) = copy_in(&mut d, lib, script, "KpfBiNetHoldingFee", "net", args)?;
    match net {
        BilateralNet::Goes(next) => {
            d.out(x.value, hash_spk(lib, &next.hash()), Some((0, id)), "bilateral position", None);
            keep_out(&mut d, script, 1, lid)?;
            d.fund(p.funds, &p.change_to);
        }
        BilateralNet::Ends { pay_a, pay_b } => {
            d.fund(p.funds, &p.change_to);
            keep_out(&mut d, script, 1, lid)?;
            if *pay_b > 0 {
                d.last(*pay_b, &a.b_key, "side b", &p.change_to);
                if *pay_a > 0 {
                    d.payout(*pay_a, &a.a_key, "side a");
                } else {
                    d.plain(100_000_000, &p.change_to, "filler");
                }
            } else {
                d.last(*pay_a, &a.a_key, "side a", &p.change_to);
            }
        }
    }
    d.finish()
}
