# KpfTStepEnd2

Design: `docs/DESIGN-BILATERAL-STEP2.md`, 2.2, 2.6 and 5, and its section 10, which holds; as built: its section 11.
The family: `docs/spec/scripts/KpfTPoint.md`. Of the build with the feature `two` alone.

The answer of the point 0 (the end) of a take (kind 2) on an account of two. `KpfTStepEnd`'s twin for a moving part
of 183 bytes, taken by its type, and shown the account as the statement binds it (the taker's time written).

**Right** when the trace has a row, leaves no leg out, and its last row's chain is the account's legs'; neither
side's worth is below zero; the account has one leg (its count, at 157, is 1) and holds its pot (`held`, what its
output held when it was stated, is at least the two margins: 2.7); the claimer is the side's key; the amount is a
payment, 0.1 KAS at the least (review U1: a take of nothing is wrong); no margin is below zero once the amount is
out; the side keeps its floor; and `outs` is exactly the account with the margins moved and the entry at the price
stated, the rest of the bound account carried as it is (the two cushions, the two prices, the count, the two
times), holding `held` less the amount, and the amount to the claimer.

**The floor** of side X: the maintenance of the worth X is asked it of, at the maintenance rate and the tolerance
g, rounded up (and what options X holds were counted at); or the cushion the other side asked of X (B's ask at 130
for A, A's at 121 for B) where that is more; no more than all X is due. A take at the edge of the tolerance moves at
most the tolerance of the worth into X's margin, and X keeps that much beyond the maintenance (2.6).

**The time** is not read here: it is checked and written when the take is stated (`KpfTChange2`), into the account
this script is shown, and the account written carries it. The paper's first draft had the end twin check `t0`
against the side's time and the time written; under review U2 the account shown already has it, and a check of
`t0 + 2 (lateness + 2 periods)` here would read the lateness of a statement that stands again (above its mark) and
answer a right take wrong at its second dispute. Departure recorded in the paper's section 11.

**Ends** as `KpfTStepEnd` (right: the statement stands again, a quarter of the disputer's bond each to the claimer
and to who answered, half where a quarter is below 0.1 KAS; wrong: the account as bound again, the disputer's bond
back, half of the claimer's to who answered).

**Sizes.** 1,979 bytes compiled (estimate 2,150). An answer is 3,582 bytes, of storage mass 24,016. 19 arguments;
the most a run asked of the stack was 112 of 244.

## Several legs (docs/DESIGN-STEP2-LEGS.md 3.4 and its last section)

**The count against the rows**: the account's count less its mark (`count % 1000`) is the number of rows; it was
held to 1.

**A take that leaves the other side to be stepped is wrong** (STEP2 16, carried here): the other side's due at the
prices stated (the pot less the taker's due, which a take does not move) below its maintenance at the rate less the
tolerance, rounded up, with what it keeps whole less what the pot (where it is A) or A's margin (where it is B)
could not pay it: the step's own test (`KpfTStepLiq2`). The taker steps it instead. `two-take` refuses such a take.

2,189 bytes compiled (1,979 before). The most stack a run asked: 116 of 244.
