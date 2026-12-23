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
   **(m)**. 61 scripts stand in the place of the 20, and the library is of 132 names.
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

**Not run by any test**: `KpfBiStateTicketOption`, a ticket of a position of options. No builder makes one and no test
did before the split; its case was compared with the source by reading alone. Nothing here was run on a node.
