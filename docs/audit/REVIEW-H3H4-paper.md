# Review of the paper H3 and H4 (docs/DESIGN-H3-H4.md, decisions 400 to 420), 24 December 2026

**On paper.** No script was compiled and nothing was run at the engine. The sources were read on the branches of the fixes
of A24A and of A24B and A24C before the paper, and the number model is the reviewer's own, written from section 3's text
without the author's. "Read" below is by the sources, "model" by that model, "arithmetic" by hand.

## Verdict

**Build it, with the changes of R1 to R4 made in the paper first.** The part note, the vault that goes on and the points of a
step hold. No critical or high finding is in the design itself. One rule needs another condition (R1), one a stronger one
(R2). Section 4.1 of the paper, a critical defect of the library as it stands, is confirmed by reading (R0): its fix goes in
now and waits for nothing.

## Findings

| | Severity | What | Where |
|---|---|---|---|
| R0 | critical, in the library today; the paper's own finding, confirmed by reading | a part of a token position with a negative cut and scale: its row is answered by nobody | 4.1, decision 418 |
| R1 | medium | a token of few units is drained a unit a step, at one price | 3.1, 3.3, 3.6, 4.3, decision 411 |
| R2 | low (small positions) | the refusal forces a step that puts its own stater below its line | 3.3, decision 412 |
| R3 | low | a part note its payee never pays holds the other side's tokens, and no loop has that duty | 3.4, 3.7 |
| R4 | low | an offer's expiry stops no taking: decision 406 leans on it | 4.2, decision 406 |
| R5 | low | the readers the lists leave out | 2.5, 3.7 |
| R6 | low | decision 417 holds at the node, but for a small change output | 5, decision 417 |
| R7 | low | the 0.2 KAS of a part note goes to whoever pays it, and the masses are not given | 3.4, 5 |
| R8 | low | what the two ends refuse has a corner neither takes | 3.3 |
| R9 | smaller | two names can be saved, and then 417 is not needed | 2.1, 2.2, 5 |

### R0. Section 4.1 is right

`KpfBiStateTokenWithdraw` reads the scale and the cut with no bound. With a cut of -(2^63 - 1) and a scale of a seventh of
it, the remainder is 0 and the piece is 7 units' worth: positive, and past both of its tests. `KpfBiAnswerWithdrawToken`
computes the same piece. `KpfStmtAnswerRow` marks the row wrong, then still computes `size - u`, past 64 bits for any size
of 1 or more, so neither verdict passes. The row's price can be true, the rows after it follow from it, and the token row
and the end are right: no other point answers WRONG. Neither branch of fixes has the guard. The two `require`s of decision 418
settle it: a scale of nothing, below nothing or above 10^9 fails the first.

**Change:** none to the fix. Say in 4.1 that it is a fix of today's library and precedes H3 and H4. As a second lock,
`KpfStmtAnswerRow` should compute `size - u` only where the cut was found in range: then no later statement script that
forgets the bound leaves a row nobody answers.

### R1. A token of few units is drained a unit a step

- **Who:** the other side `o`, with its own key and true prices.
- **Path:** `v` is rounded up to a whole unit, and "restored" does not count it (411). Where one unit counts more than `2 g`
  of the notional that stays, `s` is below its line again **at the same price** once the step is applied. `o` steps again 701
  DAA later. Each step owes only its small fee and takes a whole unit.
- **Loss (model):** notional 100 KAS, rates 5 %, 0.5 % and 1 %, haircut 30 %, `s` just below its line with no coins:

| Units held | A unit counts, of the notional | Steps at one price | Owed | Taken | Tokens gone | By one whole liquidation |
|---|---|---|---|---|---|---|
| 3 | 1.5 % | 2 | 0.51 | 3.00 | 67 % | 33 % |
| 4 | 1.12 % | 3 | 0.63 | 3.38 | 75 % | 25 % |
| 5 | 0.9 % | 1 | 0.22 | 0.90 | 20 % | 40 % |
| 50 | 0.09 % | 1 | 0.22 | 0.27 | 6 % | 24 % |

  With 4 units the last is left, and the whole liquidation that follows takes it for one more fee. At 1,000 KAS the same
  four units lose 33.75 KAS for 6.28 owed.
- The paper names "one unit's count a step" as what remains and leaves it to a warning at the deposit. It does not say that
  the steps follow each other at one price. A warning at the deposit cannot settle it: a token's price rises and the
  notional falls afterwards.

**Change.** In 3.1, 3.3 and decision 411: **a step pays tokens only where one unit counts no more than `floor(g N)`.**

- `KpfBiAnswerWithdrawToken`: where `v > 0`, `counts(1) > floor(g N)` is WRONG.
- The whole's refusal in `KpfBiAnswerCloseToken`: where `slack + f1 > mine`, it also asks `counts(1) <= floor(g N)`.

The same number stands in both, so no gap opens: in the model with it (200,000 drawn positions, 16,058 refused wholes) every
refused whole had a step, and the draining runs above fell to none. The side is then liquidated whole, for one fee. About
40 bytes in each (estimate). Keep the deposit's warning. In the table of 3.6, "and is stepped again" becomes "at most once more
by the price, never by the rounding alone, but where a deep cut halves the notional; then the whole is right".

### R2. The refusal can force a step that leaves the stater below its own line

- **Path:** the refusal asks only that `o`'s coins hold 0.2 KAS. `o` may not state the whole, steps, and pays the part note's 0.2
  KAS out of its margin. On a notional of some 40 KAS or less that is 0.5 % of it or more. Loss of `s` paid in tokens goes to `o`'s
  key and not to its margin, so a run of steps thins `o` by 0.2 KAS each time while the notional falls.
- **Model** (the leg 0.3 % and the token 1.5 % against `s` each turn): starting at 6 %, `o` fell below 4.5 % by its own step on the 2nd step at 10 KAS, the 3rd at 20, the 5th at 40, the 8th at
  100 and the 12th at 400 KAS (its notional by then some tens of KAS). In 300,000 random draws, 150 refused wholes left only such a
  step.
- **Loss:** `s`, or whoever holds its key, may then liquidate `o`: a liquidation fee on a small notional. The loop can add coins
  first, after the 0.2 KAS and the tokens have come back.

**Change** to 3.3's third condition, which today reads `pot - mine >= 0.2 KAS`:

- everywhere: `raw <= pot` (`o` owes nothing beyond its coins). Do not drop this: without it the reviewer's model found 19
  refused wholes with no step the statement takes;
- where `slack + f1 > mine` and so a part note may be needed: `pot - mine - 0.2 KAS >= ceil((mmr - g) N)`.

Where no part note is needed the 0.2 KAS is not asked: as written, a stater with less than that may choose the whole on a step in coins.
The refusal only gets narrower, so no gap can open. The run of R1 has this change in it too.

### R3. Who pays a part note its payee leaves

- **Path:** the vault pays a note only at the note's own amount, so an unpaid part note stands before every later payment of that
  vault: the end's vault note above all. 3.7 gives the loop "a part note **of its key** paid". `o`'s loop may be off, or gone.
- **Loss:** `s`'s tokens wait at the end, all of them, until somebody pays `o`'s note. Nobody takes them.
- Anyone can pay, and all that is needed is on the chain (`said` has `v`, the statement's arguments the leg).

**Change:** in 3.4 and in the row of `bwatch_token.rs` in 3.7: "pays every part note that stands before a payment to its key, whoever
the note pays, the oldest first". Test 11 gains: the end's vault note where a part note to the other side is unpaid and that
side's loop is off.

### R4. An expiry does not stop a taking

`KpfOfferTakeBilateral` hashes `expiry` and holds it to nothing, and 2.2 copies it. A script cannot ask that a transaction
land before a time. After its expiry an offer is only refundable, by anyone.

- **Path:** the seller's loop is off, and nobody refunds. After the option's day its payoff is a known number, and anyone takes the
  offer where the payoff is above the price. The same for a token's side after a move.
- **Loss:** the payoff less the price asked.

**Change** to 4.2 ("What remains") and to decision 406: "The expiry stops no taking. It lets anyone refund the note for its gift.
The tool places an offer of an option or of a token's side with a gift above nothing, the seller's loop cancels it at the expiry,
and an offer placed with no loop running is told so in words." `offer take` past the expiry or the day stays the taker's to refuse.

### R5. Readers the paper leaves out

Found by a search of the names and of the leg's amount in `crates/`:

| Reader | Why it matters | Goes to |
|---|---|---|
| `side_cmds.rs`, `vault_seen` | refuses to buy a side where the vault does not hold exactly the leg's units: after a step with an unpaid part note every honest sale of either side is refused. It must read the unpaid part notes | the table of 3.7 (it is only in H3's) |
| `post.rs`, `STATE_SCRIPTS` and the form's reading | by it a member tells which posted statement asks which price. A step it does not know gets no price and its dispute lapses. If `KpfBiStateTokenCut` is a part of the source by the split's table it follows; say so and test it | 3.7 |
| `bwatch.rs`, the lists of walked scripts | names of the hand-over, the close by both of several legs, the withdrawal and the vault's payment stand in it | 2.5 and 3.7 |
| `either_cmds.rs`, `exit_cmds.rs` | `offer take` and `offer place` of the 249 form name `KpfOfferTakeBehind` for a leaver in the position | 2.5 |
| `bilateral_build.rs` **and** `thin_build.rs` | the 450,000 stands in both, and in the pins of three suites | decision 417 |

What 2.5 says the buyer's tool reads should also name what `side_cmds.rs` already reads on the 183 form: **the registry's and the
library's genesis**. No script does: `rs` is the seller's own redeem script, and the hand-over and the taking hold it to nothing
but its own hash. A copy of the position under another program or another registry passes both. A hash-only script changes nothing
here, since the scripts it replaces did not check it either.

### R6. Decision 417 at the node

Read in rusty-kaspa v2.3.0: the block takes 500,000 grams of each of compute and storage and 1,000,000 of transient mass; the
mempool holds a transaction to the same limits (`check_transaction_limits.rs`) and has no smaller standard mass; the relay's fee is of
compute and transient mass only. So a genesis of some 449,100 grams is taken, as the one of 443,017 was.

The change output is not in the tool's number. An output of a key weighs 10^12 over its sompi: with 460,000 grams of copies the change
must hold 0.25 KAS, else the block's limit is passed.

**Change** to 417: "and the genesis's change holds 0.25 KAS or more, or there is none; the builder refuses otherwise."

### R7. The part note's coins and masses

- The script asks nothing of the coins at the output of `v` tokens. Whoever sends the payment keeps the note's 0.2 KAS. "Comes
  back to it with the tokens" (3.4) holds only where `o`'s own loop is first. As a reward for whoever pays it is good, and it
  helps R3. **Change:** say so in 3.4, and in 3.5 count the 0.2 KAS as the step's cost to `o`.
- An output under a covenant's id weighs 4 x 10^12 over its sompi: 200,000 grams at 0.2 KAS. The payment that leaves the `v`
  tokens on 0.2 KAS is some 244,000 grams, half a block; on 1 KAS some 85,000 (arithmetic). The apply of a step, with the note at 0.2,
  a payment of 0.1 (100,000) and the bond of 0.2 (50,000), can pass 350,000 before its change. **Change:** give both in section
  5, let the tool put 1 KAS under the `v` tokens, and have the builder refuse a change that takes the apply over the limit.

### R8. A corner neither end takes

`KpfBiAnswerCloseToken` would refuse any cut, and `KpfBiAnswerWithdrawToken` would take a kind 3 only of "a cut that names no leg". A
kind 3 with a cut **and** a leg named, or a close with a cut, would then have an end nobody answers. No script writes one today
(`KpfBiStateToken` holds the cut to nothing, the cut's script bytes 16..24). It is the shape of 4.1 again: one forgotten
line in a later script makes it a hole.

**Change** to 3.3 and 415: `KpfBiAnswerCloseToken` refuses only a **kind 3** whose cut is not nothing, and answers a close with a cut WRONG as
now (the futures' answer does so). `KpfBiAnswerWithdrawToken` takes **every** kind 3 whose cut is not nothing, and one that names a leg is
WRONG. No byte more. Say too that the legs are folded only for a kind 3 of a trace found right so far, as `KpfBiAnswerClose` does it,
and that every line and floor keeps the `extra` both built ends count.

### R9. It can be smaller

`KpfOfferTakeInPosition` is `KpfOfferTakeBilateral` but for the length of the moving part, the test of the two reserves and the
1 KAS. `KpfBiHandOverInPosition` is `KpfBiHandOver` in the same way. Both built scripts already take the fixed part by its hash, and
`KpfBiAnswerPriceToken` already takes a moving part of 183 or 249 bytes in one script.

**One script for each pair**, `require(mv.length == 183 || mv.length == 249)`, with the reserves and the 1 KAS asked where it is 249: some
50 to 80 bytes more in each and two scripts fewer (estimate). The library then has **132 names and 145 outputs**, as now: 417 is not needed, and
about 1,400 bytes and 26 KAS of a genesis are saved, 78 more with the three later copies of each. The length closes the form: the two
preimages are of 216 and 282 bytes. The price is that both forms wait for the same copies, so the four of each stay. Recommended,
not required.

## What held

- **The part note.** A note of tag 40 is of the leg with its amount and the vault's id. Amounts only fall, and a vault's id is born
  once: no two notes are of one leg, and a note is claimed once. Another vault's id or amount fails the leg's hash. The vault's
  payment and the end's are told apart by the tag and by the owner's push. No other tag
  of the scripts is 40. That no script writes a state a user chooses under the registry's id is what the built vault note stands
  on already; it was not searched again here. The payee is a key of the position when stated, so a later sale moves nothing.
- **One output for two debts.** Five named inputs, the vault, the note, the tokens, the copy and a coin of a key: no second script asks
  an output. The tokens out, `v` and the rest, sum to the vault's.
- **Nothing is stranded in the position.** What it holds falls by what the margins fall by, and the end's vault note keeps its 1 KAS.
- **The points of a step.** Price, row, token row and end each have one script that judges them. A lie in the sums is found at the first row
  that differs, whose row before is right, so it stays within 64 bits. `v` too large or too small, the fee, `u` one more or less, `k` and the
  stater are the end's. The new chain is the token row's. The outputs are the statement's own. The generic answers of a futures
  position cannot open the marked fixed part.
- **No price without a step or a whole**, by the paper's rule as written: in 300,000 adversarial positions (sides on their line and a sompi or two
  under, liquidation rates one point about `mmr + g` and far above, legs of 2 units, tokens of 1 to 5 units, coins of 0.2 KAS and a sompi less,
  up to 5 legs) all 25,811 refused wholes had a step. Coins and units were kept in each step.
- **More than one right cut**: 67 cases, apart by 2 sompi of fee at the most.
- **Both right**: small fees, few units, `o` with few coins. In no draw could the stater bring such an edge about by its own act,
  but by R1's rounding.
- **H3's hash-only receipt.** The state is of 282 bytes hashed only for a position of 249, so no statement, note or reserve passes. The
  side's reserve, the other side's, both keys and the times are in the clear part. A position under a statement is another state.
  The reserve called, a day come and the vault are the tool's alone, as the paper says.
- **The close by both.** The three lengths and the token's `0x08` at byte 90 are right by the layouts. The two notes are the bytes
  `KpfBiStateOptionBehind` writes in each cell, and `KpfResApplyLeftOptionBilateral` takes an ask of nothing.
- **`alone` leaving `KpfOfferTakeBehind`**: the payment is an output under the id whose count is held.

## Where the model disagrees with the paper

Nowhere in the arithmetic of 3.1. In three statements: "Up to one unit's count a step" hides the run of R1. "`o`'s coins over the notional do
not fall, the part note's 0.2 KAS aside" sets aside what R2 is. "Each needs `s` below its line again" is true, but the step itself can put it there.

## Not covered

- Nothing at the engine: not 4.1, no stack, no size, no mass measured. The bytes of the paper and of this page are estimates.
- `KpfStmtHold` and the committee's side beyond their headers; the bond's size against a lie on the token (it is as built).
- The token program's own rules in a payment of one input into two outputs, one of them the vault's.
- The holding fee in a close by both on the 249 form, taken as built. The web page and the Indexer's schema.
- Section 0's shares (5 % of token sides) and the 60-price walks of 3.5 were not repeated.
