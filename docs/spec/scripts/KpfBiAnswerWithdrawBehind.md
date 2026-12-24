# KpfBiAnswerWithdrawBehind

Design: `docs/DESIGN-MARK-LIVE.md`, 3.4 and 3.8; of a part, `docs/DESIGN-PORTS-LIVE.md`, 3.3 and "As built, parts on the
249 form (P2)"; of a step, `docs/DESIGN-LAYOUT-W3.md`, 2. Layouts: `docs/spec/forms.md` ("A position with a switch a
side"). The close of the same form is `KpfBiAnswerCloseBehind` (`docs/spec/scripts/KpfBiAnswerCloseBehind.md`).

## What the script is, and its entries

The script answers the point 0 of a mark (kind 2, a withdrawal of the whole) on a position of 249 bytes, one side in
the position and the other behind its reserve, or both behind their own reserves. Where both are behind, the side said
is behind, takes nothing out, and nothing moves in the position: the apply moves the gain between the reserves.

The end is right when the position has its legs, a row each, with a holding fee or without (of several legs, its fixed
part with the mark of several legs), and holds its margins and a least; the last row's chain is its legs'; the stater is
the side's key (or, of a part, another key's through the side's ticket, `docs/DESIGN-LAYOUT-W3.md`, 4); the amount is
nothing or a payment (nothing for a side behind but its ticket's fee, which the statement holds out of the ticket's coins, and nothing
only of a side that won at least the least gain); no margin falls below zero; a stater in the position keeps its floor;
the side in the position is not left to be liquidated where the side behind states; a stater in the position is not
below its own line; and `outs` is exactly the position after the mark (flag 3).

**A part** (a mark that cuts leg k by u units, `docs/DESIGN-LAYOUT-W3.md`, 3.1) has the cut written in row k's second
chain. The stater's floor is of the notional that stays, the counter margins are scaled by it, and the part may take
nothing out whatever the gain. Where the side said is behind, the side in the position has its margin scaled the same,
and the rest is paid to its key where it is a payment.

**A leg out** (`docs/DESIGN-LEG-OUT.md`) is a mark that names leg k at 16..24 (`ko`, 1 to the rows, of two rows or more) and
takes it out whole: answered as a part whose piece is all of the leg's units (the size of B's units said), the count of
the position after one less, and its fixed part's mark of several legs (`i9(34)`) only where two legs or more are left.
4,535 bytes compiled (4,322 before the leg out, 4,512 before review IR25-1); the deepest stack by the compiler's count
121 (120 before the leg out) of 244.

**Where no verdict answers the end** (review IR24-1), as `KpfBiAnswerWithdraw`'s: the piece at `u - 1` of a scale or a
cut said past 64 bits failed the end for both verdicts; `KpfBiStateBehind` and `KpfBiStateLegsBehind` now refuse such a
scale and cut, and a statement whose forged row of the position's own chain passes 64 bits is answered WRONG at that
row (`Either::end_judged`, `wrong_point_band`).

**A trace not the position's** (review IR25-1, and IR24-2's note). The last row is read only where its chain is the
position's root, in a block of its own, and is zeros otherwise; the piece (`u` times `ok`, as the 183 end) and the
amount the side in the position pays (`pa`, the amount times `ok`) are read only of a trace found right so far. The
state scripts hold a step's amount only beside the row's gain (`mo = margin + gain - amount`, not below nothing), so
that the row read as zeros asks the amount read so too: a step whose made-up row says a gain of -(2^63 - 2) and the
amount the same is taken, and its end would fail at the margin less the amount. So no number of a trace whose last row
carries another chain is read, and its end is answered WRONG whatever it says.

**A step** (`docs/DESIGN-LAYOUT-W3.md`, 2) is a liquidation (kind 3) that names no leg and cuts it, of the side in the
position by the key of the side behind, one side behind (cells a and b). It is right where that side is below its line
on the whole, u is the least that leaves it at its floor on what stays after the fee (u - 1 not), the fee (its amount)
is the liquidation rate of the piece, `FEE_MIN` at the least and the whole's fee at the most, and `outs` is the position
after (flag 3), the fee out of the side's margin and the stater's time at t0, the max delay, a dispute period and one,
made odd.

**Entries.**

- `answer(who, ageb, slotLen, terms, root, moving, kind, t0, said, outs, bond, stater, disputePeriod, maxDelay, held,
  dkey, point, at, rkey, verdict)`. Anyone, and nobody signs. `at` is the point answered, and it is 0. `kind` is the
  statement's: 2, or 3 of a step alone. `root` is the root of the legs: no statement shows a leg. The verdict is 1
  where the end is right and 0 where it is wrong. The dispute ends as the script's `ends` says.
- `release(l, k)`. The copy lets go of what gathered in it, beside `KpfFeeSweep`.

**State.** A change with a point disputed (`KpfStmtDisputePoint`). The position it binds has the stater's time written
(`KpfBiStateBehind`). Layouts: `docs/spec/forms.md`.
