# KpfBiAnswerWithdraw

Design: `docs/DESIGN-BILATERAL-STEP2.md`, 2.2, 2.6 and 5, and its section 10, which holds; as built: its section 11.
The family: `docs/spec/scripts/KpfStmtDisputePoint.md`. Of the build with the feature `bilateral` alone.

The answer of the point 0 (the end) of a withdrawal (kind 2) on a bilateral position. `KpfStmtAnswerWithdraw`'s twin for a moving part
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

**A step (docs/DESIGN-LAYOUT-W3.md, 2).** Told `kind` 3, the answer takes only a liquidation that names no leg and
cuts one. It is right where the stater is the other side's key, the side is below its line on the whole (as
`KpfBiAnswerClose` counts it), u is the least that leaves the side at its maintenance and tolerance of what stays after
the fee and u - 1 is not (two floors and two fees), the amount is the fee (the liquidation rate of the piece, FEE_MIN
0.0196 KAS at the least, the whole's fee at the most), and `outs` is the position after (the stater's time t0 + 701)
with one entry of the fee and the stater's margin on the cut, or none below 0.1 KAS (the fee then in its margin). The
stater's own line is not asked.

## What the script is, and its entries

The script answers the point 0 of a withdrawal (kind 2) on a bilateral position, the end of the trace. The end is right
when the position has a leg a row and holds its pot, the last row's chain is its legs', the stater is the side's key (or,
of a part, another key's through the side's ticket, the amount then its fee), the amount is a payment, no margin falls
below zero, the side keeps its floor, neither side is below its maintenance less the tolerance (not the other side, which
the stater liquidates instead, nor the side, which is the other side's to liquidate), and `outs` is exactly the position
after the withdrawal and the amount to the stater.

**A part** (`docs/DESIGN-LAYOUT-W3.md`, 3.1) cuts leg k by u units, the cut written in row k's second chain. The side's
floor is of the notional that stays, N - wu, where wu is the piece, u at row k's price. Each counter margin is scaled to
(N - wu) / N rounded up, and the amount may be nothing. The other side's margin is scaled the same, and the rest is paid
to its key where it is a payment (review IR19-2).

**A leg out** (`docs/DESIGN-LEG-OUT.md`) names leg k at 16..24 of a trace of two rows or more, its units B's in the leg
(below nothing where A is long), and takes it out whole. It is answered as a part whose piece is the whole leg: u the
size of the units said, k from 16..24 (`100..108 x (1 - o) + skip`), both lines held (WRONG where the other side stands
below its line on the whole, or the stater below its own), the floor on what stays, the asks and the other side's margin
scaled and `f` paid as a part's; the count of the position after is the bound one's less one. A leg named of a trace of
one row, beyond the rows or below nothing, or with no units said, is WRONG; a trace found wrong before the piece reads
no piece (`u` is then nothing), so that such an end is answered WRONG whatever its 100..116 say (review IR23-1: a leg
beyond the rows made `k` the stater's pick, and an end that read it could not be answered). 3,972 bytes compiled (3,858
before the leg out, 3,948 before review IR23-1, 3,964 before review IR25-1); the deepest stack by the compiler's count
125 of 244, as before.

**Where no verdict answers the end** (review IR24-1). The end computes the piece at `u - 1` beside the one at `u`, from
the scale and the cut said; a scale or a cut a stater lies past 64 bits there (a scale of 10^18 and a cut of 10^18 at
any price above 9 base units) failed the end for both verdicts, so that its dispute lapsed. `KpfBiState` now holds the
scale said to 1 to `SCALE_MAX` and the cut to above nothing, and the piece at `u - 1` then stays within 64 bits. Numbers
of a forged row past 64 bits (a notional, what a side keeps whole, a price) in a trace of the position's own chain can
still fail the end; such a statement is wrong at a row the position's chain opens, and is answered WRONG there, on a
dispute of point 0 too (`KpfStmtAnswerRow` answers a point other than the one disputed where it is WRONG): the model
names that row (`Bilateral::end_judged` has no verdict, `wrong_point_band` names the first wrong row), and the loop
disputes and answers it.

**A trace not the position's** (review IR25-1). The last row is read only where its chain is the position's root, and
is zeros otherwise; the piece is read only of a trace found right so far (`u` times `ok`). So no number of a trace whose
last row carries another chain (a row made of a leg of the stater's own, which the stater alone opens) is read, and its
end is answered WRONG whatever it says: a withdrawal whose made-up last row keeps 2^63 - 1 whole failed the floor's sum
for both verdicts before. The amount stays read: `KpfBiState` holds it beside the margins (a withdrawal's a payment, a
step's within `am + bm` less a note's least, its gain apart), so that the margins less it stay within 64 bits.

**A step** (`docs/DESIGN-LAYOUT-W3.md`, 2; its rule in `docs/spec/forms.md`) is a liquidation that names no leg and cuts
one, stated by the other side's key. It is right where the side is below its line, u is the least that leaves it at its
floor after the fee, and `outs` is the position after and one entry to the stater.

**Entries.**

- `answer(who, ageb, slotLen, terms, root, moving, kind, t0, said, outs, bond, stater, disputePeriod, maxDelay, held,
  dkey, point, at, rkey, verdict)`. Anyone, and nobody signs. `at` is the point answered, and it is 0. `root` is the root
  of the legs, 32 bytes: no statement shows a leg. `kind` is the statement's: 2, or 3 of a step alone. The verdict is 1
  where the end is right and 0 where it is wrong. The dispute ends as the script's `ends` says.
- `release(l, k)`. The copy lets go of what gathered in it, beside `KpfFeeSweep`.

**State.** A change with a point disputed (`KpfStmtDisputePoint`). The position it binds has the stater's time written
(`KpfBiState`), and the end carries it. Layouts: `docs/spec/forms.md`.
