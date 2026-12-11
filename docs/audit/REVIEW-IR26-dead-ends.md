# Review IR26: the fixes of review IR25 and the loop's token duties, adversarially (11 December 2026)

**Scope.** (A) The fixes of review IR25, commits `2a346ec` and `0f5a9c5` on `par/legout`, as
`docs/audit/REVIEW-IR25-scale-fixes.md` ("Fixed" under each finding) and `docs/DESIGN-LEG-OUT.md` ("The corrections of
review IR25") describe them: the five ends that read the last row only where its chain is the position's root
(`KpfBiAnswerWithdraw`, `KpfBiAnswerClose`, `KpfBiAnswerWithdrawBehind`, `KpfBiAnswerCloseBehind`,
`KpfBiAnswerCloseLegsBehind`), the deepest step read only where `kind * ok == 3`, the 249 mark end's `u * ok` and
`pa * ok`, `KpfBiAnswerCloseBehind`'s `v * ok`; their twins (`Bilateral::withdraw_end_made`, `close_end_made`,
`Either::mark_end_made`, `close_end_made`), `end_right` and `wrong_row` of both forms; the loop's `answer_first`
(`bwatch.rs`, `bwatch_either.rs`); the position after by the engine's arithmetic (`took_at`, `took_out_at`,
`took_cut_at`, `step_after`, the 249 walk's piece) and `unpanicked` around the walk, the Indexer and `statement apply`.
(B) The loop's token duties merged from main (`a864db7`, `crates/kpf-cli/src/bwatch_token.rs` and its calls in
`bwatch.rs`, the merge `8314e53`): whether a peer's token statement or object panics the loop or the Indexer, or makes
the honest loop send a dispute it cannot answer. Nothing was sent to a node.

Attacked as A and B (each side as stater and as the side that stays), a stranger, and the reserve behind a side.

Marks: **(r)** read from the file and lines named; **(e)** run at the engine, each transaction verified as the
project's engine tests verify them, with temporary tests built on the helpers of `auditIR25_dead` and `auditTK1_token`
and removed after (the run's numbers are quoted); **(c)** computed here. Books as those files build them (reference
terms: maintenance 500 bp, tolerance 50 bp, liquidation fee 50 bp, one unit 10^8 base units, 10 KAS a unit at entry).

## The verdict on the fixes

The script changes are right. On every one of the five ends a trace whose last row does not carry the root is read as
zeros, and no sum, product or quotient left on that path passes 64 bits or divides by nothing, whatever the stater
wrote in any other field: point 0 of such a trace is WRONG on every end, kind and form. `ok` is 0 or 1 wherever it
multiplies, so `kind * ok == 3`, `u * ok`, `pa * ok` and `v * ok` read the stater's numbers only of a trace found right
so far; no honest statement is answered WRONG and no forged one RIGHT for it. The twins follow the changed lines in
their scripts' order, and `wrong_row` names no row whose chain the position's chains do not open.

Three High are found around them. One is IR24-1's backstop: the model's verdict of a close or a whole liquidation on the
183 form computes a difference its script does not, and panics on a gain the stater writes (IR26-1). `unpanicked`
catches it, so the statement is never disputed, and the loop's own keep job applies it. Two are on the token form, which
the merge brings in without the treatment reviews IR24 and IR25 gave the other forms: its end model panics outside
`unpanicked` and ends the process at every round (IR26-2), and its loop disputes a row only the stater can open, as
IR25-1 did (IR26-3). Two Medium leave a dispute that can only lapse: the 249 loop opens a row by its place, not its
chain (IR26-4), and an end's answer is about 100 bytes larger than its statement, so a statement padded to the standard
mass has an end nobody can relay (IR26-5). Two notes (IR26-6, IR26-7).

## What to change

1. **The 183 end model panics on a gain of -(2^63 - 1), and a caught panic leaves the lie undisputed and applied**
   (IR26-1, high). `Bilateral::ended` computes what the pot cannot pay A as its script does (only where A's margin and
   gain pass the pot); every verdict function reached after a twin says "not failing" is held to the twin's arithmetic;
   and the loop never applies a statement whose judging failed.
2. **The token end model panics outside `unpanicked`** (IR26-2, high). `TokenPosition::core` by the engine's arithmetic,
   with a dead-end verdict; the token loop's judging under `unpanicked` with item 1's rule; at its next change,
   `KpfBiAnswerCloseToken` reads the last row only where its chain is the root.
3. **The token loop disputes a row only its stater opens** (IR26-3, high). Judge a token statement's rows by the chain
   check of `thin::Position::rows_wrong_point_priced` (the row after the last row of another chain), build the answer
   before the dispute (`answer_first`), and open a row by its chain.
4. **The 249 loop opens a row by its place** (IR26-4, medium). `bwatch_either::row_answer_built` opens a row by the
   position's chain that hashes to it, as `bilateral_cmds::opening_bilateral` does; at its next change,
   `KpfBiAnswerCloseLegsBehind` checks the count before its legs.
5. **An end's answer passes the standard mass where its statement does not** (IR26-5, medium). `answer_first` holds the
   answer to the standard masses, and disputes the first row wrong where the end's answer passes them.
6. **A spent 249 statement not rebuilt stays in the folder** (IR26-6, note).
7. **The tests do not reach a close with no cut at the edges, nor the token loop** (IR26-7, note).

## Summary

| | Severity | One line |
|---|---|---|
| IR26-1 | high (outside the fixes; reached through IR24-1's backstop) | `Bilateral::ended` (`bilateral.rs` 2778-2779) computes `raw - pot` whatever `raw` is; `KpfBiAnswerClose` computes `am - pot` only where `am > pot` (304-310). A close or whole liquidation on the position's own chain whose last row says a gain of -(2^63 - 1) is taken by `KpfBiState` (453: no row read), not failing by the twin, and panics `end_right` (`liq_end_right` 2847). `judged` (`bwatch.rs` 1237-1238) catches it; duty 1 alarms and goes on (2372-2379) without writing it in `wrong`, so the keep job applies it (2610-2630). (e): point 0 RIGHT taken, WRONG refused; row 2 WRONG taken |
| IR26-2 | high (outside the fixes: `a864db7`) | `TokenPosition::core` (`token.rs` 341-367) in plain `i64` on the last row's numbers; `KpfBiStateToken` reads no row (193-202). The token loop's `judged` (`bwatch_token.rs` 259-260, through `exact` 224-227 and `end_right` 468-472) and its duty 2 (623, 626) are not under `unpanicked`, nor is `token::duties` (`bwatch.rs` 2644). (e): B's close with the token row's gain -(2^63 - 1): taken; `end_right` panicked at `token.rs` 342 |
| IR26-3 | high (outside the fixes: `a864db7`; IR25-1's class) | `exact` (`bwatch_token.rs` 224-240) judges row i only by its place (`chain_before(i - 1)`, `legs[i - 1]`); `dispute` (342-365) sends the dispute before any answer; `answer` (380) builds the row's answer by place. (e): B's close with row 1 made of a leg of B's own and the token row on the root: taken, its end RIGHT; row 1 not opened by place; B's answer of row 1 RIGHT taken; the token row answered WRONG taken. B is paid the whole coin pot and all of A's tokens |
| IR26-4 | medium (the IR25-1 loop fix on the 249 form) | `row_answer_built` (`bwatch_either.rs` 854-873) opens row i with `chain_before(i - 1)` and leg i; `wrong_row` names the row after a row of another chain, which a trace of more rows than legs carries at another place. `KpfBiAnswerCloseLegsBehind` reads the deepest step (257) before its count check (291). (e): a liquidation of two legs behind a reserve, three rows: taken, dead; row 2 named; not built by place; WRONG taken with leg 1's opening. The loop disputes point 0: a lapse, the position held at no cost |
| IR26-5 | medium (the IR25-1 loop fix) | `answer_first` (`bwatch.rs` 3115-3137) builds the answer and holds it to no mass (`ODraft::finish`, `oracle_build.rs` 440-478); no state script holds the length of `said`. (c): the end's answer is 101 bytes longer than its statement; a liquidation padded with 169 seed rows: statement 24,900 bytes (transient 99,600), its point 0 answer 25,001 (transient 100,004). The dispute is sent, its answer not relayed: a lapse |
| IR26-6 | note | A spent 249 statement whose spender's output is not rebuilt is alarmed each round and left in the folder (`bwatch.rs` 5208 moves aside the 183 form only); the duties go on |
| IR26-7 | note | `auditIR25_dead`'s sweep says a cut in every close and liquidation but at places 7 and 10 of the value 0, so `ended` is never reached with a number at the edge; no test of the token loop's judging of a peer's statement at the edges or of a row of another chain |

---

## IR26-1 (high, outside the fixes): a gain the 183 end model cannot count leaves the lie undisputed

**Path (r).** `wrong_point_band` (`bilateral.rs` 2929-2937) asks `end_judged` (2877-2880): the twin
(`close_end_made`) and, where it says the script does not fail, `end_right`. Of a close or a whole liquidation,
`end_right` calls `liq_end_right` (2841-2861), which calls `ended` (2768). `ended` reads the last row of the root's chain
and computes, in plain `i64`:

- `raw = self.a_margin + last.gain` (2778), which the twin computes too (`engine::add`);
- `owed = (raw - pot).max(0)` (2779), which no script computes where `raw` is below the pot: `KpfBiAnswerClose`
  computes `am - pot` only inside `if (am > pot)` (304-310), and the twin the same.

With the last row's gain -(2^63 - 1) and B's margin 2 sompi or more, `raw - pot` is below -(2^63 - 1) and the model
panics ("attempt to subtract with overflow"). The script does not fail: A's margin and the gain fit, `lack` is
`0 - am`, and every later number is within 64 bits.

`KpfBiState` reads no row of a close or of a liquidation that is no step (453), so the stater writes this gain freely,
on the position's own chain. `judged` (`bwatch.rs` 1237-1238) runs the model under `unpanicked`, so the panic is an
`Err`: duty 1 says an alarm, retries later and goes on (2372-2379), and the statement is not written in `wrong`. The keep
job holds back only what is in `wrong` or `state.wrong` (2610-2617), so a dispute period after the statement landed
(and `apply_delay` more), the loop applies it itself (2620-2630). Duty 2 reads the same `Err` as no verdict
(`wrong_at` is `None`, `whole_right` false) and answers nothing.

**Sequence (e).** P: A long 10 of M0 at 10, short 5 of M1 at 20, A 30 KAS and B 30 KAS (`auditIR25_dead`'s `pos_legs`).

| Statement | Step | Result |
|---|---|---|
| B's close of B at the entry prices, row 2's gain written -(2^63 - 1), one entry the pot to B | `KpfBiState` | taken |
| | `close_end_fails` | false |
| | `end_judged`, `wrong_point_at` (its own prices, as `judged` calls it) | panicked, `bilateral.rs` 2779, "attempt to subtract with overflow" |
| | point 0 disputed, `KpfBiAnswerClose` WRONG / RIGHT | refused (input 1) / taken |
| | row 2 disputed at point 0, answered WRONG by `KpfStmtAnswerRow` with the position's leg 2 | taken |
| B's liquidation of A, the same trace and entry | each step as above | the same |

**What it does.**

1. A's loop judges the statement every round, its judging panics every round, and it is never disputed. The alarm says
   "it is not disputed this round, and is judged again later".
2. The dispute period ends. B applies it (`KpfStmtApply`), or A's own keep job does: the whole pot to B.
3. Anyone who disputes point 0 by hand loses its bond: B answers RIGHT, since the end is right on its last row. The
   statement is wrong at row 2 alone, which anyone answers WRONG; the model never gets there.

Before review IR24 the same statement ended the loop's process; `unpanicked` turned that into silence. Review IR25-5
called the catch "a backstop, not a verdict"; the keep job treats it as a verdict of RIGHT.

`line_at` and `line_parts` (2708-2712, 2681-2685) compute the same `raw - pot`; they are reached only of a withdrawal or
a step, whose last row's gain `KpfBiState` holds beside the margins (396-401), so `raw` is not below nothing there (r).

**Correction (recommended).**

- **The model.** `ended` computes `owed` only where `raw > pot`, as the script does (or by `engine::sub`, `None` a
  failure the twin would then have to name too). Every function `end_right` reaches after a twin returned "not
  failing" (`ended`, `take_end_right`, `step_end_right`, `line_at`, `whole_refused` and their helpers, both forms)
  computes only what the twin computed, or by the engine's arithmetic.
- **The loop.** A statement whose judging failed (`judging_failed`) is written in `wrong` as "its judging failed", so
  that no keep job applies it, and the alarm says the last time to dispute it by hand.
- **Tests.** The sequence above, both kinds, on both forms; and `auditIR25_dead`'s sweep with every value of `EDGES` at
  every field of a close and of a whole liquidation that says no cut, on the root's chain, both sides: `end_judged` and
  `wrong_point_at` with no panic. Run as `CARGO_BUILD_JOBS=2 cargo test --jobs 2 -p kpf-protocol --test auditIR25_dead`.

**Fixed** (11 December 2026, `docs/DESIGN-LEG-OUT.md`, "As built", the corrections of review IR26).

- **The model: every verdict function past its twin mirrors its script.** The audit covered every function a verdict
  reaches once a twin says the script does not fail, of every form, and the row verdicts, for the class of this finding
  (a sum, a difference, a product or a quotient the script does not make, or makes otherwise):
  - `Bilateral::ended` counts as `KpfBiAnswerClose` does (`close_lines`): what the pot cannot pay A only where A's margin
    and gain pass it, what A's margin cannot pay B only where they are below nothing, each step by the engine's
    arithmetic; the whole's refusal from the same measures (`whole_refused_by`, each leg's deepest step by
    `engine::worth`). Beyond the review's list: `whole_refused`, reached by a liquidation, took the side's line from
    `line_parts`, which computed `raw - pot` too, and panicked on the same gain.
  - `take_end_right` and `step_end_right` count the side's line and the other side's as `KpfBiAnswerWithdraw` does
    (`withdraw_lines`, `other_line`: its `cut`, taken off what the side keeps whole beside the pot, `sx`), each sum,
    difference and fee by the engine's arithmetic, no longer through `line_at`, whose `raw - pot` and what the side
    keeps whole less it are the script's sums in another order. As the review reads it, that was not reached by a
    statement `KpfBiState` takes now (it holds A's margin and gain within the pot); the model no longer leans on it.
    `line_parts`, `line_at` and `due_by`, the tool's, count in 128 bits.
  - The row verdicts (`thin::row_judged_cut`, `bilateral::fee_row_judged_cut`) in the row answers' order: the row
    before's sums plus the leg's, and the cut leg's `size - u`, by the engine's arithmetic (`row_after_cut_checked`,
    `fee_row_after_cut_checked`), no verdict where one passes 64 bits, as the row answers fail there; the cut's bounds
    after them. Before, a row whose row before said a sum near 2^63 panicked the model's row judge, which the loop calls
    outside `unpanicked` in answering a disputed row and in a shield (a row after a wrong one, so never the first wrong
    row named).
  - The 249 form: `Either::mark_end_script` (`KpfBiAnswerWithdrawBehind`: a mark, a part, a leg out and a step, of one
    leg or several) and `Either::close_end_script` (`KpfBiAnswerCloseBehind` of one leg, `KpfBiAnswerCloseLegsBehind` of
    several) make the script's checks and arithmetic line by line, on `said` as the statement shows it, by the engine's
    arithmetic: `None` where the script fails whatever verdict it is given, else its verdict. `end_judged`, `end_right`,
    `mark_end_right`, `step_end_right`, `mark_end_fails` and `close_end_fails` are these, the twin and the verdict one
    (`legs_mark_end_right` and `legs_step_end_right` go). What diverged, beside the plain 64 bits after the twins: the
    one leg's whole refusal counted the leg's own units and scale where the script reads those said, so that such a
    liquidation was called WRONG at point 0 where the script answers it RIGHT; a mark or a step was held to its leg's
    size and its piece to the leg's own scale, which the end does not hold (row 1's answer does); the twins made the
    outputs' arithmetic where the script does not. `step_restores` and `whole_refused`, the tool's, make no panic.
  - The token form: IR26-2.
- **The loop.** `judged` (all three forms) says why it holds no verdict (`Unjudged`): its judging failed (a panic
  caught), or a price is not judged yet. Duty 1 writes a statement whose judging failed among what the round judged
  wrong ("not disputed: its judging failed, and the loop does not apply it"), kept across rounds as any, so that no keep
  job applies it, and an alarm says its last time to dispute by hand (`failed_kept`). It is not disputed at point 0: with
  no verdict the loop does not know that point's answer, and it sends no dispute it cannot answer WRONG. Duty 2 answers
  none of the ends and rows of a statement whose judging failed (a price still by the committee's note); the 249 duty's
  end check after such a judging, outside `unpanicked`, is under it now.
- **Tests.** `crates/kpf-protocol/tests/auditIR26_dead.rs`: `ir26_1_a_gain_past_the_pot_183` (the sequence above, the
  close and the liquidation: judged without a panic, their end RIGHT on its last row and row 2 named; point 0 RIGHT
  taken and WRONG refused, row 2 WRONG taken, at the engine) and `ir26_1_the_sweep_of_ends_with_no_cut_183` (every value
  of `EDGES` at every field of a close and of a whole liquidation that says no cut, on the root's chain, both sides, of
  two legs and of one: 448 ends, the model's verdicts made without a panic and each held to the engine, the model's
  verdict taken and the other refused, neither where it has none: 127 RIGHT, 36 answered by neither verdict, the rest
  WRONG); the 249 form's in `auditIR26_behind.rs` (`ir26_1_the_249_ends_mirror_their_scripts` and
  `ir26_1_the_249_marks_and_steps_mirror_their_script`: closes and whole liquidations that say no cut, marks, parts and
  steps, of one leg and of two, every edge in every place a stater writes, judged without a panic and point 0 answered
  at the engine as the model says: 576 ends, 302 RIGHT, 33 answered by neither verdict; 552 marks and steps, 234 RIGHT,
  105 by neither; `ir26_1_the_one_legs_whole_refusal_reads_the_units_said`); `kpf-cli`'s
  `bwatch::tests::ir26_1_a_gain_past_the_pot_is_judged_and_a_failed_judging_never_applied` (judged at row 2; a failed
  judging written among what the round judged wrong, never applied). Run as
  `CARGO_BUILD_JOBS=2 cargo test --jobs 2 -p kpf-protocol --test auditIR26_dead`.

## IR26-2 (high, outside the fixes): a token statement ends the loop at every round

**Path (r).** `TokenPosition::core` (`token.rs` 330-415), which `ended`, `end_right` and `answer_u` call, reads the last
row and computes in plain `i64`: `x.a_margin.checked_add(last.gain)?` (341), then `raw - pot` (342), `extra -= owed`,
`sm + tk - tlack` (362), `rate_up(worth_s, rate_lo) + extra` (367) and more, on the stater's gain, notionals and what
each side keeps whole, whatever the row's chain. `KpfBiStateToken` reads `said`'s form and the side (193-202), and a row
only of an exit (240): any trace is taken.

The token loop's duty 1 calls `judged` (`bwatch_token.rs` 259), whose first line is `exact(on, st, tk, 0)` (224-227),
`on.end_right(...)`. Duty 2 calls `judged` and `exact` again (623, 626). None of them is under `unpanicked`, nor is
`token::duties` (`bwatch.rs` 2644). `round`'s callers take an `Err` as an alarm (530, 602); a panic ends the process. The
statement's file stays in the folder, so every start ends the same way.

**Sequence (e).** P183-T (`auditTK1_token`'s: A long 10 at 10 against B, margins 10 and 10 KAS, 100 of A's tokens at a
cap of 0.5 KAS a token with a haircut of 30 %). B's close of B at 10 and 0.5 KAS (`token_close`), the token row's gain
written -(2^63 - 1): `KpfBiStateToken` took it; `end_right` panicked at `token.rs` 342, "attempt to subtract with
overflow".

**What it does.**

1. B states it once. A's loop reads it (`token::made_of`), and its next round panics in the token duties.
2. That round's state is never written (`state.write`, `bwatch.rs` 2815, is the round's last line), and its alarms
   are never printed (2801-2803): the disputes it sent are not kept, and the duties after the token duties (the taker,
   liquidations, the sort's out) never run. Every restart does the same.
3. Nobody disputes the statement; B applies it after the dispute period, with the outputs it wrote.

`KpfBiAnswerCloseToken` reads the last row whatever its chain (247-249), as the five ends did before review IR25-1, and
the token form has no dead-end verdict: once `core` no longer panics, such an end is answered by neither verdict, the
loop disputes point 0 and its WRONG answer is refused, a lapse, the position held at no cost.

**Correction (recommended).** `core` by the engine's arithmetic (`None` where a number passes 64 bits), and a dead-end
verdict for the token form (`end_judged`), answered at a row the position's chains open, as reviews IR24-1 and IR25-1
did on the other forms. The token loop's judging under `unpanicked`, with IR26-1's rule (never applied where its judging
failed). At its next change, `KpfBiAnswerCloseToken` reads the last row only where its chain is the root. Tests: the
sequence above through `judged` (with no node), and the edges of IR26-1's sweep on a token position.

**Fixed** (11 December 2026, `docs/DESIGN-LEG-OUT.md`, "As built", the corrections of review IR26; and
`docs/DESIGN-TOKEN-LIVE.md`, "The corrections of review IR26 on the token form"; the script now).

- **The script.** `KpfBiAnswerCloseToken` reads the last row only where its chain is the root, zeros otherwise, as the
  five ends of review IR25-1: a trace whose last row is not the position's is WRONG at point 0, whatever it says. 5,689
  to 5,705 bytes.
- **The model.** `TokenPosition::core` counts as the script does, each sum and difference by the engine's arithmetic:
  `None` where a number passes 64 bits, which fails the script whatever verdict it is given, and never a panic (what
  the pot cannot pay A only where A's margin and gain pass it; what is owed beyond the coins counted whatever the stater,
  as the script counts it). The dead-end verdict: `end_judged` (no verdict where `core` has none), `wrong_row` (the
  chain check, `chain_wrong`, then each row in order: a futures row by `KpfStmtAnswerRow`'s rule, the token row by
  `token_row_right`), naming only a row the position's own chains open, or none where the last row carries neither the
  root nor the seed.
- **The loop.** The token loop's `judged` runs under `unpanicked`, with IR26-1's rule: a statement whose judging failed
  is written among what the round judged wrong, never applied, said with its last time to dispute by hand. The end is
  judged first, its point 0 where WRONG, its first wrong row where no verdict answers it (point 0, which lapses, where
  none is). Duty 2's exact verdicts run under `unpanicked` too, and `token::duties` itself in the round (a backstop: the
  duties after it run).
- **Tests.** `crates/kpf-protocol/tests/auditIR26_dead.rs`: `ir26_2_a_token_end_past_64_bits` (the sequence above, judged
  WRONG at point 0 without a panic and so answered at the engine; a gain of 2^63 - 1, no verdict, the token row named
  and answered WRONG; a last row of another chain WRONG at point 0) and `ir26_2_the_sweep_of_token_ends` (every value of
  the edges at every field a stater writes into a token end, a close and a liquidation of either side, each held to the
  engine); `kpf-cli`'s `bwatch::token::tests::ir26_2_and_3_a_token_statement_is_judged_without_a_panic_and_by_its_chain`
  (the sequence above through `judged`, with no node).

## IR26-3 (high, outside the fixes): the token loop disputes a row only its stater can answer

**Path (r).** `exact` (`bwatch_token.rs` 224-240) judges row i (i up to the futures legs) by
`row_judged_cut(.., &on.x.chain_before(i - 1), &on.x.legs[i - 1], ..)`: the leg of that place. Where that leg does not
open the row's chain it returns `None`, and `exact` calls the row wrong. `judged` names the first such row (266-269).
`dispute` (342-365) sends the dispute, then `answer` (367) builds the row's answer by the same place (380), which
`answer_row_at` refuses to build ("do not open the row's chain"). The 183 model names instead the row after the last row
of another chain, which the position's own chain opens (`thin.rs` 2112-2115), and the loop of the 183 form builds an
answer before disputing (review IR25-1); the token loop has neither.

`KpfStmtAnswerRow` opens a row with whatever chain and leg its answerer shows (234-239). `KpfBiAnswerCloseToken` reads
the last row and holds only that the chain shown with the token leg hashes to the root (231): it does not hold the row
before to that chain. So a trace with a row made of a leg of the stater's own, followed by rows that carry the
position's chains again, has its end RIGHT, and its made-up row RIGHT for its stater alone.

**Sequence (e).** P183-T. B's close of B: row 1 made of a leg L of B's own (its own market and committee, A long 10 at an
entry of 10, the row at 1 KAS: A's gain -90 KAS), the token row after it at 0.5 KAS with the root's chain; the outputs
as `TokenPosition::ended` computes them of these rows: B 20 KAS, the vault note 100 units to B (the honest close at 10:
10 KAS each, no unit).

| Step | Result |
|---|---|
| `KpfBiStateToken` | taken |
| `end_right` | true |
| row 1 by its place, as `exact` judges it | `None`: the loop names point 1 |
| the token row, `token_row_right` | false |
| point 1 disputed; the loop's answer (leg 1 by place) | not built |
| point 1 answered RIGHT by B with L | taken |
| point 3 (the token row) answered WRONG by `KpfBiAnswerPriceToken` | taken |

**What it does.** A's loop disputes row 1 and cannot answer it. B answers RIGHT: the loop's bond is lost, half of it to
B. The loop stops the position (`bwatch_token.rs` 495-505), and B applies the statement: the whole coin pot and all 100
of A's tokens to B. A's tokens count 35 KAS; A loses them and its 10 KAS margin.

**Correction (recommended).** Judge a token statement's rows as the 183 model does: the chain check of
`rows_wrong_point_priced` over the position's chains and the token leg (the row after the last row of another chain,
here the token row, which `KpfBiAnswerPriceToken` answers WRONG), then each row in order. Build the answer before the
dispute (`answer_first`, as `bwatch.rs` 3115), and open a row by the chain that hashes to it. Test: the sequence above
through the token loop's judging and dispute, with no node.

**Fixed** (11 December 2026, the corrections of review IR26).

- **The model.** `TokenPosition::chain_wrong` is `rows_wrong_point_priced`'s chain check over the position's chains, the
  token leg the last (`chains`); `opening` finds the chain before a row's chain and its leg among them (the seed's a
  row wrong with no leg); `row_by_chain` judges a row opened so, whatever its place. `token_build::row_opened` opens a
  row that carries the root by the chain of the other legs and the token leg, whatever its place, for
  `token_answer_point` and `point_verdict`.
- **The loop.** `judged` runs the chain check after the end and before the rows and prices in order, and judges each
  row by its chain. `dispute` builds the answer first (`answer_first`, as the 183 form's): the point disputed only where
  its answer is built WRONG (within a node's standard masses: IR26-5); of an end no verdict answers, point 0 where the
  row's is not. `answer_built` opens a row by the position's chain that hashes to it: a futures leg's row by
  `KpfStmtAnswerRow`, the root's by `KpfBiAnswerPriceToken`, the seed's with no leg; where none does, the row is not
  answered, and so not disputed.
- **Tests.** `auditIR26_dead`'s `ir26_3_a_token_row_of_another_chain` (the sequence above: taken, its end RIGHT; the
  token row named, opened by the position's chain and answered WRONG at the engine; row 1 opened by no chain of the
  position); `kpf-cli`'s `bwatch::token::tests::ir26_2_and_3_...` (judged at the token row, its answer built first and
  WRONG, the dispute and the answer as the loop builds them taken by the engine; row 1 not disputed).

## IR26-4 (medium, the IR25-1 loop fix on the 249 form): a row the 249 loop cannot open, so point 0 lapses

**Path (r).** `row_answer_built` (`bwatch_either.rs` 854-873) opens row i with `chain_before(i - 1)` and leg i, its
place. `wrong_row` (`either.rs` 1717-1731) names, after a row of another chain, the row after it, which carries the
position's own chain counted from the end (`own(k)`, `thin.rs` 2112): where the trace has more rows than the position
has legs, that is a chain of another place. The 183 loop opens a row by searching the position's chains
(`opening_bilateral`, `bilateral_cmds.rs` 2540-2551); the 249 loop does not, so `answer_first` (`bwatch_either.rs`
793-822) finds the answer not built and, the end being dead, disputes point 0, which nobody answers.

`KpfBiAnswerCloseLegsBehind` reads the legs' deepest step where `kind * ok == 3` (257), `ok` holding the cut and the
root only; the count is checked after (291). So a trace of the root whose rows are more than the legs reads a row that is
not its leg's. (`KpfBiAnswerClose` checks the count before, so the 183 form has no such dead end; the last row's own
numbers make one on either form.)

**Sequence (e).** B behind R, A long in the position: 10 of M0 at 10 and 5 of M1 at 20. B's liquidation of A at 9.00 and
18 (`end_behind_at`), its trace written again as three rows: a row made of a leg of B's own (price 2^62), then the two
rows of the trace.

| Step | Result |
|---|---|
| `KpfBiStateLegsBehind` | taken (a liquidation's note reads no row) |
| `close_end_fails` / `end_judged` | true / `None` (leg 1's deepest step at row 1's price, 9 x 2^62) |
| `wrong_row`, `wrong_point_at` (its own prices) | `Some(3)`, `Some(3)`: row 2 |
| point 0, `KpfBiAnswerCloseLegsBehind` WRONG / RIGHT | refused / refused (input 1) |
| row 2 by its place (`chain_before(1)`, leg 2), as `row_answer_built` builds it | not built |
| row 2 by the chain that opens it (the seed and leg 1) | WRONG, taken |
| row 1 RIGHT by B with its own leg | taken |

**What it does.** The loop disputes point 0 instead of row 2; nobody can answer it, and it lapses: both bonds back, the
position again with B's time written. B holds the position for its max delay and a dispute period, once a window, at no
cost, as review IR25-3 found by another field. Its WRONG answer existed: row 2 is answered WRONG by anyone who opens it
with leg 1's chain. The loop loses nothing.

**Correction (recommended).** `row_answer_built` opens a row by the position's chain that hashes to it (the chain before
each leg, as `opening_bilateral`), its leg that chain's. At its next change, `KpfBiAnswerCloseLegsBehind` checks the
count before its legs, as `KpfBiAnswerClose` checks everything before `kind * ok == 3`. Test: the sequence above through
`bwatch::either`'s dispute flow.

**Fixed** (11 December 2026, the corrections of review IR26; the script now).

- **The script.** `KpfBiAnswerCloseLegsBehind` holds the count to the rows before it reads its legs' deepest step
  (`ok` holds it there): the review's liquidation of three rows is WRONG at point 0, answered so by the engine, never
  answered by neither verdict. 5,200 to 5,193 bytes. The model's `Either::close_end_script` (IR26-1) checks the count
  before the deepest step the same.
- **The loop.** `bwatch_either::row_answer_built` opens a row by the position's chain that hashes to it
  (`opening_bilateral`, as the 183 loop), whatever its place: a row past the legs is opened too. The answers of a row of
  a leg with a holding fee open the leg its chain names (`either_build::answer_row_fee_behind`, by the row's chain;
  `bilateral_build::bilateral_answer_row_fee`, the leg after the chain shown), where they took the leg of the row's
  place.
- **Tests.** `auditIR26_behind`'s `ir26_4_a_trace_of_more_rows_than_legs_is_wrong_at_point_0` and `auditIR26_dead`'s
  `ir26_4_a_trace_of_more_rows_than_legs_249` (the review's liquidation of three rows: WRONG at point 0 in the model and
  at the engine, RIGHT refused; row 2 opened by its own chain and answered WRONG); `kpf-cli`'s
  `bwatch::either::tests::ir26_4_a_row_is_opened_by_its_chain`
  (B's close of a position of one leg behind a reserve whose trace is a row of B's own leg and the trace's row: the
  chain check names row 2, past the one leg; the loop's answer of it, opened by the seed and leg 1, built WRONG and
  taken by the engine; the end WRONG at point 0).

## IR26-5 (medium, the IR25-1 loop fix): an end's answer the node does not relay

**Path (r).** `answer_first` (`bwatch.rs` 3115-3137, `bwatch_either.rs` 793-822) builds the answer of an end and
disputes the point where the model says WRONG. `ODraft::finish` (`oracle_build.rs` 440-478) holds the transaction to no
mass; the model's verdict is not run at the engine; the mass is met only when the answer is signed and sent, after the
dispute. The answer carries what the statement carried (`said`, the outputs) and the end's script with its arguments;
the statement carried `KpfBiState` and its own. No state script holds the length of `said` (`KpfBiState` 190-191).

**Sequence (c), the masses by `tx::masses`.** P of `auditIR25_dead` (two legs). B's liquidation of A whose trace has k
seed rows before the two rows of the legs (its end WRONG: the count is not the rows'), each transaction funded by one
coin:

| k | statement (bytes, transient) | point 0's answer | row 1's answer |
|---|---|---|---|
| 0 | 5,972, 23,888 | 6,073, 24,292 | (row 1 right) |
| 100 | 17,172, 68,688 | 17,273, 69,092 | 15,658, 62,632 |
| 190 | 27,252, 109,008 | 27,353, 109,412 | 25,738, 102,952 |

So at k = 169 the statement is 24,900 bytes (transient 99,600) and its point 0 answer 25,001 (100,004): over the 100,000
every transaction of the project is held to, the node's standard. The stater meets the window of 101 bytes by the rows
it pads and by a change output or not. On the 249 form of several legs the answer's script is 411 bytes longer than
the state script's (5,200 and 4,789), so the window is likely wider there (not measured).

**What it does.** The model names point 0. The loop builds its answer WRONG, sends the dispute, and the answer is not
relayed: the dispute lapses, the position held at no cost, once a window. The row the seed rows make wrong is answered
by a transaction 1,500 bytes smaller.

**Correction (recommended).** `answer_first` signs the answer it built (or computes its masses) and, where an end's
answer passes the standard masses, disputes the first row wrong instead (a row's answer is smaller than the statement);
at the next change of the state scripts, a most length of `said` (a row a leg of the count). Test: the padded statement
above, its masses and the point the loop disputes.

**Fixed** (11 December 2026, the corrections of review IR26; the scripts now).

- **The scripts.** `KpfBiState`, `KpfBiStateBehind`, `KpfBiStateLegsBehind` and `KpfBiStateToken` hold `said` to
  `SAID_MAX`, 788 bytes: its 116 and a row of 112 for each of six legs, the most a position of any form holds
  (`require(said.length <= SAID_MAX)`, 13 bytes each). A fixed cap, not a row a leg of the count: a trace of another
  count stays WRONG at point 0, as before, and no honest statement is refused (its trace has a row a leg). The
  arithmetic: a node relays a transaction whose compute, transient and storage masses are each at most 100,000; the
  transient mass is four grams a byte. An end's answer carries what was said and the end's script with its arguments,
  so at the cap the largest is the script, 788 bytes of `said`, the legs shown (six of 129 at the most) and about 1,700
  more: about 9,000 bytes at the most, a transient mass of about 36,000, its compute mass about 12,300 (the bytes and
  about 3,200), its storage mass its outputs' (20,006 at the most measured). Measured at the cap
  (`ir26_5_said_capped_and_the_answers_masses`): the 183 form's liquidation of six legs, 6,966 bytes (compute 10,286,
  transient 27,864, storage 8,301); the 249 form's of two legs and six rows, 7,691 (10,911, 30,764, 20,006); the token
  form's, 8,175 (11,395, 32,700, 7,592). Every end's answer stays under each mass, the transient by a factor near three.
  The model's twins hold the same (`change_refusal`, `Either::state_refusal`, `TokenPosition::state_refusal`).
- **The loop.** `answer_first` (all three forms) signs the answer it built with the loop's keys and holds it to the
  standard masses (`tx::STANDARD_MASS_MAX`, `MassReport::within_standard`; never sent): an end's answer past them has the
  statement's first wrong row disputed instead, where that row's answer is WRONG within them; nothing otherwise, an
  alarm saying the last time to dispute by hand. A row's answer past them is not disputed either.
- **Tests.** `auditIR26_dead`'s `ir26_5_said_capped_and_the_answers_masses`: `KpfBiState` and the model refuse a `said`
  of seven rows and take six, `KpfBiStateToken` the same; the review's liquidation padded with 176 rows of the seed
  (the review's window of 169 to 183, where the end's answer passes the masses and a row's does not), held as a
  library written before held it: its point 0 answer 25,785 bytes, transient 103,140, past them; its first wrong row's
  (the last row of the seed) 24,172 bytes, transient 96,688, within them and taken; the three answers at the cap
  above. `kpf-cli`'s `bwatch::tests::ir26_5_an_end_answer_past_the_standard_masses_is_disputed_at_a_row` (the loop
  disputes that row; padded to six rows, the end).

## IR26-6 (note): a spent 249 statement left in the folder

The item review IR25 left open. `read_chain` moves aside a spent statement of the 183 form whose spender made an output
not rebuilt (`bwatch.rs` 5189-5208); one of the 249 form (`EitherObj::Statement`) is said in an alarm and left. The next
rounds find no spender for it from the cursor: an alarm each round and `Chain::Unfinished`, a round again soon
(2049-2058); the walk while a spender is unread is bounded (`WALK_UNREAD_MAX`, 5367). The duties go on, so it blocks
nothing; but the 249 duties go on judging the file as a statement that stands, and what spent it is followed by no
loop. No such spender of a peer's was found (the apply of the 249 form fails at the engine where the model has no
position after, review IR25-2's Fixed line).

## IR26-7 (note): what the tests reach

- `auditIR25_dead`'s `ir25_2_the_position_after_of_any_number` writes its trace with `written`, which says a cut of three
  units by default: a close or a liquidation of the sweep leaves `liq_end_right` at its cut check before `ended`, and
  only places 7 and 10 at the value 0 reach `ended`, with an honest gain. IR26-1 is outside it.
- No test judges a peer's token statement at the edges (IR26-2), nor one whose row is of another chain (IR26-3).
- `bwatch::either::tests::ir25_1_...` runs a made-up last row; no test of the 249 loop has a trace of more rows than
  legs (IR26-4). No test holds an answer to the standard masses (IR26-5).

## The questions, checked

- **The five ends of a trace not the position's (r).** Read as zeros: `KpfBiAnswerClose` (`am` is A's margin, `owed` and
  `lack` nothing, `whole` and `wd` nothing, `ob` read only under `ok == 1`); `KpfBiAnswerWithdraw` (`u` nothing;
  `am - amount` fits, since `KpfBiState` holds a withdrawal's amount to a payment or nothing and a step's to
  `am + bm - NOTE_MIN` within 64 bits, 396-442); `KpfBiAnswerWithdrawBehind` (`u` and `pa` nothing; `due - amount` of a
  mark with an amount of nothing or more, `KpfBiStateBehind` 335); `KpfBiAnswerCloseBehind` (`0 - v` cannot pass 64
  bits: an 8-byte number is a sign and a magnitude, never -2^63; `v` times `ok`); `KpfBiAnswerCloseLegsBehind` (no
  deepest step). Every divisor is `BPS`, a leg's scale from `lk` (which folds to the root), a scale said under `ok`
  (held 1 to `SCALE_MAX` by the state scripts), or `nk` of the last row's notional, which the state script divides by
  too. So point 0 of such a trace is WRONG on every end, kind and form, whatever any other field says. No finding.
- **Honest WRONG, forged RIGHT (r).** `ok` starts at 1 or `1 - cuts` and is only ever set to 0, so each product with it
  reads the stater's number exactly where the end was already reading it before the fix, for a trace found right so far.
  An honest statement has `ok` 1 at each guard; a forged one with `ok` 0 there ends WRONG. No finding. A trace whose
  last row carries the root and whose earlier rows or numbers are forged may have its end RIGHT (it reads the last row
  only): that is by design, the dispute is of a row (IR26-1's run: point 0 RIGHT taken, row 2 WRONG taken).
- **The twins and `wrong_row` (r, e).** The changed lines are followed in order: the row filter; `ok` at the 183 deepest
  step with the count and the leg named, at the 249 one with the cut and the root only (the script's 257); `u` and `pa`
  under `ok`, the ticket's condition before `pa`; `v` times `ok` with the stater, the side behind and the line. `end_right`
  is WRONG of a trace not the root's before reading a number. `wrong_row` named no row in the runs here that the engine
  refused with the opening that hashes to it; the 249 loop's builder does not find that opening (IR26-4). The verdict
  functions after the twins are another matter (IR26-1).
- **`answer_first` (r, c).** The answer is built against the dispute as it will stand and built again on its output
  after `point_sent`: no stale input. Its verdict is the model's and its mass is not held (IR26-5). The honest side's bond
  is lost in no sequence of the 183 and 249 forms found here; on the token form it is (IR26-3), the token loop having
  no `answer_first`.
- **IR25-2 (r).** `took_at`, `took_out_at`, `took_cut_at`, `step_after`, `part_pays` and `out_pays` compute by the engine's
  arithmetic, and index a leg only after `leg_out_refusal` or `cut_refusal`. `made_of` is under `unpanicked` in
  `read_chain`, `candidates` in `bsync`. `token::deposited_of` and `token::made_of` run outside it, but compute only
  `deposited`'s checked sum, `TokenPosition::of`'s refusal and a bond of a token leg `KpfBiDepositToken` bounded
  (147-161): no finding. The Indexer reads no token object. The 183 keep job's apply computes no position after. The
  panics left on a peer's statement are IR26-1 (caught, the lie undisputed) and IR26-2 (not caught).
- **The left-open item.** IR26-6: no block of the other duties.

## Fixes recommended

- IR26-1: `ended` as its script computes it; the verdict functions after a twin by the twin's arithmetic; a statement
  whose judging failed never applied by the loop; the sweep over closes and liquidations with no cut.
- IR26-2: `core` by the engine's arithmetic with a dead-end verdict; the token loop's judging under `unpanicked`; at its
  next change, `KpfBiAnswerCloseToken` reading the last row only of the root's chain.
- IR26-3: the token loop's rows judged by the chain check, its answer built before its dispute, a row opened by its chain.
- IR26-4: the 249 loop's rows opened by their chain; at its next change, `KpfBiAnswerCloseLegsBehind`'s count before its
  legs.
- IR26-5: the answer held to the standard masses before its dispute, a row disputed where the end's answer passes them;
  a most length of `said` at the state scripts' next change.
- IR26-6, IR26-7: as said there.

## Tests

No file of the repository was changed but this report. Run, five tests, passing:

`CARGO_BUILD_JOBS=2 cargo test --jobs 2 -p kpf-protocol --test auditIR25_dead`

The runs marked (e) and (c) above were temporary tests on the helpers of `auditIR25_dead` and `auditTK1_token`, run alone
and removed after. Each verified its transactions as those files' `ok`, `refused` and `takes` do, and caught each
panic of the model with `std::panic::catch_unwind`.
