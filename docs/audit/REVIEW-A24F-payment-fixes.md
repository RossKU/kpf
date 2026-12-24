# Review A24F: the fixes of the payment and reserve path (24 December 2026)

**Scope.** What pays, or moves a reserve, a vault, a note or a ticket, as changed from `7214fd7f` to `2480cb00` (A24C-F1 to
F6 of `REVIEW-A24C-reserves.md`), and in the tool the check of a stranger's object, `--partial` and `key sign`,
`deposit-token` and the sale of a side. The timing of statements, disputes and answers is another review's. No script and no
tool code was changed.

**(e)** shown at the script engine, `crates/kpf-protocol/tests/a24f/mod.rs` (run by `auditA24C_reserves`); **(t)** shown at
the command line, `crates/kpf-cli/tests/a24f/mod.rs` (run by `origin_cli`); **(r)** by reading. Bytes are estimates: nothing
was compiled.

## Verdict

**The fixes of the scripts hold: no output answers two debts, no reserve pays a fee, and no payer was found locked.** One
fix opened a small hole (A24F-1). What the authors left as a property of `back` deserves a fix (A24F-2). The weak place is
the tool: `key sign` signs acts it does not name, and a side facing a reserve is bought unjudged.

| # | Severity | Shown | Who, with what | Its cost | The loss |
|---|---|---|---|---|---|
| **A24F-3** | **high** | t | whoever gets a person to run `key sign` on a file | fees, 5 KAS lent | the person's whole side: 20 KAS of margin and its gains, for nothing |
| **A24F-4** | **high** | t | the counterparty, the same way | fees, the bond back | what a close at a false price moves: 14 of 20 KAS |
| **A24F-8** | **high** | t | two accomplices with a committee of their own | that committee, fees | what a buyer of a side of 249 bytes pays and brings |
| **A24F-6** | **high** | t | the same, on a token position | the same | the margin of whoever buys a side of it |
| **A24F-2** | medium | e | a claimant that closes first, or disputes the other's close | nothing, or a bond of 160 KAS | 349 of another claimant's 451 KAS |
| **A24F-5** | medium | t | a counterparty with several positions | nothing | tokens stand for many times what their market buys |
| **A24F-1** | medium | e | the other side, both behind | about 0.3 KAS a round, 1.1 in all | a stop nobody can execute, and its ticket's coins |
| **A24F-9** | low | e | a side with a leg below 0.67 KAS facing a called reserve | nothing | the row stays, and with it the end of the call, until somebody writes a transaction the tool does not |
| **A24F-7** | low | t | whoever hands a person a file | a genesis | what the person adds to a position that is not its own |

## In the scripts

### A24F-1 (medium): a failed execution's fee is taken by the other side's ticket

`KpfBiStateBehind` and `KpfBiStateLegsBehind`: a ticket of a side behind pays its fee first out of what the position holds
beyond its margins and leasts. A failed execution leaves the fee there. That surplus has no owner: with **both sides
behind**, the other side's ticket is paid with it.

**The path** (`a24f_1_...`). A's stop holds 1 KAS, its fee 0.2, as the tool places it. The attacker states it for a time
already past the max delay, whatever the price is, and voids it: no dispute is needed. A's fee is in the position. B's own
ticket, at a level always passed and keeping 99 % of the leg, then pays its executor 0.2 and gives nothing of its own.
After four rounds A's ticket holds 0.2, and the builder refuses A's true stop: "the ticket's coins do not pay its fee".

**Cost.** The late void burns a quarter of the bond (0.475 KAS of 2 here), less the 0.2 taken: about 0.3 a round. The tool's
bound of the fee keeps the round at a loss, and it is no theft for profit. It is a cheap way to kill a stop: on 20 units
at 10, each 0.1 KAS the price falls beyond the stop is 2 KAS. Before F1 a failed execution cost a ticket nothing. A's own
loop still closes at its level by its own key, where it runs.

**Not reached** with one side in the position: its ticket's fee is its own margin (r). Then a failure costs one fee in all, as
the authors say.

**Fix.** A ticket uses the surplus only where it cannot pay its fee itself: in the two state scripts, `own` is the whole
fee where `tx.inputs[jn].value >= fee + NOTE_MIN`. A ticket is born with that much, so B's always pays its own. A ticket
of one fee still has its second execution. One of several fees pays each failure until it is short, so place it with one:
the tool's 1 KAS then becomes the fee and 0.2. About 15 bytes in three compiled scripts.

### A24F-2 (medium): `back` pays the first close and leaves the second its floor

The authors show 100 KAS moving and leave it. With two equal claimants it is most of the claim
(`a24f_2_...`: R holds 900 KAS, C and A are due 800 each):

| | C | A |
|---|---|---|
| both notes land before anyone brings R back | 450.8 | 450.8 |
| `back` between them, in the block of C's note | **800** | **101.6** |

**The dispute is not needed.** C's note calls R because the payer puts C's move on every other row and finds R short. `back`
does not ask that, so C undoes the call in the same block, for the fees. Whoever closes first is whole. If A's close is
already stated, C holds it back with a dispute: an answer RIGHT waits 1,200 DAA and a lapse 1,800. It loses a bond of 160 KAS
and gains 349. The bond is a fifth of the ask, or of what R holds where that is less, so the trade pays whenever C's own
claim is large beside it.

**It deserves a fix.** The page of the payer says "never first come", and `PRINCIPLES.md` the same. `back` makes the call a
formality for one reserve in exactly the case the call was built for. It was so before F4, for a reserve no part of which was
paid; F4 made it so in every case.

**The smallest fix.** A call stands a fixed time before `back`.

- The four payers write into the called field the DAA at which the note landed, where they write 1 now
  (`OpTxInputDaaScore(n)`), only where the reserve was not called. Every reader asks whether it is nothing.
- `back` asks `tx.daa >= called + WAIT`.

About 8 bytes in each payer and 12 in `back`. WAIT of 3,600 DAA (six minutes) covers a close stated at the call, one
dispute of it and its answer. **Not by the age of the reserve's output**: every statement that shows the reserve writes it
again, so anyone facing it would hold `back` off for fees, which is the lock of A24C-3 again. A longer delay by more disputes
costs a bond each. What stays: a leg nobody closes in that time is still counted at its floor.

### A24F-9 (low): a small floor beside a claim is applied by no tool

The walk met it. A note against a called reserve pays the leg's floor at once and writes the rest as a claim. The floor of a
leg of 0.5 KAS is 0.025. The builder fills a small payment up to what a block takes alone; beside a claim's output it takes
0.034. So `reserve apply-note` and every loop refuse ("too small to be mined": `a24f_9_...`).

**The loss.** While the reserve is called the row stays, so a claim whose part is small waits on it and its owner withdraws
nothing. Legs below about 0.67 KAS alone. **It is no lock of the script**: `KpfResApplyLeft*` ask *at least* the payment, and
the engine takes the same act filled up to 0.1 KAS. **Fix, in the builders alone**: fill the payment up by what the whole
transaction needs, out of the sender's coin (`apply_behind_fees_as`, `apply_written_as`). No bytes.

## In the tool

### A24F-3 and A24F-4 (high): `key sign` signs what it does not name

`partial::terms_held` knows a side sold, a deposit, a merge and an end by both. Two shapes pass beside them.

**No position spent** (A24F-3, `a24f_3_...`). A file of an *offer of the signer's own side*, price 0, to the attacker's key,
its coins lent by the attacker. No position is among its inputs, so no rule applies: `key sign` prints the note's bytes as
numbers, "0 KAS net to you", and signs. The attacker takes the side: 20 KAS of margin for nothing. By reading, the same door
signs an order behind the signer's own reserve at any price, and a `replace` that spends its tickets.

**A position spent and none written** (A24F-4, `a24f_4_...`). A *statement of the signer's own close* at the writer's price.
What is written is a statement, not a position, so the tool takes it for an end by both: "YOU AGREE TO END THE POSITION".
For futures it asks no `--price`. At 8.6 where the market is 10, B is paid 14 of A's 20 KAS once the dispute period is over,
and A's own signature is on it.

Both need the person to run `key sign` on a file it was sent. That is the command's one purpose, and the title in the file
is the writer's. The input lines do name the script.

**Fix.** Sign only an act that is named: refuse where no position is spent; where one is spent and none written, call
`signs_inside` with the closes by both, of futures too, and ask `--price` of them all. About ten lines.

### A24F-6 and A24F-8 (high): who prices a side is not always said

**A token side** (A24F-6, `a24f_6_...`). `offer take` checks the committee of the futures legs. The token leg names a
committee of its own, and the script takes any that both sides sign. Two accomplices deposit tokens under their own committee
and sell a side. The buyer reads the count, the cap and the haircut, and nothing of the committee. The seller's friend then
signs the token's price: 0 liquidates a buyer that stands on its tokens, the cap makes worthless tokens stand against it.
`deposit_held` refuses exactly this to the other side of a deposit. **Fix**: the same comparison where a token position is
taken or handed over: the token leg's committee is the first leg's.

**A side facing a reserve** (A24F-8, `a24f_8_...`). For 183 bytes `offer take` refuses until the buyer gives the committee
and a price. For 249 bytes it asks neither. The side is bought with no word of the committee's stake, of how either side
stands, or of whether the reserve that owes its gains is called or empty: it is not asked for. Anyone may write a market of
its own committee in a sound registry, so the check of the registry does not help. **Fix**: `committee_line` and the
judgement at `--price` as in `side_cmds::take`; and the other side's reserve shown, refused where it is called or holds less
free than the side's gain, `--force` apart. The newcomer's `position hand-over` the same (r).

### A24F-5 (medium): `--accept-token`'s depth is a deposit's

The depth is what the token's market would pay for the units. The loop holds each deposit to it alone. Two positions of one
counterparty, each with 50 KAS of tokens at a depth of 50, were both signed in one round (`a24f_5_...`). Ten would be. The
counterparty splits its position and stands on ten times what the units sell for. **Fix**: count the units of the token
that already stand against the loop's keys in the folder, at the cap, with the new ones.

### A24F-7 (low): a forged position that names your own key

The case the authors left open. `stranger_checked` passes where a side's key is at hand. A file of a position under a forged
registry, naming C at an entry of 100 where the market is 10, is C's own to the tool: C adds 50 KAS and is due none
(`a24f_7_...`). A forged *library* would take the coins at once (r). The loop does not do it by itself: its folder is filled
from a registry it read, and a merge asks one registry's id. `registry_known` does take such a position for proof of its
registry, so the loop then executes strangers' tickets there; the library is still its own, so its bond is safe (r).
**Fix**: ask the registry of one's own position too where coins go in, or where it is not in the loop's folder.

## A side sold twice, or ended

- **Two notes of one side**: the first taking changes the key the second binds, so the second is dead. The buyer of a dead
  note is refused at the tool and at the script (r).
- **Ended, stated or frozen**: the position's output is spent. With a node the input is not found; the file of a statement
  or a hold is not a position's and is refused (r). Without `--node` nothing is looked up, and the transaction does not land.
- **Facing a called reserve**: A24F-8.

## What was attacked and held

**F5, one payment one output.** The rule was held against each of the 44 sources that call `alone` (r):

| Payer | Its honest inputs | Passes |
|---|---|---|
| `KpfStmtApply`, `KpfStmtVoid`, `KpfStmtDisputePoint`, `KpfBiGiveBackBehind` | the object, the copy, coins | yes |
| the ends' answers (`KpfBiAnswerClose*`, `KpfBiAnswerWithdraw*`), the rows' | the object, the copy, coins; options: the companion, a copy | yes |
| the prices' answers | the object, the copy, the citation (a copy), coins; an option at its day: the day note, held to its script and counted | yes |
| `KpfBiAnswerNoPrice` | the object, the copy, a citation or the day note, coins | yes |
| `KpfStmtHold` | the hold, the copy, the record (a void), coins | yes |
| the three applies of a mark, `KpfResSettleBilateral` beside | the statement, one or two reserves, one or two copies, coins | yes |
| `KpfResApplyLeft*`, `KpfResCallPayBilateral` | the reserve, the note or the claim, the counter claim, the copy, coins | yes |
| the merges and nets, the takings | one or two positions, the note, the reserve shown, the copy, coins | yes |
| `KpfBiPayVaultNote` | the vault, its note, its tokens, the copy, one coin | yes: exactly these five |

- *Two calls of one id*: each payer asks the exact number of inputs of its registry's id, so a second object of it is
  refused by one of the two. *Two registries*: the other's object is a stranger, its script of 37 bytes. *A coin whose key is
  a script's hash*: 37 bytes, refused; so is a coin of an ECDSA key, which its owner sends to itself first.
- *KOB's ask, bid and router* are scripts under other ids: refused with any payer. The scripts that do not stand alone
  pay at their object's own index, below the number of inputs, where every counted payment is above it.
- *A coin signed for one output alone* pays at its own index, below the counted payments.
- *Four coins pass and a fifth is refused* (e, `a24f_held_...`).
- *The count itself*: `alone` subtracts the inputs of two ids. They are two, as an object's id is no library's; the note or
  record counted beside them is under a committee's id, which no registry's or library's genesis can hold.
- Nothing was found that nobody can call any more, but A24F-9 for the tool.

**F1.** No reserve pays a fee (r, and the walk holds each apply to the leg's gain). A colluding executor has the fee its
owner wrote, once a success. On 183 bytes, and for a side in the position, a failure moves nothing.

**F2.** Read against the opening: the comparison is of the whole moving part but the owner's four fields. **F3.** Five inputs,
each output at its object's place. **F6.** The count of 2 is one futures leg and the token leg: the state asks a token leg,
and a ticket cannot name it (its bytes are 144).

**F4, the counts.** Over the walk no order of `back`, parts, claims ended by their key and new notes broke the level's two
counts, the floors or what is owed.

**`key sign`** held a deposit of another token, committee, cap, scale or depth, a coin of the signer's, and a side sold below
its price (`h2_signers_cli`, read against the scripts).

## The walk, with options and tokens on 249 bytes

`walk_with_options_and_tokens`: the walk of A24C over three reserves, with an option written behind a reserve or held behind
one, its marks, its writer's withdrawals and steps, its close at the day or by a stranger behind a called reserve, and
tokens as the margin of the side facing a reserve, closed or liquidated, every vault paid. After each act each reserve's
rows, basis, floors, claims and coins are counted again from the legs; the payoffs, the coins of a token's side and every unit
are counted apart from the model. At the end all is closed and each owner takes all.

Eight seeds of 1,500 acts passed (`A24F_ACTS=1500 A24F_SEEDS=8`, 5 minutes; 200 acts and 4 seeds by default, 12 s): 998 matches
of futures, 148 options written behind a reserve and 251 held behind one, 103 marks of an option and 34 given back, 168
withdrawals and 8 steps of a writer, 391 closes at the day and 8 by a stranger before it, 132 deposits of tokens, 129 closes and 3
liquidations of token positions, 1,448 notes and 148 of options applied, 38 calls (7 by an option), 344 shares, 31 reserves
brought back, 86 marks, 133 parts, 225 merges, 78 nets. Nothing disagreed and nothing stayed stuck. Two things came of it:
A24F-9, and that the model of an option's close (`close_by`, `close`) builds a statement before its side's time, which the
script refuses: the tool runs every transaction in the engine first, so nothing is sent.

## Not covered

- The timing of statements and disputes, and whether the answers of options and tokens are right (another review).
- In the walk: tickets and offers on several legs, legs out of several legs, additions to option and token positions, a
  hand-over of a token's side, and disputes (every statement stood).
- The race of A24F-2 on a node, and `KpfFeeSweep`, `KpfLibCopy` and `KpfFeePay` beyond their counts.
- KOB's scripts were not read again; that they are scripts under their own ids is all F5 needs.
- The fixes proposed were neither written nor measured.

## Fixed (24 and 25 December 2026)

All nine, over H3 and H4 as merged (`18d4d0c9`). The decisions are 380 to 389 of `docs/DESIGN-RESERVE-SOUND.md`; what was
shown open above is shown closed by the same tests, each with its control. The library stays at 132 names.

| Finding | Decision | Bytes, before and after | Test |
|---|---|---|---|
| A24F-1 | 380: a ticket that cuts pays its whole fee where both sides are behind. Not the fix proposed above: a ticket of two levels, short after its first cut, would still be paid with the other side's fee | `KpfBiStateTicketMarkBehind` 2,362 to 2,364; `KpfBiStateTicketLegsBehind` 2,963 to 2,972; `KpfBiStateTicketCloseBehind` 2,080 as it was | `a24f_1_the_other_sides_cuts_pay_their_own_fee` |
| A24F-2 | 381, 382: `back` in two steps, 3,600 DAA after the called reserve landed. Not the landing of the note: its owner would let it lie for the wait and call and undo in one block | `KpfResWithdrawUncall` 514 to 564; the six parts of the futures' payers 4 more each (1,244, 2,461, 2,600, 2,850, 4,302, 4,978 before), `KpfResApplyLeftOptionBilateral` 2,284 to 2,279 (written shorter, its transaction being at the size recorded) | `a24f_2_back_waits_for_whoever_closes_beside_the_first`, `a24f_2_two_equal_claimants_racing` |
| A24F-3, A24F-4 | 383: `key sign` signs an act it can name | none | `a24f_3_...`, `a24f_4_...` (cli) |
| A24F-5 | 384: one depth for all positions | none | `a24f_5_the_depth_accepted_is_one_for_all_positions` |
| A24F-6 | 385: the token leg's committee is the first leg's | none | `a24f_6_...`, `a24f_8_a_token_side_...` |
| A24F-7 | 387: who made one's own position is read | none | `a24f_7_coins_added_to_ones_own_position_ask_who_made_it` |
| A24F-8 | 386, 388: committee, price and the reserve faced, of futures, options and tokens on 249 bytes | none | `a24f_8_a_side_facing_a_reserve_is_judged_before_it_is_bought`, `a24f_8_a_token_side_facing_a_reserve_is_judged_too` |
| A24F-9 | 389: a small payment filled up by its sender | none | `a24f_9_a_small_floor_beside_a_claim_is_filled_up_by_its_sender` |

**Run**: `kpf-protocol` 1,178 passed and `kpf-cli` 551, none failed. The walk above with the new `back`: eight seeds of
1,500 acts passed, and 200 races of two equal claimants. It found one mistake of the fix itself: the model of the option's
payer wrote a call anew where the script keeps its time, so the tool would have sent nothing for such a note.

**Not covered**: nothing was run on a node. A cut's ticket with both sides behind still dies after as many failures as it
holds fees. `position hand-over` on 183 bytes asks its newcomer neither committee nor price, and `reserve deposit` does not
read who made one's own reserve: both as before.
