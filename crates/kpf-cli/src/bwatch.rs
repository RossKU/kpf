//! The watch's loop over bilateral positions, and its delegate (docs/DESIGN-STEP3-OFFERED.md 3, as review T33 left it;
//! its section "As built, part B").
//!
//! `executor run --dir DIR (--keys KEY,... | --watch-for KEY,...) --jobs ...`: a loop that never exits. Each round (a
//! fast listing and the work it starts, every `--loop` seconds) does, in this order: disputes of the other side's wrong
//! statements, the largest bond first, each its own transaction on the change of the one before (review IR3-2), and the
//! answer of each chained on it (duties 1 and 3); a
//! shield answered and the lie it shields disputed (2); the disputes of its keys' own statements answered (4); every
//! statement on its positions that stood applied, a late one voided, a point nobody answered lapsed, a late dispute
//! dismissed (5); a liquidation (6, `--keys` alone; a position of several markets at a price a market, review IR22-1); its
//! own notes cancelled at their expiry or where of no position, or placed again (`--reoffer`; 8, `--keys` alone); the
//! exit's tickets (8b; the participant's own executed by a key of no side, review IR22-3); and, the last duty and
//! housekeeping, one merge or net (7: on by default in the participant's own loop, on positions no waiting send of the
//! loop's own holds); and the alarms (9, 10). The jobs that run as commands fund each from one coin of the round's record,
//! and what they send is recorded with the loop's own sends, so that no two sends collide (`ocmds::Ledger`, review IR22-2).
//! What fails in a round is said as an alarm and the next round comes: the only defence never stops itself (review
//! T33's Q1). Before the duties, its own statements and disputes sent and not waited for are looked at, and killed past
//! their time (review T36-3, T36-7).
//!
//! With `--listen` (`listen.rs`; the paper's section "Listening on one connection") a round runs where an event asks
//! one: an output it watches changed, the DAA score reached a time the folder waits for (`plan_of`), or the slow round
//! of every `--resync-daa` DAA; nothing is sent between rounds, and a round reads again only what its event touched (the
//! chain, the funder's coins, the registry's folder of `--sync-dir`).
//!
//! The folder `DIR` is what the loop knows: the files the participant's tool writes as it acts (`--begin-from` copies
//! another folder's in at the first round), and, with a node, what the loop reads of the chain each round, through the
//! node's covenant index (`follow.rs`; decisions 128 to 136): the outputs of the objects it watches and where the
//! library's copies stand (what a reorganization took out undone first: a transaction the folder read whose input stands
//! again; the place moves to where the copies stand where none is gone: review T36-1), and an object that is gone is
//! followed to the transaction that spent it, at the node's waiting transactions or by the copies of the library's
//! scripts walked back from where they stand, each transaction asked by its landing, the newest first; what that
//! transaction made is rebuilt from the arguments it showed and held to its output's script (`hash_spk`), and
//! its file written. What cannot be rebuilt is listed by its outpoint and alarms every round, and is never disputed blind
//! (Q4). The watch does not wait for a landing to settle: a lie is disputed as soon as it is read.
//!
//! Judging a price (3.3): the loop's own reading of the feed the market names, one log a market (`--feed-log
//! MARKET=FILE`), at the statement's own grid time or the two either side (T29-10), held to the leg's limit; a price
//! is disputed only where it is beyond the position's tolerance and `--margin-bps` (16 unless said; below it refused
//! unless `--force`) from every one of them against the stater, or beyond the most spread a citation carries and
//! `--margin-bps` in its favour (E5). Ends and rows are judged exactly. A dispute of the loop's answered right is marked
//! by the statement that stands again and stops nothing (decision 246 of docs/DESIGN-STAKE-CAP.md, live run 57: the
//! position's id stopped every new position of the same keys and terms, and a lie on it stood undisputed): it alarms
//! until that statement leaves the folder, a verdict of its lie, or a day, and the loop disputes every later statement
//! it judges wrong; a statement that stands again is disputed at each of its prices once (decision 364), and no
//! other way. A wrong statement disputed by anyone at any point is answered WRONG where
//! it is wrong (decision 357), and an answer RIGHT is sent 1,200 DAA after its dispute (352). A price point's bond above
//! `--bond-max` (by default the largest a statement on what the loop watches can carry) is not posted and alarms every
//! round.
//!
//! The delegate (`--watch-for`, 3.4 b): the participant's public keys and its folder, and no key of its: duties 1 to
//! 5, the exit's tickets, and the alarms; merges and same-way nets by nobody's signature where `--jobs` names them (not by
//! default: each ends the tickets of the positions it takes, which only the participant's key places again). It never
//! liquidates, offers or sets off.

use std::cell::RefCell;
use std::collections::{BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};

use kaspa_consensus_core::tx::{Transaction, TransactionId, TransactionOutpoint};
use kpf_protocol::bilateral::{stater_of, Bilateral, BilateralObj, BilateralOffer, Outs, Pointed, PosWithdraw, Statement, KIND_POSITION_LIQUIDATE, KIND_POSITION_WITHDRAW};
use kpf_protocol::bilateral_build as tb;
use kpf_protocol::committee::blake2b;
use kpf_protocol::cross::{SIDE_A, SIDE_B};
use kpf_protocol::either::EitherObj;
use kpf_protocol::error::to_hex;
use kpf_protocol::network::{p2pk_address, p2sh_address, Network};
use kpf_protocol::oracle_build::{OBuilt, OLive, OSigned};
use kpf_protocol::post::Ask;
use kpf_protocol::thin::LATE_AGAIN;
use kpf_protocol::thin_build::{hash_spk, LibScript, Payer};
use kpf_protocol::thin_read::pushes;
use kpf_protocol::tx::{KeySet, KeyUtxo};
use serde_json::{json, Value};

use crate::args::{fmt_kas, Args};
use crate::bilateral_cmds::{kind_word, live, load, opening_bilateral, sent, side_word, write_bilateral, Loaded, Made2};
use crate::cmds::{e, int_or, R};
use crate::fees::{sign_bound, Bound};
use crate::files::{funding_utxos, parse_utxos, read_json, write_json};
use crate::follow::{self, Store};
use crate::node::ChainTx;
use crate::tcmds::N;

// (A reserve on either side: its reading and the loop's duties on it. docs/DESIGN-RESERVE-EITHER-SIDE.md, section 9.)
#[path = "bwatch_either.rs"]
mod either;
pub(crate) use either::{from_args as either_from_args, match_in as either_match_in, shown_of as either_shown};

// (Token collateral, step T1: its objects and the loop's duties on them. docs/DESIGN-TOKEN-LIVE.md, "As built, the loop's
// token duties".)
#[path = "bwatch_token.rs"]
mod token;

// (Options, step O1: an option position of the 183 form and the loop's duties on it. docs/DESIGN-OPTIONS.md 8.1, "As
// built, O1".)
#[path = "bwatch_option.rs"]
mod opt;
// (The committee's silence: docs/DESIGN-SILENCE.md 5.1, "As built".)
#[path = "bwatch_noprice.rs"]
mod noprice;

#[path = "bwatch_hold.rs"]
mod hold;
// (The loops answer charges: docs/DESIGN-STAKE-CAP.md, decision 349.)
#[path = "bwatch_answer.rs"]
mod answer;
pub(crate) use answer::Defender;
// (What a bilateral registry's folder reads of options with the same code: docs/DESIGN-OPTIONS.md, decisions 49 to 55.)
pub(crate) use token::{beside_by as token_beside, deposited_of as token_deposited, made_by as token_made, parts_of as token_parts};
pub(crate) use opt::{behind_made as option_behind_made, beside_of as option_beside, candidates as option_candidates, match_made as option_match_made, note_again, note_read as option_note_read, notes_found_in, NoteHome};

/// Ten DAA a second (testnet-10).
const DAA_PER_SECOND: i64 = 10;
/// The least margin beyond the tolerance a price is disputed at (3.3): the most two readers of one feed differed over
/// the logs, 15.54 basis points (m).
pub const MARGIN_BPS_LEAST: i64 = 16;
/// What the citation path is taken to need where no answer of a price was measured (4.2: about 40 s, once).
const C_ASSUMED: f64 = 40.0;
/// The state the loop keeps in its folder.
const STATE: &str = "watch-state.json";
/// Where its reading of the chain stands (`follow::Store`: where the library's copies stood, and what it did of each
/// transaction it read).
const CURSOR: &str = "watch-place.json";
/// The scripts whose copies a transaction on a watched object spends: walked back where a watched object went. The
/// nineteen of a position of 183 bytes, and (review IR3-1) every script of the 249 form that spends an object the loop
/// watches: its statements, answers, additions, merges, nets, hand-overs, takings and closes by both, the takes, matches
/// and cancels of its orders, the payers and the pay of its reserves, a reserve's withdrawal and its owner's addition
/// (`KpfBackedDeposit`), forty-four (one book a market: one match of a side behind, one take, one cancel,
/// docs/DESIGN-ONE-BOOK.md); and the five of token collateral (a token position's statement, its answers, its vault note
/// paid, and the deposit that makes one: step T1). The anchors' scripts (a reserve opened, an order placed) spend nothing
/// watched. And the hold's (`KpfStmtHold`: a freeze, a void, a thaw of a statement on either form; decision 236 of
/// docs/DESIGN-STAKE-CAP.md). And the committee's silence (docs/DESIGN-SILENCE.md; review A24D-1, decision 440: a side's
/// loop did not see a statement of no price on its own position): the three scripts that state one, on a position of any
/// family, and its answer. Fifty-four, kept of one listing of the outputs under the library's id (`snapshot`);
/// `WALKED_249_TOKEN` more where the folder holds an object of the 249 form.
/// (Names of sources: of one compiled into several scripts, the walk follows a copy of every part, docs/DESIGN-SPLIT.md.)
const WALKED: [&str; 54] = [
    "KpfBiState", "KpfStmtDisputePoint", "KpfStmtApply", "KpfStmtVoid", "KpfBiAnswerWithdraw", "KpfBiAnswerClose", "KpfBiAnswerPrice", "KpfStmtAnswerRow", "KpfBiDeposit", "KpfBiMerge", "KpfBiNet", "KpfBiHandOver", "KpfOfferTakeBilateral", "KpfBiCloseBoth", "KpfOfferPlaceBilateral", "KpfBiAnswerRowHoldingFee", "KpfBiAnswerPriceHoldingFee", "KpfBiMergeHoldingFee", "KpfBiNetHoldingFee",
    "KpfBiStateBehind", "KpfBiStateLegsBehind", "KpfBiAnswerCloseBehind", "KpfBiAnswerCloseLegsBehind", "KpfBiAnswerPriceBehind", "KpfBiAnswerPriceLegsBehind", "KpfBiAnswerPriceHoldingFeeBehind", "KpfBiDepositBehind", "KpfBiCloseBothBehind", "KpfBiMergeBehind", "KpfBiMergeHoldingFeeBehind", "KpfBiNetBehind", "KpfBiNetHoldingFeeBehind", "KpfBiHandOverBehind", "KpfOfferTakeBehind",
    "KpfResTakeLeg", "KpfOrderMatchBehind", "KpfOrderEndBehind", "KpfOrderCancel", "KpfResApplyLeftBilateral", "KpfResApplyLeftManyBilateral", "KpfResApplyLeftFeeBilateral", "KpfResWithdrawBilateral", "KpfResCallPayBilateral", "KpfBackedDeposit",
    "KpfBiStateToken", "KpfBiAnswerCloseToken", "KpfBiAnswerPriceToken", "KpfBiPayVaultNote", "KpfBiDepositToken",
    "KpfStmtHold",
    "KpfBiStateNoPrice", "KpfBiStateNoPriceBehind", "KpfBiStateNoPriceOptionBehind", "KpfBiAnswerNoPrice",
];
/// The three of token collateral on the 249 form (step T2: its statement, its end's answer, its deposit), listed with
/// `WALKED` only where the folder holds a watched object of the 249 form or a token object of it: the list is then
/// fifty-seven (docs/DESIGN-TOKEN-LIVE.md, "As built, T2"). A copy of them a walked transaction spent is followed whatever
/// the list.
const WALKED_249_TOKEN: [&str; 3] = ["KpfBiStateTokenBehind", "KpfBiAnswerCloseTokenBehind", "KpfBiDepositTokenBehind"];
/// The two of what leaves a token position of both margins going on (step T3.1, and a step: its statement and its end's
/// answer), listed
/// with `WALKED` only where the folder holds a token object of that form: the list is then fifty-seven or more
/// (docs/DESIGN-TOKEN-LIVE.md, "As built, T3"). A copy of them a walked transaction spent is followed whatever the list.
const WALKED_TOKEN_WITHDRAW: [&str; 2] = ["KpfBiStateTokenWithdraw", "KpfBiAnswerWithdrawToken"];
/// The five of an option position of both margins (step O1: its statement and its four answers; the companion is spent in
/// an end's answer beside one of them), listed with `WALKED` only where the folder holds an option object: the list is
/// then sixty-five or more (docs/DESIGN-OPTIONS.md, "As built, O1"). A copy of them a walked transaction spent is
/// followed whatever the list.
const WALKED_OPTION: [&str; 10] = ["KpfBiStateOption", "KpfBiStateOptionBehind", "KpfBiAnswerCloseOptionBehind", "KpfBiAnswerWithdrawOptionBehind", "KpfBiAnswerRowOption", "KpfBiAnswerPriceOption", "KpfBiAnswerCloseOption", "KpfBiAnswerWithdrawOption", "KpfBiAnswerCloseOptionLegs", "KpfBiAnswerWithdrawOptionLegs"];
/// The walked scripts whose spend opens a window that closes (review IR3-5: the window's deadline first): a statement,
/// which is disputed by its last time, and a dispute, which is answered within its period. Their copies are walked before
/// every other's, the newest first, so that an attacker's traffic on another copy is not read before a lie.
const WALKED_FIRST: [&str; 12] = ["KpfBiState", "KpfBiStateBehind", "KpfBiStateLegsBehind", "KpfBiStateToken", "KpfBiStateTokenBehind", "KpfBiStateTokenWithdraw", "KpfBiStateOption", "KpfBiStateOptionBehind", "KpfBiStateNoPrice", "KpfBiStateNoPriceBehind", "KpfBiStateNoPriceOptionBehind", "KpfStmtDisputePoint"];
/// The most outpoints one round's walk reads while a watched object's spender is unread (review IR3-5): past it the walk
/// is owed to a round soon (five DAA later, the pause doubling to forty while it is owed), the round's other duties done
/// meanwhile, and it goes on from where it stopped. Thirty-two outpoints are at most sixty-four answers of the node.
pub(crate) const WALK_UNREAD_MAX: usize = 32;

/// The jobs of the loop, and which a delegate may not have.
const JOBS: [&str; 19] = ["keep", "watch", "liquidate", "merge", "net", "offers", "take", "exits", "settle", "close-both", "days", "sort", "no-price", "freeze", "void", "thaw", "charge", "decide", "deposit-token"];

/// Whether `executor run --dir` is the loop (and not the one pass of `--jobs merge,net` of step 2).
pub fn is_loop(a: &Args) -> bool {
    a.has("watch-for") || a.has("rounds") || a.has("loop") || a.has("listen") || a.has("bond-max") || a.get("jobs").is_some_and(|j| j.split(',').any(|x| !["merge", "net"].contains(&x.trim())))
}

/// A dispute of the loop's answered RIGHT (decision 246 of docs/DESIGN-STAKE-CAP.md, live run 57): marked by the
/// statement that stands again, never by the position, and it stops nothing; said each round until that statement leaves
/// the folder (applied, or voided beside a record), a verdict of its lie, or a day.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Answered {
    /// The hash of the statement that stands again.
    again: String,
    /// The form whose loop reads it: "" (either live form of futures), "option" or "token".
    form: String,
    /// The position's id (`position_id`), for the words alone.
    position: String,
    point: i64,
    /// The statement's time, and the market of the point's leg (a price's; none of an end or a row).
    t0: i64,
    market: Option<String>,
    /// Said until this DAA at the most: a day after the answer was read.
    until: i64,
    /// Decision 264: whether its alarm was given (once a statement that stands again), and the rounds since it or its
    /// last plain line.
    alarmed: bool,
    quiet: u32,
}

/// Decision 264 of docs/DESIGN-STAKE-CAP.md (live run 60, finding 10: 96 alarms from three answers to the voids of
/// their statements): an answer right is alarmed once, then said in a short plain line every this many rounds.
const ANSWERED_EVERY: u32 = 20;

impl Answered {
    fn of_json(x: &Value) -> Option<Answered> {
        Some(Answered {
            again: x.get("again")?.as_str()?.to_string(),
            form: x.get("form").and_then(Value::as_str).unwrap_or("").to_string(),
            position: x.get("position")?.as_str()?.to_string(),
            point: x.get("point")?.as_i64()?,
            t0: x.get("t0")?.as_i64()?,
            market: x.get("market").and_then(Value::as_str).map(String::from),
            until: x.get("until")?.as_i64()?,
            alarmed: x.get("alarmed").and_then(Value::as_bool).unwrap_or(false),
            quiet: x.get("quiet").and_then(Value::as_u64).unwrap_or(0) as u32,
        })
    }

    fn to_json(&self) -> Value {
        json!({ "again": self.again, "form": self.form, "position": self.position, "point": self.point, "t0": self.t0, "market": self.market, "until": self.until, "alarmed": self.alarmed, "quiet": self.quiet })
    }

    /// Its short plain line, after the alarm (decision 264).
    fn short(&self) -> String {
        format!("your dispute of point {} was answered right: the statement {} on the {}position {} stands again (alarmed once; nothing is stopped, decision 246; said every {ANSWERED_EVERY} rounds until it leaves the folder, a verdict of its lie, or DAA {})", self.point, &self.again[..self.again.len().min(16)], if self.form.is_empty() { String::new() } else { format!("{} ", self.form) }, self.position, self.until)
    }

    /// The round's alarm of it.
    fn said(&self) -> String {
        format!("your dispute of point {} was answered right: the statement {} on the {}position {} stands again. Nothing is stopped (decision 246 of docs/DESIGN-STAKE-CAP.md): the loop disputes every later statement it judges wrong, on this position and every other. Where it judges this one a lie, the job freeze holds it, its liars are charged and a record voids it; where the loop's feed parts from an honest committee, each later dispute answered right costs its bond: mend the feed, or raise --margin-bps past the gap. Said until the statement leaves the folder, a verdict of its lie, or DAA {}", self.point, &self.again[..self.again.len().min(16)], if self.form.is_empty() { String::new() } else { format!("{} ", self.form) }, self.position, self.until)
    }
}

/// What the loop keeps between rounds and runs (`DIR/watch-state.json`).
#[derive(Default)]
struct State {
    /// The loop's disputes answered RIGHT (decision 246): marked by the statement that stands again; nothing stopped.
    answered: Vec<Answered>,
    /// Positions a state written before decision 246 stopped (a key `stopped`): counted, said once, and dropped.
    stopped_before: usize,
    /// The disputes the loop sent: the hash of the statement as it would stand again if the point were answered right,
    /// the position's id, the point.
    disputed: Vec<(String, String, i64)>,
    /// Seconds from a statement's landing to the moment the loop saw it, and from a send to its landing.
    seen: Vec<f64>,
    landed: Vec<f64>,
    /// Seconds from a dispute's landing to its citation's (a price answered).
    cited: Vec<f64>,
    /// What the loop sent and has not seen land: the hash of the object it made, the node's DAA when it was sent.
    pending: Vec<(String, i64)>,
    /// Statements seen, by hash.
    known: HashSet<String>,
    /// The loop's own statements sent and not waited for (its liquidations; review T36-3): looked at in later rounds,
    /// killed past their time (`ocmds::Unwaited`, as JSON).
    unwaited: Vec<Value>,
    /// What the loop judged WRONG, by the statement's hash, and why (review T36-6 b): held across rounds, so that a
    /// round that cannot judge it again never applies it.
    wrong: Vec<(String, String)>,
    /// The market a `--feed-log` that names none served, while the folder held that market alone (review T36-6 a).
    served: Option<String>,
    /// The late statements the loop sent a void of: the statement's hash, the DAA of the first, the rounds since
    /// (review T36-2).
    voided: Vec<(String, i64, u32)>,
    /// The loop's disputes seen landed: the hash of the statement as it would stand again, and the DAA it landed at
    /// (review IR3-3: one that landed after the last time to dispute is dismissed, never answered).
    landings: Vec<(String, i64)>,
    /// A number of the loop's own, drawn once and kept, from which the delay of each apply of another's statement is
    /// drawn (review IR3-7): nobody else knows when the loop applies.
    salt: String,
    /// The exposure rule's takes the loop placed a crossing order for (docs/RESEARCH-RESERVE-EXPOSURE.md): the hash of
    /// the reserve's order aimed at, the hash of the loop's own order, the DAA it was sent, the DAA the match was sent
    /// (0: not yet), what it asks of the take budget.
    taking: Vec<(String, String, i64, i64, i64)>,
    /// The positions the loop's takes made (review IR9-6): the position's hash, what it asks of the take budget, the
    /// DAA it was taken, the DAA its close was sent (0: not yet).
    took: Vec<(String, i64, i64, i64)>,
    /// What the loop's duties of the days of options sent (docs/DESIGN-OPTIONS.md 8.1, 2 to 4; job `days`): a series'
    /// order cancelled or refunded, a roll of a day's epoch, a day note written, by what it is of, and the DAA it was
    /// sent; not sent again while it may still land (`bwatch_option::DONE_WAIT`), never again offline.
    done: Vec<(String, i64)>,
    /// The outs the job sort sent and has not seen land (review IR21-3): looked at in later rounds, their coin spent
    /// where they have not landed by their reading's time and max delay (`sort_cmds::OutSent`, as JSON).
    outs: Vec<Value>,
    /// The DAA until which the loop looks at the coins of its own key of no side each round and moves them to the funder
    /// (review IR22-3): set by each execution that key states, to cover its apply.
    executor_until: i64,
    /// The positions the loop's last merge or net took, and the DAA it was sent at: the job sends no other while one of
    /// them stands in the folder within `MERGE_WAIT` DAA (one merge or net a time, as the library's one copy of each
    /// script allows: docs/DESIGN-SORT-LIVE.md 12.7). Kept in the state, so that a loop started again does not send a
    /// second (review IR22-2: the merge no longer waits for a quiet round).
    merged: Option<(Vec<TransactionOutpoint>, i64)>,
    /// The option taker's takes (step O3c, `bwatch_option_take.rs`): the hash of the writer's order aimed at, the hash of
    /// the loop's own holder's order facing it, the DAA it was sent, the DAA the match was sent (0: not yet), what it asks
    /// of the take budget.
    otaking: Vec<(String, String, i64, i64, i64)>,
    /// The option positions the option taker's matches made: the position's hash, what it asks of the take budget, the
    /// series' day (counted in the budget until then: an option is not closed before its day).
    otook: Vec<(String, i64, i64)>,
    /// The committee's silence (docs/DESIGN-SILENCE.md, decision 183): the exits of the participant's own keys that wait
    /// on a silent committee, each a close or a liquidation of its key whose price was disputed and not answered: the
    /// position's id, the leg's place (1 on), the side, and the statement's time.
    np_waits: Vec<(String, i64, i64, i64)>,
    /// Decision 184 (review S1): the markets the loop states no statement of no price on by itself until a DAA, after its
    /// own there was answered by a price of its time whose note landed more than `P_PRICE` after it (an aimed silence).
    np_rest: Vec<(String, i64)>,
}

impl State {
    fn read(dir: &Path) -> State {
        let Ok(v) = read_json(&dir.join(STATE).display().to_string()) else { return State::default() };
        let strs = |k: &str| v.get(k).and_then(Value::as_array).cloned().unwrap_or_default();
        let nums = |k: &str| strs(k).iter().filter_map(Value::as_f64).collect::<Vec<f64>>();
        State {
            answered: strs("answeredRight").iter().filter_map(Answered::of_json).collect(),
            stopped_before: strs("stopped").len(),
            disputed: strs("disputed").iter().filter_map(|x| Some((x.get("again")?.as_str()?.to_string(), x.get("position")?.as_str()?.to_string(), x.get("point")?.as_i64()?))).collect(),
            seen: nums("seen"),
            landed: nums("landed"),
            cited: nums("cited"),
            pending: strs("pending").iter().filter_map(|x| Some((x.get("made")?.as_str()?.to_string(), x.get("sent")?.as_i64()?))).collect(),
            known: strs("known").iter().filter_map(|x| x.as_str().map(String::from)).collect(),
            unwaited: strs("unwaited"),
            wrong: strs("wrong").iter().filter_map(|x| Some((x.get("statement")?.as_str()?.to_string(), x.get("why")?.as_str()?.to_string()))).collect(),
            served: v.get("served").and_then(Value::as_str).map(String::from),
            voided: strs("voided").iter().filter_map(|x| Some((x.get("statement")?.as_str()?.to_string(), x.get("first")?.as_i64()?, x.get("rounds")?.as_u64()? as u32))).collect(),
            landings: strs("landings").iter().filter_map(|x| Some((x.get("again")?.as_str()?.to_string(), x.get("landed")?.as_i64()?))).collect(),
            salt: v.get("salt").and_then(Value::as_str).map(String::from).unwrap_or_default(),
            taking: strs("taking").iter().filter_map(|x| Some((x.get("aim")?.as_str()?.to_string(), x.get("mine")?.as_str()?.to_string(), x.get("sent")?.as_i64()?, x.get("matched").and_then(Value::as_i64).unwrap_or(0), x.get("cost").and_then(Value::as_i64).unwrap_or(0)))).collect(),
            took: strs("took").iter().filter_map(|x| Some((x.get("position")?.as_str()?.to_string(), x.get("cost").and_then(Value::as_i64).unwrap_or(0), x.get("taken")?.as_i64()?, x.get("closed").and_then(Value::as_i64).unwrap_or(0)))).collect(),
            done: strs("done").iter().filter_map(|x| Some((x.get("what")?.as_str()?.to_string(), x.get("sent")?.as_i64()?))).collect(),
            outs: strs("outs"),
            executor_until: v.get("executorUntil").and_then(Value::as_i64).unwrap_or(0),
            merged: v.get("merged").and_then(|m| Some((m.get("took")?.as_array()?.iter().filter_map(|o| crate::files::outpoint_from(o).ok()).collect(), m.get("at")?.as_i64()?))),
            otaking: strs("optionTaking").iter().filter_map(|x| Some((x.get("aim")?.as_str()?.to_string(), x.get("mine")?.as_str()?.to_string(), x.get("sent")?.as_i64()?, x.get("matched").and_then(Value::as_i64).unwrap_or(0), x.get("cost").and_then(Value::as_i64).unwrap_or(0)))).collect(),
            otook: strs("optionTook").iter().filter_map(|x| Some((x.get("position")?.as_str()?.to_string(), x.get("cost").and_then(Value::as_i64).unwrap_or(0), x.get("day")?.as_i64()?))).collect(),
            np_waits: strs("noPriceWaits").iter().filter_map(|x| Some((x.get("position")?.as_str()?.to_string(), x.get("leg")?.as_i64()?, x.get("side")?.as_i64()?, x.get("t0")?.as_i64()?))).collect(),
            np_rest: strs("noPriceRest").iter().filter_map(|x| Some((x.get("market")?.as_str()?.to_string(), x.get("until")?.as_i64()?))).collect(),
        }
    }

    /// The loop's own number (`salt`), drawn where none is kept yet.
    fn salt(&mut self) -> [u8; 32] {
        if self.salt.len() != 64 {
            let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
            let here = format!("{:p}", &t);
            self.salt = to_hex(&blake2b(&[&t.to_le_bytes()[..], &std::process::id().to_le_bytes()[..], here.as_bytes()].concat()));
        }
        kpf_protocol::error::hex32(&self.salt).unwrap_or([0; 32])
    }

    fn write(&self, dir: &Path) -> R<()> {
        let last = |v: &[f64]| v.iter().rev().take(50).rev().copied().collect::<Vec<f64>>();
        let mut known: Vec<&String> = self.known.iter().collect();
        known.sort();
        write_json(
            &dir.join(STATE),
            &json!({
                "format": "kpf-watch/1",
                "answeredRight": self.answered.iter().map(Answered::to_json).collect::<Vec<_>>(),
                "disputed": self.disputed.iter().map(|(a, p, k)| json!({"again": a, "position": p, "point": k})).collect::<Vec<_>>(),
                "seen": last(&self.seen), "landed": last(&self.landed), "cited": last(&self.cited),
                "pending": self.pending.iter().map(|(m, s)| json!({"made": m, "sent": s})).collect::<Vec<_>>(),
                "known": known,
                "unwaited": self.unwaited,
                "wrong": self.wrong.iter().map(|(s, why)| json!({"statement": s, "why": why})).collect::<Vec<_>>(),
                "served": self.served,
                "voided": self.voided.iter().map(|(s, f, r)| json!({"statement": s, "first": f, "rounds": r})).collect::<Vec<_>>(),
                "landings": self.landings.iter().map(|(s, d)| json!({"again": s, "landed": d})).collect::<Vec<_>>(),
                "salt": self.salt,
                "taking": self.taking.iter().map(|(a, m, s, t, c)| json!({"aim": a, "mine": m, "sent": s, "matched": t, "cost": c})).collect::<Vec<_>>(),
                "took": self.took.iter().map(|(p, c, t, d)| json!({"position": p, "cost": c, "taken": t, "closed": d})).collect::<Vec<_>>(),
                "done": self.done.iter().map(|(x, s)| json!({"what": x, "sent": s})).collect::<Vec<_>>(),
                "outs": self.outs,
                "executorUntil": self.executor_until,
                "merged": self.merged.as_ref().map(|(took, at)| json!({"took": took.iter().map(|o| json!({"txid": o.transaction_id.to_string(), "index": o.index})).collect::<Vec<_>>(), "at": at})),
                "optionTaking": self.otaking.iter().map(|(a, m, s, t, c)| json!({"aim": a, "mine": m, "sent": s, "matched": t, "cost": c})).collect::<Vec<_>>(),
                "optionTook": self.otook.iter().map(|(p, c, d)| json!({"position": p, "cost": c, "day": d})).collect::<Vec<_>>(),
                "noPriceWaits": self.np_waits.iter().map(|(p, k, side, t0)| json!({"position": p, "leg": k, "side": side, "t0": t0})).collect::<Vec<_>>(),
                "noPriceRest": self.np_rest.iter().map(|(m, u)| json!({"market": m, "until": u})).collect::<Vec<_>>(),
            }),
        )
    }

    /// `D` (3.2): from a statement's landing to its dispute's, the most of the last seen and the most of the last
    /// sends to land; `None` where neither was measured.
    fn d(&self) -> Option<f64> {
        let most = |v: &[f64]| v.iter().rev().take(20).copied().fold(None, |m: Option<f64>, x| Some(m.map_or(x, |m| m.max(x))));
        match (most(&self.seen), most(&self.landed)) {
            (None, None) => None,
            (s, l) => Some(s.unwrap_or(0.0) + l.unwrap_or(0.0)),
        }
    }

    fn c(&self) -> Option<f64> {
        self.cited.iter().rev().take(20).copied().fold(None, |m: Option<f64>, x| Some(m.map_or(x, |m| m.max(x))))
    }
}

/// A position's identity for the stop (3.3): its two keys and its fixed part, which a statement on it does not change.
fn position_id(x: &Bilateral) -> String {
    to_hex(&blake2b(&[&x.a_key[..], &x.b_key[..], &x.fixed_hash()[..]].concat()))[..16].to_string()
}

/// What names a statement in the loop's record of its disputes, from its dispute to its end, whatever marks it carries.
fn dispute_key(st: &Statement) -> String {
    to_hex(&st.first_again().hash())
}

/// Whether a dispute that landed at `landed` is old enough to be answered RIGHT (decision 352 of
/// docs/DESIGN-STAKE-CAP.md: `RIGHT_AGE`, so that others answer a wrong point first); before it, said, and a round asked
/// at that time.
fn right_due(path: &str, q: &Pointed, landed: i64, now: i64, retry: &mut Vec<u64>) -> bool {
    let due = landed + kpf_protocol::thin::RIGHT_AGE;
    if now >= due {
        return true;
    }
    println!("{path}: its disputed point {} is right; an answer RIGHT may land from DAA {due} (decision 352 of docs/DESIGN-STAKE-CAP.md), and is sent then", q.point);
    retry.push(due as u64);
    false
}

/// Decision 357: while another point of the loop's own statement is disputed, the committee's price note of each of its
/// prices is written, so that the price can be answered RIGHT where it is disputed once more (its members' posts of that
/// time are asked by the dispute). `prices`: each leg with its price stated and its stater's favour.
#[allow(clippy::too_many_arguments)]
fn notes_ready(w: &Watch, node: &mut N, pool: &mut Vec<KeyUtxo>, lib: &[u8; 32], t0: i64, path: &str, g_bps: i64, prices: &[(kpf_protocol::cross::XLeg, i64, Option<bool>)]) {
    for (leg, a, up) in prices {
        let want = Want { a: *a, up: *up, g_bps, right: true };
        if notes_of(w, Some(lib), &leg.market, Some(&leg.committee), t0).iter().any(|(_, v)| note_proves(v, leg, &want)) {
            continue;
        }
        match cited_for(w, node, pool, lib, leg, t0, path, want) {
            Ok(Ok(_)) => {}
            Ok(Err(said)) => println!("{said}"),
            Err(x) => println!("the committee's price note of {path} at DAA {t0} is not written yet, for a second dispute of its price: {x}"),
        }
    }
}

/// Why a statement of `n` rows judged wrong at the point `pt` is not disputed where it stands again (decision 364 of
/// docs/DESIGN-STAKE-CAP.md: its remedy is the hold's freeze), or `None`: a fresh one, or one with a price that may be
/// disputed for it (`Statement::named`).
pub(crate) fn stands_again_said(st: &Statement, pt: i64, n: usize) -> Option<String> {
    st.named(pt, n as i64).is_none().then(|| "it stands again, and each price is disputed once: the one it is wrong at was, or none is left (decision 364 of docs/DESIGN-STAKE-CAP.md): the job freeze holds it where the loop judges it a lie".to_string())
}

/// The market, in hex, of the leg of the price point `k` (2i: row i's price) of a position of `legs`; none of an end or
/// a row.
fn point_market(legs: &[kpf_protocol::cross::XLeg], k: i64) -> Option<String> {
    (k > 0 && k % 2 == 0).then(|| legs.get((k / 2 - 1) as usize)).flatten().map(|l| to_hex(&l.market))
}

/// An answer right of the loop's dispute marked (decision 246 of docs/DESIGN-STAKE-CAP.md), once a statement.
fn mark_answered(state: &mut State, m: Answered) {
    if !state.answered.iter().any(|x| x.again == m.again) {
        state.answered.push(m);
    }
}

/// Decision 246: the answers right of the form `form` kept while their statement stands in the folder (`stands`: the
/// hashes of its statements, a frozen one's among them), no charge of their lie was settled in this process and a day
/// has not passed; each said: alarmed once a statement, then a short plain line every `ANSWERED_EVERY` rounds
/// (decision 264).
fn answered_kept(w: &Watch, state: &mut State, form: &str, now: i64, stands: &HashSet<String>, alarms: &mut Vec<String>) {
    let decided = w.rt.decided.borrow();
    state.answered.retain(|m| m.form != form || (now < m.until && stands.contains(&m.again) && !decided.iter().any(|(mk, t)| *t == m.t0 && m.market.as_deref() == Some(to_hex(mk).as_str()))));
    for m in state.answered.iter_mut().filter(|m| m.form == form) {
        if !m.alarmed {
            alarms.push(m.said());
            m.alarmed = true;
            m.quiet = 0;
            continue;
        }
        m.quiet += 1;
        if m.quiet >= ANSWERED_EVERY {
            println!("{}", m.short());
            m.quiet = 0;
        }
    }
}

/// The loop's configuration, read once.
struct Watch {
    a: Args,
    net: Network,
    dir: PathBuf,
    /// The keys watched: the participant's.
    me: Vec<[u8; 32]>,
    delegate: bool,
    jobs: Vec<&'static str>,
    /// The most a price point's dispute posts (review IR3-6: an end or a row, judged exactly, is disputed whatever its
    /// bond, where the funder holds it): `--bond-max`, or, where it is not said, the largest bond a statement on what the
    /// loop watches can carry, counted each round (`bond_cover`: E2 makes a lie that asks a reserve stake a fifth of its
    /// ask, so no fixed number serves every position).
    bond_max: std::cell::Cell<i64>,
    /// Whether `--bond-max` was said.
    bond_said: bool,
    margin_bps: i64,
    /// One log a market (`None`: the log of the one market watched; review T35-4).
    feeds: Vec<(Option<[u8; 32]>, String)>,
    /// Whether a log of no market said serves this round: the folder's positions are of one market (set each round).
    one_market: std::cell::Cell<bool>,
    /// The market such a log served while the folder held it alone: it goes on serving it (review T36-6 a).
    served: RefCell<Option<[u8; 32]>>,
    funder: [u8; 32],
    keys: KeySet,
    /// Review IR22-3: the loop's own key of no side (`DIR/executor.key.json`, drawn once) and its file, which states an
    /// execution of a ticket where the funder is a side's key of that position, the funder's coins paying. None where none
    /// could be drawn (the folder is inside a repository, say): such a ticket waits for another Executor.
    executor: Option<([u8; 32], String)>,
    resumed: Option<String>,
    /// The funder's coins as the last listing left them (a loop that listens lists them again only where they changed).
    pool: RefCell<Option<Vec<KeyUtxo>>>,
    /// `--sync-dir`: the arguments of the `registry sync` kept on the loop's connection, and the addresses its folder
    /// lists (what a loop that listens watches for it).
    sync: RefCell<Option<Args>>,
    sync_addrs: RefCell<BTreeSet<String>>,
    /// The answers of charges (`answer::answer_due`).
    ans: answer::Answers,
    rt: Runtime,
}

/// What the loop keeps between rounds in its process, and not in its state's file.
#[derive(Default)]
struct Runtime {
    /// Rounds in a row in which a duty failed or was not finished: the pause before the next try doubles with it.
    again: std::cell::Cell<u32>,
    /// The lies whose charge of the loop's was settled in this process, by market and time (`hold::decides`): the
    /// answers right of their statements are said no more (decision 246).
    decided: RefCell<Vec<([u8; 32], i64)>>,
    /// The addresses of the members whose posts a price the loop disputed waits for (decision 248: a post wakes a
    /// round of a loop that listens; `posts_pass`).
    post_addrs: RefCell<BTreeSet<String>>,
    /// The chain is read at the next round, whatever woke it: a duty failed, or a watched object is not read yet.
    reread: std::cell::Cell<bool>,
    /// The DAA of the last round that read the chain.
    chain_at: std::cell::Cell<Option<i64>>,
    /// Whether the library's one copy of `KpfStmtDisputePoint` was said.
    one_copy: std::cell::Cell<bool>,
    /// Whether the library's one copy of a script a match of a side behind runs was said (review IR10-1).
    one_race: std::cell::Cell<bool>,
    /// Whether the library's copies of `EXIT_COPIES` fewer than four were said (review IR14-6).
    exit_short: std::cell::Cell<bool>,
    /// Whether `--from-now` began the reading again (at the first round of the process).
    begun: std::cell::Cell<bool>,
    /// The registry's folder is not read to the present: it is read on at the next round, whatever wakes it.
    sync_again: std::cell::Cell<bool>,
    /// What the registry's folder owed at its last reading: an alarm every round until the next (docs/LIVE-36.md,
    /// "Live run 36, second part").
    sync_owes: RefCell<Vec<String>>,
    /// Readings in a row in which the registry's folder owed what landed after its reading: the pause doubles with it.
    sync_owing: std::cell::Cell<u32>,
    /// The rounds of this process.
    round: std::cell::Cell<u64>,
    /// The funder's coins the loop's own sends spent, and the change they wrote (review IR3-2): a send of the round goes
    /// on the change of the one before, so that one coin serves every dispute of a round; a coin spent is never taken
    /// again while the node still lists it.
    spent: RefCell<HashSet<TransactionOutpoint>>,
    change: RefCell<Vec<KeyUtxo>>,
    /// The copy of each script that the loop's own last send of a round wrote, by library and name, with the round
    /// (review IR3-2: the next send of that round takes it, chained, where the node would refuse the one it spent).
    copies: RefCell<HashMap<([u8; 32], &'static str), (u64, LibScript)>>,
    /// The copies each transaction the loop sent wrote, by its id (review IR3-4: a copy taken by the loop's own waiting
    /// transaction is followed to the one it wrote, never replaced).
    wrote: RefCell<HashMap<TransactionId, Vec<LibScript>>>,
    /// The loop's own sends not yet seen landed, in the order sent (review IR5-1). One that left the node and cannot land
    /// gives back what it took, and so does every send chained on it (`forget`); a coin is spent only while a send of
    /// these spends it, and a change is offered only while the send that writes it has not left the node.
    sent: RefCell<Vec<Transaction>>,
    /// The sends given back (`forget`): a dispute of them kept in the loop's state is never sent again unchanged.
    given_back: RefCell<HashSet<TransactionId>>,
    /// The bound of a dispute's bond the loop last said, where `--bond-max` is not given (review IR5-3).
    bound_said: std::cell::Cell<Option<i64>>,
    /// The libraries found to hold the leg out (docs/DESIGN-LEG-OUT.md, 13, question 10): a copy of `KpfBiState` of this
    /// tool's bytes under them. Only what was found is kept: a library not found is looked for again at the next pass.
    takes_out: RefCell<HashSet<[u8; 32]>>,
    /// The other side's marks on watched positions whose line on the tickets was said (review IR15-4): once each.
    marks_told: RefCell<HashSet<[u8; 32]>>,
    /// Whether a reading of the chain of this process reached the node's present and looked at what of the folder
    /// stands no more (docs/DESIGN-OPTIONS.md decision 42: at the first, an object whose spender is not found goes to
    /// `gone/`).
    looked: std::cell::Cell<bool>,
    /// The DAA of the coin the merge or net waited for, as last said (0: none): said once for each.
    merge_waits: std::cell::Cell<i64>,
    /// The merges left as they are, as said: once each, by its line.
    merge_held: RefCell<HashSet<String>>,
    /// The latest DAA an execution the loop's own key of no side stated this round may be applied by (review IR22-3):
    /// the round keeps it as `State::executor_until`.
    executed: std::cell::Cell<i64>,
    /// The orders behind a reserve that a taker (of options or of futures) passed for its budget or their reserve, as
    /// said (live run 54, its first finding): by the order's hash, its reserve's output and what was left of the
    /// budget; said again only where one of these changed, a plain line and not an alarm.
    takes_told: RefCell<HashMap<String, String>>,
    /// The holder's marks out of a writer's reserve not stated, as said (live run 55, decision 125): by the position's
    /// id, what the line was said of (the position's and the reserve's outputs, or why); said again only where it changed.
    marks_held: RefCell<HashMap<String, String>>,
    /// The holder's marks stated with no file of the writer's reserve (decision 125): by the position's id, the leg's
    /// entry and the gain it was stated at. Where the position comes back at that entry (the mark given back), no mark
    /// is stated again until the gain is half the option's floor above it, or the folder holds the reserve's file.
    marks_blind: RefCell<HashMap<String, (i64, i64)>>,
    /// The committee as the loop's own last send of the committee family this round wrote it (a charge, a settle), by
    /// the committee's id, with the round (decision 253 of docs/DESIGN-STAKE-CAP.md, live runs 56 to 58: the charges of
    /// one round each spent the committee's output, and all but one were refused): the next send of the round spends it,
    /// waiting at the node, in place of the output the chain lists.
    committees: RefCell<HashMap<[u8; 32], (u64, OLive<kpf_protocol::committee::Committee>)>>,
    /// The exits of the struck family as the loop's own last send of the round wrote them, by the committee's id and what
    /// tells the stake (decision 339 of docs/DESIGN-PQ.md), with the round, as `committees`.
    #[allow(clippy::type_complexity)]
    exits: RefCell<HashMap<([u8; 32], i64), (u64, OLive<kpf_protocol::committee::Exit>)>>,
    /// The members of a lie the loop did not charge for want of a judge stake to contest them, as said (decision 252):
    /// an alarm once a process, a plain line after.
    charges_told: RefCell<HashSet<String>>,
    /// What the loop's own sends that landed spent, kept until the chain is read again (decision 256 of
    /// docs/DESIGN-STAKE-CAP.md, live run 59: a lapse that landed between two readings of the chain was built again on
    /// the statement it spent, refused as an orphan, and its object moved to `gone/`): no send builds on them meanwhile.
    landed_in: RefCell<HashSet<TransactionOutpoint>>,
    /// What the loop's own sends of earlier rounds spend, waiting or landed and not read yet, as the round began
    /// (decision 256): no send of the round is built on it (`own_held`).
    held: RefCell<HashSet<TransactionOutpoint>>,
}

impl Watch {
    /// A configuration of the folder alone (what is read before the loop's own).
    fn bare(a: &Args, net: Network, dir: &Path, delegate: bool) -> Watch {
        Watch { a: a.clone(), net, dir: dir.to_path_buf(), me: vec![], delegate, jobs: vec![], bond_max: std::cell::Cell::new(0), bond_said: false, margin_bps: 0, feeds: vec![], funder: [0; 32], keys: KeySet::new(), executor: None, resumed: None, one_market: std::cell::Cell::new(false), served: RefCell::new(None), pool: RefCell::new(None), sync: RefCell::new(None), sync_addrs: RefCell::new(BTreeSet::new()), ans: answer::Answers::default(), rt: Runtime::default() }
    }
}

/// `--sync-dir DIR --sync-registry R-tx.json --lib G-tx.json`: the arguments of the `registry sync` the loop keeps.
fn sync_args(a: &Args) -> R<Option<Args>> {
    let Some(d) = a.get("sync-dir") else {
        if a.has("sync-registry") {
            return Err("--sync-registry names the registry of --sync-dir: give both, and --lib GENESIS-tx.json".into());
        }
        return Ok(None);
    };
    let reg = a.need("sync-registry").map_err(|_| "--sync-dir DIR is a registry's folder kept as `registry sync` keeps it: give --sync-registry REGISTRY-tx.json and --lib GENESIS-tx.json".to_string())?;
    a.need("lib").map_err(|_| "--sync-dir: give --lib GENESIS-tx.json, the library of --sync-registry".to_string())?;
    if !a.has("node") {
        return Err("--sync-dir reads the chain: give --node URL".into());
    }
    let mut s = a.with_only(&["lib", "lib-unchecked", "node", "network", "from-now"]);
    s.command = "registry sync".into();
    s.set("dir", d);
    s.set("registry", reg);
    // (The registry of the default library is the 171-byte family's, moved to contracts/legacy/ on 7 December 2026: the
    // loop follows a bilateral registry alone.)
    if !crate::bsync::is_bilateral(&s)? && !cfg!(feature = "legacy") {
        return Err(crate::entrance::legacy_171("`executor run --sync-dir` of a registry of the default library"));
    }
    // (A bilateral registry's orders show their terms' hash alone: the markets of `--feed-log MARKET=FILE` named by
    // their files give the terms they are held to.)
    if crate::bsync::is_bilateral(&s)? {
        for f in a.all("feed-log") {
            if let Some((m, _)) = f.split_once('=').filter(|(m, _)| !(m.len() == 64 && m.bytes().all(|b| b.is_ascii_hexdigit()))) {
                s.add("market", m);
            }
        }
    }
    Ok(Some(s))
}

/// `executor run` as the loop (`is_loop`).
pub fn loop_cmd(a: &Args, net: Network, node: &mut N) -> R<()> {
    // (What its duties run as commands act on its own folder: `partial::OWN_FOLDER`.)
    struct Folder;
    impl Drop for Folder {
        fn drop(&mut self) {
            crate::partial::OWN_FOLDER.with(|c| c.set(false));
        }
    }
    crate::partial::OWN_FOLDER.with(|c| c.set(true));
    let _own = Folder;
    let dir = PathBuf::from(a.need("dir")?);
    if a.has("keys") && a.has("watch-for") {
        return Err("--keys or --watch-for: the participant's own loop, or a delegate's".into());
    }
    let delegate = a.has("watch-for");
    let jobs: Vec<&'static str> = match a.get("jobs") {
        // (The exposure rule's taker, on by default where the loop holds the participant's keys: the founder's word of 7
        // December 2026, docs/RESEARCH-RESERVE-EXPOSURE.md.)
        // (A delegate's loop executes tickets too, with its funder's key: review IR14-7, docs/DESIGN-EXIT-ONE.md 4.3.)
        // (Not the merge or the net: each ends the ticket of every position it takes, and only the participant's own
        // key places a ticket again (docs/DESIGN-EXIT-ONE.md 2.9, review IR12-6); and by nobody's signature alone a
        // delegate cannot take the positions a side stated on, which the participant's key does. `--jobs
        // keep,watch,exits,merge` asks it, for a participant who runs it as a second loop.)
        // (The hold of a lie, docs/DESIGN-STAKE-CAP.md 8, decision 208: freeze, void and thaw, anyone's, on by default;
        // charge and decide act only with --judge-stake and a committee followed.)
        None if delegate => vec!["keep", "watch", "exits", "freeze", "void", "thaw", "charge", "decide"],
        // (The exit's tickets, on by default where the loop holds the participant's keys: docs/DESIGN-EXIT-ONE.md 2.9.)
        // (The settle of a fee a reserve pays, on by default where the loop holds the participant's keys: step 2 of the
        // marks, docs/DESIGN-MARK-LIVE.md 3.8.)
        // (The merge and the net, on by default where the loop holds the participant's keys: positions with one
        // counterparty become one, so that there is one statement and one ticket a market a counterparty, and the sort's
        // fewer positions rest on it: docs/DESIGN-SORT-LIVE.md 11 and "As built, the merge by default". Off by an
        // explicit `--jobs` that names neither.)
        // (The day's duties and the liquidation, on by default (docs/GOAL-COVERAGE.md, H6): a day note the chain lacks is
        // written, and the other side of a position one of the loop's own keys is a side of is stepped or liquidated,
        // which nobody but that key may do. Where no key of --keys is given by --key, `liquidate` is left out below. A
        // stranger's position is never liquidated: naming the job changes nothing of that.)
        // (The participant's own statement of no price where its exit waits on a silent committee: on by default,
        // docs/DESIGN-SILENCE.md, decision 159.)
        None => vec!["keep", "watch", "take", "exits", "settle", "merge", "net", "no-price", "freeze", "void", "thaw", "charge", "decide", "days", "liquidate"],
        Some(s) => s.split(',').map(str::trim).map(|j| JOBS.iter().copied().find(|x| *x == j).ok_or_else(|| format!("--jobs takes {}, not `{j}`", JOBS.join(", ")))).collect::<R<Vec<_>>>()?,
    };
    if delegate {
        if let Some(j) = jobs.iter().find(|j| ["liquidate", "offers", "take", "settle", "close-both", "sort", "deposit-token"].contains(j)) {
            return Err(format!("REFUSED: a delegate (--watch-for) holds no key of the participant's: it never liquidates, offers, sets off, takes a reserve's order, marks, signs a close by both or takes its participant out of the middle (docs/DESIGN-STEP3-OFFERED.md 3.4, review T33's Q16; docs/DESIGN-SORT-LIVE.md 12.4), so --jobs {j} is not its"));
        }
        if a.has("reoffer") || a.has("withdraw-surplus") || a.has("withdraw-first") {
            return Err("REFUSED: a delegate (--watch-for) holds no key of the participant's: --reoffer and a withdrawal of the surplus are the participant's own loop's (--keys)".into());
        }
    }
    let me: Vec<[u8; 32]> = match a.get("keys").or_else(|| a.get("watch-for")) {
        Some(ks) => ks.split(',').map(|k| crate::keys::party(k.trim(), net)).collect::<R<Vec<_>>>()?,
        None => return Err("give --keys KEY[,KEY] (your own keys: the participant's loop) or --watch-for KEY[,KEY] (a delegate's, with no key of the participant's)".into()),
    };
    // (Docs/DESIGN-IR-CORRECTIONS.md E2: where --bond-max is not said, the most a price point's dispute or a liquidation
    // posts is the largest bond a statement on what the loop watches can carry, counted each round: a lie that asks a
    // reserve stakes a fifth of its ask at the default rate, so a number fixed at the start passes up the largest lies.)
    let bond_max = if a.has("bond-max") { crate::cmds::price(a, "bond-max")? } else { 0 };
    let margin_bps = int_or(a, "margin-bps", MARGIN_BPS_LEAST)?;
    if margin_bps < MARGIN_BPS_LEAST && !a.has("force") {
        return Err(format!("REFUSED: --margin-bps {margin_bps} is below {MARGIN_BPS_LEAST}: two readers of one feed differed by up to 15.54 basis points over the logs, and a right statement disputed loses the bond (docs/DESIGN-STEP3-OFFERED.md 3.3). --force if you mean it"));
    }
    let mut feeds = vec![];
    for f in a.all("feed-log") {
        match f.split_once('=') {
            Some((m, file)) => {
                let id = if m.len() == 64 && m.bytes().all(|b| b.is_ascii_hexdigit()) { kpf_protocol::error::hex32(m).map_err(e)? } else { crate::ccmds::market_parts(m)?.1 };
                feeds.push((Some(id), file.to_string()));
            }
            None => feeds.push((None, f.to_string())),
        }
    }
    // (Step O3c: the volatility log of a market the option taker values a writer's order by, one a market.)
    for f in a.all("vol-log") {
        let Some((m, _)) = f.split_once('=') else { return Err(format!("--vol-log {f}: give MARKET=FILE, the market (its file or its id) and its volatility log (`tools/feed/volatility.py --sample 300`)")) };
        if !(m.len() == 64 && m.bytes().all(|b| b.is_ascii_hexdigit())) {
            crate::ccmds::market_parts(m).map_err(|x| format!("--vol-log {f}: {x}"))?;
        }
    }
    if jobs.contains(&"watch") && feeds.is_empty() {
        return Err("REFUSED: the job watch judges prices by the loop's own reading of the feed: --feed-log MARKET=FILE, one log a market (3.3)".into());
    }
    let f = crate::cmds::funder_and_keys(a, true)?.expect("a funder");
    // (Live run 39: --keys names whose positions are watched, --key what the loop signs with. A liquidation is signed by
    // the watched side's own key, so with none of --keys given by --key, job liquidate would pass every position by.)
    let mut jobs = jobs;
    if !a.has("jobs") && jobs.contains(&"liquidate") && !me.iter().any(|k| f.keys.has(k)) {
        println!("NOTE: no key of --keys is given by --key: the job liquidate, on by default, is left out (it signs with the watched side's own key)");
        jobs.retain(|j| *j != "liquidate");
    }
    // (H2: what the job deposit-token may sign for, said at the start.)
    let accepted: Vec<crate::partial::Accepted> = a.all("accept-token").iter().map(|s| crate::partial::Accepted::parse(s)).collect::<R<Vec<_>>>()?;
    if jobs.contains(&"deposit-token") == accepted.is_empty() {
        return Err("the job deposit-token signs the other side's deposits of the tokens --accept-token TOKEN=CAP:HAIRCUT:DEPTH[:SCALE] names, and nothing else: give both or neither".into());
    }
    if jobs.contains(&"liquidate") && !delegate && !me.iter().any(|k| f.keys.has(k)) {
        return Err("REFUSED: the job liquidate signs with the watched side's own key, and no key of --keys is given by --key: give --key KEY (the file of a key of --keys); nothing would be liquidated".into());
    }
    std::fs::create_dir_all(dir.join("spent")).map_err(e)?;
    if let Some(from) = a.get("begin-from") {
        begin_from(&dir, Path::new(from))?;
    }
    // (Review T35-4: a log of no market said is one market's. Where the folder holds positions of several, it is refused.)
    if feeds.iter().any(|(m, _)| m.is_none()) {
        let held = folder_markets(&Watch::bare(a, net, &dir, delegate));
        if held.len() > 1 {
            return Err(format!("REFUSED: --feed-log FILE names no market, and the folder holds positions of {} markets: its readings would judge every market's price. Give --feed-log MARKET=FILE, one a market (docs/DESIGN-STEP3-OFFERED.md 3.3)", held.len()));
        }
    }
    let resumed = match a.get("resume") {
        Some(p) => {
            let l = load(p, &mut None, net)?;
            let x = match &l.obj {
                BilateralObj::Position(x) => x.clone(),
                BilateralObj::Statement { on, .. } | BilateralObj::Pointed { on, .. } => on.clone(),
                o => return Err(format!("--resume {p} is an {}, not a position or a statement on one", o.kind())),
            };
            Some(position_id(&x))
        }
        None => None,
    };
    if a.has("listen") && a.has("loop") {
        return Err("--listen or --loop: a loop that listens runs a round where an event asks one; --loop N runs one every N seconds".into());
    }
    if a.has("listen") && node.is_none() {
        return Err("--listen listens to a node: give --node URL (without one, drop --listen: one round over the folder)".into());
    }
    let sync = sync_args(a)?;
    let mut keys = f.keys;
    // (Review IR22-3: where the loop executes tickets, a key of its own that is no side's.)
    let executor = if jobs.contains(&"exits") { executor_key(&dir, net, &mut keys) } else { None };
    // (Decision 241 of docs/DESIGN-STAKE-CAP.md, live run 56: the files of the loop's sends go where it reads, its
    // folder, unless `--out-dir` says otherwise; the committee family's sends wrote theirs to `kpf-out` alone, and a
    // charge was then neither contested, decided nor settled by the loop.)
    let mut a = a.clone();
    if !a.has("out-dir") {
        a.set("out-dir", &dir.display().to_string());
    }
    let a = &a;
    let ans = answer::Answers::of(a, dir.join("answers.jsonl"))?;
    let w = Watch { a: a.clone(), net, dir, me, delegate, jobs, bond_max: std::cell::Cell::new(bond_max), bond_said: a.has("bond-max"), margin_bps, feeds, funder: f.key, keys, executor, resumed, one_market: std::cell::Cell::new(false), served: RefCell::new(None), pool: RefCell::new(None), sync: RefCell::new(sync), sync_addrs: RefCell::new(BTreeSet::new()), ans, rt: Runtime::default() };
    let rounds = if a.has("rounds") {
        int_or(a, "rounds", 0)?
    } else if node.is_none() {
        println!("no --node and no --rounds: one round over the folder as it stands");
        1
    } else {
        0
    };
    let how = match (node.is_some(), a.has("listen")) {
        (true, true) => "listening on one connection",
        (true, false) => "reading the chain",
        _ => "over the folder alone (no --node)",
    };
    let bonds = if w.bond_said { format!("a price point's bond up to {} KAS (--bond-max; an end or a row is disputed whatever its bond)", fmt_kas(w.bond_max.get() as i128)) } else { "bonds up to the largest a statement on what it watches can carry, counted each round (no --bond-max)".to_string() };
    println!("{} of {} key(s), {how}: jobs {}; a price disputed beyond the tolerance (the citation's spread in the stater's favour) and {} basis points; {bonds}", if w.delegate { "a delegate's watch" } else { "the participant's own loop" }, w.me.len(), w.jobs.join(","), w.margin_bps);
    println!("{}", watch_said(w.margin_bps, w.a.has("signed-prices")));
    if a.has("listen") {
        return listen_loop(&w, node, rounds);
    }
    let every = int_or(a, "loop", 2)?.max(1) as u64;
    let mut n = 0;
    loop {
        n += 1;
        println!("== round {n}");
        let began = std::time::Instant::now();
        // (It never exits: what fails in a round is an alarm, and the next round comes. Review T33's Q1.)
        if let Err(x) = round(&w, node, None) {
            println!("ALARM: the round failed: {x}");
        }
        println!("round {n}: {:.1} s", began.elapsed().as_secs_f64());
        if rounds > 0 && n >= rounds {
            if node.is_some() {
                println!("{}", crate::node::load_line());
            }
            return Ok(());
        }
        std::thread::sleep(std::time::Duration::from_secs(every));
    }
}

/// The file of the loop's own key of no side, in its folder (review IR22-3).
const EXECUTOR_KEY: &str = "executor.key.json";

/// The loop's own key of no side (review IR22-3): `DIR/executor.key.json`, drawn the first time, its secret added to
/// `keys`. It states an execution of a ticket where the funder is a side's key of the position: by the side's own key a
/// part writes the side's time and its stop on what stays waits two lives of a statement (2,601 DAA); by a key of no side
/// it writes none. None where none can be drawn (a folder inside a repository is refused a key file), said.
fn executor_key(dir: &Path, net: Network, keys: &mut KeySet) -> Option<([u8; 32], String)> {
    let p = dir.join(EXECUTOR_KEY);
    let k = if p.exists() {
        crate::keys::load(&p)
    } else {
        crate::keys::generate(&p, net, false).inspect(|_| println!("a key of the loop's own, of no side, was drawn into {} (review IR22-3): it states the execution of a ticket where the funder is a side's key, so that a part writes no time and the side's stop stands on what stays; the funder's coins pay, the bond and the ticket's fee come back to it at the apply, and the loop moves them to the funder", p.display()))
    };
    match k.and_then(|k| keys.add_secret(&k.secret).map(|_| k).map_err(|x| x.to_string())) {
        Ok(k) => Some((k.public, p.display().to_string())),
        Err(x) => {
            println!("NOTE: the loop has no key of its own ({x}): a ticket whose execution the funder, a side's key, would state is left to another Executor (review IR22-3)");
            None
        }
    }
}

/// Whether `k` is a key the loop states by: its funder, or its own key of no side (review IR22-3).
fn loop_key(w: &Watch, k: &[u8; 32]) -> bool {
    *k == w.funder || w.executor.as_ref().is_some_and(|(e, _)| e == k)
}

/// `--listen`: the loop on its one connection (docs/DESIGN-STEP3-OFFERED.md, "Listening on one connection"). A round
/// where a watched object's output, the funder's coins or the registry's outputs changed, where the DAA score reached
/// a time the folder waits for (`plan_of`), and every `--resync-daa` DAA; nothing is sent between rounds. The load's
/// line is written to `DIR/node-load.txt` after each round.
fn listen_loop(w: &Watch, node: &mut N, rounds: i64) -> R<()> {
    // (Review T37-1: the slow round is the only backstop where a notification is missed or a reading failed: it comes
    // at least three times in the shortest dispute period watched.)
    let least = shortest_period(w);
    let said = if w.a.has("resync-daa") { Some(int_or(&w.a, "resync-daa", 0)?) } else { None };
    let bound = least.map(|p| (p / 3).max(10));
    let resync = match (said, bound) {
        (Some(r), Some(b)) if r > b && !w.a.has("force") => {
            return Err(format!("REFUSED: --resync-daa {r} is more than a third of the shortest dispute period watched ({} DAA): the slow round, which reads the chain, is the only backstop where a notification is missed, and it comes at least three times a period. At most {b}; --force if you mean it", least.unwrap_or(0)));
        }
        (Some(r), _) => r,
        (None, Some(b)) => (crate::listen::RESYNC_DAA as i64).min(b),
        (None, None) => crate::listen::RESYNC_DAA as i64,
    }
    .max(10) as u64;
    match least {
        Some(p) => println!("the slow round reads the chain {resync} DAA after the last round that did: at least three times in the shortest dispute period watched ({p} DAA)"),
        None => println!("the slow round reads the chain {resync} DAA after the last round that did (no position is watched yet: a third of the shortest dispute period bounds it once one is)"),
    }
    let a = w.a.clone();
    let mut connect = || -> R<crate::node::Node<crate::node::WsTransport>> { crate::cmds::connect(&a)?.ok_or_else(|| "no --node".to_string()) };
    let mut l = crate::listen::Listen { resync, rounds, connect: &mut connect, sleep: &crate::listen::sleep, load_file: Some(w.dir.join("node-load.txt")), folder: Some(w.dir.clone()) };
    println!("a round where an output it watches changes, where the DAA score reaches a time it waits for, and every {resync} DAA; nothing is asked between rounds");
    let mut plan = |daa: Option<u64>| plan_of(w, daa);
    let mut each = |node: &mut N, wake: &crate::listen::Wake| -> Vec<u64> {
        let began = std::time::Instant::now();
        let more = match round(w, node, Some(wake)) {
            Ok(v) => v,
            // (Review T37-2: a round that failed is tried again soon, the chain read.)
            Err(x) => {
                println!("ALARM: the round failed: {x}");
                retry_soon(w, wake.daa.map(|d| d as i64)).into_iter().collect()
            }
        };
        println!("the round: {:.1} s", began.elapsed().as_secs_f64());
        more
    };
    let r = crate::listen::run(&mut l, node, &mut plan, &mut each);
    println!("{}", crate::node::load_line());
    r.map(|_| ())
}

/// The shortest dispute period of the watched objects of the folder: the slow round's bound (review T37-1).
fn shortest_period(w: &Watch) -> Option<i64> {
    // (Review IR3-1: the objects of the 249 form counted as those of 183 bytes.)
    let (all, _) = folder(w);
    all.iter().filter(|en| is_watched(w, &en.l.obj)).filter_map(|en| period_of(&en.l.obj)).chain(token::shortest_period(w)).chain(opt::shortest_period(w)).min()
}

/// Review T37-2: the first pause before a duty that failed is tried again, and the most it doubles to (5 to 40 DAA,
/// half a second to four): a retry of a duty, not a poll, and a broken node is not asked oftener than every four seconds.
const RETRY_FIRST: i64 = 5;
const RETRY_MOST: i64 = 40;

/// A round again soon, the chain read, after a duty that failed or was not finished; the pause doubles while it fails.
/// The DAA of that round, where the present is known.
fn retry_soon(w: &Watch, now: Option<i64>) -> Option<u64> {
    let k = w.rt.again.get();
    w.rt.again.set(k.saturating_add(1));
    w.rt.reread.set(true);
    let pause = (RETRY_FIRST << k.min(8)).min(RETRY_MOST);
    now.map(|d| (d + pause) as u64)
}

/// How long after a time of the grid a liquidation is looked at: the feed reads as the chain passes it and writes its
/// line a moment after.
const FEED_LAG: u64 = 30;
/// A statement whose price the feed has not read yet is judged again this many DAA later.
const RETRY_DAA: i64 = 20;
/// What the loop leaves an answer before its deadline to be sent and land (decision 248): ten seconds.
const ANSWER_ROOM: i64 = 100;

/// When a disputed price the loop would answer, and cannot yet (the committee's price is not held: the members' posts
/// reach no quorum, no note), is looked at again, its answer's deadline `deadline` (decision 248 of
/// docs/DESIGN-STAKE-CAP.md, live run 57: a round every 20 DAA until the deadline, 1,800 DAA after the dispute; 281 such
/// rounds in the run): a quarter of what is left before `ANSWER_ROOM`, and at least `RETRY_DAA`, so that nineteen rounds
/// cover 1,800 DAA, the last ones every `RETRY_DAA`; none where the deadline is nearer. A member's post wakes a
/// round of a loop that listens at once (the members' addresses are watched while a price waits for them: `posts_pass`).
fn answer_retry(now: i64, deadline: i64) -> Option<u64> {
    (now + RETRY_DAA < deadline).then(|| (now + ((deadline - ANSWER_ROOM - now) / 4).max(RETRY_DAA)) as u64)
}
/// The void of a counterparty's late statement is priced to land within half of this many DAA (review T36-2).
const VOID_SOON: i64 = 100;
/// A void sent this many rounds without landing alarms (review T36-2).
const VOID_ROUNDS: u32 = 3;

/// What wakes the loop that listens (`listen::Plan`), read from the folder: the addresses of the watched objects, the
/// funder's (unless `--funding`), the registry's (`--sync-dir`); and the times the folder waits for: a statement's
/// dispute period's end and its last time to dispute, a disputed point's period's end, an offer's expiry, a position's
/// side cooldowns and its two max delays after landing (a merge or a net), and with `liquidate` the next time of the
/// price grid.
fn plan_of(w: &Watch, daa: Option<u64>) -> crate::listen::Plan {
    let mut p = crate::listen::Plan::default();
    let (all, _) = folder(w);
    let mut at = |d: i64| {
        if d > 0 {
            p.deadlines.insert(d as u64);
        }
    };
    let mut watch = BTreeSet::new();
    let mut positions = false;
    for en in &all {
        // (Decision 44: a series' order is followed on the chain, so a change of its output wakes a round that reads it.)
        if is_series_order(en) {
            watch.insert(p2sh_address(&en.l.f.redeem, w.net));
        }
        // (Review IR3-1: every object the loop watches, of either form; of the 249 form its reserves and notes too.)
        if !is_watched(w, &en.l.obj) {
            continue;
        }
        watch.insert(p2sh_address(&en.l.f.redeem, w.net));
        let landed = en.l.f.daa.map(|d| d as i64);
        match &en.l.obj {
            BilateralObj::Statement { st, .. } | BilateralObj::Either(kpf_protocol::either::EitherObj::Statement { st, .. }) => {
                if let Some(l) = landed {
                    at(l + st.dispute_period);
                    at(st.last_dispute());
                }
            }
            BilateralObj::Pointed { q, .. } | BilateralObj::Either(kpf_protocol::either::EitherObj::Pointed { q, .. }) => {
                if let Some(l) = landed {
                    at(l + q.lapse_age());
                }
            }
            BilateralObj::Offer(o) => at(o.expiry),
            BilateralObj::Position(x) | BilateralObj::Either(kpf_protocol::either::EitherObj::Position(kpf_protocol::either::Either { x, .. })) => {
                positions = true;
                for s in [SIDE_A, SIDE_B] {
                    if let Some(t) = x.time_of(s) {
                        at(t);
                    }
                }
                if let Some(l) = landed {
                    at(l + 2 * x.t.late_daa);
                }
            }
            // (Decision 236: a frozen statement's thaw.)
            BilateralObj::Frozen { .. } => {
                if let (Some(l), Some(fr)) = (landed, en.l.obj.frozen()) {
                    at(fr.thaws_from(l));
                }
            }
            _ => {}
        }
    }
    // (The token objects' addresses and times: `bwatch_token.rs`.)
    let positions = token::plan(w, &mut at, &mut watch) || positions;
    // (The option objects' addresses and times, their options' day among them: `bwatch_option.rs`.)
    let positions = opt::plan(w, daa, &mut at, &mut watch) || positions;
    if positions && w.jobs.contains(&"liquidate") {
        if let Some(d) = daa {
            let g = crate::reserve_cmds::GRID_DAA as u64;
            at(((d / g + 1) * g + FEED_LAG) as i64);
        }
    }
    // (Review T37-1: where a watched period is shorter than the slow round allows, the chain is read a third of it after
    // its last reading all the same.)
    if let (Some(at), Some(least)) = (w.rt.chain_at.get(), shortest_period(w)) {
        at_chain(at + (least / 3).max(10), &mut p);
    }
    // (Decision 248: while a disputed price waits for the members' posts, their addresses: a post wakes a round that
    // reads it, where the loop waited a fixed 20 DAA between rounds.)
    watch.extend(w.rt.post_addrs.borrow().iter().cloned());
    p.watch = watch;
    if w.a.get("funding").is_none() {
        p.coins.insert(p2pk_address(&w.funder, w.net));
    }
    p.sync = w.sync_addrs.borrow().clone();
    p
}

fn at_chain(d: i64, p: &mut crate::listen::Plan) {
    if d > 0 {
        p.deadlines.insert(d as u64);
    }
}

/// Whether the chain is to be read this round though nothing that wakes it asked: a third of the shortest dispute period
/// watched passed since it was last read (review T37-1).
fn chain_due(w: &Watch, now: i64) -> bool {
    match (w.rt.chain_at.get(), shortest_period(w)) {
        (Some(at), Some(least)) => now >= at + (least / 3).max(10),
        _ => false,
    }
}

/// `--begin-from DIR`: the folder that has read nothing begins with another's files (the participant's, given to a
/// delegate: 3.1, 3.4). Each file is held to the node where it is used.
fn begin_from(dir: &Path, from: &Path) -> R<()> {
    if Store::open(&dir.join(CURSOR)).is_some() {
        println!("the folder has a reading of its own: --begin-from is not read");
        return Ok(());
    }
    let mut k = 0;
    for sub in ["", "spent"] {
        let Ok(rd) = std::fs::read_dir(from.join(sub)) else { continue };
        std::fs::create_dir_all(dir.join(sub)).map_err(e)?;
        for f in rd.flatten() {
            let p = f.path();
            if p.is_file() && p.extension().and_then(|x| x.to_str()) == Some("json") && p.file_name().is_some_and(|n| n != STATE && n != CURSOR) {
                std::fs::copy(&p, dir.join(sub).join(p.file_name().expect("a name"))).map_err(e)?;
                k += 1;
            }
        }
    }
    println!("the folder begins from {}: {k} file(s) copied (a position is rebuilt only from its whole history: 3.1)", from.display());
    Ok(())
}

/// One file of the folder: its path and its object, or why it is not read.
struct Entry {
    path: String,
    l: Loaded,
}

/// The objects of the folder, read with no node, and the files that look like bilateral objects of a watched key and
/// are not read (`unread`).
fn folder(w: &Watch) -> (Vec<Entry>, Vec<String>) {
    folder_at(&w.dir, w.net)
}

/// `folder` of the folder `dir` (decision 124: `registry read-tx` reads it, and its `gone/`).
fn folder_at(dir: &Path, net: Network) -> (Vec<Entry>, Vec<String>) {
    let mut out = vec![];
    let mut unread = vec![];
    let w = SpentHome { dir: dir.to_path_buf(), net };
    let Ok(rd) = std::fs::read_dir(&w.dir) else { return (out, unread) };
    let mut paths: Vec<PathBuf> = rd.flatten().map(|f| f.path()).filter(|p| p.is_file() && p.extension().and_then(|x| x.to_str()) == Some("json")).collect();
    paths.sort();
    for p in paths {
        let path = p.display().to_string();
        let Ok(v) = read_json(&path) else { continue };
        if v.get("bilateral").is_none() {
            continue;
        }
        match load(&path, &mut None, w.net) {
            Ok(l) => out.push(Entry { path, l }),
            // (Whose it is cannot be read either: every bilateral file of the folder that is not read is alarmed.)
            Err(x) if crate::bilateral_cmds::broken_at(&path) => unread.push(format!("{path}: a broken position, its count of legs not its chain's ({x})")),
            Err(x) => unread.push(format!("{path}: {x}")),
        }
    }
    (out, unread)
}

/// Which market a `--feed-log` that names none serves (review T35-4, T36-6 a, T37-12): the folder's one market at the
/// first round where it holds one, kept in the loop's state (`served`) and never given to another; a market of the
/// folder it does not serve is said. Before a market is fixed, a folder of several is said, and none is judged.
fn unlabelled_serves(w: &Watch, served: &mut Option<String>, ms: &[[u8; 32]], alarms: &mut Vec<String>) {
    if ms.len() == 1 && served.is_none() {
        *served = Some(to_hex(&ms[0]));
    }
    *w.served.borrow_mut() = served.as_deref().and_then(|h| kpf_protocol::error::hex32(h).ok());
    let fixed = *w.served.borrow();
    match fixed {
        Some(m) => {
            w.one_market.set(false);
            for other in ms.iter().filter(|x| **x != m) {
                alarms.push(format!("a --feed-log names no market and serves the market {} alone, the one the folder held first; the folder holds the market {} too, which it does not judge (give --feed-log MARKET=FILE, one a market)", &to_hex(&m)[..16], &to_hex(other)[..16]));
            }
        }
        None if ms.len() > 1 => alarms.push(format!("a --feed-log names no market and the folder holds positions of {} markets: it judges none of them (give --feed-log MARKET=FILE, one a market)", ms.len())),
        None => {}
    }
}

/// The markets of the legs of every position the folder's objects are of (review T35-4).
fn folder_markets(w: &Watch) -> Vec<[u8; 32]> {
    let (all, _) = folder(w);
    let mut ms: Vec<[u8; 32]> = vec![];
    for x in all.iter().filter_map(|en| position_of(&en.l.obj)) {
        for l in &x.legs {
            if !ms.contains(&l.market) {
                ms.push(l.market);
            }
        }
    }
    // (A token position's markets: its futures legs' and the token's own, which no log of no market said judges.)
    for m in token::markets(w) {
        if !ms.contains(&m) {
            ms.push(m);
        }
    }
    // (An option position's markets.)
    for m in opt::markets(w) {
        if !ms.contains(&m) {
            ms.push(m);
        }
    }
    ms
}

/// The log of `market`: its own (`--feed-log MARKET=FILE`), or a log of no market said where the folder's positions are
/// all of one market (review T35-4: never another market's), or where `market` is the one it served while they were
/// (review T36-6 a: a second market in the folder takes no judging from the first).
fn log_of<'a>(w: &'a Watch, market: &[u8; 32]) -> Option<&'a String> {
    w.feeds.iter().find(|(m, _)| m.as_ref() == Some(market)).or_else(|| w.feeds.iter().find(|(m, _)| m.is_none()).filter(|_| w.one_market.get() || w.served.borrow().as_ref() == Some(market))).map(|(_, f)| f)
}

/// The position an object of the folder is of.
fn position_of(o: &BilateralObj) -> Option<&Bilateral> {
    match o {
        BilateralObj::Position(x) => Some(x),
        BilateralObj::Statement { on, .. } | BilateralObj::Pointed { on, .. } => Some(on),
        BilateralObj::Either(o) => o.position().map(|p| &p.x),
        _ => None,
    }
}

fn ours(w: &Watch, x: &Bilateral) -> bool {
    w.me.contains(&x.a_key) || w.me.contains(&x.b_key)
}

/// The present: the node's DAA score, or `--daa`.
fn present(w: &Watch, node: &mut N) -> R<i64> {
    match node.as_mut() {
        Some(n) => Ok(n.check_network()? as i64),
        None => Ok(int_or(&w.a, "daa", 0)?),
    }
}

/// The funder's coins of this round, each to be spent by one transaction alone (`--coins`): the funding file, or the
/// node's list.
fn coins(w: &Watch, node: &mut N) -> R<Vec<KeyUtxo>> {
    let mut v = if let Some(f) = w.a.get("funding") {
        funding_utxos(&parse_utxos(&read_json(f)?)?, &w.funder)
    } else if let Some(n) = node.as_mut() {
        funding_utxos(&n.utxos(&[p2pk_address(&w.funder, w.net)])?, &w.funder)
    } else {
        vec![]
    };
    v.sort_by_key(|c| std::cmp::Reverse(c.amount));
    Ok(v)
}

/// The script copy `name`: the one the loop's own send of this round wrote (review IR3-2: a send that follows it in the
/// round is chained on it, as on its change), else the folder `--scripts` (a copy's file, `...-script-NAME.json`), or
/// found at the node.
fn script(w: &Watch, lib: &[u8; 32], name: &'static str, node: &mut N) -> R<LibScript> {
    took(w);
    let chained = w.rt.copies.borrow().get(&(*lib, name)).filter(|(r, _)| *r == w.rt.round.get()).map(|(_, c)| c.clone());
    // (Review IR5-1: chained only where needed. Found at the node, a copy that no waiting send of the loop spends is taken
    // first, one of the four `library create` writes, so that a send that loses its race takes no other with it.)
    if node.is_some() && !w.a.has("scripts") {
        let skip: Vec<TransactionOutpoint> = w.rt.spent.borrow().iter().copied().collect();
        if chained.is_some() || !skip.is_empty() {
            if let Some(c) = fresh_copy(w, lib, name, node, &skip) {
                println!("script {name}: the copy at {}:{}, found at the node (none of the loop's waiting sends spends it)", c.op.transaction_id, c.op.index);
                return Ok(c);
            }
        }
    }
    if let Some(c) = chained {
        return Ok(c);
    }
    let mut s = w.a.with_only(&["node", "network"]);
    if let Some(d) = w.a.get("scripts") {
        let want = format!("script-{name}.json");
        let files: Vec<PathBuf> = std::fs::read_dir(d).map_err(|x| format!("--scripts {d}: {x}"))?.flatten().map(|f| f.path()).filter(|p| p.to_string_lossy().ends_with(&want)).collect();
        if files.is_empty() {
            return Err(format!("--scripts {d} holds no copy of {name}"));
        }
        s.set("script", &unspent_file(w, files));
    }
    crate::bilateral_cmds::script_in(&s, lib, name, node, w.net)
}

/// Of the files of copies `files` (of `--scripts DIR`), the newest whose output no send of the loop's own spends while it
/// waits, else the newest (review IR22-2: two sends of a round on two copies, where the folder holds them).
fn unspent_file(w: &Watch, mut files: Vec<PathBuf>) -> String {
    files.sort();
    let spent = w.rt.spent.borrow();
    let free = files.iter().rev().find(|f| crate::files::ObjFile::load(&f.display().to_string()).is_ok_and(|o| !spent.contains(&o.op)));
    free.or(files.last()).map(|f| f.display().to_string()).unwrap_or_default()
}

/// The file of a copy of `name` in `--scripts DIR` that a command the loop runs is given (`--script`): one no send of
/// the loop's own spends (`unspent_file`). None without `--scripts` (the command finds one at the node, none of those
/// the loop's sends spend: `tcmds::found`).
fn script_file(w: &Watch, name: &str) -> Option<String> {
    took(w);
    let d = w.a.get("scripts")?;
    // (Of a source of several scripts, one copy of each: the command takes the one its call runs, by its bytes.)
    let names: Vec<&str> = match kpf_protocol::split::PARTS.iter().filter(|p| p.source == name).map(|p| p.name).collect::<Vec<_>>() {
        v if v.is_empty() => vec![name],
        v => v,
    };
    let of = |name: &str| -> Option<String> {
        let want = format!("script-{name}.json");
        let files: Vec<PathBuf> = std::fs::read_dir(d).ok()?.flatten().map(|f| f.path()).filter(|p| p.to_string_lossy().ends_with(&want)).collect();
        (!files.is_empty()).then(|| unspent_file(w, files))
    };
    let found: Vec<String> = names.into_iter().filter_map(of).collect();
    (!found.is_empty()).then(|| found.join(","))
}

/// The round's record of coins (`ocmds::Ledger`, review IR22-2), open while this lives: the funder's coins of the round
/// (`pool`, as listed, and the change of the loop's sends) that no send of the loop's spends, and what those sends spend.
/// What the commands sent and the loop has not taken is taken when it ends.
struct Ledger<'a>(&'a Watch);

impl<'a> Ledger<'a> {
    fn open(w: &'a Watch, pool: &[KeyUtxo]) -> Ledger<'a> {
        took(w);
        let spent = w.rt.spent.borrow().clone();
        let mut coins: Vec<KeyUtxo> = vec![];
        for c in pool.iter().chain(w.rt.change.borrow().iter()) {
            if !spent.contains(&c.outpoint) && !coins.iter().any(|x| x.outpoint == c.outpoint) {
                coins.push(c.clone());
            }
        }
        crate::ocmds::ledger_open(w.funder, coins, spent);
        Ledger(w)
    }
}

impl Drop for Ledger<'_> {
    fn drop(&mut self) {
        took(self.0);
        crate::ocmds::ledger_close();
    }
}

/// Review IR22-2: what the commands the loop ran sent since it last looked (`ocmds::Ledger`), recorded as the loop's own
/// sends are (`send_with`): their inputs spent, their change offered to the next send, each kept until it lands or
/// leaves the node (`reconcile`).
fn took(w: &Watch) {
    for tx in crate::ocmds::ledger_take() {
        w.rt.spent.borrow_mut().extend(tx.inputs.iter().map(|i| i.previous_outpoint));
        w.rt.change.borrow_mut().extend(change_of_tx(w, &tx));
        w.rt.sent.borrow_mut().push(tx);
    }
}

/// A copy of `name` at the node that neither a send of the loop in `skip` nor, where the node says it, another waiting
/// transaction spends (review IR5-1). `None` where the library holds no such copy at the node this moment.
fn fresh_copy(w: &Watch, lib: &[u8; 32], name: &'static str, node: &mut N, skip: &[TransactionOutpoint]) -> Option<LibScript> {
    let n = node.as_mut()?;
    let at = p2sh_address(tb::code_of(name).ok()?, w.net);
    let taken = n.waiting_spends(std::slice::from_ref(&at)).unwrap_or_default();
    let free: Vec<_> = n.utxos(&[at]).ok()?.into_iter().filter(|u| u.covenant_id.map(|c| c.as_bytes()) == Some(*lib) && !skip.contains(&u.op) && !taken.contains(&format!("{}:{}", u.op.transaction_id, u.op.index))).collect();
    if free.is_empty() {
        return None;
    }
    let u = &free[crate::node::pick(free.len()) % free.len()];
    Some(LibScript { s: name, value: u.amount, id: u.covenant_id, op: u.op, daa: u.daa })
}

/// A copy of `name` for a match of a side behind a reserve (review IR10-1): one that stood `QUIET_DAA` unspent by the
/// DAA `by` (the match's script holds its copy and each take's to it), that no send of the loop's, none of `skip` and,
/// where the node says it, no waiting transaction spends; chosen at random among them, so that no copy is the one every
/// taker builds on. Of the files of `--scripts DIR` the node holds, else found at the node (live run 54, its third
/// finding: every use of a copy writes it again, so the folder's files may all be of copies spent since; the take's is
/// looked for as every other script is). `None` where none is so this moment.
fn quiet_copy(w: &Watch, lib: &[u8; 32], name: &'static str, node: &mut N, by: i64, skip: &[TransactionOutpoint]) -> Option<LibScript> {
    let quiet = kpf_protocol::either::QUIET_DAA;
    let spent: Vec<TransactionOutpoint> = w.rt.spent.borrow().iter().copied().chain(skip.iter().copied()).collect();
    let mut free: Vec<LibScript> = vec![];
    if let Some(d) = w.a.get("scripts") {
        let want = format!("script-{name}.json");
        let mut files: Vec<PathBuf> = std::fs::read_dir(d).ok()?.flatten().map(|f| f.path()).filter(|p| p.to_string_lossy().ends_with(&want)).collect();
        files.sort();
        for f in files {
            if let Ok(Some(c)) = crate::bilateral_cmds::script_file_in(&f.display().to_string(), "scripts", lib, name, node, w.net) {
                if !spent.contains(&c.op) && c.daa as i64 + quiet <= by {
                    free.push(c);
                }
            }
        }
    }
    if free.is_empty() {
        let Some(n) = node.as_mut() else { return None };
        let at = p2sh_address(tb::code_of(name).ok()?, w.net);
        let taken = n.waiting_spends(std::slice::from_ref(&at)).unwrap_or_default();
        free = n.utxos(&[at]).ok()?.into_iter().filter(|u| u.covenant_id.map(|c| c.as_bytes()) == Some(*lib) && !spent.contains(&u.op) && !taken.contains(&format!("{}:{}", u.op.transaction_id, u.op.index)) && u.daa as i64 + quiet <= by).map(|u| LibScript { s: name, value: u.amount, id: u.covenant_id, op: u.op, daa: u.daa }).collect();
    }
    if free.is_empty() {
        return None;
    }
    let i = crate::node::pick(free.len()) % free.len();
    Some(free.swap_remove(i))
}

/// Whether the node refused a send for an input another transaction spent, or one it does not list: the send is built
/// again on other copies at once (review IR10-1), not a quiet later.
fn refused_input(x: &str) -> bool {
    ["already spent by transaction", "is an orphan where orphan is disallowed", "no UTXO", "double spend", "orphan"].iter().any(|t| x.contains(t))
}

/// The arguments the sends of the loop are finished with: the node, the submission, where files go, the fee's flags
/// (and never `--force`: a send the fee's estimate cannot land in time is refused, and alarmed).
fn send_args(w: &Watch) -> Args {
    w.a.with_only(&["node", "network", "submit", "out-dir", "no-save", "fee-rate", "fee-max", "brief"])
}

/// The words a round's line ends with where it is said, not alarmed (decisions 256 and 257 of docs/DESIGN-STAKE-CAP.md):
/// a send left to the loop's own, or to another, waiting at the node, or one whose lock time has not passed; the round
/// prints such a line as it is, and tries the send again in a round soon.
pub(crate) const NOT_ALARM: &str = "(said, not an alarm: decisions 256 and 257 of docs/DESIGN-STAKE-CAP.md)";

/// Decision 256 of docs/DESIGN-STAKE-CAP.md (live run 59, finding 3 (b): a lapse built again each round while the
/// loop's own waited, refused as spent, then as an orphan once it landed, with two alarms each): the input of `tx` that
/// a send of the loop's own spends, waiting at the node or landed and not read yet, where one does. No send of any job
/// is built on it again: said, and tried again once that one has landed and the chain is read, or it left the node.
fn own_held(w: &Watch, tx: &Transaction) -> Option<String> {
    let held = w.rt.held.borrow();
    let landed = w.rt.landed_in.borrow();
    let op = tx.inputs.iter().map(|i| i.previous_outpoint).find(|o| held.contains(o))?;
    let by = w.rt.sent.borrow().iter().find(|t| t.inputs.iter().any(|i| i.previous_outpoint == op)).map(|t| format!(" {}", &t.id().to_string()[..16])).unwrap_or_default();
    let how = if landed.contains(&op) { "that landed, read with the chain in a round soon" } else { "waiting at the node" };
    Some(format!("its input {}:{} is spent by the loop's own transaction{by} {how}: not built again on it {NOT_ALARM}", op.transaction_id, op.index))
}

/// A transaction of the loop signed (bound to a time where it has one) and sent; with `--submit` the files of what it
/// made are written into the folder as well.
fn send(w: &Watch, node: &mut N, title: &str, b: OBuilt, bound: Option<Bound>, lib: &[u8; 32], made: &[Made2]) -> R<OSigned> {
    send_with(w, node, title, b, bound, lib, made, false)
}

/// `send`; `replace`: submitted as a replacement of the waiting transaction it conflicts with (the node's
/// `submitTransactionReplacement`, review IR3-4). What the send spent and wrote is kept for the round's next sends:
/// the funder's coins it spent, its change, the copies it wrote (`Runtime`).
#[allow(clippy::too_many_arguments)]
fn send_with(w: &Watch, node: &mut N, title: &str, b: OBuilt, bound: Option<Bound>, lib: &[u8; 32], made: &[Made2], replace: bool) -> R<OSigned> {
    let mut sa = send_args(w);
    if replace {
        sa.set("replace", "");
    } else if let Some(x) = own_held(w, &b.tx) {
        return Err(x);
    }
    let sg = match bound {
        Some(bd) => sign_bound(&sa, node, b, &w.keys, bd)?,
        None => crate::fees::sign_due(&sa, node, &b, &w.keys)?,
    };
    took(w);
    // (Decision 120: the folder's files of it in its record, written before it is sent.)
    if sa.has("submit") && node.is_some() {
        crate::sending::plan(&sg.tx, &w.dir, crate::bilateral_cmds::bilateral_files(&sg.tx, made, lib, w.net)?);
    }
    if let Err(x) = sent(&sa, title, &sg, w.net, node, lib, made) {
        return Err(refused_aside(w, node, &sg.tx, x));
    }
    // (The round's record holds its spends and change; the loop records it as its own below: review IR22-2.)
    crate::ocmds::ledger_own(&sg.tx.id());
    if sa.has("submit") && node.is_some() {
        write_bilateral(&sg.tx, made, lib, w.net, &w.dir)?;
    }
    let scripts: Vec<(usize, &'static str)> = made.iter().filter_map(|m| match m {
        Made2::Script(i, name) => Some((*i, *name)),
        _ => None,
    }).collect();
    sent_kept(w, &sg, lib, &scripts);
    Ok(sg)
}

/// Review IR3-2: what a send of the loop spent and wrote, kept for the round's next sends: its coins spent, its change,
/// and the copies of `scripts` (each at its output) it wrote.
fn sent_kept(w: &Watch, sg: &OSigned, lib: &[u8; 32], scripts: &[(usize, &'static str)]) {
    let id = sg.tx.id();
    w.rt.spent.borrow_mut().extend(sg.tx.inputs.iter().map(|i| i.previous_outpoint));
    w.rt.change.borrow_mut().extend(change_of(w, sg));
    w.rt.sent.borrow_mut().push(sg.tx.clone());
    let mut wrote = vec![];
    for &(i, name) in scripts {
        let name = kpf_protocol::split::written(&sg.tx, i, name);
        if let Some(o) = sg.tx.outputs.get(i) {
            let c = LibScript { s: name, value: o.value, id: o.covenant.map(|c| c.covenant_id), op: TransactionOutpoint { transaction_id: id, index: i as u32 }, daa: 0 };
            w.rt.copies.borrow_mut().insert((*lib, name), (w.rt.round.get(), c.clone()));
            wrote.push(c);
        }
    }
    w.rt.wrote.borrow_mut().insert(id, wrote);
}

/// A copy of `name` other than the one at `taken` (review IR3-4): of the files of `--scripts DIR`, or found at the node
/// among those no waiting transaction spends. `None` where the library holds no other.
fn other_copy(w: &Watch, lib: &[u8; 32], name: &'static str, node: &mut N, taken: &TransactionOutpoint) -> Option<LibScript> {
    if let Some(d) = w.a.get("scripts") {
        let want = format!("script-{name}.json");
        let mut files: Vec<PathBuf> = std::fs::read_dir(d).ok()?.flatten().map(|f| f.path()).filter(|p| p.to_string_lossy().ends_with(&want)).collect();
        files.sort();
        for f in files {
            if let Ok(Some(c)) = crate::bilateral_cmds::script_file_in(&f.display().to_string(), "scripts", lib, name, node, w.net) {
                if c.op != *taken {
                    return Some(c);
                }
            }
        }
    }
    if node.is_some() {
        return crate::ncmds::copy_at(lib, name, node, w.net, &[*taken]).ok();
    }
    None
}

/// Item 5 of docs/RESEARCH-COMMITTEE-ONCHAIN.md 7.2: what a dispute of the point `pt` of `st` writes in its payload where
/// that point is a price: the hint (the committee, the market and the time whose price the members' posts answer) and the
/// position's legs (`post::dispute_payload`), which a member holds to the statement's own transaction; nothing for a row or
/// an end, which ask no post. `fixed` and `leg_bytes`: the position's fixed part's hash and its legs' bytes.
fn hint_of(fixed: [u8; 32], leg_bytes: Vec<Vec<u8>>, legs: &[kpf_protocol::cross::XLeg], st: &Statement, pt: i64) -> Vec<u8> {
    if !kpf_protocol::post::price_point(st.kind, pt) {
        return vec![];
    }
    let Some(leg) = legs.get((pt / 2 - 1) as usize) else { return vec![] };
    kpf_protocol::post::dispute_payload(&Ask { committee: leg.committee, market: leg.market, t0: st.t0 }, &kpf_protocol::post::Legs { fixed, legs: leg_bytes })
}

/// `hint_of` of a position of 183 bytes.
pub(crate) fn hint_183(on: &Bilateral, st: &Statement, pt: i64) -> Vec<u8> {
    hint_of(on.fixed_hash(), (0..on.legs.len()).map(|i| on.leg_bytes_at(i)).collect(), &on.legs, st, pt)
}

/// `hint_of` of a position of 249 bytes.
pub(crate) fn hint_249(on: &kpf_protocol::either::Either, st: &Statement, pt: i64) -> Vec<u8> {
    hint_of(on.fixed(), (0..on.x.legs.len()).map(|i| on.x.leg_bytes_at(i)).collect(), &on.x.legs, st, pt)
}

/// The dispute of the point `pt` of the statement `obj` sent on `coin`, its object written by `made` (review IR3-4: no
/// wait inside the round). Where the node refuses it because a transaction waiting there spends the copy of
/// `KpfStmtDisputePoint`: the copy that transaction wrote where it is one of the loop's own (chained on it); else another
/// copy where the library holds one; else the same dispute as a replacement of that transaction, at the node's estimate,
/// which outbids a hold at the relay floor. What is refused after that is an error: the round goes on to its next duty,
/// and the dispute is tried again in a round soon.
#[allow(clippy::too_many_arguments)]
fn point_sent(w: &Watch, node: &mut N, lib: &[u8; 32], obj: &OLive<Statement>, said: &[u8], pt: i64, hint: Vec<u8>, coin: &KeyUtxo, made: &dyn Fn(Pointed) -> BilateralObj) -> R<(OSigned, Pointed)> {
    let st = obj.s;
    let by = st.dispute_by(obj.daa as i64);
    let mut replace = false;
    let mut tries = 0;
    let mut s = script(w, lib, "KpfStmtDisputeOpen", node)?;
    loop {
        tries += 1;
        if tries > 4 {
            return Err("the copies of KpfStmtDisputePoint are held by waiting transactions, and its replacement was not taken: tried again in a round soon".into());
        }
        let (b, q) = tb::bilateral_point_asking(lib, obj, said, &s, w.funder, pt, &hint, payer(w, coin)).map_err(e)?;
        println!("dispute: the point {pt}, a bond of {} KAS, by DAA {}{}", fmt_kas(st.bond as i128), by, if replace { ", as a replacement of the waiting transaction that holds the copy" } else { "" });
        match send_with(w, node, "statement dispute", b, Some(Bound::Land(by)), lib, &[Made2::Obj(0, made(q), None), Made2::Script(1, "KpfStmtDisputePoint")], replace) {
            Ok(sg) => return Ok((sg, q)),
            Err(x) if !replace && x.contains("already spent by transaction") => {
                let id = crate::node::spender_named(&x).unwrap_or_default();
                let own = w.rt.wrote.borrow().iter().find(|(t, _)| t.to_string() == id).and_then(|(_, v)| v.iter().find(|c| c.s == "KpfStmtDisputeOpen").cloned());
                if let Some(c) = own.filter(|c| c.op != s.op) {
                    println!("the copy of KpfStmtDisputePoint is taken by the loop's own transaction {}: the dispute goes on the copy it wrote", &id[..id.len().min(16)]);
                    s = c;
                    continue;
                }
                if let Some(c) = other_copy(w, lib, "KpfStmtDisputeOpen", node, &s.op) {
                    println!("the copy of KpfStmtDisputePoint is taken by a transaction waiting at the node ({}): the dispute goes on another copy, {}:{}", &id[..id.len().min(16)], c.op.transaction_id, c.op.index);
                    s = c;
                    // (Another copy taken too: the last try is a replacement.)
                    match tb::bilateral_point_asking(lib, obj, said, &s, w.funder, pt, &hint, payer(w, coin)).map_err(e).and_then(|(b, q)| send_with(w, node, "statement dispute", b, Some(Bound::Land(by)), lib, &[Made2::Obj(0, made(q), None), Made2::Script(1, "KpfStmtDisputePoint")], false).map(|sg| (sg, q))) {
                        Ok(v) => return Ok(v),
                        Err(y) if y.contains("already spent by transaction") => {}
                        Err(y) => return Err(y),
                    }
                }
                println!("the copy of KpfStmtDisputePoint is held by a transaction waiting at the node ({}): the dispute is sent as its replacement, at the node's estimate (review IR3-4); no wait inside the round", &id[..id.len().min(16)]);
                replace = true;
            }
            Err(x) => return Err(x),
        }
    }
}

/// The prices the loop's feed gives a leg's market at the grid time `t0` (3.3, T29-10): its reading of `t0`, else
/// those of the two grid times either side; each held to the leg's limit. None: no log of that market, or no reading.
/// The log is read back to the time before `t0` (decision 242 of docs/DESIGN-STAKE-CAP.md: a lie is charged up to a day
/// after it, and a statement that stands again is judged a dispute and an answer after its time).
fn lines(w: &Watch, market: &[u8; 32], price_max: i64, t0: i64) -> Option<Vec<i64>> {
    let f = log_of(w, market)?;
    let text = std::fs::read_to_string(f).ok()?;
    let grid = crate::reserve_cmds::GRID_DAA;
    let ticks = crate::reserve_cmds::tick_readings_to(&text, t0 - 2 * grid);
    let at: Vec<i64> = ticks.iter().filter(|(t, _, _)| *t == t0).map(|(_, _, p)| *p).collect();
    // (Review T37-5: where the feed has not written `t0` yet, nothing is judged on the reading before it: the times
    // either side serve only once the log has passed `t0` without a reading of it.)
    if at.is_empty() && !ticks.iter().any(|(t, _, _)| *t > t0) {
        return None;
    }
    let v: Vec<i64> = if at.is_empty() { ticks.iter().filter(|(t, _, _)| (*t - t0).abs() == grid).map(|(_, _, p)| *p).collect() } else { at };
    (!v.is_empty()).then(|| v.into_iter().map(|p| p.clamp(0, price_max)).collect())
}

/// The newest grid reading of a market's log (a liquidation's price): its time and price.
fn newest(w: &Watch, market: &[u8; 32]) -> Option<(i64, i64, String)> {
    let f = log_of(w, market)?;
    let text = std::fs::read_to_string(f).ok()?;
    crate::reserve_cmds::tick_readings(&text).into_iter().find(|(t, _, _)| t.rem_euclid(crate::reserve_cmds::GRID_DAA) == 0).map(|(t, _, p)| (t, p, f.clone()))
}

/// Whether a feed that runs (its newest reading of the grid four grid times old at the most) shows no reading of which
/// a statement can still be signed, sent and land: its next one is looked for in a round soon.
fn awaits_reading(w: &Watch, now: i64) -> bool {
    use crate::reserve_cmds::{tick_readings, GRID_DAA};
    let newest = |f: &String| tick_readings(&std::fs::read_to_string(f).ok()?).into_iter().map(|(t, _, _)| t).find(|t| t.rem_euclid(GRID_DAA) == 0);
    w.feeds.iter().filter_map(|(_, f)| newest(f)).any(|t| (GRID_DAA - crate::fees::STATEMENT_MARGIN_DAA + 1..=4 * GRID_DAA).contains(&(now - t)))
}

/// A market's reading of the grid time `t0` itself, held to the leg's limit (review T42-8: an end states no reading of
/// another time). None: no log of that market, or no reading of `t0`.
fn reading_at(w: &Watch, market: &[u8; 32], price_max: i64, t0: i64) -> Option<i64> {
    let f = log_of(w, market)?;
    let text = std::fs::read_to_string(f).ok()?;
    crate::reserve_cmds::tick_readings_to(&text, t0 - crate::reserve_cmds::GRID_DAA).iter().find(|(t, _, _)| *t == t0).map(|(_, _, p)| (*p).clamp(0, price_max))
}

/// A price a leg of `legs` at one grid time (docs/DESIGN-LAYOUT-W3.md 3.2, one price a market; review T42-8 on the 249
/// form, review IR22-1 on the 183): the newest grid reading of leg `k`'s market (leg 1's where `k` is 0 or out of
/// range), and each other market's reading of that same time, each held to its leg's limit; the time first. `Ok(None)`:
/// that market has no reading; `Err` names a market with no reading of that time, which holds the statement back.
fn readings_at(w: &Watch, legs: &[kpf_protocol::cross::XLeg], k: usize) -> R<Option<(i64, Vec<i64>)>> {
    let Some(first) = legs.get(k.wrapping_sub(1)).or(legs.first()) else { return Ok(None) };
    let Some((t0, price, _)) = newest(w, &first.market) else { return Ok(None) };
    let mut v = vec![];
    for l in legs {
        if l.market == first.market {
            v.push(price.clamp(0, l.price_max));
            continue;
        }
        match reading_at(w, &l.market, l.price_max, t0) {
            Some(x) => v.push(x),
            None => return Err(format!("the market {} has no reading of DAA {t0} in its log (--feed-log MARKET=FILE): a statement on a position of several markets waits for one", &to_hex(&l.market)[..16])),
        }
    }
    Ok(Some((t0, v)))
}

/// The first point of `st` on `on` that the loop judges wrong (3.3): an end or a row judged exactly; a price only
/// where it is beyond the tolerance and the margin from every line of the loop's feed of its market at its time.
/// `Err`: why it cannot judge a price (no log, no reading), where nothing exact is wrong.
fn judged(w: &Watch, on: &Bilateral, st: &Statement, tk: &PosWithdraw) -> Result<Option<(i64, String)>, Unjudged> {
    unjudged(unpanicked(|| feed_alone(st, || judged_at(w, on, st, tk))))
}

/// Why the loop holds no verdict of a statement: its judging failed (`failed`: a panic caught, a number of the stater's
/// the model does not count), or a price is not judged yet (no log, no reading), nothing exact being wrong before it.
/// Review IR26-1: a statement whose judging failed is never applied by the loop (it is written among what the round
/// judged wrong, `wrong`), nor disputed (no verdict, no answer: the loop sends no dispute it cannot answer WRONG); it is
/// said in an alarm with its last time to dispute by hand.
#[derive(Clone, Debug)]
pub(crate) struct Unjudged {
    pub(crate) why: String,
    pub(crate) failed: bool,
}

impl std::fmt::Display for Unjudged {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.why)
    }
}

/// A judging's result under `unpanicked`: a panic is `Unjudged` failed (`judging_failed`), a price not judged yet not.
pub(crate) fn unjudged<T>(r: Result<Result<T, String>, String>) -> Result<T, Unjudged> {
    match r {
        Ok(Ok(v)) => Ok(v),
        Ok(Err(why)) => Err(Unjudged { why, failed: false }),
        Err(x) => Err(Unjudged { why: judging_failed(&x), failed: true }),
    }
}

/// What the loop says of a statement whose judging panicked (`unpanicked`).
pub(crate) fn judging_failed(why: &str) -> String {
    format!("its judging failed ({why}): it is not disputed, and the loop never applies it (review IR26-1); it is judged again later")
}

/// Review IR26-1: what the round writes of a statement whose judging failed, among what it judged wrong (`wrong`), so
/// that no keep job applies it; and its alarm, the last time to dispute it by hand.
pub(crate) fn failed_kept(x: &Unjudged, path: &str, st: &Statement, key: String, wrong: &mut HashMap<String, (String, String)>, alarms: &mut Vec<String>) {
    alarms.push(format!("{} ({path}): {x}. Read it, and dispute it by hand by DAA {} (`statement dispute`), or apply it by hand where you judge it right (`statement apply`)", kind_word(st.kind), st.last_dispute()));
    wrong.insert(key, (x.why.clone(), "not disputed: its judging failed, and the loop does not apply it".to_string()));
}

/// Review IR26-5: where the answer `b` would pass a node's standard masses once signed (`tx::STANDARD_MASS_MAX`: its
/// compute, transient or storage mass above it), what it weighs; `None` where it is within them. Signed with the loop's
/// keys and never sent: a padded statement's answer the node would not relay is not disputed for. (Where the loop holds
/// no key it signs with, nothing is known of its masses here, and its send says why.)
fn over_standard(w: &Watch, b: &kpf_protocol::oracle_build::OBuilt) -> Option<String> {
    let sg = b.sign(&w.keys).ok()?;
    (!sg.mass.within_standard()).then(|| format!("passes a node's standard masses (compute {}, transient {}, storage {} grams, of {} each)", sg.mass.compute, sg.mass.transient, sg.mass.storage, kpf_protocol::tx::STANDARD_MASS_MAX))
}

/// Reviews IR24-1 and IR25-2: `f`, the model reading what another key wrote, with any panic of it caught (a number of a
/// peer's the model does not count); `Err` says the panic. A backstop, not a verdict: nothing is disputed, answered or
/// written of what panicked. What is wrapped, so that no round, no start of the loop and no sync of the Indexer stops
/// on a peer's object:
/// - the judging of a statement (`judged`, the three forms) and the end checks of a disputed point's duties: the
///   statement is said in an alarm with its last time to dispute by hand, not disputed, never applied by the loop
///   (review IR26-1: written among what the round judged wrong, `failed_kept`), and judged again a retry later;
/// - the token duties (`token::duties`, review IR26-2) and the option duties (`opt::duties` and those beside it, as
///   the token's since the review line was joined to O2): an alarm, and the duties after them run;
/// - the walk of the chain (`made_of` in `read_chain`, and `token::made_of` and `opt::made_of` beside it): the object
///   spent is said in an alarm and moved aside to `spent/`, read no more;
/// - the Indexer's reading of a spent object (`candidates` in `bsync`): what it made is left unread and said, and the
///   object goes to `spent/` as every spent one;
/// - `statement apply`'s position after: said in a warning, the statement applied as stated, and no file written of
///   it.
pub(crate) fn unpanicked<T>(f: impl FnOnce() -> T) -> Result<T, String> {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)).map_err(|p| {
        let why = p.downcast_ref::<&str>().map(|x| x.to_string()).or_else(|| p.downcast_ref::<String>().cloned()).unwrap_or_else(|| "no message".into());
        format!("a panic: {why}")
    })
}

/// What `judged` says of a wrong point `pt` of `st` (0 the end, 2i - 1 row i), its end answered by neither verdict where
/// `dead` (review IR24-1: its numbers pass 64 bits, so its dispute is answered at the row).
pub(crate) fn wrong_said(pt: i64, dead: bool, form: &str) -> String {
    match (pt, dead) {
        (0, true) => format!("its end is answered by neither verdict (its numbers pass 64 bits) and no row of it is wrong at its own prices{form}: a dispute of it lapses and gives the position back"),
        (0, false) => format!("its end is not the rule's at its own prices{form}"),
        (p, true) => format!("its end is answered by neither verdict (its numbers pass 64 bits): its row {} is not the rule's", (p + 1) / 2),
        (p, false) => format!("its row {} is not the rule's", (p + 1) / 2),
    }
}

fn judged_at(w: &Watch, on: &Bilateral, st: &Statement, tk: &PosWithdraw) -> Result<Option<(i64, String)>, String> {
    let own: Vec<i64> = (0..on.legs.len()).map(|i| tk.rows.get(i).map(|r| r.a).unwrap_or(0)).collect();
    if let Some(pt) = on.wrong_point_at(st.kind, tk, &st.stater_key, &st.outs, st.held, &own, st.t0).filter(|p| *p == 0 || p % 2 == 1) {
        let dead = on.end_judged(st.kind, tk, &st.stater_key, &st.outs, st.held).is_none();
        return Ok(Some((pt, wrong_said(pt, dead, ""))));
    }
    for (i, r) in tk.rows.iter().enumerate() {
        let Some(leg) = on.legs.get(i) else { break };
        // (For whoever states it, as the price answers judge since the exit (docs/DESIGN-EXIT-ONE.md 2.5): a key of side
        // A for A, of B for B, a key of neither side held to the spread on both sides.)
        let up = kpf_protocol::thin::stater_favours_up(&st.stater_key, &on.a_key, &on.b_key, leg);
        // (Item 5: at the committee's price where the loop holds it (a price note, or the members' signed prices),
        // exactly as its citation answers: no feed, no margin.)
        // (Review IR13-11: disputed where nothing the loop holds proves it right: wrong, or proved neither way, a dispute
        // of which lapses and undoes the statement.)
        if let Ok(h) = committee_price(w, leg, st.t0) {
            // (Review IR22-7: an execution of the participant's own ticket, its level its consent, only where proved
            // WRONG; a price proved neither way is not disputed by the side whose ticket it is.)
            let v = h.verdict(leg, r.a, on.t.g_bps, up);
            if v == Some(false) || (v.is_none() && !own_ticket(w, on.key_of(tk.side), on.key_of(3 - tk.side), st)) {
                return Ok(Some((2 * (i as i64 + 1), held_said(r.a, &h, on.t.g_bps, st.t0))));
            }
            continue;
        }
        if log_of(w, &leg.market).is_none() {
            return Err(format!("the market {} has no log of its own (--feed-log MARKET=FILE): its leg is not judged, never by another market's log (no blind dispute)", &to_hex(&leg.market)[..16]));
        }
        let Some(ls) = lines(w, &leg.market, leg.price_max, st.t0) else {
            return Err(format!("the feed of the market {} has no reading at the grid time {} (not written yet, or none either side of it once passed): its price is not judged yet, and is judged again {RETRY_DAA} DAA later (no blind dispute)", &to_hex(&leg.market)[..16], st.t0));
        };
        // (An exit stated by another key than the side's (docs/DESIGN-EXIT-ONE.md 2.5): in its stater's favour beyond the
        // committee's spread and the margin, 26 basis points at testnet, not the most spread a citation carries.)
        let favour = if st.kind == kpf_protocol::bilateral::KIND_POSITION_CLOSE && on.key_of(tk.side) != Some(st.stater_key) { spread_of_exits(w, leg, on.t.g_bps) } else { kpf_protocol::thin::spread_most(on.t.g_bps) };
        if ls.iter().all(|l| beyond_favour(r.a, *l, on.t.g_bps, w.margin_bps, up, favour)) {
            return Ok(Some((2 * (i as i64 + 1), price_said(r.a, &ls, on.t.g_bps, w.margin_bps, up.unwrap_or(ls.first().is_some_and(|l| r.a > *l)), st.t0))));
        }
        band_kept(w, st, &position_id(on), 2 * (i as i64 + 1), r.a, &ls, leg, on.t.g_bps, up);
    }
    Ok(None)
}

/// Review IR22-7: whether `st`, a side's statement (`side` that side's key, `other` the other side's), is an execution of
/// the participant's own ticket: a close or a part (a withdrawal) of a side of the loop's by a key that is not that
/// side's, which only that side's ticket lets another key state (anyone's close of a side behind a called reserve, on the
/// 249 form, is counted with it), and the other side not the loop's too. Its level is the participant's consent: the
/// loop disputes its price only where proved WRONG, not where nothing it holds proves it either way.
fn own_ticket(w: &Watch, side: Option<[u8; 32]>, other: Option<[u8; 32]>, st: &Statement) -> bool {
    use kpf_protocol::bilateral::{KIND_POSITION_CLOSE, KIND_POSITION_WITHDRAW};
    (st.kind == KIND_POSITION_CLOSE || st.kind == KIND_POSITION_WITHDRAW) && side.is_some_and(|k| k != st.stater_key && w.me.contains(&k)) && !other.is_some_and(|k| w.me.contains(&k))
}

/// Review IR22-7: how far apart the members' prices the loop holds of the leg `l`'s market at `t0` are, in basis points of
/// the lower (the widest band of a price note or a quorum window of their signed prices it holds); 0 where it holds none.
/// A stater of no side is proved RIGHT only within the spread of the band's narrow end, a window `2s - (hi - lo)` wide, so
/// the loop's execution of a ticket keeps that much less room past the level (`exit_cmds::executed_at`).
fn band_width_bps(w: &Watch, l: &kpf_protocol::cross::XLeg, t0: i64) -> i64 {
    committee_price(w, l, t0)
        .ok()
        .map(|h| {
            let (lo, hi) = h.band();
            if lo <= 0 {
                0
            } else {
                (((hi - lo).max(0) as i128 * 10_000 + lo as i128 - 1) / lo as i128) as i64
            }
        })
        .unwrap_or(0)
}

/// E5 (docs/DESIGN-IR-CORRECTIONS.md): whether the loop disputes a stated price `a` against its reading `l`. A price
/// answer takes a price within the tolerance `g_bps` of the committee's against the stater, and within the citation's
/// spread in the stater's favour (`up`: a higher price favours it); so the loop disputes a price in the stater's favour
/// beyond the most spread a citation may carry (`thin::spread_most`) and its margin, and one against the stater beyond
/// the tolerance and its margin. The margin covers how far two readers of one grid time part (15.54 basis points).
#[cfg(test)]
pub(crate) fn beyond(a: i64, l: i64, g_bps: i64, margin_bps: i64, up: bool) -> bool {
    beyond_stated(a, l, g_bps, margin_bps, Some(up))
}

/// Judged for whoever states (review IR4-2, `thin::stater_favours_up`; the 183 form too since the exit): `None`, a stater
/// that is neither side's key, is held to the most spread a citation carries on both sides.
pub(crate) fn beyond_stated(a: i64, l: i64, g_bps: i64, margin_bps: i64, up: Option<bool>) -> bool {
    beyond_favour(a, l, g_bps, margin_bps, up, kpf_protocol::thin::spread_most(g_bps))
}

/// `beyond_stated` with the spread `favour_bps` in the stater's favour: of an exit by another key than the side's, the
/// committee's spread the loop knows (docs/DESIGN-EXIT-ONE.md 2.5: 10 and 16, 26 basis points at testnet).
pub(crate) fn beyond_favour(a: i64, l: i64, g_bps: i64, margin_bps: i64, up: Option<bool>, favour_bps: i64) -> bool {
    let favour = a != l && up.is_none_or(|u| (a > l) == u);
    let bound = if favour { favour_bps } else { g_bps } + margin_bps;
    (a as i128 - l as i128).abs() * 10_000 > l as i128 * bound as i128
}

/// E5 and review IR4-3: the price `x` of the leg `l` that the tool's own end of `kind` for `side` states, under the
/// tolerance `g_bps`: its reading moved against its stater by the most spread a citation may carry
/// (`thin::spread_most`, 12 basis points at a tolerance of 50), rounded away from the stater, held to the leg's limit. A
/// price in the stater's favour is answered right only within the citation's spread, one against it within the
/// tolerance: two readers of one grid time part by up to 15.54 basis points, so a reading that far in the stater's
/// favour, moved 12 against it, is 3.5 in its favour, and one that far against it, 27.5 against: both right.
pub(crate) fn shade(x: i64, kind: i64, side: i64, l: &kpf_protocol::cross::XLeg, g_bps: i64) -> i64 {
    shade_up(x, Some(kpf_protocol::thin::favours_up(kind, side, l)), l, g_bps)
}

/// `shade` in the favour `up` (`thin::stater_favours_up` of the 249 form): `None`, a stater that is neither side's key,
/// is judged within the citation's spread on both sides (review IR4-2), so its reading is stated as it is, moved
/// neither way.
pub(crate) fn shade_up(x: i64, up: Option<bool>, l: &kpf_protocol::cross::XLeg, g_bps: i64) -> i64 {
    let s = kpf_protocol::thin::spread_most(g_bps) as i128;
    let y = match up {
        Some(true) => x as i128 * (10_000 - s) / 10_000,
        Some(false) => (x as i128 * (10_000 + s) + 9_999) / 10_000,
        None => x as i128,
    };
    (y.clamp(0, i64::MAX as i128) as i64).clamp(0, l.price_max)
}

/// Why a price is judged wrong, in words.
fn price_said(a: i64, ls: &[i64], g_bps: i64, margin_bps: i64, up: bool, t0: i64) -> String {
    let shown: Vec<String> = ls.iter().map(|l| format!("{} KAS", fmt_kas(*l as i128))).collect();
    let favour = ls.first().is_some_and(|l| a != *l && (a > *l) == up);
    if favour {
        format!("its price {} KAS is beyond the most spread a citation carries and the margin ({} basis points) in its stater's favour, from the feed's {} at its time {t0}", fmt_kas(a as i128), kpf_protocol::thin::spread_most(g_bps) + margin_bps, shown.join(" and "))
    } else {
        format!("its price {} KAS is beyond the tolerance and the margin ({} basis points) from the feed's {} at its time {t0}", fmt_kas(a as i128), g_bps + margin_bps, shown.join(" and "))
    }
}

// ---------------------------------------------------------------- the committee's price the loop holds

/// The committee's price of a leg's market at a grid time as the loop holds it (docs/DESIGN-IR-CORRECTIONS.md, "As
/// built, the tool's open items", item 5): its price, the spread a citation of it carries, and where it is from. With
/// the band (review IR13-11, docs/DESIGN-PRICE-BAND.md 5): the bands of the folder's notes of that time, and the quorum
/// windows of the members' signed prices or posts where the loop holds them, the widest first.
pub(crate) struct Held {
    pub(crate) price: i64,
    pub(crate) spread: i64,
    pub(crate) notes: Vec<(i64, i64)>,
    pub(crate) windows: Vec<kpf_protocol::committee::Attestation>,
    pub(crate) from: String,
}

impl Held {
    /// What the loop can prove of a stated price `a` of the leg `l` (review IR13-11, `thin::price_verdict`): by a note
    /// of its folder or a quorum window of the members' prices, the note it writes. `Some(true)` right, `Some(false)`
    /// wrong (never both: two notes of one time share a member), `None` neither: a dispute of it lapses at `P_PRICE`.
    pub(crate) fn verdict(&self, l: &kpf_protocol::cross::XLeg, a: i64, g_bps: i64, up: Option<bool>) -> Option<bool> {
        let by_note = |v: bool| self.notes.iter().any(|(lo, hi)| kpf_protocol::thin::price_verdict(l, a, *lo, *hi, g_bps, self.spread, up) == Some(v));
        [true, false].into_iter().find(|v| by_note(*v) || kpf_protocol::thin::window_proving(&self.windows, l, a, g_bps, self.spread, up, *v).is_some())
    }

    /// The widest band held: of the widest window, else of the first note.
    pub(crate) fn band(&self) -> (i64, i64) {
        self.windows.first().and_then(|w| w.band()).or_else(|| self.notes.first().copied()).unwrap_or((self.price, self.price))
    }
}

/// What a disputed price is answered for (review IR13-11): the stated price `a`, its favour `up`, the tolerance and the
/// verdict the loop sends; the note cited is one whose band proves it.
#[derive(Clone, Copy)]
pub(crate) struct Want {
    pub(crate) a: i64,
    pub(crate) up: Option<bool>,
    pub(crate) g_bps: i64,
    pub(crate) right: bool,
}

/// A committee's price note of the folder (`price write`'s file, or the loop's own) of `market` at `t0`, of the
/// committee `committee` where one is asked and the file says one, and of the library `lib` where one is asked: its
/// path and its file.
fn note_of(w: &Watch, lib: Option<&[u8; 32]>, market: &[u8; 32], committee: Option<&[u8; 32]>, t0: i64) -> Option<(String, Value)> {
    notes_of(w, lib, market, committee, t0).into_iter().next()
}

/// Every such note of the folder (review IR13-11: two notes of one time are expected, one a verdict), of the band's
/// form (a note's file with its `least` and `most`); a file of a note written before the band is passed over.
fn notes_of(w: &Watch, lib: Option<&[u8; 32]>, market: &[u8; 32], committee: Option<&[u8; 32]>, t0: i64) -> Vec<(String, Value)> {
    let Ok(rd) = std::fs::read_dir(&w.dir) else { return vec![] };
    let mut paths: Vec<String> = rd.flatten().map(|f| f.path().display().to_string()).filter(|p| p.ends_with("-note.json")).collect();
    paths.sort();
    let s = |v: &Value, k: &str| v.get(k).and_then(Value::as_str).map(String::from);
    paths.into_iter().filter_map(|p| {
        let v = read_json(&p).ok()?;
        let fits = s(&v, "kind").as_deref() == Some("price note")
            && crate::ncmds::band_of(&v).is_some()
            && s(&v, "market") == Some(to_hex(market))
            && v.get("t0").and_then(Value::as_i64) == Some(t0)
            && committee.is_none_or(|c| s(&v, "committee").is_none_or(|x| x == to_hex(c)))
            && lib.is_none_or(|l| s(&v, "library") == Some(to_hex(l)));
        fits.then_some((p, v))
    }).collect()
}

/// Whether a note's file proves `want` of its price (its band and spread, `thin::price_verdict`).
fn note_proves(v: &Value, l: &kpf_protocol::cross::XLeg, want: &Want) -> bool {
    let (Some((lo, hi)), Some(spread)) = (crate::ncmds::band_of(v), v.get("spreadBps").and_then(Value::as_i64)) else { return false };
    kpf_protocol::thin::price_verdict(l, want.a, lo, hi, want.g_bps, spread, want.up) == Some(want.right)
}

/// The committee's price note of `market` at `t0` under the library `lib` among the folder's files, if one is there.
fn note_in(w: &Watch, lib: &[u8; 32], market: &[u8; 32], t0: i64) -> Option<String> {
    note_of(w, Some(lib), market, None, t0).map(|(p, _)| p)
}

/// The members' signed prices of `--signed-prices DIR` (what `member run` writes: `price-T0-KEY.json`, those of `t0`
/// read first) of `leg`'s market at `t0`, with the `--epoch-table FILE` of its committee they are attested on; or, where
/// no such folder is given, the members' posts this round read (`posts_pass`). `Err`: why there are none.
fn signed_at(w: &Watch, leg: &kpf_protocol::cross::XLeg, t0: i64, node: &mut N) -> Result<(OLive<kpf_protocol::committee::EpochTable>, Vec<kpf_protocol::committee::SignedPrice>), String> {
    // (Form P: where no folder of signed prices is given, the members' posts this round read: `posts_pass`.)
    let Some(dir) = w.a.get("signed-prices") else {
        return posted_signed(leg, t0);
    };
    let all: Vec<String> = std::fs::read_dir(dir).map_err(|x| format!("--signed-prices {dir}: {x}"))?.flatten().map(|f| f.path().display().to_string()).filter(|p| p.ends_with(".json")).collect();
    let named = format!("price-{t0}-");
    let of_t0: Vec<String> = all.iter().filter(|p| Path::new(p).file_name().and_then(|n| n.to_str()).is_some_and(|n| n.starts_with(&named))).cloned().collect();
    let read = |v: &[String]| -> Vec<kpf_protocol::committee::SignedPrice> { v.iter().filter_map(|p| crate::ccmds::price_from(p, &leg.committee, &leg.market).ok()).filter(|t| t.t0 == t0).collect() };
    let mut signed = read(&of_t0);
    if signed.is_empty() {
        signed = read(&all);
    }
    if signed.is_empty() {
        return Err(format!("no member's signed price of the market {} at DAA {t0} is in --signed-prices {dir}", &to_hex(&leg.market)[..16]));
    }
    let mut table = None;
    for f in w.a.all("epoch-table") {
        let mut b = w.a.with_only(&["node", "network"]);
        b.set("epoch-table", f);
        if let Ok(t) = crate::ccmds::epoch_table_of(&b, "epoch-table", node, w.net) {
            if t.id.map(|h| h.as_bytes()) == Some(leg.committee) {
                table = Some(t);
            }
        }
    }
    let table = table.ok_or("no --epoch-table FILE of the leg's committee: the members' signed prices are attested on it")?;
    Ok((table, signed))
}

/// The quorum windows of the members' prices of `leg`'s market at `t0` (`signed_at`; `Attestation::windows`, the
/// widest first), with their table. `Err`: why there is none.
fn windows_at(w: &Watch, leg: &kpf_protocol::cross::XLeg, t0: i64, node: &mut N) -> Result<(OLive<kpf_protocol::committee::EpochTable>, Vec<kpf_protocol::committee::Attestation>), String> {
    let (table, signed) = signed_at(w, leg, t0, node)?;
    let windows = kpf_protocol::committee::Attestation::windows(&table.s, &leg.committee, &leg.market, t0, &signed);
    if windows.is_empty() {
        let why = kpf_protocol::committee::Attestation::collect(&table.s, &leg.committee, &leg.market, t0, &signed).err().map(|x| x.to_string()).unwrap_or_else(|| "no quorum within the spread of one price".into());
        let wt: i64 = table.s.members.iter().filter(|m| signed.iter().any(|s| s.key == m.key)).map(|m| m.weight).sum();
        return Err(format!("the members' {} of DAA {t0} reach no quorum: {why} (members holding {} KAS signed, a price needs {} KAS)", if w.a.has("signed-prices") { "signed prices" } else { "posts" }, fmt_kas(wt as i128), fmt_kas(table.s.quorum() as i128)));
    }
    Ok((table, windows))
}

thread_local! {
    /// Form P (docs/RESEARCH-COMMITTEE-ONCHAIN.md, section 9): the members' posts this round read, for each disputed
    /// price of the folder (`posts_pass`): the epoch table of its time and the signed prices it takes, or why none.
    static POSTED: RefCell<Vec<Posted>> = const { RefCell::new(vec![]) };
}

/// What `posts_pass` read of one market and time.
#[derive(Clone)]
struct Posted {
    committee: [u8; 32],
    market: [u8; 32],
    t0: i64,
    got: Result<(OLive<kpf_protocol::committee::EpochTable>, Vec<kpf_protocol::committee::SignedPrice>), String>,
}

/// The table and the signed prices the members' posts of `leg`'s market at `t0` make, as this round read them.
fn posted_signed(leg: &kpf_protocol::cross::XLeg, t0: i64) -> Result<(OLive<kpf_protocol::committee::EpochTable>, Vec<kpf_protocol::committee::SignedPrice>), String> {
    let got = POSTED.with(|p| p.borrow().iter().find(|x| x.committee == leg.committee && x.market == leg.market && x.t0 == t0).map(|x| x.got.clone()));
    let (table, signed) = got.ok_or("no committee's price note of the leg's market at its time proves the price either way in the folder, and the members' posts are read only of a disputed price (give --node), or from --signed-prices DIR")??;
    if signed.is_empty() {
        return Err(format!("no member of the epoch table [{}, {}) has posted its price of the market {} at DAA {t0} yet (read from the node: waiting, and in the chain)", table.s.from, table.s.until, &to_hex(&leg.market)[..16]));
    }
    Ok((table, signed))
}

/// The price of row `i` (from 0) of a disputed statement of the folder (review IR13-11): its leg, the price stated, the
/// favour it is judged in and the tolerance. `None`: not one of either form, or no such row.
fn point_price(obj: &BilateralObj, i: usize) -> Option<(kpf_protocol::cross::XLeg, i64, Option<bool>, i64)> {
    let (q, legs, said, keys, g) = match obj {
        BilateralObj::Pointed { q, on, said } => (q, &on.legs, said, (on.a_key, on.b_key), on.t.g_bps),
        BilateralObj::Either(kpf_protocol::either::EitherObj::Pointed { q, on, said, .. }) => (q, &on.x.legs, said, (on.x.a_key, on.x.b_key), on.x.t.g_bps),
        _ => return None,
    };
    let leg = *legs.get(i)?;
    let a = PosWithdraw::read(said)?.rows.get(i)?.a;
    Some((leg, a, kpf_protocol::thin::stater_favours_up(&q.st.stater_key, &keys.0, &keys.1, &leg), g))
}

/// Form P, items 3 and 4 of docs/RESEARCH-COMMITTEE-ONCHAIN.md 7.2: where no `--signed-prices DIR` is given, the
/// members' posts of each price of a statement of the folder disputed at any point within its period (of either form, and of a token
/// statement: `token::disputed_prices`, live run W3) and of no note in the folder, read at the node (`posts::posts_of`:
/// waiting, and in the chain from the price's time on, each asked by its landing, however late the loop began: review
/// IR13, IR13-1), each held to the epoch table of its time (`posts::table_for`: an `--epoch-table FILE`,
/// or a table of the committee followed on chain, `cfollow`, whatever files the loop began with: IR13-2; never the roll
/// that wrote a `--committee FILE`). What a note is written from and a price judged at (`attested`,
/// `committee_price`). Two prices of one key for one market and time among the posts read are proof against it: sent
/// `member forfeit` (`forfeit_pass`). The node is asked only while a price is disputed: the two lists of the members'
/// addresses, the chain's ids from the log, the committee's address, the blocks of the posts. The members read a
/// disputed leg's market from the statement's own transaction, which carries the position's legs (IR13-3): the loop
/// writes none.
///
/// The notes written against the epoch tables of the time are read too, the loop's own and every other writer's
/// (`posts::note_records`: one listing and one list of waiting transactions a table, and the spends back along each
/// copy of it, in the loop's log), and the signed prices their attests carry go to the same pass: a member's two prices
/// of one time are proof wherever they stand, in two posts, a post and a note, or two notes (docs/DESIGN-PRICE-BAND.md,
/// "As built, small"). Where a note of the folder already proves the price, the posts are not read, the notes are.
fn posts_pass(w: &Watch, node: &mut N, pool: &mut Vec<KeyUtxo>, all: &[Entry], now: i64, alarms: &mut Vec<String>) {
    POSTED.with(|p| p.borrow_mut().clear());
    w.rt.post_addrs.borrow_mut().clear();
    if w.a.has("signed-prices") {
        return;
    }
    // (Each disputed price within its period: its time, its leg, and what a note proves of it, `point_price`; of either
    // form, and of a token statement, a futures leg's or the token's own: live run W3.)
    let mut points: Vec<(i64, kpf_protocol::cross::XLeg, Option<(kpf_protocol::cross::XLeg, i64, Option<bool>, i64)>)> = vec![];
    for en in all {
        let (q, legs) = match &en.l.obj {
            BilateralObj::Pointed { q, on, .. } => (q, on.legs.clone()),
            BilateralObj::Either(kpf_protocol::either::EitherObj::Pointed { q, on, .. }) => (q, on.x.legs.clone()),
            _ => continue,
        };
        let Some(landed) = en.l.f.daa else { continue };
        if !kpf_protocol::post::asks_prices(q.st.kind) || landed as i64 + q.lapse_age() <= now {
            continue;
        }
        // (Decision 357: every price of the statement, whichever point is disputed.)
        points.extend(legs.iter().enumerate().map(|(i, leg)| (q.st.t0, *leg, point_price(&en.l.obj, i))));
    }
    points.extend(token::disputed_prices(w, now).into_iter().map(|(t0, leg, a, up, g)| (t0, leg, Some((leg, a, up, g)))));
    // (And of an option statement, a price before its option's day: step O1, `bwatch_option.rs`.)
    points.extend(opt::disputed_prices(w, now).into_iter().map(|(t0, leg, a, up, g)| (t0, leg, Some((leg, a, up, g)))));
    // (The hold, job charge: each lie seen, its members' posts and the notes' attests of its time read, the liars
    // among them charged by `hold::charge_pass`.)
    if w.jobs.contains(&"charge") {
        points.extend(hold::lie_points(w, now).into_iter().map(|(t0, leg)| (t0, leg, None)));
    }
    // (Each with whether a note of the folder already proves its price: the posts are then not read, but the notes on
    // chain are, for two prices of one key.)
    let mut wanted: Vec<(kpf_protocol::cross::XLeg, i64, bool)> = vec![];
    // (Decision 248: the disputed prices, whose members' addresses a loop that listens watches while their posts are
    // owed; a lie seen's are read for its charges alone, and not watched.)
    let owed: Vec<([u8; 32], [u8; 32], i64)> = points.iter().filter(|(_, _, p)| p.is_some()).map(|(t0, l, _)| (l.market, l.committee, *t0)).collect();
    for (t0, leg, price) in points {
        // (Review IR13-11: the posts are read where no note of the folder proves the disputed price either way; two
        // notes of one time are expected, the second written from the window that proves it.)
        let proved = price.is_some_and(|(l, a, up, g)| [true, false].iter().any(|v| notes_of(w, None, &leg.market, Some(&leg.committee), t0).iter().any(|(_, n)| note_proves(n, &l, &Want { a, up, g_bps: g, right: *v }))));
        // (Another point of the same market and time asks the posts where this one's price is not proved.)
        if let Some(k) = wanted.iter().position(|(l, t, _)| l.market == leg.market && l.committee == leg.committee && *t == t0) {
            wanted[k].2 &= proved;
            continue;
        }
        wanted.push((leg, t0, proved));
    }
    // (The committee's silence, decision 181: each statement of no price of the folder that asks no day and that no note
    // of the folder answers.)
    let silent = noprice::posts_wanted(w, all);
    if wanted.is_empty() && silent.is_empty() {
        return;
    }
    // (Without a node the posts are not read: where the loop would answer, it says why, `posted_att`.)
    let Some(n) = node.as_mut() else { return };
    let mut given = vec![];
    for f in w.a.all("epoch-table") {
        let mut b = w.a.with_only(&["network"]);
        b.set("epoch-table", f);
        if let Ok(t) = crate::ccmds::epoch_table_of(&b, "epoch-table", &mut None, w.net) {
            given.push(t);
        }
    }
    let anchors: Vec<_> = w.a.all("committee").iter().filter_map(|f| crate::posts::committee_file(f, w.net)).collect();
    let mut read: Vec<([u8; 32], Vec<kpf_protocol::post::Record>, Option<crate::cfollow::Followed>)> = vec![];
    let mut followed: Vec<([u8; 32], crate::cfollow::Followed)> = vec![];
    // (The committee is followed on chain where a price is owed of its posts; for a price a note proves, the tables given
    // are what the loop holds, and the committee followed by another price of it.)
    for (leg, _, proved) in &wanted {
        if !proved && !followed.iter().any(|(c, _)| *c == leg.committee) {
            let f = crate::cfollow::follow(n, w.net, &w.dir, &leg.committee, &anchors, &given, now.max(0) as u64);
            for s in &f.said {
                println!("{s}");
            }
            followed.push((leg.committee, f));
        }
    }
    for (leg, t0, proved) in wanted {
        let f = followed.iter().find(|(c, _)| *c == leg.committee).map(|(_, f)| f);
        let mut tables = given.clone();
        tables.extend(f.iter().flat_map(|f| f.tables.iter().cloned()));
        let table = if tables.iter().any(|t| t.id.map(|h| h.as_bytes()) == Some(leg.committee)) {
            crate::posts::table_for(&tables, &leg.committee, t0, Some(&mut *n), w.net)
        } else {
            // (`cfollow::follow` reads the transactions of the outputs under the committee's id, the roll that wrote its
            // newest among them: a table is found where the node gives one that serves.)
            Err(format!("no epoch table of the committee {} is given (--epoch-table FILE) nor found on chain (no transaction of the outputs under its id that the node gives wrote one), and no --signed-prices DIR: a member table says whose posts make a price. Give --epoch-table FILE of the time", &to_hex(&leg.committee)[..16]))
        };
        // The records of the posts and the notes of this market and time: two prices of one key among them are proof
        // against it, wherever they stand (a post and a note, or two notes: docs/DESIGN-PRICE-BAND.md, "As built, small").
        let mut records: Vec<kpf_protocol::post::Record> = vec![];
        let got = match (&table, proved) {
            (Ok(table), false) => (|| -> Result<_, String> {
                let keys: Vec<[u8; 32]> = table.s.members.iter().filter(|m| m.taken()).map(|m| m.key).collect();
                if owed.contains(&(leg.market, leg.committee, t0)) {
                    w.rt.post_addrs.borrow_mut().extend(keys.iter().map(|k| p2pk_address(k, w.net)));
                }
                let seen = crate::posts::posts_of(n, w.net, &keys, t0.max(0) as u64)?;
                records = crate::posts::records_of(&seen, &leg.committee);
                let signed = kpf_protocol::post::of_table(&table.s, &leg.committee, &leg.market, t0, &records);
                // (What the folder saw, for `committee show --seen DIR`: the price disputed, and who posted it.)
                crate::posts::seen_line(&w.dir, "disputed.jsonl", json!({ "committee": to_hex(&leg.committee), "market": to_hex(&leg.market), "t0": t0, "daa": t0 }));
                for sp in &signed {
                    crate::posts::seen_line(&w.dir, "posts-seen.jsonl", json!({ "committee": to_hex(&leg.committee), "market": to_hex(&leg.market), "t0": t0, "key": to_hex(&sp.key), "price": sp.price }));
                }
                println!("posts: the market {} at DAA {t0}: {} of the {} member(s) of the epoch table [{}, {}) posted ({} post(s) read: waiting at the node, or in the chain)", &to_hex(&leg.market)[..16], signed.len(), keys.len(), table.s.from, table.s.until, seen.len());
                Ok((table.clone(), signed))
            })(),
            (Ok(table), true) => Ok((table.clone(), vec![])),
            (Err(x), _) => Err(x.clone()),
        };
        if let Err(x) = &got {
            if !proved {
                alarms.push(format!("the members' posts of the market {} at DAA {t0} were not read: {x}", &to_hex(&leg.market)[..16]));
            }
        }
        // (The notes written against the tables that cover the time, the loop's and every other writer's: one listing
        // and one list of waiting transactions a table, and each transaction read once, `posts::note_records`.)
        if let Ok(table) = &table {
            let mut covering: Vec<kpf_protocol::committee::EpochTable> = tables.iter().filter(|t| t.id.map(|h| h.as_bytes()) == Some(leg.committee) && t.s.covers(t0)).map(|t| t.s).collect();
            if !covering.contains(&table.s) {
                covering.push(table.s);
            }
            match crate::posts::note_records(n, w.net, &covering, &leg.committee) {
                Ok(v) => {
                    for r in v.into_iter().filter(|r| r.market == leg.market && r.sp.t0 == t0) {
                        if !records.contains(&r) {
                            records.push(r);
                        }
                    }
                }
                Err(x) if !proved => alarms.push(format!("the notes written against the epoch tables of the market {} at DAA {t0} were not read: {x}", &to_hex(&leg.market)[..16])),
                Err(_) => {}
            }
            match read.iter_mut().find(|(c, _, _)| *c == leg.committee) {
                Some((_, v, _)) => {
                    for r in records {
                        if !v.contains(&r) {
                            v.push(r);
                        }
                    }
                }
                None => read.push((leg.committee, records, f.cloned())),
            }
        }
        if !proved {
            POSTED.with(|p| p.borrow_mut().push(Posted { committee: leg.committee, market: leg.market, t0, got }));
        }
    }
    // (The committee's silence, decision 181: the members' posts of each such statement's market read from its t0 on; the
    // earliest time from t0 at which those of the epoch table of that time reach the quorum is kept, and the loop writes
    // the note that answers the statement from them, `noprice::duties`.)
    for (leg, t0) in silent {
        if !followed.iter().any(|(c, _)| *c == leg.committee) {
            let f = crate::cfollow::follow(n, w.net, &w.dir, &leg.committee, &anchors, &given, now.max(0) as u64);
            for s in &f.said {
                println!("{s}");
            }
            followed.push((leg.committee, f));
        }
        let mut tables = given.clone();
        tables.extend(followed.iter().filter(|(c, _)| *c == leg.committee).flat_map(|(_, f)| f.tables.iter().cloned()));
        let m = &to_hex(&leg.market)[..16];
        match posted_from(n, w.net, &tables, &leg, t0) {
            Ok(Some((t, table, signed))) => {
                println!("posts: the market {m} from DAA {t0} (a statement of no price): {} member(s) of the epoch table [{}, {}) posted DAA {t}, the quorum", signed.len(), table.s.from, table.s.until);
                POSTED.with(|p| p.borrow_mut().push(Posted { committee: leg.committee, market: leg.market, t0: t, got: Ok((table, signed)) }));
            }
            Ok(None) => println!("posts: the market {m} from DAA {t0} (a statement of no price): no time from it at which the members' posts reach the quorum yet"),
            Err(x) => alarms.push(format!("the members' posts of the market {m} from DAA {t0} (a statement of no price) were not read: {x}")),
        }
    }
    for (committee, records, c) in read {
        forfeit_pass(w, node, pool, &committee, &records, now, alarms, c.as_ref());
        hold::charge_pass(w, node, pool, &committee, &records, now, alarms, c.as_ref());
    }
}

/// The members' posts of `leg`'s market from `t0` on, read at the node (decision 181): the earliest time from `t0` at
/// which the posts of the members of the epoch table of that time (`posts::table_for` among `tables`) reach the quorum,
/// with that table and the signed prices it takes. None where no time does yet.
#[allow(clippy::type_complexity)]
fn posted_from(n: &mut crate::node::Node<crate::node::WsTransport>, net: Network, tables: &[OLive<kpf_protocol::committee::EpochTable>], leg: &kpf_protocol::cross::XLeg, t0: i64) -> Result<Option<(i64, OLive<kpf_protocol::committee::EpochTable>, Vec<kpf_protocol::committee::SignedPrice>)>, String> {
    let mut keys: Vec<[u8; 32]> = tables.iter().filter(|t| t.id.map(|h| h.as_bytes()) == Some(leg.committee)).flat_map(|t| t.s.members.iter().filter(|m| m.taken()).map(|m| m.key).collect::<Vec<_>>()).collect();
    keys.sort_unstable();
    keys.dedup();
    if keys.is_empty() {
        return Err(format!("no epoch table of the committee {} is given (--epoch-table FILE) nor found on chain: a member table says whose posts make a price", &to_hex(&leg.committee)[..16]));
    }
    let seen = crate::posts::posts_of(n, net, &keys, t0.max(0) as u64)?;
    let records = crate::posts::records_of(&seen, &leg.committee);
    let mut times: Vec<i64> = records.iter().filter(|r| r.market == leg.market && r.sp.t0 >= t0).map(|r| r.sp.t0).collect();
    times.sort_unstable();
    times.dedup();
    for t in times {
        let Ok(table) = crate::posts::table_for(tables, &leg.committee, t, Some(&mut *n), net) else { continue };
        let signed = kpf_protocol::post::of_table(&table.s, &leg.committee, &leg.market, t, &records);
        if !kpf_protocol::committee::Attestation::windows(&table.s, &leg.committee, &leg.market, t, &signed).is_empty() {
            return Ok(Some((t, table, signed)));
        }
    }
    Ok(None)
}

/// Item 4 of docs/RESEARCH-COMMITTEE-ONCHAIN.md 7.2: two prices of one key for one market and time among the posts and
/// the notes' attests read (`posts_pass`; each signed price once, two identical signatures no proof), proof against it
/// (`KpfCommittee.forfeit`, `KpfExit.forfeit`: anyone, no judge; a stake of the struck family is charged in its exit all
/// the same after it). The two signed prices are written into the folder
/// (`proof-KEY-T0-a.json`, `-b.json`, as `price sign` writes one); the forfeit is sent where the
/// loop holds the committee's file (`--committee FILE`) and the key is a member's, or an unbonding stake's file
/// (`--exit FILE`) of that key; once, a mark in the folder saying it was sent, which ends where the node dropped it
/// (`posts::forfeit_marked`).
#[allow(clippy::too_many_arguments)]
fn forfeit_pass(w: &Watch, node: &mut N, pool: &mut Vec<KeyUtxo>, committee: &[u8; 32], records: &[kpf_protocol::post::Record], now: i64, alarms: &mut Vec<String>, followed: Option<&crate::cfollow::Followed>) {
    for (a, b) in kpf_protocol::post::twice(committee, records) {
        let (pa, pb) = match crate::posts::proof_files(&w.dir, committee, &a, &b) {
            Ok(x) => x,
            Err(x) => {
                alarms.push(format!("two prices of one key read in posts, and their proof not written: {x}"));
                continue;
            }
        };
        let mark = w.dir.join(format!("forfeit-{}-{}.sent", &to_hex(&a.sp.key)[..8], a.sp.t0));
        if crate::posts::forfeit_marked(&mark, node, now, &a.sp.key, followed, &mut |l| alarms.push(l)) {
            continue;
        }
        println!("TWO PRICES: the key {} posted {} and {} KAS for the market {} at DAA {}: proof against it ({}, {})", to_hex(&a.sp.key), fmt_kas(a.sp.price as i128), fmt_kas(b.sp.price as i128), &to_hex(&a.market)[..16], a.sp.t0, pa.display(), pb.display());
        // (Decision 338 of docs/DESIGN-PQ.md: a stake forfeited or slashed before keeps 1 KAS in its exit, which no
        // forfeit takes; it can still be charged there.)
        if followed.is_some_and(|f| f.nothing_to_forfeit(&a.sp.key)) {
            println!("the key {} holds no member, and 1 KAS is left in its exit: nothing more to forfeit", &to_hex(&a.sp.key)[..16]);
            let _ = std::fs::write(&mark, format!("{now}\n"));
            continue;
        }
        let r = (|| -> R<Option<TransactionId>> {
            let coin = coin_of(w, pool)?;
            let rate = crate::ocmds::rate(&w.a)?;
            let built = match crate::posts::forfeit_built(&w.a, node, w.net, committee, &a, &b, &coin, w.funder, rate, now, followed)? {
                Some(x) => x,
                None => return Ok(None),
            };
            let sg = built.sign(&w.keys).map_err(e)?;
            crate::ocmds::finish_signed(&send_args(w), "member forfeit: a key that posted two prices for one time", &sg, w.net, node, w.a.has("submit"))?;
            w.rt.spent.borrow_mut().extend(sg.tx.inputs.iter().map(|i| i.previous_outpoint));
            w.rt.change.borrow_mut().extend(change_of(w, &sg));
            Ok(Some(sg.tx.id()))
        })();
        match r {
            Ok(Some(id)) => crate::posts::mark_sent(&mark, (node.is_some() && w.a.has("submit")).then(|| id.to_string()), now, json!({})),
            Ok(None) => alarms.push(format!("the key {} posted two prices for DAA {}: the proof is {} and {}; give the loop the committee's newest file (--committee FILE) or the stake's (--exit FILE) and it sends the forfeit, or by hand: `kpf member forfeit --committee R.json --signed-price {} --signed-price {} --funder KEY --node URL --submit`", &to_hex(&a.sp.key)[..16], a.sp.t0, pa.display(), pb.display(), pa.display(), pb.display())),
            Err(x) => alarms.push(format!("the forfeit of the key {} (two prices for DAA {}) was not sent: {x}", &to_hex(&a.sp.key)[..16], a.sp.t0)),
        }
    }
}

/// Item 5: the committee's price of `leg`'s market at `t0` that the loop holds, which a citation answers by: a price
/// note of the folder of that market and time (of any library: the price and its spread are the committee's whatever
/// library a note is under), else the members' signed prices of `--signed-prices DIR` attested on `--epoch-table FILE`
/// (the price and spread a note written from them carries). `Err`: why it holds none.
fn committee_price(w: &Watch, leg: &kpf_protocol::cross::XLeg, t0: i64) -> Result<Held, String> {
    // (Decision 254 of docs/DESIGN-STAKE-CAP.md: none while a statement that stands again is judged, `feed_alone`.)
    if FEED_ALONE.with(|c| c.get()) {
        return Err("a statement that stands again is judged at the loop's feed alone (decision 254)".into());
    }
    // (Review IR13-11: the bands of the folder's notes, and the quorum windows of the members' prices where the loop
    // holds them; a price is judged by what any of them proves, `Held::verdict`.)
    let notes = notes_of(w, None, &leg.market, Some(&leg.committee), t0);
    let bands: Vec<(i64, i64)> = notes.iter().filter_map(|(_, v)| crate::ncmds::band_of(v)).collect();
    let held = windows_at(w, leg, t0, &mut None);
    match (held, notes.first()) {
        (Ok((table, windows)), _) => {
            let widest = &windows[0];
            Ok(Held { price: widest.p, spread: table.s.spread_bps, notes: bands, from: format!("{} member(s)' {}, {} quorum window(s)", widest.bits.count_ones(), if w.a.has("signed-prices") { "signed prices" } else { "posts" }, windows.len()), windows })
        }
        (Err(_), Some((p, v))) => {
            let (Some(price), Some(spread)) = (v.get("price").and_then(Value::as_i64), v.get("spreadBps").and_then(Value::as_i64)) else {
                return Err(format!("the price note {p} carries no price or spread"));
            };
            Ok(Held { price, spread, notes: bands, windows: vec![], from: format!("the price note(s) {}", notes.iter().map(|(p, _)| p.as_str()).collect::<Vec<_>>().join(", ")) })
        }
        (Err(x), None) => Err(x),
    }
}

/// The committee's spread the loop knows for `leg` where it holds no price of a time: that of an `--epoch-table FILE` of
/// its committee, else the most a citation may carry (`thin::spread_most`).
fn spread_known(w: &Watch, leg: &kpf_protocol::cross::XLeg, g_bps: i64) -> (i64, &'static str) {
    for f in w.a.all("epoch-table") {
        let mut b = w.a.with_only(&["network"]);
        b.set("epoch-table", f);
        if let Ok(t) = crate::ccmds::epoch_table_of(&b, "epoch-table", &mut None, w.net) {
            if t.id.map(|h| h.as_bytes()) == Some(leg.committee) {
                return (t.s.spread_bps, "the committee's spread");
            }
        }
    }
    (kpf_protocol::thin::spread_most(g_bps), "the most spread a citation carries")
}

/// The spread in the stater's favour at which the loop disputes an exit stated by another key than the side's, where it
/// holds no price of the time (docs/DESIGN-EXIT-ONE.md 2.5; review IR14-7): the committee's, from an `--epoch-table
/// FILE` or a `--committee FILE` of it, else that of the testnet's committee terms; within the most a citation may carry
/// (`thin::spread_most`). With the loop's margin, 26 basis points at the testnet, not 28.
fn spread_of_exits(w: &Watch, leg: &kpf_protocol::cross::XLeg, g_bps: i64) -> i64 {
    let most = kpf_protocol::thin::spread_most(g_bps);
    let (s, which) = spread_known(w, leg, g_bps);
    if which == "the committee's spread" {
        return s;
    }
    for f in w.a.all("committee") {
        if let Some(c) = crate::posts::committee_file(f, w.net) {
            if c.id.map(|h| h.as_bytes()) == Some(leg.committee) {
                return c.s.p.spread_bps.min(most);
            }
        }
    }
    kpf_protocol::committee::CommitteeParams::testnet().spread_bps.min(most)
}

/// Why a price is judged wrong at the committee's price the loop holds, in words.
fn held_said(a: i64, h: &Held, g_bps: i64, t0: i64) -> String {
    let (lo, hi) = h.band();
    format!("its price {} KAS is not the rule's at the committee's band {} to {} KAS of DAA {t0} (spread {} basis points; {}): one-sided, within the tolerance of {g_bps} basis points against its stater and within the spread in its favour, of every price a note includes (review IR13-11)", fmt_kas(a as i128), fmt_kas(lo as i128), fmt_kas(hi as i128), h.spread, h.from)
}

/// Item 5: whether a stated price `a` that the loop does not dispute at its reading `l` (`beyond_stated` is false) is
/// still beyond what a citation takes: in the stater's favour (`up`, as `beyond_stated`) beyond the committee's spread
/// `spread_bps`, or against it beyond the tolerance `g_bps`. Such a price is wrong at the script and stands unless
/// somebody disputes it: the loop's band, where it holds no committee's price of the time.
pub(crate) fn in_band(a: i64, l: i64, g_bps: i64, margin_bps: i64, spread_bps: i64, up: Option<bool>) -> bool {
    let favour = a != l && up.is_none_or(|u| (a > l) == u);
    let lo = if favour { spread_bps } else { g_bps };
    !beyond_stated(a, l, g_bps, margin_bps, up) && (a as i128 - l as i128).abs() * 10_000 > l as i128 * lo as i128
}

/// What the loop says at its start of how it judges a price and when it lapses (items 5, 6, 9 and 14).
fn watch_said(margin_bps: i64, signed: bool) -> String {
    format!("a price is judged at the committee's price of its time where the loop holds it (a price note in DIR, or the members' signed prices of --signed-prices on --epoch-table{}), exactly as its citation answers; where it holds none, at its feed: disputed in the stater's favour beyond the most spread a citation carries and {margin_bps} basis points ({} at a tolerance of 50), against the stater beyond the tolerance and {margin_bps} ({}); an exit stated by another key than the side's, in its stater's favour beyond the committee's spread (an --epoch-table's or a --committee's, else the testnet's terms) and {margin_bps} ({} at the testnet: review IR14-7); a wrong price inside that band is not disputed, and is said. A disputed point nobody answered is lapsed in the round it may be (decision 260 of docs/DESIGN-STAKE-CAP.md). A right point of the other side's that a key not the loop's disputes (its own key, holding off its liquidation) is answered RIGHT, a price by the committee's price note", if signed { "" } else { ": none given" }, kpf_protocol::thin::spread_most(50) + margin_bps, 50 + margin_bps, kpf_protocol::committee::CommitteeParams::testnet().spread_bps + margin_bps)
}

thread_local! {
    /// Item 5: the prices this round judged at the feed that lie in the loop's band (wrong at the script, not disputed),
    /// by the statement's hash: said once a round where nobody disputed them (`band_said`).
    static BAND: RefCell<Vec<(String, String)>> = const { RefCell::new(vec![]) };
    /// Set while a statement that stands again is judged (`feed_alone`): `committee_price` holds none.
    static FEED_ALONE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Decision 254 of docs/DESIGN-STAKE-CAP.md (live run 58, finding 7): `f`, a judging of `st`, at the loop's feed alone
/// where `st` stands again. Its answer RIGHT was proved by the committee's price of its time, so that price, which the
/// loop holds where a note of the time is in its folder or the members' posts of it were read this round (another
/// dispute of the same time waiting for them), proves it right and nothing of a lie: the job freeze, and the round's
/// list of what it judged wrong (no apply of a lie by the loop), ask the feed. In the run, P183c's lie was judged RIGHT at
/// the posts the dispute of P249b at the same time had the loop read, and frozen 189 DAA after its answer, once that
/// dispute was answered; the third lie, alone, 2 DAA after.
pub(crate) fn feed_alone<T>(st: &Statement, f: impl FnOnce() -> T) -> T {
    if !st.stands_again() {
        return f();
    }
    struct Unset;
    impl Drop for Unset {
        fn drop(&mut self) {
            FEED_ALONE.with(|c| c.set(false));
        }
    }
    FEED_ALONE.with(|c| c.set(true));
    let _u = Unset;
    f()
}

/// Item 5: a price of `st` (point `pt`) in the loop's band, kept to be said this round.
#[allow(clippy::too_many_arguments)]
fn band_kept(w: &Watch, st: &Statement, pid: &str, pt: i64, a: i64, ls: &[i64], leg: &kpf_protocol::cross::XLeg, g_bps: i64, up: Option<bool>) {
    let (spread, which) = spread_known(w, leg, g_bps);
    if ls.is_empty() || !ls.iter().all(|l| in_band(a, *l, g_bps, w.margin_bps, spread, up)) {
        return;
    }
    let l = ls[0];
    let favour = a != l && up.is_none_or(|u| (a > l) == u);
    let off = crate::entrance::bp2(((a as i128 - l as i128).abs() * 1_000_000 / l.max(1) as i128) as i64);
    let (lo, hi) = if favour { (spread, kpf_protocol::thin::spread_most(g_bps) + w.margin_bps) } else { (g_bps, g_bps + w.margin_bps) };
    let text = format!("{} of DAA {} on the position {pid}: its price {} KAS (point {pt}) is {off} basis points {} from the feed's {} KAS: beyond {lo} ({}), so a citation would answer it WRONG; but the loop holds no committee's price note of that time and disputes it only beyond {hi} basis points (its band, with --margin-bps {}): it is not disputed, and stands unless somebody disputes it by DAA {} (by hand: `statement dispute --statement FILE --price-note NOTE`). Give the loop the members' signed prices (--signed-prices DIR --epoch-table FILE) to judge it at the committee's price", kind_word(st.kind), st.t0, fmt_kas(a as i128), if favour { "in its stater's favour" } else { "against its stater" }, fmt_kas(l as i128), if favour { which } else { "the tolerance" }, w.margin_bps, st.last_dispute());
    BAND.with(|b| b.borrow_mut().push((to_hex(&st.hash()), text)));
}

/// Item 5: the prices of this round in the loop's band, said once each, but those of a statement that is disputed
/// already (its dispute in the folder) or past its last time to dispute.
fn band_said(all: &[Entry], now: i64, alarms: &mut Vec<String>) {
    let disputed: HashSet<String> = all.iter().filter_map(|en| match &en.l.obj {
        BilateralObj::Pointed { q, .. } | BilateralObj::Either(kpf_protocol::either::EitherObj::Pointed { q, .. }) => Some(to_hex(&q.st.hash())),
        _ => None,
    }).collect();
    let open: HashSet<String> = all.iter().filter_map(|en| match &en.l.obj {
        BilateralObj::Statement { st, .. } | BilateralObj::Either(kpf_protocol::either::EitherObj::Statement { st, .. }) if now < st.last_dispute() => Some(to_hex(&st.hash())),
        _ => None,
    }).collect();
    let mut seen = HashSet::new();
    for (h, text) in BAND.with(|b| std::mem::take(&mut *b.borrow_mut())) {
        if open.contains(&h) && !disputed.contains(&h) && seen.insert(text.clone()) {
            alarms.push(text);
        }
    }
}

/// E1 and item 4, the loop's price writer, of either form: what cites a committee's price note of `leg`'s market at
/// `t0` under the library `lib` whose band proves `want` (review IR13-11). `Ok(Ok(..))`: the folder's note of that
/// market and time that proves it, cited (its transaction in a block: the citation reads the chain block that accepted
/// it, at the node), with a copy of `KpfPriceCite`; `Ok(Err(said))`: no note of the folder proved it, and the loop
/// wrote one this round into its folder from the quorum window of the members' signed prices or posts that proves it
/// (`windows_at`, `thin::window_proving`; a second note of the time where the folder holds one), to be cited in a round
/// once it is in a block. `Err`: why neither, a price no window proves among them.
#[allow(clippy::too_many_arguments)]
fn cited_for(w: &Watch, node: &mut N, pool: &mut Vec<KeyUtxo>, lib: &[u8; 32], leg: &kpf_protocol::cross::XLeg, t0: i64, what: &str, want: Want) -> R<Result<(LibScript, kpf_protocol::thin_build::Cited), String>> {
    if let Some(path) = notes_of(w, Some(lib), &leg.market, None, t0).into_iter().find(|(_, v)| note_proves(v, leg, &want)).map(|(p, _)| p) {
        let Some(n) = node.as_mut() else {
            return Err(format!("the committee's price note {path} is in the folder; its citation reads the chain block that accepted it (give --node)"));
        };
        let (cited, commit) = crate::ncmds::cited_of(&path, n)?;
        kpf_protocol::verify::set_chain_view(vec![(cited.witness.block, commit)]);
        let copy = crate::ncmds::copy_at(lib, "KpfPriceCite", node, w.net, &[])?;
        return Ok(Ok((copy, cited)));
    }
    // No note proves it yet: written from the members' window that does.
    let (table, windows) = windows_at(w, leg, t0, node)?;
    let verdict = |v: bool| if v { "RIGHT" } else { "WRONG" };
    let att = kpf_protocol::thin::window_proving(&windows, leg, want.a, want.g_bps, table.s.spread_bps, want.up, want.right).cloned().ok_or_else(|| match kpf_protocol::thin::windows_verdict(&windows, leg, want.a, want.g_bps, table.s.spread_bps, want.up) {
        Some(v) => format!("no quorum window of the members' prices proves {} {}: they prove it {} (review IR13-11)", what, verdict(want.right), verdict(v)),
        None => format!("no quorum window of the members' prices proves {} either way (its price lies between the band's narrow and wide ends, review IR13-11): unanswered, it lapses at P_PRICE, both bonds back", what),
    })?;
    let (p, said) = note_sent(w, node, pool, lib, &table, &att)?;
    Ok(Err(format!("{said}; its note {} is cited in a round once it is in a block, and the disputed price of {what} answered {} by it", p.display(), verdict(want.right))))
}

/// The committee's price note written by the loop from the quorum window `att` of the members' prices on `table`
/// (`KpfPriceWrite`, paid by the funder) under the library `lib`; its file written to the folder before it lands, to be
/// cited in a round once it is in a block. The file's path, and what it says of the note.
fn note_sent(w: &Watch, node: &mut N, pool: &mut Vec<KeyUtxo>, lib: &[u8; 32], table: &OLive<kpf_protocol::committee::EpochTable>, att: &kpf_protocol::committee::Attestation) -> R<(PathBuf, String)> {
    let s = script(w, lib, "KpfPriceWrite", node)?;
    let coin = coin_of(w, pool)?;
    let (b, nt) = kpf_protocol::thin_build::price_write(lib, &s, (table, att), w.funder, payer(w, &coin)).map_err(e)?;
    let from = match node.as_mut() {
        Some(n) => {
            let mut h = n.dag()?.1;
            for _ in 0..30 {
                let (b, _) = n.block(&h, false)?;
                h = b.get("verboseData").and_then(|v| v.get("selectedParentHash")).and_then(Value::as_str).ok_or("a block without its selected parent")?.to_string();
            }
            h
        }
        None => String::new(),
    };
    let sg = send(w, node, "price write", b, None, lib, &[Made2::Script(1, "KpfPriceWrite")])?;
    let tag: String = sg.tx.id().to_string().chars().take(8).collect();
    let v = crate::ncmds::note_json(lib, &sg.tx.id().to_string(), &from, &nt);
    let p = w.dir.join(format!("{tag}-note.json"));
    write_json(&p, &v)?;
    Ok((p, format!("price write: the committee's price of the market {} at DAA {} is {} KAS (spread {} basis points), its band {} to {} KAS, from {} member(s)' {}", &to_hex(&nt.market)[..16], nt.t0, fmt_kas(nt.price as i128), nt.spread_bps, fmt_kas(nt.lo as i128), fmt_kas(nt.hi as i128), att.bits.count_ones(), if w.a.has("signed-prices") { "signed prices" } else { "posts, read from the chain" })))
}

/// A leg of `committee`'s `market` alone: what the readers of the members' prices and of the notes are asked of.
fn leg_of(committee: &[u8; 32], market: &[u8; 32]) -> kpf_protocol::cross::XLeg {
    kpf_protocol::cross::XLeg { market: *market, committee: *committee, ..kpf_protocol::cross::XLeg::none() }
}

/// The committee's price notes of the folder of `market` and `committee` under the library `lib` of a time at or after
/// `t0` (decision 181), the earliest first: their paths and times.
fn notes_from(w: &Watch, lib: &[u8; 32], market: &[u8; 32], committee: &[u8; 32], t0: i64) -> Vec<(String, i64)> {
    let Ok(rd) = std::fs::read_dir(&w.dir) else { return vec![] };
    let mut v: Vec<(String, i64)> = rd
        .flatten()
        .map(|f| f.path().display().to_string())
        .filter(|p| p.ends_with("-note.json"))
        .filter_map(|p| {
            let n = read_json(&p).ok()?;
            let s = |k: &str| n.get(k).and_then(Value::as_str).map(String::from);
            let t = n.get("t0").and_then(Value::as_i64)?;
            let fits = s("kind").as_deref() == Some("price note") && s("market") == Some(to_hex(market)) && s("committee").is_none_or(|c| c == to_hex(committee)) && s("library") == Some(to_hex(lib)) && t >= t0;
            fits.then_some((p, t))
        })
        .collect();
    v.sort_by(|a, b| (a.1, &a.0).cmp(&(b.1, &b.0)));
    v
}

/// The latest time of a price of `market` and `committee` the loop has seen (decision 183): a price note of the folder
/// (any library), a day note of the folder, a member's post read this round, a member's signed price of `--signed-prices`.
fn price_seen(w: &Watch, market: &[u8; 32], committee: &[u8; 32]) -> Option<i64> {
    let mut seen: Vec<i64> = vec![];
    if let Ok(rd) = std::fs::read_dir(&w.dir) {
        for p in rd.flatten().map(|f| f.path().display().to_string()).filter(|p| p.ends_with(".json")) {
            let Ok(v) = read_json(&p) else { continue };
            let s = |k: &str| v.get(k).and_then(Value::as_str).map(String::from);
            if s("kind").as_deref() == Some("price note") && s("market") == Some(to_hex(market)) && s("committee").is_none_or(|c| c == to_hex(committee)) {
                seen.extend(v.get("t0").and_then(Value::as_i64));
            }
            if v.get("dayNote").is_some() {
                if let Ok((_, n)) = crate::ccmds::day_note_fields(&p) {
                    if n.market == *market && n.committee == *committee {
                        seen.push(n.day);
                    }
                }
            }
        }
    }
    POSTED.with(|p| seen.extend(p.borrow().iter().filter(|x| x.committee == *committee && x.market == *market && x.got.as_ref().is_ok_and(|(_, s)| !s.is_empty())).map(|x| x.t0)));
    if let Some(dir) = w.a.get("signed-prices") {
        if let Ok(rd) = std::fs::read_dir(dir) {
            for p in rd.flatten().map(|f| f.path().display().to_string()).filter(|p| p.ends_with(".json")) {
                if let Ok(sp) = crate::ccmds::price_from(&p, committee, market) {
                    seen.push(sp.t0);
                }
            }
        }
    }
    seen.into_iter().max()
}

/// The earliest time from `t0` at which the members' prices of `leg`'s market the loop holds reach a quorum (decision
/// 181): those of `--signed-prices DIR` on `--epoch-table`, else the posts this round read (`posts_pass`); with the epoch
/// table and its quorum windows, the widest first. `Err`: why none.
#[allow(clippy::type_complexity)]
fn quorum_from(w: &Watch, leg: &kpf_protocol::cross::XLeg, t0: i64, node: &mut N) -> Result<(i64, OLive<kpf_protocol::committee::EpochTable>, Vec<kpf_protocol::committee::Attestation>), String> {
    let mut times: Vec<i64> = match w.a.get("signed-prices") {
        Some(dir) => std::fs::read_dir(dir).map_err(|x| format!("--signed-prices {dir}: {x}"))?.flatten().filter_map(|f| crate::ccmds::price_from(&f.path().display().to_string(), &leg.committee, &leg.market).ok()).map(|sp| sp.t0).filter(|t| *t >= t0).collect(),
        None => POSTED.with(|p| p.borrow().iter().filter(|x| x.committee == leg.committee && x.market == leg.market && x.t0 >= t0).map(|x| x.t0).collect()),
    };
    times.sort_unstable();
    times.dedup();
    let mut why = format!("no member's {} of the market {} at a time from DAA {t0} {}", if w.a.has("signed-prices") { "signed price" } else { "post" }, &to_hex(&leg.market)[..16], if w.a.has("signed-prices") { "is in --signed-prices" } else { "that reaches the quorum was read this round (with --node, the members' posts are read from t0)" });
    for t in times {
        match windows_at(w, leg, t, node) {
            Ok((table, windows)) => return Ok((t, table, windows)),
            Err(x) => why = x,
        }
    }
    Err(why)
}

/// Item 4: a disputed price (the point 2i) of a statement on a position of 183 bytes answered with the committee's price
/// note of the leg's market at the statement's time (`cited_for`: cited, or written first from the members' signed
/// prices), by `KpfBiAnswerPrice` or its twin of a holding fee; sent only where `allow` takes the citation's verdict
/// (RIGHT or WRONG), and RIGHT where `due` says it may land (`right_due`). `Err`: why it is not answered this round.
#[allow(clippy::too_many_arguments)]
fn price_answer_183(w: &Watch, node: &mut N, pool: &mut Vec<KeyUtxo>, en: &Entry, on: &Bilateral, q: &Pointed, tk: &PosWithdraw, allow: &dyn Fn(bool) -> bool, want: Want, due: &mut dyn FnMut() -> bool) -> R<String> {
    let st = q.st;
    let i = (q.point / 2) as usize;
    let leg = *on.legs.get(i.wrapping_sub(1)).ok_or("the point is no leg's price")?;
    let lib = en.l.lib;
    let (copy, cited) = match cited_for(w, node, pool, &lib, &leg, st.t0, &en.path, want)? {
        Ok(c) => c,
        Err(said) => return Ok(said),
    };
    let name = if on.fee_of(i - 1).is_some() { "KpfBiAnswerPriceHoldingFee" } else { "KpfBiAnswerPrice" };
    let s = script(w, &lib, name, node)?;
    let coin = coin_of(w, pool)?;
    let (b, right) = tb::bilateral_answer_price(&lib, &live(&en.l, *q), on, tk, &s, (&copy, &cited), w.funder, payer(w, &coin), None).map_err(e)?;
    if !allow(right) {
        return Err(format!("the committee's price note answers it {}, which is not the loop's to send", if right { "RIGHT" } else { "WRONG" }));
    }
    if right && !due() {
        return Ok(format!("the committee's price note of DAA {} proves the price of {} RIGHT", st.t0, en.path));
    }
    let made = if right { BilateralObj::Statement { on: on.clone(), st: q.stood(), said: tk.said() } } else { BilateralObj::Position(on.clone()) };
    send(w, node, "statement answer", b, Some(Bound::Before(en.l.f.daa.unwrap_or(0) as i64 + q.lapse_age())), &lib, &[Made2::Obj(0, made, None), Made2::Script(1, name), Made2::Script(2, "KpfPriceCite")])?;
    Ok(format!("answer: the price of {} (point {}) by the committee's price note of DAA {}: {}", en.path, q.point, st.t0, if right { "RIGHT: the statement stands again; a quarter of the disputer's bond to the funder" } else { "WRONG: the position again; half the stater's bond to the funder" }))
}

// ---------------------------------------------------------------- the lapse

/// When the loop lapses a disputed point nobody answered: in the round it may (decision 260 of docs/DESIGN-STAKE-CAP.md,
/// live run 59, finding 7: lapses sent 347 and 535 DAA after they could be, at a time of the loop's own drawing within a
/// dispute period, items 6 and 14's rule, which this replaces). Its age `Pointed::lapse_age`: the period, or `P_PRICE`
/// where that is longer. A lapse is had only where nobody answers, which for a price is where no
/// committee's price is had; there the prober's own wrong statement, disputed within seconds by a loop that is up, both
/// bonds back at its lapse, tells the same, sooner, at a time of its choosing, so the drawn time hid nothing, and it held
/// the watched side's position frozen up to a period after a lie failed.
pub fn lapse_from(q: &Pointed, landed: i64) -> i64 {
    landed + q.lapse_age()
}

/// Duty 6's test, and items 6 and 14's: where the participant's own loop liquidates the other side of `x` (holding
/// `held`) at one grid time, a price a market (the newest grid reading of leg 1's market and each other market's reading
/// of that time: `readings_at`; review IR22-1), each row moved against the liquidator by its own leg's direction (E5,
/// review IR22-5: two legs of one market in opposite directions say two prices), its own cooldown passed: the other side,
/// the reading's time and the prices stated, one a leg. `None`: not due, not this loop's, or a market with no reading
/// of that time yet (`liquidate` says it).
fn liquidation_due(w: &Watch, x: &Bilateral, held: i64, now: i64) -> Option<(i64, i64, Vec<i64>)> {
    let mine = [SIDE_A, SIDE_B].into_iter().find(|s| x.key_of(*s).is_some_and(|k| w.me.contains(&k) && w.keys.has(&k)))?;
    let other = 3 - mine;
    let (t0, read) = readings_at(w, &x.legs, 0).ok().flatten()?;
    // (A reading's age is judged in DAA, against the node's present: one older than the max delay states nothing.)
    if now - t0 > x.t.late_daa {
        return None;
    }
    // (E5: each row stated at its reading moved against the liquidator, the stater, by its own leg: `shade`.)
    let prices: Vec<i64> = x.legs.iter().zip(&read).map(|(l, p)| shade(*p, KIND_POSITION_LIQUIDATE, other, l, x.t.g_bps)).collect();
    // (A step where one restores, else the whole: docs/DESIGN-LAYOUT-W3.md 2.1, the tool's `liq_or_step`.)
    if t0 < x.time_of(mine).unwrap_or(0) || !matches!(x.liq_or_step(other, &prices, t0, held), Ok(Some(_))) {
        return None;
    }
    Some((other, t0, prices))
}

/// One round (3.2). `wake`: why a loop that listens runs it, and what it reads again (the chain, the funder's coins,
/// the registry's folder); `None`: everything (a loop that polls). Returns the more times it waits for (a statement
/// whose price the feed has not read yet).
fn round(w: &Watch, node: &mut N, wake: Option<&crate::listen::Wake>) -> R<Vec<u64>> {
    crate::reserve_cmds::picks_anew();
    BAND.with(|b| b.borrow_mut().clear());
    // (What this thread submitted: the process's count is shared by threads, the tests' among them.)
    let submitted = || crate::node::load().requests.get("submitTransaction").copied().unwrap_or(0);
    let sent_before = submitted();
    w.rt.round.set(w.rt.round.get() + 1);
    let mut state = State::read(&w.dir);
    let salt = state.salt();
    let mut alarms: Vec<String> = vec![];
    let mut retry: Vec<u64> = vec![];
    // (Review T37-2: what failed or was not finished this round, and so a round again soon.)
    let mut unfinished: Vec<String> = vec![];
    // (A loop that polls reads the chain every round; one that listens where its event asks it, where a duty is to be
    // tried again, or where the chain's bound passed: the present then is the score notified, asked of nobody.)
    let before = present(w, node)?;
    let read = match wake {
        None => true,
        Some(k) => k.chain || w.rt.reread.get() || chain_due(w, before),
    };
    let mut chain_read = false;
    if node.is_some() && read {
        w.rt.reread.set(false);
        // (Decision 256: what the loop's own landed sends spent is read with the chain now.)
        w.rt.landed_in.borrow_mut().clear();
        match read_chain(w, node, &mut state, &mut alarms, before.max(0) as u64) {
            Ok(Chain::Whole) => {}
            Ok(Chain::Unfinished) => unfinished.push("a watched object's spender is not read yet, or the folder was moved by a reorganization".into()),
            Err(x) => {
                alarms.push(format!("the chain was not read this round: {x}"));
                unfinished.push("the chain was not read".into());
            }
        }
        chain_read = true;
    }
    // (Decision 41: with no node, an object a file of the folder says its landed transaction spent goes to `spent/`;
    // with a node the reading of the chain looks first, and keeps what it read.)
    if node.is_none() {
        spent_by_folder(w, None);
    }
    // (Listening, the score notified after the reading; polling, the one asked before it: one request a round.)
    let now = if wake.is_some() { present(w, node)? } else { before };
    if chain_read {
        w.rt.chain_at.set(Some(now));
    }
    let later = |st: &Statement, retry: &mut Vec<u64>| {
        if now + RETRY_DAA < st.last_dispute() {
            retry.push((now + RETRY_DAA) as u64);
        }
    };
    // (Review IR5-1: where the loop's own sends stand, before anything is sent this round: one that landed is done with;
    // one that left the node and cannot land gives back what it took, with every send chained on it.)
    let kept: HashSet<TransactionId> = state.unwaited.iter().filter_map(crate::ocmds::Unwaited::from_json).map(|u| u.tx.id()).collect();
    if let Err(x) = reconcile(w, node, &kept) {
        alarms.push(format!("the loop's own sends were not looked at this round (review IR5-1): {x}"));
        unfinished.push("the loop's own sends not looked at".into());
    }
    // ---- 0: the loop's own statements sent and not waited for (review T36-3): landed, gone, or past their time and
    // killed; one still in its time is looked at again after it.
    if node.is_some() && !state.unwaited.is_empty() {
        let mut keep = vec![];
        for v in std::mem::take(&mut state.unwaited) {
            let Some(u) = crate::ocmds::Unwaited::from_json(&v) else {
                alarms.push("a statement the loop sent is kept in its state in a form not read: look at it by hand (`statement kill`)".into());
                continue;
            };
            // (Review IR5-1: one that left the node unlanded is never sent again unchanged: its duty builds it anew this
            // round, on a coin and a copy that stand, while its time lasts.)
            if w.rt.given_back.borrow().contains(&u.tx.id()) {
                println!("not sent again: the loop's transaction {} left the node and cannot land (one it was chained on left); its duty builds it anew while its time lasts (review IR5-1)", u.tx.id());
                continue;
            }
            let Some(n) = node.as_mut() else { break };
            match crate::ocmds::look_unwaited(n, &u) {
                Ok(crate::ocmds::Stands::Landed) => println!("landed: the loop's statement {} stands", u.tx.id()),
                Ok(crate::ocmds::Stands::Gone) => {
                    let back = forget(w, &[u.tx.id()]);
                    println!("{}", crate::ocmds::gone_said(&u));
                    if back.len() > 1 {
                        println!("given back with it: {} send(s) of the loop chained on it (review IR5-1); their duties build them anew while their time lasts", back.len() - 1);
                    }
                }
                Ok(crate::ocmds::Stands::Waiting) if now > u.deadline => match crate::ocmds::kill_late(&send_args(w), node, &u, &w.keys, w.net) {
                    Ok(true) => {}
                    // (Review T37-13: its coin is of a transaction not in a block yet: kept, and looked at again.)
                    Ok(false) => {
                        unfinished.push(format!("the kill of {} waits for its coin's transaction", u.tx.id()));
                        keep.push(v);
                    }
                    Err(x) => {
                        alarms.push(format!("the loop's statement {} has not landed by DAA {} and its kill was not sent: {x}. Kill it by hand: `kpf statement kill --statement FILE --funder KEY --node URL --submit`", u.tx.id(), u.deadline));
                        keep.push(v);
                    }
                },
                Ok(crate::ocmds::Stands::Waiting) => {
                    // (Review T37-6: one the node holds no more, dropped or never kept, is sent again while its time lasts;
                    // one the node holds is left as it is. Review IR3-3: sent again only where the node's estimate says
                    // its fee lands it by its last time, the bound of its first send; where not, it is killed, so that
                    // it does not land late and lose its bond to a dismissal. Review IR3-4: one the node holds that its
                    // fee does not land in time is replaced at the node's estimate.)
                    let id = u.tx.id().to_string();
                    let lands = crate::fees::priced(&send_args(w), n, Bound::Land(u.deadline)).map(|p| p.rate <= u.rate);
                    match n.waiting(&id) {
                        Ok(true) if matches!(lands, Ok(false)) => {
                            match replace_stuck(w, node, &u, now) {
                                Ok(next) => {
                                    println!("replaced: the loop's dispute {id} waited at a fee that the node's estimate does not land by DAA {}; sent again at the estimate as its replacement (review IR3-4)", u.deadline);
                                    retry.push((now + RETRY_DAA) as u64);
                                    keep.push(next.to_json());
                                    continue;
                                }
                                Err(x) => alarms.push(format!("the loop's dispute {id} waits at a fee the node's estimate does not land by DAA {} and was not replaced: {x}", u.deadline)),
                            }
                        }
                        Ok(true) => {}
                        Ok(false) if !matches!(lands, Ok(true)) => match crate::ocmds::kill_late(&send_args(w), node, &u, &w.keys, w.net) {
                            Ok(_) => println!("killed: the loop's transaction {id} is no more at the node, and at its fee it would not land by DAA {}: not sent again, so that it does not land late (review IR3-3)", u.deadline),
                            Err(x) => alarms.push(format!("the loop's transaction {id} is no more at the node, would not land by DAA {} at its fee, and its kill was not sent: {x}", u.deadline)),
                        },
                        Ok(false) => match n.submit(&kpf_protocol::tx::rpc_json(&u.tx)) {
                            Ok(_) => {
                                println!("sent again: the loop's transaction {id} is no more among the node's waiting transactions and has not landed (review T37-6)");
                                retry.push((now + RETRY_DAA) as u64);
                            }
                            // (Review IR5-1: it spends what another transaction took, or what never stood: it cannot land
                            // as it is. It gives back what it took and is built anew by its duty this round.)
                            Err(x) if x.contains("already spent by transaction") || x.contains("orphan") => {
                                forget(w, &[u.tx.id()]);
                                println!("not sent again: the loop's transaction {id} spends what another transaction took or what never stood ({x}); its duty builds it anew while its time lasts (review IR5-1)");
                                continue;
                            }
                            Err(x) if x.contains("already") => {}
                            Err(x) => {
                                alarms.push(format!("the loop's transaction {id} is no more at the node and was not sent again: {x}"));
                                unfinished.push(format!("{id} not sent again"));
                            }
                        },
                        Err(x) => alarms.push(format!("the node did not say whether it holds the loop's transaction {id}: {x}")),
                    }
                    retry.push((u.deadline + 1) as u64);
                    keep.push(v);
                }
                Err(x) => {
                    alarms.push(format!("the loop's statement {} was not looked at: {x}", u.tx.id()));
                    retry.push((u.deadline + 1) as u64);
                    keep.push(v);
                }
            }
        }
        state.unwaited = keep;
    }
    let (all, unread) = folder(w);
    // (Decision 256 of docs/DESIGN-STAKE-CAP.md, live run 59, finding 3 (b): an object a send of the loop's own spends,
    // waiting at the node or landed and not read yet, is built on by no duty of this round (a lapse was built again each
    // round while its own waited, refused as spent, then as an orphan once it landed). Said in a plain line; its
    // verdicts are kept (`held`), and the round after that send lands and the chain is read, it is gone or back.)
    // (What the sends of earlier rounds hold, kept for the round's sends, `own_held`: a send of this round that spends what
    // another of this round spent is the node's to refuse, as built.)
    *w.rt.held.borrow_mut() = w.rt.spent.borrow().iter().chain(w.rt.landed_in.borrow().iter()).copied().collect();
    let (all, held): (Vec<Entry>, Vec<Entry>) = {
        let own = w.rt.held.borrow();
        all.into_iter().partition(|en| !own.contains(&en.l.f.op))
    };
    for en in &held {
        println!("{} is spent by the loop's own transaction{}: no duty builds on it this round (decision 256 of docs/DESIGN-STAKE-CAP.md)", en.path, if w.rt.landed_in.borrow().contains(&en.l.f.op) { " that landed, read with the chain in a round soon" } else { " waiting at the node" });
        // (Review T36-2: the loop's own void of a late statement that does not land is counted each round it waits, and
        // said after `VOID_ROUNDS`, as when it was sent again each round.)
        if let BilateralObj::Statement { st, .. } = &en.l.obj {
            let h = to_hex(&st.hash());
            if let Some(v) = state.voided.iter_mut().find(|(x, _, _)| *x == h) {
                v.2 += 1;
                if v.2 >= VOID_ROUNDS {
                    alarms.push(format!("the void of {} was first sent at DAA {} and has not landed in {} rounds: the late statement holds the position (no liquidation, close, withdrawal or deposit of it until it is ended); the loop's own void waits at the node (decision 256 of docs/DESIGN-STAKE-CAP.md: not built again while it waits; sent again where it leaves the node). Where it never lands: `statement void --statement FILE --fee-rate N` from another funder", en.path, v.1, v.2));
                }
            }
        }
    }
    // (Review T35-4: a log of no market said serves the folder's one market; with several it serves none, and a market
    // with no log of its own is said.)
    let ms = folder_markets(w);
    let unlabelled = w.feeds.iter().any(|(m, _)| m.is_none());
    w.one_market.set(ms.len() <= 1);
    if unlabelled {
        unlabelled_serves(w, &mut state.served, &ms, &mut alarms);
    }
    if w.jobs.contains(&"watch") {
        for m in &ms {
            if log_of(w, m).is_none() {
                alarms.push(format!("the market {} has no log (--feed-log MARKET=FILE): the legs of it are not judged, and a lie on them stands unless disputed by hand", &to_hex(m)[..16]));
            }
        }
    }
    // (The review line's alarm of every token object, "which the loop does not watch (step T1)", is not said: since the
    // loop's token duties (`bwatch_token.rs`) the loop watches them. Its jobs merge, net, sort and exit still take none.)
    for u in &unread {
        alarms.push(format!("a file of the folder is not read: {u}. A position the loop cannot read is not disputed blind (3.1): rebuild it from your folder, or (a broken position: a lie applied undisputed) move to a new key, place nothing more from that key, and end it by `position close --both` (T29-9, T32-7)"));
    }
    // (Decision 246 of docs/DESIGN-STAKE-CAP.md, live run 57: an answer right stopped the position's id, the two keys and
    // the terms, for good; every new position of them was born stopped, and a lie on it stood undisputed. Nothing is
    // stopped now; a state that held such stops drops them, said once.)
    if state.stopped_before > 0 {
        println!("the loop's state held {} position(s) stopped by an answer right, as before decision 246 of docs/DESIGN-STAKE-CAP.md: dropped. Nothing is stopped now: the loop disputes every statement it judges wrong", state.stopped_before);
        state.stopped_before = 0;
    }
    if let Some(r) = &w.resumed {
        let had = state.answered.len();
        state.answered.retain(|m| m.position != *r);
        if had > state.answered.len() || w.rt.round.get() <= 1 {
            println!("--resume: nothing is stopped since decision 246 of docs/DESIGN-STAKE-CAP.md (an answer right is marked by its statement and stops no dispute); the answers right of the position {r} are said no more, and it is disputed at a margin of {} basis points", w.margin_bps);
        }
    }
    // (Listed again where they changed, or where the last round sent something; else as the last round left them.)
    let cached = w.pool.borrow().clone().filter(|_| wake.is_some_and(|k| !k.coins));
    let mut pool = match cached {
        Some(p) => p,
        None => coins(w, node)?,
    };
    let listed = pool.clone();
    // (Review IR3-2: a coin a send of the loop spent is not taken again while the node lists it; once it lists it no
    // more, it is forgotten. The change those sends wrote is taken first, until the node lists it as a coin.)
    // (Review IR5-1: with a node, a coin is spent while a send of the loop that waits there spends it, and a change is
    // offered while the send that writes it waits there: `reconcile` keeps them so.)
    {
        let mut spent = w.rt.spent.borrow_mut();
        if node.is_none() {
            spent.retain(|o| listed.iter().any(|c| c.outpoint == *o));
        }
        w.rt.change.borrow_mut().retain(|c| !spent.contains(&c.outpoint) && !listed.iter().any(|l| l.outpoint == c.outpoint));
    }
    // (E2: where --bond-max is not said, the largest bond a statement on what the loop watches can carry; a token
    // position's among them.)
    let mut bonds = bonds_of(w, &all);
    bonds.extend(token::bonds(w));
    bonds.extend(opt::bonds(w));
    if !w.bond_said {
        // (Review IR5-3: the default is counted from the positions the loop watches, never from a statement's own bond,
        // and said where it changes.)
        let b = bonds.iter().map(|(_, b)| *b).max().unwrap_or(0);
        w.bond_max.set(b);
        if w.jobs.contains(&"watch") && w.rt.bound_said.get() != Some(b) {
            w.rt.bound_said.set(Some(b));
            println!("--bond-max not given: the loop posts a price point's dispute up to {} KAS, the largest bond a statement on the positions it watches can carry (each reserve behind a side at what its file in the folder holds, else the position's pot; a statement's own bond is not counted: review IR5-3); an end or a row is disputed whatever its bond (review IR3-6)", fmt_kas(b as i128));
        }
    } else if w.jobs.contains(&"watch") {
        // (Review IR3-6: said when the position is learnt, before any statement on it.)
        for (p, b) in bonds.iter().filter(|(_, b)| *b > w.bond_max.get()) {
            alarms.push(format!("{p}: a statement on it may carry a bond of {} KAS (anyone's merge adds the bonds of two positions), above --bond-max {} KAS: an end or a row on it is disputed whatever its bond, a price point above --bond-max is not (raise --bond-max, or dispute by hand)", fmt_kas(*b as i128), fmt_kas(w.bond_max.get() as i128)));
        }
    }
    // (Review IR3-2: lies that land on every watched position at once each ask a dispute's bond; one coin serves them
    // all in a round, each dispute on the change of the one before, as far as the funder holds them.)
    let holds: i64 = pool.iter().chain(w.rt.change.borrow().iter()).filter(|c| !w.rt.spent.borrow().contains(&c.outpoint)).map(|c| c.amount as i64).sum();
    let need: i64 = bonds.iter().map(|(_, b)| b.saturating_add(DISPUTE_FEES)).fold(0i64, |s, b| s.saturating_add(b));
    if w.jobs.contains(&"watch") && !bonds.is_empty() && holds < need {
        alarms.push(format!("the funder holds {} KAS, and a lie landing on each of the {} watched position(s) at once asks {} KAS of disputes' bonds and fees: the disputes beyond what it holds wait for its coins (give the funder more)", fmt_kas(holds as i128), bonds.len(), fmt_kas(need as i128)));
    }
    // (`--coins N`: N coins each of a bond and fees, so that N disputes of one round go each on its own coin, none
    // waiting for another's change: 3.2, 1.)
    if let Some(want) = w.a.get("coins").and_then(|c| c.parse::<usize>().ok()) {
        let each = w.bond_max.get() + 100_000_000;
        let have = pool.iter().filter(|c| c.amount as i64 >= each).count();
        if have < want {
            let line = format!("the funder holds {have} coin(s) of {} KAS or more, and --coins {want} asks {want}: a dispute each, on its own coin", fmt_kas(each as i128));
            if w.a.has("submit") && node.is_some() && pool.iter().map(|c| c.amount as i64).sum::<i64>() > each * want as i64 {
                println!("{line}: the funder's coins are split (`key coins --count {want} --each {}`)", fmt_kas(each as i128));
                let mut b = w.a.with_only(&["funder", "node", "network", "submit", "out-dir", "no-save", "fee-rate"]);
                b.command = "key coins".into();
                b.set("count", &want.to_string());
                b.set("each", &format!("{each}s"));
                if let Err(x) = crate::xcmds::coins_cmd(&b) {
                    alarms.push(format!("{line}; the split was not sent: {x}"));
                }
            } else {
                alarms.push(format!("{line} (`kpf key coins --count {want} --each {} --funder KEY --node URL --submit`)", fmt_kas(each as i128)));
            }
        }
    }
    // (Review IR22-2: the round's record of coins, which the jobs that run as commands fund themselves from, one coin each,
    // and record what they send in; closed when the round ends, however it ends.)
    // (What the loop's statements and outs kept from earlier rounds spend while they wait, of a loop started again too:
    // no send of this round takes it.)
    {
        let mut spent = w.rt.spent.borrow_mut();
        for u in state.unwaited.iter().filter_map(crate::ocmds::Unwaited::from_json) {
            spent.extend(u.tx.inputs.iter().map(|i| i.previous_outpoint));
        }
        for o in state.outs.iter().filter_map(crate::sort_cmds::OutSent::from_json) {
            spent.extend(o.tx.inputs.iter().map(|i| i.previous_outpoint));
        }
    }
    let _ledger = Ledger::open(w, &pool);
    // (Review IR3-2: the statements whose bonds are the largest first: with E2 a bond grows with what a lie asks.)
    let mut watched: Vec<&Entry> = all.iter().filter(|en| position_of(&en.l.obj).is_some_and(|x| ours(w, x))).collect();
    watched.sort_by_key(|en| std::cmp::Reverse(match &en.l.obj {
        BilateralObj::Statement { st, .. } => st.bond,
        _ => 0,
    }));
    println!("{} object(s) of the watched keys in {}, at DAA {now}; {} coin(s) of the funder", watched.len(), w.dir.display(), pool.len());
    // (Form P: the members' posts of the folder's disputed prices, read at the node: `posts_pass`.)
    posts_pass(w, node, &mut pool, &all, now, &mut alarms);
    // (The loop's disputes seen landed: review IR3-3.)
    for en in &all {
        let (q, landed) = match (&en.l.obj, en.l.f.daa) {
            (BilateralObj::Pointed { q, .. }, Some(d)) | (BilateralObj::Either(kpf_protocol::either::EitherObj::Pointed { q, .. }), Some(d)) => (q, d as i64),
            _ => continue,
        };
        let again = dispute_key(&q.st);
        if q.disputer == w.funder && state.disputed.iter().any(|(a, _, _)| *a == again) && !state.landings.iter().any(|(a, _)| *a == again) {
            state.landings.push((again, if q.late(landed as u64) { landed - q.st.last_dispute() } else { 0 }));
        }
    }
    // (A statement the loop disputed stands again, by a right answer. Review IR3-3: a dispute that landed after the last
    // time to dispute is dismissed into the very object a right answer writes; that is an alarm. Which wrote it is read
    // from what made the statement's file (the copies its transaction spent: a dismiss spends KpfStmtDisputePoint, an
    // answer an answer's script), else from the dispute's landing the loop saw; where neither is known, it is said.
    // Decision 246 of docs/DESIGN-STAKE-CAP.md (live run 57): an answer right is marked by the statement that stands
    // again and stops nothing; the position, and every position of the same keys and terms, is disputed on.)
    for en in &all {
        let (st, legs) = match &en.l.obj {
            BilateralObj::Statement { on, st, .. } if ours(w, on) => (st, &on.legs),
            BilateralObj::Either(kpf_protocol::either::EitherObj::Statement { on, st, .. }) if ours(w, &on.x) => (st, &on.x.legs),
            _ => continue,
        };
        let (h, stood) = (dispute_key(st), to_hex(&st.hash()));
        let Some((_, p, k)) = state.disputed.iter().find(|(a, _, _)| *a == h).cloned() else { continue };
        let by: Vec<String> = en.l.v.get("by").and_then(Value::as_array).map(|v| v.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default();
        let past = state.landings.iter().find(|(a, _)| *a == h).map(|(_, d)| *d);
        let dismissed = by.iter().any(|n| n == "KpfStmtDisputeDismiss") || (by.is_empty() && past.is_some_and(|d| d > 0));
        let answered = by.iter().any(|n| n.contains("Answer")) || (by.is_empty() && past.is_some_and(|d| d <= 0));
        if dismissed {
            alarms.push(format!("your dispute of point {k} of the statement that stands again in {} landed after the last time to dispute and was dismissed: its bond is lost, half of it to the stater (review IR3-3). The position is watched on: this says nothing of the loop's feed", en.path));
        } else if answered {
            mark_answered(&mut state, Answered { again: stood, form: String::new(), position: p.clone(), point: k, t0: st.t0, market: point_market(legs, k), until: now + hold::LIE_DAA, alarmed: false, quiet: 0 });
        } else {
            alarms.push(format!("the statement you disputed (point {k}) stands again in {}: answered right (a bond lost) or dismissed (your dispute landed late); the folder does not say which. The position is watched on; read the transaction that wrote it", en.path));
        }
        state.disputed.retain(|(a, _, _)| *a != h);
        state.landings.retain(|(a, _)| *a != h);
    }
    // (Decision 246: an answer right is said until its statement leaves the folder (applied, or voided beside a record;
    // a frozen statement holds it), a verdict of its lie, or a day.)
    let stands: HashSet<String> = all.iter().filter_map(|en| en.l.obj.stated().copied().or_else(|| en.l.obj.frozen().map(|f| f.st)).map(|st| to_hex(&st.hash()))).collect();
    answered_kept(w, &mut state, "", now, &stands, &mut alarms);
    let mut periods = vec![];
    for en in &watched {
        let x = position_of(&en.l.obj).expect("a position");
        periods.push(x.dispute_period);
        if let BilateralObj::Statement { st, .. } = &en.l.obj {
            let h = to_hex(&st.hash());
            if node.is_some() && state.known.insert(h) {
                if let Some(d) = en.l.f.daa {
                    state.seen.push((now - d as i64).max(0) as f64 / DAA_PER_SECOND as f64);
                }
            }
        }
    }
    let watch = w.jobs.contains(&"watch");
    let keep = w.jobs.contains(&"keep");
    // (Review T35-9: what the round judged WRONG, by the statement's hash, and what was done of it. Duty 5 applies none
    // of these.)
    let mut wrong: HashMap<String, (String, String)> = HashMap::new();
    let disputing: HashSet<TransactionOutpoint> = state.unwaited.iter().filter_map(crate::ocmds::Unwaited::from_json).filter_map(|u| u.on.map(|(_, o)| o)).collect();
    // ---- 1, 3: the other side's wrong statements disputed, each on its own coin, the answer chained on it.
    if watch {
        for en in &watched {
            let BilateralObj::Statement { on, st, said } = &en.l.obj else { continue };
            // (The loop's own, its funder's and its own key of no side's among them (review IR22-3), is not judged.)
            if (w.me.contains(&st.stater_key) && !guards_other(&w.me, w.funder, &on.a_key, &on.b_key, &st.stater_key)) || loop_key(w, &st.stater_key) {
                continue;
            }
            let Some(tk) = PosWithdraw::read(said) else { continue };
            let Some(landed) = en.l.f.daa else {
                alarms.push(format!("a statement on your position has no landing in its file ({}): give --node, or its DAA", en.path));
                continue;
            };
            if !st.in_time(landed) {
                continue;
            }
            // (A dispute of it the loop sent is looked at, and killed past its time: none sent again on its coin.)
            if disputing.contains(&en.l.f.op) {
                println!("{}: its dispute was sent and is looked at each round until it lands or its last time passes", en.path);
                continue;
            }
            let (pt, why) = match judged(w, on, st, &tk) {
                Ok(Some(v)) => v,
                Ok(None) => continue,
                // (Review IR26-1: a statement whose judging failed is never applied by the loop: written among what the
                // round judged wrong, and said with its last time to dispute it by hand.)
                Err(x) if x.failed => {
                    failed_kept(&x, &en.path, st, to_hex(&st.hash()), &mut wrong, &mut alarms);
                    later(st, &mut retry);
                    continue;
                }
                Err(x) => {
                    alarms.push(format!("{} on your position ({}): {x}", kind_word(st.kind), en.path));
                    later(st, &mut retry);
                    continue;
                }
            };
            println!("WRONG: {} by side {} of DAA {}: {why} (point {pt})", kind_word(st.kind), side_word(stater_of(st.kind, tk.side)), st.t0);
            let judged = format!("{why} (point {pt})");
            let key = to_hex(&st.hash());
            // (Decision 364: a statement that stands again is disputed at each price of it once, and a thawed one at none;
            // the job freeze holds it where the loop judges it a lie. Decision 246: nothing else is held back by an answer right.)
            if let Some(why) = stands_again_said(st, pt, tk.rows.len()) {
                println!("{}: {why}", en.path);
                wrong.insert(key, (judged, format!("not disputed: {why}")));
                continue;
            }
            let by = st.dispute_by(landed as i64);
            if let Some(x) = over_bond_max(w, pt, st.bond) {
                alarms.push(format!("not disputed: {x}: the lie takes the position's margin unless somebody disputes it by DAA {by}"));
                wrong.insert(key, (judged, format!("not disputed: {x}")));
                continue;
            }
            if now >= by || landed as i64 >= by {
                alarms.push(format!("not disputed: the last time to dispute it, DAA {by}, is past: a dispute is dismissed"));
                wrong.insert(key, (judged, format!("not disputed: the last time to dispute it, DAA {by}, is past")));
                continue;
            }
            let done = match dispute_and_answer(w, node, &mut state, &mut pool, &en.l, on, st, &tk, landed, pt, now) {
                Ok(None) => "disputed this round".to_string(),
                // (Review T37-14: the dispute was sent; its answer chained on it was not.)
                Ok(Some(x)) => {
                    alarms.push(format!("the dispute of {} was sent; its answer chained on it was not: {x}", en.path));
                    unfinished.push(format!("the answer of {}", en.path));
                    "disputed this round (its answer not sent)".to_string()
                }
                Err(x) => {
                    alarms.push(format!("the dispute of {} was not sent: {x}", en.path));
                    unfinished.push(format!("the dispute of {}", en.path));
                    format!("its dispute was not sent ({x})")
                }
            };
            wrong.insert(key, (judged, done));
        }
    }
    // (Review T36-6 b: what was judged WRONG is kept across rounds, in the loop's state.)
    for (k, (judged, _)) in &wrong {
        if !state.wrong.iter().any(|(s, _)| s == k) {
            state.wrong.push((k.clone(), judged.clone()));
        }
    }
    // ---- 2, 3, 4: disputed statements on the watched positions.
    if watch || keep {
        for en in &watched {
            let BilateralObj::Pointed { on, q, said } = &en.l.obj else { continue };
            let Some(tk) = PosWithdraw::read(said) else { continue };
            let Some(landed) = en.l.f.daa else { continue };
            let st = &q.st;
            let answerable = |p: i64| p == 0 || p % 2 == 1 || (p as usize + 1) / 2 > tk.rows.len();
            // (Live run 37: a statement of a key the loop holds, on a side it also holds, is answered as a
            // counterparty's: the loop disputed it, and answers it WRONG with the committee's price.)
            let ours_stated = (w.me.contains(&st.stater_key) && !guards_other(&w.me, w.funder, &on.a_key, &on.b_key, &st.stater_key)) || loop_key(w, &st.stater_key);
            let verdict = judged(w, on, st, &tk);
            let wrong_at = verdict.as_ref().ok().and_then(|v| v.as_ref().map(|(p, _)| *p));
            // (5: a dispute that landed after the last time to dispute is dismissed, and lapses nothing:
            // `KpfStmtDisputePoint.lapse`; one nobody answered within the period lapses.)
            if q.late(landed) {
                if keep {
                    if let Some(who) = hold::waits_on(w, node, &en.l.f) {
                        println!("dismiss: {} is spent by {who} waiting at the node: looked at again once it lands or leaves", en.path);
                        continue;
                    }
                    if let Err(x) = lapse_or_dismiss(w, node, &mut pool, &en.l, q, landed, true) {
                        alarms.push(format!("the dismiss of {} was not sent: {x}", en.path));
                        unfinished.push(format!("the dismiss of {}", en.path));
                    }
                }
                continue;
            }
            if lapse_from(q, landed as i64) <= now {
                if keep {
                    // (Decision 260: lapsed in the round it may be. Decision 256: not built again while a transaction
                    // waiting at the node spends it, the loop's own lapse among them.)
                    if let Some(who) = hold::waits_on(w, node, &en.l.f) {
                        println!("lapse: {} is spent by {who} waiting at the node (a lapse, or an answer): looked at again once it lands or leaves", en.path);
                        continue;
                    }
                    if let Err(x) = lapse_or_dismiss(w, node, &mut pool, &en.l, q, landed, false) {
                        alarms.push(format!("the lapse of {} was not sent: {x}", en.path));
                        unfinished.push(format!("the lapse of {}", en.path));
                    }
                }
                continue;
            }
            // (Items 4 and 9: a dispute none of the loop's own keys or funder sent; a statement the loop judges right
            // whole. A right point of a statement wrong elsewhere (a shield) is not answered right here: unanswered it
            // lapses, and the position comes back.)
            let ours_disputed = w.me.contains(&q.disputer) || q.disputer == w.funder;
            let whole_right = matches!(verdict, Ok(None));
            // ---- Item 4: a disputed price answered with the committee's price note, by the verdict of its citation:
            // WRONG where the statement is another's; RIGHT where the dispute is not the loop's own and the statement
            // is its own (disputed by another) or right whole (the other side's right price held off by its own key,
            // item 9, or by anyone's dispute).
            if !answerable(q.point) {
                if watch {
                    let i = (q.point / 2) as usize;
                    let (Some(leg), Some(row)) = (on.legs.get(i.wrapping_sub(1)), tk.rows.get(i.wrapping_sub(1))) else { continue };
                    let up = kpf_protocol::thin::stater_favours_up(&st.stater_key, &on.a_key, &on.b_key, leg);
                    let allow = |right: bool| if right { !ours_disputed && (ours_stated || whole_right) } else { !ours_stated };
                    let proved = committee_price(w, leg, st.t0).map(|h| h.verdict(leg, row.a, on.t.g_bps, up));
                    // (Decision 357: whoever disputed it and whichever point it named, the statement is answered WRONG at the
                    // point it is wrong at; a right price of it is not answered right.)
                    if let Some(pt) = wrong_at.filter(|p| !ours_stated && *p != q.point && !matches!(proved, Ok(Some(false)))) {
                        println!("a SHIELD: the price (point {}) of a wrong statement is disputed ({}): its wrong point {pt} is answered WRONG within that dispute (Z7)", q.point, en.path);
                        if let Err(x) = shield(w, node, &mut pool, &en.l, on, q, &tk, pt) {
                            alarms.push(format!("the shield of {} was not countered: {x}", en.path));
                            unfinished.push(format!("the shield of {}", en.path));
                            retry.extend(answer_retry(now, landed as i64 + kpf_protocol::thin::RIGHT_AGE));
                        }
                        continue;
                    }
                    match proved {
                        Ok(Some(v)) if allow(v) => {
                            if q.disputer == st.stater_key && !ours_stated {
                                println!("the other side's own key disputes its price of {} (point {}): it holds the position off (item 9); answered by the committee's price note", en.path, q.point);
                            }
                            match price_answer_183(w, node, &mut pool, en, on, q, &tk, &allow, Want { a: row.a, up, g_bps: on.t.g_bps, right: v }, &mut || right_due(&en.path, q, landed as i64, now, &mut retry)) {
                                Ok(said) => println!("{said}"),
                                Err(x) => {
                                    alarms.push(format!("the price of {} (point {}) is disputed and not answered: {x}. Unanswered by DAA {} it lapses, both bonds back", en.path, q.point, landed as i64 + q.lapse_age()));
                                    // (Decision 248: paced to the answer's deadline; a member's post wakes a round at once.)
                                    retry.extend(answer_retry(now, landed as i64 + q.lapse_age()));
                                }
                            }
                        }
                        Ok(Some(_)) => {}
                        Ok(None) => println!("the price of {} (point {}) is proved neither way by the committee's band (it lies between the narrow and the wide ends, review IR13-11): not answered; it lapses at DAA {}, both bonds back, its stater's time written", en.path, q.point, landed as i64 + q.lapse_age()),
                        Err(why) => {
                            // (No committee's price held: said where the loop would answer it.)
                            let would = (ours_stated && !ours_disputed) || (!ours_stated && wrong_at == Some(q.point)) || (!ours_stated && !ours_disputed && whole_right && q.disputer == st.stater_key);
                            if would {
                                alarms.push(format!("the price of {} (point {}) is disputed and not answered: {why}. Unanswered by DAA {} it lapses, both bonds back", en.path, q.point, landed as i64 + q.lapse_age()));
                                // (Decision 248: paced to the answer's deadline; a member's post wakes a round at once.)
                                retry.extend(answer_retry(now, landed as i64 + q.lapse_age()));
                            }
                        }
                    }
                }
                continue;
            }
            // (Review IR26-1: a statement whose judging failed has no verdict: none of its ends or rows is answered.)
            if let Err(x) = &verdict {
                if x.failed && !ours_stated {
                    alarms.push(format!("a disputed statement on your position ({}): {x}; its point {} is not answered by the loop, and lapses unanswered by DAA {}", en.path, q.point, landed as i64 + q.lapse_age()));
                    continue;
                }
            }
            match wrong_at {
                // The statement is wrong: the dispute it carries is answered wrong where it names a wrong point the
                // script answers (3: the loop's own, or anyone's); a right point disputed (a shield, 2) is answered
                // right and the wrong one disputed after it.
                // (Review IR24-1: a dispute of an end answered by neither verdict, its numbers past 64 bits, is answered
                // WRONG at the statement's wrong row, which `KpfStmtAnswerRow` takes on a dispute of any point; where no row
                // is wrong it is not answered, and lapses.)
                Some(pt) if q.point == 0 && !ours_stated && unpanicked(|| on.end_judged(st.kind, &tk, &st.stater_key, &st.outs, st.held).is_none()).unwrap_or(false) => {
                    if !watch {
                        continue;
                    }
                    if pt % 2 == 1 {
                        println!("the end of {} is disputed and is answered by neither verdict (its numbers pass 64 bits): answered WRONG at its row {} (point {pt})", en.path, (pt + 1) / 2);
                        if let Err(x) = answer(w, node, &mut pool, &en.l, live(&en.l, *q), on, &tk, pt, None) {
                            alarms.push(format!("the answer of {} at its row {} was not sent: {x}", en.path, (pt + 1) / 2));
                            unfinished.push(format!("the answer of {}", en.path));
                        }
                    } else {
                        println!("the end of {} is disputed and is answered by neither verdict, and no row of it is wrong at its own prices: not answered; it lapses at DAA {}, both bonds back, the position again", en.path, landed as i64 + q.lapse_age());
                    }
                }
                Some(pt) if answerable(q.point) && !ours_stated => {
                    let point_wrong = q.point == pt || (on.wrong_point_at(st.kind, &tk, &st.stater_key, &st.outs, st.held, &(0..on.legs.len()).map(|i| tk.rows.get(i).map(|r| r.a).unwrap_or(0)).collect::<Vec<_>>(), st.t0) == Some(q.point));
                    if point_wrong {
                        if watch {
                            if let Err(x) = answer(w, node, &mut pool, &en.l, live(&en.l, *q), on, &tk, q.point, None) {
                                alarms.push(format!("the answer of {} was not sent: {x}", en.path));
                                unfinished.push(format!("the answer of {}", en.path));
                            }
                        }
                    } else if watch {
                        println!("a SHIELD: the point {} of a wrong statement is disputed ({}): its wrong point {pt} is answered WRONG within that dispute (Z7)", q.point, if q.disputer == st.stater_key { "by its own stater" } else { "by another key" });
                        if let Err(x) = shield(w, node, &mut pool, &en.l, on, q, &tk, pt) {
                            alarms.push(format!("the shield of {} was not countered: {x}", en.path));
                            unfinished.push(format!("the shield of {}", en.path));
                            retry.extend(answer_retry(now, landed as i64 + kpf_protocol::thin::RIGHT_AGE));
                        }
                    }
                }
                Some(_) => {}
                // The statement is the rule's: a dispute of the loop's keys' own statement is answered right (4); and
                // (item 9) a right end or row of the other side's statement, right whole, that a key not the loop's
                // disputes, its own key among them (a side holding off its own liquidation): answered right, a quarter
                // of that bond to the funder.
                None if !ours_disputed && (ours_stated || whole_right) => {
                    if !right_due(&en.path, q, landed as i64, now, &mut retry) {
                        if ours_stated {
                            let prices: Vec<_> = on.legs.iter().zip(&tk.rows).map(|(l, r)| (*l, r.a, kpf_protocol::thin::stater_favours_up(&st.stater_key, &on.a_key, &on.b_key, l))).collect();
                            notes_ready(w, node, &mut pool, &en.l.lib, st.t0, &en.path, on.t.g_bps, &prices);
                        }
                        continue;
                    }
                    if !ours_stated {
                        println!("a right {} of the other side's is disputed by {} ({}): answered RIGHT (item 9)", if q.point == 0 { "end" } else { "row" }, if q.disputer == st.stater_key { "its own key, which holds the position off" } else { "another key" }, en.path);
                    }
                    if let Err(x) = answer(w, node, &mut pool, &en.l, live(&en.l, *q), on, &tk, q.point, None) {
                        alarms.push(format!("the answer of {} was not sent: {x}", en.path));
                        unfinished.push(format!("the answer of {}", en.path));
                    }
                }
                None => {
                    if let Err(x) = &verdict {
                        alarms.push(format!("a disputed statement on your position ({}): {x}", en.path));
                        later(st, &mut retry);
                    }
                }
            }
        }
    }
    // ---- The hold (docs/DESIGN-STAKE-CAP.md 8, `bwatch_hold.rs`): a lie that stood again frozen before its stater may
    // apply it, the liars charged and contested, the verdicts decided and settled, a frozen statement voided beside a
    // record or thawed.
    if let Err(x) = unpanicked(|| hold::duties(w, node, &mut pool, &all, now, &mut alarms, &mut unfinished, &mut retry)) {
        alarms.push(format!("the duties of the hold stopped on {x}: they are done again a round later"));
    }
    // ---- 5: statements that stood applied (the counterparty's too: Q6), late ones voided.
    if keep {
        for en in &watched {
            let BilateralObj::Statement { on, st, .. } = &en.l.obj else { continue };
            let Some(landed) = en.l.f.daa else { continue };
            let lib = en.l.lib;
            let r = if !st.in_time(landed) && st.max_delay < LATE_AGAIN {
                // (Review T36-2: a void that does not land leaves the late statement holding the position; said after
                // VOID_ROUNDS rounds.)
                let h = to_hex(&st.hash());
                match state.voided.iter_mut().find(|(x, _, _)| *x == h) {
                    Some(v) => {
                        v.2 += 1;
                        if v.2 >= VOID_ROUNDS {
                            alarms.push(format!("the void of {} was first sent at DAA {} and has not landed in {} rounds: the late statement holds the position (no liquidation, close, withdrawal or deposit of it until it is ended); the loop sends it again each round. A node that holds the first void refuses another of the same coin: wait for it, or `statement void --statement FILE --fee-rate N` from another funder", en.path, v.1, v.2));
                        }
                    }
                    None => state.voided.push((h, now, 0)),
                }
                // (At the relay floor where the loop's own key stated it: no dispute takes a late statement, so a void
                // races nothing a late landing loses (T35-1). The counterparty's late statement holds the position
                // against the loop's keys: its void pays the node's estimate on the mass a block counts, held to
                // --fee-max (review T36-2).)
                let bound = (!w.me.contains(&st.stater_key) && !loop_key(w, &st.stater_key)).then_some(Bound::Before(now + VOID_SOON));
                coin_of(w, &mut pool).and_then(|c| {
                    let s = script(w, &lib, "KpfStmtVoid", node)?;
                    let b = tb::bilateral_void(&lib, &OLive { daa: landed, ..live(&en.l, *st) }, on, &s, w.funder, payer(w, &c)).map_err(e)?;
                    println!("void: {} landed outside its max delay; {}", en.path, crate::reserve_cmds::void_told(st, landed, &tb::bilateral_shown(on)));
                    send(w, node, "statement void", b, bound, &lib, &[Made2::Script(1, "KpfStmtVoid")]).map(|_| ())
                })
            } else if now >= st.applies_from(landed as i64) {
                // (Review T35-9: the loop never applies what it judged WRONG, disputed or not: the user's own last
                // seconds to dispute it are not closed by the user's own loop.)
                let kept = || state.wrong.iter().find(|(s, _)| *s == to_hex(&st.hash())).map(|(_, j)| (j.clone(), "judged so in an earlier round, and kept (review T36-6)".to_string()));
                if let Some((judged, done)) = wrong.get(&to_hex(&st.hash())).cloned().or_else(kept) {
                    alarms.push(format!("not applied: {} was judged WRONG: {judged}; {done}. The loop applies no statement it judged wrong: dispute it by hand by DAA {} (`statement dispute`), or apply it by hand where you judge it right (`statement apply`)", en.path, st.last_dispute()));
                    continue;
                }
                // (Review IR3-7: the other side's statement is applied at a time of the loop's own drawing within a
                // dispute period after its period's end, never at a fixed delay from a landing the other side chose.)
                let own = w.me.contains(&st.stater_key) || loop_key(w, &st.stater_key);
                let at = landed as i64 + st.dispute_period + if own { 0 } else { apply_delay(&salt, st) };
                if now < at {
                    retry.push(at as u64);
                    continue;
                }
                coin_of(w, &mut pool).and_then(|c| {
                    let s = script(w, &lib, kpf_protocol::split::apply_part(&st.outs.bytes()), node)?;
                    let b = tb::bilateral_apply(&lib, &OLive { daa: landed, ..live(&en.l, *st) }, &s, payer(w, &c)).map_err(e)?;
                    println!("apply: {} stood its dispute period ({})", en.path, if own { "your own" } else { "the counterparty's: a statement left unapplied freezes the position" });
                    send(w, node, "statement apply", b, None, &lib, &[Made2::Script(1, "KpfStmtApply")]).map(|_| ())
                })
            } else {
                continue;
            };
            if let Err(x) = r {
                alarms.push(format!("{} was not kept: {x}", en.path));
                unfinished.push(format!("the void or the application of {}", en.path));
            }
        }
    }
    // ---- 1 to 5 on positions with a side behind a reserve, and their notes (`bwatch_either.rs`).
    either::duties(w, node, &mut state, &mut pool, &all, now, &mut alarms, &mut unfinished, &mut retry, &mut wrong);
    // ---- 1 to 5 on token positions, and their vault notes paid (`bwatch_token.rs`).
    // (Review IR26-2: under `unpanicked` beside the judging inside it: a token object the model does not count never stops
    // the round, and the duties after it run.)
    if let Err(x) = unpanicked(|| token::duties(w, node, &mut state, &mut pool, &all, now, &mut alarms, &mut unfinished, &mut retry, &mut wrong)) {
        alarms.push(format!("the token duties stopped on {x}: what they had not done this round is done again a round later"));
        unfinished.push("the token duties".into());
    }
    // ---- 1 to 3 on option positions (`bwatch_option.rs`), and their close at their options' day (job keep); first the
    // day notes the folder lacks of their days come, found on chain (live run 44).
    // With job days, a day note the chain lacks written by the loop, the committee rolled in a day's epoch where nobody
    // has, and the series' orders ended at their expiry (8.1, 2 to 4).
    // First of all, their committees followed on chain to the present, each round (live run 46).
    // (As the token duties, review IR26-2: under `unpanicked`, so that an option object the model does not count never
    // stops the round, and the duties after it run.)
    if let Err(x) = unpanicked(|| {
        opt::committees(w, node, now);
        // (Decision 67, live run 49: the folder's day notes followed to where each stands now, a drop or an answer by
        // another having spent and written one again.)
        if let Some(n) = node.as_mut() {
            opt::notes_followed(w, n, None, &mut alarms);
        }
        opt::notes_found(w, node, &mut state, &mut pool, now, &mut alarms, &mut retry);
        if w.jobs.contains(&"days") {
            opt::days_duties(w, node, &mut state, &mut pool, now, &mut alarms, &mut retry);
        }
        opt::duties(w, node, &mut state, &mut pool, &all, now, &mut alarms, &mut unfinished, &mut retry, &mut wrong);
        if w.jobs.contains(&"keep") {
            opt::closes(w, node, &mut state, &mut pool, now, &mut alarms, &mut unfinished, &mut retry);
            // (Before the day: the writer's surplus withdrawn where `--withdraw-surplus` says, the holder's line set, coins
            // added before D - T: 8.1, 1.)
            opt::keeps(w, node, &mut state, &mut pool, now, &mut alarms, &mut unfinished, &mut retry);
            // (Step O3c: a written option's note applied to its reserve, the owner's writer's order a taker would take
            // ended firm: `bwatch_option_take.rs`.)
            opt::owner_duties(w, node, &mut state, &mut pool, &all, now, &mut alarms, &mut unfinished, &mut retry);
        }
    }) {
        alarms.push(format!("the option duties stopped on {x}: what they had not done this round is done again a round later"));
        unfinished.push("the option duties".into());
    }
    // ---- 10b: the committee's silence (`bwatch_noprice.rs`): every statement of no price of the folder answered by a
    // price the folder holds or applied from Q, always; the participant's own stated where its exit waits (job no-price).
    if let Err(x) = unpanicked(|| noprice::duties(w, node, &mut state, &mut pool, &all, now, &mut alarms)) {
        alarms.push(format!("the duties of the committee's silence stopped on {x}: they are done again a round later"));
    }
    // ---- 11: the exposure rule's taker (the participant's own loop, `bwatch_either.rs`).
    if w.jobs.contains(&"take") {
        either::takes(w, node, &mut state, &mut pool, &all, now, &mut alarms, &mut unfinished, &mut retry);
        // (Step O3c: a writer's order of a series' book behind a reserve faced, valued: `bwatch_option_take.rs`.)
        if let Err(x) = unpanicked(|| opt::option_takes(w, node, &mut state, &mut pool, &all, now, &mut alarms, &mut unfinished, &mut retry)) {
            alarms.push(format!("the option taker stopped on {x}: it looks again a round later"));
        }
    }
    // ---- 6: liquidations (the participant's own loop).
    if w.jobs.contains(&"liquidate") {
        for en in &watched {
            let BilateralObj::Position(x) = &en.l.obj else { continue };
            if let Err(x) = liquidate(w, node, en, x, now) {
                alarms.push(format!("the liquidation of {} was not sent: {x}", en.path));
            }
        }
        // (The watched token positions: whole, the token counted at its log's reading: `bwatch_token.rs`.)
        token::liquidations(w, now, &mut alarms, &mut retry);
        // (The watched option positions: by R, a step where one restores, before their options' day: `bwatch_option.rs`.)
        opt::liquidations(w, node, &mut state, &mut pool, now, &mut alarms);
    }
    // (Review IR19-2: a part of the counterparty's pays the side its margin on the cut units itself, at the apply; the
    // side states nothing for it, so its own time and its exit ticket are not held back. The loop withdraws nothing.)
    // ---- 7b: the sort's out of the participant's own keys (docs/DESIGN-SORT-LIVE.md, 4.2 and "As built, S1").
    if w.jobs.contains(&"sort") {
        if let Err(x) = sort(w, node, &mut state, &all, now, &mut retry) {
            alarms.push(format!("the sort's out or its withdrawal first was not sent: {x}"));
        }
    }
    // ---- 8: offers (the participant's own loop).
    if w.jobs.contains(&"offers") {
        if let Err(x) = offers(w, node, &all, now) {
            alarms.push(format!("the offers were not kept: {x}"));
        }
    }
    // ---- 8b: the exit's tickets (any key's executed; the participant's own moved, renewed and placed).
    if w.jobs.contains(&"exits") {
        if node.is_none() {
            let short = exit_short_files(w);
            if !short.is_empty() && !w.rt.exit_short.replace(true) {
                alarms.push(exit_short_said(&short));
            }
        }
        if let Err(x) = exits(w, node, &all, now) {
            alarms.push(format!("the exit's tickets were not kept: {x}"));
            unfinished.push("the exit's tickets".to_string());
        }
        // (Docs/LIVE-61.md, finding 2: a ticket is executed at a reading of which a statement can still land. The slow
        // rounds are a whole number of grid times apart, so one that came late in its grid time was followed by others
        // as late, and a ticket past its level or its time was never executed.)
        if all.iter().any(|en| matches!(&en.l.obj, BilateralObj::Offer(o) if crate::exit_cmds::note_of(o).is_some())) && awaits_reading(w, now) {
            retry.push((now + RETRY_DAA) as u64);
        }
        // (Review IR22-3: what the loop's own key of no side was paid at its executions' applies, moved to the funder.)
        state.executor_until = state.executor_until.max(w.rt.executed.replace(0));
        executor_swept(w, node, &state, now, &mut alarms);
    }
    // ---- 8c: the counterparty's close by both (job close-both, the participant's own loop; docs/DESIGN-EXIT-ONE.md
    // 2.8, "As built, the exit's leftovers").
    if w.jobs.contains(&"deposit-token") {
        if let Err(x) = token_deposits(w, node, &all) {
            alarms.push(format!("a deposit of the other side's tokens was not signed: {x}"));
        }
    }
    if w.jobs.contains(&"close-both") {
        if let Err(x) = close_both(w, node, &all, now) {
            alarms.push(format!("a close by both was not signed: {x}"));
        }
    }
    // ---- 7: one merge or net, the round's last duty (on by default in the participant's own loop; a delegate's by
    // nobody's signature alone, never a set-off): on a coin of its own, and on positions no send of the loop's own spends
    // (docs/DESIGN-SORT-LIVE.md, "As built, the merge by default" and "As built, the corrections of review IR22").
    if w.jobs.contains(&"merge") || w.jobs.contains(&"net") {
        merge_net(w, &mut state, &all, &pool, now, &mut alarms, &mut unfinished);
        // (And of the positions with one side behind its reserve, one act a round of the two: docs/GOAL-COVERAGE.md, H5.)
        if let Err(x) = unpanicked(|| either::merge_net(w, &mut state, &all, &pool, now, &mut alarms, &mut unfinished)) {
            alarms.push(format!("the merge of positions facing a reserve stopped on {x}: it is looked at again a round later"));
        }
        took(w);
    }
    // (Statements the jobs sent and did not wait for, a step, a withdrawal or a close among them: looked at from the next
    // round on, killed there past their time. Review T36-3.)
    for u in crate::ocmds::unwaited_take() {
        retry.push((u.deadline + 1) as u64);
        state.unwaited.push(u.to_json());
    }
    took(w);
    // (Review IR12-1, point 3: a side's time past what a statement of the present writes is a lock, said every round.)
    for en in &all {
        let x = match &en.l.obj {
            BilateralObj::Position(x) => x,
            BilateralObj::Either(EitherObj::Position(p)) => &p.x,
            _ => continue,
        };
        if is_watched(w, &en.l.obj) {
            for (_, l) in crate::exit_cmds::locks_of(x, Some(now)) {
                alarms.push(format!("{}: {l}", en.path));
            }
        }
    }
    // (The coins as listed, for a round that does not list them again, where this one sent nothing: a coin taken for a
    // send that failed is unspent; none where it sent something.)
    *w.pool.borrow_mut() = (submitted() == sent_before).then_some(listed);
    let _ = pool;
    // ---- The registry's folder (`--sync-dir`), brought to the present on the loop's connection.
    // (After every duty of the watched keys' own objects: a dispute is never behind a registry's reading.)
    let sync = w.sync.borrow().clone();
    if let Some(s) = sync.filter(|_| wake.is_none_or(|k| k.sync) || w.rt.sync_again.get()) {
        w.rt.sync_again.set(false);
        match crate::xcmds::sync_read(&s) {
            Ok(addrs) => {
                let owes = crate::xcmds::SYNC_OWES.with(|x| std::mem::take(&mut *x.borrow_mut()));
                let d = s.get("dir").unwrap_or("?");
                for l in &owes.once {
                    alarms.push(format!("the registry's folder {d}: {l}"));
                }
                *w.rt.sync_owes.borrow_mut() = owes.keep;
                if owes.read_on {
                    // (What landed after its reading is read in a round soon, the pause doubling from 5 to 40 DAA while
                    // the folder owes it: review T37-2's.)
                    let k = w.rt.sync_owing.get();
                    w.rt.sync_owing.set(k.saturating_add(1));
                    let at = now + (RETRY_FIRST << k.min(8)).min(RETRY_MOST);
                    w.rt.sync_again.set(true);
                    retry.push(at as u64);
                    println!("the registry's folder owes what landed after its reading: it is read on in a round soon, at DAA {at}");
                } else {
                    w.rt.sync_owing.set(0);
                }
                *w.sync_addrs.borrow_mut() = addrs;
                // (`--from-now` is of the first reading alone: the later ones go on from the place it left.)
                if let Some(x) = w.sync.borrow_mut().as_mut() {
                    x.unset("from-now");
                }
            }
            Err(x) => {
                // (Read on at the next round, whatever wakes it.)
                w.rt.sync_again.set(true);
                alarms.push(format!("the registry's folder {} is not brought to the present: {x}", s.get("dir").unwrap_or("?")));
            }
        }
    }
    // (What the registry's folder owes, every round until its next reading: never silent.)
    if let Some(d) = w.sync.borrow().as_ref().and_then(|s| s.get("dir").map(String::from)) {
        for l in w.rt.sync_owes.borrow().iter() {
            alarms.push(format!("the registry's folder {d} owes: {l}"));
        }
    }
    // (docs/LIVE-36.md, its fifth note: what the registry's folder holds of the watched keys and this one does not is
    // watched from the next round on.)
    let from = w.sync.borrow().as_ref().and_then(|s| s.get("dir").map(PathBuf::from));
    if let Some(d) = from {
        if let Err(x) = learn(w, &d, &mut alarms) {
            alarms.push(format!("the registry's folder {} was not read for new objects of the watched keys: {x}", d.display()));
        }
    }
    // (Review T37-2: a duty that failed or was not finished is tried again soon, the chain read, the pause doubling while
    // it fails; a round that finished everything begins the pause again.)
    if unfinished.is_empty() {
        w.rt.again.set(0);
    } else if let Some(at) = retry_soon(w, Some(now)) {
        println!("not finished this round: {}; a round again at DAA {at}, the chain read (the pause doubles from {RETRY_FIRST} to {RETRY_MOST} DAA while it fails: a duty tried again, not a poll)", unfinished.join("; "));
        retry.push(at);
    }
    // (Item 5: the prices judged at the feed that lie in the loop's band, said.)
    band_said(&all, now, &mut alarms);
    // ---- 9: the measure of the loop against the shortest period watched; the alarms.
    let d = state.d();
    let c = state.c().unwrap_or(C_ASSUMED);
    if let Some(least) = periods.iter().min() {
        let need = 1.5 * d.unwrap_or(0.0).max(c);
        if need * DAA_PER_SECOND as f64 > *least as f64 {
            alarms.push(format!("one and a half of the loop's measured latency ({:.1} s: D {}, C {:.1} s{}) passes the shortest dispute period watched ({least} DAA, {:.1} s): a lie may stand before the loop's dispute or citation lands", need, d.map(|v| format!("{v:.1} s")).unwrap_or_else(|| "not measured".into()), c, if state.c().is_none() { ", assumed" } else { "" }, *least as f64 / DAA_PER_SECOND as f64));
        }
        println!("the loop: D {} (a statement's landing to its dispute's), C {:.1} s{} (a dispute's to its citation's); the shortest period watched {least} DAA", d.map(|v| format!("{v:.1} s")).unwrap_or_else(|| "not measured yet".into()), c, if state.c().is_none() { " (assumed: none measured)" } else { "" });
    }
    // (Decisions 256 and 257: a send left to a transaction waiting at the node, or to its lock time, is said, not alarmed.)
    let mut real = 0;
    for a in &alarms {
        if a.contains(NOT_ALARM) {
            println!("{a}");
        } else {
            real += 1;
            println!("ALARM: {a}");
        }
    }
    if real == 0 {
        println!("no alarm");
    }
    // (A verdict is kept while its statement is in the folder.)
    let mut here: HashSet<String> = all.iter().chain(held.iter()).filter_map(|en| match &en.l.obj {
        BilateralObj::Statement { st, .. } | BilateralObj::Either(kpf_protocol::either::EitherObj::Statement { st, .. }) => Some(to_hex(&st.hash())),
        _ => None,
    }).collect();
    here.extend(token::statements_here(w));
    here.extend(opt::statements_here(w));
    state.wrong.retain(|(s, _)| here.contains(s));
    state.voided.retain(|(s, _, _)| here.contains(s));
    state.write(&w.dir)?;
    Ok(retry)
}

/// The objects of the watched keys that the registry's folder `from` (`--sync-dir`, kept by `registry sync`) holds and
/// this folder does not (by outpoint), copied in, each named by an alarm: a position made by a match, a taking or a
/// merge is learnt from the chain so (docs/LIVE-36.md, its fifth note). An object of this folder that the registry's
/// folder read spent (it is in its `spent/`) goes to `spent/` here: what followed it is among what is learnt. Each
/// file copied is held to the node where it is used, as `--begin-from`'s are.
fn learn(w: &Watch, from: &Path, alarms: &mut Vec<String>) -> R<()> {
    let (theirs, _) = folder(&Watch::bare(&w.a, w.net, from, w.delegate));
    let (mine, _) = folder(w);
    let have: HashSet<TransactionOutpoint> = mine.iter().map(|en| en.l.f.op).collect();
    let spent: HashSet<TransactionOutpoint> = std::fs::read_dir(from.join("spent")).map(|rd| rd.flatten().filter_map(|x| read_json(&x.path().display().to_string()).ok()).filter_map(|v| v.get("outpoint").and_then(|o| crate::files::outpoint_from(o).ok())).collect()).unwrap_or_default();
    // (A reserve that a watched note or position of a reserve on either side names is learnt with it: the note is
    // applied to it.)
    let named: HashSet<[u8; 32]> = theirs.iter().chain(mine.iter()).filter(|en| is_watched(w, &en.l.obj)).flat_map(|en| either::named(&en.l.obj)).collect();
    let watched = |o: &BilateralObj| is_watched(w, o) || either::named_reserve(o, &named);
    for en in &mine {
        if watched(&en.l.obj) && spent.contains(&en.l.f.op) {
            let p = Path::new(&en.path);
            if let Some(name) = p.file_name() {
                std::fs::rename(p, w.dir.join("spent").join(name)).map_err(e)?;
                println!("read spent by the registry's folder {}: {}", from.display(), en.path);
            }
        }
    }
    for en in &theirs {
        if !watched(&en.l.obj) || have.contains(&en.l.f.op) {
            continue;
        }
        let src = Path::new(&en.path);
        let Some(name) = src.file_name() else { continue };
        let dst = w.dir.join(name);
        std::fs::copy(src, &dst).map_err(e)?;
        let what = match position_of(&en.l.obj) {
            Some(x) => format!("{} of the position {}", en.l.obj.kind(), position_id(x)),
            None => en.l.obj.kind().to_string(),
        };
        alarms.push(format!("newly watched: {} ({what}; its output {}:{}), learnt from the registry's folder {}: watched from the next round on", dst.display(), en.l.f.op.transaction_id, en.l.f.op.index, from.display()));
    }
    Ok(())
}

/// Review IR3-6: why the dispute of the point `pt` with the bond `bond` is not posted, where it is not. Only a price
/// point is bounded by `--bond-max`: the committee's citation could answer the loop's dispute of a price right, where
/// an end or a row is judged exactly (its dispute is answered wrong whatever the committee says, and the bond comes
/// back with half the liar's), so anyone's merge that doubles a bond does not stop the dispute of an end or a row.
fn over_bond_max(w: &Watch, pt: i64, bond: i64) -> Option<String> {
    let price = pt > 0 && pt % 2 == 0;
    (price && bond > w.bond_max.get()).then(|| format!("a price point's bond of {} KAS is above {} {} KAS", fmt_kas(bond as i128), if w.bond_said { "--bond-max" } else { "the largest the loop counted" }, fmt_kas(w.bond_max.get() as i128)))
}

/// What a dispute and the answer chained on it pay beside the bond, at the most counted (two transactions of about
/// 0.0095 KAS each with the copy's 0.002, rounded up): what the funder must hold beside each bond.
const DISPUTE_FEES: i64 = 3_000_000;
/// The change a coin a dispute goes on holds beyond its bond and fees (`coin_for`): 1 KAS.
const COIN_SLACK: i64 = 100_000_000;

/// The coin of the funder one send of the loop goes on (review IR3-2): the largest of the funder's coins and of the change
/// the loop's own sends wrote that no send of the loop spent, so that the sends of a round go each on the change of the
/// one before and one coin serves every dispute of a round. It is not taken from the pool: the send that spends it
/// marks it (`send`), and a send that fails leaves it to the next.
fn coin_of(w: &Watch, pool: &mut Vec<KeyUtxo>) -> R<KeyUtxo> {
    took(w);
    let spent = w.rt.spent.borrow();
    for c in w.rt.change.borrow().iter() {
        if !pool.iter().any(|p| p.outpoint == c.outpoint) {
            pool.push(c.clone());
        }
    }
    pool.retain(|c| !spent.contains(&c.outpoint));
    pool.sort_by_key(|c| std::cmp::Reverse(c.amount));
    pool.first().cloned().ok_or_else(|| "no coin of the funder is left: every coin it holds is spent by sends of the loop not in a block yet (give the funder more, or `kpf key coins --count N --each KAS`)".to_string())
}

/// The coin of the funder a dispute goes on (review IR5-1): the smallest coin the node lists that no send of the loop
/// spends and that holds `need` (the bond and the fees), so that each dispute of a round goes on a coin of its own and
/// one that loses its race takes none of the others with it; where none does, `coin_of`'s, chained on a change.
fn coin_for(w: &Watch, pool: &mut Vec<KeyUtxo>, need: i64) -> R<KeyUtxo> {
    // (Live run 37: a coin of the bond and the fees alone, 1.01 KAS for a bond of 0.96, left a change below what an
    // output may hold, and the dispute was not built until its time passed. A coin holds a change of `COIN_SLACK` too.)
    let need = need.saturating_add(COIN_SLACK);
    took(w);
    let own = {
        let spent = w.rt.spent.borrow();
        let change = w.rt.change.borrow();
        pool.iter().filter(|c| !spent.contains(&c.outpoint) && !change.iter().any(|x| x.outpoint == c.outpoint) && c.amount as i64 >= need).min_by_key(|c| c.amount).cloned()
    };
    match own {
        Some(c) => Ok(c),
        None => coin_of(w, pool),
    }
}

/// Review IR5-1: the sends `ids` of the loop left the node and cannot land. Each gives back what it took (the funder's
/// coins it spent, its change, the copies it wrote), and so does every send chained on it, that spends what one of them
/// wrote. The ids given back.
fn forget(w: &Watch, ids: &[TransactionId]) -> HashSet<TransactionId> {
    let mut gone: HashSet<TransactionId> = ids.iter().copied().collect();
    loop {
        let more: Vec<TransactionId> = w.rt.sent.borrow().iter().filter(|t| !gone.contains(&t.id()) && t.inputs.iter().any(|i| gone.contains(&i.previous_outpoint.transaction_id))).map(|t| t.id()).collect();
        if more.is_empty() {
            break;
        }
        gone.extend(more);
    }
    w.rt.sent.borrow_mut().retain(|t| !gone.contains(&t.id()));
    w.rt.change.borrow_mut().retain(|c| !gone.contains(&c.outpoint.transaction_id));
    w.rt.copies.borrow_mut().retain(|_, (_, c)| !gone.contains(&c.op.transaction_id));
    w.rt.wrote.borrow_mut().retain(|t, _| !gone.contains(t));
    w.rt.given_back.borrow_mut().extend(gone.iter().copied());
    // (A coin is spent while a send not given back spends it.)
    let still: HashSet<TransactionOutpoint> = w.rt.sent.borrow().iter().flat_map(|t| t.inputs.iter().map(|i| i.previous_outpoint)).collect();
    w.rt.spent.borrow_mut().retain(|o| still.contains(o));
    gone
}

/// Review IR5-1: where the loop's own sends stand, at a round's start (with a node). One the node holds waiting is kept.
/// One it holds no more landed where none of the funder's coins it spent is still listed and it spends nothing of a
/// send of the loop that has not landed: it is done with (its change, where unspent, is a coin the node lists). The
/// others left the node unlanded. Of those, a statement or a dispute kept in the loop's state (`kept`) is looked at by
/// step 0 (sent again, built anew where it cannot land, or killed past its time); any other is sent again as it is, and
/// where the node refuses it as spending what another transaction took or what never stood, it gives back what it took,
/// with every send chained on it (`forget`).
fn reconcile(w: &Watch, node: &mut N, kept: &HashSet<TransactionId>) -> R<()> {
    let Some(n) = node.as_mut() else { return Ok(()) };
    let sent: Vec<Transaction> = w.rt.sent.borrow().clone();
    if sent.is_empty() {
        return Ok(());
    }
    let mut out = HashSet::new();
    for t in &sent {
        match n.waiting(&t.id().to_string()) {
            Ok(true) => {}
            Ok(false) => {
                out.insert(t.id());
            }
            // (A node that does not answer the question leaves the sends as they are this round.)
            Err(x) => {
                println!("note: the node does not say whether it holds the loop's transaction {} ({x}): its sends are looked at again next round", t.id());
                return Ok(());
            }
        }
    }
    if out.is_empty() {
        return Ok(());
    }
    // (Listed after the question of waiting: a send that landed in between is not taken for one that left.)
    let listed: HashSet<TransactionOutpoint> = funding_utxos(&n.utxos(&[p2pk_address(&w.funder, w.net)])?, &w.funder).iter().map(|c| c.outpoint).collect();
    let ids: HashSet<TransactionId> = sent.iter().map(|t| t.id()).collect();
    let (mut landed, mut left) = (HashSet::new(), vec![]);
    for t in sent.iter().filter(|t| out.contains(&t.id())) {
        let on_unlanded = t.inputs.iter().any(|i| ids.contains(&i.previous_outpoint.transaction_id) && !landed.contains(&i.previous_outpoint.transaction_id));
        if on_unlanded || t.inputs.iter().any(|i| listed.contains(&i.previous_outpoint)) {
            left.push(t.clone());
        } else {
            landed.insert(t.id());
        }
    }
    // (Decision 256: what a landed send spent is built on by no send until the chain is read again, which the next round
    // does.)
    if !landed.is_empty() {
        w.rt.landed_in.borrow_mut().extend(sent.iter().filter(|t| landed.contains(&t.id())).flat_map(|t| t.inputs.iter().map(|i| i.previous_outpoint)));
        w.rt.reread.set(true);
    }
    w.rt.sent.borrow_mut().retain(|t| !landed.contains(&t.id()));
    w.rt.change.borrow_mut().retain(|c| !landed.contains(&c.outpoint.transaction_id));
    for t in left {
        let id = t.id();
        if kept.contains(&id) || w.rt.given_back.borrow().contains(&id) {
            continue;
        }
        match n.submit(&kpf_protocol::tx::rpc_json(&t)) {
            Ok(_) => println!("sent again: the loop's transaction {id} left the node unlanded (review IR5-1)"),
            Err(x) if x.contains("already spent by transaction") || x.contains("orphan") => {
                let back = forget(w, &[id]);
                println!("given back: the loop's transaction {id} left the node and spends what another transaction took or what never stood ({x}); {} send(s) of the loop give back what they took (review IR5-1)", back.len());
            }
            Err(x) if x.contains("already") => {}
            Err(x) => println!("note: the loop's transaction {id} left the node unlanded and was not sent again ({x}): looked at again next round"),
        }
    }
    let still: HashSet<TransactionOutpoint> = w.rt.sent.borrow().iter().flat_map(|t| t.inputs.iter().map(|i| i.previous_outpoint)).collect();
    w.rt.spent.borrow_mut().retain(|o| still.contains(o));
    Ok(())
}

/// The bond a lie on each watched position (or on a statement that stands in its place, counted as its position) could
/// carry: a position's own bond of each side; on a position of 249 bytes, an end whose note asks a reserve behind it all
/// that reserve holds (its file in the folder; the position's pot where it is not), stated by a key that is no side's (E2:
/// what a note asks of a reserve not the stater's is staked at twice the bond rate, no more than that reserve holds:
/// review IR5-3). A statement's or a dispute's own bond is not counted (review IR5-3): no stater sets the bound.
fn bonds_of(w: &Watch, all: &[Entry]) -> Vec<(String, i64)> {
    use kpf_protocol::either::EitherObj;
    let held = |sid: &[u8; 32]| all.iter().find_map(|en| match &en.l.obj {
        BilateralObj::Either(EitherObj::Reserve { r, .. }) if r.sid == *sid => Some(r.held),
        _ => None,
    });
    let stranger = [0xffu8; 32];
    let either_bound = |p: &kpf_protocol::either::Either| {
        let mut b = 0;
        for side in [SIDE_A, SIDE_B] {
            for ns in [SIDE_A, SIDE_B] {
                let asked = if p.behind(ns) { held(&p.sid_of(ns)).unwrap_or(p.pot()) } else { p.pot() };
                let x = p.bond_of_end(kpf_protocol::bilateral::KIND_POSITION_CLOSE, side, ns, asked, &stranger);
                if x != i64::MAX {
                    b = b.max(x);
                }
            }
        }
        b
    };
    let mut v = vec![];
    for en in all.iter().filter(|en| is_watched(w, &en.l.obj)) {
        let b = match &en.l.obj {
            BilateralObj::Position(x) | BilateralObj::Statement { on: x, .. } | BilateralObj::Pointed { on: x, .. } => x.bond_of(SIDE_A).max(x.bond_of(SIDE_B)),
            BilateralObj::Either(EitherObj::Position(p)) | BilateralObj::Either(EitherObj::Statement { on: p, .. }) | BilateralObj::Either(EitherObj::Pointed { on: p, .. }) => either_bound(p),
            _ => continue,
        };
        v.push((en.path.clone(), b));
    }
    v
}

/// The dispute period an object of a position is held to: its position's, or its statement's.
fn period_of(o: &BilateralObj) -> Option<i64> {
    use kpf_protocol::either::EitherObj;
    match o {
        BilateralObj::Position(x) => Some(x.dispute_period),
        BilateralObj::Statement { st, .. } | BilateralObj::Either(EitherObj::Statement { st, .. }) => Some(st.dispute_period),
        BilateralObj::Pointed { q, .. } | BilateralObj::Either(EitherObj::Pointed { q, .. }) => Some(q.st.dispute_period),
        BilateralObj::Either(EitherObj::Position(p)) => Some(p.x.dispute_period),
        _ => None,
    }
}

/// Review IR3-7: how long after a statement of another's stood its dispute period the loop applies it: drawn from the
/// loop's own number (`State::salt`) and the statement, the same each round, below one dispute period, and known to
/// nobody else; so that an apply at a time the other side chose says nothing of whether the loop is up then.
pub(crate) fn apply_delay(salt: &[u8; 32], st: &Statement) -> i64 {
    let h = blake2b(&[&salt[..], &st.hash()[..]].concat());
    let n = u64::from_le_bytes(h[..8].try_into().expect("eight bytes"));
    (n % st.dispute_period.max(1) as u64) as i64
}

fn payer<'a>(w: &Watch, c: &'a KeyUtxo) -> Payer<'a> {
    Payer { funds: std::slice::from_ref(c), change_to: w.funder, rate: crate::ocmds::rate(&w.a).unwrap_or(kpf_protocol::tx::MIN_FEE_RATE) }
}

/// The funder's change of a transaction the loop sent: what a transaction chained on it spends.
fn change_of(w: &Watch, sg: &OSigned) -> Vec<KeyUtxo> {
    change_of_tx(w, &sg.tx)
}

/// `change_of` of a transaction.
fn change_of_tx(w: &Watch, tx: &Transaction) -> Vec<KeyUtxo> {
    let id = tx.id();
    let spk = kpf_protocol::tx::p2pk_spk(&w.funder);
    tx.outputs.iter().enumerate().filter(|(_, o)| o.script_public_key == spk && o.covenant.is_none()).map(|(i, o)| KeyUtxo { outpoint: TransactionOutpoint { transaction_id: id, index: i as u32 }, amount: o.value, daa: 0, key: w.funder }).collect()
}

/// Duties 1 and 3: the dispute of the point `pt` of `st` on its own coin, then, where the script answers that point
/// (an end or a row), its answer chained on the dispute's output and its change: half the liar's bond goes to whoever
/// answers, and a liar answers its own lie unless the watch is first. Review IR25-1: the answer of an end or a row is
/// built first, against the dispute as it will stand, and the point is disputed only where it is built WRONG; so the
/// loop never sends a dispute it cannot answer (a row opened by a chain none of the position's, which its stater alone
/// answers RIGHT). Of an end no verdict answers, point 0 is disputed instead: nobody answers it either way, and it
/// lapses, both bonds back, the position again.
#[allow(clippy::too_many_arguments)]
fn dispute_and_answer(w: &Watch, node: &mut N, state: &mut State, pool: &mut Vec<KeyUtxo>, l: &Loaded, on: &Bilateral, st: &Statement, tk: &PosWithdraw, landed: u64, pt: i64, now: i64) -> R<Option<String>> {
    let coin = coin_for(w, pool, st.bond.saturating_add(DISPUTE_FEES))?;
    let lib = l.lib;
    let said = tk.said();
    let dead = on.end_judged(st.kind, tk, &st.stater_key, &st.outs, st.held).is_none();
    let pt = answer_first(w, node, l, on, st, tk, landed, pt, now, dead, &coin)?;
    // (Review IR3-4: the copy taken by a waiting transaction is met at once, never waited for inside the round:
    // `point_sent`.)
    let made = |q: Pointed| BilateralObj::Pointed { on: on.clone(), q, said: said.clone() };
    let named = st.named(pt, tk.rows.len() as i64).ok_or("the statement stands again, and is disputed no more for this point (decision 364 of docs/DESIGN-STAKE-CAP.md)")?;
    let (sg, q) = point_sent(w, node, &lib, &OLive { daa: landed, ..live(l, *st) }, &said, named, hint_183(on, st, named), &coin, &made)?;
    kept_dispute(w, node, state, &sg, &lib, &q, (l.f.redeem.as_slice(), l.f.op), &coin, st.dispute_by(landed as i64));
    state.disputed.push((dispute_key(st), position_id(on), named));
    state.pending.push((to_hex(&q.hash()), now));
    let answerable = pt == 0 || pt % 2 == 1;
    if !answerable {
        println!("its price is answered with the committee's citation: by the price note of DAA {} (`price write`, `statement answer --price-note`)", st.t0);
        return Ok(None);
    }
    // (Review IR24-1: an end answered by neither verdict, no row of it wrong at its own prices, is not answered: its
    // dispute lapses a dispute period after it lands, both bonds back, the position again.)
    if pt == 0 && dead {
        println!("its end is answered by neither verdict (its numbers pass 64 bits): not answered; the dispute lapses a dispute period after it lands, both bonds back, and the position comes back");
        return Ok(None);
    }
    let o = &sg.tx.outputs[0];
    let obj = OLive { s: q, value: o.value, id: o.covenant.map(|c| c.covenant_id), op: TransactionOutpoint { transaction_id: sg.tx.id(), index: 0 }, daa: now.max(0) as u64 };
    let change = change_of(w, &sg);
    Ok(answer(w, node, &mut change.clone(), l, obj, on, tk, pt, Some(())).err())
}

/// Review IR25-1: the point the loop disputes of `st`, its answer built first. `pt` where it is a price (answered by the
/// committee's citation), the end no verdict answers (it lapses), or an end or a row whose answer is built WRONG against
/// the dispute as it will stand (the dispute built and not sent, its output at a placeholder); point 0 where that answer
/// is not built or is RIGHT and the end is `dead` (no verdict answers it: the dispute lapses); `Err` where it is
/// neither, the dispute not sent (an alarm, and judged again a round later): the loop sends no dispute it cannot answer.
#[allow(clippy::too_many_arguments)]
fn answer_first(w: &Watch, node: &mut N, l: &Loaded, on: &Bilateral, st: &Statement, tk: &PosWithdraw, landed: u64, pt: i64, now: i64, dead: bool, coin: &KeyUtxo) -> R<i64> {
    if !(pt == 0 || pt % 2 == 1) || (pt == 0 && dead) {
        return Ok(pt);
    }
    let lib = l.lib;
    let s = script(w, &lib, "KpfStmtDisputeOpen", node)?;
    let named = st.named(pt, tk.rows.len() as i64).unwrap_or(pt);
    let (b, q) = tb::bilateral_point_asking(&lib, &OLive { daa: landed, ..live(l, *st) }, &tk.said(), &s, w.funder, named, &hint_183(on, st, named), payer(w, coin)).map_err(e)?;
    let o = &b.tx.outputs[0];
    let obj = OLive { s: q, value: o.value, id: o.covenant.map(|c| c.covenant_id), op: TransactionOutpoint { transaction_id: b.tx.id(), index: 0 }, daa: now.max(0) as u64 };
    // (Review IR26-5: and within a node's standard masses once signed: a statement padded near them has an end whose
    // answer, which carries what it said and the end's script, the node would not relay. Its first wrong row is disputed
    // instead, where that row's answer is WRONG within them; else nothing.)
    let heavy = |b: &kpf_protocol::oracle_build::OBuilt| over_standard(w, b);
    let why = match answer_built(w, node, l, &obj, on, tk, pt, coin) {
        Ok((b, false, _)) => match heavy(&b) {
            None => return Ok(pt),
            Some(x) if pt == 0 => {
                if let Some(r) = on.wrong_row(st.kind, tk, &st.stater_key, st.t0) {
                    if matches!(answer_built(w, node, l, &obj, on, tk, r, coin), Ok((b, false, _)) if heavy(&b).is_none()) {
                        println!("its end's answer {x}: its row {} is disputed instead, answered WRONG within them", (r + 1) / 2);
                        return Ok(r);
                    }
                }
                return Err(format!("its end is judged wrong and its answer {x}, and no row of it is answered WRONG within them: not disputed (the loop sends no dispute it cannot answer); a human reads the statement and disputes by hand by DAA {}", st.last_dispute()));
            }
            Some(x) => format!("its answer {x}"),
        },
        Ok(_) => "its answer is RIGHT".to_string(),
        Err(x) => format!("its answer is not built: {x}"),
    };
    if dead {
        println!("the point {pt} is not disputed ({why}): its end is answered by neither verdict, so its point 0 is, which nobody answers either way: it lapses a dispute period after it lands, both bonds back, and the position comes back");
        return Ok(0);
    }
    Err(format!("its point {pt} is judged wrong and not disputed ({why}): the loop sends no dispute it cannot answer WRONG; a human reads the statement and disputes by hand by DAA {}", st.last_dispute()))
}

/// The answer of the point `at` of a disputed statement on `on` (an end or a row), on a coin of the pool; `chained`:
/// on the dispute just sent.
#[allow(clippy::too_many_arguments)]
fn answer(w: &Watch, node: &mut N, pool: &mut Vec<KeyUtxo>, l: &Loaded, obj: OLive<Pointed>, on: &Bilateral, tk: &PosWithdraw, at: i64, chained: Option<()>) -> R<()> {
    let coin = coin_of(w, pool)?;
    let lib = l.lib;
    let (b, right, name) = answer_built(w, node, l, &obj, on, tk, at, &coin)?;
    println!("answer{}: the point {at} is {}", if chained.is_some() { ", chained on the dispute" } else { "" }, if right { "RIGHT: the statement stands again" } else { "WRONG: the position again; half the stater's bond to the funder" });
    let made = if right { BilateralObj::Statement { on: on.clone(), st: obj.s.stood(), said: tk.said() } } else { BilateralObj::Position(on.clone()) };
    // (A dispute period after the dispute landed a lapse may come first; chained, the dispute has not landed yet.)
    send(w, node, "statement answer", b, Some(Bound::Before(obj.daa as i64 + obj.s.lapse_age())), &lib, &[Made2::Obj(0, made, None), Made2::Script(1, name)]).map(|_| ())
}

/// The answer of the point `at` of the disputed statement `obj` on `on` (an end or a row), built on `coin`: the
/// transaction, its verdict (true: RIGHT), its script. `Err` where the loop cannot build it: a row whose chain none of
/// the position's opens.
#[allow(clippy::too_many_arguments)]
fn answer_built(w: &Watch, node: &mut N, l: &Loaded, obj: &OLive<Pointed>, on: &Bilateral, tk: &PosWithdraw, at: i64, coin: &KeyUtxo) -> R<(kpf_protocol::oracle_build::OBuilt, bool, &'static str)> {
    let lib = l.lib;
    let st = obj.s.st;
    let (b, right, name) = if at == 0 {
        let name = if st.kind == KIND_POSITION_WITHDRAW || kpf_protocol::bilateral::is_step(st.kind, tk) { "KpfBiAnswerWithdraw" } else { "KpfBiAnswerClose" };
        let s = script(w, &lib, name, node)?;
        let (b, r) = tb::bilateral_answer_withdraw(&lib, &obj, on, tk, &s, w.funder, payer(w, &coin), None).map_err(e)?;
        (b, r, name)
    } else {
        let i = ((at + 1) / 2) as usize;
        let g = tk.rows.get(i - 1).map(|r| r.g).unwrap_or([0; 32]);
        let (prev, leg, fee) = opening_bilateral(on, &g).ok_or("the row carries a chain none of the position's: answer the row after it, or the end")?;
        if fee.is_some() && i <= tk.rows.len() {
            let s = script(w, &lib, "KpfBiAnswerRowHoldingFee", node)?;
            let (b, r) = tb::bilateral_answer_row_fee(&lib, &obj, on, tk, at, &prev, &s, w.funder, payer(w, &coin), None).map_err(e)?;
            (b, r, "KpfBiAnswerRowHoldingFee")
        } else {
            let s = script(w, &lib, "KpfStmtAnswerRow", node)?;
            let (b, r) = tb::bilateral_answer_row(&lib, &obj, tk, at, &prev, &leg, &s, w.funder, payer(w, &coin), None).map_err(e)?;
            (b, r, "KpfStmtAnswerRow")
        }
    };
    Ok((b, right, name))
}

/// Duty 2 (Z7): a right point of a wrong statement disputed (a shield): its wrong point `pt` (an end or a row) answered
/// WRONG within that dispute, as an answer may answer another point WRONG. An answer RIGHT waits `RIGHT_AGE` (decision
/// 352 of docs/DESIGN-STAKE-CAP.md) and this one waits nothing, so the shield is not answered right first.
#[allow(clippy::too_many_arguments)]
fn shield(w: &Watch, node: &mut N, pool: &mut Vec<KeyUtxo>, l: &Loaded, on: &Bilateral, q: &Pointed, tk: &PosWithdraw, pt: i64) -> R<()> {
    if pt > 0 && pt % 2 == 0 {
        // (Decision 233 of docs/DESIGN-STAKE-CAP.md: a price is answered WRONG only by the committee's price note of
        // its time, cited, or written first from the members' prices that prove it WRONG and cited a round later;
        // within the shield's own dispute, as an answer may answer another point WRONG.)
        let i = (pt / 2) as usize;
        let (Some(leg), Some(row)) = (on.legs.get(i - 1), tk.rows.get(i - 1)) else { return Err(format!("the shield's wrong point {pt} is no leg's price")) };
        let up = kpf_protocol::thin::stater_favours_up(&q.st.stater_key, &on.a_key, &on.b_key, leg);
        let want = Want { a: row.a, up, g_bps: on.t.g_bps, right: false };
        let lib = l.lib;
        let (copy, cited) = match cited_for(w, node, pool, &lib, leg, q.st.t0, "the shield's wrong price", want)? {
            Ok(c) => c,
            Err(said) => return Err(format!("{said} (the shield's wrong price, point {pt}, answered WRONG within the shield's dispute once it is cited, before DAA {})", l.f.daa.unwrap_or(0) as i64 + q.lapse_age())),
        };
        let name = if on.fee_of(i - 1).is_some() { "KpfBiAnswerPriceHoldingFee" } else { "KpfBiAnswerPrice" };
        let s = script(w, &lib, name, node)?;
        let coin = coin_of(w, pool)?;
        let obj = live(l, *q);
        let (b, right) = tb::bilateral_answer_price_at(&lib, &obj, on, tk, &s, (&copy, &cited), pt, w.funder, payer(w, &coin), None).map_err(e)?;
        if right {
            return Err(format!("the committee's price note answers the shield's point {pt} RIGHT: not the loop's to send"));
        }
        println!("answer: the shield's wrong price (point {pt}) WRONG by the committee's price note of DAA {}, within the shield's dispute of point {}: the position again; half the stater's bond to the funder (decision 233)", q.st.t0, q.point);
        send(w, node, "statement answer", b, Some(Bound::Before(obj.daa as i64 + q.lapse_age())), &lib, &[Made2::Obj(0, BilateralObj::Position(on.clone()), None), Made2::Script(1, name), Made2::Script(2, "KpfPriceCite")])?;
        return Ok(());
    }
    let coin = coin_of(w, pool)?;
    let obj = live(l, *q);
    let (b, right, name) = answer_built(w, node, l, &obj, on, tk, pt, &coin)?;
    if right {
        return Err(format!("the point {pt} is not wrong after all: the shield's point {} is answered as it is", q.point));
    }
    println!("answer: the shield's wrong point {pt} is WRONG: the position again; half the stater's bond to the funder");
    send(w, node, "statement answer", b, Some(Bound::Before(obj.daa as i64 + q.lapse_age())), &l.lib, &[Made2::Obj(0, BilateralObj::Position(on.clone()), None), Made2::Script(1, name)])?;
    Ok(())
}

/// Review IR3-4: the loop's own dispute `u`, waiting at the node at a fee the node's estimate no longer lands by its last
/// time, built again on the same coin and the same copy of `KpfStmtDisputePoint` at the estimate, and sent as the
/// replacement of the one waiting (the node's `submitTransactionReplacement`). The disputed statement is the folder's
/// file of the output it spends. Returns what is kept of the replacement.
fn replace_stuck(w: &Watch, node: &mut N, u: &crate::ocmds::Unwaited, now: i64) -> R<crate::ocmds::Unwaited> {
    let (_, on) = u.on.clone().ok_or("the dispute names no statement")?;
    let (all, _) = folder(w);
    let en = all.iter().find(|en| en.l.f.op == on).ok_or("the disputed statement's file is not in the folder")?;
    let (name, args) = spender_of(&u.tx, &on).ok_or("the dispute's arguments are not read")?;
    if name != "KpfStmtDisputePoint" {
        return Err("not a dispute".into());
    }
    let pt = args.last().and_then(|b| num(b)).ok_or("the dispute's point is not read")?;
    let copy_op = u.tx.inputs.iter().map(|i| i.previous_outpoint).find(|o| *o != on && *o != u.coin.outpoint).ok_or("the dispute's copy")?;
    let lib = en.l.lib;
    let n = node.as_mut().ok_or("no node")?;
    let code = tb::code_of("KpfStmtDisputeOpen").map_err(e)?;
    let listed = n.utxos(&[p2sh_address(code, w.net)])?;
    let c = listed.iter().find(|x| x.op == copy_op).ok_or("the copy it spends is not listed at the node")?;
    let copy = LibScript { s: "KpfStmtDisputeOpen", value: c.amount, id: c.covenant_id, op: c.op, daa: c.daa };
    let landed = en.l.f.daa.ok_or("the statement's landing")?;
    let (b, made, st) = match &en.l.obj {
        BilateralObj::Statement { on: x, st, said } => {
            let (b, q) = tb::bilateral_point_asking(&lib, &OLive { daa: landed, ..live(&en.l, *st) }, said, &copy, w.funder, pt, &hint_183(x, st, pt), payer(w, &u.coin)).map_err(e)?;
            (b, BilateralObj::Pointed { on: x.clone(), q, said: said.clone() }, *st)
        }
        BilateralObj::Either(kpf_protocol::either::EitherObj::Statement { on: x, st, said, note }) => {
            let (b, q) = tb::bilateral_point_asking(&lib, &OLive { daa: landed, ..live(&en.l, *st) }, said, &copy, w.funder, pt, &hint_249(x, st, pt), payer(w, &u.coin)).map_err(e)?;
            (b, BilateralObj::Either(kpf_protocol::either::EitherObj::Pointed { on: x.clone(), q, said: said.clone(), note: *note }), *st)
        }
        _ => return Err("the disputed file is not a statement".into()),
    };
    let sg = send_with(w, node, "statement dispute (a replacement)", b, Some(Bound::Land(st.dispute_by(landed as i64))), &lib, &[Made2::Obj(0, made, None), Made2::Script(1, "KpfStmtDisputePoint")], true)?;
    let _ = now;
    Ok(crate::ocmds::Unwaited { tx: sg.tx.clone(), rate: crate::ocmds::rate_paid(sg.fee, sg.mass.priority_mass), ..u.clone() })
}

/// Review T36-7: a dispute the loop sent is kept in its state (`ocmds::Unwaited`): a later round sees it land, or kills it
/// past the last time to dispute (a dispute that lands after it is dismissed, a quarter of its bond to the liar). Only
/// where it was submitted to a node.
#[allow(clippy::too_many_arguments)]
fn kept_dispute(w: &Watch, node: &N, state: &mut State, sg: &OSigned, lib: &[u8; 32], q: &Pointed, on: (&[u8], TransactionOutpoint), coin: &KeyUtxo, last: i64) {
    if !send_args(w).has("submit") || node.is_none() {
        return;
    }
    let u = crate::ocmds::Unwaited {
        tx: sg.tx.clone(),
        landed_at: p2sh_address(&kpf_protocol::thin_artifacts::kit().object(lib, &q.hash()), w.net),
        on: Some((p2sh_address(on.0, w.net), on.1)),
        deadline: last,
        coin: coin.clone(),
        rate: crate::ocmds::rate_paid(sg.fee, sg.mass.priority_mass),
    };
    state.unwaited.push(u.to_json());
}

/// Duty 5: a point nobody answered within the period lapses (both bonds back); a dispute that landed too late is
/// dismissed.
fn lapse_or_dismiss(w: &Watch, node: &mut N, pool: &mut Vec<KeyUtxo>, l: &Loaded, q: &Pointed, landed: u64, dismiss: bool) -> R<()> {
    let coin = coin_of(w, pool)?;
    let lib = l.lib;
    let obj = OLive { daa: landed, ..live(l, *q) };
    let on = match &l.obj {
        BilateralObj::Pointed { on, said, .. } => (on.clone(), said.clone()),
        _ => return Err("not a disputed statement".into()),
    };
    if dismiss {
        let s = script(w, &lib, "KpfStmtDisputeDismiss", node)?;
        let b = tb::bilateral_dismiss(&lib, &obj, &s, w.funder, payer(w, &coin)).map_err(e)?;
        println!("dismiss: the dispute landed after the last time to dispute");
        // (At the relay floor: a late dispute is never lapsed, and a dismiss an answer comes before does not land. T35-1.)
        send(w, node, "statement dismiss", b, None, &lib, &[Made2::Obj(0, BilateralObj::Statement { on: on.0, st: q.dismissed(), said: on.1 }, None), Made2::Script(1, "KpfStmtDisputePoint")]).map(|_| ())
    } else {
        let s = script(w, &lib, "KpfStmtDisputeLapse", node)?;
        let b = tb::bilateral_lapse(&lib, &obj, &s, payer(w, &coin)).map_err(e)?;
        println!("lapse: nobody answered the point {} within the period: the position again, both bonds back", q.point);
        send(w, node, "statement lapse", b, Some(Bound::Race), &lib, &[Made2::Obj(0, BilateralObj::Position(on.0), None), Made2::Script(1, "KpfStmtDisputePoint")]).map(|_| ())
    }
}

/// Duty 6: the other side liquidated where it stands below its maintenance less the tolerance at the newest grid
/// reading of its markets (a price a market, of one time: review IR22-1), and the watched side's own cooldown passed
/// (`position liquidate --prices`, the side's key, each row moved against it by its own leg's direction: review IR22-5).
fn liquidate(w: &Watch, _node: &mut N, en: &Entry, x: &Bilateral, now: i64) -> R<()> {
    let Some(mine) = [SIDE_A, SIDE_B].into_iter().find(|s| x.key_of(*s).is_some_and(|k| w.me.contains(&k) && w.keys.has(&k))) else { return Ok(()) };
    // (The hold's "lie seen", decision 208: no priced statement of the loop's own on a market whose committee lied.)
    if let Some(why) = hold::lie_seen(w, &x.legs, now) {
        println!("liquidate: {} is not stated: {why}", en.path);
        return Ok(());
    }
    // (A position of several markets waits for a reading of each at one grid time: said, not alarmed.)
    if let Err(why) = readings_at(w, &x.legs, 0) {
        println!("liquidate: {} is not judged yet: {why}", en.path);
        return Ok(());
    }
    let Some((other, t0, prices)) = liquidation_due(w, x, en.l.f.amount as i64, now) else { return Ok(()) };
    if x.bond_of(mine) > w.bond_max.get() {
        return Err(format!("its bond is {} KAS, above --bond-max", fmt_kas(x.bond_of(mine) as i128)));
    }
    let shown: Vec<String> = prices.iter().map(|p| format!("{} KAS", fmt_kas(*p as i128))).collect();
    println!("liquidate: side {} of {} stands below its maintenance less the tolerance at {} (grid time {t0}; now {now}; a price a leg, each its market's reading moved against you by its own leg's direction): the least step that restores it, else the whole", side_word(other), en.path, shown.join(", "));
    let mut b = w.a.with_only(&["funder", "funding", "node", "network", "submit", "out-dir", "no-save", "key", "fee-rate", "fee-max"]);
    b.command = "position liquidate".into();
    b.set("position", &en.path);
    b.set("side", if other == SIDE_A { "a" } else { "b" });
    // (The loop's own readings, held by it: `--force` holds them to nothing more.)
    b.set("prices", &prices.iter().map(|p| format!("{p}s")).collect::<Vec<_>>().join(","));
    b.set("force", "");
    b.set("t0", &t0.to_string());
    // (Not waited for: the round goes on, and the next looks at it. Review T36-3.)
    b.set("no-wait", "");
    if let Some(p) = script_file(w, "KpfBiState") {
        b.set("script", &p);
    }
    crate::reserve_cmds::picks_anew();
    crate::bilateral_cmds::state_cmd(&b, KIND_POSITION_LIQUIDATE)
}


/// Review IR22-3: the coins of the loop's own key of no side (the bonds and the tickets' fees of the executions it stated,
/// paid at their applies) moved to the funder, one transaction a coin, each paying its own fee; while an execution of it
/// may still be applied (`State::executor_until`), with a node and `--submit`: one call to the node a round then, none
/// otherwise.
fn executor_swept(w: &Watch, node: &mut N, state: &State, now: i64, alarms: &mut Vec<String>) {
    let Some((key, _)) = w.executor else { return };
    if now > state.executor_until || !w.a.has("submit") {
        return;
    }
    let listed = match node.as_mut().map(|n| n.utxos(&[p2pk_address(&key, w.net)])) {
        Some(Ok(l)) => funding_utxos(&l, &key),
        Some(Err(x)) => {
            alarms.push(format!("the coins of the loop's own key of no side were not looked at: {x}"));
            return;
        }
        None => return,
    };
    took(w);
    let free: Vec<KeyUtxo> = listed.into_iter().filter(|c| c.amount as i64 >= kpf_protocol::bilateral::PAY_MIN && !w.rt.spent.borrow().contains(&c.outpoint)).collect();
    for c in free {
        let sa = send_args(w);
        let r = crate::ocmds::killed(&sa, &c, w.funder, &w.keys, kpf_protocol::tx::MIN_FEE_RATE).and_then(|sg| crate::ocmds::finish_signed(&sa, "the loop's own key of no side: its coin moved to the funder (review IR22-3)", &sg, w.net, node, true));
        match r {
            Ok(()) => println!("exits: {} KAS of the loop's own key of no side (an execution's bond and fee) moved to the funder", fmt_kas(c.amount as i128)),
            Err(x) if x.contains("already") => {}
            Err(x) => alarms.push(format!("a coin of the loop's own key of no side ({}:{}, {} KAS) was not moved to the funder: {x}", c.outpoint.transaction_id, c.outpoint.index, fmt_kas(c.amount as i128))),
        }
    }
    took(w);
}

/// How long the loop's last merge or net holds back the next, in DAA (ten seconds): the positions it took are read spent by
/// then, or it did not land and the job tries again.
const MERGE_WAIT: i64 = 100;

/// Duty 7, the merge and the net (docs/DESIGN-SORT-LIVE.md, "As built, the merge by default", and "As built, the
/// corrections of review IR22"): one pass of `bilateral_cmds::merge_or_net` over the positions of the watched keys that
/// the loop has read (no call to the node for them), one transaction. It is housekeeping and comes last in the round, but
/// no longer waits for a quiet round (review IR22-2, as built): it funds itself from a coin of the round's record that no
/// send of the loop's own spends (`ocmds::Ledger`), the smallest that landed late enough (`coin_for`), and takes no
/// position a send of the loop's own spends while it waits (a step, an exit, a withdrawal or an out of this round or of
/// one before) nor one an out of the sort kept holds (`state.outs`: its two positions are the node's until it lands or
/// is killed). One merge or net at a time: not while its own last has not been seen landed (`MERGE_WAIT`; the library
/// holds one copy of each of `KpfBiMerge` and `KpfBiNet`). It merges positions of any markets: the 183 loop liquidates a
/// position of several markets since review IR22-1, and its job `exits` keeps one ticket a market, each on its market's
/// leg at that market's levels, and places again those a merge ends (docs/DESIGN-LAYOUT-W3.md, "As built, a ticket a
/// market"). It makes no merge that would end a ticket of the loop's own keys that the loop would not place again
/// (`merge_keeps`): its leg would have no stop; nor one that adds another market to a position on which a stop or a take
/// closes the whole position (`merge_wholes`: it would close that market's legs too). A position whose side a note of the
/// keys offers is
/// left as it is, a merge that would lift a bond above a said `--bond-max` is not made, and where `net` is not named only
/// a net that moves no fee and leaves no surplus is. What the node refuses because another send took the coin or the
/// position is not an alarm: the duty is tried again soon.
#[allow(clippy::too_many_arguments)]
fn merge_net(w: &Watch, state: &mut State, all: &[Entry], pool: &[KeyUtxo], now: i64, alarms: &mut Vec<String>, unfinished: &mut Vec<String>) {
    took(w);
    // (What a send of the loop's own spends while it waits, and the positions an out of the sort that is kept holds.)
    let busy: HashSet<TransactionOutpoint> = w.rt.spent.borrow().iter().copied().chain(state.outs.iter().filter_map(crate::sort_cmds::OutSent::from_json).flat_map(|o| [o.two[0].1, o.two[1].1])).collect();
    let positions: Vec<(String, OLive<Bilateral>)> = all
        .iter()
        .filter_map(|en| match &en.l.obj {
            BilateralObj::Position(x) if (w.me.contains(&x.a_key) || w.me.contains(&x.b_key)) && !busy.contains(&en.l.f.op) => Some((en.path.clone(), live(&en.l, x.clone()))),
            _ => None,
        })
        .collect();
    if let Some((took_ops, at)) = state.merged.clone() {
        if now < at + MERGE_WAIT && all.iter().any(|en| took_ops.contains(&en.l.f.op)) {
            return;
        }
    }
    state.merged = None;
    if positions.is_empty() {
        return;
    }
    let offers: Vec<BilateralOffer> = all.iter().filter_map(|en| if let BilateralObj::Offer(o) = &en.l.obj { Some(*o) } else { None }).collect();
    let mut b = w.a.with_only(&["funder", "funding", "node", "network", "submit", "out-dir", "no-save", "key", "fee-rate", "fee-max", "watch-for"]);
    b.set("jobs", &w.jobs.iter().filter(|j| ["merge", "net"].contains(j)).copied().collect::<Vec<_>>().join(","));
    for (flag, name) in [("merge-script", "KpfBiMerge"), ("net-script", "KpfBiNet"), ("net-fee-script", "KpfBiNetHoldingFee")] {
        if let Some(p) = script_file(w, name) {
            b.set(flag, &p);
        }
    }
    // (The coins of the round no send of the loop's own spends: as listed, and the change its sends wrote.)
    let coins: Vec<KeyUtxo> = {
        let spent = w.rt.spent.borrow();
        let mut v: Vec<KeyUtxo> = vec![];
        for c in pool.iter().chain(w.rt.change.borrow().iter()) {
            if !spent.contains(&c.outpoint) && !v.iter().any(|x| x.outpoint == c.outpoint) {
                v.push(c.clone());
            }
        }
        v
    };
    if coins.is_empty() {
        return;
    }
    let keep = merge_keeps(w, all, &positions);
    let whole = merge_wholes(w, all, &positions);
    let hk = crate::bilateral_cmds::Housekeeping { bond_max: w.bond_said.then(|| w.bond_max.get()), plain_net: !w.a.has("jobs"), keep: &keep, whole: &whole, coins: &coins };
    match crate::bilateral_cmds::merge_or_net(&b, &w.me, positions, &offers, Some(&hk)) {
        Ok(done) => {
            if !done.took.is_empty() {
                state.merged = Some((done.took, now));
            }
            // (Said once for each merge left and why.)
            for (p, q, why) in &done.held {
                let line = format!("merge: {p} and {q} are left as they are: {why}");
                if w.rt.merge_held.borrow_mut().insert(line.clone()) {
                    println!("{line}");
                }
            }
            // (Said once for each time it waits for: a coin of the funder lands with any send of its.)
            match done.waits {
                Some(t) if w.rt.merge_waits.replace(t) != t => println!("merge: waits for a coin of the funder that landed at or after DAA {t} (a position that carries a position cooldown asks one that landed two max delays after it did; the funder's next send writes one)"),
                None => w.rt.merge_waits.set(0),
                _ => {}
            }
            alarms.extend(done.said);
        }
        Err(x) if refused_input(&x) || x.contains("already") => unfinished.push(format!("the merge or net waits for a coin, a position or a copy another send took ({x})")),
        Err(x) => alarms.push(format!("the merge or net was not sent: {x}")),
    }
    took(w);
}

/// The live tickets on `positions` that no merge may end (docs/DESIGN-LAYOUT-W3.md, "As built, a ticket a market"), each
/// with its file and why. A merge keeps, a side, the birth and time of the input whose time is later and ends the other
/// input's tickets, and all of the side's where it signs (build BIRTH, "The rules", 3); the job `exits` places the ended
/// ones again at the folder's levels, one a market. A ticket of a key the loop holds that it would not place again (the
/// job `exits` is off; the ticket carries a time, which the loop never writes; or no levels of its leg's market and
/// direction are kept in `exits.json`: a ticket placed without `--dir`) would leave its leg with no stop: the merge that
/// ends it is not made (`bilateral_cmds::Housekeeping::keep`), of any markets. The net still takes such a position: it
/// copies the births and the side's time, and a ticket stands on the leg it binds.
fn merge_keeps(w: &Watch, all: &[Entry], positions: &[(String, OLive<Bilateral>)]) -> Vec<(kpf_protocol::exit::ExitNote, String)> {
    use crate::exit_cmds as xc;
    let levels = xc::levels_read(&w.dir);
    let mut out = vec![];
    for en in all {
        let BilateralObj::Offer(o) = &en.l.obj else { continue };
        let Some(n) = xc::note_of(o) else { continue };
        if !(w.me.contains(&n.key) && w.keys.has(&n.key)) {
            continue;
        }
        let Some((x, on)) = positions.iter().find_map(|(_, x)| n.on_183(&x.s).map(|on| (x, on))) else { continue };
        let Some(leg) = x.s.legs.get((on.k as usize).wrapping_sub(1)) else { continue };
        let why = if !w.jobs.contains(&"exits") {
            "the job exits is off".to_string()
        } else if on.after > 0 {
            "it carries a time (close by anyone), which the loop never writes".to_string()
        } else if !xc::side_long_in(&x.s, n.side, on.k).is_some_and(|lg| levels.iter().any(|l| l.market == leg.market && l.long == lg)) {
            format!("no levels of its market and direction are kept in {}: it was placed without --dir", xc::LEVELS_FILE)
        } else {
            continue;
        };
        out.push((n, format!("your ticket {} on leg {} ({why}) is one the loop would not place again, and the merge would end it (each side keeps the birth of one input), so its leg would have no stop. Keep its market's levels (`position exit --stop ... --dir`), or merge by hand (`position merge`)", en.path, on.k)));
    }
    out
}

/// The positions of `positions` on which a stop or a take closes the whole position (docs/DESIGN-LAYOUT-W3.md, "As built,
/// a ticket a market"), each with why: a live ticket in the folder, of any key, whose level keeps nothing or which
/// carries a time; or the folder's levels (`exits.json`) of a market and direction a watched key's side holds there,
/// whose stop or take keeps nothing. A close is of the whole position and no statement closes one leg, so a merge that
/// adds another market's legs would have such a stop close them too, which it was never set for. The loop does not change
/// what a stop does on its own: it makes no such merge (`bilateral_cmds::Housekeeping::whole`); within one market it
/// merges as before, and a merge by hand (`position merge`) is the user's own.
///
/// Lifted for a position of a library that holds the leg out (docs/DESIGN-LEG-OUT.md, 4.5 and 13, questions 2 and 10:
/// `lib_takes_out`): there such a stop takes its own market's leg out, whoever merges, and a close is of a position of
/// one leg alone. It stays for a position of a library written before, which keeps its scripts and its stops' meaning.
fn merge_wholes(w: &Watch, all: &[Entry], positions: &[(String, OLive<Bilateral>)]) -> Vec<(TransactionOutpoint, String)> {
    use crate::exit_cmds as xc;
    let levels = xc::levels_read(&w.dir);
    let tail = "merged with a position of another market, it would close that market's legs too (a close is of the whole position), which it was never set for, and the loop does not change what a stop does on its own. A level that keeps units parts its own market's leg alone; or merge by hand (`position merge`). The position's library is one written before the leg out (docs/DESIGN-LEG-OUT.md), or none of its copies was found";
    let mut out = vec![];
    for (path, x) in positions {
        let lib = all.iter().find(|en| en.path == *path).map(|en| en.l.lib);
        if lib.is_some_and(|lib| lib_takes_out(w, &lib)) {
            continue;
        }
        let ticket = all.iter().find_map(|en| {
            let BilateralObj::Offer(o) = &en.l.obj else { return None };
            let n = xc::note_of(o)?.on_183(&x.s)?;
            let whole = (n.lo > 0 && n.keep_lo == 0) || (n.hi > 0 && n.keep_hi == 0) || n.after > 0;
            let whose = if w.me.contains(&n.key) { "your" } else { "the counterparty's" };
            whole.then(|| format!("{whose} ticket {} on leg {} closes the whole position (a level that keeps nothing, or a time): {tail}", en.path, n.k))
        });
        let kept = || {
            xc::ticket_legs(&x.s).into_iter().find_map(|(k, _)| {
                let leg = x.s.legs[k as usize - 1];
                [SIDE_A, SIDE_B].into_iter().filter(|s| x.s.key_of(*s).is_some_and(|key| w.me.contains(&key))).find_map(|side| {
                    let long = xc::side_long_in(&x.s, side, k)?;
                    let lv = levels.iter().find(|l| l.market == leg.market && l.long == long)?;
                    ((lv.stop > 0 && lv.stop_keep == 0) || (lv.take > 0 && lv.take_keep == 0)).then(|| format!("the levels of market {} kept in {} for your {} side close the whole position (a stop or a take that keeps nothing): {tail}", &to_hex(&leg.market)[..16], xc::LEVELS_FILE, if long { "long" } else { "short" }))
                })
            })
        };
        if let Some(why) = ticket.or_else(kept) {
            out.push((x.op, why));
        }
    }
    out
}

/// Whether the library `lib` holds the leg out (docs/DESIGN-LEG-OUT.md, 4.5 and 13, question 10): a copy of `KpfBiStateCut`
/// of this tool's bytes under it, among the copies of `--scripts DIR` or at the node. A library written before holds
/// none (its scripts are of other bytes, and a library is operated only by the tool of its own scripts' bytes:
/// review IR17-2). False where neither tells, so that the guard stays.
fn lib_takes_out(w: &Watch, lib: &[u8; 32]) -> bool {
    if w.rt.takes_out.borrow().contains(lib) {
        return true;
    }
    let Ok(code) = tb::code_of("KpfBiStateCut") else { return false };
    let mut found = w.a.get("scripts").is_some_and(|d| {
        std::fs::read_dir(d).into_iter().flatten().flatten().any(|f| {
            let p = f.path();
            p.to_string_lossy().ends_with("script-KpfBiStateCut.json") && crate::files::ObjFile::load(&p.display().to_string()).is_ok_and(|o| o.redeem == code && o.covenant_id.as_bytes() == *lib)
        })
    });
    if !found && w.a.has("node") {
        if let Ok(mut node) = crate::cmds::connect(&w.a) {
            found = crate::tcmds::found(&mut node, w.net, code.to_vec(), lib, "copy of the script KpfBiStateCut", "script").is_ok();
        }
    }
    if found {
        w.rt.takes_out.borrow_mut().insert(*lib);
    }
    found
}

/// Duty 7b, the sort (docs/DESIGN-SORT-LIVE.md, 4.2, 12.4 and "As built, S1"), the participant's own loop: where a key of
/// its own is in the middle of two positions of both margins in the position in DIR (one leg each, one market and terms,
/// long against one participant and short against another), the out of the pair 4.2 takes first (equal units, then the
/// largest; pairs that have not rested a minute left), at its market's newest reading of the grid no older than the max
/// delay, where both of the key's lines stand above their lines there (IR18-8); signed by its key to send it at once
/// (`position out`, IR18-3), one out a round. With `--withdraw-first`, before its outs, each position of the key's
/// middles it never stated on (its time even: a statement makes it odd for good) is withdrawn to its floor at that
/// reading where that frees 0.1 KAS or more (`position withdraw`), all of them at one grid time; the outs follow once
/// they are applied and have rested.
///
/// Review IR21-3 (12.4): each out sent is kept in the loop's state until it lands; one that has not landed by its
/// reading's time and max delay while both its positions stand is killed, its coin spent to the middle's own key
/// (`outs_kept`). While one is kept the job sends nothing else: no other out, no withdrawal (their coins would race
/// it); once the kill lands, the pair is sorted again.
fn sort(w: &Watch, node: &mut N, state: &mut State, all: &[Entry], now: i64, retry: &mut Vec<u64>) -> R<()> {
    if outs_kept(w, node, state, now, retry)? {
        return Ok(());
    }
    let positions: Vec<(&Entry, OLive<Bilateral>)> = all.iter().filter_map(|en| match &en.l.obj { BilateralObj::Position(x) if x.legs.len() == 1 && !x.flagged() => Some((en, live(&en.l, x.clone()))), _ => None }).collect();
    let lives: Vec<OLive<Bilateral>> = positions.iter().map(|(_, l)| l.clone()).collect();
    let script = |name: &str| script_file(w, name);
    let base = || w.a.with_only(&["funder", "funding", "node", "network", "submit", "out-dir", "no-save", "key", "fee-rate", "fee-max"]);
    for k in w.me.iter().filter(|k| w.keys.has(k)) {
        if w.a.has("withdraw-first") {
            let middle: Vec<usize> = (0..lives.len()).filter(|i| lives.iter().enumerate().any(|(j, y)| *i != j && (kpf_protocol::sort::middle_of(&lives[*i].s, &y.s).is_some_and(|m| m.k == *k) || kpf_protocol::sort::middle_of(&y.s, &lives[*i].s).is_some_and(|m| m.k == *k)))).collect();
            // (Review IR22-2: each withdrawal on a coin of its own or chained, all of this round at one grid time; one
            // that fails is said, the others are sent.)
            let mut stated = 0;
            let mut failed: Vec<String> = vec![];
            for i in middle {
                let x = &lives[i].s;
                let side = if x.a_key == *k { SIDE_A } else { SIDE_B };
                let mine = x.time_of(side).unwrap_or(0);
                if mine % 2 != 0 {
                    continue;
                }
                let Some((t0, p, log)) = newest(w, &x.legs[0].market) else { continue };
                if now - t0 > x.t.late_daa || t0 < mine || x.take_max_at(side, &[p], t0) < kpf_protocol::bilateral::PAY_MIN {
                    continue;
                }
                println!("sort: the middle withdraws {} first, side {}, at {} KAS (grid time {t0}): the outs follow once it is applied. A statement of the side's own writes its time: its tickets' stops are not executed for two lives of a statement after it (t0 + 2,601 DAA, about 260 s: docs/DESIGN-LAYOUT-W3.md 4.1, review IR22-3)", positions[i].0.path, side_word(side), fmt_kas(p as i128));
                let mut b = base();
                b.command = "position withdraw".into();
                b.set("position", &positions[i].0.path);
                b.set("side", if side == SIDE_A { "a" } else { "b" });
                b.set("feed-log", &log);
                b.set("price", &format!("{p}s"));
                b.set("t0", &t0.to_string());
                b.set("no-wait", "");
                if let Some(s) = script("KpfBiState") {
                    b.set("script", &s);
                }
                crate::reserve_cmds::picks_anew();
                match crate::bilateral_cmds::state_cmd(&b, KIND_POSITION_WITHDRAW) {
                    Ok(()) => stated += 1,
                    Err(x) => failed.push(format!("the withdrawal first of {} was not sent: {x}", positions[i].0.path)),
                }
            }
            if !failed.is_empty() {
                return Err(failed.join("; "));
            }
            if stated > 0 {
                return Ok(());
            }
        }
        for (i, j, _, o) in kpf_protocol::sort::outs_of(&lives, k, now) {
            let (p, q) = (&lives[i].s, &lives[j].s);
            let Some((t0, x, _)) = newest(w, &p.legs[0].market) else {
                println!("sort: no reading of the market of {}: no out", positions[i].0.path);
                continue;
            };
            if now - t0 > p.t.late_daa {
                continue;
            }
            if let Some((which, due, line)) = kpf_protocol::sort::k_below_line(p, q, x) {
                println!("sort: no out of {} and {}: the middle's line in {which} stands below its line at {} KAS (due {} KAS, line {} KAS), its counterparty's to liquidate (IR18-8)", positions[i].0.path, positions[j].0.path, fmt_kas(x as i128), fmt_kas(due as i128), fmt_kas(line as i128));
                continue;
            }
            let (long, short) = if o.middle.long_in_p { (i, j) } else { (j, i) };
            println!("sort: the out of {} and {} at {} KAS (grid time {t0}), signed to send it at once", positions[long].0.path, positions[short].0.path, fmt_kas(x as i128));
            let mut b = base();
            b.command = "position out".into();
            b.set("long", &positions[long].0.path);
            b.set("short", &positions[short].0.path);
            b.set("price", &format!("{x}s"));
            b.set("no-wait", "");
            if let Some(s) = script("KpfBiOut") {
                b.set("script", &s);
            }
            crate::reserve_cmds::picks_anew();
            let r = crate::sort_cmds::out_cmd(&b);
            // (Review IR21-3: kept until it lands; past its reading's time and max delay, unlanded, its coin is spent.)
            for mut o in crate::sort_cmds::sent_take() {
                o.deadline = t0 + p.t.late_daa;
                println!("sort: the out {} is kept until it lands: where it has not by DAA {} (its reading's time and max delay) and both positions stand, its coin is spent to the middle's own key, so that no signed out stays valid (docs/DESIGN-SORT-LIVE.md 12.4, review IR21-3)", o.tx.id(), o.deadline);
                retry.push((o.deadline + 1) as u64);
                state.outs.push(o.to_json());
            }
            return r;
        }
    }
    Ok(())
}

/// Review IR21-3 (docs/DESIGN-SORT-LIVE.md 12.4): the outs the job sort sent and has not seen land, one call to the node
/// each. One of which a position it spends stands no more is done with: it landed, or another transaction took that
/// position first, and it never lands again. One whose coin is spent while both its positions stand is dead (its kill
/// landed, or another send of the key spent the coin): its files go to `dry-run/`, as a transaction that never landed.
/// One within its reading's time and max delay is left to land. One past it while both positions stand and its coin is
/// unspent is killed: that coin is spent to the middle's own key, at a rate above the out's, as the replacement of the
/// out where the node holds it waiting; nobody who holds the out (a node, a peer) can land it after, on the middle's
/// limit. Returns whether one is kept.
fn outs_kept(w: &Watch, node: &mut N, state: &mut State, now: i64, retry: &mut Vec<u64>) -> R<bool> {
    let mut keep = vec![];
    let mut failed = vec![];
    for v in std::mem::take(&mut state.outs) {
        let Some(o) = crate::sort_cmds::OutSent::from_json(&v) else {
            failed.push("an out the job sort sent is kept in the loop's state in a form not read: look at it by hand (its coin, spent to your own key, kills it)".to_string());
            continue;
        };
        let id = o.tx.id();
        let Some(n) = node.as_mut() else {
            keep.push(v);
            continue;
        };
        let r_at = o.tx.outputs.first().and_then(|x| kpf_protocol::network::spk_address(&x.script_public_key, w.net));
        let mut addrs = vec![o.two[0].0.clone(), o.two[1].0.clone(), p2pk_address(&o.coin.key, w.net)];
        addrs.extend(r_at);
        let list = match n.utxos(&addrs) {
            Ok(l) => l,
            Err(x) => {
                failed.push(format!("the out {id} was not looked at: {x}"));
                keep.push(v);
                continue;
            }
        };
        let stands = |op: &TransactionOutpoint| list.iter().any(|x| x.op == *op);
        if stands(&TransactionOutpoint { transaction_id: id, index: 0 }) {
            println!("sort: the out {id} landed: R stands");
            continue;
        }
        if !stands(&o.two[0].1) || !stands(&o.two[1].1) {
            println!("sort: the out {id} is done with: a position it spends stands no more (another transaction took it first, or the out landed and R was spent on at once), so it never lands again");
            continue;
        }
        if !stands(&o.coin.outpoint) {
            let moved = dry_files(w, &id);
            println!("sort: the out {id} is dead: its coin {}:{} is spent and both positions stand (its kill landed, or another send of the key spent the coin); {moved} file(s) of it moved to dry-run/, and the pair is sorted again", o.coin.outpoint.transaction_id, o.coin.outpoint.index);
            continue;
        }
        if now <= o.deadline {
            println!("sort: the out {id} has not landed yet: killed where it has not by DAA {}", o.deadline);
            retry.push((o.deadline + 1) as u64);
            keep.push(v);
            continue;
        }
        let held = match n.waiting(&id.to_string()) {
            Ok(h) => h,
            Err(x) => {
                failed.push(format!("the node did not say whether it holds the out {id}: {x}"));
                false
            }
        };
        let mut sa = send_args(w);
        if held {
            sa.set("replace", "");
        }
        println!("sort: the out {id} has not landed by DAA {} (its reading's time and max delay) and both positions stand: killed. Its coin {}:{} ({} KAS) is spent to the middle's own key{}, so that nobody who holds the out can land it on the middle's limit (docs/DESIGN-SORT-LIVE.md 12.4, review IR21-3); the pair is sorted again once the kill lands", o.deadline, o.coin.outpoint.transaction_id, o.coin.outpoint.index, fmt_kas(o.coin.amount as i128), if held { ", as the replacement of the out the node holds waiting" } else { "" });
        match crate::ocmds::killed(&sa, &o.coin, o.coin.key, &w.keys, o.rate + 1).and_then(|sg| crate::ocmds::finish_signed(&sa, "position out: its kill (its coin spent to the middle's own key)", &sg, w.net, node, true)) {
            Ok(()) => {}
            // (Its kill of an earlier round, or another send of the coin, waits at the node: looked at again.)
            Err(x) if x.contains("already") => println!("sort: the kill of the out {id} is not sent again: {x}"),
            Err(x) => failed.push(format!("the out {id} has not landed by DAA {} and its kill was not sent: {x}. Spend its coin {}:{} to your own key by hand", o.deadline, o.coin.outpoint.transaction_id, o.coin.outpoint.index)),
        }
        retry.push((now + RETRY_DAA) as u64);
        keep.push(v);
    }
    let kept = !keep.is_empty();
    state.outs = keep;
    if failed.is_empty() {
        Ok(kept)
    } else {
        Err(failed.join("; "))
    }
}

/// The files of the transaction `id` at the top of the out-dir (its own, and those of what it made), moved to its
/// `dry-run/`: a transaction that never landed (review IR21-3). How many.
fn dry_files(w: &Watch, id: &TransactionId) -> usize {
    let (top, dry) = (crate::ocmds::out_dir(&w.a, false), crate::ocmds::out_dir(&w.a, true));
    let tag: String = id.to_string().chars().take(8).collect();
    let Ok(rd) = std::fs::read_dir(&top) else { return 0 };
    let mut moved = 0;
    for f in rd.flatten() {
        let name = f.file_name().to_string_lossy().into_owned();
        if f.path().is_file() && name.starts_with(&format!("{tag}-")) && name.ends_with(".json") && std::fs::create_dir_all(&dry).is_ok() && std::fs::rename(f.path(), dry.join(&name)).is_ok() {
            moved += 1;
        }
    }
    moved
}

/// Duty 8: the participant's own notes cancelled at their expiry and where of no position; with `--reoffer` a note a
/// re-strike set aside is placed again at its price, the old one cancelled first (review T34-2).
fn offers(w: &Watch, _node: &mut N, all: &[Entry], now: i64) -> R<()> {
    let positions: Vec<&Entry> = all.iter().filter(|en| matches!(en.l.obj, BilateralObj::Position(_))).collect();
    for en in all {
        let BilateralObj::Offer(o) = &en.l.obj else { continue };
        // (A ticket of the exit is the job exits', not this one's.)
        if crate::exit_cmds::note_of(o).is_some() {
            continue;
        }
        if !w.me.contains(&o.key) || !w.keys.has(&o.key) {
            continue;
        }
        let of = positions.iter().find(|p| matches!(&p.l.obj, BilateralObj::Position(x) if o.of_position(x)));
        let struck = positions.iter().find(|p| matches!(&p.l.obj, BilateralObj::Position(x) if x.key_of(o.side) == Some(o.key) && !o.of_position(x) && p.l.f.covenant_id == en.l.f.covenant_id));
        let base = ["funder", "funding", "node", "network", "submit", "out-dir", "no-save", "key", "fee-rate", "fee-max"];
        let mut b = w.a.with_only(&base);
        if o.expiry > 0 && o.expiry <= now {
            println!("offers: the note {} reached its expiry (DAA {}): cancelled (a stale note is a free option: review T33's Q9)", en.path, o.expiry);
            b.command = "offer cancel".into();
            b.set("offer", &en.path);
            set_script(w, &mut b, "KpfOfferPlaceBilateral");
            crate::bilateral_cmds::offer_end_cmd(&b, true)?;
            continue;
        }
        if of.is_some() {
            continue;
        }
        match struck {
            Some(p) if w.a.has("reoffer") => {
                println!("offers: the note {} was set aside by a re-strike of the position {}: placed again at its price, {} KAS (--reoffer), the old one cancelled first", en.path, p.path, fmt_kas(o.price as i128));
                let mut b = w.a.with_only(&[&base[..], &["anchor", "registry", "registry-unchecked"]].concat());
                b.command = "offer place".into();
                b.set("position", &p.path);
                b.set("price", &format!("{}s", o.price));
                b.set("gift", &format!("{}s", o.gift));
                if !o.anyone() {
                    b.set("to", &to_hex(&o.to));
                }
                b.set("dir", &w.dir.display().to_string());
                b.set("daa", &now.to_string());
                set_script(w, &mut b, "KpfOfferPlaceBilateral");
                crate::reserve_cmds::picks_anew();
                crate::bilateral_cmds::offer_place_cmd(&b)?;
            }
            _ => {
                println!("offers: the note {} is of no position of the folder: cancelled (a re-strike sets a note aside, and it is taken again where the position comes back to its root: review T34-2)", en.path);
                b.command = "offer cancel".into();
                b.set("offer", &en.path);
                set_script(w, &mut b, "KpfOfferPlaceBilateral");
                crate::bilateral_cmds::offer_end_cmd(&b, true)?;
            }
        }
    }
    Ok(())
}

/// Whether the loop knows the registry of another key's position whose ticket it would stake a bond on: the one --registry
/// or --sync-registry begins, each read, or that of a position of its own keys in the folder. Else said once, and the
/// ticket is left: a registry's genesis writes what its maker likes, a library's its maker's scripts.
fn registry_known(w: &Watch, all: &[Entry], lib: &[u8; 32], id: &kaspa_consensus_core::Hash, path: &str) -> bool {
    let read = ["registry", "sync-registry"].iter().filter_map(|f| w.a.get(f)).any(|p| crate::tcmds::tx_file(p).ok().and_then(|t| tb::bilateral_registry_check(&t, lib).ok()) == Some(id.as_bytes()));
    let own = || {
        all.iter().any(|en| en.l.lib == *lib && en.l.f.covenant_id == *id && is_watched(w, &en.l.obj))
            || opt::folder(w).0.iter().any(|en| en.l.lib == *lib && en.l.f.covenant_id == *id && opt::watched(w, &en.l.obj))
            || token::folder(w).0.iter().any(|en| en.l.lib == *lib && en.l.f.covenant_id == *id && token::watched(w, &en.l.obj))
    };
    if read || own() {
        return true;
    }
    let line = format!("exits: another key's ticket {path} is left: its registry is neither --registry's nor that of a position of yours, and nobody read what its genesis wrote (give --registry REGISTRY-tx.json)");
    if w.rt.merge_held.borrow_mut().insert(line.clone()) {
        println!("{line}");
    }
    false
}

/// Duty 9: the exit's tickets (docs/DESIGN-EXIT-ONE.md 2.9, 4.3). A ticket whose trigger holds at the market's newest
/// reading is executed (`exit_cmds::execute_other`: `position exit --execute`, the side's close through the note, the
/// funder the stater): another key's (an Executor's duty, open to a delegate) at the line, half the tolerance past the
/// level, once the reading is past it by that less the spread a stater is held to and a margin (`exit_cmds::executed_at`),
/// within `--exit-bonds` KAS of bonds staked at once (the funder's exits not yet applied counted: review IR14-7); the
/// participant's own at its reading moved against it (as the loop states
/// its own ends) where that passes the trigger, else by its own close at the level and the note spent after. Of the
/// participant's own keys, in one transaction each (`KpfOfferPlaceBilateral.replace`, three in and three out; review
/// IR12-9: a dead note is only dormant): every dead ticket spent at once, its coins moved into the ticket of a side of
/// that key with none at the levels kept for its market and direction (`DIR/exits.json`), or back to the key; a ticket a
/// week from ninety idle days written again; the sides still with none given one by `placeMany`, as many a transaction
/// as a block's storage mass takes (a ticket is an output under the registry's id: nine of 1 KAS). As corrected after
/// review IR14: a ticket that fits the position a standing statement or disputed point binds is not dead (IR14-3); a
/// side's ticket is renewed three times in a row at the most, then the loop places none for it and says so every round
/// until a ticket of it stands again (IR14-1, docs/DESIGN-EXIT-ONE.md 2.7).
fn exits(w: &Watch, _node: &mut N, all: &[Entry], now: i64) -> R<()> {
    use crate::exit_cmds::{self as xc, Pos};
    use kpf_protocol::exit::ExitNote;
    let positions: Vec<(&Entry, Pos)> = all.iter().filter_map(|en| xc::pos_of(&en.l.obj).map(|p| (en, p))).collect();
    // (Review IR14-3: the positions standing statements and disputed points bind. A ticket that fits one is the
    // ticket of a position that comes back where the statement does not stand: kept, and the side given no other.)
    let pending: Vec<(&Entry, Pos)> = all.iter().filter_map(|en| bound_of(&en.l.obj).map(|p| (en, p))).collect();
    let tickets: Vec<(&Entry, ExitNote)> = all.iter().filter_map(|en| if let BilateralObj::Offer(o) = &en.l.obj { crate::exit_cmds::note_of(o).map(|n| (en, n)) } else { None }).collect();
    let levels = xc::levels_read(&w.dir);
    let base = ["funder", "funding", "node", "network", "submit", "out-dir", "no-save", "key", "fee-rate", "fee-max"];
    let mine = |k: &[u8; 32]| w.me.contains(k) && w.keys.has(k);
    let side_flag = |s: i64| if s == SIDE_A { "a" } else { "b" };
    let script_of = |name: &str| -> Option<String> {
        let mut b = w.a.with_only(&[]);
        set_script(w, &mut b, name);
        b.get("script").map(String::from)
    };
    let budget = if w.a.has("exit-bonds") { crate::cmds::price(&w.a, "exit-bonds")? } else { EXIT_BONDS_DEFAULT };
    // (Review IR14-7: the budget is of the bonds staked at once, the funder's exits of other keys' tickets not yet
    // applied counted, not of a round's.)
    let mut bonds = staked_on_exits(w, all) + opt::staked_on_exits(w) + token::staked_on_exits(w);
    let mut failed: Vec<String> = vec![];
    // (The positions a statement of this round spends, a close or a part; of them, those closed whole. A part leaves the
    // position, and the side's other tickets on it, one a market, stand: docs/DESIGN-LAYOUT-W3.md, "As built, a ticket a
    // market".)
    let mut closing: Vec<String> = vec![];
    let mut closed: Vec<String> = vec![];
    let mut spent: Vec<String> = vec![];
    // (Review IR21-4: a ticket fits twins by descent, and covers one of them.)
    let cover = covers(&tickets, &positions, &[], &[]);
    // (a) A ticket whose trigger holds: executed, on the position it covers, or on the next that holds it where that one
    // is closing this round (review IR21-4). One statement a position a round: a side's second ticket there, of another
    // market, waits for the next.
    for (ten, n) in &tickets {
        let open = |pen: &Entry, p: &Pos| p.holds(n) && !closing.contains(&pen.path);
        let first = positions.iter().find(|(pen, p)| open(pen, p) && cover.get(&ten.path).is_some_and(|c| c.0 == pen.path));
        let Some((pen, pos)) = first.or_else(|| positions.iter().find(|(pen, p)| open(pen, p))) else { continue };
        // (The ticket's leg at its place on this position: docs/DESIGN-LAYOUT-W3.md, 4.2.)
        let Some(n) = pos.on(n) else { continue };
        let n = &n;
        let x = pos.x();
        // (The ticket's leg k: its market's reading fires the levels, docs/DESIGN-LAYOUT-W3.md 3.2.)
        let Some(first) = x.legs.get((n.k as usize).wrapping_sub(1)) else { continue };
        // (Every leg at its market's reading of that one grid time: one price a market, never one of another time (review
        // IR22-1; T42-8 on the 249 form). A market with no reading of it holds the ticket back a round.)
        let (t0, read) = match readings_at(w, &x.legs, n.k as usize) {
            Ok(Some(r)) => r,
            Ok(None) => continue,
            Err(why) => {
                println!("exits: the ticket {} waits: {why}", ten.path);
                continue;
            }
        };
        let p = read[(n.k - 1) as usize];
        // (A reading older than the max delay states nothing; nothing is stated before the side's time.)
        if now - t0 > x.t.late_daa || t0 < x.time_of(n.side).unwrap_or(0) {
            continue;
        }
        let script = script_of(match pos {
            Pos::Two(_) => "KpfBiState",
            Pos::Either(e) => e.named("KpfBiStateBehind"),
        });
        // (Review IR22-3: through the ticket by a key of no side of this position: the funder, else the loop's own key of
        // no side; a part by a side's key writes that side's time, and the stop on what stays would wait two lives of a
        // statement. None of these: the ticket is left to another Executor.)
        let stater = if x.key_of(SIDE_A) == Some(w.funder) || x.key_of(SIDE_B) == Some(w.funder) { w.executor.as_ref().map(|(k, f)| (*k, Some(f.clone()))) } else { Some((w.funder, None)) };
        // (Review IR22-5: each row at its own market's reading moved against the stater by its own leg's direction (none
        // for a key of no side, held to the spread both ways); leg k, and every leg of its market and direction, at `at`.)
        let rows = |at: i64, by: &[u8; 32]| -> Vec<i64> {
            let up_k = kpf_protocol::thin::stater_favours_up(by, &x.a_key, &x.b_key, first);
            x.legs.iter().zip(&read).map(|(l, r)| {
                let up = kpf_protocol::thin::stater_favours_up(by, &x.a_key, &x.b_key, l);
                if l.market == first.market && up == up_k { at } else { shade_up(*r, up, l, x.t.g_bps) }
            }).collect()
        };
        // (The room past the level a stater of no side is held to: the spread, less where the members' prices the loop
        // holds of that time part by more than nothing (review IR22-7: their band's width), so that its line is proved
        // right where it holds them.)
        let room = |l: &kpf_protocol::cross::XLeg| {
            let (s, _) = spread_known(w, l, x.t.g_bps);
            s - band_width_bps(w, l, t0)
        };
        if !mine(&n.key) && !registry_known(w, all, &pen.l.lib, &pen.l.f.covenant_id, &ten.path) {
            continue;
        }
        if !mine(&n.key) {
            // (Another key's: the line, once the reading is past the level by half the tolerance less the spread and
            // a margin; within the round's budget of bonds.)
            let Some(at) = xc::executed_at(n, p, t0, x.t.g_bps, room(first)) else { continue };
            let Some((by, file)) = stater.clone() else {
                println!("exits: another key's ticket {} is past its level at {} KAS (grid time {t0}): not executed by the funder, a side's key of {} (it would write that side's time), and the loop has no key of its own (review IR22-3)", ten.path, fmt_kas(p as i128), pen.path);
                continue;
            };
            let bond = x.bond_of(n.side);
            if bonds + bond > budget {
                println!("exits: another key's ticket {} is past its level at {} KAS (grid time {t0}): not executed this round, its bond {} KAS beyond what is left of --exit-bonds {} KAS ({} KAS staked on exits not yet applied)", ten.path, fmt_kas(p as i128), fmt_kas(bond as i128), fmt_kas(budget as i128), fmt_kas(bonds as i128));
                continue;
            }
            println!("exits: another key's ticket {} of side {} of {} is past its level at {} KAS (grid time {t0}): executed at {} KAS{}, its fee paid to {} when the close is applied", ten.path, side_word(n.side), pen.path, fmt_kas(p as i128), fmt_kas(at as i128), if file.is_some() { " by the loop's own key of no side (the funder is a side's key: review IR22-3)" } else { "" }, if file.is_some() { "that key, and moved to the funder" } else { "the funder" });
            match xc::execute_other(&w.a.with_only(&base), &ten.path, &pen.path, &rows(at, &by), t0, script, file.as_deref()) {
                Ok(()) => {
                    bonds += bond;
                    closing.push(pen.path.clone());
                    // (A leg out goes on with the other legs: docs/DESIGN-LEG-OUT.md 2.3.)
                    if n.close_fires(at, t0, x.t.g_bps) && !pos.takes_out() {
                        closed.push(pen.path.clone());
                    }
                    spent.push(ten.path.clone());
                    if file.is_some() {
                        w.rt.executed.set(w.rt.executed.get().max(t0 + x.t.late_daa + 4 * x.dispute_period));
                    }
                }
                Err(x) => failed.push(format!("another key's ticket {} was not executed: {x}", ten.path)),
            }
            continue;
        }
        if !xc::own_crossed(n, p, t0) {
            continue;
        }
        // (The participant's own, through the ticket by a key of no side (review IR22-3): at the line, as another key's
        // execution, its fee to that key; the own close at the level below where the ticket's crossed level keeps nothing.)
        let through = stater.as_ref().and_then(|_| xc::executed_at(n, p, t0, x.t.g_bps, room(first)));
        if let (Some(at), Some((by, file))) = (through, stater.clone()) {
            println!("exits: your ticket {} of side {} of {} is crossed at {} KAS (grid time {t0}): closed through it at {} KAS, one transaction, by {} (a key of no side: a part writes no time, and your stop stands on what stays; review IR22-3)", ten.path, side_word(n.side), pen.path, fmt_kas(p as i128), fmt_kas(at as i128), if file.is_some() { "the loop's own key, its fee and bond moved to the funder after the apply" } else { "the funder, its fee to the funder" });
            match xc::execute_other(&w.a.with_only(&base), &ten.path, &pen.path, &rows(at, &by), t0, script, file.as_deref()) {
                Ok(()) => {
                    closing.push(pen.path.clone());
                    // (A leg out goes on with the other legs: docs/DESIGN-LEG-OUT.md 2.3.)
                    if n.close_fires(at, t0, x.t.g_bps) && !pos.takes_out() {
                        closed.push(pen.path.clone());
                    }
                    spent.push(ten.path.clone());
                    if file.is_some() {
                        w.rt.executed.set(w.rt.executed.get().max(t0 + x.t.late_daa + 4 * x.dispute_period));
                    }
                }
                Err(x) => failed.push(format!("the close of {} through its ticket {} was not sent: {x}", pen.path, ten.path)),
            }
            continue;
        }
        // (A level that keeps units never closes the whole by the loop: its part goes through the ticket once the
        // reading is past its line, as above, or not yet. Only the time, or a crossed level that keeps nothing, closes
        // the whole here: docs/DESIGN-LAYOUT-W3.md 4.)
        if !((n.after > 0 && t0 >= n.after) || (n.lo > 0 && p <= n.lo && n.keep_lo == 0) || (n.hi > 0 && p >= n.hi && n.keep_hi == 0)) {
            if stater.is_none() {
                println!("exits: your ticket {} of side {} of {} is crossed at {} KAS (grid time {t0}): its level keeps units, which only the ticket's execution cuts, and the loop has no key of its own of no side (its funder is your side's key, whose part would write your side's time: review IR22-3): it is left to another Executor", ten.path, side_word(n.side), pen.path, fmt_kas(p as i128));
            } else {
                println!("exits: your ticket {} of side {} of {} is crossed at {} KAS (grid time {t0}): the level crossed keeps units, which only the ticket's execution cuts: stated through it once the reading is past its line", ten.path, side_word(n.side), pen.path, fmt_kas(p as i128));
            }
            continue;
        }
        // (A leg out where the position takes one, docs/DESIGN-LEG-OUT.md 2.3: the side's own leg out of the ticket's leg,
        // taking nothing out, so that its margin stays behind the legs that stay as the ticket's leg out leaves it.)
        let out = pos.takes_out();
        if out {
            println!("exits: your ticket {} of side {} of {} is crossed at {} KAS (grid time {t0}): your own leg out of leg {}, at once, the position going on (docs/DESIGN-LEG-OUT.md)", ten.path, side_word(n.side), pen.path, fmt_kas(p as i128), n.k);
        } else {
            println!("exits: your ticket {} of side {} of {} is crossed at {} KAS (grid time {t0}): your own close, at once", ten.path, side_word(n.side), pen.path, fmt_kas(p as i128));
        }
        let mut b = w.a.with_only(&base);
        b.command = "position close".into();
        b.set("position", &pen.path);
        b.set("side", side_flag(n.side));
        b.set("t0", &t0.to_string());
        if out {
            b.set("leg", &n.k.to_string());
            if !pos.behind(n.side) {
                b.set("take", "0");
            }
        }
        crate::reserve_cmds::picks_anew();
        // (The side's own close: each row at its market's reading moved against the side by its own leg (review IR22-5).)
        let r = match pos {
            Pos::Two(x) => {
                let own: Vec<i64> = x.legs.iter().zip(&read).map(|(l, r)| shade(*r, kpf_protocol::bilateral::KIND_POSITION_CLOSE, n.side, l, x.t.g_bps)).collect();
                b.set("prices", &own.iter().map(|v| format!("{v}s")).collect::<Vec<_>>().join(","));
                b.set("force", "");
                b.set("no-wait", "");
                if let Some(s) = script_of("KpfBiState") {
                    b.set("script", &s);
                }
                crate::bilateral_cmds::state_cmd(&b, kpf_protocol::bilateral::KIND_POSITION_CLOSE)
            }
            Pos::Either(e) => {
                b.set("prices", &read.iter().map(|v| format!("{v}s")).collect::<Vec<_>>().join(","));
                b.set("shade", "");
                if let Some(s) = script_of(e.named("KpfBiStateBehind")) {
                    b.set("script", &s);
                }
                crate::either_cmds::own_close(&b)
            }
        };
        match r {
            Ok(()) => {
                closing.push(pen.path.clone());
                if !out {
                    closed.push(pen.path.clone());
                }
            }
            Err(x) => failed.push(format!("the {} of {} at its ticket {} was not sent: {x}", if out { "leg out" } else { "close" }, pen.path, ten.path)),
        }
    }
    // (The tickets on option positions of both margins, a futures ticket a merge with options kept among them: executed,
    // never spent as dead, and a side's futures leg with none given one below (decision 282 of docs/DESIGN-SPLIT.md).)
    let paths: Vec<(String, ExitNote)> = tickets.iter().map(|(t, n)| (t.path.clone(), *n)).collect();
    let mut on_options = opt::ticket_exits(w, &paths, &levels, &base, &mut bonds, budget, now);
    // (And on token positions of both margins, a ticket placed before the tokens entered among them: docs/GOAL-COVERAGE.md,
    // H1. As built each round spent such a ticket as dead.)
    let on_tokens = token::ticket_exits(w, &paths, &levels, &base, &mut bonds, budget, now);
    on_options.live.extend(on_tokens.live);
    on_options.spent.extend(on_tokens.spent);
    on_options.failed.extend(on_tokens.failed);
    on_options.wanted.extend(on_tokens.wanted);
    on_options.stand.extend(on_tokens.stand);
    failed.extend(on_options.failed);
    spent.extend(on_options.spent);
    // (b) What moves of the participant's own tickets: the dead ones (of no live position side of the folder: its position
    // ended or changed; and those a close of this round left: a part leaves the side's other tickets standing), the ones a
    // week from ninety idle days, and the legs with none, at the folder's levels of their markets.
    let mut olds: Vec<(String, [u8; 32])> = vec![];
    let mut news: Vec<(ExitNote, i64)> = vec![];
    let mut lib_file: Option<String> = None;
    for (ten, n) in &tickets {
        if !mine(&n.key) || spent.contains(&ten.path) {
            continue;
        }
        let live = positions.iter().find(|(pen, p)| p.holds(n) && !closed.contains(&pen.path)).map(|_| ()).or(on_options.live.contains(&ten.path).then_some(()));
        if live.is_none() {
            if let Some((sen, _)) = pending.iter().find(|(_, p)| p.holds(n)) {
                println!("exits: the ticket {} stands: it fits the position the statement {} binds, which comes back where that statement does not stand (review IR14-3); kept", ten.path, sen.path);
                continue;
            }
        }
        match live {
            None => {
                println!("exits: the ticket {} is dead (of no live position side of the folder, or its position closed this round): spent at once", ten.path);
                olds.push((ten.path.clone(), n.key));
                lib_file.get_or_insert(ten.path.clone());
            }
            Some(_) => {
                let landed = ten.l.f.daa.unwrap_or(now as u64) as i64;
                if now - landed >= kpf_protocol::bilateral::IDLE_DAA - xc::RENEW_BEFORE {
                    println!("exits: the ticket {} is a week from ninety idle days (anyone would refund it): written again, as it is", ten.path);
                    olds.push((ten.path.clone(), n.key));
                    news.push((*n, ten.l.f.amount as i64));
                    lib_file.get_or_insert(ten.path.clone());
                }
            }
        }
    }
    // (Review IR21-4: the legs a ticket covers after this round's executions and closes, one position each.)
    let covered: HashSet<Covered> = covers(&tickets, &positions, &closing, &spent).into_values().collect();
    // (Review IR14-1: renewals in a row, a side's count kept in the folder, a market's leg each.)
    let mut counts = renewals_read(&w.dir);
    let mut alarmed: Vec<String> = vec![];
    for (pen, pos) in &positions {
        if closing.contains(&pen.path) {
            continue;
        }
        let x = pos.x();
        // (One ticket a market: each leg identity a ticket binds (its market and direction, with the market's committee,
        // scale and limit), on its first leg, at that market's levels (docs/DESIGN-LAYOUT-W3.md, "As built, a ticket a
        // market"). A position of one market has one.)
        let legs = xc::ticket_legs(x);
        let several = legs.len() > 1;
        for side in [SIDE_A, SIDE_B] {
            let Some(key) = x.key_of(side) else { continue };
            if !mine(&key) {
                continue;
            }
            for (k, leg_id) in &legs {
                let k = *k;
                let leg = x.legs[k as usize - 1];
                let id = renewal_id(x, side, &key, several.then_some(leg_id.as_slice()));
                if covered.contains(&(pen.path.clone(), side, key, leg_id.clone())) {
                    // (A ticket stands on the leg this round: its count starts again.)
                    counts.insert(id, (true, 0));
                    continue;
                }
                // (Review IR21-4: a ticket of the side's leg that fits this position but covers its twin, a split's R or Q'.)
                let twin = tickets.iter().any(|(t, n)| n.key == key && n.side == side && xc::ticket_leg(pos, n).as_ref() == Some(leg_id) && !spent.contains(&t.path));
                // (At the leg's market's levels and keeps: docs/DESIGN-LAYOUT-W3.md 4.1.)
                let Some(long) = xc::side_long_in(x, side, k) else { continue };
                let Some(lv) = levels.iter().find(|l| l.market == leg.market && l.long == long) else { continue };
                let (keep_lo, keep_hi) = if long { (lv.stop_keep, lv.take_keep) } else { (lv.take_keep, lv.stop_keep) };
                let (lo, hi) = kpf_protocol::exit::levels(long, (lv.stop > 0).then_some(lv.stop), (lv.take > 0).then_some(lv.take));
                // (A level whose keep is at or above the leg's units would cut nothing: it is left out, the other standing.
                // Several legs behind a reserve part where a mark of several legs takes the position (build LEGS: two to
                // four, one a market, one side behind); elsewhere a level that keeps units is left out.)
                let parts = match &pos {
                    crate::exit_cmds::Pos::Either(e) if x.legs.len() > 1 => e.legs_markable(),
                    _ => true,
                };
                let kept = |keep: i64| keep == 0 || (parts && keep < leg.size);
                let ((lo, keep_lo), (hi, keep_hi)) = (if kept(keep_lo) { (lo, keep_lo) } else { (0, 0) }, if kept(keep_hi) { (hi, keep_hi) } else { (0, 0) });
                if lo == 0 && hi == 0 {
                    continue;
                }
                let Ok(hu) = pos.ticket_h(side, k, keep_lo, keep_hi) else { continue };
                // (The fee the levels keep, within the tool's bound of this position's bond: review IR14-1.)
                let cap = kpf_protocol::exit::fee_cap(x.bond_of(side));
                let n = ExitNote { hu, key, side, lo, hi, after: 0, expiry: 0, fee: lv.fee.min(cap), k, keep_lo, keep_hi };
                crate::exit_cmds::ticket_known(&n);
                if n.check(lv.coins).is_err() {
                    failed.push(format!("the folder's levels of side {} of {} make no ticket", side_word(side), pen.path));
                    continue;
                }
                let on_leg = if several { format!(" on leg {k} (market {}: one ticket a market)", &to_hex(&leg.market)[..16]) } else { String::new() };
                // (A leg that had a ticket and has none now: a renewal; three in a row at the most.)
                let (had, renewed) = counts.get(&id).copied().unwrap_or((false, 0));
                if had && renewed >= RENEWALS_IN_A_ROW {
                    alarmed.push(format!("the ticket of side {} of {}{on_leg} was renewed {RENEWALS_IN_A_ROW} times in a row and is gone again: the loop places none until you do (`position exit --stop ... --dir`), so that no failure of an execution, the user's own key's among them, costs a placement a round without end (review IR14-1, docs/DESIGN-EXIT-ONE.md 2.7)", side_word(side), pen.path));
                    continue;
                }
                counts.insert(id, (had, if had { renewed + 1 } else { 0 }));
                println!("exits: side {} of {} has no live ticket{}{on_leg}: one at the market's {} levels kept in {}{}", side_word(side), pen.path, if twin { " of its own (the side's ticket that fits it covers its twin: one ticket a position, review IR21-4)" } else { "" }, if long { "long" } else { "short" }, xc::LEVELS_FILE, if had { format!(" (renewal {} of {RENEWALS_IN_A_ROW} in a row)", renewed + 1) } else { String::new() });
                news.push((n, lv.coins));
                lib_file.get_or_insert(pen.path.clone());
            }
        }
    }
    for id in on_options.stand {
        counts.insert(id, (true, 0));
    }
    for (n, coins, id, path) in on_options.wanted {
        let (had, renewed) = counts.get(&id).copied().unwrap_or((false, 0));
        if had && renewed >= RENEWALS_IN_A_ROW {
            alarmed.push(format!("the ticket of side {} of the position {path} was renewed {RENEWALS_IN_A_ROW} times in a row and is gone again: the loop places none until you do (review IR14-1)", side_word(n.side)));
            continue;
        }
        counts.insert(id, (had, if had { renewed + 1 } else { 0 }));
        println!("exits: side {} of the position {path} has no live ticket on leg {}: one at the market's levels kept in {}", side_word(n.side), n.k, xc::LEVELS_FILE);
        news.push((n, coins));
        // (Any file of the library: a ticket of the folder, or a copy of its scripts.)
        lib_file.get_or_insert(path);
    }
    if !olds.is_empty() || !news.is_empty() {
        olds.sort_by_key(|o| o.1);
        news.sort_by_key(|n| n.0.key);
        let paths: Vec<String> = olds.iter().map(|o| o.0.clone()).collect();
        let mut b = w.a.with_only(&[&base[..], &["anchor", "registry", "registry-unchecked"]].concat());
        if let Some(s) = script_of("KpfOfferPlaceBilateral") {
            b.set("script", &s);
        }
        crate::reserve_cmds::picks_anew();
        if let Err(x) = xc::move_tickets(&b, &paths, &news, lib_file.as_deref().unwrap_or_default()) {
            failed.push(format!("the tickets were not moved: {x}"));
        }
    }
    renewals_write(&w.dir, &counts);
    failed.extend(alarmed);
    if failed.is_empty() {
        Ok(())
    } else {
        Err(failed.join("; "))
    }
}

/// What a ticket covers: a position's path, the ticket's side and key, and the identity of the leg it binds there
/// (`exit::leg_identity`: one ticket a market and direction).
type Covered = (String, i64, [u8; 32], Vec<u8>);

/// Review IR21-4: the position and leg each ticket covers, by the ticket's path. A ticket binds its side's key, birth and
/// time and its leg's head and direction, not its units or entry, so it fits every twin by descent: a split's R and Q'
/// carry the split stayer's birth and time alike. It covers one. Each ticket not `spent`, in the folder's order, covers the
/// first position that holds it, is not `closing`, and is not covered for that side, key and leg by a ticket before it; a
/// ticket that finds none covers nothing (a second ticket of a side's leg). A side's tickets of two markets' legs of one
/// position cover one each (docs/DESIGN-LAYOUT-W3.md, "As built, a ticket a market").
fn covers(tickets: &[(&Entry, kpf_protocol::exit::ExitNote)], positions: &[(&Entry, crate::exit_cmds::Pos)], closing: &[String], spent: &[String]) -> HashMap<String, Covered> {
    let mut taken: HashSet<Covered> = HashSet::new();
    let mut out = HashMap::new();
    for (ten, n) in tickets {
        if spent.contains(&ten.path) {
            continue;
        }
        let of = |pen: &Entry, p: &crate::exit_cmds::Pos| crate::exit_cmds::ticket_leg(p, n).map(|id| (pen.path.clone(), n.side, n.key, id));
        let Some(c) = positions.iter().filter(|(pen, _)| !closing.contains(&pen.path)).find_map(|(pen, p)| of(pen, p).filter(|c| !taken.contains(c))) else { continue };
        taken.insert(c.clone());
        out.insert(ten.path.clone(), c);
    }
    out
}

/// The copies of each script of `EXIT_COPIES` a library keeps (docs/DESIGN-EXIT-ONE.md 2.9): the genesis writes one, and
/// `library copy` three more.
const EXIT_COPIES_WANTED: usize = 4;

/// The alarm of the scripts of `EXIT_COPIES` with fewer copies than `EXIT_COPIES_WANTED` (review IR14-6).
fn exit_short_said(short: &[(&str, usize)]) -> String {
    let list: Vec<String> = short.iter().map(|(n, k)| format!("{n} ({k})")).collect();
    format!("the library has fewer than {EXIT_COPIES_WANTED} copies of {}: every ticket's placement, renewal and cancel, every statement on a 249 position, and every apply of a statement of the 183 form or of a mark behind a reserve goes through a copy of its apply (review IR22-6), one a block a copy, and anyone holds a lone copy busy. Copy each (`library copy --lib GENESIS-tx.json --copy NAME --count 3`) so that the exits and the applies of the registry are not held back (review IR14-6)", list.join(", "))
}

/// The scripts of `EXIT_COPIES` of which `--scripts DIR` holds fewer than `EXIT_COPIES_WANTED` copies' files, each with
/// its count, where the loop reads no node (review IR14-6).
fn exit_short_files(w: &Watch) -> Vec<(&'static str, usize)> {
    let Some(d) = w.a.get("scripts") else { return vec![] };
    let Ok(rd) = std::fs::read_dir(d) else { return vec![] };
    let files: Vec<String> = rd.flatten().map(|f| f.path().display().to_string()).collect();
    tb::EXIT_COPIES.iter().copied().map(|n| (n, files.iter().filter(|p| p.ends_with(&format!("script-{n}.json"))).count())).filter(|(_, k)| *k < EXIT_COPIES_WANTED).collect()
}

/// The bonds the loop's job exits stakes at once on other keys' tickets where `--exit-bonds` is not said: 20 KAS.
const EXIT_BONDS_DEFAULT: i64 = 2_000_000_000;

/// How many times in a row the loop renews a side's ticket (docs/DESIGN-EXIT-ONE.md 2.7, review IR14-1).
const RENEWALS_IN_A_ROW: u32 = 3;
/// Where the loop keeps each side's renewals in a row, in its folder.
const RENEWALS_FILE: &str = "exits-renewals.json";

/// A side's name in `RENEWALS_FILE`: its position's fixed part, the side and its key (the side's time is left out: a
/// failure of the side's own execution writes it); on a position of several markets also the leg's identity, one ticket a
/// market each with its count.
fn renewal_id(x: &Bilateral, side: i64, key: &[u8; 32], leg: Option<&[u8]>) -> String {
    let base = format!("{}:{side}:{}", to_hex(&x.fixed_hash()), to_hex(key));
    match leg {
        Some(id) => format!("{base}:{}", &to_hex(&blake2b(id))[..16]),
        None => base,
    }
}

/// Each side's count: whether a ticket of it stood, and its renewals in a row since one last stood.
fn renewals_read(dir: &Path) -> HashMap<String, (bool, u32)> {
    let Ok(v) = crate::files::read_json(&dir.join(RENEWALS_FILE).display().to_string()) else { return HashMap::new() };
    v.get("sides").and_then(Value::as_object).map(|m| m.iter().filter_map(|(k, x)| Some((k.clone(), (x.get("stood")?.as_bool()?, x.get("renewed")?.as_u64()? as u32)))).collect()).unwrap_or_default()
}

fn renewals_write(dir: &Path, c: &HashMap<String, (bool, u32)>) {
    let m: serde_json::Map<String, Value> = c.iter().map(|(k, (s, r))| (k.clone(), json!({"stood": s, "renewed": r}))).collect();
    let _ = crate::files::write_json(&dir.join(RENEWALS_FILE), &json!({"format": "kpf-exits-renewals/1", "sides": m}));
}

/// The position a standing statement or a disputed point binds (review IR14-3).
fn bound_of(o: &BilateralObj) -> Option<crate::exit_cmds::Pos> {
    use crate::exit_cmds::Pos;
    match o {
        BilateralObj::Statement { on, .. } | BilateralObj::Pointed { on, .. } => Some(Pos::Two(on.clone())),
        BilateralObj::Either(EitherObj::Statement { on, .. } | EitherObj::Pointed { on, .. }) => Some(Pos::Either(on.clone())),
        _ => None,
    }
}

/// The bonds the funder stakes on exits of other keys' tickets not yet applied: its statements of a close (kind 4) of a
/// side whose key is not the funder's, standing or disputed (review IR14-7: the job's budget is of these and a round's).
fn staked_on_exits(w: &Watch, all: &[Entry]) -> i64 {
    all.iter()
        .filter_map(|en| match &en.l.obj {
            BilateralObj::Statement { on, st, .. } => Some((on.clone(), st.clone())),
            BilateralObj::Pointed { on, q, .. } => Some((on.clone(), q.st.clone())),
            BilateralObj::Either(EitherObj::Statement { on, st, .. }) => Some((on.x.clone(), st.clone())),
            BilateralObj::Either(EitherObj::Pointed { on, q, .. }) => Some((on.x.clone(), q.st.clone())),
            _ => None,
        })
        .filter(|(on, st)| st.kind == kpf_protocol::bilateral::KIND_POSITION_CLOSE && loop_key(w, &st.stater_key) && on.key_of(SIDE_A) != Some(st.stater_key) && on.key_of(SIDE_B) != Some(st.stater_key))
        .map(|(_, st)| st.bond)
        .sum()
}

// ---------------------------------------------------------------- the counterparty's close by both

/// The least pay toward the loop's participant a close by both must bring for the job close-both to sign it, beyond
/// its due at its own reading: basis points of the notional at that reading (`--pay-bps`; the tool proposes 5).
const CLOSE_BOTH_BPS_DEFAULT: i64 = 5;
/// The carriers the job reads from the chain a round at the most, the newest first (each a chain block and the blocks
/// it merged).
const ASK_READS_MAX: usize = 2;
/// Where the job keeps the carriers it read, in the loop's folder.
const ASKS_READ: &str = "close-both-read.json";

/// The job close-both (docs/DESIGN-EXIT-ONE.md 2.8, "As built, the exit's leftovers"): of each position where a key of
/// the participant's holds one side (the loop holding it) and the other side is another's, the latest partial close by
/// both that other side's tool wrote (`position exit --ask-counterparty`) is signed and landed where it pays the
/// participant at least its due at the loop's own reading and `--pay-bps` of the notional more, and never where a
/// reserve would owe a gain at that reading (`KpfBiCloseBothBehind` 7-12). The partials are read from the chain (with a
/// node: the carrier's payload, `asks_read`) into the folder, and from the folder's files. A partial whose coin a later
/// one's carrier spent is dead (review IR12-7) and is not signed.
fn close_both(w: &Watch, node: &mut N, all: &[Entry], now: i64) -> R<()> {
    use crate::exit_cmds::{self as xc, Pos};
    let mine = |k: &[u8; 32]| w.me.contains(k) && w.keys.has(k);
    let positions: Vec<(&Entry, Pos, i64)> = all
        .iter()
        .filter_map(|en| {
            let p = xc::pos_of(&en.l.obj)?;
            let x = p.x();
            let side = if mine(&x.a_key) && !w.me.contains(&x.b_key) {
                SIDE_A
            } else if mine(&x.b_key) && !w.me.contains(&x.a_key) {
                SIDE_B
            } else {
                return None;
            };
            Some((en, p, side))
        })
        .collect();
    if positions.is_empty() {
        return Ok(());
    }
    let mut failed: Vec<String> = vec![];
    if let Some(n) = node.as_mut() {
        let users: Vec<([u8; 32], [u8; 32])> = positions.iter().filter_map(|(_, p, s)| Some((p.x().key_of(3 - s)?, p.hash()))).collect();
        if let Err(x) = asks_read(&w.dir, w.net, n, &w.me, &users) {
            failed.push(format!("the carriers were not read from the chain: {x}"));
        }
    }
    let files = asks_in(&w.dir);
    let pay_bps = int_or(&w.a, "pay-bps", CLOSE_BOTH_BPS_DEFAULT)?;
    for (en, pos, me) in &positions {
        let ph = to_hex(&pos.hash());
        let of: Vec<&(String, Value)> = files.iter().filter(|(_, v)| v["position"].as_str() == Some(ph.as_str())).collect();
        if of.is_empty() {
            continue;
        }
        // (Review IR12-7: a partial whose coin a later partial's carrier spent is dead; the latest is the one whose coin
        // no carrier spent, and, of several, the one whose next coin funds no other.)
        let op_of = |c: &Value| Some((c.get("txid")?.as_str()?.to_string(), c.get("index")?.as_u64()?));
        let spent: HashSet<(String, u64)> = of.iter().flat_map(|(_, v)| v["carrier_spends"].as_array().cloned().unwrap_or_default()).filter_map(|c| op_of(&c)).collect();
        let (live, dead): (Vec<&&(String, Value)>, Vec<&&(String, Value)>) = of.iter().partition(|(_, v)| op_of(&v["coin"]).is_some_and(|c| !spent.contains(&c)));
        for (p, _) in &dead {
            println!("close-both: the partial {p} of {} is dead: its coin was spent by the carrier of a later one (review IR12-7); not signed, moved to spent/", en.path);
            if let Some(name) = Path::new(p).file_name() {
                let _ = std::fs::rename(p, w.dir.join("spent").join(name));
            }
        }
        let coins: HashSet<(String, u64)> = live.iter().filter_map(|(_, v)| op_of(&v["coin"])).collect();
        let Some((path, v)) = live.iter().rev().find(|(_, v)| !op_of(&v["next"]).is_some_and(|n| coins.contains(&n))).or(live.last()).map(|x| (&x.0, &x.1)) else { continue };
        match ask_judged(w, en, pos, *me, v, pay_bps, now) {
            Err(why) => println!("close-both: the partial {path} of {} is NOT signed: {why}", en.path),
            Ok(said) => {
                println!("close-both: the partial {path} of {}: {said}: signed last (`key sign`, sent with --submit)", en.path);
                let mut b = w.a.with_only(&["node", "network", "submit", "out-dir", "no-save"]);
                b.command = "key sign".into();
                b.set("tx", path);
                for k in w.a.all("key") {
                    b.add("key", k);
                }
                if let Some(f) = w.a.get("funder").filter(|f| Path::new(f).is_file()) {
                    b.add("key", f);
                }
                b.set("lib", &to_hex(&en.l.lib));
                b.set("lib-unchecked", "");
                // (`key sign` asks a price of every close by both; what this one pays was held to the side's due above.)
                b.set("price", "0");
                if node.is_none() {
                    b.set("inputs-unchecked", "");
                }
                if let Err(x) = crate::bilateral_cmds::cosign_cmd(&b) {
                    failed.push(format!("the close by both of {path} was not landed: {x}"));
                }
            }
        }
    }
    if failed.is_empty() {
        Ok(())
    } else {
        Err(failed.join("; "))
    }
}

/// The job deposit-token (docs/GOAL-COVERAGE.md, H2): of each position a key of the loop's is a side of, the deposit of
/// tokens its other side signed and asked (`position deposit-token --ask-counterparty`, read from the chain, or a file of
/// it in the folder) is signed and landed where it is within one `--accept-token` its owner named: that token, no higher
/// cap, no lower haircut, no more units than are worth its depth at the cap, that scale. Every other check is `key
/// sign`'s own (`partial::terms_held`): the position as the folder holds it now, one script, the reference program, the
/// position's own committee, and no coin of the owner's. The depth is what the token's market sells, so it is one for all
/// the owner's positions: what already stands against its keys in the folder, each leg at its cap, is counted with it
/// (review A24F-5).
fn token_deposits(w: &Watch, node: &mut N, all: &[Entry]) -> R<()> {
    let mine = |k: &[u8; 32]| w.me.contains(k) && w.keys.has(k);
    let positions: Vec<(&Entry, [u8; 32], [u8; 32])> = all
        .iter()
        .filter_map(|en| {
            let p = crate::exit_cmds::pos_of(&en.l.obj)?;
            let x = p.x();
            let other = if mine(&x.a_key) && !w.me.contains(&x.b_key) {
                x.b_key
            } else if mine(&x.b_key) && !w.me.contains(&x.a_key) {
                x.a_key
            } else {
                return None;
            };
            Some((en, other, p.hash()))
        })
        .collect();
    if positions.is_empty() {
        return Ok(());
    }
    let mut failed: Vec<String> = vec![];
    if let Some(n) = node.as_mut() {
        let users: Vec<([u8; 32], [u8; 32])> = positions.iter().map(|(_, k, h)| (*k, *h)).collect();
        if let Err(x) = asks_read(&w.dir, w.net, n, &w.me, &users) {
            failed.push(format!("the carriers were not read from the chain: {x}"));
        }
    }
    let Ok(rd) = std::fs::read_dir(&w.dir) else { return Ok(()) };
    let mut files: Vec<PathBuf> = rd.flatten().map(|f| f.path()).filter(|p| p.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.starts_with(crate::exit_cmds::TOKEN_ASK) && n.ends_with(".json"))).collect();
    files.sort();
    let accepted: Vec<crate::partial::Accepted> = w.a.all("accept-token").iter().map(|s| crate::partial::Accepted::parse(s)).collect::<R<Vec<_>>>()?;
    let mut took: Vec<TransactionOutpoint> = vec![];
    // (By the token's market, in KAS at each leg's cap: those of the folder, and those signed in this round.)
    let at_cap = |tl: &kpf_protocol::token::TokenLeg| kpf_protocol::bilateral::worth(tl.amount, tl.cap, tl.scale);
    let mut stands: HashMap<[u8; 32], i64> = HashMap::new();
    for en in &token::folder(w).0 {
        let Some(t) = token::position_of(&en.l.obj) else { continue };
        if t.x.key_of(3 - t.tl.side).is_some_and(|k| w.me.contains(&k)) {
            let v = stands.entry(t.tl.market).or_default();
            *v = v.saturating_add(at_cap(&t.tl));
        }
    }
    for f in files {
        let path = f.display().to_string();
        let Ok(v) = read_json(&path) else { continue };
        // (Said once: a deposit out of the terms stays in the folder, for its owner to look at.)
        let not_signed = |why: &str| {
            let line = format!("deposit-token: {path} is NOT signed: {why}");
            if w.rt.merge_held.borrow_mut().insert(line.clone()) {
                println!("{line}");
            }
        };
        let Some((en, ..)) = positions.iter().find(|(_, _, h)| v["position"].as_str() == Some(to_hex(h).as_str())) else { continue };
        if took.contains(&en.l.f.op) || w.rt.spent.borrow().contains(&en.l.f.op) {
            continue;
        }
        let part: kpf_protocol::oracle_build::OPartial = match serde_json::from_value(v["partial"].clone()) {
            Ok(p) => p,
            Err(x) => {
                not_signed(&format!("not read: {x}"));
                continue;
            }
        };
        if !part.tx.inputs.iter().any(|i| i.previous_outpoint == en.l.f.op) {
            not_signed("it does not spend the position as it stands now");
            continue;
        }
        // (The leg and its token, as the file says them: `key sign` holds the transaction to them.)
        let states = match crate::partial::states_of(&v, &path) {
            Ok(s) => s,
            Err(x) => {
                not_signed(&x);
                continue;
            }
        };
        let leg = states.iter().find_map(|s| if let crate::partial::Seen::Tok(kpf_protocol::token::TokenObj::Position(t)) = s { Some(t.tl) } else { None });
        let ids: Vec<[u8; 32]> = part.entries.iter().filter_map(|x| x.covenant_id.map(|h| h.as_bytes())).collect();
        let Some(tl) = leg else {
            not_signed("it writes no token position");
            continue;
        };
        let Some(t) = accepted.iter().find(|t| ids.contains(&t.token) && t.refusal(&t.token, &tl).is_none()) else {
            let why = accepted.iter().filter(|t| ids.contains(&t.token)).find_map(|t| t.refusal(&t.token, &tl)).unwrap_or_else(|| "its token is none that --accept-token names".into());
            not_signed(&why);
            continue;
        };
        let (new, had) = (at_cap(&tl), stands.get(&tl.market).copied().unwrap_or(0));
        if new.saturating_add(had) > t.depth {
            not_signed(&format!("its units are worth {} KAS at the cap, and {} KAS of that token stand against you already: above the {} KAS its market sells (the depth of --accept-token, one for all your positions)", fmt_kas(new as i128), fmt_kas(had as i128), fmt_kas(t.depth as i128)));
            continue;
        }
        println!("deposit-token: {path}, of {}: within the terms named for its token: signed last (`key sign`, sent with --submit)", en.path);
        let mut b = w.a.with_only(&["node", "network", "submit", "out-dir", "no-save"]);
        b.command = "key sign".into();
        b.set("tx", &path);
        for k in w.a.all("key") {
            b.add("key", k);
        }
        if let Some(f) = w.a.get("funder").filter(|f| Path::new(f).is_file()) {
            b.add("key", f);
        }
        b.set("lib", &to_hex(&en.l.lib));
        b.set("lib-unchecked", "");
        b.set("token", &to_hex(&t.token));
        b.set("cap", &format!("{}s", t.cap));
        b.set("haircut", &t.haircut.to_string());
        b.set("depth", &format!("{}s", t.depth));
        b.set("scale", &t.scale.to_string());
        if node.is_none() {
            b.set("inputs-unchecked", "");
        }
        match crate::bilateral_cmds::cosign_cmd(&b) {
            Ok(()) => {
                took.push(en.l.f.op);
                stands.insert(tl.market, had.saturating_add(new));
                if w.a.has("submit") {
                    if let Some(name) = f.file_name() {
                        let _ = std::fs::rename(&f, w.dir.join("spent").join(name));
                    }
                }
            }
            Err(x) => not_signed(&x),
        }
    }
    if failed.is_empty() {
        Ok(())
    } else {
        Err(failed.join("; "))
    }
}

/// The partials of the folder `dir`: files of a partly signed bilateral transaction that name the position they close.
fn asks_in(dir: &Path) -> Vec<(String, Value)> {
    let Ok(rd) = std::fs::read_dir(dir) else { return vec![] };
    let mut v: Vec<(String, Value)> = rd
        .flatten()
        .map(|f| f.path())
        .filter(|p| p.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.starts_with("exit-ask-") && n.ends_with(".json")))
        .filter_map(|p| read_json(&p.display().to_string()).ok().map(|v| (p.display().to_string(), v)))
        .filter(|(_, v)| v["format"].as_str() == Some(crate::bilateral_cmds::BILATERAL_PARTIAL) && v["position"].is_string())
        .collect();
    v.sort_by(|a, b| a.0.cmp(&b.0));
    v
}

/// Whether the partial `v` is within the participant's terms on the position of `en` (its side `me`): it spends the
/// position as the folder holds it, waits for no key but the participant's, and pays it at least its due at the loop's
/// newest reading of each leg's market and `pay_bps` of the notional more; on the 249 form, at that reading no reserve
/// owes a gain. `Ok`: what it pays, said; `Err`: why not.
fn ask_judged(w: &Watch, en: &Entry, pos: &crate::exit_cmds::Pos, me: i64, v: &Value, pay_bps: i64, now: i64) -> Result<String, String> {
    use crate::exit_cmds::Pos;
    let x = pos.x();
    let key = x.key_of(me).ok_or("a side")?;
    let part: kpf_protocol::oracle_build::OPartial = serde_json::from_value(v["partial"].clone()).map_err(|e| format!("not read: {e}"))?;
    // (What the participant's key signs is bounded before anything is judged: `key sign` signs every open plain input
    // and every open signature of its key over the whole transaction. A close by both is funded by the user alone, so
    // the participant signs no coin; its key signs inside one copy of the close's script, which spends this position
    // and nothing else of the registry. Anything else could pay the participant out of its own coins, or close another
    // of its positions with the user, its payouts counted against this one's due.)
    if !part.open.is_empty() {
        return Err("it asks your key to sign a plain coin: a close by both is funded by the user alone, and your key signs no coin of yours in it".into());
    }
    if part.tx.inputs.len() != part.entries.len() {
        return Err("its inputs and their entries do not match".into());
    }
    let user = x.key_of(3 - me).ok_or("a side")?;
    let script = match pos {
        Pos::Two(_) => "KpfBiCloseBoth",
        Pos::Either(_) => "KpfBiCloseBothBehind",
    };
    let script_spk = tb::bilateral_script_spk(script).map_err(|e| e.to_string())?;
    let (mut at_position, mut copies) = (vec![], vec![]);
    for (i, (inp, en_i)) in part.tx.inputs.iter().zip(&part.entries).enumerate() {
        if inp.previous_outpoint == en.l.f.op {
            at_position.push(i);
        } else if en_i.script_public_key == script_spk && en_i.covenant_id.map(|c| c.as_bytes()) == Some(en.l.lib) {
            copies.push(i);
        } else if kpf_protocol::tx::p2pk_key(&en_i.script_public_key) == Some(user) && en_i.covenant_id.is_none() {
            // (The user's coins: its funding.)
        } else {
            return Err(format!("its input {i} is neither this position, a copy of {script}, nor a coin of the user's: a close by both spends nothing else"));
        }
    }
    if at_position.is_empty() {
        return Err("it spends the position as it stood before, not as it stands now (dead)".into());
    }
    if copies.len() != 1 {
        return Err(format!("it spends {} copies of {script}: a close by both of one position runs one", copies.len()));
    }
    if part.open_sigs.is_empty() || part.open_sigs.iter().any(|(i, _, k)| *i != copies[0] || *k != key) {
        return Err(format!("it waits for a signature other than your key's inside its one copy of {script}"));
    }
    let mut prices = vec![];
    let mut t0 = i64::MAX;
    for l in &x.legs {
        let Some((t, p, _)) = newest(w, &l.market) else { return Err(format!("no reading of the market {} (--feed-log MARKET=FILE)", &to_hex(&l.market)[..16])) };
        if now - t > x.t.late_daa {
            return Err(format!("the newest reading of the market {} is of DAA {t}, older than the max delay at DAA {now}", &to_hex(&l.market)[..16]));
        }
        prices.push(p.clamp(1, l.price_max));
        t0 = t0.min(t);
    }
    let notional: i128 = x.legs.iter().zip(&prices).map(|(g, p)| g.size as i128 * *p as i128 / g.scale.max(1) as i128).sum();
    let terms = (notional * pay_bps as i128 / kpf_protocol::state::BPS as i128) as i64;
    let spk = kpf_protocol::tx::p2pk_spk(&key);
    let to_key: i64 = part.tx.outputs.iter().filter(|o| o.script_public_key == spk && o.covenant.is_none()).map(|o| o.value as i64).sum();
    let (due, paid) = match pos {
        Pos::Two(x) => (kpf_protocol::bilateral::due_at_t(x, me, &prices, t0), to_key),
        Pos::Either(p) => {
            let end = p.both_at_prices(&prices, t0, en.l.f.amount as i64).map_err(|e| e.to_string())?;
            if end.note.asked != 0 {
                return Err(format!("at your reading the reserve behind side {} would owe {} KAS: a close by both asks a reserve nothing (KpfBiCloseBothBehind 7-12); a close by a statement serves it", side_word(end.note.side), fmt_kas(end.note.asked as i128)));
            }
            let mut due = end.due.filter(|(k, _)| *k == key).map(|(_, d)| d).unwrap_or(0);
            let mut paid = to_key;
            if end.note.side == me {
                due += end.note_value;
                let note = p.closed_both(me, 0).map_err(|e| e.to_string())?;
                let obj = BilateralObj::Either(EitherObj::Note { n: note, legs: p.x.legs.clone(), fees: p.x.fees.clone() });
                let nspk = kpf_protocol::thin_build::hash_spk(&en.l.lib, &obj.hash());
                paid += part.tx.outputs.iter().filter(|o| o.script_public_key == nspk).map(|o| o.value as i64).sum::<i64>();
            }
            (due, paid)
        }
    };
    let said = format!("it pays you {} KAS; at your reading ({} KAS, DAA {t0}) your due is {} KAS and your terms {pay_bps} basis points of the notional more ({} KAS)", fmt_kas(paid as i128), prices.iter().map(|p| fmt_kas(*p as i128)).collect::<Vec<_>>().join(", "), fmt_kas(due as i128), fmt_kas(terms as i128));
    if paid < due + terms {
        return Err(format!("{said}: below your terms (--pay-bps)"));
    }
    Ok(said)
}

/// With a node: the carriers of the users facing the participant read from the chain (docs/DESIGN-EXIT-ONE.md, "As
/// built, the exit's leftovers"). The users' coins are listed (one request: `users` are each position's other key and
/// the position's hash); a coin the job has not read is followed to its transaction, asked by the coin's landing
/// (`Node::accepted_at`), at most `ASK_READS_MAX` a round, the newest first (one no chain block of its landing gives
/// yet is read in a round soon); a payload that is a partial of one of these positions for a key of `me` is written to
/// the folder as a partial's file. Returns how many were written.
pub(crate) fn asks_read<T: crate::node::Transport>(dir: &Path, net: Network, n: &mut crate::node::Node<T>, me: &[[u8; 32]], users: &[([u8; 32], [u8; 32])]) -> R<usize> {
    let mut addrs: Vec<String> = users.iter().map(|(k, _)| p2pk_address(k, net)).collect();
    addrs.sort();
    addrs.dedup();
    if addrs.is_empty() {
        return Ok(0);
    }
    let list = n.utxos(&addrs)?;
    let kept = dir.join(ASKS_READ);
    let mut read: Vec<String> = read_json(&kept.display().to_string()).ok().and_then(|v| v.get("read").and_then(Value::as_array).map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect())).unwrap_or_default();
    let mut new: Vec<(u64, String)> = list.iter().map(|u| (u.daa, u.op.transaction_id.to_string())).filter(|(_, id)| !read.contains(id)).collect();
    new.sort_by(|a, b| b.cmp(a));
    new.dedup_by(|a, b| a.1 == b.1);
    let mut wrote = 0;
    for (daa, id) in new.into_iter().take(ASK_READS_MAX) {
        let Ok(tid) = kpf_protocol::error::hex32(&id).map(TransactionId::from_bytes) else { continue };
        let Some(t) = n.accepted_at(daa, &tid)? else { continue };
        read.push(id.clone());
        let Some(note) = kpf_protocol::exit::AskNote::of_payload(&t.tx.payload) else { continue };
        if !me.contains(&note.counterparty) || !users.iter().any(|(k, h)| *h == note.position && note.part.entries.iter().any(|e| kpf_protocol::tx::p2pk_key(&e.script_public_key) == Some(*k))) {
            continue;
        }
        // (A deposit of tokens asked of this side, docs/GOAL-COVERAGE.md, H2: a file of its own, for the job
        // deposit-token; whichever of the two jobs reads the chain writes both kinds.)
        if crate::exit_cmds::is_token_ask(&note) {
            let f = dir.join(format!("{}{}.json", crate::exit_cmds::TOKEN_ASK, &id[..16.min(id.len())]));
            write_json(&f, &crate::exit_cmds::deposit_file_of(&note, "position deposit-token", net)?)?;
            println!("deposit-token: a deposit of the other side's tokens read from the chain, carried by {id}: {}", f.display());
            wrote += 1;
            continue;
        }
        let v = crate::exit_cmds::ask_file_of(&note, &t.tx, net)?;
        let pid = &to_hex(&note.position)[..16];
        let f = dir.join(crate::exit_cmds::ask_file_name(pid, &id));
        write_json(&f, &v)?;
        println!("close-both: a partial read from the chain, carried by {id}: {}", f.display());
        wrote += 1;
    }
    let keep = read.len().saturating_sub(1_000);
    write_json(&kept, &json!({"format": "kpf-close-both-read/1", "read": read[keep..]}))?;
    Ok(wrote)
}

fn set_script(w: &Watch, b: &mut Args, name: &str) {
    if let Some(p) = script_file(w, name) {
        b.set("script", &p);
    }
}

// ================================================================ the chain (3.1), with a node

/// A script number of at most eight bytes.
pub(crate) fn num(b: &[u8]) -> Option<i64> {
    if b.len() > 8 {
        return None;
    }
    let mut v: i64 = 0;
    for (i, x) in b.iter().enumerate() {
        let x = if i + 1 == b.len() { x & 0x7f } else { *x };
        v |= (x as i64) << (8 * i);
    }
    Some(if b.last().is_some_and(|x| x & 0x80 != 0) { -v } else { v })
}

/// The script whose copy answers for the input of `tx` that spent `op`, and that copy's arguments (review T35-2: the
/// copy whose `who` names the spending input, `thin_read::spender_args`; a transaction of several operations is read
/// for each watched object it spends, each by its own copy).
pub(crate) fn spender_of(tx: &Transaction, op: &TransactionOutpoint) -> Option<(&'static str, Vec<Vec<u8>>)> {
    kpf_protocol::thin_read::spender_args(tx, op, |code| tb::bilateral_lib_names().into_iter().find(|n| tb::code_of(n).ok() == Some(code)).map(kpf_protocol::split::whole_of))
}

/// What a transaction that spent the watched object `l` made under its id, rebuilt from the arguments it showed and held
/// to its output's script (3.1); `others` are the folder's objects (a merge's second position). An empty list where
/// it made nothing under the id (an end, a cancel, a close by both); `Err` where it made something not rebuilt.
pub(crate) fn made_of(tx: &Transaction, l: &Loaded, others: &[&Loaded], walked: &[(TransactionId, u64)]) -> Result<Vec<(usize, BilateralObj)>, String> {
    let lib = l.lib;
    let id = l.f.covenant_id;
    // (A note leaves nothing of its own: a cancel or a refund ends it, and what a taking makes is the position's.)
    if matches!(l.obj, BilateralObj::Offer(_)) {
        return Ok(vec![]);
    }
    let under = under_id(tx, &id);
    if under.is_empty() {
        return Ok(vec![]);
    }
    let fits = |i: usize, o: &BilateralObj| tx.outputs[i].script_public_key == hash_spk(&lib, &o.hash());
    let (name, cands) = candidates(tx, l, others, walked)?;
    // (Review IR5-3: a side's own statement shows the reserve its note asks, and writes it again as it was, at the
    // script of the input it spent. Where the folder does not hold that reserve, the output is that one, not rebuilt,
    // and nothing the loop follows.)
    let shown_again = |i: usize| matches!(name, "KpfBiStateBehind" | "KpfBiStateLegsBehind") && tx.inputs.iter().any(|x| pushes(&x.signature_script).and_then(|p| p.last().cloned()).is_some_and(|r| kpf_protocol::tx::p2sh_spk(&r) == tx.outputs[i].script_public_key));
    // (A reserve shown by a token statement of the 249 form, written again as it was: what else it made under the id is
    // the token statement, which the folder's token objects follow (`token::made_of`). docs/DESIGN-TOKEN-LIVE.md, "As
    // built, T2".)
    let token_beside = name == "KpfBiStateTokenBehind" && matches!(l.obj, BilateralObj::Either(kpf_protocol::either::EitherObj::Reserve { .. }));
    // (Decision 121: a reserve that an option transaction of O3a or O3b spent (a statement of the cell b showing it, the
    // holder's mark applied with it, a writer's order's firm end or match naming it): what else it made under the id is
    // the option objects (a statement, a position, a series' order's rest), which the folder's option files follow
    // (`opt::made_of`); the reserve after it must be rebuilt.)
    let reserve = matches!(l.obj, BilateralObj::Either(kpf_protocol::either::EitherObj::Reserve { .. }));
    let option_beside = reserve && matches!(name, "KpfBiStateOptionBehind" | "KpfBiApplyWithdrawOptionBehind" | "KpfOrderMatchBehindOption" | "KpfOrderEndBehind" | "KpfResTakeOption");
    let mut out = vec![];
    for i in under {
        match cands.iter().find(|c| fits(i, c)) {
            Some(c) => out.push((i, c.clone())),
            None if shown_again(i) || token_beside || option_beside => {}
            None => return Err(format!("{name} made an object under the id at output {i} that is not rebuilt from what the transaction shows")),
        }
    }
    if option_beside && !out.iter().any(|(_, o)| matches!(o, BilateralObj::Either(kpf_protocol::either::EitherObj::Reserve { .. }))) {
        return Err(format!("{name} wrote the reserve again under the id and it is not rebuilt from what the transaction shows"));
    }
    Ok(out)
}

/// The outputs of `tx` under the covenant id `id` that are not copies of a script of the library: its objects.
pub(crate) fn under_id(tx: &Transaction, id: &kaspa_consensus_core::Hash) -> Vec<usize> {
    tx.outputs.iter().enumerate().filter(|(_, o)| o.covenant.map(|c| c.covenant_id) == Some(*id) && tb::bilateral_lib_names().iter().all(|n| tb::bilateral_script_spk(n).ok().as_ref() != Some(&o.script_public_key))).map(|(i, _)| i).collect()
}

/// What a transaction that spent the object `l` may have made, rebuilt from the arguments the copy that names `l`'s
/// input showed (`spender_of`) and the folder's objects `others`, and that copy's script: each is held to an output's
/// script by whoever takes it (`made_of`, `bsync::apply`). A statement, an addition, a merge, a net, a hand-over and a
/// taking of a position; a dispute of a statement, or the position again; an answer, a lapse, a dismiss or an
/// application of a disputed statement; a match of an order (from its arguments and its two orders'
/// landings, which rests and the clock: `match_made`, `order_landings`, with the transactions the reading walked, `walked`).
/// What `KpfStmtHold` may have made of the object `obj` it spent (its copy's arguments `args`): of a statement that
/// stands again, the frozen statement its freeze writes; of a frozen one, the statement its thaw writes and the
/// position its void writes.
pub(crate) fn hold_candidates(obj: &BilateralObj, args: Option<&[Vec<u8>]>) -> Vec<BilateralObj> {
    match obj {
        BilateralObj::Frozen { of, .. } => [Some(crate::hold_cmds::thawed(of)), crate::hold_cmds::bound_position(of)].into_iter().flatten().collect(),
        o if o.stated().is_some_and(|st| st.stands_again()) => {
            let Some(p) = args.filter(|p| p.len() == 15) else { return vec![] };
            let (Ok(back), Some(f)) = (<[u8; 32]>::try_from(&p[13][..]), num(&p[14])) else { return vec![] };
            vec![BilateralObj::Frozen { of: Box::new(o.clone()), back, f }]
        }
        _ => vec![],
    }
}

/// The position a taking of an offered side of `x` (`KpfOfferTakeBilateral`, its arguments `p`) writes: the newcomer's key
/// and the side's time as a hand-over's, from the position's landing, and what it adds in the side's margin. Of a
/// position of futures, of options or with a token leg alike: the taking opens no leg.
pub(crate) fn side_taken(x: &Bilateral, p: &[Vec<u8>], landed: i64) -> Option<Bilateral> {
    let (side, delta, n) = (num(p.get(5)?)?, num(p.get(11)?)?, <[u8; 32]>::try_from(&p.get(12)?[..]).ok()?);
    let mut y = x.passed(side, n, landed, i64::MAX, i64::MAX).ok()?;
    let m = if side == SIDE_A { &mut y.a_margin } else { &mut y.b_margin };
    *m = m.saturating_add(delta);
    Some(y)
}

pub(crate) fn candidates(tx: &Transaction, l: &Loaded, others: &[&Loaded], walked: &[(TransactionId, u64)]) -> Result<(&'static str, Vec<BilateralObj>), String> {
    let id = l.f.covenant_id;
    let under = under_id(tx, &id);
    let held = |i: usize| tx.outputs[i].value as i64;
    let (name, args) = match spender_of(tx, &l.f.op) {
        Some((n, a)) => (n, Some(a)),
        None => ("an unknown script", None),
    };
    let args_of = |want: &str| args.clone().filter(|_| name == want);
    let landed = l.f.daa.unwrap_or(0) as i64;
    let mut cands: Vec<BilateralObj> = vec![];
    // (The hold, docs/DESIGN-STAKE-CAP.md 5.2 to 5.5: a statement that stands again frozen, F and the key it goes back
    // to read from the freeze's arguments; a frozen one voided (the position it binds) or thawed (the statement again).
    // Of either form.)
    if name == "KpfStmtHold" {
        return Ok((name, hold_candidates(&l.obj, args.as_deref())));
    }
    // (A reserve on either side: `bwatch_either.rs`.)
    if let BilateralObj::Either(o) = &l.obj {
        let mut v = either::candidates(tx, l, o, name, args.as_ref(), others);
        // (Decision 121: a writer's order behind this reserve taken by a match of a series' book
        // (`KpfOrderMatchBehindOption.write` beside `KpfResTakeOption`): the reserve after its take, as the Indexer
        // rebuilds it, at the two orders' landings.)
        if matches!(o, kpf_protocol::either::EitherObj::Reserve { .. }) && matches!(name, "KpfResTakeOption" | "KpfOrderMatchBehindOption") {
            let mut items = vec![l];
            items.extend(others.iter().copied());
            for i in &tx.inputs {
                if let Some((_, p)) = spender_of(tx, &i.previous_outpoint).filter(|(n, p)| *n == "KpfOrderMatchBehindOption" && p.len() == 12) {
                    if let Some(m) = opt::behind_made(tx, &p, &l.lib, order_landings(tx, &p, &items, walked)) {
                        v.extend(m.objs.into_iter().filter(|x| matches!(x, BilateralObj::Either(kpf_protocol::either::EitherObj::Reserve { .. }))));
                    }
                }
            }
        }
        return Ok((name, v));
    }
    match &l.obj {
        BilateralObj::Position(x) => match name {
            "KpfBiState" => {
                let p = args_of("KpfBiState").ok_or("its arguments are not read")?;
                if p.len() == 13 {
                    let (kind, t0) = (num(&p[5]).unwrap_or(-1), num(&p[6]).unwrap_or(-1));
                    let said = p[7].clone();
                    if let (Some(tk), Some(outs), Ok(stater_key)) = (PosWithdraw::read(&said), Outs::read(&p[8]), <[u8; 32]>::try_from(&p[9][..])) {
                        // (An exit, docs/DESIGN-EXIT-ONE.md 2.3: the side's exit note at the second place, any key the
                        // stater, its time written only where it is a side's key, the note's fee the last entry; the
                        // statement holds the position's coins alone and the note is written again (review IR14-1).)
                        let noted = p[0].len() == 24 && p[0][8..16] != p[0][0..8];
                        if noted {
                            // (The note's leg and keeps are `xn`'s, bound in its h: docs/DESIGN-LAYOUT-W3.md, 4.2.)
                            if let Some(n) = x.key_of(tk.side).and_then(|key| kpf_protocol::exit::ExitNote::from_xn([0; 32], key, tk.side, &p[11])) {
                                if let Ok(hu) = kpf_protocol::exit::ticket_h_183(x, tk.side, n.k, n.keep_lo, n.keep_hi) {
                                    let n = kpf_protocol::exit::ExitNote { hu, ..n };
                                    crate::exit_cmds::ticket_known(&n);
                                    cands.push(BilateralObj::Offer(n.offer()));
                                }
                            }
                        }
                        let on = x.bound_by(kind, tk.side, t0, &stater_key);
                        let st = Statement { position: on.hash(), dispute_period: x.dispute_period, max_delay: x.t.late_daa, kind, t0, arg: blake2b(&said), outs, bond: x.bond_of(stater_of(kind, tk.side)), stater_key, held: l.f.amount as i64 };
                        cands.push(BilateralObj::Statement { on, st, said });
                    }
                }
            }
            "KpfBiDeposit" if !under.is_empty() => {
                let delta = held(under[0]) - l.f.amount as i64;
                for side in [SIDE_A, SIDE_B] {
                    if let Ok(y) = x.added(side, delta, l.f.daa.unwrap_or(0) as i64, i64::MAX) {
                        cands.push(BilateralObj::Position(y));
                    }
                }
            }
            "KpfBiMerge" => {
                for o in others {
                    if let BilateralObj::Position(y) = &o.obj {
                        for (p1, p2) in [((x, l), (y, *o)), ((y, *o), (x, l))] {
                            let s1 = kpf_protocol::bilateral::Shown { x: p1.0, held: p1.1.f.amount as i64, landed: p1.1.f.daa.unwrap_or(0) as i64 };
                            let s2 = kpf_protocol::bilateral::Shown { x: p2.0, held: p2.1.f.amount as i64, landed: p2.1.f.daa.unwrap_or(0) as i64 };
                            // (Each who-signs: a signer's time is 2 more, so the outputs say which: docs/DESIGN-LAYOUT-W3.md,
                            // "As built, build BIRTH".)
                            for by in [kpf_protocol::bilateral::By::Nobody, kpf_protocol::bilateral::By::A, kpf_protocol::bilateral::By::B, kpf_protocol::bilateral::By::Both] {
                                if let Ok(m) = Bilateral::merge(&s1, &s2, i64::MAX, by) {
                                    cands.push(BilateralObj::Position(m));
                                }
                            }
                        }
                    }
                }
            }
            // (The sort's out, docs/DESIGN-SORT-LIVE.md, "As built, S1": R and Q' rebuilt from the two positions it spent, the
            // one re-paired whole either; Y's margin in R read from what R holds, the middle's top-up in it.)
            "KpfBiOut" => {
                for o in others {
                    if let BilateralObj::Position(y) = &o.obj {
                        for (p1, p2) in [((x, l), (y, *o)), ((y, *o), (x, l))] {
                            let s1 = kpf_protocol::bilateral::Shown { x: p1.0, held: p1.1.f.amount as i64, landed: p1.1.f.daa.unwrap_or(0) as i64 };
                            let s2 = kpf_protocol::bilateral::Shown { x: p2.0, held: p2.1.f.amount as i64, landed: p2.1.f.daa.unwrap_or(0) as i64 };
                            if let Ok(w0) = kpf_protocol::sort::out_written(&s1, &s2, 0) {
                                let top = under.first().map(|i| held(*i) - w0.r_value).unwrap_or(0).max(0);
                                if let Ok(w) = kpf_protocol::sort::out_written(&s1, &s2, top) {
                                    cands.push(BilateralObj::Position(w.r));
                                    if let Some(r) = w.rest {
                                        cands.push(BilateralObj::Position(r));
                                    }
                                }
                            }
                        }
                    }
                }
            }
            // (Its twin for a position with a holding fee: the same two orders, each leg keeping its fee and clock.)
            "KpfBiMergeHoldingFee" => {
                for o in others {
                    if let BilateralObj::Position(y) = &o.obj {
                        for (p1, p2) in [((x, l), (y, *o)), ((y, *o), (x, l))] {
                            let s1 = kpf_protocol::bilateral::Shown { x: p1.0, held: p1.1.f.amount as i64, landed: p1.1.f.daa.unwrap_or(0) as i64 };
                            let s2 = kpf_protocol::bilateral::Shown { x: p2.0, held: p2.1.f.amount as i64, landed: p2.1.f.daa.unwrap_or(0) as i64 };
                            if let Ok(m) = Bilateral::merge_fee(&s1, &s2, i64::MAX) {
                                cands.push(BilateralObj::Position(m));
                            }
                        }
                    }
                }
            }
            "KpfBiNet" => {
                let p = args_of("KpfBiNet").ok_or("its arguments are not read")?;
                if p.len() >= 9 {
                    let (ia, ib, ep) = (num(&p[6]).unwrap_or(-1), num(&p[7]).unwrap_or(-1), num(&p[8]).unwrap_or(-1));
                    if ia >= 0 && ib >= 0 {
                        if let Ok(kpf_protocol::bilateral::BilateralNet::Goes(y)) = x.net(l.f.amount as i64, ia as usize, ib as usize, ep, l.f.daa.unwrap_or(0) as i64, i64::MAX, kpf_protocol::bilateral::By::Both) {
                            cands.push(BilateralObj::Position(y));
                        }
                    }
                }
            }
            // (Its twin for a position with a holding fee: who signed and the time the cancelled units were paid to are
            // in its arguments, and they set its rounding and what it paid.)
            "KpfBiNetHoldingFee" => {
                let p = args_of("KpfBiNetHoldingFee").ok_or("its arguments are not read")?;
                if p.len() >= 15 {
                    let (ia, ib, ep, t) = (num(&p[7]).unwrap_or(-1), num(&p[8]).unwrap_or(-1), num(&p[9]).unwrap_or(-1), num(&p[11]).unwrap_or(-1));
                    let signed = |s: &[u8]| s.len() == 65 && s[64] == 1;
                    let by = match (signed(&p[13]), signed(&p[14])) {
                        (true, true) => kpf_protocol::bilateral::By::Both,
                        (true, false) => kpf_protocol::bilateral::By::A,
                        (false, true) => kpf_protocol::bilateral::By::B,
                        (false, false) => kpf_protocol::bilateral::By::Nobody,
                    };
                    if ia >= 0 && ib >= 0 && t >= 0 {
                        if let Ok(kpf_protocol::bilateral::BilateralNet::Goes(y)) = x.net_fee(l.f.amount as i64, ia as usize, ib as usize, ep, t, landed, i64::MAX, by) {
                            cands.push(BilateralObj::Position(y));
                        }
                    }
                }
            }
            // (A side handed to a newcomer, or taken by one from a note: the key and the side's time written as
            // `Bilateral::passed` writes them, from the position's landing; a taking adds its delta to the side's margin.
            // What the input shown landed at is the script's to hold, not what is made.)
            "KpfBiHandOver" => {
                let p = args_of("KpfBiHandOver").ok_or("its arguments are not read")?;
                if let (Some(side), Some(to)) = (p.get(5).and_then(|b| num(b)), p.get(6).and_then(|b| <[u8; 32]>::try_from(&b[..]).ok())) {
                    if let Ok(y) = x.passed(side, to, landed, i64::MAX, i64::MAX) {
                        cands.push(BilateralObj::Position(y));
                    }
                }
            }
            "KpfOfferTakeBilateral" => {
                let p = args_of("KpfOfferTakeBilateral").ok_or("its arguments are not read")?;
                cands.extend(side_taken(x, &p, landed).map(BilateralObj::Position));
            }
            _ => {}
        },
        BilateralObj::Order(_) => {
            // (Which order rests, the fee's clock and each side's time are the two orders' landings: docs/DESIGN-ONE-BOOK.md,
            // 3; docs/DESIGN-EXIT-ONE.md, 2.2 (E).)
            if let Some(p) = args_of("KpfOrderMatch") {
                let mut held: Vec<&Loaded> = vec![l];
                held.extend(others.iter().copied());
                let known = order_landings(tx, &p, &held, walked);
                cands.extend(match_found(tx, &p, &l.lib, known).map(|(_, v)| v).unwrap_or_default());
            }
        }
        BilateralObj::Statement { on, st, said } => {
            cands.push(BilateralObj::Position(on.clone()));
            // (A late void writes it again with the other side's quarter in its margin: `Bilateral::voided`.)
            if let Some(d) = l.f.daa {
                cands.push(BilateralObj::Position(on.voided(st, d)));
            }
            if let Some(tk) = PosWithdraw::read(said) {
                if let Some(y) = on.after_of_kind(st.kind, &tk, st.t0) {
                    cands.push(BilateralObj::Position(y));
                }
            }
            if let Some(p) = args_of("KpfStmtDisputePoint") {
                if p.len() >= 2 {
                    if let (Ok(disputer), Some(point)) = (<[u8; 32]>::try_from(&p[p.len() - 2][..]), num(&p[p.len() - 1])) {
                        cands.push(BilateralObj::Pointed { on: on.clone(), q: Pointed { st: *st, disputer, point }, said: said.clone() });
                    }
                }
            }
        }
        BilateralObj::Pointed { on, q, said } => {
            cands.push(BilateralObj::Position(on.clone()));
            // (One mark, a point no price note answered; two, a price's answer or a late dispute dismissed.)
            cands.extend([q.stood(), q.dismissed()].map(|st| BilateralObj::Statement { on: on.clone(), st, said: said.clone() }));
        }
        _ => {}
    }
    Ok((name, cands))
}

/// What `KpfOrderMatch` made, from its arguments (`bilateral_build::bilateral_match_as`: the terms' 201 bytes, each
/// order's owner and twelve numbers, the units, the price) and `at`, the landings of the two orders' outputs (the
/// long's, the short's), which the arguments do not show: the resting order is the one whose first landing is the
/// earlier (an order's eleventh number where it carries one, else its output's landing), the long at one DAA score; the
/// fee written is its number, counted from the later of the outputs' landings (docs/DESIGN-ONE-BOOK.md, 3, and the
/// corrections of review IR20), and each side's time is that landing made even (the stamp of docs/DESIGN-EXIT-ONE.md,
/// 2.2 (E)); each side's birth is of its order's seed and its output's landing; what rests of each order carries its
/// first landing and, as its seed, its side's birth. `None` where they are not known: the position is
/// written with no time, which fits no output of a match. Each order is taken as holding plenty: what it held decides
/// only what rests of it holds, an output's value.
pub(crate) fn match_made(p: &[Vec<u8>], at: Option<[i64; 2]>) -> Option<(crate::bilateral_cmds::Book, Vec<BilateralObj>)> {
    use kpf_protocol::bilateral::BilateralRest;
    use kpf_protocol::either::EitherOrder;
    if p.len() < 10 {
        return None;
    }
    let book = crate::bilateral_cmds::Book::read(&p[3]).ok()?;
    let order = |k: usize| -> Option<kpf_protocol::bilateral::BilateralOrder> { EitherOrder::from_parts(book.hash(), <[u8; 32]>::try_from(&p[k][..]).ok()?, [0; 32], &p[k + 1]).ok()?.in_position() };
    let (long, short) = (order(4)?, order(6)?);
    let plenty = i64::MAX / 4;
    let (n, x) = (num(&p[8])?, num(&p[9])?);
    let landed = at.unwrap_or([0, 0]);
    let m = kpf_protocol::bilateral::bilateral_match_at(&book.terms, &long, plenty, &short, plenty, n, x, landed).ok()?;
    let position = match at {
        Some([a, b]) => m.position.stamped(kpf_protocol::bilateral::match_stamp(a.max(b).max(0) as u64, 0)),
        None => m.position,
    };
    let mut v = vec![BilateralObj::Position(position)];
    for r in [m.long, m.short] {
        if let BilateralRest::Order(o, _) = r {
            v.push(BilateralObj::Order(o));
        }
    }
    Some((book, v))
}

/// The landings of the two orders a match spent (its arguments `p`; the first names their inputs): each
/// the DAA score of the chain block that accepted the transaction that wrote it, where the reading walked that one
/// (`walked`, as `follow.rs` reads the chain: what `OpTxInputDaaScore` shows of it), else its file's among `held`.
pub(crate) fn order_landings(tx: &Transaction, p: &[Vec<u8>], held: &[&Loaded], walked: &[(TransactionId, u64)]) -> [Option<i64>; 2] {
    let landing = |j: i64| -> Option<i64> {
        let op = tx.inputs.get(usize::try_from(j).ok()?)?.previous_outpoint;
        let d = walked.iter().find(|(id, _)| *id == op.transaction_id).map(|(_, d)| *d);
        d.or_else(|| held.iter().find(|o| o.f.op == op).and_then(|o| o.f.daa)).map(|d| d as i64)
    };
    let places = p.first().filter(|w| w.len() == 24).map(|w| [kpf_protocol::state::int8(&w[0..8]), kpf_protocol::state::int8(&w[8..16])]).unwrap_or([-1, -1]);
    [landing(places[0]), landing(places[1])]
}

/// The most DAA a search for a fee position's clock goes over (B.6, 4): a day. Only an order whose landing neither the
/// match's own transaction shows (its populated inputs) nor the folder holds is searched for.
const FEE_SEARCH_DAA: i64 = 864_000;

/// What `KpfOrderMatch` made in `tx` (its arguments `p`; `match_made`), at its two orders' landings `known`: where both
/// are known, at them (docs/DESIGN-ONE-BOOK.md, 3); where one is known alone, the other is taken at it, before it, and
/// searched for after it and before it (a day each way, `FEE_SEARCH_DAA`; where both are known and fit nothing, each
/// order's landing read kept in turn and the other's searched so, then both at one landing a day back from the later),
/// the position written at each (the fee's clock and each side's time,
/// made even: docs/DESIGN-EXIT-ONE.md, 2.2 (E); the searched order's side's birth, of its seed and that landing:
/// docs/DESIGN-LAYOUT-W3.md, "As built, build BIRTH") held to the outputs of `tx` under the library `lib`; where none
/// is, nothing. Of what it made, only what fits an output of `tx` is kept: a rest whose first landing is its order's
/// output's, where that landing is not known, is not.
pub(crate) fn match_found(tx: &Transaction, p: &[Vec<u8>], lib: &[u8; 32], known: [Option<i64>; 2]) -> Option<(crate::bilateral_cmds::Book, Vec<BilateralObj>)> {
    let spks: Vec<_> = tx.outputs.iter().map(|o| o.script_public_key.clone()).collect();
    let fits = |v: &[BilateralObj]| v.first().is_some_and(|o| spks.contains(&hash_spk(lib, &o.hash())));
    let kept = |(book, v): (crate::bilateral_cmds::Book, Vec<BilateralObj>)| -> (crate::bilateral_cmds::Book, Vec<BilateralObj>) { (book, v.into_iter().filter(|o| spks.contains(&hash_spk(lib, &o.hash()))).collect()) };
    // (Both known: at them. Where that fits no output (a landing read is not the one the match was built on), each
    // order's landing read is kept in turn and the other's searched, as from one landing known: each side's birth is of
    // its order's exact landing, so the one read right is kept.)
    let sides: Vec<(bool, i64)> = match known {
        [Some(a), Some(b)] => {
            let (book, v) = match_made(p, Some([a, b]))?;
            if fits(&v) {
                return Some((book, v));
            }
            vec![(true, a), (false, b)]
        }
        [Some(a), None] => vec![(true, a)],
        [None, Some(b)] => vec![(false, b)],
        _ => return None,
    };
    for (long_known, a) in sides {
        let at = |u: i64| if long_known { [a, u] } else { [u, a] };
        // (The order searched for: its side, and its seed, the twelfth of its numbers the match shows.)
        let k = usize::from(long_known);
        let Some(seed) = p.get(if long_known { 7 } else { 5 }).and_then(|b| b.get(100..108)).and_then(|b| <[u8; 8]>::try_from(b).ok()) else { continue };
        // (The other at the same DAA score, before it, then after it: the position then counts from it.)
        for u in [a, a - 1, a + 1] {
            let Some((book, v)) = match_made(p, Some(at(u))) else { continue };
            if fits(&v) {
                return Some(kept((book, v)));
            }
            if u == a {
                continue;
            }
            let BilateralObj::Position(x) = &v[0] else { continue };
            let mut y = x.clone();
            let f = y.fee_of(0);
            // (After it, the stamp, the clock and the side's birth move; before it, the side's birth alone: each landing,
            // odd or even, is born otherwise.)
            let later = u > a;
            let mut search = |from: i64| -> bool {
                if later {
                    if let Some(f) = f {
                        y.fees = vec![Some(kpf_protocol::bilateral::HoldingFee { from, ..f })];
                    }
                    y = y.stamped(kpf_protocol::bilateral::match_stamp(from as u64, 0));
                }
                y.birth[k] = kpf_protocol::bilateral::side_birth(&seed, from);
                spks.contains(&hash_spk(lib, &y.hash()))
            };
            let found = if later { (a + 2..=a + FEE_SEARCH_DAA).find(|w| search(*w)) } else { ((a - FEE_SEARCH_DAA).max(0)..=a - 2).rev().find(|w| search(*w)) };
            if let Some(w) = found {
                return match_made(p, Some(at(w))).map(kept);
            }
        }
    }
    // (Both read, and neither as the match was built on: both orders taken at one landing, from the later read back a
    // day, as two orders of one block land; the stamp, the clock and both births move with it.)
    if let [Some(a), Some(b)] = known {
        let top = a.max(b);
        let seed = |k: usize| p.get(k).and_then(|b| b.get(100..108)).and_then(|b| <[u8; 8]>::try_from(b).ok());
        if let (Some(sl), Some(ss), Some((_, v))) = (seed(5), seed(7), match_made(p, Some([top, top]))) {
            if let Some(BilateralObj::Position(x)) = v.first() {
                let mut y = x.clone();
                let f = y.fee_of(0);
                let found = ((top - FEE_SEARCH_DAA).max(0)..=top).rev().find(|u| {
                    if let Some(f) = f {
                        y.fees = vec![Some(kpf_protocol::bilateral::HoldingFee { from: *u, ..f })];
                    }
                    y = y.stamped(kpf_protocol::bilateral::match_stamp(*u as u64, 0));
                    y.birth = [kpf_protocol::bilateral::side_birth(&sl, *u), kpf_protocol::bilateral::side_birth(&ss, *u)];
                    spks.contains(&hash_spk(lib, &y.hash()))
                });
                if let Some(u) = found {
                    return match_made(p, Some([u, u])).map(kept);
                }
            }
        }
    }
    None
}

// ---------------------------------------------------------------- what stands no more (live run 45)

/// Where an object's output is at the node (docs/DESIGN-OPTIONS.md decisions 41 to 44; live run 45), as the reference
/// takes it: the node's list of outputs is the truth.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Stands {
    /// Listed, landed at this DAA score.
    Listed(u64),
    /// Not listed: the transaction that writes it waits at the node.
    Comes,
    /// Not listed: a transaction waiting at the node spends it.
    Spending,
    /// Not listed, its transaction not waiting, nothing waiting spends it: spent, or never landed.
    No,
}

/// `Stands` of the output `op` at the address `at`: the node's list, then whether its transaction waits there, then
/// whether a waiting transaction spends it, then the list again (a transaction taken in a block between the first list
/// and the questions of waiting is listed then).
pub(crate) fn stands_at<T: crate::node::Transport>(n: &mut crate::node::Node<T>, at: &str, op: &TransactionOutpoint) -> R<Stands> {
    let at = [at.to_string()];
    let listed = |n: &mut crate::node::Node<T>| -> R<Option<u64>> { Ok(n.utxos(&at)?.into_iter().find(|u| u.op == *op).map(|u| u.daa)) };
    if let Some(d) = listed(n)? {
        return Ok(Stands::Listed(d));
    }
    if n.waiting(&op.transaction_id.to_string())? {
        return Ok(Stands::Comes);
    }
    if n.waiting_spends(&at)?.contains(&format!("{}:{}", op.transaction_id, op.index)) {
        return Ok(Stands::Spending);
    }
    Ok(match listed(n)? {
        Some(d) => Stands::Listed(d),
        None => Stands::No,
    })
}

/// An object file of the folder the loop acts on: its path, its output, its script, its landing.
struct Obj {
    path: String,
    op: TransactionOutpoint,
    redeem: Vec<u8>,
    daa: Option<u64>,
}

/// The object files of the folder the loop acts on: a bilateral object of either form (a position, what stands on one,
/// an order, a series' order, an offer), a token object, an option object.
fn objects(w: &Watch) -> Vec<Obj> {
    let mut v: Vec<Obj> = folder(w).0.into_iter().map(|en| Obj { path: en.path, op: en.l.f.op, redeem: en.l.f.redeem, daa: en.l.f.daa }).collect();
    v.extend(token::folder(w).0.into_iter().map(|en| Obj { path: en.path, op: en.l.f.op, redeem: en.l.f.redeem, daa: en.l.f.daa }));
    v.extend(opt::folder(w).0.into_iter().map(|en| Obj { path: en.path, op: en.l.f.op, redeem: en.l.f.redeem, daa: en.l.f.daa }));
    v
}

/// The file `path` moved into `DIR/sub/` (`spent/` or `gone/`); a name already there is kept and the new one numbered,
/// as in `undone/`. Whether it moved.
fn moved_to(w: &Watch, path: &str, sub: &str) -> bool {
    moved_into(&w.dir, path, sub)
}

/// `moved_to` in the folder `dir` (a loop's, or a registry's: the day notes followed, decision 67).
fn moved_into(dir: &Path, path: &str, sub: &str) -> bool {
    let p = Path::new(path);
    let Some(name) = p.file_name().and_then(|x| x.to_str()) else { return false };
    let d = dir.join(sub);
    std::fs::create_dir_all(&d).is_ok() && std::fs::rename(p, follow::free_name(&d, name)).is_ok()
}

/// The alarm of an object moved to `gone/` (decision 42): said once, since the loop acts on it no more.
fn gone_said(path: &str, op: &TransactionOutpoint, why: &str) -> String {
    format!("{path} (its output {}:{}) {why}: moved to gone/, and the loop acts on it no more (docs/DESIGN-OPTIONS.md decision 42; live run 45: a position spent before the loop began was closed every round, and the node refused each). Where it was a position of yours or a statement on one, find what spent it (an explorer of the chain, the counterparty's files) and dispute it by hand by its last time, or give the folder the files of what spent it; a file of gone/ comes back by hand", op.transaction_id, op.index)
}

/// Decision 41 (live run 45): the object files of the folder whose output a transaction of the folder spent go to
/// `spent/`, whether their spender's file came from the chain's reading or was given by hand. A file says what its
/// transaction spent (`spends`, written by every command and by the loop since live run 45) where its object landed (its
/// DAA, or the node lists it: `live`) or where it is in `spent/` (what made it landed); an option statement or a
/// disputed one says it by what it binds, where its file says nothing of it (`opt::bound_spends`). An output the node
/// lists (`live`) is never moved. The count moved.
fn spent_by_folder(w: &Watch, live: Option<&HashMap<TransactionOutpoint, u64>>) -> usize {
    let by = folder_spends(w, live);
    let mut moved = 0;
    // (Decision 67: a day note's file too, where a file of the folder whose landing is known read it and wrote it again.)
    for ob in objects(w).into_iter().chain(opt::note_objs(w)) {
        let Some(spender) = by.get(&ob.op) else { continue };
        if live.is_some_and(|l| l.contains_key(&ob.op)) || *spender == ob.path {
            continue;
        }
        if moved_to(w, &ob.path, "spent") {
            moved += 1;
            println!("{} (its output {}:{}) is spent by the transaction of the folder's file {spender}: moved to spent/ (docs/DESIGN-OPTIONS.md decision 41)", ob.path, ob.op.transaction_id, ob.op.index);
        }
    }
    moved
}

/// The outputs the folder's files say their landed transactions spent (`spent_by_folder`), each with the file that says
/// it.
fn folder_spends(w: &Watch, live: Option<&HashMap<TransactionOutpoint, u64>>) -> HashMap<TransactionOutpoint, String> {
    let mut by: HashMap<TransactionOutpoint, String> = HashMap::new();
    // (Decision 123: and `gone/`, where a file says its landing: what made it landed, whatever became of it since. Live
    // run 54: the position a mark's apply wrote went to `gone/`, spent by a statement nobody read, and the mark it spent
    // stayed and was applied again every round.)
    for (d, top) in [(w.dir.clone(), true), (w.dir.join("spent"), false), (w.dir.join("gone"), true)] {
        let Ok(rd) = std::fs::read_dir(&d) else { continue };
        for p in rd.flatten().map(|f| f.path()).filter(|p| p.is_file() && p.extension().and_then(|x| x.to_str()) == Some("json")) {
            let path = p.display().to_string();
            let Ok(v) = read_json(&path) else { continue };
            let (Some(spends), Some(op)) = (v.get("spends").and_then(Value::as_array), v.get("outpoint").and_then(|o| crate::files::outpoint_from(o).ok())) else { continue };
            if top && v.get("daa").and_then(Value::as_u64).is_none() && !live.is_some_and(|l| l.contains_key(&op)) {
                continue;
            }
            for s in spends {
                if let Ok(o) = crate::files::outpoint_from(s) {
                    by.entry(o).or_insert_with(|| path.clone());
                }
            }
        }
    }
    for (o, p) in opt::bound_spends(w, live) {
        by.entry(o).or_insert(p);
    }
    by
}

/// Decision 42 (live run 45): a send of the loop that the node refused as spending what is not there (an orphan, or an
/// output already spent). Each input of it that is a folder object's output is looked for at the node (`stands_at`);
/// one that is not listed, whose transaction does not wait there and that nothing waiting spends, goes to `gone/`, and
/// that is said in the error returned, which the round alarms once: no later round builds on it again (the run's
/// position spent before the loop began was closed every round, 255 refusals). An output a waiting transaction spends
/// stays: its spender is read when it lands.
fn refused_aside(w: &Watch, node: &mut N, tx: &Transaction, x: String) -> String {
    if !refused_input(&x) {
        return x;
    }
    // (Decision 256 of docs/DESIGN-STAKE-CAP.md: an object of the folder a transaction waiting at the node spends is left
    // to it, said: a send of any job, after a restart too. A copy of a script so held is not this: its send takes another.)
    if let Some(said) = held_object(w, node, tx, &x) {
        return said;
    }
    let Some(n) = node.as_mut() else { return x };
    let ins: HashSet<TransactionOutpoint> = tx.inputs.iter().map(|i| i.previous_outpoint).collect();
    let mut said = vec![];
    for ob in objects(w).into_iter().filter(|ob| ins.contains(&ob.op)) {
        if matches!(stands_at(n, &p2sh_address(&ob.redeem, w.net), &ob.op), Ok(Stands::No)) && moved_to(w, &ob.path, "gone") {
            said.push(gone_said(&ob.path, &ob.op, "is not at the node: a transaction built on it was refused, its output is not listed, its transaction does not wait there and nothing waiting spends it"));
        }
    }
    // (Decision 67: a day note it read, spent and written again by another's drop or answer: followed to where it
    // stands now, so that no later round builds on the spent output.)
    if opt::notes_followed(w, n, Some(&ins), &mut said) > 0 {
        said.push("a day note the refused transaction read was followed to where it stands now (docs/DESIGN-OPTIONS.md decision 67): the next round builds on it".into());
    }
    if said.is_empty() {
        x
    } else {
        format!("{x}. {}", said.join(". "))
    }
}

/// The output a refusal names as spent by a waiting transaction (rusty-kaspa: "output (TXID, INDEX) already spent by
/// transaction ID in the mempool"), where it names one.
fn named_output(refusal: &str) -> Option<TransactionOutpoint> {
    let rest = refusal.split("output (").nth(1)?;
    let id: String = rest.chars().take_while(|c| c.is_ascii_hexdigit()).collect();
    let index: u32 = rest.get(id.len()..)?.strip_prefix(", ")?.chars().take_while(|c| c.is_ascii_digit()).collect::<String>().parse().ok()?;
    Some(TransactionOutpoint { transaction_id: kpf_protocol::error::hex32(&id).ok().map(TransactionId::from_bytes)?, index })
}

/// Decision 256 (live run 59, finding 3 (b)): where the node refused `tx` for an output a waiting transaction spends, and
/// that output is an object of the folder among its inputs (the output the refusal names; else the one the node says a
/// waiting transaction spends), what is said: it is left to that transaction (the loop's own, or another's), and the
/// round tries again once it has landed or left. `None`: no object of the folder so held (a copy of a script, a coin).
fn held_object(w: &Watch, node: &mut N, tx: &Transaction, x: &str) -> Option<String> {
    let id = crate::node::spender_named(x)?;
    let ins: HashSet<TransactionOutpoint> = tx.inputs.iter().map(|i| i.previous_outpoint).collect();
    let obs: Vec<Obj> = objects(w).into_iter().filter(|ob| ins.contains(&ob.op)).collect();
    let ob = match named_output(x) {
        Some(op) => obs.into_iter().find(|ob| ob.op == op)?,
        None => {
            let n = node.as_mut()?;
            let addrs: Vec<String> = obs.iter().map(|ob| p2sh_address(&ob.redeem, w.net)).collect();
            let taken = n.waiting_spends(&addrs).ok()?;
            obs.into_iter().find(|ob| taken.contains(&format!("{}:{}", ob.op.transaction_id, ob.op.index)))?
        }
    };
    let own = w.rt.sent.borrow().iter().any(|t| t.id().to_string() == id);
    Some(format!("{} (its output {}:{}) is spent by {} {} waiting at the node: left to it, looked at again once it lands or leaves {NOT_ALARM}", ob.path, ob.op.transaction_id, ob.op.index, if own { "the loop's own transaction" } else { "the transaction" }, &id[..16]))
}

/// Decision 42 at the loop's first reading of the chain (`read_chain`): the folder's objects of no landing (`daa`
/// null: written before their transaction landed, or given by hand) that the node does not list (`live`) are looked for
/// at it (`stands_at`): one whose transaction or spender waits stays; one listed meanwhile has its landing written; any
/// other goes to `gone/`, said once. The count moved.
fn unlanded_aside<T: crate::node::Transport>(w: &Watch, n: &mut crate::node::Node<T>, live: &HashMap<TransactionOutpoint, u64>, alarms: &mut Vec<String>) -> usize {
    let mut moved = 0;
    for ob in objects(w).into_iter().filter(|ob| ob.daa.is_none() && !live.contains_key(&ob.op)) {
        match stands_at(n, &p2sh_address(&ob.redeem, w.net), &ob.op) {
            Ok(Stands::Listed(d)) => {
                if let Ok(mut v) = read_json(&ob.path) {
                    v["daa"] = json!(d);
                    let _ = write_json(Path::new(&ob.path), &v);
                }
            }
            Ok(Stands::Comes) => println!("{} says no landing and its transaction waits at the node: read once it lands", ob.path),
            Ok(Stands::Spending) => println!("{} says no landing and a transaction waiting at the node spends it: read once that lands", ob.path),
            Ok(Stands::No) => {
                if moved_to(w, &ob.path, "gone") {
                    moved += 1;
                    alarms.push(gone_said(&ob.path, &ob.op, "says no landing and is not at the node at the loop's first reading of the chain: its output is not listed, its transaction does not wait there and nothing waiting spends it (spent before the reading began, or never landed)"));
                }
            }
            Err(x) => println!("{} says no landing and was not looked for at the node: {x}", ob.path),
        }
    }
    moved
}

/// What a round's reading of the chain came to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Chain {
    /// Every watched object read.
    Whole,
    /// Something is left for a round soon: a spender seen waiting or not found, a copy ahead of the reading, a walk cut
    /// at its bound, what a reorganization undid, or a failure of the node.
    Unfinished,
}

/// Whether a file of the folder is an order of a series' book (its file keeps the series: docs/DESIGN-OPTIONS.md 2.2).
fn is_series_order(en: &Entry) -> bool {
    matches!(en.l.obj, BilateralObj::Order(_)) && en.l.v.get("series").is_some()
}

/// Whether an object of the folder is the watched keys': a position of theirs, a statement on one (of no price too,
/// whatever family its position is of: review A24D-1), a note of theirs.
/// A frozen statement is the statement's (decision 236 of docs/DESIGN-STAKE-CAP.md, live run 56: the loop's own freeze
/// was never read, so its file had no landing and the loop voided and thawed nothing).
fn is_watched(w: &Watch, o: &BilateralObj) -> bool {
    match o {
        BilateralObj::Offer(n) => w.me.contains(&n.key),
        BilateralObj::Frozen { of, .. } => is_watched(w, of),
        BilateralObj::Either(x) => either::watched(w, x),
        BilateralObj::NoPrice(o) => [SIDE_A, SIDE_B].iter().any(|s| w.me.contains(&o.on.key_of(*s))),
        o => position_of(o).is_some_and(|x| ours(w, x)),
    }
}

/// The reading of the chain of a round (3.1), through the node's covenant index (`follow.rs`; decisions 128 to 136).
/// First where the library's copies stand (`snapshot`: the outputs under the library's id, each with its landing) and
/// the outputs of the watched objects. What a reorganization took out is undone first: a transaction the folder applied
/// whose input stands again (a file it made goes to `undone/`, one it spent comes back from `spent/`), and the round
/// ends there (the folder is read again in a round soon). Where no watched object is gone, nothing more is read and the
/// place is where the copies stand. An object gone is followed to its spender: the node's waiting transactions, else the
/// copies of the library's scripts walked back from where they stand to where they stood, newest first, each
/// transaction asked by its landing (`walk_with`). What that made is rebuilt and its files written, the object moved to
/// `spent/`, and what was done kept, to be undone if a reorganization takes it out. What it made that another
/// transaction read this round spends is followed to that one in the same round, to the end of the chain of spends (live
/// run W3: a statement read again after a reorganization, and the loop's own dispute of it read in the same walk). What
/// is not rebuilt is an alarm that names the outpoint and, where it was read, its spender. `seen`: the node's DAA score
/// this round.
fn read_chain(w: &Watch, node: &mut N, state: &mut State, alarms: &mut Vec<String>, seen: u64) -> R<Chain> {
    let n = node.as_mut().ok_or("no node")?;
    let path = w.dir.join(CURSOR);
    // (`--from-now`: the reading begins again at the present, at the first round of this process.)
    let fresh = w.a.has("from-now") && !w.rt.begun.replace(true);
    let kept = Store::open(&path).filter(|_| !fresh);
    let lib = {
        let (all, _) = folder(w);
        let tall = token::folder(w).0;
        let oall = opt::folder(w).0;
        all.iter().find(|en| is_watched(w, &en.l.obj) || is_series_order(en)).map(|en| en.l.lib).or_else(|| tall.first().map(|en| en.l.lib)).or_else(|| oall.first().map(|en| en.l.lib)).or_else(|| kept.as_ref().and_then(|s| s.rest.get("lib").and_then(Value::as_str)).and_then(|h| kpf_protocol::error::hex32(h).ok()))
    };
    // (A folder that watches nothing, and never did, reads nothing.)
    let Some(lib) = lib else { return Ok(Chain::Whole) };
    let begun = kept.is_none();
    let mut st = match kept {
        Some(s) => s,
        None => {
            println!("the loop's reading of the chain begins this round, at the node's present: what was spent before it is known from the folder's files only");
            Store::begin(&path, seen)
        }
    };
    st.rest.insert("lib".into(), json!(to_hex(&lib)));
    let mut stood = st.ops("stood");
    let mut top = st.ops("top");
    let left_before: Vec<(TransactionOutpoint, u64)> = st.ats("left");
    // (Decision 120: the records of sends whose process stopped between their submit and their files, resolved at the
    // node and against the transactions the loop read, before the folder is listed: their files written where they wait
    // or landed.)
    if !crate::sending::records(&w.dir).is_empty() {
        crate::sending::resolve_all(&w.dir, n, Some(&st.landings()), alarms);
    }
    // 1. Where the copies stand, and the watched objects' outputs.
    let (all, _) = folder(w);
    let watched: Vec<&Entry> = all.iter().filter(|en| is_watched(w, &en.l.obj)).collect();
    // (The copies of the 249 form's token scripts are walked where an object of that form is in the folder: one that
    // takes a token leg, or a token position of it.)
    let of_249 = watched.iter().any(|en| matches!(&en.l.obj, BilateralObj::Either(o) if o.position().is_some())) || token::folder(w).0.iter().any(|en| token::position_of(&en.l.obj).is_some_and(|t| t.on_249()));
    let of_183_token = token::folder(w).0.iter().any(|en| token::position_of(&en.l.obj).is_some_and(|t| !t.on_249()));
    // (The folder's option objects, every one of them: followed as the others, `opt::made_of`; their scripts' copies
    // walked where it holds one.)
    let oall = opt::folder(w).0;
    // (The folder's token objects, every one of them (a vault and its note too): followed as the others, `token::made_of`.)
    let tall = token::folder(w).0;
    // (The series' orders of the folder, any owner's: listed and followed as the watched objects, so that an order's
    // landing is written and its cancel or refund read from the chain (live run 45: an order the owner's loop cancelled
    // stayed in the folder; docs/DESIGN-OPTIONS.md decision 44).)
    let sall: Vec<&Entry> = all.iter().filter(|en| is_series_order(en)).collect();
    let mut addrs: Vec<String> = watched.iter().chain(sall.iter()).map(|en| p2sh_address(&en.l.f.redeem, w.net)).chain(tall.iter().map(|en| p2sh_address(&en.l.f.redeem, w.net))).chain(oall.iter().map(|en| p2sh_address(&en.l.f.redeem, w.net))).collect();
    addrs.sort();
    addrs.dedup();
    // (Listed before the copies: a spender that lands between the two lists shows among the copies, never past both.)
    let list = if addrs.is_empty() { vec![] } else { n.utxos(&addrs)? };
    let live: HashMap<TransactionOutpoint, u64> = list.iter().map(|u| (u.op, u.daa)).collect();
    let snap = snapshot(n, &lib, of_249, of_183_token, !oall.is_empty())?;
    if begun {
        stood = follow::Place::at_begin(&snap.listed).stood;
    }
    // (Review T37-2: a library of one copy of the dispute's script is one that anyone keeps busy.)
    if snap.disputes == Some(1) && !w.rt.one_copy.replace(true) {
        alarms.push("the library has one copy of KpfStmtDisputePoint at the node: whoever keeps it busy (a chain of its own operations waiting at the node) delays every dispute until its transactions are in a block; the loop waits for them within each dispute's time. Copy it (`library copy --lib GENESIS-tx.json --copy KpfStmtDisputePoint --node URL`) so that a dispute takes another".into());
    }
    // (Review IR10-1: a match of a side behind spends its copy and each take's only where it stood 20 DAA unspent; one
    // copy is one that anyone holds back.)
    // (Review IR14-6: every ticket of the registry goes through a copy of the offer script, every statement on a 249
    // position through one of its state script; the library's creator runs `library copy` three times.)
    if !snap.exit_short.is_empty() && !w.rt.exit_short.replace(true) {
        alarms.push(exit_short_said(&snap.exit_short));
    }
    if !snap.race_one.is_empty() && !w.rt.one_race.replace(true) {
        alarms.push(format!("the library has one copy of {} at the node: a match of a side behind spends a copy of each script it runs only where that copy stood 20 DAA unspent, so whoever spends that one copy every 2 s holds back every such match of the registry (a jam gives nobody an edge: every match waits with every other). Copy it (`library copy --lib GENESIS-tx.json --copy NAME --count K --node URL`) so that a match takes another", snap.race_one.join(", ")));
    }
    // 2. A reorganization: an input of a transaction the folder applied stands again. What it did is undone, and the
    // folder (which the undo moved) is read again in a round soon.
    if !begun {
        let shown: HashSet<TransactionOutpoint> = snap.stand.iter().copied().chain(live.keys().copied()).collect();
        let undone = st.undo_reorganized(&w.dir, &mut stood, &shown, &HashSet::new(), &mut |a| follow::gone_from(n, a));
        if !undone.is_empty() {
            return Ok(undone_round(&mut st, &undone, &stood, &mut top));
        }
    }
    // (A file of an object that landed: its DAA written, the chain's as the node lists it now.)
    let landed_now: Vec<(&str, Option<u64>, TransactionOutpoint, [u8; 32])> = watched.iter().chain(sall.iter()).map(|en| (en.path.as_str(), en.l.f.daa, en.l.f.op, en.l.obj.hash())).chain(tall.iter().map(|en| (en.path.as_str(), en.l.f.daa, en.l.f.op, en.l.obj.hash()))).chain(oall.iter().map(|en| (en.path.as_str(), en.l.f.daa, en.l.f.op, en.l.obj.hash()))).collect();
    for (path, daa, op, h) in landed_now {
        if let Some(d) = live.get(&op) {
            if daa != Some(*d) {
                if let Ok(mut v) = read_json(path) {
                    v["daa"] = json!(d);
                    write_json(Path::new(path), &v)?;
                }
                let h = to_hex(&h);
                if let Some(k) = state.pending.iter().position(|(m, _)| *m == h) {
                    let (_, sent_at) = state.pending.remove(k);
                    state.landed.push(((*d as i64 - sent_at).max(0)) as f64 / DAA_PER_SECOND as f64);
                }
            }
        }
    }
    let gone: Vec<&&Entry> = watched.iter().filter(|en| en.l.f.daa.is_some() && !live.contains_key(&en.l.f.op)).collect();
    let tgone: Vec<&token::TEntry> = tall.iter().filter(|en| en.l.f.daa.is_some() && !live.contains_key(&en.l.f.op)).collect();
    let ogone: Vec<&opt::OEntry> = oall.iter().filter(|en| en.l.f.daa.is_some() && !live.contains_key(&en.l.f.op)).collect();
    let sgone: Vec<&&Entry> = sall.iter().filter(|en| en.l.f.daa.is_some() && !live.contains_key(&en.l.f.op)).collect();
    // Their spenders: waiting at the node, else in the chain (with their landings).
    let mut spenders: Vec<(Option<u64>, Transaction)> = vec![];
    if !gone.is_empty() || !tgone.is_empty() || !ogone.is_empty() || !sgone.is_empty() {
        let gone_addrs: Vec<String> = gone.iter().chain(sgone.iter()).map(|en| p2sh_address(&en.l.f.redeem, w.net)).chain(tgone.iter().map(|en| p2sh_address(&en.l.f.redeem, w.net))).chain(ogone.iter().map(|en| p2sh_address(&en.l.f.redeem, w.net))).collect();
        if let Ok(p) = n.raw("getMempoolEntriesByAddresses", json!({ "addresses": gone_addrs, "includeOrphanPool": false, "filterTransactionPool": false })) {
            for en in p.get("entries").and_then(Value::as_array).into_iter().flatten() {
                for s in en.get("sending").and_then(Value::as_array).into_iter().flatten() {
                    if let Some(t) = s.get("transaction").and_then(|t| kpf_protocol::tx::tx_from_rpc_json(t).ok()) {
                        spenders.push((None, t));
                    }
                }
            }
        }
    }
    let missing: Vec<TransactionOutpoint> = gone.iter().chain(sgone.iter()).map(|en| en.l.f.op).chain(tgone.iter().map(|en| en.l.f.op)).chain(ogone.iter().map(|en| en.l.f.op)).filter(|op| !spenders.iter().any(|(_, t)| t.inputs.iter().any(|i| i.previous_outpoint == *op))).collect();
    // 3. The walk, where a spender is unread.
    let mut whole = true;
    let mut left: Vec<(TransactionOutpoint, u64)> = vec![];
    let mut left_first: Vec<TransactionOutpoint> = vec![];
    let mut cut = false;
    let mut walked: Vec<(TransactionId, u64)> = vec![];
    let place = if missing.is_empty() {
        let p = follow::Place::at_begin(&snap.listed);
        // (Docs/LIVE-61.md, finding 4: a transaction the virtual block accepted is given by the mempool for a moment more:
        // its spent input is gone and its copy listed already, and it is read as waiting. The place then stays where it
        // stood, so that the next round's walk finds it: moved past that copy, no walk read it again, and a lie on a
        // watched position was never disputed.)
        if spenders.is_empty() {
            stood = p.stood.clone();
            top.clear();
        }
        p
    } else {
        let first: HashSet<TransactionOutpoint> = snap.first.union(&st.ops("left-first")).copied().collect();
        let wk = walk_with(n, &snap.listed, &first, &stood, &top, &left_before, WALK_MAX, &missing, &st.spent_by(), seen)?;
        // (A reorganization: another transaction spends what one the folder applied spent.)
        if !wk.conflicts.is_empty() {
            let undone = st.undo_reorganized(&w.dir, &mut stood, &HashSet::new(), &wk.conflicts, &mut |a| follow::gone_from(n, a));
            if !undone.is_empty() {
                return Ok(undone_round(&mut st, &undone, &stood, &mut top));
            }
        }
        let unread = missing.iter().filter(|o| !wk.txs.iter().any(|t| t.tx.inputs.iter().any(|i| i.previous_outpoint == **o))).count();
        if !wk.left.is_empty() {
            cut = true;
            if unread > 0 {
                println!("the walk of the chain is cut at its bound of {WALK_UNREAD_MAX} outpoints with {unread} watched object(s)' spender unread and {} outpoint(s) left: the round's other duties are done, and the walk goes on from there in a round soon, the copies of a statement's or a dispute's script first (review IR3-5)", wk.left.len());
            } else {
                println!("every spender of a watched object is read; {} outpoint(s) of other traffic are left to walk in a round soon (the place stays where it stood)", wk.left.len());
            }
        }
        walked = crate::bsync::landings_of(&wk.txs);
        let pairs: Vec<(Vec<TransactionOutpoint>, Vec<TransactionOutpoint>)> = wk.txs.iter().map(|t| (t.tx.inputs.iter().map(|i| i.previous_outpoint).collect(), (0..t.tx.outputs.len() as u32).map(|j| TransactionOutpoint { transaction_id: t.tx.id(), index: j }).filter(|o| snap.stand.contains(o)).collect())).collect();
        for t in &wk.txs {
            spenders.push((Some(t.daa), t.tx.clone()));
        }
        // (One the mempool still gave, read in the chain by this walk, is read as landed: finding 4 again.)
        spenders.sort_by_key(|(at, _)| at.is_none());
        let p = follow::Place::after(&stood, &pairs, &snap.listed, &wk.ahead, &wk.older.iter().filter(|(o, _)| snap.stand.contains(o)).copied().collect::<Vec<_>>());
        if wk.left.is_empty() {
            stood = p.stood.clone();
            if p.ahead.is_empty() {
                top.clear();
            }
        } else {
            let ahead: HashSet<TransactionOutpoint> = p.ahead.iter().map(|(o, _)| *o).collect();
            top.extend(snap.stand.iter().copied().filter(|o| !ahead.contains(o)));
            left = wk.left;
            left_first = wk.left_first;
            whole = false;
        }
        p
    };
    let home = SpentHome { dir: w.dir.clone(), net: w.net };
    let by = folder_spends(w, Some(&live));
    let unread_before = unread_of(&st);
    let mut rd = Spent { w: &home, spenders: &spenders, walked: &walked, place: &place, cut, st: &mut st, alarms: &mut *alarms, whole: true, made: vec![], unfound: vec![], by, seen, unread_before, unread_now: HashMap::new() };
    let others: Vec<&Loaded> = all.iter().map(|en| &en.l).collect();
    for en in gone {
        rd.bilateral(en, &others)?;
    }
    // (The series' orders gone: each followed to its spender, a cancel, a refund or a match, and moved to `spent/`.)
    for en in sgone {
        rd.order(en);
    }
    // (The token objects gone, each followed to its spender as the others: `token::made_of`.)
    for en in tgone {
        rd.token(en)?;
    }
    // (The option objects gone, each followed to its spender as the others: `opt::made_of`.)
    for en in ogone {
        rd.option(en)?;
    }
    // (Live run W3: what a spender read this round made may itself be spent by another read this round: a statement and
    // its dispute accepted between two rounds, or read again together after a reorganization took the statement out. Each
    // object made is followed to its spender in the same round, to the end of the chain of spends: past this round the
    // place stands beyond that spender, and no walk reads it again.)
    for _ in 0..=spenders.len() {
        let next: HashSet<TransactionOutpoint> = std::mem::take(&mut rd.made).into_iter().filter(|o| spenders.iter().any(|(_, t)| t.inputs.iter().any(|i| i.previous_outpoint == *o))).collect();
        if next.is_empty() {
            break;
        }
        let (all, _) = folder(w);
        let others: Vec<&Loaded> = all.iter().map(|en| &en.l).collect();
        for en in all.iter().filter(|en| next.contains(&en.l.f.op) && is_watched(w, &en.l.obj)) {
            rd.bilateral(en, &others)?;
        }
        for en in token::folder(w).0.iter().filter(|en| next.contains(&en.l.f.op)) {
            rd.token(en)?;
        }
        for en in opt::folder(w).0.iter().filter(|en| next.contains(&en.l.f.op)) {
            rd.option(en)?;
        }
    }
    // (Decisions 41 and 42, live run 45. An object whose spender the walk did not find, neither waiting nor walked (not
    // cut, nothing ahead): where a file of the folder says its transaction spent it, to `spent/`; at the loop's first
    // reading (one that began at the present knows nothing before it, and one of a folder read before nothing older than
    // its place), to `gone/`, said once; else said, every round, as before. Then, at the first reading, an object of no
    // landing that the node does not show goes to `gone/` too.)
    let unfound = std::mem::take(&mut rd.unfound);
    let unread_now = std::mem::take(&mut rd.unread_now);
    let mut whole_spent = rd.whole;
    set_unread(&mut st, &unread_now);
    spent_by_folder(w, Some(&live));
    let first_look = !w.rt.looked.replace(true);
    for (path, op, said) in unfound {
        if !Path::new(&path).is_file() {
            continue;
        }
        if first_look && moved_to(w, &path, "gone") {
            let when = if begun { "spent before the reading began" } else { "the loop's reading goes back to where it stood before, so it was spent since, by a transaction the loop could not find: look at it now" };
            alarms.push(gone_said(&path, &op, &format!("stood no more at the loop's first reading of the chain and its spender was found neither waiting at the node nor in the walk of the library's copies ({when})")));
        } else {
            whole_spent = false;
            alarms.push(said);
        }
    }
    if first_look {
        unlanded_aside(w, n, &live, alarms);
    }
    whole &= whole_spent && place.ahead.is_empty();
    st.set_ops("stood", &stood);
    st.set_ops("top", &top);
    st.set_ats("left", &left);
    st.set_ops("left-first", &left_first.iter().copied().collect::<HashSet<_>>());
    st.read_at(seen);
    st.save()?;
    Ok(if whole { Chain::Whole } else { Chain::Unfinished })
}

/// A round that undid what a reorganization took out (`read_chain`): its lines said, the place given back saved, and
/// the folder read again in a round soon (the undo moved its files after they were listed).
fn undone_round(st: &mut Store, undone: &[follow::Act], stood: &HashSet<TransactionOutpoint>, top: &mut HashSet<TransactionOutpoint>) -> Chain {
    for a in undone {
        top.retain(|o| o.transaction_id.to_string() != a.tx);
    }
    for l in follow::undone_lines(undone) {
        println!("{l}");
    }
    st.set_ops("stood", stood);
    st.set_ops("top", top);
    if let Err(x) = st.save() {
        println!("the loop's place is not saved: {x}");
    }
    Chain::Unfinished
}

/// The folder a reading of spenders writes into, and its network: the loop's (`read_chain`), or the one `registry
/// read-tx` reads a transaction into (decision 124).
struct SpentHome {
    dir: PathBuf,
    net: Network,
}

/// What a round's reading applies of the objects gone (`read_chain`): each followed to its spender (waiting at the node,
/// or read from the chain with its landing and the block that accepted it), what that made written with the chain's
/// landing, the object moved to `spent/`, and what was done kept under that block. `made`: the outputs of what was
/// written, which a spender read this round may spend in turn.
struct Spent<'a> {
    w: &'a SpentHome,
    spenders: &'a [(Option<u64>, Transaction)],
    walked: &'a [(TransactionId, u64)],
    place: &'a follow::Place,
    cut: bool,
    st: &'a mut Store,
    alarms: &'a mut Vec<String>,
    whole: bool,
    made: Vec<TransactionOutpoint>,
    /// The objects whose spender was found neither waiting nor in the walk, the walk not cut and nothing ahead:
    /// each path, its output and what is said of it where it stays (decisions 41 and 42: `read_chain` moves it, or says
    /// it).
    unfound: Vec<(String, TransactionOutpoint, String)>,
    /// What the folder's files say their landed transactions spent (`folder_spends`): an object so spent whose spender
    /// the walk has not read yet is moved to `spent/` by `spent_by_folder`, said, and no alarm (decision 255 of
    /// docs/DESIGN-STAKE-CAP.md).
    by: HashMap<TransactionOutpoint, String>,
    /// Decision 262: the node's DAA this round, the objects whose spender the walk had not read at the readings before
    /// (`UNREAD`: since when, and how many readings), and those it has not read at this one.
    seen: u64,
    unread_before: HashMap<TransactionOutpoint, (u64, u32)>,
    unread_now: HashMap<TransactionOutpoint, (u64, u32)>,
}

/// The loop's place's field of the objects whose spender is not read yet (decision 262 of docs/DESIGN-STAKE-CAP.md).
const UNREAD: &str = "unread";

/// The objects of the loop's place unread at its last reading: each the DAA it was first unread at and the readings
/// since (`UNREAD`).
fn unread_of(st: &Store) -> HashMap<TransactionOutpoint, (u64, u32)> {
    st.rest.get(UNREAD).and_then(Value::as_array).map(|a| a.iter().filter_map(|x| Some((crate::files::outpoint_from(x).ok()?, (x.get("since")?.as_u64()?, x.get("rounds")?.as_u64()? as u32)))).collect()).unwrap_or_default()
}

fn set_unread(st: &mut Store, m: &HashMap<TransactionOutpoint, (u64, u32)>) {
    if m.is_empty() {
        st.rest.remove(UNREAD);
        return;
    }
    let mut v: Vec<(&TransactionOutpoint, &(u64, u32))> = m.iter().collect();
    v.sort_by_key(|(o, _)| (o.transaction_id.to_string(), o.index));
    st.rest.insert(UNREAD.into(), Value::from(v.into_iter().map(|(o, (s, r))| json!({ "txid": o.transaction_id.to_string(), "index": o.index, "since": s, "rounds": r })).collect::<Vec<_>>()));
}

/// Decision 262 of docs/DESIGN-STAKE-CAP.md (live run 60, finding 8): an object whose spender is not read yet (a copy
/// the node lists ahead of the chain blocks it gives, or a walk cut at its bound), first so at `since` and read so
/// `rounds` times with this one, at the node's `seen`, is alarmed only past `follow::OWED_ROUNDS` readings and
/// `follow::AHEAD_DAA`: before, the round that reads the chain block of its landing reads it (the other side's close or
/// answer that landed in the round), and a plain line says it.
pub(crate) fn unread_alarmed(since: u64, rounds: u32, seen: u64) -> bool {
    rounds >= follow::OWED_ROUNDS && seen >= since.saturating_add(follow::AHEAD_DAA)
}

impl<'a> Spent<'a> {
    /// The spender of `op` this round read: `None` where none is (said, or kept in `unfound`), or one waiting at the node
    /// (said).
    fn of(&mut self, path: &str, op: TransactionOutpoint, unread: impl FnOnce(&follow::Place, bool) -> String) -> Option<(u64, &'a Transaction)> {
        let spenders = self.spenders;
        let Some((at, t)) = spenders.iter().find(|(_, t)| t.inputs.iter().any(|i| i.previous_outpoint == op)) else {
            // (Decision 255 of docs/DESIGN-STAKE-CAP.md, live run 59, finding 3 (a): the loop's own freeze or void landed,
            // the node listed what it wrote and no chain block gave it at its landing yet, and the object it spent was
            // alarmed "its spender is not read yet" while the folder held that spender's files. A file of the folder,
            // landed or listed, says what spent it: said, and it goes to `spent/` this round.)
            if let Some(f) = self.by.get(&op).filter(|f| f.as_str() != path) {
                println!("{path} (its output {}:{}) is spent by the transaction of the folder's file {f}, which landed (the loop's own send, or a file given): read from that file, the walk of the chain reads the transaction in a round soon", op.transaction_id, op.index);
                if self.cut || self.place.ahead_said().is_some() {
                    self.whole = false;
                }
                return None;
            }
            let said = unread(self.place, self.cut);
            if !self.cut && self.place.ahead_said().is_none() {
                self.unfound.push((path.to_string(), op, said));
            } else {
                self.whole = false;
                // (Decision 262 of docs/DESIGN-STAKE-CAP.md, live run 60, finding 8: 17 alarms on 14 objects, each the
                // other side's close or answer that landed in the round, read the next round, 5 DAA later. A plain
                // line, until the bound of `unread_alarmed`.)
                let (since, rounds) = self.unread_before.get(&op).map(|(s, r)| (*s, r + 1)).unwrap_or((self.seen, 1));
                self.unread_now.insert(op, (since, rounds));
                if unread_alarmed(since, rounds, self.seen) {
                    self.alarms.push(format!("{said} (unread since DAA {since}, {rounds} readings: decision 262 of docs/DESIGN-STAKE-CAP.md)"));
                } else {
                    println!("{said} (unread since DAA {since}, {rounds} reading(s): the reading of its chain block reads it; an alarm past {} readings and {} DAA, decision 262)", follow::OWED_ROUNDS, follow::AHEAD_DAA);
                }
            }
            return None;
        };
        let Some(daa) = at else {
            println!("seen waiting at the node: a transaction that spends {path} ({}): read again in a round soon", spender_of(t, &op).map(|c| c.0).unwrap_or("?"));
            self.whole = false;
            return None;
        };
        Some((*daa, t))
    }

    /// The object of `path` moved to `spent/`, and what `t` did to the folder since `before` kept.
    fn done(&mut self, path: &str, before: &follow::Shot, t: &Transaction, daa: u64) {
        let p = Path::new(path);
        if let Some(name) = p.file_name() {
            let _ = std::fs::rename(p, self.w.dir.join("spent").join(name));
        }
        self.st.record(follow::act_since(&self.w.dir, before, t, daa));
    }

    /// Review IR25-2: the object of `path`, whose spender `t` (landed at `daa`) the model could not read (a panic, or a
    /// statement whose spender made an output not rebuilt), moved aside to `spent/` and read no more, said in an alarm: no
    /// blind dispute (3.1), a human reads that transaction.
    fn aside(&mut self, path: &str, op: TransactionOutpoint, t: &Transaction, daa: u64, why: String) {
        let p = Path::new(path);
        if let Some(name) = p.file_name() {
            let _ = std::fs::rename(p, self.w.dir.join("spent").join(name));
        }
        self.alarms.push(format!("{path} (its output {}:{}) was spent by the transaction {} at DAA {daa}: {why}. Moved to {} and read no more: no blind dispute (3.1); a human reads that transaction and disputes by hand", op.transaction_id, op.index, t.id(), self.w.dir.join("spent").display()));
    }

    /// Review A24D-1: the object of `path` (its file `v`, `f`) spent by a transaction of the committee's silence (stated on
    /// a position of any family; answered, applied or voided): what that made written, and the object moved to `spent/`.
    /// Whether the spender was one.
    #[allow(clippy::too_many_arguments)]
    fn silence(&mut self, path: &str, f: &crate::files::ObjFile, v: &Value, lib: &[u8; 32], t: &Transaction, daa: u64) -> R<bool> {
        let read = match unpanicked(|| crate::nprice_cmds::silence_made(t, &f.op, v, f.amount, f.daa, lib, &f.covenant_id)) {
            Ok(None) => return Ok(false),
            Ok(Some(r)) => r,
            Err(x) => Err(format!("reading what it made panicked: {x}")),
        };
        match read {
            Err(x) => self.aside(path, f.op, t, daa, x),
            Ok(made) => {
                let w = self.w;
                let before = follow::Shot::of(&w.dir);
                self.made.extend(made.iter().map(|(i, _)| TransactionOutpoint { transaction_id: t.id(), index: *i as u32 }));
                let n = made.len();
                let paths = write_bilateral(t, &made.into_iter().map(|(_, m)| m).collect::<Vec<_>>(), lib, w.net, &w.dir)?;
                token::landed_at(&paths, daa)?;
                self.done(path, &before, t, daa);
                println!("read: {path} spent by {} ({}, landed at DAA {daa}): {n} object(s) made", &t.id().to_string()[..8], spender_of(t, &f.op).map(|c| c.0).unwrap_or("?"));
            }
        }
        Ok(true)
    }

    /// A bilateral object gone.
    fn bilateral(&mut self, en: &Entry, others: &[&Loaded]) -> R<()> {
        let w = self.w;
        let op = en.l.f.op;
        let unread = |place: &follow::Place, cut: bool| {
            if let Some(s) = place.ahead_said() {
                format!("{} is spent (its output {}:{}) and its spender is not read yet: {s}", en.path, op.transaction_id, op.index)
            } else if cut {
                format!("{} is spent (its output {}:{}) and its spender is not read yet: the walk of the chain goes on in a round soon (review IR3-5)", en.path, op.transaction_id, op.index)
            } else {
                format!("{} is spent (its output {}:{} at {}) and its spender was not found, neither waiting at the node nor in the walk of the library's copies from the loop's place: the object is unread until its file is given. A human finds what spent that output (an explorer of the chain, or the counterparty's files) and disputes it by hand by its last time (`statement dispute --statement FILE`)", en.path, op.transaction_id, op.index, p2sh_address(&en.l.f.redeem, w.net))
            }
        };
        let Some((daa, t)) = self.of(&en.path, op, unread) else { return Ok(()) };
        let id = t.id();
        if self.silence(&en.path, &en.l.f, &en.l.v, &en.l.lib, t, daa)? {
            return Ok(());
        }
        // (Tokens deposited: the position goes on as a token position, written as `token_cmds` writes one.)
        if let Some(made) = token::deposited_of(t, &en.l) {
            let before = follow::Shot::of(&w.dir);
            let paths = crate::token_cmds::write_made(t, &[crate::token_cmds::Made::Obj(made.0, made.1)], &en.l.lib, w.net, &w.dir)?;
            token::landed_at(&paths, daa)?;
            self.done(&en.path, &before, t, daa);
            self.made.push(TransactionOutpoint { transaction_id: id, index: made.0 as u32 });
            println!("read: {} spent by {} (KpfBiDepositToken, landed at DAA {daa}): a token position made", en.path, &id.to_string()[..8]);
            return Ok(());
        }
        // (Review IR25-2: a peer's object is read under `unpanicked`. A panic in reading it is an alarm and the object is
        // moved aside to `spent/`, read no more: never a round, nor every start, stopped on it. So is a statement on the
        // 183 form whose spender made an output not rebuilt, as one whose position after passes 64 bits: what it made hangs
        // on the statement and the transaction alone, so it is never read later either.)
        let read = match unpanicked(|| made_of(t, &en.l, others, self.walked)) {
            Ok(r) => r,
            Err(x) => {
                self.aside(&en.path, op, t, daa, format!("reading what it made panicked: {x}"));
                return Ok(());
            }
        };
        match read {
            Err(x) if matches!(en.l.obj, BilateralObj::Statement { .. }) => self.aside(&en.path, op, t, daa, x),
            Ok(made) => {
                let before = follow::Shot::of(&w.dir);
                let m: Vec<Made2> = made.iter().map(|(i, o)| Made2::Obj(*i, o.clone(), None)).collect();
                write_bilateral(t, &m, &en.l.lib, w.net, &w.dir)?;
                // (The files just written: the landing is the chain's.)
                let tag: String = id.to_string().chars().take(8).collect();
                for (i, o) in &made {
                    let p = w.dir.join(format!("{tag}-out{i}-{}.json", o.kind().replace(' ', "-")));
                    if let Ok(mut v) = read_json(&p.display().to_string()) {
                        v["daa"] = json!(daa);
                        write_json(&p, &v)?;
                    }
                }
                self.done(&en.path, &before, t, daa);
                self.made.extend(made.iter().map(|(i, _)| TransactionOutpoint { transaction_id: id, index: *i as u32 }));
                println!("read: {} spent by {} ({}, landed at DAA {daa}): {} object(s) made", en.path, &id.to_string()[..8], spender_of(t, &op).map(|c| c.0).unwrap_or("?"), made.len());
            }
            Err(x) => self.alarms.push(format!("{} (its output {}:{}) was spent by the transaction {id} at DAA {daa}: {x}. Unread: no blind dispute (3.1); a human reads that transaction and disputes by hand", en.path, op.transaction_id, op.index)),
        }
        Ok(())
    }

    /// A series' order gone (docs/DESIGN-OPTIONS.md decision 44): followed to its spender as any object, and moved to
    /// `spent/`, what was done kept under the block that accepted it (a cancel or a refund makes nothing the folder
    /// follows; a match's position is the file its command writes). One whose spender is not found (a match: the copies
    /// of its script are not walked; or a spend before the reading) goes to `spent/` too, said: an order that landed and
    /// stands no more has ended, and no duty of the loop goes with it.
    fn order(&mut self, en: &Entry) {
        let op = en.l.f.op;
        let spenders = self.spenders;
        match spenders.iter().find(|(_, t)| t.inputs.iter().any(|i| i.previous_outpoint == op)) {
            Some((Some(daa), t)) => {
                let before = follow::Shot::of(&self.w.dir);
                self.done(&en.path, &before, t, *daa);
                println!("read: the series' order {} spent by {} ({}, landed at DAA {daa}): moved to spent/", en.path, &t.id().to_string()[..8], spender_of(t, &op).map(|c| c.0).unwrap_or("?"));
            }
            Some((None, _)) => {
                self.whole = false;
                println!("seen waiting at the node: a transaction that spends the series' order {}: read in a round soon", en.path);
            }
            None if self.cut || self.place.ahead_said().is_some() => {
                self.whole = false;
                println!("the series' order {} stands no more and its spender is not read yet: read in a round soon", en.path);
            }
            None => {
                if moved_into(&self.w.dir, &en.path, "spent") {
                    println!("the series' order {} landed and stands no more, its spender not read (a match of the series' book, whose script's copies the loop does not walk, or a spend before its reading began): moved to spent/", en.path);
                }
            }
        }
    }

    /// A token object gone (`token::made_of`).
    fn token(&mut self, en: &token::TEntry) -> R<()> {
        let w = self.w;
        let op = en.l.f.op;
        let unread = |place: &follow::Place, cut: bool| format!("{} is spent (its output {}:{}) and its spender is not read yet: {}", en.path, op.transaction_id, op.index, place.ahead_said().unwrap_or_else(|| if cut { "the walk of the chain goes on in a round soon (review IR3-5)".to_string() } else { "it was found neither waiting at the node nor in the walk of the library's copies from the loop's place: the object is unread until its file is given".to_string() }));
        let Some((daa, t)) = self.of(&en.path, op, unread) else { return Ok(()) };
        let id = t.id();
        if self.silence(&en.path, &en.l.f, &en.l.v, &en.l.lib, t, daa)? {
            return Ok(());
        }
        // (As a bilateral object's, review IR25-2: read under `unpanicked`, a panic moved aside and said.)
        let read = match unpanicked(|| token::made_of(t, en)) {
            Ok(r) => r,
            Err(x) => {
                self.aside(&en.path, op, t, daa, format!("reading what it made panicked: {x}"));
                return Ok(());
            }
        };
        match read {
            Ok(made) => {
                let before = follow::Shot::of(&w.dir);
                let mut m: Vec<crate::token_cmds::Made> = made.iter().map(|(i, o)| crate::token_cmds::Made::Obj(*i, o.clone())).collect();
                // (The note of the side behind an apply of the 249 form writes beside the vault note, a file of that form,
                // which the reserve's owner's loop applies: docs/DESIGN-TOKEN-LIVE.md, "As built, T2".)
                let beside = token::made_beside(t, en);
                m.extend(beside.iter().map(|(i, o)| crate::token_cmds::Made::Bil(*i, o.clone())));
                // (The tokens a vault keeps after the note of a part, which its next payment spends.)
                m.extend(token::kept_tokens(t, &en.l).into_iter().map(|(i, s)| crate::token_cmds::Made::Tokens(i, s)));
                let paths = crate::token_cmds::write_made(t, &m, &en.l.lib, w.net, &w.dir)?;
                token::landed_at(&paths, daa)?;
                self.done(&en.path, &before, t, daa);
                self.made.extend(made.iter().map(|(i, _)| TransactionOutpoint { transaction_id: id, index: *i as u32 }).chain(beside.iter().map(|(i, _)| TransactionOutpoint { transaction_id: id, index: *i as u32 })));
                println!("read: {} spent by {} ({}, landed at DAA {daa}): {} object(s) made", en.path, &id.to_string()[..8], spender_of(t, &op).map(|c| c.0).unwrap_or("?"), made.len());
            }
            Err(x) => self.alarms.push(format!("{} (its output {}:{}) was spent by the transaction {id} at DAA {daa}: {x}. Unread: no blind dispute (3.1); a human reads that transaction and disputes by hand", en.path, op.transaction_id, op.index)),
        }
        Ok(())
    }

    /// An option object gone (`opt::made_of`), its files written as `option_cmds` writes them.
    fn option(&mut self, en: &opt::OEntry) -> R<()> {
        let w = self.w;
        let op = en.l.f.op;
        let unread = |place: &follow::Place, cut: bool| format!("{} is spent (its output {}:{}) and its spender is not read yet: {}", en.path, op.transaction_id, op.index, place.ahead_said().unwrap_or_else(|| if cut { "the walk of the chain goes on in a round soon (review IR3-5)".to_string() } else { "it was found neither waiting at the node nor in the walk of the library's copies from the loop's place: the object is unread until its file is given".to_string() }));
        let Some((daa, t)) = self.of(&en.path, op, unread) else { return Ok(()) };
        let id = t.id();
        if self.silence(&en.path, &en.l.f, &en.l.v, &en.l.lib, t, daa)? {
            return Ok(());
        }
        // (As a bilateral object's, review IR25-2: read under `unpanicked`, a panic moved aside and said.)
        let read = match unpanicked(|| opt::made_of(t, en)) {
            Ok(r) => r,
            Err(x) => {
                self.aside(&en.path, op, t, daa, format!("reading what it made panicked: {x}"));
                return Ok(());
            }
        };
        match read {
            Ok(made) => {
                let before = follow::Shot::of(&w.dir);
                let mut m: Vec<crate::option_cmds::OMade> = made.iter().map(|(i, o)| crate::option_cmds::OMade::Obj(*i, o.clone())).collect();
                // (Decision 121: the note an end wrote to a reserve, beside the option objects, as the loop writes it.)
                let beside = opt::beside_of(t, &en.l);
                m.extend(beside.iter().map(|(_, b)| b.clone()));
                let paths = crate::option_cmds::write_made(t, &m, &en.l.lib, w.net, &w.dir)?;
                token::landed_at(&paths, daa)?;
                self.done(&en.path, &before, t, daa);
                self.made.extend(made.iter().map(|(i, _)| *i).chain(beside.iter().map(|(i, _)| *i)).map(|i| TransactionOutpoint { transaction_id: id, index: i as u32 }));
                println!("read: {} spent by {} ({}, landed at DAA {daa}): {} object(s) made", en.path, &id.to_string()[..8], spender_of(t, &op).map(|c| c.0).unwrap_or("?"), made.len() + beside.len());
            }
            // (Decision 123: a statement, or a disputed one, whose spender was read is dead whatever that made: moved aside
            // to `spent/` and said, as a bilateral statement is (review IR25-2), and no duty tries it again. Live run 54: a
            // mark applied, its apply's files the loop's own, stayed and was applied again every round, "the writer's
            // reserve's file is not in the folder".)
            Err(x) if matches!(en.l.obj, kpf_protocol::option_stmt::OptionObj::Statement { .. } | kpf_protocol::option_stmt::OptionObj::Pointed { .. }) => self.aside(&en.path, op, t, daa, x),
            Err(x) => self.alarms.push(format!("{} (its output {}:{}) was spent by the transaction {id} at DAA {daa}: {x}. Unread: no blind dispute (3.1); a human reads that transaction and disputes by hand", en.path, op.transaction_id, op.index)),
        }
        Ok(())
    }
}

/// `registry read-tx` (decisions 124 and 133): one transaction read into the folder `--dir` as the loop's reading of the
/// chain reads a spender (`Spent`): the folder's objects it spent (of the folder, and of its `gone/`, where an object
/// whose spender was not found went) followed to it, what it made rebuilt from what it shows and written with its
/// landing, and they moved to `spent/`. The transaction is `--tx FILE` (a transaction's file of this tool, or the node's
/// JSON of it) at `--daa`, or `--txid ID` asked of the node by the chain block that accepted it
/// (`getTransactionsByAcceptingBlock`): its DAA score, `--daa` (an output of it the node lists says it, as an explorer
/// does), or its hash, `--block HASH`. With no transaction named, the records of the folder's sends (`DIR/sending`,
/// decision 120) are resolved at the node.
pub fn read_tx_cmd(a: &Args) -> R<()> {
    a.only(&["dir", "tx", "txid", "block", "daa", "node", "network"])?;
    let net = crate::cmds::network(a)?;
    let dir = PathBuf::from(a.need("dir")?);
    let mut node = crate::cmds::connect(a)?;
    let store = || Store::open(&dir.join(CURSOR)).or_else(|| Store::open(&crate::xcmds::place_file(&dir)));
    if !a.has("tx") && !a.has("txid") {
        let n = node.as_mut().ok_or("the records of DIR/sending are resolved at the node: give --node URL (or name a transaction: --tx FILE --daa DAA, --txid ID --daa DAA)")?;
        let landings = store().map(|s| s.landings());
        let mut alarms = vec![];
        let k = crate::sending::resolve_all(&dir, n, landings.as_ref(), &mut alarms);
        println!("{k} record(s) of sends resolved in {}; {} left", dir.display(), crate::sending::records(&dir).len());
        for x in alarms {
            println!("ALARM: {x}");
        }
        return Ok(());
    }
    let daa_said = a.get("daa").map(|d| d.parse::<u64>().map_err(|_| format!("--daa `{d}` is not a DAA score"))).transpose()?;
    let (tx, daa) = if let Some(f) = a.get("tx") {
        let v = read_json(f)?;
        let tx = kpf_protocol::tx::tx_from_rpc_json(v.get("transaction").unwrap_or(&v)).map_err(|x| format!("{f}: not a transaction: {x}"))?;
        let daa = daa_said.ok_or("--tx FILE: give its landing, --daa DAA (the DAA score of the chain block that accepted it)")?;
        (tx, daa)
    } else {
        let id = a.need("txid")?;
        let id = TransactionId::from_bytes(kpf_protocol::error::hex32(id).map_err(|x| format!("--txid: {x}"))?);
        let n = node.as_mut().ok_or("--txid: the transaction is asked of the node, --node URL")?;
        let t = match (a.get("block"), daa_said) {
            (Some(b), _) => n.accepted_in(b, &id)?.ok_or_else(|| format!("the chain block {b} did not accept the transaction {id} (or the node no longer keeps it): name the block that accepted it"))?,
            (None, Some(d)) => n.accepted_at(d, &id)?.ok_or_else(|| format!("no chain block of DAA {d} accepted the transaction {id} (or the node no longer keeps it): --daa is the DAA score of the chain block that accepted it, which an output of it the node lists says (its blockDaaScore)"))?,
            (None, None) => return Err("--txid: give the chain block that accepted it, --daa DAA (its DAA score) or --block HASH".into()),
        };
        (t.tx, t.daa)
    };
    read_tx_into(&dir, net, &tx, daa)
}

/// The transaction `t`, landed at `daa`, read into the folder `dir` (`read_tx_cmd`).
fn read_tx_into(dir: &Path, net: Network, t: &Transaction, daa: u64) -> R<()> {
    let id = t.id();
    let spends = |op: &TransactionOutpoint| t.inputs.iter().any(|i| i.previous_outpoint == *op);
    let gone = dir.join("gone");
    let (mut all, _) = folder_at(dir, net);
    all.extend(folder_at(&gone, net).0);
    let mut tall = token::folder_at(dir, net).0;
    tall.extend(token::folder_at(&gone, net).0);
    let mut oall = opt::folder_at(dir, net).0;
    oall.extend(opt::folder_at(&gone, net).0);
    let hit = all.iter().filter(|en| spends(&en.l.f.op)).count() + tall.iter().filter(|en| spends(&en.l.f.op)).count() + oall.iter().filter(|en| spends(&en.l.f.op)).count();
    println!("the transaction {id} ({}), landed at DAA {daa}: it spends {hit} object(s) of {} and its gone/", copies_named(t).join(", "), dir.display());
    std::fs::create_dir_all(dir.join("spent")).map_err(|x| format!("{}: {x}", dir.display()))?;
    // (What was done is kept in the folder's store, the loop's or the registry's where it has one, to be undone by a
    // reorganization as any reading's; else in a store of this command alone, not saved.)
    let kept = Store::open(&dir.join(CURSOR)).map(|s| (s, true)).or_else(|| Store::open(&crate::xcmds::place_file(dir)).map(|s| (s, true)));
    let (mut st, save) = kept.unwrap_or_else(|| (Store::begin(&dir.join("read-tx-unsaved.json"), daa), false));
    let spenders = vec![(Some(daa), t.clone())];
    let walked = vec![(id, daa)];
    let place = follow::Place::default();
    let home = SpentHome { dir: dir.to_path_buf(), net };
    let mut alarms = vec![];
    let mut rd = Spent { w: &home, spenders: &spenders, walked: &walked, place: &place, cut: false, st: &mut st, alarms: &mut alarms, whole: true, made: vec![], unfound: vec![], by: HashMap::new(), seen: daa, unread_before: HashMap::new(), unread_now: HashMap::new() };
    let others: Vec<&Loaded> = all.iter().map(|en| &en.l).collect();
    for en in all.iter().filter(|en| spends(&en.l.f.op)) {
        if is_series_order(en) {
            rd.order(en);
        } else {
            rd.bilateral(en, &others)?;
        }
    }
    for en in tall.iter().filter(|en| spends(&en.l.f.op)) {
        rd.token(en)?;
    }
    for en in oall.iter().filter(|en| spends(&en.l.f.op)) {
        rd.option(en)?;
    }
    if save {
        st.save()?;
    }
    // (A record of this send in the folder is resolved by this reading.)
    for p in crate::sending::records(dir) {
        if p.file_stem().and_then(|s| s.to_str()) == Some(id.to_string().as_str()) {
            let _ = std::fs::remove_file(&p);
            println!("the record of this send in {} is resolved by this reading", p.display());
        }
    }
    for x in &alarms {
        println!("ALARM: {x}");
    }
    if hit == 0 {
        return Err(format!("nothing of {} nor of its gone/ is spent by the transaction {id}: read it into the folder that holds what it spent", dir.display()));
    }
    Ok(())
}

/// The names of the library's scripts whose copies a transaction spends, said.
fn copies_named(t: &Transaction) -> Vec<&'static str> {
    let mut v = crate::bilateral_cmds::copies_spent(t);
    v.dedup();
    v
}

/// The most outpoints one round's walk of the chain reads once every watched object's spender was read (review T35-3):
/// where more are left, the store keeps them and the next round reads on, the newest first. While a spender is unread
/// no bound stops the walk (review T36-1): it costs reads of the node, which the load's line counts.
pub(crate) const WALK_MAX: usize = 200;

/// Where the library's copies stand, and how many copies of `KpfStmtDisputeOpen` the list shows.
pub(crate) struct Snap {
    stand: HashSet<TransactionOutpoint>,
    /// The same, each with its landing (`follow::Place`).
    listed: Vec<(TransactionOutpoint, u64)>,
    disputes: Option<usize>,
    /// The scripts a match of a side behind runs (`RACE_COPIES`) of which the node lists one copy (review IR10-1).
    race_one: Vec<&'static str>,
    /// The scripts of `EXIT_COPIES` of which the node lists fewer than four copies, each with its count (review IR14-6).
    exit_short: Vec<(&'static str, usize)>,
    /// The copies of `WALKED_FIRST`'s scripts among them (review IR3-5).
    first: HashSet<TransactionOutpoint>,
}

/// The copies' outputs: one listing of the outputs under the library's id (`Node::under`, its pages; decision 129: no
/// output another sends to a script's address is listed, and one request whatever the number of scripts), those of the
/// scripts the walk follows kept (with `of_249` the 249 form's token scripts too, with `of_183_token` the withdrawal's
/// of a token position of both margins, with `of_option` an option position's).
fn snapshot<T: crate::node::Transport>(n: &mut crate::node::Node<T>, lib: &[u8; 32], of_249: bool, of_183_token: bool, of_option: bool) -> R<Snap> {
    let names: Vec<&'static str> = WALKED.iter().chain(WALKED_249_TOKEN.iter().filter(|_| of_249)).chain(WALKED_TOKEN_WITHDRAW.iter().filter(|_| of_183_token)).chain(WALKED_OPTION.iter().filter(|_| of_option)).flat_map(|n| kpf_protocol::split::parts_of(n)).collect();
    let spks: Vec<kaspa_consensus_core::tx::ScriptPublicKey> = names.iter().filter_map(|s| tb::bilateral_script_spk(s).ok()).collect();
    let lib_id = kaspa_consensus_core::Hash::from_bytes(*lib);
    let list: Vec<crate::files::ListedUtxo> = n.under(&[*lib], &[], None)?.into_iter().filter(|u| u.covenant_id == Some(lib_id) && u.spk.as_ref().is_some_and(|s| spks.contains(s))).collect();
    let listed: Vec<(TransactionOutpoint, u64)> = list.iter().map(|u| (u.op, u.daa)).collect();
    let stand = listed.iter().map(|(o, _)| *o).collect();
    let count = |name: &str| {
        let spk = tb::bilateral_script_spk(name).ok();
        list.iter().filter(|u| u.spk.is_some() && u.spk == spk).count()
    };
    // (Counted where the node lists copies at all: a node that lists none says nothing of a library's copies.)
    let shows = !list.is_empty();
    let disputes = shows.then(|| count("KpfStmtDisputeOpen"));
    let firsts: Vec<_> = WALKED_FIRST.iter().flat_map(|n| kpf_protocol::split::parts_of(n)).filter_map(|s| tb::bilateral_script_spk(s).ok()).collect();
    let first = list.iter().filter(|u| u.spk.as_ref().is_some_and(|s| firsts.contains(s))).map(|u| u.op).collect();
    let race_one = if shows { tb::RACE_COPIES.iter().copied().filter(|n| count(n) == 1).collect() } else { vec![] };
    // (Of the scripts the walk follows: the two applies of a mark behind a reserve are not walked, and are counted by
    // `library status`; review IR22-6.)
    let exit_short = if shows {
        tb::EXIT_COPIES
            .iter()
            .copied()
            .filter(|n| WALKED.contains(&kpf_protocol::split::whole_of(n)))
            .filter_map(|n| {
                let k = count(n);
                (k < EXIT_COPIES_WANTED).then_some((n, k))
            })
            .collect()
    } else {
        vec![]
    };
    Ok(Snap { stand, listed, disputes, race_one, exit_short, first })
}

/// What one walk read: the transactions found, in the chain's order; the outpoints left (the store keeps them, with
/// their landings), those of `WALKED_FIRST`'s copies apart; what it could not read (`follow::Walk`); and the conflicts
/// it met (a reorganization).
pub(crate) struct Walked {
    pub(crate) txs: Vec<ChainTx>,
    pub(crate) left: Vec<(TransactionOutpoint, u64)>,
    pub(crate) left_first: Vec<TransactionOutpoint>,
    pub(crate) ahead: Vec<(TransactionOutpoint, u64)>,
    pub(crate) older: Vec<(TransactionOutpoint, u64)>,
    pub(crate) conflicts: HashSet<TransactionOutpoint>,
}

/// The transactions of the bilateral library's copies since the place `stood`, walked back from where they stand
/// (`listed`, each with its landing), each asked by its landing (`Node::accepted_at`; decision 128). Each copy that
/// stands at a new outpoint names the transaction that wrote it, and the copy that one spent the one before, by the
/// landing its input shows (as `registry sync` walks a registry). The work is taken the window's deadline first (review
/// IR3-5: the copies of a statement's or a dispute's script, `first` and `WALKED_FIRST`, before every other), then the
/// newest landing first (review T36-1: never by the ids, which a sender chooses), so the spender of a watched object
/// that was just spent is read before any older backlog, and before traffic on other copies. While a `missing`
/// outpoint's spender is unread, `WALK_UNREAD_MAX` outpoints at the most (review IR3-5: the rest is owed to a round soon,
/// the round's other duties done meanwhile); once every one is read, the walk goes on only through copies of
/// `WALKED_FIRST` (what is left is read in a round soon); with nothing missing, `cap` outpoints at the most. The walk
/// stops at an outpoint that stood (`stood`, and where a walk that did not end began: `top`), and at one a transaction
/// the folder applied spent (`spent`: another spending it is a conflict). A listed outpoint whose transaction no chain
/// block of its landing gives yet, landed within `follow::AHEAD_DAA` of `present`, is ahead.
#[allow(clippy::too_many_arguments)]
fn walk_with<T: crate::node::Transport>(n: &mut crate::node::Node<T>, listed: &[(TransactionOutpoint, u64)], first: &HashSet<TransactionOutpoint>, stood: &HashSet<TransactionOutpoint>, top: &HashSet<TransactionOutpoint>, left_before: &[(TransactionOutpoint, u64)], cap: usize, missing: &[TransactionOutpoint], spent: &HashMap<TransactionOutpoint, String>, present: u64) -> R<Walked> {
    let stop: HashSet<TransactionOutpoint> = stood.union(top).copied().collect();
    let firsts: Vec<&[u8]> = WALKED_FIRST.iter().flat_map(|n| kpf_protocol::split::parts_of(n)).filter_map(|s| tb::code_of(s).ok()).collect();
    // (Each outpoint with its landing, whether it is the window's first, and whether the node lists it.)
    let mut arena: Vec<(TransactionOutpoint, u64, bool, bool)> = vec![];
    let mut heap: std::collections::BinaryHeap<(bool, u64, usize)> = Default::default();
    let push = |op: TransactionOutpoint, daa: u64, f: bool, head: bool, arena: &mut Vec<(TransactionOutpoint, u64, bool, bool)>, heap: &mut std::collections::BinaryHeap<(bool, u64, usize)>| {
        arena.push((op, daa, f, head));
        heap.push((f, daa, arena.len() - 1));
    };
    for (op, daa) in listed.iter().filter(|(o, _)| !stop.contains(o)).chain(left_before.iter()) {
        push(*op, *daa, first.contains(op), true, &mut arena, &mut heap);
    }
    let mut unread: HashSet<TransactionOutpoint> = missing.iter().copied().collect();
    let mut done: HashSet<TransactionOutpoint> = HashSet::new();
    let mut got: HashMap<TransactionId, ChainTx> = HashMap::new();
    let (mut ahead, mut older, mut conflicts) = (vec![], vec![], HashSet::new());
    while let Some((f, d, i)) = heap.pop() {
        let (op, daa, _, head) = arena[i];
        if done.contains(&op) {
            continue;
        }
        let owed = if unread.is_empty() { (missing.is_empty() && done.len() >= cap) || (!missing.is_empty() && (!f || done.len() >= cap)) } else { done.len() >= WALK_UNREAD_MAX };
        if owed {
            heap.push((f, d, i));
            break;
        }
        done.insert(op);
        if got.contains_key(&op.transaction_id) {
            continue;
        }
        let Some(t) = n.accepted_at(daa, &op.transaction_id)? else {
            if head && daa.saturating_add(follow::AHEAD_DAA) > present {
                ahead.push((op, daa));
            } else {
                older.push((op, daa));
            }
            continue;
        };
        for (j, x) in t.tx.inputs.iter().enumerate() {
            unread.remove(&x.previous_outpoint);
            let p = pushes(&x.signature_script);
            let last = p.as_ref().and_then(|p| p.last());
            let is_copy = last.is_some_and(|last| WALKED.iter().chain(WALKED_249_TOKEN.iter()).chain(WALKED_TOKEN_WITHDRAW.iter()).chain(WALKED_OPTION.iter()).flat_map(|n| kpf_protocol::split::parts_of(n)).any(|s| tb::code_of(s).ok() == Some(&last[..])));
            let is_first = last.is_some_and(|last| firsts.contains(&&last[..]));
            let prev = x.previous_outpoint;
            if !is_copy || stop.contains(&prev) || done.contains(&prev) {
                continue;
            }
            if let Some(by) = spent.get(&prev) {
                if *by != t.id.to_string() {
                    conflicts.insert(prev);
                }
                continue;
            }
            match t.landed.get(j).copied().flatten() {
                Some(at) => push(prev, at, is_first, false, &mut arena, &mut heap),
                None => older.push((prev, 0)),
            }
        }
        got.insert(op.transaction_id, t);
    }
    let mut left: Vec<(TransactionOutpoint, u64, bool)> = heap.into_iter().map(|(_, _, i)| (arena[i].0, arena[i].1, arena[i].2)).filter(|(o, _, _)| !done.contains(o)).collect();
    left.sort_by_key(|(o, _, _)| (o.transaction_id.to_string(), o.index));
    left.dedup_by_key(|(o, _, _)| *o);
    let left_first = left.iter().filter(|(_, _, f)| *f).map(|(o, _, _)| *o).collect();
    Ok(Walked { txs: follow::chain_order(got.into_values().collect()), left: left.into_iter().map(|(o, d, _)| (o, d)).collect(), left_first, ahead, older, conflicts })
}

/// The copies listed and walked as a round reads them, with the outpoints `missing` given (a test's: no watched object
/// is listed): the store `DIR/watch-place.json` read, the copies listed, and the walk; the store written with the place
/// it left. The transactions found, the outpoints left, and whether nothing was left ahead of the reading.
#[cfg(test)]
pub(crate) fn walk_from<T: crate::node::Transport>(dir: &Path, n: &mut crate::node::Node<T>, lib: &[u8; 32], cap: usize, missing: &[TransactionOutpoint]) -> R<(Vec<ChainTx>, usize, bool)> {
    let path = dir.join(CURSOR);
    let Some(mut st) = Store::open(&path) else {
        let snap = snapshot(n, lib, false, false, false)?;
        let mut st = Store::begin(&path, 7_000);
        st.set_ops("stood", &snap.stand);
        st.save()?;
        return Ok((vec![], 0, true));
    };
    let stood = st.ops("stood");
    let mut top = st.ops("top");
    let left_before = st.ats("left");
    let left_first = st.ops("left-first");
    let snap = snapshot(n, lib, false, false, false)?;
    let first: HashSet<TransactionOutpoint> = snap.first.union(&left_first).copied().collect();
    let wk = walk_with(n, &snap.listed, &first, &stood, &top, &left_before, cap, missing, &st.spent_by(), 7_100)?;
    if wk.left.is_empty() {
        let pairs: Vec<(Vec<TransactionOutpoint>, Vec<TransactionOutpoint>)> = wk.txs.iter().map(|t| (t.tx.inputs.iter().map(|i| i.previous_outpoint).collect(), (0..t.tx.outputs.len() as u32).map(|j| TransactionOutpoint { transaction_id: t.tx.id(), index: j }).filter(|o| snap.stand.contains(o)).collect())).collect();
        let p = follow::Place::after(&stood, &pairs, &snap.listed, &wk.ahead, &wk.older);
        st.set_ops("stood", &p.stood);
        if p.ahead.is_empty() {
            top.clear();
        }
    } else {
        top.extend(snap.stand.iter().copied());
        st.set_ops("stood", &stood);
    }
    st.set_ops("top", &top);
    st.set_ats("left", &wk.left);
    st.set_ops("left-first", &wk.left_first.iter().copied().collect::<HashSet<_>>());
    st.save()?;
    Ok((wk.txs, wk.left.len(), wk.ahead.is_empty()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use kaspa_consensus_core::subnets::SUBNETWORK_ID_NATIVE;
    use kaspa_consensus_core::tx::{CovenantBinding, ScriptPublicKey, TransactionId, TransactionInput, TransactionOutput};
    use kaspa_consensus_core::Hash;
    use kpf_protocol::bilateral::{bilateral_match, BilateralOrder, BilateralTerms};
    #[allow(unused_imports)]
    use crate::bilateral_cmds::Book;
    use kpf_protocol::cmarket::CMarket;
    use kpf_protocol::cross::XTerms;
    use kpf_protocol::oracle_build::OPlan;
    use kpf_protocol::state::{LONG, SHORT};
    use kpf_protocol::tx::{bv, iv, MIN_FEE_RATE};
    use secp256k1::{Keypair, Secp256k1, SecretKey};

    const KAS: i64 = 100_000_000;
    const P10: i64 = 1_000_000_000;
    const T0: i64 = 6_500;

    fn kp(seed: u8) -> Keypair {
        Keypair::from_secret_key(&Secp256k1::new(), &SecretKey::from_slice(&[seed; 32]).expect("a secret key"))
    }
    fn xk(k: &Keypair) -> [u8; 32] {
        k.x_only_public_key().0.serialize()
    }
    fn op(n: u32) -> TransactionOutpoint {
        let mut b = [0u8; 32];
        b[..4].copy_from_slice(&n.to_le_bytes());
        b[31] = 0x3b;
        TransactionOutpoint { transaction_id: TransactionId::from_bytes(b), index: 0 }
    }
    fn coin(key: [u8; 32], n: u32) -> KeyUtxo {
        KeyUtxo { outpoint: op(50_000 + n), amount: 1_000 * KAS as u64, daa: 6_000, key }
    }
    fn tmp(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("kpf-bwatch-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).expect("a folder");
        d
    }

    /// Decision 248 of docs/DESIGN-STAKE-CAP.md (live run 57, finding 5). An answer owed 1,800 DAA after its dispute,
    /// waiting for the members' posts, is looked at again nineteen times, the last 20 DAA apart, and never at or past its
    /// deadline (before: every 20 DAA, 89 times); while a price waits for their posts, the members' addresses are
    /// among what a loop that listens watches, so that a post wakes a round.
    #[test]
    fn decision_248_an_owed_answer_is_paced_and_a_post_wakes_the_loop() {
        let (mut now, deadline, mut times) = (10i64, 1_800i64, vec![]);
        while let Some(at) = answer_retry(now, deadline) {
            assert!(at as i64 > now && (at as i64) < deadline, "{at} after {now}, before {deadline}");
            times.push(at as i64);
            now = at as i64;
        }
        assert_eq!(times.len(), 19, "nineteen rounds: {times:?}");
        assert_eq!(times[1] - times[0], (deadline - ANSWER_ROOM - times[0]) / 4, "a quarter of what is left: {times:?}");
        assert!(times.windows(2).rev().take(3).all(|p| p[1] - p[0] == RETRY_DAA), "the last ones every 20 DAA: {times:?}");
        let dir = tmp("posts-watched");
        let w = Watch::bare(&Args::parse(&["executor".to_string()]).expect("args"), Network::Testnet10, &dir, true);
        let member = p2pk_address(&xk(&kp(7)), Network::Testnet10);
        assert!(!plan_of(&w, None).watch.contains(&member), "no member's address watched while no post is owed");
        w.rt.post_addrs.borrow_mut().insert(member.clone());
        assert!(plan_of(&w, None).watch.contains(&member), "THE CORRECTION: a member's post owed wakes the loop");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Decision 264 of docs/DESIGN-STAKE-CAP.md (live run 60, finding 10: "answered right ... Nothing is stopped" alarmed
    /// each round, 96 alarms): alarmed once a statement that stands again, kept so in the loop's state (a state read
    /// again alarms it no more), then a short plain line every `ANSWERED_EVERY` rounds; a second statement alarmed once
    /// of its own. Before: an alarm every round.
    #[test]
    fn decision_264_an_answer_right_is_alarmed_once() {
        let dir = tmp("answered-once");
        let w = Watch::bare(&Args::parse(&["executor".to_string()]).expect("args"), Network::Testnet10, &dir, true);
        let m = |again: &str| Answered { again: again.into(), form: String::new(), position: "p".into(), point: 2, t0: 31_000, market: Some(to_hex(&[7u8; 32])), until: 31_100 + hold::LIE_DAA, alarmed: false, quiet: 0 };
        let mut state = State { answered: vec![m("a")], ..State::default() };
        let stands: HashSet<String> = ["a".to_string(), "b".to_string()].into();
        let mut alarms = vec![];
        for r in 0..2 * ANSWERED_EVERY + 1 {
            answered_kept(&w, &mut state, "", 31_200 + r as i64, &stands, &mut alarms);
        }
        assert_eq!(alarms.len(), 1, "THE CORRECTION: alarmed once in {} rounds: {alarms:?}", 2 * ANSWERED_EVERY + 1);
        state.write(&dir).expect("written");
        let mut again = State::read(&dir);
        assert!(again.answered[0].alarmed, "kept in the state");
        mark_answered(&mut again, m("b"));
        let mut alarms = vec![];
        answered_kept(&w, &mut again, "", 31_300, &stands, &mut alarms);
        answered_kept(&w, &mut again, "", 31_301, &stands, &mut alarms);
        assert!(alarms.len() == 1 && alarms[0].contains("the statement b "), "the second statement's own alarm, once: {alarms:?}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Decision 262 (live run 60, finding 8): an object whose spender is not read yet is a plain line until the third
    /// reading and `AHEAD_DAA` after the first; then an alarm.
    #[test]
    fn decision_262_an_unread_spender_is_alarmed_past_its_bound() {
        assert!(!unread_alarmed(31_000, 1, 31_000), "the first reading");
        assert!(!unread_alarmed(31_000, 2, 31_500), "the second, however late");
        assert!(!unread_alarmed(31_000, 5, 31_099), "five readings within AHEAD_DAA");
        assert!(unread_alarmed(31_000, 3, 31_100), "three readings and AHEAD_DAA");
    }

    /// Decision 246 of docs/DESIGN-STAKE-CAP.md (live run 57, finding 1): an answer right is said while its statement
    /// stands (a frozen one's too) and for a day at the most, and no more once the loop settled a charge of its market and
    /// time; another form's is left to its own loop.
    #[test]
    fn decision_246_an_answer_right_ends_at_its_verdict_or_a_day() {
        let dir = tmp("answered");
        let w = Watch::bare(&Args::parse(&["executor".to_string()]).expect("args"), Network::Testnet10, &dir, true);
        let m = |again: &str, form: &str| Answered { again: again.into(), form: form.into(), position: "p".into(), point: 2, t0: 31_000, market: Some(to_hex(&[7u8; 32])), until: 31_100 + hold::LIE_DAA, alarmed: false, quiet: 0 };
        let mut state = State { answered: vec![m("a", ""), m("b", ""), m("c", "option")], ..State::default() };
        let stands: HashSet<String> = ["a".to_string()].into();
        let mut alarms = vec![];
        answered_kept(&w, &mut state, "", 31_200, &stands, &mut alarms);
        assert_eq!(state.answered.iter().map(|x| x.again.as_str()).collect::<Vec<_>>(), ["a", "c"], "b's statement left the folder; c is the option loop's");
        assert!(alarms.len() == 1 && alarms[0].contains("was answered right") && alarms[0].contains("Nothing is stopped"), "{alarms:?}");
        let mut later = State { answered: state.answered.clone(), ..State::default() };
        answered_kept(&w, &mut later, "", 31_100 + hold::LIE_DAA, &stands, &mut vec![]);
        assert!(!later.answered.iter().any(|x| x.again == "a"), "a day after: ended");
        w.rt.decided.borrow_mut().push(([7u8; 32], 31_000));
        answered_kept(&w, &mut state, "", 31_200, &stands, &mut vec![]);
        assert!(!state.answered.iter().any(|x| x.again == "a"), "THE CORRECTION: ended at the verdict of its lie");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Two built transactions of the shape `[object, copy, funding...] -> [object, copy, change]` made one: the objects
    /// at inputs 0 and 1, their copies at 2 and 3 (each naming its object), the first's funding after
    /// (`auditT35_void.rs`'s `merged`, with no tails).
    fn bundled(b1: &OBuilt, b2: &OBuilt) -> OBuilt {
        let mut m = b1.clone();
        let pick = |b: &OBuilt, i: usize| (b.tx.inputs[i].clone(), b.entries[i].clone(), b.plans[i].clone(), b.input_labels[i].clone());
        let mut ins = vec![pick(b1, 0), pick(b2, 0), pick(b1, 1), pick(b2, 1)];
        for i in 2..b1.tx.inputs.len() {
            ins.push(pick(b1, i));
        }
        for (k, (l, who)) in [(0usize, (2i64, 0u8)), (1, (3, 1)), (2, (0, 0)), (3, (0, 1))] {
            if let OPlan::Contract { args, entry, .. } = &mut ins[k].2 {
                if *entry == "go" {
                    args[0] = iv(l);
                } else {
                    let mut b = vec![0u8; 24];
                    for p in 0..3 {
                        b[8 * p] = who;
                    }
                    args[0] = bv(&b);
                }
            }
        }
        let bind = |o: &TransactionOutput, a: u16| TransactionOutput { covenant: o.covenant.map(|c| CovenantBinding { authorizing_input: a, covenant_id: c.covenant_id }), ..o.clone() };
        let change = b1.tx.outputs[b1.change.expect("a change")].clone();
        let outs = [(bind(&b1.tx.outputs[0], 0), b1.output_labels[0].clone()), (bind(&b2.tx.outputs[0], 1), b2.output_labels[0].clone()), (bind(&b1.tx.outputs[1], 2), b1.output_labels[1].clone()), (bind(&b2.tx.outputs[1], 3), b2.output_labels[1].clone()), (change, "change".to_string())];
        m.tx.inputs = ins.iter().map(|x| x.0.clone()).collect();
        m.entries = ins.iter().map(|x| x.1.clone()).collect();
        m.plans = ins.iter().map(|x| x.2.clone()).collect();
        m.input_labels = ins.iter().map(|x| x.3.clone()).collect();
        m.tx.outputs = outs.iter().map(|x| x.0.clone()).collect();
        m.output_labels = outs.iter().map(|x| x.1.clone()).collect();
        m.change = Some(4);
        m.created = vec![];
        m
    }

    /// Review T35-2, turned round (it was `t35_2_defect_a_bundled_lie_is_not_read` in `auditT35_void.rs`). A long 10 at 10
    /// against B, 20 KAS a side (P, watched for B); A's position Q against C under another registry's id. One transaction
    /// (taken by the engine): Q's object, P's object, Q's `KpfBiState` copy, P's copy, A's coin: A withdraws 0.5 KAS of Q
    /// (right) and closes P at 13 KAS a unit (a lie: the market is at 10). The reader takes P's own copy (its `who` names
    /// P's input) and rebuilds P's statement, the lie, at its output; Q's statement is read from Q's own copy. The loop's
    /// judging of what was read: WRONG, its price beyond the tolerance from the feed's 10 KAS (point 2); the dispute of
    /// that point, built on the statement read, is taken by the engine. Before: the reader took the first copy of the
    /// transaction, Q's, rebuilt nothing on P, alarmed "not rebuilt", and disputed nothing.
    #[test]
    fn t35_2_a_bundled_lie_is_read_and_disputed() {
        let (a, b, c, f) = (kp(1), kp(2), kp(3), kp(9));
        let mut keys = KeySet::new();
        for k in [&a, &b, &c, &f] {
            keys.add_keypair(*k);
        }
        let market = CMarket::testnet(Hash::from_bytes([0x53; 32]).as_bytes(), [0xc0; 32]);
        let funds = [coin(xk(&f), 1)];
        // (A library of the nineteen of a reserve on either side too: 1,276 KAS at 11 KAS a copy.)
        let funds: Vec<kpf_protocol::tx::KeyUtxo> = funds.iter().map(|u| kpf_protocol::tx::KeyUtxo { amount: 2_000 * 100_000_000, ..u.clone() }).collect();
        let (g, lib) = tb::bilateral_lib_genesis(1, 13 * KAS as u64, None, Payer { funds: &funds, change_to: xk(&f), rate: MIN_FEE_RATE }).expect("a library");
        let gs = g.sign(&keys).expect("signed");
        let scripts = tb::bilateral_lib_scripts(&gs.tx, 6_000);
        let script = |n: &str| kpf_protocol::split::any(&scripts, n).expect("a script");
        let terms = XTerms { term: 6_048_000, mmr_bps: 500, g_bps: 50, liq_fee_bps: 50, keeper_fee_min: 10_000_000, carrier: 20_000_000, idle_daa: 864_000, grace_daa: 100, late_daa: 100, quiet_daa: 20 };
        let tpl = BilateralTerms { t: terms, market: market.id(), committee: market.committee_id, scale: 100_000_000, price_max: market.p.price_max, dispute_period: 600, bond_bps: 1_000 };
        let pos = |long: &Keypair, short: &Keypair, units: i64, m: i64| {
            let l = BilateralOrder { tpl: tpl.hash(), owner: xk(long), direction: LONG, left: units * 100_000_000, price: P10, margin: m, tip: 0, counter_margin: 0, margin_cap: 0, min_fill: 0, expiry: 0, fee: 0, first: 0, seed: [0; 8] };
            let s = BilateralOrder { owner: xk(short), direction: SHORT, ..l };
            bilateral_match(&tpl, &l, m, &s, m, units * 100_000_000, P10).expect("a match").position
        };
        let (x, q) = (pos(&a, &b, 10, 20 * KAS), pos(&a, &c, 1, 2 * KAS));
        let (p_id, q_id) = (Hash::from_bytes([0x81; 32]), Hash::from_bytes([0x82; 32]));
        let p_on = OLive { value: x.pot() as u64, s: x.clone(), id: Some(p_id), op: op(600), daa: 6_000 };
        let q_on = OLive { value: q.pot() as u64, s: q.clone(), id: Some(q_id), op: op(601), daa: 6_000 };
        let (lie, ltk, _) = x.leave(SIDE_A, &[P10 * 13 / 10], T0, p_on.value as i64).expect("a close");
        let (qs, qtk) = q.take(SIDE_A, KAS / 2, &[P10], T0 + 1_000, q_on.value as i64).expect("a withdrawal");
        let bp = tb::bilateral_state(&lib, &p_on, &script("KpfBiState"), &lie, &ltk.said(), Payer { funds: &[coin(xk(&a), 2)], change_to: xk(&a), rate: MIN_FEE_RATE }).expect("P's");
        let copy2 = LibScript { op: op(88_888), ..script("KpfBiState") };
        let bq = tb::bilateral_state(&lib, &q_on, &copy2, &qs, &qtk.said(), Payer { funds: &[coin(xk(&a), 3)], change_to: xk(&a), rate: MIN_FEE_RATE }).expect("Q's");
        let sg = bundled(&bq, &bp).sign(&keys).expect("signed");
        assert!(kpf_protocol::verify::verify(&sg.tx, &sg.entries).is_ok(), "the engine takes the bundle");
        assert_eq!(sg.tx.inputs[1].previous_outpoint, p_on.op, "P is spent at input 1, after Q's object");
        // The reader, each object by its own copy.
        let loaded = |on: &OLive<Bilateral>, id: Hash| Loaded { f: crate::files::ObjFile { op: on.op, amount: on.value, daa: Some(6_000), covenant_id: id, redeem: kpf_protocol::thin_artifacts::kit().object(&lib, &on.s.hash()) }, lib, obj: BilateralObj::Position(on.s.clone()), v: json!({}) };
        let made_p = made_of(&sg.tx, &loaded(&p_on, p_id), &[], &[]).expect("P's spender is read");
        let made_q = made_of(&sg.tx, &loaded(&q_on, q_id), &[], &[]).expect("Q's spender is read");
        let (st, said, on) = match &made_p[..] {
            [(1, BilateralObj::Statement { on, st, said })] => (*st, said.clone(), on.clone()),
            o => panic!("P's statement at output 1, not {o:?}"),
        };
        assert_eq!((st, said.clone()), (lie, ltk.said()), "the lie on P, read from P's own copy");
        assert!(matches!(&made_q[..], [(0, BilateralObj::Statement { st, .. })] if *st == qs), "Q's statement, read from Q's own copy");
        assert_eq!(spender_of(&sg.tx, &p_on.op).map(|s| s.0), Some("KpfBiState"));
        // Judged as the loop judges it, with one log of the market at 10 KAS.
        let dir = tmp("t35-2");
        let log = dir.join("feed.log");
        std::fs::write(&log, format!("{}\n", json!({"tick": T0, "t": 1_700_000_000_000u64, "p": 10}))).expect("a log");
        let w = Watch { a: Args::parse(&["executor".to_string()]).expect("args"), net: Network::Testnet10, dir: dir.clone(), me: vec![xk(&b)], delegate: true, jobs: vec!["keep", "watch"], bond_max: std::cell::Cell::new(100 * KAS), bond_said: true, margin_bps: MARGIN_BPS_LEAST, feeds: vec![(Some(market.id()), log.display().to_string())], funder: xk(&f), keys: KeySet::new(), executor: None, resumed: None, one_market: std::cell::Cell::new(true), served: RefCell::new(None), pool: RefCell::new(None), sync: RefCell::new(None), sync_addrs: RefCell::new(BTreeSet::new()), ans: Default::default(), rt: Runtime::default() };
        let tk = PosWithdraw::read(&said).expect("its words");
        let (pt, why) = judged(&w, &on, &st, &tk).expect("judged").expect("WRONG");
        assert_eq!(pt, 2, "{why}");
        // The dispute of that point, on the statement read, at the engine.
        let o = &sg.tx.outputs[1];
        let stmt = OLive { s: st, value: o.value, id: o.covenant.map(|c| c.covenant_id), op: TransactionOutpoint { transaction_id: sg.tx.id(), index: 1 }, daa: (T0 + 10) as u64 };
        let (db, _) = tb::bilateral_point(&lib, &stmt, &script("KpfStmtDisputePoint"), xk(&f), pt, Payer { funds: &[coin(xk(&f), 4)], change_to: xk(&f), rate: MIN_FEE_RATE }).expect("a dispute");
        let ds = db.sign(&keys).expect("signed");
        assert!(kpf_protocol::verify::verify(&ds.tx, &ds.entries).is_ok(), "the dispute of the lie read is taken");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Review IR24-1: the loop judging the review's step, a statement a library written before took (the scripts now
    /// refuse it). P: A long 10 of M0 at 10 and short 5 of M1 at 20, A 6 KAS and B 30 KAS, watched for A; B's step of
    /// A's leg 1 at 9.5 and 20 with a scale and a cut of 10^18. Before, `judged` panicked on it ("attempt to multiply with
    /// overflow"), every round, and nothing was disputed. Now it is judged WRONG at its row 1 (point 1), its end answered
    /// by neither verdict; and a panic in judging is caught (`unpanicked`), so that no peer's statement stops a round.
    #[test]
    fn ir24_1_a_step_past_64_bits_is_judged_at_its_row() {
        let (a, b, f) = (kp(1), kp(2), kp(9));
        let m0 = CMarket::testnet(Hash::from_bytes([0x53; 32]).as_bytes(), [0xc0; 32]);
        let m1 = CMarket::testnet(Hash::from_bytes([0x53; 32]).as_bytes(), [0xc1; 32]);
        let terms = XTerms { term: 6_048_000, mmr_bps: 500, g_bps: 50, liq_fee_bps: 50, keeper_fee_min: 10_000_000, carrier: 20_000_000, idle_daa: 864_000, grace_daa: 100, late_daa: 100, quiet_daa: 20 };
        let tpl = BilateralTerms { t: terms, market: m0.id(), committee: m0.committee_id, scale: 100_000_000, price_max: m0.p.price_max, dispute_period: 600, bond_bps: 1_000 };
        let l = BilateralOrder { tpl: tpl.hash(), owner: xk(&a), direction: LONG, left: 10 * 100_000_000, price: P10, margin: 6 * KAS, tip: 0, counter_margin: 0, margin_cap: 0, min_fill: 0, expiry: 0, fee: 0, first: 0, seed: [0; 8] };
        let sh = BilateralOrder { owner: xk(&b), direction: SHORT, margin: 30 * KAS, ..l };
        let mut x = bilateral_match(&tpl, &l, l.value(), &sh, sh.value(), 10 * 100_000_000, P10).expect("a match").position;
        let l0 = x.legs[0];
        x.legs = vec![l0, kpf_protocol::cross::XLeg { size: 5 * 100_000_000, dir: SHORT, entry: 2 * P10, market: m1.id(), ..l0 }];
        x.count = 2 + kpf_protocol::bilateral::MARK;
        (x.a_margin, x.b_margin) = (6 * KAS, 30 * KAS);
        x.check().expect("P");
        let held = x.pot();
        let prices = [950_000_000, 2 * P10];
        let tk = PosWithdraw::of_cut(kpf_protocol::cross::SIDE_A, kpf_protocol::bilateral::STEP_FEE_MIN, x.trace_at(&prices, T0), 1, 1_000_000_000_000_000_000, 1_000_000_000_000_000_000);
        let outs = kpf_protocol::thin::Outs::of(&[kpf_protocol::thin::Out { key: false, to: [7; 32], value: held }]).expect("an entry");
        let on = x.bound_by(KIND_POSITION_LIQUIDATE, kpf_protocol::cross::SIDE_A, T0, &xk(&b));
        let st = Statement { position: on.hash(), dispute_period: x.dispute_period, max_delay: x.t.late_daa, kind: KIND_POSITION_LIQUIDATE, t0: T0, arg: tk.arg(), outs, bond: x.bond_of(2), stater_key: xk(&b), held };
        let dir = tmp("ir24-1");
        let w = Watch { me: vec![xk(&a)], jobs: vec!["keep", "watch"], funder: xk(&f), ..Watch::bare(&Args::parse(&["executor".to_string()]).expect("args"), Network::Testnet10, &dir, true) };
        let (pt, why) = judged(&w, &on, &st, &tk).expect("judged, no panic").expect("WRONG");
        assert_eq!(pt, 1, "named at its row 1: {why}");
        assert!(why.contains("neither verdict"), "{why}");
        let caught: Result<(), String> = unpanicked(|| panic!("a number past 64 bits"));
        assert!(caught.map_err(|x| judging_failed(&x)).is_err_and(|x| x.contains("a number past 64 bits") && x.contains("judged again")), "a panic in judging is said, and the round goes on");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The library of the 183 form, its copies, and P: A long 10 of M0 at 10 and short 5 of M1 at 20 against B, A 30 KAS and
    /// B 30 KAS (review IR25's).
    fn ir25_world() -> (Keypair, Keypair, Keypair, KeySet, [u8; 32], Vec<LibScript>, Bilateral) {
        let (a, b, f) = (kp(1), kp(2), kp(9));
        let mut keys = KeySet::new();
        for k in [&a, &b, &f] {
            keys.add_keypair(*k);
        }
        let funds = vec![KeyUtxo { outpoint: op(70_001), amount: 2_000 * KAS as u64, daa: 6_000, key: xk(&f) }];
        let (g, lib) = tb::bilateral_lib_genesis(1, 13 * KAS as u64, None, Payer { funds: &funds, change_to: xk(&f), rate: MIN_FEE_RATE }).expect("a library");
        let gs = g.sign(&keys).expect("signed");
        let scripts = tb::bilateral_lib_scripts(&gs.tx, 6_000);
        let m0 = CMarket::testnet(Hash::from_bytes([0x53; 32]).as_bytes(), [0xc0; 32]);
        let m1 = CMarket::testnet(Hash::from_bytes([0x53; 32]).as_bytes(), [0xc1; 32]);
        let terms = XTerms { term: 6_048_000, mmr_bps: 500, g_bps: 50, liq_fee_bps: 50, keeper_fee_min: 10_000_000, carrier: 20_000_000, idle_daa: 864_000, grace_daa: 100, late_daa: 100, quiet_daa: 20 };
        let tpl = BilateralTerms { t: terms, market: m0.id(), committee: m0.committee_id, scale: 100_000_000, price_max: m0.p.price_max, dispute_period: 600, bond_bps: 1_000 };
        let l = BilateralOrder { tpl: tpl.hash(), owner: xk(&a), direction: LONG, left: 10 * 100_000_000, price: P10, margin: 30 * KAS, tip: 0, counter_margin: 0, margin_cap: 0, min_fill: 0, expiry: 0, fee: 0, first: 0, seed: [0; 8] };
        let sh = BilateralOrder { owner: xk(&b), direction: SHORT, ..l };
        let mut x = bilateral_match(&tpl, &l, l.value(), &sh, sh.value(), 10 * 100_000_000, P10).expect("a match").position;
        let l0 = x.legs[0];
        x.legs = vec![l0, kpf_protocol::cross::XLeg { size: 5 * 100_000_000, dir: SHORT, entry: 2 * P10, market: m1.id(), ..l0 }];
        x.count = 2 + kpf_protocol::bilateral::MARK;
        (x.a_margin, x.b_margin) = (30 * KAS, 30 * KAS);
        x.check().expect("P");
        (a, b, f, keys, lib, scripts, x)
    }

    /// The statement `st` on `on` (saying `tk`) as the walk loaded it: its object at a placeholder output under P's id.
    fn ir25_loaded(lib: [u8; 32], on: &Bilateral, st: &Statement, tk: &PosWithdraw, at: TransactionOutpoint) -> Loaded {
        Loaded { f: crate::files::ObjFile { op: at, amount: (st.held + st.bond) as u64, daa: Some(6_510), covenant_id: Hash::from_bytes([0x81; 32]), redeem: kpf_protocol::thin_artifacts::kit().object(&lib, &st.hash()) }, lib, obj: BilateralObj::Statement { on: on.clone(), st: *st, said: tk.said() }, v: json!({}) }
    }

    /// Review IR25-1: the loop on the review's liquidation of A by B whose row 2 is made of a leg of B's own (price 2^62),
    /// watched for A. Before, the end failed on that row's price, `judged` named row 2, the loop disputed it first and
    /// could not answer it (no chain of the position opens it), and B answered it RIGHT: the loop's bond lost. Now
    /// `judged` names point 0, the end WRONG (it reads no number of a trace not the position's); the answer is built
    /// before the dispute is sent (`answer_first`): point 0 is disputed, and its answer, as the loop builds it on the
    /// dispute, is taken by the engine. Row 2, the point the loop named before, is never disputed: its answer is not
    /// built; of an end no verdict answers, point 0 is disputed instead, which lapses.
    #[test]
    fn ir25_1_a_trace_not_the_positions_is_disputed_where_it_is_answered() {
        let (a, b, f, keys, lib, scripts, x) = ir25_world();
        let held = x.pot();
        let honest = x.trace_at(&[P10, 2 * P10], T0);
        let made_up = kpf_protocol::cross::XLeg { market: [0x77; 32], committee: [0x7b; 32], scale: 1_000_000_000, price_max: i64::MAX, size: 1_000_000_000, dir: SHORT, entry: 1 << 62 };
        let tk = PosWithdraw { side: kpf_protocol::cross::SIDE_A, amount: 0, rows: vec![honest[0], kpf_protocol::thin::row_after(&honest[0], &made_up, made_up.entry, false)], skip: 0, leave: None };
        let outs = Outs::of(&[kpf_protocol::thin::Out { key: true, to: xk(&b), value: held }]).expect("the pot to B");
        let on = x.bound_by(KIND_POSITION_LIQUIDATE, kpf_protocol::cross::SIDE_A, T0, &xk(&b));
        let st = Statement { position: on.hash(), dispute_period: x.dispute_period, max_delay: x.t.late_daa, kind: KIND_POSITION_LIQUIDATE, t0: T0, arg: tk.arg(), outs, bond: x.bond_of(2), stater_key: xk(&b), held };
        let dir = tmp("ir25-1");
        let w = Watch { me: vec![xk(&a)], jobs: vec!["keep", "watch"], funder: xk(&f), ..Watch::bare(&Args::parse(&["executor".to_string()]).expect("args"), Network::Testnet10, &dir, true) };
        let (pt, why) = judged(&w, &on, &st, &tk).expect("judged, no panic").expect("WRONG");
        assert_eq!(pt, 0, "named at point 0, its end WRONG: {why}");
        assert!(!why.contains("neither verdict"), "{why}");
        for n in ["KpfStmtDisputeOpen", "KpfBiAnswerClose", "KpfStmtAnswerRow"] {
            let c = kpf_protocol::split::any(&scripts, n).expect("a copy");
            w.rt.copies.borrow_mut().insert((lib, n), (w.rt.round.get(), c));
        }
        let l = ir25_loaded(lib, &on, &st, &tk, op(600));
        let c = coin(xk(&f), 1);
        let mut node: N = None;
        assert_eq!(answer_first(&w, &mut node, &l, &on, &st, &tk, 6_510, 0, 6_520, false, &c), Ok(0), "point 0, its answer built WRONG first");
        let e = answer_first(&w, &mut node, &l, &on, &st, &tk, 6_510, 3, 6_520, false, &c).expect_err("row 2 is not disputed");
        assert!(e.contains("not disputed") && e.contains("a chain none of the position's"), "{e}");
        assert_eq!(answer_first(&w, &mut node, &l, &on, &st, &tk, 6_510, 3, 6_520, true, &c), Ok(0), "of an end no verdict answers, point 0 instead");
        // The dispute of point 0 and its answer as the loop chains it, each taken by the engine.
        let s = kpf_protocol::split::any(&scripts, "KpfStmtDisputePoint").expect("a copy");
        let (db, q) = tb::bilateral_point_asking(&lib, &OLive { daa: 6_510, ..live(&l, st) }, &[], &s, w.funder, 0, &hint_183(&on, &st, 0), payer(&w, &c)).expect("the dispute");
        let ds = db.sign(&keys).expect("signed");
        assert!(kpf_protocol::verify::verify(&ds.tx, &ds.entries).is_ok(), "the dispute of point 0 taken");
        let o = &ds.tx.outputs[0];
        let obj = OLive { s: q, value: o.value, id: o.covenant.map(|c| c.covenant_id), op: TransactionOutpoint { transaction_id: ds.tx.id(), index: 0 }, daa: 6_520 };
        let (ab, right, name) = answer_built(&w, &mut node, &l, &obj, &on, &tk, 0, &coin(xk(&f), 2)).expect("its answer built");
        assert_eq!((right, name), (false, "KpfBiAnswerClose"));
        let asg = ab.sign(&keys).expect("signed");
        assert!(kpf_protocol::verify::verify(&asg.tx, &asg.entries).is_ok(), "point 0 answered WRONG, taken");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Review IR25-2: B's close of B whose last row's gain is 2^63 - 2, its one entry the pot to B, taken by `KpfBiState`,
    /// and B's own dispute of it, as the walk reads them. Before, reading the dispute (`made_of`, `candidates`: the position
    /// after the close, `after_of_kind`) panicked: every loop and Indexer following P stopped at every start. Now it is
    /// read without a panic: the point disputed is made, and no position after is (past 64 bits); and a panic in reading is
    /// caught (`unpanicked`).
    #[test]
    fn ir25_2_a_statement_past_64_bits_is_read_without_a_panic() {
        let (_, b, _, keys, lib, scripts, x) = ir25_world();
        let held = x.pot();
        let script = |n: &str| kpf_protocol::split::any(&scripts, n).expect("a copy");
        let p_on = OLive { value: held as u64, s: x.clone(), id: Some(Hash::from_bytes([0x81; 32])), op: op(600), daa: 6_000 };
        let (cl, ctk, _) = x.leave(kpf_protocol::cross::SIDE_B, &[P10, 2 * P10], T0, held).expect("B's close");
        let mut rows = ctk.rows.clone();
        rows[1].gain = i64::MAX - 1;
        let tk = PosWithdraw { rows, ..ctk };
        let st = Statement { arg: tk.arg(), outs: Outs::of(&[kpf_protocol::thin::Out { key: true, to: xk(&b), value: held }]).expect("the pot to B"), ..cl };
        let sb = tb::bilateral_state(&lib, &p_on, &script("KpfBiState"), &st, &tk.said(), Payer { funds: &[coin(xk(&b), 3)], change_to: xk(&b), rate: MIN_FEE_RATE }).expect("built");
        let ss = sb.sign(&keys).expect("signed");
        assert!(kpf_protocol::verify::verify(&ss.tx, &ss.entries).is_ok(), "KpfBiState takes the close");
        let on = x.bound_by(kpf_protocol::bilateral::KIND_POSITION_CLOSE, kpf_protocol::cross::SIDE_B, T0, &xk(&b));
        let o = &ss.tx.outputs[0];
        let l = Loaded { f: crate::files::ObjFile { op: TransactionOutpoint { transaction_id: ss.tx.id(), index: 0 }, amount: o.value, daa: Some(6_510), covenant_id: Hash::from_bytes([0x81; 32]), redeem: kpf_protocol::thin_artifacts::kit().object(&lib, &st.hash()) }, lib, obj: BilateralObj::Statement { on: on.clone(), st, said: tk.said() }, v: json!({}) };
        let (db, q) = tb::bilateral_point_asking(&lib, &OLive { daa: 6_510, ..live(&l, st) }, &[], &script("KpfStmtDisputePoint"), xk(&b), 3, &hint_183(&on, &st, 3), Payer { funds: &[coin(xk(&b), 4)], change_to: xk(&b), rate: MIN_FEE_RATE }).expect("B's own dispute");
        let ds = db.sign(&keys).expect("signed");
        assert!(kpf_protocol::verify::verify(&ds.tx, &ds.entries).is_ok(), "the dispute taken");
        let made = unpanicked(|| made_of(&ds.tx, &l, &[], &[])).expect("read without a panic").expect("rebuilt");
        assert!(matches!(&made[..], [(0, BilateralObj::Pointed { q: p, .. })] if *p == q), "the point disputed is made: {made:?}");
        assert!(on.after_of_kind(kpf_protocol::bilateral::KIND_POSITION_CLOSE, &tk, T0).is_none(), "no position after: past 64 bits");
        let caught: Result<(), String> = unpanicked(|| panic!("a number past 64 bits"));
        assert!(caught.is_err_and(|x| x.contains("a panic: a number past 64 bits")), "a panic in reading is said");
    }

    /// Review IR26-1: B's close of B on P whose row 2 says a gain of -(2^63 - 1), its one entry the pot to B, watched for
    /// A. Before, its judging panicked in the model (what the pot cannot pay A, counted whatever A's margin and gain were):
    /// `unpanicked` caught it, the statement was never disputed, and the loop's keep job applied it. Now it is judged
    /// without a panic, at its row 2. And a statement whose judging fails is written among what the round judged wrong
    /// (`failed_kept`), which the keep job never applies, with its last time to dispute it by hand.
    #[test]
    fn ir26_1_a_gain_past_the_pot_is_judged_and_a_failed_judging_never_applied() {
        let (a, b, f, _keys, _lib, _scripts, x) = ir25_world();
        let held = x.pot();
        let (cl, ctk, _) = x.leave(kpf_protocol::cross::SIDE_B, &[P10, 2 * P10], T0, held).expect("B's close");
        let mut rows = ctk.rows.clone();
        rows[1].gain = -i64::MAX;
        let tk = PosWithdraw { rows, ..ctk };
        let st = Statement { arg: tk.arg(), outs: Outs::of(&[kpf_protocol::thin::Out { key: true, to: xk(&b), value: held }]).expect("the pot to B"), ..cl };
        let on = x.bound_by(kpf_protocol::bilateral::KIND_POSITION_CLOSE, kpf_protocol::cross::SIDE_B, T0, &xk(&b));
        let dir = tmp("ir26-1");
        let w = Watch { me: vec![xk(&a)], jobs: vec!["keep", "watch"], funder: xk(&f), ..Watch::bare(&Args::parse(&["executor".to_string()]).expect("args"), Network::Testnet10, &dir, true) };
        let (pt, why) = judged(&w, &on, &st, &tk).expect("judged, no panic").expect("WRONG");
        assert_eq!(pt, 3, "its row 2: {why}");
        let failed = unjudged::<()>(unpanicked(|| -> Result<(), String> { panic!("a number the model does not count") })).expect_err("its judging failed");
        assert!(failed.failed && failed.why.contains("never applies it"), "{failed}");
        let (mut wrong, mut alarms) = (HashMap::new(), vec![]);
        failed_kept(&failed, "a file", &st, to_hex(&st.hash()), &mut wrong, &mut alarms);
        assert!(wrong.get(&to_hex(&st.hash())).is_some_and(|(_, done)| done.contains("does not apply it")), "among what the round judged wrong: never applied");
        assert!(alarms[0].contains(&st.last_dispute().to_string()), "its last time to dispute by hand said: {}", alarms[0]);
        let waits = unjudged::<()>(Ok(Err("no reading yet".into()))).expect_err("a price not judged yet");
        assert!(!waits.failed, "a price not judged yet is no failed judging");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Review IR26-5: B's liquidation of A on P, its trace padded with 184 rows of the seed before its two (176 before
    /// the library was compiled for size, docs/SIZE-V23.md: the end's answer of 176 now fits), as a library written
    /// before took it: its end is WRONG (the count is not the rows'), and its answer, which carries what it said,
    /// passes a node's standard masses. The loop disputes its first wrong row instead (the last row of the seed), whose
    /// answer is WRONG within them. Padded to six rows only, its end.
    #[test]
    fn ir26_5_an_end_answer_past_the_standard_masses_is_disputed_at_a_row() {
        let (a, b, f, _keys, lib, scripts, x) = ir25_world();
        let held = x.pot();
        let (lq, ltk, _) = x.liq(kpf_protocol::cross::SIDE_A, &[P10 * 7 / 10, 2 * P10], T0, held).expect("B's liquidation of A");
        let on = x.bound_by(KIND_POSITION_LIQUIDATE, kpf_protocol::cross::SIDE_A, T0, &xk(&b));
        let dir = tmp("ir26-5");
        let mut fk = KeySet::new();
        fk.add_keypair(f);
        let w = Watch { keys: fk, me: vec![xk(&a)], jobs: vec!["keep", "watch"], funder: xk(&f), ..Watch::bare(&Args::parse(&["executor".to_string()]).expect("args"), Network::Testnet10, &dir, true) };
        for n in ["KpfStmtDisputeOpen", "KpfBiAnswerClose", "KpfStmtAnswerRow"] {
            let c = kpf_protocol::split::any(&scripts, n).expect("a copy");
            w.rt.copies.borrow_mut().insert((lib, n), (w.rt.round.get(), c));
        }
        let c = coin(xk(&f), 1);
        let mut node: N = None;
        for (k, want) in [(184usize, 2 * 184 - 1), (4, 0)] {
            let seed = kpf_protocol::thin::Row { a: P10, ..kpf_protocol::thin::Row::ZERO };
            let rows: Vec<kpf_protocol::thin::Row> = std::iter::repeat_n(seed, k).chain(ltk.rows.iter().copied()).collect();
            let tk = PosWithdraw { rows, ..ltk.clone() };
            let st = Statement { arg: tk.arg(), ..lq };
            let (pt, why) = judged(&w, &on, &st, &tk).expect("judged").expect("WRONG");
            assert_eq!(pt, 0, "{k} rows of the seed: its end WRONG: {why}");
            let l = ir25_loaded(lib, &on, &st, &tk, op(700 + k as u32));
            assert_eq!(answer_first(&w, &mut node, &l, &on, &st, &tk, 6_510, 0, 6_520, false, &c), Ok(want as i64), "{k} rows of the seed: the point disputed");
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A node of the covenant index: the copies it lists under the library's id, each with its landing (as copies of
    /// `KpfBiDeposit`, a script the walk follows), and the transactions it gives by their landings (`node::fake`).
    struct IndexNode {
        lib: [u8; 32],
        listed: Vec<(TransactionOutpoint, u64)>,
        txs: Vec<(u64, Transaction)>,
        /// The outputs before them, as the node lists them (what the first transactions spent).
        base: Vec<Value>,
        utxos: Value,
    }
    impl crate::node::Transport for IndexNode {
        fn call(&mut self, method: &str, params: Value) -> Result<Value, String> {
            match method {
                "getUtxosByCovenantIds" => {
                    let spk = kpf_protocol::tx::spk_hex(&tb::bilateral_script_spk("KpfBiDeposit").expect("a script"));
                    let entries: Vec<Value> = self.listed.iter().map(|(o, d)| json!({ "address": null, "outpoint": { "transactionId": o.transaction_id.to_string(), "index": o.index }, "utxoEntry": { "amount": 1_000, "scriptPublicKey": spk, "blockDaaScore": d, "isCoinbase": false, "covenantId": to_hex(&self.lib) } })).collect();
                    Ok(crate::node::fake::under(&entries, &params))
                }
                "getTransactionsByAcceptingBlock" => {
                    let txs: Vec<(u64, &Transaction)> = self.txs.iter().map(|(d, t)| (*d, t)).collect();
                    crate::node::fake::accepted(&txs, &self.base, &params)
                }
                "getUtxosByAddresses" => Ok(self.utxos.clone()),
                "getBlockDagInfo" => Ok(json!({ "network": "testnet-10", "virtualDaaScore": 7_100, "sink": "c9" })),
                m => Err(format!("no answer for {m}")),
            }
        }
    }

    fn index_node(lib: [u8; 32], listed: &[(TransactionOutpoint, u64)], txs: Vec<(u64, Transaction)>) -> crate::node::Node<IndexNode> {
        crate::node::Node::new(IndexNode { lib, listed: listed.to_vec(), txs, base: vec![], utxos: json!({ "entries": [] }) })
    }

    /// The loop's place, written as a round leaves it: the copies standing at `stood`.
    fn place_at(dir: &Path, stood: &[TransactionOutpoint]) {
        let mut st = Store::begin(&dir.join(CURSOR), 7_000);
        st.set_ops("stood", &stood.iter().copied().collect());
        st.save().expect("a place");
    }

    fn walk_on<T: crate::node::Transport>(dir: &Path, n: &mut crate::node::Node<T>, lib: &[u8; 32], cap: usize) -> R<(Vec<ChainTx>, usize)> {
        walk_from(dir, n, lib, cap, &[]).map(|(t, l, _)| (t, l))
    }

    fn push(b: &[u8]) -> Vec<u8> {
        let n = b.len();
        let mut v = if n <= 0x4b { vec![n as u8] } else if n <= 0xff { vec![0x4c, n as u8] } else { vec![0x4d, (n & 0xff) as u8, (n >> 8) as u8] };
        v.extend_from_slice(b);
        v
    }

    fn tx_of(ins: &[(TransactionOutpoint, Vec<u8>)]) -> Transaction {
        let inputs = ins.iter().map(|(o, s)| TransactionInput::new_with_compute_budget(*o, s.clone(), 0, 0)).collect();
        Transaction::new(kpf_protocol::tx::TX_VERSION, inputs, vec![TransactionOutput { value: 1_000, script_public_key: ScriptPublicKey::from_vec(0, vec![0x51]), covenant: None }], 0, SUBNETWORK_ID_NATIVE, 0, vec![])
    }

    /// Review T35-3. The place stood at the copy's outpoint S0. A lie lands, spending the watched object and the copy
    /// (S0), then 250 operations of the liar's, each moving the copy on. A round's walk reads 200 outpoints: it finds the
    /// latest 200 transactions and not the lie, keeps its place with the one outpoint left (and its landing), and says so.
    /// The next round goes on from there and finds the lie (which spends the watched object), and the place moves to
    /// where the copy stands; the round after reads nothing new. Before: the walk wrote its place at the present after 200
    /// outpoints, and the lie was read by no round.
    #[test]
    fn t35_3_a_walk_cut_at_its_bound_goes_on_next_round() {
        let dir = tmp("t35-3");
        let lib = [0x5au8; 32];
        let code = push(tb::code_of("KpfBiDeposit").expect("a script"));
        let s0 = TransactionOutpoint { transaction_id: TransactionId::from_bytes([0x11; 32]), index: 0 };
        let watched = TransactionOutpoint { transaction_id: TransactionId::from_bytes([0x22; 32]), index: 0 };
        let mut txs = vec![tx_of(&[(s0, code.clone()), (watched, push(&[1, 2, 3]))])];
        for _ in 0..250 {
            let prev = TransactionOutpoint { transaction_id: txs.last().expect("a tx").id(), index: 0 };
            txs.push(tx_of(&[(prev, code.clone())]));
        }
        let top = TransactionOutpoint { transaction_id: txs.last().expect("a tx").id(), index: 0 };
        let mut n = index_node(lib, &[(top, 7_000)], txs.iter().map(|t| (7_000, t.clone())).collect());
        place_at(&dir, &[s0]);
        let spends = |got: &[ChainTx]| got.iter().any(|t| t.tx.inputs.iter().any(|i| i.previous_outpoint == watched));
        let place = || read_json(&dir.join(CURSOR).display().to_string()).expect("the place");
        let (first, left) = walk_on(&dir, &mut n, &lib, WALK_MAX).expect("a walk");
        assert_eq!((first.len(), left), (200, 1), "cut at its bound");
        assert!(!spends(&first), "the lie is past the bound this round");
        assert_eq!((place()["left"].as_array().map(Vec::len), place()["left"][0]["daa"].as_u64()), (Some(1), Some(7_000)), "the place keeps what is left, with its landing");
        assert_eq!(place()["stood"][0]["txid"].as_str(), Some(s0.transaction_id.to_string().as_str()), "where the copy stood stays");
        let (second, left) = walk_on(&dir, &mut n, &lib, WALK_MAX).expect("a walk");
        assert_eq!((second.len(), left), (51, 0), "the next round goes on from there");
        assert!(spends(&second), "and finds the lie");
        assert_eq!((place()["stood"][0]["txid"].as_str(), place().get("left").is_none()), (Some(top.transaction_id.to_string().as_str()), true), "the place where the copy stands");
        let (third, left) = walk_on(&dir, &mut n, &lib, WALK_MAX).expect("a walk");
        assert_eq!((third.len(), left), (0, 0), "nothing new");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Review T36-1 (its proposed test, turned round). A burst of 1,000 operations on another copy's chain (ids ground
    /// to begin with 'f') cuts a walk (round A: 200 read). Then the lie lands at a later landing (its id ground to begin
    /// with '0'), and nothing more is sent. The walk takes its work the newest landing first, so the lie's head comes
    /// before the burst's older backlog whatever the ids: it is read in the first round after it landed. Before: the left
    /// outpoints were sorted by id and popped largest first, depth-first, and the lie was read in the fifth round.
    #[test]
    fn t36_1_a_lie_is_read_in_the_first_round_after_it_landed() {
        fn t36_tx(ins: &[(TransactionOutpoint, Vec<u8>)], v: u64) -> Transaction {
            let inputs = ins.iter().map(|(o, s)| TransactionInput::new_with_compute_budget(*o, s.clone(), 0, 0)).collect();
            Transaction::new(kpf_protocol::tx::TX_VERSION, inputs, vec![TransactionOutput { value: v, script_public_key: ScriptPublicKey::from_vec(0, vec![0x51]), covenant: None }], 0, SUBNETWORK_ID_NATIVE, 0, vec![])
        }
        fn t36_ground(ins: &[(TransactionOutpoint, Vec<u8>)], first: char) -> Transaction {
            (1_000u64..).map(|v| t36_tx(ins, v)).find(|t| t.id().to_string().starts_with(first)).expect("an id")
        }
        let dir = tmp("t36-walk");
        let lib = [0x5au8; 32];
        let code = push(tb::code_of("KpfBiDeposit").expect("a script"));
        let s0 = TransactionOutpoint { transaction_id: TransactionId::from_bytes([0x11; 32]), index: 0 };
        let d0 = TransactionOutpoint { transaction_id: TransactionId::from_bytes([0x33; 32]), index: 0 };
        let watched = TransactionOutpoint { transaction_id: TransactionId::from_bytes([0x22; 32]), index: 0 };
        let out0 = |t: &Transaction| TransactionOutpoint { transaction_id: t.id(), index: 0 };
        let mut decoys: Vec<Transaction> = vec![t36_ground(&[(d0, code.clone())], 'f')];
        while decoys.len() < 1_000 {
            let prev = out0(decoys.last().expect("a tx"));
            decoys.push(t36_ground(&[(prev, code.clone())], 'f'));
        }
        let lie = t36_ground(&[(s0, code.clone()), (watched, push(&[1, 2, 3]))], '0');
        let mut n = index_node(lib, &[(s0, 6_900), (out0(decoys.last().expect("a tx")), 7_000)], decoys.iter().map(|t| (7_000, t.clone())).collect());
        place_at(&dir, &[s0, d0]);
        // Round A: the burst alone (the liar first spent a watched object in an innocent way, so that the loop walks).
        let (a, left) = walk_on(&dir, &mut n, &lib, WALK_MAX).expect("a walk");
        assert_eq!((a.len(), left), (200, 1), "the burst cuts the walk");
        // The lie lands at 7,050; nothing more is sent.
        n.t.txs.push((7_050, lie.clone()));
        n.t.listed = vec![(out0(&lie), 7_050), (out0(decoys.last().expect("a tx")), 7_000)];
        let spends = |got: &[ChainTx]| got.iter().any(|t| t.tx.inputs.iter().any(|i| i.previous_outpoint == watched));
        let mut found = 0;
        for round in 1..=8 {
            let (got, _) = walk_on(&dir, &mut n, &lib, WALK_MAX).expect("a walk");
            if spends(&got) {
                found = round;
                break;
            }
        }
        assert_eq!(found, 1, "the lie is read in the first round after it landed: the newest first, whatever the ids");
        // And where the watched object is missing, the walk reads past its bound of a round (`WALK_MAX`) until its
        // spender is read, `WALK_UNREAD_MAX` outpoints a round (review IR3-5: the rest owed to a round soon, the round's
        // other duties done meanwhile): a lie under 1,000 operations landed after it on its own copy is read once the
        // rounds have read them all, from where each stopped.
        let dir2 = tmp("t36-walk-missing");
        let begin = || place_at(&dir2, &[s0, d0]);
        begin();
        let lie2 = t36_ground(&[(s0, code.clone()), (watched, push(&[1, 2, 3]))], '0');
        let mut after: Vec<Transaction> = vec![t36_ground(&[(out0(&lie2), code.clone())], 'f')];
        while after.len() < 1_000 {
            let prev = out0(after.last().expect("a tx"));
            after.push(t36_ground(&[(prev, code.clone())], 'f'));
        }
        let mut order: Vec<(u64, Transaction)> = vec![(7_000, lie2.clone())];
        order.extend(after.iter().map(|t| (7_000, t.clone())));
        let mut n = index_node(lib, &[(out0(after.last().expect("a tx")), 7_000), (d0, 6_900)], order);
        let (capped, left, _) = walk_from(&dir2, &mut n, &lib, WALK_MAX, &[]).expect("a walk");
        assert!(!spends(&capped) && left == 1, "with nothing missing the bound holds");
        begin();
        let (mut total, mut rounds, mut found) = (0, 0, false);
        while !found && rounds < 100 {
            let (read, _, whole) = walk_from(&dir2, &mut n, &lib, WALK_MAX, &[watched]).expect("a walk");
            assert!(whole && read.len() <= WALK_UNREAD_MAX, "a round reads {} at the most while the spender is unread: {}", WALK_UNREAD_MAX, read.len());
            total += read.len();
            rounds += 1;
            found = spends(&read);
        }
        assert!(found && total == 1_001, "the lie read in the end, every operation once: {total} in {rounds} rounds");
        assert_eq!(rounds, 1_001usize.div_ceil(WALK_UNREAD_MAX), "each round goes on from where the last stopped");
        let (_, left, _) = walk_from(&dir2, &mut n, &lib, WALK_MAX, &[]).expect("a walk");
        assert_eq!(left, 0, "nothing left");
        let _ = std::fs::remove_dir_all(&dir);
        let _ = std::fs::remove_dir_all(&dir2);
    }

    /// Decision 130: a copy the node lists whose transaction no chain block of its landing gives yet (the virtual block
    /// accepted it: the index lists it at the virtual's score) is ahead: nothing is walked past it, the place stays where
    /// it stood, and the next round reads it once a chain block gives it. A copy still listed where it stood (the index
    /// lagging behind a spend) is nothing to walk; once listed where the spend wrote it, the spend is read.
    #[test]
    fn a_copy_ahead_of_the_chain_blocks_is_read_the_next_round() {
        let dir = tmp("ahead");
        let lib = [0x5au8; 32];
        let code = push(tb::code_of("KpfBiDeposit").expect("a script"));
        let s0 = TransactionOutpoint { transaction_id: TransactionId::from_bytes([0x11; 32]), index: 0 };
        let watched = TransactionOutpoint { transaction_id: TransactionId::from_bytes([0x22; 32]), index: 0 };
        let lie = tx_of(&[(s0, code), (watched, push(&[1, 2, 3]))]);
        let head = TransactionOutpoint { transaction_id: lie.id(), index: 0 };
        // (The index lags: the copy listed where it stood.)
        let mut n = index_node(lib, &[(s0, 6_900)], vec![]);
        place_at(&dir, &[s0]);
        let (txs, left, whole) = walk_from(&dir, &mut n, &lib, WALK_MAX, &[watched]).expect("a walk");
        assert!(txs.is_empty() && left == 0 && whole, "nothing to walk");
        // (Listed at the virtual's score, 7,095, which no chain block gives yet.)
        n.t.listed = vec![(head, 7_095)];
        let (txs, _, whole) = walk_from(&dir, &mut n, &lib, WALK_MAX, &[watched]).expect("a walk");
        assert!(txs.is_empty() && !whole, "ahead: owed");
        // (A chain block of 7,096 accepts it: the index lists it there.)
        n.t.listed = vec![(head, 7_096)];
        n.t.txs.push((7_096, lie.clone()));
        let (txs, _, whole) = walk_from(&dir, &mut n, &lib, WALK_MAX, &[watched]).expect("a walk");
        assert!(whole && txs.iter().any(|t| t.tx.inputs.iter().any(|i| i.previous_outpoint == watched) && t.daa == 7_096), "read with its landing");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Review T36-6 a. A `--feed-log` that names no market serves the folder's one market; once a second market's
    /// position is in the folder, it goes on serving the market it served (kept in the loop's state), and never the
    /// second. Before: it served neither, and duty 5 applied the first market's statements unjudged.
    #[test]
    fn t36_6_a_an_unlabelled_log_keeps_the_market_it_served() {
        let (m1, m2) = ([0x61u8; 32], [0x62u8; 32]);
        let mut w = Watch::bare(&Args::parse(&["executor".to_string()]).expect("args"), Network::Testnet10, Path::new("."), true);
        w.feeds = vec![(None, "feed.log".to_string())];
        w.one_market.set(true);
        assert!(log_of(&w, &m1).is_some(), "one market: served");
        w.one_market.set(false);
        assert!(log_of(&w, &m1).is_none() && log_of(&w, &m2).is_none(), "two markets, none served before: neither");
        *w.served.borrow_mut() = Some(m1);
        assert!(log_of(&w, &m1).is_some(), "the market it served before");
        assert!(log_of(&w, &m2).is_none(), "never the second");
    }

    /// Review T37-12: the folder held market X (served from the first), then X's positions closed and only Y's stand:
    /// the unlabelled log still serves X alone, and Y is said, never judged by X's log. Before: the log went to whichever
    /// one market the folder held.
    #[test]
    fn t37_12_an_unlabelled_log_is_never_given_to_another_market() {
        let (x, y) = ([0x61u8; 32], [0x62u8; 32]);
        let mut w = Watch::bare(&Args::parse(&["executor".to_string()]).expect("args"), Network::Testnet10, Path::new("."), true);
        w.feeds = vec![(None, "feed.log".to_string())];
        let mut served = None;
        let mut alarms = vec![];
        w.one_market.set(true);
        unlabelled_serves(&w, &mut served, &[x], &mut alarms);
        assert!(log_of(&w, &x).is_some() && alarms.is_empty(), "X served from the first");
        w.one_market.set(true);
        unlabelled_serves(&w, &mut served, &[y], &mut alarms);
        assert!(log_of(&w, &y).is_none(), "Y is never judged by X's log");
        assert!(log_of(&w, &x).is_some());
        assert!(alarms.iter().any(|a| a.contains("which it does not judge")), "{alarms:?}");
    }

    /// Review T37-5: a statement of the grid time t0 read before the feed wrote t0's reading is not judged on the
    /// reading of t0 - 100 alone.
    #[test]
    fn t37_5_a_statement_read_before_its_reading_is_not_judged_on_the_one_before() {
        let dir = std::env::temp_dir().join(format!("kpf-t37-5-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let log = dir.join("feed.log");
        // (Lines as `tools/feed --tick` writes them, the newest last: 6,400 read; 6,500 not written yet.)
        std::fs::write(&log, "{\"tick\":6300,\"t\":1,\"p\":10}\n{\"tick\":6400,\"t\":2,\"p\":10}\n").unwrap();
        let mut w = Watch::bare(&Args::parse(&["executor".to_string()]).expect("args"), Network::Testnet10, &dir, true);
        w.feeds = vec![(None, log.display().to_string())];
        w.one_market.set(true);
        let m = [0x61u8; 32];
        assert_eq!(lines(&w, &m, i64::MAX, 6_500), None, "judged on 6,400 alone while 6,500's reading is not written");
        // (Where the log has passed 6,500 with no reading of it, the neighbours judge it, as T29-10 has it.)
        std::fs::write(&log, "{\"tick\":6400,\"t\":2,\"p\":10}\n{\"tick\":6600,\"t\":4,\"p\":10}\n").unwrap();
        assert!(lines(&w, &m, i64::MAX, 6_500).is_some());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A reorganization, read by the watch's reading (decision 131): the lie read and applied at DAA 7,000 (its act
    /// kept); then the node takes it out: the index lists the copy `s0` it spent again. That act is undone (what it made
    /// to `undone/`) and the place given `s0` back. Accepted again at 7,040, the lie's copy is listed there and the lie
    /// read again, with that landing.
    #[test]
    fn a_reorganization_is_undone_and_read_again() {
        let dir = tmp("reorg");
        let lib = [0x5au8; 32];
        let code = push(tb::code_of("KpfBiDeposit").expect("a script"));
        let s0 = TransactionOutpoint { transaction_id: TransactionId::from_bytes([0x11; 32]), index: 0 };
        let watched = TransactionOutpoint { transaction_id: TransactionId::from_bytes([0x22; 32]), index: 0 };
        let lie = tx_of(&[(s0, code), (watched, push(&[1, 2, 3]))]);
        let head = TransactionOutpoint { transaction_id: lie.id(), index: 0 };
        let mut n = index_node(lib, &[(head, 7_000)], vec![(7_000, lie.clone())]);
        place_at(&dir, &[s0]);
        let (txs, _, _) = walk_from(&dir, &mut n, &lib, WALK_MAX, &[watched]).expect("a walk");
        assert_eq!(txs.len(), 1);
        let mut st = Store::open(&dir.join(CURSOR)).expect("a store");
        std::fs::write(dir.join("made.json"), "{}").expect("a file");
        st.record(follow::Act { tx: lie.id().to_string(), daa: 7_000, wrote: vec!["made.json".into()], spent: vec![], lines: vec![], ins: lie.inputs.iter().map(|i| i.previous_outpoint).collect() });
        st.save().expect("saved");
        // The node takes the lie out: `s0` stands again.
        n.t.listed = vec![(s0, 6_900)];
        n.t.txs.clear();
        let mut st = Store::open(&dir.join(CURSOR)).expect("a store");
        let mut stood = st.ops("stood");
        let undone = st.undo_reorganized(&dir, &mut stood, &[s0].into_iter().collect(), &HashSet::new(), &mut |a| follow::gone_from(&mut n, a));
        assert_eq!(undone.len(), 1);
        assert!(dir.join("undone").join("made.json").is_file() && !dir.join("made.json").exists(), "what the lie made undone");
        assert!(stood.contains(&s0) && !stood.contains(&head), "the place given s0 back");
        st.set_ops("stood", &stood);
        st.save().expect("saved");
        // Accepted again at 7,040.
        n.t.listed = vec![(head, 7_040)];
        n.t.txs = vec![(7_040, lie.clone())];
        let (txs, _, whole) = walk_from(&dir, &mut n, &lib, WALK_MAX, &[watched]).expect("a walk");
        assert!(whole);
        assert_eq!(txs.iter().map(|t| t.daa).collect::<Vec<_>>(), vec![7_040], "the lie read again, with the new landing");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Live run 44: a statement accepted, taken out by a reorganization, and accepted again, read by two loops that keep
    /// one folder. Both read it in the same moment; the other loop moved the position's file to `spent/` first, so this
    /// loop's act of it (`Spent::done`: its shot, then the move, which finds nothing) names no file there, and that act
    /// is the one the shared place kept. The node takes the statement out: the position stands again (listed). The undo
    /// brings the position back by the outpoint the statement spent, whatever its act names: once it is accepted again
    /// the round finds the position gone again and the walk reads the statement with its new landing. Before: the
    /// statement went to `undone/` and the position stayed in `spent/`, the folder held nothing of that position, and the
    /// statement accepted again (and the dispute of it) was never read.
    #[test]
    fn live44_a_statement_removed_and_accepted_again_is_read_again_where_its_act_named_no_file_spent() {
        let dir = tmp("live44-reorg");
        std::fs::create_dir_all(dir.join("spent")).expect("spent/");
        let lib = [0x5au8; 32];
        let code = push(tb::code_of("KpfBiDeposit").expect("a script"));
        let s0 = TransactionOutpoint { transaction_id: TransactionId::from_bytes([0x11; 32]), index: 0 };
        let watched = TransactionOutpoint { transaction_id: TransactionId::from_bytes([0x22; 32]), index: 0 };
        let stmt = tx_of(&[(s0, code), (watched, push(&[1, 2, 3]))]);
        let head = TransactionOutpoint { transaction_id: stmt.id(), index: 0 };
        let mut n = index_node(lib, &[(head, 7_000)], vec![(7_000, stmt.clone())]);
        place_at(&dir, &[s0]);
        let pos = "b5e27e65-out0-option-position.json";
        write_json(&dir.join(pos), &json!({ "format": "kpf-object/1", "kind": "option position", "outpoint": { "txid": watched.transaction_id.to_string(), "index": 0 }, "daa": 6_000 })).expect("the position's file");
        // Accepted at 7,000: the position is gone, and the walk reads its spender.
        let (txs, _, _) = walk_from(&dir, &mut n, &lib, WALK_MAX, &[watched]).expect("a walk");
        assert_eq!(txs.iter().map(|t| (t.tx.id(), t.daa)).collect::<Vec<_>>(), vec![(stmt.id(), 7_000)]);
        // The other loop applies it first: the statement's file written, the position to `spent/`.
        let made = "4d023d36-out0-option-statement.json";
        let statement = json!({ "format": "kpf-object/1", "kind": "option statement", "outpoint": { "txid": stmt.id().to_string(), "index": 0 }, "daa": 7_000 });
        write_json(&dir.join(made), &statement).expect("the statement's file");
        std::fs::rename(dir.join(pos), dir.join("spent").join(pos)).expect("moved by the other loop");
        // This loop's apply, as `Spent::done` does it: the statement written again, the position's move finds nothing.
        let before = follow::Shot::of(&dir);
        write_json(&dir.join(made), &statement).expect("written again");
        assert!(std::fs::rename(dir.join(pos), dir.join("spent").join(pos)).is_err(), "already moved");
        let act = follow::act_since(&dir, &before, &stmt, 7_000);
        assert!(act.spent.is_empty() && act.wrote == vec![made.to_string()], "the act names no file of spent/: {act:?}");
        let mut st = Store::open(&dir.join(CURSOR)).expect("a store");
        st.record(act);
        st.save().expect("saved");
        // The node takes the statement out: the position and the copy stand again, and it gives the statement no more.
        n.t.txs.clear();
        let mut st = Store::open(&dir.join(CURSOR)).expect("a store");
        let mut stood = st.ops("stood");
        let undone = st.undo_reorganized(&dir, &mut stood, &[s0, watched].into_iter().collect(), &HashSet::new(), &mut |a| follow::gone_from(&mut n, a));
        assert!(dir.join(follow::UNDONE).join(made).is_file() && !dir.join(made).exists(), "the statement undone");
        assert!(dir.join(pos).is_file() && !dir.join("spent").join(pos).exists(), "the position stands again: back from spent/ by the outpoint the statement spent");
        assert_eq!(follow::undone_lines(&undone).len(), 1);
        assert!(follow::undone_lines(&undone)[0].contains("1 file(s) to undone/, 1 back from spent/"), "{}", follow::undone_lines(&undone)[0]);
        st.set_ops("stood", &stood);
        st.save().expect("saved");
        // Accepted again at 7,040: the folder's position is missing again; its spender is read with the new landing.
        let missing: Vec<TransactionOutpoint> = read_json(&dir.join(pos).display().to_string()).ok().and_then(|v| crate::files::outpoint_from(&v["outpoint"]).ok()).into_iter().collect();
        assert_eq!(missing, vec![watched], "the folder holds the position again");
        n.t.listed = vec![(head, 7_040)];
        n.t.txs = vec![(7_040, stmt.clone())];
        let (txs, _, whole) = walk_from(&dir, &mut n, &lib, WALK_MAX, &missing).expect("a walk");
        assert!(whole);
        assert_eq!(txs.iter().map(|t| (t.tx.id(), t.daa)).collect::<Vec<_>>(), vec![(stmt.id(), 7_040)], "read again, with the new landing");
        assert!(txs[0].tx.inputs.iter().any(|i| i.previous_outpoint == watched), "the position's spender");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Review IR3-6, turned: `--bond-max` bounds a price point's dispute alone. An end (point 0) or a row (an odd point),
    /// judged exactly, is disputed whatever its bond (its dispute is answered wrong whatever the committee says): a merge
    /// by nobody's signature that doubles a bond past `--bond-max` (`auditIR3_watch::ir3_6_...`: 4 KAS to 8) no longer
    /// stops it. A price point above it is not posted, and says why.
    #[test]
    fn ir3_6_bond_max_bounds_a_price_point_alone() {
        let mut w = Watch::bare(&Args::parse(&["executor".to_string()]).expect("args"), Network::Testnet10, Path::new("."), true);
        w.bond_max.set(4 * KAS);
        w.bond_said = true;
        assert_eq!(over_bond_max(&w, 0, 8 * KAS), None, "an end disputed whatever its bond");
        assert_eq!(over_bond_max(&w, 1, 8 * KAS), None, "a row disputed whatever its bond");
        assert_eq!(over_bond_max(&w, 3, 80 * KAS), None);
        assert!(over_bond_max(&w, 2, 8 * KAS).is_some_and(|x| x.contains("8 KAS is above --bond-max 4 KAS")), "a price point above --bond-max");
        assert_eq!(over_bond_max(&w, 2, 4 * KAS), None, "a price point at --bond-max");
    }

    /// Review IR3-7: another side's statement is applied at a time of the loop's own drawing, below one dispute period
    /// after its period's end: the same each round, different from one statement to the next, and from one loop's number
    /// to another's (nobody else knows it).
    #[test]
    fn ir3_7_an_apply_is_at_a_drawn_time() {
        let st = |t0: i64| Statement { position: [7; 32], dispute_period: 600, max_delay: 100, kind: KIND_POSITION_WITHDRAW, t0, arg: [1; 32], outs: Outs::of(&[kpf_protocol::bilateral::Out { key: false, to: [3; 32], value: 1 }]).expect("an entry"), bond: KAS, stater_key: [2; 32], held: 10 * KAS };
        let (s1, s2) = ([0x11u8; 32], [0x22u8; 32]);
        let d: Vec<i64> = (0..200).map(|k| apply_delay(&s1, &st(6_500 + 100 * k))).collect();
        assert!(d.iter().all(|x| (0..600).contains(x)), "below one dispute period");
        let distinct: HashSet<i64> = d.iter().copied().collect();
        assert!(distinct.len() > 150, "drawn: {} distinct of 200", distinct.len());
        assert_eq!(apply_delay(&s1, &st(6_500)), d[0], "the same each round");
        assert!((0..200).any(|k| apply_delay(&s2, &st(6_500 + 100 * k)) != d[k as usize]), "another loop's number draws others");
        let mut state = State::default();
        let a = state.salt();
        assert_eq!(state.salt(), a, "the loop's number is drawn once and kept");
    }

    /// E5 and review IR4-3: the loop judges a price one-sided and states its own ends shaded. At a tolerance of 50
    /// basis points and a margin of 16: a price 29 basis points in its stater's favour from the reading is disputed (the
    /// most spread a citation carries, 12, and the margin), 27 is not; against the stater 67 is disputed, 65 is not. An
    /// end the loop states moves the reading 12 basis points against its stater: a long's close down, rounded down; a
    /// short's up, rounded up; a liquidation for the other side (its stater) the other way.
    #[test]
    fn e5_judged_one_sided_and_ends_shaded() {
        let l = 1_000_000_000i64;
        let at = |bp: i64| l + l * bp / 10_000;
        assert!(beyond(at(29), l, 50, 16, true) && !beyond(at(27), l, 50, 16, true), "in the stater's favour: 12 and 16");
        assert!(beyond(at(-29), l, 50, 16, false) && !beyond(at(-27), l, 50, 16, false));
        assert!(beyond(at(-67), l, 50, 16, true) && !beyond(at(-65), l, 50, 16, true), "against the stater: 50 and 16");
        assert!(beyond(at(67), l, 50, 16, false) && !beyond(at(65), l, 50, 16, false));
        let leg = kpf_protocol::cross::XLeg { market: [1; 32], committee: [2; 32], scale: 100_000_000, price_max: kpf_protocol::state::PRICE_CAP, size: 100_000_000, dir: LONG, entry: l };
        assert_eq!(shade(l, kpf_protocol::bilateral::KIND_POSITION_CLOSE, SIDE_A, &leg, 50), l - l * 12 / 10_000, "side A long closes: down by 12");
        assert_eq!(shade(l, kpf_protocol::bilateral::KIND_POSITION_CLOSE, SIDE_B, &leg, 50), l + l * 12 / 10_000, "side B short closes: up by 12");
        assert_eq!(shade(l, KIND_POSITION_LIQUIDATE, SIDE_B, &leg, 50), l - l * 12 / 10_000, "A liquidates B: A long, down");
        assert_eq!(shade(1_000_001, kpf_protocol::bilateral::KIND_POSITION_CLOSE, SIDE_B, &leg, 50), 1_001_202, "rounded away from the stater");
        let capped = kpf_protocol::cross::XLeg { price_max: l, ..leg };
        assert_eq!(shade(l, kpf_protocol::bilateral::KIND_POSITION_CLOSE, SIDE_B, &capped, 50), l, "held to the leg's limit");
    }

    /// Decision 260 of docs/DESIGN-STAKE-CAP.md (live run 59, finding 7: lapses 347 and 535 DAA after they could be, at a
    /// time of the loop's own drawing): a disputed point nobody answered is lapsed from the time it may be, its age past
    /// its dispute's landing: `P_PRICE` (1,800 DAA) where that is longer than the period, whatever the point (decision 353).
    #[test]
    fn decision_260_a_lapse_is_at_the_time_it_may_be() {
        let st = |t0: i64| Statement { position: [7; 32], dispute_period: 600, max_delay: 100, kind: KIND_POSITION_WITHDRAW, t0, arg: [1; 32], outs: Outs::of(&[kpf_protocol::bilateral::Out { key: false, to: [3; 32], value: 1 }]).expect("an entry"), bond: KAS, stater_key: [2; 32], held: 10 * KAS };
        let q = |t0: i64, by: u8| Pointed { st: st(t0), disputer: [by; 32], point: 2 };
        let landed = 31_030;
        assert_eq!(lapse_from(&q(6_500, 4), landed), landed + 1_800, "a price point: P_PRICE after its dispute");
        assert_eq!(lapse_from(&Pointed { point: 1, ..q(6_500, 4) }, landed), landed + 1_800, "a row point: the same");
        assert!(watch_said(16, false).contains("lapsed in the round it may be"));
    }

    /// Item 5: where the loop holds no committee's price of a time, a price it does not dispute at its reading may still
    /// be wrong at the script: beyond the committee's spread in the stater's favour (10 basis points here) and within the
    /// most spread a citation carries and the margin (12 and 16: 28), or beyond the tolerance against it (50) and within
    /// the margin more (66). That band is said; a price beyond it is disputed, one within the spread is right.
    #[test]
    fn item_5_the_loops_band_is_wrong_at_the_script_and_not_disputed() {
        let l = 1_000_000_000i64;
        let at = |bp: i64| l + l * bp / 10_000;
        // (A higher price in the stater's favour.)
        assert!(!in_band(at(9), l, 50, 16, 10, Some(true)), "9 bp in its favour: right");
        assert!(in_band(at(11), l, 50, 16, 10, Some(true)) && in_band(at(28), l, 50, 16, 10, Some(true)), "11 to 28: the band");
        assert!(!in_band(at(29), l, 50, 16, 10, Some(true)) && beyond(at(29), l, 50, 16, true), "29: disputed, not the band");
        assert!(in_band(at(-20), l, 50, 16, 10, Some(false)), "a lower price in its favour where it is short");
        assert!(!in_band(at(-49), l, 50, 16, 10, Some(true)) && in_band(at(-51), l, 50, 16, 10, Some(true)) && !in_band(at(-67), l, 50, 16, 10, Some(true)), "against it: 50 to 66");
        assert!(in_band(at(-11), l, 50, 16, 10, None) && in_band(at(11), l, 50, 16, 10, None), "a stater of neither side: the spread both ways");
        assert!(watch_said(16, false).contains("28 at a tolerance of 50"));
    }
    /// Review IR14-1: an exit's transaction, read from the chain. The statement holds the position's coins alone, and the
    /// ticket the execution wrote again (the id's second output) is read as the ticket it was, so that the folder keeps it.
    #[test]
    fn ir14_1_an_exit_and_its_ticket_again_are_read() {
        let (a, b, f) = (kp(1), kp(2), kp(9));
        let mut keys = KeySet::new();
        for k in [&a, &b, &f] {
            keys.add_keypair(*k);
        }
        let market = CMarket::testnet(Hash::from_bytes([0x53; 32]).as_bytes(), [0xc0; 32]);
        let funds: Vec<KeyUtxo> = [coin(xk(&f), 1)].iter().map(|u| KeyUtxo { amount: 2_000 * 100_000_000, ..u.clone() }).collect();
        let (g, lib) = tb::bilateral_lib_genesis(1, 13 * KAS as u64, None, Payer { funds: &funds, change_to: xk(&f), rate: MIN_FEE_RATE }).expect("a library");
        let gs = g.sign(&keys).expect("signed");
        let scripts = tb::bilateral_lib_scripts(&gs.tx, 6_000);
        let script = |n: &str| kpf_protocol::split::any(&scripts, n).expect("a script");
        let terms = XTerms { term: 6_048_000, mmr_bps: 500, g_bps: 50, liq_fee_bps: 50, keeper_fee_min: 10_000_000, carrier: 20_000_000, idle_daa: 864_000, grace_daa: 100, late_daa: 100, quiet_daa: 20 };
        let tpl = BilateralTerms { t: terms, market: market.id(), committee: market.committee_id, scale: 100_000_000, price_max: market.p.price_max, dispute_period: 600, bond_bps: 1_000 };
        let l = BilateralOrder { tpl: tpl.hash(), owner: xk(&a), direction: LONG, left: 10 * 100_000_000, price: P10, margin: 10 * KAS, tip: 0, counter_margin: 0, margin_cap: 0, min_fill: 0, expiry: 0, fee: 0, first: 0, seed: [0; 8] };
        let sh = BilateralOrder { owner: xk(&b), direction: SHORT, ..l };
        let x = bilateral_match(&tpl, &l, 10 * KAS, &sh, 10 * KAS, 10 * 100_000_000, P10).expect("a match").position;
        let id = Hash::from_bytes([0x85; 32]);
        let p_on = OLive { value: x.pot() as u64, s: x.clone(), id: Some(id), op: op(800), daa: 6_000 };
        let n = kpf_protocol::exit::ExitNote { hu: kpf_protocol::exit::hu_183(&x, SIDE_A).expect("A's side"), key: xk(&a), side: SIDE_A, lo: 960_000_000, hi: 0, after: 0, expiry: 0, fee: 20_000_000, k: 1, keep_lo: 0, keep_hi: 0 };
        let n_on = OLive { value: 100_000_000, s: n, id: Some(id), op: op(801), daa: 6_000 };
        let (bx, st, _, _) = tb::bilateral_exit(&lib, &p_on, &n_on, &script("KpfBiState"), SIDE_A, &[957_600_000], T0, xk(&f), Payer { funds: &[coin(xk(&f), 2)], change_to: xk(&f), rate: MIN_FEE_RATE }).expect("a stranger's exit");
        let sg = bx.sign(&keys).expect("signed");
        assert!(kpf_protocol::verify::verify(&sg.tx, &sg.entries).is_ok(), "the engine takes the exit");
        let lp = Loaded { f: crate::files::ObjFile { op: p_on.op, amount: p_on.value, daa: Some(6_000), covenant_id: id, redeem: kpf_protocol::thin_artifacts::kit().object(&lib, &x.hash()) }, lib, obj: BilateralObj::Position(x.clone()), v: json!({}) };
        let made = made_of(&sg.tx, &lp, &[], &[]).expect("the exit is read");
        assert!(made.iter().any(|(i, o)| *i == 0 && matches!(o, BilateralObj::Statement { st: s, .. } if *s == st && s.held == p_on.value as i64)), "the statement, holding the position's coins alone: {made:?}");
        assert!(made.iter().any(|(i, o)| *i == 2 && *o == BilateralObj::Offer(n.offer())), "the ticket again at output 2: {made:?}");
        assert_eq!(sg.tx.outputs[2].value, n_on.value, "its coins as they were");
    }

    /// The exit's leftovers (docs/DESIGN-EXIT-ONE.md, "As built, the exit's leftovers"): a partial close by both carried
    /// on chain. The user's coin listed at the node names its carrier, asked by the coin's landing; the job writes the
    /// partial it carries to the folder, with the coin its carrier wrote and the ones it spent. A carrier read once is not
    /// read again; one for another key or another position is not written.
    #[test]
    fn a_carrier_is_read_from_the_chain_into_the_folder() {
        use kaspa_consensus_core::tx::UtxoEntry;
        use kpf_protocol::exit::AskNote;
        use kpf_protocol::oracle_build::OPartial;
        let dir = tmp("carrier");
        let (a, b, c) = (xk(&kp(1)), xk(&kp(2)), xk(&kp(3)));
        let position = [0x77u8; 32];
        let mk = |counterparty: [u8; 32], pos: [u8; 32], spends: u32| -> Transaction {
            let ptx = Transaction::new(kpf_protocol::tx::TX_VERSION, vec![TransactionInput::new_with_compute_budget(op(1), vec![], 0, 0)], vec![TransactionOutput { value: KAS as u64, script_public_key: kpf_protocol::tx::p2pk_spk(&counterparty), covenant: None }], 0, SUBNETWORK_ID_NATIVE, 0, vec![]);
            let part = OPartial { tx: ptx, entries: vec![UtxoEntry::new(2 * KAS as u64, kpf_protocol::tx::p2pk_spk(&a), 6_000, false, None)], open: vec![(0, counterparty)], input_labels: vec![String::new()], output_labels: vec![String::new()], created: vec![], open_sigs: vec![] };
            let note = AskNote { lib: [0x5a; 32], position: pos, counterparty, states: vec![vec![1, 2, 3]], part };
            Transaction::new(kpf_protocol::tx::TX_VERSION, vec![TransactionInput::new_with_compute_budget(op(spends), vec![], 0, 0)], vec![TransactionOutput { value: KAS as u64, script_public_key: kpf_protocol::tx::p2pk_spk(&a), covenant: None }], 0, SUBNETWORK_ID_NATIVE, 0, note.payload().expect("a payload"))
        };
        let (good, other_key, other_pos) = (mk(b, position, 2), mk(c, position, 3), mk(b, [0x78; 32], 4));
        let entries: Vec<Value> = [&good, &other_key, &other_pos].iter().map(|t| json!({ "outpoint": { "transactionId": t.id().to_string(), "index": 0 }, "utxoEntry": { "amount": KAS, "blockDaaScore": 7_000, "scriptPublicKey": kpf_protocol::tx::spk_hex(&kpf_protocol::tx::p2pk_spk(&a)) } })).collect();
        let mut node = crate::node::Node::new(IndexNode { lib: [0x5a; 32], listed: vec![], txs: [&good, &other_key, &other_pos].iter().map(|t| (7_000, (*t).clone())).collect(), base: vec![], utxos: json!({ "entries": entries }) });
        // (Two a round at the most, the newest first: the three carriers take two rounds.)
        let mut wrote = 0;
        for _ in 0..2 {
            wrote += asks_read(&dir, Network::Testnet10, &mut node, &[b], &[(a, position)]).expect("read");
        }
        assert_eq!(wrote, 1, "the carrier of B's position alone is written");
        let files: Vec<PathBuf> = std::fs::read_dir(&dir).expect("the folder").flatten().map(|f| f.path()).filter(|p| p.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.starts_with("exit-ask-"))).collect();
        assert_eq!(files.len(), 1, "{files:?}");
        let v = read_json(&files[0].display().to_string()).expect("the partial's file");
        assert_eq!(v["format"], crate::bilateral_cmds::BILATERAL_PARTIAL);
        assert_eq!((v["carrier"].as_str(), v["position"].as_str(), v["counterparty"].as_str()), (Some(good.id().to_string().as_str()), Some(to_hex(&position).as_str()), Some(to_hex(&b).as_str())));
        assert_eq!(v["coin"]["txid"].as_str(), Some(op(1).transaction_id.to_string().as_str()), "the partial's coin, A's");
        assert_eq!(v["next"]["txid"].as_str(), Some(good.id().to_string().as_str()), "the coin its carrier wrote");
        assert_eq!(v["carrier_spends"][0]["txid"].as_str(), Some(op(2).transaction_id.to_string().as_str()), "what its carrier spent");
        assert_eq!(asks_read(&dir, Network::Testnet10, &mut node, &[b], &[(a, position)]).expect("read"), 0, "nothing read again");
        let _ = std::fs::remove_dir_all(&dir);
    }
}

/// Whether a statement stated by the key `stater`, which the loop holds or watches (`me`), harms a side the loop also
/// holds or watches: the position's other side (keys `a` and `b`) is in `me` and the statement is not the loop's own
/// (its funder's). Such a statement is judged and disputed like a counterparty's (live run 37: a loop watching both
/// sides let one side's false close of the other stand).
pub(crate) fn guards_other(me: &[[u8; 32]], funder: [u8; 32], a: &[u8; 32], b: &[u8; 32], stater: &[u8; 32]) -> bool {
    if *stater == funder {
        return false;
    }
    let other = if stater == a {
        b
    } else if stater == b {
        a
    } else {
        return false;
    };
    other != stater && me.contains(other)
}

#[cfg(test)]
mod guards_other_tests {
    use super::guards_other;

    #[test]
    fn a_loop_watching_both_sides_judges_one_sides_statement_on_the_other() {
        let (a, b, f, x) = ([1u8; 32], [2u8; 32], [9u8; 32], [7u8; 32]);
        // Both sides watched: a statement of either is judged (live run 37).
        assert!(guards_other(&[a, b], f, &a, &b, &a));
        assert!(guards_other(&[a, b], f, &a, &b, &b));
        // One side watched: its own statement is its own, as before.
        assert!(!guards_other(&[a], f, &a, &b, &a));
        // The loop's funder stated it: the loop's own.
        assert!(!guards_other(&[a, b], a, &a, &b, &a));
        // A stater neither side's key: judged elsewhere (anyone's close), not here.
        assert!(!guards_other(&[a, b], f, &a, &b, &x));
    }
}

#[cfg(test)]
mod quiet_copy_tests {
    use super::*;
    use crate::node::{Node, Wire, WsTransport};
    use kaspa_consensus_core::tx::TransactionId;
    use kaspa_consensus_core::Hash;
    use std::collections::VecDeque;
    use std::time::Duration;

    /// A node that lists `listed` at every address asked and holds nothing waiting.
    struct Listing {
        listed: Vec<Value>,
        replies: VecDeque<String>,
    }

    impl Wire for Listing {
        fn send(&mut self, text: &str) -> Result<(), String> {
            let v: Value = serde_json::from_str(text).map_err(|x| x.to_string())?;
            let p = match v["method"].as_str().unwrap_or("") {
                "getUtxosByAddresses" => json!({ "entries": self.listed }),
                "getUtxosByCovenantIds" => crate::node::fake::under(&self.listed, &v["params"]),
                "getMempoolEntriesByAddresses" => json!({ "entries": [] }),
                m => json!({ "error": format!("the test's node answers no {m}") }),
            };
            self.replies.push_back(json!({"id": v["id"], "method": v["method"], "params": p}).to_string());
            Ok(())
        }
        fn recv(&mut self, _: Duration) -> Result<Option<String>, String> {
            Ok(self.replies.pop_front())
        }
    }

    fn op(n: u8) -> TransactionOutpoint {
        TransactionOutpoint { transaction_id: TransactionId::from_bytes([n; 32]), index: 1 }
    }

    /// Live run 54, its third finding, in the loop: the take's copy of `--scripts DIR` that the node no longer holds (a
    /// match spent it and wrote another) gives way to the copy the node holds, quiet, as with no `--scripts`; offline the
    /// folder's file serves as it stands.
    #[test]
    fn a_spent_copy_of_the_folder_gives_way_to_the_nodes() {
        let net = Network::Testnet10;
        let lib = [0x77u8; 32];
        let code = tb::code_of("KpfResTakeOption").expect("the take").to_vec();
        let dir = std::env::temp_dir().join(format!("kpf-bwatch-quiet-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("a folder");
        let stale = crate::files::ObjFile { op: op(1), amount: 20_000_000, daa: Some(100), covenant_id: Hash::from_bytes(lib), redeem: code.clone() };
        write_json(&dir.join("01010101-out1-script-KpfResTakeOption.json"), &stale.to_json(net)).expect("written");
        let spk = kpf_protocol::network::p2sh_address(&code, net);
        let live = json!({"address": spk, "outpoint": {"transactionId": op(2).transaction_id.to_string(), "index": 1}, "utxoEntry": {"amount": 20_200_000u64, "blockDaaScore": 200, "covenantId": Hash::from_bytes(lib).to_string(), "scriptPublicKey": kpf_protocol::tx::spk_hex(&kpf_protocol::bilateral_build::bilateral_script_spk("KpfResTakeOption").expect("its address"))}});
        let a = Args::parse(&["executor".to_string(), "run".to_string(), "--scripts".to_string(), dir.display().to_string()]).expect("args");
        let w = Watch::bare(&a, net, &dir, true);
        let mut node: N = Some(Node::new(WsTransport::with_wire(Box::new(Listing { listed: vec![live], replies: VecDeque::new() }), "ws://fake:1")));
        let c = quiet_copy(&w, &lib, "KpfResTakeOption", &mut node, 1_000, &[]).expect("a copy at the node");
        assert_eq!((c.op, c.daa), (op(2), 200), "the copy the node holds, not the folder's spent one");
        assert!(quiet_copy(&w, &lib, "KpfResTakeOption", &mut node, 210, &[]).is_none(), "the node's copy not quiet yet: none");
        let c = quiet_copy(&w, &lib, "KpfResTakeOption", &mut None, 1_000, &[]).expect("the folder's file offline");
        assert_eq!(c.op, op(1));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
