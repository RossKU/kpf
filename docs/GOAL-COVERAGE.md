# The goal against the contracts

`docs/GOAL.md` and `docs/PRINCIPLES.md`, line by line, against `contracts/*.sil` and the tool's source at `1566af1e`
(24 December 2026). Read on paper: nothing was compiled or run for it. Bytes marked (e) are estimates.

**183**: both margins in the position. **249-1**: one side behind its own reserve. **249-2**: both sides behind.
**Script / Command / Engine / Node**: a script path; a command or a loop's job; a test at the engine; a run on testnet-10
(`docs/LIVE-N.md`). `H1` to `H22` are the holes, in "The holes". Every run cited is of an earlier library (55 to 91
names). No run of the library of 132 names, and nothing of live run 61, is recorded in `docs/` yet.

## The answer

1. Futures give all five rows in the main path, with the holding fee or without.
2. Options and tokens enter, are counted, are liquidated and end. They do not leave by a sale at the command line: an
   option's side stays until its day (H1), and two people cannot sign a token deposit (H2).
3. Six things are worth building now. Four are the tool's alone. Two need scripts, so the next library.
4. A reserve does not give rows 1, 4 and 5 as `GOAL.md` says it does ("Sentences that contradict").

## What a user should get

| Row, as amended | Script | Command | Engine | Node | Holes |
|---|---|---|---|---|---|
| 1. One risk number, within a position | futures yes; options with futures on 183; a token counts for its side | yes; the loop merges 183 alone | yes | 35, 38, 49 to 51 | H5, H9, H12, H13, H14, H18 |
| 1. A market at a time, by few positions | `KpfBiOut`: 183, one leg, no fee | `position out`, job `sort` | yes | 51 | H10 |
| 1. Behind a reserve | futures netted by market; an option's row apart; no token | yes | yes | 37, 53 | H18, H19 |
| 2. Entering | one book, every cell of futures; options but both behind | yes | yes | 37, 53 | H15 |
| 2. Leaving | futures yes; options and tokens in part | futures yes | in part | 34, 36, 41 | **H1, H2, H3** |
| 3. One price, as amended | statement, citation, note | yes | yes | 37, 39, 44 | none |
| 4. Gains usable, 183 | withdrawal by a statement: futures, options, token | yes | yes | 35, 41, 49 | none |
| 4. Gains usable, 249 | a mark: futures, a written option's holder; not a token position | yes | yes | 38, 53 | H7, H17, H20 |
| 5. Default in steps | futures and options yes; a token position is liquidated whole | yes, where `liquidate` is named | yes | 38, 44 | **H4**, H6 |

## The form on Kaspa

| Service | Built as written? | Holes |
|---|---|---|
| One position, one risk number | yes: one to six futures legs, or two to five with options | H9, H12, H13 |
| Any counterparty | futures on 183 yes; on 249 a leaver behind needs the staying side's signature | H1, H2, H3 |
| A leg moves between positions | in part: the middle of two positions of one leg goes out; no leg of several moves | H10 |
| One price | yes, as amended: the signed price is read where a statement is disputed | none |
| Gains are usable | yes but for tokens on 249 | H7 |
| Spot as margin | the discount yes; "a spot purchase and a futures sale in one transaction" **no** | H2, H8, H14 |
| Default in steps | another form: the other side's key cuts a leg and the units end; nothing is handed to a liquidator | H4, H21 |
| One bond behind many positions | a reserve backs many positions and is spent at each take, mark and end; the capital saving is deferred | deferred |

## Order of work, not goals, principles

| Line | State |
|---|---|
| Work 1, one bond | deferred by the founder's decision |
| Work 2, gains and steps | built; tokens in part (H4, H7) |
| Work 3, more legs | built on 183 and 249-1; 249-2 holds, nets and ends them without marks (H17) |
| Work 4, spot tokens | built as margin; not entered by two people at the command line (H2), nor by an order (H8) |
| Work 5, options | built on 183 and 249-1; not sold before the day at the command line (H1); not 249-2 (H15) |
| Not goals: funding rate, insurance fund, shared pool, admin key, a middle by role | none found in the scripts or the tool. Shared by all: the library's copies and the anchors, which are replicated, and one copy of `KpfPriceWrite` (`DESIGN-SPLIT.md`, decision 282) |
| Principles 1, 2, 4, 5, 6 | hold: no script names a fourth party, a kind of counterparty or a size; a fee is one signed number |
| Principle 3, two switches | holds for futures in every combination; options and tokens are not in every one (matrix) |
| Principle 7, one entrance | holds for futures (`buy`, `sell`, `order place`, with `--reserve` and `--fee-bps`) and for options (`--series`); a token has none (H8) |
| Principle 8, either way for every side | holds for futures; a token holder's side is always in the position |

## Every combination

`y` script, command and engine; a number after it is the newest run. `s` script alone, no command. `2k` a command that
asks two people's keys in one process. `-` no script. `n/a` does not arise.

| Futures | 183 | 183, fee | 249-1 | 249-1, fee | 249-2 | 249-2, fee |
|---|---|---|---|---|---|---|
| Enter by the one book | y 60 | y 37 | y 60 | y | y 37 | y |
| Close alone | y 60 | y 37 | y 60 | y | y 37 | y |
| Whole liquidation | y 35 | y | y 40 | y | n/a | n/a |
| Step | y 38 | no test found | y 38 | y | n/a | n/a |
| Withdraw or mark, one leg | y 35 | y | y | y | y | y |
| The same, several legs; a leg out | y | y | y, two to four legs | y | - H17 | - H17 |
| Part | y 38 | y | y 38 | y | y, one leg | y, one leg |
| Ticket (stop, take, time) | y 38 | y | y | y | y, whole | y, whole |
| Hand-over | y 34 | y | 2k H2 | 2k H2 | 2k, three keys | 2k, three keys |
| Offered side, taken alone | y 36 | y | y; leaver behind 2k | the same | 2k H2 | 2k H2 |
| Merge | y 35 | y, both sign | y 38, by hand H5 | 2k | 2k | 2k |
| Net | y 35 | y | y, by hand H5 | y | y, by hand | y |
| Out of the middle | y 51 | - H10 | - H10 | - | - | - |
| Close by both | y 35 | y | y | y | y | y |
| No price | y | y | y | y | y | y |
| Add coins | y | y | y; behind, to the reserve | y | to the reserve | to the reserve |
| Called reserve | n/a | n/a | y | y | y | y |

`position exit --ask-counterparty` carries a close by both between two people, on 249 too; `position close --both` on
249 asks both keys in one process.

| Options (no fee: not a goal) | 183 | 249-1, holder behind | 249-1, writer behind | 249-2 |
|---|---|---|---|---|
| Enter | y 51 | y 52 | y 54 | - H15 |
| Close at the day | y 51 | y 52 | y 53 | - |
| Liquidation, step | y 44 | y | n/a | - |
| Withdraw or mark | y 51 | y 52, the writer's | y 53, the holder's | - |
| Ticket | y | - | - | - |
| Hand-over, offered side | **s** H1 | **-** H3 | **-** H3 | - |
| Close by both | **s** H1 | **-** H3 | **-** H3 | - |
| Add coins | **s** H1; the loop adds before the day | **s** H1 | **s** H1 | - |
| With futures or more options | y 51 | - H13 | - H13 | - |
| No price | y | y | y | - |

| Token as margin (never with a fee: H11) | 183 | 249-1 | 249-2 |
|---|---|---|---|
| Enter | 2k 41 H2 | 2k 40 H2 | n/a: a reserve holds no token |
| Close, whole liquidation | y 39 | y 40 | n/a |
| Step | **-** H4 | **-** H7 | n/a |
| Withdraw, part, token leaving | y 41 | - H7 | n/a |
| Hand-over | 2k 41 H2 | 2k H2 | n/a |
| Offered side | **s** H1 | **-** H3 | n/a |
| Ticket | **s** H1 | - H7 | n/a |
| Merge, net, out | - H12 | - H12 | n/a |
| No price | y | y | n/a |

## Build now, ranked by what the rows need

| | Hole | Row | Scripts | Next library? | Reason |
|---|---|---|---|---|---|
| 1 | **H1** An option's side, and a token's, sold through the built scripts | 2 | none | no | a holder or writer cannot leave before the day, and the scripts already allow it |
| 2 | **H2** Two people sign what two must sign | 2, spot | none | no | spot as margin works today only where one process holds both keys |
| 3 | **H3** On 249 the side in the position sells an option's or a token's side; an option closed by both | 2 | one replaced, two new, about 1,500 bytes more (e) | **yes** | without it the counterparty's reserve decides whether a side can leave |
| 4 | **H4** A step of a token position, on 183 first | 5 | two new, one changed, about 4,500 bytes (e) | **yes** | the one instrument still liquidated whole |
| 5 | **H5** The loop merges and nets positions of 249 | 1 | none | no | positions facing one reserve otherwise stay separate margins until merged by hand |
| 6 | **H6** `liquidate` and `days` in the loop's default jobs | 5 | none | no | a participant's default loop steps nobody and writes no day note |

3 and 4 go into one library: a new library is a new genesis, and a position does not move between libraries. There is
room for about 18 more outputs at 13 KAS a copy (443,017 of 500,000 grams, some 3,077 an output).

| Later | Drop |
|---|---|
| H7 a token position on 249 marked, stepped, ticketed; H8 an order that brings tokens; H9 a token beside an option; H10 a leg moved in more cases; H11 a token with a fee; H13 option legs beside others on 249; H15 options, both behind; H20 a reserve's gain withdrawn | H12 token positions merged, two token legs; H14 a token netted with a future; H16 five and six legs behind; H17 several legs marked, both behind; H18 an option netted with futures in a reserve; H19 tokens in a reserve; H21 legs handed to a liquidator; H22 two legs of one direction behind |

## Runs that are missing

Built and tested at the engine, with no recorded run: a mark of one leg on 249-1; a mark on 249-2; a holding fee with a
side behind; a hand-over, an offered side and a net on 249; a leg out; a called reserve; the statement of no price; a
liquidation of merged options; a hand-over of a token's side on 249; tickets on options. The first five serve goal
rows directly and come first. A step of a leg with a fee on 183 also lacks a test at the engine: the scripts take it by
reading (the end reads no leg, and the fee's row answer writes a cut).

---

# Details

## The holes

Each: what a participant cannot do; whether the goal needs it; what it takes; the recommendation.

**H1. An option's or a token's side is not sold at the command line (183).**
- *Cannot*: hand over, offer, close by both or add coins to an option position (`option_cmds.rs`, `route`). A close
  before the day is wrong at the option's row (`KpfBiAnswerRowOption.sil` 256 to 261), so nothing else ends it early. A
  token's side cannot be offered or given a ticket (`token_cmds.rs`, `route`).
- *Goal*: needed (row 2). `DESIGN-OPTIONS.md` 5 says "before its day an option side's way out is its sale".
- *Takes*: no script. `KpfBiHandOver`, `KpfOfferTakeBilateral`, `KpfBiDeposit` and `KpfBiCloseBoth` take the fixed part
  by its hash and open no leg. Builders, commands, the loops' and the Indexer's reading of the result, and engine tests:
  no test shows an option's side handed over or taken. The ticket of a token position has its builder and its test
  (`auditTK1_token::an_exit_of_a_token_position`).
- *Keep refused*: a close by both of a token position. `KpfBiCloseBoth` writes no vault note, so the tokens would stay
  with the vault for good.
- **Now.**

**H2. Two people cannot sign one transaction in five commands.**
- *Cannot*: `position deposit-token` (both forms), a token's `position hand-over`, and on 249 `position hand-over`,
  `offer take` from a leaver behind (three keys) and a merge both must sign. Each refuses unless every key is given to
  one process, and none takes `--partial` (`token_cmds.rs` 319 to 324 and 532; `either_cmds.rs` 2402, 2439, 2559 to
  2567, 2848). The 183 form has `--partial` for a hand-over, a merge and a net.
- *Goal*: needed (row 2, "Spot as margin"). The runs passed because one operator held every key.
- *Takes*: no script. The partly signed file of the 183 form for these five. For the token, also a job of the loop that
  signs the other side's deposit where the token, the cap and the haircut are within what its owner named, as
  `close-both` signs a close. Without it a token holder still waits for a person.
- **Now.**

**H3. On 249 an option's or a token's side in the position cannot be sold.**
- *Cannot*: sell an option's side facing a reserve, in either cell; offer a token's side; close such an option by both.
  `KpfBiHandOverBehind` and `KpfOfferTakeBehind` rebuild a fixed part with no mark of options or tokens, and so does
  `KpfBiCloseBothBehind`.
- *Goal*: needed (row 2): leaving depends on where the other side keeps its margin.
- *Takes*: the side in the position needs no fixed part opened.
  - Replace `KpfBiHandOverTokenBehind` (601 bytes) by the same script taking the fixed part by its hash, for futures,
    options and tokens: about 580 (e), no name more.
  - A taking of an offered side of the same kind, from `KpfOfferTakeBilateral` (830): about 890 (e).
  - A close by both of an option position, its note as the end writes it and asking nothing, from
    `KpfBiCloseBothBehind` (542): about 620 (e).
  - To check in review: the hand-over no longer reads what the position must hold, only that it holds no less after.
  - The side behind leaves an option by the close by both, or at the day.
- **Now, in the next library.**

**H4. A token position has no step.**
- *Cannot*: be reduced part by part. `KpfBiStateToken` takes kinds 3 and 4 whole; `KpfBiAnswerWithdrawToken` requires
  kind 2.
- *Goal*: needed (row 5).
- *Takes*: a statement of a cut (about 1,900, e), its end (about 2,200, e), and in `KpfBiAnswerCloseToken` the refusal of
  a whole liquidation where a step restores (about 400 more, e). The step is paid from the side's coins. Where those do
  not cover it, the whole liquidation stays, which pays in tokens.
- **Now, on 183, in the next library.** On 249 with H7, which needs the same apply.

**H5. The loop merges and nets 183 positions alone.**
- *Cannot*: have its positions facing one reserve in several markets counted as one without `position merge` by hand
  (`bwatch.rs`, `merge_net`, reads `BilateralObj::Position` alone).
- *Goal*: needed (row 1 within a position).
- *Takes*: no script (`KpfBiMergeBehind`, `KpfBiNetBehind`). The guards the loop has on 183: tickets placed again, one
  send at a time, `--bond-max`. None with both sides behind, where a merged position takes no mark.
- **Now.**

**H6. The default jobs leave out `liquidate` and `days`.**
- *Cannot*: rely on the default loop to step the other side in time, or to write a missing day note (`bwatch.rs` 646).
  `RUNBOOK.md` says `liquidate` is the participant's to name, so this is a choice made and not a slip.
- *Goal*: row 5 rests on somebody doing it, and only the other side's key may.
- *Takes*: two words in the default list where the loop holds `--key`, and its line at the start.
- **Now.**

**H7. A token position on 249 has no withdrawal, mark, step or ticket.**
- *Cannot*: take a gain, or its tokens, out without closing.
- *Goal*: needed (row 4), but a token holder may choose a counterparty in the position (`--coins-only`).
- *Takes*: a statement, an end and an apply that passes the token leg through, from `KpfBiStateLegsBehind` (1,969),
  `KpfBiAnswerWithdrawBehind` (2,582) and `KpfBiApplyWithdrawLegsBehind` (4,915): about 9,500, three names (e).
- **Later**: the largest build here, with a way round it.

**H8. No order brings tokens; no spot purchase and futures sale in one transaction.**
- *Cannot*: enter standing on tokens. The match lands first and may be liquidated before the deposit (`LIVE-40.md`,
  finding 4). The purchase, the match and the deposit are three transactions.
- *Goal*: needed by the words of the table.
- *Takes*: a placement, a match and a cancel, about 4,400 bytes, three names (e, from `DESIGN-TOKEN-LIVE.md` T3.4 at the
  compiler's present ratio). It is a second form of order beside the one book.
- **Later**: it must first be made to fit the decision of one book, on paper. H2 makes the two-step way usable.

**H9. A token and an option in one position.**
- *Cannot*: hold tokens as the margin of a written call. `KpfBiDepositToken` opens an unmarked position and
  `KpfBiMergeOption` takes no token leg.
- *Goal*: row 1 names spot, futures and options together.
- *Takes*: the token counted in R's companions and in the option's statement, end and withdrawal; ten thousand bytes or
  more (e).
- **Later**: `DESIGN-OPTIONS.md` decision 11 put it after both families have run.

**H10. A leg moves only out of the middle of two one-leg positions of 183 with no fee.**
- *Cannot*: leave the middle where a stayer is behind, where a leg has a fee, or where a position has several legs. The
  loop's own merge makes positions of several legs.
- *Goal*: needed by the table's row and the amendment's "a market at a time".
- *Takes*: with a stayer behind, a script from `KpfBiOut` (2,171), about 2,700 (e): `DESIGN-SORT-LIVE.md` 2.5 has the
  cells and keeps a middle behind a reserve refused. Of several legs there is no design: the margin would have to be
  divided without a price.
- **Later**: closing both at one grid time gives the same exit for two statements.

**H11. A token in a position with a holding fee.**
- *Cannot*: use tokens where the position was ever written with a fee (`KpfBiDepositToken` refuses the flag).
- *Goal*: a combination of the two switches with an instrument; nobody asked for it.
- *Takes*: two scripts, about 2,700 bytes (e; `DESIGN-TOKEN-LIVE.md` T3.5).
- **Later**: orders ask no fee by default.

**H12. Token positions merged or netted; two token legs.**
- *Cannot*: pool two token positions, or have both sides use tokens.
- *Goal*: row 1 at its edge; nobody asked. Futures merged first and the token added last gives one position.
- *Takes*: four scripts for two legs (T3.2), and a fifth entry of an end's outputs.
- **Drop** until somebody holds two such positions.

**H13. An option behind a reserve beside futures or other options.**
- *Cannot*: hold a covered call or a hedge as one position facing a reserve (`KpfBiStateOptionBehind` requires one leg).
- *Goal*: row 1; the 183 form gives it.
- *Takes*: a merge, a statement, ends and applies of several option legs on 249: about 15,000 bytes (e).
- **Later**: only once writers behind reserves are the usual counterparty.

**H14. A token netted with a future of the same thing.**
- *Cannot*: pay less than the future's whole maintenance on a token held and sold forward. The token counts at a
  discount; the maintenance is of the futures' notional (`KpfBiAnswerCloseToken.sil`, `KpfBiAnswerWithdrawToken.sil`).
- *Goal*: row 1 says spot is netted; the table says it "counts at a discount", which is what is built.
- *Takes*: a rule that a token's market and a futures market are one thing, which no script can read.
- **Drop**: the table's form is the decided one.

**H15. Options with both sides behind.**
- *Cannot*: match a holder's order behind a reserve with a writer's order behind one.
- *Goal*: row 2 and principle 8, for two participants who both keep reserves. Either may come into the position.
- *Takes*: a match, a statement, an end and a mark between two reserves, about 9,000 bytes (e).
- **Later**: decision 12 of `DESIGN-OPTIONS.md` left it for its own word.

**H16. Marks of five and six legs behind a reserve.** A combination nobody asked for (`KpfBiStateLegsBehind.sil` 377:
four at most, and a reserve has four rows). **Drop.**

**H17. A mark, part or leg out of several legs with both behind.** The tool keeps one market a position there. A reserve
counts each leg's floor either way, so nothing is saved by joining them. **Drop**: the founder's decision 5 of
`DESIGN-LAYOUT-W3.md`.

**H18. An option netted with futures in a reserve.** `KpfResTakeOption` writes a row of the series' own.
`DESIGN-OPTIONS.md` 12 lists it under "Not goals". **Drop**, and correct `GOAL.md`'s sentence.

**H19. Tokens in a reserve.** No entry, and no price could count them at a take. Nobody asked. **Drop.**

**H20. A reserve's gain withdrawn while legs are open.** A mark brings a gain into the reserve, where it is room for new
legs. `KpfResWithdrawBilateral` keeps the entry of every long unit and the market's limit less the entry of every short
one, so a gain leaves only when legs close. Known and accepted (review T39). It takes a withdrawal stated at prices, the
form T39 removed because it counted gains nobody could pay. **Later**, with the reserve's price dispute
(`DESIGN-RESERVE-SOUND.md` 5).

**H21. Legs handed to a liquidator at a discount.** A liquidation is the other side's key alone, and the units cut end for
both. The winning side loses that much of its position, and nobody else may act where it sleeps, but for a called
reserve. A step that hands the side on is on paper (`DESIGN-BILATERAL-REST.md` 4.1; about 2,900 bytes in
`DESIGN-WHOLE.md`). **Drop** the table's wording: the built step meets row 5.

**H22. Two legs of one market and one direction on 249.** `KpfBiMergeBehind` refuses the pair. The side in the position
keeps two positions that move alike. **Drop**: `DESIGN-LAYOUT-W3.md` SL.4, no margin is saved in the reserve.

Not a hole: bids. The one book's orders took their place.

## Where the evidence is

| What | Scripts | Engine tests | Runs |
|---|---|---|---|
| The one book, the fee | `KpfOrderPlace`, `KpfOrderMatch`, `KpfOrderMatchBehind`, `KpfResTakeLeg` | `auditOB_one_book`, `exposure` | 37, 60 |
| Withdrawals, marks, parts, legs out | `KpfBiState*`, `KpfBiAnswerWithdraw*`, `KpfBiApplyWithdraw*`, `KpfResSettleBilateral` | `auditM1_mark`, `auditM2_fee_mark`, `auditM3_both_behind`, `auditP1_part`, `auditP2_part_behind`, `legs_w3`, `legout_w3` | 35, 38 |
| Steps | the same, kind 3 with a cut | `auditSTEP_step`, `steplegs_w3` | 38 |
| Hand-overs, offered sides | `KpfBiHandOver*`, `KpfOfferPlaceBilateral`, `KpfOfferTake*` | `bilateral_offer`, `either_engine`, `auditTK2_token`, `auditTK3_token` | 34, 36, 41 |
| Merges, nets, the out | `KpfBiMerge*`, `KpfBiNet*`, `KpfBiOut` | `bilateral_legs`, `bilateral_fee_net`, `either_engine`, `sort_engine` | 35, 38, 51 |
| A reserve: take, withdrawal, call | `KpfRes*Bilateral` | `either_engine`, `auditIR1_call`, `auditIR7_rebuildD` | 37, 40 |
| Options, 183 and merged | `Kpf*Option`, `KpfBiRiskOption*` | `auditO1_options`, `auditO1_statements`, `auditO2_merge`, `auditSP_split` | 43 to 51 |
| Options, one side behind | `Kpf*OptionBehind`, `KpfResTakeOption` | `auditO3_options_249` | 52 to 55 |
| Tokens | `Kpf*Token*`, `KpfBiPayVaultNote` | `auditTK1_token`, `auditTK2_token`, `auditTK3_token` | 39 to 41 |
| No price | `KpfBiStateNoPrice*`, `KpfBiAnswerNoPrice` | `auditS1_no_price` | none |

## Sentences that contradict what is built

| Where | It says | What is built |
|---|---|---|
| `GOAL.md` 31 | the rows as first written "are what a reserve gives, except the third" | row 1: a reserve holds no token and counts an option apart from futures (H18, H19). Row 4: its gain is not withdrawn while legs are open (H20). Row 5: a side behind is never stepped; its reserve is called |
| `GOAL.md` 47 | legs are "handed to a liquidator one at a time, at a discount" | the other side's key cuts a leg at the stated price for a fee; the units end (H21) |
| `GOAL.md` 46 | "a spot purchase and a futures sale in one transaction" | no script (H8) |
| `GOAL.md` 43 | one transaction moves a leg from one position into another | only out of the middle of two one-leg positions (H10) |
| `README.md` 8 | a side changes hands "without the party that stays" | on 249 a leaver behind needs the staying side's signature |
| `contracts/README.md` 42 to 44 | options, token legs, marks and parts: "none of them is built on the live forms" | all four are; its own Map lists them |
| `PRINCIPLES.md` 101 to 103 | parts on 183 with "no holding fee"; "of several legs not" | a part of any leg (`auditP1_part::a_part_of_any_leg_is_made`; a leg with a fee in the model there), and behind a reserve of two to four legs |
| `PRINCIPLES.md` 107 | marks of several legs "are not" built | built with one side behind, two to four legs (`KpfBiApplyWithdrawLegsBehind`) |
| `PRINCIPLES.md` 145 | on 249 no withdrawal but a mark or part "of one leg" | the same, and a leg out |
| `PRINCIPLES.md` 154 | the 249 form is "not run on testnet-10 yet (run W3)" | runs 37, 38, 40, 52 to 60 |
| `RUNBOOK.md` 271 to 279 | tokens are for "both margins in the position only"; a token position is not withdrawn from or handed over, and the loop takes none | T2 and T3 are built and the loop has duties on them (runs 39 to 41) |
| `DESIGN-TOKEN-LIVE.md` 417, 837, 992, 1113, 1260 | "Not run on testnet-10" | runs 39, 40, 41 |
| `DESIGN-MARK-LIVE.md`, "Not built" | several legs, "in every cell" | built with one side behind |
| `DESIGN-OPTIONS.md`, decision 21 of O1 | an exit of an option position is refused at the command line | built on 183 (`DESIGN-SPLIT.md`, decisions 278 and 282) |
| `ECONOMICS-AS-BUILT.md` 254 | on 249 the side in the position "withdraws nothing either (not built)" | it marks and withdraws |
| `docs/README.md` 19, 64 | the runs are `LIVE-1` to `LIVE-31`; `contracts/*.sil` is "the thin form" | the runs go to 60; the folder holds the 183 and 249 forms |

`GOAL.md` and `PRINCIPLES.md` are the founder's pages: their rows here are for the founder to change.

## What was not checked

- No test was run: "Engine" means a test of that case exists and was read by its name or its body. In the fee columns it
  is a test of the same script on a leg with a fee, not always of that exact cell.
- The arithmetic of the scripts was read only where a row or a hole rests on it; this is no security review.
- The byte estimates start from the present artifacts' sizes of the nearest script. None was compiled.
