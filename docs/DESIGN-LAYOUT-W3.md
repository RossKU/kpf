# Design: one layout before run W3 (9 December 2026)

Status: a design on paper by one protocol designer, at branch `par/alayout` from `3272b24`. No `.sil` script, Rust source,
artifact or pin of the repository changed. To measure stacks, trial scripts were compiled in a scratch copy outside the
repository and not kept (section 8 says how to rebuild them). `docs/PRINCIPLES.md` holds over this page. Build BIRTH
(item 4's writers) is built since: "As built, build BIRTH", at the end.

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
5. **The sort** (`KpfBiOut`, not built) will copy too. R takes X's birth (and time) from P and Y's from Q; Q', where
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
- **The sort's out** (`docs/DESIGN-SORT-LIVE.md`, 12.2, `KpfBiOut`, not built) copies, as rule 5 says: R takes X's 9
  bytes from P and Y's from Q; Q', where `u < n_Q`, takes Q's 18. Its build adds these to 12.2's list of what R and Q'
  write, and to its tests a byte off of each, refused. X's and Y's tickets then follow R; Y's of Q follow both R and Q'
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
