# Review IR24: the fixes of review IR23, adversarially (11 December 2026)

**Scope.** The fixes of review IR23, commit `6faea53` on `par/legout` (`git show 6faea53 -- contracts/` and the model in
`crates/kpf-protocol`), as `docs/audit/REVIEW-IR23-leg-out.md` ("Fixed" under each finding) and
`docs/DESIGN-LEG-OUT.md` ("As built", "The corrections of review IR23") describe them. Read: the four scripts changed,
whole (`KpfBiState`, `KpfBiAnswerWithdraw`, `KpfBiStateLegsBehind`, `KpfBiApplyWithdrawLegsBehind`), the 249 end left
as it was (`KpfBiAnswerWithdrawBehind`), and those they lean on where a question needed it (`KpfBiStateBehind`,
`KpfResApplyLeftBilateral`, `KpfResWithdrawBilateral`, `KpfStmtDisputePoint`, `KpfStmtAnswerRow`, the merges and
`KpfBiDepositToken` for the count's bound, `KpfOrderMatch` for the scale's); the model (`bilateral.rs`
`change_refusal_with`, `take_outs_of`, `take_end_right`, `step_end_right`, `end_right`, `wrong_point_*`; `either_legs.rs`
`mark_test_legs_piece`, `legs_mark_refusal`, `legs_mark_end_right`); the loop where a verdict is used (`bwatch.rs`
`judged`, `dispute_and_answer`, `answer`). Nothing was sent to a node.

Attacked as A and B (each side as stater and as the side that stays), a stranger, and the reserve behind a side.

Marks: **(r)** read from the file and lines named; **(e)** run at the engine, each transaction verified as the
project's engine tests verify them, with temporary tests built on `auditIR23_legout`'s helpers and removed after (the
run's numbers are quoted); **(c)** computed here. Books as `auditIR23_legout` builds them (reference terms: maintenance
500 bp, tolerance 50 bp, one unit 10^8 base units).

## The verdict on the fixes

The four fixes are right, and the model agrees with the scripts at every place they touched. No finding of the fixes
themselves. One High was found while answering whether an end can still fail to be answered (IR24-1): it is not
introduced by the fixes (it dates from build STEP), but it makes the paper's "the end is always answered" too broad, and
it lets a stater take a statement past the counterparty's loop. Two notes (IR24-2, IR24-3).

## What to change

1. **A statement whose said scale or cut passes 64 bits in `worth(u - 1, ..)`** (IR24-1, high, outside the fixes; model
   and loop, and the paper). The model's step ends compute `worth(u - 1, x, sc)` from bytes the stater writes; in the
   documented build (the dev profile, overflow checks on) the loop's judge panics on such a step, so the counterparty's
   loop never disputes it and it stands. In a build without the checks the loop disputes point 0, whose script
   (`KpfBiAnswerWithdraw`, `KpfBiAnswerWithdrawBehind`) fails for both verdicts on the same numbers: the dispute lapses
   with both bonds back. Row k answers every such statement WRONG; the model and the loop should get there.
2. **The 249 end still sets `ko` to nothing where it is WRONG** (IR24-2, note). Unreachable now; align it with the 183
   end at its next change.
3. **`docs/spec/scripts/KpfBiState.md` names two checks the script does not have** (IR24-3, note).

## Summary

| | Severity | One line |
|---|---|---|
| IR24-1 | high (outside the fixes) | `bilateral.rs` 2216 (`step_end_right`), `either.rs` 2642, `either_legs.rs` 665: `worth(u - 1, x, sc)` (`bilateral.rs` 110-112) on the said scale and cut; reached by `end_right` (2509-2517) first in `wrong_point_band` (2551-2553), which the loop's `judged` calls (`bwatch.rs` 1215-1218). The scripts' twin: `KpfBiAnswerWithdraw.sil` 287-288, `KpfBiAnswerWithdrawBehind.sil` 285-286. (e): B's step of A's leg 1, scale 10^18, cut 10^18, taken by `KpfBiState`; `wrong_point_at` panicked "attempt to multiply with overflow" at `bilateral.rs` 111; point 0 refused for both verdicts; row 1 WRONG on point 0's dispute taken |
| IR24-2 | note | `KpfBiAnswerWithdrawBehind.sil` 225 and 231 set `n` to 1 and `ko` to nothing where WRONG, and 280 then reads `kc` from 100..108 (a leg out's head limit); no statement either 249 state script takes reaches it |
| IR24-3 | note | `docs/spec/scripts/KpfBiState.md` 121-124: `require(lo <= count % 1000)` and `require(count % 1000 > (lo + 5) / 6)`; the script has the one check `count % 1000 >= lo + 3 / (lo + 2)` (`KpfBiState.sil` 206) |

---

## IR24-1 (high, outside the fixes): a statement the loop cannot judge, and whose end cannot be answered

**Path (r).** A part, a leg out and a step say the cut leg's scale at 91..99 and the cut (or the leg's units) at
108..116. `KpfBiState` computes the piece `w = (u / sc) x + (u % sc)(x / sc) + ((u % sc)(x % sc)) / sc` (417-419) and
holds neither number to anything: row k's answer holds both to the leg (`KpfStmtAnswerRow`), so a lie is WRONG there.
The end computes the same `wu` and also `wv`, the piece at `u - 1` (`KpfBiAnswerWithdraw.sil` 287-288; the 249 end
285-286). Where `u` is a multiple of `sc`, `u % sc` is nothing and `w` is safe, but `(u - 1) % sc` is `sc - 1`, and
`(sc - 1)(x % sc)` passes 2^63 once `sc x` does (a scale of 10^18 at any price above 9 base units). The engine fails a
product past 64 bits, so the end is answered by neither verdict. An honest leg never comes near: a leg's scale is at
most `SCALE_MAX`, 10^9 (`KpfOrderMatch.sil` 263), so `(sc - 1)(x % sc) < 10^18` (c).

The model mirrors it. `step_end_right` computes `worth(u - 1, x, sc)` (`bilateral.rs` 2216; `either.rs` 2642 and
`either_legs.rs` 665 on the 249 form) with `worth` in plain `i64` (110-112). Before it, it reads only what the stater
wrote: the side, the cut, the leg k, a scale above nothing, the last row's first chain against the root, the count, the
held, the stater's key, and the side below its line by the last row's sums (2205-2213), so a stater who copies the root
into its last row and writes sums that put the side below its line always reaches it. `end_right` is the first thing
`wrong_point_band` asks (2551-2553), and the loop's `judged` asks `wrong_point_at` of every statement of the other side
on its position (`bwatch.rs` 1215-1218, from 2308). The documented build (`docs/README.md` 41, `docs/TESTNET.md` 25)
is the dev profile, `target/debug/kpf`, which keeps Rust's overflow checks (`Cargo.toml` 34-37 sets only the
optimisation and the debug info).

**Sequence (e).** P: A long 10 of M0 at 10, short 5 of M1 at 20; A 6 KAS, B 30 KAS; M0 at 9.5 and M1 at 20 (A below its
line, so the honest rows reach the line in question; a stater may write sums that put any side there). B states a step
of A's leg 1 (kind 3, 16..24 nothing) with scale 10^18 and cut 10^18, fee 0.0196 KAS, the outputs as `step_outs_of`
computes them:

| Step | Result |
|---|---|
| `KpfBiState` | taken |
| the model, `wrong_point_at` as `judged` calls it (test profile, overflow checks on) | panicked: "attempt to multiply with overflow" at `bilateral.rs` 111 |
| point 0 disputed, `KpfBiAnswerWithdraw` WRONG | refused (input 1) |
| point 0, RIGHT | refused (input 1) |
| row 1 answered WRONG on the dispute of point 0 (`KpfStmtAnswerRow`) | taken |

And a leg out of leg 2 of three (A 30 KAS, B 30 KAS, prices as entered) by A with scale 10^18 and units 10^18, amount 25
KAS (above A's floor, so the model's end is WRONG): taken by `KpfBiState`; point 0 refused for both verdicts; row 2
answered WRONG on point 0's dispute, taken. (A leg out reaches no `worth(u - 1, ..)` in the model, so only the second
consequence below applies to it.)

**What it does.**

1. **The loop as documented (overflow checks).** The counterparty's loop panics in `judged` on such a step, each round,
   so it disputes nothing on that position. The step stands its max delay and dispute period and is applied: its
   outputs are what `KpfBiState` computes from rows the stater wrote (A's margin moved by the last row's gain, the legs
   after from its second chain). The stater must be the other side's key with its time come; nothing else is asked of
   it. Everything rests on the loop of the side stepped, which is the position's guard.
2. **A build without the checks (r).** `worth` wraps; where the model then calls the end WRONG (the stater can see to
   it, as with the leg out's amount above the floor above), `wrong_point_band` returns point 0, and the loop disputes point 0 and answers that
   point only (`bwatch.rs` 2991-3024). The engine refuses the answer, the dispute lapses a dispute period later, and the
   statement ends with the position again and both bonds back (`KpfStmtDisputePoint.sil` 192, 222): a wrong statement
   that holds the position a dispute period and costs its stater nothing. The stater's own time is written past it, so
   it is once a window.
3. **The paper.** "A trace found wrong reads no piece, so that its end is always answered" holds for a trace found
   wrong before the piece (IR24 checked it: below); "the end is always answered" read alone does not.

It is not of the fixes: `wv` and `step_end_right` came with build STEP, and the fixes did not touch them. It was found
answering whether an answer path can now fail.

**Correction (recommended).**

- **The model and the loop (no pin moves).** `worth` and the step ends counted without a panic (in `i128`, or checked
  and a number past 64 bits taken as the end's failure); where the end's numbers pass 64 bits, `wrong_point_band`
  answers the first WRONG row rather than point 0 (a said scale or cut past 64 bits is never a leg's, so row k is
  WRONG); and the loop's `answer`, where the point disputed cannot be answered, answers a WRONG row of the same dispute
  (`KpfStmtAnswerRow.sil` 193: any other point where the answer is WRONG). The 249 model (`either.rs` 2642,
  `either_legs.rs` 665) and its loop (`bwatch_either.rs` 703) the same.
- **The scripts (at their next change, the pins move).** The state scripts hold the said scale to 1..`SCALE_MAX` where
  a piece is read (`KpfBiState.sil` 417, `KpfBiStateLegsBehind.sil` 407), which closes the scale; a cut past the leg's
  size stays row k's to answer.
- **The paper.** `docs/DESIGN-LEG-OUT.md`, "The corrections of review IR23", and the IR23-1 "Fixed": the end is
  answered wherever its trace is found wrong before the piece; a scale or cut the stater lies past 64 bits is answered
  at row k.
- **Tests.** The step and the leg out above: `KpfBiState` takes them; the model judges them without a panic and names
  row k; row k WRONG taken on a dispute of point 0. Run as
  `CARGO_BUILD_JOBS=2 cargo test --jobs 2 -p kpf-protocol --test auditIR23_legout`.

**Fixed** (11 December 2026, `docs/DESIGN-LEG-OUT.md`, "As built", the corrections of review IR24; at every level).

- **The scripts.** `KpfBiState`, `KpfBiStateBehind` and `KpfBiStateLegsBehind`, where a piece is read (a part, a step,
  a leg out), hold the scale said to 1 to `SCALE_MAX`, `require(SCALE_MAX / sc > 0)` (nothing at a scale of nothing or
  below, or above 10^9: the cheapest exact check, 10 bytes; `sc > 0` beside `sc <= SCALE_MAX` measured 2 more), and the
  cut to above nothing, `require(u > 0)` (6 bytes; a leg out's units are their size already). The cut is held too,
  beyond the recommendation: a step that cuts -(2^63 - 1) at a scale of 10^9 and a price of 1 has a piece of about
  -9.2 x 10^9, which the state script took, while the end's `u - 1` and row k's `size - u` both pass 64 bits, so that
  neither point 0 nor row k could be answered (c); with both held, each
  product of the piece at `u - 1` is no larger than the same product at `u`, than the price, or than 10^18, and each
  sum no larger than the piece at `u`, which the state script computes. An honest piece is never refused: a leg's scale
  is 1 to `SCALE_MAX` (`KpfOrderMatch`, `KpfOrderMatchBehind`), a part or a step cuts 1 to n - 1 units. No other state
  script reads a scale a stater writes (`KpfBiStateToken` holds 108..116 to nothing). 4,052 to 4,068, 4,531 to 4,546 and
  4,773 to 4,789 bytes; the deepest stacks 138, 123 and 129 as before. The ends and the row answers are unchanged.
- **The model, no panic.** `bilateral::engine` is the engine's arithmetic (each result within 64 bits, sign apart, no
  division by nothing), `worth_checked` the scripts' `worth` by it. Each end has a twin of its arithmetic on what the
  stater wrote: `Bilateral::withdraw_end_fails` (`KpfBiAnswerWithdraw`), `Bilateral::close_end_fails`
  (`KpfBiAnswerClose`), `Either::mark_end_fails` (`KpfBiAnswerWithdrawBehind`) and `Either::close_end_fails`
  (`KpfBiAnswerCloseBehind`, `KpfBiAnswerCloseLegsBehind`). `end_judged` has no verdict where it fails, `end_right` is
  WRONG there, and `wrong_point_band` names the first row of the trace wrong at its own prices (`wrong_row`), point 0
  where none is. The step ends compute the pieces at `u` and `u - 1` by `worth_checked`; `take_end_right` reads its
  floor only once the trace is the position's; `cut_scaled` never panics (`cut_scaled_checked`); the 249 floor and
  whole refusal count a piece past 64 bits as no part. The state scripts' twins refuse the scale and the cut
  (`change_refusal_with`, `take_outs_of`, `step_outs_of`, and `either::piece_said_refusal` in the 249 refusals).
- **The loop.** `judged` (`bwatch.rs`, `bwatch_either.rs`) runs under `unpanicked` (`catch_unwind`): a panic in judging a
  statement is an alarm, the statement is judged again later, and the round goes on. A dispute of point 0 whose end no
  verdict answers is answered WRONG at the statement's wrong row (the row answers take a point other than the one
  disputed where they answer it WRONG), and left to lapse where no row is wrong; the loop's own dispute of such an end
  chains no answer of point 0.
- **The paper.** `docs/DESIGN-LEG-OUT.md` (the corrections of review IR23, and "As built", review IR24) and
  `docs/DESIGN-LAYOUT-W3.md` (the step's "As built"): the end is answered wherever its trace is found wrong before the
  piece; a scale or a cut said past 64 bits is refused at the statement (of a part, a step and a leg out: review
  IR25-3); a forged row past 64 bits is answered at that row (where the trace is the position's: review IR25-1, of a
  trace whose last row is not point 0 is WRONG).
- **Tests.** `crates/kpf-protocol/tests/auditIR24_scale.rs`, 4 tests: the review's step and leg out refused by
  `KpfBiState` and the model, judged without a panic at row k, point 0's answer refused both ways and row k WRONG taken
  on the dispute of point 0; the edges on the 183 form and behind a reserve (`SCALE_MAX` taken, `SCALE_MAX` + 1, nothing,
  below nothing and a cut below nothing refused, by the scripts and the model); the model on 1,152 statements with a
  number at an edge of 64 bits in each place a stater writes, no panic. Against the scripts before the fix the three
  engine tests fail at the state scripts (each statement was taken). `kpf-cli`'s
  `bwatch::tests::ir24_1_a_step_past_64_bits_is_judged_at_its_row`: the loop judges the review's step WRONG at its row
  1 (it panicked before), and a panic in judging is caught. Run as
  `CARGO_BUILD_JOBS=2 cargo test --jobs 2 -p kpf-protocol --test auditIR24_scale`.

## IR24-2 (note): the 249 end's WRONG skip

**Path (r).** `KpfBiAnswerWithdrawBehind` sets `n` to 1 where the trace is not the count's (225) and `ko` to nothing
where it is below nothing, above the rows or of one row (231), then reads `kc` from 100..108 wherever the units are
something (280): of a leg out that is the head's limit, any number, and the slice at 4 + 112 kc fails. This is the
pattern review IR23-1's fix chose not to use on the 183 end (`u` times `ok`, `KpfBiAnswerWithdraw.sil` 272).

No statement reaches it. `KpfBiStateLegsBehind` holds `lo <= n` (345) and `said` to `116 + 112 n` (346), `n` the count's
legs, two or more by the fixed part's mark (149, and every writer of `i9(34)` writes it of two legs or more); its ticket
holds `lo == kx` (257-258). `KpfBiStateBehind` holds 16..24 to nothing for a mark (330) and a step (312), `said` to 228
bytes and the count to 1 (329-331). So `n` is the count's, `ko` is 0 to `n`, and `n` is two or more where `ko` is
something: neither reset happens. No other script writes a change on a 249 position (the answers and applies only write
it again).

**Correction (recommended).** None now. At the script's next change, read no piece of a trace found wrong
(`u` times `ok`), as the 183 end does, so that the end does not rest on its state scripts.

**Fixed:** not changed, as recommended: the corrections of review IR24 do not change `KpfBiAnswerWithdrawBehind`. The
note stands in `docs/spec/scripts/KpfBiAnswerWithdrawBehind.md`, for the script's next change.

## IR24-3 (note): the spec page of `KpfBiState`

`docs/spec/scripts/KpfBiState.md` 121-124 says the leg out is held by `require(lo <= count % 1000)` and
`require(count % 1000 > (lo + 5) / 6)`. The script has one check, `require(iAt(mv, 157) % 1000 >= lo + 3 / (lo + 2))`
(206); the paper records the two-check form as measured and not taken (4,073 bytes, 141 deep). The two say the same
of every count a position holds (six legs at the most), so it is the page alone. **Correction:** the page names the one
check.

**Fixed.** `docs/spec/scripts/KpfBiState.md`, "A leg out", names the one check, `count % 1000 >= lo + 3 / (lo + 2)`, and
records the two-check form as measured and not taken.

## The questions, checked

- **`KpfBiState`'s bound (`KpfBiState.sil` 204-206).** `lo` below nothing is refused first (205), so `lo + 2` is 2 or
  more and `3 / (lo + 2)` is 1 at `lo` 0 and 1 and nothing above: the count's legs at least 1 where no leg is named, 2
  where leg 1 is, `lo` where a later leg is. That is exact for every `lo` (c). A large `lo` makes the right side `lo`
  itself, above every count; next to 2^63 the engine fails `lo + 2`, a refusal as well. Another kind reads `lo` as
  nothing (`(4 - kind) / 2` is 0 for 3 and 4): the count at least 1, as `> 0` asked before. The count is the position's
  as the object carries it (`mv` held to the state, 151-153), before the statement: the statement writes `count - (lo +
  5) / 6` only into `outs` (443). Every writer keeps the legs at six at the most (the merges' `LEGS_MAX`,
  `KpfBiMerge.sil` 147, `KpfBiMergeHoldingFee.sil` 157; `KpfBiDepositToken.sil` 124 before its token leg), so
  `(lo + 5) / 6` is 0 or 1 and `kc` is `lo` (414). The ticket's leg out was held to `kx` already (262-263). No finding.
- **`KpfBiAnswerWithdraw` (`KpfBiAnswerWithdraw.sil` 234-301).** `skip < 0 || skip > n` (236) is the model's (2136).
  `u` times `ok` (272): `ok` is 1 there for every statement whose trace is right (235-252 are `take_end_right`'s own
  conditions, which an honest end meets), so no honest end turns WRONG; `ok` never rises after 234, so no forged end
  turns RIGHT. With `ok` nothing no `require` and no slice follows (283-284 are under `u != 0`) and the rest is
  arithmetic on the rows; with `ok` 1, `kc`, its slice and the divisions by `sc` and `nk` are those `KpfBiState`
  computed first with the same bytes (414-433), so they hold. The only product the state script does not make is `wv`:
  IR24-1. (e): a leg out of each of legs 1 to 3 of three, the last row's first chain forged (`KpfBiState` takes it:
  it reads only the second chain): the model WRONG, WRONG taken, RIGHT refused (input 1). No finding of the fix.
- **`KpfBiStateLegsBehind`'s `lo <= n` (343-346).** `lo` is something only of a kind 2 (185), and every kind 2 runs the
  mark path (328), where it is now held; the ticket's leg out holds `lo == kx` (257-258), `kx` a row (241) of a `said`
  of `n` rows (346); a close and a liquidation read it as nothing. No other path reads it. No finding.
- **The apply's selectors (`KpfBiApplyWithdrawLegsBehind.sil` 379-389).** `gross - u` is not below nothing: the row is
  the leg's (270-271), one leg a row (267), every leg in a row is counted in its gross by the script that put it there
  and taken out of it with it (the payer asks `rg >= 0`, `KpfResApplyLeftBilateral.sil` 198), and `u` is at most the
  size (313-315). So `e1` is 1 at nothing left and 0 otherwise, never a division by nothing (the build's `e8` had the
  same denominator). The others hold with the leg bounded: `(lo + 5) / 6` and `(skip + 5) / 6` 0 or 1;
  `9 x ((na + 4) / 6)` 0 at one leg left and 9 at two to four (`na` is 1 to 4: `n` two or more); `1 / (cut + 2)` 1 only
  of the leg out's -1 (a part's cut is held to nothing or more, 156-161); `u / size` 1 only at the whole leg;
  `(side - o)^2` 0 or 1; `(f + f) / (f + 1)` and `(fp + fp) / (fp + 1)` 0 or 1 (each is nothing or a payment).
  **The emptied row** is the payer's byte for byte: the head `0x20 + z32 + z9 x 5` (`KpfResApplyLeftBilateral.sil` 190,
  214), the net nothing (the net's size is at most the gross), the gross nothing, the entries nothing (202); IR23's
  `ir23_3` test applies it with the model's `ReserveRow::EMPTY`. The payer also writes the ledger's floors nothing where
  no row keeps a unit (222) and the apply does not, but a leg out leaves at least one of the position's legs in the same
  reserve, so the ledger keeps a unit: no difference. No finding.
- **The model against the scripts.** `change_refusal_with` refuses `lo > legs_n()` beside `lo > 0 && legs_n() < 2`
  (`bilateral.rs` 1659-1665): the script's one check. `take_outs_of` (1345) and `take_end_right` (2136) as the state
  script and the end. `mark_test_legs_piece` writes the empty row with entries nothing where the gross is nothing and
  keeps the head otherwise (`either_legs.rs` 885-893): the apply's `e1`. `legs_mark_refusal` and `legs_mark_end_right`
  held the leg to the rows already (258, 302). Equal.
- **The 249 end left as it was.** No forged leg reaches it, and every statement it answers passed
  `KpfBiStateLegsBehind` or `KpfBiStateBehind` (IR24-2).
- **The artifacts.** The artifacts check reports the pinned artifacts match a fresh compile (the sizes as the paper
  pins: 4,052, 3,964, 4,773, 4,512, 14,088).

## Fixes recommended

- IR24-1: the model's `worth` and step ends without a panic; `wrong_point_band` naming row k where the end's numbers
  pass 64 bits; the loop answering a WRONG row of a dispute whose point cannot be answered; at the next script change,
  the said scale held to 1..`SCALE_MAX` in the state scripts; the paper's "always answered" narrowed.
- IR24-2: at the next change of `KpfBiAnswerWithdrawBehind`, `u` times `ok`.
- IR24-3: the spec page names the one check.

## Tests

No file of the repository was changed. Run, four tests, passing:

`CARGO_BUILD_JOBS=2 cargo test --jobs 2 -p kpf-protocol --test auditIR23_legout`

The runs marked (e) above were temporary tests added to that file on its helpers, run alone and removed after; each
verified its transactions as the file's `ok` and `refused` do.
