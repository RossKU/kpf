# Review A24A: the life of a statement, on every form (24 December 2026)

**Scope.** The library at `1566af1e`: `KpfStmtDisputePoint`, `KpfStmtAnswerRow`, `KpfStmtApply`, `KpfStmtVoid`,
`KpfStmtHold`, the `KpfBiState*` that write statements, the `KpfBiAnswer*` that answer them, `KpfBiRiskOption`,
`KpfPriceNote`, `KpfPriceWrite`, `KpfPriceCite`. Attacked as each side of a position, a stranger, a disputer and an
answerer. No script and no tool code is changed. Tests: `crates/kpf-protocol/tests/auditA24A_statements.rs`, at the
script engine, on the 183 form and the 249 form.

**Closed the same day** (`docs/DESIGN-STAKE-CAP.md`, "As built, after review A24A", decisions 352 to 359, a new library; A24A-3, a
point nobody can answer, was found after this review, 360 to 363 there):
what follows is the library at `1566af1e`, and its tests showed the holes; under the same file they now show them closed.
The fix differs from the one proposed below in one thing: an age alone leaves the lie standing wherever no price of its
time is had within that age, so an unanswered price is disputed once more.

## Verdict

**A lie can be made final in about a second, on every form.** Since decision 215 a statement that stands again is
disputed by nobody. A stater disputes a right point of its own lie as it lands, answers that point RIGHT in the next
block, and the lie is out of everybody's reach: a dispute period later it is applied (A24A-1, critical). By the same
steps a stater freezes a true statement with a bond that comes back to it, and holds the position for thirty days, and
again (A24A-2, high).

| # | Severity | Who, with what keys | It costs them | The loss | Shown |
|---|---|---|---|---|---|
| **A24A-1** | **critical** | either side, by its own key; with an exit note on the position, any key at all | 2.9 KAS on a position of 20 KAS a side (0.725 of one bond and the fees) | the other side's whole margin (19.5 of 20 KAS), or what the note asks of its reserve | engine, 3 tests |
| **A24A-2** | **high** | either side, by its own key | 2.9 KAS once, then fees alone | the other side's margin and gain held for thirty days a round, with no end; no liquidation meanwhile | engine, 1 test |

## A24A-1 (critical): a stater shields its own lie at once, and nobody can dispute it any more

**The path.** All of it by the stater's own keys, both margins in the position (the numbers are the test's):

1. A, long 10 at 10 with 20 KAS against B's 20, states a close at 11.95 while the price is 10. It lands at `t0 + 10`.
2. A disputes point 1 of it (row 1) with its own coin, `t0 + 12`. The row is right by arithmetic at whatever price is
   stated: only point 2 is about the price.
3. A answers point 1 RIGHT with `KpfStmtAnswerRow`, `t0 + 14`. No answer has a least age: every one asks
   `int(ageb) >= 0`.
4. The statement stands again. `KpfStmtDisputePoint.dispute` refuses it (`require(maxDelay < LATE_AGAIN)`, decision
   215), `KpfStmtVoid` too (its max delay is the mark's), and an answer WRONG needs an open dispute.
5. `KpfStmtApply` applies it a dispute period later: B keeps 0.5 of its 20 KAS.

**What it costs.** One dispute's bond of 4 KAS, less the 0.1 KAS its own answer is paid and the quarter the apply gives
back: 2.9 KAS, for 19.5. Where somebody else's dispute lands first the lie may be answered WRONG, and the stater loses its
bond. But the stater sends its dispute as soon as its own statement lands, before a watch that reads the chain in rounds
has seen it.

**Every form.** The dispute and `KpfStmtAnswerRow` take the position's hash alone, and the other answers ask no age
either:

- A liquidation of a side that stands: B states 8, and A keeps nothing of its 20 KAS (test).
- A side behind a reserve: at 11.9 the note asks the reserve 19 KAS for a bond of 3.8 (test: the note is written; its
  payment by the reserve is by reading). With the reserve shown the ask goes up to what the reserve holds, the bond a
  fifth of it (by reading), so the loss is not bounded by the pot.
- A close through an exit note is stated by any key, and its trigger is read at the price stated. So a stranger fires
  another's ticket at a false price and shields it, for the note's fee and the counterparty's gain (by reading). So
  does anyone who closes a called reserve's side (by reading).
- Options and tokens: the same three scripts (by reading).

**What the papers say.** The shield is known, and accepted with a remedy that is not there. `DESIGN-STAKE-CAP.md` 1.2,
5.1 and 5.9 (vi) say that the shield's answer lands "just before the last time to dispute anyway", and that the other
side answers the price WRONG while the shield's dispute is open. The stater chooses when that dispute closes: here it is
open for two DAA. The committee's note of the statement's time takes 38 to 69 s (`RESEARCH-COMMITTEE-ONCHAIN.md`). Before
decision 215 a shield answered at once could be disputed again until `t0 + maxDelay + period`: that was the defence, and
215 took it away. It is `ARCHITECTURE.md` Q1 again ("one right answer makes it final"). A freeze by the other side only
delays the lie for thirty days: the committee signed nothing false, so no record ever voids it, and F goes to the liar.

**The smallest fix that holds.** A RIGHT answer waits until others could have answered WRONG. In the 24 answers that
write a statement standing again: `if (verdict == 1) { require(int(ageb) >= RIGHT_AGE); }`, with `RIGHT_AGE` 900 DAA (90
s, above the 69 s a note takes); and `lapse` waits `P_PRICE` for every point, not for a price point alone, or a row's
dispute would lapse at 600 before it could be answered. About 10 bytes an answer (240 in all, by estimate) and some 20
fewer in `KpfStmtDisputePoint`. The wait has to be in every answer, the price's too: a true price is as good a shield for
a false end. It costs an honest statement that is disputed up to 90 s more. The latest lapse stays `t0 + maxDelay + P +
P_PRICE`, which the stater's time already counts. The loops answer a disputed statement at every wrong point, also where
its own stater disputed it, on both forms.

**Not enough alone.** To take back decision 215 (delete the one line) restores the second dispute against an early
shield. A shield answered just before the last time to dispute is still final then, and the first disputer's kept bond
reaches the pot (R7).

Tests: `a24a_1_a_lie_shielded_at_once_takes_the_other_sides_margin`,
`a24a_1_a_side_that_stands_is_liquidated_by_a_shielded_lie`, `a24a_1_a_shielded_lie_asks_the_reserve`.

## A24A-2 (high): a stater freezes its own statement with a bond that comes back to it, and holds the position without end

**The path.** A states a true withdrawal of 0.1 KAS, disputes its row and answers it RIGHT, as above. The statement
stands again. A freezes it (`KpfStmtHold.freeze`: anyone, F at least the bond). No record of the committee voids it: the
price is true. At `W_MAX`, thirty days, `thaw` writes the statement as it stood and pays F **to the stater**, which is A.
The apply then waits a dispute period, and a freeze waits nothing: A freezes it again with the same coin. The test runs
three rounds, ninety days, with F back whole each time.

**The loss.** While it is frozen the position is no position: B cannot close, withdraw, liquidate A, add or hand over, and
no close by both is possible. B's margin and whatever it has gained stand still for as long as A pays the fees of two
transactions a month, and A can ask a price for letting go. A's side is open to the market meanwhile and cannot be
liquidated: what it wins is still there when it lets go, and what it loses beyond its margin nobody pays B. It costs A
three quarters of one dispute's bond, once.

**Where the papers are wrong.** `DESIGN-STAKE-CAP.md` 5.2: "a liar that freezes its own statement first only holds
itself". It holds the other side too. 9.1: "each further 30 days costs another F". Not where the freezer is the stater.

**The fix.** Two parts:

- `thaw` burns F (or pays it to nobody's key), so that thirty days cost a bond whoever freezes: about 45 bytes for the
  burn script's constant and its output.
- A statement is frozen once: `thaw` writes a second mark that `freeze` refuses, some 20 bytes more (by estimate), and
  `KpfStmtApply` and its twins read it. Without it the hold is still for sale at a bond a month.

The fix of A24A-1 does not close this: the statement here is true, and any right answer makes it stand again.

Test: `a24a_2_a_stater_holds_the_position_with_a_freeze_that_comes_back`.

## What was attacked and held (by reading, but where a test is named)

- **An answer for another statement, form or library.** Each answer rebuilds the change (position, kind, time, words,
  outputs, bond, stater, windows, `held`) and the point's hash from what it is shown. The fixed parts of futures, several
  legs (34), tokens (35) and options (38) are preimages of different lengths or first bytes. The compiler holds every
  `byte[N]` argument to its length, so no byte moves between `prev` and `leg`; every argument of free length is held by a
  hash or a length.
- **A lie nobody can answer.** The first wrong row always opens: its row before is right. A row of a chain nobody opens
  is caught at the next row that opens, at a chain of zeros (`KpfStmtAnswerRow`, which serves every form), or at the end,
  which reads no row whose chain is not the root. Numbers past 64 bits fail at an end only where a row is wrong first.
- **A right statement answered WRONG.** Not found. `KpfBiAnswerCloseOption` calls a whole liquidation of several legs
  wrong, but its companion opens a root of one leg alone. The proof of `found` and the search of every cut try the same
  cuts.
- **The price.** The note is of the committee, the market, the time, the price, the spread and the band. The citation is
  of a transaction whose first output is a note under the library's own id. The answer holds the citation to the leg's
  committee and market and the statement's time; an option at or after its day takes the day note under the committee's
  id alone. A band written wider than the prices makes both verdicts harder, not easier. The stater's side of the band is
  the spread and the other the tolerance, by the leg's direction, options and tokens included.
- **A copy taken out of its script.** A citation or a companion runs only beside a script that names it, and that script
  holds its address and the head of its signature script.
- **Two objects in one transaction.** Their payments are four outputs apart, no script writes more than four, and none at
  an input's place.
- **Time.** No statement lands before `t0`. An undisputed one is applied no sooner than a dispute period after it landed.
  A dispute past the last time is dismissed and lapses nothing, and the two tests meet with no gap. A late void cannot
  touch a statement that stands again.
- **The outputs of a withdrawal, a part, a step and a leg out** are computed by the state script and by the end from the
  same numbers, on the 183 form, tokens and options (compared term by term).
- **A token's price of nothing** in a close gives every unit owed where the token's side states it, and gives up the
  units where the other side does.
- **A statement of no price**: computed whole by its script, not disputable, and ended by a note at or after its time.

## Known, met again, no finding

A side holds off its liquidation by a dispute of its own that lapses (`ECONOMICS-AS-BUILT.md`, row 4); a price nobody
answers lapses with both bonds back; a stranger that disputes and freezes an honest statement (`DESIGN-STAKE-CAP.md`
9.1), which A24A-2's fix makes no dearer and no cheaper for it.

## Not covered

- `KpfBiRiskOptionLegs`: its first half was read, its cuts and its search of several legs were not.
- `KpfBiAnswerCloseLegsBehind`, `KpfBiStateLegsBehind`, `KpfBiAnswerWithdrawBehind`, the option and token twins of the 249
  form, the three `KpfBiApplyWithdraw*Behind`, `KpfBiStateNoPriceBehind` and `KpfBiStateNoPriceOptionBehind`: not read
  line by line (the area of the positions with reserves).
- `KpfPriceWriteExpiry`, `KpfStmtState`, `KpfStmtDispute`, `KpfStmtAnswerPrice`, `KpfStmtAnswerWithdraw`,
  `KpfStmtAnswerClose`, `KpfStmtAnswerWithdrawTwoLegs`, `KpfStmtVoidWrongKind`: reached by the 171 family and the thin
  family alone. `KpfStmtDispute` was read, the others not.
- No fuzzing of the risk number, and no race of real transactions on a node: that the stater's dispute lands before the
  other side's is by the clock of the chain, not measured.
