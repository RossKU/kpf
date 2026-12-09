# Design: one layout before run W3 (9 December 2026)

Status: a design on paper by one protocol designer, at branch `par/alayout` from `3272b24`. No `.sil` script, Rust source,
artifact or pin of the repository changed. To measure stacks, trial scripts were compiled in a scratch copy outside the
repository and not kept (section 8 says how to rebuild them). `docs/PRINCIPLES.md` holds over this page.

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
4. **A TP/SL that closes a part** (item 3). Each level of a ticket carries its own unit count. Nothing means the whole.
   - `xn` grows from 40 to 64 bytes: k, the low level's units and the high level's units.
   - All three are bound inside the ticket's `h`, so the note's state does not change.
   - Anyone executes a part as a kind 2 with the cut, through the note. The amount is the ticket's fee, paid to the
     Executor out of the side's margin. The rest of the gain stays as margin.
   - The part ends the ticket. The side's loop places the next.
   - A failed execution still pays nobody (IR14-1). The ticket stays 1 KAS of storage (IR14-5).
   - A side behind a reserve keeps whole-only tickets for now.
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
| `said` 108..116 | 8 | u, the least that restores | u | the level's units | | |
| row k's second chain | 32 | the leg at n - u, its fee's clock moved as now | as for one leg | as for one leg | | every row answer applies it |
| row k's price | 8 | | one price a leg, judged by its market's note | the trigger | | |
| `xn` | 40 → 64 | | k | low, high, time, expiry, fee, k, the low's units, the high's units | | |
| the ticket's `h` | hash | | k | units bound | birth bound | |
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
fee(u) = floor(liq w_u / 10,000),   w_u = quoteAt(u, sc_k, p_k)
the least: the rule holds at u and fails at u - 1
```

In notional the cut is `w* = ((mmr + g) N - D) / ((mmr + g) - liq)`, about 1/0.05 of the gap. At the line,
D = (mmr - g) N, so w* = 2g N / (mmr + g - liq) = **a fifth of the notional** (c). The rule uses neither the counter
margin nor the ask: the target is the line's mirror, one tolerance above the maintenance.

**When the whole.**

- A step restores only where D is above the fee on the whole, liq N.
- Where w* exceeds every leg's notional less one base unit, no single cut restores, and the whole is liquidated as now.
- **A whole liquidation is answered WRONG where a step of the largest leg would restore.** The largest leg's notional
  is the `wl` that `KpfBiAnswerClose` already computes for R6 (b).
- This turns STEP2-LEGS 3.5's R6 predicate from a fee into a refusal, as that section foresaw.
- Without it the stater would always take the whole: four to five times the fee, below.

**What the stater gets.**

- The liquidation fee on the cut notional, liq w_u, out of L's margin. This is the said amount (8..16), as for a whole
  liquidation.
- On the 183 form, also its own margin on the cut units. Its margin is scaled by (N - w_u) / N, rounded up, and the rest
  is paid to its key with the fee, in one entry. This is the margin a close of the u units would pay it. It keeps W's
  margin a unit, so L's next false close stakes against what it did before (2.5).
- On the 249 form W is behind. Its reserve's floor falls by the piece's, as P2 takes a piece out. The fee is the amount,
  paid to W's key at the apply with its bond, as a mark's amount is paid.

**What L keeps.**

- Its whole margin, less the fee.
- Every leg entered again at its stated price, with leg k cut.
- Both counter margins scaled by (N - w_u) / N, rounded up.
- L's time raised by (D), so its old tickets never fit again.

**The stater's time.**

- Where the step stands, the position after carries the stater's time as `t0 + max delay + dispute period + 1`, made
  odd: t0 + 701 at the reference terms, the mark's give-back time. The stater may step again, or liquidate the whole,
  from the next grid time: about 80 s.
- Where the step does not stand (void, wrong, lapse), the bound position comes back with t0 + 2,601, as for every
  statement.
- A step needs L below its line at a true price. After a step L stands at its floor, so the next step needs another
  adverse move of about 1 % of the price (c). The shorter time does not let a stater step at will.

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

### 2.2 The bytes

- **The statement** is kind 3, with `said`'s cut (91..116) and 16..24 nothing. On the 183 form, `outs` is computed as a
  withdrawal's (review T29-6):
  - first, the position after (flag 0);
  - then one payment to the stater: the fee and its margin on the cut units.
- **On the 249 form** `outs` is flag 3: the position after, applied with the reserve behind, as a mark is.
- `bond` is the built rule for kind 3. `asked` is the mark's: L's gain where L won (W's reserve pays it), nothing
  otherwise.
- Nothing else is new. The kind stays 3, so the shared row, price, dispute, void and lapse scripts take a step as they
  take every kind 3. Each of them handles kinds 2 to 4 (`KpfStmtAnswerRow` 198-199, `KpfStmtVoid` 178, 203,
  `KpfStmtDisputePoint`'s lapse).

**The guard that a new kind would have saved.** `KpfBiAnswerClose`, `KpfBiAnswerCloseBehind` and
`KpfBiAnswerCloseLegsBehind` answer kinds 3 and 4 as ends. Shown a step, they would find its outputs are not an end's
and answer it WRONG.

- So each of them `require`s that the statement says no cut. It then cannot be used against a step.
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

**The withdrawal answers, of kind 3 with a cut.** They check four things.

1. L is below its line on the whole, as the close answers test it.
2. u is the least:
   - at u, D less the fee stands at the floor on N - w_u;
   - at u - 1 it does not.
   These are two floors and two fees. Rounding makes "the least" exact only to a base unit or two, worth sompis.
3. The fee is liq w_u, the said amount.
4. The stater's margin share is f = m - ceil(m (N - w_u) / N). It is split above 2^31 as P1 splits it, with N in place
   of n.

The outputs are a withdrawal's: L's margin less the fee, W's less f, the asks scaled, the root from the last row.

**The 249 apply.** It applies a step as it applies a mark:

- L's loss goes into W's reserve. W's reserve is the receiving one: `free' >= 0` alone.
- The piece leaves W's row.
- The fee is paid to W's key as the amount.

It needs no step-specific code beyond build L's two changes. Its `stood` hashes the kind it is shown, 2 or 3. Its
give-back writes the stater's time where the statement wrote it: today it writes the side said's, which for a step is
L's.

### 2.4 With marks, parts, tickets, exits and the exposure rule

- **Marks and parts.** A step is a part stated by the other side, with L's margin kept. It enters every leg again at its
  price, as a mark does. A step and a part, or a step and a mark, at one grid time race: the first stands.
- **Tickets.** An applied step ends both sides' tickets: the fixed part moves, and L's time rises by (D). L's ticket
  could not be executed below its floor anyway: another key's exit there is WRONG, on the 249 form by IR12-5 and on the
  183 form by the close's rule. L's loop places it again at the position after. There L stands at its floor, where an
  exit is taken again.
- **Exits.** L's own close below its floor is refused on the 183 form, as now. On the 249 form L pays the fee, its own
  choice. A step and an exit of one grid time race.
- **The exposure rule.** A step is no entry: no order, no rest, no unit added. W's reserve takes a piece out at the new
  entry, as P2 takes one.
- **The sort.** A stepped position is a position of one leg or more. `KpfBiOut` takes it like any other (S1: one leg).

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
- A shade within the tolerance cannot be disputed: B at 9.4227 against a truth of 9.47, A at 4.96 % of notional. It
  gains 0.19 KAS on 100 KAS of notional (break-even 0.087). The line's minus g is there for that.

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
- **The stater's fee** at the line is 0.1 % of the notional: 0.098 to 0.117 KAS on P183. It covers the costs above 20
  KAS of notional on the 183 form, and 37 KAS behind a reserve (c).
- Below that, W's loop still steps: it protects W's own margin from L's bust at a loss of a few hundredths.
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
- **Tickets.** The exit (kind 4) of several legs is built on all forms. Build L makes its trigger read row k. A ticket's
  part of a side in the position on a position of several legs is build LEGS's, through `KpfBiStateLegsBehind`.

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
  ends the side's tickets by a part of any leg, at the cost of its statement and of cutting at least N g / 10,000 of
  notional (0.5 KAS on 100), or by a step, which needs the side below its line.
- **Costs.** A part of several legs on the 183 form costs a part's (0.0196 KAS, m) plus 112 bytes a row more in the
  statement (about 0.0002 KAS a row). Behind a reserve, an apply of four legs is about 16,000 bytes: about 0.032 KAS at
  the relay floor (e, scaled by bytes from one leg's apply, 0.018 KAS for 8,883 bytes, m).

## 4. A TP/SL that closes a part (item 3)

### 4.1 The rule

- **A ticket carries a unit count for each level.**
  - The low level's units uLo and the high level's units uHi. Nothing means the whole.
  - For a long, the stop is low and the take-profit high. For a short, the other way. The script knows no direction.
  - The time trigger (`after`) closes the whole.
- **One ticket holds both.** "Stop all at 9.60, take 5 units at 10.50" is one note, not two. This is IR14-5: a ticket
  is 1 KAS of storage, 40,000 grams.
- **The ticket names its leg, k.** Its trigger reads row k's price, and its part cuts leg k.
- **Executed by anyone**, as an exit is, through the note at the same place of `who`:
  - Where the fired level's units are nothing, the statement is the side's close (kind 4), as built.
  - Otherwise it is kind 2 with the cut: `said`'s k and u are the ticket's k and the fired level's units.
  - The amount (8..16) is the ticket's fee, paid to the stater out of the side's margin. The state script holds it to
    `xn`'s fee.
  - Nothing else leaves the side's margin: the gain at the price is settled into it and stays.
  - The other side, where it is in the position, is paid its margin on the cut units (IR19-2).
  - It is the one exit's part (`position exit --units`) stated by anyone. Close and sell stay one exit: a part is never
    sold to a newcomer (dropped for good, PORTS-LIVE 3.7).
- **Who writes which time**, as for an exit:
  - the side's own key writes the side's time;
  - the counterparty's key writes its own time;
  - a stranger writes none.
  The (D) raise of the other side's time is applied to the time as the statement binds it, so a counterparty that
  executes keeps its t0 + 2,601 in the position after.
- **What the end holds.**
  - The side is not below its own line on the whole (IR16-1).
  - It keeps its floor on what stays after the fee.
  - The other side is not below its line on the whole (P1's decision 1).
  - Where the other side is below its line, the part is WRONG. The side's loop steps the other side instead (item 1).
- **The part ends the ticket.** The fixed part moves. The side's loop places the next ticket on the position after, at
  its folder's levels, in one `replace` (0.0434 KAS, m).
  - While the loop is down, the rest of the position has no stop. This is about 3 to 5 s with the loop online (m:
    LIVE-34 to -36), and until the loop returns otherwise.
  - Keeping the stop through the part would need a second note written at the statement, with coins of its own, or the
    apply rebinding the note (section 11, decision 8).
- **A side behind its reserve** keeps whole-only tickets. Its part through a ticket would pay the fee out of its reserve
  at the apply, the paying or the receiving one by who won, which in cell c is the companion's. Its own loop parts by
  its key, with no fee (P2).
- **"The user's own operations take priority and kill the user's own ticket"** holds unchanged. Every statement of the
  side's key writes its time. Every merge, net or hand-over of its side moves its binding.

### 4.2 The bytes

- **`xn` grows from 40 to 64 bytes**: low, high, after, expiry, fee, k, uLo, uHi.
- **The note's state does not change.** k, uLo and uHi are bound inside its `h`, which `KpfOfferPlaceBilateral` does not
  read:

```
h = blake2b(push(fixed) + i9(T) [+ push(sid)] + moving[138..156] + i9(k) + i9(uLo) + i9(uHi))
```

- `moving[138..156]` is item 4's birth: two numbers with their pushes.
- The preimage is 87 bytes on the 183 form and 120 on the 249 form. A take's `h` hashes 216 or 282 bytes, so no
  exit's `h` is a take's.
- The state script rebuilds `h` from `xn` and the position. It reads the trigger from row k, and checks the statement's
  kind and cut against the fired level.

**The trigger:**

```
a = row k's price x 10,000                    (said[116 + 112 (k - 1) ..])
time fired:  after > 0 and t0 >= after        -> kind 4
low fired:   lo > 0 and a <= lo (10,000 - g/2) -> kind 4 where uLo is nothing, else kind 2 cutting uLo of leg k
high fired:  hi > 0 and a >= hi (10,000 + g/2) -> kind 4 where uHi is nothing, else kind 2 cutting uHi of leg k
```

Where the time and a level both fire, either statement is right. The first to land stands.

### 4.3 The scripts

All are in build L except the several-leg part, which is LEGS's.

- `KpfBiState` and `KpfBiStateBehind`: kind 2 through the note, `xn` of 64 bytes, `h` with the birth and the units.
- `KpfBiStateLegsBehind`: the same for kind 4 in L, and for kind 2 in LEGS.
- `KpfBiAnswerWithdraw` and `KpfBiAnswerWithdrawBehind`: a kind 2 whose stater is not the side's key is a ticket's part,
  since only the note path states one. The amount is then the fee to the stater, and the side's floor holds after it.
- `KpfStmtVoid`, `KpfStmtApply` and the dispute take it unchanged. The void counts a stater of neither key's whole stake
  (`KpfStmtVoid.sil` 188-195), whatever the kind.
- On the 249 form `KpfBiApplyWithdrawBehind` pays the amount to the stater with its bond, as built. Its give-back writes
  no time for a stranger, by build L's change. Today it would write the side said's, which would hold the side's own
  close for a stranger's failure: the hole IR12-1 closed for exits.

Sizes are in 3.4's rows for the same scripts. Each statement through a ticket is 24 bytes longer (0.00005 KAS).

### 4.4 IR14-1 and IR14-5

- **A failed execution pays nobody** (IR14-1).
  - The execution writes the ticket again as it was.
  - The fee is paid only by the apply of a part that stood.
  - On a void, a WRONG answer, a lapse or a give-back, the position comes back as bound, and the ticket stands.
  - A late stranger loses the void's cut: 0.475 KAS at a bond of 2 KAS (m, EXIT-ONE).
  - A part given back on the 249 form, because the reserve behind fails the mark's test, costs its Executor its
    transaction fees (about 0.031 KAS), and its bond comes back. Nobody gains, and the Executor's loop checks the test
    before it states.
  - So a failed execution costs its sender more than anything it could take, which is nothing.
- **The weight** (IR14-5). One note holds both levels. A ticket of 1 KAS weighs 40,000 grams, as now. An exit or part
  through it is 24 bytes longer. No new output is written.

### 4.5 Security, in numbers (c, P183 with B holding 20 KAS)

A long 10 at 10, A 10 KAS, B 20 KAS. A's ticket: stop all at 9.60, take 5 units at 10.50, fee 0.2 KAS.

- The take fires at a stated price of 10.5262 or above. The stop fires at 9.5760 or below.
- At 10.53:
  - A's margin is 15.30 and B's 14.70.
  - The part of 5 pays B 7.35, its margin on the cut units. B keeps 7.35.
  - A keeps 15.10 after the fee.
  - Both asks scale to 2.50.
  - A's floor on what stays is 2.90. B's line on the whole is 4.74. The least is 0.53.
- **A lie by the Executor** needs row k's price past the level by g/2 at the committee's reading less the spread (IR12-3:
  q = g/2 proves the crossing). Disputed, it loses the bond of the side said, 2 KAS here.
- **The counterparty executing** takes its own favour within the spread: the exit's 0.20 KAS on 100 KAS (c, EXIT-ONE
  2.5). Now that is on the cut notional: 0.10 on 52.65.
- **The counterparty ends the ticket** by a part or a step, as before (EXIT-ONE 2.2 (D); a part costs it the least of its
  leg, IR19-3; a step needs the side below its line).

### 4.6 Economics

The Executor is paid the ticket's fee (0.2 KAS by default, the tool's bound as now). Its costs:

- on the 183 form, the statement through the note (about 0.045 KAS with the ticket written again, m: IR14-5) and the
  apply (0.0056, m);
- on the 249 form, the apply is 0.018 (m).

The side pays the fee and one `replace` for the next ticket (0.0434, m). Against closing all and entering half again (a
second spread, about 0.06 KAS on 50 KAS, and the fees of a close and a match, PORTS-LIVE 3.5), a take-profit of half
costs the side about 0.24 KAS where an Executor runs it (the fee and the next ticket). Where the side's own loop parts
by its own key instead, it costs about 0.06 (a part's 0.0196 and the next ticket's 0.0434, m).

## 5. A position's birth (item 4)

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
  - A merge ends both sides' tickets anyway, because the fixed part moves.
- **Parts and steps** carry the birth. They move the fixed part, so the tickets end by the fixed part. No act regrows a
  cut leg but a merge, which makes a fresh birth.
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
  makes a fresh one, which ends the tickets as the merge's new fixed part does already.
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
| **L**, the statement layout | 2 (the cut in the row, k, row k's trigger, several legs on the 183 form), 3 (the ticket's part), 4's binding | `KpfStmtAnswerRow`, `KpfBiAnswerRowHoldingFee`, `KpfBiState`, `KpfBiStateBehind`, `KpfBiStateLegsBehind` (the trigger, `xn`, `h`), `KpfBiAnswerWithdraw`, `KpfBiAnswerWithdrawBehind`, `KpfBiApplyWithdrawBehind` | BIRTH |
| **BIRTH** | 4 | `KpfOrderMatch`, `KpfOrderMatchBehind`, the four merges, `KpfBiNet`, `KpfBiNetHoldingFee` | L |
| **STEP**, after L | 1, one leg behind a reserve and any legs on the 183 form | `KpfBiState`, `KpfBiAnswerWithdraw`, `KpfBiAnswerClose`, `KpfBiStateBehind`, `KpfBiAnswerWithdrawBehind`, `KpfBiAnswerCloseBehind` | LEGS |
| **LEGS**, after L | 2 behind a reserve (cells a and b), 3's part of several legs | `KpfBiStateLegsBehind` (kind 2), `KpfBiApplyWithdrawLegsBehind` (new) | STEP |
| **STEP-LEGS**, after STEP and LEGS | 1, several legs behind a reserve | `KpfBiStateLegsBehind` (kind 3 with a cut), `KpfBiAnswerCloseLegsBehind` (the refusals) | |

- **L and BIRTH run in parallel**: no script is in both. L binds bytes 138..156 in `h` whatever they hold. BIRTH writes
  them.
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
  - A ticket on leg 2 of a position of two markets fires on row 2's price and not on row 1's.
  - A stop of the whole and a take of 5 units in one note: each fires its own statement. Executed by a stranger (no
    time), by the counterparty (its own), and by the side's key through the note (the side's).
  - The fee is paid out of the side's margin at the apply. B is paid its margin on the cut units. The part is WRONG where
    B is below its line.
  - A late stranger's part is voided, its cut burned, the ticket standing.
  - On the 249 form, a part of the side in the position given back where the reserve fails, writing no time for a
    stranger. This is the give-back fix: the side's own close passes at the next grid time.
  - `h` binds 138..156, k, uLo and uHi: a ticket a byte off in any is refused.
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
  WRONG where a step of its largest leg restores, RIGHT where none does.

Run each build's tests alone, then every binary of the two crates one at a time, as
`CARGO_BUILD_JOBS=2 cargo test --jobs 2 -p kpf-protocol --test <name>` and
`CARGO_BUILD_JOBS=2 cargo test --jobs 2 -p kpf-cli --test <name>`.

## 10. Not known

- **Every byte and stack** marked (e) on this page. The two applies and the merges are measured trials, not the scripts.
  A build may land elsewhere, as P1 landed at 1.4 to 1.6 times its reading.
- **Whether a node relays** an apply of four legs (about 16,000 bytes) at the floor fee. The heaviest relayed so far is
  15,514.
- **How often steps fire on testnet-10**, and whether the other side's loop is online when they should.
- **Whether a step's fee pays the stater on small positions**: below about 20 KAS of notional on the 183 form, and 37
  behind a reserve, it does not (c).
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
   - A unit count for each level, nothing out but the fee, the gain staying as margin.
   - Recommended: yes.
8. **May the ticket end when its part runs, so that your loop places the next?**
   - Recommended: yes.
   - The rest has no stop for 3 to 5 s with your loop online, and until it returns otherwise.
   - The alternative, a second ticket written by the part itself, costs a second 1 KAS note and a new place in the
     apply.
9. **For a side behind a reserve, does a ticket still close only the whole?**
   - Recommended: yes, for now. Its partial take-profit is its own loop's part, with no fee.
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

## As built, build BIRTH (9 December 2026)

Built at a worktree of `cd124d0`, with no node, in parallel with build L (section 9.1: no script is in both). The
founder approved this page and its recommendations; decision 11 is built: the prices promised are retired and each
position's birth is written in their 16 bytes. `docs/PRINCIPLES.md` holds over this section. Marks: **(m)** measured.

### What was built

The birth is two numbers of 8 bytes with their pushes at 138..156 of both moving parts (183 and 249 bytes):

- **A match** (`KpfOrderMatch`, `KpfOrderMatchBehind`) writes the first 16 bytes of
  `blake2b(txid(j1) + index(j1) + txid(j2) + index(j2))`, its long order's input and then its short order's, each index
  as 8 bytes little-endian (as `KpfResOpenBilateral` hashes an anchor's outpoint). Its prices-promised arithmetic is
  out (`KpfOrderMatch`), and the sentinels are out (`KpfOrderMatchBehind`).
- **A merge** (`KpfBiMerge`, `KpfBiMergeHoldingFee`, `KpfBiMergeBehind`, `KpfBiMergeHoldingFeeBehind`) writes the first
  16 bytes of `blake2b` of the first position's 18 bytes at 138..156 and then the second's. A second position read
  turned has the same birth bytes.
- **The nets** (`KpfBiNet`, `KpfBiNetHoldingFee`) carry `mv.slice(138, 156)`; their prices-promised arithmetic (L5 and
  review T32-4's 64-bit edge) is out. Every other script already copied the bytes; none changed.

| Script | Bytes before → after (m) | Deepest stack before → after, of 244 (m) |
|---|---|---|
| `KpfOrderMatch` | 3,029 → 2,973 | 93 → 88 |
| `KpfOrderMatchBehind` | 4,530 → 4,541 (its firm end 47, unchanged) | 117 → 114 |
| `KpfBiMerge` | 2,445 → 2,454 | 172 → **169** |
| `KpfBiMergeHoldingFee` | 2,599 → 2,608 | 181 → 178 |
| `KpfBiMergeBehind` | 2,970 → 2,979 | 188 → **185** |
| `KpfBiMergeHoldingFeeBehind` | 3,111 → 3,119 | 197 → 194 |
| `KpfBiNet` | 3,843 → 3,418 | 148 → 136 |
| `KpfBiNetHoldingFee` | 6,902 → 6,285 | 184 → 171 |

The stacks are the compiler's own analysis (section 8's method, every path, the entry padded with unused `int`
arguments until refused; the probe gives 172, 188, 148 and 93 on the scripts before, section 8's figures), and the
paths run by `auditBR_birth` reach each one exactly at the engine. The deepest is `KpfBiMergeHoldingFeeBehind`'s 194,
36 below the budget of 230. The merges land at the design's 169 and 185.

**The model** (`bilateral.rs`): `Bilateral` holds `birth: Birth` (`[u8; 16]`) where it held `a_price` and `b_price`;
`birth_bytes`, `match_birth(long, short)` of two outpoints, `merge_birth(first, second)`, `Bilateral::born` and
`BIRTH_NONE` are new; `promised` and `PROMISED_NONE` are gone; `at::BIRTH` (139) and `at::BIRTH_LAST` (148) replace
`at::A_PRICE` and `at::B_PRICE`. `merge` and `merge_fee` write `merge_birth` (so do `Either::merged` and
`merged_fee`, through them); `net` and `net_fee` carry the birth and no longer refuse the prices' overflow; `turned`
keeps it; `check` no longer asks the two numbers to be above zero (a hash's bytes). `either.rs` reads the birth from a
file of 249 bytes.

**The builders**: `bilateral_build::bilateral_match` and `either_build::match_behind_adding` write
`match_birth(&long.op, &short.op)` beside the stamp. The model's match (`bilateral_match_at`, `either_match_at`) does
not know the orders' outpoints and writes `BIRTH_NONE`, as it writes no stamp.

**The tool**: `order match`, `position merge` (both kinds), `leg net`, `show` and an offered side's description say the
birth where they said the prices promised. **The guard of review IR14-2 is gone**: `position exit --dir` no longer
looks for twins in the folder, refuses other levels on them, or says so (`exit_cmds.rs`).

**The readers**: the watch (`bwatch::match_made`, now given the transaction) and the Indexer (`bsync`) write a match's
position with the birth of the two inputs its first argument names (`bwatch::match_birth_of`); the 249 reader
(`bwatch_either::match_made`) takes it as an argument where the transaction is read (the takes show the position
whole anyway). Merges and nets are rebuilt by the model, so their births follow.

**The spec**: `docs/spec/forms.md` (both layouts, and "The birth" where "The prices promised of several legs" was) and
the rationales of `KpfOrderMatch`, `KpfOrderMatchBehind`, `KpfBiMerge`, `KpfBiMergeBehind`, `KpfBiNet`,
`KpfBiAnswerClose` and `KpfStmtDisputePoint`; `contracts/README.md`'s bytes of the eight.

### Departures, and why

1. **A merge hashes the two births with their pushes** (36 bytes: `m1.slice(138, 156) + m2.slice(138, 156)`), not 16 +
   16 bytes. Two slices, no reassembly: cheaper, and as unique. The model's `merge_birth` hashes the same bytes.
2. **The outpoint's index is hashed as 8 bytes little-endian**, which section 5.1 left open; it is how
   `KpfResOpenBilateral` and `oracle::maker_of` hash an outpoint.
3. **The ticket's binding is build L's.** `exit::hu_183` and `exit::hu_249` are not touched here: their script side is
   `KpfBiState*`, build L's (section 9.1, and section 5.2's last row). Until L lands, the twins of IR14-2 have two
   births but one `h`. The tests are written to hold on both sides of the merge: wherever `hu` binds the birth they
   assert the ticket refused on the twin (`auditBR_birth`, `auditIR14_exit::ir14_2_...`), else that it still fits.
   At the merge, `auditBR_birth`'s two `ExitNote` literals and its `tb::bilateral_exit` call follow L's new fields and
   signature, as every other test's do.
4. **The tool's guard left with this build**, as asked, though its harm is closed only with L's binding: between the
   two builds a twin's ticket fits the other unsaid. Both land before run W3.
5. **The comments of `KpfOrderMatch` and `KpfOrderMatchBehind` were rewritten** to pass `tools/check-sil-comments.py`
   (they had 12 and 16 errors: headers of 38 and 53 lines, lines past 80 columns, review ids): every script touched
   passes, headers of 30 lines at the most but `KpfBiMerge`'s 33 (as before); the scripts that fail it are 27, not 29.
6. **Sizes against the paper's estimates**: `KpfOrderMatch` 2,973 (about 3,000), `KpfOrderMatchBehind` +11 (+60), the
   merges +8 to +9 (+28 in the trials, which wrote the birth otherwise), the nets −425 and −617 (about −250 each).

### Pins, old to new (m)

| What | Before | After | Where |
|---|---|---|---|
| The 183 manifest | `37d4a1a9` | `7a370251` | `either_engine` |
| The 249 manifest | `b6626945` | `8ff4484b` | `either_engine` |
| The default and 171 manifests | `a240b3ef`, `c13cce4d` | unchanged | |
| The live library (55): first 28, all 55 | `1439d972`, `26618ea4` | `9e24af45`, `8f6ea5c4` | `either_engine` |
| Its genesis at 11 KAS a copy; its registry | `f80daec7`; `ee9f56ac` | `27f20c86`; `9e5734c0` | `either_engine` |
| Its size and storage mass, at 11 KAS and at the least copy of 6 KAS | 5,834 bytes, 232,706 and 426,625 grams | unchanged | `either_engine` |
| A library written before (119): first 93, all 119 | `b86dc19e`, `735fb354` | `09712378`, `b66a712b` | `either_engine` |
| Its genesis; its registry | `9505198e`; `686dfe46` | `a0ef78d5`; `892bcfea` (11,402 bytes, 465,419 grams, unchanged) | `either_engine` |
| The fourteen's sizes: `KpfOrderMatch`, `KpfBiMerge`, `KpfBiNet` | 3,029, 2,445, 3,843 | 2,973, 2,454, 3,418 | `bilateral_legs`, `bilateral_fee`, `bilateral_step1` |
| The twins' sizes: `KpfBiMergeHoldingFee`, `KpfBiNetHoldingFee` | 2,599, 6,902 | 2,608, 6,285 | `bilateral_fee` |
| The 249 family's sizes: `KpfOrderMatchBehind`, `KpfBiMergeBehind`, `KpfBiMergeHoldingFeeBehind` | 4,530, 2,970, 3,111 | 4,541, 2,979, 3,119 | `either_engine`, `exposure` (4,530 → 4,541) |
| The five order scripts' sizes | `KpfOrderMatch` 3,029, `KpfOrderMatchBehind` 4,530 | 2,973, 4,541 | `auditOB_one_book` |
| Their deepest stacks | `KpfOrderMatch` 93, `KpfOrderMatchBehind` 117 | 88, 114 | `auditOB_one_book`, `auditIR20_one_book` |
| A match of two sides in the position | 4,670 bytes | 4,614 | `bilateral_step1` |
| A match of two sides behind, both resting a part | 17,496 bytes | 17,507 (said, not pinned) | `auditOB_one_book` |
| The eight writers' bytes and stacks | above | above | `auditBR_birth::br_7_sizes_and_stacks` |

The genesis's size and storage mass do not move (its outputs hold the scripts' hashes), so the least copy stays 6 KAS.
`cargo run --release -q -p kpf-artifacts -- check`: "pinned artifacts match a fresh compile".

### Tests (section 9.2's list)

- `crates/kpf-protocol/tests/auditBR_birth.rs`, 7 tests, at the engine:
  - `br_1`: IR14-2's book. Both positions stamped 7,002, the fixed part alike, two births, each `match_birth` of its
    match's outpoints; the moving parts differ in B's key and the birth alone; the ticket of the first refused on the
    second wherever its `h` binds the birth (build L), else it fits, said.
  - `br_2`: an offered side's note binds the birth. Twins of the same two keys born at one stamp are one state but for
    their births; A's offer of the first is taken on the first and refused on the second by `KpfOfferTakeBilateral`.
  - `br_3`: each of the four merges writes `merge_birth(first, second)`; the first's birth, the second's, the reverse
    order's, none (183) and the birth a byte off (bytes 0, 7, 8, 15) are each refused by the merge alone.
  - `br_4`: three matches merged (the third turned) and netted back to the first's one leg, by nobody's signature: the
    fixed part and A's time are the first's again, the birth is the merges' and not the first's; the first's dead
    ticket refused there wherever `h` binds the birth (build L), else the way back of IR12-9 is said to remain until L.
  - `br_5`: every carrier keeps it. On 183 bytes the addition, the hand-over, the offer taken, a withdrawal stated and
    applied, a late withdrawal voided, a part (2 of 10 units) stated and applied, a net; on 249 bytes the addition, the
    hand-over, the offer taken, B's mark applied with its reserve, a net. Each writes the birth it was shown, and the
    same output with the birth a byte off is refused by that script alone.
  - `br_6`: every writer a byte off refused: `KpfOrderMatch` (four bytes, no birth, the outpoints the other way
    round), `KpfOrderMatchBehind` (the same, the forged position shown so to its take, which reads no birth: refused by
    the match alone), `KpfBiNetHoldingFee` (and `KpfBiNet` in `br_5`).
  - `br_7`: the eight scripts' bytes and stacks, pinned, over every path above on one world.
- `crates/kpf-cli/tests/indexer_cli.rs::the_indexer_rebuilds_births_from_matches_and_a_merge`: two matches and their
  merge built at the command line and read from a chain of two blocks: each match's position rebuilt with the birth of
  its two inputs, the merge's with the birth of the two, each the very position the tool wrote.
- Turned: `auditIR14_exit::ir14_2_...` (two births; the ticket fits the twin until L), `auditIR14_cli::ir14_2_...` (the
  guard gone: a ticket of either twin placed at any levels, nothing said), `bilateral_step1` (the layout at 139 and 148,
  the whole match's birth, the random and edge matches without the prices, a forged addition's birth),
  `bilateral_legs` (a merge's birth; `net_promised` turned into `net_carries_the_birth`; `net_promise_overflow` turned:
  the birth carried at the old 64-bit edge; the random merges forge the birth), `auditT32_legs` (its script models;
  T32-4's reach and T32-4/T32-10's edges and order turned: either order of nets carries the birth),
  `bilateral_fee`, `bilateral_fee_net`, `either_model`, `auditT28_bilateral`, `auditT29_bilateral`,
  `bilateral_offer`, `bilateral_step2` (the birth carried where the prices were), `auditOB_one_book` (the birth a byte
  off where a price promised a sompi off was), `auditIR20_one_book`, `exposure`, `auditT38_bifee` (forged matches given
  their birth, so that each is refused for what it forges), `bilateral_cli` (the match says its birth).
- `CARGO_BUILD_JOBS=2 cargo test --jobs 2 -p kpf-protocol --test auditBR_birth` and
  `CARGO_BUILD_JOBS=2 cargo test --jobs 2 -p kpf-cli --test indexer_cli`.
- **The default run** (`cargo test --release --workspace --no-fail-fast`): 161 `test result` lines, **1,251 passed, 0
  failed**, 0 ignored. The binaries that ask the features `legacy` and `legacy-cli` are not built without them, as
  before. `cargo run --release -q -p kpf-artifacts -- check`: "pinned artifacts match a fresh compile".
  `python tools/check-words.py`: 0.

### What is not built, and what the merge with build L asks

- The ticket's `h` binding 138..156 (`KpfBiState*`, `exit::hu_183`, `exit::hu_249`): build L's. After the merge the
  conditional branches of `auditBR_birth` (`br_1`, `br_4`) and `auditIR14_exit::ir14_2_...` take the refusal side; the
  pins of both builds' manifests and libraries are taken again from the merged compile.
- No node was used: nothing of this was sent to testnet-10 (run W3).

## As built, build L (9 December 2026)

Built at a worktree of `cd124d0`, with no node, in parallel with build BIRTH, then rebased onto BIRTH's `bd0b146`
(section 9.1: L is the second of the pair). The founder approved this page and its recommendations. Where this section
and the design above differ, this section is the fact. `docs/PRINCIPLES.md` holds over this section. Marks: **(m)**
measured.

### What was built

- **The cut in the row (3.1).** Where `said`'s 16..24 is nothing, 91..99 is the cut leg's scale, 100..108 its place k
  and 108..116 the units u. `KpfStmtAnswerRow` and `KpfBiAnswerRowHoldingFee` apply it at row k: the scale said is the
  leg's and 0 < u < the leg's size, else row k is WRONG; the second chain is the chain before, the leg's first 85 bytes,
  `size - u`, the leg's 93..103 and the row's price (a fee leg's tail after it). The row's sums stay those of the whole
  leg.
- **No statement shows a leg.** `KpfBiState` and `KpfBiStateBehind` take `form` as `byte[122]`, the terms and the root;
  `KpfBiAnswerWithdraw` takes the root. P1's and P2's leg forms and chains are gone. Every state script, end answer and
  apply takes the position after from the last row's second chain.
- **The notional share.** The state scripts read the piece `w = quoteAt(u, scale, row k's price)` and the position's
  notional `nt` (the last row's, A's) and hold `w < nt`, `w` 0.2 KAS or more and `w x 10,000 >= nt g`. Both counter
  margins, and the other side's margin of IR19-2, scale by `(nt - w) / nt` rounded up. Above 2^31 sompi both are first
  divided by `k = nt / 2^31 + 1` (`nt` down, `nt - w` up, held to no more than `nt`'s), so no product passes 64 bits.
  The end answers judge the stater's floor on its notional less `w` and its ask scaled the same.
- **Several legs on the 183 form (3.3).** A part of any leg k is built, of a fee leg too: P1's refusal of both in the
  model and the tool (`cut_refusal`) is gone. `KpfBiAnswerWithdrawBehind` takes the fixed part of several legs (tag 34)
  and a count of legs, for LEGS.
- **The ticket's part (4).** `xn` is 64 bytes (low, high, after, expiry, fee, k, uLo, uHi). `h` is
  `blake2b(push(fixed) + i9(T) [+ push(sid)] + moving[138..156] + i9(k) + i9(uLo) + i9(uHi))`, so it binds BIRTH's
  birth. The trigger reads row k's price. A level that fires with units states a part (kind 2) of leg k by them, its
  amount the ticket's fee; with nothing, or the time, a close (kind 4). `KpfBiState` takes both; `KpfBiStateBehind`
  takes the part for a side in the position only (a side behind keeps whole-only tickets, decision 9);
  `KpfBiStateLegsBehind` takes the close only (the part there is LEGS's). The end answers take a kind 2 of a key that is
  not the side's own as a ticket's part: u above nothing, and on the 249 form the side in the position. Who writes which
  time is as 4.1 says.
- **The apply on the 249 form.** `KpfBiApplyWithdrawBehind` is shown the kind (2, or 3 for STEP) and holds the
  statement's outputs to the flag 3, which only a mark writes. It reads the cut in the row's second chain (`size - u`)
  and gives the mark back, not applies it, where the cut said is below nothing or not below the size. Given back, the
  position is the one the statement bound with the time it wrote, at either side, written again as `t0`, the max delay,
  a dispute period and one, made odd; a stranger wrote none, and none is written.
- **The model and builders.** `thin.rs` (`Cut`, `row_after_cut`, `row_judged_cut`), `bilateral.rs`, `either.rs`,
  `exit.rs` (`Closes`, `hu_183` and `hu_249` with the closes, `ExitNote` with k, uLo and uHi, `xn` of 64 bytes) and the
  three builders follow the layout.
- **The tool.**
  - `position withdraw --cut N --leg K` and `position exit --units N --leg K` state a part of leg K (1 by default);
    `position mark --cut N` one of the leg on the 249 form. The told lines give the least on the notional.
  - `position exit --stop S --take T --stop-units N --take-units M --leg K` places a ticket whose levels close those
    units of leg K; "WHAT IT CLOSES" says which. `--execute` of a ticket states a part where the fired level closes
    units (the fee to the executor), a close otherwise.
  - The loop's `exits` job executes another key's part ticket at its line; its own-ticket path states the part through
    the ticket and never closes the whole for a level that closes units. It places tickets again from the folder's
    levels with their units. The Indexer reads each ticket's closes.

### Departures, and why

1. **A ticket's closes are said in the placement's payload.** `h` binds k, uLo and uHi, but the note's state does not
   show them, so a stranger's loop could not rebuild `h` to execute the part. The transaction that places tickets
   carries `kpf ticket 1` and, a ticket, its `h`, k, uLo and uHi (56 bytes), where any closes other than the whole of
   leg 1; an execution's `xn` shows them again. The tool keeps them in the ticket's file as `"closes": [k, uLo, uHi]`.
   No script reads the payload: a payload that lies names an `h` that is no note's, and the part is refused.
2. **The apply's stack is 193, not 190** (m, the compiler's analysis by section 8's method, and at the engine). The code
   built differs from the trial: the kind is an argument after `moving` in both entries, and the give-back checks both
   times in one function. It is 37 below the budget. Its bytes are 6,517 (the trial 6,578).
3. **`KpfBiStateLegsBehind` grew 218 bytes (estimated +80).** Its trigger reads k from `xn` and row k's price, its `h`
   binds the birth and the closes, and it refuses a ticket that closes units. Its stack did not move.
4. **A form of 201 bytes is refused before the engine.** The script reads the form's 122 bytes, which must hash to the
   position's fixed part, and the tool's signer refuses any other length ("`form` expects 122 bytes"). Section 9.2's
   test asserts that refusal. IR19-1's case is closed by construction, as 3.1 said.
5. **Parts move pins by a sompi, as 3.1 said.** Review IR16's table pays B 378,947,375 and 426,315,797 (each a sompi
   less). P1's and P2's edge cases are rewritten on the notional.
6. **The model judges an end at the stater's time.** The models' end judgment (`wrong_point`, and the verdicts the
   builders give the row answers) took the cut-blind trace and, for a side's key, the wrong time. They now read the cut
   (`row_judged_cut`) and judge at the time the statement wrote for its stater (`end_t0`: a side's key's written time,
   a stranger's t0).
7. **The statement's transaction is 319 bytes longer** (`KpfBiState` 295, `xn` 24): a late round costs 63,800 sompi
   more (`bilateral_step2.rs`).
8. **The comments.** Every `.sil` touched passes `tools/check-sil-comments.py`; the scripts that fail it are 21, not
   BIRTH's 27 (six of the eight failed it before).

### Scripts (m)

Compiled bytes; the deepest stack by the compiler's own analysis (section 8's method: the entry padded with unused
`int` arguments until refused, every path; it gives 113, 153, 134, 120, 133, 122, 114 and 185 on the scripts before).

| Script | Bytes before → after | 3.4's estimate (mine) | Stack before → after, of 244 | 3.4's estimate |
|---|---|---|---|---|
| `KpfStmtAnswerRow` | 2,694 → 2,955 (+261) | +150 | 113 → 113 | about 118 |
| `KpfBiAnswerRowHoldingFee` | 2,978 → 3,337 (+359) | +150 | 153 → 159 | about 158 |
| `KpfBiState` | 3,418 → 3,713 (+295) | +150 | 134 → 138 | about 140 |
| `KpfBiStateBehind` | 4,276 → 4,420 (+144) | +150 | 120 → 120 | about 126 |
| `KpfBiStateLegsBehind` | 3,148 → 3,366 (+218) | +80 | 133 → 133 | about 136 |
| `KpfBiAnswerWithdraw` | 3,094 → 2,946 (−148) | about 0 | 122 → 122 | about 124 |
| `KpfBiAnswerWithdrawBehind` | 3,281 → 3,159 (−122) | +100 | 114 → 116 | about 118 |
| `KpfBiApplyWithdrawBehind` (`apply`; `back` 109) | 6,163 → 6,517 (+354) | 6,578 (m) | 185 → 193 | 190 (m) |

Every one is within four times its estimate. The apply's 193 is the deepest of build L; with BIRTH, the library's
deepest is `KpfBiMergeHoldingFeeBehind`'s 194, 36 below the budget of 230. LEGS's apply (195, m) stays the deepest
planned.

### Pins, old to new (m)

| What | BIRTH | After L | L alone, over `cd124d0` |
|---|---|---|---|
| The default manifest (`KpfStmtAnswerRow`) | `a240b3ef` | `d6c50ffd` | `d6c50ffd` |
| The 183 manifest | `7a370251` | `21390a97` | `8a897085` |
| The 249 manifest | `8ff4484b` | `2e913107` | `60b24282` |
| The live library (55): first 28, all 55 | `9e24af45`, `8f6ea5c4` | `eadea11d`, `50a29e3a` | `bf0dd11a`, `dec2bb94` |
| Its genesis; its registry | `27f20c86`; `9e5734c0` | `360e7625`; `c5f8e521` | `c78d1a29`; `bab8dff3` |
| A library written before (119): first 93, all 119 | `09712378`, `b66a712b` | `fdbc4c6f`, `c1254fa2` | `ed2b5017`, `22215f41` |
| Its genesis; its registry | `a0ef78d5`; `892bcfea` | `ff5a14f9`; `ddd62f6c` | `0892f217`; `5d901dcc` |

All in `either_engine.rs`, each named in its comment. The 171 manifest (`c13cce4d`), the genesis's sizes and storage
masses (5,834 bytes and 232,706 grams; 11,402 and 465,419 written before) and the least copy (6 KAS) do not move.

Sizes moved in `bilateral_fee.rs`, `bilateral_legs.rs`, `either_engine.rs`, `auditM1`, `auditM2`, `auditM3`,
`auditIR16`, `auditP2` and `auditIR19`, and the late rounds' fees in `bilateral_step2.rs`. The apply's stack pin is 193
in `auditIR15`, `auditIR17`, `auditM3`, `auditP2` and `auditIR19`; the end's (`KpfBiAnswerWithdrawBehind`) 116 in
`auditP2` and `auditIR19`; `KpfBiState`'s 138 in `auditP1` and `auditIR16`. The apply's time argument is its twentieth
(19) in `auditIR17` and `auditIR19`: the kind is its seventh.

### Tests (section 9.2's list)

- `crates/kpf-protocol/tests/layout_l.rs`, at the engine, each case also run on one world by `sizes_and_stacks_l`:
  - the cut at row k of two to six legs, each row RIGHT and WRONG at its edges (the scale a unit off, u nothing, u the
    size, the chain's size a unit off, a cut naming a row not there);
  - a part of leg 2 of 3, applied, then a close, telescoping against a close alone to the sompi;
  - no statement shows a leg (the form of 201 bytes refused);
  - a ticket on leg 2 of two markets fires on row 2's price, not row 1's;
  - a stop of the whole and a take of 5 units in one note, executed by a stranger, the counterparty and the side's key,
    each writing its time as 4.1 says; the stranger's applied (the fee and its bond to it, B its margin on the cut
    notional, 7.35 KAS); a close at the take and a part at the stop refused;
  - a ticket's part with the other side below its line answered WRONG;
  - a late stranger's part voided, the ticket standing;
  - `h` binds the birth (each of its numbers a bit off), k, uLo and uHi: a ticket off in any refused;
  - on the 249 form, a part given back where the reserve fails, writing no time for a stranger.
- `crates/kpf-cli/tests/exit_cli.rs::a_ticket_closes_a_part_of_its_leg`: placed with `--take-units 5`, the file's
  closes read from the payload, executed by a stranger as a part (the fee its amount, no time written), refusals.
- Turned: P1's and P2's tests (k 1, the notional share and its least, the cut chain in the random books), `auditIR16`,
  `auditIR19`, `auditX1_exit`, `auditIR14_exit`, `auditIR14_cli`, `exit_cli`, `parts_cli`, `parts_behind_cli`,
  `auditIR20_one_book` (a part of a fee leg on 183 is built).
- After the rebase, BIRTH's conditional branches take the refusal side: `auditBR_birth`'s `ExitNote` literal and `hu`
  calls follow L's fields, and `auditIR14_exit::ir14_2_...`'s check of the binding too. `layout_l`'s `h` case puts
  BIRTH's birth a bit off (`Bilateral::born`) where it put the prices promised a unit off.
- **BIRTH's refusal branch, run for the first time, asked one correction.** `auditBR_birth`'s `stop_refused` stated A's
  stop at `T0` (6,500), but `br_1`'s twins are stamped 7,002, and `KpfBiState` takes no close before the side's own
  time: "taken on P1" failed for that, not for the birth. It now states at `T0` or at the first grid time at or after
  both sides' times (7,100 there; 6,500 elsewhere, as before).
- **The default run** (`cargo test --release --workspace --no-fail-fast`, after the rebase): 162 `test result` lines,
  1,260 passed, 2 failed, 0 ignored. The two were `auditBR_birth`'s `br_1` and `br_7` (which runs `br_1`), above.
  `auditBR_birth` run again after the correction: 7 passed, 0 failed, "IR14-2 closed: two births, the ticket's h binds
  them, P1's ticket refused on P2". With it, **1,262 passed, 0 failed**. No other binary depends on that file.
  `cargo run --release -q -p kpf-artifacts -- check`: "pinned artifacts match a fresh compile".
  `python tools/check-words.py`: 0. `python tools/check-sil-comments.py`: 21 scripts with errors.
- No node was used: nothing of this was sent to testnet-10 (run W3).

## As built, build LEGS (9 December 2026)

Built at a worktree of `1c49565` (builds BIRTH and L), with no node, in parallel with build STEP (section 9.1: no script
is in both; STEP touches the one-leg 249 scripts and the 183 form, LEGS `KpfBiStateLegsBehind` and the new apply). The
founder approved this page and its recommendations (decision 5: a cut is one leg at a time, and behind a reserve one leg
a market). Where this section and the design above differ, this section is the fact. `docs/PRINCIPLES.md` holds over
this section. Marks: **(m)** measured.

### What was built

- **The statement** (3.3). `KpfBiStateLegsBehind` takes kind 2, as `KpfBiStateBehind` takes it of one leg: a mark of the
  position's n legs (`said` of n rows, its length `116 + 112 n`, n the count's legs), one side behind (`ns`) and the
  other in the position (both behind is refused: cell c of several legs is not built); the amount nothing or 0.1 KAS and
  up, nothing for the side behind; `asked` the gain of the side in the position at the last row where it won, nothing
  otherwise; its one output flag 3, the position after from the last row (the fixed part `blake2b(terms + push(last
  row's second chain) + i9(34))`, the margin moved by the gain less the amount, both counter margins scaled to the
  notional that stays, the stater's time written and the other side's raised), and, where the side behind parts, the
  side in the position's margin on the cut notional paid to its key, the second entry. A cut names any leg k, 1 to n;
  its piece is read at row k's price by the scale said and held to the least on the notional (3.1).
- **The ticket's part of several legs** (item 3, 4.3). Through the side's ticket (a side in the position), any key
  states the part of the ticket's leg k by the units of the level that fires, its amount the ticket's fee, the trigger
  row k's price, as `KpfBiStateBehind` does of one leg. A side behind keeps whole tickets (decision 9).
- **The end.** `KpfBiAnswerWithdrawBehind`, as build L left it (it takes the fixed part of several legs and a count of
  n). No script of the end changed.
- **The apply** (3.3). `KpfBiApplyWithdrawLegsBehind`, new, a mark (kind 2, or kind 3 with a cut, for STEP-LEGS, as the
  one-leg apply takes it) of two to four legs with one side behind, applied with the reserve behind in one transaction
  or the position given back (its page: `docs/spec/scripts/KpfBiApplyWithdrawLegsBehind.md`):
  - it is shown the position's terms, its legs (leg i of 129 bytes where bit i of `mask` is set, 111 otherwise) and its
    moving part, whose hash with the root of the legs and `i9(34)` the statement binds; the reserve's parts; and each
    leg's row, `r`, two bits a leg;
  - each leg is a futures leg in its own row of the reserve (the row's head the leg's, the three numbers of its key
    nothing), no two legs in one row: two legs of one market are refused;
  - for each leg, at its row's price: its gain (and a fee leg's fee to `t0`, its clock moved), its second chain, the
    floors' part of its old entry out and of its new one in, its row's entries moved, and its row without the leg for
    the test; the last row must state the legs' whole gain and their second chain;
  - the cut piece of leg k leaves its row once, after the fold, as a payer takes a leg out, and its floor the floors;
  - the reserve pays only where it is not called and holds what it owes and its floors after it, and, where it pays,
    free the move `mark_move(Σ gp, Σ gq, Σ floor part, Σ fee bound)` over the legs' notional at their entries of every
    row it keeps without the legs (one move for the position, as the payer of several legs asks the note's whole ask
    over the legs' notional);
  - otherwise the position is given back as of one leg (the time the statement wrote made `t0 + max delay + dispute
    period + 1`, odd; none written for a stranger), the reserve as it was; `back`: anyone, one grid step after the
    statement could first be applied, paid 0.1 KAS of the bond.
- **The library.** One name more, the twenty-eighth of the 249 family (`either_artifacts::EITHER`, after
  `KpfBiApplyWithdrawBehind`, compiled with its version alone): 56 names, the genesis of one copy each 66 outputs
  (section 9.1's count), the least copy still 6 KAS (5.87, c). `MARK_LEGS_BEHIND` names it; a library written before it
  (every one before this build) has none: `bilateral_lib_check` takes it, `lib_has_either` does not ask it,
  `lib_has_mark_legs` tells it, and `bilateral_lib_names_before` (the 119 of a library written before 8 December 2026)
  leaves it out.
- **The model** (`either_legs.rs`, new): `Either::markable_legs`, `legs_market_refusal`, `part_refusal_legs`,
  `mark_next_legs` (every leg at its row's price, the cut leg with n - u units, the fee clocks moved, the margins, asks
  and payment as of one leg), `mark_end_right_legs` (`KpfBiAnswerWithdrawBehind` of several legs, every row read: the
  floor on what stays by row k's price), `mark_refusal_legs` (`KpfBiStateLegsBehind`'s), `marked_legs_by`,
  `exit_part_legs_by`, `mark_shows_legs`, `mark_max_legs`, `mark_floor_rows`; `legs_rows`, `rows_code`, `mark_test_legs`
  (the apply's arithmetic, its clamps and rounding the script's) and `mark_applied_legs`. In `either.rs`: `mark_outs`
  carries `i9(34)` for several legs; `mark_refusal_by` and `mark_end_right_at` hand several legs to the new functions;
  `piece_out` is `pub(crate)`.
- **The builders** (`either_build.rs`): `mark_legs_behind`, `exit_part_legs_behind`, `apply_mark_legs_behind(_as)`,
  `give_back_mark_legs(_at)`.
- **The tool.** `position mark` and `position withdraw` of a position of two to four legs with one side behind:
  `--prices X,Y,...` one a leg (each its market's at the one grid time), `--cut N --leg K` a part of leg K (`position
  exit --units N --leg K` routes to them), `--shade` each leg's price against the stater; refused below the side's own
  line on the whole position (IR16-1), where the reserve behind does not pass the apply's test now, for five or six
  legs, both sides behind, or two legs of one market (net them first). `statement apply` of such a mark applies it with
  `KpfBiApplyWithdrawLegsBehind` (`--give-back`: `back`). `position exit --execute` of a ticket whose level closes units
  on such a position states the part of the ticket's leg. `position exit --stop/--take` with `--stop-units` or
  `--take-units` on a position of several legs facing a reserve is refused where no execution could state the part.
- **The loop and the Indexer** (`bwatch_either.rs`). The loop applies a stood mark of several legs with its own apply,
  or gives it back after the grid step; a disputed one's point 0 is answered by `KpfBiAnswerWithdrawBehind` as before.
  The chain reader writes, from a statement of kind 2 of several legs, the position marked (`mark_next_legs`) and given
  back, and, from the apply's arguments (`mark_applied_legs_of`), the reserve after it and as it was: so `registry sync`
  rebuilds the position and the reserve after a mark or a part of several legs.

### Departures, and why

1. **The apply is 14,611 bytes, not 12,786** (m; four times the estimate is not in question, it was measured). The legs
   are folded by a loop of four unrolled; a first writing that took the cut piece out inside the loop was 15,862, and
   moving it after the fold (once, from leg k's place in `legs` and its row) saved 1,211. The stack is 195, the trial's
   (m: the compiler's own analysis, the entry padded until refused, and the engine over `layout_legs.rs`'s paths: a
   mark given back after the reserve's test fails; 190 where it is applied).
2. **Each leg's row is two bits a leg** (as `KpfResApplyLeftManyBilateral` says it), not a decimal digit; the rows are
   held distinct by a bit a row.
3. **The test's move is the sums**: the reserve's loss by the prices over the legs, and beyond the legs' floors its
   whole loss less the lesser of their floors' part of the entries and the fees' bounds, against the legs' notional at
   their entries; the rows counted are every row without the legs, each leg's own row less the leg (what stays on the
   leg's side). Section 3.3 said "the mark's test" and "the sums"; this is the one-leg test with each of its numbers
   summed, which is what the payer of several legs asks of a close.
4. **The apply takes kind 3 with a cut already**, as the one-leg apply does since build L, so that STEP-LEGS changes no
   apply: no statement of kind 3 writes the flag 3 on several legs until STEP-LEGS.
5. **`back` is the new script's**: the one-leg apply's `back` rebuilds a fixed part without the mark of several legs, so
   it cannot give back a position of several legs.
6. **Two legs of one market are refused by the tool, not by the statement**: `KpfBiStateLegsBehind` reads no reserve, so
   such a mark, stated by hand, stands and is given back by `back` (its apply is refused: one row for two legs). The
   model (`legs_market_refusal`) and so the tool refuse it first.
7. **`KpfBiStateLegsBehind`'s stack fell from 133 to 123** (m): the stater's time and the side behind are read before
   the kinds part, as in `KpfBiStateBehind`. Its bytes rose from 3,366 to 4,481 (+1,115; the estimate +500, four times
   +2,000).
8. **The transaction of an apply of four legs is 18,146 bytes** (m; the design's estimate about 16,000): above the
   heaviest relayed so far (15,514, section 10). Its transient mass is 72,584 of a standard transaction's 100,000
   (four a byte), compute mass 22,736, storage mass up to 31,609 (a part paying the side in the position). A node's
   relay of it at the floor fee is not known: run W3 sends one (section 10).
9. **The loop's job settle stays of one leg** (`Either::settle_at` reads one leg): a fee leg in a position of several
   legs behind a reserve is settled by hand (`position withdraw --amount 0 --prices ...`) or by a close.

### Scripts (m)

| Script | Bytes before → after | Design (3.4) | Deepest stack before → after, of 244 | Design |
|---|---|---|---|---|
| `KpfBiStateLegsBehind` | 3,366 → 4,481 (+1,115) | +500, four times +2,000 | 133 → 123 | about 145 |
| `KpfBiApplyWithdrawLegsBehind` | new, 14,611 | 12,786 (m, a trial) | 195 | 195 (m) |

The stacks are the compiler's own analysis (section 8's method) and the engine's over `layout_legs.rs`'s paths, which
agree. The library's deepest stays `KpfBiApplyWithdrawLegsBehind`'s 195, 35 below the budget of 230.

Transactions (m, `layout_legs::sizes_stacks_and_masses_legs`): a statement of four legs 7,193 bytes (transient mass
28,772), a ticket's part of three legs 7,305 (29,220); an apply of four legs 18,052 (72,208; a part 18,052, a part by
the side behind 18,146 and 72,584), of a ticket's part of three legs 17,810 (71,240).

### Pins, old to new (m)

| What | Before (after L) | After LEGS | Where |
|---|---|---|---|
| The default manifest; the 183 manifest; the 171 manifest | `d6c50ffd`; `21390a97`; `c13cce4d` | unchanged | `either_engine` |
| The 249 manifest | `2e913107` | `517af7e9` | `either_engine` |
| The live library (55 to 56 names): first 28, all | `eadea11d`, `50a29e3a` (55) | `eadea11d`, `a04ed10f` (56) | `either_engine` |
| Its genesis at 11 KAS a copy; its registry | `360e7625`; `c5f8e521` | `2423120a`; `c1d82ab5` | `either_engine` |
| Its outputs, size and storage mass at 11 KAS; at the least copy of 6 KAS | 65, 5,834 bytes, 232,706 grams; 5,834, 426,625 | 66, 5,921 bytes, 236,342 grams; 5,921, 433,291 | `either_engine` |
| A library written before (119): first 93, all 119 | `fdbc4c6f`, `c1254fa2` | `fdbc4c6f`, `612e5e9c` | `either_engine` |
| Its genesis; its registry | `ff5a14f9`; `ddd62f6c` | `64f046a2`; `455e13ae` (11,402 bytes, 465,419 grams, unchanged) | `either_engine` |
| `KpfBiStateLegsBehind`'s bytes; the new apply's | 3,366; none | 4,481; 14,611 | `either_engine`, `layout_legs` |
| Their deepest stacks | 133; none | 123; 195 | `layout_legs` |
| The library's names, the genesis's outputs, the copies a registry's folder holds | 55, 65, 64 | 56, 66, 65 | `bilateral_fee`, `bilateral_legs`, `bilateral_offer`, `bilateral_step1`, `bilateral_step2`, `auditT39_either`, `either_engine`; `indexer_cli` and the CLI tests' "56 scripts" |
| The least copy | 6 KAS (5.78) | 6 KAS (5.87) | `bilateral_fee`, `either_engine` |

`cargo run --release -q -p kpf-artifacts -- check`: "pinned artifacts match a fresh compile".

### Tests (section 9.2's list)

- `crates/kpf-protocol/tests/layout_legs.rs`, at the engine, every transaction from the builders (or the model's
  arithmetic where a test forges what no builder writes):
  - `marks_and_parts_of_two_to_four_legs`: of 2, 3 and 4 legs of as many markets, A behind (cell a) and B behind (cell
    b), leg 2 with a fee A pays: a mark by the side in the position that settles its gain, a part of the last leg by it
    (half its units) and a part of leg 1 by the side behind (three tenths, the side in the position paid its margin on
    the cut notional at its key); each stated and applied; after each plain mark the reserve is the one counted from the
    legs alone (each leg's row's entries, `F`, held and the basis), every leg's row keeps its units and gross, the fee
    leg's clock moved, the gain kept as margin, the stater paid its bond; after a part the cut leg's row and the ledger
    lose the piece's units; of three legs point 0 and every row (the fee leg's by `KpfBiAnswerRowHoldingFee`) answered
    RIGHT, the other verdict refused.
  - `given_back_where_the_test_fails`: B's reserve backs, beside the three legs, another position's 100 units of a
    fourth market and holds its floors and 2 KAS: A's mark is given back by the apply (the reserve as it was, A's time
    `t0 + 701`, the position holding what it held, the bond back), and another such mark by `back`, refused a DAA before
    the grid step, the ender paid 0.1 KAS.
  - `two_legs_of_one_market_refused`: the model refuses the mark (net them first); stated as the script takes it, its
    apply showing the one row for both legs is refused; `back` gives it back.
  - `the_apply_holds_what_it_is_shown`: a part of leg 3 of three (leg 2 with a fee): its apply taken; with the fee mask
    a bit off, two legs' rows swapped, a row the reserve keeps for no leg, written as given back where the reserve pays,
    or the reserve after it with its floors a sompi off, each refused by the apply alone.
  - `a_tickets_part_of_leg_k_by_an_executor`: A's ticket of leg 2 of three whose low level closes 3 of its 6 units,
    executed by a stranger at a price of leg 2 past it: stated with no time written, its amount the fee; applied, the
    stranger paid the fee and its bond, leg 2 with 3 units, A's gain kept as margin less the fee; at leg 1's price past
    the level and leg 2's not, refused.
  - `random_books_hold_their_floors`: 4,000 random books of 2 to 4 legs of as many markets, A or B
    behind, a fee leg or none, a reserve holding its floors and up to 200 KAS more and another position's leg in a free
    row or none, the stater the side that gains two times in three, cutting a leg or not: 1,213 applied, 599 given back,
    2,188 refused by the model (1,215 a margin below nothing at the prices, 925 an end the answer finds wrong, 48 a
    piece below the least); wherever applied the reserve holds what it owes and its floors and every leg's row keeps its
    units and gross less the cut, wherever given back the reserve as it was; 19 of them stated and applied at the
    engine, the script's outputs the model's.
  - `sizes_stacks_and_masses_legs`: the two scripts' bytes and deepest stacks pinned (4,481 and 123, 14,611 and 195)
    over the paths of four legs with A behind (190 at the most), the marks given back (195) and the ticket's part, and
    the masses (above); the heaviest pinned (18,146 bytes, transient mass 72,584).
- `crates/kpf-cli/tests/parts_behind_cli.rs::a_part_of_two_markets_and_the_indexer`: B behind its reserve in two
  markets, A in the position, the two positions merged; `position exit --units 2 --leg K --prices X,Y` (a single
  `--price` and a leg not there refused) told and stated by `KpfBiStateLegsBehind`; `statement apply` with
  `KpfBiApplyWithdrawLegsBehind` (the leg cut, A's 10 KAS gain kept as margin, the reserve's row of that market losing
  the piece); `registry sync` reading the part and its apply from a chain writes that position and that reserve.
- Turned: the counts of the live library (55 to 56 names, the genesis 65 to 66 outputs, 64 to 65 copies in the
  registry's folder) in `bilateral_fee`, `bilateral_legs`, `bilateral_offer`, `bilateral_step1`, `bilateral_step2`,
  `auditT39_either`, `either_engine`, and at the command line in `bilateral_cli`, `bilateral2_cli`, `bilateral3_cli`,
  `bilateral4_cli`, `either_cli`, `fee_cli`, `one_book_cli` and `indexer_cli`; `either_engine` reads a library of the 55
  written before this build (it marks one leg alone) and one of the 54 written before the companion.
- `CARGO_BUILD_JOBS=2 cargo test --jobs 2 -p kpf-protocol --test layout_legs` and
  `CARGO_BUILD_JOBS=2 cargo test --jobs 2 -p kpf-cli --test parts_behind_cli`.
- **The default run** (`cargo test --release --workspace --no-fail-fast`): 163 `test result` lines, **1,270 passed, 0
  failed**, 0 ignored (L's 162 and 1,262, with `layout_legs`'s seven and the CLI test). `cargo run --release -q -p
  kpf-artifacts -- check`: "pinned artifacts match a fresh compile". `python tools/check-words.py`: 0.
  `python tools/check-sil-comments.py`: 21 scripts with errors of rules 1, 3 and 5, as after L, the two of this build
  among none (`KpfBiStateLegsBehind`'s code lines differ from HEAD's until this build is committed: rule 7).

### What is not built

- Several legs with both sides behind (cell c), five or six legs, two legs of one market: closed whole, or netted first
  (decision 5).
- Steps of several legs behind a reserve (STEP-LEGS).
- The loop's job settle of a fee leg in a position of several legs (departure 9).
- No node was used: nothing of this was sent to testnet-10 (run W3), where the apply of four legs, 18,146 bytes, is
  first relayed or not.

## As built, build STEP (9 December 2026)

Built at a worktree of `1c49565` (builds BIRTH and L), with no node, in parallel with build LEGS (section 9.1: no
script is in both; `KpfBiStateLegsBehind` and `KpfBiApplyWithdrawLegsBehind` untouched), then rebased onto LEGS
(`de69ee3`), the second of the pair. The founder approved this page
and its recommendations; decisions 1 to 4 are built here, for one leg behind a reserve and any legs on the 183 form.
Where this section and the design above differ, this section is the fact. `docs/PRINCIPLES.md` holds over this section.
Marks: **(m)** measured.

### What was built

- **A step is a liquidation that names no leg (2.2).** `said`'s 16..24 nothing makes a kind 3 a step: 91..116 is its cut
  (the leg's scale, k, u), u above nothing, the cut written in row k's second chain by the row answers as of a part.
  Stated by the other side's key only (`KpfBiState`, `KpfBiStateBehind`: no ticket states one).
- **The 183 form (`KpfBiState`).** A step takes the withdrawal's branch: its outputs are held as a part's (T29-6), the
  amount the fee out of the side's margin, both counter margins and the stater's margin scaled to `(nt - w) / nt`
  rounded up. The rest of the stater's margin, `f`, has no least of its own; the fee and `f` are paid to the stater in
  one entry where they make a payment (0.1 KAS), else both stay in its margin (the fee moves from the side's margin to
  the stater's). No least of the piece (0.2 KAS, the tolerance's share): the least a step cuts is its end's, about a
  fifth of the notional at the line. The position after has the side's time raised (D) and the stater's
  `t0 + max delay + dispute period + 1`, made odd (`t0 + 701` at the reference terms).
- **The 249 form (`KpfBiStateBehind`).** Of one leg, a step takes the mark's branch: a mark of the side in the position
  stated by the side behind, flag 3, any amount (the fee, paid to the stater with its bond at the apply), no least of the
  piece, the same two times. `KpfBiApplyWithdrawBehind` applies it as build L made it: the side's loss into the reserve
  behind (the receiving one: `free >= 0` alone), the piece out of its row at the new entry, `F` down; given back where the
  reserve is called, the stater's time written again as `t0 + 701`.
- **The ends (2.3).** `KpfBiAnswerWithdraw` and `KpfBiAnswerWithdrawBehind` take `kind` after `moving` (2, or 3 with a
  cut, `require`d) and answer a step: the stater the other side's key (the side behind's, the side said in the position,
  one side behind); the side below its line (the liquidation's own test); the amount the liquidation rate of the piece's
  notional `wu` at row k's price by the scale said, rounded down; the least: at u the side's due less that fee at or above
  `rate_up(w_side - wu, mmr + g)` with what it keeps whole (as a liquidation counts it; neither counter margin), at u - 1
  below; the outputs exactly the state script's. The step time reads the position's own max delay and period, not the
  statement's (which carries the mark of a statement that stands again).
- **The whole (2.1).** `KpfBiAnswerClose` names the largest leg of a liquidation: the first row whose leg added the most
  notional (a close keeps the one leg, or none of several). Its row answer then holds the leg's scale at 91..99 and its
  units at 108..116, and the answer refuses the whole (WRONG) where the rule holds at all the leg's units but one, `w1`
  at row k's price: `due - liq(w1) >= rate_up(w_side - w1, mmr + g) + kept`. R6's fee of the largest leg is gone: the fee
  of the whole is the liquidation rate of the notional, at most the side's due. `KpfBiAnswerCloseBehind` does the same of
  its one leg. Both close answers `require` that the statement says no cut, and so answer no step either way; the two
  withdrawal answers `require` a cut of a kind 3, and so answer no whole.
- **The times at once.** The state scripts and the withdrawal answers write A's and B's times after as two numbers in
  one expression, `ri` the side whose time is raised (the other side's of a withdrawal or a mark, the side's own of a
  step) and the other place's (as bound, or the step's stater's): no `after` slice is built and rebuilt. `KpfBiState`'s
  deepest stack fell from 138 to 128.
- **The model** (`bilateral.rs`): `said_is_step`, `step_outs_of`, `liq_of`, `step_time`, `part_share`; on `Bilateral`
  `kept_whole`, `step_holds`, `step_least` (by halving: it holds at u and not at u - 1), `largest_leg_k`, `end_named_by`,
  `ended_said` (the refusal, by the scale and units a statement says), `step_next_by`, `step_outs_from`,
  `step_end_right_at`, `step_after`, `after_of_kind`, `step` and `step_at`; `change_refusal` takes a step (no least, its
  outputs `step_outs_of`'s), `end_right_at` routes it, `ends_by` names the largest leg of a liquidation and says why a
  whole is refused where a step restores. `either.rs`: `ended_said`, `step_holds`, `step_least`, `step_next`,
  `step_end_right_at`, `stepped_by`; `state_refusal` takes a step of one leg; `mark_applied` writes a step's times.
  Builders: `bilateral_step`, `end_answer_name`, `bilateral_answer_end_by`; `step_behind`, `either_end_answer_name`; both
  answers of a withdrawal are shown the kind.
- **The tool.** `position liquidate` states the step of the largest leg where one restores (on the 249 form, of its one
  leg, the side behind's key), saying the leg, the cut, the fee, what the side keeps, what the stater is paid and its
  time; else the whole. `statement answer` and the loop answer a step by `KpfBiAnswerWithdraw` or
  `KpfBiAnswerWithdrawBehind`; `statement apply` and the loop's readers write a step's position after
  (`after_of_kind`, `step_next`); the 249 loop applies a step as a mark (its first output of flag 3); the loop's liquidation
  duty is due where a step or the whole is.

### Departures, and why

1. **A liquidation of the whole names its largest leg** (16..24), where it named 0 of several legs. The refusal needs
   the leg's scale and units, which no row shows; naming the leg makes its row answer hold them, as of one leg, with no
   new argument. A whole naming another leg, or none, is WRONG (or refused by `KpfBiState`: one naming none is a step).
2. **The refusal is tested at all the leg's units but one**, by the scale and units the statement says: exact, where
   the design tested `wl`. A leg of one base unit is never stepped, and its whole is not refused.
3. **The stater's payment.** The fee and `f` are one entry, and where together below 0.1 KAS both stay in the stater's
   margin (2.1 said "in one entry" and left the small case open): a step is never refused for a small payment, so a
   side below its line is always stepped or liquidated.
4. **No least of a step's piece** (the 0.2 KAS and the tolerance's share hold parts only): the least restoring cut is
   above a fifth of the notional at the line, and a least would leave small positions neither stepped nor liquidated.
5. **The step's end reads no counter margin** and judges the line and the floor with what the side keeps whole as a
   liquidation counts it (`kept_whole`), so that the close answer's refusal and the step's least are one rule.
6. **The answers' kind.** `KpfBiAnswerWithdraw` and `KpfBiAnswerWithdrawBehind` gained `kind` as an argument after
   `moving` (their entries change: a builder of the old order is refused).
7. **Several legs behind a reserve** keep build L's `KpfBiAnswerCloseLegsBehind` (no refusal) and no step: STEP-LEGS's.
   The model takes a step of the 249 form only of one leg; a liquidation of several legs naming none stays a whole there.
8. **Tests that liquidated near the line** now step, or moved their price to where no step restores (8.02, 8.3 and 8.2
   before): `auditIR10_ir9`, `auditIR12_t0_future`, `auditIR16_part` (IR16-1 at 9.05 is a step; IR16-3 settles what
   stays by a step and B's close, its nets as before), `auditPP_price_lapse`, `bilateral_fee_model`, `bilateral_fee`
   (twenty days of fee), `bilateral_step2` (8.02 and 9.02; `two2_liq`: the fee of the whole is all A's rest there),
   `auditT29_bilateral` (8.02 and 11.98), `auditIR1_call` (8.02), `bilateral_offer` (8.02, 5 KAS added), `auditT32_legs`
   (three steps; R9 is the liquidation, the whole or a step), `auditT38_bifee` (a tick past the line is a step) and
   `bilateral2_cli` (B steps A at 8.2 through `position liquidate`).

### Scripts (m)

Compiled bytes; the deepest stack by the compiler's own analysis (section 8's method: the entry padded with unused
`int` arguments until refused; it gives 138, 122, 121, 120, 116 and 121 on the scripts before).

| Script | Bytes before → after | 2.3's four times | Stack before → after, of 244 | 2.3's estimate |
|---|---|---|---|---|
| `KpfBiState` | 3,713 → 3,934 (+221) | +1,000 | 138 → 128 | about 145 |
| `KpfBiAnswerWithdraw` | 2,946 → 3,872 (+926) | +1,600 | 122 → 124 | about 132 |
| `KpfBiAnswerClose` | 3,505 → 3,872 (+367) | +600 | 121 → 121 | about 125 |
| `KpfBiStateBehind` | 4,420 → 4,603 (+183) | +800 | 120 → 123 | about 130 |
| `KpfBiAnswerWithdrawBehind` | 3,159 → 4,101 (+942) | +1,600 | 116 → 117 | about 126 |
| `KpfBiAnswerCloseBehind` | 3,438 → 3,789 (+351) | +600 | 121 → 121 | about 125 |
| `KpfBiApplyWithdrawBehind` | 6,517 (unchanged) | | 193 (unchanged) | 190 |

Every one is within four times its estimate. The deepest of the library stays `KpfBiMergeHoldingFeeBehind`'s 194, 36
below the budget of 230. At the engine, over `layout_step`'s paths, they asked 127, 124, 121, 121, 117, 121 and 193
(the apply).

### Pins, old to new (m)

Before is build LEGS's (`de69ee3`); at `1c49565`, before LEGS, this build alone moved the 249 manifest `2e913107` to
`14099718`, all 55 `50a29e3a` to `4c71b5f0`, the genesis `360e7625` to `c7bb5786` and the registry `c5f8e521` to
`18a9b578`; all 119 `c1254fa2` to `095e553f`, its genesis `ff5a14f9` to `1608d38a` and its registry `ddd62f6c` to
`8d9d51af`.

| What | Before (build LEGS) | After | Where |
|---|---|---|---|
| The 183 manifest | `21390a97` | `e06b6494` | `either_engine` |
| The 249 manifest | `517af7e9` | `0126c5f1` | `either_engine` |
| The default and 171 manifests | `d6c50ffd`, `c13cce4d` | unchanged | |
| The live library (56): first 28, all 56 | `eadea11d`, `a04ed10f` | `13b504be`, `192fd2db` | `either_engine` |
| Its genesis at 11 KAS a copy; its registry | `2423120a`; `c1d82ab5` | `da90ce08`; `e2fab461` | `either_engine` |
| Its size and storage mass, at 11 KAS and at the least copy of 6 KAS | 5,921 bytes, 236,342 and 433,291 grams | unchanged | `either_engine` |
| A library written before (119): first 93, all 119 | `fdbc4c6f`, `612e5e9c` | `b784ce45`, `2e4e4b4c` | `either_engine` |
| Its genesis; its registry | `64f046a2`; `455e13ae` | `529234dd`; `4c35ee89` (11,402 bytes, 465,419 grams, unchanged) | `either_engine` |
| The fourteen's sizes: `KpfBiState`, `KpfBiAnswerWithdraw`, `KpfBiAnswerClose` | 3,713, 2,946, 3,505 | 3,934, 3,872, 3,872 | `bilateral_fee`, `bilateral_legs`, `bilateral_step2`, `auditIR16_part` |
| The 249 family's sizes: `KpfBiStateBehind`, `KpfBiAnswerWithdrawBehind`, `KpfBiAnswerCloseBehind` | 4,420, 3,159, 3,438 | 4,603, 4,101, 3,789 | `either_engine`, `auditM1`, `auditM2`, `auditM3`, `auditP2`, `auditIR19` |
| `KpfBiAnswerWithdraw.answer`'s arguments | 19 | 20 (the kind) | `bilateral_legs`, `bilateral_step2` |
| Deepest stacks at the engine: `KpfBiState`, `KpfBiAnswerWithdraw` | 138, 122 | 128, 124 | `auditP1_part`, `auditIR16_part` |
| Deepest stacks at the engine: `KpfBiStateBehind`, `KpfBiAnswerWithdrawBehind` | 120, 116 | 123, 117 | `auditP2_part_behind`, `auditIR19_part_behind` |
| A late round of a statement (ahead, late, banked; the least bond's; a side's own three) | 2.020894, 0.995892; 4,589,000; 4,589,000, 53,839,200, 99,589,200 | 2.021336, 0.996334; 4,633,200; 4,633,200, 53,883,400, 99,633,400 (221 bytes more, 44,200 sompi) | `bilateral_step2` |
| Build STEP's bytes and deepest stacks at the engine | | the table above; at the engine 127, 124, 121, 121, 117, 121 and 193 | `layout_step::sizes_and_stacks_step` |

The genesis's size and storage mass do not move (its outputs hold the scripts' hashes), so the least copy stays 6 KAS.
`cargo run --release -q -p kpf-artifacts -- check`: "pinned artifacts match a fresh compile".

### Tests (section 9.2's list)

- `crates/kpf-protocol/tests/layout_step.rs`, at the engine, each case also run on one world by `sizes_and_stacks_step`:
  - section 2.1's table: P183 stepped at 9.42, 9.40, 9.30, 9.20, 9.10 and 9.05, each stated and applied, its cut, fee,
    what A keeps on what units, what B is paid and keeps, each the table's to the fourth decimal; at 9.045 the step
    refused, the whole stated and applied (A paid nothing, the fee 0.45 KAS);
  - the least: at 9.40 u RIGHT and applied; u + 1, u - 1 and the fee a sompi off WRONG; each other verdict refused;
  - the whole WRONG at 9.40 and RIGHT at 9.045; of two legs, a whole naming the smaller leg WRONG, naming the largest
    RIGHT where no step restores (7.87) and WRONG where one does (8.10), one naming none refused by `KpfBiState`;
  - the close answers refuse a step (183 and 249, either verdict), the withdrawal answer a whole;
  - cells b and a on the 249 form: each step answered RIGHT (WRONG refused) and applied with the reserve (the side's
    loss into it, the piece out of its row, its floors down and kept, the fee and the bond to the stater, the stater's
    time `t0 + 701`, the side's raised); given back where the reserve is called (two markets: C's close at 7.00 calls
    it), the reserve as it was;
  - section 2.5's lied steps: one at 9.42 answered WRONG by the committee's citation of 9.50; each lie's net at the
    engine (stated, applied, then B's close at 9.50, against B's close alone) the table's to 0.0005 KAS (0.265, 1.121,
    2.302, 3.921, 4.696), each below a lied whole's 5 KAS;
  - the stater's time: `t0 + 701` after a step; a second step at `t0 + 800` taken (RIGHT), at `t0 + 700` refused by the
    model and by `KpfBiState`;
  - a step then a close telescoping against a close alone, apart by the cut units' move and the fee, to the sompi;
  - a step of leg 3 of 3 on the 183 form: its three rows and its end RIGHT, applied, leg 3 cut;
  - random books, 4,000 of each form at the model: every step the least, the whole refused exactly where a step of the
    largest leg restores (996 steps and 1,643 wholes of the 183 books), every reserve holding `F` after a step (973 applied); six of the 183 at the engine.
- `CARGO_BUILD_JOBS=2 cargo test --jobs 2 -p kpf-protocol --test layout_step`.
- Turned: `auditIR10_ir9`, `auditIR12_t0_future`, `auditIR16_part`, `auditPP_price_lapse`, `bilateral_fee_model`,
  `bilateral_fee`, `bilateral_legs` (`legs_end_whole`: a liquidation of three legs names the largest, naming 0 or leg 2
  wrong; `legs_step_fee`, R6's fee, turned into the whole refused at its edge: a sompi above, the whole WRONG and the step
  RIGHT, a sompi below, the whole RIGHT), `bilateral_step2`, `auditT29_bilateral` (a close naming no leg with a leg's
  units says a cut, answered neither way), `auditT32_legs`, `auditT38_bifee`, `auditIR1_call`, `bilateral_offer`, the
  pins above, `bilateral2_cli` and `kpf_cli`'s `bwatch_either` unit test (a mark by its kind or its flag 3).
- The whole workspace, `cargo test --release --workspace --no-fail-fast`: on `1c49565`, 1,273 passed and none failed over
  163 test results; rebased onto `de69ee3` (build LEGS),
  1,281 passed and none failed over 164 test results.
- No node was used: nothing of this was sent to testnet-10 (run W3).

### The rebase onto build LEGS

LEGS touches `KpfBiStateLegsBehind` and adds `KpfBiApplyWithdrawLegsBehind`; this build touches neither, but both move
the 249 manifest, the live library and the library written before: their pins were taken again from the merged compile
(the table above). The conflicts were of text alone: the two test entries of `Cargo.toml`, the loop's reader of a mark
(`bwatch_either.rs`: a step's `step_next`, then LEGS's `mark_next_legs`), the pins and sizes of `either_engine.rs`, the
page of `KpfBiStateBehind` (both paragraphs kept) and this page (LEGS's section, then this one). In the model a step is
of one leg; LEGS's dispatch to several legs (`mark_refusal_by`, `mark_end_right_at`, the tag of `mark_outs`) is reached
only by more than one, so neither changes the other's paths. `KpfBiAnswerWithdrawBehind` (this build's) reads a step's
row k by `said`'s 100..108, so STEP-LEGS's step of several legs answers there unchanged.

## As built, build STEP-LEGS (10 December 2026)

Built at a worktree of `af967c6` (builds BIRTH, L, LEGS and STEP), with no node, the last build of section 9.1 before
run W3. The founder approved this page and its recommendations; decisions 1 to 5 are built here for several legs behind
a reserve (cells a and b), on the rule build STEP set: a whole liquidation names its largest leg at 16..24, and its
refusal is exact, at all that leg's units but one. Where this section and the design above differ, this section is the
fact. `docs/PRINCIPLES.md` holds over this section. Marks: **(m)** measured.

### What was built

- **The step (2.2), of several legs.** `KpfBiStateLegsBehind` takes a liquidation that names no leg (16..24 nothing) as
  `KpfBiStateBehind` takes one of one leg: the mark's branch, of the side in the position stated by the side behind (the
  other side's key), a row a leg. It cuts any leg k (1 to n, `said`'s 100..108) by u above nothing, its piece read at row
  k's price by the scale said; its amount, the fee, is any amount; the least of a part's piece (0.2 KAS and the
  tolerance's share) holds kind 2 alone. Its one output, flag 3, writes the side's time raised (D) and the stater's
  `t0 + max delay + dispute period + 1`, made odd, both in one expression (`ri`, as `KpfBiStateBehind`); the `after`
  slice is gone. A liquidation that names a leg is of the whole (the note's branch, as before).
- **Its end and its apply, unchanged.** `KpfBiAnswerWithdrawBehind` (build STEP) answers the step: the side below its line
  on the whole, the fee the liquidation rate of the piece at row k's price, the rule at u and not at u - 1 on the
  position's notional and what the side keeps whole. `KpfBiApplyWithdrawLegsBehind` (build LEGS) applies it: the side's
  loss into the reserve behind (the receiving one), every leg entered again at its row's price, the piece out of leg
  k's row, the fee and the bond to the stater; given back where the reserve is called or its test fails, the stater's
  time written again as `t0 + 701`.
- **The whole (2.1), of several legs.** `KpfBiAnswerCloseLegsBehind` names the largest leg of a liquidation as
  `KpfBiAnswerClose` does (`kl`: the first row whose leg added the most to either side's notional, over the six rows a
  position may have); a close names none. A liquidation naming another leg, or none, is WRONG. Where a step of that leg
  could be applied, the answer refuses the whole (WRONG) where the rule holds at all the leg's units but one, `w1` at row
  `kl`'s price by the scale the row answer holds at 91..99: `mine - liq(w1) >= rate_up(w_s - w1, mmr + g) + e_s`, one
  rule with the one-leg answer's. It `require`s that the statement says no cut, so it answers no step either way.
- **Where a step could be applied** (departure 1). The answer of a liquidation of four legs at the most is shown the
  position's legs (`legs` and their fees' `mask`, two arguments after `ob`, as the apply is shown them), which must fold
  to the root, and reads each leg's market (its first 33 bytes, the reserve row's key): the refusal holds only where no
  two legs are of one market. Of five or six legs, or two legs of one market, a whole is RIGHT whatever a step's
  arithmetic says.
- **The model** (`either.rs`, `either_legs.rs`). `Either::end_named` (the leg an end names: the one leg, a liquidation's
  largest of several, a close's none), `steppable_legs` (`apt`), `step_least_leg` (the least cut of leg k; `step_least`
  is it of k 1); `ended_said` refuses a whole of several legs as the answer does, `ended_whole` is public (a test forges a
  whole from it); `ends_by` and `end_note` name the largest leg of a liquidation and leave it (`leave`, the head and
  units its row answer holds), and say where a step stands instead; `state_refusal` takes a step of several legs (`step_refusal_by`
  of one to six legs); `step_next` writes a step of several legs from `mark_next_legs_said`. In `either_legs.rs`:
  `legs_behind_one` (two to six legs, one side behind: what the scripts judge), `stepped_legs_by` (the step of leg k)
  and `stepped_at` (of one leg `stepped_by`, of several the largest leg's); `mark_applied_legs` writes a step's times.
- **The builders** (`either_build.rs`): `step_behind_at` (a price a leg, the largest leg), `step_legs_behind` (leg k);
  `answer_close_behind` shows the legs and their mask to the twin of several legs.
- **The tool.** `position liquidate` of a position of two to four legs behind a reserve states the step of its largest
  leg where one restores (`--leg K`: that leg's, refused where no step of it restores), saying the leg, the cut, the fee,
  what the reserve is paid and the stater's time; else the whole, naming its largest leg. `statement apply` applies a
  step with `KpfBiApplyWithdrawLegsBehind`; `statement answer` answers its end by `KpfBiAnswerWithdrawBehind`, a whole's
  by `KpfBiAnswerCloseLegsBehind` with the legs shown.
- **The loop and the Indexer** (`bwatch_either.rs`). The liquidation duty is due where the whole or a step of one leg or
  of several (`stepped_at`) is; it states it through `position liquidate`. The chain reader writes, from a step of several
  legs and from its apply's arguments (the kind at 7), the position the step writes (`step_next`: the side's time
  raised, the stater's `t0 + 701`), and given back; a mark of several legs as before. So `registry sync` rebuilds the
  position and the reserve after a step of several legs.

### Departures, and why

1. **The refusal is tested only where a step could be applied**, and the answer is shown the legs for that. Section 9.2
   says "WRONG where a step of its largest leg restores". The apply takes four legs at the most, each in a row of its
   own, and the 249 form does not join two legs of one market and one direction (`KpfBiNetBehind` sets off opposite
   legs alone): every position of several legs without the mark is of one market. Refused there, such a position below
   its line would be neither stepped nor liquidated, which section 9.1 names as what this build must not leave. So the
   answer reads the legs' markets, and the model and the tool (`steppable_legs`) the same.
2. **`KpfBiAnswerCloseLegsBehind` is 5,422 bytes, 1,883 more** (the design gave no figure for this build; the one-leg
   answer's change was +351). By trials (m): the loop over six rows that finds the largest leg, about +900 (the one-leg
   answer reads its one row); the legs folded and their markets compared, about +600; the refusal and the `require` of
   no cut, about +350. A first writing was 5,820; reading a row's 16 bytes once and keeping the three markets before a
   leg in a window of 99 bytes saved 398. Its deepest stack is 129 (124 before), 101 below the budget.
3. **The model judges five and six legs as the scripts do.** `KpfBiStateLegsBehind` and `KpfBiAnswerWithdrawBehind` read
   no reserve and take a mark or a step of up to six legs; only the apply holds four. Build LEGS's model judged two to
   four alone (`markable_legs`), so a loop would have disputed a statement of five legs that its answer finds right. The
   judgment (`mark_next_legs_said`, `step_next`, `mark_end_right_legs`, `step_end_right_at`) now takes two to six
   (`legs_behind_one`); the tool still states none of five or six (`markable_legs`), and the apply gives them back.
4. **The tool's step is of the largest leg**, the leg the whole names and the answer tests; `--leg K` states another,
   the stater's choice (2.1: "any leg"). A step of a smaller leg restores less often, and its least cut is larger.
5. **Kind 3's amount and least, as of one leg.** The fee is any amount, no least of the piece: a step is never refused
   for a small fee or piece, so a side below its line is always stepped or liquidated (build STEP's departures 3 and 4).

### Scripts (m)

Compiled bytes; the deepest stack by the compiler's own analysis (section 8's method: the entry padded with unused
`int` arguments until refused; it gives 123 and 124 on the scripts before) and at the engine.

| Script | Bytes before → after | Stack before → after, of 244 (compiler) | At the engine |
|---|---|---|---|
| `KpfBiStateLegsBehind` | 4,481 → 4,662 (+181) | 123 → 126 | 126 over `layout_legs`'s ticket's part; 124 over `layout_step_legs`'s steps |
| `KpfBiAnswerCloseLegsBehind` | 3,539 → 5,422 (+1,883) | 124 → 129 | 129 over `layout_step_legs`'s wholes |
| `KpfBiApplyWithdrawLegsBehind` | 14,611 (unchanged) | 195 (unchanged) | 190 where a step is applied |

The library's deepest stays `KpfBiApplyWithdrawLegsBehind`'s 195, 35 below the budget of 230.

Transactions (m, `layout_step_legs::sizes_stacks_and_masses_step_legs`): a step of four legs stated 7,370 bytes
(transient mass 29,480), applied 18,051 (72,204); the answer of a whole of three legs, its legs shown, 7,738 (30,952).
A mark of four legs stated is 7,374 bytes (7,193 before this build).

### Pins, old to new (m)

| What | Before (build STEP) | After | Where |
|---|---|---|---|
| The 249 manifest | `0126c5f1` | `c660a5e8` | `either_engine` |
| The default, 183 and 171 manifests | `d6c50ffd`, `e06b6494`, `c13cce4d` | unchanged | |
| The live library (56): first 28, all 56 | `13b504be`, `192fd2db` | `13b504be`, `35759af4` | `either_engine` |
| Its genesis at 11 KAS a copy; its registry | `da90ce08`; `e2fab461` | `b899bad6`; `e834e67b` | `either_engine` |
| Its size and storage mass, at 11 KAS and at the least copy of 6 KAS | 5,921 bytes, 236,342 and 433,291 grams | unchanged | `either_engine` |
| A library written before (119): first 93, all 119 | `b784ce45`, `2e4e4b4c` | `b784ce45`, `247860ab` | `either_engine` |
| Its genesis; its registry | `529234dd`; `4c35ee89` | `aa321644`; `2886a2af` (11,402 bytes, 465,419 grams, unchanged) | `either_engine` |
| `KpfBiStateLegsBehind`'s, `KpfBiAnswerCloseLegsBehind`'s bytes | 4,481, 3,539 | 4,662, 5,422 | `either_engine`, `layout_legs`, `layout_step_legs` |
| `KpfBiStateLegsBehind`'s deepest stack at the engine | 123 | 126 | `layout_legs` |
| Build STEP-LEGS's stacks and masses | | the tables above | `layout_step_legs` |

The genesis's size and storage mass do not move (its outputs hold the scripts' hashes), so the least copy stays 6 KAS.
`cargo run --release -q -p kpf-artifacts -- check`: "pinned artifacts match a fresh compile".

### Tests (section 9.2's line)

- `crates/kpf-protocol/tests/layout_step_legs.rs`, at the engine, 8 tests:
  - `steps_of_two_to_four_legs`: of 2, 3 and 4 legs of as many markets, B behind and A behind, a fee leg among them,
    the side in the position below its line after a move of 1.7 % against it: the step of the largest leg (the
    tool's) and of the last other leg whose step restores (`step_legs_behind`), each the least, its fee the liquidation
    rate of the piece, its end right; of three legs point 0 and every row answered RIGHT (the other verdict refused);
    applied: leg k cut, every leg entered at its row's price, leg k's row less the piece and every other row whole, the
    side's loss into the reserve, the reserve holding its floors, the fee and the bond to the side behind's key, the
    side's time `t0 + 2`, the stater's `t0 + 701`;
  - `the_least_and_its_neighbours`: of three legs, the step of leg 2 by u RIGHT, by u + 1, u - 1 and with the fee a
    sompi off WRONG, each stated as `KpfBiStateLegsBehind` takes it;
  - `a_whole_of_several_legs`: at 2 % the whole WRONG (the model refuses it and states the step), at 8 % RIGHT, naming
    leg 3 WRONG; the edge at 256 basis points of the move, the whole WRONG at 255 and RIGHT at 256; a liquidation naming
    no leg and cutting nothing refused by the statement;
  - `no_step_could_be_applied`: two legs of one market and five legs, where a step's arithmetic restores: the tool
    refuses the step and states the whole, answered RIGHT; the same two legs in two markets WRONG; the legs shown with
    their mask a bit off refused by the answer;
  - `the_answers_keep_to_their_kinds`: the close answer refuses a step of several legs, either verdict; the tool
    answers no whole by the withdrawal answer;
  - `given_back_where_the_reserve_is_called`: the step stood and given back, the reserve as it was, the stater's time
    `t0 + 701`, the side's as it was, the bond back;
  - `random_books_step_or_end`: 3,000 random books of 2 to 4 legs, cells a and b, fee legs, margins 3 to 12 % of the
    notional, each leg moved 0 to 15 % against the side: 466 above the line, 378 steps (each the least of the largest
    leg, the whole refused, its end right; all 378 applied, every reserve holding its floors), 2,156 wholes (each naming
    the largest leg, no step restoring); ten stated and applied at the engine, the script's outputs the model's;
  - `sizes_stacks_and_masses_step_legs`: the pins above.
- `crates/kpf-cli/tests/parts_behind_cli.rs::a_step_of_two_markets_and_the_indexer`: B behind R in two markets, A in
  the position, merged; at 7.50 and 21.60 `position liquidate` by B's key states the step of the largest leg (`--leg K`
  the other, a leg not there refused); `statement apply` with `KpfBiApplyWithdrawLegsBehind` (the leg cut by the least,
  A's 33 KAS loss into R, R's row of that market less the piece, B's time `t0 + 701`); at 6.00 the whole, naming its
  largest leg; `registry sync` reading the step and its apply from a chain writes that position and that reserve.
- Turned: `layout_legs` (the statement's bytes and stack), `either_engine` (the pins above), and at the command line
  `either_watch_cli::the_loop_liquidates_at_a_price_a_market`: A's loop, which liquidated B's position of two markets
  whole at 12.9844 and 19.976, now states the step of its largest leg there (a cut of the first market's leg brings B
  to its floor), through `position liquidate`.
- `CARGO_BUILD_JOBS=2 cargo test --jobs 2 -p kpf-protocol --test layout_step_legs` and
  `CARGO_BUILD_JOBS=2 cargo test --jobs 2 -p kpf-cli --test parts_behind_cli`.
- **The default run** (`cargo test --release --workspace --no-fail-fast`): 165 `test result` lines, 1,289 passed and 1
  failed, 0 ignored; the one was `either_watch_cli::the_loop_liquidates_at_a_price_a_market`, which still asked the
  whole where the step now stands (turned above). `either_watch_cli` run again after it was turned: 9 passed, 0 failed.
  With it, **1,290 passed, 0 failed** (STEP's 1,281, `layout_step_legs`'s eight and the CLI test). `cargo run --release
  -q -p kpf-artifacts -- check`: "pinned artifacts match a fresh compile". `python tools/check-words.py`: 0. `python
  tools/check-sil-comments.py`: 18 scripts with errors (19 before; `KpfBiAnswerCloseLegsBehind`'s review id gone).

### What is not built

- Several legs with both sides behind (cell c) have no liquidation (a side behind is never liquidated); five or six
  legs, or two legs of one market, behind a reserve are liquidated whole, or netted first (decision 5).
- The loop's job settle of a fee leg in a position of several legs (build LEGS, departure 9).
- No node was used: nothing of this was sent to testnet-10 (run W3), where the step's apply of four legs, 18,051 bytes,
  is first relayed or not.
