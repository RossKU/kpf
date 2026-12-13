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

**Fixed** (11 December 2026, `docs/DESIGN-LEG-OUT.md`, "As built", the corrections of review IR25; at every level, the
scripts now and beyond the deepest step).

- **The scripts.** The five ends read the last row only where its chain is the position's root, and zeros otherwise
  (`KpfBiAnswerWithdraw`, `KpfBiAnswerClose`, `KpfBiAnswerWithdrawBehind`, `KpfBiAnswerCloseBehind`,
  `KpfBiAnswerCloseLegsBehind`). The close ends read the legs' deepest step only of a trace found right so far (`kind`
  times `ok` is 3 only there; `KpfBiAnswerCloseLegsBehind` checks the root before its legs now), and the 249 mark end
  reads the piece (`u` times `ok`, review IR24-2's note) and the amount the side in the position pays (`pa`, the amount
  times `ok`) only so. Beyond the recommendation, because every number of a made-up last row failed the ends, not its
  price alone: B's close whose made-up row 2 says a gain of 2^63 - 2 (A's margin and the gain, in `KpfBiAnswerClose`)
  and A's withdrawal whose made-up last row keeps 2^63 - 1 whole for A (the floor's sum, in `KpfBiAnswerWithdraw`), each
  taken by `KpfBiState`, failed before any deepest step; with `x` times `ok` alone they were left dead at point 0, their
  dispute lapsing and the position held at no cost. The amount: the 249 state scripts hold a step's amount only beside
  the row's gain (`mo = margin + gain - amount`), so that a row read as zeros asks the amount read so too (a step whose
  made-up row says a gain of -(2^63 - 2) and the amount the same is taken). So a trace whose last row is not the
  position's is WRONG at point 0 whatever it says; one whose last row is, and whose numbers fail an end, is answered at
  a row of the position's own chain, which anyone opens. Bytes: 3,964 to 3,972, 4,077 to 4,088, 4,512 to 4,535, 3,819 to
  3,823 and 5,204 to 5,200; the deepest stacks 125, 122, 121, 122 and 129, as before.
- **The model.** The twins as the scripts: `Bilateral::withdraw_end_fails` and `close_end_fails`,
  `Either::mark_end_fails` and `close_end_fails` read the last row only where it carries the root, the deepest step, the
  piece, the amount and the units said only of a trace found right so far (the 249 twins take the stater's key now: the
  script's `ok` holds it there). `end_right`, both forms, is WRONG of a trace whose last row does not carry the root
  before it reads any number of it. `wrong_row`, both forms, names no row where the last row carries neither the root
  nor the seed: none of its rows is one the position's chains open, and `wrong_point_band` names point 0, which the ends
  now answer WRONG.
- **The loop.** `dispute_and_answer` (`bwatch.rs`) and `dispute` (`bwatch_either.rs`) build the answer of an end or a
  row first (`answer_first`: the dispute built and not sent, the answer built on its output) and dispute the point only
  where that answer is built WRONG. Where it is not built (a row no chain of the position opens) or is RIGHT: of an end
  no verdict answers, point 0 is disputed instead, which nobody answers either way (it lapses, both bonds back);
  otherwise nothing is sent, an alarm, and the statement is judged again a round later. The loop sends no dispute it
  cannot answer WRONG but that lapse.
- **Tests.** `crates/kpf-protocol/tests/auditIR25_dead.rs`: `ir25_1_a_trace_not_the_positions_183` (the sequence above,
  the close of a gain of 2^63 - 2 on the position's chain and on a made-up one, the withdrawal keeping 2^63 - 1 whole)
  and `ir25_1_a_trace_not_the_positions_249` (one leg and two, and the step of the amount); `kpf-cli`'s
  `bwatch::tests::ir25_1_a_trace_not_the_positions_is_disputed_where_it_is_answered` and its twin of the 249 form in
  `bwatch::either::tests`. Run as
  `CARGO_BUILD_JOBS=2 cargo test --jobs 2 -p kpf-protocol --test auditIR25_dead`.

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

**Fixed** (11 December 2026, the corrections of review IR25).

- **The model.** `took_at`, `took_out_at`, `took_cut_at` and `step_after`, and so `after_of` and `after_of_kind`, by the
  engine's arithmetic: `None` where a number passes 64 bits (`cut_piece_checked` beside `cut_piece`); `part_pays` and
  `out_pays` without a panic. The 249 walk's piece (`Either::mark_next_at`, which `mark_next_cut` calls, and
  `legs_mark_next_scripted`) by `worth_checked`.
- **The loop, the Indexer and `statement apply`.** The walk reads each spent object under `unpanicked`
  (`read_chain`): a panic is an alarm and the object is moved aside to `spent/`, read no more; a spent statement of the
  183 form whose spender made an output not rebuilt (its position after past 64 bits among them) is moved aside the
  same, with its alarm, since what it made hangs on the statement and the transaction alone. The Indexer reads each
  spent object's `candidates` under it (`bsync`): what it made is left unread and said in the line, and the object goes
  to `spent/` as every spent one. `statement apply` reads the position after under it: a warning, and the statement
  applied as stated.
- **Is such a statement one a script takes?** Taken, yes; failing at its apply, no. On the 183 form `KpfBiState`
  computes the position after of every statement that has one (a withdrawal, a part, a leg out, a step) itself, by the
  engine's arithmetic, of the units and the scale said, and takes none past 64 bits; `KpfStmtApply` pays the outputs as
  stated. The model's position after passed 64 bits on numbers no script computes: a close's (a close has none: the
  model computed a withdrawal's of it, for the walk's candidates) and a leg out's piece of the leg's own size and scale
  (the script's is of the units and the scale said: the review's 46 KAS). On the 249 form the apply computes the move
  from the leg's own size and scale at the row's price: a price far past the leg's limit fails it (2^62 does), as the
  model's mark now has no position after there; such a statement is wrong at its row, and one that stood unapplied is
  given back at its grid step (`KpfBiApplyWithdrawBehind.back`, the stater paying). No state or apply script is changed
  for it.
- **Tests.** `auditIR25_dead`'s `ir25_2_the_position_after_of_any_number` (the review's two statements taken by
  `KpfBiState`, their position after none, no panic; every statement of review IR24's sweep on both forms judged at its
  own prices and its position after computed); `kpf-cli`'s
  `bwatch::tests::ir25_2_a_statement_past_64_bits_is_read_without_a_panic` (B's close of a gain of 2^63 - 2 and B's own
  dispute of it read by `made_of`: the point disputed made, no panic).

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

**Fixed** (11 December 2026, the corrections of review IR25). `KpfBiAnswerCloseBehind` reads the units and the scale
said only of a trace found right so far (`v` times `ok`, after 237-241 and the rule of the kind); its row too only where
its chain is the position's (IR25-1). The model's `Either::close_end_made` the same, with the three conditions the
script's `ok` holds there that the twin did not count (the stater the other side's key, the side in the position, the
side below its maintenance less the tolerance). 3,819 to 3,823 bytes, 122 deep as before. The paper's "a scale or a cut
said past 64 bits is refused at the statement" is narrowed to a part, a step and a leg out (`docs/DESIGN-LEG-OUT.md`,
the corrections of review IR24 and IR25). Test: `auditIR25_dead`'s
`ir25_3_the_whole_refusal_reads_no_unit_of_a_trace_found_wrong` (the sequence above: taken, its end WRONG at point 0 in
the model and at the engine).

## IR25-4 (note): what the new tests reach

- `ir24_1_the_model_judges_every_number_without_a_panic` makes `end_judged`, `end_right`, the state refusals and
  `wrong_point_at`. It does not reach `after_of_kind`, which panics on numbers it writes: the last row's gain at
  2^63 - 1 or -(2^63 - 1) in a close passes 64 bits in `took_at` (c; IR25-2). It passes honest prices as the bands,
  where `judged` passes the statement's own.
- In `ir24_1_the_scale_and_the_cut_183` the edge of a scale of nothing was refused before the fix too (a division by
  nothing at `u / sc`; the model's `sc <= 0`). It does not pin the new check; `SCALE_MAX` + 1 and below nothing do.
- No test has a dead end whose trace is not the position's (IR25-1). `kpf-cli`'s test runs `judged` and `unpanicked`
  alone, not the dispute and answer of a dead end, nor the walk.

**Fixed** (11 December 2026). `auditIR25_dead` calls `after_of_kind` (and the 249 walk's `mark_next_cut`,
`step_next_at`, `legs_step_next`, `legs_mark_next_tk`) on the review's two statements and on every statement of review
IR24's sweep, and judges each at its own prices as `judged` does, holding every row `wrong_row` names to one the
position's chains or the seed open (`ir25_2_the_position_after_of_any_number`); `ir25_4_the_scale_check_alone_refuses`
pins the scale check by a case it alone refuses: a step of each state script cutting one unit (its piece nothing at both
scales, its outputs the same) said at `SCALE_MAX` (taken) and at `SCALE_MAX` + 1 (refused, the model naming the scale).
`kpf-cli`'s `ir25_1_a_trace_not_the_positions_is_disputed_where_it_is_answered` (`bwatch`, and its twin of the 249 form
in `bwatch::either`, a close of a made-up row behind a reserve) runs the review's statement through the loop's dispute
flow: judged at point 0, its answer built first and the dispute of point 0 and that answer taken by the engine; the
row the model named before not disputed (its answer not built), and of an end no verdict answers point 0 instead.
`ir25_2_a_statement_past_64_bits_is_read_without_a_panic` reads a spent statement through `made_of`.

## IR25-5 (note): `unpanicked`'s reach

`bwatch.rs` 1219-1221 says a panic in judging is caught "never a round stopped on a peer's statement", and the commit
says "so that no peer's statement stops a round". Only `judged` (both forms) and the end checks of the disputed-point
duties are wrapped; the walk is not (IR25-2). A panic it catches leaves the statement undisputed every round until its
last time, with an alarm each round: a backstop, not a verdict.

**Fixed** (11 December 2026). `unpanicked` says the panic alone, and its doc names what it wraps and what each caller
does with a panic: the judging of a statement (`judged`, both forms, said by `judging_failed`) and the end checks of a
disputed point's duties, the walk (`made_of` in `read_chain`, the object moved aside), the Indexer's `candidates`
(`bsync`) and `statement apply`'s position after: a backstop, not a verdict.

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
