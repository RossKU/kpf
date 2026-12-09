# KpfBiAnswerClose

Design: `docs/DESIGN-BILATERAL-STEP2.md`, 2.2, 2.6, 2.7 and 5, and its section 10, which holds; as built: its
section 11. The family: `docs/spec/scripts/KpfStmtDisputePoint.md`. Of the build with the feature `bilateral` alone.

The answer of the point 0 of a statement that ends a bilateral position: a liquidation (kind 3) or a close (kind 4).
`KpfStmtAnswerClose`'s twin for a moving part of 183 bytes, taken by its type, shown the position as the statement binds
it. The one futures leg closes at the price stated and the position ends.

**Right** when the trace has a row whose chain is the position's legs'; neither side's worth is below zero; the
position has one leg (count 1) and the leg named is that one (1); it holds its pot (2.7); the stater is the side's
key for a close and the OTHER side's key for a liquidation (review U2, iii); the side is A or B; and:

- a liquidation: the side is below its maintenance counted the tolerance less, at the prices stated. The fee is the
  liquidation rate of the leg's worth, or all the side has where that is less, and it is taken from the side.
- a close: the side stands at its maintenance counted the tolerance more, or the other side below its own
  counted the tolerance less (the 138 form's rule; the band between is the dead band of 2.6).
- the amount said is the fee (none for a close).
- `outs` is exactly the payments of the end, in this order: A's due, B's due, the fee to the stater, each where
  it is 0.1 KAS or more. A side's due below 0.1 KAS is first added to the other side's (review U4); a fee below it
  is paid to no output. No entry is the position: kinds 3 and 4 take a first flag of 1 (review U3).

**What no entry pays** of the pot (a fee below 0.1 KAS, two oracle fees together below it) and what the position holds
beyond its pot are whoever applies the statement's: `KpfStmtApply` holds no output for them, and the one who
funds the application has them in its change (2.7).

**Not read**: the counter margins and the birth (2.6; it is carried as bytes); the side cooldown (checked and written when stated:
`KpfBiState`). The reserve-backed position's `asked` (what a reserve is asked to pay beyond the pot) is not computed: no
reserve stands behind a bilateral position, and what the pot cannot pay a side is nobody's to pay (decision 5).

**Ends** as `KpfStmtAnswerClose`.

**Sizes.** 2,412 bytes compiled (estimate 2,700). An answer is 4,016 bytes, of storage mass 24,016. 20 arguments;
the most a run asked of the stack was 118 of 244. An end applied with three payments and a bond is 2,749 bytes, of
storage mass 37,216; at the least (three payments of 0.1 KAS and a bond of 0.2 KAS) 353,763 of a block's 500,000:
one such end a block (review U4).

## Several legs (docs/DESIGN-STEP2-LEGS.md 3.4, 3.5 and its last section)

**An end of the whole.** The count less its mark is the number of rows; the leg named is 1 where the position has
one leg and 0, every leg, where it has several (no leg leaves alone in this step). The fee's base is the greater of
the two sides' worth in the last row (it read the first row: the same of one leg).

## A step instead (docs/DESIGN-LAYOUT-W3.md, 2; "As built, build STEP")

**A liquidation names the largest leg.** A leg's worth is what its row added to either side's worth, the greater of the
two; the first row of the largest, over the first six rows, is `kl`. A liquidation names it at `said`'s 16..24, so
that its row answer holds the leg's scale at 91..99 and its units at 108..116 (B's, below nothing where A is long). A
close names the one leg where there is one and 0 where there are more, as before. A liquidation naming another leg, or
none, is answered WRONG.

**The whole is WRONG where a step of that leg restores.** With `v` all the leg's units but one and `w1` their notional at
row `kl`'s price (rounded down, as `quoteAt`), the liquidation is wrong where the side's due less the liquidation rate of
`w1` stands at or above the maintenance and the tolerance of its notional less `w1`, rounded up, with what it keeps
whole (as a liquidation counts it). A scale said of nothing or less is wrong. The fee of the whole is the liquidation
rate of the greater of the two sides' notional, at most the side's due (R6's fee of the largest leg is gone: the
refusal took its place).

**A step is not answered here.** A statement that names no leg and says units at 108..116 is a step, which
`KpfBiAnswerWithdraw` answers: `require`d, so that neither verdict of this answer is taken on it.

3,872 bytes compiled (3,505 before build STEP). The deepest stack, by the compiler's analysis: 121 of 244 (as before).
