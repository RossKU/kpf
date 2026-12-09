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

**Not read**: the counter margins and the births (2.6; the births replaced the prices promised: docs/DESIGN-LAYOUT-W3.md, "As built, build BIRTH"); the side cooldown (checked and written when stated:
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

**The whole refused where a step restores (docs/DESIGN-LAYOUT-W3.md, 2.1; R6 by its letter).** A leg's worth is what
its row added to either side's worth, the greater of the two; `wl` the largest, over the first six rows, and `kl` the
first row that adds it. The answer of a liquidation is shown that leg and the chain before it (`lk`), opened against
row `kl`'s chain. Where the whole's fee is above FEE_MIN (0.0196 KAS) and a step of n - 1 of the leg's n units at its
row's price would leave the side at its maintenance and tolerance of what stays after that step's fee, the whole is
wrong: the stater steps. The fee of a whole that stands is the liquidation rate of the summed worth, the side's due at
the most (R6's fee of the largest leg is retired).

**No step.** A liquidation that names no leg and says a cut is a step, which `KpfBiAnswerWithdraw` answers: this
script answers it neither way. A close that says a cut is wrong, so that its point 0 is answered.

3,298 bytes compiled (2,412 before; the loop of six over the rows is about 730 of them). The most stack a run asked:
122 of 244.
