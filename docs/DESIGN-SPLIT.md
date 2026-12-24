# Design: one script a call, and a search shown instead of tried (23 December 2026)

Status: designed on paper, then built, from `main` at `ed365965` (the library of 91, decisions up to 265 of
`docs/DESIGN-STAKE-CAP.md`; 300 to 317 are `docs/DESIGN-PQ.md`'s). `docs/PRINCIPLES.md` holds over this page. It takes
up "What is next, by size" of `docs/SIZE-V23.md` and continues decisions 139 to 145 of `docs/DESIGN-OPTIONS.md`, "As
built, the library compiled for size". Nothing was run on a node. **The library is a new one** (every script's bytes, so
every address, changed) and one written before is not read; the committee's scripts are the same, byte for byte.

Marks on numbers: **(m)** measured by the compiler or the engine, with where; **(c)** computed here.

Words. A **source** is a file of `contracts/`; a **part** is a script compiled from some of its entries, or with one
value of its constant `CASE`. A source with parts is no script of a library itself. A **call** is one entry run by one
transaction.

## 0. The answer first

1. A transaction carries the whole script of each copy it spends, every entry and every branch of it. Of the library's
   91 scripts, 20 held entries or branches that no one transaction runs together, and three more an entry that few run
   **(m)**. 61 scripts stand in the place of the 20, and the library is of 132 names. *(Since
   docs/DESIGN-H3-H4.md 65 in the place of 22: two sources of tokens more, and two names gone elsewhere: 132 still.)*
2. The compiler was taken further first (section 2), because it makes every script smaller and costs no script: the
   library's 290,839 bytes were 260,500 with no source changed and 254,866 with three common phrases written shorter
   **(m)**.
3. The largest cut is not a split. The companion that answers a liquidation of a position of options (62,295 bytes for
   several legs, 17,110 for one) tries every cut the liquidation could have been; it now checks a proof of what the
   search finds, which the answer shows (section 5).
4. The genesis stays one transaction: 145 outputs at 13 KAS a copy where it was 101 at 9 KAS **(m)**. No object
   accepts more than it did (section 3).

## 1. What a split saves, measured before any script was touched

Bytes of script **(m)**: the source whole at `ed365965`, whole with the compiler of section 2, and the parts as built.
The one-leg futures path comes first, as most transactions are of it.

| Source | `ed365965` | Whole, new compiler | Parts, as built |
|---|---|---|---|
| `KpfOfferPlaceBilateral` | 6,520 | 4,968 | `KpfOfferPlaceOne` 438; `KpfOfferPlaceMany` 2,453; `KpfOfferReplaceNotes` 1,450; `KpfOfferCancelNote` 385; `KpfOfferRefundNote` 423 |
| `KpfOrderCancel` | 1,213 | 1,144 | `KpfOrderCancelOwner` 549; `KpfOrderCancelRefund` 620 |
| `KpfBiState` | 2,743 | 2,432 | `KpfBiStateWithdraw` 1,247; `KpfBiStateClose` 1,012; `KpfBiStateCut` 1,751; `KpfBiStateTicketClose` 1,474; `KpfBiStateTicketCut` 2,183 |
| `KpfStmtApply` | 1,279 | 1,003 | `KpfStmtApplyPaid` 735; `KpfStmtApplyVault` 1,025 |
| `KpfStmtDisputePoint` | 1,984 | 1,827 | `KpfStmtDisputeOpen` 478; `KpfStmtDisputeLapse` 702; `KpfStmtDisputeDismiss` 723 |
| `KpfBiStateBehind` | 3,137 | 2,911 | `KpfBiStateMarkBehind` 1,845; `KpfBiStateCloseBehind` 1,517; `KpfBiStateTicketMarkBehind` 2,257; `KpfBiStateTicketCloseBehind` 1,950 |
| `KpfBiStateLegsBehind` | 3,323 | 3,095 | `KpfBiStateMarkLegsBehind` 1,969; `KpfBiStateCloseLegsBehind` 1,521; `KpfBiStateTicketLegsBehind` 2,821 |
| `KpfBiApplyWithdrawLegsBehind` | 9,108 | 8,375 | `KpfBiApplyWithdrawTwoLegsBehind` 4,915; `KpfBiApplyWithdrawMoreLegsBehind` 7,573 |
| `KpfResApplyLeftBilateral` | 2,891 | 2,684 | `KpfResApplyLeftOneLeg` 2,386; `KpfResApplyLeftNoLeg` 1,169 |
| `KpfResApplyLeftManyBilateral` | 4,529 | 4,222 | `KpfResApplyLeftTwoLegs` 2,775; `KpfResApplyLeftMoreLegs` 4,227 |
| `KpfResApplyLeftFeeBilateral` | 5,280 | 4,904 | `KpfResApplyLeftFeeOneLeg` 2,526; `KpfResApplyLeftFeeLegs` 4,904 |
| `KpfResWithdrawBilateral` | 1,642 | 1,425 | `KpfResWithdrawOwner` 985; `KpfResWithdrawUncall` 471 |
| `KpfBiStateOption` | 2,781 | 2,446 | `KpfBiStateWithdrawOption` 1,748; `KpfBiStateCloseOption` 1,030; `KpfBiStateTicketOption` 2,291 |
| `KpfBiMergeOption` | 4,001 | 3,596 | `KpfBiMergeOptionTwo` 2,482; `KpfBiMergeOptionDrop` 1,166 |
| `KpfBiRiskOption` | 17,110 | 14,193 | `KpfBiRiskOptionPlain` 2,377; `KpfBiRiskOptionCut` 3,719; `KpfBiRiskOptionSearch` 4,549; `KpfBiRiskOptionAll` 12,821 |
| `KpfBiRiskOptionLegs` | 62,295 | 49,796 | `KpfBiRiskOptionLegsPlain` 10,741; `KpfBiRiskOptionLegsCut` 14,275; `KpfBiRiskOptionLegsSearch` 20,080; `KpfBiRiskOptionLegsAll` 48,857 |
| `KpfOrderMatchBehindOption` | 6,368 | 5,946 | `KpfOrderMatchHeldOption` 2,621; `KpfOrderMatchWrittenOption` 2,767 |
| `KpfBiStateOptionBehind` | 2,789 | 2,466 | `KpfBiStateChangeHeldOption` 2,105; `KpfBiStateCloseHeldOption` 1,500; `KpfBiStateMarkWrittenOption` 1,319; `KpfBiStateCloseWrittenOption` 1,514 |
| `KpfBiStateNoPrice` | 4,446 | 4,098 | `KpfBiStateNoPriceOne` 1,699; `KpfBiStateNoPriceLegs` 4,085 |
| `KpfBiStateNoPriceBehind` | 3,509 | 3,257 | `KpfBiStateNoPriceOneBehind` 1,833; `KpfBiStateNoPriceLegsBehind` 3,244 |
| `KpfOrderEndBehind` | new | new | `KpfOrderEndFirmBehind` 723; `KpfOrderEndFirmOption` 731 |

What each saves a transaction is the difference between the source and the part it runs, and nothing else moves: a part
takes the source's arguments, in the source's order.

Ranked by the bytes saved on a transaction that a trade of one leg or two runs, by script added **(c)**:

| Split | Saved a transaction | Scripts more | Transactions that run it |
|---|---|---|---|
| the companions, by what the statement asks | 1,600 to 41,500 | 6 | every answer of an option statement's end |
| the match of a series' book by the side behind, its ends out | 3,300 | 3 | every option match naming a reserve |
| a note's placement, cancel, refund | 2,500 to 4,600 | 4 | every ticket and offered side |
| the statement by kind, both margins | 700 to 1,700 | 4 | every withdrawal, close, liquidation, ticket |
| the statement of one side behind by kind | 1,000 to 1,600 | 3 | the same behind a reserve |
| the ends of a match behind, their own script | 640 | 1 | every match beside a take |
| the statement of options by kind | 500 to 1,750 | 2 + 3 | every option statement |
| a dispute apart from its lapse and dismissal | 1,300 | 2 | every dispute |
| a note's application by the legs it has | 300 to 2,750 | 3 | every close behind a reserve |
| the apply of a mark's give-back, one script for three | 440 to 1,000 | 1 | every mark applied |
| a leg gone, a merge of options apart from the drop | 1,100 to 2,400 | 1 | merges of options |
| a statement of no price by one leg or several | 1,400 to 2,400 | 2 | the committee silent |
| a reserve's withdrawal apart from its bringing back | 440 | 1 | every withdrawal from a reserve |
| an order's cancel apart from its refund | 520 to 600 | 1 | every order ended |
| the apply apart from one that writes a vault's note | 270 | 1 | every statement applied |

## 2. The compiler, before any split

`vendor/silverscript/UPSTREAM.md`, change 6 (`optimize_size` alone, so no committee script moves). Each rewrite leaves
the same stacks and fails on the same inputs: `if` of a constant is the branch taken, a loop's index is known in each
turn, arithmetic of constants is done (several passes), short forms where the engine has an opcode (`WITHIN`, `MIN`,
`MAX`, `ABS`, `BOOLOR`), a value's last read in a block moves it, a number argument that every path reads as a number is
not checked twice for its length. Three phrases of the sources, some 80 scripts each, are written shorter with the same
meaning: the three equal places of `who`, `release`'s place read, and a range the engine itself refuses.

## 3. What a split costs

**What an object accepts (nothing more).** `KpfObject` lets any input under the library's id that names it spend it,
so a script is admitted by standing in the library's genesis, and by nothing an object holds. So the library's list is
what must not grow in meaning. Each part accepts the calls of its source that its case admits: the source's checks are
all in it, or are decided by the constant, and a `require` of the case is added. The union of the parts is what the
source accepted, and any two copies could already stand in one transaction. Where one script now does what two did
together (the firm end, below), the other is still there and is asked to stand beside it. `bilateral_lib_check` holds
a library's genesis to all 132 names and nothing else, as before: a source's own bytes would be refused.

**The genesis.** A block takes 500,000 grams of storage mass; an output of v sompi is 4 x 10^12 / v of them. 132
names, a second `KpfPriceCite`, a second copy of the two scripts a match behind a reserve runs and three more of each
of the three a watch must never lack are 144 outputs, 145 with the change's **(c)**: 13 KAS a copy, 446,000 grams of
450,000 the tool allows itself. So one transaction still writes the library, and 1,872 KAS stand in it (900 before),
which its copies hold and give back to nobody, as before. Two transactions were looked at and refused: the covenant id
is the hash of the outputs of one transaction, so the second half could only be written by a script of the first that
lets somebody add scripts, which is the one thing a library's readers must be able to rule out. The room left at
450,000 grams is 15 KAS a copy for 168 outputs, and 20 KAS for 225.

**The copies.** A copy is spent and written again by each use, so one is one use a block at the least. Split, the uses
of a source no longer wait for each other: a dispute's copy was also the lapse's and the dismissal's, which anyone
could hold with a cheap transaction. Four copies are kept of what a watch must send in time, now `KpfStmtDisputeOpen`,
`KpfBiStateClose` and `KpfBiStateCut` (a whole liquidation and a step), and `library create` writes three more after
the genesis of each script a ticket or a statement behind a reserve runs, and of a side's own withdrawal (21 scripts,
where it was seven). A copy holds what the one it is of holds, so those stand for 819 KAS more, 2,691 KAS in all
**(c)**, where it was 1,089: what the split costs whoever writes the library, once.

**The stack.** 244 items is the engine's bound; no part is deeper than its source was, and the deepest of all is
the companion of several legs, 79 **(m)**, the engine's suites.

**The readers.** A reader (the watch, the registry's folder, the Indexer) told a spend by the script's name and read
its arguments by their places. Every part of a source has the source's entry and arguments, so a reader is given the
source's name for each of them (`split::whole_of`) and is unchanged; what the loops walk, count and look for at the
node is every part.

## 4. What was looked at and refused, with the number

| Refused | Bytes | Why |
|---|---|---|
| a match, a take and an answer without a holding fee's arithmetic | 130 to 155 a match, 85 a take | two scripts more each for one part in twenty; the terms say the fee, so a taker would have to pick by the book |
| the match by which side is behind (A, B, both) | 220 to 320 | the firm end asks for a match's copy, and would have to know all three |
| the match without the ranges and the terms it checks again | 306 and 101 | the reserve's placement checks them; kept, as nothing proves that an order can only come from there |
| `KpfStmtHold` by its three entries | 850 to 1,500 | a freeze, a void and a thaw are of a statement a committee lied on: rare |
| `KpfLibCopy` by its two forms | 200 | rare |
| the answers by the statement's kind | about 1,000 of 2,680 | a disputed statement alone runs one |
| the apply of a mark by one side behind or both | 138 | |
| a ticket's placement of three, its replacement of two | 1,037 and 700 | one script for each number of tickets, for what is one transaction a position |
| arguments another input already shows | about 280 a match beside a take, 560 an option's answer | not a split: the take would read the match's signature script. **Not done; the next cut by size** |

## 5. The search shown

A whole liquidation of an option position is right only where no cut of one leg restores the side. The companion tried
14 cuts of a leg (its corners and what stands beside them, in 12 turns), and of a position of several legs 18 a leg:
the largest part of its bytes was that search, written out once a leg.

What a cut of c units leaves short is `max(0, x, y) + max(0, e) + fee - due`, where x and y are the losses of the
leg's group at its two ends, e the part of the line the pot cannot pay and `fee = min(most, max(0.1 KAS, g))`. Each of
x, y, e and g runs on a line in c but for the rounding of a few quotients. So the answer shows one of two things, and
the script checks it:

- **some cut restores**: the leg, the corner and the place beside it. The script computes that one cut and holds it to
  restore. Only the cuts the search tried can be named, so it says yes only where the search did.
- **no cut does**: four weights a leg, each of nothing to one, the first two together no more than one. For any such
  weights `p0 x + p1 y + p2 e + p3 (g - 0.1 KAS) + 0.1 KAS - due` is no more than what is left short, and it is a line
  in c. The script computes it at a cut of one unit and of all but one. Above 32 sompi at both, it is above the rounding
  at every cut between, and so no cut restores. The weights that show it, where any do, are the dual of a convex least
  (`kpf_protocol::option_search`).

A position where neither can be shown (a cut that restores within some sompi, or a line within the 32) is answered by
the script that tries them all, which stays in the library (`KpfBiRiskOptionAll`, `KpfBiRiskOptionLegsAll`). So the
verdict of a statement is the one it was in every case, and an answerer that shows a false proof is refused.

A withdrawal, a cut and a close at the day run no search at all, and are parts of their own (`...Plain`, `...Cut`).

## 6. Decisions

266. **One script a call, for the sources of section 1** and no others (section 4). Every entry keeps its arguments
     and its checks. Parts of one source are compiled from the one file, by entry or by the constant `CASE`, so a
     check is written once.
267. **A part refuses what another part takes** (`require` of the case, or no such entry), so that a reader may tell
     the call by the script and so that a builder that picks the wrong copy is told so and not paid.
268. **The firm end of an order naming a reserve is its own script** (`KpfOrderEndBehind`, parts
     `KpfOrderEndFirmBehind` and `KpfOrderEndFirmOption`). It was an entry of the match, because the rule asks that a
     copy of the match and of the take stood 40 DAA unspent. That copy is now beside it, read by a new entry `stand`
     of the match, which takes one number, does nothing but write its copy again, and names no object. A match is 877
     and 3,325 bytes shorter, an end some 350 longer.
269. The option's firm end holds the take's copy and its output to the library's id, as the futures' did: the one
     check that is stricter than before.
270. **The end of a holder's order of a series** (no reserve shown, no wait) is `KpfOrderEndHeldOption`, of the shared
     entries.
271. **A mark's give-back is one script for the three forms** (`KpfBiGiveBackBehind`): it reads nothing of the legs,
     so it takes the fixed part's hash and the hash of what was said. The option's script asked two things more of the
     statement (kind 2, one entry): every mark `KpfBiStateMarkWrittenOption` states has both, and no other script
     states one on a position of options.
272. **The companions check a proof** (section 5), and the option ends hold the addresses of the companions' parts
     that may stand beside them.
273. **The apply of a vault's note** is apart from the apply that pays keys alone; the branch of kinds 8 and 13 (which
     no live script states) stays where a note may stand.
274. **The library is of 132 names, in one genesis, at 13 KAS a copy**; a library of any other list is refused, one
     written before among them, and the tool holds no list of an older one.
275. **A command given `--script` for a source** takes a list of files, `FILE,FILE,...`, one of each part it may run,
     and knows each by its own bytes. With a node it finds the copy itself, as before.

## 7. As built

Sources: `contracts/`; parts: `contracts/artifacts/split/` (`cargo run -p kpf-artifacts -- write`); names, cases and the
choice of a part: `crates/kpf-protocol/src/split.rs`.

**Sizes.** The library's 91 scripts were 290,839 bytes and its 132 are 335,964, the companions' eight 117,419 of them;
what matters is what a transaction carries. `docs/SIZE-V23.md`, "After: one script a call", has the 29 typical
transactions before and after: a position of one futures leg with both margins in it is closed by 2,684 bytes (4,438),
a ticket placed by 1,460 (7,565), a match beside a take is 8,582 (9,816), an option's 8,265 (12,195), an option's end
answered beside the companion 7,570 (22,605). An end of a position of five option legs is answered in 17,043 bytes
(68,900), and a whole liquidation of it, its search shown, in 26,035 (68,393).

**The genesis**: 12,794 bytes, 443,017 grams of storage mass at 13 KAS a copy.

**Tests.** The suites of the engine, the model and the command line hold what they held: every refusal and every payment
they pin is as it was, with the scripts' bytes, their stacks and the fees that follow from them moved; but the tests that
a library written before is still read are gone with that reading (decision 274). New:

- every transaction that 22 suites accept is held to decision 267: the copy each call spends is made a copy of each
  other part of its source, the whole signed anew and the script run (`OBuilt::refused_by_other_parts`). 56 of the 59
  parts ran so, and every one refused what the others took;
- `auditO2_merge::the_search_shown_is_the_search_tried`: 1,400 random liquidations of one to five legs, most near the
  line: the companion that checks a proof and the one that tries every cut take the same `found` and refuse the other;
  5 of them were left to the second; 4,984 cuts that do not restore, named as if they did, and 2,316 random weights
  where one does were refused. The other two parts not in the count above, the two that try every cut, ran here;
- `split_engine.rs`: `stand` opens no object, whatever is pushed before its number or in its place; every script of
  the library begins as `KpfLibCopy` asks, has its `release`, its own bytes, and its source's entry and arguments; the
  check of a genesis refuses a library without any one of the 132 (`either_engine::the_library_of_the_live_forms`).

**Not run by any test before review SP (below)**: `KpfBiStateTicketOption`, a ticket of a position of options. No builder makes one and no test
did before the split; its case was compared with the source by reading alone. Nothing here was run on a node.

## Review SP: one script a call (24 December 2026; one reviewer, at the engine; SP-1 to SP-3)

Read: the scripts before this page, each source of section 1 against what it was before `f4a93aa8`; the compiler is
taken as correct, and the struck committee's scripts are left to another review. No script was changed. Tests:
`crates/kpf-protocol/tests/auditSP_split.rs` (eight, each what holds today). Numbers: (m) by the engine there, (c)
computed.

**No transaction was found that takes a coin or changes a position where the scripts before the split refused it, and
no state that ends in no script.** One thing the split opened: matches behind a reserve are held away for less.

| | Severity | What | Reproduced | Attacker's cost | Loss |
|---|---|---|---|---|---|
| **SP-1** | **medium** (new with the split) | **`stand` spends a copy of the match at any age.** A match of a side behind a reserve asks its copy to have stood 20 DAA, and the firm end asks 40, so that a jam of the copies always leaves the takers 20 DAA before the end (review IR10-1). `stand` asks nothing: no order, no reserve, no age. Spent every 19 DAA, no copy ever serves a match | yes, engine: both copies held through the open minute, every match refused, by 64 spends | **0.0085 KAS a spend, 0.54 KAS the open minute** (m), about 32 KAS an hour for a library's two copies, and 16 for the option's match, of which a genesis writes one (c). Before: 0.021 a spend by matches of one's own (m; 0.026 in the exposure page), each with an order rested a minute and a quiet reserve, or 0.011 and 13 KAS put away by `KpfLibCopy` | no coin. No side behind a reserve is matched in the whole library while it lasts, and no such order is ended by its owner. A reserve's owner whose price went stale holds its takers off for 0.54 KAS a minute, waiting for the price to come back; the end still leaves them 20 DAA |
| **SP-2** | low (as before the split) | **A ticket closes every leg of a position of options.** `KpfBiState` takes a ticket's close of a position of one leg alone; `KpfBiStateOption` never asked it, and its part does not. A stop placed on a futures position lives after a merge nobody signs with a position of options, and once the options are at their day anyone closes the whole through it: the end answers RIGHT | yes, engine: a stop of leg 1 closes a call at its day and leg 3, applied | the bond, returned, and the ticket's fee earned | no coin at the price stated: legs the ticket never named are closed, and the fee is paid. The other side can close the whole from the day itself. Before the day such a close is WRONG at the option's row |
| **SP-3** | low (as before the split; suspected) | **An answer waits on one copy.** A companion runs beside nothing: anybody spends its copy with a position it made up. Each of the eight has one copy in the genesis, and `library create` writes no more. Who keeps the copy busy for a dispute period (600 DAA) may let a right liquidation lapse | the companion alone runs, engine; the race for a block was not run | every block of the minute: some 600 spends, about 5 KAS for the part that checks a proof (c); less than when it was 17,110 bytes | both bonds go back and the position stands: a liquidation a minute later |

**The smallest fixes, none made.**

| | Fix | What it costs |
|---|---|---|
| SP-1 | `stand` asks what the end asks: `require(tx.daa >= OpTxInputDaaScore(this.activeInputIndex) + QUIET + QUIET);` in `KpfOrderMatchBehind` and `KpfOrderMatchBehindOption`. A spend by `stand` then always leaves 20 DAA in which a match lands | one line in two scripts, some ten bytes each (c), and so new addresses of the two matches and the two firm ends, and a new library. The firm end loses nothing: its lock time is already past that. Beside it, two copies of `KpfOrderMatchWrittenOption` and `KpfResTakeOption` in `RACE_COPIES`: 26 KAS, and the room of the genesis |
| SP-2 | `KpfBiStateOption`, case `TICKET`: a close through a ticket whose leg is of 111 bytes only on a position of one leg | one line, one script |
| SP-3 | the eight companions, or the four of one leg, among the scripts of which `library create` writes three copies more | 39 KAS a name, no script |

**`KpfBiStateTicketOption`, never run before.** It is reachable today, by anybody and with no builder:
`KpfOfferPlaceOne` places a note without reading what it is of, positions of options stand under the same id, and
`KpfBiMergeOption` keeps the ticket of the position whose time is later. A note opens only the side whose key placed
it, so nobody makes a ticket on another's side. Built and run (m): a close at the day and a part of a futures leg
before it, each answered RIGHT at its end, the close applied and its stater paid; a close before the day answered WRONG
at the option's row. Refused: a price short of the level, another key's note of the same words, a fee not the note's, a
note written again a sompi short, a level or an earlier time on an option's leg, a part through a stop that keeps
nothing, and the same call in either other part. It is safe but for SP-2. The loop reads such a statement as any other
(by reading).

**What held.**

- **Every place of every script.** An input a script names and does not check could be spent by anybody. Each entry
  that names an object holds all three places, in each case of each source (by reading); a ticket's part asks the note
  to be another input and the others ask that there is none.
- **The cases.** Of each source, what a case leaves out another case refuses or takes with the source's checks: no
  statement falls to a part that checks less, and none to no part (by reading; the authors' test runs 56 of the 59
  against each other, and the ticket of options is run here).
- **Names** (m, `sp_who_names_whom`): the whole list of addresses the 132 scripts hold of one another is what the
  sources mean. The ends of a close hold the companion's plain, proof and search parts, the ends of a withdrawal the
  plain and the cut; no end takes a part that says less than it reads: a step's cut is refused by the plain part.
- **The firm end.** It is refused with any other input in the match's place (m). A match and an end of one order in one
  transaction ask the reserve written both changed and unchanged, and two ends of one registry ask two different counts
  of its objects (by reading). `stand` opens no object.
- **The take's output under the library's id**, which the option's end now asks, closes a hole: before, one output of
  the end's transaction could have carried the library's id with a script of the sender's (by reading).
- **The give-back and two entries** (m): the claim holds. Four parts state on a position of options of 249 bytes, and
  each refuses a mark of two entries, of kind 3, and of both; `KpfBiStateNoPriceOptionBehind` writes flag 0. Were there
  such an object, the give-back would write the position again whole: nothing is lost by not asking.
- **The proof** (m): 150 positions of one to three legs, from one unit to 2,000 and at prices from nearly nothing up, at
  the sompi where the search's answer turns and up to 40 about it: 1,068 points, 17,714 false proofs (every corner and
  place; weights of nothing, of all, of halves, and those of the position some sompi away) refused, and another time than
  the statement's. The rounding of the numbers comes to some 22 sompi at the most (c), below the 32. A position of one
  unit, or ended, needs no weight and is not restored, as in the search.
- **What is left to the search is answered**: five option legs in 54,749 bytes, compute mass 61,239 and storage 16,363
  (m). Its transient mass, 218,996, is past the 100,000 the tool holds other answers to; the node's own limit is a
  block's 1,000,000, and live run 49 saw 157,822 relayed.
- **The genesis** (m): each of the 61 new scripts left out with another in its place, or written once more, is refused;
  a source's name is no script.
- **The pinned files** are a fresh compile of the sources.

**Not covered.** The compiler and its rewrites. The struck committee's scripts. A node: the jam of SP-1 against real
latency, the race of SP-3, whether a transaction of 219,000 transient mass passes every node. The command line and the
loops beyond the reading of an option's statement; how they choose among copies under SP-1. Scripts the split changed
only in the three shorter phrases were compared, not reviewed again. The proof on several markets and on five legs is
the authors' test, not this one.

## The corrections of review SP (24 December 2026; decisions 276 to 282)

Each finding was run first and held as written. SP-2's fix is another than the review's, and closing it showed a fourth
finding, SP-4, higher than the three. The library is a new one. Nothing was run on a node.

| | What closes it | Test (`auditSP_split.rs`) |
|---|---|---|
| **SP-1** | `stand` asks its copy to have stood 40 DAA (276) | `sp1_a_stand_leaves_the_matches_their_window` |
| **SP-2** | a ticket on a position of several legs takes its own leg out, or parts it; it closes only a position of one leg (277), and has its builder and its command (278) | `sp2_a_ticket_on_a_position_of_options`, `sp2_a_ticket_of_an_option_leg`, `sp2_a_merge_and_a_ticket_on_both_forms`; `options_merge_cli.rs` |
| **SP-3** | a companion runs only beside the answer that names it (280); no more copies are written | `sp3_a_companion_runs_beside_its_answer` |
| **SP-4** | no part cuts an ended option (279) | `sp4_no_part_cuts_an_ended_option` |
| **SP-5** | a citation runs only beside the answer that names it (281) | `auditIR1311_price_band.rs`, `sp5_...` |

**SP-4, high, in every library that holds `KpfBiStateOption`.** On a position of options with another leg, either side's
key could state, from the option's day, a part of the ended option. The option counts in no notional then, but its cut
units were worth their notional, by which the asks and the base of every bond were scaled. With more of them than the
notional of the legs that stay, the base came out below nothing (15 KAS to -10, or to -30: m), the end finding nothing
wrong, and `KpfBiStateOption` asks a base of nothing or more: **no close, no liquidation and no withdrawal of either
side is taken from then on**, and the coins of both wait for a close both sign, which that script takes (m: it reads no base). Its price was a bond, returned. With
fewer units both asks fell for units that carried nothing. Run at the engine on the library before, applied, and both
sides' closes of what stayed refused.

276. **`stand` asks 40 DAA, twice the quiet**, as the firm end beside it asks of the same copy, so the end waits for
     nothing more. No other act of a copy is changed: a match asks its 20, `KpfLibCopy` copies a script at any age, and
     the tool and the loop run `stand` only in the firm end, whose lock time they set past 40 already.
277. **A ticket is of its leg on a position of options too**, as decision 2.3 of `docs/DESIGN-LEG-OUT.md` has it of
     futures: of several legs, a level that keeps nothing and the ticket's time take the ticket's leg out whole, its fee
     the amount; the position closes only where that leg is its one leg. The review's fix, a refusal alone, would leave a
     stop that keeps nothing dead for as long as somebody's merge stands. The leg out is a withdrawal that names its leg
     at 16..24, as on futures: `KpfBiStateOption` states it through a ticket alone, `KpfBiAnswerWithdrawOption` answers it,
     the companion of several legs reads it as a cut of all the leg's units, and the row answers already passed a leg
     that leaves by. An option's leg leaves so from its day, where its ticket's time is: it counts in no notional, so
     nothing is scaled for it and nothing paid to the other side beside. Out before its day it is WRONG at its row.
278. **`position exit` of an option position** places a ticket, executes one (anyone, `--execute --ticket`) and cancels
     one, for both margins in the position. A ticket placed on a futures position is executed by its own file after a
     merge with options. The loop's part is decision 282.
279. **No part cuts an option.** At its row a part that cuts one is WRONG after its day as before it, and
     `KpfBiStateOption` refuses any cut worth more than the notional of the last row, so that nobody need dispute the one
     that writes a base below nothing.
280. **A companion runs beside its answer.** It asks that the library has two inputs in the transaction and that the other
     names it at its second place, as the ends do. This rather than copies: 29 bytes in each script where three copies
     more of eight are 312 KAS a library; and a spend then costs a statement of the spender's own, its bond, a dispute and an
     answer, where with four copies it would cost four cheap spends a block.

**What stalling the matches still costs.** Whoever stands both copies as often as it may holds each match back 20 DAA of
every 40: 0.27 KAS the open minute (m; 0.54 before, for all of it), and no take is lost by it. Three other ways to keep a take waiting stand as
they did:

- **Matches of one's own** on every copy, each at 20 DAA: 0.021 KAS a spend and an order rested a minute behind a quiet
  reserve for each, some 75 KAS an hour for two copies (c), in a race with every honest match at the same DAA.
- **The reserve's own output**, which its owner spends at any age (`KpfBackedDeposit`, 0.2 KAS or more each time;
  `KpfResWithdrawOwner` takes them back while the reserve owes nothing): the owner alone holds the takers of its own order
  off, for the fees. It is review IR9-1's, known and not closed: the order is not ended by it, and the end leaves the
  takers 20 DAA. SP-1's loss "the owner waits for its price to come back" is so narrowed to the reserve, not gone.
- `KpfLibCopy` spends a copy at any age and writes one more, 13 KAS put away, which must be held too: it cannot be kept
  up. `KpfFeeSweep` moves 0.2 KAS or more, given away.

**The other scripts, looked at for the same**: "Decisions 281 and 282" below, with a table of the 132.

**A merge can still end a ticket**, of options exactly as of futures: a side takes the time and the birth of the position
whose time is later, so a ticket on the other is dead (`sp2_a_merge_and_a_ticket_on_both_forms`). It never closes anything
then, and its coins go back to its owner; but a stop is lost by a merge nobody of that side signed. The loop
places it again at the market's levels, of options too (decision 282).

**Tests.** The whole workspace after the last change of code: 226 suites 1873 passed 0 failed 0 ignored.

**Bytes** (m). The library's 132 scripts are 336,816 bytes (335,964 before the review), still 13 KAS a copy in one genesis, 2,691 KAS in all.

| Script | Before | After |
|---|---|---|
| `KpfPriceCite` | 2,033 | 2,074 |
| `KpfOrderMatchBehind` | 2,811 | 2,830 |
| `KpfOrderMatchWrittenOption` | 2,767 | 2,786 |
| `KpfBiStateTicketOption` | 2,291 | 2,425 |
| `KpfBiStateWithdrawOption` | 1,748 | 1,749 |
| `KpfBiAnswerRowOption` | 1,865 | 1,883 |
| `KpfBiAnswerWithdrawOption`, `KpfBiAnswerWithdrawOptionLegs` | 2,463 | 2,593 |
| `KpfBiRiskOption...`: `Plain`, `Cut`, `Search`, `All` | 2,377; 3,719; 4,549; 12,821 | 29 more each |
| `KpfBiRiskOptionLegs...`: the same four | 10,741; 14,275; 20,080; 48,857 | 61 more each |

The two firm ends and the three option ends that answer a close, or a mark behind a reserve, keep their length and hold
new addresses. The deepest stack stays 79. The transactions that moved: `docs/SIZE-V23.md`, "After review SP".


### Decisions 281 and 282 (the same day, before the library was made)

281. **A citation runs beside its answer** (SP-5, low, as old as the citation). `KpfPriceCite` proved a note of the chain
     and asked for nothing beside it, so anybody spent a copy of it for 0.0091 KAS (3,566 bytes: m), and an answer built
     on that copy was a double spend. A genesis writes two copies: held each block of a price point's wait, 1,800 DAA,
     the two cost some 33 KAS (c), and a statement whose price is right, or a lie, lapses with both bonds back. It now
     takes two numbers more, the input that is its answer and the place, 2 or 3, at which that names it, and holds both:
     41 bytes. Not the companions' own line: a position of two legs of the default library is answered beside two
     citations. The command `price cite`, a citation alone, is gone. Test:
     `auditIR1311_price_band::sp5_a_citation_runs_beside_its_answer`.
282. **The loop keeps, places and executes the tickets of an option position** (job exits). It had two faults there that
     no reading of the scripts showed: it called a futures stop dead once a merge made its position one of options, and
     **spent it at once**; and it could not read a statement stated through a ticket of such a position from the chain,
     since the ticket written again beside it was "not rebuilt". Both are closed. A futures leg of a side of the loop's
     keys with no ticket, after a merge that gave the side a later time too, is given one at the market's levels, as on
     futures. Any key's ticket whose level or time has come is executed: every leg at its market's reading of one grid
     time, an ended option at its day note's price (waited for where the folder has none), another key's within
     `--exit-bonds` and by a key of no side. The participant's own is executed at the ticket's line and not at the level:
     no statement of its own takes one leg out of such a position. An option's leg is given none: the loop settles it at
     its day. Tests: `options_loop_cli::the_loop_executes_keeps_and_places_tickets_on_an_option_position`.

**What of the 132 can be spent by whom, and what a stall costs** (every entry that names no object, listed and read;
the rest by the object each asks, not read again line by line; prices (m) where measured). To
stall a script is to spend each of its copies in every block.

| Scripts | What a spend needs | Price of a spend |
|---|---|---|
| `KpfPriceCite`, the eight companions | an answer that names it | that answer's, below: closed |
| `KpfOrderMatchBehind`, `KpfOrderMatchWrittenOption`, by `stand` | nothing, once in 40 DAA | 0.0085 (m); each match keeps 20 DAA of every 40 |
| **`KpfPriceWrite`**, one copy | prices of one time signed by a quorum; any such prices, old or new, by anybody, whose table still stands | 0.0142 (m), and 0.2 KAS of the note, which its writer takes back. **Open**: a disputed price waits for its note to be written, unless one of its time stands. It holds the committee's table too, which any attest does |
| `KpfLibCopy`; `KpfFeeSweep`, `KpfFeePay` | nothing, or 0.2 KAS gathered | no answer, apply or match runs them; a copy made is one more to stall |
| the answers (ends, rows, prices), the lapse, the dismissal | a disputed statement of the spender's own | a statement, a dispute and its answer, some 0.03 to 0.05 KAS (c) and two bonds held; one use a dispute |
| `KpfStmtDisputeOpen` (four copies) | a statement in its time | the statement's; one use each |
| the applies, `KpfStmtVoid`, `KpfStmtHold` | a statement that stood, is late, or stands again | a statement and its bond, one use each |
| `KpfResTakeLeg`, `KpfResTakeOption`, the matches | two orders of the spender's own; behind a reserve one rested a minute, the reserve quiet | 0.021 behind (m); without a reserve some 0.02 with its two orders placed (c) |
| the firm ends | an order of the spender's own that stood two minutes | an order each |
| the states, placements, additions, hand-overs, merges, nets | an object of the spender's own | no answer, apply or match runs them; a stop or a liquidation waits for one of four copies of its state |

So a script an answer, an apply or a match needs is spent either beside its own object, a fresh one each time, or is
`KpfPriceWrite`. That one cannot be tied to a dispute: members' prices are written before one too, and it names no
object. `library copy --copy KpfPriceWrite` is its remedy. Beside the library, the committee's **day note** is spent by
anybody alone (`read` writes it again), and an answer of an ended option's price, and a drop, wait on it: its own `copy`
writes one more for 1 KAS put away, by anybody.

**Tests**, after the last change of code of 281 and 282: 227 suites 1876 passed 0 failed 5 ignored
(the ignored are the five of `docs/REVIEW-COMPILER-6.md`).

### The compiler's review, before the library was made (24 December 2026)

Finding 3 of `docs/REVIEW-COMPILER-6.md` is closed and the scripts are pinned anew, no source changed: the library's 132
scripts are 336,887 bytes (336,816 before), nine of them longer: `KpfBiStateTicketCut` 2,202, `KpfBiStateTicketLegsBehind`
2,825, `KpfBiStateTicketOption` 2,434, `KpfBiStateWithdraw` 1,254, `KpfBiStateWithdrawOption` 1,753, `KpfStmtApplyPaid`
741, `KpfStmtApplyVault` 1,033, `KpfBiRiskOptionSearch` 4,580 and `KpfLibCopy` 814. The two option ends that answer a
close (`KpfBiAnswerCloseOption`, `KpfBiAnswerCloseOptionBehind`) keep their length and hold the companion's new address.
The numbers above are of the days they were written.
**Tests**: the whole workspace on the pinned version: 227 suites 1882 passed 0 failed 0 ignored.
