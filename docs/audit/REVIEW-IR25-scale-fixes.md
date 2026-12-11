# Review IR25: the fixes of review IR24, adversarially (11 December 2026)

**Scope.** The fixes of review IR24, commits `38ba55c` and `36d098a` on `par/legout`, as
`docs/audit/REVIEW-IR24-legout-fixes.md` ("Fixed" under each finding) describes them: the scale and the cut held in
`KpfBiState`, `KpfBiStateBehind` and `KpfBiStateLegsBehind`; the model's engine twins (`bilateral::engine`,
`Bilateral::withdraw_end_fails` and `close_end_fails`, `Either::mark_end_fails` and `close_end_fails`, `end_judged`,
`wrong_row`, `either::piece_said_refusal`); the loop's `unpanicked` and its answer of a dead end (`bwatch.rs`,
`bwatch_either.rs`); the tests (`auditIR24_scale`, `kpf-cli`'s `ir24_1_a_step_past_64_bits_is_judged_at_its_row`).
Read: the three state scripts where they read a piece; the ends `KpfBiAnswerWithdraw`, `KpfBiAnswerWithdrawBehind`,
`KpfBiAnswerClose`, `KpfBiAnswerCloseBehind`, `KpfBiAnswerCloseLegsBehind`; `KpfStmtAnswerRow`; the four twins line by
line against their scripts; `thin::Position::rows_wrong_point_priced`; the loop's `judged`, `dispute_and_answer`,
`answer`, the duties on a disputed point, the stop after a bond lost, the walk (`made_of`, `candidates`) and the
Indexer's (`bsync.rs`). Nothing was sent to a node.

Attacked as A and B (each side as stater and as the side that stays), a stranger, and the reserve behind a side.

Marks: **(r)** read from the file and lines named; **(e)** run at the engine, each transaction verified as the
project's engine tests verify them, with temporary tests built on `auditIR24_scale`'s helpers and removed after (the
run's numbers are quoted); **(c)** computed here. Books as `auditIR24_scale` builds them (reference terms: maintenance
500 bp, tolerance 50 bp, liquidation fee 50 bp, one unit 10^8 base units, 10 KAS a unit at entry).

## The verdict on the fixes

The scale and cut checks are right: every path of the three state scripts that reads a piece now holds the scale to 1
to `SCALE_MAX` and the cut above nothing, and no honest statement is refused. The four engine twins make each product,
quotient and sum their scripts make, in the scripts' order, so no end a script answers RIGHT is called failing.
`catch_unwind` is sound where it is used.

One High is introduced by the fix (IR25-1): where an end has no verdict, `wrong_row` can name the last row of a trace
whose chain is not the position's. The loop disputes it and cannot answer it; the stater, who made that chain from a
leg of its own, answers it RIGHT. The loop loses its bond and stops disputing the position, and the statement (a
liquidation whose outputs pay the whole pot to its stater) is applied. Before the fix the same statement was disputed
at point 0 and lapsed.

One High outside the fixes (IR25-2): the walk of the chain, the Indexer and `statement apply` compute a peer's
statement's position after in plain 64-bit arithmetic, outside `unpanicked`. A close whose last row's gain is near
2^63, or a leg out that says one unit at a scale of 10^9 at a price of 2^62, is taken by `KpfBiState` and ends every
loop and Indexer that reads its spend, at every start.

One Medium outside the fixes (IR25-3): a liquidation of one leg behind a reserve whose said units and scale pass 64 bits
in the end's whole refusal, while no row holds them. Two notes (IR25-4, IR25-5).

## What to change

1. **`wrong_row` names a row only the stater can answer** (IR25-1, high, introduced by the fix; model and loop, then
   the close ends). The model: where the trace's last row carries a chain that is neither the root nor the seed, name
   point 0, which lapses. The loop: build a row's answer before sending its dispute. The scripts, at their next change:
   read the deepest step only of a trace found the position's.
2. **The walk's position after, in plain `i64`, outside `unpanicked`** (IR25-2, high, outside the fixes). Compute
   `after_of_kind` and its helpers with the engine's arithmetic, and read each spent object under `unpanicked` in the
   round, in `bsync` and in `statement apply`.
3. **The 249 whole refusal reads the said units and scale of any liquidation** (IR25-3, medium, outside the fixes).
   At the script's next change, read it only of a trace found right so far (`v` times `ok`).
4. **The tests do not reach the walk, nor a trace not the position's** (IR25-4, note).
5. **`unpanicked`'s doc says more than it does** (IR25-5, note).

## Summary

| | Severity | One line |
|---|---|---|
| IR25-1 | high (introduced by the fix) | `Bilateral::wrong_row` (`bilateral.rs` 2923-2932) and `Either::wrong_row` (`either.rs` 1712) reach the chain check of `rows_wrong_point_priced` (`thin.rs` 2113-2114; the fee form `bilateral.rs` 2946-2947), which names the last row (2n - 1) where its chain is not the root. `dispute_and_answer` sends the dispute (`bwatch.rs` 3041) before its answer, which fails at `opening_bilateral` (3076-3078); `KpfStmtAnswerRow` opens the row with the stater's own leg (234-239) and takes RIGHT. The loop stops on the bond lost (`bwatch.rs` 2280-2283, 2346-2349). (e): B's liquidation of A with a made-up last row: `KpfBiState` took it, the model named row 2, point 0 refused both ways, row 2 WRONG refused, row 2 RIGHT by B taken |
| IR25-2 | high (outside the fixes) | `bwatch.rs` 4686-4697 (`candidates` of a spent statement) calls `after_of_kind`: `took_at` (`bilateral.rs` 2203), `took_out_at` (2107), `cut_piece` (2036), in plain `i64`. Not under `unpanicked`; `round`'s callers catch an `Err` only (523, 595). The Indexer (`bsync.rs` 493) and `statement apply` (`bilateral_cmds.rs` 2629) the same. (e): a close with a gain of 2^63 - 2 and a leg out of one unit at 10^9 by 2^62, both taken by `KpfBiState`; `after_of_kind` panicked at `bilateral.rs` 2203 and 111 |
| IR25-3 | medium (outside the fixes) | `KpfBiAnswerCloseBehind.sil` 314-324 multiplies the said units and scale by the row's price whatever `ok` is; `KpfBiStateBehind` holds them only in a mark or a step (313-315, 385-393); `KpfStmtAnswerRow` holds them only at the row 16..24 names (266-290). (e): a liquidation naming leg 2 of one, units 10^18 at a scale of 1: taken; point 0 refused both ways; row 1 WRONG refused; the dispute lapses |
| IR25-4 | note | The model test covers judging, not `after_of_kind`; the scale edge 0 was refused before the fix too; no test of a dead end whose trace is not the position's |
| IR25-5 | note | `bwatch.rs` 1219-1221: "never a round stopped on a peer's statement"; only `judged` is wrapped |

---

## IR25-1 (high, introduced by the fix): a row named that only the stater can answer

**Path (r).** Where `end_judged` has no verdict, `wrong_point_band` returns `wrong_row` (`bilateral.rs` 2909;
`either.rs` 1693ff the same). `wrong_row` judges the trace at its own prices through `rows_wrong_point_band` or
`rows_wrong_point_fee_by`. Both open with the chain check: counted from the end, the last row whose chain is not its
own (`own(k)`) is named. Where that is the last row itself (`k == n`), it names row n (2n - 1) (`thin.rs` 2113-2114,
`bilateral.rs` 2946-2947). On the old path this case never arose: an end whose last row does not carry the root is
WRONG at point 0 first (`KpfBiAnswerClose.sil` 239, `KpfBiAnswerWithdraw.sil` 237). On the dead-end path it arises,
because an end fails before it reads its root.

`KpfStmtAnswerRow` opens a row's chain with whatever chain and leg the answerer shows (234-238) and holds only that the
chain shown is the row before's (239). A stater who wrote row n's chain as `blake2b(row n - 1's chain + L)`, L a leg of
its own making, with row n's sums and second chain as L's row, answers row n RIGHT. Nobody else can open it.

The end dies on its own price. `KpfBiAnswerClose` (kind 3) computes the deepest step of each of the position's legs,
shown and folded to the root, at the row of the same place: `worth(size - 1, row i's price, scale)` (267-290), before
and whatever `ok` is. Row n's price is L's, up to L's limit, and is multiplied by the position's leg n. The same holds
in `KpfBiAnswerCloseLegsBehind` (270-276, its root checked after, at 282) and, of one leg, in `KpfBiAnswerCloseBehind`
(314-324). `KpfBiState` reads no row of a liquidation that is no step (452-454). It holds its outputs only to a first
entry that is a payment, each entry `PAY_MIN` or more, their sum no more than the position holds (304-324).

The loop: `judged` names row n. `dispute_and_answer` sends the dispute (`bwatch.rs` 3041), then `answer` looks for the
row's opening among the position's chains (`opening_bilateral`, 3076-3078: "the row carries a chain none of the
position's"), fails, and says so in an alarm. The 249 loop is the same: `dispute` (`bwatch_either.rs` 761, 768-770)
then `row_answer_built` with the position's leg and chain (827-828), which `answer_row_at` refuses to build ("do not
open").

**Sequence (e).** P: A long 10 of M0 at 10, short 5 of M1 at 20, A 30 KAS and B 30 KAS. B states a liquidation of A
(kind 3, 16..24 nothing, no cut). Row 1 is the trace's at M0's entry. Row 2 is made of a leg L of B's own: its own
market and committee, scale 10^9, limit 2^63 - 1, one unit, entry and price 2^62 (`thin::row_after` of row 1 and L).
`outs` is one entry, the pot (60 KAS), to B.

| Step | Result |
|---|---|
| `KpfBiState` | taken |
| the model: `end_judged` | `None` (leg 2's deepest step: 4 x 2^62 = 2^64, (c)) |
| `wrong_point_at` at the statement's own prices, as `judged` calls it | `Some(3)`: row 2 |
| point 0, `KpfBiAnswerClose` WRONG / RIGHT | refused / refused (input 1) |
| row 2 disputed (`KpfStmtDisputePoint`) | taken |
| row 2 answered WRONG with the position's leg 2 and the chain before it | refused (input 1): the chain does not open |
| row 2 answered RIGHT by B with L (the model's row judge calls it right too) | taken |

**What it does.**

1. The counterparty's loop disputes row 2 and cannot answer it. B answers RIGHT: the loop's bond is lost (a quarter
   to B), and the statement stands again.
2. The loop's next round reads the statement standing again with its dispute answered and stops the position
   (`bwatch.rs` 2280-2283): "disputed no more" for every statement on it (2346-2349).
3. The statement is applied (`KpfStmtApply`; the loop's keep job applies another's statement that stood): the whole
   pot to B. A loses its margin and its bond; B pays fees.
4. The same is open on the 249 form, of one leg (row 1 opened by the seed and B's leg) and of several, and with a
   holding fee (`rows_wrong_point_fee_by`). It needs no number the state scripts hold.

Before the fix, `wrong_point_band` called this end WRONG (point 0). The loop disputed point 0, its chained answer was
refused at the engine, and the dispute lapsed: both bonds back, the position again. The fix turned a lapse into a loss.

**Correction (recommended).**

- **The model (no pin moves).** `wrong_row` names a row only where the position's own chains open it or it carries the
  seed. Where the chain check finds the last row with a chain that is neither the root nor the seed, it names none,
  and `wrong_point_band` names point 0, which lapses. This holds on both forms, with and without a holding fee.
- **The loop.** Build a row's answer before sending its dispute. Where it cannot be built, do not dispute that row:
  dispute point 0 of a dead end, which lapses (`bwatch.rs` `dispute_and_answer`; `bwatch_either.rs` `dispute`).
- **The scripts (at their next change; the pins move).** The close ends read the deepest step only of a trace found
  the position's, after their root check (`x` times `ok`, as review IR23-1's `u` times `ok`): `KpfBiAnswerClose`
  267-290, `KpfBiAnswerCloseLegsBehind` 270-276, `KpfBiAnswerCloseBehind` 314-324. Then a trace not the position's is
  WRONG at point 0, and a dead end is left only where a row of the position's own chain is wrong, which anyone answers.
- **Tests.** The sequence above, on both forms: the model names point 0, and the loop sends no dispute it cannot
  answer. Run as `CARGO_BUILD_JOBS=2 cargo test --jobs 2 -p kpf-protocol --test auditIR24_scale`.

## IR25-2 (high, outside the fixes): a peer's statement ends the walk, the loop and the Indexer

**Path (r).** Each round the loop reads every object of its folder that was spent (`made_of`, `bwatch.rs` 5087). Of
a statement, `candidates` (4686-4697) adds the position the statement makes, `on.after_of_kind(st.kind, &tk, st.t0)`,
whatever spent it: a dispute, an answer, a lapse, a void or an apply. `after_of_kind` computes in plain `i64`:

- `took_at`: `self.a_margin + last.gain` (`bilateral.rs` 2203);
- `took_out_at`: `worth` of the leg's own size at the row's price (2107);
- `took_cut_at` and `step_after`: `cut_piece` at the leg's own scale (2036, 2164, 2630).

`KpfBiState` reads no row of a close or of a liquidation that is no step (452-454). Of a leg out it computes the piece
by the units and the scale said (424-427), not the leg's. So the stater chooses these numbers freely.

The documented build keeps Rust's overflow checks (review IR24-1). `unpanicked` wraps `judged` alone. `round`'s callers
take an `Err` as an alarm (523, 595: "It never exits"); a panic ends the process. The statement's file moves to `spent/`
only after `made_of` returns (5101-5104), so every start ends the same way. The Indexer reads spends through the same
`candidates` (`bsync.rs` 493), and `statement apply` calls `after_of_kind` (`bilateral_cmds.rs` 2629).

**Sequence (e).** P, A 30 KAS and B 30 KAS, prices at entry:

| Statement | `KpfBiState` | the model |
|---|---|---|
| B's close of B (kind 4), the last row's gain written 2^63 - 2, one entry the pot to B | taken | `wrong_point_at` `Some(3)` without a panic; `after_of_kind` panicked, "attempt to add with overflow", `bilateral.rs` 2203; `voided` no panic |
| A's leg out of leg 2 of three (third leg 3 of M0 at 10), row 2's price 2^62, its units said one at a scale of 10^9, amount nothing, the outputs as the state script computes them (a piece of about 46 KAS) | taken | `wrong_point_at` `Some(3)` without a panic; `after_of_kind` panicked, "attempt to multiply with overflow", `bilateral.rs` 111 (5 x 10^8 units at 10^8, by 2^62) |

**What it does.** The cheapest path: B states such a close and, in the same block, disputes a right row of it with
its own key and answers RIGHT. That costs half a bond. Every loop and Indexer that follows the position ends on
reading the dispute and does not come back until a human takes the file out. The statement, standing again, is applied
with B's outputs. Or B loses one bond to the counterparty's chained WRONG and states its real lie after its time,
while that loop is down. A close through an exit note may be stated by any key (`KpfBiState` 225-301), so a stranger
executing a ticket can end every watcher of that position the same way.

**Correction (recommended).** `after_of_kind`, `after_of`, `step_after`, `took_at`, `took_out_at` and `took_cut_at`
with the engine's arithmetic (`bilateral::engine`), `None` on a number past 64 bits. `made_of` and `candidates` under
`unpanicked` in the round and in `bsync` (a panic leaves the object unread, with an alarm), and `statement apply` the
same. The 249 walk's `mark_next_cut` (`either.rs` 2222, `worth(u, last.a, legs[0].scale)` at the leg's own scale) has
the same shape where the scale said is not the leg's; it needs a small market scale to pass 64 bits. Tests: the two
statements above, through `candidates` and `made_of`, read without a panic.

## IR25-3 (medium, outside the fixes): the 249 whole refusal reads units and a scale no row holds

**Path (r).** `KpfBiAnswerCloseBehind` (one leg) answers a liquidation's whole refusal from the leg's units and scale as
said: `v = |108..116| - 1`, `sc = 91..99`, `w = worth(v, x, sc)` at the row's price (314-324), whatever `ok` is (241
sets it to nothing where 16..24 is not 1). `KpfBiStateBehind` holds 91..99 and 108..116 only in a mark or a step
(313-315, 385-393). A liquidation whose 16..24 is not nothing is neither. `KpfStmtAnswerRow` holds the head and the
units to the leg only at the row 16..24 names (266-290). So where 16..24 names no row, no row answers them. The model
agrees (`Either::close_end_made`, `either.rs` 2768), so the loop names point 0.

**Sequence (e).** B behind R, A long 10 of M0 at 10 with 10 KAS. B's whole liquidation of A at 9.00 is taken as it is.
The same statement with 16..24 = 2, units 10^18 at a scale of 1, and its row written with the leg staying (so that the
row is right without a leg out):

| Step | Result |
|---|---|
| `KpfBiStateBehind` | taken |
| the model: `end_judged`, `wrong_point_at` (own prices) | `None`, `Some(0)` |
| point 0, `KpfBiAnswerCloseBehind` WRONG / RIGHT | refused / refused (input 1) |
| row 1 answered WRONG | refused (input 1) |

**What it does.** This is IR24-1's second consequence by another field. The loop disputes point 0, nobody can answer
it, and the dispute lapses: both bonds back, and the position comes back with the stater's time written. The
liquidator holds the position for its max delay and a dispute period, once a window, at no cost. During that time the
side cannot close, part or mark. The loop loses nothing.

**Correction (recommended).** At the script's next change, read the whole refusal only of a trace found right so far
(`v` times `ok`, after 237-241). Then 16..24 not 1 is WRONG at point 0, and a lie of the units or the scale at 16..24 =
1 is row 1's to answer. The paper's "a scale or a cut said past 64 bits is refused at the statement" should be
narrowed to a part, a step and a leg out.

## IR25-4 (note): what the new tests reach

- `ir24_1_the_model_judges_every_number_without_a_panic` makes `end_judged`, `end_right`, the state refusals and
  `wrong_point_at`. It does not reach `after_of_kind`, which panics on numbers it writes: the last row's gain at
  2^63 - 1 or -(2^63 - 1) in a close passes 64 bits in `took_at` (c; IR25-2). It passes honest prices as the bands,
  where `judged` passes the statement's own.
- In `ir24_1_the_scale_and_the_cut_183` the edge of a scale of nothing was refused before the fix too (a division by
  nothing at `u / sc`; the model's `sc <= 0`). It does not pin the new check; `SCALE_MAX` + 1 and below nothing do.
- No test has a dead end whose trace is not the position's (IR25-1). `kpf-cli`'s test runs `judged` and `unpanicked`
  alone, not the dispute and answer of a dead end, nor the walk.

## IR25-5 (note): `unpanicked`'s reach

`bwatch.rs` 1219-1221 says a panic in judging is caught "never a round stopped on a peer's statement", and the commit
says "so that no peer's statement stops a round". Only `judged` (both forms) and the end checks of the disputed-point
duties are wrapped; the walk is not (IR25-2). A panic it catches leaves the statement undisputed every round until its
last time, with an alarm each round: a backstop, not a verdict.

## The questions, checked

- **The state scripts' coverage.** `KpfBiState` 415-427 is one block for a part, a leg out, a step and a ticket's part
  and leg out. `KpfBiStateBehind` 385-395 covers a mark and a step of one leg and a ticket's part. `KpfBiStateLegsBehind`
  405-417 covers a mark, a part, a leg out and a step of several legs. Each holds the scale to 1 to `SCALE_MAX` and the
  cut above nothing wherever it reads a piece. The ends that read the same bytes, `KpfBiAnswerWithdraw` 281-288 and
  `KpfBiAnswerWithdrawBehind` 279-286, answer only kinds those blocks took (kind 2, a step). With 0 < u and sc at most
  10^9, each product of the piece at u - 1 is no larger than at u, which the state script computed (c).
  `KpfBiAnswerClose` and `KpfBiAnswerCloseLegsBehind` read 108..116 only as "a cut or none"; `KpfBiAnswerCloseBehind`
  reads it as a number (IR25-3). No other finding.
- **No honest statement refused.** A leg's scale is 1 to `SCALE_MAX` wherever a leg enters (`KpfOrderMatch` 262-263,
  `KpfOrderMatchBehind` 417-418, `KpfBiDepositToken` 147-148; `KpfResTakeLeg` takes a matched leg). A part and a step
  cut 1 to n - 1 (`KpfStmtAnswerRow` 353). A leg out's units are the size, plus or minus, and made positive (387); a
  ticket's part cuts the size less what its level keeps, one or more. The `u > 0` check is redundant for a leg out. No
  finding.
- **Other stater numbers.** The amount moves `am` and `bm`, which `KpfBiState` computes (394-403). Each entry of
  `outs`, an exit's fee among them, is `PAY_MIN` or more and their sum within `held` (309-324). `t0` is below
  `LOCK_TIME_THRESHOLD`. A row's gain, notionals and kept-whole sums in a trace of the position's own chains can make an
  end dead. The first wrong row is then answered WRONG by `KpfStmtAnswerRow` with no product past 64 bits: the price is
  held to the leg's limit before any sum (245-246, 295), and the row before is the rule's, so its sums are the legs' at
  prices within their limits. The exceptions are IR25-1 (a chain not the position's) and IR25-3.
- **The twins against the scripts.** `withdraw_end_made` was checked against `KpfBiAnswerWithdraw` 213-427,
  `Bilateral::close_end_made` against `KpfBiAnswerClose` 220-443, `mark_end_made` against `KpfBiAnswerWithdrawBehind`
  223-436, and `Either::close_end_made` against `KpfBiAnswerCloseBehind` 228-424. In each, every unconditional sum,
  product and quotient of the script is made in the script's order (the reading of row kc beyond the rows, `kc < 1`,
  the `cut` computed for side A before side B's, `(fp + fp) / (fp + 1)` as `last_entry`). The outputs' arithmetic is
  made under the model's `ok`, which the script's implies. So no end a script answers RIGHT is called failing, and the
  loop never disputes an honest statement for want of a verdict. No finding.
- **`wrong_row` otherwise.** Rows carrying the position's own chains are judged by `row_judged_cut` and
  `fee_row_judged_cut`, the row answers' rules (`KpfStmtAnswerRow` 193 and `KpfBiAnswerRowHoldingFee` 189 take any
  point WRONG). A price at its own value and within its limit is right (`price_verdict` at a band of one price), so
  only rows are named, and the filter to odd points is a guard. No finding but IR25-1.
- **The loop.** A dispute of a dead point 0, not of the loop's own statement, is answered at the named row, or left to
  lapse (`bwatch.rs` 2488-2501; `bwatch_either.rs` 1194-1205). The loop's own dispute of a dead end chains no answer
  (3052-3055; `bwatch_either.rs` 774-777). The other model calls on a peer's statement in those duties (`wrong_point_at`
  at 2503, `end_right` at `bwatch_either.rs` 1207) run only after `judged` returned on the same inputs. No finding but
  IR25-1 and IR25-2.
- **`catch_unwind`.** No profile sets `panic = "abort"` (`Cargo.toml` 34-37). The closure holds no borrow of the
  watch's cells across the model's calls: the band's push (`band_kept`) comes after them, and a borrow is released on
  unwinding. So nothing is left half-written. The default hook prints each caught panic. No finding but IR25-5.
- **The pins.** The engine tests refuse a scale of `SCALE_MAX` + 1 through the pinned artifacts, so the pins carry the
  checks. The artifacts check was not run here.

## Fixes recommended

- IR25-1: `wrong_row` names no row the position's chains do not open (point 0 instead). The loop builds a row's answer
  before disputing it. At their next change, the close ends read the deepest step only of a trace found the position's.
- IR25-2: the position after a statement computed with the engine's arithmetic; the walk, the Indexer and
  `statement apply` under `unpanicked`.
- IR25-3: at the next change of `KpfBiAnswerCloseBehind`, `v` times `ok`; the paper narrowed.
- IR25-4: tests of IR25-1 and IR25-2 as above.
- IR25-5: the doc of `unpanicked` says what it wraps.

## Tests

No file of the repository was changed but this report. Run, four tests, passing:

`CARGO_BUILD_JOBS=2 cargo test --jobs 2 -p kpf-protocol --test auditIR24_scale`

The runs marked (e) above were temporary tests added to that file on its helpers, run alone and removed after. Each
verified its transactions as the file's `ok` and `refused` do.
