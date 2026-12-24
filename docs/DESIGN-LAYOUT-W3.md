# Design: one layout before run W3 (9 December 2026)

Status: a design on paper by one protocol designer, at branch `par/alayout` from `3272b24`. No `.sil` script, Rust source,
artifact or pin of the repository changed. To measure stacks, trial scripts were compiled in a scratch copy outside the
repository and not kept (section 8 says how to rebuild them). `docs/PRINCIPLES.md` holds over this page. Builds BIRTH
(item 4's writers) and L (items 2 and 3 and item 4's binding) are built since, and merged: "As built, build BIRTH",
"As built, build L" and "Merged, BIRTH and L", at the end. Build LEGS (item 2 behind a reserve, item 3's part of
several legs) follows them: "As built, build LEGS". Build STEP-LEGS (item 1 of several legs behind a reserve, and three
gaps STEP and LEGS found) is the last: "STEP-LEGS" and "As built, build STEP-LEGS".

The founder approved this plan. Five things would each force a rewrite of live scripts if they came later, so their
bytes are decided here in one design. Items 1 to 4 are built before run W3. Item 5 only has its layout reserved now.

1. **A default in steps** (`docs/GOAL.md`, row 5). A position in trouble is reduced part by part. It is not forfeited
   whole.
2. **Several legs** for marks, parts and TP/SL exits.
3. **A TP/SL that closes a part** of a position.
4. **Telling apart two positions of the same terms** (review IR14-2).
5. **Options and token legs**: their layout reserved only.

Item 6 of the same list (review IR13-11, price shading by the note's writer) is designed elsewhere. This page assumes
that a dispute is judged per market, against a note per market (section 7).

**Marks on numbers.**

- **(c)**: computed here with `node` (BigInt, in sompi) from the reference terms of `docs/ECONOMICS-AS-BUILT.md`:
  maintenance 500 bp, tolerance g 50 bp, liquidation fee 50 bp, bond rate 1,000 bp, grid and max delay 100 DAA, dispute
  period 600 DAA, ten DAA a second.
- **(m)**: measured or read, with where it was found.
- **(e)**: estimated.

Bytes that are estimated are given twice: my reading, and four times the new part. Plan on the second. Stacks are of
the engine's 244, against the project's budget of 230.

**Words.** Side A and side B. *L* is the side that is liquidated, or stepped. *W* is the other side, which states the
step. *The stater* is whoever signs a statement. *An Executor* is anyone who sends a transaction for a fee. n is a leg's
units, u the units cut, k the leg cut (its place in the chain, 1 to n). N is the position's notional at the stated
prices, the last row's. w_u is the cut units' notional at their row's price. D is a side's due at the stated prices.

**The books.** A *book* is the reference position the numbers are worked on.

- **P183**: A long 10 units at 10, against B, with 10 KAS each. A is below its line under 9.42408377. Every statement's
  bond is 2 KAS.
- **P249**: the same, but A is in the position with 10 KAS and B is behind its reserve. The bond is 1 KAS: twice the
  bond rate of A's ask of B, which is 5 KAS.

## 0. The answer first

1. **One cut, written in the row.** A cut has one place in a statement. `said` 91..99 holds the cut leg's scale, 100..108
   holds k and 108..116 holds u. The leg-leaving field, 16..24, stays nothing.
   - The shared row answers apply the cut to row k's second chain. That leg then goes on with n - u units at its new
     entry.
   - Every state script and every end script takes the position after from the last row's second chain, as a plain
     withdrawal does. No statement shows a leg any more.
   - So one rule serves a part (kind 2) and a step (kind 3), on one leg or on six, and a ticket's part. Section 1 gives
     the layout in one table.
2. **A default in steps** (item 1). It is a liquidation (kind 3) with that cut, stated by the other side's key.
   - The cut is the least of one leg that brings L back to its withdrawal floor (the maintenance and the tolerance) on
     what stays, after the fee. At the line that is a fifth of the notional (c). The whole is liquidated only where no
     single leg's cut restores the floor.
   - The stater is paid the liquidation fee on the cut notional, and, on the 183 form, its own margin on the cut units.
     L keeps its whole margin, less the fee.
   - The fee is at least the cost of a step (0.0196 KAS, 0.0368 behind a reserve) and at most the whole's fee. Where
     that floor reaches the whole's fee (notionals up to about 4 and 7 KAS), the whole is allowed.
   - A step writes W's time alone: L's tickets stand on what stays (the principle of 4.1).
   - A whole liquidation is answered WRONG where a step of the largest leg would restore the floor. Otherwise the stater
     would always take the whole, for four to five times the fee.
   - On P183 at 9.40, A keeps 7.51 of its 10 units and 3.883 KAS. Closed whole, A would be paid 3.53 KAS.
   - A lied step nets its liar the lie on the cut units and the fee. Its break-even rises from 0.117 to 0.701 as the lie
     deepens. It never passes a lied whole liquidation's 0.714 (0.209 to 0.797 against 0.833 on P249) (c).
3. **Several legs** (item 2).
   - A cut is of one leg a statement, any leg.
   - A ticket names its leg, k, and its trigger reads row k's price.
   - Rows keep one price a leg, so a position of four markets is stated at four prices, each judged against its own
     market's note.
   - Behind a reserve, a mark, a part or a step of several legs takes one leg a market (four legs at the most). It is
     built for one side behind (cells a and b), applied by one new script, `KpfBiApplyWithdrawLegsBehind`.
   - Both sides behind of several legs waits: the transaction would be about 23,500 bytes, at a transient mass of about
     94,000 of 100,000 (e).
4. **A TP/SL that closes a part** (item 3; second writing, the founder's direction of 9 December 2026: section 4).
   Each level of a ticket says what stays: keepLo and keepHi, the units of leg k left after it fires. The cut is the
   units now less the keep. Nothing means the whole: an exit (kind 4) as built.
   - `xn` grows from 40 bytes to 64 and the leg it names: k, keepLo and keepHi, then the chain before leg k and leg k
     itself, opened against row k's chain.
   - The ticket's `h` binds the terms, the side's time, the reserve behind the side, the side's own birth (A's
     138..147, B's 147..156), leg k's
     place and identity (its market, committee, scale, limit and direction), the levels and the keeps. It binds no
     units, no entry, no margin and no root, so the note's state does not change and the ticket outlives a part.
   - Anyone executes a part as a kind 2 with the cut, through the note, which it writes again as it was. The amount is
     the ticket's fee, paid to the Executor at the apply: out of the side's margin in the position, out of its reserve
     where it is behind. The rest of the gain stays as margin.
   - **The ticket survives the part.** The rest keeps its stop with no gap, the side's loop online or not. A level
     that fired cuts nothing the next time, which the part's least refuses: a level fires once, with no state.
   - The other side's time is no longer raised by an applied withdrawal or mark (EXIT-ONE's (D) retired): the
     counterparty's parts, marks and hand-overs leave the ticket standing. The side's own acts still end it.
   - A failed execution still pays nobody (IR14-1). The ticket stays 1 KAS of storage (IR14-5): an execution spends
     the note and writes it again at its value.
   - A side behind its reserve parts through its ticket too, in every cell.
5. **A position's birth** (item 4). The prices promised (138..156) are read by no script, so they are retired. Their 16
   bytes become the position's birth:
   - A match writes the first 16 bytes of `blake2b` of its two orders' outpoints.
   - A merge writes `blake2b` of the two births.
   - Every other script carries the birth.
   - The ticket's `h` binds it. Two positions of one stamp then have two births. A collision takes about 2^64 hashing
     work.
   - Eight writers change, all small. The three state scripts bind the birth in the same change as item 3's fields.
6. **Options and tokens** (item 5). Fixed now:
   - The leg lengths: 111 futures, 129 a fee leg, **138 an option leg of both stages**, 144 a token leg.
   - The direction codes: 1 and 2 futures; 3 to 6 plus 8K options; 71 and 72 tokens.
   - The fixed part's tags: none, 34 for several legs behind a reserve, 35 for a token position.
   - A reserve row's key: the market, a day, a code and a strike, the last three nothing in a futures row.
   - A reserved ledger number (53..61).
   - Every row answer, present and future, applies the cut.
   - What will change anyway is said in section 6.2: new option and token scripts, the payers for stage 2, the genesis.
7. **Stacks, measured** (section 8; m, by the compiler's own analysis, the entry padded until refused, which equals the
   engine's pins):
   - The mark's apply with kind 3, the cut in the row and the stater's time on give-back: 190 (185 now), 6,578 bytes.
   - The several-leg apply: 195, 12,786 bytes.
   - The merges with a birth: 185 and 169 (188 and 172 now).
   - Everything else estimated is below 160.
8. **Build order** (section 9):
   - First, in parallel: **L** (the statement layout: items 2, 3 and the binding of item 4) and **BIRTH** (item 4's
     writers).
   - Then, in parallel: **STEP** (item 1) and **LEGS** (several legs behind a reserve).
   - Then **STEP-LEGS** (steps of several legs behind a reserve).
   - Then run W3.
   - The genesis gains one name. The least copy stays 6 KAS (c).
9. **Fourteen decisions for the founder** are in section 11, each with a recommendation.

## 1. One layout: where the five meet

| Place | Bytes | Item 1, a step | Item 2, several legs | Item 3, a ticket's part | Item 4, the birth | Item 5, options and tokens |
|---|---|---|---|---|---|---|
| `said` 8..16, the amount | 8 | the fee, paid to the stater | | the ticket's fee, paid to the Executor | | |
| `said` 16..24, the leg leaving whole | 8 | nothing | nothing in every cut | nothing | | |
| `said` 91..99 | 8 after `0x08` | the cut leg's scale | the cut leg's scale | the cut leg's scale | | an option leg's; never a token leg's |
| `said` 100..108 | 8 after `0x08` | k | k, any leg | the ticket's k | | |
| `said` 108..116 | 8 | u, the least that restores | u | leg k's units less the level's keep | | |
| row k's second chain | 32 | the leg at n - u, its fee's clock moved as now | as for one leg | as for one leg | | every row answer applies it |
| row k's price | 8 | | one price a leg, judged by its market's note | the trigger | | |
| `xn` | 40 → 64 and leg k | | k | low, high, time, expiry, fee, k, keepLo, keepHi; the chain before leg k and leg k | | |
| the ticket's `h` | hash | | k and leg k's identity | the keeps bound, no units | birth bound | |
| moving 138..156 | 18 | | | | the birth, 16 bytes in two numbers | no number left; none needed |
| the stater's time after a step stands | 8 | t0 + max delay + period + 1, made odd | | | | |
| the count, 157 | 8 | | n up to 6 | | | counts a token leg; no new digit |
| a leg's length | | futures and options cut | | | | 111, 129, 138 option, 144 token |
| the fixed part's tag | | | 34, several legs behind | | | 35, a token position |
| a reserve row's key | 60 | | one leg a row | | | market, day, code, strike |
| a reserve's ledger 53..61 | 8 | | | | | kept nothing, for options stage 2 |

**The rule that ties them.** A statement says at most one cut: one leg, its scale, its units, in the header. The trace's
row of that leg carries the cut in its second chain. The rest of the statement path reads the position after the
statement from the last row, whatever the kind. Section 3.1 gives the reasons.

What changes against today in `said`:

- 91..108 was "the leg leaving's scale and limit, else nothing". It is now that where 16..24 names a leg, and the cut
  otherwise.
- P1 and P2 cut with 100..108 at nothing, meaning the one leg. Now k is said: 1 for one leg.

## 2. A default in steps (item 1)

### 2.1 The rule

**Who.** Only the other side's key. A step is a liquidation, which is that side's statement (U2 (iii)). No stranger
states one, and the side itself states none.

- The side may still part its own leg while it stands between its line and its floor (review IR16-1's dead band).
- Below its line it parts nothing. It is the other side's to step.
- On the 249 form, only a side in the position is stepped, in cells a and b. A side behind is never liquidated in the
  position. Its reserve is called by the note it cannot pay. Cell c has no liquidation.

**When.** As a liquidation: L stands below its line on the whole position at the stated prices. Its due is below the
maintenance less the tolerance of its notional, with what it keeps whole. This is the built test (`KpfBiAnswerClose`,
`KpfBiAnswerCloseBehind`).

**How much.** One leg k, any leg (the stater chooses). The cut u is the least number of base units of leg k that leaves
L at or above its floor on what stays, after paying the fee:

```
D - fee(u) >= ceil((mmr + g) (N - w_u) / 10,000) + extra
fee(u) = min(max(floor(liq w_u / 10,000), FEE_MIN), floor(liq N / 10,000)),   w_u = quoteAt(u, sc_k, p_k)
the least: the rule holds at u and fails at u - 1
```

In notional the cut is `w* = ((mmr + g) N - D) / ((mmr + g) - liq)`, about 1/0.05 of the gap. At the line,
D = (mmr - g) N, so w* = 2g N / (mmr + g - liq) = **a fifth of the notional** (c). The rule uses neither the counter
margin nor the ask: the target is the line's mirror, one tolerance above the maintenance. D is L's due at the stated
prices, and `extra` what L keeps whole, each counted as the line counts them (`KpfBiAnswerClose`).

**The least fee (STEP).** Below about 20 KAS of notional (37 KAS behind a reserve) the fee on the cut does not pay the
stater's costs (2.6). So the fee has a floor:

- `FEE_MIN` is the measured cost of a step (2.6): **0.0196 KAS on the 183 form, 0.0368 KAS on the 249 form**
  (1,960,000 and 3,680,000 sompi, a constant of each form's scripts).
- The fee is the greater of `floor(liq w_u / 10,000)` and FEE_MIN, and never more than the whole liquidation's fee,
  `floor(liq N / 10,000)` (N the greater of the two sides' notionals in the last row, as the whole's).
- The least cut counts this fee: the rule above holds at u with fee(u) and fails at u - 1 with fee(u - 1), two floors
  and two fees.
- Where FEE_MIN is at least the whole's fee (`floor(liq N / 10,000) <= FEE_MIN`: a notional up to 3.92 KAS on the 183
  form and 7.36 KAS behind a reserve), the whole liquidation is allowed, not refused. A step there is still right, at
  the whole's fee.

**When the whole.**

- A step restores only where D is above the fee on the whole, liq N.
- Where w* exceeds every leg's notional less one base unit, no single cut restores, and the whole is liquidated as now.
- **A whole liquidation is answered WRONG where a step of the largest leg would restore**, unless the least fee allows
  the whole (above). Build STEP-LEGS made it a step of any leg (gap A, "STEP-LEGS", SL.2); this bullet is the rule as
  STEP built it.
  - The largest leg is the first row whose leg adds the most to either side's notional: the `wl` that
    `KpfBiAnswerClose` already computes for R6 (b).
  - The step tested is the deepest one: n_l - 1 of its n_l units, at its row's price, with its fee. A leg of one unit
    has no step.
  - So the close answer needs the leg's units and scale. On the 183 form it is shown the largest leg and the chain
    before it (`lk`), opened against that row's chain, as a ticket's leg is opened (4.2). On the 249 form of one leg
    `said` already holds them: the scale at 91..99 and B's units at 108..116, which the row answer holds to the leg.
  - A step of another leg may restore where the largest's does not (a coarser unit). The whole is then allowed: the
    refusal errs only toward allowing the whole, never toward a position neither stepped nor liquidated.
- This turns STEP2-LEGS 3.5's R6 predicate from a fee into a refusal, as that section foresaw. R6's fee (the largest
  leg's) leaves: a whole liquidation's fee is again liq N of the summed notional.
- Without it the stater would always take the whole: four to five times the fee, below.

**What the stater gets.**

- The fee, fee(u) above, out of L's margin. This is the said amount (8..16), as for a whole liquidation.
- On the 183 form, also its own margin on the cut units. Its margin is scaled by (N - w_u) / N, rounded up, and the rest
  f is paid to its key with the fee, in one entry. This is the margin a close of the u units would pay it. It keeps W's
  margin a unit, so L's next false close stakes against what it did before (2.5).
  - Where the fee and f together are below a payment (0.1 KAS), no entry is written: the fee goes into W's margin in the
    position and f stays there. The position then holds what it held.
  - f is no more than leaves the position a note's least, as for a part.
- On the 249 form W is behind. Its reserve's floor falls by the piece's, as P2 takes a piece out. The fee is the amount,
  paid to W's key at the apply with its bond, as a mark's amount is paid. Fee and bond together are always a payment.

**What L keeps.**

- Its whole margin, less the fee.
- Every leg entered again at its stated price, with leg k cut.
- Both counter margins scaled by (N - w_u) / N, rounded up.

**L's time and L's tickets** (the principle of 4.1: a ticket follows its position through everything others do, and
only the side's own operations end it).

- A step is W's statement, not L's operation. So it writes W's time alone. **L's time is not raised**, and L's tickets
  stay live on what remains: each level still keeps at most its units of leg k. A level whose keep is at or above leg k's
  units after the cut cuts nothing and never fires; the other level, and the stop of the whole, stand.
- **Nothing in a step needs L's time raised for safety.** The argument, against what a raised time would hold back:
  - *L's own statements.* After the step L stands at its floor on what stays. It withdraws nothing (its most is its
    due less its floor), and a part or a close of its own is judged by the same answers as before the step: a close by
    the close rule, a part by its floor on what stays after the fee and by W's line. None of them takes anything from
    W that a statement of L's on any position at its floor could not.
  - *L's tickets.* A close through L's ticket ends the position with each side its due at a true price, the fee out of
    L's due. A part through it cuts leg k to the level's keep and is judged as L's own part. Both are what L asked
    before the step, and W's share is computed, not stated.
  - *A dead ticket brought back.* This was (D)'s purpose: re-struck entries let a ticket bound to entries fit again
    (EXIT-ONE 2.2 (c)). The ticket binds no entries, units or margins now (4.2). Nothing a step writes is bound, so
    nothing can make a dead ticket live or a live one fit another position.
  - *Races.* A step and a close or part of L at one grid time race on the same position: the first to land spends it,
    and the other's statement binds a position that is gone.
  - *The bound position.* A step that does not stand (void, WRONG, lapse) gives back the position with W's time at
    t0 + 2,601 and L's as it was. L's ticket was live on it throughout, as on any position W stated on.
- Raising L's time would only end L's stop-loss at the moment L stands at its floor, when it needs it most. That is
  what the principle forbids.

**The stater's time.**

- Where the step stands, the position after carries the stater's time as `t0 + max delay + dispute period + 1`, made
  odd: t0 + 701 at the reference terms, the mark's give-back time. The stater may step again, or liquidate the whole,
  from the next grid time: about 80 s.
- Where the step does not stand (void, wrong, lapse), the bound position comes back with t0 + 2,601, as for every
  statement.
- A step needs L below its line at a true price. After a step L stands at its floor, so the next step needs another
  adverse move of about 1 % of the price (c). The shorter time does not let a stater step at will.

**Why steps add no new risk for W** (the answer to "W carries the rest's gap risk between steps").

- After a step L stands at its floor on what stays: its due is the maintenance and the tolerance of the notional left,
  to a base unit. That is the state any side can put itself in at will, at any time, by withdrawing to its floor
  (`position withdraw`, its most). W carries that gap risk on every position it holds, from the match on.
- So a step leaves W no position it could not have been left with by L's own withdrawal. The rest is smaller, and L's
  margin on it is the same rate.
- W's next step is possible from t0 + 701, the next grid time after the step could first be applied. After any other
  statement of W's, a fresh liquidation waits for t0 + 2,601. Between steps W watches a position at its floor, and acts
  on it sooner than on any other.
- What a step does add is a position that goes on past t0 where a whole liquidation would have ended it at t0. The move
  after t0 on the rest is the same move a position at its floor carries; the dispute period of the step (60 s) is the
  dispute period of the whole liquidation too.

**Example, P183 (c).**

| A's price | A's due | Cut (of 10) | Fee | A keeps | B is paid | B keeps | Whole instead: A paid, fee |
|---|---|---|---|---|---|---|---|
| 9.42 | 4.20 | 2.0828 (20.8 %) | 0.0981 | 4.1019 on 7.9172 | 3.3889 | 12.5092 | 3.7290, 0.4710 |
| 9.40 | 4.00 | 2.4894 (24.9 %) | 0.1170 | 3.8830 on 7.5106 | 4.1000 | 12.0170 | 3.5300, 0.4700 |
| 9.30 | 3.00 | 4.5484 (45.5 %) | 0.2115 | 2.7885 on 5.4516 | 7.9438 | 9.2677 | 2.5350, 0.4650 |
| 9.20 | 2.00 | 6.6522 (66.5 %) | 0.3060 | 1.6940 on 3.3478 | 12.2799 | 6.0261 | 1.5400, 0.4600 |
| 9.10 | 1.00 | 8.8022 (88.0 %) | 0.4005 | 0.5995 on 1.1978 | 17.1247 | 2.2758 | 0.5450, 0.4550 |
| 9.05 | 0.50 | 9.8950 (99.0 %) | 0.4477 | 0.0523 on 0.1050 | 19.7431 | 0.2047 | 0.0475, 0.4525 |
| 9.045 | 0.45 | none restores | | | | | 0.0000, 0.4500 (the whole) |

What a step saves L against the whole is the fee on what stays: 0.353 KAS at 9.40. It also keeps three quarters of its
leg. Deep steps leave small positions (0.105 units at 9.05). Each is stepped again or closed whole by the next move.

The least fee does not bind on P183: its fee at the line is 0.098 to 0.448 KAS, above both floors. **Small books**
(c: P183 scaled, A long at 10 with as many KAS a side as a tenth of the notional, A's price 9.40):

| Notional at 10 | Form | Cut (share) | Fee: liq w_u, the floor's | Without the floor: cut, fee | The whole's fee | The whole |
|---|---|---|---|---|---|---|
| 100 | both | 2.4894 of 10 (24.9 %) | 0.1170, 0.1170 | the same | 0.4700 | refused |
| 20 | 183 | 0.4979 of 2 (24.9 %) | 0.0234, 0.0234 | the same | 0.0940 | refused |
| 20 | 249 | 0.5238 of 2 (26.2 %) | 0.0246, 0.0368 | 0.4979, 0.0234 | 0.0940 | refused |
| 10 | 183 | 0.2642 of 1 (26.4 %) | 0.0124, 0.0196 | 0.2489, 0.0117 | 0.0470 | refused |
| 10 | 249 | 0.2975 of 1 (29.7 %) | 0.0140, 0.0368 | 0.2489, 0.0117 | 0.0470 | refused |
| 7.5 | 249 | 0.2379 of 0.75 (31.7 %) | 0.0112, 0.0352 (the whole's) | 0.1867, 0.0088 | 0.0352 | allowed |
| 5 | 183 | 0.1511 of 0.5 (30.2 %) | 0.0071, 0.0196 | 0.1245, 0.0058 | 0.0235 | refused |
| 4 | 183 | 0.1269 of 0.4 (31.7 %) | 0.0060, 0.0188 (the whole's) | 0.0996, 0.0047 | 0.0188 | allowed |

- Where the floor binds, the cut is larger, since the fee is counted: up to 27 % more units on these books (0.1269
  against 0.0996 at 4 KAS). L still keeps 68 % of its leg or more.
- Where the floor reaches the whole's fee the whole is allowed, and a step there pays the whole's fee: the stater is
  paid the same either way, and L keeps its leg where it is stepped.

### 2.2 The bytes

- **The statement** is kind 3, with `said`'s cut (91..116) and 16..24 nothing. On the 183 form, `outs` is computed as a
  withdrawal's (review T29-6):
  - first, the position after (flag 0), the stater's time in it t0 + 701 (2.1);
  - then one payment to the stater: the fee and its margin on the cut units, where together a payment; else no entry,
    the fee in W's margin.
- **On the 249 form** `outs` is flag 3: the position after, applied with the reserve behind, as a mark is, the stater's
  time in it t0 + 701.
- **The whole's refusal** needs the largest leg's units and scale. `KpfBiAnswerClose` gains one argument, `lk`: the
  chain before the largest leg and the leg (143 or 161 bytes), shown for kind 3 and opened against that leg's row. A
  close (kind 4) shows nothing there. `KpfBiAnswerCloseBehind` reads them in `said` (one leg).
- **The withdrawal answers** gain one argument, `kind` (2 or 3), after `moving`: their change hashed the kind 2 they
  were written for.
- **No piece least of a part** (review IR19-3: the tolerance's share of N and 0.2 KAS) holds a step. Its least is the
  rule's, which the stater does not choose. Held to 0.2 KAS, a step whose least piece is smaller could not be stated,
  while its whole is refused: a position neither stepped nor liquidated. At the reference terms that needs N below
  about 1 KAS, where the least fee allows the whole anyway; at a tolerance of a few basis points it would not.
- `bond` is the built rule for kind 3. `asked` is the mark's: L's gain where L won (W's reserve pays it), nothing
  otherwise.
- Nothing else is new. The kind stays 3, so the shared row, price, dispute, void and lapse scripts take a step as they
  take every kind 3. Each of them handles kinds 2 to 4 (`KpfStmtAnswerRow` 198-199, `KpfStmtVoid` 178, 203,
  `KpfStmtDisputePoint`'s lapse).

**The guard that a new kind would have saved.** `KpfBiAnswerClose`, `KpfBiAnswerCloseBehind` and
`KpfBiAnswerCloseLegsBehind` answer kinds 3 and 4 as ends. Shown a step, they would find its outputs are not an end's
and answer it WRONG.

- So each of them `require`s that a liquidation says no cut. It then cannot be used against a step.
- A close (kind 4) that says a cut (16..24 nothing, 108..116 something) is not stated since review A24A-3 (decision 361 of
  `docs/DESIGN-STAKE-CAP.md`): row k's answer reads the cut of its leg, and a cut far below nothing passed 64 bits there.
  Were one stated it is answered WRONG by them, not refused. Refused
  by every end answer, its point 0 would be answered by nobody and lapse, the stater's bond back: a free hold of the
  position (found in build STEP).
- The two withdrawal answers take kind 3 only with a cut.
- A step is answered at point 0 by `KpfBiAnswerWithdraw` or `KpfBiAnswerWithdrawBehind`, which hold the cut's
  arithmetic.

### 2.3 The scripts (build STEP, after build L)

| Script | Now (m) | Change | Mine | Four times | Stack now (m) → after (e) |
|---|---|---|---|---|---|
| `KpfBiState` | 3,418 | kind 3 with a cut: the outputs computed, the stater's payment, its time after | +250 | +1,000 | 134 → about 145 |
| `KpfBiAnswerWithdraw` | 3,094 | kind 3 with a cut, below | +400 | +1,600 | 122 → about 132 |
| `KpfBiAnswerClose` | 3,505 | refuses a cut; the whole WRONG where a step of the largest leg restores | +150 | +600 | 121 → about 125 |
| `KpfBiStateBehind` | 4,276 | kind 3 with a cut, flag 3, L's margin less the fee | +200 | +800 | 120 → about 130 |
| `KpfBiAnswerWithdrawBehind` | 3,281 | kind 3 with a cut | +400 | +1,600 | 114 → about 126 |
| `KpfBiAnswerCloseBehind` | 3,438 | as `KpfBiAnswerClose`, one leg | +150 | +600 | 121 → about 125 |
| `KpfBiApplyWithdrawBehind` | 6,163 | kind 3 taken, and the give-back writes the stater's time where the statement wrote it: both in build L | | | 190 (m, section 8) |

**The withdrawal answers, of kind 3 with a cut.** They check five things.

1. The stater is W's key, and L is below its line on the whole, as the close answers test it. On the 249 form L is the
   side in the position and W the side behind; with both behind (cell c) a step is WRONG.
2. u is the least:
   - at u, D less fee(u) stands at the floor on N - w_u;
   - at u - 1, D less fee(u - 1) does not.
   These are two floors and two fees, each fee with its floor and its cap (2.1). Rounding makes "the least" exact only
   to a base unit or two, worth sompis.
3. The fee is fee(u), the said amount.
4. The stater's margin share is f = m - ceil(m (N - w_u) / N). It is split above 2^31 as P1 splits it, with N in place
   of n. Where the fee and f are less than a payment, f is the fee's negative: the fee goes into W's margin.
5. W's own line is not asked: W may step L whatever W stands at.

The outputs are a withdrawal's: L's margin less the fee, W's less f, the asks scaled, the root from the last row, W's
time t0 + 701.

**The close answers, of kind 3.** They `require` that the statement cuts nothing (16..24 names a leg, or 108..116 is
nothing), so they cannot answer a step. A whole liquidation is WRONG where `floor(liq N / 10,000)` is above FEE_MIN,
the largest leg has two units or more, and D less fee(w) stands at the floor on N - w for w its n_l - 1 units at its
row's price. R6's fee leaves: the fee is liq N, L's margin at the most, as before R6.

**The 249 apply.** It applies a step as it applies a mark:

- L's loss goes into W's reserve. W's reserve is the receiving one: `free' >= 0` alone.
- The piece leaves W's row.
- The fee is paid to W's key as the amount.

It needs no step-specific code beyond build L's two changes. Its `stood` hashes the kind it is shown, 2 or 3. Its
give-back writes the stater's time where the statement wrote it: today it writes the side said's, which for a step is
L's.

**A hole in the first writing, closed in build L.** A whole liquidation on the 249 form is kind 3 too, with a note of
flag 0 that `KpfStmtApply` applies. An apply that took kind 3 by the kind alone could be shown such a liquidation once it
stood. Its give-back path, or `back` one grid later, would then give the position back and undo the liquidation, a
liquidated side's escape at the cost of a transaction. So the apply and its `back` take a statement only where its
first entry is flag 3: a mark, a part or a step, which `KpfStmtApply` refuses. The give-back writes the stater's time
where the bound position has the stater's key at a side's place and that side's time is the statement's (t0 + 2,601).
A stranger has no place, so nothing is written. Matching the time alone could also lower the other side's time, where
that side's own statement of the same t0 had come back.

### 2.4 With marks, parts, tickets, exits and the exposure rule

- **Marks and parts.** A step is a part stated by the other side, with L's margin kept. It enters every leg again at its
  price, as a mark does. A step and a part, or a step and a mark, at one grid time race: the first stands.
- **Tickets** (second writing, section 4). An applied step writes W's time alone, so L's ticket stands on what stays
  (a part-level whose keep is now above leg k's units cuts nothing and never fires; the loop says so). L's ticket could
  not be executed below its floor anyway: another key's exit there is WRONG, on the 249 form by IR12-5 and on the 183
  form by the close's rule. After the step L stands at its floor, where an exit is taken again.
- **Exits.** L's own close below its floor is refused on the 183 form, as now. On the 249 form L pays the fee, its own
  choice. A step and an exit of one grid time race.
- **The exposure rule.** A step is no entry: no order, no rest, no unit added. W's reserve takes a piece out at the new
  entry, as P2 takes one.
- **The sort.** A stepped position is a position of one leg or more. `KpfBiOut` takes it like any other (S1: one leg).
- **A called reserve of the stater** (review IR22-9, a note; it holds). A step behind a reserve is applied with the
  stater's reserve, which receives L's loss; where that reserve is called the apply gives the position back, and the
  whole is answered WRONG wherever a step restores. So W, whose reserve is called, neither steps nor liquidates L below
  its line. The position is still ended: once called, anyone closes the called side's positions at their prices (the
  loops of the owner, the counterparties and the claimants do), L is paid its due and W no fee. A step is given back
  for its stater's reserve's own state (called, or short of its floors after it), never for L's; the fee forgone is W's,
  whose reserve failed.
- **A price a market, each row by its own leg** (review IR22-1 and IR22-5, the tool). The 183 loop steps and liquidates
  a position of several markets at one grid time, each leg's market's reading of that time (`position liquidate
  --prices`), and moves each row against the stater by its own leg's direction: two legs of one market in opposite
  directions (merged, not yet netted) say two prices, each within g of the other (R12). Its job `exits` states a
  ticket's execution and a side's own close the same way.

### 2.5 Security, in numbers

**A lied step, P183 (c).**

- B states a price below the truth, so that A looks below its line, and steps.
- B gains the lie on the cut units and the fee.
- The lie on the units that stay comes back to A at the truth, because they are entered at the lied price.

| The truth 9.50 (A not liquidatable) | Cut | B gains | Bond | Break-even |
|---|---|---|---|---|
| lie 9.42 | 2.083 | 0.265 | 2 | 0.117 |
| lie 9.30 | 4.548 | 1.121 | 2 | 0.359 |
| lie 9.20 | 6.652 | 2.302 | 2 | 0.535 |
| lie 9.10 | 8.802 | 3.921 | 2 | 0.662 |
| lie 9.06 | 9.675 | 4.696 | 2 | 0.701 |
| lie 9.045 (no step restores) | the whole | 5.000 | 2 | 0.714 |

- **A lied step nets toward a lied whole liquidation, never past it.** This is P1's rule for parts, again.
- On P249 the bond is 1 KAS: 0.209, 0.529, 0.797, against the lied liquidation's 0.833.

**With the least fee** (c; the books of 2.1's small-book table, the truth 9.50; the bond is a note's least, 0.2 KAS, on
each of these books but the first):

| Book | Lie 9.42 | Lie 9.30 | Lie 9.10 | The lied whole at 9.045 |
|---|---|---|---|---|
| 183, 100 KAS | 0.117 (no change) | 0.359 | 0.662 | 0.714 |
| 183, 10 KAS | 0.159 (0.117 without the floor) | 0.359 | 0.662 | 0.714 |
| 183, 5 KAS | 0.131 (0.062) | 0.255 (0.219) | 0.495 | 0.556 |
| 183, 3.5 KAS: the whole allowed | 0.182 (0.044) | 0.301 (0.164) | 0.438 (0.407) | 0.467 |
| 249, 20 KAS | 0.267 (0.209) | 0.529 | 0.797 | 0.833 |
| 249, 10 KAS | 0.224 (0.117) | 0.401 (0.359) | 0.662 | 0.714 |
| 249, 5 KAS: the whole allowed | 0.241 (0.062) | 0.381 (0.219) | 0.527 (0.495) | 0.556 |

- The floor raises a shallow lie's break-even on small books: the liar is paid at least the floor, on a bond of a
  note's least.
- It never passes the lied whole of the same book. fee(u) is at most the whole's fee, and the lie on u units is less
  than on all of them: a lied step at any lie gains less than a lied whole at that lie, which gains less than at the
  deepest lie.
- Where the whole is allowed (3.92 KAS on the 183 form, 7.36 behind a reserve), a shallow lie may take the whole. Its
  gain is the lie on all units and the whole's fee: on 3.5 KAS at a lie of 0.08, 0.044 KAS against a bond of 0.2.
- *Corrected after review IR22-8 (this sentence predated the price band, IR13-11):* a shade in the stater's favour is
  answered RIGHT only within the committee's spread (10 basis points at testnet, 12 at the most a citation carries) of
  the band's narrow end, not within the tolerance: B at 9.4227 against a truth of 9.47, 50 basis points in B's favour,
  is answered WRONG and loses its bond. The shade a stepper keeps is the spread, and the members' disagreement where a
  price is proved neither way (a dispute of it lapses: no gain, the step undone, the stater's time written). The line at
  the maintenance less g is then wider than a shade needs, which errs toward L. The arithmetic of 2.1 and the scripts do
  not move.

**The next false close after a step** (IR19's measure; c, P183 at 9.40):

| | A's lie takes B's | Its bond | Break-even | B's lie takes A's | Break-even |
|---|---|---|---|---|---|
| before, no step | 16.000 | 2 | 0.889 | 4.000 | 0.667 |
| a settle of B's gain instead | 16.000 | 1.0 | 0.941 | 4.000 | 0.800 |
| after the step (B paid its margin on the cut) | 12.017 | 0.777 | 0.939 | 3.883 | 0.833 |

- A step leaves the next lie where a settle of the same gain leaves it.
- Paying W its margin on the cut units (IR19-2's rule, turned to the stater) is what keeps A's next lie at 0.939. With
  B's 16 KAS left whole against the same bond of 0.777, it would be 0.954.
- On P249, B's false close against A is 0.800 before and 0.838 after.

**Who can do what.**

- **A stranger** states no step.
- **An Executor** executes tickets. A step is not one.
- **The counterparty** is the stater. It may not cut more than the least: the answer refuses u where u - 1 restores. It
  may not take the whole where a step restores.
- **L** may cure by an addition before a step is stated. While a statement stands, the position is not there to add to,
  as for every statement.
- **A cut leg's scale stated falsely** makes row k WRONG (section 3).

### 2.6 Economics

- **Costs of a step** (m, the costs of a part, which a step is in transactions):
  - 183 form: statement 0.009974 KAS, apply 0.005611, copies 0.004: **0.0196 KAS**.
  - 249 form: statement 0.01278, apply 0.018012, three copies 0.006: **0.0368 KAS**.
- **The stater's fee** at the line is 0.1 % of the notional: 0.098 to 0.117 KAS on P183. Alone it covers the costs
  above 20 KAS of notional on the 183 form, and 37 KAS behind a reserve (c).
- **The least fee** (2.1) covers them below that: the fee is at least the cost of the step, 0.0196 or 0.0368 KAS, and
  at most the whole's fee. Where the floor reaches the whole's fee (3.92 and 7.36 KAS of notional) the whole is allowed,
  and the stater is paid the whole's fee either way.
- What L pays for it: on 10 KAS of notional on the 183 form, 0.0196 in place of 0.0124 KAS, and 0.0153 more of its leg
  cut (c). L still keeps the rest of its leg and the fee on what stays.
- **L's gain against the whole**: 0.5 % of what stays, 0.353 KAS at 9.40. L also keeps the leg's exposure.
- **The stater's fee against the whole**: 0.117 against 0.470 KAS. That is why the whole must be refused where a step
  restores.

## 3. Several legs (item 2)

### 3.1 The cut, written in the row

**The bytes.** `said` 91..99 is the cut leg's scale, 100..108 is k (1 to n), 108..116 is u. A row answer
(`KpfStmtAnswerRow`, `KpfBiAnswerRowHoldingFee`) of row i applies the cut where 16..24 is nothing and 100..108 is i:

- the said scale is the leg's, else the row is wrong;
- 0 < u < the leg's size, else wrong;
- the second chain is the chain before, then the leg's first 85 bytes, size - u, the leg's 93..103, the row's price,
  and the fee leg's tail (its clock moved by the whole ticks to t0, as now).

The sums of the row are of the whole leg, as now. So the other side's line, and the stater's own, are judged on the whole
(P1's decision 1; IR16-1).

**Why the row, and not the state script.**

- P1 and P2 computed the cut chain in the state and end scripts, from the one leg shown.
- With several legs, the legs after k would have to be shown and folded again in every script of the path.
- Written in the row:
  - The two row answers gain a few lines.
  - Every state script, end answer and apply takes the position after from the last row's second chain, as it does for
    a plain withdrawal.
  - No statement shows a leg. IR19-1 (an end's note written with a leg's bytes for its root) is closed by construction.
  - `KpfBiState`'s and `KpfBiStateBehind`'s `form` of 201 or 219 bytes is gone. Every statement shows the terms and the
    root.
- The trust is a withdrawal's. The second chain is stated and judged at row k's point, as every other row is.

**The arithmetic with no leg shown.**

- The state script reads the cut leg's scale from `said`, and its price from row k.
- w_u = quoteAt(u, sc_k, p_k).
- The least is checked: w_u 10,000 >= N g, and w_u >= 0.2 KAS. For one leg this equals IR19-3's u >= n g / 10,000, to
  rounding.
- Both counter margins, and IR19-2's f, scale by **(N - w_u) / N rounded up, the notional that stays**, in place of
  (n - u) / n. One rule serves one leg or six. For one leg the two differ by a sompi at the most (quoteAt rounds each
  part down).
- A price past the limit, or a scale stated falsely, makes row k WRONG. A quoteAt that passes 64 bits implies one of the
  two, so the disputer takes row k's point.

**One leg at a time.** A statement cuts one leg. Several cuts are several statements, each holding the position for its
life and writing the stater's time. A list of cuts would need a list in `said`, and a row answer that searches it.

### 3.2 One price a market, and the answer of several prices

- **Rows keep one price a leg**, as built.
  - A position of four markets is stated at four prices of one grid time.
  - Each row is judged at its point 2i against the committee's note for its own leg's market (the built price answers).
- **Two rows of one market** may say two prices, each within g. This is review R12, as built.
  - The tool nets first and states one price a market.
  - The script does not hold them to one. That would need the row answer shown the row before's leg, so the shared row
    answer would change for a case the tool removes.
  - The shade on two unnetted opposite legs of one market is g of each leg's notional (c: 1 KAS on 200 KAS of gross
    notional). The other side's loop nets them (`KpfBiNet` by nobody's signature) before it matters.
- **Behind a reserve, one leg a market** for a mark, a part or a step of several legs. The apply holds each leg to its
  own row, so there it is one price a market by construction.
- **The ticket's trigger reads row k**, the row of the leg the ticket names, not the first row. A ticket on a position of
  two markets fires on its own market's price.

### 3.3 Marks, parts and tickets of several legs, by form

- **The 183 form.** A withdrawal (kind 2) of n legs is built. A part of any leg k is built by build L, with nothing more
  than the row and the three changes of 3.1.
- **The 249 form, one side behind (cells a and b).**
  - `KpfBiStateLegsBehind` takes kind 2, flag 3, as `KpfBiStateBehind` does for one leg.
  - The end is `KpfBiAnswerWithdrawBehind`, which build L lets take the fixed part of several legs (tag 34) and a count
    of n.
  - The apply is a new script, `KpfBiApplyWithdrawLegsBehind`. It holds legs of one market a row (the tool nets first),
    at most four, and their 111 or 129 bytes by a mask.
  - For each leg it moves the leg's row: units, gross, entries, and `F` from its old entry to its new one.
  - It takes the cut piece out of the cut leg's row.
  - It adds up the reserve's gain by the price and its whole gain.
  - It runs the mark's test, with every row holding none of the position's legs counted whole and each leg's own row
    without the leg.
  - It checks the last row's gain and its second chain against the legs folded.
- **The 249 form, both behind (cell c), several legs: not built.**
  - The apply would show two reserves, and a companion of several legs would write the second.
  - The transaction would be about 23,500 bytes: the apply 12,786, the companion about 5,400 (e), two reserves of 750,
    the legs twice, the trace.
  - That is a transient mass of about 94,000 of 100,000 (e), measured at four a byte (m: 54,604 for the 13,651 bytes of
    the one-leg apply with both reserves).
  - Cell c of several legs closes whole or nets to one leg a position first.
- **Tickets.** The exit (kind 4) of several legs is built on all forms. Build L makes its trigger read row k, leg k
  shown and held to the identity the ticket binds. A ticket's part on a position of several legs behind a reserve is
  build LEGS's, through `KpfBiStateLegsBehind`.

### 3.4 Scripts, sizes and stacks

| Script | Build | Now (m) | Change | Mine | Four times | Stack now (m) → after |
|---|---|---|---|---|---|---|
| `KpfStmtAnswerRow` | L | 2,694 | the cut at row k | +150 | +600 | 113 → about 118 (e) |
| `KpfBiAnswerRowHoldingFee` | L | 2,978 | the same | +150 | +600 | 153 → about 158 (e) |
| `KpfBiState` | L | 3,418 | the cut by k, no leg shown (P1's leg form and chain out), the notional share; item 3's ticket; item 4's binding | +150 | +600 | 134 → about 140 (e) |
| `KpfBiStateBehind` | L | 4,276 | the same | +150 | +600 | 120 → about 126 (e) |
| `KpfBiStateLegsBehind` | L | 3,148 | the trigger row k, `xn` of 64, the binding | +80 | +320 | 133 → about 136 (e) |
| `KpfBiAnswerWithdraw` | L | 3,094 | the cut by notional share with the root shown; another key's part (item 3) | about 0: P1's leg code leaves | +200 | 122 → about 124 (e) |
| `KpfBiAnswerWithdrawBehind` | L | 3,281 | the same; a position of several legs | +100 | +400 | 114 → about 118 (e) |
| `KpfBiApplyWithdrawBehind` | L | 6,163 | kind 2 or 3; the cut read in the row's chain; the stater's time on give-back | 6,578 (m) | | 185 → **190 (m)** |
| `KpfBiStateLegsBehind` | LEGS | | kind 2, flag 3; a ticket's part | +500 | +2,000 | about 136 → about 145 (e) |
| `KpfBiApplyWithdrawLegsBehind` | LEGS | new | four legs, one a row | **12,786 (m)** | | **195 (m)** |

The heaviest transaction is an apply of four legs with one reserve: about 16,000 bytes (e) and a transient mass of about
64,000. The heaviest relayed so far is 15,514 bytes (m, MARK-LIVE 10). A match of two sides behind, both resting a part,
is 17,496 bytes at the engine (m, ONE-BOOK).

### 3.5 Security and economics

- **A lied part of leg k** nets the lie on the cut units of that leg. It moves the whole position's gain at the lied
  prices, with each row within g or disputed. That is P1's and P2's bound, with the cut leg in place of the one leg.
- **A lie on one market's row** of a position of several markets moves that leg's gain alone. The other rows are judged
  by their own notes.
- **The cut leg's stated scale and price** are row k's, judged there.
- **A stranger** states nothing on a position of several legs but a side's exit or a ticket's part through the side's
  note, and then at row k's price, judged by leg k's market's note. **An Executor** is held so too. **The counterparty**
  no longer ends the side's tickets by a part or a step (second writing, 4.1): it can only make a part-level dead by
  cutting leg k below its keep, at the cost of its statement and of cutting at least N g / 10,000 of notional (0.5 KAS
  on 100); the side's stop-all stands.
- **Costs.** A part of several legs on the 183 form costs a part's (0.0196 KAS, m) plus 112 bytes a row more in the
  statement (about 0.0002 KAS a row). Behind a reserve, an apply of four legs is about 16,000 bytes: about 0.032 KAS at
  the relay floor (e, scaled by bytes from one leg's apply, 0.018 KAS for 8,883 bytes, m).

## 4. A TP/SL that closes a part (item 3)

**Second writing** (9 December 2026, the founder's direction: limits are solved, not listed). The first writing cut a
level's units, ended the ticket at its part, and kept a side behind a reserve to whole-only tickets. This writing
replaces it: a level says what stays, the ticket outlives its part, and a side behind parts too.

### 4.1 The rule

**The principle** (the founder's goal, 9 December 2026): **a ticket follows its position through everything others do
(parts, marks, hand-overs, merges, the sort); only the side's own operations end it.** Every rule below and every byte
of 4.2 is held to it.

- **A level says what stays.** keepLo and keepHi are the units of leg k left after the level fires. The cut is
  u = n_k - keep, n_k being leg k's units now. Nothing (0) means the whole: an exit (kind 4), as built.
  - "Stop all at 9.60, keep 5 at 10.50" is one note.
  - A level that fired left leg k at its keep. The next time it cuts nothing, which the part's least refuses
    (w_u at least N g / 10,000 and 0.2 KAS). So a level fires once, and no state is written for it.
  - A keep at or above leg k's units cuts nothing either. That happens where the counterparty parted leg k or a net
    offset it. That level is then dead, and the other one stands. The tool says so.
  - For a long, the stop is low and the take-profit high. For a short, the other way. The script knows no direction.
    The time trigger (`after`) closes the whole.
- **The ticket binds what its leg is, not where it is.** A statement through it names the leg's place k (in `xn` and,
  for a part, in `said`); its trigger reads row k's price, and its part cuts leg k.
  - The state script is shown leg k and the chain before it, opened against row k's first chain.
  - It holds leg k's market, committee, scale, limit and direction to those the ticket binds. k itself is not bound.
  - So a merge that appends the other position's legs before the ticket's leg, or a net that moves it, leaves the
    ticket firing at the leg's new place. A net that changes what the leg is (its direction) leaves it firing on
    nothing until the side's loop places it again.
  - Where a position holds two legs of one identity (two of one market and direction, merged), either may be shown.
    A close is the same either way. A part cuts the leg shown to the keep. The tool nets such legs first (decision 5).
  - A side keeps one ticket a leg identity, a market and direction: on a position of several markets, one on each
    market's leg at that market's levels ("As built, a ticket a market", at the end).
- **The ticket survives a part.** Its `h` binds nothing that a part, a mark or the counterparty changes (4.2).
  - The statement that executes a part spends the note and writes it again under the id: same script, same state,
    same value, as an exit's does since IR14.
  - So after the part the rest keeps its stop with no gap, whether the side's loop is online or not. Nothing is
    renewed.
- **Executed by anyone**, through the note at the same place of `who`:
  - Where the time fired, or the fired level's keep is nothing, the statement is the side's close (kind 4), as built.
  - Otherwise it is kind 2 with the cut: `said`'s k is the ticket's, and its u is leg k's units less the fired
    level's keep.
  - The amount (8..16) is the ticket's fee. The state script holds it to `xn`'s fee. It is paid to the stater at the
    apply: on the 183 form, and for a side in the position, out of the side's margin, as a withdrawal's amount is; for
    a side behind its reserve, out of that reserve (below).
  - Nothing else leaves the side's margin: the gain at the price is settled into it and stays.
  - The other side, where it is in the position, is paid its margin on the cut units (IR19-2), as for any part.
  - It is the one exit's part, stated by anyone. Close and sell stay one exit: a part is never sold to a newcomer
    (dropped for good, PORTS-LIVE 3.7).
- **Who writes which time**, as for an exit:
  - the side's own key writes the side's time, and so ends its own ticket: its own operations take priority;
  - the counterparty's key writes its own time;
  - a stranger writes none.
- **EXIT-ONE's (D) is retired.** An applied withdrawal, mark or part raised the other side's time. That was so that
  the counterparty's re-struck entries could never bring a dead ticket back (EXIT-ONE 2.2, rule (c)).
  - The ticket binds no entry now, so (D) guards nothing.
  - Kept, it would end the side's ticket at every part or mark of the counterparty's, which is what this writing
    removes.
  - Without (D), the side's time moves only by the side's own acts (its statements, its hand-over) and by the match's
    stamp. A merge makes a fresh birth (item 4), which ends the tickets of both positions.
  - (D) never held anything back: a statement dated before an applied one lands past its max delay and is voided.
  - (D) also ended a leaver's offered-side note at the stayer's applied withdrawal, which closed review T34-2 for
    offers (EXIT-ONE, "As built"). Retired, T34-2 is as review T34 left it (low, no harm in coins): a note set aside
    by the stayer's re-strike is taken again where the entries are struck back. The leaver's loop cancels its notes
    of no position at once, and `--reoffer` cancels before it places. Found in the build.
- **What the end holds** (unchanged):
  - the side is not below its own line on the whole (IR16-1);
  - it keeps its floor on what stays after the fee;
  - the other side is not below its line on the whole (P1's decision 1). Where it is, the part is WRONG, and the
    side's loop steps the other side instead (item 1).
- **A side behind its reserve parts through its ticket**, in cells a, b and c (principle 8).
  - The statement is a mark of that side with the cut, stated by anyone through the note. The position pays none of
    the amount.
  - The apply pays the fee to the stater out of the side's reserve, beside its gain or loss. The reserve must hold
    its floors after both, or the part is given back and nobody is paid.
  - In cell c the reserve that pays the fee is the apply's own where the side's reserve is the paying one. Where it is
    the receiving one, it is the companion's (`KpfResSettleBilateral`), which reads the side and the amount from
    `said`, the statement it already checks.
- **"The user's own operations take priority and kill the user's own ticket"** holds. Every statement of the side's
  key writes its time; a hand-over of the side writes it and changes the key. An addition ends nothing, as built.

### 4.2 The bytes

- **`xn` grows from 40 bytes to 64 and the leg it names**: low, high, after, expiry, fee, k, keepLo and keepHi (8
  each), then the chain before leg k (32) and leg k (111, or 129 with a holding fee). It is 207 or 225 bytes. A
  statement of no note shows nothing there.
- **The note's state does not change.** k, the keeps and leg k's identity are bound inside its `h`, which
  `KpfOfferPlaceBilateral` does not read:

```
h = blake2b(terms(90) + i9(T) [+ push(sid)] + birth(9) + legK[0..84] + legK[93..102] + keepLo + keepHi)
```

- The terms are the position's ten terms, the form's first 90 bytes. T is the side's time with its push. sid is the
  reserve behind the side (the 249 form). `birth` is the side's own birth with its push, item 4's: A's 9 bytes at
  `moving[138..147]`, B's at `moving[147..156]` (one birth a side, the coordinator's change of 9 December 2026: in the
  sort each side carries its own birth into the new position, so both stayers' tickets survive, and so do the staying
  side's tickets through the other side's hand-over). `legK[0..84]` is the leg's market,
  committee, scale and limit with their pushes, and `legK[93..102]` its direction with its push. The keeps are 8
  bytes each. k is in `xn` and not in `h`: it says where the leg is on the position stated.
- The preimage is 217 bytes on the 183 form and 250 on the 249 form. A take's `h` hashes 216 or 282 bytes, so no
  exit's `h` is a take's.
- **Not bound**: the legs' units and entries, the root of the legs, both margins and counter margins, the
  counterparty's key, time, reserve and birth, the position cooldown, a fee leg's clock, and the leg's place k.
- The state script rebuilds `h` from `form`, the position and `xn`. It reads the trigger from row k, checks the shown
  leg against row k's chain, and checks the statement's kind and cut against the fired level.

**The trigger:**

```
a  = row k's price x 10,000                    (said[116 + 112 (k - 1) ..])
kp = 0 of kind 4; of kind 2, leg k's units less said's u, above nothing, said's k the ticket's
time fired:  kind 4, after > 0 and t0 >= after
low fired:   lo > 0 and a <= lo (10,000 - g/2) and keepLo == kp
high fired:  hi > 0 and a >= hi (10,000 + g/2) and keepHi == kp
```

Where the time and a level both fire, either statement is right. The first to land stands.

### 4.3 The scripts

All are in build L except the several-leg part behind a reserve, which is LEGS's.

- `KpfBiState` and `KpfBiStateBehind`: kind 2 or 4 through the note, `xn` and `h` as 4.2, leg k opened, the amount of
  a part held to the fee. `KpfBiStateBehind` lets a side behind take an amount only through its note, and then the
  position pays none of it.
- `KpfBiStateLegsBehind`: the same for kind 4. Kind 2 of several legs behind a reserve is LEGS's.
- `KpfBiAnswerWithdraw` and `KpfBiAnswerWithdrawBehind`: a kind 2 whose stater is not the side's key is a ticket's
  part, since only the note path states one. It cuts, its amount is the fee to the stater, and the side's floor holds
  after it. A side behind's amount is not out of the position.
- `KpfBiApplyWithdrawBehind`: pays the amount to the stater with its bond, as built. Where the side said is the side of
  the reserve shown, the reserve pays it: its held, its output and its free are less the amount. Its give-back writes
  no time for a stranger, by build L's change. Today it would write the side said's, which would hold the side's own
  close for a stranger's failure: the hole IR12-1 closed for exits.
- `KpfResSettleBilateral` (cell c): where its reserve's side is the side said, the same.
- The ends of a withdrawal and a mark (`KpfBiState`, `KpfBiAnswerWithdraw`, `KpfBiStateBehind`,
  `KpfBiAnswerWithdrawBehind`) drop (D).
- `KpfStmtVoid`, `KpfStmtApply` and the dispute take it unchanged. The void counts a stater of neither key's whole stake
  (`KpfStmtVoid.sil` 188-195), whatever the kind.

Sizes and stacks are in "As built, build L". Each statement through a ticket is 167 to 185 bytes longer than one by the
side's key (about 0.0004 KAS).

### 4.4 IR14-1 and IR14-5

- **A failed execution pays nobody** (IR14-1).
  - The execution writes the note again as it was.
  - The fee is paid only by the apply of a part that stood: on the 183 form by `KpfStmtApply`, which pays `outs`' entry;
    on the 249 form by `KpfBiApplyWithdrawBehind`'s applied branch.
  - On a void, a WRONG answer, a lapse or a give-back, the position comes back as bound (a stranger's statement: as it
    was), the reserves as they were, and the ticket stands.
  - A late stranger loses the void's cut: 0.475 KAS at a bond of 2 KAS (m, EXIT-ONE).
  - A part given back on the 249 form, because a reserve fails its test or cannot pay the fee, costs its Executor its
    transaction fees (about 0.031 KAS), and its bond comes back. Nobody gains, and the Executor's loop checks the test
    before it states.
- **The weight** (IR14-5). One note holds both levels. A ticket of 1 KAS weighs 40,000 grams, as now. An execution,
  whole or part, spends the note and writes it again at its value: no output is added. As built, the measure.

### 4.5 Security, in numbers (c, P183 with B holding 20 KAS)

A long 10 at 10, A 10 KAS, B 20 KAS. A's ticket: stop all at 9.60, keep 5 at 10.50, fee 0.2 KAS.

- The take fires at a stated price of 10.5262 or above. The stop fires at 9.5760 or below.
- At 10.53:
  - A's margin is 15.30 and B's 14.70.
  - The part of 5 pays B 7.35, its margin on the cut units. B keeps 7.35.
  - A keeps 15.10 after the fee.
  - Both asks scale to 2.50.
  - A's floor on what stays is 2.90. B's line on the whole is 4.74. The least is 0.53.
- **After the part the ticket stands.** Its stop closes the 5 that stay. Its take keeps 5 of 5 and cuts nothing again.
- **A lie by the Executor** needs row k's price past the level by g/2 at the committee's reading less the spread (IR12-3:
  q = g/2 proves the crossing). Disputed, it loses the bond of the side said, 2 KAS here.
- **The counterparty executing** takes its own favour within the spread: the exit's 0.20 KAS on 100 KAS (c, EXIT-ONE
  2.5). Now that is on the cut notional: 0.10 on 52.65.
- **The counterparty and the ticket.** It no longer ends the ticket by a part, a mark or a hand-over. A part of leg k
  that leaves fewer units than a keep makes that level dead, and the stop stands. That costs it its statement and the
  least of its leg (IR19-3). A step needs the side below its line.
- **The binding without the root.** The ticket fits every position with the same terms, side time, reserve, side's
  birth and leg k. Item 4's birth, one a side from that side's own order, makes that one position for the side.
  - Before BIRTH, the 249 form's 138..156 are the sentinels and the 183 form's are the prices promised. Two positions of
    one stamp, one key, one market and direction would then share a ticket. That is wider than IR14-2's twin, which
    needed the same units and entries too.
  - So build L does not go live without build BIRTH. The tool's guard of IR14-2 (`position exit --dir` refuses twins)
    stays until BIRTH removes it.
- **A net or a merge that moves the legs.** The leg is bound by what it is, not its place, so the ticket follows it.
  A net that changes what the leg is leaves the ticket firing on nothing until it is placed again.
- **Holding a side behind with failing parts** (low). A stranger can state a part through a ticket whose reserve will
  fail at the apply. It is given back at about 0.031 KAS a round, and it holds the position for about a dispute period
  and a grid while the trigger holds. The side's own close lands between two rounds. Its loop also sees the reserve
  fail at the level and puts a whole exit there instead.

### 4.6 Economics

The Executor is paid the ticket's fee (0.2 KAS by default, the tool's bound as now). Its costs:

- on the 183 form, the statement through the note (about 0.045 KAS with the ticket written again, m: IR14-5) and the
  apply (0.0056, m);
- on the 249 form, the apply is 0.018 (m).

The side pays the fee and nothing more: the ticket stands after the part, so no `replace` follows it (0.0434 KAS saved,
m). Against closing all and entering half again (a second spread, about 0.06 KAS on 50 KAS, and the fees of a close and
a match, PORTS-LIVE 3.5), a take-profit of half costs the side about 0.2 KAS where an Executor runs it. Where the side's
own loop parts by its own key instead, it costs about 0.06 (a part's 0.0196 and, since its own act ends the ticket, the
next ticket's 0.0434, m).

## 5. A position's birth (item 4)

As built, the birth is one a side, a merge hashes nothing, and an order carries a chained seed: "As built, build
BIRTH", at the end, holds over this section.

### 5.1 The mark

- **Bytes 138..156 of both moving parts**, today A's and B's prices promised, become **the birth**: two numbers of 8
  bytes with their pushes.
- No script reads the prices promised. A match writes them. A merge writes the sentinels. A net that leaves one leg
  writes them again. The 249 form keeps them at the sentinels always.
- The birth's writers:
  - **A match** (`KpfOrderMatch`, `KpfOrderMatchBehind`) writes the first 16 bytes of `blake2b(outpointTxId(j1) +
    outpointIndex(j1) + outpointTxId(j2) + outpointIndex(j2))`, its two orders' inputs. An outpoint is spent once, so
    no two matches share one. Neither participant chooses both halves.
  - **A merge** (the four) writes the first 16 bytes of `blake2b(birth1 + birth2)`.
  - **Every other script carries it**: hand-overs, offers taken, additions, statements and their ends, voids, applies,
    nets, parts, steps, and the sort's out (`KpfBiOut`, designed: R takes P's birth, Q' takes Q's).
- **Unique while the position lives.** Each output carries the birth of one position it spends, or a fresh one. No script
  writes two live outputs with one birth: the out's R and Q' take two.
- **The ticket's `h` binds it** (4.2). So does an offered side's note, which binds the moving part's 183 or 249 bytes
  with only the margins, the position cooldown and the other side's time zeroed.

**IR14-2's book** (m: `ir14_2_one_ticket_fits_two_positions_of_one_stamp`). A's orders landed at 7,001 and 7,002,
matched with B's (6,900) and C's (6,950). Both positions are stamped 7,002. Their births are two hashes of two different
outpoints, so A's ticket of the first is refused on the second.

### 5.2 Scripts

| Script | Build | Now (m) | Change | After | Stack now → after |
|---|---|---|---|---|---|
| `KpfOrderMatch` | BIRTH | 3,029 | the birth in place of the prices promised (their arithmetic out) | about 3,000 (e) | 93 → about 96 (e) |
| `KpfOrderMatchBehind` | BIRTH | 4,530 | the birth in place of the sentinels | +60 / +240 (e) | 117 → about 120 (e) |
| `KpfBiMerge` | BIRTH | 2,445 | `blake2b` of the two births | 2,473 (m, a trial) | 172 → 169 (m) |
| `KpfBiMergeBehind` | BIRTH | 2,970 | the same | 2,998 (m) | 188 → 185 (m) |
| `KpfBiMergeHoldingFee`, `KpfBiMergeHoldingFeeBehind` | BIRTH | 2,599, 3,111 | the same | +28 each (as measured on the two above) | about as now |
| `KpfBiNet`, `KpfBiNetHoldingFee` | BIRTH | 3,843, 6,902 | the birth carried; the prices promised no longer computed | about -250 each (e) | 148 at the most |
| `KpfBiState`, `KpfBiStateBehind`, `KpfBiStateLegsBehind` | L | | `h` binds 138..156 | +6 each | as 3.4 |

No reader changes. The answers, applies, hand-overs, offers and voids copy the bytes as slices. `KpfResTakeLeg` is shown
the moving part the match writes.

**The model, the tool, the Indexer.**

- The birth is computed from the match transaction's inputs and carried by every builder.
- The Indexer rebuilds it from the chain: the outpoints are on chain.
- `exit::hu_183` and `exit::hu_249` take it.
- The tool's guard of IR14-2 is then needless and leaves: `position exit --dir` no longer refuses twins.

### 5.3 With merges, parts, the sort and the first landing

- **Merges.** A merge makes a fresh birth.
  - So a merge and a net back to the first position's leg does not bring back that position's dead ticket. That was the
    one way IR12-9 left open by acts of nobody's signature (EXIT-ONE 2.2: "merged and netted away").
  - A merge ends both sides' tickets by that fresh birth: the ticket binds no fixed part since the second writing of
    section 4.
- **Parts and steps** carry the birth. A ticket stands through them, but the side's own (its own statement writes its
  time). No act regrows a cut leg but a merge, which makes a fresh birth, so a part-level that fired never fires again.
- **The sort** (`docs/DESIGN-SORT-LIVE.md` 12.2). R carries P's birth, so X's ticket survives the out as that design
  wants. Q' carries Q's. The out writes two births, both live before. S1's rules are otherwise as written.
- **The one book's first landing** (`docs/DESIGN-ONE-BOOK.md`, "As built, the corrections of review IR20"). An order's
  `first` is its first landing, carried into each rest of it. It decides which order rests. It is not a birth:
  - two fills of one order carry one `first`;
  - orders can land at one DAA score.
  The outpoint of each rest is new, so the two fills' positions have two births. Births and first landings meet nowhere
  else: the stamp (E) of each side's time stays the later landing of the two orders' own outputs.

### 5.4 Security and economics

- **To give two live positions one birth**, an attacker must make `blake2b` agree on 128 bits between positions it
  controls half the input of. That is about 2^64 hashes by the birthday bound: out of reach.
- **Nobody states a birth.** The match and the merges compute it; every other script copies it as bytes. The
  counterparty's hand-over carries it, so the side's ticket stands through it (IR12-6). A merge by nobody's signature
  makes a fresh one, which ends the tickets: the birth is what tells one position's ticket from another's now that the
  ticket binds no root (4.5).
- **The harm it closes** (IR14-2): a ticket at one position's own levels executed on its twin. The harm was small at the
  market's levels and real at levels set by hand.
- **Costs**:
  - a match about 60 bytes more on the 249 form and about as now on the 183 form (e);
  - a merge 28 bytes more (m);
  - a net about 250 bytes less (e).
  All are under 0.0006 KAS a transaction.

## 6. Options and tokens: the layout reserved (item 5)

### 6.1 Fixed now, so that stage 1 and 2 options and token legs come without rewriting live scripts

1. **Leg lengths, and what each script opens.** Every live script and every script of builds L to STEP-LEGS opens a leg
   by its length and refuses others:
   - 111: a futures leg.
   - 129: a futures leg with its fee and clock.
   - **138: an option leg, both stages**:
     - the 111 of a leg with direction `code + 8 K` (code 3 a call side A holds, 5 a put A holds; 4 and 6 kept for a
       side A that wrote it) and its entry K at the match;
     - then its day D (111..120), its premium a unit x (120..129), and a number kept nothing (129..138).
   - 144: a token leg, as `docs/DESIGN-TOKEN-LIVE.md` 2.2 has it: direction 71 or 72, h in the entry's place, the cap in
     the limit's, push(V) at 111..144.

   PORTS-LIVE's O1 had 120 bytes, the day alone. Stage 2 needs the premium (PORTS-LIVE 1.4, 2: a written call's floor
   counts K + x). 129 is a fee leg's length, whose row answer would answer every honest option row WRONG (PORTS-LIVE
   1.3). So one length, 138, serves both stages, and one option row answer serves both forms.
2. **The cut applies to option legs.** A step of a writer cuts its written option. The option row answer, new with O1,
   applies `said` 91..116 at its row as the two built row answers do (3.1). A token leg is never cut: the odd point of
   `KpfBiAnswerPriceToken` answers a cut naming the token row WRONG, and the tool never states one.
3. **The fixed part's tags.**
   - None: the 183 form, and the 249 form of one leg.
   - `i9(34)`: the 249 form of several legs.
   - `i9(35)`: a token position, either form.
   - 36 and 37 are kept for the vault note and the vault (TOKEN-LIVE 2.4).
   - Options take no tag: their length tells.

   Every new script of builds L to STEP-LEGS rebuilds the fixed part with exactly these, so each refuses a token
   position.
4. **The moving part.** The birth takes the last free bytes (138..156). Options and tokens need none:
   - O1's writer's margin is B's ask (PORTS-LIVE 1.3, 4);
   - a token position's vault note is the output's coins (VL).
   The count stays `n + 1000 m + 2000 f` (and `+ 10000 kA + 20000 kB` on the 249 form), with n counting a token leg.
   No new digit: lengths and tags refuse what a digit would.
5. **A reserve's row key.** A row is keyed by 60 bytes: `push(market) + i9(D) + i9(code) + i9(K)`. The three numbers are
   nothing in a futures row, as every take, payer and apply holds today:
   - `KpfResTakeLeg.sil` 234-238;
   - `KpfBiApplyWithdrawBehind.sil` 232;
   - `KpfResApplyLeftBilateral.sil` 190;
   - `KpfResApplyLeftManyBilateral.sil` 190.

   They hold the series of an option row (stage 2: one series a row). The several-leg apply (LEGS) holds the same, so
   no option leg is ever taken for a futures leg of its market.
6. **Four rows** (420 bytes) stay. A reserve backs at most four rows: futures markets and option series together.
7. **The ledger's 53..61**, the number kept nothing between `Cr` and `N`, is reserved for stage 2: the premiums a
   reserve holds. Every script that writes the ledger carries it as a slice.
8. **A note of kind 33's root** is the chain of the legs it takes out: 111 or 129 bytes, and 138 for options in stage 2.
   Tokens never: a token leg leaves by the vault note.
9. **The ticket** names an option leg's row as any (k). An option's ticket at its day is `after = D`, the whole (kind 4),
   as PORTS-LIVE 1.3, 6.

### 6.2 What will change anyway

These are said plainly. None of them rewrites a script of builds L to STEP-LEGS.

- **Options stage 1**: new `KpfOrderMatchOption`, `KpfBiAnswerRowOption` (a 138-byte leg, with the cut) and
  `KpfBiAnswerPriceOption` (favour by the code; D's price from the day). About 8,200 / 10,500 bytes (PORTS-LIVE 1.3,
  e).
- **Options stage 2**:
  - new `KpfOrderMatchBehindOption` and `KpfBiAnswerPriceBehindOption`;
  - changes to `KpfResTakeLeg`, `KpfResApplyLeftBilateral` and `KpfResWithdrawBilateral` (option rows, K + x floors, the
    keep by the code);
  - the payers parse legs of mixed lengths;
  - the several-leg apply gains the option branch, or refuses options as it does now;
  - about 7,650 / 12,900 bytes (PORTS-LIVE 1.4, e).
- **Tokens**: eight new scripts (TOKEN-LIVE 3.1, 4.1: 19,980 / 32,028 bytes, e). No built script changes.
- **The genesis**: thirteen names more (options three and two, tokens eight): 79 outputs. The least copy rises from 6
  to 8 KAS (c: 7.02 by the tool's rule of 4 x 10^12 grams over 450,000 an output).
- **The model, builders, tool, loop and Indexer** for each.

## 7. With item 6 (per-market notes)

Several-leg statements need nothing new of the per-market note.

- Each row's price is judged at its own point against its own leg's market's note, as built.
- A ticket's trigger is row k's, judged by leg k's market's note.
- A step's size depends on every row's price through N and D. It moves with each row's shade within g, which is each
  note's own bound.

One thing to keep: **the price answers' interface takes one leg and one market a point**. Should item 6 change what a
price answer is shown (a note of the writer's own, for example), the cut does not care: it lives in the row answers,
which read no note.

## 8. Stacks and bytes, measured

**The method.**

- The compiler's own analysis walks every path and refuses past 244.
- An entry was padded with unused `int` arguments until the compiler refused it. The deepest is 245 less the first
  padding refused (MARK-LIVE, "As built, step 2", the cell (c) probe).
- On the scripts as built it gives every pinned figure exactly (m):

| Script | Deepest |
|---|---|
| `KpfBiApplyWithdrawBehind.apply` | 185 |
| `KpfBiState` | 134 |
| `KpfBiStateBehind` | 120 |
| `KpfBiStateLegsBehind` | 133 |
| `KpfBiAnswerWithdraw` | 122 |
| `KpfBiAnswerWithdrawBehind` | 114 |
| `KpfBiAnswerClose` | 121 |
| `KpfBiAnswerCloseBehind` | 121 |
| `KpfBiAnswerCloseLegsBehind` | 124 |
| `KpfResSettleBilateral` | 153 |
| `KpfResApplyLeftManyBilateral` | 151 |
| `KpfStmtAnswerRow` | 113 |
| `KpfBiAnswerRowHoldingFee` | 153 |
| `KpfBiMerge` | 172 |
| `KpfBiMergeBehind` | 188 |
| `KpfBiNet` | 148 |
| `KpfOrderMatch` | 93 |

The trials were compiled by the workspace's `kpf-artifacts size` from a copy outside the repository. A script with a
second constructor value had it made a constant of the same bytes. A trial measures bytes and stack; it was not run.

| Trial | What it holds | Bytes | Deepest |
|---|---|---|---|
| `KpfBiApplyWithdrawBehind`, kind as an argument | `stood` hashes kind 2 or 3 | 6,205 | 187 |
| the same, the give-back's time | writes t0 + 701 where the bound position holds t0 + 2,601, at either side; none where neither (a stranger) | 6,479 | 188 |
| the same, the cut in the row | the row's second chain checked with size - cut (a block-scoped read) | 6,220 | 185 |
| **the three together** (build L) | | **6,578** | **190** |
| the first writing of the three, the cut read at the entry's scope and set to nothing in an `if` | | 6,604 | 204 |
| **`KpfBiApplyWithdrawLegsBehind`** (build LEGS) | up to four legs of 111 or 129 bytes by a mask, each its own row (a digit a row), the move, the fee, the cut piece, the floors, the second chain folded, the test over every row, kinds 2 and 3, the give-back's time | **12,786** | **195** |
| `KpfBiMerge` with the birth | `blake2b` of the two births in place of the sentinels | 2,473 | 169 |
| `KpfBiMergeBehind` with the birth | the same | 2,998 | 185 |

- **The deepest after these builds is 195**, the several-leg apply's: 35 below the budget.
- The fifth row of the trial table shows P1's lesson again: a variable reassigned inside an `if` at the entry's scope
  cost 14 items. Each new number is scoped in a block.

## 9. Build order

### 9.1 Which build touches which script

| Build | Items | Scripts | Touches no script of |
|---|---|---|---|
| **L**, the statement layout | 2 (the cut in the row, k, row k's trigger, several legs on the 183 form), 3 (the ticket's part), 4's binding | `KpfStmtAnswerRow`, `KpfBiAnswerRowHoldingFee`, `KpfBiState`, `KpfBiStateBehind`, `KpfBiStateLegsBehind` (the trigger, `xn`, `h`), `KpfBiAnswerWithdraw`, `KpfBiAnswerWithdrawBehind`, `KpfBiApplyWithdrawBehind`, and since section 4's second writing `KpfResSettleBilateral` (a side behind's fee in cell c) | BIRTH |
| **BIRTH** | 4 | `KpfOrderMatch`, `KpfOrderMatchBehind`, the four merges, `KpfBiNet`, `KpfBiNetHoldingFee` | L |
| **STEP**, after L | 1, one leg behind a reserve and any legs on the 183 form | `KpfBiState`, `KpfBiAnswerWithdraw`, `KpfBiAnswerClose`, `KpfBiStateBehind`, `KpfBiAnswerWithdrawBehind`, `KpfBiAnswerCloseBehind` | LEGS |
| **LEGS**, after L | 2 behind a reserve (cells a and b), 3's part of several legs | `KpfBiStateLegsBehind` (kind 2), `KpfBiApplyWithdrawLegsBehind` (new) | STEP |
| **STEP-LEGS**, after STEP and LEGS | 1, several legs behind a reserve | `KpfBiStateLegsBehind` (kind 3 with a cut), `KpfBiAnswerCloseLegsBehind` (the refusals) | |

- **L and BIRTH run in parallel**: no script is in both. L binds the side's own half of bytes 138..156 in `h`
  (A's 138..147, B's 147..156) whatever it holds. BIRTH writes them.
- **STEP and LEGS run in parallel**: STEP touches the one-leg 249 scripts and the 183 form, LEGS the several-leg 249
  scripts.
- **STEP-LEGS comes last.** `KpfBiAnswerCloseLegsBehind`'s refusal of a whole liquidation where a step restores must
  land with the step of several legs behind a reserve. Before that, a side there below its line would be neither stepped
  nor liquidated.
- **Each build moves the artifacts and the pins.**
  - L moves the shared manifest (`KpfStmtAnswerRow`), the 183 one and the 249 one.
  - BIRTH and STEP move the 183 and 249 manifests.
  - LEGS moves the 249 manifest.
  So the second of each parallel pair rebases its pins at the merge, as the integrations of this month did (the commit
  `2188012` names each pin it took).
- **The genesis**: LEGS adds one name, 66 outputs. That is about 236,300 grams at 11 KAS a copy (c, +3,636). The least
  copy is 5.87, so it stays **6 KAS**. A second new name (a several-leg companion) would also keep 6 KAS (5.96). A third
  would make it 7.

### 9.2 What each build's tests show

- **L**:
  - The cut at row k on positions of two to six legs on the 183 form. Each row is RIGHT and WRONG at its edges: the scale
    a unit off, u nothing, u the size, the chain's size a unit off, a cut naming a row that is not there.
  - A part of leg 2 of 3, applied, and a close after it, telescoping against a close alone to the sompi.
  - P1's and P2's tests turned to k = 1 and the notional share. The pins move by a sompi where quoteAt rounds, each said.
  - No statement shows a leg: a `form` of 201 bytes is refused, and IR19-1's case passes by construction.
  - A ticket on leg 2 of a position of two markets fires on row 2's price and not on row 1's. A leg shown that is not
    leg k, or a leg k of another identity, is refused.
  - A stop of the whole and a keep of 5 units in one note: each fires its own statement. Executed by a stranger (no
    time), by the counterparty (its own), and by the side's key through the note (the side's).
  - The ticket survives a stranger's part: its stop then closes what stays, and its keep cuts nothing again.
  - The fee is paid out of the side's margin at the apply. B is paid its margin on the cut units. The part is WRONG where
    B is below its line.
  - A late stranger's part is voided, its cut burned, the ticket standing.
  - On the 249 form, a part of the side in the position given back where the reserve fails, writing no time for a
    stranger. This is the give-back fix: the side's own close passes at the next grid time.
  - On the 249 form, a side behind's part through its ticket, in cells a, b and c, the fee out of its reserve.
  - The apply refuses a stood whole liquidation (flag 0) in both its entries.
  - (D) retired: the counterparty's applied part leaves the side's time and ticket as they were.
  - `h` binds the side's own birth, the terms, leg k's identity and the keeps: a ticket a byte off in any is
    refused; the other side's birth and the leg's place are not bound.
  - The apply's stack 190 and the rest pinned.
- **BIRTH**:
  - IR14-2's book: two births, the ticket refused on the twin, the tool's guard removed.
  - A merge's birth is the hash of the two. A merge and a net back to the first leg refuse the first's dead ticket.
  - Every carrier keeps it: hand-over, offer, addition, statement, void, part, net.
  - An offered side's note binds it.
  - Every writer a byte off is refused.
  - The Indexer rebuilds births from a chain of matches and merges.
- **STEP**:
  - Section 2.1's table at the engine, to the sompi.
  - The least at u is applied; u + 1 is WRONG, as not the least; u - 1 is WRONG, as not restoring.
  - A whole liquidation is WRONG where a step restores, and RIGHT at 9.045.
  - The close answers refuse to answer a step.
  - On the 249 form, cells a and b either way round: the step applied with W's reserve (the piece out, `F` down, L's
    loss in, the fee to W's key) and given back when called.
  - Section 2.5's lied steps answered WRONG with the committee's citation, and their nets at the engine.
  - The stater's time after: t0 + 701, a second step taken at t0 + 800 and refused at t0 + 700.
  - A step and then a close telescoping against a close alone.
  - Random books: every reserve holds `F`, and every step is the least.
- **LEGS**:
  - Marks and parts of 2, 3 and 4 legs of as many markets in cells a and b, a fee leg among them: applied (each row's
    units, gross, entries, `F`, the basis, held) and given back where the test fails.
  - Two legs of one market refused.
  - A ticket's part of leg k by an Executor.
  - 4,000 random books with `held - owed >= F`.
  - The apply's bytes and stack (12,786 and 195) pinned, and the transaction's masses measured.
- **STEP-LEGS**: a step of leg k of a position of several legs behind a reserve. A whole liquidation of several legs
  WRONG where a step of any leg restores (gap A: of its largest leg, as first written), RIGHT where none does. The
  three gaps of "STEP-LEGS", SL.6.

Run each build's tests alone, then every binary of the two crates one at a time, as
`CARGO_BUILD_JOBS=2 cargo test --jobs 2 -p kpf-protocol --test <name>` and
`CARGO_BUILD_JOBS=2 cargo test --jobs 2 -p kpf-cli --test <name>`.

## 10. Not known

- **Every byte and stack** marked (e) on this page. The two applies and the merges are measured trials, not the scripts.
  A build may land elsewhere, as P1 landed at 1.4 to 1.6 times its reading.
- **Whether a node relays** an apply of four legs (about 16,000 bytes) at the floor fee. The heaviest relayed so far is
  15,514. (Answered in "As built, build LEGS": 17,249 bytes, within every limit of the node's release by more than ten
  times.)
- **How often steps fire on testnet-10**, and whether the other side's loop is online when they should.
- **What item 6 (review IR13-11) decides for the price answers.** This page assumes a note per market.
- **The catch probability and the answering probability** (`docs/ECONOMICS-AS-BUILT.md`), on which every break-even
  above rests.

## 11. Decisions for the founder

Each is a plain question, with my recommendation.

1. **When your position falls below its line, is it cut back in steps, and is closing it whole refused while a step
   would do?**
   - Recommended: yes.
   - Without the refusal, the other side always takes the whole for four to five times the fee (0.470 against 0.117
     KAS on 100 KAS).
2. **How far does a step cut?**
   - Recommended: to your withdrawal floor (5.5 % at testnet terms), about a fifth of the position at the line.
   - The alternative is to your maintenance (5 %): about a ninth, and steps again after a move of half as much.
3. **Who steps you, and what do they get?**
   - Recommended: the other side alone, as for a liquidation. It is paid the liquidation fee (0.5 %) on the units cut,
     and on the 183 form its own margin on those units. You keep the rest of your margin.
4. **After a step that stands, may the other side step again about 80 s later, rather than 260 s?**
   - Recommended: yes. A step needs you below your line at a true price, and after it you stand at your floor.
5. **Is a cut one leg at a time, and behind a reserve one leg a market?**
   - Recommended: yes.
   - The tool nets two legs of one market first. Several legs with both sides behind wait, because the transaction
     would weigh near a block's transient mass.
6. **Is the cut written into the trace's row of the leg it cuts?**
   - This changes the two shared row answers, means no statement shows a leg, and scales counter margins by the
     notional that stays.
   - Recommended: yes. It is one rule for one leg or six, and parts as built move by a sompi at most.
7. **May a stop-loss or take-profit close part of your position, executed by anyone for its fee?**
   - Each level says how many units stay, nothing out but the fee, the gain staying as margin.
   - Decided (9 December 2026): yes, with what stays rather than what is cut (section 4, second writing).
8. **Does the ticket outlive its part, so that the rest keeps its stop with no gap?**
   - Decided (9 December 2026): yes. The execution writes the note again. The ticket binds no units, entries or
     margins. EXIT-ONE's (D) is retired, so that the counterparty's parts and marks leave it standing.
9. **Does a side behind a reserve part through its ticket too?**
   - Decided (9 December 2026): yes, in every cell, the fee out of its reserve at the apply.
10. **Two rows of one market may still say two prices within the tolerance on the 183 form?**
    - Recommended: keep. The tool states one price a market and nets first. Holding the script to it would change the
      shared row answer.
11. **Do we retire the "prices promised" (no script reads them) and write each position's birth there?**
    - The birth is 16 bytes from the match's inputs, so that no ticket or offer fits two positions.
    - Recommended: yes.
12. **Options: one option leg of 138 bytes for both stages, option rows keyed by day, call or put and strike in a
    reserve's four rows?**
    - Recommended: yes. One row answer serves both stages.
13. **Token legs as designed (144 bytes, tag 35, never cut or marked)?**
    - Recommended: yes, built after W3 as TOKEN-LIVE orders.
14. **The order: the layout and the birth now in parallel, then steps and several legs in parallel, then steps of
    several legs, then W3?**
    - Recommended: yes.

## STEP-LEGS: steps of several legs behind a reserve, and three gaps (9 December 2026)

Build STEP-LEGS is 9.1's last row: item 1 on a position of several legs behind a reserve (cells a and b). It lands with
`KpfBiAnswerCloseLegsBehind`'s refusal of the whole, since until both stand a side there below its line is neither
stepped nor liquidated. It also closes three gaps that builds STEP and LEGS found: the refusal tests the largest leg
alone (A), a stranger's merge joins two markets with both sides behind (B, LEGS's hole 1), and a merge puts two legs of
one market and one direction behind a reserve (C, LEGS's hole 2). This section is the paper, written before the build;
"As built, build STEP-LEGS" at the end says what was built and measured.

The principle of 4.1 holds throughout: a ticket follows its position through everything others do, and only the side's
own operations end it. A step never raises the stepped side's time.

Book **L2** (c, the reference terms of this page): A in the position with 12 KAS, long 10 units of market M0 at 10 and
short 5 units of market M1 at 20; B behind its reserve. M0 falls to 9.60: A's due is 8 KAS on 196 KAS of notional, and its
line is 8.82 (below it).

### SL.1 The step of several legs behind a reserve (cells a and b)

**The rule is 2.1's.** B's key states it on A, in the position, below its line on the whole at the rows' prices. One leg
k is cut, by the least u that leaves A at its floor on what stays after the fee `max(floor(liq w_u / 10,000), FEE_MIN)`,
FEE_MIN 3,680,000 sompi (0.0368 KAS), capped at the whole's fee. The stater's time in the position after is t0 + 701; A's
time stays as it was, so A's tickets stand on what stays.

On L2 (c), either leg restores: leg 1 by 5.7917 of its 10 units, or leg 2 by 2.78 of its 5, each a piece of 55.60 KAS and
a fee of 0.278 KAS. A keeps 7.722 KAS on 140.40 of notional. Closed whole, A would be paid 7.02 KAS and B 0.98.

**The statement.** `KpfBiStateLegsBehind` takes a liquidation (kind 3) that names no leg (16..24 nothing) and says a cut
(108..116 something) as a step. It is written as its mark of several legs (flag 3, `ns` the side behind, `asked` the
side's gain where it won), with the three differences `KpfBiStateBehind` makes for one leg:

- any amount, the fee, paid with the bond at the apply;
- no piece least (2.2);
- the position after has the stater's time t0 + 701.

The rest is the mark's. The side in the position pays the fee out of its margin. Its counter margins scale to
(N - w) / N. Leg k is cut in row k's second chain.

**Its end.** `KpfBiAnswerWithdrawBehind` answers it as it is: told `kind` 3, it reads up to six rows and the fixed part
of several legs (tag 34), and its step branch reads leg k's price from row k. No change.

**Its apply.** `KpfBiApplyWithdrawLegsBehind` takes kind 3 with the first entry flag 3 already (LEGS, departure 4):
`stood` asks kind 2 or 3 and flag 3. For a step it does what it does for a part of the side in the position:

- the piece leaves the stater's row of leg k, `F` falls by its floor, and the side's loss goes into the stater's reserve;
- the fee, the amount, is paid to the stater's key with its bond (`amount + bond` at the last output);
- the side in the position pays nothing more (`fa` is the amount of a side behind alone);
- where the reserve fails its floors or is called, the position is given back with the stater's time t0 + 701.

No change of the apply is needed.

**Rows and prices.** The shared row answers cut row k whatever the kind. Each price is judged against its own
market's note (`KpfBiAnswerPriceLegsBehind` and its fee twin).

**The tool and the loop.**

- `position liquidate --prices X,Y,...` on a position of several legs behind a reserve states the least step by
  default. The leg is the largest whose step restores, as on the 183 form.
- `--leg K` steps leg K.
- `--whole` is refused where the whole would be answered WRONG (SL.2).
- The loop's job liquidate states the same (`legs_liq_or_step`), where today it states the whole.
- `statement apply` and the loop's keep apply a step with `KpfBiApplyWithdrawLegsBehind`, or give it back.

### SL.2 The whole's refusal, every leg (gap A, and item 2 for `KpfBiAnswerCloseLegsBehind`)

**The gap.** Today the whole is refused only where n - 1 units of the largest leg restore.

- A largest leg of one unit has no step, so there is no refusal at all.
- n - 1 units of a smaller leg can restore where the largest's cannot.

Book **A1** (c): L2 with leg 1 one indivisible unit (scale 1) at 105.60 and leg 2 45 units at 2. A's due is 7.60 on
195.6, below its line of 8.80. Leg 1, the largest, has no step. Leg 2 restores by 31.58 of its 45 units: a fee of 0.316
KAS, against the whole's 0.978. Book **A2**: leg 1 two units of 52.80 each. One unit cut leaves 52.80 out of the 63.16
needed, so leg 1 does not restore; leg 2 restores as in A1. Today the whole is RIGHT on both books.

**The rule.** The whole is WRONG where a step of any leg k would restore. The answer is anyone's and nobody signs, so
its verdict must be a function of the statement alone. An answerer's choice of leg is not: the liquidator would show a
leg that does not restore.

**Why one test suffices.** Let h(w) be the side's due less `fee(w)`, less its floor on N - w:

```
h(w) = D - fee(w) - ceil((mmr + g) (N_s - w) / 10,000) - E
```

- Between w and w' > w the fee rises by at most `liq (w' - w) / 10,000` and a sompi. The floor falls by at least
  `(mmr + g) (w' - w) / 10,000` less a sompi.
- So `h(w') >= h(w) + (mmr + g - liq) (w' - w) / 10,000 - 2`, which is at least h(w) from 40 sompi on at the reference
  terms. h is non-decreasing in w but for two sompi of rounding.
- Each leg's deepest step, n_k - 1 units at its row's price, is its best: `w_k = quoteAt(n_k - 1, sc_k, p_k)`.
- Test once, at `w* = max_k w_k`.

**Sound: no position is left neither stepped nor liquidated.**

- Where h(w*) >= 0, the leg k* that has w* steps. At u = n_k* - 1 it restores, and at u = 0 it does not: h(0) < 0, the
  side being below its line.
- So some u in 1 to n_k* - 1 restores while u - 1 does not, which is what the withdrawal answers ask.
- Behind a reserve the apply must also take it (below).

**Complete but for rounding.** A step of any leg that restores by two sompi or more makes h(w*) >= 0. A step that
restores by less leaves the whole allowed, the side's floor kept to a sompi or two. Where the liquidation rate is at
or above the maintenance and the tolerance, no step restores and the test refuses nothing.

**The two ways, compared.**

| | Every leg shown, one test at w* | One leg shown for WRONG, every leg for RIGHT |
|---|---|---|
| Deterministic | yes | yes |
| Script | one loop (fold, n_k - 1, max), one test after it | the same loop for RIGHT, and a second path for WRONG |
| The answer's transaction | every leg: at most 6 x 129 = 774 bytes (183), 4 x 129 = 516 (behind) | one leg for WRONG |

- Every leg shown is the smaller script and one path, so it is taken.
- The cost is at most 774 bytes more in an answer that is not near any limit (SL.5).
- The test inside the loop (each leg's own fee and floor, any leg restoring) would be exact to the sompi, but six
  fee-and-floor tests unrolled cost about four times the bytes of the max (e). It buys two sompi.

**The bytes.**

- `KpfBiAnswerClose` and `KpfBiAnswerCloseLegsBehind` are shown, for a liquidation, `lk`: the position's legs one after
  the other, of 111 or 129 bytes as bit i of `mk` says.
- They fold from 32 zero bytes to the root, `require`d, so no leg can be stated. A close shows nothing there. The 183
  answer's `lk` of one leg and its chain before (STEP) is retired.
- A trace of fewer rows than legs reads no row past its end: such a statement is WRONG at point 0 anyway (its count).

**Behind a reserve, the step must be one the apply takes.** `KpfBiApplyWithdrawLegsBehind` holds each leg in its own row
of the reserve, two to four legs. Two legs of one market (opposite directions, waiting for their net: SL.4) or five or
six legs make a position no step of which is ever applied.

- Refusing the whole there would leave the side neither stepped nor liquidated. This is found in this paper, and it is
  not gap C: opposite legs of one market are merged on purpose, to be netted.
- So `KpfBiAnswerCloseLegsBehind` refuses the whole only where the position has two to four legs, no two of one market
  (their markets' pushes compared, every pair). Elsewhere the whole is allowed.
- The side's other way out is the net first (`leg net`), then the step.

**The guard.** A step shown to `KpfBiAnswerCloseLegsBehind` would be answered WRONG, since its outputs are not an end's.
That would let anyone kill a right step at point 0. So, as `KpfBiAnswerCloseBehind` does (2.2), it `require`s that a
liquidation cuts nothing, and answers a close that cuts WRONG.

**One leg.** `KpfBiAnswerCloseBehind` holds one leg, the largest and the only one, so gap A does not arise there. It is
not changed.

**What it costs the stater.** Nothing new. A1 and A2 are stepped by 31.58 units of leg 2, for a fee of 0.316 KAS where the
whole paid 0.978. The tool already steps the largest leg whose step restores.

### SL.3 A merge with both sides behind is both sides' act (gap B)

- **Hole 1 of LEGS.** `KpfBiMergeBehind` merges by nobody's signature where neither side stated. With both sides behind
  it can join two markets. The position then takes no mark and no part (cell c of several legs is not built,
  decision 5), so the levels of both sides' tickets that keep units fire nothing. That is another's act ending part of
  a ticket, against 4.1.
- **The founder's decision.** Such a merge needs both sides' signatures, or it is refused. **Both sign** is taken.
  - It keeps the tool's merges as they are. The loop's merge job is of the 183 form. `position merge` already refuses
    to join two markets with both sides behind. The Indexer reads a merge by each way of signing.
  - It leaves the merge to two sides that agree. Their own act ends both sides' tickets (each time 2 more, as BIRTH
    writes).
- **One market too.** Any merge with both sides behind makes a position of several legs, which takes no mark or part
  there. Two opposite legs of one market merged by a stranger wait for a net to take a part again; of equal sizes no net
  leaves a leg, and the part levels never fire. That is the same harm as two markets. So **every merge with both sides
  behind is signed by both**. It costs `position merge` its `--both` in that cell and nothing else: the tool merges no
  position of the 249 form on its own.
- **The script.** Where both sides are behind, `KpfBiMergeBehind` `require`s both signatures: two `require`s, no new
  rule of markets.
- **The fee twin.** `KpfBiMergeHoldingFeeBehind` is always signed by both, so it needs nothing.

### SL.4 Two legs of one market and one direction behind a reserve (gap C)

**Hole 2 of LEGS.** A merge of two fills of one market and one direction makes a position that no script takes for a
mark, part or step:

- the apply holds one leg a row;
- `KpfBiNetBehind` sets off opposite directions only.

**The fix (recommended, taken).**

- `KpfBiMergeBehind` and `KpfBiMergeHoldingFeeBehind` refuse a merge that would put two legs of one market and one
  direction on the position. Every position of 249 bytes has a side behind.
- The positions stay apart at no cost in margin: a reserve's floor `F` is each leg's, shared or not.
- Opposite directions of one market stay mergeable, to be netted.

**Exact, so the first position is shown whole.**

- Each merge shows the first position by its last leg and the chain before it. A pair across the two positions needs the
  first's every leg.
- So the first is shown by all its legs (`legs1`, and `mask1` in the fee twin), folded to its root.
- Each of the second's legs, turned where the second is, is compared with each of the first's by its market's push and
  its direction (42 bytes).
- Legs within one position are not compared: no merge from now on makes such a pair, and a match writes one leg.

**The other way, not taken.** The apply could hold two legs a row, summing their units, gross and entries. It is not
smaller:

- the apply's loop would go to six legs;
- the mark's test reads "the rest of the leg's row" a leg at a time, so two legs in one row would count each other;
- it would still leave nothing that nets two legs of one direction.

**The tool.** `position merge` says the refusal before it sends. The loop has no merge job of this form, and the
Indexer reads merges by the model, which refuses as the script does.

### SL.5 Scripts, bytes and stacks (estimates, e), and the transactions

| Script | Now (m) | Change | Bytes after (e) | Stack now (m) → after (e) |
|---|---|---|---|---|
| `KpfBiStateLegsBehind` | 4,421 | kind 3 with a cut as its mark: any amount, no piece least, t0 + 701 | about 4,550 | 119 → about 122 |
| `KpfBiAnswerCloseLegsBehind` | 3,539 | the guard; `lk` and `mk`, the fold, w*, the pairs, the test | about 4,500 | 124 → about 140 |
| `KpfBiAnswerClose` | 3,901 | `lk` every leg, `mk`, the fold, w*; the largest leg's loop out | about 4,100 | 124 → about 132 |
| `KpfBiMergeBehind` | 3,091 | `legs1` folded; the pairs; both sign in cell c | about 3,700 | about 185 → about 190 |
| `KpfBiMergeHoldingFeeBehind` | 3,174 | `legs1` and `mk1` folded; the pairs | about 3,900 | about 185 → about 190 |
| `KpfBiAnswerWithdrawBehind`, `KpfBiApplyWithdrawLegsBehind`, `KpfBiAnswerCloseBehind` | | none | | |

- **The deepest stays the apply's 193**, 37 below the budget of 230 (none of these scripts nears it).
- **The heaviest transaction stays the four-leg apply**: 17,249 bytes, a transient mass of 68,996, compute 21,639,
  storage 8,765 (m, LEGS). A step's apply of four legs is a part's, so it weighs the same.
- **Every transaction is held under 100,000 in every mass dimension**, as nodes of v2.0.1 still refuse anything above
  it before Toccata.
- The new answers grow by their legs (at most 774 bytes), the merges by the first's legs (at most 555): each far below
  the apply.

### SL.6 Tests planned

- A step of leg k of two, three and four legs in cells a and b, either way round, a fee leg among them. Each is answered
  RIGHT, applied (the piece out of the stater's row, `F` down, the fee and the bond to the stater), and given back where
  the reserve is called. u + 1 and u - 1 are WRONG, and the stater steps again from t0 + 701, not before. The stepped
  side's time and tickets stay as they were.
- The whole of several legs behind a reserve: WRONG where a step of any leg restores, RIGHT where none does. RIGHT where
  two legs share a market, and where the least fee reaches the whole's. The step refused by the close answer either way.
- Gap A at the engine on the 183 form and behind a reserve: books A1 and A2 WRONG, where the rule before was RIGHT.
- Gap B: a merge with both sides behind, of two markets or of one, refused by nobody, by A alone and by B alone; taken
  by both.
- Gap C: a merge of one market and one direction refused on both merges; opposite directions taken and netted.
- The tool: `position liquidate` steps a position of several legs behind a reserve by default, `--whole` refused there.
- Bytes, stacks and masses pinned.

## As built, build BIRTH (9 December 2026)

Built on branch `par/birth` from `449ca57`, beside build L (`par/buildL`), as section 9.1 orders. The founder's
decision 11 is the paper's recommendation: the prices promised are retired, and their 18 bytes (138..156 of both
moving parts) hold the birth. The coordinator's corrections during the build made the birth **one a side**, not one a
position (the departures below say why): 138..147 is side A's birth and 147..156 side B's, each one number of 8 bytes
after its push. Section 5 above is the design as first written; where they differ, this section holds.

### The principle

**A ticket follows its position through everything others do (parts, marks, hand-overs, merges, the sort); only the
side's own operations end it.**

- Build L's `h` binds the owner's own side's 9 bytes at 138..156 (138..147 for A, 147..156 for B, push and number), the
  side's time, leg k's identity and the levels. It binds no units, no root and nothing of the other side.
- Others' parts, marks, nets, additions and hand-overs copy both births and leave the side's time as it is (build L
  retired EXIT-ONE's (D)), so the side's tickets stand.
- A merge keeps the tickets of the input the side acted on last (the rule below).
- The side's own statements, its own hand-over and a merge it signs raise its time, and end its tickets. Its loop
  places them again.

### The rules

1. **The order.** It gains a twelfth number, `seed`: `push8(seed)` after `push8(first)`, 108 bytes of numbers where 99
   were.
   - `KpfOrderPlace` writes the owner's seed. The tool draws it at random for each order.
   - What rests of an order after a match carries, as its seed, the birth of the fill that created it.
   - `KpfOrderCancel`, `KpfResTakeLeg` and the firm end of `KpfOrderMatchBehind` read it with the other numbers.
2. **The match** (`KpfOrderMatch`, `KpfOrderMatchBehind`). Each side's birth is the first 8 bytes of
   `blake2b(push8(seed) + push8(landing))`:
   - `seed` is the twelfth number of that side's order, and `landing` is `OpTxInputDaaScore` of that side's order
     input: the landing of the very order or remainder being filled.
   - A side behind a reserve uses its own order the same way. No reserve's outpoint, and no outpoint at all, is read.
   - What rests of that side's order is written with that birth as its seed.
3. **The merge** (the four). Each side takes its birth from the input whose time for that side is later; on a tie,
   the first's. Its time is the later of its two times, odd where either was, as before. Where that side signs the
   merge (its signature at its place, or both keys for the twins of a holding fee), its time is 2 more, parity kept.
4. **Everything else copies the 18 bytes.** That is the nets, additions, hand-overs, offered sides taken, statements
   (their bound positions, their `outs`, voids, applies, give-backs) and `KpfResTakeLeg`, which is shown the moving part
   the match writes.
5. **The sort** (`KpfBiOut`, built since: `docs/DESIGN-SORT-LIVE.md`, "As built, S1") copies too. R takes X's birth (and time) from P and Y's from Q; Q', where
   `u < n_Q`, keeps Q's births. R and Q' are then twins by descent for Y. Y's ticket executes on both, which is what Y
   wants: a stop closes all of Y's exposure that came from Q. That is allowed because both came from one position
   Y had. IR14-2 was about twins not by descent.

### Security: nobody but the side steers its birth

**The inputs of the hash, and who controls each.**

- **The seed** of a fresh order is the owner's. `KpfOrderPlace` holds the owner's signature over the whole
  placement, and the order's state hash binds the seed from then on.
- The seed of a remainder is computed by the match script: it is the previous fill's birth. Nobody chooses it.
- **The landing** is consensus's: the DAA score of the chain block that accepted the transaction that wrote that
  output. A sender chooses only when it sends, and every output has exactly one landing.

**The matcher's freedom.**

- **Fill sizes**: not hashed. This is why units left were not used. With a guessed common landing, two orders' fill
  sizes would give about 2^62 pairs to search offline.
- **The timing of each fill.** It can steer roughly when each remainder lands, but one output at a time: a chain of
  remainders of one order gives one birth per fill, each fill an on-chain transaction.
  - Two different orders' births collide only on a lucky pair of landings. Even with full control of both landings
    over a window of W DAA, the chance that a colliding pair exists is about W²/2^64: 4 x 10^-8 for a day,
    4 x 10^-5 for 30 days, 5 x 10^-3 for a year (c).
  - An expected collision needs about 2^32 landings each: about 13 years at ten DAA a second.
- **The mergeset case.** A fill accepted by the same chain block as the output it spends lands at the same DAA score.
  That happens by chance at ten blocks a second, and a matcher can cause it by sending the next fill at once.
  - With a seed carried unchanged, the two births would be one: twins of one order, IR14-2 again with no hashing.
  - With the chained seed they are `H(s, d)` and `H(H(s, d), d)`, so fills of one order never repeat a birth, at one
    score or not.
- **Which pairs it merges.** A merge hashes nothing. The merged side's birth is one of its two inputs' births, so a
  merger chooses only among births that exist, and the input it does not take is consumed.
  - Had a merge hashed the two births (the first writing), the choice of which positions to merge, in which order and
    shape, would be searched offline. Thirty positions of one pair of keys give about 2^34 six-leg merge trees and
    some colliding 8-byte births. That is why nothing is hashed.
- **The owner** can collide only its own births (one seed reused, two orders landing at one score), and so only end
  its own tickets. The tool draws seeds at random.

**8 bytes a side are enough.** With no input that anyone but the side steers, what is left is an accident between two
of one side's positions: about 2^-64 a pair.

**Unique while positions live.**

- Each fill writes fresh births.
- A merge copies one input's birth a side, and the other input is consumed.
- Nets, additions, hand-overs and statements write one position of one.
- The sort's R and Q' share Y's birth by descent, as rule 5 says.
- No script writes two independent live positions with one side's birth.

### Times never fall, so a dead ticket stays dead (IR12-9)

**Times only rise.** Every script writes each side's time at least as late as the input it takes it from:

- a match stamps it;
- a statement raises the stater's; a void, a lapse, a wrong answer and a give-back return the bound position;
- a hand-over raises the side handed over;
- additions, nets and the other side's operations copy it;
- a merge writes the later of the two, odd where either was, and 2 more where the side signs.

**Why a dead ticket never fits again.** A ticket binds (b, T) of its side. It dies only in two ways:

1. its side's time rises above T: by the side's own operation, or by the parity step below;
2. its position is merged into one that takes the other input's birth.

After (1), every descendant's time is T' > T or later. After (2), b leaves the live positions with its consumed
input, and no script writes b again: a match writes fresh births and every other script copies. So the path IR12-9 left
open (a merge, then a net back to the old legs) brings the legs back but never (b, T) of a dead ticket.

**A ticket live before a merge stays live after it** wherever its input is the later one for its side, its side did
not sign, and no parity step applies.

**Two edges.**

- **The parity step.** Where the later time is even (the side never stated on that position) and the other odd (it
  stated on the other), the merged time is the later plus one, so neither input's tickets survive. The side's own
  statement on the other position caused it. The odd mark must carry, or a position the side stated on could be merged
  by nobody (the review's L1).
- **Ties.** Where both times are equal (two positions stamped at one landing, as an owner's quick orders give), the
  first's birth is taken and the second's tickets end. The side's loop places them again.

**Time invariants checked.**

- A statement's wait and a hand-over's wait (a side states nothing, and is handed to nobody, before its time) hold:
  the merged time is no earlier than either input's.
- The merge's own check, an input landed at or after the four sides' times, reads the inputs' times as before.
- (E), a match's stamp, is untouched. The parity rule (L1) holds: +2 keeps parity.
- A merge time 2 DAA past the input shown holds the side's next statement back by at most 2 DAA.

### The offered side's note

It binds:

- the fixed part (the terms and the legs, with their units and entries);
- the moving part, with both margins, the position cooldown and the other side's time zeroed: both keys, both births,
  the asks, the periods, the count and the side's own time.

So it fits one position. It tells the sort's R from Q' by their legs and by the other key. Offers are not held to the
principle on this page: as built, they end at anything that changes those bytes.

### What was built

- **The order's seed.** `KpfOrderPlace` takes `seed` (8 bytes) and writes `push8(seed)` after `push8(first)`; the owner's
  signature covers it. `KpfOrderCancel` (both entries), `KpfResTakeLeg` and the firm end of `KpfOrderMatchBehind` read
  the twelve numbers (108 bytes).
- **The matches.** `KpfOrderMatch` and `KpfOrderMatchBehind` compute
  `blake2b(l[99..108] + i9(OpTxInputDaaScore(j1)))` and the same of the short order, write the first 8 bytes of each
  after a push at 138..147 and 147..156, and write each rest with `i9(first) + push8(birth)` at its end. The match
  behind does the same for a side behind; it reads no reserve for the birth.
- **The merges.** All four drop the hash. Each side's 9 bytes come from `m1` or from `m2` at its place (9 bytes on or
  back where turned), by `ua > ta` and `ub > tbs`; each time is `later(...)`, 2 more where `s1[64]` or `s2[64]` is a
  signature (the two holding-fee merges: always both).
- **The model.** `Birth` is 8 bytes and `Bilateral.birth` is `[Birth; 2]`, A's then B's (`at::A_BIRTH` 139,
  `at::B_BIRTH` 148). `side_birth(seed, landing)`, `merged_side(first, second, signs)` and `births_hex` replace
  `match_birth` and `merge_birth`. `BilateralOrder` and `EitherOrder` carry `seed`; a match writes each side's birth
  from the landings it is given and each rest's seed. `born(seeds, landings)` writes them for a match the model made
  with its landings not known. `turned()` swaps the births with the sides. An order file of eleven numbers is refused
  with a sentence (`ORDER_ELEVEN_NUMBERS`).
- **The builders** pass the seed to `place` and both cancels; the matches show the twelve numbers.
- **The tool** draws each new order's seed at random (`fresh_seed`), behind a reserve too, and the crossing orders of
  `buy`/`sell` and the exposure rule's taker.
- **The Indexer** reads the seed from a placement's arguments and a match's numbers, and rebuilds each side's birth from
  its order's landing. Where one order's landing is not known it searches a day after the other's (as before) and now a
  day before it too, moving that side's birth with the landing; where both are read and fit nothing, it keeps each in
  turn and searches the other, then both at one landing a day back from the later. Merges are rebuilt by each
  who-signs, since a signer's time is 2 more.
- **The command line** shows both births: `order match`, `position merge`, `leg net` and `show` (`its births: A ..., B
  ...`).

### Departures from the paper, and why

1. **The seed is 8 bytes in the scripts' arguments** (`byte[8] seed`), not an `int`: a birth written into a rest may be
   any 8 bytes, and a script `int` of 8 bytes cannot hold `0x8000000000000000`.
2. **No outpoint is read.** The earlier writing hashed the two orders' outpoints (one birth a position, then one a side);
   the security argument above says why both were steerable.
3. **The Indexer needs each order's landing.** A birth is of a landing now, not of an outpoint the transaction shows.
   The walk knows every order output it read, and the folder's files carry the landings it wrote; an order older than
   the chain read is searched a day each way. A match behind a reserve whose order's landing is not known is not
   rebuilt (as its rests were not before). A match whose two orders were read at landings it was not built on, both
   apart (a chain no script would take), is found only where both orders are of one landing.
4. **Others' offers are not held to the principle.** An offered side's note binds both births (both keys too), so a
   merge that takes the other side's birth from the other input, or the sort's R, ends it. Offers are the side's own
   act of selling and are placed again; tickets are what the principle protects.

### For the merge with L

- L's `h` binds the owner's side's 9 bytes: 138..147 for A, 147..156 for B. `exit::hu_183` and `hu_249` are untouched
  here.
- The tests that need L's binding read it from `hu_183` itself (`h_binds_birth`, which now moves A's 8 bytes alone) and
  hold the engine to it: `ir14_2_one_ticket_fits_two_positions_of_one_stamp`, `birth_merged_and_netted_back` and the
  ticket of `birth_twins_of_one_stamp_and_one_counterparty`. They need no edit to show the refusal once L lands; where L
  changes `hu_183`'s arguments or `ExitNote`'s fields, their calls change with it.
- **Do not release BIRTH without L**: the tool's guard of IR14-2 is gone.

### With the one book and the sort

- **The one book's first landing** (`docs/DESIGN-ONE-BOOK.md`, "As built, the corrections of review IR20") is
  untouched. It decides which order rests; the stamp (E) stays the later landing of the two orders' own outputs. A
  rest now carries two things: its order's first landing and its side's birth as its seed. Two fills of one order carry
  one `first` and have two births of that side, the second of the first (`birth_two_fills_of_one_order`).
- **The sort's out** (`docs/DESIGN-SORT-LIVE.md`, 12.2, `KpfBiOut`, built: "As built, S1") copies, as rule 5 says: R takes
  X's 9 bytes from P and Y's from Q; Q', where `u < n_Q`, takes Q's 18. Its build added these to 12.2's list of what R
  and Q' write, and to its tests a byte off of each, refused (`sort_engine.rs`, `out_writes_and_copies`). X's and Y's tickets then follow R; Y's of Q follow both R and Q'
  (twins by descent).

### Bytes and stacks (m)

| Script | Bytes before (`449ca57`) | After | Deepest stack before (its own files' paths) | After (`birth_w3`'s paths) |
|---|---|---|---|---|
| `KpfOrderPlace` | 1,000 | **1,018** (+18) | 76 | **77** |
| `KpfOrderCancel` | 1,603 | **1,647** (+44) | 87 | **89** |
| `KpfOrderMatch` | 3,029 | **3,022** (-7) | 93 | **93** |
| `KpfOrderMatchBehind` | 4,530 | **4,594** (+64) | 117 | **119** |
| `KpfResTakeLeg` | 3,771 | 3,771 (its argument 9 bytes longer) | 166 | 166 (`auditOB_one_book`'s paths) |
| `KpfBiMerge` | 2,445 | **2,559** (+114) | 172 | **172** (merges by nobody, by A alone, by B alone and by both) |
| `KpfBiMergeBehind` | 2,970 | **3,091** (+121) | 188 | **188** |
| `KpfBiMergeHoldingFee` | 2,599 | **2,658** (+59) | 181 | **181** |
| `KpfBiMergeHoldingFeeBehind` | 3,111 | **3,174** (+63) | 197 | **197** |
| `KpfBiNet` | 3,843 | **3,418** (-425) | 148 | **136** |
| `KpfBiNetHoldingFee` | 6,902 | **6,285** (-617) | 184 | **171** |

- The deepest is 197, `KpfBiMergeHoldingFeeBehind`'s: 33 below the budget of 230 and 47 below the engine's 244. The
  merges are 59 to 121 bytes more than before the build (each side's choice of two slices and the signer's 2), and no
  stack rose; the nets and the match keep what dropping the prices promised saved.
- Pinned in `birth_w3`'s `birth_sizes_and_stacks` (bytes and stacks), in `auditOB_one_book`'s `ob_8_sizes_and_stacks`
  (the order scripts' bytes and stacks), in `auditIR20_one_book` (the match behind's 119), and the bytes in
  `bilateral_step1`, `bilateral_legs`, `bilateral_fee`, `either_engine` and `exposure`.
- Transactions: a placement 2,111 bytes (2,084 before), a match of two sides in the position 4,681 (4,670 before;
  `bilateral_step1`). A position's moving part is 183 or 249 bytes as before; an order's numbers are 108 bytes.

### Pins, old to new (m)

| What | Before (`449ca57`) | After | Where |
|---|---|---|---|
| The 183 manifest | `37d4a1a9` | `bce0a99a` | `either_engine` |
| The 249 manifest | `b6626945` | `f0ccc877` | `either_engine` |
| The default and 171 manifests | `a240b3ef`, `c13cce4d` | unchanged | `either_engine` |
| The live library (55 names): first 28, all 55 | `1439d972`, `26618ea4` | `81ba499f`, `b473a66a` | `either_engine` |
| Its genesis at 11 KAS a copy | `f80daec7`: 65 outputs, 5,834 bytes, 232,706 grams | `3f7598af`: the same outputs, bytes and grams | `either_engine` |
| Its registry of four anchors | `ee9f56ac` | `122a639b` | `either_engine` |
| The least copy, and the genesis at it | 6 KAS, 426,625 grams | unchanged | `either_engine` |
| A library written before (the list of 119) | first 93 `b86dc19e`, all `735fb354`; genesis `9505198e` (11,402 bytes, 465,419 grams), registry `686dfe46` | first 93 `a070deca`, all `773c72b4`; genesis `88bbb261` (the same bytes and grams), registry `fe494eec` | `either_engine` |
| The scripts' bytes and stacks | the table above, before | the table above, after | `birth_w3` and the files above |

The genesis's size and storage mass do not move (its outputs hold the scripts' hashes), so the least copy stays 6 KAS.
`cargo run -p kpf-artifacts -- check` prints "pinned artifacts match a fresh compile". These are the pins of this branch
alone; build L moves the 183 and 249 manifests and the libraries too, so whichever merges second rebases them (9.1).

### Tests

- `crates/kpf-protocol/tests/birth_w3.rs`, 9 tests:
  - `birth_of_a_match`: both matches write each side's birth of its order's seed and landing, computed here apart from
    the model; a side behind is born of its own order; A's birth of another landing and B's of A's seed are refused;
    a placement writing another seed than the signed one is refused; a cancel reads the twelve numbers.
  - `birth_chained_seed`: a rest carries its side's birth as its seed; the rest landed at the order's own DAA score is
    filled again and born `H(H(s, d), d)`, apart from `H(s, d)` (the mergeset case); a rest written with the order's own
    seed is refused.
  - `birth_twins_of_one_stamp_and_one_counterparty`: IR14-2's book with one counterparty; A's offered side of the one
    refused on the other (the note binds both births), taken on its own; a ticket on the twin executed exactly where
    `exit::hu_183` says it fits. One seed of A's reused at one landing: A's births alike, B's apart (the owner's own).
  - `birth_merged_and_netted_back`: IR12-9's last path, as above; on a tie the second's births refused (both, A's
    alone, B's alone).
  - `birth_merge_takes_the_later`: the later's births, read turned; a merge signed by A, A's time 2 more (not
    raised, B's raised, or raised by 1: refused); the parity step (A's 6,000 and 5,001 make 6,001, B signing makes B's
    6,002), left out: refused.
  - `birth_of_the_other_writers`: the 249 merges and the 183 holding-fee merge (ties; both sign, both times 2 more;
    the second's birth or a time not raised refused) and `KpfBiNetHoldingFee`.
  - `birth_kept_by_every_carrier`, `birth_two_fills_of_one_order` and `birth_sizes_and_stacks`.
- `auditIR14_exit.rs`, `ir14_2_one_ticket_fits_two_positions_of_one_stamp`: A's two births, and A's ticket on the twin
  as `hu` says (refused with L's binding of 138..147).
- `auditOB_one_book.rs`, `ob_7_every_line_a_sompi_off_refused`: A's and B's births a byte off, the long's rest's seed
  a byte off, and the short's rest written with the order's own seed, each refused by `KpfOrderMatch`; both births of
  the match behind a byte off refused there and by the take.
- `bilateral_step1.rs`: the placement and the cancel refuse another seed than the state's; the hand-built cancel and
  the arguments' places take the seed; the script's arithmetic read again (`raw`) writes the births and the rests'
  seeds.
- `bilateral_legs.rs` (`merge_random`: 1,000 pairs at the engine with odd and even times, by nobody or both, the
  output the model writes, a birth a byte off refused), `bilateral_fee.rs` (the fee merge's births and both times 2
  more), `either_engine.rs`, `either_model.rs` (the model's births, computed apart), `auditT32_legs.rs` (the script's
  merge read again), and every test that builds orders or reads births, adapted.
- `crates/kpf-cli/tests/indexer_cli.rs`, `the_indexer_rebuilds_births_of_matches_and_a_merge`: the seeds the tool drew,
  each side's birth rebuilt from them and the landings, the merge's the first's on a tie.
- `crates/kpf-cli/tests/auditIR14_cli.rs` and `bilateral_cli.rs`: `show` and `order match` print both births.

Run each alone as `CARGO_BUILD_JOBS=2 cargo test --jobs 2 -p kpf-protocol --test birth_w3` and
`CARGO_BUILD_JOBS=2 cargo test --jobs 2 -p kpf-cli --test indexer_cli`.

**Totals.** Every test binary run alone (`--test-threads=2`) before the merge with build L: kpf-protocol 90 binaries,
820 tests, and its library's 10; kpf-cli 43 binaries, 183 tests, and its library's 77; all pass. The binaries that ask
the feature `legacy` (40 of kpf-protocol, 15 of kpf-cli) are not built without it. Against the integration head
(`449ca57`: 89 and 43 binaries, 811 and 182 tests) the build adds `birth_w3`'s 9 tests and `indexer_cli`'s one, and
loses none.

### For the founder (each with a recommendation)

1. **Merge BIRTH and L together, and never release BIRTH alone.** On this branch the chain tells a side's twins apart,
   but a ticket's `h` binds its side's birth only with build L's state scripts, and the tool's guard of IR14-2 is
   gone. Recommended: merge L first or both at once (the second rebases its pins, as 9.1 says), then STEP and LEGS,
   then run W3.
2. **Offers end at what changes either birth.** An offered side's note binds both births and both keys, so a merge
   that takes the other side's birth from the other position, or the sort, ends it, though the side did nothing.
   Recommended: accept. An offer is a sale at a price the side sets now, re-placed at no risk; binding only the side's
   own birth would let a note of R be taken on Q' once the sort is built.
3. **The Indexer needs each order's landing.** A birth is of a landing, which the transaction does not show. The walk
   and the folder know every landing they read; an order older than the chain read is searched a day each way for a
   match of two sides in the position, and a match behind a reserve of such an order is not rebuilt. Recommended:
   accept, and start an Indexer at the library's genesis.
4. **A signer's merge time is 2 more, and the parity step may add 1.** A merged side's time may stand up to 3 DAA past
   the merge's coin, which holds its next statement back that long. Recommended: accept.
5. **A seed reused by its owner.** Another tool could place two orders of one seed that land at one DAA score: the
   owner's two positions are then twins of that side, and its own ticket fits both. Nobody else can cause it.
   Recommended: accept; the tool draws seeds at random, and a seed is 8 bytes of the owner's choosing.

## As built, build L (9 December 2026)

Build L is items 2 and 3 and item 4's binding, as sections 3 and 4 (second writing) say. BIRTH's scripts are untouched.
Section 4's second writing came before the build: the paper was corrected first, then built.

### What was built

- **The cut in row k** (3.1). `said` says the cut's scale (91..99), its leg k (100..108) and u (108..116).
  `KpfStmtAnswerRow` and `KpfBiAnswerRowHoldingFee` hold `0 < u < size` and the scale to leg k's at row k, and chain leg
  k as `size - u` in the second chain. Every other row chains as before.
- **No statement shows a leg.** `KpfBiState` and `KpfBiStateBehind` take a `form` of 122 bytes (the terms and the root).
  The position after takes its root from the last row's second chain. `KpfBiAnswerWithdraw` and
  `KpfBiAnswerWithdrawBehind` are shown the root (32 bytes) and read the cut from `said`.
- **Parts of any leg on the 183 form**, of positions of one to six legs. The least and the scaling are on the notional:
  N the last row's notional and w the piece's, `w x 10,000 >= N g` and w at least 0.2 KAS. The counter margins and the
  other side's margin are scaled to `(N - w) / N`.
- **On the 249 form** a mark cuts leg 1 (k = 1), as before. `KpfBiAnswerWithdrawBehind` reads the rows of up to six legs
  (tag 34), ready for LEGS.
- **The ticket** (4.1, 4.2): `xn` of 64 bytes, the chain before leg k and leg k. Its `h` binds the terms, T, the
  reserve behind (249), the side's own birth (A's 138..147, B's 147..156), leg k's identity (not its place) and the
  keeps. The trigger reads row k. A level that keeps units fires a part (kind 2) through the note, its amount the fee; a level
  that keeps nothing, or the time, fires the close (kind 4).
  - `KpfBiState` (183) and `KpfBiStateBehind` (249, one leg): kinds 2 and 4 through the note.
  - `KpfBiStateLegsBehind` (249, several legs): kind 4 through the note, at row k. Its levels must keep nothing.
  - The statement writes the note again as it was. After another key's part the ticket stands.
- **EXIT-ONE's (D) is retired** in the four ends of a withdrawal and a mark. The other side's time is as it was.
- **A side behind parts through its ticket** in cells a, b and c. The position pays none of the amount.
  `KpfBiApplyWithdrawBehind` pays the fee out of the side's reserve where that reserve is the one shown, and
  `KpfResSettleBilateral` where it is the receiving one (cell c). The reserve's held, output and free are less the fee,
  and its floors must hold after it, else the part is given back and nobody is paid.
- **The 249 apply** (2.3): its argument `kind` (2 or 3) after `moving`, and flag 3 required in the statement's first
  entry. A whole liquidation that stood is neither applied nor given back by it. The give-back writes the stater's time
  only where the bound position holds the stater's key with the time `t0 + 2 (md + 2 dp) + 1`: none for a stranger's.
  The row's chain is checked with `size - cut`.
- **The tool.**
  - `position exit --stop P [--stop-keep N] --take P [--take-keep N] [--leg K]`: a level says the units of leg K it
    leaves; nothing (the default) is the whole. A keep at or above the leg's units is refused. A keep on a position of
    several legs with a side behind is refused until LEGS.
  - `position exit --execute` reads row k's price and states a close or a part (183: `bilateral_ticket_part`; 249:
    `ticket_part_behind`, the reserve shown where the model shows it). `--prices` gives one price a leg.
  - `position withdraw --cut U --leg K`: a part of any leg by its side's key.
  - Ticket files keep `"ticket": {"k", "keep_lo", "keep_hi"}`. The folder's `exits.json` keeps each market's
    `stop_keep` and `take_keep`.
  - The loop (job exits) reads leg k's market, states every other leg at its own market's reading (one price a
    market), and executes a part where the level keeps units. It renews a ticket only after the side's own operations,
    since another key's part leaves the ticket standing. A renewal leaves out a level whose keep is at or above the
    leg's units.
  - The Indexer's TICKET lines say the leg and what each level keeps. Its JSON has `leg`, `low_keeps` and `high_keeps`.
    It reads the placement's payload, and rebuilds the 249 apply from its arguments (`kind` at 6) with a side
    behind's ticket fee out of its reserve.
  - `ask_judged` is unchanged. It refuses every input but the position, one close copy and the user's coins.

### The principle, checked

A ticket follows its position through everything others do; only the side's own operations end it (4.1). Against
what `h` binds:

- **Parts, marks and withdrawals of the other side**: they write the other side's time, margin, units and entries,
  none of which `h` binds. (D) is retired, so the side's time stays.
- **Another key's part through the ticket**: it writes no time of the side, and the note is written again.
- **The other side's hand-over**: its key, time and birth change; `h` binds none of them.
- **A merge** (BIRTH: each side takes the birth and the time of the input whose side time is later, ties the first's):
  the terms, the side's time and birth, the reserve behind it and the leg's identity are that input's, so its tickets
  cover the merged position. The merge appends the second's legs after the first's; the leg is bound by what it is,
  not its place, so a ticket of the second position fires at its leg's new place
  (`a_ticket_follows_its_leg_to_another_place`). This needed one change of the build: k was in `h`, and is not now.
  Nothing else is needed from the merge.
- **A whole exit** (kind 4) states every leg (`said` names none where there are several), so a stop closes the legs
  merged in from the other position too. Confirmed at the engine on a position of three legs.
- **The sort**: R and Q' both carry Y's birth. Nothing in L's scripts or model takes a birth to be unique among live
  positions: Y's ticket fits both and may execute on each. An execution spends the note and writes it again, so a
  second execution on the twin spends the new output. The tool's guard of IR14-2 (a ticket at levels other than the
  market's is refused where the folder holds a twin) treats twins by descent the same; BIRTH or the sort's build
  should narrow it to twins that are not of one descent.
- **The side's own operations** write its time (a statement, its hand-over, an offer of it taken, a merge it signs),
  which `h` binds: they end the ticket, as the principle asks.
- **Two legs of one identity** in one position (a merge of two positions of one market and direction): either may be
  shown. A close is the same; a part cuts the leg shown to the keep. The tool nets them first (decision 5).

### Departures, with reasons

- **The ticket binds the side's own birth, not both** (the coordinator's change of 9 December 2026, with BIRTH's one
  birth a side): A's 9 bytes at 138..147 for an A ticket, B's at 147..156 for a B ticket. The other side's birth, like
  everything else of the counterparty, is not bound, so the staying side's ticket survives the sort and the other
  side's hand-over. Until BIRTH merges the bytes hold the prices promised, read as bytes. L binds no birth for an
  offered side's note: its `h` is `KpfOfferTakeBilateral`'s, which hashes the moving part whole, both halves among it,
  and is not L's to change.
- **The placement's payload carries the leg and the keeps.** The note's state binds them inside `h` and does not say
  them. Without them, an Executor that did not place the ticket cannot rebuild `xn`, and a ticket that keeps units
  could be executed only by its own side. The tool's placement, renewal and replace write `kpf ticket 1` and, for each
  ticket that names a leg other than 1 or keeps units, its note state, k and the keeps (`docs/spec/forms.md`). No
  script reads it. A reader holds it to `h`, so a payload that lies makes the ticket fit no position. A ticket of the
  whole of leg 1 writes no payload, as before.
- **`KpfBiApplyWithdrawBehind` is 6,678 bytes and 193 deep**, not the trial's 6,578 and 190 (section 8). The trial had no
  fee out of the reserve (section 4's second writing).
- **`KpfBiAnswerWithdrawBehind` reads up to six rows** where `KpfBiStateBehind` states marks of one leg. The script is
  54 bytes shorter than before all the same, since it is shown no leg.
- **A part of several legs behind a reserve** is LEGS's (4.3). Until then the tool refuses a keep there, and the loop's
  renewal leaves out a level that keeps units there.

### Holes

- **Found in the build** (low, written in 4.1): retiring (D) reopens review T34-2 for offered sides, as T34 left it.
  There is no harm in coins, and the leaver's loop cancels a note of no position.
- **The paper's own** (2.3, 4.5) are closed as written: the apply's kind 3 without flag 3, the give-back's time for a
  stranger, the net that shifts the legs (the leg bound by what it is), and low-cost holding of a side behind by
  failing parts.
- **The binding without the root** stays open until BIRTH: **build L must not go live without build BIRTH** (4.5).
  The tool's guard of IR14-2 stays until then.

### Bytes and stacks, measured

The deepest is the compiler's (section 8's method), and the tests pin the deepest each path asked.

| Script | Bytes before | Bytes now | Deepest before | Deepest now |
|---|---|---|---|---|
| `KpfStmtAnswerRow` | 2,694 | 2,871 | 113 | 113 |
| `KpfBiAnswerRowHoldingFee` | 2,978 | 3,337 | 153 | 160 |
| `KpfBiState` | 3,418 | 3,698 | 134 | 127 |
| `KpfBiAnswerWithdraw` | 3,094 | 2,861 | 122 | 121 |
| `KpfBiStateBehind` | 4,276 | 4,375 | 120 | 116 |
| `KpfBiStateLegsBehind` | 3,148 | 3,402 | 133 | 133 |
| `KpfBiAnswerWithdrawBehind` | 3,281 | 3,227 | 114 | 118 |
| `KpfBiApplyWithdrawBehind` (`apply`, `back`) | 6,163 | 6,678 | 185, 100 | 193, 107 |
| `KpfResSettleBilateral` | 2,672 | 2,747 | 153 | 155 |

- The deepest of all is 193, 37 below the budget of 230.
- A part through a ticket on the 183 form is 6,010 bytes, of compute mass 9,980 and storage mass 44,426. The note goes
  in and out at 1 KAS, so the ticket's weight is as before (IR14-5).
- A statement on the 183 form carries `KpfBiState`, 280 bytes longer, and an `xn` 40 bytes shorter where no note is
  shown. The rounds of `bilateral_step2` move by 48,000 sompi.
- Binding the side's own birth (9 bytes) in place of both (18) costs each of the three state scripts 12 bytes (the
  slice by the side), and no stack.

### Pins, old to new

- **The artifacts.** The nine scripts above move, their bytes as in the table. `kpf-artifacts check` says "pinned
  artifacts match a fresh compile".
- **`either_engine.rs`**: the manifests, the shared one `a240b3ef` to `6ce4a658`, the 183 one `37d4a1a9` to
  `c3caca5c` and the 249 one `b6626945` to `edfd79ec`; the 249 library's first 93 `b86dc19e` to `a3cfe5e8`, all
  119 `735fb354` to `96767bb3`, its genesis `9505198e` to `d21a174c` and registry `686dfe46` to `e1f3d36d`; the 183
  library's first 28 `1439d972` to `860a83b4`, all 55 `26618ea4` to `3e52d3c2`, its genesis `f80daec7` to `e41744bb`
  and registry `ee9f56ac` to `72f6f522`. Size and storage mass do not move.
- **Sizes** in `auditP1_part`, `auditIR16_part`, `bilateral_fee`, `bilateral_legs`, `auditP2_part_behind`,
  `auditIR19_part_behind`, `auditM1_mark`, `auditM2_fee_mark`, `auditM3_both_behind` and `either_engine`: as the table.
- **Stacks**: `auditP1_part` and `auditIR16_part` `KpfBiState` 134 to 127 and `KpfBiAnswerWithdraw` 122 to 121
  (`KpfStmtApply` 71); `auditP2_part_behind` and `auditIR19_part_behind` `KpfBiStateBehind` 120 to 116,
  `KpfBiAnswerWithdrawBehind` 114 to 118, `KpfBiApplyWithdrawBehind` 185 to 193, `KpfResSettleBilateral` 153 to 155.
- **`bilateral_step2`**: the rounds 2.020256, 0.995254 and 0.045252 KAS to 2.020736, 0.995734 and 0.045732 (the
  statement 280 bytes longer, `xn` 40 shorter). Its time test: B states of T0 after A's applied withdrawal ((D)
  retired).
- **`auditIR16_part`** IR16-3: what each part paid B, 378,947,376 to 378,947,375 and 426,315,798 to 426,315,797 sompi
  (the scaling by the notional rounds a sompi the other way).
- **Turned by the layout**, each said in its test: IR19-1 (a part shown the leg is refused, the root taken), IR19-2
  and P1/IR16's B time (as it was, not raised), IR16-6 (a part of a fee leg is made on the 183 form), IR20 (the same in
  the model), X1 ((D) retired: the counterparty's applied withdrawal and mark leave the ticket), `auditT29_bilateral`,
  `auditT38_bifee` and `bilateral_step2` (the other side's time as it was), `bilateral_offer` (the leaver's note
  stands after the stayer's withdrawal at every entry's price, and is taken), `auditIR17_both_behind` and
  `auditIR19_part_behind` (the apply's `t` is argument 19, after `kind`), the ExitNote literals (k 1, keeps 0).
- **New**: `auditL_layout` (sizes 3,698, 2,861, 2,871, 3,337; stacks `KpfBiAnswerWithdraw` 121, `KpfBiState` 127,
  `KpfOfferPlaceBilateral` 60, `KpfStmtAnswerRow` 111, `KpfStmtDisputePoint` 79).
- **`auditM3_both_behind`** and **`auditIR17_both_behind`**: the apply's stack with both behind 185 to 193, the
  companion's 153 to 155; **`auditIR15_fee_mark`**: the apply's 185 to 193.

### Tests

Every binary was run one at a time, as `CARGO_BUILD_JOBS=2 cargo test --jobs 2 -p kpf-protocol --test <name>` and
`CARGO_BUILD_JOBS=2 cargo test --jobs 2 -p kpf-cli --test <name>`.

- **The default run**: `kpf-protocol` 90 binaries, 824 passed, none failed; `kpf-cli` 43 binaries, 183 passed, none
  failed. The binaries that need a feature (40 and 15) are not in it.
- **With the feature `legacy`**: `kpf-protocol` 40 binaries, 460 passed; `kpf-cli` 13 binaries, 29 passed.
  `auditT3_legtime` failed before build L: its list of the scripts that open a reserve's rows had not taken in
  `KpfResSettleBilateral` (step 3). The list is corrected.
- **New**: `auditL_layout` (10 tests); in `auditP2_part_behind` the three of build L on the 249 form (a stranger's part
  given back with no time, a side's part through its ticket in cells a, b and c, the apply refusing a whole
  liquidation); at the command line `a_ticket_keeps_units_and_its_part_is_executed` (`exit_cli`).
- `kpf-artifacts check`: "pinned artifacts match a fresh compile".

### Decisions for the founder

Decisions 7 to 9 were taken on 9 December. Open:

1. **Do builds L and BIRTH go live together?** Recommended: yes. Before BIRTH, two positions of one stamp, one key, one
   market and direction share a ticket (4.5).
2. **Does the loop keep one TP/SL a market, with its keeps in units?** The folder keeps a market's stop, take-profit and
   what each keeps, and places them on leg 1 of each position of that market. Recommended: yes. Keeps of other legs are
   set by hand (`--leg`).
3. **Is the ticket's leg and keeps carried in the placement's payload?** Recommended: yes, as built. It costs about 70
   bytes, and only for a ticket that names a leg other than 1 or keeps units. Without it only the side's own loop could
   execute such a ticket.
4. **Do the eleven over-long script headers move to `docs/spec/forms.md` in a comment-only commit?** Recommended: yes,
   after BIRTH merges, so that the two builds' artifacts move once.

## Merged, BIRTH and L (9 December 2026)

Build L (`par/buildL`, `3466259`) is merged into `par/birth` after BIRTH's commits; the two sections above hold as
written, each of its own build. On the merged tree a ticket's `h` binds its side's 9 bytes, A's at 138..147 and B's at
147..156, as BIRTH writes them: `ir14_2_one_ticket_fits_two_positions_of_one_stamp`, `birth_merged_and_netted_back` and
the ticket of `birth_twins_of_one_stamp_and_one_counterparty` now assert the binding and show the ticket refused on the
twin and on the position netted back; `birth_a_ticket_survives_a_merge_by_another_key` shows A's ticket of P fitting the
merged position B's key alone made of Q and P (A's birth and time P's, the later) at P's leg's new place, a stranger's
close through it taken, and A's ticket of Q dead there. The tool's guard of IR14-2 is gone on the merged tree, so twins
by descent (the sort's R and Q') take one ticket of Y's by design. L's `auditL_layout` reads the births where it read the
prices promised. The pins, from the merged compile (`kpf-artifacts check`: "pinned artifacts match a fresh compile"):
the 183 manifest `d3d4cd85` (L alone `c3caca5c`, BIRTH alone `bce0a99a`), the 249 manifest `b28bab1d` (`edfd79ec`,
`f0ccc877`), the default manifest `6ce4a658` (L's; BIRTH changes none of it), the live library's first 28 and all 55
`97b625b7` and `1053e37b`, its genesis `9f2200d6` and registry `43794f7a`, the library written before (first 93, all
119) `e394dc78` and `e3f458e8`, its genesis `90f00621` and registry `ee8d1c01`; sizes and storage masses as before
(5,834 bytes and 232,706 grams, 11,402 and 465,419; the least copy 6 KAS, 426,625 grams).

Two of L's tests change with the merge. `auditX1_exit`'s `each_operation_on_the_users_side_kills_it` held that a merge
by nobody ends A's ticket (the sentinels changed the bytes); by the principle it stands (A's birth and time the first's
on a tie), and the merge A signs ends it (A's time 2 more): both now asserted. `exit::tests::the_mark_and_the_note`
read the fee as the last 8 bytes of `xn`, which since L carries k and the keeps after it: it reads 32..40 and k at
40..48. Every test binary run alone (`--test-threads=2`) on the merged tree: kpf-protocol 91 binaries, 834 tests, and
its library's 10; kpf-cli 43 binaries, 184 tests, and its library's 77; all pass (the 40 and 15 that ask the feature
`legacy` are not built without it). `listen_cli`'s two reorganization tests failed in some runs and passed alone on
the same code: the loop learns what a transaction wrote by each file's modified time and length (`follow::act_since`),
and the dispute's object, written at its sending and again at its landing a round later, can match both within one
tick of the file clock. That is the reader's, not BIRTH's or L's, and is left to its own fix.

## As built, build STEP (9 December 2026)

Build STEP is item 1, a default in steps, as section 2 says after its second writing: the least fee, L's time and tickets
under the principle of 4.1, and why steps add no new risk for W. The paper was corrected first, then built. The order,
match, merge and net scripts (BIRTH's) are untouched.

### What was built

- **The step on the 183 form.** `KpfBiState` takes a liquidation (kind 3) that names no leg (16..24 nothing) and says a
  cut (108..116 something) as a step: its outputs are held as a part's, the fee the amount out of L's margin, the
  stater's margin on the cut and the fee one entry to the stater (no entry where together below 0.1 KAS, the fee then in
  W's margin), and the position after has W's time `t0 + max delay + dispute period + 1`, made odd (t0 + 701).
- **Its end.** `KpfBiAnswerWithdraw` is told the kind (2 or 3; 3 only of a cut) and judges a step: W's key, L below its
  line on the whole, u the least (at u the floor on what stays after `fee(w_u)`, at u - 1 not, two floors and two fees),
  the amount `fee(w_u)`, the outputs. FEE_MIN is 1,960,000 sompi.
- **The whole's refusal.** `KpfBiAnswerClose` is shown the largest leg and the chain before it (`lk`) and answers a whole
  liquidation WRONG where the whole's fee is above FEE_MIN and a step of n - 1 of that leg's units restores. R6's fee
  of the largest leg is retired: the fee is liq N, L's due at the most. It refuses to answer a liquidation that cuts
  (a step) either way, and answers a close that cuts WRONG.
- **The 249 form, one leg, cells a and b.** `KpfBiStateBehind` takes the step of the side in the position by the key of
  the side behind as a part (flag 3), any fee (paid with the bond), W's time t0 + 701. `KpfBiAnswerWithdrawBehind` is
  told the kind and judges it as on the 183 form, L's due its margin and its whole gain, FEE_MIN 3,680,000 sompi; cell c
  WRONG. `KpfBiAnswerCloseBehind` reads the leg's scale and units in `said` for the refusal. `KpfBiApplyWithdrawBehind`
  applies a step as a part, unchanged since build L.
- **No piece least** (review IR19-3) holds a step, in either state script (2.2).
- **The model.** `bilateral::{step_fee, step_restores, step_paid, step_time, step_outs_of, is_step, least_of}`,
  `Bilateral::{step, step_stated, least_step, whole_refused, step_after, after_of_kind, liq_or_step, line_parts,
  largest_leg_at, step_end_right}`; `Either::{least_step, whole_refused, step_next_at, step_end_right, stepped_by,
  step_stated, liq_or_step}`; `mark_applied` applies a step. Builders: `bilateral_step`, `bilateral_liq_or_step`,
  `close_leg_shown`, `bilateral_answer_by`; `step_behind`, `answer_withdraw_behind_by`.
- **The tool.**
  - `position liquidate` states the least step by default, of the largest leg whose step restores (a smaller leg may
    be L's hedge: cutting the largest narrows L's exposure most), or the whole where no step restores (or the least
    fee reaches the whole's). `--leg K` steps leg K; `--whole` states the whole and is refused where a step of the
    largest leg restores. It tells the cut, the fee, what L keeps, what W is paid, W's next time and the tickets. On
    the 249 form the same of one leg, `--whole` refused where a step restores.
  - The loop's job liquidate states the same (`liq_or_step`): a step where one restores, else the whole.
  - `statement answer`, the loop's answers and its shields answer a step by the withdrawal answers; `statement
    apply` writes a step's position after (`after_of_kind`) and tells it; on the 249 form a step is applied as a mark.

### L's time and tickets, checked

The principle of 4.1 against what a step writes (2.1, "L's time and L's tickets"):

- A step writes W's time alone, in the bound position (t0 + 2,601) and in the position after (t0 + 701). L's time is as
  it was in both, so L's tickets bind both (`the_stater_steps_again_from_t0_701` holds A's ticket's `h` equal before and
  after an applied step).
- What a step writes beside it (margins, counter margins, entries, leg k's units) is bound by no ticket (4.2). A level
  whose keep is at or above leg k's units after the cut cuts nothing; the other level and the stop of the whole stand.
- Nothing in a step needs L's time raised: L at its floor withdraws nothing; its own close and part, and its tickets'
  executions, are judged by the answers as on any position at its floor; a step and L's statement of one grid time race
  on one output. Raising it would only end L's stop where it is needed most.

### Departures, with reasons

- **`KpfBiAnswerClose` is shown the largest leg** (`lk`, its last argument). The first writing named `wl` alone. The
  refusal tests the deepest step, n - 1 of the leg's units, so it needs the leg's units and scale, which no row holds.
  Testing the whole leg instead would refuse the whole where no step restores, by up to the maintenance and the
  tolerance of one unit less the fee: on a coarse leg (a few units) a position neither stepped nor liquidated. The leg
  is opened against its row's chain, so it is not stated. On the 249 form of one leg `said` already holds both.
- **The withdrawal answers are told `kind`.** Their change hashed kind 2; a step is kind 3.
- **No piece least for a step** (2.2): held to 0.2 KAS, a step whose least piece is smaller could not be stated while
  its whole is refused. At the reference terms it bites only where the least fee allows the whole; at a tolerance of a
  few basis points it would leave a position neither stepped nor liquidated.
- **Below a payment, the fee goes into W's margin** (2.1). The brief put the fee and W's margin on the cut in one entry;
  a fee of a small book (0.0196 KAS) is below an entry's least (0.1 KAS) where W's margin on the cut is small too.
- **A close that says a cut is answered WRONG, not refused** (2.2, found in the build). Since 24 December 2026 it is not
  stated at all (review A24A-3).
- **The tool steps the largest leg whose step restores**, not the leg of the least cut: every leg's least cut is the same
  notional to a unit, and a smaller leg may be L's hedge.
- **R6's fee is retired** in `KpfBiAnswerClose` and the model: a whole that stands is one no step of the largest leg
  restores, and its fee is liq N (STEP2-LEGS 3.5 foresaw the refusal).

### Holes

Found in the build, each closed in the paper first and then in the scripts:

- **A close that says a cut** (16..24 nothing, 108..116 something) would be answered by no end answer once the close
  answers refuse a cut and the withdrawal answers take kinds 2 and 3 alone: its point 0 lapses, the stater's bond back,
  a free hold of the position for a dispute period and its lapse. The close answers now answer it WRONG and refuse only
  a liquidation that cuts (2.2).
- **A step held to a part's piece least** could not be stated where its least piece is below 0.2 KAS while its whole is
  refused: a position neither stepped nor liquidated (2.2). No piece least holds a step.
- **The refusal measured on the whole leg** would refuse the whole where no step exists, by the floor of one unit (a
  coarse leg): the same stuck position. The refusal tests n - 1 units of the shown leg.
- **A step's entry below a payment** (a small book's fee and W's small margin on the cut) could not be written. The fee
  goes into W's margin there.
- **A scale or a cut said past 64 bits** (review IR24-1, 11 December 2026, found after the build): the state scripts
  read the scale said and the cut of a step, held to the leg only by row k's answer, and the end computes the piece at
  `u - 1` beside the one at `u`. A scale of 10^18 and a cut of 10^18 were taken; the piece at `u - 1` passed 64 bits, so
  that the end was answered by neither verdict and its dispute lapsed, and the model's judge panicked on it. Now
  `KpfBiState`, `KpfBiStateBehind` and `KpfBiStateLegsBehind` hold the scale said to 1 to `SCALE_MAX` and the cut to
  above nothing wherever a piece is read (`KpfBiState` 4,068 bytes, `KpfBiStateBehind` 4,546, `KpfBiStateLegsBehind`
  4,789; the deepest stacks as before); a statement whose forged row passes 64 bits in an end is answered WRONG at that
  row, which the model names and the loop answers (`docs/DESIGN-LEG-OUT.md`, "The corrections of review IR24"), where
  the trace is the position's; of a trace whose last row is not, the ends read no number and point 0 is WRONG ("The
  corrections of review IR25" there).

Open, low:

- **The largest leg alone is tested.** On several legs a finer smaller leg may restore where the largest's n - 1 units
  do not; the whole is then allowed. It errs toward the whole (W paid the whole's fee), never toward a stuck position.
- **W chooses the leg.** The script lets W cut any leg, a hedge among them: L stands at its floor on what stays (the
  gross notional), with more net exposure, and the next step comes sooner. Each step needs L below its line at a true
  price and costs W a statement. The tool cuts the largest leg. Decision 4 below.

### Bytes and stacks, measured

The deepest is the compiler's (section 8's method: the entry padded until refused, 245 less the first padding
refused); the tests pin the deepest each path asked.

| Script | Bytes before | Bytes now | Deepest before | Deepest now |
|---|---|---|---|---|
| `KpfBiState` | 3,698 | 3,858 | 127 | 131 |
| `KpfBiAnswerWithdraw` | 2,861 | 3,858 | 121 | 125 |
| `KpfBiAnswerClose` | 3,505 | 3,901 | 121 | 124 |
| `KpfBiStateBehind` | 4,375 | 4,531 | 116 | 123 |
| `KpfBiAnswerWithdrawBehind` | 3,227 | 4,322 | 118 | 120 |
| `KpfBiAnswerCloseBehind` | 3,438 | 3,819 | 121 | 122 |

- The deepest of all is still the 249 apply's 193 (unchanged since build L), 37 below the budget of 230. The deepest of
  STEP's six is 131.
- A step's transactions, as `auditSTEP_step` prints them: on the 183 form the statement 5,579 bytes (compute mass
  8,979, storage mass 5,223) and its apply 2,691 bytes (5,611 and 13,359); behind a reserve the apply 9,427 bytes (12,757
  and 20,727). Each is far below the standard 100,000.

### Pins, old to new

- **The artifacts.** The six scripts move, their bytes as in the table. `kpf-artifacts check` says "pinned artifacts
  match a fresh compile". The shared manifest does not move (`6ce4a658`).
- **`either_engine.rs`**: the 183 manifest `c3caca5c` to `9e97b559`, the 249 one `edfd79ec` to `95abadad`; the 249
  library's first 93 `a3cfe5e8` to `d1f67d95`, all 119 `96767bb3` to `d8a5b283`, its genesis `d21a174c` to `60b1bdd0`
  and registry `e1f3d36d` to `b3057417`; the 183 library's first 28 `860a83b4` to `c95ec9df`, all 55 `3e52d3c2` to
  `cbb2f80f`, its genesis `e41744bb` to `5c2c4e45` and registry `72f6f522` to `98b7bca1`. Size and storage mass do not
  move. The 249 sizes: `KpfBiStateBehind` 4,375 to 4,531, `KpfBiAnswerWithdrawBehind` 3,227 to 4,322,
  `KpfBiAnswerCloseBehind` 3,438 to 3,819.
- **Sizes** in `auditIR16_part`, `auditIR19_part_behind`, `auditP2_part_behind`, `auditL_layout`, `auditM1_mark`,
  `auditM2_fee_mark`, `auditM3_both_behind`, `bilateral_fee`, `bilateral_legs` and `bilateral_step2`: as the table. The
  answers' argument counts in `bilateral_legs` and `bilateral_step2`: `KpfBiAnswerWithdraw` 19 to 20, `KpfBiAnswerClose`
  21 to 22.
- **Stacks**: `auditP1_part`, `auditIR16_part` and `auditL_layout` `KpfBiState` 127 to 131 and `KpfBiAnswerWithdraw` 121
  to 125; `auditP2_part_behind` and `auditIR19_part_behind` `KpfBiStateBehind` 116 to 123 and
  `KpfBiAnswerWithdrawBehind` 118 to 120.
- **`bilateral_step2`**: the rounds 2.020736 and 0.995734 KAS to 2.021056 and 0.996054, A's own late rounds 0.045732,
  0.538234 and 0.995734 to 0.046052, 0.538554 and 0.996054, B's least late round 4,573,200 to 4,605,200 sompi (the
  statement 160 bytes longer).
- **`auditIR16_part`** IR16-3: A's nets with 5, 2 and 1 units left 236,842,096, 410,526,306 and 468,421,043 sompi to
  238,289,470, 411,105,256 and 468,710,518: B now steps what stays at the truth, and A keeps its due less the step's
  fee where the whole paid it nothing below 0.1 KAS. One base unit left, 526,315,779, has no step.
- **Turned by the steps**, each said in its test: a whole liquidation where a step restores moves to a deeper price
  where none does, or becomes a step (`liq_or_step`): `bilateral_step2` (two2_ends_core, two2_liq, two2_state,
  two2_time, two2_held, two2_holds, two2_sizes; the whole at 8.03 where it was 8.2), `auditT29_bilateral`,
  `auditT32_legs` (R9 is the liquidation: the whole or a step of a leg), `bilateral_offer`, `bilateral_fee_model`,
  `bilateral_fee` (the whole by the fee after 19.5 days, not 12), `auditT38_bifee` (a tick past the line a step, its
  fee the cut's), `auditIR1_call`, `auditIR10_ir9`, `auditIR12_t0_future`, `auditPP_price_lapse`, `auditIR16_part`,
  `auditP2_part_behind` (the apply refuses a whole at 9.04); `bilateral_legs`'s `legs_step_fee` tests the refusal at
  its edge in place of R6's fee.

### Tests

Every binary was run one at a time, as `CARGO_BUILD_JOBS=2 cargo test --jobs 2 -p kpf-protocol --test <name>` and
`CARGO_BUILD_JOBS=2 cargo test --jobs 2 -p kpf-cli --test <name>`.

- **New**: `auditSTEP_step` (11 tests: the table of 2.1 at the engine; the least step and its neighbours, u - 1 and
  u + 1 wrong; the whole wrong where a step restores; the close answers refuse a step and answer a close with a cut
  WRONG; the stater again from t0 + 701 and not before; a step then a close against the close alone, to the sompi;
  the least fee; a lied step and its loss; cells a and b; random books against the model; sizes and stacks) and
  `step_cli` (2 tests: `position liquidate` steps by default on both forms; `--whole` and `--leg` refused where they
  must be; the apply's leg cut and time).
- **Before the merge below**, every default binary passed: `kpf-protocol` 91 binaries, 835 tests; `kpf-cli` 44
  binaries, 185 tests. The totals after the merge, with the libraries' own tests and the feature `legacy`, are in
  "Merged with BIRTH and L" below.
- `kpf-artifacts check`: "pinned artifacts match a fresh compile".

### Decisions for the founder

Decisions 1 to 4 of section 11 were taken as recommended. Open:

1. **Is the least fee a constant of the scripts at the measured cost of a step: 0.0196 KAS on the 183 form, 0.0368 KAS
   behind a reserve?** A new cost (a heavier apply, a relay floor raised) needs new scripts to follow it. Recommended:
   yes. The fee then pays the stater's costs down to the smallest book, and the whole is allowed where that floor
   reaches the whole's fee (3.92 and 7.36 KAS of notional).
2. **Below 0.1 KAS, does the step's fee go into the stepping side's margin?** The alternative is a fee entry that
   cannot be paid. Recommended: yes. The stepping side withdraws it with its margin, and the position holds what it
   held.
3. **Is a step held to no least piece of a part (0.2 KAS)?** Its least is the rule's, not the stater's choice. Held to
   it, a small step could not be stated while its whole is refused. Recommended: yes.
4. **May the stepping side cut any leg of a position of several legs, or only the largest?** Any leg is section 2.1's
   rule. A hedge leg cut leaves the stepped side at its floor with more net exposure. Each step still needs the side
   below its line at a true price, and costs the stepping side a statement. Recommended: keep any leg in the scripts;
   the tool cuts the largest leg that restores. Revisit with STEP-LEGS, which writes the steps of several legs behind
   a reserve.
5. **Do positions of several legs with a side behind keep the whole liquidation, with no refusal, until STEP-LEGS?**
   This is section 9's order: `KpfBiAnswerCloseLegsBehind`'s refusal lands with the step it refers to. Recommended:
   yes.

### Merged with BIRTH and L

`push/clean` (BIRTH and L merged, `caff983`) is merged into build STEP. The two touch no script in common: a step copies
both sides' births at 138..156 as every script but the match and the merges does, and leaves the stepped side's time
and birth as they were, so its tickets bind the position after (4.1). The merge kept both sides of every conflict (the
contracts README's rows, the 183 sizes and the answers' argument counts in `bilateral_fee` and `bilateral_legs`, the
249 sizes and the pins' notes in `either_engine`); `auditSTEP_step` gives its orders a seed and drops the prices
promised that BIRTH retired. Both `SHA256SUMS` were written again from the merged compile (`kpf-artifacts check`:
"pinned artifacts match a fresh compile"), and the pins are the merged compile's: the 183 manifest `a8894726` (STEP
alone `9e97b559`, BIRTH and L `d3d4cd85`), the 249 manifest `c69ceab8` (`95abadad`, `b28bab1d`), the default manifest
`6ce4a658` (moved by neither); the live library's first 28 and all 55 `d9d52880` and `d21e13c4` (BIRTH and L
`97b625b7` and `1053e37b`), its genesis `a88a6d39` and registry `b2160719` (`9f2200d6`, `43794f7a`); the library written
before, first 93 and all 119, `aa78c644` and `58aaec0a` (`e394dc78`, `e3f458e8`), its genesis `e944f664` and registry
`7a7eef8b` (`90f00621`, `ee8d1c01`); sizes and storage masses as before, each script's bytes and stacks its own build's.
Every test binary run alone (`--test-threads=2`) on the merged tree: kpf-protocol 92 binaries, 845 tests, and its
library's 10; kpf-cli 44 binaries, 186 tests, and its library's 77; with the feature `legacy`, kpf-protocol 40
binaries, 460 tests, and kpf-cli 13 binaries, 29 tests (`auditT1_cli` and `clearing_cli` ask `legacy-cli`, which no
build runs today); all pass. The run found one fault of STEP's tool, not of the merge: the loop told a mark of the
249 form by its first entry alone (flag 3), where the unit test
`a_mark_standing_again_late_is_applied_before_its_grid_step` states a mark of another entry. It now takes kind 2, as
before STEP, or a first entry of flag 3 (a step).

## As built, build LEGS (9 December 2026)

Built on branch `par/legs` from `caff983` (BIRTH and L merged), beside build STEP (`par/step`), as section 9.1 orders:
item 2 behind a reserve in cells a and b, and item 3's part of several legs. None of STEP's six scripts is touched. The
founder's decision 5 is taken as recommended: one leg cut a statement; behind a reserve, one leg a market; cell c of
several legs not built.

### What was built

- **`KpfBiStateLegsBehind` takes kind 2** (3.3). A mark of two to four legs, as many as the position's count says, one
  side behind (`ns`) and the other in the position; `said` a row a leg, 16..24 nothing. The amount, `asked`, the bond
  and the one output (flag 3) are a mark of one leg's (`KpfBiStateBehind`); the position after is closed by the last
  row's second chain and `i9(34)`. A part cuts leg k, 1 to n: the piece is u at row k's price by the scale said, at
  least N g / 10,000 and 0.2 KAS, N the last row's notional; both counter margins, and where the side behind parts the
  margin of the side in the position, are scaled to (N - w) / N rounded up, the rest of that margin paid to its key at
  the apply (review IR19-2). Five or six legs, and a mark with both sides behind, are refused.
- **A ticket's part of leg k** (4.1) through the side's note, by any key, on such a position: the trigger reads row k,
  `kp` is leg k's units less u, the amount is the note's fee, the note is written again. The side's own key writes its
  own time, the other side's key its own, a stranger none: nothing raises a side's time for another key's mark or part.
- **`KpfBiApplyWithdrawLegsBehind`**, new: `apply`, `back` and `release`, `KpfBiApplyWithdrawBehind` of two to four
  legs. The legs are shown one after the other, `mask` saying which carry a fee, and fold to the root the statement
  binds; `r` names each leg's row, two bits a leg, no two legs in one row, each row its leg's market, scale and limit.
  Each leg is entered again at its row's price, in the position and in its row together; the reserve's held moves by
  its side's whole gain (the fees to t0 among it) less a ticket's fee of its side, its basis by its gain by the prices;
  `F` loses each leg's floor at its entry (rounded down) and gains it at its price (rounded up); leg k's piece leaves
  its row, the ledger's gross, the basis and `F` as a payer takes a leg out at the new entry. The mark's test is the
  trial's (8): every row with none of the legs, of either side, and the rest of each leg's row on that leg's side ask
  the reserve's loss by the prices against the legs' notional at their entries, or beyond the legs' floor its whole
  loss less the lesser of the fees' bound and the floor's part of the entries (review IR15-1). Given back as for one
  leg; `back` one grid step after the mark could first be applied. Cells a and b only.
- **The end and the dispute** are as built: `KpfBiAnswerWithdrawBehind` (up to six rows since build L) answers point 0,
  the shared row answers the rows (the cut at row k), `KpfBiAnswerPriceLegsBehind` or its fee twin each price against
  its own market's note. `KpfStmtApply` refuses flag 3.
- **The genesis gains one name**: 56 names, 66 outputs, 5,921 bytes and 236,342 grams at 11 KAS a copy. The least copy
  is (56 + 2 + 2 + 6) x 4 x 10^12 / 450,000 = 5.87 KAS, so it **stays 6 KAS** (433,291 grams of 500,000 at 6 KAS). A
  library written before it (55) is read, and marks of one leg alone (`lib_has_legs`).
- **The model** (`either_legs.rs`): what a mark of several legs writes, the state's and the end's refusals, the apply
  (`mark_test_legs`, `mark_applied_legs`), the most a side takes out, the reserve shown (review IR5-3). `mark_refusal`
  and `mark_end_right` of `either.rs` hand a position of several legs to it; the paths of one leg are unchanged.
- **The builders**: `part_legs_behind`, `ticket_part_legs_behind`, `apply_mark_legs_behind`; `give_back_mark` names the
  apply of the position's form (`apply_of`).
- **The tool.**
  - `position mark` (the side behind) and `position withdraw` (the side in the position) of several legs: `--prices`
    one a leg, each its market's at `--t0`; a part with `--cut UNITS --leg K`. The reserve behind is read, and the mark
    is stated only where it would pay now; told the legs' prices, the part, what the reserve pays or is paid, its floors
    and what it holds before and after. Refused, said why: one price for several markets, a leg not there, a cut of all
    of a leg, a side below its own line (review IR16-1), a reserve that would not pay, two legs of one market, more than
    four legs, both sides behind.
  - `statement apply` applies it with `KpfBiApplyWithdrawLegsBehind`, or `--give-back` after its grid step.
  - `position exit --stop/--take ... --stop-keep/--take-keep N --leg K` is placed on a position of several legs behind a
    reserve where a mark of several legs takes it; the refusal "a level that keeps units ... fires nothing yet" is
    lifted there, and said why where it stays (cell c, two legs of one market, more than four).
  - `position exit --execute` states leg k's part through the note, every leg at its price (`--prices`).
  - The loop: job keep applies a mark of several legs that stood (or gives it back after its grid step), job watch
    judges and disputes it at each leg's market's reading, job exits executes a ticket's part of leg k and renews a
    level that keeps units there.
  - The Indexer rebuilds the position after a mark of several legs and the reserve after its apply from the apply's
    arguments (`mark_legs_applied_of`).
- **Cell c keeps one market a position** (decision 5). `position merge` refuses to join two markets where both sides
  are behind; the tool merges no position of this form on its own (the loop's merge job is of the 183 form), and a
  match writes a position of one leg. A mark of several legs there is refused by the model and by
  `KpfBiStateLegsBehind`. Keeping the markets apart costs no margin: each reserve counts each leg's floor whether the
  legs share a position or not.

### The relay, solved

Measured at the engine (`legs_sizes_stacks_and_masses`, m):

| Transaction | Bytes | Compute mass | Transient mass (normalized) | Storage mass |
|---|---|---|---|---|
| the apply of four legs, two of them fee legs, a part of leg 4 by the side behind paying the side in the position | 17,249 | 21,639 | 68,996 (34,498) | 8,765 |
| the apply of four legs, the reserve paying (the mark's test over four rows) | 17,155 | 21,185 | 68,620 (34,310) | 6,471 |
| the statement of four legs, a part of leg 2 by the side in the position | 7,085 | 10,685 | 28,340 (14,170) | 3,746 |

The heaviest apply's fee at the relay floor is 34,498 grams x 100 sompi = 0.0345 KAS. The node's limits, rusty-kaspa
v2.1.0 (the release the workspace pins), each read from its source:

| Limit | Value | Where | The heaviest apply |
|---|---|---|---|
| compute mass of a transaction | 500,000 | `mining/src/mempool/check_transaction_limits.rs`, `validate_transaction_limits_in_isolation`, against `Params::block_mass_limits` (`consensus/core/src/config/params.rs` 683, `TESTNET_PARAMS`) | 21,639 (4.3 %) |
| transient mass, 4 a byte (`consensus/core/src/constants.rs` 31, `TRANSIENT_BYTE_TO_MASS_FACTOR`) | 1,000,000 | the same | 68,996 (6.9 %) |
| storage mass | 500,000 | the same file, `validate_transaction_limits_in_context` | 8,765 (1.8 %) |
| an input's signature script | 250,000 bytes | `consensus/core/src/config/params.rs` 25, `MAX_SIGNATURE_SCRIPT_LEN`; `consensus/src/processes/transaction_validator/tx_validation_in_isolation.rs` 91 | about 16,000 |
| a script, a stack element | 1,000,000 bytes | `crypto/txscript/src/lib.rs` 78-79, `MAX_SCRIPTS_SIZE`, `MAX_SCRIPT_ELEMENT_SIZE` | 13,694 |
| the stack | 244 items | `crypto/txscript/src/lib.rs` 77, `MAX_STACK_SIZE` | 193 |
| signature operations of a P2SH input (standardness) | 15 | `mining/src/mempool/check_transaction_standard.rs` 17, `MAX_STANDARD_P2SH_SIG_OPS` | none: the apply checks no signature |
| the relay fee | 100 sompi a gram of the larger of the compute mass and half the transient mass | `mining/src/mempool/config.rs` 20, `DEFAULT_MINIMUM_RELAY_TRANSACTION_FEE`; `check_transaction_standard.rs`, `check_transaction_standard_in_context` | paid by the builder |

v2.1.0 has no standard mass of 100,000 a transaction: that was an older node's rule, and 3.3 above,
`docs/DESIGN-IR-CORRECTIONS.md` and "As built, build STEP" measured against it. A transaction is held to the block's
limits in each dimension. The heaviest apply is under 7 % of every one of them; 15,514 bytes is the heaviest
transaction relayed so far, not a limit.
**So four legs stay: neither a cap of three nor a split into two transactions is needed.** Cell c of several legs
(about 23,500 bytes, a transient mass of about 94,000) would fit too: it waits by decision 5, not by the relay.

### The stack, pinned

| Script | Bytes before | Bytes now | Deepest before | Deepest now |
|---|---|---|---|---|
| `KpfBiStateLegsBehind` | 3,402 | 4,421 | 133 | 119 |
| `KpfBiApplyWithdrawLegsBehind` (`apply`, `back`) | new (the trial 12,786) | 13,694 | (the trial 195) | 193, 110 |

The compiler's analysis (section 8's padding) and the engine's runs of the test paths both give 193 and 119 (110 of
`back`, by the analysis). The deepest is 193, 37 below the budget of 230. The state script fell 14 items: an end's note
and its entries moved into their own branch, so a mark never holds them. The apply is 908 bytes more than the trial:
`back`, `release`, a side behind's ticket fee and the flag-3 rule of 2.3, less the companion of cell c.

### Departures, with reasons

1. **Cells a and b only in the apply.** The trial held cell c; decision 5 leaves it out, so the apply holds no
   companion's address and no `t`, and refuses a position with both sides behind.
2. **The apply refuses to run** where a leg's stated price is not above nothing, a leg is not in the row named for it
   (or two legs are in one), or a cut is not 1 to n - 1. The apply of one leg gives back at once on a price not above
   nothing; here `back` gives the position back one grid step after it could first be applied, for 0.1 KAS of the
   stater's bond. Only a stater's lie reaches it, and a `require` costs fewer bytes and items than a second way out.
3. **`F` is summed, then held to nothing once**: `F - sum of floors out + sum of floors in - the piece's floor`. For one
   leg the two orders agree; `F` holds every open leg's floor at least rounded down, so no sum of steps falls below it.
4. **The apply takes kind 3 with flag 3 already**, as the apply of one leg does, so that STEP-LEGS's step of several
   legs needs no change of it. Until STEP-LEGS no statement of several legs writes such an entry:
   `KpfBiStateLegsBehind`'s kind 3 is a whole liquidation, flag 0, which the apply and `back` refuse (tested).
5. **The model of several legs is a module of its own** (`either_legs.rs`), the two entry points of `either.rs` handing
   a position of several legs to it, so that STEP's changes to the paths of one leg merge apart.

### Holes and limits found in the build

1. **A stranger's merge in cell c** (low; no coins at risk). `KpfBiMergeBehind` merges by nobody's signature two
   positions of the same two keys and reserves whose orders were all marked, neither side having stated. With both sides
   behind it can so join two markets the tool keeps apart. Such a position takes no mark and no part (not built): the
   levels of its tickets that keep units fire nothing while it has several legs, which section 4.1's principle would
   not allow (another's act ends nothing of the side's); its tickets' whole levels and each side's own close work. The
   tool states the refusal where it meets one.
2. **Two legs of one market and one direction behind a reserve** (low; no coins at risk). A merge of two fills of one
   market with one counterparty (by anyone where neither side stated) makes a position the apply never takes (one leg
   a row) and `KpfBiNetBehind` never joins: it sets off opposite directions only (their entries' rounding would stay in
   a reserve's basis). Its marks and the part levels of its tickets wait; its whole close and its tickets' whole levels
   work. Section 3.2's "the tool nets first" holds of opposite directions only.
3. None in the two scripts: each byte of the apply is held to the model and to the reserve computed apart from it
   (`expected`), on 2 to 4 legs, both cells, fee legs, parts, tickets and 4,000 random books.

### Pins, old to new

From the merged compile (below, "The merge"); each pin LEGS moved, with what it was at `caff983`, what STEP alone made
it, and what LEGS alone made it.

| What | At `caff983` | STEP alone | LEGS alone | Merged | Where |
|---|---|---|---|---|---|
| The 249 manifest | `b28bab1d` | `c69ceab8` | `e46b491c` | `e7759c1b` | `either_engine` |
| The 183 manifest, the default manifest | `d3d4cd85`, `6ce4a658` | `a8894726`, `6ce4a658` | unchanged | `a8894726`, `6ce4a658` | `either_engine` |
| The live library, first 28 | `97b625b7` | `d9d52880` | `97b625b7` | `d9d52880` | `either_engine` |
| The live library, all (55, now 56) | `1053e37b` | `d21e13c4` | `301b1ca6` | `dc8063d7` | `either_engine` |
| Its genesis at 11 KAS a copy | `9f2200d6`: 65 outputs, 5,834 bytes, 232,706 grams | `a88a6d39` (the same) | `47ffae05`: 66 outputs, 5,921 bytes, 236,342 grams | `a83c2fd5`: 66 outputs, 5,921 bytes, 236,342 grams | `either_engine` |
| Its registry of four anchors | `43794f7a` | `b2160719` | `f65d65d0` | `cf965f98` | `either_engine` |
| The least copy, and the genesis at it | 6 KAS, 426,625 grams | the same | 6 KAS (5.87), 433,291 grams | 6 KAS (5.87), 433,291 grams | `either_engine` |
| A library written before: first 93 and all 119 (the apply of several legs is not of it) | `e394dc78`, `e3f458e8` | `aa78c644`, `58aaec0a` | `e394dc78`, `1176ccd9` | `aa78c644`, `c55ca735` | `either_engine` |
| Its genesis and registry (11,402 bytes, 465,419 grams throughout) | `90f00621`, `ee8d1c01` | `e944f664`, `7a7eef8b` | `ce37c033`, `408db67b` | `867617df`, `818240e9` | `either_engine` |
| `KpfBiStateLegsBehind` | 3,402 bytes, 133 deep | unchanged | 4,421 bytes, 119 deep | the same | `either_engine`, `legs_w3` |
| `KpfBiApplyWithdrawLegsBehind` | none | none | 13,694 bytes, 193 deep | the same | `either_engine`, `legs_w3` |
| The library's names (`bilateral_lib_names`) | 55 | 55 | 56 | 56 | `bilateral_step1`, `bilateral_step2`, `bilateral_fee`, `bilateral_legs`, `bilateral_offer`, `auditT39_either` |
| The library's script count at the command line | 55 scripts | 55 scripts | 56 scripts | 56 scripts | seven `kpf-cli` binaries |

`cargo run -p kpf-artifacts -- check` prints "pinned artifacts match a fresh compile".

### Tests

- `crates/kpf-protocol/tests/legs_w3.rs`, 7 tests:
  - `legs_marks_and_parts_applied`: 2, 3 and 4 legs of as many markets, a fee leg among them, cell a (a plain mark and
    a part of leg 2 taking out 0.1 KAS) and cell b (the side behind parts leg 1, the side in the position paid its
    margin on the cut units), and the other way round; each reserve's rows (units, gross, entries), `F`, basis and
    held as computed apart, the engine's outputs the model's, the other side's time as it was.
  - `legs_given_back_and_back`: a reserve that does not pay gives back (the stater's time t0 + 701, its bond back);
    `back` refused a DAA before its grid step and taken at it; a whole liquidation of several legs refused by the
    apply's give-back and by `back`.
  - `legs_one_leg_a_row`: two legs of one market refused by the model; the apply's rows forged onto one row, onto each
    other's or onto an empty one refused at the engine; a mark with both sides behind refused by the model and by
    `KpfBiStateLegsBehind`.
  - `legs_a_tickets_part_of_leg_k`: an Executor's part of leg 2 through the ticket, in cell a (the fee out of the side's
    margin) and cell b (out of its reserve), the ticket standing, the side's time as it was; the level fires once.
  - `legs_disputes`: the end RIGHT and a forced WRONG refused; a lied price of leg 2 answered WRONG and the truth RIGHT
    with its own market's citation.
  - `legs_random_books_keep_their_floors`: 4,000 random books of two to four legs, either side behind: 1,965 applied,
    each reserve as computed apart and `held - owed >= F`; 68 given back, the reserve as it was; 1,847 refused when
    stated (an end the answer would find wrong, a margin below nothing, a piece below the least).
  - `legs_sizes_stacks_and_masses`: the bytes and stacks above, and the masses.
- `crates/kpf-cli/tests/legs_behind_cli.rs`, 5 tests: a mark and a part of two legs from files and their applies, and
  the refusals; a ticket on leg 2 keeping units placed and executed by a key of neither side, applied; the Indexer
  (`registry sync`) rebuilding the position and the reserve after a mark of two legs; the loop applying it (A's) and
  judging it right (B's); `position merge` refusing two markets with both sides behind.
- `either_engine`: the sizes (28 scripts), the libraries' pins, a library of 55 (before LEGS) read.

Run each alone as `CARGO_BUILD_JOBS=2 cargo test --jobs 2 -p kpf-protocol --test legs_w3` and
`CARGO_BUILD_JOBS=2 cargo test --jobs 2 -p kpf-cli --test legs_behind_cli`.

**Totals.** Every default binary run alone (`--test-threads=2`) on the merged tree (below, "The merge"):
`kpf-protocol` 93 binaries, 852 tests, and its library's 10; `kpf-cli` 45 binaries, 191 tests, and its library's 77;
all pass. Against STEP merged with BIRTH and L (92 and 44 binaries, 845 and 186 tests) the build adds `legs_w3`'s 7
tests and `legs_behind_cli`'s 5, and loses none. The run found one pin more of the library's count, `indexer_cli`'s
64 copies in a registry's folder (65 with the new apply), moved, and that binary passed alone after;
`listen_cli`'s two reorganization tests passed. The binaries that ask the feature `legacy` (40 and 15) are not in
the default run and were not run.

### The merge

`push/clean` at `79b5434` (build STEP, merged with BIRTH and L) is merged into build LEGS. The two touch no script in
common: STEP's six are of one leg and of the 183 form, LEGS's two of several legs behind a reserve.
`KpfBiAnswerWithdrawBehind`, which STEP tells the kind, answers a mark of several legs as before (`legs_disputes` on the
merged tree: RIGHT, and a forced WRONG refused). The conflicts, each resolved keeping both sides:

- the two crates' lists of test binaries (`auditSTEP_step` and `legs_w3`, `step_cli` and `legs_behind_cli`);
- the Indexer's statement of kind 2 or 3: a mark of several legs first, then STEP's step of one leg, then a mark of one
  leg;
- the give-back of the loop and of `statement apply`: the apply of the position's form (`apply_of`), the position given
  back as the statement wrote the stater's time;
- `either_engine`'s sizes (STEP's three scripts and LEGS's two) and the notes of its pins.

The artifacts were written again from the merged compile (`kpf-artifacts check`: "pinned artifacts match a fresh
compile"), and every pin was taken from it (the table above), none by hand. The two scripts' new comments were
shortened to `contracts/COMMENTS.md`'s rules in the same commit (the apply's header to 26 lines, no review ids): no
byte of code moved, the 249 manifest only. A step of several legs behind a reserve stays STEP-LEGS's:
`KpfBiStateLegsBehind` states no kind 3 with a cut yet, and the new apply already takes one (departure 4).

### Decisions for the founder (each with a recommendation)

1. **Four legs a mark behind a reserve, in one transaction.** It is 17,249 bytes, above the 15,514 relayed so far and
   within every limit of the node's release by more than ten times. Recommended: keep four legs, and watch the first
   apply of four legs on testnet-10 in W3.
2. **A stranger's merge can join two markets in cell c** (hole 1). Recommended: at the next change of `KpfBiMergeBehind`
   and its fee twin, refuse a merge that joins two markets where both sides are behind unless both keys sign; until
   then accept (nothing of coins is at risk, the whole levels and the sides' closes work).
3. **Two legs of one market and one direction behind a reserve** wait for marks and parts (hole 2). Recommended: after
   W3, let `KpfBiNetBehind` join two legs of one direction (the reserve's rounding kept in the floor, not the basis), or
   let the apply hold two legs a row; until then the tool says so, and the side closes whole or keeps its fills apart.
4. **The apply refuses to run on a stated price not above nothing** (departure 2), where the apply of one leg gives back
   at once. Recommended: accept.

## As built, build STEP-LEGS (9 December 2026)

Built on branch `par/stepl` from `9575642` (BIRTH, L, STEP and LEGS merged, with live run 37), as section 9.1's last row
orders, with the three gaps STEP and LEGS found. The paper is "STEP-LEGS" above, written first; this part says what
was built and measured.

### What was built

- **The step of several legs behind a reserve** (SL.1). `KpfBiStateLegsBehind` takes a liquidation that names no leg
  and cuts leg k as a step. It writes its mark of several legs (flag 3) with any amount, no piece least and the stater's
  time t0 + 701 in the position after. The stater is the key of the side behind, and the side said is in the position.
- **No change of the end or the apply.**
  - `KpfBiAnswerWithdrawBehind` answers the step as built: told `kind` 3, it reads the rows of several legs and the tag
    34, and its step branch reads leg k's price from row k.
  - `KpfBiApplyWithdrawLegsBehind` takes kind 3 with flag 3 (LEGS, departure 4), confirmed at the engine on two, three
    and four legs, a fee leg among them. The piece leaves the stater's row of leg k, `F` falls, the side's loss goes in,
    and the fee and the bond go to the stater. Where the stater's reserve is called, the position is given back with the
    stater's time t0 + 701.
- **The whole's refusal of every leg** (SL.2).
  - `KpfBiAnswerClose` and `KpfBiAnswerCloseLegsBehind` are shown, of a liquidation, every leg (`lk`) and the mask of
    those with a fee (`mk`), folded to the root.
  - Each tests once, at `wd`, the most a leg's deepest step is worth. The whole is WRONG where that step restores, the
    whole's fee being above FEE_MIN.
  - `KpfBiAnswerCloseLegsBehind` tests only where the apply takes a step: two to four legs, no two of one market (the
    markets' pushes, every pair, in three registers).
  - It `require`s that a liquidation cuts nothing, and answers a close that cuts WRONG, as `KpfBiAnswerCloseBehind`
    does.
  - `KpfBiAnswerCloseBehind` (one leg) is not changed: its leg is the largest and the only one.
- **A merge with both sides behind is signed by both** (SL.3). `KpfBiMergeBehind` `require`s both signatures where both
  sides are behind, of two markets (the founder's decision) or of one (found in the build, below).
- **No two legs of one market and one direction behind a reserve** (SL.4).
  - Both merges show the first position by all its legs (`legs1`, and `mask1` in the fee twin) in place of its last leg
    and the chain before it.
  - Each leg of the second, turned where it is, is held to differ from each of the first's in its market's push or its
    direction. The first's are kept in five registers, `y1` to `y5`.
- **The model.**
  - `bilateral::deepest_step_at`, and `Bilateral::whole_refused` of every leg.
  - `Either::{legs_below_line, legs_least_step, legs_whole_refused, legs_step_next, legs_stepped_by, legs_step_stated,
    legs_step_order, legs_liq_or_step}` in `either_legs.rs`, `legs_step_refusal` and `legs_step_end_right` there too.
    `Either::whole_refused`, `step_refusal` and `step_end_right` hand a position of several legs to them.
  - `mark_applied_legs` applies a step.
  - `Either::one_way_twice` (gap C), and `merged` and `merged_fee` refuse as the scripts do. Their arithmetic is
    `merged_any` and `merged_fee_any`, for a test's forgeries.
- **The builders.** `step_legs_behind`; `close_legs_behind_shown` and `bilateral_build::close_legs_shown` (`lk` and
  `mk`); `answer_close_behind` shows them for several legs; the merges show the first position whole;
  `merge_behind_as` and `merge_behind_fee_as`.
- **The tool.**
  - `position liquidate` on a position of several legs behind a reserve states the least step of the largest leg whose
    step restores, told before it is signed. `--leg K` steps leg K, refused where no step of it restores, said why.
    `--whole` is refused where the whole would be answered WRONG, naming the leg with `wd`. Where no step restores, or
    the apply takes none, it says so and states the whole.
  - On the 183 form `--whole`'s refusal names the leg with `wd`, not the largest.
  - The loop's job liquidate asks `legs_liq_or_step`: due where a step or the whole is due, and it runs `position
    liquidate`, which steps by default.
  - The Indexer rebuilds the position after a step of several legs, from the statement and from the apply's
    arguments (the stater's time t0 + 701).
  - `position merge` refuses gap C, said why. The help says both.

### Departures, with reasons

1. **One test at `wd`, not a test a leg.** The paper's comparison, built: one test after the loop. A test a leg would be
   exact to the sompi; this one misses a step that restores by less than two sompi, where the whole stands.
2. **The pairs in three registers** (and five in the merges). The first writing compared each leg against a byte string
   of the earlier legs' markets in an inner loop: 5,716 bytes for `KpfBiAnswerCloseLegsBehind`, and 4,730 and 4,917 for
   the merges. Registers cost a stack item each and no inner loop: 5,204, 3,899 and 4,104.
3. **Two legs of one market in the close answer** (SL.2, found in the paper). Gap C leaves opposite directions of one
   market mergeable, and the apply takes no step of such a position. So the refusal asks no two legs of one market,
   not only no two of one market and one direction.
4. **The 183 form's refusal of the largest leg, its `lk` of one leg and the chain before it, retired.** Every leg is
   shown, in place of the one.

### Holes found and closed

- **A step answered WRONG by the close answer.** `KpfBiAnswerCloseLegsBehind` answered every kind 3. Shown a step, it
  would find its outputs are not an end's and answer WRONG, so anyone could kill a right step at point 0. It now
  `require`s no cut of a liquidation, as STEP made the other two (SL.2, the guard).
- **A position neither stepped nor liquidated, behind a reserve** (SL.2). Without the market test, a position of two
  opposite legs of one market below its line would have its whole refused while the apply refuses every step of it.
  The refusal holds only where the apply takes a step.
- **The stater whose margin does not cover the side's gain** (found by the random books, the 183 form). Both sides can
  stand below their lines where the side's gain is more than the stater's margin: the stater's due is nothing. There a
  whole of the side may be refused while no step of it can be stated (`KpfBiState` refuses a margin below nothing). It
  is not held: the stater stands below its own line with a due of nothing, so no step of it restores, and the side
  liquidates it whole. `random_books_the_refusal_is_sound` checks it on every such book. It was so with the largest
  leg's refusal of STEP too.

- **A stranger's merge of one market with both sides behind** (SL.3, found in the build). Gap B's decision named two
  markets; a merge of two opposite legs of one market there by nobody's signature made a position of several legs that
  takes no mark or part, its part levels waiting for a net, and of equal sizes for ever. Every merge with both sides
  behind is now signed by both, which costs `position merge` its `--both` there and nothing else.

Open, low:

- **Two legs of one market of one direction made before this build** stay as they are. Only merges from now on are held
  to gap C; testnet positions only.

### Bytes and stacks, measured

The deepest is the compiler's (section 8's padding, 245 less the first padding refused), the same as the engine's runs
of `steplegs_w3`'s paths.

| Script | Bytes before | Bytes now | Deepest before | Deepest now |
|---|---|---|---|---|
| `KpfBiStateLegsBehind` | 4,421 | 4,577 | 119 | 126 |
| `KpfBiAnswerCloseLegsBehind` | 3,539 | 5,204 | 124 | 129 |
| `KpfBiAnswerClose` | 3,901 | 4,077 | 124 | 122 |
| `KpfBiMergeBehind` | 3,091 | 3,899 | 188 | 192 |
| `KpfBiMergeHoldingFeeBehind` | 3,174 | 4,104 | 197 | 202 |

- The deepest of all is now the fee merge's 202, 28 below the budget of 230. The apply's 193 and the end's 120 are
  unchanged.
- The paper estimated about 4,550, 4,500, 4,100, 3,700 and 3,900 bytes: the close answer of several legs is 700 more,
  its four legs unrolled with the deepest step and the pairs in each.

### The transactions (m, `sizes_stacks_and_masses`)

| Transaction | Bytes | Compute mass | Transient mass (normalized) | Storage mass |
|---|---|---|---|---|
| the apply of a step of four legs, two with a fee | 17,153 | 21,183 | 68,612 (34,306) | 8,348 |
| the answer of a whole of four legs (the legs shown) | 7,780 | 11,100 | 31,120 (15,560) | 12,206 |
| the answer of a whole of six legs, 183 form | 7,038 | 10,358 | 28,152 (14,076) | 11,156 |
| a merge of three legs and one | 6,261 | 9,581 | 25,044 (12,522) | 14,188 |
| a fee merge of two legs and one | 6,402 | 11,622 | 25,608 (12,804) | 14,496 |

The heaviest transaction is still LEGS's apply of four legs with a part paying the side in the position: 17,249 bytes,
a transient mass of 68,996, compute 21,639, storage 8,765. Every transaction is under 100,000 in every mass dimension,
as nodes of v2.0.1 ask before Toccata.

### Pins, old to new

Every pin was taken from a fresh compile (`kpf-artifacts write`, then `kpf-artifacts check`: "pinned artifacts match a
fresh compile"), none by hand: of STEP-LEGS alone, then of the tree merged with build BAND (below, "The merge").

| What | At `9575642` | STEP-LEGS alone | BAND alone (`8e2c78d`) | Merged | Where |
|---|---|---|---|---|---|
| The 183 manifest | `a8894726` | `036eb3ac` | `0129d235` | `b5038c4d` | `either_engine` |
| The 249 manifest | `e7759c1b` | `663b7f50` | `0050c969` | `86d10bdf` | `either_engine` |
| The default manifest | `6ce4a658` | unchanged | `f1a155c3` | `f1a155c3` | `either_engine` |
| The live library, first 28 (`KpfBiAnswerClose` among them) | `d9d52880` | `f8a5bb9f` | `ff109272` | `5a99f5bd` | `either_engine` |
| The live library, all 56 | `dc8063d7` | `ee5e8bbb` | `64adc083` | `9f829ed6` | `either_engine` |
| Its genesis at 11 KAS a copy (66 outputs, 5,921 bytes, 236,342 grams: no name more) | `a83c2fd5` | `b698f948` | `2a1b7c8e` | `cd6179cd` | `either_engine` |
| Its registry of four anchors | `cf965f98` | `54ba36e5` | `0451f8f7` | `7864cd74` | `either_engine` |
| The least copy, and the genesis at it | 6 KAS (5.87), 433,291 grams | unchanged | unchanged | unchanged | `either_engine` |
| A library written before: first 93 and all 119 | `aa78c644`, `c55ca735` | `4d5bcd8d`, `6b78a89a` | `78651a13`, `c5408b98` | `0030c944`, `c4c21f20` | `either_engine` |
| Its genesis and registry (11,402 bytes, 465,419 grams throughout) | `867617df`, `818240e9` | `5a810075`, `9e17c1e8` | `3fe99125`, `d63f66ea` | `3f0c4a66`, `3c9d3383` | `either_engine` |

The script rows below are STEP-LEGS's alone and stand merged: BAND touched none of these five scripts.

| Script | Was | Now | Where |
|---|---|---|---|
| `KpfBiStateLegsBehind` | 4,421 bytes, 119 deep | 4,577, 126 | `either_engine`, `legs_w3`, `steplegs_w3` |
| `KpfBiAnswerCloseLegsBehind` | 3,539 | 5,204, 129 (121 on `steplegs_w3`'s sizes paths) | `either_engine`, `steplegs_w3` |
| `KpfBiAnswerClose` | 3,901, 124; 22 arguments | 4,077, 122; 23 (`mk`) | `auditSTEP_step`, `bilateral_legs`, `bilateral_step2`, `bilateral_fee`, `steplegs_w3` |
| `KpfBiMergeBehind` | 3,091, 188 | 3,899, 192 | `either_engine`, `birth_w3`, `steplegs_w3` |
| `KpfBiMergeHoldingFeeBehind` | 3,174, 197 | 4,104, 202 | `either_engine`, `birth_w3`, `steplegs_w3` |

Tests turned by gap C, each said in its test: the merges of two fills of one market and one direction in
`auditIR12_t0_future`, `auditIR14_exit`, `auditX1_exit`, `birth_w3`, `either_engine` (`fee_forms_apart`,
`a_stranger_closes_a_called_reserves_positions`) and `either_cli` are now of opposite directions. `either_engine`'s
`several_legs_merged_netted_and_ended` puts its second leg in a second market, so that the net still leaves two legs.
`auditIR5_rebuildC`'s merged book (IR5-2) and `auditIR7_rebuildD`'s six legs closed by both build the position by
`Either::merged_any`, the arithmetic of a merge made before this build, which testnet may hold. `legs_w3`'s two legs of
one market are of opposite directions, and its cell c merge is signed by both (gap B).

### Tests

- `crates/kpf-protocol/tests/steplegs_w3.rs`, 8 tests:
  - `steps_of_several_legs_applied`: 2, 3 and 4 legs (a fee leg among them), cells a and b either way round, each just
    below its line. The tool's step is the largest leg that restores. Every leg whose step restores is stepped by its
    least, answered RIGHT, and applied: the stater's reserve as computed apart (`expected`), `held - owed >= F`, the fee
    and the bond to the stater, its time t0 + 701, the stepped side's as it was. u + 1 and u - 1 are answered WRONG. A
    step by the stepped side's key or a stranger's is refused by `KpfBiStateLegsBehind`.
  - `the_stater_steps_again_and_given_back`: a second step at t0 + 700 refused by the model and the script, at t0 + 800
    taken and RIGHT; given back where the stater's reserve is called, its time t0 + 701.
  - `the_whole_of_several_legs`: the whole WRONG just below the line, RIGHT where no step restores; RIGHT on two
    opposite legs of one market (a step would restore, but the apply takes none) and on a small book (the least fee
    reaches the whole's). The close answer refuses a step either way, and answers a close that cuts WRONG.
  - `gap_a_books`: books A1 and A2 on the 183 form and behind a reserve, a coarse largest leg: the rule of the largest
    leg allowed the whole; now WRONG, and the step of leg 2 RIGHT.
  - `gap_b_cell_c_merge`: with both sides behind, of two markets and of one, refused by nobody, A alone and B alone (the
    model, and forged at the engine), taken by both, each time 2 more.
  - `gap_c_one_market_one_direction`: refused by both merges (the model, and forged at the engine), the pair with the
    first position's first leg too; opposite directions taken and netted.
  - `random_books_the_refusal_is_sound`: 1,500 books of each form, below the line: every whole refused has a step of
    the leg with `wd`, stated and RIGHT (or, on the 183 form, its stater below its own line, whose whole stands); every
    leg whose step restores by two sompi or more refuses the whole.
  - `sizes_stacks_and_masses`: the five scripts' bytes and seven scripts' deepest stacks pinned, and the masses of
    the table above, each under 100,000.
- `crates/kpf-cli/tests/steplegs_cli.rs`, 3 tests: `position liquidate` steps a position of two legs behind a reserve
  by default (the model's statement), `--whole` refused, `--leg` the other leg, applied with R, the whole far below;
  the loop's job liquidate states the step; `position merge` refuses gap C, said why.

Run each alone as `CARGO_BUILD_JOBS=2 cargo test --jobs 2 -p kpf-protocol --test steplegs_w3` and
`CARGO_BUILD_JOBS=2 cargo test --jobs 2 -p kpf-cli --test steplegs_cli`.

The totals of the full default runs, on the tree merged with build BAND, are in "The merge" below.

### The merge

`push/clean` at `8e2c78d` (build BAND, the price band, merged with LEGS and live run 37) is merged into build STEP-LEGS.
The two touch no script in common: BAND changed `KpfPriceWrite`, `KpfPriceNote`, `KpfPriceCite` and the answers of a
price; STEP-LEGS the two close answers, `KpfBiStateLegsBehind` and the two merges of the 249 form. The conflicts, each
resolved keeping both sides:

- the crates' lists of test binaries (`steplegs_w3` and `auditIR1311_price_band`, `steplegs_cli` and
  `auditIR1311_band_cli`);
- `contracts/README.md`'s rows (BAND's price answers, STEP-LEGS's close answers, state and merges);
- the size pins of `bilateral_fee`, `bilateral_legs` and `bilateral_step2` (`KpfBiAnswerPrice` 1,764,
  `KpfBiAnswerClose` 4,077 and its 23 arguments);
- `either_engine`'s sizes and the notes of its pins.

The artifacts were written again from the merged compile (`kpf-artifacts check`: "pinned artifacts match a fresh
compile"), and every pin was taken from it (the table above), none by hand. The merged compile found one fault of
STEP-LEGS's own tool, not of the merge: the 249 help of `position merge` held two quotes that ended its string. It is
fixed in the merge commit.

After the merge, `kpf-protocol` ran whole: 882 passed, 0 failed, over 97 binaries. `kpf-cli` ran whole: 276 passed, 0 failed. Three CLI tests had to change, each for this build's rules, not for a fault:

- `either_cli`'s `several_legs_merged_netted_and_closed`: gap C refuses to merge two legs of one market and one direction, so the third position stays apart and open, and A's reserve backs it alone;
- `either_cli`'s `legs_of_two_markets_from_files`: its third position is now of the first market, so the refusal it tests is still the one of `--market`;
- `either_watch_cli`'s `the_loop_liquidates_at_a_price_a_market`: the loop now steps several legs by default, so the test reads the step ("a step of several legs", "cut by").

### Decisions for the founder (each with a recommendation)

1. **The whole is refused where a step of any leg restores, tested at the deepest step worth the most.** A step that
   restores by less than two sompi leaves the whole allowed. Recommended: accept; a test a leg costs about four times
   the bytes to buy two sompi.
2. **Behind a reserve the refusal holds only where the apply takes a step** (two to four legs, no two of one market).
   On two opposite legs of one market, below the line, the other side liquidates whole or nets first. Recommended:
   accept.
3. **Every merge with both sides behind signed by both**, one market or two (built: gap B's decision named two markets,
   and one market does the same harm). Recommended: keep. The tool merges no position of the 249 form on its own, so it
   costs nothing but `--both` at `position merge`.
4. **Two legs of one market and one direction merged before this build** (testnet only). Recommended: close them
   whole or leave them; no script change.

## The merge of BIRTH and L with the review line (10 December 2026)

`main` at `1c49565` (build BIRTH `bd0b146` and build L `1c49565`, over live run 37) is merged into the review line
(`fe01e82`: builds STEP, LEGS, BAND and STEP-LEGS, and the listen and forfeit fixes). `main`'s BIRTH and L are a second
build of items 4 and 3, from this page's first writing: one birth a position, the first 16 bytes of the hash of the two
orders' outpoints, and a merge that hashes the two births (section 5 as first written); a ticket whose levels say the
units they cut (`uLo`, `uHi`), its `h` binding the birth whole and the leg's place k, and EXIT-ONE's (D) kept (section
4's first writing). The review line holds both items as built after the second writing: a birth a side, of its order's
chained seed and landing, and merges that hash nothing ("As built, build BIRTH" above); levels that say what stays, `h`
binding the side's own birth and leg k's identity, and (D) retired (section 4's second writing, the founder's direction
of 9 December; "As built, build L" above). The two write the same bytes (138..156, `xn`, the ticket's `h`, `said`'s cut)
in ways no one script can carry both of, and builds STEP, LEGS, BAND and STEP-LEGS stand on the second.

**How each conflict was resolved.** All 89 files take the review line's side: the 16 scripts, the 20 artifacts,
checksums and manifests, `contracts/README.md`, the protocol's 7 sources and 25 tests and its list of test binaries, the
tool's 6 sources and 4 tests, and this page, `docs/spec/forms.md` and 7 scripts' specs. Every feature of `main`'s two
builds is in the merged tree in its later form: the birth written by matches and merges and carried by every other
script, the Indexer rebuilding births, the guard of IR14-2 gone, the cut in row k, no statement showing a leg, parts of
any leg on the 183 form judged on the notional (above 2^31 sompi divided first), the ticket's part fired by row k's
price, the leg and the levels said in the placement's payload, and the 249 apply of kinds 2 and 3 writing no time for a
stranger. `main`'s two "As built" sections are not copied here: they describe code that is not in this tree, and stand
at `bd0b146` and `1c49565`.

**What `main` had that the review line lacked, carried.**

- The told line of a part on the 249 form says the least on the position's notional, as `KpfBiStateBehind` judges it,
  not on the leg's units (`parts_behind_cli`, merged from `main` as it was).
- The loop never closes the whole for a level that keeps units (`main`'s guard for a level that cuts units). Where the
  participant's own reading crosses such a level short of its line, the loop states nothing and says why; the time, or
  a crossed level that keeps nothing, is still its own close at once. New:
  `exit_cli::the_loop_never_closes_the_whole_for_a_level_that_keeps_units`.

**`main`'s tests, and their counterparts here.** `auditBR_birth` (7 tests) and `layout_l` (10) are of the first
writing's model and are not added; each case has its counterpart: `br_1` and `br_2` in
`birth_twins_of_one_stamp_and_one_counterparty` and `ir14_2_one_ticket_fits_two_positions_of_one_stamp`, `br_3` in
`birth_merge_takes_the_later` and `birth_of_the_other_writers`, `br_4` in `birth_merged_and_netted_back`, `br_5` in
`birth_kept_by_every_carrier`, `br_6` in `birth_of_a_match` and `birth_of_the_other_writers`, `br_7` in
`birth_sizes_and_stacks`; `layout_l`'s cases in `auditL_layout`'s, built from the same list (section 9.2), the form of
201 bytes in `auditIR19_part_behind`'s `ir19_1_a_close_with_its_leg_for_a_form_is_refused`, and the 249 give-back in
`auditP2_part_behind`'s `l_a_strangers_part_given_back_writes_no_time`. At the command line,
`a_ticket_closes_a_part_of_its_leg` is `a_ticket_keeps_units_and_its_part_is_executed`, and
`the_indexer_rebuilds_births_from_matches_and_a_merge` is `the_indexer_rebuilds_births_of_matches_and_a_merge`.

**Pins.** No script moves, so no artifact or pin moves: `kpf-artifacts check` prints "pinned artifacts match a fresh
compile". The deepest stack is still `KpfBiMergeHoldingFeeBehind`'s 202, 28 below the budget of 230 and 42 below the
wall of 244; the heaviest transaction is still LEGS's apply of four legs, 17,249 bytes, every mass under 100,000.

**Tests.** Each crate ran whole on the merged tree, two threads: `kpf-protocol` 882 passed, 0 failed (its library's 10
and 95 binaries' 872, as on the review line); `kpf-cli` 281 passed, 0 failed (its library's 79 and 48 binaries' 202,
the new loop test among them). The two binaries the merge touched run alone as
`CARGO_BUILD_JOBS=2 cargo test --jobs 2 -p kpf-cli --test exit_cli` and
`CARGO_BUILD_JOBS=2 cargo test --jobs 2 -p kpf-cli --test parts_behind_cli`.

### Decisions for the founder (each with a recommendation, taken)

1. **BIRTH and L as the review line built them, `main`'s set aside.** Recommended: accept. The second writing is the
   founder's direction; four builds stand on it; a birth a side keeps a side's tickets through the other side's acts,
   where a merge of `main`'s ends both sides' tickets.
2. **`main`'s comment clean-up of nine scripts is not carried** (`KpfOrderMatch`, `KpfOrderMatchBehind`, `KpfBiMerge`,
   `KpfBiState`, `KpfBiStateBehind`, `KpfBiStateLegsBehind`, `KpfBiAnswerWithdraw`, `KpfBiAnswerWithdrawBehind`,
   `KpfBiApplyWithdrawBehind`): its comments describe `main`'s code. By `tools/check-sil-comments.py`'s rules, 25 of the
   merged tree's 67 scripts break one (`main` 21, of 66). Recommended: one comment-only commit next, as build L's
   decision 4 asks, so that the manifests move once.

   *As built* (10 December 2026): done, in one comment-only commit over `contracts/*.sil`. By the checker's rules (run
   through a port of them), 25 of the 67 scripts broke one before (94 breaks and 167 warnings in all: fourteen headers
   over 34 lines, lines over 80 columns, review ids in comments, semicolons and nested parentheses) and none breaks one
   after (0 and 0). The comments of 37 scripts changed: the 25, and 12 more that only had warnings. The fourteen long
   headers (`KpfBiState`, `KpfBiStateBehind`, `KpfBiStateLegsBehind`, `KpfBiApplyWithdrawBehind`, `KpfBiAnswerWithdraw`,
   `KpfBiAnswerWithdrawBehind`, `KpfBiMerge`, `KpfOrderMatch`, `KpfOrderMatchBehind`, `KpfOrderPlace`,
   `KpfOfferPlaceBilateral`, `KpfResCallPayBilateral`, `KpfResSettleBilateral`, `KpfResTakeLeg`) are now at most 33
   lines and link to a section "What the script is, and its entries" of the script's page under `docs/spec/scripts/`
   (thirteen pages, four of them new: `KpfBiApplyWithdrawBehind`, `KpfBiAnswerWithdrawBehind`, `KpfOfferPlaceBilateral`
   and `KpfResSettleBilateral`). A comment that cited a review id now says the rule and points at the design by file
   and section number. No code line changed: the code lines of every script are those of the merge, and no artifact
   file moved, so the compiled bytes are the same. Only sums moved: 37 `source_sha256` entries (2 in
   `contracts/artifacts/manifest.json`, 10 in `bilateral/manifest.json`, 25 in `either/manifest.json`), in the three
   `SHA256SUMS` the lines of those 37 sources and of the three manifests, and the three manifest digests pinned in
   `crates/kpf-protocol/tests/either_engine.rs`. `kpf-artifacts check` prints "pinned artifacts match a fresh compile".
   Of the tests, the two that read these digests, `either_engine` (29 passed, with its three manifest digests moved) and
   `thin_model` (5 passed), ran green on the new sums; the rest of `kpf-protocol` reads the compiled bytes, which did
   not move.
3. **`main`'s test files are not adapted.** Recommended: accept; each case has a counterpart above.

## As built, a ticket a market (IR22-1's remainder, 10 December 2026)

Review IR22's first decision (`docs/audit/REVIEW-IR22-cross-feature.md`, IR22-1 and "Decisions taken beyond the
founder's", 1) kept the loop's merge job to one market: the 183 loop liquidated and stepped a position of several
markets, but its job `exits` kept a side's ticket on leg 1 at that leg's market's levels, so a merge of two markets left
the second market's leg with no stop where each position had one. The founder took the recommendation: lift it once the
loop keeps a ticket a market. This section holds over 4.1's tool notes, `DESIGN-EXIT-ONE.md` 2.9 and
`DESIGN-SORT-LIVE.md`'s "one market" where they differ.

### The question, and the answer: the scripts already hold it

A ticket a market needs three things of the scripts, and 4.1 to 4.3 built all three:

- **A ticket bound to leg k, not to leg 1.** Its `h` binds the side's own birth and leg k's identity (market, committee,
  scale, limit and direction: `legK[0..84]` and `legK[93..102]`), not k. `xn` names k and shows the chain before leg k
  and leg k, which open row k's chain (`KpfBiState.sil`, the ticket's branch).
- **Levels at leg k's market.** The trigger reads row k's price (`said[116 + 112 (k - 1)]`), so a ticket of market 2's
  leg fires on market 2's price (3.2), and its part cuts leg k (3.1, 3.3; on the 183 form a part of any leg is built).
- **Several tickets of one side.** A ticket is an offer note of tag 31; nothing on chain counts a side's notes, and an
  execution spends the position and its own note alone. Another key's part through one writes no time of the side and
  carries the birth, so the side's other tickets stand through it; a close ends the position and so every ticket on it.

So it is built in the tool alone. No script, artifact, pin or compiled byte moves; stacks and masses are as before.

*Build OUT* (11 December 2026, `docs/DESIGN-LEG-OUT.md`, "As built") answers the limit below: a withdrawal that names leg
k takes it out whole, and on a position of several legs a level that keeps nothing, and the time, take the ticket's leg
out; a close through a ticket is of a position of one leg alone (behind a reserve, also with both sides behind or five or
six legs). The next two paragraphs and decision 2 stand for a library written before it.

**What a ticket of one market does on a position of several.** A level that keeps units parts that market's leg alone,
down to its keep, at that market's price. A level that keeps nothing is the side's close, and a close is of the whole
position: every leg of every market. No statement closes one leg (`KpfBiAnswerClose` holds the leg named to the one
leg or every leg; `KpfStmtAnswerRow` holds a cut below the leg's size). Before a merge the stop of market 1 closed the
position of market 1; after it, the stop of market 1 would close the merged position, market 2's leg with it. The loop
therefore makes no such merge on its own (the second guard below, decision 2): a merge across markets is the loop's only
where every stop and take on both inputs keeps units. A merge by hand (`position merge`) is the user's own, and the
tool says on such a ticket what it closes ("closes the whole, every leg of every market").

**A part cannot take a leg to nothing.** Asked whether a level that keeps nothing could be turned into a part of leg k
that keeps 0 units, so that only that market's leg closes: not at the scripts. `KpfStmtAnswerRow` answers a cut WRONG
unless it is above nothing and below the leg's size (its second chain carries the leg on with its size less the cut);
`KpfBiState`'s ticket branch asks a part's keep above nothing (`require(kp > 0)`); and `KpfBiAnswerWithdraw` answers a
withdrawal that leaves a leg out WRONG (only a liquidation names a leg). Taking a leg out through a part would change
those three, their forms behind a reserve and the applies that write the count of legs: a protocol change, not made
here (decision 2).

### What was built (`exit_cmds.rs`, `bwatch.rs`, `bilateral_cmds.rs`)

- **The levels a market, as kept since 2.9.** `position exit --position P --side a|b --stop X --take Y [--stop-keep N]
  [--take-keep N] (--leg K | --market MARKET) --dir DIR` places the ticket on that leg and keeps the levels in
  `DIR/exits.json`, one stop and one take-profit a market and direction. `--market` (new) names the first leg of that
  market by its file or its id in hex; `--leg` is 1 where neither is said. A market with no levels kept gets no ticket
  (its position had none either). That is how the user gives levels a market, and the default: none.
- **One ticket a position side and market.** A ticket's place is a leg identity (`exit_cmds::ticket_legs`: the first leg
  of each identity a ticket binds; a position of one market and direction has one, a merge of two markets two). A
  second ticket of the same leg is refused ("one ticket a position side and market"); a live ticket of another market's
  leg stands beside it, untouched and said. `--replace` replaces the side's ticket of that leg (and the dead ones);
  `--cancel --leg K | --market MARKET` cancels that leg's ticket (and the dead ones) and takes that market's levels off;
  `--cancel` with neither cancels them all and takes off the levels of every market and direction the side holds there
  (of one market, its net direction's, as built).
- **The job `exits`, a ticket a market.** For each position side of the loop's keys, each leg identity gets a ticket at
  its market's levels, on its first leg, its keeps held to that leg's units (a level whose keep is at or above them is
  left out, the other standing). The cover of review IR21-4 is of a position, side, key and leg identity: a side's
  tickets of two markets' legs cover one each, and a ticket that fits twins by descent still covers one. Renewals in a
  row are counted a leg on a position of several markets. A ticket executes on its own leg at its own market's reading
  of one grid time, every other leg at its market's reading of that time (`readings_at`, as IR22-1 built it).
- **A part leaves the side's other tickets standing.** The job spent every ticket of a position a statement of its round
  took (a side held one ticket a position, so it was the executed one). It spends them now only where the statement is a
  close; a part through one market's ticket leaves the other's standing, as 4.1's principle wants. One statement a
  position a round: where two markets' levels fire at one grid time, one is stated and the other waits a round, or ends
  with the close.
- **After a merge, the tickets again a market.** A merge keeps, a side, the birth and time of the input whose time is
  later (the first's on a tie), and raises the time where the side signs ("As built, build BIRTH", rule 3): that input's
  tickets stand on their legs of the merged position, the other input's end. The next round of the job spends the dead
  ones and places one on each market's leg left with none, at that market's levels, in one `replace` (three in and three
  out at the most). As built it saw the side covered by the ticket that stood, on one market's leg, and placed none on
  the other's: that is the gap IR22-1's decision named.
- **The merge job across markets.** `Housekeeping::one_market` and its test of both positions' legs are gone: the loop
  merges positions of any markets, by default and where `merge` is named. Two guards are left. The first, of any
  markets (`bwatch::merge_keeps`, `Housekeeping::keep`): no merge is made that would end a live ticket of a key the loop holds
  that the job `exits` would not place again; the pass computes the merged position (`Bilateral::merge`, as for
  `--bond-max`) and checks each such ticket on it, and says the pair it leaves once a ticket. That is a ticket placed
  without `--dir` (no levels of its leg's market and direction kept), one that carries a time (the loop writes none), or
  any where the job `exits` is off. Such a merge would leave its leg with no stop: the one case the restriction still
  had a reason for, now for that case alone, of one market as of several. A merge that keeps the ticket (its input the
  later) is made. The net still takes such a position: it copies the births and times, and a ticket stands on the leg it
  binds. Token positions stay out of the loop (T1).
- **The second guard: no merge across markets that would change what a stop does** (`bwatch::merge_wholes`,
  `Housekeeping::whole`). A position on which a stop or a take closes the whole position is not merged with one that
  adds a market to it. Such a stop or take is a live ticket in the folder, of the watched keys or the counterparty's,
  with a level that keeps nothing or a time; or the folder's levels (`exits.json`) of a market and direction a watched
  side holds there whose stop or take keeps nothing (the loop would place it on the merged position). Merged, it would
  close the added market's legs too, which it was never set for: the loop does not change what a stop does on its own.
  Within one market, and where the other input adds no market, the merge is made as before. Said once a pair and why.
  Build OUT lifts this guard for the positions of a library that holds the leg out (`bwatch::lib_takes_out`;
  `docs/DESIGN-LEG-OUT.md`, "As built"): there such a stop takes its own market's leg out whoever merges. It stays for a
  library written before.

### Security and economics

- **No new trust.** Each ticket is a ticket of 4.1 and 4.2, executed by anyone at row k's price and judged at row k's
  point by leg k's market's note; the other rows of the statement are judged by their own notes (3.5).
- **A stop on a position of several markets waits for every market's reading of its grid time.** A statement states
  every row, so an Executor needs each market's price of one time. A market whose members fall silent holds every stop
  of the merged position, as it holds its liquidation (IR22-1 as built). Unmerged, it held its own position's alone.
  Positions of one counterparty and several markets carry that tie: their margins are pooled (principle 8).
- **Costs.** A ticket more a market: 1 KAS of the user's own coins in it (back at a cancel), 40,000 grams of a block's
  storage mass, and its share of the transaction that places it: 0.0834 KAS a placement of one, 0.0434 a `replace` of
  one into one (m, `DESIGN-EXIT-ONE.md` IR14-5), several a transaction. A merge of two markets costs the side what a
  merge of one market does: the earlier input's tickets ended and placed again on their legs, in one `replace`. An
  execution through a market's ticket pays its fee as any.
- **The counterparty's tickets.** A merge by nobody's signature ends those of its earlier input too, and its own loop
  places them again a market at its levels. A counterparty whose loop is older than this build places none where the
  ticket that stood covers its side: its other market's leg has a stop again only by its hand (testnet only).

### Tests

`crates/kpf-cli/tests/auditIR22_cli.rs`:

- `ir22_1_a_merge_across_markets_keeps_a_stop_a_market`: A long 10 of market 1 and long 5 of market 2 against B, A's
  stops kept a market, each a part of its own leg (9.6 keeping 4 of 10, 9 keeping 2 of 5), a ticket on each position.
  A's loop with its default jobs merges them across markets; the ticket of the input whose time is later stands on its
  market's leg of the merged position, and over it the job `exits` spends the other, dead, and places one on its
  market's leg at that market's stop, in one transaction. Market 1 at 9.8 and market 2 at 8.9: market 2's stop parts its
  leg at 8.9 (kind 2) and market 1's stands; market 1 at 9.5 and market 2 at 10: market 1's parts its leg at 9.5.
- `ir22_1_a_stop_that_keeps_nothing_holds_a_merge_across_markets`: A's stop of market 1 keeps nothing (its ticket, and
  its levels kept), market 2's keeps 2 of 5: no merge across markets, said (it would close market 2's leg too); with the
  ticket gone and the levels kept, still none; two positions of market 1 with that stop: merged; A's levels all keeping
  units but B's ticket on market 2's position keeping nothing: none; without B's ticket: merged.
- `ir22_1_a_part_on_one_markets_leg_of_a_merged_position`: on a merged position, a stop of market 1's leg and a
  take-profit at 10.5 keeping 2 of market 2's 5 units, placed by hand a market (`--market`). Market 2 at 10.6: the loop
  parts market 2's leg through its ticket down to 2 (kind 2, `said`'s k market 2's leg and its cut 3 units), by its own
  key of no side, and market 1's ticket stands.
- `ir22_1_tickets_a_market_by_hand_and_the_merges_guard`: a second ticket of one market's leg refused, a market not
  held and `--leg` with `--market` refused, `--replace` and `--cancel --market` of market 2's ticket alone (its levels
  off, market 1's kept); two positions of two markets, a ticket on each placed without `--dir` (parts that keep units):
  the merge, which would end one of them, not made, said; with both markets' levels kept: merged.

`crates/kpf-cli/tests/merge_default_cli.rs`: `the_loop_merges_across_markets` (in place of
`the_loop_merges_one_market_alone`: merged by default and where named; by hand, as before), and the help's line.

Run as `CARGO_BUILD_JOBS=2 cargo test --jobs 2 -p kpf-cli --test auditIR22_cli` and
`CARGO_BUILD_JOBS=2 cargo test --jobs 2 -p kpf-cli --test merge_default_cli`. The whole of `kpf-cli`, two threads, no
failing fast: 311 passed, 0 failed (its library's 80 and 52 binaries' 231). No script or `kpf-protocol` source moved,
so `kpf-protocol` and `kpf-artifacts check` were not run again.

### Decisions for the founder (each with a recommendation, taken)

1. **Built in the tool alone.** The scripts bind a ticket to leg k's identity and read row k (4.1, 4.2); nothing counts
   a side's tickets. Recommended: as built, no script change.
2. **The loop makes no merge across markets where a stop or a take keeps nothing** (on either input: a ticket of the
   participant's or of the counterparty's in the folder, or the participant's levels kept). A close is of the whole
   position and no statement closes one leg, so merged, such a stop would close the other market's legs too: the loop
   would change on its own what a stop does. A part cannot take a leg to nothing at the scripts (above), so the stop is
   not turned into a part of its own leg; that would be a protocol change of `KpfStmtAnswerRow`, `KpfBiState`,
   `KpfBiAnswerWithdraw`, their forms behind a reserve and their applies, not proposed now. In practice the loop merges
   across markets where the participant's levels keep units (a stop of one market is then a part of its own leg), or
   where none are set; within one market it merges as before. Recommended: as built (the coordinator's direction of 10
   December 2026; the first build of this section let the merge widen such a stop, and said so on the ticket).

   *As built, build OUT* (`docs/DESIGN-LEG-OUT.md`, "As built"): lifted for the positions of a library that holds the
   leg out, where such a stop takes its own market's leg out whoever merges; kept for a library written before.
3. **One ticket a leg identity.** A market's legs share one identity in practice (the market's committee, scale and
   limit); two legs of one market in opposite directions each take their direction's levels. Recommended: as built.
4. **The merge's one guard, of any markets.** No merge is made that would end a ticket of the loop's keys that the loop
   would not place again (a ticket placed without `--dir`, one with a time, the job `exits` off); a merge that keeps it
   (its input the later) is. Within one market such merges were made before, and lost that stop. Recommended: as
   built; a delegate's merge, asked by name, is not held by it (a delegate places no ticket, as before).
5. **`--cancel` with no leg takes off the levels of every market and direction the side holds on that position** (of
   one market, its net direction's alone, as built). Recommended: as built: otherwise the loop places the cancelled
   tickets again.
6. **A part through one ticket leaves the side's other tickets on the position standing** (the job spent them with the
   position). Recommended: as built: 4.1's principle, a ticket follows its position through parts.
7. **One statement a position a round.** Two markets' levels firing at one grid time: one is stated, the other the next
   round where the position stands. Recommended: as built.
8. **The counterparty's tickets count for the second guard, where the folder holds them.** The loop's merge by nobody's
   signature would change the counterparty's stop as much as its own participant's; it sees the counterparty's tickets
   the folder holds (synced from the chain), not its levels. Recommended: as built; the counterparty's own loop holds its
   own merges by its levels.
