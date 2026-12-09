# KpfBiAnswerWithdraw

Design: `docs/DESIGN-BILATERAL-STEP2.md`, 2.2, 2.6 and 5, and its section 10, which holds; as built: its section 11.
The family: `docs/spec/scripts/KpfStmtDisputePoint.md`. Of the build with the feature `bilateral` alone.

The answer of the point 0 (the end) of a withdrawal (kind 2), or of a step (kind 3 with a cut, below), on a bilateral position. `KpfStmtAnswerWithdraw`'s twin for a moving part
of 183 bytes, taken by its type, and shown the position as the statement binds it (the stater's side cooldown written).

**Right** when the trace has a row, leaves no leg out, and its last row's chain is the position's legs'; neither
side's worth is below zero; the position has one leg (its count, at 157, is 1) and holds its pot (`held`, what its
output held when it was stated, is at least the two margins: 2.7); the stater is the side's key; the amount is a
payment, 0.1 KAS at the least (review U1: a withdrawal of nothing is wrong); no margin is below zero once the amount is
out; the side keeps its withdrawal floor; and `outs` is exactly the position with the margins moved and the entry at the price
stated, the rest of the bound position carried as it is (the two counter margins, the two prices, the count, the two
side cooldowns), holding `held` less the amount, and the amount to the stater.

**The withdrawal floor** of side X: the maintenance of the worth X is asked it of, at the maintenance rate and the tolerance
g, rounded up (and what options X holds were counted at); or the counter margin the other side asked of X (B's ask at 130
for A, A's at 121 for B) where that is more; no more than all X is due. A withdrawal at the edge of the tolerance moves at
most the tolerance of the worth into X's margin, and X keeps that much beyond the maintenance (2.6).

**The side cooldown** is not read here: it is checked and written when the withdrawal is stated (`KpfBiState`), into the position
this script is shown, and the position written carries it. The paper's first draft had the end twin check `t0`
against the side cooldown and the cooldown written; under review U2 the position shown already has it, and a check of
`t0 + 2 (max delay + 2 periods)` here would read the max delay of a statement that stands again (above its mark) and
answer a right withdrawal wrong at its second dispute. Departure recorded in the paper's section 11.

**Ends** as `KpfStmtAnswerWithdraw` (right: the statement stands again, a quarter of the disputer's bond each to the stater
and to who answered, half where a quarter is below 0.1 KAS; wrong: the position as bound again, the disputer's bond
back, half of the stater's to who answered).

**Sizes.** 1,979 bytes compiled (estimate 2,150). An answer is 3,582 bytes, of storage mass 24,016. 19 arguments;
the most a run asked of the stack was 112 of 244.

## Several legs (docs/DESIGN-STEP2-LEGS.md 3.4 and its last section)

**The count against the rows**: the position's count less its mark (`count % 1000`) is the number of rows; it was
held to 1.

**A withdrawal that leaves the other side to be liquidated is wrong** (STEP2 16, carried here): the other side's due at the
prices stated (the pot less the withdrawing side's due, which a withdrawal does not move) below its maintenance at the rate less the
tolerance, rounded up, with what it keeps whole less what the pot (where it is A) or A's margin (where it is B)
could not pay it: the liquidation's own test (`KpfBiAnswerClose`). The withdrawing side liquidates it instead. `position withdraw` refuses such a withdrawal.

2,189 bytes compiled (1,979 before). The most stack a run asked: 116 of 244.

## A part (docs/DESIGN-PORTS-LIVE.md, 3.3 and "As built, parts on the 183 form (P1)")

**The leg shown.** `root` is the root of the legs (32 bytes) or, of a part, the position's one leg (111 bytes), whose
chain from 32 zero bytes is the root. `KpfBiState` states a part only of such a position and only with 0 < u < n, so
both are asked here, not answered.

**The floor on what stays**: the maintenance and the tolerance of the n - u units at the last row's price (held to the
leg's limit: a price above it is answered wrong at its row, and the floor's arithmetic stays within 64 bits), rounded
up, with what the side keeps whole; or the counter margin the other side asked of the side scaled to `(n - u) / n`
rounded up, where that is more; no more than the side's due.

**The other side** is not left below its line on the whole leg at the price stated, as a withdrawal is held (not on
what stays: a lied part is so held to the gain at the other side's line, docs/DESIGN-PORTS-LIVE.md, 3.4).

**The outputs**: the position with the cut leg's chain and both counter margins scaled, and the amount to the stater
where it is something (a part may take nothing out).

**Sizes.** 2,820 bytes compiled (2,273 before). The most stack a run asked: 120 of 244 (`auditP1_part.rs`).

## The stater not below its own line (review IR16-1; docs/DESIGN-PORTS-LIVE.md, "As built, the corrections of review IR16")

**A withdrawal whose stater stands below its own line is wrong**: the stater's due at the prices stated below its
maintenance of the whole leg's notional at the rate less the tolerance, rounded up, with what it keeps whole less what
the pot (where it is A) or A's margin (where it is B) could not pay it: the liquidation's own test of that side
(`KpfBiAnswerClose`), the mirror of the other side's. Such a side is the other side's to liquidate. A plain withdrawal
of it was wrong already (its floor, held to its due, asks a payment it does not have); a part, which may take nothing
out, was not: with nothing out, `due - 0 < floor` is never true once the floor is held to the due, so a side below its
line cut itself out of its liquidation and held the position from it with a right statement. What could not be paid it
is `0 - pot - cut`, `cut` the other side's; the two tests share one `if` (a variable reassigned inside an `if` costs
the bindings above it: two `if`s were 59 bytes more). `position withdraw` and `position exit --units` refuse it before
anything is signed.

**Sizes.** 2,894 bytes compiled (2,820 before; +74, of which the clamp of what it keeps whole is 35). The most stack a
run asked: 121 of 244 (`auditP1_part.rs`, `auditIR16_part.rs`; 120 before).

## The corrections of review IR19 (docs/DESIGN-PORTS-LIVE.md, "As built, the corrections of review IR19")

**The outputs of a part** have the other side's margin scaled as `KpfBiState` scales it, and its rest `f` to its key,
the last entry, where it is 0.1 KAS or more and the position keeps a note's least (review IR19-2). `f` is computed in the
cut's block from the margins after the row's gain, the position's least taken against the pot less the amount.

**Sizes.** 3,094 bytes compiled (2,894 before). The most stack a run asked: 122 (121 before) of 244.

## A step (docs/DESIGN-LAYOUT-W3.md, 2 and 2.3; "As built, build STEP")

**The kind.** The entry takes `kind` after `moving` (as `KpfBiAnswerClose` does), 2 or 3, and hashes it into the change.
Kind 3 is taken only where `said` names no leg and says units at 108..116: a step, a liquidation that cuts. A liquidation
that cuts nothing ends the position and is `KpfBiAnswerClose`'s; it is `require`d away here.

**Right** of a step where, beside what every end of this answer asks (a row a leg, the root, the count, the pot): the
stater is the other side's key; the side is below its line on the whole at the prices stated (the liquidation's own
test); the amount is the liquidation rate of the piece's notional `wu` (u units of leg k at row k's price by the scale
said, rounded down), rounded down; at u the side's due less that fee stands at its floor on what stays,
`rate_up(w_side - wu, mmr + g)` with what it keeps whole (as a liquidation counts it), and at u - 1 it does not, so that
u is the least; neither counter margin counts; no margin falls below zero.

**The outputs of a step**: the position with A's gain moved, the fee out of the side's margin, both counter margins and
the stater's margin scaled to `(nt - wu) / nt` rounded up (its rest `f`, with no least of its own), the side's time
raised (D) and the stater's `t0`, the max delay, a dispute period and one, made odd (the position's own max delay and
period: a statement that stands again carries a max delay above its mark); then the fee and `f` in one entry to the
stater where they make a payment, else both stay in the stater's margin and nothing is paid.

**Sizes.** 3,872 bytes compiled (2,946 before build STEP). The deepest stack by the compiler's analysis: 124 (122 before)
of 244.
