# The goal against the contracts

`docs/GOAL.md` and `docs/PRINCIPLES.md`, line by line, against `contracts/*.sil` and the tool's source at `1566af1e`
(24 December 2026). Read on paper: nothing was compiled or run for it. Bytes marked (e) are estimates.

**Since then H1, H2, H5 and H6 are built in the tool, with no script changed** (the same day), and the tables below say
what is there now; what each is, is in "The holes". None of it has run on testnet-10.

**183**: both margins in the position. **249-1**: one side behind its own reserve. **249-2**: both sides behind.
**Script / Command / Engine / Node**: a script path; a command or a loop's job; a test at the engine; a run on testnet-10
(`docs/LIVE-N.md`). `H1` to `H22` are the holes, in "The holes". Every run cited is of an earlier library (55 to 91
names). No run of the library of 132 names, and nothing of live run 61, is recorded in `docs/` yet.

## The answer

1. Futures give all five rows in the main path, with the holding fee or without.
2. Options and tokens enter, are counted, are liquidated and end. With both margins in the position a side of either is
   sold at the command line before its end (H1), and two people sign a token deposit (H2). Facing a reserve an option's
   side stays until its day, and a token's leaves by a hand-over alone (H3).
3. Two things are worth building now, and both need scripts, so the next library (H3, H4).
4. A reserve does not give rows 1, 4 and 5 as `GOAL.md` says it does ("Sentences that contradict").

## What a user should get

| Row, as amended | Script | Command | Engine | Node | Holes |
|---|---|---|---|---|---|
| 1. One risk number, within a position | futures yes; options with futures on 183; a token counts for its side | yes; the loop merges 183 and 249-1 | yes | 35, 38, 49 to 51 | H9, H12, H13, H14, H18 |
| 1. A market at a time, by few positions | `KpfBiOut`: 183, one leg, no fee | `position out`, job `sort` | yes | 51 | H10 |
| 1. Behind a reserve | futures netted by market; an option's row apart; no token | yes | yes | 37, 53 | H18, H19 |
| 2. Entering | one book, every cell of futures; options but both behind | yes | yes | 37, 53 | H15 |
| 2. Leaving | futures yes; options and tokens on 183 | the same | yes | 34, 36, 41 | **H3** |
| 3. One price, as amended | statement, citation, note | yes | yes | 37, 39, 44 | none |
| 4. Gains usable, 183 | withdrawal by a statement: futures, options, token | yes | yes | 35, 41, 49 | none |
| 4. Gains usable, 249 | a mark: futures, a written option's holder; not a token position | yes | yes | 38, 53 | H7, H17, H20 |
| 5. Default in steps | futures and options yes; a token position is liquidated whole | yes, by default for the loop's own positions | yes | 38, 44 | **H4** |

## The form on Kaspa

| Service | Built as written? | Holes |
|---|---|---|
| One position, one risk number | yes: one to six futures legs, or two to five with options | H9, H12, H13 |
| Any counterparty | futures on 183 yes; on 249 a leaver behind needs the staying side's signature | H3 |
| A leg moves between positions | in part: the middle of two positions of one leg goes out; no leg of several moves | H10 |
| One price | yes, as amended: the signed price is read where a statement is disputed | none |
| Gains are usable | yes but for tokens on 249 | H7 |
| Spot as margin | the discount yes; "a spot purchase and a futures sale in one transaction" **no** | H8, H14 |
| Default in steps | another form: the other side's key cuts a leg and the units end; nothing is handed to a liquidator | H4, H21 |
| One bond behind many positions | a reserve backs many positions and is spent at each take, mark and end; the capital saving is deferred | deferred |

## Order of work, not goals, principles

| Line | State |
|---|---|
| Work 1, one bond | deferred by the founder's decision |
| Work 2, gains and steps | built; tokens in part (H4, H7) |
| Work 3, more legs | built on 183 and 249-1; 249-2 holds, nets and ends them without marks (H17) |
| Work 4, spot tokens | built as margin; entered by two people (H2), not by an order (H8) |
| Work 5, options | built on 183 and 249-1; sold before the day on 183 (H1), not on 249-1 (H3); not 249-2 (H15) |
| Not goals: funding rate, insurance fund, shared pool, admin key, a middle by role | none found in the scripts or the tool. Shared by all: the library's copies and the anchors, which are replicated, and one copy of `KpfPriceWrite` (`DESIGN-SPLIT.md`, decision 282) |
| Principles 1, 2, 4, 5, 6 | hold: no script names a fourth party, a kind of counterparty or a size; a fee is one signed number |
| Principle 3, two switches | holds for futures in every combination; options and tokens are not in every one (matrix) |
| Principle 7, one entrance | holds for futures (`buy`, `sell`, `order place`, with `--reserve` and `--fee-bps`) and for options (`--series`); a token has none (H8) |
| Principle 8, either way for every side | holds for futures; a token holder's side is always in the position |

## Every combination

`y` script, command and engine; a number after it is the newest run. `2p` a command two or three people sign, one after
the other, by a file (`--partial`, then `key sign`). `-` no script. `n/a` does not arise.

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
| Hand-over | 2p 34 | 2p | 2p | 2p | 2p, three sign | 2p, three sign |
| Offered side, taken alone | y 36 | y | y; leaver behind 2p | the same | 2p | 2p |
| Merge | y 35 | 2p | y 38, the loop too | 2p | 2p | 2p |
| Net | y 35 | y | y, the loop where named | y | y, by hand | y |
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
| Hand-over, offered side | y | **-** H3 | **-** H3 | - |
| Close by both | 2p | **-** H3 | **-** H3 | - |
| Add coins | y; the loop adds before the day | y | y | - |
| With futures or more options | y 51 | - H13 | - H13 | - |
| No price | y | y | y | - |

| Token as margin (never with a fee: H11) | 183 | 249-1 | 249-2 |
|---|---|---|---|
| Enter | 2p 41 | 2p 40 | n/a: a reserve holds no token |
| Close, whole liquidation | y 39 | y 40 | n/a |
| Step | **-** H4 | **-** H7 | n/a |
| Withdraw, part, token leaving | y 41 | - H7 | n/a |
| Hand-over | 2p 41 | 2p | n/a |
| Offered side | y | **-** H3 | n/a |
| Ticket | y | - H7 | n/a |
| Merge, net, out | - H12 | - H12 | n/a |
| No price | y | y | n/a |

## Build now, ranked by what the rows need

| | Hole | Row | Scripts | Next library? | Reason |
|---|---|---|---|---|---|
| 1 | **H3** On 249 the side in the position sells an option's or a token's side; an option closed by both | 2 | one replaced, two new, about 1,500 bytes more (e) | **yes** | without it the counterparty's reserve decides whether a side can leave |
| 2 | **H4** A step of a token position, on 183 first | 5 | two new, one changed, about 4,500 bytes (e) | **yes** | the one instrument still liquidated whole |

H1, H2, H5 and H6, ranked here before, are built. H3 and H4 go into one library: a new library is a new genesis, and a position does not move between libraries. There is
room for about 18 more outputs at 13 KAS a copy (443,017 of 500,000 grams, some 3,077 an output).

| Later | Drop |
|---|---|
| H7 a token position on 249 marked, stepped, ticketed; H8 an order that brings tokens; H9 a token beside an option; H10 a leg moved in more cases; H11 a token with a fee; H13 option legs beside others on 249; H15 options, both behind; H20 a reserve's gain withdrawn | H12 token positions merged, two token legs; H14 a token netted with a future; H16 five and six legs behind; H17 several legs marked, both behind; H18 an option netted with futures in a reserve; H19 tokens in a reserve; H21 legs handed to a liquidator; H22 two legs of one direction behind |

## Runs that are missing

Built and tested at the engine, with no recorded run: a mark of one leg on 249-1; a mark on 249-2; a holding fee with a
side behind; a hand-over, an offered side and a net on 249; a leg out; a called reserve; the statement of no price; a
liquidation of merged options; a hand-over of a token's side on 249; tickets on options; and all that H1, H2, H5
and H6 brought: an option's or a token's side sold, an option closed by both, a file two people sign, a deposit of tokens
the other side's loop signs, the loop's merge facing a reserve, its two new default jobs. The first five serve goal
rows directly and come first. A step of a leg with a fee on 183 also lacks a test at the engine: the scripts take it by
reading (the end reads no leg, and the fee's row answer writes a cut).

---

# Details

## The holes

**A stranger's object** (not a hole of the goal, a defect found building H1 and closed): a buyer of a futures side, and
whoever posted a bond or added coins on another's object, was not asked who made its library and registry. A seller's own
registry could hold a second position naming the buyer's key, merged by anyone into the one bought. Every such command
asks both now (`RUNBOOK.md`, "Whose object it is"; `origin_cli`).

Each: what a participant cannot do; whether the goal needs it; what it takes; the recommendation.

**H1. An option's or a token's side sold at the command line (183). Built.**
- *Was*: no command handed over, offered, closed by both or added coins to an option position, and a token's side had no
  offer and no ticket. An option's holder or writer could not leave before the day.
- *Commands*: `position hand-over`, `offer place`, `offer take`, `position close --both` and `position deposit` of an option
  position (the last beside a reserve too); `offer place`, `offer take` and `position exit` of a token position; `book
  --series` lists the option sides offered.
- *What a buyer sees* before it signs: each leg's day, strike and kind, whether the side holds or wrote it, that the premium
  is paid and not owed again, the holder's line, both margins, the due of each side against its line at a price, the price
  asked; of tokens their count, cap and haircut, and the vault looked up at the node.
- *What a seller cannot pass*: a position under a library or a registry whose genesis the buyer did not read; a note of
  another option or of an earlier state; a side below its line, or an option whose day has come (both `--force`).
- *Read by*: the loop (a taking as a hand-over; a token's ticket executed, where before each round spent it as dead) and
  the Indexer (options; token positions from their deposit on, their vaults, and tickets on either).
- *A token's ticket* is placed and executed on a position of one futures leg alone: the script closes every leg by it, the
  legs it does not name among them (audit A24B-2). One placed before the tokens entered lives on; the loop says so.
- *Stays refused*: a close by both of a token position. `KpfBiCloseBoth` writes no vault note, so the tokens would stay
  with the vault for good.
- *Tests*: `auditO1_statements`, `auditO3_options_249` and `auditTK3_token` (`h1_*`), `h1_sides_cli`.

**H2. Two people sign one transaction in the five commands. Built.**
- *Was*: `position deposit-token` (both forms), a token's `position hand-over`, and on 249 `position hand-over`, `offer
  take` from a leaver behind and a merge both sign, each asked every key in one process.
- *Commands*: each takes `--partial FILE`; `key sign` reads the file, looks every input up at the node, says in words what
  it does to the signer and signs only within the signer's terms: `--price` (a side left, an option ended),
  `--least-margin` (what backs the side against it changes), `--agree-merge`, `--token --cap --haircut --depth [--scale]`
  (tokens as a margin against it), `--spend` (a coin of its own). A file holds signatures and no key.
- *What the scripts do not hold and the signer's tool does*: the token leg's committee (the script takes any: one of the
  token side's own would sign its price), the token's program (the script takes any template), the scale.
- *The loop*: job `deposit-token` with `--accept-token TOKEN=CAP:HAIRCUT:DEPTH[:SCALE]` signs what `--ask-counterparty`
  carried on chain. The depth is asked beside the token, the cap and the haircut: without it any amount of a token nobody
  buys would stand as margin.
- *Tests*: `h2_signers_cli`.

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
- **Now, in the next library.** Designed: `DESIGN-H3-H4.md`, 2.

**H4. A token position has no step.**
- *Cannot*: be reduced part by part. `KpfBiStateToken` takes kinds 3 and 4 whole; `KpfBiAnswerWithdrawToken` requires
  kind 2.
- *Goal*: needed (row 5).
- *Takes*: a statement of a cut (about 1,900, e), its end (about 2,200, e), and in `KpfBiAnswerCloseToken` the refusal of
  a whole liquidation where a step restores (about 400 more, e). The step is paid from the side's coins. Where those do
  not cover it, the whole liquidation stays, which pays in tokens.
- **Now, on 183, in the next library.** On 249 with H7, which needs the same apply. Designed: `DESIGN-H3-H4.md`, 3, where a
  step also pays in tokens what the side's coins do not pay.

**H5. The loop merges and nets positions of 249. Built, with one side behind.**
- *What it does*: the job `merge` makes one of two positions with one counterparty and one reserve, by nobody's signature
  or the key's own, one act a round with the 183 form's, on a coin of its own.
- *What a merge must keep*, or it is not made: the market-only mark; one leg a market and four at the most, so that the one
  position still takes a mark, a part and a step; a ticket the loop would not place again; an offered side; `--bond-max`.
- *The net* is made only where the job is named, as a net of 183 that leaves a surplus is: here every net leaves one. So by
  default two legs of one market facing a reserve stay two positions, said once. None with both sides behind.
- *Tests*: `h2_signers_cli::the_loop_merges_positions_facing_a_reserve`.

**H6. `liquidate` and `days` in the default jobs. Built.**
- `days` is on by default in a participant's own loop. So is `liquidate`, for positions one of the loop's own keys is a side
  of; with no such key it is left out and said. A stranger's position is never liquidated, whatever is named: the scripts
  take the other side's key alone. `RUNBOOK.md` 3 says both.
- *Tests*: `h2_signers_cli::the_default_jobs`.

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

Those of the other documents are corrected (`README.md`, `contracts/README.md`, the gap section of `PRINCIPLES.md`,
`RUNBOOK.md`, `DESIGN-TOKEN-LIVE.md`, `DESIGN-MARK-LIVE.md`, `DESIGN-OPTIONS.md`, `ECONOMICS-AS-BUILT.md`, `docs/README.md`).
`GOAL.md` is the founder's page, and these stand for the founder to change:

| Where | It says | What is built |
|---|---|---|
| `GOAL.md` 31 | the rows as first written "are what a reserve gives, except the third" | row 1: a reserve holds no token and counts an option apart from futures (H18, H19). Row 4: its gain is not withdrawn while legs are open (H20). Row 5: a side behind is never stepped; its reserve is called |
| `GOAL.md` 47 | legs are "handed to a liquidator one at a time, at a discount" | the other side's key cuts a leg at the stated price for a fee; the units end (H21) |
| `GOAL.md` 46 | "a spot purchase and a futures sale in one transaction" | no script (H8) |
| `GOAL.md` 43 | one transaction moves a leg from one position into another | only out of the middle of two one-leg positions (H10) |

## What was not checked

- No test was run for the first reading: "Engine" means a test of that case exists and was read by its name or its body. In the fee columns it
  is a test of the same script on a leg with a fee, not always of that exact cell.
- The arithmetic of the scripts was read only where a row or a hole rests on it; this is no security review.
- The byte estimates start from the present artifacts' sizes of the nearest script. None was compiled.
